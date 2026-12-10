use crate::*;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub(crate) fn real_root_locations() -> Vec<String> {
    fn add(roots: &mut Vec<String>, path: PathBuf) {
        if !path.is_dir() {
            return;
        }
        let value = path.to_string_lossy().into_owned();
        if !roots.contains(&value) {
            roots.push(value);
        }
    }

    let mut roots = Vec::new();
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        add(&mut roots, PathBuf::from(home));
    }
    #[cfg(not(windows))]
    add(&mut roots, PathBuf::from("/"));
    #[cfg(windows)]
    for letter in 'A'..='Z' {
        add(&mut roots, PathBuf::from(format!("{letter}:\\")));
    }
    if let Ok(mounts) = std::fs::read_to_string("/proc/mounts") {
        for line in mounts.lines() {
            let mut fields = line.split_whitespace();
            let (Some(point), Some(kind)) = (fields.next(), fields.next()) else {
                continue;
            };
            let point = point
                .replace("\\040", " ")
                .replace("\\011", "\t")
                .replace("\\012", "\n")
                .replace("\\134", "\\");
            let user_visible = point.starts_with("/mnt/")
                || point.starts_with("/media/")
                || point.starts_with("/net/")
                || matches!(kind, "cifs" | "smbfs" | "nfs" | "nfs4");
            if user_visible {
                add(&mut roots, PathBuf::from(point));
            }
        }
    }
    roots
}

pub(crate) fn real_clock() -> ClockProvider {
    Arc::new(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or_default()
    })
}

pub(crate) fn real_help() -> HelpProvider {
    Arc::new(|| {
        #[cfg(windows)]
        {
            std::process::Command::new("cmd")
                .args(["/C", "start", "", HELP_URL])
                .spawn()
                .map(|_| ())
        }
        #[cfg(not(windows))]
        {
            std::process::Command::new("xdg-open")
                .arg(HELP_URL)
                .spawn()
                .map(|_| ())
        }
    })
}

pub(crate) fn real_dialogs() -> DialogsProvider {
    Arc::new(|kind: DialogKind| match kind {
        DialogKind::OpenArchive => rfd::FileDialog::new().pick_file().map(|p| vec![p]),
        DialogKind::PanelExtractDestination
        | DialogKind::AddFolder
        | DialogKind::CopyDestination
        | DialogKind::SplitDestination
        | DialogKind::CombineDestination
        | DialogKind::OptionsWorkFolder => rfd::FileDialog::new().pick_folder().map(|p| vec![p]),
        DialogKind::AddArchivePath => rfd::FileDialog::new()
            .set_file_name("archive.7z")
            .save_file()
            .map(|p| vec![p]),
        DialogKind::AddFiles => rfd::FileDialog::new().pick_files(),
        DialogKind::EditorViewer | DialogKind::EditorEditor | DialogKind::EditorDiff => {
            rfd::FileDialog::new().pick_file().map(|p| vec![p])
        }
    })
}

pub(crate) fn real_lister() -> ListerProvider {
    Arc::new(|path: String, password: Option<String>| {
        sevenz_fm_core::list_entries_with_password(Path::new(&path), password.as_deref())
    })
}

pub(crate) fn real_external_tool() -> ExternalToolProvider {
    Arc::new(|program, paths| {
        if program.trim().is_empty() {
            return Err(io::Error::other("no external tool configured"));
        }
        std::process::Command::new(program)
            .args(paths)
            .spawn()
            .map(|_| ())
    })
}

pub(crate) static MOUNT_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub(crate) fn unique_mount_dir() -> PathBuf {
    let sequence = MOUNT_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("7zfm-rust-mount-{}-{sequence}", std::process::id()))
}

pub(crate) fn real_mount() -> MountProvider {
    Arc::new(|request: MountRequest| {
        let (source, temp_dir) = match &request.nested {
            None => (PathBuf::from(&request.source), None),
            Some(nested) => {
                let dir = request
                    .temp_base
                    .as_deref()
                    .map_or_else(unique_mount_dir, |base| {
                        PathBuf::from(base).join(format!(
                            "7zfm-rust-mount-{}-{sequence}",
                            std::process::id(),
                            sequence = MOUNT_SEQUENCE.fetch_add(1, Ordering::Relaxed)
                        ))
                    });
                std::fs::create_dir_all(&dir)?;
                let extracted = sevenz_fm_core::mount_join(&dir, &nested.entry);
                if let Err(error) = sevenz_fm_core::extract(&sevenz_fm_core::ExtractOptions {
                    archive: PathBuf::from(&nested.parent_source),
                    paths: vec![nested.entry.clone()],
                    dest: dir.clone(),
                    password: nested.parent_password.clone(),
                    ..sevenz_fm_core::ExtractOptions::default()
                }) {
                    let _ = std::fs::remove_dir_all(&dir);
                    return Err(error);
                }
                (extracted, Some(dir))
            }
        };
        let entries = match sevenz_fm_core::list_entries_with_password(
            &source,
            request.password.as_deref(),
        ) {
            Ok(entries) => entries,
            Err(error) => {
                if let Some(dir) = &temp_dir {
                    let _ = std::fs::remove_dir_all(dir);
                }
                return Err(error);
            }
        };
        Ok(MountOutcome {
            source: source.display().to_string(),
            entries,
            temp_dir,
        })
    })
}

