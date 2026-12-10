use crate::app::localized_info_rows;
use crate::*;

use eframe::egui;
use sevenz_fm_core::OverwriteMode;
use std::io;
use std::sync::mpsc;

fn offer_retry<T>(
    (open, message, retry): (&mut bool, &mut Option<String>, &mut Option<T>),
    text: &str,
    payload: T,
) {
    *open = true;
    *message = Some(text.to_owned());
    *retry = Some(payload);
}

fn take_retry<T>(
    (open, message, retry): (&mut bool, &mut Option<String>, &mut Option<T>),
) -> Option<T> {
    let payload = retry.take();
    *open = false;
    *message = None;
    payload
}

fn clear_retry<T>((open, message, retry): (&mut bool, &mut Option<String>, &mut Option<T>)) {
    *open = false;
    *message = None;
    *retry = None;
}

impl App {
    pub(crate) fn drain_fs_op(&mut self) {
        let Some(op) = self.fs_op.as_mut() else {
            return;
        };
        match op.pump() {
            FsPump::Idle => {}
            FsPump::Conflict(question) => {
                self.file_overwrite_prompt = FileOverwritePrompt {
                    open: true,
                    question: Some(question),
                };
            }
            FsPump::Finished(result) => {
                let Some(op) = self.fs_op.take() else {
                    return;
                };
                self.file_overwrite_prompt = FileOverwritePrompt::default();
                match result {
                    Ok(OpOutcome::Completed) => {
                        self.status = Some(op.done_status);
                        self.error = None;
                        self.refresh_panels();
                    }
                    Ok(OpOutcome::Cancelled) => {
                        self.status = Some(Str::Cancelled.text(self.locale).to_owned());
                        self.error = None;
                        self.refresh_panels();
                    }
                    Err(error) => {
                        self.status = None;
                        let detail = match &op.create_path {
                            Some(path) => format!(
                                "{}\n{}",
                                Str::CannotCreateFolder.fmt(self.locale, &[("{path}", path)]),
                                error
                            ),
                            None => error.to_string(),
                        };
                        self.error = Some(match op.error_caption {
                            Some(caption) => {
                                format!("{}\n{detail}", caption.text(self.locale))
                            }
                            None => detail,
                        });
                    }
                }
            }
        }
    }

