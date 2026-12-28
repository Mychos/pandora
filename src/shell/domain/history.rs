use super::*;
use crate::auth::domain::Side;
use crate::entries::domain::{Axis, View};
use std::path::PathBuf;

#[derive(Clone, PartialEq)]
pub struct HistoryPlace {
    pub screen: Screen,
    pub side: Side,
    pub path: Option<PathBuf>,
    pub tab: Tab,
    pub folder: Option<String>,
    pub view: View,
    pub axis: Axis,
    pub at: Vec<String>,
}
