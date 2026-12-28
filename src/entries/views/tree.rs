use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::{AnyElement, Context, ElementId, IntoElement, ParentElement, Styled, div, px};

use crate::entries::domain::{Axis, Group};
use crate::shared::theme::{self, ACCENT, Icon};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;
use pandora_core::shared::i18n::t;

pub(super) fn tree(
    app: &mut App,
    cx: &mut Context<App>,
    compact: bool,
    viewport: Option<(&gpui::ScrollHandle, f32)>,
) -> AnyElement {
    let Some(session) = app.boxes.session.as_mut() else {
        return div().into_any_element();
    };
    let axis = session.axis;
    App::ensure_groups(session, axis);
    let p = theme::palette();
    let Some(s) = app.boxes.session.as_ref() else {
        return div().into_any_element();
    };
    let Some(cache) = s.entries.as_ref() else {
        return div().into_any_element();
    };
    let Some((_, groups)) = cache.groups.as_ref() else {
        return div().into_any_element();
    };
    let blank = cache.query.trim().is_empty();
    if groups.is_empty() {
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
    let row_h = if compact { 42.0 } else { 34.0 };
    let glyph = if compact { 18.0 } else { 15.0 };
    let current = s.at.last().map(String::as_str);
    let fallback = match axis {
        Axis::Target => Icon::Globe,
        Axis::User => Icon::User,
    };
    let pitch = row_h + 6.0;
    let window = viewport.and_then(|(handle, height)| {
        let scrolled = (-handle.offset().y.as_f32()).max(0.0);
        crate::shared::ui::visible_window(groups.len(), scrolled, height, pitch, 2, 40)
    });
    let (start, end) = window.unwrap_or((0, groups.len()));
    let mut list = div().flex().flex_col().gap(px(6.0));
    if start > 0 {
        list = list.child(div().w_full().h(px(start as f32 * pitch - 6.0)));
    }
    for Group {
        label,
        element_id,
        rows,
        brand,
    } in groups.iter().skip(start).take(end.saturating_sub(start))
    {
        let count = rows.len();
        let here = current == Some(label.as_str());
        let glyph_el: AnyElement = if let Some(b) = *brand {
            theme::brand_img(b, glyph, ACCENT).into_any_element()
        } else {
            theme::icon(fallback, glyph, ACCENT).into_any_element()
        };
        let key = label.clone();
        list = list.child(
            div()
                .id(ElementId::Name(element_id.clone()))
                .w_full()
                .h(px(row_h))
                .px(px(14.0))
                .flex()
                .items_center()
                .gap(px(10.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(if here { ACCENT } else { p.hair })
                .bg(if here { p.accent_dim } else { p.panel })
                .hover(move |s| s.bg(if here { p.accent_dim } else { p.elev }))
                .cursor_pointer()
                .role(gpui::Role::Button)
                .aria_label(label.clone())
                .aria_selected(here)
                .focusable()
                .tab_stop(true)
                .ring()
                .on_click(cx.listener(move |this, _, window, cx| {
                    if let Some(s) = this.boxes.session.as_mut() {
                        s.at = vec![key.to_string()];
                        s.selected = None;
                    }
                    ui::restore_later(window, cx);
                    cx.notify();
                }))
                .child(glyph_el)
                .child(ui::truncated(label.clone(), 15.0, p.text, false).flex_1())
                .child(
                    div()
                        .pr(px(8.0))
                        .child(ui::text(count.to_string(), 12.5, p.faint)),
                ),
        );
    }
    let after = groups.len().saturating_sub(end);
    if after > 0 {
        list = list.child(div().w_full().h(px(after as f32 * pitch - 6.0)));
    }
    list.into_any_element()
}

pub(super) fn content(
    app: &mut App,
    cx: &mut Context<App>,
    compact: bool,
    root_folders: bool,
) -> AnyElement {
    let Some(session) = app.boxes.session.as_mut() else {
        return div().into_any_element();
    };
    let at_empty = session.at.is_empty();
    let axis = session.axis;
    App::ensure_groups(session, axis);
    let p = theme::palette();
    let mut out = div().flex().flex_col().w_full();
    if root_folders && at_empty {
        return out.child(tree(app, cx, compact, None)).into_any_element();
    }
    let Some(s) = app.boxes.session.as_ref() else {
        return div().into_any_element();
    };
    if let Some(label) = s.at.last() {
        let label = label.clone();
        out = out
            .child(
                div().flex().items_center().child(
                    div()
                        .id("tree-crumb")
                        .cursor_pointer()
                        .role(gpui::Role::Button)
                        .aria_label(label.clone())
                        .focusable()
                        .tab_stop(true)
                        .ring()
                        .on_click(cx.listener(|this, _, window, cx| {
                            if let Some(s) = this.boxes.session.as_mut() {
                                s.at.clear();
                                s.selected = None;
                            }
                            ui::restore_later(window, cx);
                            cx.notify();
                        }))
                        .child(ui::text(label, 12.5, p.muted)),
                ),
            )
            .child(div().h(px(10.0)));
    }
    let Some(cache) = s.entries.as_ref() else {
        return out.into_any_element();
    };
    let blank = cache.query.trim().is_empty();
    let selected = s.selected.as_deref();
    if at_empty {
        if cache.rows.is_empty() {
            return out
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
        return out
            .child(super::list::rows(
                cx,
                app.copied.as_ref(),
                cache.rows.iter(),
                total,
                None,
                selected,
                app.drop_over.as_deref(),
                app.drop_after,
                false,
                compact,
            ))
            .into_any_element();
    }
    let current = s.at.last().map(String::as_str);
    let rows = cache
        .groups
        .as_ref()
        .and_then(|(_, groups)| {
            groups
                .iter()
                .find(|group| Some(group.label.as_str()) == current)
        })
        .map(|group| group.rows.as_slice())
        .unwrap_or(&[]);
    let entries = || rows.iter().filter_map(|&index| cache.rows.get(index));
    if entries().next().is_none() {
        return out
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
    out.child(super::list::rows(
        cx,
        app.copied.as_ref(),
        entries(),
        rows.len(),
        None,
        selected,
        app.drop_over.as_deref(),
        app.drop_after,
        false,
        compact,
    ))
    .into_any_element()
}
