use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};

use crate::shared::theme::{ACCENT, Icon};
use crate::shared::ui;
use crate::shell::views::state::App;

pub(super) fn tree_head(_app: &mut App, cx: &mut Context<App>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .w_full()
        .child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .w_full()
                .h(px(30.0))
                .pt(px(2.0))
                .child(ui::icon_button(
                    "tree-new-folder",
                    Icon::FolderPlus,
                    ACCENT,
                    15.0,
                    28.0,
                    true,
                    "New folder",
                    cx.listener(|this, _, window, cx| this.new_drive_folder(window, cx)),
                )),
        )
        .child(div().h(px(20.0)))
        .into_any_element()
}
