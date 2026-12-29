use super::*;
use gpui::{Rgba, Styled as _, px};
pub fn brand_img(brand: Brand, size: f32, color: Rgba) -> gpui::Img {
    // Brand artwork can reach every edge. Keep its original footprint in the row.
    let render = tinted_png(brand.png(), brand.slug(), color);
    gpui::img(render)
        .size(px((size - 2.0).max(1.0)))
        .m(px(1.0))
        .flex_none()
}

pub fn logo(height: f32, color: Rgba) -> gpui::Img {
    let render = tinted_png(include_bytes!("../../../assets/logo.png"), "logo", color);
    gpui::img(render)
        .w(px(height * 137.0 / 128.0))
        .h(px(height))
}

pub fn combo_arrow() -> gpui::Img {
    let render = tinted_mask_png(
        include_bytes!("../../../assets/combo-arrow.png"),
        "combo-arrow",
        palette().faint,
    );
    gpui::img(render).w(px(10.0)).h(px(7.0))
}

pub fn logo_bar() -> gpui::Img {
    let render = baked_png(include_bytes!("../../../assets/logo-22.png"), "logo-22");
    gpui::img(render).w(px(24.0)).h(px(22.0)).flex_none()
}

pub fn logo_fit(height: f32, _color: Rgba) -> gpui::Img {
    let render = baked_png(include_bytes!("../../../assets/logo-96.png"), "logo-96");
    gpui::img(render).w(px(height * 102.0 / 96.0)).h(px(height))
}

pub(crate) fn baked_png(
    bytes: &'static [u8],
    key: &'static str,
) -> std::sync::Arc<gpui::RenderImage> {
    use std::cell::RefCell;
    use std::collections::HashMap;
    thread_local! {
        static CACHE: RefCell<HashMap<&'static str, std::sync::Arc<gpui::RenderImage>>> = RefCell::new(HashMap::new());
    }
    if let Some(found) = CACHE.with(|c| c.borrow().get(key).cloned()) {
        return found;
    }
    let image = image::load_from_memory(bytes).ok();
    let mut rgba = image
        .map(|i| i.to_rgba8())
        .unwrap_or_else(|| image::RgbaImage::new(1, 1));
    for pixel in rgba.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        // RenderImage frames are BGRA on GPUI Fast.
        pixel.0 = [b, g, r, a];
    }
    let render = std::sync::Arc::new(gpui::RenderImage::new(vec![image::Frame::new(rgba)]));
    CACHE.with(|c| c.borrow_mut().insert(key, render.clone()));
    render
}

pub fn tinted_png(
    bytes: &'static [u8],
    key: &'static str,
    color: Rgba,
) -> std::sync::Arc<gpui::RenderImage> {
    tinted_png_mode(bytes, key, color, false)
}

pub fn tinted_mask_png(
    bytes: &'static [u8],
    key: &'static str,
    color: Rgba,
) -> std::sync::Arc<gpui::RenderImage> {
    tinted_png_mode(bytes, key, color, true)
}

fn tinted_png_mode(
    bytes: &'static [u8],
    key: &'static str,
    color: Rgba,
    mask: bool,
) -> std::sync::Arc<gpui::RenderImage> {
    type Key = (&'static str, u32, bool);
    type Cache =
        std::cell::RefCell<std::collections::HashMap<Key, std::sync::Arc<gpui::RenderImage>>>;
    thread_local! {
        static CACHE: Cache = Cache::new(std::collections::HashMap::new());
    }
    let cr_u = (color.r * 255.0 + 0.5) as u8;
    let cg_u = (color.g * 255.0 + 0.5) as u8;
    let cb_u = (color.b * 255.0 + 0.5) as u8;
    let bits = (cr_u as u32) << 24
        | (cg_u as u32) << 16
        | (cb_u as u32) << 8
        | (color.a * 255.0 + 0.5) as u32;
    let k = (key, bits, mask);
    if let Some(found) = CACHE.with(|c| c.borrow().get(&k).cloned()) {
        return found;
    }
    let image = image::load_from_memory(bytes).ok();
    let mut rgba = image
        .map(|i| i.to_rgba8())
        .unwrap_or_else(|| image::RgbaImage::new(1, 1));
    for pixel in rgba.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        let tint = |src: u8, dst: u8| {
            if mask {
                ((src as u32 * dst as u32 + 127) / 255) as u8
            } else {
                dst
            }
        };
        let tr = tint(r, cr_u);
        let tg = tint(g, cg_u);
        let tb = tint(b, cb_u);
        let ta = (a as f32 * color.a) as u8;
        // RenderImage frames are BGRA on GPUI Fast.
        pixel.0 = [tb, tg, tr, ta];
    }
    let render = std::sync::Arc::new(gpui::RenderImage::new(vec![image::Frame::new(rgba)]));
    CACHE.with(|c| c.borrow_mut().insert(k, render.clone()));
    render
}
