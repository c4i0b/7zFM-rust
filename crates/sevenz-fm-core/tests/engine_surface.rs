mod common;

use sevenz_fm_core::{
    AddOptions, BenchmarkOptions, ExtractOptions, HashAlgorithm, HashOptions, benchmark,
    delete_from_archive, extract, format_info, hash, list_entries, rename_in_archive,
    sevenz_binary,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

static CWD_LOCK: Mutex<()> = Mutex::new(());

struct CwdGuard(PathBuf);

impl Drop for CwdGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.0);
    }
}

fn in_temp_cwd(root: &Path) -> (std::sync::MutexGuard<'static, ()>, CwdGuard) {
    let lock = CWD_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous = std::env::current_dir().expect("current dir");
    let guard = CwdGuard(previous);
    std::env::set_current_dir(root).expect("cd into temp dir");
    (lock, guard)
}

fn tmp(name: &str) -> common::TempDir {
    common::TempDir::new(name)
}

fn hash_of(algorithm: HashAlgorithm, file: &Path) -> String {
    hash(&HashOptions {
        algorithm,
        paths: vec![file.display().to_string()],
    })
    .expect("7zz hash")
}

fn digest_line(output: &str, label: &str) -> String {
    let line = output
        .lines()
        .find(|line| {
            line.split_once(" for data:")
                .is_some_and(|(name, _)| name.trim() == label)
        })
        .unwrap_or_else(|| panic!("{label} digest in {output}"));
    line.split_once(" for data:")
        .expect("digest separator")
        .1
        .trim()
        .to_owned()
}

