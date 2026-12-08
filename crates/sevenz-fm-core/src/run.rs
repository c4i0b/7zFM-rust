use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::Entry;
use crate::command::{
    add_command, benchmark_command, delete_command, extract_command, format_info_command,
    hash_command, list_command, rename_command, test_command_with_password,
    test_command_with_paths,
};
use crate::options::{
    AddOptions, BenchmarkOptions, ExtractOptions, HashOptions, validate_add_options,
};
use crate::parse::parse_slt;

fn find_binary_name<'a>(path_entries: &[PathBuf], candidates: &'a [&'a str]) -> Option<&'a str> {
    candidates
        .iter()
        .copied()
        .find(|candidate| path_entries.iter().any(|dir| dir.join(candidate).is_file()))
}

fn resolve_binary(
    override_value: Option<String>,
    path_entries: &[PathBuf],
    candidates: &[&str],
    fallback: &str,
) -> String {
    if let Some(value) = override_value {
        return value;
    }
    find_binary_name(path_entries, candidates)
        .unwrap_or(fallback)
        .to_owned()
}

pub fn sevenz_binary() -> String {
    let path_entries: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|value| std::env::split_paths(&value).collect())
        .unwrap_or_default();
    #[cfg(windows)]
    let candidates: &[&str] = &["7zz.exe", "7z.exe"];
    #[cfg(not(windows))]
    let candidates: &[&str] = &["7zz"];
    #[cfg(windows)]
    let fallback = "7zz.exe";
    #[cfg(not(windows))]
    let fallback = "7zz";
    resolve_binary(
        std::env::var("SEVENZ_FM_7ZZ").ok(),
        &path_entries,
        candidates,
        fallback,
    )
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

fn capture_sevenz(args: &[String]) -> std::io::Result<String> {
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
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn run_sevenz(args: &[String]) -> std::io::Result<()> {
    capture_sevenz(args)?;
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

pub fn list_archive(archive: &Path) -> std::io::Result<String> {
    list_archive_with_password(archive, None)
}

pub fn list_archive_with_password(
    archive: &Path,
    password: Option<&str>,
) -> std::io::Result<String> {
    capture_sevenz(&list_command(archive, password))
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

pub fn test_archive(archive: &Path) -> std::io::Result<()> {
    test_archive_with_password(archive, None)
}

pub fn test_archive_with_password(archive: &Path, password: Option<&str>) -> std::io::Result<()> {
    run_sevenz(&test_command_with_password(archive, password))
}

pub fn test_archive_entries(
    archive: &Path,
    paths: &[String],
    password: Option<&str>,
) -> std::io::Result<()> {
    run_sevenz(&test_command_with_paths(archive, paths, password))
}

pub fn extract(options: &ExtractOptions) -> std::io::Result<()> {
    run_sevenz(&extract_command(options))
}

pub fn add(options: &AddOptions) -> std::io::Result<()> {
    validate_add_options(options)?;
    run_sevenz(&add_command(options))
}

pub fn hash(options: &HashOptions) -> std::io::Result<String> {
    capture_sevenz(&hash_command(options))
}

pub fn delete_from_archive(archive: &Path, paths: &[String]) -> std::io::Result<()> {
    run_sevenz(&delete_command(archive, paths))
}

pub fn rename_in_archive(archive: &Path, pairs: &[(String, String)]) -> std::io::Result<()> {
    run_sevenz(&rename_command(archive, pairs))
}

pub fn benchmark(options: &BenchmarkOptions) -> std::io::Result<String> {
    capture_sevenz(&benchmark_command(options))
}

pub fn format_info() -> std::io::Result<String> {
    capture_sevenz(&format_info_command())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary_resolution_honors_the_override_before_any_path_probe() {
        assert_eq!(
            resolve_binary(
                Some("/custom/7zz".to_owned()),
                &[],
                &["7zz.exe", "7z.exe"],
                "7zz.exe"
            ),
            "/custom/7zz"
        );
    }

    #[test]
    fn binary_resolution_prefers_the_first_candidate_even_when_it_is_later_on_path() {
        let crate_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let workspace_dir = crate_dir.join("../..");
        assert_eq!(
            resolve_binary(
                None,
                &[crate_dir.clone(), workspace_dir.clone()],
                &["README.md", "Cargo.toml"],
                "fallback"
            ),
            "README.md"
        );
        assert_eq!(
            resolve_binary(
                None,
                &[crate_dir, workspace_dir],
                &["Cargo.toml", "README.md"],
                "fallback"
            ),
            "Cargo.toml"
        );
    }

    #[test]
    fn binary_resolution_without_override_or_match_returns_the_platform_fallback() {
        let missing = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("no-such-dir");
        assert_eq!(
            resolve_binary(None, &[missing], &["7zz.exe", "7z.exe"], "7zz.exe"),
            "7zz.exe"
        );
        assert_eq!(resolve_binary(None, &[], &["7zz"], "7zz"), "7zz");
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
}
