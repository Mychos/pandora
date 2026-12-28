use super::*;
use gpui::Rgba;
#[derive(Clone, Copy)]
pub struct Palette {
    pub paper: Rgba,
    pub panel: Rgba,
    pub elev: Rgba,
    pub hair: Rgba,
    pub hover: Rgba,
    pub rail: Rgba,
    pub wash: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub faint: Rgba,
    pub accent_dim: Rgba,
    pub accent_deep: Rgba,
    pub error: Rgba,
    pub ok: Rgba,
    pub note: Rgba,
    pub file: Rgba,
    pub otp: Rgba,
    pub scrim: Rgba,
}

pub const fn rgb(hex: u32) -> Rgba {
    Rgba {
        r: ((hex >> 16) & 0xff) as f32 / 255.0,
        g: ((hex >> 8) & 0xff) as f32 / 255.0,
        b: (hex & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}

pub const fn rgba(hex: u32, alpha: f32) -> Rgba {
    let c = rgb(hex);
    Rgba { a: alpha, ..c }
}

const DARK: Palette = Palette {
    paper: rgb(0x101214),
    panel: rgb(0x141619),
    elev: rgb(0x1b1e22),
    hair: rgb(0x2a2e35),
    hover: rgb(0x24282e),
    rail: rgb(0x1f2228),
    wash: rgba(0xffffff, 0.04),
    text: rgb(0xf1f3f5),
    muted: rgb(0xa1a9b4),
    faint: rgb(0x828b99),
    accent_dim: rgb(0x123529),
    accent_deep: rgb(0x104432),
    error: rgb(0xff717a),
    ok: rgb(0x6fb3c9),
    note: rgb(0x6f8fbf),
    file: rgb(0x9d8bd0),
    otp: rgb(0xcf8b5e),
    scrim: rgba(0x000000, 0.847),
};

const LIGHT: Palette = Palette {
    paper: rgb(0xf6f7f8),
    panel: rgb(0xffffff),
    elev: rgb(0xf0f2f4),
    hair: rgb(0xdce0e5),
    hover: rgb(0xe9ecef),
    rail: rgb(0xe6e9ed),
    wash: rgba(0x000000, 0.047),
    text: rgb(0x16181c),
    muted: rgb(0x565c66),
    faint: rgb(0x747a85),
    accent_dim: rgb(0xd3f0df),
    accent_deep: rgb(0xb3e6c8),
    error: rgb(0xb32e2e),
    ok: rgb(0x1d667a),
    note: rgb(0x2f5594),
    file: rgb(0x5b4596),
    otp: rgb(0x8a4f1f),
    scrim: rgba(0x000000, 0.353),
};

pub fn palette() -> &'static Palette {
    palette_of(scheme())
}

pub fn palette_of(scheme: Scheme) -> &'static Palette {
    match scheme {
        Scheme::Dark => &DARK,
        Scheme::Light => &LIGHT,
    }
}
