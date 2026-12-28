use std::time::Duration;

pub const APPROVAL: Duration = Duration::from_secs(30);
pub(super) const READ: Duration = Duration::from_secs(10);
pub(super) const INFLIGHT: usize = 32;
pub(super) const UNKNOWN: &str = "unknown";
