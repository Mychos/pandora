use gpui::{AppContext as _, Context, Entity, Window};
use gpui_kit::component::input::{InputEvent, InputState};
use pandora_core::vault::model::now_secs;

use crate::shell::views::state::App;
impl App {
    #[allow(clippy::too_many_arguments)]
    fn ensure_custom_field(
        &mut self,
        login_id: &str,
        index: usize,
        kind: char,
        value: &str,
        secret: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let key = format!("{login_id}:{index}:{kind}");
        let entity = if let Some(entity) = self.custom_fields.get(&key).cloned() {
            entity
        } else {
            let placeholder = if kind == 'l' { "label" } else { "value" };
            let entity = cx.new(|cx| {
                let mut state = InputState::new(window, cx).placeholder(placeholder.to_owned());
                if secret && kind == 'v' {
                    state.set_masked(true, window, cx);
                }
                state
            });
            let owner = login_id.to_owned();
            let sub = cx.subscribe_in(
                &entity,
                window,
                move |this, state, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::Change) {
                        let value = state.read(cx).value().to_string();
                        this.set_custom_field(&owner, index, kind, value, cx);
                    }
                },
            );
            self.custom_subs.insert(key.clone(), sub);
            self.custom_fields.insert(key, entity.clone());
            entity
        };
        let masked = secret && kind == 'v';
        if entity.read(cx).presentation().is_masked() != masked {
            entity.update(cx, |state, cx| state.set_masked(masked, window, cx));
        }
        if entity.read(cx).value().as_ref() != value {
            entity.update(cx, |state, cx| {
                state.set_value(value.to_owned(), window, cx)
            });
        }
        entity
    }

    pub fn sync_custom_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((login_id, count)) = self.boxes.session.as_ref().and_then(|s| {
            let id = s.selected.clone()?;
            let count = s.vault.logins.iter().find(|l| l.id == id)?.fields.len();
            Some((id, count))
        }) else {
            return;
        };
        for index in 0..count {
            let Some((label, value, secret)) = self.boxes.session.as_ref().and_then(|s| {
                let field = s
                    .vault
                    .logins
                    .iter()
                    .find(|l| l.id == login_id)?
                    .fields
                    .get(index)?;
                Some((field.label.clone(), field.value.to_string(), field.secret))
            }) else {
                continue;
            };
            self.ensure_custom_field(&login_id, index, 'l', &label, false, window, cx);
            self.ensure_custom_field(&login_id, index, 'v', &value, secret, window, cx);
        }
    }

    pub fn reset_all_custom_fields(&mut self) {
        self.custom_fields.clear();
        self.custom_subs.clear();
    }

    fn set_custom_field(
        &mut self,
        login_id: &str,
        index: usize,
        kind: char,
        value: String,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        let Some(it) = s.login_mut(login_id) else {
            return;
        };
        let Some(field) = it.fields.get_mut(index) else {
            return;
        };
        let changed = if kind == 'l' {
            if field.label == value {
                false
            } else {
                field.label = value;
                true
            }
        } else if field.value.as_str() == value {
            false
        } else {
            field.value = zeroize::Zeroizing::new(value);
            true
        };
        if changed {
            it.touched(now_secs());
            s.commit(login_id);
            cx.notify();
        }
    }

    pub fn toggle_custom_secret(
        &mut self,
        login_id: &str,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.boxes.session.as_mut() else {
            return;
        };
        let Some(it) = s.login_mut(login_id) else {
            return;
        };
        let Some(field) = it.fields.get_mut(index) else {
            return;
        };
        field.secret = !field.secret;
        let secret = field.secret;
        it.touched(now_secs());
        s.commit(login_id);
        let key = format!("{login_id}:{index}:v");
        if let Some(entity) = self.custom_fields.get(&key).cloned() {
            entity.update(cx, |state, cx| state.set_masked(secret, window, cx));
        }
        cx.notify();
    }

    pub fn reset_custom_fields(&mut self, login_id: &str, cx: &mut Context<Self>) {
        let prefix = format!("{login_id}:");
        self.custom_fields
            .retain(|key, _| !key.starts_with(&prefix));
        self.custom_subs.retain(|key, _| !key.starts_with(&prefix));
        cx.notify();
    }
}
