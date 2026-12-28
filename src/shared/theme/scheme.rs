use std::sync::atomic::{AtomicU8, Ordering};
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
#[serde(rename_all = "lowercase")]
pub enum Scheme {
    #[default]
    Dark = 0,
    Light = 1,
}

impl Scheme {
    pub const ALL: [Self; 2] = [Self::Dark, Self::Light];

    pub fn name(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

static SCHEME: AtomicU8 = AtomicU8::new(Scheme::Dark as u8);

pub fn set(scheme: Scheme) {
    SCHEME.store(scheme as u8, Ordering::Relaxed);
    gpui_renderer_wgpu::set_font_dark_mode(matches!(scheme, Scheme::Dark));
}

pub fn scheme() -> Scheme {
    match SCHEME.load(Ordering::Relaxed) {
        1 => Scheme::Light,
        _ => Scheme::Dark,
    }
}
