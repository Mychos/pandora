mod account;
mod github;
mod merge;
mod mirror;
mod pickers;
mod remote;
mod ssh;

use mirror::FolderGuard;
use remote::{fetch_github, open_remote};
