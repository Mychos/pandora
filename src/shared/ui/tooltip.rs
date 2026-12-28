use super::*;
use gpui::{
    AnyView, App, AppContext as _, Context, IntoElement, ParentElement, Render, SharedString,
    Styled, Window, div, px,
};

use crate::shared::theme::{self};
pub fn tip(label: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
    let label = label.into();
    move |_, cx| {
        cx.new(|_| Tip {
            label: label.clone(),
        })
        .into()
    }
}

struct Tip {
    label: SharedString,
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette();
        div().w(px(0.0)).pt(px(20.0)).flex().justify_center().child(
            div()
                .flex_none()
                .whitespace_nowrap()
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(p.hair)
                .bg(p.elev)
                .child(text(self.label.clone(), 12.0, p.text)),
        )
    }
}
