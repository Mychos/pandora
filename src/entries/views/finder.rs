use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};

use crate::entries::domain::{Axis, View};
use crate::shared::theme::Icon;
use crate::shared::ui;
use crate::shell::views::state::App;

use super::*;

pub(super) fn finder(app: &mut App, cx: &mut Context<App>, compact: bool) -> AnyElement {
    let Some(s) = app.boxes.session.as_ref() else {
        return div().into_any_element();
    };
    let folders = s.view == View::Folders;
    let axis = s.axis;
    let search = app.fields["list_search"].clone();
    let mut picker = div().flex().items_center().gap(px(4.0));
    for option in Axis::ALL {
        let icon = match option {
            Axis::Target => Icon::Globe,
            Axis::User => Icon::User,
        };
        picker = picker.child(view_button(
            match option {
                Axis::Target => "entries-axis-target",
                Axis::User => "entries-axis-user",
            },
            icon,
            option.label(),
            option == axis,
            compact,
            cx.listener(move |this, _, _, cx| {
                if let Some(s) = this.boxes.session.as_mut() {
                    s.axis = option;
                    s.at.clear();
                    s.selected = None;
                }
                this.prefs.axis = option;
                crate::settings::domain::save_async(&this.prefs);
                cx.notify();
            }),
        ));
    }
    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .pt(px(if compact { 12.0 } else { 18.0 }))
        .pb(px(if compact { 14.0 } else { 20.0 }))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .w_full()
                .child(div().flex_1().min_w(px(0.0)).child(ui::search_box(
                    "entries-search",
                    &search,
                    32.0,
                )))
                .when(folders, |d| d.child(picker)),
        )
        .into_any_element()
}
