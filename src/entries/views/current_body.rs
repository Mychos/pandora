use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};

use crate::boxes::domain::Field;
use crate::entries::app::Secret;
use crate::shared::theme::{self, ACCENT, Icon};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;
use pandora_core::shared::i18n::t;
use pandora_core::vault::crypto::{Strength, strength};

#[allow(clippy::too_many_arguments)]
pub(super) fn current_body(
    app: &mut App,
    _window: &mut Window,
    cx: &mut Context<App>,
    id: &str,
    url_rule: pandora_core::vault::matching::Rule,
    user_state: &gpui::Entity<gpui_kit::component::input::InputState>,
    url_state: &gpui::Entity<gpui_kit::component::input::InputState>,
    pass_state: &gpui::Entity<gpui_kit::component::input::InputState>,
    notes_state: &gpui::Entity<gpui_kit::component::input::TextareaState>,
    pass_shown: bool,
    notes_shown: bool,
    stack: bool,
) -> AnyElement {
    let p = theme::palette();
    let shift = if ui::compact() { 0.0 } else { 7.0 };
    let rule_open = app
        .dropdown
        .as_ref()
        .is_some_and(|(key, _)| *key == "url_rule");
    let id_owned = id.to_owned();
    let pass_target = pass_state.clone();
    let username_id = id.to_owned();
    let copied = |field| {
        app.copied
            .as_ref()
            .is_some_and(|(entry, key, _)| entry == id && *key == field)
    };
    let label = |key: &'static str| div().mb(px(5.0)).child(ui::label(t(key)));
    let rating = app.boxes.session.as_ref().and_then(|s| {
        let login = s.vault.logins.get(s.login_index(id)?)?;
        (!login.password.is_empty()).then(|| strength(&login.password))
    });
    let copy_id = id.to_owned();
    let copy_notes_id = id.to_owned();
    let notes_id = id.to_owned();
    let gen_id = id.to_owned();
    let del_id = id.to_owned();

    let url_id_rule = id.to_owned();
    let url_id_add = id.to_owned();
    let notes_area = ui::notes(
        notes_state,
        &format!("notes-{id}"),
        notes_shown,
        copied(Secret::Notes),
        cx.listener(move |this, _, window, cx| {
            this.toggle_reveal(&notes_id, Field::Notes, window, cx);
        }),
        cx.listener(move |this, _, _, cx| {
            this.copy_secret(&copy_notes_id, Secret::Notes, cx);
        }),
    )
    .min_h(px(if ui::compact() { 156.0 } else { 136.0 }));

    let body = div()
        .flex()
        .flex_col()
        .flex_grow_1()
        .flex_shrink_0()
        .child(label("username"))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .w_full()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(ui::field_sized(user_state, false, 32.0, 9.0, false)),
                )
                .child(
                    ui::icon_button(
                        format!("entry-user-copy-{id}"),
                        if copied(Secret::Username) {
                            Icon::Check
                        } else {
                            Icon::Copy
                        },
                        if copied(Secret::Username) {
                            ACCENT
                        } else {
                            p.muted
                        },
                        15.0,
                        28.0,
                        true,
                        t("copy username"),
                        cx.listener(move |this, _, _, cx| {
                            this.copy_secret(&username_id, Secret::Username, cx)
                        }),
                    )
                    .debug_selector(|| "entry-user-copy".to_owned())
                    .mr(px(-shift)),
                ),
        )
        .child(div().h(px(14.0)))
        .child(label("password"))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(if stack { 8.0 } else { 6.0 }))
                .w_full()
                .when(stack, |d| d.flex_wrap().justify_end())
                .child(
                    div()
                        .when(stack, |d| d.w_full().flex_none())
                        .when(!stack, |d| d.flex_1())
                        .min_w(px(0.0))
                        .child(ui::field_mono(pass_state, false)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .mr(px(-shift))
                        .child(ui::icon_button(
                            format!("entry-pass-reveal-{id}"),
                            if pass_shown { Icon::EyeOff } else { Icon::Eye },
                            p.muted,
                            15.0,
                            28.0,
                            true,
                            if pass_shown {
                                "Hide password"
                            } else {
                                "Show password"
                            },
                            cx.listener(move |this, _, window, cx| {
                                let masked = pass_target.read(cx).presentation().is_masked();
                                pass_target
                                    .update(cx, |state, cx| state.set_masked(!masked, window, cx));
                                this.toggle_reveal(&id_owned, Field::Password, window, cx);
                            }),
                        ))
                        .child(ui::icon_button(
                            format!("entry-pass-copy-{id}"),
                            if copied(Secret::Password) {
                                Icon::Check
                            } else {
                                Icon::Copy
                            },
                            if copied(Secret::Password) {
                                ACCENT
                            } else {
                                p.muted
                            },
                            15.0,
                            28.0,
                            true,
                            t("copy password"),
                            cx.listener(move |this, _, _, cx| {
                                this.copy_secret(&copy_id, Secret::Password, cx)
                            }),
                        ))
                        .child(ui::icon_button(
                            format!("entry-gen-{id}"),
                            Icon::Dices,
                            ACCENT,
                            15.0,
                            28.0,
                            true,
                            "Generate password",
                            cx.listener(move |this, _, _, cx| {
                                this.generator.entry = Some(gen_id.clone());
                                cx.notify();
                            }),
                        )),
                ),
        )
        .when_some(rating, |d, value| {
            let (count, color) = match value {
                Strength::Weak => (1, p.error),
                Strength::Fair => (2, p.otp),
                Strength::Strong => (3, ACCENT),
            };
            d.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .mt(px(5.0))
                    .children((0..3).map(|i| {
                        div()
                            .flex_none()
                            .w(px(14.0))
                            .h(px(4.0))
                            .rounded(px(2.0))
                            .bg(if i < count { color } else { p.hair })
                    }))
                    .child(div().ml(px(4.0)).flex_1().min_w(px(0.0)).child(ui::text(
                        t(value.label()),
                        12.5,
                        p.muted,
                    ))),
            )
        })
        .child(div().h(px(14.0)))
        .child(label("URL"))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .w_full()
                .when(stack, |d| d.flex_wrap())
                .child(
                    div()
                        .when(stack, |d| d.w_full().flex_none())
                        .when(!stack, |d| d.flex_1())
                        .min_w(px(0.0))
                        .pt(px(1.0))
                        .child(ui::field_sized(url_state, false, 31.0, 9.0, false)),
                )
                .child(
                    div()
                        .id("entry-rule")
                        .debug_selector(|| "entry-rule".to_owned())
                        .when(stack, |d| d.flex_1().min_w(px(0.0)))
                        .when(!stack, |d| d.w(px(100.0)))
                        .h(px(ui::grow_target(32.0)))
                        .px(px(14.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .rounded(px(6.0))
                        .bg(p.elev)
                        .cursor_pointer()
                        .role(gpui::Role::Button)
                        .aria_label(format!("URL rule: {}", url_rule.label()))
                        .aria_expanded(rule_open)
                        .focusable()
                        .tab_stop(true)
                        .ring()
                        .on_click(cx.listener(move |this, event: &gpui::ClickEvent, _, cx| {
                            let _ = &url_id_rule;
                            let open = this
                                .dropdown
                                .as_ref()
                                .is_some_and(|(key, _)| *key == "url_rule");
                            this.dropdown = if open {
                                None
                            } else {
                                Some(("url_rule", event.position()))
                            };
                            cx.stop_propagation();
                            cx.notify();
                        }))
                        .child(ui::text(url_rule.label(), 15.0, p.text))
                        .child(
                            div()
                                .relative()
                                .left(px(-2.0))
                                .top(px(1.0))
                                .child(theme::combo_arrow()),
                        ),
                )
                .child(
                    ui::icon_button(
                        "entry-url-add",
                        Icon::Plus,
                        ACCENT,
                        14.0,
                        28.0,
                        true,
                        "Add URL",
                        cx.listener(move |this, _, _, cx| {
                            if let Some(s) = this.boxes.session.as_mut()
                                && let Some(it) =
                                    s.vault.logins.iter_mut().find(|l| l.id == url_id_add)
                            {
                                it.extra_urls.push(pandora_core::vault::matching::Uri {
                                    url: String::new(),
                                    rule: pandora_core::vault::matching::Rule::Domain,
                                });
                                s.commit(&url_id_add);
                            }
                            cx.notify();
                        }),
                    )
                    .mr(px(-shift)),
                ),
        )
        .child(div().h(px(14.0)))
        .child(notes_area)
        .child(div().h(px(12.0)))
        .child(
            div().flex().justify_end().items_center().child(
                ui::icon_button(
                    format!("entry-delete-{id}"),
                    Icon::Trash,
                    p.error,
                    16.0,
                    28.0,
                    true,
                    "Delete entry",
                    cx.listener(move |this, _, _, cx| {
                        this.confirm = Some(crate::boxes::domain::Confirm::Entry(del_id.clone()));
                        cx.notify();
                    }),
                )
                .debug_selector(|| "entry-delete".to_owned())
                .mr(px(-shift)),
            ),
        );
    body.into_any_element()
}
