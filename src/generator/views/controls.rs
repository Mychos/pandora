use gpui::InteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};

use crate::generator::domain::Recipe;
use crate::shared::theme::{self, ACCENT};
use crate::shared::ui;
use crate::shell::views::state::App;
use pandora_core::shared::i18n::{t, tf};

pub(crate) fn recipe_controls(app: &mut App, cx: &mut Context<App>) -> AnyElement {
    let p = theme::palette();
    let recipe = app.generator.recipe;
    let len_label = tf("{n} chars", &[("n", &recipe.len)]);
    let slider = app.sliders.get("gen_len").map(|state| {
        div()
            .id("gen-len-slider")
            .debug_selector(|| "gen-len-slider".to_owned())
            .flex_1()
            .min_w(px(0.0))
            .child(
                gpui_kit::component::slider::Slider::new(state)
                    .accessibility_label(format!("Password length: {len_label}"))
                    .cursor_grab()
                    .bg(p.hair)
                    .text_color(ACCENT),
            )
    });
    let mut controls = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .w_full()
                .when_some(slider, |d, slider| d.child(slider))
                .child(
                    div()
                        .w(px(86.0))
                        .flex()
                        .justify_end()
                        .child(ui::text(len_label, 15.0, p.text)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(14.0))
                .child(check(
                    "gen-upper",
                    recipe.upper,
                    "A-Z",
                    |r, v| r.upper = v,
                    cx,
                ))
                .child(check(
                    "gen-lower",
                    recipe.lower,
                    "a-z",
                    |r, v| r.lower = v,
                    cx,
                ))
                .child(check(
                    "gen-digits",
                    recipe.digits,
                    "0-9",
                    |r, v| r.digits = v,
                    cx,
                ))
                .child(check(
                    "gen-symbols",
                    recipe.symbols,
                    "!@#",
                    |r, v| r.symbols = v,
                    cx,
                )),
        )
        .child(ui::hint(t("no look-alikes or shell escapes")));
    if recipe.classes().is_empty() {
        controls = controls.child(ui::text(
            t("pick at least one character set"),
            15.0,
            p.muted,
        ));
    }
    controls.into_any_element()
}

fn check(
    id: &'static str,
    checked: bool,
    label: &'static str,
    set: fn(&mut Recipe, bool),
    cx: &mut Context<App>,
) -> AnyElement {
    ui::checkbox(
        id,
        checked,
        label,
        cx.listener(move |this, _, _, cx| {
            set(&mut this.generator.recipe, !checked);
            this.forge_password();
            cx.notify();
        }),
    )
    .into_any_element()
}
