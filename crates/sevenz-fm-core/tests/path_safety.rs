use sevenz_fm_core::{AddOptions, ExtractOptions, OverwriteMode};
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

fn extract_options(archive: &Path, paths: &[&str], dest: &Path) -> ExtractOptions {
    ExtractOptions {
        archive: archive.to_path_buf(),
        paths: paths.iter().map(|path| (*path).to_owned()).collect(),
        dest: dest.to_path_buf(),
        ..ExtractOptions::default()
    }
}

fn tmp(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("sevenz-fm-path-{name}"));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create temp dir");
    root
}

fn write(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(path, content).expect("write file");
}

fn add_file(archive: &Path, dir: &Path, name: &str, content: &str) {
    let file = dir.join(name);
    write(&file, content);
    let status = Command::new(sevenz_fm_core::sevenz_binary())
        .arg("a")
        .arg(archive)
        .arg("--")
        .arg(&file)
        .current_dir(dir)
        .output()
        .expect("run 7zz add");
    assert!(
        status.status.success(),
        "add {name}: {}",
        String::from_utf8_lossy(&status.stderr)
    );
}

fn add_dir(archive: &Path, dir: &Path) {
    let status = Command::new(sevenz_fm_core::sevenz_binary())
        .arg("a")
        .arg(archive)
        .arg(".")
        .current_dir(dir)
        .output()
        .expect("run 7zz add dir");
    assert!(
        status.status.success(),
        "add dir: {}",
        String::from_utf8_lossy(&status.stderr)
    );
}

fn extracted_names(root: &Path) -> Vec<String> {
    let mut names = Vec::new();
    collect_files(root, root, &mut names);
    names.sort();
    names
}

fn collect_files(base: &Path, dir: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).expect("read dir") {
        let entry = entry.expect("entry");
        let path = entry.path();
        if path.is_dir() {
            collect_files(base, &path, out);
        } else {
            out.push(
                path.strip_prefix(base)
                    .expect("strip")
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
        }
    }
}

#[test]
fn extract_does_not_treat_dash_prefixed_entry_as_option() {
    let root = tmp("dash");
    let src = root.join("src");
    let archive = root.join("arc.7z");
    add_file(&archive, &src, "-aoa", "OWNED");
    add_file(&archive, &src, "safe.txt", "SAFE");
    let out = root.join("out");
    fs::create_dir_all(&out).expect("out");
    sevenz_fm_core::extract(&extract_options(&archive, &["-aoa"], &out)).expect("extract");
    assert_eq!(extracted_names(&out), vec!["-aoa".to_owned()]);
}

#[test]
fn extract_does_not_treat_at_prefixed_entry_as_listfile() {
    let root = tmp("at");
    let src = root.join("src");
    let archive = root.join("arc.7z");
    add_file(&archive, &src, "@list.txt", "OWNED");
    add_file(&archive, &src, "safe.txt", "SAFE");
    let out = root.join("out");
    fs::create_dir_all(&out).expect("out");
    sevenz_fm_core::extract(&extract_options(&archive, &["@list.txt"], &out)).expect("extract");
    assert_eq!(extracted_names(&out), vec!["@list.txt".to_owned()]);
}

#[test]
fn extract_does_not_expand_wildcards() {
    let root = tmp("wild");
    let src = root.join("src");
    let archive = root.join("arc.7z");
    add_file(&archive, &src, "*", "STAR");
    add_file(&archive, &src, "a?b", "Q");
    add_file(&archive, &src, "safe.txt", "SAFE");
    let out = root.join("out");
    fs::create_dir_all(&out).expect("out");
    sevenz_fm_core::extract(&extract_options(&archive, &["*"], &out)).expect("extract");
    assert_eq!(extracted_names(&out), vec!["*".to_owned()]);
}

#[test]
fn extract_does_not_treat_wildcard_metacharacters_as_patterns() {
    let root = tmp("qmark");
    let src = root.join("src");
    let archive = root.join("arc.7z");
    add_file(&archive, &src, "a?b", "Q");
    add_file(&archive, &src, "axb", "X");
    let out = root.join("out");
    fs::create_dir_all(&out).expect("out");
    sevenz_fm_core::extract(&extract_options(&archive, &["a?b"], &out)).expect("extract");
    assert_eq!(extracted_names(&out), vec!["a?b".to_owned()]);
}