    pub(crate) fn drain_info(&mut self) {
        let Some(rx) = &self.info_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(info)) => {
                self.info_rx = None;
                self.error = None;
                self.info_dialog = InfoDialog {
                    open: true,
                    title: Str::Properties.text(self.locale).to_owned(),
                    rows: localized_info_rows(self.locale, sevenz_fm_core::file_info_rows(&info)),
                };
            }
            Ok(Err(error)) => {
                self.info_rx = None;
                self.error = Some(error.to_string());
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.info_rx = None;
                self.error = Some(Str::PropertiesWorkerDied.text(self.locale).to_owned());
            }
        }
    }

    pub(crate) fn password_for(&self, archive: &str) -> Option<String> {
        self.remembered_passwords.get(archive).cloned()
    }

    pub(crate) fn remember_password(&mut self, attempt: Option<(String, String)>) {
        if let Some((archive, password)) = attempt {
            self.remembered_passwords.insert(archive, password);
        }
    }

    pub(crate) fn forget_password(&mut self, archive: &str) {
        if self
            .list_attempt
            .as_ref()
            .is_some_and(|(attempt, _)| attempt == archive)
        {
            self.list_attempt = None;
        }
        self.remembered_passwords.remove(archive);
    }

    pub(crate) fn offer_password_prompt(
        &mut self,
        message: &str,
        retry: Option<PasswordRetry>,
    ) -> bool {
        let Some(retry) = retry else {
            return false;
        };
        if !sevenz_fm_core::is_password_error(message) {
            return false;
        }
        self.forget_password(retry.archive());
        self.password_prompt.archive = retry.archive().to_owned();
        self.password_prompt.password.clear();
        self.password_prompt.show_password = false;
        offer_retry(
            (
                &mut self.password_prompt.open,
                &mut self.password_prompt.message,
                &mut self.password_prompt.retry,
            ),
            message,
            retry,
        );
        true
    }

    pub(crate) fn submit_password(&mut self) {
        let password = std::mem::take(&mut self.password_prompt.password);
        if password.is_empty() {
            self.password_prompt.message =
                Some(Str::EnterPasswordError.text(self.locale).to_owned());
            return;
        }
        if self.password_prompt.retry.is_none() {
            return;
        }
        let Some(retry) = take_retry((
            &mut self.password_prompt.open,
            &mut self.password_prompt.message,
            &mut self.password_prompt.retry,
        )) else {
            return;
        };
        self.error = None;
        match retry {
            PasswordRetry::Open { path } => {
                self.list_attempt = Some((path.clone(), password.clone()));
                self.open_archive_with_password(&path, Some(password));
            }
            PasswordRetry::Extract(mut job) => {
                job.password = Some(password);
                self.start_extract_job(job, None, true);
            }
            PasswordRetry::Test { targets } => self.start_test(targets, Some(password), true),
            PasswordRetry::Mount { panel, mut request } => {
                request.password = Some(password);
                self.mount_panel_archive(panel, *request);
            }
        }
    }

    pub(crate) fn cancel_password(&mut self) {
        clear_retry((
            &mut self.password_prompt.open,
            &mut self.password_prompt.message,
            &mut self.password_prompt.retry,
        ));
        self.password_prompt.archive.clear();
        self.password_prompt.password.clear();
        self.password_prompt.show_password = false;
        self.error = None;
        self.idle_status();
    }

    pub(crate) fn offer_overwrite_prompt(
        &mut self,
        message: &str,
        retry: Option<ExtractJob>,
    ) -> bool {
        let Some(retry) = retry else {
            return false;
        };
        if !sevenz_fm_core::is_overwrite_error(message) {
            return false;
        }
        self.overwrite_prompt.archive = retry.archive.clone();
        offer_retry(
            (
                &mut self.overwrite_prompt.open,
                &mut self.overwrite_prompt.message,
                &mut self.overwrite_prompt.retry,
            ),
            message,
            retry,
        );
        true
    }

    pub(crate) fn submit_overwrite(&mut self, mode: OverwriteMode) {
        if self.overwrite_prompt.retry.is_none() {
            return;
        }
        let Some(job) = take_retry((
            &mut self.overwrite_prompt.open,
            &mut self.overwrite_prompt.message,
            &mut self.overwrite_prompt.retry,
        )) else {
            return;
        };
        self.error = None;
        self.start_extract_job(job, Some(mode), false);
    }

    pub(crate) fn cancel_overwrite(&mut self) {
        clear_retry((
            &mut self.overwrite_prompt.open,
            &mut self.overwrite_prompt.message,
            &mut self.overwrite_prompt.retry,
        ));
        self.overwrite_prompt.archive.clear();
        self.error = None;
        self.idle_status();
    }

    pub(crate) fn add_dropped_files(&mut self, ctx: &egui::Context) {
        let paths: Vec<String> = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().display().to_string())
                .collect()
        });
        if !paths.is_empty() {
            self.dispatch(Command::OpenAddDialogForDropped { paths });
        }
    }

    pub(crate) fn ops_running(&self) -> bool {
        self.ops.as_ref().is_some_and(|ops| !ops.is_empty())
    }

    pub(crate) fn idle_status(&mut self) {
        if self.dialog_rx.is_none()
            && self.list_rx.is_none()
            && self.info_rx.is_none()
            && !self.ops_running()
            && self.fs_op.is_none()
        {
            self.status = None;
        }
    }

    pub(crate) fn drain_dialog(&mut self) {
        let Some(rx) = &self.dialog_rx else {
            return;
        };
        match rx.try_recv() {
            Ok((kind, Some(paths))) => {
                self.dialog_rx = None;
                self.dialog_pending = None;
                let picked: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
                if picked.is_empty() {
                    return;
                }
                let command = match kind {
                    DialogKind::OpenArchive => Command::OpenArchive {
                        path: picked[0].clone(),
                    },
                    DialogKind::PanelExtractDestination => Command::SetPanelExtractDestination {
                        path: picked[0].clone(),
                    },
                    DialogKind::AddArchivePath => Command::SetAddArchivePath {
                        path: picked[0].clone(),
                    },
                    DialogKind::AddFiles => Command::AddFilesToAddDialog { paths: picked },
                    DialogKind::AddFolder => Command::AddFolderToAddDialog {
                        path: picked[0].clone(),
                    },
                    DialogKind::CopyDestination => Command::SetCopyDestination {
                        path: picked[0].clone(),
                    },
                    DialogKind::SplitDestination => Command::SetSplitDestination {
                        path: picked[0].clone(),
                    },
                    DialogKind::CombineDestination => Command::SetCombineDestination {
                        path: picked[0].clone(),
                    },
                    DialogKind::OptionsWorkFolder => Command::SetWorkFolderPath {
                        path: picked[0].clone(),
                    },
                    DialogKind::EditorViewer => Command::SetEditorViewer {
                        path: picked[0].clone(),
                    },
                    DialogKind::EditorEditor => Command::SetEditorEditor {
                        path: picked[0].clone(),
                    },
                    DialogKind::EditorDiff => Command::SetEditorDiff {
                        path: picked[0].clone(),
                    },
                };
                self.dispatch(command);
            }
            Ok((_, None)) => {
                self.dialog_rx = None;
                self.dialog_pending = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.dialog_rx = None;
                self.dialog_pending = None;
                self.error = Some(Str::DialogWorkerDied.text(self.locale).to_owned());
            }
        }
    }

    pub(crate) fn drain_listing(&mut self) {
        let Some(rx) = &self.list_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(entries)) => {
                self.list_rx = None;
                self.entries = entries;
                self.error = None;
                let attempt = self.list_attempt.take();
                self.remember_password(attempt);
                self.idle_status();
            }
            Ok(Err(e)) => {
                self.list_rx = None;
                self.entries.clear();
                self.list_attempt = None;
                let message = e.to_string();
                if let Some(archive) = self.archive.clone() {
                    self.offer_password_prompt(
                        &message,
                        Some(PasswordRetry::Open { path: archive }),
                    );
                }
                self.error = Some(message);
                self.idle_status();
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.list_rx = None;
                self.entries.clear();
                self.error = Some(Str::ListingWorkerDied.text(self.locale).to_owned());
                self.idle_status();
            }
        }
    }

    pub(crate) fn drain_panel_listings(&mut self) {
        for index in 0..2 {
            let Some(rx) = &self.panels[index].list_rx else {
                continue;
            };
            let outcome = match rx.try_recv() {
                Ok(outcome) => Some(outcome),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some(panel::PanelListing::Real(Err(
                    io::Error::other(Str::PanelListingWorkerDied.text(self.locale)),
                ))),
            };
            let Some(outcome) = outcome else {
                continue;
            };
            match outcome {
                panel::PanelListing::Real(result) => {
                    let panel = &mut self.panels[index];
                    panel.list_rx = None;
                    panel.pending_path = None;
                    panel.listed_once = true;
                    match result {
                        Ok(entries) => {
                            panel.entries = entries;
                        }
                        Err(e) => {
                            panel.entries.clear();
                            self.error = Some(e.to_string());
                        }
                    }
                }
                panel::PanelListing::Mount { request, result } => {
                    let request = *request;
                    match result {
                        Ok(mount) => {
                            let panel = &mut self.panels[index];
                            panel.list_rx = None;
                            if request.nested.is_none() {
                                panel.archives.clear();
                            }
                            panel.archives.push(panel::ArchiveFrame {
                                logical: request.logical,
                                source: mount.source,
                                inner: request.inner,
                                entries: mount.entries,
                                password: request.password,
                                temp: mount.temp_dir.map(panel::TempDir),
                            });
                            panel.apply_archive_frame();
                            panel.listed_once = true;
                            self.error = None;
                        }
                        Err(e) => {
                            {
                                let panel = &mut self.panels[index];
                                panel.list_rx = None;
                                panel.pending_path = None;
                            }
                            let message = e.to_string();
                            self.offer_password_prompt(
                                &message,
                                Some(PasswordRetry::Mount {
                                    panel: index,
                                    request: Box::new(request),
                                }),
                            );
                            self.error = Some(message);
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn drain_panel_tree_listings(&mut self) {
        for index in 0..2 {
            let mut finished = Vec::new();
            {
                let panel = &mut self.panels[index];
                let mut cursor = 0;
                while cursor < panel.tree_rx.len() {
                    let outcome = match panel.tree_rx[cursor].1.try_recv() {
                        Ok(result) => Some(result),
                        Err(mpsc::TryRecvError::Empty) => {
                            cursor += 1;
                            None
                        }
                        Err(mpsc::TryRecvError::Disconnected) => {
                            Some(Err(io::Error::other(Str::TreeWorkerDied.text(self.locale))))
                        }
                    };
                    if let Some(result) = outcome {
                        let (path, _) = panel.tree_rx.swap_remove(cursor);
                        finished.push((path, result));
                    }
                }
            }
            for (path, result) in finished {
                match result {
                    Ok(entries) => {
                        let children = entries
                            .into_iter()
                            .filter(|entry| entry.is_dir)
                            .map(|entry| sevenz_fm_core::child_path(&path, &entry.name))
                            .collect();
                        self.panels[index].tree.apply_children(&path, children);
                    }
                    Err(e) => {
                        self.panels[index].tree.fail(&path);
                        self.error = Some(e.to_string());
                    }
                }
            }
        }
    }

    pub(crate) fn address_focus_key_command(&self, ctx: &egui::Context) -> Option<Command> {
        if ctx.input(|i| {
            (i.key_pressed(egui::Key::F1) || i.key_pressed(egui::Key::F2))
                && i.modifiers.alt
                && !i.modifiers.ctrl
                && !i.modifiers.shift
        }) {
            let panel = ctx.input(|i| if i.key_pressed(egui::Key::F1) { 0 } else { 1 });
            Some(Command::FocusAddressBar {
                panel: if self.panel_count == 1 {
                    self.focused_panel
                } else {
                    panel
                },
            })
        } else {
            None
        }
    }

    pub(crate) fn panel_key_command(&mut self, ctx: &egui::Context) -> Option<Command> {
        if ctx.input(|i| {
            i.key_pressed(egui::Key::F9)
                && !i.modifiers.ctrl
                && !i.modifiers.alt
                && !i.modifiers.shift
        }) {
            Some(Command::TogglePanels)
        } else if ctx.input(|i| {
            i.key_pressed(egui::Key::F1)
                && !i.modifiers.ctrl
                && !i.modifiers.alt
                && !i.modifiers.shift
        }) {
            Some(Command::ShowHelp)
        } else if ctx.input(|i| {
            i.key_pressed(egui::Key::Tab)
                && !i.modifiers.ctrl
                && !i.modifiers.alt
                && !i.modifiers.shift
        }) {
            if self.panel_count == 2 {
                Some(Command::FocusPanel {
                    panel: 1 - self.focused_panel,
                })
            } else {
                None
            }
        } else if ctx.input(|i| {
            i.key_pressed(egui::Key::B)
                && i.modifiers.ctrl
                && !i.modifiers.alt
                && !i.modifiers.shift
        }) {
            Some(Command::ToggleTree)
        } else if ctx.input(|i| {
            i.key_pressed(egui::Key::H)
                && i.modifiers.ctrl
                && !i.modifiers.alt
                && !i.modifiers.shift
        }) {
            Some(Command::SetViewOption {
                option: ViewOption::ShowHidden,
                enabled: !self.view_options.show_hidden,
            })
        } else if self.archive.is_some() {
            None
        } else {
            let index = self.focused_panel;
            let panel = &self.panels[index];
            let digits = [
                egui::Key::Num0,
                egui::Key::Num1,
                egui::Key::Num2,
                egui::Key::Num3,
                egui::Key::Num4,
                egui::Key::Num5,
                egui::Key::Num6,
                egui::Key::Num7,
                egui::Key::Num8,
                egui::Key::Num9,
            ];
            if let Some((slot, set)) = ctx.input(|i| {
                digits
                    .iter()
                    .position(|key| i.key_pressed(*key))
                    .map(|slot| (slot, i.modifiers.shift))
            }) && ctx.input(|i| i.modifiers.alt && !i.modifiers.ctrl)
            {
                Some(if set {
                    Command::SetBookmark {
                        panel: index,
                        index: slot,
                    }
                } else {
                    Command::OpenBookmark {
                        panel: index,
                        index: slot,
                    }
                })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::Enter)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                panel.selection.focused_row.as_deref().and_then(|name| {
                    if name == sevenz_fm_core::PARENT_NAME {
                        sevenz_fm_core::parent_path(&panel.path)
                            .map(|path| Command::NavigatePanel { panel: index, path })
                    } else {
                        match panel.entries.iter().find(|e| e.name == name) {
                            Some(entry) if entry.is_dir => Some(Command::NavigatePanel {
                                panel: index,
                                path: sevenz_fm_core::child_path(&panel.path, name),
                            }),
                            Some(_) if sevenz_fm_core::is_archive_candidate(name) => {
                                Some(Command::OpenPanelEntry {
                                    panel: index,
                                    name: name.to_owned(),
                                })
                            }
                            _ => None,
                        }
                    }
                })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::PageDown)
                    && i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                panel.selection.focused_row.as_deref().and_then(|name| {
                    sevenz_fm_core::is_archive_candidate(name).then(|| Command::OpenPanelEntry {
                        panel: index,
                        name: name.to_owned(),
                    })
                })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::Enter)
                    && i.modifiers.shift
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
            }) {
                panel.selection.focused_row.as_deref().and_then(|name| {
                    panel
                        .entries
                        .iter()
                        .find(|entry| entry.name == name && !entry.is_dir)
                        .map(|_| Command::LaunchTool {
                            kind: ExternalTool::OpenOutside,
                            panel: index,
                        })
                })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::Backspace)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                sevenz_fm_core::parent_path(&panel.path)
                    .map(|path| Command::NavigatePanel { panel: index, path })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::A)
                    && i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::SelectAllPanel { panel: index })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::F3)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::LaunchTool {
                    kind: ExternalTool::Viewer,
                    panel: index,
                })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::F4)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::LaunchTool {
                    kind: ExternalTool::Editor,
                    panel: index,
                })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::F5)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::RequestCopy { panel: index })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::F6)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::RequestMove { panel: index })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::F7)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::OpenNewFolder { panel: index })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::Delete) && !i.modifiers.ctrl && !i.modifiers.alt
            }) {
                Some(Command::RequestDelete { panel: index })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::N)
                    && i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::OpenCreateFile { panel: index })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::Insert)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::ToggleFocusedPanelRow { panel: index })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::Enter)
                    && i.modifiers.alt
                    && !i.modifiers.ctrl
                    && !i.modifiers.shift
            }) {
                Some(Command::ShowInfo { panel: index })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::F2)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::OpenRename { panel: index })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::F12)
                    && i.modifiers.alt
                    && !i.modifiers.ctrl
                    && !i.modifiers.shift
            }) {
                Some(Command::OpenFoldersHistory)
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::R)
                    && i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::RefreshPanels)
            } else if let Some((alt, shift)) = ctx.input(|i| {
                if (i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Minus))
                    && !i.modifiers.ctrl
                    && !(i.modifiers.alt && i.modifiers.shift)
                {
                    Some((i.modifiers.alt, i.modifiers.shift))
                } else {
                    None
                }
            }) {
                let select = ctx.input(|i| i.key_pressed(egui::Key::Plus));
                Some(if alt {
                    Command::SelectByType {
                        panel: index,
                        select,
                    }
                } else if shift {
                    if select {
                        Command::SelectAllPanel { panel: index }
                    } else {
                        Command::DeselectAllPanel { panel: index }
                    }
                } else {
                    Command::OpenSelectionDialog {
                        panel: index,
                        select,
                    }
                })
            } else if let Some((delta, shift)) = ctx.input(|i| {
                if (i.key_pressed(egui::Key::ArrowUp) || i.key_pressed(egui::Key::ArrowDown))
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                {
                    Some((
                        if i.key_pressed(egui::Key::ArrowDown) {
                            1
                        } else {
                            -1
                        },
                        i.modifiers.shift,
                    ))
                } else {
                    None
                }
            }) {
                Some(Command::MovePanelFocus {
                    panel: index,
                    delta,
                    shift,
                })
            } else if ctx.input(|i| {
                (i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowRight))
                    && i.modifiers.alt
                    && !i.modifiers.ctrl
                    && !i.modifiers.shift
            }) && self.panel_count == 2
            {
                panel
                    .selection
                    .focused_row
                    .as_deref()
                    .and_then(|name| {
                        if name == sevenz_fm_core::PARENT_NAME {
                            sevenz_fm_core::parent_path(&panel.path)
                        } else if panel
                            .entries
                            .iter()
                            .find(|entry| entry.name == name)
                            .is_some_and(|entry| entry.is_dir)
                        {
                            Some(sevenz_fm_core::child_path(&panel.path, name))
                        } else {
                            None
                        }
                    })
                    .map(|path| Command::NavigateOtherPanel {
                        panel: 1 - index,
                        path,
                    })
            } else if let Some(delta) = ctx.input(|i| {
                if (i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowRight))
                    && i.modifiers.shift
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                {
                    Some(if i.key_pressed(egui::Key::ArrowRight) {
                        1
                    } else {
                        -1
                    })
                } else {
                    None
                }
            }) {
                Some(Command::MovePanelFocus {
                    panel: index,
                    delta,
                    shift: true,
                })
            } else if ctx.input(|i| {
                i.key_pressed(egui::Key::PageDown)
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            }) {
                Some(Command::MovePanelFocus {
                    panel: index,
                    delta: 10,
                    shift: false,
                })
            } else {
                None
            }
        }
    }

    pub(crate) fn finish_op(
        &mut self,
        kind: OpKind,
        result: io::Result<OpOutcome>,
        retry: Option<Retry>,
        remember: Option<(String, String)>,
        lines: Vec<String>,
    ) {
        match result {
            Ok(OpOutcome::Completed) => {
                self.remember_password(remember);
                self.status = Some(kind.done_status().text(self.locale).to_owned());
                if matches!(kind, OpKind::Hash | OpKind::Benchmark | OpKind::FormatInfo) {
                    self.engine_output = EngineOutput {
                        open: true,
                        title: if kind == OpKind::Hash {
                            Str::ChecksumInformation.text(self.locale).to_owned()
                        } else if kind == OpKind::Benchmark {
                            Str::MenuBenchmark.text(self.locale).to_owned()
                        } else {
                            Str::MenuFormatInfo.text(self.locale).to_owned()
                        },
                        lines,
                        checksum: kind == OpKind::Hash,
                    };
                }
            }
            Ok(OpOutcome::Cancelled) => {
                self.status = Some(Str::Cancelled.text(self.locale).to_owned());
                self.error = None;
            }
            Err(e) => {
                let message = e.to_string();
                match retry {
                    Some(Retry::Password(retry)) => {
                        self.offer_password_prompt(&message, Some(retry));
                    }
                    Some(Retry::Extract(job)) => {
                        let password_retry = PasswordRetry::Extract(job.clone());
                        if !self.offer_password_prompt(&message, Some(password_retry)) {
                            self.offer_overwrite_prompt(&message, Some(job));
                        }
                    }
                    None => {}
                }
                self.error = Some(message);
                self.idle_status();
            }
        }
    }

    pub(crate) fn drain_op(&mut self) {
        let Some(ops) = self.ops.as_mut() else {
            return;
        };
        let mut finished = Vec::new();
        for (kind, op) in ops.iter_mut() {
            if let Some(result) = op.pump() {
                finished.push((
                    *kind,
                    result,
                    op.retry.take(),
                    op.remember.take(),
                    std::mem::take(&mut op.result),
                ));
            }
        }
        for (kind, result, retry, remember, lines) in finished {
            if let Some(ops) = &mut self.ops {
                ops.remove(&kind);
            }
            self.finish_op(kind, result, retry, remember, lines);
        }
    }
}
