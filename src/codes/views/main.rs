use gpui::AppContext as _;
use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, ElementId, IntoElement, ParentElement, Styled, Window, div, px};
use pandora_core::shared::i18n::t;
use pandora_core::vault::model::now_secs;

use crate::shared::theme::{self, ACCENT, Icon};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;

use super::*;
pub fn main(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    let compact = window.viewport_size().width.as_f32() < theme::BREAKPOINT;
    let p = theme::palette();
    let scroll_handle = ui::scroll_handle("codes-scroll", window, cx);
    app.ensure_codes(now_secs());
    let Some(s) = app.boxes.session.as_ref() else {
        return div().into_any_element();
    };
    let Some(cache) = app.codes_cache.as_ref() else {
        return div().into_any_element();
    };
    let side = if compact { 44.0 } else { 28.0 };
    let glyph = if compact { 18.0 } else { 15.0 };
    let actions = div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(ui::icon_button(
            "codes-qr",
            Icon::QrCode,
            p.muted,
            glyph,
            side,
            true,
            "Read a QR",
            cx.listener(|this, _, _, cx| {
                this.show_qr = true;
                cx.notify();
            }),
        ))
        .child(ui::icon_button(
            "codes-new",
            Icon::Plus,
            ACCENT,
            glyph,
            side,
            true,
            "New code",
            cx.listener(|this, _, window, cx| this.new_code(window, cx)),
        ));
    let head = div()
        .flex()
        .items_center()
        .justify_end()
        .w_full()
        .pt(px(2.0))
        .pb(px(if compact { 16.0 } else { 30.0 }))
        .child(actions);

    let total = cache.rows.len();
    let visible = {
        let scrolled = (-scroll_handle.offset().y.as_f32()).max(0.0);
        crate::shared::ui::visible_window(
            total,
            scrolled,
            window.viewport_size().height.as_f32(),
            ROW + 6.0,
            2,
            80,
        )
    };
    let (start, end) = visible.unwrap_or((0, total));
    let mut rows = div().flex().flex_col().gap(px(6.0)).w_full();
    if cache.rows.is_empty() {
        rows = rows.child(ui::empty(t("no codes yet"), t("press + to add one")));
    } else {
        let icon_color = theme::tag_color(pandora_core::vault::model::Kind::Otp);
        if start > 0 {
            rows = rows.child(div().w_full().h(px(start as f32 * (ROW + 6.0) - 6.0)));
        }
        for row in cache
            .rows
            .iter()
            .skip(start)
            .take(end.saturating_sub(start))
        {
            let id = &row.id;
            let name = &row.name;
            let here = s.selected.as_deref() == Some(id.as_str());
            let copy_color = if here { p.text } else { p.muted };
            let id_click = id.clone();
            let id_copy = id.clone();
            let id_number = id.clone();
            let menu_id = id.clone();
            let drag_id = id.clone();
            let drag_name = name.clone();
            let drag_target = id.clone();
            let drop_anchor = id.clone();
            let element_id = row.element_id.clone();
            let debug_id = row.element_id.clone();
            let number_id = row.number_id.clone();
            let number_debug_id = row.number_id.clone();
            let copy_button_id = row.copy_button_id.clone();
            let drop_over_after = app.drop_over.as_deref() == Some(id.as_str()) && app.drop_after;
            let drop_over_before = app.drop_over.as_deref() == Some(id.as_str()) && !app.drop_after;
            let right: AnyElement = match &row.code {
                Some((code_text, countdown)) => {
                    let tint = if row.left <= TICK_FADE {
                        p.faint
                    } else {
                        p.text
                    };
                    let left = row.left;
                    let period = row.period.max(1);
                    let ring = if left <= TICK_FADE { p.error } else { ACCENT };
                    let hair = p.hair;
                    div()
                        .flex()
                        .items_center()
                        .child(
                            ui::mono(code_text.clone(), 19.0, tint)
                                .id(ElementId::Name(number_id))
                                .debug_selector(move || number_debug_id.to_string())
                                .cursor_pointer()
                                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation()
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.copy_code(id_number.as_str(), cx)
                                })),
                        )
                        .child(div().w(px(if compact { 8.0 } else { 19.0 })))
                        .child(
                            gpui::canvas(
                                |_, _, _| {},
                                move |bounds, _, window, _| {
                                    draw_ring(window, bounds, 0.0, 1.0, hair);
                                    if left > 0 {
                                        let done = (left as f32 / period as f32).clamp(0.0, 1.0);
                                        draw_ring(window, bounds, 0.0, done, ring);
                                    }
                                },
                            )
                            .w(px(16.0))
                            .h(px(16.0)),
                        )
                        .child(div().w(px(6.0)))
                        .child(ui::text(countdown.clone(), 12.5, p.faint))
                        .child(div().w(px(if compact { 4.0 } else { 10.0 })))
                        .child(ui::icon_button(
                            copy_button_id,
                            Icon::Copy,
                            copy_color,
                            glyph,
                            side,
                            true,
                            "Copy code",
                            cx.listener(move |this, _, _, cx| this.copy_code(id_copy.as_str(), cx)),
                        ))
                        .into_any_element()
                }
                None => ui::hint(t("Invalid TOTP secret or URI")).into_any_element(),
            };
            rows = rows.child(
                div()
                    .id(ElementId::Name(element_id))
                    .debug_selector(move || debug_id.to_string())
                    .w_full()
                    .h(px(ROW))
                    .px(px(if compact { 8.0 } else { 13.0 }))
                    .flex()
                    .items_center()
                    .gap(px(if compact { 8.0 } else { 23.0 }))
                    .rounded(px(8.0))
                    .role(gpui::Role::Button)
                    .aria_label(name.clone())
                    .aria_selected(here)
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                            this.row_menu = Some(crate::shell::views::state::RowMenu {
                                kind: crate::shell::views::state::MenuKind::Code,
                                id: menu_id.to_string(),
                                position: event.position,
                            });
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    )
                    .on_drag(
                        CodeDrag {
                            id: drag_id,
                            name: drag_name,
                        },
                        |drag, _, _, cx| {
                            cx.new(|_| CodeDragPreview {
                                name: drag.name.clone(),
                            })
                        },
                    )
                    .on_drag_move(cx.listener(
                        move |this, event: &gpui::DragMoveEvent<CodeDrag>, _, cx| {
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
                    .can_drop(|value, _, _| value.is::<CodeDrag>())
                    .on_drop(cx.listener(move |this, drag: &CodeDrag, _, cx| {
                        let after = this.drop_after;
                        this.drop_over = None;
                        this.drop_after = false;
                        this.reorder_record(drag.id.as_str(), drop_anchor.as_str(), after, cx);
                    }))
                    .when(drop_over_before, |d| d.border_t_2().border_color(ACCENT))
                    .when(drop_over_after, |d| d.border_b_2().border_color(ACCENT))
                    .border_1()
                    .border_color(if here { ACCENT } else { p.hair })
                    .bg(if here { p.accent_dim } else { p.panel })
                    .hover(|s| s.bg(if here { p.accent_dim } else { p.elev }))
                    .cursor_pointer()
                    .focusable()
                    .tab_stop(true)
                    .ring()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select_otp(id_click.as_str(), window, cx)
                    }))
                    .child(div().relative().top(px(1.0)).child(theme::icon(
                        Icon::RefreshCw,
                        15.0,
                        icon_color,
                    )))
                    .child(
                        div().flex_1().min_w(px(0.0)).child(
                            ui::truncated(name.clone(), 15.0, p.text, true)
                                .relative()
                                .left(px(-1.0)),
                        ),
                    )
                    .child(right),
            );
        }
        let after = total.saturating_sub(end);
        if after > 0 {
            rows = rows.child(div().w_full().h(px(after as f32 * (ROW + 6.0) - 6.0)));
        }
    }

    div()
        .size_full()
        .bg(p.paper)
        .flex()
        .flex_col()
        .pl(px(if compact { 14.0 } else { 20.0 }))
        .pr(px(if compact { 14.0 } else { 20.0 }))
        .pt(px(if compact { 14.0 } else { 20.0 }))
        .pb(px(if compact { 14.0 } else { 20.0 }))
        .child(head)
        .child(
            div()
                .relative()
                .flex_1()
                .min_h(px(0.0))
                .child(
                    div()
                        .id("codes-scroll")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&scroll_handle)
                        .pr(px(ui::SCROLL_SPACE))
                        .child(div().w_full().child(rows)),
                )
                .child(ui::scroll_fade(&scroll_handle, p.paper))
                .child(ui::scrollbar(
                    "codes",
                    &scroll_handle,
                    0.0,
                    compact,
                    window,
                    cx,
                )),
        )
        .into_any_element()
}

fn draw_ring(
    window: &mut gpui::Window,
    bounds: gpui::Bounds<gpui::Pixels>,
    from: f32,
    to: f32,
    color: gpui::Rgba,
) {
    let size = bounds.size.width.as_f32().min(bounds.size.height.as_f32());
    let radius = (size - 2.0).max(1.0) / 2.0;
    let center = bounds.center();
    let steps = ((to - from).abs() * 32.0).ceil().max(2.0) as usize;
    let mut builder = gpui::PathBuilder::stroke(px(2.0));
    for step in 0..=steps {
        let turn = from + (to - from) * (step as f32 / steps as f32);
        let angle = -std::f32::consts::FRAC_PI_2 + turn * std::f32::consts::TAU;
        let point = center + gpui::point(px(radius * angle.cos()), px(radius * angle.sin()));
        if step == 0 {
            builder.move_to(point);
        } else {
            builder.line_to(point);
        }
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}
