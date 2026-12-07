use std::path::Path;
use std::process::Command;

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

pub fn sevenz_binary() -> String {
    std::env::var("SEVENZ_FM_7ZZ").unwrap_or_else(|_| "7zz".to_owned())
}

pub fn list_archive(archive: &Path) -> std::io::Result<String> {
    let output = Command::new(sevenz_binary())
        .arg("l")
        .arg("-slt")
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
        archive.display().to_string(),
        format!("-o{}", dest.display()),
    ];
    args.extend(paths.iter().cloned());
    args
}

pub fn extract(archive: &Path, paths: &[String], dest: &Path) -> std::io::Result<()> {
    let output = Command::new(sevenz_binary())
        .args(extract_command(archive, paths, dest))
        .output()?;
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

#[cfg(test)]
mod tests {
    use super::*;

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
                "/tmp/a.7z".to_owned(),
                "-o/tmp/out".to_owned(),
                "hello.txt".to_owned(),
                "dir".to_owned()
            ]
        );
    }
}