fn relative_archive_roundtrip(name: &str, tag: &str) {
    let root = tmp(tag);
    let _cwd = in_temp_cwd(&root);
    write(Path::new("src/a.txt"), "ARCHIVED\n");
    sevenz_fm_core::add(&AddOptions {
        archive: name.to_owned(),
        paths: vec!["src/a.txt".to_owned()],
        ..AddOptions::default()
    })
    .expect("add through the builder into a relative archive");
    assert!(Path::new(name).exists(), "{name} must be created");

    let entries = sevenz_fm_core::list_entries(Path::new(name)).expect("list relative archive");
    assert!(
        entries.iter().any(|e| e.path == "src/a.txt"),
        "entry must be listed: {entries:?}"
    );

    let out = root.join("out");
    sevenz_fm_core::extract(&extract_options(Path::new(name), &["src/a.txt"], &out))
        .expect("extract from a relative archive");
    assert_eq!(
        fs::read_to_string(out.join("src/a.txt")).expect("read extracted"),
        "ARCHIVED\n"
    );

    sevenz_fm_core::test_archive(Path::new(name)).expect("test relative archive");
}

#[test]
fn a_relative_dash_named_archive_survives_add_list_extract_and_test() {
    relative_archive_roundtrip("-arc.7z", "relative-dash");
}

#[test]
fn a_relative_at_named_archive_survives_add_list_extract_and_test() {
    relative_archive_roundtrip("@arc.7z", "relative-at");
}

#[test]
fn adversarial_entry_names_extract_from_a_relative_dash_named_archive() {
    let root = tmp("relative-adversarial");
    let _cwd = in_temp_cwd(&root);
    let names = ["-aoa", "@list.txt", "*", "a?b"];
    for name in names {
        write(&Path::new("src").join(name), &format!("CONTENT-{name}\n"));
    }
    let paths: Vec<String> = names.iter().map(|n| format!("src/{n}")).collect();
    sevenz_fm_core::add(&AddOptions {
        archive: "-arc.7z".to_owned(),
        paths: paths.clone(),
        ..AddOptions::default()
    })
    .expect("add adversarial names into a relative archive");
    let entries = sevenz_fm_core::list_entries(Path::new("-arc.7z")).expect("list");
    for path in &paths {
        assert!(
            entries.iter().any(|e| e.path == *path),
            "{path} in {entries:?}"
        );
    }
    for (i, path) in paths.iter().enumerate() {
        let out = root.join(format!("out{i}"));
        fs::create_dir_all(&out).expect("out");
        sevenz_fm_core::extract(&ExtractOptions {
            paths: vec![path.clone()],
            ..extract_options(Path::new("-arc.7z"), &[], &out)
        })
        .expect("extract one adversarial entry");
        assert_eq!(extracted_names(&out), vec![path.clone()]);
        assert_eq!(
            fs::read_to_string(out.join(path)).expect("read extracted"),
            format!("CONTENT-{}\n", names[i])
        );
    }
}

#[test]
fn split_relative_dash_archive_produces_parts_and_extracts_from_the_first() {
    let root = tmp("relative-split");
    let _cwd = in_temp_cwd(&root);
    let mut content = String::new();
    for i in 0..40_000u32 {
        content.push_str(&format!("{:08x}\n", i.wrapping_mul(2_654_435_761)));
    }
    write(Path::new("big.txt"), &content);
    sevenz_fm_core::add(&AddOptions {
        archive: "-split.7z".to_owned(),
        paths: vec!["big.txt".to_owned()],
        split: Some("10k".to_owned()),
        ..AddOptions::default()
    })
    .expect("add split relative archive");
    assert!(!Path::new("-split.7z").exists(), "no unsplit base archive");
    let parts = ["-split.7z.001", "-split.7z.002", "-split.7z.003"];
    for part in &parts[..2] {
        assert!(Path::new(part).exists(), "{part}");
        assert_eq!(fs::metadata(part).expect("stat part").len(), 10_240);
    }
    let last = fs::metadata(parts[2]).expect("stat last part").len();
    assert!(last > 0 && last <= 10_240, "last part is {last} bytes");
    let out = root.join("out");
    sevenz_fm_core::extract(&extract_options(Path::new("-split.7z.001"), &[], &out))
        .expect("extract from the first part");
    assert_eq!(
        fs::read_to_string(out.join("big.txt")).expect("read extracted"),
        content
    );
}

