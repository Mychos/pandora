#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum EntryPanel {
    #[default]
    Current,
    Fields,
    Typing,
}
