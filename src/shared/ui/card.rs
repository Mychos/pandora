use gpui::{Div, IntoElement, ParentElement, Styled, div, px};

use crate::shared::theme::{self};
pub(crate) fn card_padding(compact: bool) -> f32 {
    if compact { 12.0 } else { 18.0 }
}

pub fn card(inner: impl IntoElement) -> Div {
    let p = theme::palette();
    div()
        .w_full()
        .rounded(px(10.0))
        .border_1()
        .border_color(p.hair)
        .bg(p.panel)
        .p(px(card_padding(super::compact())))
        .child(inner)
}
