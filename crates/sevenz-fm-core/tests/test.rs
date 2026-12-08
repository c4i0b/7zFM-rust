use sevenz_fm_core::{StreamItem, sevenz_stream, test_archive};
use std::path::PathBuf;
use std::thread::sleep;
use std::time::{Duration, Instant};

fn fixture_archive() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/sample.7z")
}

fn collect_lines(stream: &mut sevenz_fm_core::SevenzStream, deadline: Duration) -> Vec<String> {
    let start = Instant::now();
    let mut lines = Vec::new();
    while start.elapsed() < deadline {
        match stream.try_recv() {
            Some(StreamItem::Line(line)) => lines.push(line),
            Some(StreamItem::Closed) => return lines,
            None => sleep(Duration::from_millis(10)),
        }
    }
    panic!("stream did not close within {deadline:?}");
}

#[test]
fn tests_fixture_archive_with_real_7zz() {
    test_archive(&fixture_archive()).expect("7zz t");
}

#[test]
fn test_archive_fails_on_a_missing_archive() {
    let missing = std::env::temp_dir().join("sevenz-fm-test-missing.7z");
    let error = test_archive(&missing).expect_err("7zz t on a missing archive must fail");
    assert!(!error.to_string().is_empty());
}

#[test]
fn streamed_list_yields_lines_until_closed() {
    let args = vec![
        "l".to_owned(),
        "-slt".to_owned(),
        fixture_archive().display().to_string(),
    ];
    let mut stream = sevenz_stream(&args).expect("spawn 7zz l");
    let lines = collect_lines(&mut stream, Duration::from_secs(10));
    stream.finish().expect("7zz l");
    assert!(
        lines.iter().any(|l| l == "Path = hello.txt"),
        "Path = hello.txt in {lines:?}"
    );
}

#[test]
fn cancel_terminates_a_running_7zz_deterministically() {
    let root = std::env::temp_dir().join("sevenz-fm-cancel-test");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create root");
    let input = root.join("slow.bin");
    let mut data = vec![0u8; 64 * 1024 * 1024];
    let mut state = 0x2545_f491_4f6c_dd1du64;
    for byte in &mut data {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        *byte = state as u8;
    }
    std::fs::write(&input, &data).expect("write slow input");
    let out = root.join("slow.7z");
    let args = vec![
        "a".to_owned(),
        "-t7z".to_owned(),
        "-mx9".to_owned(),
        out.display().to_string(),
        input.display().to_string(),
    ];
    let mut stream = sevenz_stream(&args).expect("spawn slow 7zz a");
    sleep(Duration::from_millis(300));
    assert!(
        !matches!(stream.try_recv(), Some(StreamItem::Closed)),
        "7zz must still be compressing before cancel"
    );
    let status = stream.cancel().expect("cancel 7zz");
    assert!(!status.success(), "killed 7zz must not report success");
    let start = Instant::now();
    let mut closed = false;
    while start.elapsed() < Duration::from_secs(5) {
        if matches!(stream.try_recv(), Some(StreamItem::Closed)) {
            closed = true;
            break;
        }
        sleep(Duration::from_millis(10));
    }
    assert!(closed, "stream must close after cancel");
    assert!(stream.finish().is_err());
}
