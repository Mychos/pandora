use gpui::Window;

use crate::shared::theme::{self};
use crate::shared::ui;

pub(crate) fn step_button(
    id: &'static str,
    label: &str,
    icon: theme::Icon,
    kind: ui::Kind,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    ui::button(id, label, Some(icon), kind, true, on_click)
}
