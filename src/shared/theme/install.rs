use super::*;
use gpui::{Hsla, Rgba, px};

struct Fonts;
impl gpui::Global for Fonts {}

pub fn fonts(cx: &mut gpui::App) {
    if cx.has_global::<Fonts>() {
        return;
    }
    cx.text_system()
        .add_fonts(vec![
            std::borrow::Cow::Borrowed(
                include_bytes!("../../../assets/fonts/Ubuntu-Light.ttf").as_slice(),
            ),
            std::borrow::Cow::Borrowed(
                include_bytes!("../../../assets/fonts/Hack-Regular.ttf").as_slice(),
            ),
        ])
        .ok();
    cx.set_global(Fonts);
}

pub fn install(cx: &mut gpui::App) {
    struct Installed {
        scheme: Scheme,
    }
    impl gpui::Global for Installed {}
    fonts(cx);
    let current = scheme();
    match cx
        .try_global::<Installed>()
        .map(|installed| installed.scheme)
    {
        Some(scheme) if scheme == current => return,
        Some(_) => {}
        None => {}
    }
    cx.set_global(Installed { scheme: current });
    let p = palette_of(current);
    let mode = match scheme() {
        Scheme::Dark => gpui_kit::component::ThemeMode::Dark,
        Scheme::Light => gpui_kit::component::ThemeMode::Light,
    };
    gpui_kit::component::Theme::change(mode, None, cx);
    gpui_kit::component::Theme::update(cx, |theme| {
        theme.font_family = FAMILY.into();
        theme.mono_font_family = MONO.into();
        theme.font_size = px(BODY);
        theme.radius = px(6.0);
        theme.radius_lg = px(10.0);
        theme.colors.background = p.paper.into();
        theme.colors.foreground = p.text.into();
        theme.colors.border = p.hair.into();
        theme.colors.primary = ACCENT.into();
        theme.colors.primary_foreground = Hsla::from(rgb(0xffffff));
        theme.colors.accent = p.elev.into();
        theme.colors.accent_foreground = p.text.into();
        theme.colors.caret = p.text.into();
        theme.colors.input = p.elev.into();
        theme.colors.muted = p.panel.into();
        let weak = |c: f32| (c * 255.0 * 0.6 + 0.5).floor() / 153.0;
        theme.colors.muted_foreground = Rgba {
            r: weak(p.text.r),
            g: weak(p.text.g),
            b: weak(p.text.b),
            a: 0.6,
        }
        .into();
        theme.colors.popover = p.panel.into();
        theme.colors.popover_foreground = p.text.into();
        theme.colors.ring = ACCENT.into();
        theme.colors.selection = rgba(0x00a650, 0.28).into();
        theme.colors.danger = p.error.into();
        theme.colors.danger_foreground = p.text.into();
        theme.colors.overlay = p.scrim.into();
    });
}
