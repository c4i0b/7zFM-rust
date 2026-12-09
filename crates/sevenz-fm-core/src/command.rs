use std::path::Path;

use crate::options::{
    AddOptions, BenchmarkOptions, ExtractOptions, Format, HashOptions, Level, Method,
    OverwriteMode, PathMode, UpdateMode,
};

fn push_password(args: &mut Vec<String>, password: Option<&str>) {
    if let Some(password) = password {
        args.push(format!("-p{password}"));
    }
}

fn format_switch(format: Format) -> &'static str {
    match format {
        Format::SevenZ => "-t7z",
        Format::Zip => "-tzip",
    }
}

fn level_switch(level: Level) -> &'static str {
    match level {
        Level::Store => "-mx0",
        Level::Fastest => "-mx1",
        Level::Fast => "-mx3",
        Level::Normal => "-mx5",
        Level::Maximum => "-mx7",
        Level::Ultra => "-mx9",
    }
}

fn method_name(method: Method) -> &'static str {
    match method {
        Method::Lzma2 => "lzma2",
        Method::Lzma => "lzma",
    }
}

fn update_switch(mode: UpdateMode) -> Option<&'static str> {
    match mode {
        UpdateMode::AddAndReplace => None,
        UpdateMode::UpdateAndAdd => Some("-up1q1r2x1y2z1w2"),
        UpdateMode::FreshenExisting => Some("-up1q1r0x1y2z1w2"),
        UpdateMode::Synchronize => Some("-up1q0r2x1y2z1w2"),
    }
}

fn overwrite_switch(mode: OverwriteMode) -> &'static str {
    match mode {
        OverwriteMode::Overwrite => "-aoa",
        OverwriteMode::Skip => "-aos",
        OverwriteMode::RenameNew => "-aou",
        OverwriteMode::RenameExisting => "-aot",
    }
}

pub fn add_command(options: &AddOptions) -> Vec<String> {
    let mut args = vec![
        "a".to_owned(),
        "-spd".to_owned(),
        format_switch(options.format).to_owned(),
        level_switch(options.level).to_owned(),
    ];
    if let Some(method) = options.method {
        args.push(format!("-m0={}", method_name(method)));
    }
    if let Some(dict) = options.dict_mb {
        args.push(format!("-md={dict}m"));
    }
    if let Some(threads) = options.threads {
        args.push(format!("-mmt={threads}"));
    }
    if let Some(switch) = update_switch(options.update) {
        args.push(switch.to_owned());
    }
    push_password(&mut args, options.password.as_deref());
    if options.encrypt_filenames {
        args.push("-mhe".to_owned());
    }
    if options.solid {
        args.push("-ms=on".to_owned());
    }
    if let Some(split) = &options.split {
        args.push(format!("-v{split}"));
    }
    if options.compress_shared {
        args.push("-ssw".to_owned());
    }
    if options.delete_after {
        args.push("-sdel".to_owned());
    }
    if let Some(parameters) = &options.parameters {
        args.push(format!("-m{parameters}"));
    }
    args.push("--".to_owned());
    args.push(options.archive.clone());
    args.extend(options.paths.iter().cloned());
    args
}

pub fn list_command(archive: &Path, password: Option<&str>) -> Vec<String> {
    let mut args = vec!["l".to_owned(), "-slt".to_owned(), "-sccUTF-8".to_owned()];
    push_password(&mut args, password);
    args.push("--".to_owned());
    args.push(archive.display().to_string());
    args
}

pub fn test_command(archive: &Path) -> Vec<String> {
    test_command_with_password(archive, None)
}

pub fn test_command_with_password(archive: &Path, password: Option<&str>) -> Vec<String> {
    test_command_with_paths(archive, &[], password)
}

pub fn test_command_with_paths(
    archive: &Path,
    paths: &[String],
    password: Option<&str>,
) -> Vec<String> {
    let mut args = vec!["t".to_owned()];
    push_password(&mut args, password);
    if !paths.is_empty() {
        args.push("-spd".to_owned());
    }
    args.push("--".to_owned());
    args.push(archive.display().to_string());
    args.extend(paths.iter().cloned());
    args
}

