use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, ElementId, IntoElement, ParentElement, Styled, div, px};
use pandora_core::shared::i18n::t;

use super::*;
use crate::boxes::domain::Confirm;
use crate::shared::theme::{self, Icon};
use crate::shared::ui;
use crate::shell::views::state::{App, OpKind};

pub(crate) fn access_card_body(app: &mut App, cx: &mut Context<App>) -> AnyElement {
    let p = theme::palette();
    let Some(session) = app.boxes.session.as_ref() else {
        return div().into_any_element();
    };
    let active = session.creds.active().map(str::to_owned);
    let rows: Vec<(String, String, bool)> = session
        .creds
        .access()
        .iter()
        .filter(|slot| slot.is_password())
        .map(|slot| {
            let label = session
                .vault
                .access_name(&slot.id)
                .map(str::to_owned)
                .unwrap_or_else(|| t("password").to_owned());
            (
                slot.id.clone(),
                label,
                active.as_deref() == Some(slot.id.as_str()),
            )
        })
        .collect();
    let busy = matches!(
        &app.op_kind,
        Some(OpKind::AddAccess) | Some(OpKind::RevokeAccess)
    );
    let name_state = app.fields["access_name"].clone();
    let password_state = app.fields["access_password"].clone();

    let mut list = div().flex().flex_col().gap(px(8.0)).w_full();
    for (id, label, is_active) in rows {
        let remove = {
            let target = id.clone();
            ui::icon_button(
                ElementId::Name(format!("access-remove-{id}").into()),
                Icon::Trash,
                p.error,
                15.0,
                ui::field_height(),
                !busy,
                format!("Remove {label}"),
                cx.listener(move |this, _, _, cx| {
                    this.confirm = Some(Confirm::RevokeAccess(target.clone()));
                    cx.notify();
                }),
            )
        };
        list = list.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .w_full()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(ui::text(label, 15.0, p.text)),
                )
                .when(is_active, |d| d.child(ui::hint(t("this session"))))
                .when(!is_active, |d| d.child(remove)),
        );
    }

    let form = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .w_full()
        .when(busy, |d| d.opacity(0.6))
        .child(ui::field_sized(&name_state, busy, 35.0, 11.0, false))
        .child(secret_row(
            &password_state,
            "access_password",
            t("password for this person"),
            cx,
        ))
        .child(
            ui::button(
                "access-add",
                t("Add password"),
                Some(Icon::Plus),
                ui::Kind::Primary,
                !busy,
                cx.listener(|this, _, _, cx| this.add_access(cx)),
            )
            .w_full(),
        );

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .w_full()
        .child(list)
        .child(ui::hint(t(
            "each password opens the whole box. Removing one re-encrypts the box under a new key; copies already made keep opening with the old password.",
        )))
        .child(form)
        .into_any_element()
}
