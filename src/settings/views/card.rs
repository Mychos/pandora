use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, IntoElement, ParentElement, Styled, div, px};

use crate::shared::theme::{self};
use crate::shared::ui;
pub(crate) fn card(title: &str, body: AnyElement) -> AnyElement {
    let _p = theme::palette();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .when(!title.is_empty(), |d| d.child(ui::label(title)))
        .child(ui::card(body))
        .into_any_element()
}