pub fn extract_command(options: &ExtractOptions) -> Vec<String> {
    let verb = match options.path_mode {
        PathMode::Full => "x",
        PathMode::NoPaths => "e",
    };
    let mut args = vec![verb.to_owned(), "-spd".to_owned()];
    if let Some(overwrite) = options.overwrite {
        args.push(overwrite_switch(overwrite).to_owned());
    }
    if options.eliminate_dup && options.path_mode == PathMode::Full {
        args.push("-spe".to_owned());
    }
    push_password(&mut args, options.password.as_deref());
    args.push(format!("-o{}", options.dest.display()));
    args.push("--".to_owned());
    args.push(options.archive.display().to_string());
    args.extend(options.paths.iter().cloned());
    args
}

pub fn hash_command(options: &HashOptions) -> Vec<String> {
    let mut args = vec![
        "h".to_owned(),
        options.algorithm.switch().to_owned(),
        "-spd".to_owned(),
        "--".to_owned(),
    ];
    args.extend(options.paths.iter().cloned());
    args
}

pub fn delete_command(archive: &Path, paths: &[String]) -> Vec<String> {
    let mut args = vec!["d".to_owned(), "-spd".to_owned(), "--".to_owned()];
    args.push(archive.display().to_string());
    args.extend(paths.iter().cloned());
    args
}

pub fn rename_command(archive: &Path, pairs: &[(String, String)]) -> Vec<String> {
    let mut args = vec!["rn".to_owned(), "-spd".to_owned(), "--".to_owned()];
    args.push(archive.display().to_string());
    for (old, new) in pairs {
        args.push(old.clone());
        args.push(new.clone());
    }
    args
}

pub fn benchmark_command(options: &BenchmarkOptions) -> Vec<String> {
    let mut args = vec!["b".to_owned()];
    if let Some(threads) = options.threads {
        args.push(format!("-mmt={threads}"));
    }
    if let Some(dict_mb) = options.dict_mb {
        args.push(format!("-md={dict_mb}m"));
    }
    if let Some(time_ms) = options.time_ms {
        args.push(format!("-mtime={time_ms}"));
    }
    args.push("--".to_owned());
    if let Some(iterations) = options.iterations {
        args.push(iterations.to_string());
    }
    args
}

