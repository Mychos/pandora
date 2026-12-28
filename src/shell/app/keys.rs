use crate::boxes::domain::{Screen, Tab};
use crate::shell::views::state::App;
use gpui::Focusable as _;
use gpui::{Context, Window};
impl App {
    pub fn on_key_down(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.last_activity = std::time::Instant::now();
        let key = event.keystroke.key.to_ascii_lowercase();
        let m = event.keystroke.modifiers;
        let ctrl = m.control || m.platform;
        let typing = self
            .fields
            .values()
            .any(|f| f.read(cx).focus_handle(cx).is_focused(window))
            || self
                .areas
                .values()
                .any(|f| f.read(cx).focus_handle(cx).is_focused(window));

        if key == "escape" {
            let was_find = self.find.open;
            if self.back(cx) {
                if was_find {
                    self.focus.focus(window, cx);
                }
                cx.stop_propagation();
            }
            return;
        }
        if key == "enter" {
            match self.screen {
                Screen::Welcome => {
                    self.create_vault(window, cx);
                    cx.stop_propagation();
                    return;
                }
                Screen::Unlock => {
                    let key = self.unlock_key();
                    let wait = self.prefs.wait(&key, crate::settings::domain::now());
                    if wait == 0 {
                        self.unlock(cx);
                    }
                    cx.stop_propagation();
                    return;
                }
                _ => {}
            }
            if self.find.open {
                self.ensure_find_rows();
                let rows = std::mem::take(&mut self.find.rows);
                self.find_choose(&rows, window, cx);
                cx.stop_propagation();
                return;
            }
        }
        if self.find.open && !ctrl && (key == "down" || key == "up") {
            self.ensure_find_rows();
            let len = self.find.rows.len();
            self.find_move(key == "down", len);
            cx.notify();
            cx.stop_propagation();
            return;
        }
        if ctrl {
            match key.as_str() {
                "tab" => {
                    let total = self.boxes.tabs.len() + 1;
                    if self.screen == Screen::Main && self.boxes.session.is_some() && total > 1 {
                        let step = if m.shift { total - 1 } else { 1 };
                        let next = (self.boxes.active + step) % total;
                        self.switch(next, cx);
                    }
                    cx.stop_propagation();
                }
                "s" => {
                    self.schedule_save(cx);
                    cx.stop_propagation();
                }
                "l" => {
                    self.lock(cx);
                    cx.stop_propagation();
                }
                "k" => {
                    self.open_find(window, cx);
                    cx.stop_propagation();
                }
                "n" => {
                    if self.screen == Screen::Main {
                        if let Some(tab) = self.boxes.session.as_ref().map(|s| s.tab) {
                            match tab {
                                Tab::Passwords => self.add_login(window, cx),
                                Tab::Codes => self.new_code(window, cx),
                                Tab::Drive => self.add_note(window, cx),
                                _ => {}
                            }
                        }
                        cx.stop_propagation();
                    }
                }
                "f" => {
                    let target = if self.screen == Screen::Sources {
                        "recent_search"
                    } else if self
                        .boxes
                        .session
                        .as_ref()
                        .is_some_and(|s| s.tab == Tab::Drive)
                    {
                        "drive_search"
                    } else {
                        "list_search"
                    };
                    if target == "list_search" {
                        self.list_hidden = false;
                        cx.notify();
                    }
                    if let Some(field) = self.fields.get(target).cloned() {
                        field.update(cx, |state, cx| state.focus_handle(cx).focus(window, cx));
                    }
                    cx.stop_propagation();
                }
                "1" => {
                    self.boxes.pane(Tab::Passwords);
                    cx.notify();
                    cx.stop_propagation();
                }
                "2" => {
                    self.boxes.pane(Tab::Drive);
                    cx.notify();
                    cx.stop_propagation();
                }
                "3" => {
                    if let Some(s) = self.boxes.session.as_mut() {
                        s.selected = None;
                        s.editing_entry = None;
                        s.editing_folder = None;
                        s.show_new = false;
                        s.moving_entry = None;
                    }
                    self.ensure_password();
                    self.screen = Screen::Generate;
                    cx.notify();
                    cx.stop_propagation();
                }
                "4" => {
                    self.boxes.pane(Tab::Settings);
                    cx.notify();
                    cx.stop_propagation();
                }
                "5" => {
                    self.boxes.pane(Tab::Codes);
                    cx.notify();
                    cx.stop_propagation();
                }
                "h" => {
                    self.boxes.pane(Tab::Health);
                    cx.notify();
                    cx.stop_propagation();
                }
                "t" if self.screen == Screen::Main && self.boxes.selected().is_some() => {
                    self.autotype_selected(cx);
                    cx.stop_propagation();
                }
                "w" if self.screen == Screen::Main => {
                    let i = self.boxes.active;
                    self.close_tab(i, cx);
                    cx.stop_propagation();
                }
                "c" if !typing => {
                    if self.screen == Screen::Generate {
                        self.copy_generated(cx);
                    } else if self
                        .boxes
                        .session
                        .as_ref()
                        .is_some_and(|s| s.tab == Tab::Codes)
                        && let Some(id) = self.boxes.selected()
                    {
                        self.copy_code(&id, cx);
                    } else if self
                        .boxes
                        .session
                        .as_ref()
                        .is_some_and(|s| s.tab == Tab::Passwords)
                        && let Some(id) = self.boxes.selected()
                    {
                        self.copy_secret(&id, crate::entries::app::Secret::Password, cx);
                    }
                    cx.stop_propagation();
                }
                "b" if !typing => {
                    if let Some(id) = self.boxes.selected() {
                        this_copy_user(self, &id, cx);
                    }
                    cx.stop_propagation();
                }
                "z" if !typing => {
                    if self.undo_delete(cx) {
                        self.set_status(
                            "Deleted entry restored",
                            crate::boxes::domain::StatusKind::Saved,
                        );
                    }
                    cx.stop_propagation();
                }
                _ => {}
            }
            return;
        }
        if !typing {
            match key.as_str() {
                "delete" => {
                    self.ask_delete(cx);
                    cx.stop_propagation();
                }
                "f2" => {
                    let folder = self
                        .boxes
                        .selected()
                        .filter(|id| self.boxes.session.as_ref().is_some_and(|s| s.is_folder(id)));
                    if let Some(id) = folder {
                        self.edit_folder(&id, window, cx);
                    }
                }
                _ => {}
            }
        }
    }
}

fn this_copy_user(app: &mut App, id: &str, cx: &mut Context<App>) {
    app.copy_secret(id, crate::entries::app::Secret::Username, cx);
}