#[test]
fn overwrite_variant_accepts_a_relative_dash_named_archive() {
    let root = tmp("relative-overwrite");
    let _cwd = in_temp_cwd(&root);
    write(Path::new("file.txt"), "NEW\n");
    sevenz_fm_core::add(&AddOptions {
        archive: "-arc.7z".to_owned(),
        paths: vec!["file.txt".to_owned()],
        ..AddOptions::default()
    })
    .expect("add relative archive");
    let out = root.join("out");
    fs::create_dir_all(&out).expect("out");
    fs::write(out.join("file.txt"), "OLD\n").expect("seed conflict");
    sevenz_fm_core::extract(&ExtractOptions {
        overwrite: Some(OverwriteMode::Overwrite),
        ..extract_options(Path::new("-arc.7z"), &["file.txt"], &out)
    })
    .expect("extract with -aoa from a relative archive");
    assert_eq!(
        fs::read_to_string(out.join("file.txt")).expect("read extracted"),
        "NEW\n"
    );
}

#[test]
fn password_and_password_overwrite_variants_accept_a_relative_dash_named_archive() {
    let root = tmp("relative-password");
    let _cwd = in_temp_cwd(&root);
    write(Path::new("file.txt"), "SECRET\n");
    sevenz_fm_core::add(&AddOptions {
        archive: "-enc.7z".to_owned(),
        paths: vec!["file.txt".to_owned()],
        password: Some("secret".to_owned()),
        encrypt_filenames: true,
        ..AddOptions::default()
    })
    .expect("add encrypted relative archive");
    let entries = sevenz_fm_core::list_entries_with_password(Path::new("-enc.7z"), Some("secret"))
        .expect("list encrypted relative archive");
    assert!(
        entries.iter().any(|e| e.path == "file.txt"),
        "entry must be listed: {entries:?}"
    );
    sevenz_fm_core::test_archive_with_password(Path::new("-enc.7z"), Some("secret"))
        .expect("test encrypted relative archive");

    let out = root.join("out");
    sevenz_fm_core::extract(&ExtractOptions {
        password: Some("secret".to_owned()),
        ..extract_options(Path::new("-enc.7z"), &["file.txt"], &out)
    })
    .expect("extract with password from a relative archive");
    assert_eq!(
        fs::read_to_string(out.join("file.txt")).expect("read extracted"),
        "SECRET\n"
    );

    let retry = root.join("retry");
    fs::create_dir_all(&retry).expect("retry dir");
    fs::write(retry.join("file.txt"), "OLD\n").expect("seed conflict");
    sevenz_fm_core::extract(&ExtractOptions {
        password: Some("secret".to_owned()),
        overwrite: Some(OverwriteMode::Overwrite),
        ..extract_options(Path::new("-enc.7z"), &["file.txt"], &retry)
    })
    .expect("extract with password and -aoa from a relative archive");
    assert_eq!(
        fs::read_to_string(retry.join("file.txt")).expect("read extracted"),
        "SECRET\n"
    );
}

#[test]
fn extract_keeps_space_names_and_directory_children() {
    let root = tmp("dir");
    let src = root.join("src");
    fs::create_dir_all(src.join("dir/sub")).expect("dir");
    write(&src.join("dir/sub/file.txt"), "CHILD");
    write(&src.join("space name.txt"), "SPACE");
    let archive = root.join("arc.7z");
    add_dir(&archive, &src);
    let out = root.join("out");
    fs::create_dir_all(&out).expect("out");
    sevenz_fm_core::extract(&extract_options(&archive, &["dir", "space name.txt"], &out))
        .expect("extract");
    assert_eq!(
        extracted_names(&out),
        vec!["dir/sub/file.txt".to_owned(), "space name.txt".to_owned()]
    );
}
