use gpui::Context;
use zeroize::Zeroize;

use crate::boxes::domain::{HistoryPlace, Screen, Session, StatusKind, Tab};
use crate::entries::domain::{Axis, View};
use crate::shell::views::state::App;
use pandora_core::shared::i18n::tf;
use pandora_core::vault::store::{self};
impl App {
    pub fn lock(&mut self, cx: &mut Context<Self>) {
        #[cfg(target_os = "android")]
        pandora_core::shared::autofill::clear();
        self.take_back_clip(cx);
        self.pending_clear_secrets = true;
        if let Some(session) = self.boxes.session.take() {
            self.queue_closed(session);
        }
        let tabs = std::mem::take(&mut self.boxes.tabs);
        for session in tabs {
            self.queue_closed(session);
        }
        self.boxes.session = None;
        self.ssh_rx = None;
        self.qr_rx = None;
        self.autotype_rx = None;
        if self.pending_after_save.take().is_some() {
            self.github_busy = false;
        }
        self.box_meta = None;
        self.meta_rx = None;
        self.health_cache = None;
        self.health_rx = None;
        self.codes_cache = None;
        self.find_notes = Default::default();
        self.reset_all_custom_fields();
        self.previews.clear();
        self.preview_rx = None;
        self.note_rx = None;
        self.note_error = None;
        self.pending_note_sync = false;
        self.drive_search_rx = None;
        self.kinds_rx = None;
        self.find_rx = None;
        self.disk_rx = None;
        self.bridge.picked = None;
        self.bridge_unlocks.clear();
        self.audio = None;
        self.audio_loading = None;
        self.audio_rx = None;
        self.boxes.active = 0;
        self.auth.code_shown = None;
        self.generator.out.zeroize();
        self.ssh_editing = None;
        self.find = Default::default();
        self.confirm = None;
        self.show_trash = false;
        self.show_qr = false;
        self.prefs_open = false;
        self.show_general = false;
        self.reset_share();
        self.row_menu = None;
        self.dropdown = None;
        self.show_import = false;
        self.history.clear();
        self.history_at = None;
        self.screen = Screen::Sources;
        self.set_status("Box locked", StatusKind::Info);
        cx.notify();
    }

    pub fn switch(&mut self, index: usize, cx: &mut Context<Self>) {
        self.copied = None;
        let at = self.boxes.active.min(self.boxes.tabs.len());
        let mut order: Vec<Session> = Vec::new();
        if let Some(current) = self.boxes.session.as_mut() {
            current.discard_drafts();
        }
        if let Some(current) = self.boxes.session.take() {
            let mut tabs = std::mem::take(&mut self.boxes.tabs);
            let mut all = Vec::with_capacity(tabs.len() + 1);
            all.extend(tabs.drain(..at));
            all.push(current);
            all.extend(tabs);
            if index < all.len() {
                let it = all.into_iter().enumerate();
                for (i, session) in it {
                    if i == index {
                        self.boxes.session = Some(session);
                    } else {
                        order.push(session);
                    }
                }
                self.boxes.tabs = order;
                self.boxes.active = index.min(self.boxes.tabs.len());
            } else {
                self.boxes.session = order.pop();
                self.boxes.tabs = order;
            }
        } else if let Some(session) = self.boxes.tabs.get(index).map(|s| {
            let mut fresh = Session::fresh(s.path.clone(), s.creds.clone(), s.vault.clone());
            fresh.key = s.key.clone();
            fresh
        }) {
            self.boxes.session = Some(session);
        }
        if let Some(s) = self.boxes.session.as_mut() {
            self.auth.unlock_path = s.path.display().to_string();
        }
        self.reset_all_custom_fields();
        self.refresh_box_meta();
        self.note_rx = None;
        self.note_error = None;
        self.pending_note_sync = false;
        self.drive_search_rx = None;
        self.kinds_rx = None;
        self.audio_loading = None;
        self.audio_rx = None;
        self.preview_rx = None;
        self.health_rx = None;
        self.find = Default::default();
        self.find_notes = Default::default();
        self.screen = Screen::Main;
        cx.notify();
    }

    pub(crate) fn focus_conflict(&mut self, cx: &mut Context<Self>) -> bool {
        let path = self
            .boxes
            .session
            .iter()
            .chain(self.boxes.tabs.iter())
            .find(|s| s.conflict)
            .map(|s| s.path.clone());
        if let Some(index) = path.and_then(|path| self.position(&path)) {
            self.switch(index, cx);
            return true;
        }
        false
    }

