use super::*;
use gpui::Rgba;
pub const ACCENT: Rgba = rgb(0x00a650);

pub const FAMILY: &str = "Ubuntu Light";
pub const MONO: &str = "Hack";

pub const BODY: f32 = 15.0;
pub const SMALL: f32 = 12.5;
pub const COLUMN: f32 = 460.0;
pub const BREAKPOINT: f32 = 620.0;
pub const CHROME: f32 = 30.0;
pub const NAV: f32 = 56.0;
pub const PAGE: f32 = 14.0;
pub const PAGE_WIDE: f32 = 20.0;

pub fn page(compact: bool) -> f32 {
    if compact { PAGE } else { PAGE_WIDE }
}
