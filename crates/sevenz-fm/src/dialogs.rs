use crate::*;

use eframe::egui;
use sevenz_fm_core::{Format, Level, Method, OverwriteMode, ProgressCounts, UpdateMode};
use std::path::Path;

pub(crate) fn language_name(locale: Locale) -> Str {
    match locale {
        Locale::En => Str::LocaleEnglish,
        Locale::PtBr => Str::LocalePtBr,
        Locale::Es => Str::LocaleEs,
        Locale::ZhCn => Str::LocaleZhCn,
        Locale::Ru => Str::LocaleRu,
        Locale::De => Str::LocaleDe,
        Locale::Fr => Str::LocaleFr,
    }
}

fn overwrite_mode_label(mode: Option<OverwriteMode>, locale: Locale) -> &'static str {
    match mode {
        None => Str::OverwriteAsk.text(locale),
        Some(OverwriteMode::Overwrite) => Str::OverwriteWithoutPrompt.text(locale),
        Some(OverwriteMode::Skip) => Str::OverwriteSkip.text(locale),
        Some(OverwriteMode::RenameNew) => Str::OverwriteAutoRename.text(locale),
        Some(OverwriteMode::RenameExisting) => Str::OverwriteRenameExisting.text(locale),
    }
}

impl App {
    pub(crate) fn render_progress(&mut self, ctx: &egui::Context, locale: Locale) {
        let mut cancel = false;
        if let Some(ops) = &self.ops {
            for (kind, op) in ops {
                let id = format!("progress-{kind:?}");
                let title = match kind {
                    OpKind::Test => Str::ProgressTesting.text(locale),
                    OpKind::Hash => Str::ChecksumCalculating.text(locale),
                    _ => Str::Progress.text(locale),
                };
                let description = op.description.clone();
                let lines = op.lines.clone();
                let counts = op.counts;
                ui_kit::window(
                    ctx,
                    title,
                    ui_kit::WindowSpec {
                        resizable: true,
                        collapsible: false,
                        id: Some(egui::Id::unique(id)),
                        open: None,
                        width: None,
                    },
                    |ui| {
                        ui_kit::progress_body(
                            ui,
                            &description,
                            &lines,
                            counts,
                            locale,
                            &mut cancel,
                        );
                    },
                );
            }
        }
        if let Some(op) = &self.fs_op {
            let description = op.description.clone();
            let lines = op.lines.clone();
            ui_kit::window(
                ctx,
                Str::Progress.text(locale),
                ui_kit::WindowSpec {
                    resizable: true,
                    collapsible: false,
                    id: Some(egui::Id::unique("progress-file")),
                    open: None,
                    width: None,
                },
                |ui| {
                    ui_kit::progress_body(
                        ui,
                        &description,
                        &lines,
                        ProgressCounts::default(),
                        locale,
                        &mut cancel,
                    );
                },
            );
        }
        if cancel {
            self.dispatch(Command::RequestCancel);
        }
        if self.cancel_confirm && (self.ops.is_some() || self.fs_op.is_some()) {
            let mut confirm = false;
            let mut dismiss = false;
            ui_kit::prompt_window(ctx, Str::ProgressAskCancel.text(locale), false, |ui| {
                match ui_kit::choice_row(ui, &[Str::Yes.text(locale), Str::No.text(locale)]) {
                    Some(0) => confirm = true,
                    Some(_) => dismiss = true,
                    None => {}
                }
            });
            if confirm {
                self.dispatch(Command::ConfirmCancel);
            } else if dismiss {
                self.dispatch(Command::DismissCancel);
            }
        }
    }

