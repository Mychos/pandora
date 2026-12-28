use super::*;
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Remote {
    #[serde(default = "github")]
    pub kind: String,
    #[serde(default)]
    pub repo: String,
    #[serde(default)]
    pub file: String,
    #[serde(default)]
    pub sha: String,
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub digest: String,
    #[serde(default)]
    pub stamp: u64,
    #[serde(default)]
    pub read_only: bool,
    #[serde(default)]
    pub blocked: bool,
}
fn github() -> String {
    GITHUB.to_owned()
}
