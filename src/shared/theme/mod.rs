mod brands;
mod color;
mod icons;
mod images;
mod install;
mod metrics;
mod palette;
mod scheme;
#[cfg(test)]
mod tests;
mod window_icon;

pub use brands::{Brand, brand_of};
pub use color::{alpha, kind_icon, mix, tag_color};
pub use icons::{Icon, button_icon, icon, icon_svg};
pub use images::{brand_img, combo_arrow, logo, logo_bar, logo_fit, tinted_mask_png};
pub use install::{fonts, install};
pub use metrics::{
    ACCENT, BODY, BREAKPOINT, CHROME, COLUMN, FAMILY, MONO, NAV, PAGE, PAGE_WIDE, SMALL, page,
};
pub use palette::{palette, palette_of, rgb, rgba};
pub use scheme::{Scheme, scheme, set};
pub use window_icon::window_icon;
