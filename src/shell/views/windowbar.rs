use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Styled, Window, div, px,
};

use super::*;
use crate::boxes::domain::Screen;
use crate::shared::theme::{self, ACCENT, Icon};
use crate::shared::ui::{self, Ring as _};
use pandora_core::shared::i18n::t;
pub(crate) fn windowbar(
    app: &mut App,
    window: &mut Window,
    cx: &mut Context<App>,
    compact: bool,
) -> AnyElement {
    let p = theme::palette();
    let height = if compact { theme::NAV } else { theme::CHROME };
    let lead = if compact { 16.0 } else { 10.0 };
    let action_side = if compact { 44.0 } else { 38.0 };
    let action_glyph = if compact { 18.0 } else { 15.0 };

    let mut left = div().pl(px(lead)).h_full().flex().items_center();
    left = left.child(
        div()
            .mr(px(12.0 - (24.0 - 22.0 * 137.0 / 128.0)))
            .child(theme::logo_bar()),
    );
    if !compact {
        left = left.child(icon_flat(
            "bar-back",
            Icon::Back,
            p.muted,
            can_back(app),
            28.0,
            15.0,
            false,
            cx.listener(|this, _, _, cx| {
                if !this.back(cx) && this.screen != Screen::Sources {
                    this.screen = Screen::Sources;
                    cx.notify();
                }
            }),
        ));
    }
    left = left.child(icon_flat(
        "bar-generate",
        Icon::Dices,
        if app.screen == Screen::Generate {
            ACCENT
        } else {
            p.muted
        },
        true,
        action_side,
        action_glyph,
        app.screen == Screen::Generate,
        cx.listener(|this, _, _, cx| {
            if let Some(s) = this.boxes.session.as_mut() {
                s.selected = None;
                s.editing_entry = None;
                s.editing_folder = None;
                s.show_new = false;
                s.moving_entry = None;
            }
            this.ensure_password();
            this.screen = Screen::Generate;
            cx.notify();
        }),
    ));

    if !compact && let Some(current) = app.boxes.session.as_ref() {
        let at = app.boxes.active.min(app.boxes.tabs.len());
        left = left.child(div().w(px(12.0)));
        let count = app.boxes.tabs.len() + 1;
        for index in 0..count {
            let (is_current, name) = if index == at {
                (true, current.vault.name.as_str())
            } else {
                let tab = if index < at { index } else { index - 1 };
                (false, app.boxes.tabs[tab].vault.name.as_str())
            };
            let name = gpui::SharedString::from(name);
            let active = is_current && app.screen == Screen::Main;
            let tab_id = format!("vault-tab-{index}");
            let close_id = format!("vault-close-{index}");
            left = left.child(
                div()
                    .id(ElementId::Name(tab_id.into()))
                    .h_full()
                    .relative()
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .border_b_2()
                    .border_color(if active {
                        ACCENT
                    } else {
                        theme::rgba(0x000000, 0.0)
                    })
                    .when(active, |d| {
                        d.child(
                            div()
                                .absolute()
                                .left(px(-1.0))
                                .bottom(px(-2.0))
                                .w(px(1.0))
                                .h(px(2.0))
                                .bg(ACCENT),
                        )
                    })
                    .hover(|s| s.bg(p.panel))
                    .cursor_pointer()
                    .role(gpui::Role::Tab)
                    .aria_label(name.clone())
                    .aria_selected(active)
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(count)
                    .focusable()
                    .tab_stop(true)
                    .ring()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.switch(index, cx);
                    }))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(if is_current { p.text } else { p.muted })
                            .child(name),
                    )
                    .child(
                        div()
                            .id(ElementId::Name(close_id.into()))
                            .cursor_pointer()
                            .role(gpui::Role::Button)
                            .aria_label(t("Close box"))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .focusable()
                            .tab_stop(true)
                            .ring()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.close_tab(index, cx);
                                ui::restore_later(window, cx);
                            }))
                            .child(close_glyph(p.muted, height, 1.0, 3.0)),
                    ),
            );
        }
        left = left.child(icon_flat(
            "bar-add-box",
            Icon::Plus,
            p.muted,
            true,
            28.0,
            13.0,
            false,
            cx.listener(|this, _, _, cx| {
                this.screen = Screen::Sources;
                this.set_side(crate::auth::domain::Side::Machine, cx);
            }),
        ));
    }

    let drag = div().flex_1().h_full().when(!gpui_kit::is_mobile(), |d| {
        d.cursor_grab().on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                if event.click_count == 2 {
                    window.zoom_window();
                } else {
                    this.moved(cx);
                    window.start_window_move();
                }
            }),
        )
    });

    let mut right = div().h_full().flex().items_center();
    let thumb = if ui::viewport_width() < 360.0 {
        32.0
    } else {
        38.0
    };
    let settings_side = if compact { 44.0 } else { 38.0 };
    let glyph = action_glyph;
    if !compact
        && app.screen == Screen::Main
        && app.clip.is_some()
        && app.clip_seconds > 0
        && app.prefs.clip_clear > 0
    {
        right = right.child(
            div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .px(px(8.0))
                .child(theme::icon(Icon::Copy, 14.0, p.muted))
                .child(ui::mono(format!("{} s", app.clip_seconds), 12.5, p.text)),
        );
    }
    if let Some(chip) = sync_chip(app, compact || ui::viewport_width() < 850.0, cx) {
        right = right.child(chip);
    }
    right = right
        .child(bar_icon(
            "bar-settings",
            Icon::Sliders,
            if app.prefs_open { ACCENT } else { p.muted },
            glyph,
            settings_side,
            height,
            app.prefs_open,
            cx.listener(|this, _, _, cx| {
                this.prefs_open = true;
                cx.notify();
            }),
        ))
        .when(!gpui_kit::is_mobile(), |d| {
            d.when(ui::viewport_width() >= 380.0, |d| {
                d.child(pin_button(app, window, thumb, cx))
            })
            .child(window_glyph(
                "bar-min",
                false,
                p.muted,
                thumb,
                height,
                cx.listener(|_, _, window, _| window.minimize_window()),
            ))
            .child(window_glyph(
                "bar-max",
                true,
                p.muted,
                thumb,
                height,
                cx.listener(|_, _, window, _| window.zoom_window()),
            ))
            .child(bar_icon(
                "bar-close",
                Icon::X,
                p.muted,
                glyph,
                thumb,
                height,
                false,
                cx.listener(|this, _, window, cx| {
                    this.request_exit(
                        crate::shell::views::state::ExitAction::CloseWindow,
                        cx,
                    );
                    if this.exit_ready
                        == Some(crate::shell::views::state::ExitAction::CloseWindow)
                    {
                        this.exit_ready = None;
                        if !this.focus_conflict(cx) {
                            window.remove_window();
                        }
                    }
                }),
            ))
        });

    let mut bar = div()
        .relative()
        .w_full()
        .h(px(height))
        .flex_none()
        .flex()
        .items_center();
    let rows = (height as usize).saturating_sub(1);
    for row in 0..rows {
        bar = bar.child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(row as f32))
                .h(px(1.0))
                .bg(bar_row_bg(height, row)),
        );
    }
    bar.child(
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(1.0))
            .bg(p.hair),
    )
    .child(left)
    .child(drag)
    .child(right)
    .into_any_element()
}

