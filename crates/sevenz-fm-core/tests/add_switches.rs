mod common;

use sevenz_fm_core::{
    AddOptions, ExtractOptions, Format, Level, Method, list_archive, test_archive,
};
use std::fs;
use std::path::{Path, PathBuf};

fn tmp(name: &str) -> common::TempDir {
    common::TempDir::new(name)
}

fn compressible(path: &Path, lines: usize) {
    let mut content = String::new();
    for i in 0..lines {
        content.push_str(&format!(
            "the quick brown fox jumps over the lazy dog {i}\n"
        ));
    }
    fs::write(path, content).expect("write compressible fixture");
}

fn add_archive(root: &Path, archive: &str, paths: &[PathBuf], tweak: impl FnOnce(&mut AddOptions)) {
    let mut options = AddOptions {
        archive: root.join(archive).display().to_string(),
        paths: paths.iter().map(|p| p.display().to_string()).collect(),
        ..AddOptions::default()
    };
    tweak(&mut options);
    sevenz_fm_core::add(&options).expect("7zz add");
}

fn header_value(raw: &str, key: &str) -> String {
    let prefix = format!("{key} = ");
    let line = raw
        .lines()
        .find(|l| l.starts_with(&prefix))
        .unwrap_or_else(|| panic!("{key} in listing"));
    line[prefix.len()..].to_owned()
}

fn entry_method(raw: &str, path: &str) -> String {
    let marker = format!("Path = {path}");
    let mut in_block = false;
    for line in raw.lines() {
        if !in_block {
            if line.trim_end_matches('\r') == marker {
                in_block = true;
            }
        } else if line.trim().is_empty() {
            panic!("no Method in entry {path}");
        } else if let Some(value) = line.strip_prefix("Method = ") {
            return value.trim().to_owned();
        }
    }
    panic!("entry {path} not found in listing");
}

#[test]
fn format_switch_selects_the_real_archive_type_and_signature_parity_cli_sw_t() {
    let root = tmp("format");
    let src = root.join("big.txt");
    compressible(&src, 2000);
    add_archive(&root, "arc.7z", std::slice::from_ref(&src), |_| {});
    add_archive(&root, "arc.zip", &[src], |o| {
        o.format = Format::Zip;
    });

    let sevenz_raw = list_archive(&root.join("arc.7z")).expect("list 7z");
    let zip_raw = list_archive(&root.join("arc.zip")).expect("list zip");
    assert_eq!(header_value(&sevenz_raw, "Type"), "7z", "{sevenz_raw}");
    assert_eq!(header_value(&zip_raw, "Type"), "zip", "{zip_raw}");
    assert!(zip_raw.contains("Path = big.txt"), "{zip_raw}");

    let sevenz_sig = fs::read(root.join("arc.7z")).expect("read 7z");
    assert_eq!(&sevenz_sig[..6], &[0x37, 0x7a, 0xbc, 0xaf, 0x27, 0x1c][..]);
    let zip_sig = fs::read(root.join("arc.zip")).expect("read zip");
    assert_eq!(&zip_sig[..4], &[0x50, 0x4b, 0x03, 0x04][..]);
}

#[test]
fn zip_with_encrypt_filenames_fails_with_invalid_arg_and_creates_no_archive() {
    let root = tmp("zip-mhe");
    let src = root.join("big.txt");
    compressible(&src, 100);
    let result = sevenz_fm_core::add(&AddOptions {
        archive: root.join("mhe.zip").display().to_string(),
        paths: vec![src.display().to_string()],
        format: Format::Zip,
        password: Some("secret".to_owned()),
        encrypt_filenames: true,
        ..AddOptions::default()
    });
    let error = result.expect_err("7zz 26.06 rejects -mhe with -tzip");
    assert!(
        error.to_string().contains("E_INVALIDARG")
            || error.to_string().contains("The parameter is incorrect"),
        "{error}"
    );
    assert!(!root.join("mhe.zip").exists());
}

#[test]
fn zip_with_solid_fails_with_invalid_arg_and_creates_no_archive() {
    let root = tmp("zip-solid");
    let src = root.join("big.txt");
    compressible(&src, 100);
    let result = sevenz_fm_core::add(&AddOptions {
        archive: root.join("solid.zip").display().to_string(),
        paths: vec![src.display().to_string()],
        format: Format::Zip,
        solid: true,
        ..AddOptions::default()
    });
    let error = result.expect_err("7zz 26.06 rejects -ms=on with -tzip");
    assert!(
        error.to_string().contains("E_INVALIDARG")
            || error.to_string().contains("The parameter is incorrect"),
        "{error}"
    );
    assert!(!root.join("solid.zip").exists());
}

