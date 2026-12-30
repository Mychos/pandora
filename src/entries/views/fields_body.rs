use gpui::InteractiveElement as _;
use gpui::{AnyElement, Context, ElementId, IntoElement, ParentElement, Styled, Window, div, px};

use crate::boxes::domain::StatusKind;
use crate::shared::theme::{self, Icon};
use crate::shared::ui;
use crate::shell::views::state::App;
use pandora_core::shared::i18n::t;

pub(super) fn fields_body(
    app: &mut App,
    _window: &mut Window,
    cx: &mut Context<App>,
    id: &str,
    content_width: f32,
) -> AnyElement {
    let p = theme::palette();
    let Some(s) = app.boxes.session.as_ref() else {
        return div().into_any_element();
    };
    let fields: Vec<_> = s
        .login_index(id)
        .and_then(|index| s.vault.logins.get(index))
        .map(|l| {
            l.fields
                .iter()
                .enumerate()
                .map(|(index, f)| (index, f.secret, !f.value.is_empty()))
                .collect()
        })
        .unwrap_or_default();
    let id_add = id.to_owned();
    let mut list = div().flex().flex_col().gap(px(8.0)).flex_1();
    if fields.is_empty() {
        list = list.child(ui::hint(t("no extra fields yet")));
    }
    for (index, secret, has_value) in fields {
        let Some((label_state, value_state)) = app
            .custom_fields
            .get(&format!("{id}:{index}:l"))
            .cloned()
            .zip(app.custom_fields.get(&format!("{id}:{index}:v")).cloned())
        else {
            continue;
        };
        let id_copy = id.to_owned();
        let id_del = id.to_owned();
        let id_secret = id.to_owned();
        let field_number = index + 1;
        let label = ui::record_field(&label_state, false);
        let value = ui::record_field(&value_state, false);
        let copy = ui::icon_button(
            ElementId::Name(format!("field-copy-{index}").into()),
            Icon::Copy,
            p.muted,
            14.0,
            28.0,
            has_value,
            format!("Copy field {field_number}"),
            cx.listener(move |this, _, _, cx| {
                let _ = &id_copy;
                if let Some(s) = this.boxes.session.as_ref()
                    && let Some(l) = s.vault.logins.iter().find(|l| l.id == id_copy)
                    && let Some(f) = l.fields.get(index)
                {
                    let value = f.value.to_string();
                    this.copy_text(&value, cx);
                    this.set_status("Field copied", StatusKind::Saved);
                }
                cx.notify();
            }),
        );
        let reveal = ui::icon_button(
            ElementId::Name(format!("field-secret-{index}").into()),
            if secret { Icon::EyeOff } else { Icon::Eye },
            p.muted,
            14.0,
            28.0,
            true,
            format!(
                "{} field {field_number}",
                if secret { "Hide" } else { "Show" }
            ),
            cx.listener(move |this, _, window, cx| {
                this.toggle_custom_secret(&id_secret, index, window, cx);
            }),
        );
        let delete = ui::icon_button(
            ElementId::Name(format!("field-del-{index}").into()),
            Icon::Trash,
            p.error,
            14.0,
            28.0,
            true,
            format!("Delete field {field_number}"),
            cx.listener(move |this, _, window, cx| {
                if let Some(s) = this.boxes.session.as_mut()
                    && let Some(l) = s.vault.logins.iter_mut().find(|l| l.id == id_del)
                    && index < l.fields.len()
                {
                    l.fields.remove(index);
                    l.touched(pandora_core::vault::model::now_secs());
                    s.commit(&id_del);
                }
                this.reset_custom_fields(&id_del, cx);
                this.sync_custom_fields(window, cx);
                cx.notify();
            }),
        );
        let shift = if ui::compact() { 0.0 } else { 7.0 };
        let actions = div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .mr(px(-shift))
            .child(copy)
            .child(reveal)
            .child(delete);
        if content_width < 420.0 {
            list = list
                .child(label)
                .child(value)
                .child(div().flex().justify_end().child(actions));
        } else if content_width < if ui::compact() { 560.0 } else { 430.0 } {
            list = list
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .w_full()
                        .child(div().flex_1().min_w(px(0.0)).child(label))
                        .child(actions),
                )
                .child(value);
        } else {
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .w_full()
                    .child(div().w(px(150.0)).flex_shrink_0().child(label))
                    .child(div().flex_1().min_w(px(0.0)).child(value))
                    .child(actions),
            );
        }
    }
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .flex_1()
        .child(list)
        .child(
            ui::button(
                "entry-field-add",
                t("Add field"),
                Some(Icon::Plus),
                ui::Kind::Secondary,
                true,
                cx.listener(move |this, _, window, cx| {
                    if let Some(s) = this.boxes.session.as_mut()
                        && let Some(l) = s.vault.logins.iter_mut().find(|l| l.id == id_add)
                    {
                        l.fields
                            .push(pandora_core::vault::model::Field::new("Field", "", false));
                        l.touched(pandora_core::vault::model::now_secs());
                        s.commit(&id_add);
                    }
                    this.reset_custom_fields(&id_add, cx);
                    this.sync_custom_fields(window, cx);
                    cx.notify();
                }),
            )
            .w_full()
            .debug_selector(|| "entry-field-add".to_owned()),
        )
        .into_any_element()
}
