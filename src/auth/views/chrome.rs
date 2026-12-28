use gpui::{AnyElement, IntoElement, ParentElement, Styled, Window, div, px};

use crate::shared::theme::{self, ACCENT};
use crate::shared::ui;
use pandora_core::shared::i18n::t;

pub(crate) fn wordmark(window: &Window) -> AnyElement {
    let p = theme::palette();
    let height = window.viewport_size().height.as_f32();
    let size = if ui::compact() {
        ((height - 400.0) * 0.4).clamp(48.0, 96.0)
    } else {
        96.0
    };
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(12.0))
        .child(theme::logo_fit(size, ACCENT))
        .child(
            ui::text(
                t("Save your secrets inside Pandora’s box"),
                theme::SMALL,
                p.muted,
            )
            .pl(px(2.0)),
        )
        .into_any_element()
}

pub(crate) fn top(window: &Window) -> f32 {
    let height = window.viewport_size().height.as_f32();
    if ui::compact() {
        ((height - 440.0) * 0.2).clamp(14.0, 46.0)
    } else {
        52.0
    }
}

// Put the qualifier below a narrow field so it remains visible while typing.
pub(super) fn field_hint(
    state: &gpui::Entity<gpui_kit::component::input::InputState>,
    key: &'static str,
    window: &mut Window,
    cx: &mut gpui::Context<crate::shell::views::state::App>,
) -> Option<gpui::Div> {
    let full = t(key);
    let (label, hint) = if ui::viewport_width() < 480.0 {
        full.split_once(" (")
            .map(|(label, note)| (label, Some(note.trim_end_matches(')'))))
            .unwrap_or((full, None))
    } else {
        (full, None)
    };
    if state.read(cx).presentation().placeholder().as_ref() != label {
        state.update(cx, |input, cx| input.set_placeholder(label, window, cx));
    }
    hint.map(|note| ui::text(note, theme::SMALL, theme::palette().muted))
}
