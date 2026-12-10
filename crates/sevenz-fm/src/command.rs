use sevenz_fm_core::{
    Column, FileOverwrite, Format, HashAlgorithm, Locale, OverwriteMode, SortKey, Str, TimeDisplay,
};

pub const HASH_ALGORITHMS: [(Str, HashAlgorithm); 11] = [
    (Str::MenuHashCrc32, HashAlgorithm::Crc32),
    (Str::MenuHashCrc64, HashAlgorithm::Crc64),
    (Str::MenuHashXxh64, HashAlgorithm::Xxh64),
    (Str::MenuHashMd5, HashAlgorithm::Md5),
    (Str::MenuHashSha1, HashAlgorithm::Sha1),
    (Str::MenuHashSha256, HashAlgorithm::Sha256),
    (Str::MenuHashSha384, HashAlgorithm::Sha384),
    (Str::MenuHashSha512, HashAlgorithm::Sha512),
    (Str::MenuHashSha3_256, HashAlgorithm::Sha3_256),
    (Str::MenuHashBlake2Sp, HashAlgorithm::Blake2Sp),
    (Str::MenuHashAll, HashAlgorithm::All),
];

pub fn format_extension(format: Format) -> &'static str {
    match format {
        Format::SevenZ => "7z",
        Format::Zip => "zip",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKind {
    OpenArchive,
    PanelExtractDestination,
    AddArchivePath,
    AddFiles,
    AddFolder,
    CopyDestination,
    SplitDestination,
    CombineDestination,
    OptionsWorkFolder,
    EditorViewer,
    EditorEditor,
    EditorDiff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalTool {
    Viewer,
    Editor,
    OpenOutside,
    Diff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    LargeIcons,
    SmallIcons,
    Details,
    List,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionsPage {
    SevenZip,
    Folders,
    Editor,
    Settings,
    Language,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkFolderMode {
    SystemTemp,
    Current,
    Specified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewOption {
    ShowDots,
    ShowHidden,
    ShowGrid,
    SingleClick,
    ShowArchiveToolbar,
    ShowStandardToolbar,
    LargeButtons,
    ShowButtonsText,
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
    CancelAdd,
    OpenAddDialog,
    OpenAddDialogForPanel {
        panel: usize,
    },
    AddPanelToArchive {
        panel: usize,
        format: Format,
    },
    OpenAddDialogForDropped {
        paths: Vec<String>,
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
    ConfirmCancel,
    DismissCancel,
    RequestTest,
    SubmitPassword,
    CancelPassword,
    SubmitOverwrite {
        mode: OverwriteMode,
    },
    CancelOverwrite,
    TogglePanels,
    ToggleTree,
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
    DeselectAllPanel {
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
    RequestSplit {
        panel: usize,
    },
    SetSplitDestination {
        path: String,
    },
    SubmitSplit,
    CancelSplit,
    RequestCombine {
        panel: usize,
    },
    SetCombineDestination {
        path: String,
    },
    SubmitCombine,
    CancelCombine,
    OpenNewFolder {
        panel: usize,
    },
    SubmitNewFolder,
    CancelNewFolder,
    OpenCreateFile {
        panel: usize,
    },
    SubmitCreateFile,
    CancelCreateFile,
    ShowHelp,
    SetLocale {
        locale: Locale,
    },
    SetTheme {
        theme: crate::theme::ThemeId,
        mode: crate::theme::ThemeMode,
    },
    RefreshPanels,
    FocusAddressBar {
        panel: usize,
    },
    SetBookmark {
        panel: usize,
        index: usize,
    },
    OpenBookmark {
        panel: usize,
        index: usize,
    },
    RemoveFolderHistory {
        path: String,
    },
    ToggleFlatView {
        panel: usize,
    },
    SetViewMode {
        panel: usize,
        mode: ViewMode,
    },
    ToggleColumn {
        panel: usize,
        column: Column,
    },
    OpenFoldersHistory,
    CloseFoldersHistory,
    AddFavorite {
        panel: usize,
    },
    ShowAbout,
    CloseAbout,
    OpenRename {
        panel: usize,
    },
    SubmitRename,
    CancelRename,
    OpenSelectionDialog {
        panel: usize,
        select: bool,
    },
    SubmitSelection,
    CancelSelection,
    SelectByType {
        panel: usize,
        select: bool,
    },
    MovePanelFocus {
        panel: usize,
        delta: isize,
        shift: bool,
    },
    ToggleFocusedPanelRow {
        panel: usize,
    },
    NavigateOtherPanel {
        panel: usize,
        path: String,
    },
    OpenOptions,
    CloseOptions,
    SelectOptionsPage {
        page: OptionsPage,
    },
    SetWorkFolderMode {
        mode: WorkFolderMode,
    },
    SetWorkFolderPath {
        path: String,
    },
    SetEliminateDup {
        enabled: bool,
    },
    SetEditorViewer {
        path: String,
    },
    SetEditorEditor {
        path: String,
    },
    SetEditorDiff {
        path: String,
    },
    LaunchTool {
        kind: ExternalTool,
        panel: usize,
    },
    SetViewOption {
        option: ViewOption,
        enabled: bool,
    },
    SetTimeDisplay {
        level: TimeDisplay,
    },
    ShowMessages,
    CloseMessages,
    OpenBenchmark,
    SubmitBenchmark,
    CancelBenchmark,
    RequestHash {
        algorithm: HashAlgorithm,
    },
    RequestFormatInfo,
    RequestDeleteFromArchive {
        panel: usize,
    },
    RequestRenameInArchive {
        panel: usize,
    },
    SetArchiveEditEntry {
        value: String,
    },
    SetArchiveEditNewName {
        value: String,
    },
    SubmitArchiveEdit,
    CancelArchiveEdit,
    CloseEngineOutput,
}
