use gpui::InteractiveElement as _;
use gpui::StatefulInteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, IntoElement, ParentElement, PathBuilder, Styled, canvas, div, point, px,
};

use pandora_core::shared::i18n::t;

use crate::shared::theme::{self, ACCENT, Scheme};
use crate::shared::ui::{self, Ring as _};
use crate::shell::views::state::App;
pub(crate) fn scheme_tile(app: &App, scheme: Scheme, cx: &mut Context<App>) -> AnyElement {
    let selected = app.prefs.theme == scheme;
    let pal = theme::palette_of(scheme);
    let current = theme::palette();
    let _ = app;
    div()
        .id(gpui::ElementId::Name(
            format!("scheme-{}", scheme.name()).into(),
        ))
        .debug_selector(move || format!("scheme-{}", scheme.name()))
        .h(px(84.0))
        .relative()
        .rounded(px(10.0))
        .when(selected, |d| d.border_2())
        .when(!selected, |d| d.border_1())
        .border_color(if selected { ACCENT } else { current.hair })
        .bg(pal.paper)
        .cursor_pointer()
        .role(gpui::Role::Button)
        .aria_label(scheme.name())
        .aria_selected(selected)
        .focusable()
        .tab_stop(true)
        .ring()
        .on_click(cx.listener(move |this, _, _, cx| this.set_scheme(scheme, cx)))
        .child(
            div()
                .absolute()
                .left(px(10.0))
                .top(px(10.0))
                .right(px(10.0))
                .h(px(46.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(pal.hair)
                .bg(pal.panel)
                .p(px(10.0))
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(div().w(px(70.0)).h(px(4.0)).rounded(px(2.0)).bg(pal.text))
                .child(div().w(px(100.0)).h(px(3.0)).rounded(px(2.0)).bg(pal.muted))
                .child(div().w(px(22.0)).h(px(9.0)).rounded(px(2.0)).bg(ACCENT)),
        )
        .when(selected, |d| {
            d.child(
                div()
                    .absolute()
                    .bottom(px(6.0))
                    .right(px(6.0))
                    .w(px(14.0))
                    .h(px(14.0))
                    .rounded(px(7.0))
                    .bg(ACCENT)
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                let mut builder = PathBuilder::stroke(px(1.6));
                                let origin = bounds.origin;
                                builder.move_to(origin + point(px(3.0), px(7.2)));
                                builder.line_to(origin + point(px(5.8), px(10.0)));
                                builder.line_to(origin + point(px(11.0), px(4.0)));
                                if let Ok(path) = builder.build() {
                                    window.paint_path(path, theme::rgb(0xffffff));
                                }
                            },
                        )
                        .absolute()
                        .size_full(),
                    ),
            )
        })
        .child(
            div()
                .absolute()
                .bottom(px(7.0))
                .left(px(0.0))
                .right(px(0.0))
                .flex()
                .justify_center()
                .child(ui::text(
                    t(scheme.name()),
                    12.5,
                    if selected { pal.text } else { pal.muted },
                )),
        )
        .into_any_element()
}