#[test]
fn zip_accepts_the_lzma_method() {
    let root = tmp("zip-lzma");
    let src = root.join("big.txt");
    compressible(&src, 2000);
    add_archive(&root, "lzma.zip", &[src], |o| {
        o.format = Format::Zip;
        o.method = Some(Method::Lzma);
    });
    let raw = list_archive(&root.join("lzma.zip")).expect("list zip");
    assert_eq!(header_value(&raw, "Type"), "zip");
    assert!(
        entry_method(&raw, "big.txt").starts_with("LZMA:"),
        "{}",
        entry_method(&raw, "big.txt")
    );
}

#[test]
fn delete_after_compression_removes_the_source_and_keeps_the_archive_readable() {
    let root = tmp("sdel");
    let src = root.join("gone.txt");
    fs::write(&src, "payload\n").expect("write source");
    add_archive(&root, "arc.7z", std::slice::from_ref(&src), |o| {
        o.delete_after = true;
    });
    assert!(!src.exists(), "7zz 26.06 -sdel removes the source");
    let raw = list_archive(&root.join("arc.7z")).expect("list archive");
    assert!(raw.contains("Path = gone.txt"), "{raw}");
    test_archive(&root.join("arc.7z")).expect("archive passes t");
}

#[test]
fn compress_shared_files_switch_is_accepted_and_produces_a_readable_archive() {
    let root = tmp("ssw");
    let src = root.join("shared.txt");
    compressible(&src, 100);
    add_archive(&root, "arc.7z", std::slice::from_ref(&src), |o| {
        o.compress_shared = true;
    });
    assert!(src.exists(), "-ssw does not remove the source");
    let raw = list_archive(&root.join("arc.7z")).expect("list archive");
    assert!(raw.contains("Path = shared.txt"), "{raw}");
    test_archive(&root.join("arc.7z")).expect("archive passes t");
}

#[test]
fn raw_method_parameters_change_the_real_dictionary_in_the_archive() {
    let root = tmp("parameters");
    let src = root.join("big.txt");
    compressible(&src, 2000);
    add_archive(&root, "default.7z", std::slice::from_ref(&src), |_| {});
    add_archive(&root, "override.7z", std::slice::from_ref(&src), |o| {
        o.parameters = Some("d=64k".to_owned());
    });
    let default = list_archive(&root.join("default.7z")).expect("list default");
    let override_raw = list_archive(&root.join("override.7z")).expect("list override");
    assert_eq!(entry_method(&default, "big.txt"), "LZMA2:96k");
    assert_eq!(entry_method(&override_raw, "big.txt"), "LZMA2:16");
}

#[test]
fn level_orders_archive_sizes_and_store_keeps_entries_uncompressed_parity_cli_sw_mx() {
    let root = tmp("level");
    let src = root.join("big.txt");
    compressible(&src, 20000);
    let levels = [
        (Level::Store, "store.7z"),
        (Level::Fastest, "fastest.7z"),
        (Level::Fast, "fast.7z"),
        (Level::Normal, "normal.7z"),
        (Level::Maximum, "maximum.7z"),
        (Level::Ultra, "ultra.7z"),
    ];
    let mut sizes = Vec::new();
    for (level, name) in levels {
        add_archive(&root, name, std::slice::from_ref(&src), |o| {
            o.level = level;
        });
        sizes.push(fs::metadata(root.join(name)).expect("stat").len());
    }
    let [store, fastest, _fast, normal, _maximum, ultra] = sizes[..] else {
        unreachable!("six levels were added")
    };
    assert!(store > fastest, "store {store} > fastest {fastest}");
    assert!(store > normal, "store {store} > normal {normal}");
    assert!(normal > ultra, "normal {normal} > ultra {ultra}");
    assert!(ultra < store, "ultra {ultra} < store {store}");

    let raw = list_archive(&root.join("store.7z")).expect("list store");
    assert_eq!(entry_method(&raw, "big.txt"), "Copy");
    let entry = sevenz_fm_core::list_entries(&root.join("store.7z"))
        .expect("list entries")
        .into_iter()
        .find(|e| e.path == "big.txt")
        .expect("big.txt entry");
    let original = fs::metadata(&src).expect("stat source").len();
    assert_eq!(entry.size, Some(original));
    assert_eq!(entry.packed_size, Some(original));
}

