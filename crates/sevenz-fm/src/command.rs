use crate::panel::SortKey;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKind {
    OpenArchive,
    ExtractDestination,
    AddArchivePath,
    AddFiles,
    AddFolder,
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
    RequestAdd,
    OpenAddDialog,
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
    TogglePanels,
    FocusPanel {
        panel: usize,
    },
    NavigatePanel {
        panel: usize,
        path: String,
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
}
