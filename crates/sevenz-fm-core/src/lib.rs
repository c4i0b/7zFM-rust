use std::fmt;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub size: Option<u64>,
    pub packed_size: Option<u64>,
    pub attributes: Option<String>,
    pub modified: Option<String>,
}

impl Entry {
    pub fn is_dir(&self) -> bool {
        self.attributes
            .as_deref()
            .is_some_and(|a| a.starts_with('D'))
    }
}

fn field(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split_once(" = ")?;
    Some((key.trim(), value.trim()))
}

fn entry_from_block(block: &str) -> Option<Entry> {
    let mut entry = Entry {
        path: String::new(),
        size: None,
        packed_size: None,
        attributes: None,
        modified: None,
    };
    for line in block.lines() {
        match field(line) {
            Some(("Type", _)) => return None,
            Some(("Path", value)) => entry.path = value.to_owned(),
            Some(("Size", value)) => entry.size = value.parse().ok(),
            Some(("Packed Size", value)) => entry.packed_size = value.parse().ok(),
            Some(("Attributes", value)) => entry.attributes = Some(value.to_owned()),
            Some(("Modified", value)) => entry.modified = Some(value.to_owned()),
            _ => {}
        }
    }
    if entry.path.is_empty() {
        None
    } else {
        Some(entry)
    }
}

pub fn parse_slt(text: &str) -> Vec<Entry> {
    text.split("\n\n").filter_map(entry_from_block).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    SevenZ,
    Zip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Store,
    Fastest,
    Fast,
    Normal,
    Maximum,
    Ultra,
}

impl Level {
    fn switch(self) -> &'static str {
        match self {
            Level::Store => "-mx0",
            Level::Fastest => "-mx1",
            Level::Fast => "-mx3",
            Level::Normal => "-mx5",
            Level::Maximum => "-mx7",
            Level::Ultra => "-mx9",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Lzma2,
    Lzma,
}

impl Method {
    fn as_str(self) -> &'static str {
        match self {
            Method::Lzma2 => "lzma2",
            Method::Lzma => "lzma",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateMode {
    AddAndReplace,
    UpdateAndAdd,
    FreshenExisting,
    Synchronize,
}

#[derive(Clone, PartialEq, Eq)]
pub struct AddOptions {
    pub archive: String,
    pub paths: Vec<String>,
    pub format: Format,
    pub level: Level,
    pub method: Option<Method>,
    pub dict_mb: Option<u32>,
    pub threads: Option<u32>,
    pub update: UpdateMode,
    pub password: Option<String>,
    pub encrypt_filenames: bool,
    pub solid: bool,
    pub split: Option<String>,
}

impl fmt::Debug for AddOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AddOptions")
            .field("archive", &self.archive)
            .field("paths", &self.paths)
            .field("format", &self.format)
            .field("level", &self.level)
            .field("method", &self.method)
            .field("dict_mb", &self.dict_mb)
            .field("threads", &self.threads)
            .field("update", &self.update)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .field("encrypt_filenames", &self.encrypt_filenames)
            .field("solid", &self.solid)
            .field("split", &self.split)
            .finish()
    }
}

impl Default for AddOptions {
    fn default() -> Self {
        Self {
            archive: String::new(),
            paths: Vec::new(),
            format: Format::SevenZ,
            level: Level::Normal,
            method: None,
            dict_mb: None,
            threads: None,
            update: UpdateMode::AddAndReplace,
            password: None,
            encrypt_filenames: false,
            solid: false,
            split: None,
        }
    }
}

pub fn add_command(options: &AddOptions) -> Vec<String> {
    let mut args = vec![
        "a".to_owned(),
        "-spd".to_owned(),
        options.archive.clone(),
        match options.format {
            Format::SevenZ => "-t7z".to_owned(),
            Format::Zip => "-tzip".to_owned(),
        },
        options.level.switch().to_owned(),
    ];
    if let Some(method) = options.method {
        args.push(format!("-m0={}", method.as_str()));
    }
    if let Some(dict) = options.dict_mb {
        args.push(format!("-md={dict}m"));
    }
    if let Some(threads) = options.threads {
        args.push(format!("-mmt={threads}"));
    }
    match options.update {
        UpdateMode::AddAndReplace => {}
        UpdateMode::UpdateAndAdd => args.push("-up1q1r2x1y2z1w2".to_owned()),
        UpdateMode::FreshenExisting => args.push("-up1q1r0x1y2z1w2".to_owned()),
        UpdateMode::Synchronize => args.push("-up1q0r2x1y2z1w2".to_owned()),
    }
    if let Some(password) = &options.password {
        args.push(format!("-p{password}"));
    }
    if options.encrypt_filenames {
        args.push("-mhe".to_owned());
    }
    if options.solid {
        args.push("-ms=on".to_owned());
    }
    if let Some(split) = &options.split {
        args.push(format!("-v{split}"));
    }
    args.push("--".to_owned());
    args.extend(options.paths.iter().cloned());
    args
}

pub fn sevenz_binary() -> String {
    std::env::var("SEVENZ_FM_7ZZ").unwrap_or_else(|_| "7zz".to_owned())
}

fn run_sevenz(args: &[String]) -> std::io::Result<()> {
    let output = Command::new(sevenz_binary()).args(args).output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(std::io::Error::other(format!(
            "7zz exited with {}: {}",
            output.status,
            stderr.trim()
        )));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamItem {
    Line(String),
    Closed,
}

#[derive(Debug)]
pub struct SevenzStream {
    child: Child,
    receiver: Receiver<StreamItem>,
}

pub fn sevenz_stream(args: &[String]) -> std::io::Result<SevenzStream> {
    let mut child = Command::new(sevenz_binary())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| std::io::Error::other("7zz stdout was not piped"))?;
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if sender.send(StreamItem::Line(line)).is_err() {
                break;
            }
        }
        let _ = sender.send(StreamItem::Closed);
    });
    Ok(SevenzStream { child, receiver })
}