pub(crate) fn real_op_runner() -> OpRunnerProvider {
    Arc::new(|op: Op, mut control: OpControl| {
        let arg_sets: Vec<Vec<String>> = match &op {
            Op::Extract {
                archive,
                paths,
                dest,
                password,
                overwrite,
                eliminate_dup,
            } => vec![sevenz_fm_core::extract_command(
                &sevenz_fm_core::ExtractOptions {
                    archive: PathBuf::from(archive),
                    paths: paths.clone(),
                    dest: PathBuf::from(dest),
                    password: password.clone(),
                    overwrite: *overwrite,
                    path_mode: control.path_mode(),
                    eliminate_dup: *eliminate_dup,
                },
            )],
            Op::Add(options) => {
                sevenz_fm_core::validate_add_options(options)?;
                vec![sevenz_fm_core::add_command(options)]
            }
            Op::Test { targets, password } => targets
                .iter()
                .map(|target| {
                    sevenz_fm_core::test_command_with_paths(
                        Path::new(&target.archive),
                        &target.paths,
                        password.as_deref(),
                    )
                })
                .collect(),
            Op::Benchmark(options) => {
                if control.cancel_requested() {
                    return Ok(OpOutcome::Cancelled);
                }
                let output = sevenz_fm_core::benchmark(options)?;
                if control.cancel_requested() {
                    return Ok(OpOutcome::Cancelled);
                }
                control.emit_result(output.lines().map(ToOwned::to_owned).collect());
                return Ok(OpOutcome::Completed);
            }
            Op::Hash(options) => {
                if control.cancel_requested() {
                    return Ok(OpOutcome::Cancelled);
                }
                let output = sevenz_fm_core::hash(options)?;
                if control.cancel_requested() {
                    return Ok(OpOutcome::Cancelled);
                }
                control.emit_result(output.lines().map(ToOwned::to_owned).collect());
                return Ok(OpOutcome::Completed);
            }
            Op::FormatInfo => {
                if control.cancel_requested() {
                    return Ok(OpOutcome::Cancelled);
                }
                let output = sevenz_fm_core::format_info()?;
                if control.cancel_requested() {
                    return Ok(OpOutcome::Cancelled);
                }
                control.emit_result(output.lines().map(ToOwned::to_owned).collect());
                return Ok(OpOutcome::Completed);
            }
            Op::DeleteFromArchive { archive, paths } => {
                if control.cancel_requested() {
                    return Ok(OpOutcome::Cancelled);
                }
                sevenz_fm_core::delete_from_archive(Path::new(archive), paths)?;
                return Ok(OpOutcome::Completed);
            }
            Op::RenameInArchive { archive, pairs } => {
                if control.cancel_requested() {
                    return Ok(OpOutcome::Cancelled);
                }
                sevenz_fm_core::rename_in_archive(Path::new(archive), pairs)?;
                return Ok(OpOutcome::Completed);
            }
        };
        for args in &arg_sets {
            if control.cancel_requested() {
                return Ok(OpOutcome::Cancelled);
            }
            let mut stream = sevenz_fm_core::sevenz_stream(args)?;
            loop {
                if control.cancel_requested() {
                    stream.cancel()?;
                    return Ok(OpOutcome::Cancelled);
                }
                match stream.try_recv() {
                    Some(sevenz_fm_core::StreamItem::Line(line)) => control.emit_line(line),
                    Some(sevenz_fm_core::StreamItem::Closed) => {
                        stream.finish()?;
                        break;
                    }
                    None => std::thread::sleep(Duration::from_millis(10)),
                }
            }
        }
        Ok(OpOutcome::Completed)
    })
}

pub(crate) fn fs_outcome(outcome: sevenz_fm_core::FileOpOutcome) -> OpOutcome {
    match outcome {
        sevenz_fm_core::FileOpOutcome::Completed => OpOutcome::Completed,
        sevenz_fm_core::FileOpOutcome::Cancelled => OpOutcome::Cancelled,
    }
}

pub(crate) fn real_fs_ops() -> FsOpsProvider {
    Arc::new(|op: FsOp, control: FsOpControl| match op {
        FsOp::Copy {
            sources,
            dest,
            move_mode,
        } => {
            let request = sevenz_fm_core::CopyRequest {
                sources: sources.iter().map(PathBuf::from).collect(),
                dest: PathBuf::from(dest),
                move_mode,
            };
            let outcome = sevenz_fm_core::copy_items(
                &request,
                &mut |line| control.progress(line),
                &mut |info| control.ask(info),
                &mut || control.cancel_requested(),
            )?;
            Ok(fs_outcome(outcome))
        }
        FsOp::Delete { paths } => {
            let paths: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
            let outcome = sevenz_fm_core::delete_items(
                &paths,
                &mut |line| control.progress(line),
                &mut || control.cancel_requested(),
            )?;
            Ok(fs_outcome(outcome))
        }
        FsOp::CreateFolder { path } => {
            sevenz_fm_core::create_folder(Path::new(&path))?;
            Ok(OpOutcome::Completed)
        }
        FsOp::CreateFile { path } => {
            sevenz_fm_core::create_file(Path::new(&path))?;
            Ok(OpOutcome::Completed)
        }
        FsOp::Rename { path, new_name } => {
            sevenz_fm_core::rename_item(Path::new(&path), &new_name)?;
            Ok(OpOutcome::Completed)
        }
        FsOp::Split {
            path,
            dest,
            volumes,
        } => {
            let outcome = sevenz_fm_core::split_file(
                Path::new(&path),
                Path::new(&dest),
                &volumes,
                &mut |line| control.progress(line),
                &mut || control.cancel_requested(),
            )?;
            Ok(fs_outcome(outcome))
        }
        FsOp::Combine { parts, dest } => {
            let parts: Vec<PathBuf> = parts.iter().map(PathBuf::from).collect();
            let outcome = sevenz_fm_core::combine_files(
                &parts,
                Path::new(&dest),
                &mut |line| control.progress(line),
                &mut || control.cancel_requested(),
            )?;
            Ok(fs_outcome(outcome))
        }
    })
}
