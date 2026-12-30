use super::*;
#[derive(Default)]
pub struct Boxes {
    pub session: Option<Session>,
    pub tabs: Vec<Session>,
    pub active: usize,
}

impl Boxes {
    pub fn selected(&self) -> Option<String> {
        self.session.as_ref().and_then(|s| s.selected.clone())
    }
    pub fn pane(&mut self, tab: Tab) {
        if let Some(s) = self.session.as_mut() {
            s.discard_drafts();
            s.tab = tab;
            s.selected = None;
        }
    }
}