pub fn format_info_command() -> Vec<String> {
    vec!["i".to_owned()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn add_opts() -> AddOptions {
        AddOptions {
            archive: "/tmp/out.7z".to_owned(),
            paths: vec!["a.txt".to_owned(), "b_dir".to_owned()],
            ..AddOptions::default()
        }
    }

    fn extract_opts(archive: &str, paths: &[&str], dest: &str) -> ExtractOptions {
        ExtractOptions {
            archive: PathBuf::from(archive),
            paths: paths.iter().map(|path| (*path).to_owned()).collect(),
            dest: PathBuf::from(dest),
            ..ExtractOptions::default()
        }
    }

    #[test]
    fn add_command_defaults_to_7z_normal_add_and_replace() {
        let args = add_command(&add_opts());
        assert_eq!(
            args,
            vec![
                "a".to_owned(),
                "-spd".to_owned(),
                "-t7z".to_owned(),
                "-mx5".to_owned(),
                "--".to_owned(),
                "/tmp/out.7z".to_owned(),
                "a.txt".to_owned(),
                "b_dir".to_owned()
            ]
        );
    }

    #[test]
    fn add_command_zip_format_has_no_level_and_defaults() {
        let args = add_command(&AddOptions {
            format: Format::Zip,
            ..add_opts()
        });
        assert_eq!(
            args,
            vec![
                "a".to_owned(),
                "-spd".to_owned(),
                "-tzip".to_owned(),
                "-mx5".to_owned(),
                "--".to_owned(),
                "/tmp/out.7z".to_owned(),
                "a.txt".to_owned(),
                "b_dir".to_owned()
            ]
        );
    }

    #[test]
    fn add_command_maps_compression_levels() {
        let cases = [
            (Level::Store, "-mx0"),
            (Level::Fastest, "-mx1"),
            (Level::Fast, "-mx3"),
            (Level::Normal, "-mx5"),
            (Level::Maximum, "-mx7"),
            (Level::Ultra, "-mx9"),
        ];
        for (level, expected) in cases {
            let args = add_command(&AddOptions {
                level,
                ..add_opts()
            });
            assert!(
                args.contains(&expected.to_owned()),
                "{expected} in {args:?}"
            );
        }
    }

    #[test]
    fn add_command_maps_update_modes() {
        let cases = [
            (UpdateMode::AddAndReplace, vec![] as Vec<&str>),
            (UpdateMode::UpdateAndAdd, vec!["-up1q1r2x1y2z1w2"]),
            (UpdateMode::FreshenExisting, vec!["-up1q1r0x1y2z1w2"]),
            (UpdateMode::Synchronize, vec!["-up1q0r2x1y2z1w2"]),
        ];
        for (mode, switches) in cases {
            let args = add_command(&AddOptions {
                update: mode,
                ..add_opts()
            });
            for switch in switches {
                assert!(args.contains(&switch.to_owned()), "{switch} in {args:?}");
            }
        }
    }

    #[test]
    fn add_command_emits_every_optional_switch_when_set() {
        let args = add_command(&AddOptions {
            level: Level::Ultra,
            method: Some(Method::Lzma),
            dict_mb: Some(64),
            threads: Some(4),
            update: UpdateMode::Synchronize,
            password: Some("secret".to_owned()),
            encrypt_filenames: true,
            solid: true,
            split: Some("100m".to_owned()),
            ..add_opts()
        });
        assert_eq!(
            args,
            vec![
                "a".to_owned(),
                "-spd".to_owned(),
                "-t7z".to_owned(),
                "-mx9".to_owned(),
                "-m0=lzma".to_owned(),
                "-md=64m".to_owned(),
                "-mmt=4".to_owned(),
                "-up1q0r2x1y2z1w2".to_owned(),
                "-psecret".to_owned(),
                "-mhe".to_owned(),
                "-ms=on".to_owned(),
                "-v100m".to_owned(),
                "--".to_owned(),
                "/tmp/out.7z".to_owned(),
                "a.txt".to_owned(),
                "b_dir".to_owned()
            ]
        );
    }

    #[test]
    fn builders_keep_windows_shaped_paths_behind_the_separator_and_preserve_backslashes() {
        let archive = "C:\\out\\arc.7z";
        let paths = vec!["C:\\src\\a.txt".to_owned()];
        let add = add_command(&AddOptions {
            archive: archive.to_owned(),
            paths: paths.clone(),
            ..add_opts()
        });
        assert_eq!(
            add,
            vec![
                "a".to_owned(),
                "-spd".to_owned(),
                "-t7z".to_owned(),
                "-mx5".to_owned(),
                "--".to_owned(),
                archive.to_owned(),
                "C:\\src\\a.txt".to_owned()
            ]
        );
        let extract = extract_command(&ExtractOptions {
            archive: PathBuf::from(archive),
            paths,
            dest: PathBuf::from("C:\\out"),
            ..ExtractOptions::default()
        });
        assert_eq!(
            extract,
            vec![
                "x".to_owned(),
                "-spd".to_owned(),
                "-oC:\\out".to_owned(),
                "--".to_owned(),
                archive.to_owned(),
                "C:\\src\\a.txt".to_owned()
            ]
        );
        assert_eq!(
            list_command(Path::new(archive), None),
            vec![
                "l".to_owned(),
                "-slt".to_owned(),
                "-sccUTF-8".to_owned(),
                "--".to_owned(),
                archive.to_owned()
            ]
        );
    }

    #[test]
    fn test_command_places_test_before_archive() {
        let args = test_command(Path::new("/tmp/a.7z"));
        assert_eq!(
            args,
            vec!["t".to_owned(), "--".to_owned(), "/tmp/a.7z".to_owned()]
        );
    }

    #[test]
    fn extract_command_places_separator_before_archive_and_paths() {
        let args = extract_command(&extract_opts(
            "/tmp/a.7z",
            &["hello.txt", "dir"],
            "/tmp/out",
        ));
        assert_eq!(
            args,
            vec![
                "x".to_owned(),
                "-spd".to_owned(),
                "-o/tmp/out".to_owned(),
                "--".to_owned(),
                "/tmp/a.7z".to_owned(),
                "hello.txt".to_owned(),
                "dir".to_owned()
            ]
        );
    }

    #[test]
    fn extract_command_no_paths_mode_uses_e_with_the_same_safety_order() {
        let args = extract_command(&ExtractOptions {
            path_mode: crate::PathMode::NoPaths,
            ..extract_opts("/tmp/a.7z", &["sub/file.txt"], "/tmp/out")
        });
        assert_eq!(
            args,
            vec![
                "e".to_owned(),
                "-spd".to_owned(),
                "-o/tmp/out".to_owned(),
                "--".to_owned(),
                "/tmp/a.7z".to_owned(),
                "sub/file.txt".to_owned()
            ]
        );
    }

    #[test]
    fn password_switches_are_placed_before_the_separator() {
        let extract = extract_command(&ExtractOptions {
            password: Some("secret".to_owned()),
            ..extract_opts("/tmp/a.7z", &["hello.txt"], "/tmp/out")
        });
        assert_eq!(
            extract,
            vec![
                "x".to_owned(),
                "-spd".to_owned(),
                "-psecret".to_owned(),
                "-o/tmp/out".to_owned(),
                "--".to_owned(),
                "/tmp/a.7z".to_owned(),
                "hello.txt".to_owned()
            ]
        );
        let test = test_command_with_password(Path::new("/tmp/a.7z"), Some("secret"));
        assert_eq!(
            test,
            vec![
                "t".to_owned(),
                "-psecret".to_owned(),
                "--".to_owned(),
                "/tmp/a.7z".to_owned()
            ]
        );
        assert_eq!(
            extract_command(&ExtractOptions {
                password: None,
                ..extract_opts("/tmp/a.7z", &[], "/tmp/out")
            }),
            extract_command(&extract_opts("/tmp/a.7z", &[], "/tmp/out"))
        );
        assert_eq!(
            test_command_with_password(Path::new("/tmp/a.7z"), None),
            test_command(Path::new("/tmp/a.7z"))
        );
    }

    #[test]
    fn overwrite_modes_map_to_the_verified_ao_switches() {
        let cases = [
            (OverwriteMode::Overwrite, "-aoa"),
            (OverwriteMode::Skip, "-aos"),
            (OverwriteMode::RenameNew, "-aou"),
            (OverwriteMode::RenameExisting, "-aot"),
        ];
        for (mode, switch) in cases {
            let args = extract_command(&ExtractOptions {
                overwrite: Some(mode),
                ..extract_opts("/tmp/a.7z", &["hello.txt"], "/tmp/out")
            });
            assert_eq!(
                args,
                vec![
                    "x".to_owned(),
                    "-spd".to_owned(),
                    switch.to_owned(),
                    "-o/tmp/out".to_owned(),
                    "--".to_owned(),
                    "/tmp/a.7z".to_owned(),
                    "hello.txt".to_owned()
                ]
            );
        }
    }

    #[test]
    fn overwrite_and_password_switches_are_placed_before_the_separator() {
        let args = extract_command(&ExtractOptions {
            password: Some("secret".to_owned()),
            overwrite: Some(OverwriteMode::RenameNew),
            ..extract_opts("/tmp/a.7z", &["hello.txt"], "/tmp/out")
        });
        assert_eq!(
            args,
            vec![
                "x".to_owned(),
                "-spd".to_owned(),
                "-aou".to_owned(),
                "-psecret".to_owned(),
                "-o/tmp/out".to_owned(),
                "--".to_owned(),
                "/tmp/a.7z".to_owned(),
                "hello.txt".to_owned()
            ]
        );
        assert_eq!(
            extract_command(&ExtractOptions {
                overwrite: None,
                ..extract_opts("/tmp/a.7z", &[], "/tmp/out")
            }),
            extract_command(&extract_opts("/tmp/a.7z", &[], "/tmp/out"))
        );
        assert_eq!(
            extract_command(&ExtractOptions {
                password: None,
                overwrite: None,
                ..extract_opts("/tmp/a.7z", &[], "/tmp/out")
            }),
            extract_command(&extract_opts("/tmp/a.7z", &[], "/tmp/out"))
        );
    }
}