    pub fn close_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        let active = self.boxes.active;
        let target = if index == active {
            self.boxes.session.as_ref()
        } else {
            self.boxes.tabs.get(index - usize::from(index > active))
        };
        if target.is_some_and(|s| s.conflict) {
            self.switch(index, cx);
            return;
        }
        self.close_tab_with(index, true, cx);
    }

    fn close_tab_with(&mut self, index: usize, save: bool, cx: &mut Context<Self>) {
        self.reset_all_custom_fields();
        let active = self.boxes.active;
        if index == active {
            if let Some(session) = self.boxes.session.take()
                && save
            {
                self.queue_closed(session);
            }
            let removed = if self.boxes.tabs.is_empty() {
                None
            } else {
                Some(self.boxes.tabs.remove(index.min(self.boxes.tabs.len() - 1)))
            };
            self.boxes.session = removed;
            self.boxes.active = index.min(self.boxes.tabs.len());
            if self.boxes.session.is_none() {
                self.screen = Screen::Sources;
            }
        } else if index < self.boxes.tabs.len() {
            let s = self.boxes.tabs.remove(index);
            if save {
                self.queue_closed(s);
            }
            if index < active {
                self.boxes.active -= 1;
            }
        }
        self.forget_closed();
        cx.notify();
    }

    pub fn destroy_box(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.boxes.session.as_ref().map(|s| s.path.clone()) else {
            return;
        };
        self.recents.retain(|r| r.path != path);
        self.close_tab_with(self.boxes.active, false, cx);
        self.refresh_box_meta();
        if self
            .save_tx
            .send(crate::shell::views::state::SaveCommand::Delete { path })
            .is_err()
        {
            self.fail("Could not delete the box file: saving is unavailable");
        } else {
            self.pending_tasks = self.pending_tasks.saturating_add(1);
            self.set_status(
                pandora_core::shared::i18n::t("Deleting the box file…"),
                StatusKind::Info,
            );
        }
        cx.notify();
    }

    pub fn restore_backup(&mut self, cx: &mut Context<Self>) {
        self.confirm = None;
        let Some(s) = self.boxes.session.as_ref() else {
            return;
        };
        let path = s.path.clone();
        let creds = s.creds.clone();
        let edit_version = s.edit_version;
        if s.conflict {
            self.fail(crate::boxes::domain::disk::CONFLICT);
            return;
        }
        let disk = s.disk.clone();
        let save_first = s.dirty || s.vault.seq == 0;
        let mut vault = s.snapshot();
        self.set_status(
            pandora_core::shared::i18n::t("Restoring the previous version…"),
            StatusKind::Info,
        );
        self.spawn_task("pandora-restore", move || {
            let result = (|| -> Result<pandora_core::vault::model::Vault, String> {
                if save_first {
                    disk.save(&path, &mut vault, &creds)?;
                }
                store::restore(&path, &creds).map_err(|error| {
                    tf(
                        "the copy beside the box does not open with this box's key: {error}",
                        &[("error", &error)],
                    )
                })
            })();
            crate::shell::views::state::BoxReply::Restored {
                path,
                edit_version,
                result,
            }
        });
        cx.notify();
    }
}

impl App {
    fn place(&self) -> HistoryPlace {
        let s = self.boxes.session.as_ref();
        HistoryPlace {
            screen: self.screen,
            side: self.side,
            path: s.map(|s| s.path.clone()),
            tab: s.map_or(Tab::Passwords, |s| s.tab),
            folder: s.and_then(|s| s.folder.clone()),
            view: s.map_or(View::List, |s| s.view),
            axis: s.map_or(Axis::Target, |s| s.axis),
            at: s.map_or_else(Vec::new, |s| s.at.clone()),
        }
    }

    fn position(&self, path: &std::path::Path) -> Option<usize> {
        if self.boxes.session.as_ref().is_some_and(|s| s.path == path) {
            return Some(self.boxes.active);
        }
        let at = self.boxes.active.min(self.boxes.tabs.len());
        self.boxes
            .tabs
            .iter()
            .position(|s| s.path == path)
            .map(|i| if i < at { i } else { i + 1 })
    }

    fn open(&self, path: &std::path::Path) -> bool {
        self.position(path).is_some()
    }

