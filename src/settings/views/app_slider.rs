use gpui::InteractiveElement as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use pandora_core::shared::i18n::t;

use crate::shared::theme::{self, ACCENT};
use crate::shared::ui;
use crate::shell::views::state::App;
pub(crate) fn app_slider(
    app: &App,
    id: &'static str,
    label: String,
    _cx: &mut Context<App>,
) -> AnyElement {
    let p = theme::palette();
    let Some(state) = app.sliders.get(id) else {
        return div().into_any_element();
    };
    let name = match id {
        "clip" => t("Clipboard"),
        "attempts" => t("Unlock attempts"),
        "retry" => "Retry delay",
        _ => "",
    };
    let aria = if name.is_empty() {
        label.clone()
    } else {
        format!("{name}: {label}")
    };
    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .w_full()
        .child(
            div()
                .id(gpui::ElementId::Name(format!("{id}-slider").into()))
                .debug_selector(move || format!("{id}-slider"))
                .flex_1()
                .min_w(px(0.0))
                .child(
                    gpui_kit::component::slider::Slider::new(state)
                        .accessibility_label(aria)
                        .cursor_grab()
                        .bg(p.hair)
                        .text_color(ACCENT),
                ),
        )
        .child(
            div()
                .w(px(116.0))
                .flex()
                .justify_end()
                .child(ui::text(label, 15.0, p.text)),
        )
        .into_any_element()
}