#[test]
fn method_switch_selects_lzma_or_lzma2_and_the_default_is_lzma2_parity_cli_sw_m() {
    let root = tmp("method");
    let src = root.join("big.txt");
    compressible(&src, 2000);
    add_archive(&root, "lzma.7z", std::slice::from_ref(&src), |o| {
        o.method = Some(Method::Lzma);
    });
    add_archive(&root, "lzma2.7z", std::slice::from_ref(&src), |o| {
        o.method = Some(Method::Lzma2);
    });
    add_archive(&root, "default.7z", &[src], |_| {});

    let lzma = list_archive(&root.join("lzma.7z")).expect("list lzma");
    assert!(
        entry_method(&lzma, "big.txt").starts_with("LZMA:"),
        "{}",
        entry_method(&lzma, "big.txt")
    );
    let lzma2 = list_archive(&root.join("lzma2.7z")).expect("list lzma2");
    assert!(
        entry_method(&lzma2, "big.txt").starts_with("LZMA2:"),
        "{}",
        entry_method(&lzma2, "big.txt")
    );
    let default = list_archive(&root.join("default.7z")).expect("list default");
    assert!(
        entry_method(&default, "big.txt").starts_with("LZMA2:"),
        "7zz 26.06 defaults to LZMA2: {}",
        entry_method(&default, "big.txt")
    );
}

#[test]
fn dictionary_size_is_visible_in_the_method_metadata() {
    let root = tmp("dict");
    let src = root.join("big.txt");
    compressible(&src, 160000);
    add_archive(&root, "d1.7z", std::slice::from_ref(&src), |o| {
        o.dict_mb = Some(1);
    });
    add_archive(&root, "d4.7z", &[src], |o| {
        o.dict_mb = Some(4);
    });

    let d1 = list_archive(&root.join("d1.7z")).expect("list d1");
    assert_eq!(entry_method(&d1, "big.txt"), "LZMA2:20", "{d1}");
    let d4 = list_archive(&root.join("d4.7z")).expect("list d4");
    assert_eq!(entry_method(&d4, "big.txt"), "LZMA2:22", "{d4}");
}

#[test]
fn threads_switch_is_accepted_and_the_archive_stays_valid_parity_cli_sw_mmt() {
    let root = tmp("threads");
    let src = root.join("big.txt");
    compressible(&src, 2000);
    add_archive(&root, "mmt.7z", &[src], |o| {
        o.threads = Some(4);
    });
    let entries = sevenz_fm_core::list_entries(&root.join("mmt.7z")).expect("list mmt");
    assert!(entries.iter().any(|e| e.path == "big.txt"));
    test_archive(&root.join("mmt.7z")).expect("test mmt");
}

#[test]
fn solid_switch_packs_many_files_into_a_single_block() {
    let root = tmp("solid");
    let src = root.join("src");
    fs::create_dir_all(&src).expect("create src");
    let paths: Vec<PathBuf> = (0..20)
        .map(|i| {
            let path = src.join(format!("f{i}.txt"));
            compressible(&path, 100);
            path
        })
        .collect();
    add_archive(&root, "solid.7z", &paths, |o| {
        o.solid = true;
    });
    let raw = list_archive(&root.join("solid.7z")).expect("list solid");
    assert_eq!(header_value(&raw, "Solid"), "+", "{raw}");
    assert_eq!(header_value(&raw, "Blocks"), "1", "{raw}");
}

#[test]
fn split_produces_numbered_parts_and_extracts_from_the_first_part_parity_cli_sw_v() {
    let root = tmp("split");
    let src = root.join("big.txt");
    compressible(&src, 40000);
    add_archive(&root, "arc.7z", std::slice::from_ref(&src), |o| {
        o.split = Some("10k".to_owned());
    });

    assert!(!root.join("arc.7z").exists(), "no unsplit base archive");
    let part1 = root.join("arc.7z.001");
    let part2 = root.join("arc.7z.002");
    let part3 = root.join("arc.7z.003");
    assert!(part1.exists(), "{part1:?}");
    assert!(part2.exists(), "{part2:?}");
    assert!(part3.exists(), "{part3:?}");
    assert_eq!(fs::metadata(&part1).expect("stat part1").len(), 10240);
    assert_eq!(fs::metadata(&part2).expect("stat part2").len(), 10240);

    let raw = list_archive(&part1).expect("list part1");
    assert_eq!(header_value(&raw, "Type"), "Split", "{raw}");

    let out = root.join("out");
    sevenz_fm_core::extract(&ExtractOptions {
        archive: part1.clone(),
        dest: out.clone(),
        ..ExtractOptions::default()
    })
    .expect("extract from first part");
    let extracted = fs::read_to_string(out.join("big.txt")).expect("read extracted");
    let original = fs::read_to_string(&src).expect("read original");
    assert_eq!(extracted, original);
}