    pub fn record_place(&mut self) {
        let now = self.place();
        let Some(old) = self.history_at.clone() else {
            self.history_at = Some(now);
            return;
        };
        if old == now {
            return;
        }
        self.history_at = Some(now);
        if old.path.as_ref().is_none_or(|path| self.open(path)) {
            self.history.push(old);
        }
    }

    fn forget_closed(&mut self) {
        let mut open = Vec::new();
        if let Some(s) = self.boxes.session.as_ref() {
            open.push(s.path.clone());
        }
        open.extend(self.boxes.tabs.iter().map(|s| s.path.clone()));
        self.history
            .retain(|p| p.path.as_ref().is_none_or(|v| open.contains(v)));
    }

    fn apply(&mut self, place: HistoryPlace, cx: &mut Context<Self>) {
        if let Some(path) = place.path.as_ref()
            && let Some(index) = self.position(path)
        {
            let same = self.boxes.session.as_ref().is_some_and(|s| &s.path == path);
            if !same {
                self.switch(index, cx);
            }
        }
        let on_vault = self.boxes.session.as_ref().map(|s| &s.path) == place.path.as_ref();
        self.screen = place.screen;
        self.side = place.side;
        self.generator.entry = None;
        if on_vault {
            if let Some(s) = self.boxes.session.as_mut() {
                s.discard_drafts();
                s.tab = place.tab;
                s.folder = place.folder;
                s.view = place.view;
                s.axis = place.axis;
                s.at = place.at;
                s.selected = None;
                s.search.clear();
                s.show_new = false;
                s.show_qr = false;
                s.editing_folder = None;
                s.editing_entry = None;
                s.new_folder = None;
                s.moving_entry = None;
            }
            self.previews.clear();
            self.preview_rx = None;
            self.audio = None;
        }
        self.history_at = Some(self.place());
    }

    pub fn back(&mut self, cx: &mut Context<Self>) -> bool {
        if self.dropdown.take().is_some() {
            cx.notify();
            return true;
        }
        if self.row_menu.take().is_some() {
            cx.notify();
            return true;
        }
        if self.brand_picker {
            self.brand_picker = false;
            cx.notify();
            return true;
        }
        if self.find.open {
            self.find = Default::default();
            cx.notify();
            return true;
        }
        if self.show_general {
            self.show_general = false;
            cx.notify();
            return true;
        }
        if self.prefs_open {
            self.prefs_open = false;
            cx.notify();
            return true;
        }
        if self.show_share {
            self.reset_share();
            cx.notify();
            return true;
        }
        if self.show_import {
            self.show_import = false;
            cx.notify();
            return true;
        }
        if self.show_trash {
            self.show_trash = false;
            cx.notify();
            return true;
        }
        if self.show_qr {
            self.show_qr = false;
            cx.notify();
            return true;
        }
        if self.confirm.take().is_some() {
            cx.notify();
            return true;
        }
        if self.generator.entry.take().is_some() {
            cx.notify();
            return true;
        }
        if let Some(s) = self.boxes.session.as_mut() {
            if std::mem::take(&mut s.show_qr) {
                cx.notify();
                return true;
            }
            if std::mem::take(&mut s.show_new) {
                cx.notify();
                return true;
            }
            if s.new_folder.take().is_some() {
                cx.notify();
                return true;
            }
            if s.editing_entry.take().is_some() {
                s.selected = None;
                s.discard_drafts();
                self.previews.clear();
                self.preview_rx = None;
                self.audio = None;
                cx.notify();
                return true;
            }
            if s.editing_folder.take().is_some() {
                s.selected = None;
                cx.notify();
                return true;
            }
            if s.moving_entry.take().is_some() {
                cx.notify();
                return true;
            }
            if s.selected.take().is_some() {
                s.discard_drafts();
                self.previews.clear();
                self.preview_rx = None;
                self.audio = None;
                cx.notify();
                return true;
            }
        }
        while let Some(place) = self.history.pop() {
            if place.path.as_ref().is_none_or(|path| self.open(path)) {
                self.apply(place, cx);
                cx.notify();
                return true;
            }
        }
        if self.screen == Screen::Generate
            || self.screen == Screen::Welcome
            || self.screen == Screen::Unlock
        {
            self.screen = if self.boxes.session.is_some() {
                Screen::Main
            } else {
                Screen::Sources
            };
            cx.notify();
            return true;
        }
        false
    }
}
