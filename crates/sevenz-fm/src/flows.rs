use crate::app::{
    aggregated_info_rows, copy_info_text, localized_error, localized_info_rows, start_folder,
};
use crate::*;

use sevenz_fm_core::{
    CopyInfo, Format, InfoValue, OverwriteMode, PathMode, ProgressCounts, child_path, format_size,
    is_archive_candidate,
};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::mpsc;

impl App {
    pub(crate) fn request_dialog(&mut self, kind: DialogKind) {
        if self.dialog_rx.is_some() {
            self.error = Some(Str::DialogAlready.text(self.locale).to_owned());
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.dialog_rx = Some(rx);
        self.dialog_pending = Some(kind);
        self.error = None;
        let dialogs = self.dialogs.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let outcome = dialogs(kind);
            let _ = tx.send((kind, outcome));
            notify(&ctx);
        });
    }

    pub(crate) fn navigate_panel(&mut self, index: usize, path: &str) {
        if self.panels[index].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        if self.navigate_within_archive(index, path) {
            self.error = None;
            return;
        }
        let current = self.panels[index].path.clone();
        if self.panels[index].archives.is_empty() && current != path {
            self.remember_folder(&current);
        }
        self.remember_folder(path);
        if let Some((archive, inner)) = sevenz_fm_core::split_archive_target(path) {
            self.mount_panel_archive(
                index,
                MountRequest {
                    source: archive.clone(),
                    logical: archive,
                    inner,
                    password: None,
                    nested: None,
                    temp_base: None,
                },
            );
            return;
        }
        self.error = None;
        self.begin_panel_listing(index, path);
    }

    pub(crate) fn navigate_within_archive(&mut self, index: usize, path: &str) -> bool {
        let mut matched = None;
        {
            let panel = &self.panels[index];
            for (depth, frame) in panel.archives.iter().enumerate().rev() {
                if path == frame.logical {
                    matched = Some((depth, String::new()));
                    break;
                }
                if let Some(rest) =
                    sevenz_fm_core::strip_archive_prefix(path, frame.logical.as_str())
                {
                    matched = Some((depth, rest.to_owned()));
                    break;
                }
            }
        }
        let Some((depth, inner)) = matched else {
            return false;
        };
        let panel = &mut self.panels[index];
        panel.archives.truncate(depth + 1);
        panel.set_archive_inner(inner);
        panel.listed_once = true;
        true
    }

    pub(crate) fn open_panel_entry(&mut self, index: usize, name: &str) {
        if !sevenz_fm_core::is_archive_candidate(name) {
            return;
        }
        let current = self.panels[index].archives.last().map(|frame| {
            (
                frame.source.clone(),
                frame.inner.clone(),
                frame.password.clone(),
            )
        });
        let request = if let Some((source, inner, password)) = current {
            let entry = if inner.is_empty() {
                name.to_owned()
            } else {
                format!("{inner}/{name}")
            };
            MountRequest {
                source: String::new(),
                logical: format!("{}/{name}", self.panels[index].path),
                inner: String::new(),
                password: None,
                nested: Some(NestedSource {
                    parent_source: source,
                    entry,
                    parent_password: password,
                }),
                temp_base: None,
            }
        } else {
            let path = sevenz_fm_core::child_path(&self.panels[index].path, name);
            MountRequest {
                source: path.clone(),
                logical: path,
                inner: String::new(),
                password: None,
                nested: None,
                temp_base: None,
            }
        };
        self.mount_panel_archive(index, request);
    }

    pub(crate) fn mount_panel_archive(&mut self, index: usize, mut request: MountRequest) {
        request.temp_base = self.work_folder.temp_base(&self.panels[index].path);
        if self.panels[index].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        let pending = sevenz_fm_core::virtual_display(&request.logical, &request.inner);
        {
            let panel = &mut self.panels[index];
            panel.pending_path = Some(pending);
            panel.selection.clear();
        }
        let (tx, rx) = mpsc::channel();
        self.panels[index].list_rx = Some(rx);
        let mount = self.mount.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let result = mount(request.clone());
            let _ = tx.send(panel::PanelListing::Mount {
                request: Box::new(request),
                result,
            });
            notify(&ctx);
        });
    }

    pub(crate) fn begin_panel_listing(&mut self, index: usize, path: &str) {
        let (tx, rx) = mpsc::channel();
        {
            let panel = &mut self.panels[index];
            panel.leave_archive();
            panel.path = path.to_owned();
            panel.address_input = path.to_owned();
            panel.selection.clear();
            panel.entries.clear();
            panel.list_rx = Some(rx);
        }
        let requests = self.panels[index].tree.reveal(path);
        let lister = if self.panels[index].flat {
            self.flat_lister.clone()
        } else {
            self.fs_lister.clone()
        };
        let ctx = self.ctx.clone();
        let listed = path.to_owned();
        std::thread::spawn(move || {
            let result = lister(listed);
            let _ = tx.send(panel::PanelListing::Real(result));
            notify(&ctx);
        });
        for path in requests {
            self.request_tree_children(index, &path);
        }
    }

    pub(crate) fn request_tree_children(&mut self, index: usize, path: &str) {
        let panel = &mut self.panels[index];
        if panel.tree.loaded.contains_key(path) || panel.tree.pending.contains(path) {
            return;
        }
        panel.tree.pending.insert(path.to_owned());
        let (tx, rx) = mpsc::channel();
        panel.tree_rx.push((path.to_owned(), rx));
        let lister = self.fs_lister.clone();
        let ctx = self.ctx.clone();
        let requested = path.to_owned();
        std::thread::spawn(move || {
            let result = lister(requested);
            let _ = tx.send(result);
            notify(&ctx);
        });
    }

    pub(crate) fn open_archive(&mut self, path: &str) {
        let password = self.password_for(path);
        self.open_archive_with_password(path, password);
    }

    pub(crate) fn open_archive_with_password(&mut self, path: &str, password: Option<String>) {
        if self.list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        self.selected.clear();
        self.entries.clear();
        self.archive = Some(path.to_owned());
        self.status = Some(Str::Listing.fmt(self.locale, &[("{path}", path)]));
        let (tx, rx) = mpsc::channel();
        self.list_rx = Some(rx);
        let lister = self.lister.clone();
        let ctx = self.ctx.clone();
        let path = path.to_owned();
        std::thread::spawn(move || {
            let result = lister(path, password);
            let _ = tx.send(result);
            notify(&ctx);
        });
    }

    pub(crate) fn reject_running(&mut self, kind: OpKind) -> bool {
        if self.ops.as_ref().is_some_and(|ops| ops.contains_key(&kind)) {
            self.error = Some(kind.reject_message().text(self.locale).to_owned());
            return true;
        }
        false
    }

    pub(crate) fn put_op(&mut self, running: RunningOp) {
        self.ops
            .get_or_insert_with(BTreeMap::new)
            .insert(running.kind, running);
    }

    pub(crate) fn ask_cancel(&mut self) {
        if self.ops.is_some() || self.fs_op.is_some() {
            self.cancel_confirm = true;
        }
    }

    pub(crate) fn cancel_running_ops(&mut self) {
        if let Some(ops) = &self.ops {
            for op in ops.values() {
                op.request_cancel();
            }
        }
        if let Some(op) = &self.fs_op {
            op.request_cancel();
        }
    }

    pub(crate) fn spawn_op(
        &mut self,
        kind: OpKind,
        op: Op,
        description: String,
        worker: &'static str,
        extras: OpExtras,
    ) -> RunningOp {
        let OpExtras {
            retry,
            remember,
            path_mode,
        } = extras;
        let (event_tx, event_rx) = mpsc::channel();
        let (cancel_tx, cancel_rx) = mpsc::channel();
        let runner = self.op_runner.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let control = OpControl {
                events: event_tx.clone(),
                cancel: cancel_rx,
                ctx: ctx.clone(),
                path_mode,
            };
            let result = runner(op, control);
            let _ = event_tx.send(OpEvent::Finished(result));
            notify(&ctx);
        });
        RunningOp {
            kind,
            description,
            lines: Vec::new(),
            result: Vec::new(),
            counts: ProgressCounts::default(),
            worker,
            rx: event_rx,
            cancel_tx,
            retry,
            remember,
        }
    }

    pub(crate) fn request_extract(&mut self, paths: Vec<String>) {
        if paths.is_empty() {
            self.error = Some(Str::NothingSelected.text(self.locale).to_owned());
            return;
        }
        if let Some(archive) = self.archive.clone() {
            let base = sevenz_fm_core::parent_path(&archive)
                .unwrap_or_else(|| self.panels[self.focused_panel].path.clone());
            let password = self.password_for(&archive);
            self.open_extract_dialog(archive, paths.clone(), paths, base, password);
            return;
        }
        self.open_extract_dialog_for_names(self.focused_panel, paths);
    }

    pub(crate) fn open_extract_dialog(
        &mut self,
        archive: String,
        paths: Vec<String>,
        items: Vec<String>,
        base: String,
        password: Option<String>,
    ) {
        let archive_name = Path::new(&archive)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| archive.clone());
        let dest = sevenz_fm_core::child_path(
            &base,
            &sevenz_fm_core::extract_destination_name(&archive_name),
        );
        self.error = None;
        self.extract = ExtractDialog {
            open: true,
            archive,
            paths,
            items,
            dest,
            password,
            eliminate_dup: self.options.eliminate_dup,
            ..ExtractDialog::default()
        };
    }

    pub(crate) fn start_extract_job(
        &mut self,
        job: ExtractJob,
        overwrite: Option<OverwriteMode>,
        remember_password: bool,
    ) {
        let count = job.paths.len().max(1);
        let status = Str::ExtractingN.fmt(self.locale, &[("{n}", &count.to_string())]);
        self.status = Some(status.clone());
        self.error = None;
        let retry = Retry::Extract(job.clone());
        let remember = if remember_password {
            job.password
                .clone()
                .map(|password| (job.archive.clone(), password))
        } else {
            None
        };
        let op = Op::Extract {
            archive: job.archive.clone(),
            paths: job.paths.clone(),
            dest: job.dest.clone(),
            password: job.password.clone(),
            overwrite,
            eliminate_dup: job.eliminate_dup,
        };
        let running = self.spawn_op(
            OpKind::Extract,
            op,
            status,
            Str::ExtractWorkerDied.text(self.locale),
            OpExtras {
                retry: Some(retry),
                remember,
                path_mode: job.path_mode,
            },
        );
        self.put_op(running);
    }

    pub(crate) fn request_add(&mut self) {
        if self.add.archive_path.is_empty() {
            self.error = Some(Str::ChooseArchivePath.text(self.locale).to_owned());
            return;
        }
        if self.add.password != self.add.password_repeat {
            self.error = Some(Str::PasswordsDoNotMatch.text(self.locale).to_owned());
            return;
        }
        let options = self.add.options();
        if let Err(error) = sevenz_fm_core::validate_add_options(&options) {
            self.error = Some(localized_error(self.locale, &error.to_string()));
            return;
        }
        if self.reject_running(OpKind::Add) {
            return;
        }
        self.add.password.clear();
        self.add.password_repeat.clear();
        let count = options.paths.len();
        let status = Str::AddingN.fmt(self.locale, &[("{n}", &count.to_string())]);
        self.status = Some(status.clone());
        self.error = None;
        self.add.open = false;
        let op = Op::Add(options);
        let running = self.spawn_op(
            OpKind::Add,
            op,
            status,
            Str::AddWorkerDied.text(self.locale),
            OpExtras {
                retry: None,
                remember: None,
                path_mode: PathMode::Full,
            },
        );
        self.put_op(running);
    }

    pub(crate) fn open_add_dialog_for_panel(&mut self, panel: usize) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::AddInsideArchive.text(self.locale).to_owned());
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        let names = self.operated_names(panel);
        if names.is_empty() {
            self.error = Some(Str::NothingSelected.text(self.locale).to_owned());
            return;
        }
        let paths: Vec<String> = names
            .iter()
            .map(|name| sevenz_fm_core::child_path(&self.panels[panel].path, name))
            .collect();
        let archive_path = sevenz_fm_core::child_path(
            &self.panels[panel].path,
            &sevenz_fm_core::add_archive_name(&paths, "7z"),
        );
        self.prefill_add_dialog(paths, archive_path);
    }

    pub(crate) fn open_add_dialog_for_dropped(&mut self, paths: Vec<String>) {
        let Some(first) = paths.first() else {
            return;
        };
        let base = sevenz_fm_core::parent_path(first).unwrap_or_else(start_folder);
        let archive = sevenz_fm_core::add_archive_name(&paths, "7z");
        self.prefill_add_dialog(paths, sevenz_fm_core::child_path(&base, &archive));
    }

    pub(crate) fn prefill_add_dialog(&mut self, paths: Vec<String>, archive_path: String) {
        self.error = None;
        self.add.paths = paths;
        self.add.archive_path = archive_path;
        self.add.password.clear();
        self.add.password_repeat.clear();
        self.add.open = true;
    }

    pub(crate) fn add_panel_to_archive(&mut self, panel: usize, format: Format) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::AddInsideArchive.text(self.locale).to_owned());
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        let names = self.operated_names(panel);
        if names.is_empty() {
            self.error = Some(Str::NothingSelected.text(self.locale).to_owned());
            return;
        }
        let paths: Vec<String> = names
            .iter()
            .map(|name| sevenz_fm_core::child_path(&self.panels[panel].path, name))
            .collect();
        let extension = match format {
            Format::SevenZ => "7z",
            Format::Zip => "zip",
        };
        let archive_path = sevenz_fm_core::child_path(
            &self.panels[panel].path,
            &sevenz_fm_core::add_archive_name(&paths, extension),
        );
        self.add = AddDialog {
            archive_path,
            paths,
            format,
            ..AddDialog::default()
        };
        self.request_add();
    }

    pub(crate) fn split_default_destination(&self, panel: usize) -> String {
        if self.panel_count > 1 {
            let other = 1 - panel;
            if self.panels[other].archives.is_empty() {
                return self.panels[other].path.clone();
            }
        }
        self.panels[panel].path.clone()
    }

    pub(crate) fn request_split(&mut self, panel: usize) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::SplitInsideArchive.text(self.locale).to_owned());
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        let names = self.operated_names(panel);
        if names.len() != 1 {
            self.error = Some(Str::SelectOneFile.text(self.locale).to_owned());
            return;
        }
        let is_dir = self.panels[panel]
            .entries
            .iter()
            .any(|entry| entry.name == names[0] && entry.is_dir);
        if is_dir {
            self.error = Some(Str::SelectOneFile.text(self.locale).to_owned());
            return;
        }
        let source = sevenz_fm_core::child_path(&self.panels[panel].path, &names[0]);
        let destination = self.split_default_destination(panel);
        self.error = None;
        self.split = SplitDialog {
            open: true,
            panel,
            source,
            destination,
            volume: SplitDialog::default().volume,
        };
    }

    pub(crate) fn submit_split(&mut self) {
        let dialog = self.split.clone();
        if !dialog.open {
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        let Some(volumes) = sevenz_fm_core::parse_volume_sizes(&dialog.volume) else {
            self.error = Some(Str::IncorrectVolumeSize.text(self.locale).to_owned());
            return;
        };
        if volumes.is_empty() {
            self.error = Some(Str::IncorrectVolumeSize.text(self.locale).to_owned());
            return;
        }
        if dialog.destination.trim().is_empty() {
            self.error = Some(Str::ChooseDest.text(self.locale).to_owned());
            return;
        }
        if let Ok(metadata) = std::fs::metadata(&dialog.source)
            && sevenz_fm_core::split_volume_count(metadata.len(), &volumes).unwrap_or(0) <= 1
        {
            self.error = Some(Str::SplitVolumeTooBig.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        self.split.open = false;
        let description = Str::Splitting.text(self.locale).to_owned();
        self.status = Some(description.clone());
        let op = FsOp::Split {
            path: dialog.source,
            dest: dialog.destination,
            volumes,
        };
        self.fs_op = Some(self.spawn_fs_op(
            op,
            description,
            Str::SplitDone.text(self.locale).to_owned(),
            Str::FileWorkerDied.text(self.locale),
        ));
    }

    pub(crate) fn combine_default_destination(&self, panel: usize, first: &str) -> String {
        if self.panel_count > 1 {
            let other = 1 - panel;
            if self.panels[other].archives.is_empty() {
                return self.panels[other].path.clone();
            }
        }
        sevenz_fm_core::parent_path(first).unwrap_or_else(|| self.panels[panel].path.clone())
    }

    pub(crate) fn request_combine(&mut self, panel: usize) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::CombineInsideArchive.text(self.locale).to_owned());
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        let names = self.operated_names(panel);
        if names.is_empty() {
            self.error = Some(Str::NothingSelected.text(self.locale).to_owned());
            return;
        }
        let mut parts: Vec<String> = if names.len() == 1 {
            let selected = sevenz_fm_core::child_path(&self.panels[panel].path, &names[0]);
            match sevenz_fm_core::discover_split_volumes(Path::new(&selected)) {
                Ok(found) if found.len() > 1 => found
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect(),
                Ok(_) => {
                    self.error = Some(Str::CombineCantFindMoreThanOne.text(self.locale).to_owned());
                    return;
                }
                Err(_) => {
                    self.error = Some(Str::CombineCantDetect.text(self.locale).to_owned());
                    return;
                }
            }
        } else {
            names
                .iter()
                .map(|name| sevenz_fm_core::child_path(&self.panels[panel].path, name))
                .collect()
        };
        parts.sort();
        if parts.len() < 2 {
            self.error = Some(Str::CombineCantFindMoreThanOne.text(self.locale).to_owned());
            return;
        }
        let total: u64 = parts
            .iter()
            .filter_map(|part| std::fs::metadata(part).ok())
            .map(|metadata| metadata.len())
            .sum();
        let info = format!(
            "{}\n{}\n\n{}",
            Str::FilesN.fmt(self.locale, &[("{n}", &parts.len().to_string())]),
            Str::SizeWithValue.fmt(self.locale, &[("{n}", &format_size(total))]),
            sevenz_fm_core::parent_path(&parts[0]).unwrap_or_default()
        );
        let destination = self.combine_default_destination(panel, &parts[0]);
        self.error = None;
        self.combine = CombineDialog {
            open: true,
            panel,
            parts,
            destination,
            info,
        };
    }

    pub(crate) fn submit_combine(&mut self) {
        let dialog = self.combine.clone();
        if !dialog.open {
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        if dialog.destination.trim().is_empty() {
            self.error = Some(Str::ChooseDest.text(self.locale).to_owned());
            return;
        }
        if dialog.parts.len() < 2 {
            self.error = Some(Str::CombineCantFindMoreThanOne.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        self.combine.open = false;
        let description = Str::Combining.text(self.locale).to_owned();
        self.status = Some(description.clone());
        let op = FsOp::Combine {
            parts: dialog.parts,
            dest: dialog.destination,
        };
        self.fs_op = Some(self.spawn_fs_op(
            op,
            description,
            Str::CombineDone.text(self.locale).to_owned(),
            Str::FileWorkerDied.text(self.locale),
        ));
    }

    pub(crate) fn request_extract_from_panel(&mut self, panel: usize) {
        let names = self.operated_names(panel);
        self.open_extract_dialog_for_names(panel, names);
    }

    pub(crate) fn open_extract_dialog_for_names(&mut self, panel: usize, names: Vec<String>) {
        self.focused_panel = panel;
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        if names.is_empty() {
            self.error = Some(Str::NothingSelected.text(self.locale).to_owned());
            return;
        }
        let target = if let Some(frame) = self.panels[panel].archives.last() {
            let inner = frame.inner.clone();
            let paths = names
                .iter()
                .map(|name| {
                    if inner.is_empty() {
                        name.clone()
                    } else {
                        format!("{inner}/{name}")
                    }
                })
                .collect();
            let source = frame.source.clone();
            let password = frame.password.clone();
            let base = sevenz_fm_core::parent_path(&source)
                .unwrap_or_else(|| self.panels[panel].path.clone());
            (source, paths, base, password)
        } else {
            let selected: Vec<&String> = names
                .iter()
                .filter(|name| sevenz_fm_core::is_archive_candidate(name))
                .collect();
            if selected.len() != 1 {
                self.error = Some(Str::SelectOneArchive.text(self.locale).to_owned());
                return;
            }
            let archive = sevenz_fm_core::child_path(&self.panels[panel].path, selected[0]);
            let base = self.panels[panel].path.clone();
            let password = self.password_for(&archive);
            (archive, Vec::new(), base, password)
        };
        let (archive, paths, base, password) = target;
        self.open_extract_dialog(archive, paths, names, base, password);
    }

    pub(crate) fn submit_panel_extract(&mut self) {
        let dialog = self.extract.clone();
        if dialog.archive.is_empty() {
            self.error = Some(Str::NoArchiveSelected.text(self.locale).to_owned());
            return;
        }
        if dialog.dest.trim().is_empty() {
            self.error = Some(Str::ChooseDest.text(self.locale).to_owned());
            return;
        }
        if self.reject_running(OpKind::Extract) {
            return;
        }
        self.error = None;
        self.extract.open = false;
        self.extract.password = None;
        self.start_extract_job(
            ExtractJob {
                archive: dialog.archive,
                paths: dialog.paths,
                dest: dialog.dest,
                password: dialog.password,
                path_mode: if dialog.full_paths {
                    PathMode::Full
                } else {
                    PathMode::NoPaths
                },
                eliminate_dup: dialog.eliminate_dup,
            },
            dialog.overwrite,
            false,
        );
    }

    pub(crate) fn launch_tool(&mut self, kind: ExternalTool, panel: usize) {
        let program = match kind {
            ExternalTool::Viewer => self.options.editor.viewer.clone(),
            ExternalTool::Editor => self.options.editor.editor.clone(),
            ExternalTool::Diff => self.options.editor.diff.clone(),
            ExternalTool::OpenOutside => sevenz_fm_core::open_outside_program().to_owned(),
        };
        if kind != ExternalTool::OpenOutside && program.trim().is_empty() {
            self.error = Some(Str::ExternalToolNotSet.text(self.locale).to_owned());
            return;
        }
        let names = self.operated_names(panel);
        if names.is_empty() {
            self.error = Some(Str::SelectFiles.text(self.locale).to_owned());
            return;
        }
        if !self.panels[panel].archives.is_empty() {
            return;
        }
        let paths: Vec<String> = names
            .iter()
            .map(|name| sevenz_fm_core::child_path(&self.panels[panel].path, name))
            .collect();
        let tool = self.external_tool.clone();
        if let Err(error) = tool(program, paths) {
            self.error = Some(localized_error(self.locale, &error.to_string()));
        }
    }

    pub(crate) fn test_targets(&self, panel: usize) -> Vec<TestTarget> {
        let panel = &self.panels[panel];
        if let Some(frame) = panel.archives.last() {
            let paths = panel
                .selection
                .operated_names()
                .into_iter()
                .map(|name| sevenz_fm_core::archive_member_path(&frame.inner, &name))
                .collect();
            return vec![TestTarget {
                archive: frame.source.clone(),
                paths,
            }];
        }
        panel
            .selection
            .operated_names()
            .into_iter()
            .filter(|name| is_archive_candidate(name))
            .map(|name| TestTarget {
                archive: child_path(&panel.path, &name),
                paths: Vec::new(),
            })
            .collect()
    }

    pub(crate) fn request_test(&mut self) {
        if self.reject_running(OpKind::Test) {
            return;
        }
        let mut targets = self.test_targets(self.focused_panel);
        if targets.is_empty()
            && let Some(archive) = self.archive.clone()
        {
            targets.push(TestTarget {
                archive,
                paths: Vec::new(),
            });
        }
        if targets.is_empty() {
            self.error = Some(Str::SelectFiles.text(self.locale).to_owned());
            self.idle_status();
            return;
        }
        let password = self.password_for(&targets[0].archive);
        self.start_test(targets, password, false);
    }

    pub(crate) fn start_test(
        &mut self,
        targets: Vec<TestTarget>,
        password: Option<String>,
        remember_password: bool,
    ) {
        let status = if targets.len() == 1 {
            Str::Testing.fmt(self.locale, &[("{archive}", &targets[0].archive)])
        } else {
            Str::TestingArchives.fmt(self.locale, &[("{n}", &targets.len().to_string())])
        };
        self.status = Some(status.clone());
        self.error = None;
        let retry = Retry::Password(PasswordRetry::Test {
            targets: targets.clone(),
        });
        let remember = if remember_password {
            password
                .clone()
                .map(|password| (targets[0].archive.clone(), password))
        } else {
            None
        };
        let op = Op::Test { targets, password };
        let running = self.spawn_op(
            OpKind::Test,
            op,
            status,
            Str::TestWorkerDied.text(self.locale),
            OpExtras {
                retry: Some(retry),
                remember,
                path_mode: PathMode::Full,
            },
        );
        self.put_op(running);
    }

    pub(crate) fn operated_names(&self, panel: usize) -> Vec<String> {
        self.panels[panel].selection.operated_names()
    }

    pub(crate) fn submit_benchmark(&mut self) {
        if self.reject_running(OpKind::Benchmark) {
            return;
        }
        let options = self.benchmark.options();
        let status = Str::Benchmarking.text(self.locale).to_owned();
        self.status = Some(status.clone());
        self.error = None;
        self.benchmark.open = false;
        let running = self.spawn_op(
            OpKind::Benchmark,
            Op::Benchmark(options),
            status,
            Str::EngineWorkerDied.text(self.locale),
            OpExtras {
                retry: None,
                remember: None,
                path_mode: PathMode::Full,
            },
        );
        self.put_op(running);
    }

    pub(crate) fn request_hash(&mut self, algorithm: HashAlgorithm) {
        if self.reject_running(OpKind::Hash) {
            return;
        }
        let Some(paths) = self.hash_paths(self.focused_panel) else {
            return;
        };
        let count = paths.len();
        let status = Str::Hashing.fmt(self.locale, &[("{n}", &count.to_string())]);
        self.status = Some(status.clone());
        self.error = None;
        let op = Op::Hash(HashOptions { algorithm, paths });
        let running = self.spawn_op(
            OpKind::Hash,
            op,
            status.clone(),
            Str::EngineWorkerDied.text(self.locale),
            OpExtras {
                retry: None,
                remember: None,
                path_mode: PathMode::Full,
            },
        );
        self.put_op(running);
    }

    pub(crate) fn hash_paths(&mut self, panel: usize) -> Option<Vec<String>> {
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::HashInsideArchive.text(self.locale).to_owned());
            self.idle_status();
            return None;
        }
        let names = self.operated_names(panel);
        if !names.is_empty() {
            let base = self.panels[panel].path.clone();
            return Some(names.iter().map(|name| child_path(&base, name)).collect());
        }
        if let Some(archive) = self.archive.clone() {
            return Some(vec![archive]);
        }
        self.error = Some(Str::SelectFiles.text(self.locale).to_owned());
        self.idle_status();
        None
    }

    pub(crate) fn request_format_info(&mut self) {
        if self.reject_running(OpKind::FormatInfo) {
            return;
        }
        let status = Str::ReadingFormats.text(self.locale).to_owned();
        self.status = Some(status.clone());
        self.error = None;
        let running = self.spawn_op(
            OpKind::FormatInfo,
            Op::FormatInfo,
            status,
            Str::EngineWorkerDied.text(self.locale),
            OpExtras {
                retry: None,
                remember: None,
                path_mode: PathMode::Full,
            },
        );
        self.put_op(running);
    }

    pub(crate) fn request_archive_edit(&mut self, panel: usize, rename: bool) {
        self.focused_panel = panel;
        let kind = if rename {
            OpKind::RenameInArchive
        } else {
            OpKind::DeleteFromArchive
        };
        if self.reject_running(kind) {
            return;
        }
        let target = if let Some(frame) = self.panels[panel].archives.last() {
            let inner = frame.inner.clone();
            let paths = self
                .operated_names(panel)
                .into_iter()
                .map(|name| sevenz_fm_core::archive_member_path(&inner, &name))
                .collect();
            (frame.source.clone(), paths)
        } else if let Some(archive) = self.archive.clone() {
            (archive, self.selected.iter().cloned().collect())
        } else {
            let names = self.operated_names(panel);
            if names.len() != 1 {
                self.error = Some(if names.is_empty() {
                    Str::SelectFiles.text(self.locale).to_owned()
                } else {
                    Str::SelectOneArchive.text(self.locale).to_owned()
                });
                return;
            }
            (child_path(&self.panels[panel].path, &names[0]), Vec::new())
        };
        if target.1.is_empty() && !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::SelectFiles.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        self.archive_edit = ArchiveEditDialog {
            open: true,
            rename,
            archive: target.0,
            paths: target.1,
            entry: self.archive_edit.entry.clone(),
            new_name: String::new(),
        };
        self.archive_edit.entry = self.archive_edit.paths.join(", ");
    }

    pub(crate) fn submit_archive_edit(&mut self) {
        let dialog = self.archive_edit.clone();
        if dialog.archive.is_empty() {
            self.error = Some(Str::NoArchiveSelected.text(self.locale).to_owned());
            return;
        }
        let paths: Vec<String> = dialog
            .entry
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect();
        if paths.is_empty() {
            self.error = Some(Str::EnterEntryName.text(self.locale).to_owned());
            return;
        }
        let kind = if dialog.rename {
            OpKind::RenameInArchive
        } else {
            OpKind::DeleteFromArchive
        };
        if self.reject_running(kind) {
            return;
        }
        let op = if dialog.rename {
            if paths.len() != 1 || dialog.new_name.trim().is_empty() {
                self.error = Some(Str::RenameEmptyName.text(self.locale).to_owned());
                return;
            }
            Op::RenameInArchive {
                archive: dialog.archive,
                pairs: vec![(paths[0].clone(), dialog.new_name.trim().to_owned())],
            }
        } else {
            Op::DeleteFromArchive {
                archive: dialog.archive,
                paths,
            }
        };
        let count = dialog.paths.len().max(1);
        let status = if dialog.rename {
            Str::RenamingInArchive.fmt(self.locale, &[("{n}", &count.to_string())])
        } else {
            Str::DeletingFromArchive.fmt(self.locale, &[("{n}", &count.to_string())])
        };
        self.status = Some(status.clone());
        self.error = None;
        self.archive_edit.open = false;
        let running = self.spawn_op(
            kind,
            op,
            status,
            Str::EngineWorkerDied.text(self.locale),
            OpExtras {
                retry: None,
                remember: None,
                path_mode: PathMode::Full,
            },
        );
        self.put_op(running);
    }

    pub(crate) fn request_copy(&mut self, panel: usize, move_mode: bool) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::CopyInsideArchive.text(self.locale).to_owned());
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        let sources = self.operated_names(panel);
        if sources.is_empty() {
            self.error = Some(Str::NothingSelected.text(self.locale).to_owned());
            return;
        }
        let dest_panel = if self.panel_count == 1 {
            panel
        } else {
            1 - panel
        };
        if !self.panels[dest_panel].archives.is_empty() {
            self.error = Some(Str::CopyIntoArchive.text(self.locale).to_owned());
            return;
        }
        let dest = self.panels[dest_panel].path.clone();
        let info = copy_info_text(self.locale, &self.copy_info(panel, &sources));
        self.error = None;
        self.copy_prompt = CopyPrompt {
            open: true,
            move_mode,
            panel,
            sources,
            dest,
            info,
        };
    }

    pub(crate) fn copy_info(&self, panel: usize, sources: &[String]) -> CopyInfo {
        let panel = &self.panels[panel];
        sevenz_fm_core::copy_info(&panel.entries, &panel.path, sources)
    }

    pub(crate) fn submit_copy(&mut self) {
        let prompt = self.copy_prompt.clone();
        if prompt.dest.trim().is_empty() {
            self.error = Some(Str::ChooseDest.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        let panel = &self.panels[prompt.panel];
        let sources: Vec<String> = prompt
            .sources
            .iter()
            .filter(|name| *name != sevenz_fm_core::PARENT_NAME)
            .map(|name| sevenz_fm_core::child_path(&panel.path, name))
            .collect();
        if sources.is_empty() {
            self.error = Some(Str::NothingSelected.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        self.copy_prompt.open = false;
        let count = sources.len();
        let description = if prompt.move_mode {
            Str::MovingN.fmt(self.locale, &[("{n}", &count.to_string())])
        } else {
            Str::CopyingN.fmt(self.locale, &[("{n}", &count.to_string())])
        };
        let done_status = if prompt.move_mode {
            Str::Moved
        } else {
            Str::Copied
        };
        self.status = Some(description.clone());
        let op = FsOp::Copy {
            sources,
            dest: prompt.dest,
            move_mode: prompt.move_mode,
        };
        self.fs_op = Some(self.spawn_fs_op(
            op,
            description,
            done_status.text(self.locale).to_owned(),
            Str::FileWorkerDied.text(self.locale),
        ));
    }

    pub(crate) fn submit_file_overwrite(&mut self, choice: FileOverwrite) {
        if let Some(op) = &self.fs_op {
            op.answer(choice);
        }
        self.file_overwrite_prompt = FileOverwritePrompt::default();
    }

    pub(crate) fn request_delete(&mut self, panel: usize) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::DeleteInsideArchive.text(self.locale).to_owned());
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        let names = self.operated_names(panel);
        if names.is_empty() {
            self.error = Some(Str::NothingSelected.text(self.locale).to_owned());
            return;
        }
        let paths: Vec<String> = names
            .iter()
            .map(|name| sevenz_fm_core::child_path(&self.panels[panel].path, name))
            .collect();
        let entries = &self.panels[panel].entries;
        let is_dir = |name: &String| {
            entries
                .iter()
                .any(|entry| &entry.name == name && entry.is_dir)
        };
        let (title, message) = if names.len() == 1 {
            let name = &names[0];
            if is_dir(name) {
                (
                    Str::ConfirmFolderDelete,
                    Str::DeleteFolderQuestion.fmt(self.locale, &[("{name}", name)]),
                )
            } else {
                (
                    Str::ConfirmFileDelete,
                    Str::DeleteFileQuestion.fmt(self.locale, &[("{name}", name)]),
                )
            }
        } else {
            (
                Str::ConfirmMultipleDelete,
                Str::DeleteMultipleQuestion.fmt(self.locale, &[("{n}", &names.len().to_string())]),
            )
        };
        self.error = None;
        self.delete_prompt = DeletePrompt {
            open: true,
            panel,
            paths,
            title: title.text(self.locale).to_owned(),
            message,
        };
    }

    pub(crate) fn confirm_delete(&mut self) {
        let prompt = std::mem::take(&mut self.delete_prompt);
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        let count = prompt.paths.len();
        let description = Str::DeletingN.fmt(self.locale, &[("{n}", &count.to_string())]);
        self.status = Some(description.clone());
        let op = FsOp::Delete {
            paths: prompt.paths,
        };
        self.fs_op = Some(self.spawn_fs_op(
            op,
            description,
            Str::Deleted.text(self.locale).to_owned(),
            Str::FileWorkerDied.text(self.locale),
        ));
    }

    pub(crate) fn info_target(&self, panel: usize) -> Option<String> {
        self.panels[panel].selection.info_target()
    }

    pub(crate) fn show_info(&mut self, panel: usize) {
        self.focused_panel = panel;
        if self.panels[panel].selection.selected.len() > 1 {
            let names: Vec<String> = self.panels[panel]
                .selection
                .selected
                .iter()
                .cloned()
                .collect();
            let info = if let Some(frame) = self.panels[panel].archives.last() {
                let entries: Vec<_> = names
                    .iter()
                    .filter_map(|name| {
                        frame
                            .entries
                            .iter()
                            .find(|entry| &entry.path == name)
                            .map(sevenz_fm_core::archive_entry_to_fs)
                    })
                    .collect();
                sevenz_fm_core::copy_info(&entries, &self.panels[panel].path, &names)
            } else {
                sevenz_fm_core::copy_info(
                    &self.panels[panel].entries,
                    &self.panels[panel].path,
                    &names,
                )
            };
            self.info_dialog = InfoDialog {
                open: true,
                title: Str::Properties.text(self.locale).to_owned(),
                rows: aggregated_info_rows(self.locale, &info),
            };
            return;
        }
        let Some(name) = self.info_target(panel) else {
            self.error = Some(Str::SelectOneItem.text(self.locale).to_owned());
            return;
        };
        if let Some(frame) = self.panels[panel].archives.last() {
            let entry_path = if frame.inner.is_empty() {
                name.clone()
            } else {
                format!("{}/{}", frame.inner, name)
            };
            let entry = frame.entries.iter().find(|entry| entry.path == entry_path);
            let full_path = sevenz_fm_core::child_path(&self.panels[panel].path, &name);
            let rows = match entry {
                Some(entry) => sevenz_fm_core::archive_info_rows(&full_path, &name, entry),
                None => vec![
                    (Str::RowName, InfoValue::Text(name.clone())),
                    (Str::RowPath, InfoValue::Text(full_path)),
                ],
            };
            self.error = None;
            self.info_dialog = InfoDialog {
                open: true,
                title: Str::Properties.text(self.locale).to_owned(),
                rows: localized_info_rows(self.locale, rows),
            };
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        if self.info_rx.is_some() {
            self.error = Some(Str::PropertiesAlready.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        let path = sevenz_fm_core::child_path(&self.panels[panel].path, &name);
        let (tx, rx) = mpsc::channel();
        self.info_rx = Some(rx);
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let result = sevenz_fm_core::file_info(Path::new(&path));
            let _ = tx.send(result);
            notify(&ctx);
        });
    }

    pub(crate) fn request_new_folder(&mut self, panel: usize) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::CreateFolderInsideArchive.text(self.locale).to_owned());
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        self.new_folder = NewFolderDialog {
            open: true,
            panel,
            name: Str::NewFolder.text(self.locale).to_owned(),
        };
    }

    pub(crate) fn submit_new_folder(&mut self) {
        let name = self.new_folder.name.trim().to_owned();
        if let Err(error) = sevenz_fm_core::validate_folder_name(&name) {
            self.error = Some(error.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        let path = sevenz_fm_core::child_path(&self.panels[self.new_folder.panel].path, &name);
        self.new_folder.open = false;
        self.error = None;
        self.status = Some(Str::CreatingFolder.text(self.locale).to_owned());
        let op = FsOp::CreateFolder { path };
        self.fs_op = Some(self.spawn_fs_op(
            op,
            Str::CreatingFolder.text(self.locale).to_owned(),
            Str::CreatedFolderStatus.text(self.locale).to_owned(),
            Str::FileWorkerDied.text(self.locale),
        ));
    }

    pub(crate) fn request_create_file(&mut self, panel: usize) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::CreateFileInsideArchive.text(self.locale).to_owned());
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        self.create_file = CreateFileDialog {
            open: true,
            panel,
            name: Str::NewFile.text(self.locale).to_owned(),
        };
    }

    pub(crate) fn submit_create_file(&mut self) {
        let name = self.create_file.name.trim().to_owned();
        if let Err(error) = sevenz_fm_core::validate_folder_name(&name) {
            self.error = Some(error.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        let path = sevenz_fm_core::child_path(&self.panels[self.create_file.panel].path, &name);
        self.create_file.open = false;
        self.error = None;
        self.status = Some(Str::CreatingFile.text(self.locale).to_owned());
        let op = FsOp::CreateFile { path };
        self.fs_op = Some(self.spawn_fs_op(
            op,
            Str::CreatingFile.text(self.locale).to_owned(),
            Str::CreatedFileStatus.text(self.locale).to_owned(),
            Str::FileWorkerDied.text(self.locale),
        ));
    }

    pub(crate) fn spawn_fs_op(
        &mut self,
        op: FsOp,
        description: String,
        done_status: String,
        worker: &'static str,
    ) -> RunningFsOp {
        let (event_tx, event_rx) = mpsc::channel();
        let (cancel_tx, cancel_rx) = mpsc::channel();
        let (answer_tx, answer_rx) = mpsc::channel();
        let create_path = match &op {
            FsOp::CreateFolder { path } => Some(path.clone()),
            _ => None,
        };
        let error_caption = match &op {
            FsOp::CreateFile { .. } => Some(Str::ErrorCreatingFile),
            FsOp::Rename { .. } => Some(Str::ErrorRenaming),
            _ => None,
        };
        let ops = self.fs_ops.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let control = FsOpControl {
                events: event_tx.clone(),
                answers: answer_rx,
                cancel: cancel_rx,
                ctx: ctx.clone(),
            };
            let result = ops(op, control);
            let _ = event_tx.send(FsOpEvent::Finished(result));
            notify(&ctx);
        });
        RunningFsOp {
            description,
            lines: Vec::new(),
            worker,
            rx: event_rx,
            cancel_tx,
            answer_tx,
            done_status,
            create_path,
            error_caption,
        }
    }

    pub(crate) fn refresh_panels(&mut self) {
        for index in 0..self.panel_count {
            let panel = &self.panels[index];
            if panel.list_rx.is_none() && panel.archives.is_empty() {
                let path = panel.path.clone();
                self.begin_panel_listing(index, &path);
            }
        }
    }

    pub(crate) fn remember_folder(&mut self, path: &str) {
        if self.panels[self.focused_panel].path == path
            && self.folder_history.first().map(String::as_str) == Some(path)
        {
            return;
        }
        self.folder_history.retain(|old| old != path);
        self.folder_history.insert(0, path.to_owned());
        self.folder_history.truncate(16);
    }

    pub(crate) fn toggle_flat_view(&mut self, panel: usize) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::CreateFolderInsideArchive.text(self.locale).to_owned());
            return;
        }
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        self.panels[panel].flat = !self.panels[panel].flat;
        let path = self.panels[panel].path.clone();
        self.error = None;
        self.begin_panel_listing(panel, &path);
    }

    pub(crate) fn add_favorite(&mut self, panel: usize) {
        self.focused_panel = panel;
        let path = self.panels[panel].path.clone();
        self.favorites.retain(|old| old != &path);
        self.favorites.insert(0, path);
        self.favorites.truncate(16);
        self.error = None;
        self.status = Some(Str::FavoriteAdded.text(self.locale).to_owned());
    }

    pub(crate) fn set_bookmark(&mut self, panel: usize, index: usize) {
        self.focused_panel = panel;
        if index < self.bookmarks.len() {
            self.bookmarks[index] = Some(self.panels[panel].path.clone());
            self.error = None;
        }
    }

    pub(crate) fn open_bookmark(&mut self, panel: usize, index: usize) {
        self.focused_panel = panel;
        let Some(path) = self.bookmarks.get(index).and_then(Option::as_deref) else {
            return;
        };
        let path = path.to_owned();
        self.navigate_panel(panel, &path);
    }

    pub(crate) fn request_rename(&mut self, panel: usize) {
        self.focused_panel = panel;
        if !self.panels[panel].archives.is_empty() {
            self.error = Some(Str::RenameInsideArchive.text(self.locale).to_owned());
            return;
        }
        let Some(name) = self.panels[panel].selection.info_target() else {
            self.error = Some(Str::SelectOneItem.text(self.locale).to_owned());
            return;
        };
        self.error = None;
        self.rename = RenameDialog {
            open: true,
            panel,
            name: name.clone(),
            input: name,
        };
    }

    pub(crate) fn submit_rename(&mut self) {
        let prompt = std::mem::take(&mut self.rename);
        let name = prompt.input.trim().to_owned();
        if name.is_empty() {
            self.error = Some(Str::RenameEmptyName.text(self.locale).to_owned());
            return;
        }
        if let Err(error) = sevenz_fm_core::validate_folder_name(&name) {
            self.error = Some(match error {
                Str::EnterFolderName => Str::RenameEmptyName.text(self.locale).to_owned(),
                _ => Str::RenameInvalidName.text(self.locale).to_owned(),
            });
            return;
        }
        let original = self.panels[prompt.panel].selection.info_target();
        let Some(name_before) = original else {
            self.error = Some(Str::SelectOneItem.text(self.locale).to_owned());
            return;
        };
        let path = sevenz_fm_core::child_path(&self.panels[prompt.panel].path, &name_before);
        let destination = sevenz_fm_core::child_path(&self.panels[prompt.panel].path, &name);
        if name != name_before && Path::new(&destination).exists() {
            self.error = Some(Str::RenameTargetExists.text(self.locale).to_owned());
            return;
        }
        if self.fs_op.is_some() {
            self.error = Some(Str::FileOpAlready.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        self.status = Some(Str::RenamedStatus.text(self.locale).to_owned());
        self.fs_op = Some(self.spawn_fs_op(
            FsOp::Rename {
                path,
                new_name: name,
            },
            Str::RenamedStatus.text(self.locale).to_owned(),
            Str::RenamedStatus.text(self.locale).to_owned(),
            Str::FileWorkerDied.text(self.locale),
        ));
    }

    pub(crate) fn request_selection_dialog(&mut self, panel: usize, select: bool) {
        self.focused_panel = panel;
        if self.panels[panel].list_rx.is_some() {
            self.error = Some(Str::ListingAlready.text(self.locale).to_owned());
            return;
        }
        self.error = None;
        self.selection_dialog = SelectionDialog {
            open: true,
            panel,
            select,
            mask: "*".to_owned(),
        };
    }

    pub(crate) fn submit_selection(&mut self) {
        let prompt = std::mem::take(&mut self.selection_dialog);
        let entries = self.panels[prompt.panel].entries.clone();
        let selection = &mut self.panels[prompt.panel].selection;
        sevenz_fm_core::select_by_mask(&entries, &prompt.mask, prompt.select, selection);
        self.error = None;
    }

    pub(crate) fn select_by_type_panel(&mut self, panel: usize, select: bool) {
        self.focused_panel = panel;
        let entries = self.panels[panel].entries.clone();
        let Some(focused) = self.panels[panel].selection.focused_row.clone() else {
            self.error = Some(Str::NothingSelected.text(self.locale).to_owned());
            return;
        };
        sevenz_fm_core::select_by_type(
            &entries,
            &focused,
            select,
            &mut self.panels[panel].selection,
        );
        self.error = None;
    }
}
