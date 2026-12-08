use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::Entry;
use crate::command::{add_command, extract_command, list_command, test_command_with_password};
use crate::options::{AddOptions, ExtractOptions, validate_add_options};
use crate::parse::parse_slt;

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

pub fn extract(options: &ExtractOptions) -> std::io::Result<()> {
    run_sevenz(&extract_command(options))
}

pub fn add(options: &AddOptions) -> std::io::Result<()> {
    validate_add_options(options)?;
    run_sevenz(&add_command(options))
}

#[cfg(test)]
mod tests {
    use super::*;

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
