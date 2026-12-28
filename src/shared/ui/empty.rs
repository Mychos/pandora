use super::*;
use gpui::{Div, ParentElement, Styled, div, px};

use crate::shared::theme::{self};
pub fn empty(title: &str, sub: &str) -> Div {
    let p = theme::palette();
    div()
        .w_full()
        .py(px(34.0))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(4.0))
        .child(text(title, theme::BODY, p.muted))
        .child(text(sub, theme::SMALL, p.faint))
}
