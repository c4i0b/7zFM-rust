use sevenz_fm_core::{FileOverwrite, Locale, OverwriteMode, SortKey};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKind {
    OpenArchive,
    ExtractDestination,
    PanelExtractDestination,
    AddArchivePath,
    AddFiles,
    AddFolder,
    CopyDestination,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    OpenArchive {
        path: String,
    },
    ToggleSelection {
        path: String,
    },
    RequestExtract {
        paths: Vec<String>,
    },
    RequestExtractFromPanel {
        panel: usize,
    },
    SetPanelExtractDestination {
        path: String,
    },
    SubmitPanelExtract,
    CancelPanelExtract,
    RequestAdd,
    OpenAddDialog,
    OpenAddDialogForPanel {
        panel: usize,
    },
    SetDestination {
        path: String,
    },
    RemoveFileFromAddDialog {
        index: usize,
    },
    RequestDialog {
        kind: DialogKind,
    },
    SetAddArchivePath {
        path: String,
    },
    AddFilesToAddDialog {
        paths: Vec<String>,
    },
    AddFolderToAddDialog {
        path: String,
    },
    RequestCancel,
    RequestTest,
    SubmitPassword,
    CancelPassword,
    SubmitOverwrite {
        mode: OverwriteMode,
    },
    CancelOverwrite,
    TogglePanels,
    FocusPanel {
        panel: usize,
    },
    NavigatePanel {
        panel: usize,
        path: String,
    },
    OpenPanelEntry {
        panel: usize,
        name: String,
    },
    SelectPanelRow {
        panel: usize,
        name: String,
        ctrl: bool,
        shift: bool,
    },
    SelectAllPanel {
        panel: usize,
    },
    InvertPanelSelection {
        panel: usize,
    },
    SortPanel {
        panel: usize,
        key: SortKey,
    },
    ToggleTreeFolder {
        panel: usize,
        path: String,
    },
    RequestCopy {
        panel: usize,
    },
    RequestMove {
        panel: usize,
    },
    SetCopyDestination {
        path: String,
    },
    SubmitCopy,
    CancelCopy,
    SubmitFileOverwrite {
        choice: FileOverwrite,
    },
    RequestDelete {
        panel: usize,
    },
    ConfirmDelete,
    CancelDelete,
    ShowInfo {
        panel: usize,
    },
    CloseInfo,
    OpenNewFolder {
        panel: usize,
    },
    SubmitNewFolder,
    CancelNewFolder,
    SetLocale {
        locale: Locale,
    },
}
