use gpui::{AnyElement, IntoElement, ParentElement, Styled, div, px};

use crate::shared::theme::{self};
use crate::shared::ui;

pub(super) fn token_chip(token: &'static str) -> AnyElement {
    let p = theme::palette();
    div()
        .px(px(6.0))
        .py(px(2.0))
        .rounded(px(6.0))
        .bg(p.wash)
        .child(ui::mono(token, 12.5, p.muted))
        .into_any_element()
}
