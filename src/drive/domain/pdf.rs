use std::sync::Arc;

use super::*;
use pandora_core::shared::i18n::t;
pub(super) struct RenderedPdf {
    pub(super) image: Arc<gpui::Image>,
    pub(super) page: usize,
    pub(super) pages: usize,
    pub(super) width: u32,
    pub(super) height: u32,
}

pub(super) fn render_pdf(bytes: Vec<u8>, page: usize) -> Result<RenderedPdf, String> {
    let pdf = hayro::hayro_syntax::Pdf::new(Arc::new(bytes))
        .map_err(|_| t("could not preview this file").to_owned())?;
    let pages = pdf.pages();
    let count = pages.len();
    if count == 0 {
        return Err(t("could not preview this file").to_owned());
    }
    let index = page.min(count - 1);
    let page = &pages[index];
    let (width, height) = page.render_dimensions();
    let mut scale = (PDF_W as f32 / width).min(PDF_H as f32 / height);
    if !scale.is_finite() || scale <= 0.0 {
        scale = 1.0;
    }
    scale = scale.clamp(0.05, 3.0);
    let cache = hayro::RenderCache::new();
    let pixmap = hayro::render(
        page,
        &cache,
        &hayro::hayro_interpret::InterpreterSettings::default(),
        &hayro::RenderSettings::default(),
        &hayro::PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: hayro::vello_cpu::color::palette::css::WHITE,
        },
    );
    let (pw, ph) = (pixmap.width() as u32, pixmap.height() as u32);
    let rgba = image::RgbaImage::from_raw(pw, ph, pixmap.data_as_u8_slice().to_vec())
        .ok_or_else(|| t("could not preview this file").to_owned())?;
    let mut png = Vec::new();
    rgba.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|_| t("could not preview this file").to_owned())?;
    Ok(RenderedPdf {
        image: Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, png)),
        page: index,
        pages: count,
        width: pw,
        height: ph,
    })
}
