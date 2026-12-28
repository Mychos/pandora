use gpui::AnimationExt as _;
use gpui::AppContext as _;
use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, ElementId, IntoElement, ParentElement, Styled, div, px};

use crate::entries::app::Secret;
use crate::entries::domain::EntryRow;
use crate::shared::theme::{self, ACCENT, Icon};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;
use pandora_core::shared::i18n::t;

use super::*;

pub(super) fn list(
    app: &mut App,
    cx: &mut Context<App>,
    allow_drag: bool,
    compact: bool,
    viewport: Option<(&gpui::ScrollHandle, f32)>,
) -> AnyElement {
    if let Some(s) = app.boxes.session.as_mut() {
        App::ensure_entries(s);
    }
    let Some(s) = app.boxes.session.as_ref() else {
        return div().into_any_element();
    };
    let blank = s.search.trim().is_empty();
    let Some(cache) = s.entries.as_ref() else {
        return div().into_any_element();
    };
    if cache.rows.is_empty() {
        return div()
            .child(ui::empty(
                if blank {
                    t("no passwords yet")
                } else {
                    t("nothing matches your search")
                },
                if blank {
                    t("press + new to create one")
                } else {
                    ""
                },
            ))
            .into_any_element();
    }
    let total = cache.rows.len();
    let window = viewport.and_then(|(handle, viewport)| {
        let scrolled = (-handle.offset().y.as_f32()).max(0.0);
        crate::shared::ui::visible_window(total, scrolled, viewport, ROW + 6.0, 2, 80)
    });
    rows(
        cx,
        app.copied.as_ref(),
        cache.rows.iter(),
        total,
        window,
        s.selected.as_deref(),
        app.drop_over.as_deref(),
        app.drop_after,
        allow_drag,
        compact,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn rows<'a>(
    cx: &mut Context<App>,
    copied: Option<&(String, Secret, std::time::Instant)>,
    entries: impl Iterator<Item = &'a EntryRow>,
    total: usize,
    window: Option<(usize, usize)>,
    selected: Option<&str>,
    drop_over: Option<&str>,
    drop_after: bool,
    allow_drag: bool,
    compact: bool,
) -> AnyElement {
    let p = theme::palette();
    let tint = theme::tag_color(pandora_core::vault::model::Kind::Login);
    let glyph_size = if compact { 22.0 } else { 19.0 };
    let mark_side = if compact { 48.0 } else { 28.0 };
    let mark_glyph = if compact { 18.0 } else { 15.0 };
    let (start, end) = window.unwrap_or((0, total));
    let mut list = div().flex().flex_col().gap(px(6.0));
    if start > 0 {
        list = list.child(div().w_full().h(px(start as f32 * (ROW + 6.0) - 6.0)));
    }
    for EntryRow {
        id,
        name,
        sub,
        brand,
        has_pass,
        element_id,
        user_button_id,
        pass_button_id,
        aria,
    } in entries.skip(start).take(end.saturating_sub(start))
    {
        let checked = |field| copied.is_some_and(|(entry, key, _)| entry == id && *key == field);
        let selected = selected == Some(id.as_str());
        let glyph: AnyElement = if let Some(b) = *brand {
            theme::brand_img(b, glyph_size, tint).into_any_element()
        } else {
            theme::icon(Icon::Key, glyph_size, tint).into_any_element()
        };
        let row_id = element_id.clone();
        let user_id = id.clone();
        let user_id_click = id.clone();
        let menu_id = id.clone();
        let pass_id = id.clone();
        let drag_id = id.clone();
        let drag_name = name.clone();
        let drag_target = id.clone();
        let drag_anchor = id.clone();
        let has_user = !sub.is_empty();
        let has_pass = *has_pass;
        let action_color = if selected { p.text } else { p.muted };
        let drop_over_after = drop_over == Some(id.as_str()) && drop_after;
        let drop_over_before = drop_over == Some(id.as_str()) && !drop_after;
        list = list.child(
            div()
                .id(ElementId::Name(element_id.clone()))
                .debug_selector(move || row_id.to_string())
                .on_mouse_down(
                    gpui::MouseButton::Right,
                    cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                        this.row_menu = Some(crate::shell::views::state::RowMenu {
                            kind: crate::shell::views::state::MenuKind::Login,
                            id: menu_id.to_string(),
                            position: event.position,
                        });
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .when(allow_drag, {
                    let cx_drag = &mut *cx;
                    move |d| {
                        d.on_drag(
                            LoginDrag {
                                id: drag_id,
                                name: drag_name,
                            },
                            |drag, _, _, cx| {
                                cx.new(|_| LoginDragPreview {
                                    name: drag.name.clone(),
                                })
                            },
                        )
                        .on_drag_move(cx_drag.listener(
                            move |this, event: &gpui::DragMoveEvent<LoginDrag>, _, cx| {
                                let after = event.event.position.y > event.bounds.center().y;
                                let hit = event.bounds.contains(&event.event.position);
                                if hit {
                                    if this.drop_over.as_deref() != Some(drag_target.as_str())
                                        || this.drop_after != after
                                    {
                                        this.drop_over = Some(drag_target.to_string());
                                        this.drop_after = after;
                                        cx.notify();
                                    }
                                } else if this.drop_over.as_deref() == Some(drag_target.as_str()) {
                                    this.drop_over = None;
                                    cx.notify();
                                }
                            },
                        ))
                        .can_drop(|value, _, _| value.is::<LoginDrag>())
                        .on_drop(cx_drag.listener(
                            move |this, drag: &LoginDrag, _, cx| {
                                let after = this.drop_after;
                                this.drop_over = None;
                                this.drop_after = false;
                                this.reorder_record(&drag.id, drag_anchor.as_str(), after, cx);
                            },
                        ))
                    }
                })
                .when(drop_over_before, |d| d.border_t_2().border_color(ACCENT))
                .when(drop_over_after, |d| d.border_b_2().border_color(ACCENT))
                .w_full()
                .h(px(ROW))
                .px(px(13.0))
                .flex()
                .items_center()
                .gap(px(12.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(if selected { ACCENT } else { p.panel })
                .bg(if selected { p.accent_dim } else { p.panel })
                .hover(|s| s.bg(if selected { p.accent_dim } else { p.hover }))
                .cursor_pointer()
                .role(gpui::Role::Button)
                .aria_label(aria.clone())
                .aria_selected(selected)
                .focusable()
                .tab_stop(true)
                .ring()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.select_login(&user_id_click, window, cx)
                }))
                .child(div().relative().child(glyph).with_spring(
                    "brand-lift",
                    ui::motion::selection(selected),
                    |icon, amount| icon.top(px(1.0 - amount * 2.0)).left(px(amount * 3.0)),
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(3.0))
                        .pb(px(1.0))
                        .child(ui::truncated(name.clone(), 15.0, p.text, false))
                        .when(has_user, |d| {
                            d.child(ui::truncated(sub.clone(), 12.5, p.muted, false))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .when(has_user, |d| {
                            d.child(ui::icon_button(
                                user_button_id.clone(),
                                if checked(Secret::Username) {
                                    Icon::Check
                                } else {
                                    Icon::User
                                },
                                if checked(Secret::Username) {
                                    ACCENT
                                } else {
                                    action_color
                                },
                                mark_glyph,
                                mark_side,
                                true,
                                t("copy username"),
                                cx.listener(move |this, _, _, cx| {
                                    this.copy_secret(user_id.as_str(), Secret::Username, cx);
                                }),
                            ))
                        })
                        .when(has_pass, |d| {
                            d.child(ui::icon_button(
                                pass_button_id.clone(),
                                if checked(Secret::Password) {
                                    Icon::Check
                                } else {
                                    Icon::Copy
                                },
                                if checked(Secret::Password) {
                                    ACCENT
                                } else {
                                    action_color
                                },
                                mark_glyph,
                                mark_side,
                                true,
                                t("copy password"),
                                cx.listener(move |this, _, _, cx| {
                                    this.copy_secret(pass_id.as_str(), Secret::Password, cx);
                                }),
                            ))
                        }),
                ),
        );
    }
    let after = total.saturating_sub(end);
    if after > 0 {
        list = list.child(div().w_full().h(px(after as f32 * (ROW + 6.0) - 6.0)));
    }
    div()
        .w_full()
        .min_h(px(220.0))
        .flex()
        .flex_col()
        .on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                this.row_menu = Some(crate::shell::views::state::RowMenu {
                    kind: crate::shell::views::state::MenuKind::PasswordEmpty,
                    id: String::new(),
                    position: event.position,
                });
                cx.stop_propagation();
                cx.notify();
            }),
        )
        .child(list)
        .into_any_element()
}
