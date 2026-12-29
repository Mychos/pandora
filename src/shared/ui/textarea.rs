use gpui::prelude::FluentBuilder as _;
use gpui::{Context, Div, InteractiveElement as _, ParentElement, Styled, Window, div, px};
use gpui_kit::component::input::TextareaState;

use crate::shared::theme::{self};

pub fn replace_text(
    state: &mut TextareaState,
    text: String,
    window: &mut Window,
    cx: &mut Context<TextareaState>,
) {
    let old = state.value();
    let range = state.selected_range();
    let offset = state.scroll_offset();
    let chars = |value: &str, byte: usize| {
        value
            .char_indices()
            .take_while(|(index, _)| *index < byte)
            .count()
    };
    let byte = |chars: usize| {
        text.char_indices()
            .nth(chars)
            .map_or(text.len(), |(index, _)| index)
    };
    let start = chars(&old, range.start);
    let end = chars(&old, range.end);
    let range = byte(start)..byte(end);
    state.set_value(text, window, cx);
    state.set_selected_range(range, cx);
    state.set_scroll_offset(offset, cx);
}

pub fn obscure(text: &str) -> String {
    text.chars()
        .map(|c| if c == '\n' { '\n' } else { '•' })
        .collect()
}

fn textarea(
    state: &gpui::Entity<TextareaState>,
    disabled: bool,
    readonly: bool,
    label: &str,
) -> Div {
    let p = theme::palette();
    div()
        .flex()
        .flex_col()
        .self_stretch()
        .min_h(px(0.0))
        .rounded(px(6.0))
        .bg(p.elev)
        .overflow_hidden()
        .when(disabled, |d| d.opacity(0.5))
        .child(
            gpui_kit::component::input::Textarea::new(state)
                .bg(p.elev)
                .appearance(false)
                .bordered(false)
                .disabled(disabled)
                .readonly(readonly)
                .aria_label(label.to_owned())
                .w_full()
                .flex_1()
                .min_h(px(0.0))
                .pl(px(8.0))
                .pr(px(72.0))
                .py(px(8.0))
                .text_size(px(15.0)),
        )
}

/// Keep actions in a fixed row so selections and long lines never sit behind them.
pub(crate) fn notes(
    state: &gpui::Entity<TextareaState>,
    id: &str,
    shown: bool,
    copied: bool,
    reveal: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
    copy: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> Div {
    use crate::shared::i18n::{Lang, lang, t};
    use crate::shared::theme::{ACCENT, Icon};
    let p = theme::palette();
    let (show, hide, copy_label) = match lang() {
        Lang::Es => ("Mostrar notas", "Ocultar notas", "Copiar notas"),
        Lang::Fr => (
            "Afficher les notes",
            "Masquer les notes",
            "Copier les notes",
        ),
        Lang::En => ("Show notes", "Hide notes", "Copy notes"),
    };
    let actions = div()
        .absolute()
        .top(px(4.0))
        .right(px(4.0))
        .flex()
        .items_center()
        .gap(px(4.0))
        .occlude()
        .child(super::icon_button(
            format!("{id}-reveal"),
            if shown { Icon::EyeOff } else { Icon::Eye },
            p.muted,
            16.0,
            28.0,
            true,
            if shown { hide } else { show },
            reveal,
        ))
        .child(super::icon_button(
            format!("{id}-copy"),
            if copied { Icon::Check } else { Icon::Copy },
            if copied { ACCENT } else { p.muted },
            16.0,
            28.0,
            true,
            copy_label,
            copy,
        ));
    div()
        .relative()
        .flex()
        .flex_col()
        .w_full()
        .flex_1()
        .min_w(px(0.0))
        .rounded(px(6.0))
        .bg(p.elev)
        .overflow_hidden()
        .child(
            textarea(state, false, !shown, t("notes…"))
                .flex_1()
                .min_w(px(0.0)),
        )
        .child(actions)
}
