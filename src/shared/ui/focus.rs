use gpui::{
    App, BoxShadow, Element, FocusHandle, Global, Hsla, InteractiveElement, Stateful, Styled,
    Window, point, px,
};

use crate::shared::theme;

pub trait Ring: Sized {
    fn ring(self) -> Self;
}

impl<E> Ring for Stateful<E>
where
    E: Element + Styled,
    Stateful<E>: InteractiveElement + Styled,
{
    fn ring(self) -> Self {
        let color = Hsla::from(theme::ACCENT);
        self.focus_visible(move |style| {
            style.shadow(vec![BoxShadow {
                color,
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(0.0),
                spread_radius: px(2.0),
                inset: true,
            }])
        })
    }
}

#[derive(Default)]
struct RootFocus(Option<FocusHandle>);

impl Global for RootFocus {}

pub fn remember_root(cx: &mut App, focus: FocusHandle) {
    cx.set_global(RootFocus(Some(focus)));
}

pub fn restore_later(window: &Window, _cx: &mut App) {
    window.on_next_frame(|window, _| {
        window.on_next_frame(restore);
    });
}

fn restore(window: &mut Window, cx: &mut App) {
    if window
        .focused(cx)
        .is_some_and(|focused| focused.is_rendered(window))
    {
        return;
    }
    if let Some(root) = cx.try_global::<RootFocus>().and_then(|root| root.0.clone()) {
        root.focus(window, cx);
    }
}
