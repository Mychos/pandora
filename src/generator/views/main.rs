use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, IntoElement, ParentElement, Styled, TextAlign, TextStyleRefinement,
    Window, div, px, relative,
};
use gpui_kit::base::SelectableText;

use crate::generator::domain::Recipe;
use crate::shared::theme::{self};
use crate::shared::ui;
use crate::shell::views::state::App;
use pandora_core::shared::i18n::t;

use super::*;
pub(crate) fn warm(window: &Window) {
    let alphabet: String = Recipe::default()
        .classes()
        .iter()
        .flat_map(|class| class.iter().map(|&byte| byte as char))
        .collect();
    let run = gpui::TextRun {
        len: alphabet.len(),
        font: gpui::font(theme::MONO),
        color: theme::palette().text.into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let _ = window
        .text_system()
        .layout_line(alphabet.as_str(), px(19.0), &[run], None);
}

pub fn main(app: &mut App, window: &mut Window, cx: &mut Context<App>) -> AnyElement {
    let compact = window.viewport_size().width.as_f32() < theme::BREAKPOINT;
    let p = theme::palette();
    let form = app.generator.recipe;
    let out = app.generator.out.to_string();
    let empty = form.classes().is_empty();

    let password_card = ui::card(
        div()
            .flex()
            .flex_col()
            .w_full()
            .child(ui::label(t("Password")))
            .child(div().h(px(10.0)))
            .when(empty, |d| {
                d.child(ui::text(
                    t("pick at least one character set"),
                    15.0,
                    p.muted,
                ))
            })
            .when(!empty, |d| {
                d.child(
                    div().w_full().flex().justify_center().child(
                        div()
                            .id("gen-password")
                            .debug_selector(|| "gen-password".to_owned())
                            .min_w(px(0.0))
                            .text_size(px(19.0))
                            .text_color(p.text)
                            .font_family(theme::MONO)
                            .line_height(relative(1.35))
                            .text_align(TextAlign::Center)
                            .cursor_text()
                            .child(
                                SelectableText::new("gen-password-text", out.clone()).text_style(
                                    TextStyleRefinement {
                                        text_align: Some(TextAlign::Center),
                                        ..Default::default()
                                    },
                                ),
                            ),
                    ),
                )
            })
            .child(div().h(px(16.0)))
            .when(compact, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .w_full()
                        .child(
                            step_button(
                                "gen-regen",
                                t("Regenerate"),
                                theme::Icon::Dices,
                                ui::Kind::Secondary,
                                cx.listener(|this, _, _, cx| {
                                    this.forge_password();
                                    this.set_status(
                                        "Password regenerated",
                                        crate::boxes::domain::StatusKind::Info,
                                    );
                                    cx.notify();
                                }),
                            )
                            .w_full(),
                        )
                        .child(
                            ui::button(
                                "gen-copy",
                                t("Copy"),
                                Some(theme::Icon::Copy),
                                ui::Kind::Primary,
                                !empty,
                                cx.listener(|this, _, _, cx| this.copy_generated(cx)),
                            )
                            .w_full(),
                        ),
                )
            })
            .when(!compact, |d| {
                d.child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .w_full()
                        .child(
                            step_button(
                                "gen-regen",
                                t("Regenerate"),
                                theme::Icon::Dices,
                                ui::Kind::Secondary,
                                cx.listener(|this, _, _, cx| {
                                    this.forge_password();
                                    this.set_status(
                                        "Password regenerated",
                                        crate::boxes::domain::StatusKind::Info,
                                    );
                                    cx.notify();
                                }),
                            )
                            .flex_1(),
                        )
                        .child(
                            ui::button(
                                "gen-copy",
                                t("Copy"),
                                Some(theme::Icon::Copy),
                                ui::Kind::Primary,
                                !empty,
                                cx.listener(|this, _, _, cx| this.copy_generated(cx)),
                            )
                            .flex_1(),
                        ),
                )
            }),
    );

    let recipe_card = ui::card(
        div()
            .flex()
            .flex_col()
            .w_full()
            .child(ui::label(t("Recipe")))
            .child(div().h(px(10.0)))
            .child(recipe_controls(app, cx)),
    );

    let pad = if compact { 14.0 } else { 20.0 };
    let content = div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .pt(px(if compact { 32.0 } else { 52.0 }))
        .pb(px(24.0))
        .child(
            div()
                .w_full()
                .max_w(px(theme::COLUMN))
                .flex()
                .flex_col()
                .gap(px(20.0))
                .child(password_card)
                .child(recipe_card),
        );

    let scroll_handle = ui::scroll_handle("generate-scroll", window, cx);
    div()
        .relative()
        .size_full()
        .bg(p.paper)
        .child(
            div()
                .id("generate-scroll")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&scroll_handle)
                .child(
                    div()
                        .w_full()
                        .flex()
                        .justify_center()
                        .pl(px(pad))
                        .pr(px(pad))
                        .child(content),
                ),
        )
        .child(ui::scrollbar(
            "generate",
            &scroll_handle,
            ui::page_rail(pad),
            compact,
            window,
            cx,
        ))
        .into_any_element()
}
