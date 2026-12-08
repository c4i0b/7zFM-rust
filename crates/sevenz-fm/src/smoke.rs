use sevenz_fm_core::{AddOptions, ExtractOptions, add, extract, list_entries, test_archive};
use std::fs;
use std::io;
use std::ops::Deref;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static SEQUENCE: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "sevenz-fm-smoke-{label}-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("create unique smoke dir");
        Self(path)
    }
}

impl Deref for TempDir {
    type Target = PathBuf;

    fn deref(&self) -> &PathBuf {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn run() -> io::Result<()> {
    const PAYLOAD: &str = "7zFM-rust smoke payload\n";
    let root = TempDir::new("run");
    let source = root.join("payload.txt");
    fs::write(&source, PAYLOAD)?;
    let archive = root.join("smoke.7z");
    add(&AddOptions {
        archive: archive.display().to_string(),
        paths: vec![source.display().to_string()],
        ..AddOptions::default()
    })
    .map_err(|error| io::Error::other(format!("7zz add: {error}")))?;
    let entries =
        list_entries(&archive).map_err(|error| io::Error::other(format!("7zz list: {error}")))?;
    let entry = entries
        .iter()
        .find(|entry| entry.path == "payload.txt")
        .ok_or_else(|| {
            io::Error::other(format!("payload.txt missing from listing: {entries:?}"))
        })?;
    let dest = root.join("out");
    fs::create_dir_all(&dest)?;
    extract(&ExtractOptions {
        archive: archive.clone(),
        paths: vec![entry.path.clone()],
        dest: dest.clone(),
        ..ExtractOptions::default()
    })
    .map_err(|error| io::Error::other(format!("7zz extract: {error}")))?;
    test_archive(&archive).map_err(|error| io::Error::other(format!("7zz test: {error}")))?;
    let extracted = fs::read_to_string(dest.join(&entry.path))?;
    if extracted != PAYLOAD {
        return Err(io::Error::other(format!(
            "extracted content mismatch: expected {PAYLOAD:?}, got {extracted:?}"
        )));
    }
    Ok(())
}
