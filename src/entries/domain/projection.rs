use std::collections::HashMap;

use gpui::SharedString;

use super::Axis;
use crate::shared::theme::Brand;

pub struct EntryRow {
    pub id: SharedString,
    pub name: SharedString,
    pub sub: SharedString,
    pub brand: Option<Brand>,
    pub has_pass: bool,
    pub element_id: SharedString,
    pub user_button_id: SharedString,
    pub pass_button_id: SharedString,
    pub aria: SharedString,
}

pub struct Group {
    pub label: SharedString,
    pub element_id: SharedString,
    pub rows: Vec<usize>,
    pub brand: Option<Brand>,
}

pub struct Projection {
    pub revision: u64,
    pub fingerprint: u64,
    pub query: String,
    pub rows: Vec<EntryRow>,
    pub indices: Vec<usize>,
    pub index: HashMap<String, usize>,
    pub groups: Option<(Axis, Vec<Group>)>,
}