/// Remote sync status. Local-only boxes use the disk indicator below.
fn sync_state(app: &App) -> Option<(Icon, gpui::Rgba, &'static str)> {
    let s = app.boxes.session.as_ref()?;
    let p = theme::palette();
    let remote = s.remote.as_ref()?;
    Some(if s.conflict {
        (Icon::RefreshCw, p.error, t("sync conflict"))
    } else if remote.blocked {
        (Icon::RefreshCw, p.error, t("sync paused"))
    } else if remote.read_only {
        (Icon::RefreshCw, p.faint, t("read-only mirror"))
    } else if s.dirty
        || (remote.kind == crate::settings::domain::GITHUB && s.push_at.is_some())
        || s.save_pending
        || (remote.kind == crate::settings::domain::GITHUB && remote.sha.is_empty())
    {
        (Icon::RefreshCw, p.otp, t("changes not sent"))
    } else {
        (Icon::Check, ACCENT, t("synced"))
    })
}

fn sync_chip(app: &mut App, compact: bool, cx: &mut Context<App>) -> Option<AnyElement> {
    use crate::shared::i18n::{Lang, lang};
    let s = app.boxes.session.as_ref()?;
    let p = theme::palette();
    let glyph = if compact { 18.0 } else { 16.0 };
    let local = s.remote.is_none() || s.save_failed || s.conflict;
    let (icon, label) = if local {
        let (saved, dirty, saving, failed, conflict) = match lang() {
            Lang::Es => (
                "Guardado localmente",
                "Cambios sin guardar",
                "Guardando…",
                "Error al guardar",
                "Conflicto en el archivo local",
            ),
            Lang::Fr => (
                "Enregistré localement",
                "Modifications non enregistrées",
                "Enregistrement…",
                "Échec de l’enregistrement",
                "Conflit de fichier local",
            ),
            Lang::En => (
                "Saved locally",
                "Unsaved changes",
                "Saving…",
                "Save failed",
                "Local file conflict",
            ),
        };
        let (color, label) = if s.conflict {
            (p.error, conflict)
        } else if s.save_failed {
            (p.error, failed)
        } else if s.save_pending {
            (p.ok, saving)
        } else if s.dirty {
            (p.otp, dirty)
        } else {
            (ACCENT, saved)
        };
        let disk = gpui::svg()
            .data(include_bytes!("../../../assets/icons/save.svg").as_slice())
            .size(px(glyph))
            .text_color(color);
        (disk.into_any_element(), label)
    } else {
        let (icon, color, label) = sync_state(app)?;
        (theme::icon(icon, glyph, color).into_any_element(), label)
    };
    let side = if compact { 44.0 } else { 38.0 };
    let label = gpui::SharedString::from(label);
    Some(
        div()
            .id("bar-sync")
            .debug_selector(|| "bar-sync".to_owned())
            .h_full()
            .min_w(px(side))
            .px(px(if compact { 10.0 } else { 8.0 }))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .cursor_pointer()
            .hover(move |s| s.bg(p.hover))
            .role(gpui::Role::Button)
            .aria_label(label.clone())
            .tooltip(ui::tip(label.clone()))
            .focusable()
            .tab_stop(true)
            .ring()
            .on_click(cx.listener(|this, _, _, cx| {
                this.boxes.pane(crate::boxes::domain::Tab::Settings);
                cx.notify();
            }))
            .child(icon)
            .when(!compact && !local, |d| {
                d.child(ui::text(label, 12.5, p.muted))
            })
            .into_any_element(),
    )
}
