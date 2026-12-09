mod common;

use sevenz_fm_core::{
    AddOptions, Level, StreamItem, add, list_command, sevenz_stream, test_archive,
    test_archive_entries,
};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

#[cfg(not(windows))]
fn star_member(root: &Path) -> Option<String> {
    let star = root.join("star*.txt");
    std::fs::write(&star, b"STARDATA").expect("write wildcard-named member");
    Some(star.display().to_string())
}

#[cfg(windows)]
fn star_member(_root: &Path) -> Option<String> {
    None
}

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
fn tests_fixture_archive_with_real_7zz_parity_cli_t_parity_tb_test() {
    test_archive(&fixture_archive()).expect("7zz t");
}

#[test]
fn test_entries_with_real_7zz_selects_only_the_named_members_parity_cli_t() {
    let root = common::TempDir::new("test-entries");
    let good = root.join("good.txt");
    let bad = root.join("bad.txt");
    let dash = root.join("-dash.txt");
    let star = star_member(root.as_path());
    std::fs::write(&good, b"GOODCONTENT").expect("write good member");
    std::fs::write(&bad, b"BADCONTENTX").expect("write bad member");
    std::fs::write(&dash, b"DASHCONTENT").expect("write dash member");
    let archive = root.join("arc.7z");
    let mut members = vec![
        good.display().to_string(),
        bad.display().to_string(),
        dash.display().to_string(),
    ];
    members.extend(star.clone());
    add(&AddOptions {
        archive: archive.display().to_string(),
        paths: members,
        level: Level::Store,
        ..AddOptions::default()
    })
    .expect("7zz a");
    let mut bytes = std::fs::read(&archive).expect("read archive");
    let offset = bytes
        .windows(b"BADCONTENTX".len())
        .position(|window| window == b"BADCONTENTX")
        .expect("stored bad member");
    bytes[offset..offset + b"BADCONTENTX".len()].copy_from_slice(b"XXXXXXXXXXX");
    std::fs::write(&archive, bytes).expect("corrupt bad member");

    test_archive_entries(&archive, &["good.txt".to_owned()], None).expect("good member passes");
    test_archive_entries(&archive, &["-dash.txt".to_owned()], None)
        .expect("a dash-named member must pass after the separator");
    if let Some(name) = star {
        test_archive_entries(&archive, &[name], None)
            .expect("a wildcard-named member must be literal with -spd");
    }
    assert!(
        test_archive_entries(&archive, &["bad.txt".to_owned()], None).is_err(),
        "a corrupted named member must fail"
    );
    assert!(
        test_archive_entries(
            &archive,
            &["good.txt".to_owned(), "bad.txt".to_owned()],
            None
        )
        .is_err(),
        "the corrupted member must fail when named with a good one"
    );
    assert!(
        test_archive(&archive).is_err(),
        "the whole archive must fail with a corrupted member"
    );
}

#[test]
fn test_archive_fails_on_a_missing_archive() {
    let missing = common::TempDir::new("missing").join("missing.7z");
    let error = test_archive(&missing).expect_err("7zz t on a missing archive must fail");
    assert!(!error.to_string().is_empty());
}

#[test]
fn streamed_list_yields_lines_until_closed() {
    let args = list_command(&fixture_archive(), None);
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
    let root = common::TempDir::new("cancel");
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