    pub(crate) fn render_password_prompt(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.password_prompt.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        let message = self.password_prompt.message.clone();
        ui_kit::prompt_window(ctx, Str::EnterPasswordWindow.text(locale), false, |ui| {
            if let Some(message) = &message {
                ui_kit::error_label(ui, message);
            }
            ui.horizontal(|ui| {
                ui.strong(Str::EnterPasswordLabel.text(locale));
                ui_kit::masked_field(
                    ui,
                    &mut self.password_prompt.password,
                    Str::PasswordHint.text(locale),
                    !self.password_prompt.show_password,
                    None,
                );
                ui.checkbox(
                    &mut self.password_prompt.show_password,
                    Str::ShowPassword.text(locale),
                );
            });
            match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                Some(0) => submit = true,
                Some(_) => cancel = true,
                None => {}
            }
        });
        if submit {
            self.dispatch(Command::SubmitPassword);
        }
        if cancel {
            self.dispatch(Command::CancelPassword);
        }
    }

    pub(crate) fn render_overwrite_prompt(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.overwrite_prompt.open {
            return;
        }
        let mut submit = None;
        let mut cancel = false;
        let message = self.overwrite_prompt.message.clone();
        ui_kit::prompt_window(ctx, Str::ConfirmFileReplace.text(locale), false, |ui| {
            ui.strong(Str::DestinationContains.text(locale));
            ui.label(Str::ReplaceQuestionWithThis.text(locale));
            if let Some(message) = &message {
                ui_kit::error_label(ui, message);
            }
            ui.weak(Str::ExtractionScope.text(locale));
            match ui_kit::choice_row(
                ui,
                &[
                    Str::Yes.text(locale),
                    Str::YesToAll.text(locale),
                    Str::AutoRename.text(locale),
                ],
            ) {
                Some(0 | 1) => submit = Some(OverwriteMode::Overwrite),
                Some(_) => submit = Some(OverwriteMode::RenameNew),
                None => {}
            }
            match ui_kit::choice_row(
                ui,
                &[
                    Str::No.text(locale),
                    Str::NoToAll.text(locale),
                    Str::Cancel.text(locale),
                ],
            ) {
                Some(0 | 1) => submit = Some(OverwriteMode::Skip),
                Some(_) => cancel = true,
                None => {}
            }
        });
        if let Some(mode) = submit {
            self.dispatch(Command::SubmitOverwrite { mode });
        }
        if cancel {
            self.dispatch(Command::CancelOverwrite);
        }
    }

    pub(crate) fn render_copy_prompt(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.copy_prompt.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        let mut browse = false;
        let title = if self.copy_prompt.move_mode {
            Str::MoveTitle.text(locale)
        } else {
            Str::CopyTitle.text(locale)
        };
        let static_text = if self.copy_prompt.move_mode {
            Str::MoveTo.text(locale)
        } else {
            Str::CopyTo.text(locale)
        };
        ui_kit::prompt_window(ctx, title, true, |ui| {
            if ui_kit::dialog_field_row(
                ui,
                &mut self.copy_prompt.dest,
                static_text,
                Str::DestinationFolder.text(locale),
                Some("..."),
            ) {
                browse = true;
            }
            ui.add_space(4.0);
            ui.monospace(&self.copy_prompt.info);
            match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                Some(0) => submit = true,
                Some(_) => cancel = true,
                None => {}
            }
        });
        if browse {
            self.dispatch(Command::RequestDialog {
                kind: DialogKind::CopyDestination,
            });
        }
        if submit {
            self.dispatch(Command::SubmitCopy);
        }
        if cancel {
            self.dispatch(Command::CancelCopy);
        }
    }

    pub(crate) fn render_file_overwrite_prompt(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.file_overwrite_prompt.open {
            return;
        }
        let question = self.file_overwrite_prompt.question.clone();
        let mut choice = None;
        ui_kit::prompt_window(ctx, Str::ConfirmFileReplace.text(locale), false, |ui| {
            ui.strong(Str::DestinationContains.text(locale));
            ui.label(Str::ReplaceQuestion.text(locale));
            if let Some(question) = &question {
                ui.monospace(&question.destination);
                let mut details = String::new();
                if let Some(size) = question.existing_size {
                    details.push_str(&Str::Bytes.fmt(locale, &[("{n}", &size.to_string())]));
                }
                if let Some(modified) = question.existing_modified {
                    if !details.is_empty() {
                        details.push_str(", ");
                    }
                    details.push_str(&sevenz_fm_core::format_modified(modified));
                }
                if !details.is_empty() {
                    ui.weak(details);
                }
            }
            ui.label(Str::WithThisOne.text(locale));
            if let Some(question) = &question {
                ui.monospace(&question.source);
                if let Some(size) = question.new_size {
                    ui.weak(Str::Bytes.fmt(locale, &[("{n}", &size.to_string())]));
                }
            }
            match ui_kit::choice_row(
                ui,
                &[
                    Str::Yes.text(locale),
                    Str::YesToAll.text(locale),
                    Str::AutoRename.text(locale),
                ],
            ) {
                Some(0) => choice = Some(FileOverwrite::Yes),
                Some(1) => choice = Some(FileOverwrite::YesToAll),
                Some(_) => choice = Some(FileOverwrite::AutoRename),
                None => {}
            }
            match ui_kit::choice_row(
                ui,
                &[
                    Str::No.text(locale),
                    Str::NoToAll.text(locale),
                    Str::Cancel.text(locale),
                ],
            ) {
                Some(0) => choice = Some(FileOverwrite::No),
                Some(1) => choice = Some(FileOverwrite::NoToAll),
                Some(_) => choice = Some(FileOverwrite::Cancel),
                None => {}
            }
        });
        if let Some(choice) = choice {
            self.dispatch(Command::SubmitFileOverwrite { choice });
        }
    }

    pub(crate) fn render_delete_prompt(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.delete_prompt.open {
            return;
        }
        let mut confirm = false;
        let mut cancel = false;
        let title = self.delete_prompt.title.clone();
        let message = self.delete_prompt.message.clone();
        ui_kit::prompt_window(ctx, title, false, |ui| {
            ui.label(message);
            match ui_kit::choice_row(
                ui,
                &[
                    Str::Yes.text(locale),
                    Str::No.text(locale),
                    Str::Cancel.text(locale),
                ],
            ) {
                Some(0) => confirm = true,
                Some(_) => cancel = true,
                None => {}
            }
        });
        if confirm {
            self.dispatch(Command::ConfirmDelete);
        } else if cancel {
            self.dispatch(Command::CancelDelete);
        }
    }

    pub(crate) fn render_new_folder_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.new_folder.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        ui_kit::prompt_window(ctx, Str::CreateFolder.text(locale), true, |ui| {
            ui_kit::dialog_field_row(
                ui,
                &mut self.new_folder.name,
                Str::FolderName.text(locale),
                Str::FolderNameHint.text(locale),
                None,
            );
            match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                Some(0) => submit = true,
                Some(_) => cancel = true,
                None => {}
            }
        });
        if submit {
            self.dispatch(Command::SubmitNewFolder);
        }
        if cancel {
            self.dispatch(Command::CancelNewFolder);
        }
    }

    pub(crate) fn render_split_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.split.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        let mut browse = false;
        let name = Path::new(&self.split.source)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let title = format!("{} {name}", Str::SplitTitle.text(locale));
        ui_kit::prompt_window(ctx, &title, true, |ui| {
            if ui_kit::dialog_field_row(
                ui,
                &mut self.split.destination,
                Str::SplitToLabel.text(locale),
                Str::DestinationFolder.text(locale),
                Some("..."),
            ) {
                browse = true;
            }
            ui_kit::dialog_field_row(
                ui,
                &mut self.split.volume,
                Str::SplitVolumeLabel.text(locale),
                Str::SplitVolumeHint.text(locale),
                None,
            );
            match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                Some(0) => submit = true,
                Some(_) => cancel = true,
                None => {}
            }
        });
        if browse {
            self.dispatch(Command::RequestDialog {
                kind: DialogKind::SplitDestination,
            });
        }
        if submit {
            self.dispatch(Command::SubmitSplit);
        }
        if cancel {
            self.dispatch(Command::CancelSplit);
        }
    }

    pub(crate) fn render_combine_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.combine.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        let mut browse = false;
        let name = self
            .combine
            .parts
            .first()
            .map(|part| {
                Path::new(part)
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        let title = format!("{} {name}", Str::CombineTitle.text(locale));
        ui_kit::prompt_window(ctx, &title, true, |ui| {
            if ui_kit::dialog_field_row(
                ui,
                &mut self.combine.destination,
                Str::CombineToLabel.text(locale),
                Str::DestinationFolder.text(locale),
                Some("..."),
            ) {
                browse = true;
            }
            ui.add_space(4.0);
            ui.monospace(&self.combine.info);
            match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                Some(0) => submit = true,
                Some(_) => cancel = true,
                None => {}
            }
        });
        if browse {
            self.dispatch(Command::RequestDialog {
                kind: DialogKind::CombineDestination,
            });
        }
        if submit {
            self.dispatch(Command::SubmitCombine);
        }
        if cancel {
            self.dispatch(Command::CancelCombine);
        }
    }

    pub(crate) fn render_create_file_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.create_file.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        ui_kit::prompt_window(ctx, Str::MenuCreateFile.text(locale), true, |ui| {
            ui_kit::dialog_field_row(
                ui,
                &mut self.create_file.name,
                Str::FileName.text(locale),
                Str::FileNameHint.text(locale),
                None,
            );
            match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                Some(0) => submit = true,
                Some(_) => cancel = true,
                None => {}
            }
        });
        if submit {
            self.dispatch(Command::SubmitCreateFile);
        }
        if cancel {
            self.dispatch(Command::CancelCreateFile);
        }
    }

    pub(crate) fn render_rename_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.rename.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        ui_kit::prompt_window(ctx, Str::RenameTitle.text(locale), false, |ui| {
            ui_kit::named_field_row(
                ui,
                &mut self.rename.input,
                Str::RenameLabel.text(locale),
                Str::RenameLabel.text(locale),
                200.0,
                true,
            );
            match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                Some(0) => submit = true,
                Some(_) => cancel = true,
                None => {}
            }
        });
        if submit {
            self.dispatch(Command::SubmitRename);
        }
        if cancel {
            self.dispatch(Command::CancelRename);
        }
    }

    pub(crate) fn render_selection_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.selection_dialog.open {
            return;
        }
        let title = if self.selection_dialog.select {
            Str::MenuSelect
        } else {
            Str::MenuDeselect
        };
        let mut submit = false;
        let mut cancel = false;
        ui_kit::prompt_window(ctx, title.text(locale), true, |ui| {
            ui_kit::dialog_field_row(
                ui,
                &mut self.selection_dialog.mask,
                Str::SelectMaskLabel.text(locale),
                Str::SelectMaskLabel.text(locale),
                None,
            );
            match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                Some(0) => submit = true,
                Some(_) => cancel = true,
                None => {}
            }
        });
        if submit {
            self.dispatch(Command::SubmitSelection);
        }
        if cancel {
            self.dispatch(Command::CancelSelection);
        }
    }

    pub(crate) fn render_folder_history(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.history_open {
            return;
        }
        let mut open = !ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let mut navigate: Option<String> = None;
        let mut remove: Option<String> = None;
        let paths = self.folder_history.clone();
        ui_kit::window(
            ctx,
            Str::FoldersHistoryTitle.text(locale),
            ui_kit::WindowSpec {
                resizable: true,
                collapsible: false,
                id: None,
                open: Some(&mut open),
                width: None,
            },
            |ui| {
                for path in paths {
                    let (open, delete) =
                        ui_kit::history_row(ui, &path, Str::MenuDelete.text(locale));
                    if open {
                        navigate = Some(path.clone());
                    }
                    if delete {
                        remove = Some(path);
                    }
                }
            },
        );
        if let Some(path) = navigate {
            self.dispatch(Command::NavigatePanel {
                panel: self.focused_panel,
                path,
            });
        }
        if let Some(path) = remove {
            self.dispatch(Command::RemoveFolderHistory { path });
        }
        if !open {
            self.history_open = false;
        }
    }

    pub(crate) fn render_about(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.about_open {
            return;
        }
        let mut open = true;
        let mut close = false;
        ui_kit::window(
            ctx,
            Str::AboutTitle.text(locale),
            ui_kit::WindowSpec {
                resizable: false,
                collapsible: false,
                id: None,
                open: Some(&mut open),
                width: None,
            },
            |ui| {
                ui.label(Str::AboutVersion.text(locale));
                ui.label(Str::AboutDate.text(locale));
                ui.label(Str::AboutCopyright.text(locale));
                ui.label(Str::AboutFreeSoftware.text(locale));
                ui.horizontal(|ui| {
                    if ui.button(Str::Ok.text(locale)).clicked() {
                        close = true;
                    }
                    ui.hyperlink_to(Str::AboutHomepage.text(locale), "https://www.7-zip.org/");
                });
                theme::bevel_frame(ui.painter(), ui.min_rect(), true);
            },
        );
        if !open || close {
            self.about_open = false;
        }
        if close {
            self.dispatch(Command::CloseAbout);
        }
    }

    pub(crate) fn render_options(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.options.open {
            return;
        }
        let mut open = true;
        let mut close = false;
        let mut page = None;
        let mut work_mode = None;
        let mut work_path = self.work_folder.path.clone();
        let mut browse = None;
        let mut eliminate_dup = self.options.eliminate_dup;
        let mut viewer = self.options.editor.viewer.clone();
        let mut editor = self.options.editor.editor.clone();
        let mut diff = self.options.editor.diff.clone();
        let mut help = false;
        let mut dots = self.view_options.show_dots;
        let mut grid = self.view_options.show_grid;
        let mut single_click = self.view_options.single_click;
        let mut time_display = self.view_options.time_display;
        let now = (self.clock)();
        let mut language = None;
        let mode = self.work_folder.mode;
        let current_page = self.options.page;
        ui_kit::window(
            ctx,
            Str::Options.text(locale),
            ui_kit::WindowSpec {
                resizable: false,
                collapsible: false,
                id: None,
                open: Some(&mut open),
                width: Some(360.0),
            },
            |ui| {
                ui.horizontal(|ui| {
                    for (candidate, caption) in [
                        (OptionsPage::SevenZip, Str::PageSevenZip.text(locale)),
                        (OptionsPage::Folders, Str::PageFolders.text(locale)),
                        (OptionsPage::Editor, Str::PageEditor.text(locale)),
                        (OptionsPage::Settings, Str::PageSettings.text(locale)),
                        (OptionsPage::Language, Str::LanguageLabel.text(locale)),
                    ] {
                        let response =
                            ui.add(egui::Button::new(caption).selected(current_page == candidate));
                        if response.clicked() {
                            page = Some(candidate);
                        }
                    }
                });
                ui.separator();
                match current_page {
                    OptionsPage::SevenZip => {
                        ui.checkbox(&mut eliminate_dup, Str::EliminateDup.text(locale));
                    }
                    OptionsPage::Folders => {
                        ui.label(Str::WorkFolderLabel.text(locale));
                        for (candidate, caption) in [
                            (WorkFolderMode::SystemTemp, Str::WorkSystemTemp.text(locale)),
                            (WorkFolderMode::Current, Str::WorkCurrent.text(locale)),
                            (WorkFolderMode::Specified, Str::WorkSpecified.text(locale)),
                        ] {
                            if ui
                                .add(egui::RadioButton::new(mode == candidate, caption))
                                .clicked()
                            {
                                work_mode = Some(candidate);
                            }
                        }
                        if ui_kit::unlabeled_field_row(
                            ui,
                            &mut work_path,
                            Str::PathHint.text(locale),
                            Str::BrowseEllipsis.text(locale),
                            mode == WorkFolderMode::Specified,
                        ) {
                            browse = Some(DialogKind::OptionsWorkFolder);
                        }
                    }
                    OptionsPage::Editor => {
                        for (label, value, kind) in [
                            (Str::ViewerLabel, &mut viewer, DialogKind::EditorViewer),
                            (Str::EditorLabel, &mut editor, DialogKind::EditorEditor),
                            (Str::DiffLabel, &mut diff, DialogKind::EditorDiff),
                        ] {
                            if ui_kit::dialog_field_row(
                                ui,
                                value,
                                label.text(locale),
                                Str::PathHint.text(locale),
                                Some(Str::BrowseEllipsis.text(locale)),
                            ) {
                                browse = Some(kind);
                            }
                        }
                    }
                    OptionsPage::Settings => {
                        ui.checkbox(&mut dots, Str::ShowDotsLabel.text(locale));
                        ui.checkbox(&mut grid, Str::ShowGridLabel.text(locale));
                        ui.checkbox(&mut single_click, Str::SingleClickLabel.text(locale));
                        ui.label(Str::MenuViewTime.text(locale));
                        for candidate in
                            [TimeDisplay::Day, TimeDisplay::Minute, TimeDisplay::Second]
                        {
                            let caption = format_time(now, candidate);
                            if ui
                                .add(egui::RadioButton::new(time_display == candidate, caption))
                                .clicked()
                            {
                                time_display = candidate;
                            }
                        }
                    }
                    OptionsPage::Language => {
                        ui.label(Str::LanguageFieldLabel.text(locale));
                        for available in Locale::ALL {
                            if ui.button(language_name(available).text(locale)).clicked() {
                                language = Some(available);
                            }
                        }
                    }
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(Str::Close.text(locale)).clicked() {
                        close = true;
                    }
                    if ui.button(Str::MenuHelp.text(locale)).clicked() {
                        help = true;
                    }
                });
            },
        );
        if let Some(page) = page {
            self.dispatch(Command::SelectOptionsPage { page });
        }
        if let Some(mode) = work_mode {
            self.dispatch(Command::SetWorkFolderMode { mode });
        }
        if mode == WorkFolderMode::Specified && work_path != self.work_folder.path {
            self.dispatch(Command::SetWorkFolderPath { path: work_path });
        }
        if eliminate_dup != self.options.eliminate_dup {
            self.dispatch(Command::SetEliminateDup {
                enabled: eliminate_dup,
            });
        }
        if viewer != self.options.editor.viewer {
            self.dispatch(Command::SetEditorViewer { path: viewer });
        }
        if editor != self.options.editor.editor {
            self.dispatch(Command::SetEditorEditor { path: editor });
        }
        if diff != self.options.editor.diff {
            self.dispatch(Command::SetEditorDiff { path: diff });
        }
        if let Some(kind) = browse {
            self.dispatch(Command::RequestDialog { kind });
        }
        if help {
            self.dispatch(Command::ShowHelp);
        }
        if dots != self.view_options.show_dots {
            self.dispatch(Command::SetViewOption {
                option: ViewOption::ShowDots,
                enabled: dots,
            });
        }
        if grid != self.view_options.show_grid {
            self.dispatch(Command::SetViewOption {
                option: ViewOption::ShowGrid,
                enabled: grid,
            });
        }
        if single_click != self.view_options.single_click {
            self.dispatch(Command::SetViewOption {
                option: ViewOption::SingleClick,
                enabled: single_click,
            });
        }
        if time_display != self.view_options.time_display {
            self.dispatch(Command::SetTimeDisplay {
                level: time_display,
            });
        }
        if let Some(locale) = language {
            self.dispatch(Command::SetLocale { locale });
        }
        if !open || close {
            if close {
                self.dispatch(Command::CloseOptions);
            } else {
                self.options.open = false;
            }
        }
    }

    pub(crate) fn render_messages(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.messages_open {
            return;
        }
        let mut open = true;
        let mut close = false;
        let messages = self.messages.clone();
        ui_kit::window(
            ctx,
            Str::MessagesTitle.text(locale),
            ui_kit::WindowSpec {
                resizable: true,
                collapsible: false,
                id: None,
                open: Some(&mut open),
                width: None,
            },
            |ui| {
                let rows = messages
                    .iter()
                    .enumerate()
                    .map(|(index, message)| (index.to_string(), message.clone()))
                    .collect::<Vec<_>>();
                ui_kit::key_value_grid(
                    ui,
                    "diagnostic-messages",
                    Some(("", Str::MessageColumn.text(locale))),
                    &rows,
                    false,
                );
                if ui.button(Str::Close.text(locale)).clicked() {
                    close = true;
                }
            },
        );
        if !open || close {
            if close {
                self.dispatch(Command::CloseMessages);
            } else {
                self.messages_open = false;
            }
        }
    }

    pub(crate) fn render_benchmark_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.benchmark.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        ui_kit::window(
            ctx,
            Str::MenuBenchmark.text(locale),
            ui_kit::WindowSpec {
                resizable: true,
                collapsible: false,
                id: None,
                open: None,
                width: None,
            },
            |ui| {
                for (label, value) in [
                    (Str::IterationsLabel, &mut self.benchmark.iterations),
                    (Str::Threads, &mut self.benchmark.threads),
                    (Str::Dictionary, &mut self.benchmark.dict_mb),
                    (Str::TimeMsLabel, &mut self.benchmark.time_ms),
                ] {
                    ui_kit::named_field_row(
                        ui,
                        value,
                        label.text(locale),
                        Str::DefaultHint.text(locale),
                        90.0,
                        false,
                    );
                }
                match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                    Some(0) => submit = true,
                    Some(_) => cancel = true,
                    None => {}
                }
            },
        );
        if submit {
            self.dispatch(Command::SubmitBenchmark);
        } else if cancel {
            self.dispatch(Command::CancelBenchmark);
        }
    }

    pub(crate) fn render_archive_edit_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.archive_edit.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        let rename = self.archive_edit.rename;
        let title = if rename {
            Str::MenuRenameInArchive.text(locale)
        } else {
            Str::MenuDeleteFromArchive.text(locale)
        };
        ui_kit::window(
            ctx,
            title,
            ui_kit::WindowSpec {
                resizable: false,
                collapsible: false,
                id: None,
                open: None,
                width: None,
            },
            |ui| {
                ui.monospace(&self.archive_edit.archive);
                ui_kit::named_field_row(
                    ui,
                    &mut self.archive_edit.entry,
                    Str::EntryName.text(locale),
                    Str::PathHint.text(locale),
                    220.0,
                    false,
                );
                if rename {
                    ui_kit::named_field_row(
                        ui,
                        &mut self.archive_edit.new_name,
                        Str::RenameLabel.text(locale),
                        Str::FileNameHint.text(locale),
                        220.0,
                        false,
                    );
                }
                match ui_kit::choice_row(ui, &[Str::Ok.text(locale), Str::Cancel.text(locale)]) {
                    Some(0) => submit = true,
                    Some(_) => cancel = true,
                    None => {}
                }
            },
        );
        if submit {
            self.dispatch(Command::SubmitArchiveEdit);
        } else if cancel {
            self.dispatch(Command::CancelArchiveEdit);
        }
    }

    pub(crate) fn render_engine_output(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.engine_output.open {
            return;
        }
        let mut close = false;
        let title = self.engine_output.title.clone();
        let lines = self.engine_output.lines.clone();
        let checksum = self.engine_output.checksum;
        ui_kit::window(
            ctx,
            title,
            ui_kit::WindowSpec {
                resizable: false,
                collapsible: false,
                id: None,
                open: None,
                width: None,
            },
            |ui| {
                if checksum {
                    ui.label(Str::ChecksumCrcData.text(locale));
                }
                ui_kit::output_lines(ui, &lines, 200.0);
                if ui.button(Str::Close.text(locale)).clicked() {
                    close = true;
                }
            },
        );
        if close {
            self.dispatch(Command::CloseEngineOutput);
        }
    }

    pub(crate) fn render_info_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.info_dialog.open {
            return;
        }
        let title = self.info_dialog.title.clone();
        let mut open = self.info_dialog.open;
        let mut close = false;
        ui_kit::window(
            ctx,
            title,
            ui_kit::WindowSpec {
                resizable: true,
                collapsible: false,
                id: None,
                open: Some(&mut open),
                width: None,
            },
            |ui| {
                ui_kit::key_value_grid(ui, "info-grid", None, &self.info_dialog.rows, true);
                if ui.button(Str::Close.text(locale)).clicked() {
                    close = true;
                }
            },
        );
        self.info_dialog.open = open;
        if close {
            self.dispatch(Command::CloseInfo);
        }
    }

    pub(crate) fn render_add_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        let mut request = false;
        let mut cancel = false;
        let mut help = false;
        let mut open = self.add.open;
        ui_kit::window(
            ctx,
            Str::AddToArchive.text(locale),
            ui_kit::WindowSpec {
                resizable: false,
                collapsible: true,
                id: None,
                open: Some(&mut open),
                width: None,
            },
            |ui| {
                if ui_kit::dialog_field_row(
                    ui,
                    &mut self.add.archive_path,
                    Str::ArchivePath.text(locale),
                    Str::NewArchiveFile.text(locale),
                    Some(Str::Browse.text(locale)),
                ) {
                    self.dispatch(Command::RequestDialog {
                        kind: DialogKind::AddArchivePath,
                    });
                }
                ui.horizontal(|ui| {
                    if let Some(format) = ui_kit::combo_field(
                        ui,
                        Str::FormatLabel.text(locale),
                        self.add.format.label().text(locale),
                        &self.add.format,
                        &[
                            (Format::SevenZ, Str::FormatSevenZ.text(locale)),
                            (Format::Zip, Str::FormatZip.text(locale)),
                        ],
                    ) {
                        self.add.format = format;
                    }
                    let levels = [
                        (Level::Store, Level::Store.label().text(locale)),
                        (Level::Fastest, Level::Fastest.label().text(locale)),
                        (Level::Fast, Level::Fast.label().text(locale)),
                        (Level::Normal, Level::Normal.label().text(locale)),
                        (Level::Maximum, Level::Maximum.label().text(locale)),
                        (Level::Ultra, Level::Ultra.label().text(locale)),
                    ];
                    if let Some(level) = ui_kit::combo_field(
                        ui,
                        Str::LevelLabel.text(locale),
                        self.add.level.label().text(locale),
                        &self.add.level,
                        &levels,
                    ) {
                        self.add.level = level;
                    }
                });
                if self.add.format == Format::SevenZ {
                    ui.horizontal(|ui| {
                        let selected = self.add.method.map_or_else(
                            || Str::MethodDefault.text(locale).to_owned(),
                            |m| m.label().text(locale).to_owned(),
                        );
                        if let Some(method) = ui_kit::combo_field(
                            ui,
                            Str::MethodLabel.text(locale),
                            &selected,
                            &self.add.method,
                            &[
                                (None, Str::MethodDefault.text(locale)),
                                (Some(Method::Lzma2), Str::MethodLzma2.text(locale)),
                                (Some(Method::Lzma), Str::MethodLzma.text(locale)),
                            ],
                        ) {
                            self.add.method = method;
                        }
                        ui.checkbox(&mut self.add.solid, Str::SolidBlock.text(locale));
                    });
                }
                ui.horizontal(|ui| {
                    ui.strong(Str::Dictionary.text(locale));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add.dict_mb)
                            .hint_text(Str::DefaultHint.text(locale))
                            .desired_width(40.0),
                    );
                    ui.strong(Str::Threads.text(locale));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add.threads)
                            .hint_text(Str::DefaultHint.text(locale))
                            .desired_width(40.0),
                    );
                    ui.strong(Str::Split.text(locale));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add.split)
                            .hint_text(Str::SplitHint.text(locale))
                            .desired_width(50.0),
                    );
                    ui.strong(Str::ParametersLabel.text(locale));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add.parameters)
                            .hint_text(Str::DefaultHint.text(locale))
                            .desired_width(70.0),
                    );
                });
                ui.horizontal(|ui| {
                    let modes = [
                        (
                            UpdateMode::AddAndReplace,
                            UpdateMode::AddAndReplace.label().text(locale),
                        ),
                        (
                            UpdateMode::UpdateAndAdd,
                            UpdateMode::UpdateAndAdd.label().text(locale),
                        ),
                        (
                            UpdateMode::FreshenExisting,
                            UpdateMode::FreshenExisting.label().text(locale),
                        ),
                        (
                            UpdateMode::Synchronize,
                            UpdateMode::Synchronize.label().text(locale),
                        ),
                    ];
                    if let Some(mode) = ui_kit::combo_field(
                        ui,
                        Str::UpdateModeLabel.text(locale),
                        self.add.update.label().text(locale),
                        &self.add.update,
                        &modes,
                    ) {
                        self.add.update = mode;
                    }
                });
                ui.strong(Str::Options.text(locale));
                ui.horizontal(|ui| {
                    ui.checkbox(
                        &mut self.add.compress_shared,
                        Str::CompressShared.text(locale),
                    );
                    ui.checkbox(
                        &mut self.add.delete_after,
                        Str::DeleteAfterCompress.text(locale),
                    );
                });
                ui.strong(Str::EncryptionGroup.text(locale));
                ui.horizontal(|ui| {
                    ui.strong(Str::PasswordLabel.text(locale));
                    ui_kit::masked_field(
                        ui,
                        &mut self.add.password,
                        Str::PasswordHint.text(locale),
                        !self.add.show_password,
                        Some(90.0),
                    );
                    ui.strong(Str::RepeatLabel.text(locale));
                    ui_kit::masked_field(
                        ui,
                        &mut self.add.password_repeat,
                        Str::RepeatHint.text(locale),
                        !self.add.show_password,
                        Some(90.0),
                    );
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.add.show_password, Str::ShowPassword.text(locale));
                    ui.checkbox(
                        &mut self.add.encrypt_filenames,
                        Str::EncryptFilenames.text(locale),
                    );
                });
                ui.separator();
                ui.strong(Str::FilesLabel.text(locale));
                ui.horizontal(|ui| {
                    if ui.button(Str::AddFiles.text(locale)).clicked() {
                        self.dispatch(Command::RequestDialog {
                            kind: DialogKind::AddFiles,
                        });
                    }
                    if ui.button(Str::AddFolder.text(locale)).clicked() {
                        self.dispatch(Command::RequestDialog {
                            kind: DialogKind::AddFolder,
                        });
                    }
                });
                let mut removed: Option<usize> = None;
                for (index, path) in self.add.paths.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.monospace(path);
                        if ui.button(Str::Remove.text(locale)).clicked() {
                            removed = Some(index);
                        }
                    });
                }
                if let Some(index) = removed {
                    self.dispatch(Command::RemoveFileFromAddDialog { index });
                }
                ui.separator();
                ui.weak(self.add.summary(locale));
                ui.horizontal(|ui| {
                    if ui.button(Str::AddButton.text(locale)).clicked() {
                        request = true;
                    }
                    if ui.button(Str::Cancel.text(locale)).clicked() {
                        cancel = true;
                    }
                    if ui.button(Str::MenuHelp.text(locale)).clicked() {
                        help = true;
                    }
                });
            },
        );
        self.add.open = open;
        if request {
            self.dispatch(Command::RequestAdd);
        }
        if cancel {
            self.dispatch(Command::CancelAdd);
        }
        if help {
            self.dispatch(Command::ShowHelp);
        }
    }

    pub(crate) fn render_extract_dialog(&mut self, ctx: &egui::Context, locale: Locale) {
        if !self.extract.open {
            return;
        }
        let mut submit = false;
        let mut cancel = false;
        let mut help = false;
        let mut browse = false;
        let mut dest = self.extract.dest.clone();
        let mut password = self.extract.password.clone().unwrap_or_default();
        let mut full_paths = self.extract.full_paths;
        let mut eliminate_dup = self.extract.eliminate_dup;
        let mut overwrite = self.extract.overwrite;
        let mut show_password = self.extract.show_password;
        let title = Str::ExtractTitle.fmt(locale, &[("{archive}", &self.extract.archive)]);
        let items = self.extract.items.clone();
        ui_kit::window(
            ctx,
            title,
            ui_kit::WindowSpec {
                resizable: false,
                collapsible: false,
                id: None,
                open: None,
                width: None,
            },
            |ui| {
                if ui_kit::dialog_field_row(
                    ui,
                    &mut dest,
                    Str::ExtractTo.text(locale),
                    Str::DestinationFolder.text(locale),
                    Some("..."),
                ) {
                    browse = true;
                }
                ui.horizontal(|ui| {
                    ui.strong(Str::SelectedItems.text(locale));
                    for item in &items {
                        ui.monospace(item);
                    }
                });
                ui.strong(Str::PathModeLabel.text(locale));
                ui.horizontal(|ui| {
                    ui.radio_value(&mut full_paths, true, Str::FullPathnames.text(locale));
                    ui.radio_value(&mut full_paths, false, Str::NoPathnames.text(locale));
                });
                ui.checkbox(&mut eliminate_dup, Str::EliminateDup.text(locale));
                ui.horizontal(|ui| {
                    let modes = [
                        (None, Str::OverwriteAsk.text(locale)),
                        (
                            Some(OverwriteMode::Overwrite),
                            Str::OverwriteWithoutPrompt.text(locale),
                        ),
                        (Some(OverwriteMode::Skip), Str::OverwriteSkip.text(locale)),
                        (
                            Some(OverwriteMode::RenameNew),
                            Str::OverwriteAutoRename.text(locale),
                        ),
                        (
                            Some(OverwriteMode::RenameExisting),
                            Str::OverwriteRenameExisting.text(locale),
                        ),
                    ];
                    if let Some(mode) = ui_kit::combo_field(
                        ui,
                        Str::OverwriteModeLabel.text(locale),
                        overwrite_mode_label(overwrite, locale),
                        &overwrite,
                        &modes,
                    ) {
                        overwrite = mode;
                    }
                });
                ui.strong(Str::PasswordGroup.text(locale));
                ui.horizontal(|ui| {
                    ui.strong(Str::PasswordLabel.text(locale));
                    ui_kit::masked_field(
                        ui,
                        &mut password,
                        Str::PasswordHint.text(locale),
                        !show_password,
                        Some(90.0),
                    );
                });
                ui.checkbox(&mut show_password, Str::ShowPassword.text(locale));
                match ui_kit::choice_row(
                    ui,
                    &[
                        Str::Ok.text(locale),
                        Str::Cancel.text(locale),
                        Str::MenuHelp.text(locale),
                    ],
                ) {
                    Some(0) => submit = true,
                    Some(1) => cancel = true,
                    Some(_) => help = true,
                    None => {}
                }
            },
        );
        self.extract.dest = dest;
        self.extract.password = (!password.is_empty()).then_some(password);
        self.extract.full_paths = full_paths;
        self.extract.eliminate_dup = eliminate_dup;
        self.extract.overwrite = overwrite;
        self.extract.show_password = show_password;
        if browse {
            self.dispatch(Command::RequestDialog {
                kind: DialogKind::PanelExtractDestination,
            });
        }
        if submit {
            self.dispatch(Command::SubmitPanelExtract);
        }
        if cancel {
            self.dispatch(Command::CancelPanelExtract);
        }
        if help {
            self.dispatch(Command::ShowHelp);
        }
    }
}
