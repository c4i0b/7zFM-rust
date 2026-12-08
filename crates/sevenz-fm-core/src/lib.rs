use std::fmt;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

mod fsops;

pub use fsops::{
    ConflictInfo, CopyRequest, FileInfo, FileOpOutcome, FileOverwrite, auto_rename_path,
    copy_items, create_folder, delete_items, file_info,
};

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
    Some((key.trim(), value))
}

fn entry_from_block(block: &[&str]) -> Option<Entry> {
    let mut entry = Entry {
        path: String::new(),
        size: None,
        packed_size: None,
        attributes: None,
        modified: None,
    };
    for line in block {
        match field(line) {
            Some(("Type", _)) => return None,
            Some(("Path", value)) => entry.path = value.to_owned(),
            Some(("Size", value)) => entry.size = value.trim().parse().ok(),
            Some(("Packed Size", value)) => entry.packed_size = value.trim().parse().ok(),
            Some(("Attributes", value)) => entry.attributes = Some(value.trim().to_owned()),
            Some(("Modified", value)) => entry.modified = Some(value.trim().to_owned()),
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
    let mut entries = Vec::new();
    let mut block: Vec<&str> = Vec::new();
    let flush = |block: &mut Vec<&str>, entries: &mut Vec<Entry>| {
        if let Some(entry) = entry_from_block(block) {
            entries.push(entry);
        }
        block.clear();
    };
    for line in text.lines() {
        if line.is_empty() {
            flush(&mut block, &mut entries);
        } else {
            block.push(line);
        }
    }
    flush(&mut block, &mut entries);
    entries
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverwriteMode {
    Overwrite,
    Skip,
    RenameNew,
    RenameExisting,
}

impl OverwriteMode {
    fn switch(self) -> &'static str {
        match self {
            OverwriteMode::Overwrite => "-aoa",
            OverwriteMode::Skip => "-aos",
            OverwriteMode::RenameNew => "-aou",
            OverwriteMode::RenameExisting => "-aot",
        }
    }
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
    args.push(options.archive.clone());
    args.extend(options.paths.iter().cloned());
    args
}

pub fn sevenz_binary() -> String {
    std::env::var("SEVENZ_FM_7ZZ").unwrap_or_else(|_| "7zz".to_owned())
}

pub fn is_password_error(message: &str) -> bool {
    message.starts_with("password required") || message.starts_with("wrong password")
}

pub fn is_overwrite_error(message: &str) -> bool {
    message.starts_with("destination file already exists")
}

fn classify_failure(status: &ExitStatus, stdout: &str, stderr: &str) -> String {
    if stdout.contains("Enter password") {
        "password required: 7zz prompted for a password, which cannot be answered \
          without a terminal"
            .to_owned()
    } else if stdout.contains("Wrong password") || stderr.contains("Wrong password") {
        format!("wrong password: {}", stderr.trim())
    } else if stdout.contains("Would you like to replace the existing file") {
        "destination file already exists: 7zz asked whether to overwrite, which cannot \
          be answered without a terminal"
            .to_owned()
    } else {
        format!("7zz exited with {status}: {}", stderr.trim())
    }
}

fn run_sevenz(args: &[String]) -> std::io::Result<()> {
    let output = Command::new(sevenz_binary()).args(args).output()?;
    if !output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(std::io::Error::other(classify_failure(
            &output.status,
            &stdout,
            &stderr,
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
    stdout: Arc<Mutex<String>>,
    stderr: Arc<Mutex<String>>,
    stdout_reader: Option<JoinHandle<()>>,
    stderr_reader: Option<JoinHandle<()>>,
}

pub fn sevenz_stream(args: &[String]) -> std::io::Result<SevenzStream> {
    let mut child = Command::new(sevenz_binary())
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| std::io::Error::other("7zz stdout was not piped"))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| std::io::Error::other("7zz stderr was not piped"))?;
    let (sender, receiver) = mpsc::channel();
    let stdout_text = Arc::new(Mutex::new(String::new()));
    let captured = stdout_text.clone();
    let stdout_reader = std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Ok(mut text) = captured.lock() {
                text.push_str(&line);
                text.push('\n');
            }
            if sender.send(StreamItem::Line(line)).is_err() {
                break;
            }
        }
        let _ = sender.send(StreamItem::Closed);
    });
    let stderr_text = Arc::new(Mutex::new(String::new()));
    let captured = stderr_text.clone();
    let stderr_reader = std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if let Ok(mut text) = captured.lock() {
                text.push_str(&line);
                text.push('\n');
            }
        }
    });
    Ok(SevenzStream {
        child,
        receiver,
        stdout: stdout_text,
        stderr: stderr_text,
        stdout_reader: Some(stdout_reader),
        stderr_reader: Some(stderr_reader),
    })
}

