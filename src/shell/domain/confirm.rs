#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Confirm {
    Entry(String),
    Folder(String),
    Box,
    Reload,
    EmptyTrash,
    RestoreVersion,
    ExportCsv { neutral: bool },
    ExportFile { id: String, neutral: bool },
    GithubErase,
    RevokeAccess(String),
}
