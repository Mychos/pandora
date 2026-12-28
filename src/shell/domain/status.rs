use std::time::Instant;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    Saved,
    Info,
    Error,
}

pub struct Status {
    pub at: Instant,
    pub text: String,
    pub kind: StatusKind,
}

pub struct Clip {
    pub at: Instant,
    pub digest: String,
}