fn is_hex(value: &str, len: usize) -> bool {
    value.len() == len && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn make_archive(root: &Path, archive: &str, entries: &[(&str, &str)]) {
    for (name, content) in entries {
        fs::write(root.join(name), content).expect("write member source");
    }
    let options = AddOptions {
        archive: root.join(archive).display().to_string(),
        paths: entries
            .iter()
            .map(|(name, _)| root.join(name).display().to_string())
            .collect(),
        ..AddOptions::default()
    };
    sevenz_fm_core::add(&options).expect("7zz add");
}

fn extracted_text(archive: &Path, member: &str, dest: &Path) -> String {
    extract(&ExtractOptions {
        archive: archive.to_path_buf(),
        paths: vec![member.to_owned()],
        dest: dest.to_path_buf(),
        ..ExtractOptions::default()
    })
    .expect("7zz extract member");
    fs::read_to_string(dest.join(member)).expect("read extracted member")
}

#[test]
fn hash_command_returns_crc32_and_crc64_for_real_file_contents_parity_cli_h_parity_m_crc_parity_m_crc32_parity_m_crc64()
 {
    let root = tmp("hash-crc");
    let file = root.join("data.txt");
    let content = "one\n";
    fs::write(&file, content).expect("write hash source");

    let crc32_output = hash_of(HashAlgorithm::Crc32, &file);
    let crc32_digest = digest_line(&crc32_output, "CRC32");
    assert_eq!(crc32_digest, format!("{:08X}", crc32(content.as_bytes())));
    let crc64_output = hash_of(HashAlgorithm::Crc64, &file);
    assert!(
        is_hex(&digest_line(&crc64_output, "CRC64"), 16),
        "{crc64_output}"
    );
}

#[test]
fn hash_command_returns_distinct_sha_md5_xxh64_and_blake2_digests_for_different_files_parity_m_md5_parity_m_sha1_parity_m_sha256_parity_m_sha384_parity_m_sha512_parity_m_sha3_256_parity_m_xxh64_parity_m_blake2sp()
 {
    let root = tmp("hash-algorithms");
    let first = root.join("first.txt");
    let second = root.join("second.txt");
    fs::write(&first, "first file\n").expect("write first file");
    fs::write(&second, "second file\n").expect("write second file");
    let cases = [
        (HashAlgorithm::Md5, "MD5", 32),
        (HashAlgorithm::Sha1, "SHA1", 40),
        (HashAlgorithm::Sha256, "SHA256", 64),
        (HashAlgorithm::Sha384, "SHA384", 96),
        (HashAlgorithm::Sha512, "SHA512", 128),
        (HashAlgorithm::Sha3_256, "SHA3-256", 64),
        (HashAlgorithm::Xxh64, "XXH64", 16),
        (HashAlgorithm::Blake2Sp, "BLAKE2sp", 64),
    ];
    for (algorithm, label, length) in cases {
        let first_output = hash_of(algorithm, &first);
        let second_output = hash_of(algorithm, &second);
        let first_digest = digest_line(&first_output, label);
        let second_digest = digest_line(&second_output, label);
        assert!(is_hex(&first_digest, length), "{first_output}");
        assert!(is_hex(&second_digest, length), "{second_output}");
        assert_ne!(
            first_digest, second_digest,
            "{label} must hash file contents"
        );
    }
}

#[test]
fn hash_all_switch_reports_every_supported_algorithm_for_a_real_file_parity_m_hash_all() {
    let root = tmp("hash-all");
    let file = root.join("data.txt");
    fs::write(&file, "all hashes\n").expect("write hash source");
    let output = hash_of(HashAlgorithm::All, &file);
    for (label, length) in [
        ("CRC32", 8),
        ("CRC64", 16),
        ("SHA256", 64),
        ("SHA1", 40),
        ("BLAKE2sp", 64),
        ("MD5", 32),
        ("XXH64", 16),
        ("SHA384", 96),
        ("SHA512", 128),
        ("SHA3-256", 64),
    ] {
        assert!(
            is_hex(&digest_line(&output, label), length),
            "{label} in {output}"
        );
    }
}

#[test]
fn delete_command_removes_only_the_named_member_and_keeps_the_rest_readable_parity_cli_d() {
    let root = tmp("delete-member");
    let archive = root.join("arc.7z");
    make_archive(
        &root,
        "arc.7z",
        &[("gone.txt", "GONE\n"), ("kept.txt", "KEPT\n")],
    );
    delete_from_archive(&archive, &["gone.txt".to_owned()]).expect("7zz delete");
    let entries = list_entries(&archive).expect("list after delete");
    assert!(!entries.iter().any(|entry| entry.path == "gone.txt"));
    assert!(entries.iter().any(|entry| entry.path == "kept.txt"));
    assert_eq!(
        extracted_text(&archive, "kept.txt", &root.join("out")),
        "KEPT\n"
    );
}

#[test]
fn rename_command_changes_the_member_name_and_preserves_its_content_parity_cli_rn() {
    let root = tmp("rename-member");
    let archive = root.join("arc.7z");
    make_archive(&root, "arc.7z", &[("before.txt", "CONTENT\n")]);
    rename_in_archive(
        &archive,
        &[("before.txt".to_owned(), "after.txt".to_owned())],
    )
    .expect("7zz rename");
    let entries = list_entries(&archive).expect("list after rename");
    assert!(!entries.iter().any(|entry| entry.path == "before.txt"));
    assert!(entries.iter().any(|entry| entry.path == "after.txt"));
    assert_eq!(
        extracted_text(&archive, "after.txt", &root.join("out")),
        "CONTENT\n"
    );
}

#[test]
fn benchmark_command_reports_compression_and_decompression_ratings_parity_cli_b_parity_m_benchmark()
{
    let output = benchmark(&BenchmarkOptions {
        iterations: Some(1),
        threads: Some(1),
        dict_mb: Some(1),
        time_ms: Some(1),
    })
    .expect("7zz benchmark");
    assert!(output.contains("mt=1 d=1m time=1"), "{output}");
    assert!(output.contains("Compressing"), "{output}");
    assert!(output.contains("Decompressing"), "{output}");
    assert!(output.contains("Avr:"), "{output}");
    assert!(output.contains("Tot:"), "{output}");
}

#[test]
fn format_info_command_lists_supported_archive_formats_parity_cli_i() {
    let output = format_info().expect("7zz format info");
    assert!(output.contains("Formats:"), "{output}");
    assert!(output.contains("7z       7z"), "{output}");
    assert!(output.contains("Zip"), "{output}");
}

#[test]
fn archive_editing_and_hash_commands_keep_dash_named_archives_and_members_behind_the_separator() {
    let root = tmp("dash-engine-surface");
    let (_lock, _cwd) = in_temp_cwd(&root);
    fs::write("-old.txt", "OLD\n").expect("write first member");
    fs::write("keep.txt", "KEEP\n").expect("write second member");
    fs::write("hash.txt", "HASH\n").expect("write hash source");
    let status = Command::new(sevenz_binary())
        .args(["a", "-spd", "--", "-arc.7z", "-old.txt", "keep.txt"])
        .output()
        .expect("run 7zz add");
    assert!(
        status.status.success(),
        "add dash archive: {}",
        String::from_utf8_lossy(&status.stderr)
    );

    let entries = list_entries(Path::new("-arc.7z")).expect("list dash archive");
    assert!(entries.iter().any(|entry| entry.path == "-old.txt"));
    assert!(entries.iter().any(|entry| entry.path == "keep.txt"));

    let hash_output = hash_of(HashAlgorithm::Crc32, Path::new("hash.txt"));
    assert!(
        is_hex(&digest_line(&hash_output, "CRC32"), 8),
        "{hash_output}"
    );

    rename_in_archive(
        Path::new("-arc.7z"),
        &[("-old.txt".to_owned(), "-new.txt".to_owned())],
    )
    .expect("rename dash member");
    delete_from_archive(Path::new("-arc.7z"), &["keep.txt".to_owned()])
        .expect("delete dash archive member");
    let entries = list_entries(Path::new("-arc.7z")).expect("list edited dash archive");
    assert!(entries.iter().any(|entry| entry.path == "-new.txt"));
    assert!(!entries.iter().any(|entry| entry.path == "keep.txt"));
}
