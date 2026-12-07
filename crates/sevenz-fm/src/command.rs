#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    OpenArchive { path: String },
    ToggleSelection { path: String },
    RequestExtract { paths: Vec<String> },
    RequestAdd,
    OpenAddDialog,
    SetDestination { path: String },
    RemoveFileFromAddDialog { index: usize },
}
