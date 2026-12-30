use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, CursorStyle, ExternalPaths, Focusable as _, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Render, StatefulInteractiveElement as _, Styled,
    Window, div, px,
};

use super::*;
use crate::boxes::domain::Screen;
use crate::shared::theme::{self, ACCENT};
use crate::shared::ui;
use gpui::AnimationExt as _;
impl Render for App {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = self.poll_recents();
        if let Some(session) = self.boxes.session.as_mut() {
            session.prune_drafts();
        }
        let field = self.pending_field.take();
        let note_sync = std::mem::take(&mut self.pending_note_sync);
        if note_sync {
            cx.defer_in(window, move |this, window, cx| {
                this.sync_drive_fields(window, cx);
                cx.notify();
            });
        }
        let clear = std::mem::take(&mut self.pending_clear_secrets);
        let github = self.github_reply_open.take();
        let focus_unlock = std::mem::take(&mut self.auth.unlock_focus);
        if field.is_some() || clear || github.is_some() || focus_unlock {
            cx.defer_in(window, move |this, window, cx| {
                if let Some((key, value)) = field {
                    this.set_field(key, &value, window, cx);
                }
                if clear {
                    this.clear_secret_fields(window, cx);
                }
                if let Some(path) = github {
                    let text = path.display().to_string();
                    this.auth.unlock_path = text.clone();
                    this.set_field("unlock_path", &text, window, cx);
                    this.enter_unlock(cx);
                    this.set_status(
                        "Copy brought in from GitHub",
                        crate::boxes::domain::StatusKind::Saved,
                    );
                }
                if focus_unlock && this.screen == Screen::Unlock {
                    let input = this.fields.get("unlock_password").cloned();
                    if let Some(input) = input {
                        input.update(cx, |state, cx| {
                            state.focus_handle(cx).focus(window, cx);
                        });
                    }
                }
                cx.notify();
            });
        }
        let active = window.is_window_active();
        let released = std::mem::take(&mut self.curtain_released);
        let curtain = self.curtain.frame(
            active,
            self.prefs.hide_unfocused,
            std::time::Instant::now(),
            released,
        );
        if let Some(delay) = curtain.wake {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(delay).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
        let cover = curtain.covering;
        let p = theme::palette();
        let viewport = window.viewport_size();
        let viewport_width = viewport.width.as_f32();
        let compact = viewport_width < theme::BREAKPOINT;
        crate::shared::ui::set_width(viewport_width);

        let mut root = div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(gpui::Rgba {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            })
            .font_family(theme::FAMILY)
            .text_color(p.text)
            .track_focus(&self.focus)
            .key_context("App")
            .on_key_down(
                cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                    if !cover {
                        this.on_key_down(event, window, cx);
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.last_activity = std::time::Instant::now();
                    if !window.is_window_active() {
                        window.activate_window();
                    }
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.curtain.moving() {
                        this.curtain_released = true;
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    if this.curtain.moving() {
                        this.curtain_released = true;
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, _, window, cx| {
                this.last_activity = std::time::Instant::now();
                if cx.has_active_drag()
                    && matches!(
                        cx.active_drag_cursor_style(),
                        None | Some(CursorStyle::PointingHand | CursorStyle::OpenHand)
                    )
                {
                    cx.set_active_drag_cursor_style(CursorStyle::ClosedHand, window);
                }
            }))
            .on_scroll(cx.listener(|this, _, _, _| {
                this.last_activity = std::time::Instant::now();
            }))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _window, cx| {
                this.drop_paths(paths.paths().to_vec(), cx);
            }));

        if let Some(action) = self.exit_ready.take()
            && matches!(
                action,
                crate::shell::views::state::ExitAction::CloseWindow
                    | crate::shell::views::state::ExitAction::RestartUpdate
            )
            && !self.focus_conflict(cx)
        {
            cx.defer_in(window, |_, window, _| window.remove_window());
        }
        #[cfg(target_os = "android")]
        {
            root = root.pb(px(pandora_core::shared::android::footer()));
        }
        root = root.child(windowbar(self, window, cx, compact));
        if let Some(strip) = crate::update::strip(self, cx) {
            root = root.child(strip);
        }
        let screen_el: AnyElement = match self.screen {
            Screen::Welcome => crate::auth::views::welcome(self, window, cx),
            Screen::Unlock => crate::auth::views::unlock(self, window, cx),
            Screen::Sources => crate::sync::views::sources(self, window, cx),
            Screen::Generate => crate::generator::views::main(self, window, cx),
            Screen::Main => crate::boxes::views::main(self, window, cx),
        };
        root = root.child(
            div()
                .w_full()
                .flex_1()
                .min_h(px(0.0))
                .relative()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex_1()
                        .min_h(px(0.0))
                        .relative()
                        .flex()
                        .flex_col()
                        .bg(p.paper)
                        .overflow_hidden()
                        .child(div().relative().flex_1().min_h(px(0.0)).child(screen_el))
                        .when(compact, |d| d.child(div().h(px(theme::NAV)).flex_none()))
                        .when(compact, |d| {
                            d.child(crate::boxes::views::floor_nav(self, cx))
                        }),
                ),
        );

        let overlays = crate::boxes::views::overlays(self, window, cx);
        if !overlays.is_empty() {
            let top = if compact { theme::NAV } else { theme::CHROME };
            let bottom = if compact { theme::NAV } else { 0.0 };
            let mut layer = div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(top))
                .bottom(px(bottom));
            for overlay in overlays {
                layer = layer.child(overlay);
            }
            root = root.child(layer);
        }

        let loading = self.loading_label();
        let bottom = if compact { theme::NAV + 14.0 } else { 14.0 };
        if let Some(status) = self.status.as_ref() {
            let color = match status.kind {
                crate::boxes::domain::StatusKind::Saved => p.muted,
                crate::boxes::domain::StatusKind::Info => p.ok,
                crate::boxes::domain::StatusKind::Error => p.error,
            };
            let notice = div()
                .id("app-status")
                .px(px(14.0))
                .py(px(8.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(p.hair)
                .bg(p.panel)
                .role(gpui::Role::Status)
                .aria_label(status.text.clone())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .when(loading.is_some(), |d| d.child(ui::spinner(13.0, color)))
                        .child(ui_status_text(status.text.clone(), color)),
                )
                .relative()
                .with_animation(
                    "notice-in",
                    gpui::Animation::new(std::time::Duration::from_millis(240)),
                    |notice, t| {
                        notice
                            .top(px(10.0 * (1.0 - crate::shared::ui::motion::pop(t))))
                            .opacity((0.45 + 2.0 * t).min(1.0))
                    },
                );
            root = root.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom(px(bottom))
                    .flex()
                    .justify_center()
                    .child(notice),
            );
        } else if let Some(label) = loading {
            root = root.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom(px(bottom))
                    .flex()
                    .justify_center()
                    .child(ui::loading_pill("app-loading", label)),
            );
        }
        if !window.is_maximized() {
            root = root.child(resize_bands(cx));
        }
        if cover {
            root = root.child(
                div()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(p.paper)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|_, _, window, _| window.activate_window()),
                    )
                    .child(theme::logo(96.0, ACCENT)),
            );
        }
        self.record_place();
        root
    }
}
