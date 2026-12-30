use super::*;

pub type FindKey = (
    std::path::PathBuf,
    u64,
    u64,
    usize,
    usize,
    usize,
    usize,
    usize,
    String,
);

#[derive(Default)]
pub struct FindState {
    pub open: bool,
    pub query: String,
    pub at: usize,
    pub reveal_selection: bool,
    pub needs_focus: bool,
    pub loading: bool,
    pub rows: Vec<Row>,
    pub key: Option<FindKey>,
}