fn captured_text(text: &Arc<Mutex<String>>) -> String {
    text.lock().map(|text| text.clone()).unwrap_or_default()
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
        if let Some(reader) = self.stdout_reader.take() {
            let _ = reader.join();
        }
        if let Some(reader) = self.stderr_reader.take() {
            let _ = reader.join();
        }
        if !status.success() {
            let stdout = captured_text(&self.stdout);
            let stderr = captured_text(&self.stderr);
            return Err(std::io::Error::other(classify_failure(
                &status, &stdout, &stderr,
            )));
        }
        Ok(())
    }
}

fn push_password(args: &mut Vec<String>, password: Option<&str>) {
    if let Some(password) = password {
        args.push(format!("-p{password}"));
    }
}

pub fn list_archive(archive: &Path) -> std::io::Result<String> {
    list_archive_with_password(archive, None)
}

pub fn list_archive_with_password(
    archive: &Path,
    password: Option<&str>,
) -> std::io::Result<String> {
    let mut args = vec!["l".to_owned(), "-slt".to_owned()];
    push_password(&mut args, password);
    args.push("--".to_owned());
    args.push(archive.display().to_string());
    let output = Command::new(sevenz_binary()).args(&args).output()?;
    if !output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(std::io::Error::other(classify_failure(
            &output.status,
            &stdout,
            &stderr,
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn list_entries(archive: &Path) -> std::io::Result<Vec<Entry>> {
    list_entries_with_password(archive, None)
}

pub fn list_entries_with_password(
    archive: &Path,
    password: Option<&str>,
) -> std::io::Result<Vec<Entry>> {
    Ok(parse_slt(&list_archive_with_password(archive, password)?))
}

pub fn extract_command(archive: &Path, paths: &[String], dest: &Path) -> Vec<String> {
    extract_command_with_overwrite(archive, paths, dest, None)
}

pub fn extract_command_with_overwrite(
    archive: &Path,
    paths: &[String],
    dest: &Path,
    overwrite: Option<OverwriteMode>,
) -> Vec<String> {
    extract_command_with_password_and_overwrite(archive, paths, dest, None, overwrite)
}

pub fn extract_command_with_password(
    archive: &Path,
    paths: &[String],
    dest: &Path,
    password: Option<&str>,
) -> Vec<String> {
    extract_command_with_password_and_overwrite(archive, paths, dest, password, None)
}

pub fn extract_command_with_password_and_overwrite(
    archive: &Path,
    paths: &[String],
    dest: &Path,
    password: Option<&str>,
    overwrite: Option<OverwriteMode>,
) -> Vec<String> {
    let mut args = vec!["x".to_owned(), "-spd".to_owned()];
    if let Some(overwrite) = overwrite {
        args.push(overwrite.switch().to_owned());
    }
    push_password(&mut args, password);
    args.push(format!("-o{}", dest.display()));
    args.push("--".to_owned());
    args.push(archive.display().to_string());
    args.extend(paths.iter().cloned());
    args
}

pub fn test_command(archive: &Path) -> Vec<String> {
    test_command_with_password(archive, None)
}

pub fn test_command_with_password(archive: &Path, password: Option<&str>) -> Vec<String> {
    let mut args = vec!["t".to_owned()];
    push_password(&mut args, password);
    args.push("--".to_owned());
    args.push(archive.display().to_string());
    args
}

pub fn test_archive(archive: &Path) -> std::io::Result<()> {
    test_archive_with_password(archive, None)
}

pub fn test_archive_with_password(archive: &Path, password: Option<&str>) -> std::io::Result<()> {
    run_sevenz(&test_command_with_password(archive, password))
}

pub fn extract(archive: &Path, paths: &[String], dest: &Path) -> std::io::Result<()> {
    extract_with_overwrite(archive, paths, dest, None)
}

pub fn extract_with_overwrite(
    archive: &Path,
    paths: &[String],
    dest: &Path,
    overwrite: Option<OverwriteMode>,
) -> std::io::Result<()> {
    extract_with_password_and_overwrite(archive, paths, dest, None, overwrite)
}

pub fn extract_with_password(
    archive: &Path,
    paths: &[String],
    dest: &Path,
    password: Option<&str>,
) -> std::io::Result<()> {
    extract_with_password_and_overwrite(archive, paths, dest, password, None)
}

pub fn extract_with_password_and_overwrite(
    archive: &Path,
    paths: &[String],
    dest: &Path,
    password: Option<&str>,
    overwrite: Option<OverwriteMode>,
) -> std::io::Result<()> {
    run_sevenz(&extract_command_with_password_and_overwrite(
        archive, paths, dest, password, overwrite,
    ))
}

const ARCHIVE_EXTENSIONS: &[&str] = &[
    "7z", "zip", "rar", "tar", "gz", "tgz", "bz2", "tbz2", "xz", "txz", "lzma", "cab", "iso",
    "wim", "swm", "esd", "arj", "lzh", "lha", "z", "cpio", "rpm", "deb", "apk", "jar", "war",
    "ear", "xpi", "001",
];

pub fn is_archive_candidate(name: &str) -> bool {
    Path::new(name)
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|extension| ARCHIVE_EXTENSIONS.contains(&extension.as_str()))
}

pub fn child_entries(entries: &[Entry], dir: &str) -> Vec<Entry> {
    let prefix = if dir.is_empty() {
        String::new()
    } else {
        format!("{dir}/")
    };
    let mut children: Vec<Entry> = Vec::new();
    for entry in entries {
        let Some(rest) = entry.path.strip_prefix(&prefix) else {
            continue;
        };
        if rest.is_empty() {
            continue;
        }
        let (name, deeper) = match rest.split_once('/') {
            Some((name, tail)) => (name, !tail.is_empty()),
            None => (rest, false),
        };
        if name.is_empty() {
            continue;
        }
        let is_dir = deeper || entry.is_dir();
        if let Some(existing) = children.iter_mut().find(|child| child.path == name) {
            if is_dir && !deeper && existing.is_dir() {
                existing.size = entry.size;
                existing.modified = entry.modified.clone();
            }
            continue;
        }
        if is_dir {
            children.push(Entry {
                path: name.to_owned(),
                size: if deeper { None } else { entry.size },
                packed_size: None,
                attributes: Some("D".to_owned()),
                modified: entry.modified.clone(),
            });
        } else {
            let mut child = entry.clone();
            child.path = name.to_owned();
            children.push(child);
        }
    }
    children
}

pub fn slt_timestamp(value: &str) -> Option<u64> {
    let (date, time) = value.trim().split_once(' ')?;
    let mut date_parts = date.split('-');
    let year: i64 = date_parts.next()?.parse().ok()?;
    let month: i64 = date_parts.next()?.parse().ok()?;
    let day: i64 = date_parts.next()?.parse().ok()?;
    if date_parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let mut time_parts = time.split(':');
    let hour: u64 = time_parts.next()?.parse().ok()?;
    let minute: u64 = time_parts.next()?.split('.').next()?.parse().ok()?;
    let second: u64 = time_parts.next()?.split('.').next()?.parse().ok()?;
    if time_parts.next().is_some() || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_shifted = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_shifted + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146097 + day_of_era - 719468;
    if days < 0 {
        return None;
    }
    Some(days as u64 * 86400 + hour * 3600 + minute * 60 + second)
}

pub fn validate_add_options(options: &AddOptions) -> std::io::Result<()> {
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
    Ok(())
}

pub fn add(options: &AddOptions) -> std::io::Result<()> {
    validate_add_options(options)?;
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

    #[test]
    fn add_validation_accepts_a_complete_request() {
        let options = AddOptions {
            archive: "/tmp/out.7z".to_owned(),
            paths: vec!["a.txt".to_owned()],
            ..AddOptions::default()
        };
        validate_add_options(&options).expect("complete request");
    }

    #[test]
    fn add_validation_refuses_an_empty_path_list() {
        let error = validate_add_options(&AddOptions::default()).expect_err("bare 7zz adds cwd");
        assert!(error.to_string().contains("no files selected"), "{error}");
    }

    #[test]
    fn add_validation_refuses_an_empty_password() {
        let options = AddOptions {
            paths: vec!["a.txt".to_owned()],
            password: Some(String::new()),
            ..AddOptions::default()
        };
        let error = validate_add_options(&options).expect_err("empty -p waits on a TTY");
        assert!(
            error.to_string().contains("password must not be empty"),
            "{error}"
        );
    }

    #[test]
    fn add_validation_refuses_encrypt_filenames_without_a_password() {
        let options = AddOptions {
            paths: vec!["a.txt".to_owned()],
            encrypt_filenames: true,
            ..AddOptions::default()
        };
        let error = validate_add_options(&options).expect_err("encryption needs a password");
        assert!(error.to_string().contains("password"), "{error}");
    }

    #[test]
    fn password_error_detection_routes_only_password_failures() {
        assert!(is_password_error(
            "password required: 7zz prompted for a password"
        ));
        assert!(is_password_error(
            "wrong password: Cannot open encrypted archive. Wrong password?"
        ));
        assert!(!is_password_error("7zz exited with 2: cannot open"));
        assert!(!is_password_error(
            "destination file already exists: 7zz asked whether to overwrite"
        ));
    }

    #[test]
    fn overwrite_error_detection_routes_only_overwrite_failures() {
        assert!(is_overwrite_error(
            "destination file already exists: 7zz asked whether to overwrite"
        ));
        assert!(!is_overwrite_error("7zz exited with 2: cannot open"));
        assert!(!is_overwrite_error(
            "password required: 7zz prompted for a password"
        ));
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
        assert_eq!(entries.len(), 7);
        let paths: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(
            paths,
            vec![
                "dir",
                "empty",
                "Türkçe-şğ.txt",
                "dir/nested.txt",
                "hello.txt",
                "line1_line2.txt",
                "ünïcödé-Ω.txt"
            ]
        );
    }

    #[test]
    fn parses_the_same_entries_from_crlf_output() {
        let crlf = FIXTURE.replace('\n', "\r\n");
        let entries = parse_slt(&crlf);
        assert_eq!(entries.len(), 7);
        assert_eq!(by_path(&entries, "hello.txt").size, Some(23));
        assert_eq!(by_path(&entries, "ünïcödé-Ω.txt").size, Some(8));
    }

    #[test]
    fn newline_and_unicode_names_parse_from_captured_output() {
        let entries = parse_slt(FIXTURE);
        assert_eq!(
            by_path(&entries, "line1_line2.txt").size,
            Some(8),
            "7zz 26.06 lists a filename containing a newline with the newline replaced by _"
        );
        assert_eq!(by_path(&entries, "ünïcödé-Ω.txt").size, Some(8));
        assert_eq!(by_path(&entries, "Türkçe-şğ.txt").size, Some(8));
    }

    #[test]
    fn empty_directories_parse_as_dirs_with_zero_size() {
        let entries = parse_slt(FIXTURE);
        let empty = by_path(&entries, "empty");
        assert!(empty.is_dir());
        assert_eq!(empty.size, Some(0));
    }

    #[test]
    fn empty_input_yields_no_entries() {
        assert!(parse_slt("").is_empty());
    }

    #[test]
    fn truncated_output_keeps_complete_blocks_and_drops_the_partial_one() {
        let cut = FIXTURE
            .split_once("Path = ünïcödé-Ω.txt")
            .expect("fixture must contain the last entry");
        let entries = parse_slt(&format!("{}Size = 9\nAttributes = A\n", cut.0));
        assert_eq!(entries.len(), 6);
        assert_eq!(by_path(&entries, "hello.txt").size, Some(23));
        assert_eq!(
            by_path(&entries, "Türkçe-şğ.txt").size,
            Some(8),
            "blocks before the cut are complete"
        );
    }

    #[test]
    fn header_only_output_yields_no_entries_and_optional_fields_stay_none() {
        let cut = FIXTURE
            .split_once("----------")
            .expect("fixture must contain the entry separator");
        assert!(parse_slt(cut.0).is_empty());
        let hello = by_path(&parse_slt(FIXTURE), "hello.txt");
        assert_eq!(
            hello.packed_size, None,
            "empty Packed Size value stays None"
        );
        assert!(hello.modified.is_some(), "Modified is optional metadata");
    }

    #[test]
    fn child_entries_of_the_root_show_directories_and_files_only() {
        let entries = parse_slt(FIXTURE);
        let children = child_entries(&entries, "");
        let names: Vec<&str> = children.iter().map(|e| e.path.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "dir",
                "empty",
                "Türkçe-şğ.txt",
                "hello.txt",
                "line1_line2.txt",
                "ünïcödé-Ω.txt"
            ]
        );
        assert!(by_path(&children, "dir").is_dir());
        assert_eq!(by_path(&children, "hello.txt").size, Some(23));
        assert_eq!(
            by_path(&children, "dir").modified,
            by_path(&entries, "dir").modified
        );
    }

    #[test]
    fn child_entries_of_a_subfolder_show_its_children_with_short_names() {
        let entries = parse_slt(FIXTURE);
        let children = child_entries(&entries, "dir");
        assert_eq!(children.len(), 1);
        assert_eq!(children[0].path, "nested.txt");
        assert_eq!(children[0].size, Some(7));
        assert!(!children[0].is_dir());
        assert!(child_entries(&entries, "empty").is_empty());
        assert!(child_entries(&entries, "missing").is_empty());
    }

    #[test]
    fn child_entries_synthesize_directories_missing_from_the_listing() {
        let entries = vec![Entry {
            path: "a/b/file.txt".to_owned(),
            size: Some(1),
            packed_size: None,
            attributes: Some("A".to_owned()),
            modified: None,
        }];
        let root = child_entries(&entries, "");
        assert_eq!(root.len(), 1);
        assert_eq!(root[0].path, "a");
        assert!(root[0].is_dir());
        let a = child_entries(&entries, "a");
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].path, "b");
        assert!(a[0].is_dir());
        let b = child_entries(&entries, "a/b");
        assert_eq!(b[0].path, "file.txt");
        assert!(!b[0].is_dir());
    }

    #[test]
    fn child_entries_do_not_match_a_prefix_without_the_separator() {
        let entries = vec![Entry {
            path: "dirt/file.txt".to_owned(),
            size: Some(1),
            packed_size: None,
            attributes: Some("A".to_owned()),
            modified: None,
        }];
        assert!(child_entries(&entries, "dir").is_empty());
        assert_eq!(child_entries(&entries, "").len(), 1);
    }

    #[test]
    fn slt_timestamps_convert_civil_time_to_epoch_seconds() {
        assert_eq!(slt_timestamp("1970-01-01 00:00:00"), Some(0));
        assert_eq!(slt_timestamp("1970-01-02 00:00:00"), Some(86_400));
        assert_eq!(slt_timestamp("2000-03-01 00:00:00"), Some(951_868_800));
        assert_eq!(
            slt_timestamp("2026-12-08 10:56:26")
                .map(|secs| secs - slt_timestamp("2026-12-08 10:56:00").unwrap()),
            Some(26)
        );
        assert_eq!(
            slt_timestamp("2026-12-08 10:56:26.6364752"),
            slt_timestamp("2026-12-08 10:56:26"),
            "fractional seconds are accepted and ignored"
        );
        assert_eq!(slt_timestamp("not a date"), None);
        assert_eq!(slt_timestamp("2026-13-08 10:56:26"), None);
        assert_eq!(slt_timestamp("1960-01-01 00:00:00"), None);
    }

    #[test]
    fn archive_candidates_are_recognized_by_extension_case_insensitively() {
        for name in ["a.7z", "A.7Z", "a.zip", "b.tar.gz", "c.7z.001"] {
            assert!(is_archive_candidate(name), "{name}");
        }
        for name in ["a.txt", "README", "dir", ".7z"] {
            assert!(!is_archive_candidate(name), "{name}");
        }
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
                "-t7z".to_owned(),
                "-mx5".to_owned(),
                "--".to_owned(),
                "/tmp/out.7z".to_owned(),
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
                "-tzip".to_owned(),
                "-mx5".to_owned(),
                "--".to_owned(),
                "/tmp/out.7z".to_owned(),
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
                "/tmp/out.7z".to_owned(),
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
    fn extract_command_places_separator_before_archive_and_paths() {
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
                "-o/tmp/out".to_owned(),
                "--".to_owned(),
                "/tmp/a.7z".to_owned(),
                "hello.txt".to_owned(),
                "dir".to_owned()
            ]
        );
    }

    #[test]
    fn password_switches_are_placed_before_the_separator() {
        let extract = extract_command_with_password(
            Path::new("/tmp/a.7z"),
            &["hello.txt".to_owned()],
            Path::new("/tmp/out"),
            Some("secret"),
        );
        assert_eq!(
            extract,
            vec![
                "x".to_owned(),
                "-spd".to_owned(),
                "-psecret".to_owned(),
                "-o/tmp/out".to_owned(),
                "--".to_owned(),
                "/tmp/a.7z".to_owned(),
                "hello.txt".to_owned()
            ]
        );
        let test = test_command_with_password(Path::new("/tmp/a.7z"), Some("secret"));
        assert_eq!(
            test,
            vec![
                "t".to_owned(),
                "-psecret".to_owned(),
                "--".to_owned(),
                "/tmp/a.7z".to_owned()
            ]
        );
        assert_eq!(
            extract_command_with_password(Path::new("/tmp/a.7z"), &[], Path::new("/tmp/out"), None),
            extract_command(Path::new("/tmp/a.7z"), &[], Path::new("/tmp/out"))
        );
        assert_eq!(
            test_command_with_password(Path::new("/tmp/a.7z"), None),
            test_command(Path::new("/tmp/a.7z"))
        );
    }

    #[test]
    fn overwrite_modes_map_to_the_verified_ao_switches() {
        let cases = [
            (OverwriteMode::Overwrite, "-aoa"),
            (OverwriteMode::Skip, "-aos"),
            (OverwriteMode::RenameNew, "-aou"),
            (OverwriteMode::RenameExisting, "-aot"),
        ];
        for (mode, switch) in cases {
            let args = extract_command_with_overwrite(
                Path::new("/tmp/a.7z"),
                &["hello.txt".to_owned()],
                Path::new("/tmp/out"),
                Some(mode),
            );
            assert_eq!(
                args,
                vec![
                    "x".to_owned(),
                    "-spd".to_owned(),
                    switch.to_owned(),
                    "-o/tmp/out".to_owned(),
                    "--".to_owned(),
                    "/tmp/a.7z".to_owned(),
                    "hello.txt".to_owned()
                ]
            );
        }
    }

    #[test]
    fn overwrite_and_password_switches_are_placed_before_the_separator() {
        let args = extract_command_with_password_and_overwrite(
            Path::new("/tmp/a.7z"),
            &["hello.txt".to_owned()],
            Path::new("/tmp/out"),
            Some("secret"),
            Some(OverwriteMode::RenameNew),
        );
        assert_eq!(
            args,
            vec![
                "x".to_owned(),
                "-spd".to_owned(),
                "-aou".to_owned(),
                "-psecret".to_owned(),
                "-o/tmp/out".to_owned(),
                "--".to_owned(),
                "/tmp/a.7z".to_owned(),
                "hello.txt".to_owned()
            ]
        );
        assert_eq!(
            extract_command_with_overwrite(
                Path::new("/tmp/a.7z"),
                &[],
                Path::new("/tmp/out"),
                None
            ),
            extract_command(Path::new("/tmp/a.7z"), &[], Path::new("/tmp/out"))
        );
        assert_eq!(
            extract_command_with_password_and_overwrite(
                Path::new("/tmp/a.7z"),
                &[],
                Path::new("/tmp/out"),
                None,
                None
            ),
            extract_command(Path::new("/tmp/a.7z"), &[], Path::new("/tmp/out"))
        );
    }
}