impl SevenzStream {
    pub fn try_recv(&mut self) -> Option<StreamItem> {
        self.receiver.try_recv().ok()
    }

    pub fn cancel(&mut self) -> std::io::Result<ExitStatus> {
        self.child.kill()?;
        self.child.wait()
    }

    pub fn finish(&mut self) -> std::io::Result<()> {
        let status = self.child.wait()?;
        if !status.success() {
            return Err(std::io::Error::other(format!("7zz exited with {status}")));
        }
        Ok(())
    }
}

pub fn list_archive(archive: &Path) -> std::io::Result<String> {
    let output = Command::new(sevenz_binary())
        .arg("l")
        .arg("-slt")
        .arg("--")
        .arg(archive)
        .output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(std::io::Error::other(format!(
            "7zz exited with {}: {}",
            output.status,
            stderr.trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn list_entries(archive: &Path) -> std::io::Result<Vec<Entry>> {
    Ok(parse_slt(&list_archive(archive)?))
}

pub fn extract_command(archive: &Path, paths: &[String], dest: &Path) -> Vec<String> {
    let mut args = vec![
        "x".to_owned(),
        "-spd".to_owned(),
        archive.display().to_string(),
        format!("-o{}", dest.display()),
        "--".to_owned(),
    ];
    args.extend(paths.iter().cloned());
    args
}

pub fn test_command(archive: &Path) -> Vec<String> {
    vec![
        "t".to_owned(),
        "--".to_owned(),
        archive.display().to_string(),
    ]
}

pub fn test_archive(archive: &Path) -> std::io::Result<()> {
    run_sevenz(&test_command(archive))
}

pub fn extract(archive: &Path, paths: &[String], dest: &Path) -> std::io::Result<()> {
    run_sevenz(&extract_command(archive, paths, dest))
}

pub fn add(options: &AddOptions) -> std::io::Result<()> {
    if options.paths.is_empty() {
        return Err(std::io::Error::other("no files selected"));
    }
    if options.password.as_deref().is_some_and(str::is_empty) {
        return Err(std::io::Error::other(
            "password must not be empty: 7zz -p with no value waits on a TTY prompt",
        ));
    }
    if options.encrypt_filenames && options.password.is_none() {
        return Err(std::io::Error::other(
            "encrypting filenames requires a password: without one 7zz (26.06, null stdin) \
             silently creates the archive unencrypted",
        ));
    }
    run_sevenz(&add_command(options))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_options_debug_never_leaks_the_password() {
        let options = AddOptions {
            password: Some("hunter2".to_owned()),
            ..AddOptions::default()
        };
        let debug = format!("{options:?}");
        assert!(!debug.contains("hunter2"), "{debug}");
        assert!(debug.contains("<redacted>"), "{debug}");
    }

    const FIXTURE: &str = include_str!("../../../tests/fixtures/sample.slt.txt");

    fn by_path(entries: &[Entry], path: &str) -> Entry {
        entries
            .iter()
            .find(|e| e.path == path)
            .cloned()
            .expect(path)
    }

    #[test]
    fn parses_paths_sizes_and_flags() {
        let entries = parse_slt(FIXTURE);
        assert_eq!(by_path(&entries, "hello.txt").size, Some(23));
        assert_eq!(by_path(&entries, "dir/nested.txt").size, Some(7));
        assert!(by_path(&entries, "dir").is_dir());
        assert!(!by_path(&entries, "hello.txt").is_dir());
    }

    #[test]
    fn skips_header_and_summary_blocks() {
        let entries = parse_slt(FIXTURE);
        assert_eq!(entries.len(), 3);
        let paths: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths, vec!["dir", "dir/nested.txt", "hello.txt"]);
    }

    fn add_opts() -> AddOptions {
        AddOptions {
            archive: "/tmp/out.7z".to_owned(),
            paths: vec!["a.txt".to_owned(), "b_dir".to_owned()],
            ..AddOptions::default()
        }
    }

    #[test]
    fn add_command_defaults_to_7z_normal_add_and_replace() {
        let args = add_command(&add_opts());
        assert_eq!(
            args,
            vec![
                "a".to_owned(),
                "-spd".to_owned(),
                "/tmp/out.7z".to_owned(),
                "-t7z".to_owned(),
                "-mx5".to_owned(),
                "--".to_owned(),
                "a.txt".to_owned(),
                "b_dir".to_owned()
            ]
        );
    }

    #[test]
    fn add_command_zip_format_has_no_level_and_defaults() {
        let args = add_command(&AddOptions {
            format: Format::Zip,
            ..add_opts()
        });
        assert_eq!(
            args,
            vec![
                "a".to_owned(),
                "-spd".to_owned(),
                "/tmp/out.7z".to_owned(),
                "-tzip".to_owned(),
                "-mx5".to_owned(),
                "--".to_owned(),
                "a.txt".to_owned(),
                "b_dir".to_owned()
            ]
        );
    }

    #[test]
    fn add_command_maps_compression_levels() {
        let cases = [
            (Level::Store, "-mx0"),
            (Level::Fastest, "-mx1"),
            (Level::Fast, "-mx3"),
            (Level::Normal, "-mx5"),
            (Level::Maximum, "-mx7"),
            (Level::Ultra, "-mx9"),
        ];
        for (level, expected) in cases {
            let args = add_command(&AddOptions {
                level,
                ..add_opts()
            });
            assert!(
                args.contains(&expected.to_owned()),
                "{expected} in {args:?}"
            );
        }
    }

    #[test]
    fn add_command_maps_update_modes() {
        let cases = [
            (UpdateMode::AddAndReplace, vec![] as Vec<&str>),
            (UpdateMode::UpdateAndAdd, vec!["-up1q1r2x1y2z1w2"]),
            (UpdateMode::FreshenExisting, vec!["-up1q1r0x1y2z1w2"]),
            (UpdateMode::Synchronize, vec!["-up1q0r2x1y2z1w2"]),
        ];
        for (mode, switches) in cases {
            let args = add_command(&AddOptions {
                update: mode,
                ..add_opts()
            });
            for switch in switches {
                assert!(args.contains(&switch.to_owned()), "{switch} in {args:?}");
            }
        }
    }

    #[test]
    fn add_command_emits_every_optional_switch_when_set() {
        let args = add_command(&AddOptions {
            level: Level::Ultra,
            method: Some(Method::Lzma),
            dict_mb: Some(64),
            threads: Some(4),
            update: UpdateMode::Synchronize,
            password: Some("secret".to_owned()),
            encrypt_filenames: true,
            solid: true,
            split: Some("100m".to_owned()),
            ..add_opts()
        });
        assert_eq!(
            args,
            vec![
                "a".to_owned(),
                "-spd".to_owned(),
                "/tmp/out.7z".to_owned(),
                "-t7z".to_owned(),
                "-mx9".to_owned(),
                "-m0=lzma".to_owned(),
                "-md=64m".to_owned(),
                "-mmt=4".to_owned(),
                "-up1q0r2x1y2z1w2".to_owned(),
                "-psecret".to_owned(),
                "-mhe".to_owned(),
                "-ms=on".to_owned(),
                "-v100m".to_owned(),
                "--".to_owned(),
                "a.txt".to_owned(),
                "b_dir".to_owned()
            ]
        );
    }

    #[test]
    fn test_command_places_test_before_archive() {
        let args = test_command(Path::new("/tmp/a.7z"));
        assert_eq!(
            args,
            vec!["t".to_owned(), "--".to_owned(), "/tmp/a.7z".to_owned()]
        );
    }

    #[test]
    fn extract_command_places_archive_dest_then_paths() {
        let args = extract_command(
            Path::new("/tmp/a.7z"),
            &["hello.txt".to_owned(), "dir".to_owned()],
            Path::new("/tmp/out"),
        );
        assert_eq!(
            args,
            vec![
                "x".to_owned(),
                "-spd".to_owned(),
                "/tmp/a.7z".to_owned(),
                "-o/tmp/out".to_owned(),
                "--".to_owned(),
                "hello.txt".to_owned(),
                "dir".to_owned()
            ]
        );
    }
}
