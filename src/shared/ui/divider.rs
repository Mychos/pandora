use gpui::{Div, Styled, div, px};

use crate::shared::theme::{self};
pub fn divider() -> Div {
    div().w_full().h(px(1.0)).bg(theme::palette().hair)
}
