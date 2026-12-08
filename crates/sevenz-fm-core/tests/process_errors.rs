use sevenz_fm_core::{AddOptions, ExtractOptions, StreamItem, UpdateMode};
use std::fs;
use std::path::{Path, PathBuf};

const PASSWORD: &str = "open-sesame";
const WRONG_PASSWORD: &str = "not-the-password";

fn tmp(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("sevenz-fm-errs-{name}"));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create temp dir");
    root
}

fn extract_options(archive: &Path, dest: &Path, password: Option<&str>) -> ExtractOptions {
    ExtractOptions {
        archive: archive.to_path_buf(),
        dest: dest.to_path_buf(),
        password: password.map(str::to_owned),
        ..ExtractOptions::default()
    }
}

fn encrypted_archive(root: &Path) -> PathBuf {
    let src = root.join("src");
    fs::create_dir_all(&src).expect("src dir");
    fs::write(src.join("file.txt"), "secret content").expect("write file");
    let archive = root.join("enc.7z");
    sevenz_fm_core::add(&AddOptions {
        archive: archive.display().to_string(),
        paths: vec![src.display().to_string()],
        password: Some(PASSWORD.to_owned()),
        encrypt_filenames: true,
        update: UpdateMode::AddAndReplace,
        ..AddOptions::default()
    })
    .expect("create header-encrypted archive");
    archive
}

fn streamed(args: &[String]) -> (Vec<String>, std::io::Result<()>) {
    let mut stream = sevenz_fm_core::sevenz_stream(args).expect("spawn 7zz");
    let mut lines = Vec::new();
    loop {
        match stream.try_recv() {
            Some(StreamItem::Line(line)) => lines.push(line),
            Some(StreamItem::Closed) => break,
            None => std::thread::sleep(std::time::Duration::from_millis(5)),
        }
    }
    let result = stream.finish();
    (lines, result)
}

fn find_named(dir: &Path, name: &str) -> Option<PathBuf> {
    for entry in fs::read_dir(dir).ok()? {
        let entry = entry.ok()?;
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_named(&path, name) {
                return Some(found);
            }
        } else if path.file_name().and_then(|n| n.to_str()) == Some(name) {
            return Some(path);
        }
    }
    None
}

#[test]
fn streaming_an_encrypted_extract_maps_none_wrong_and_right_passwords() {
    let root = tmp("stream-password");
    let archive = encrypted_archive(&root);

    let none = root.join("none");
    let (lines, result) = streamed(&sevenz_fm_core::extract_command(&extract_options(
        &archive, &none, None,
    )));
    let text = result.expect_err("no password must fail").to_string();
    assert!(
        text.to_lowercase().contains("password required"),
        "the streaming runner must map the prompt: {text}"
    );
    assert!(
        lines.iter().any(|line| line.contains("Enter password")),
        "the 7zz prompt must arrive as a streamed line: {lines:?}"
    );

    let wrong = root.join("wrong");
    let (lines, result) = streamed(&sevenz_fm_core::extract_command(&extract_options(
        &archive,
        &wrong,
        Some(WRONG_PASSWORD),
    )));
    let text = result.expect_err("wrong password must fail").to_string();
    assert!(
        text.contains("Wrong password?"),
        "the 7zz message must survive the streaming mapping: {text}"
    );
    assert!(
        text.to_lowercase().contains("wrong password"),
        "the failure must be classified as a wrong password: {text}"
    );
    let visible = format!("{}\n{}", text, lines.join("\n"));
    assert!(
        !visible.contains(WRONG_PASSWORD),
        "the submitted password must never be echoed: {visible}"
    );
    assert!(
        find_named(&wrong, "file.txt").is_none(),
        "a wrong password must not write decrypted contents"
    );

    let right = root.join("right");
    let (_, result) = streamed(&sevenz_fm_core::extract_command(&extract_options(
        &archive,
        &right,
        Some(PASSWORD),
    )));
    result.expect("right password must extract");
    let extracted = find_named(&right, "file.txt").expect("extracted file");
    assert_eq!(
        fs::read_to_string(extracted).expect("read extracted file"),
        "secret content"
    );
}
