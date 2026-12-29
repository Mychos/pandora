use std::sync::Arc;

use super::*;
use pandora_core::shared::i18n::t;
use pandora_core::vault::model::{File, Vault};
pub fn load_preview(vault: &Vault, file: &File) -> CachedPreview {
    let key = preview_key(file);
    let prefix = vault.read_prefix(file, TEXT_LIMIT).unwrap_or_default();
    let is_pdf = extension(&file.name) == "pdf" || prefix.starts_with(b"%PDF-");
    let is_image = image::guess_format(&prefix).is_ok();
    let too_large =
        file.bytes() as u64 > PREVIEW_LIMIT && (is_image || is_pdf || is_audio(&file.name));
    let data = if too_large {
        Preview::Unsupported(t("too large to preview — save it to open").into())
    } else if let Ok(format) = image::guess_format(&prefix)
        && let Some(format) = image_format(format)
    {
        match vault.read_file(file) {
            Ok(bytes) => {
                let dimensions = image::load_from_memory(&bytes)
                    .ok()
                    .map(|img| (img.width(), img.height()))
                    .unwrap_or((0, 0));
                Preview::Image {
                    image: Arc::new(gpui::Image::from_bytes(format, bytes.to_vec())),
                    width: dimensions.0,
                    height: dimensions.1,
                }
            }
            Err(_) => Preview::Unsupported(t("no preview for this file").into()),
        }
    } else if prefix.starts_with(b"%PDF-") || extension(&file.name) == "pdf" {
        match vault.read_file(file) {
            Ok(bytes) => match render_pdf(bytes.to_vec(), 0) {
                Ok(pdf) => Preview::Pdf {
                    image: pdf.image,
                    page: pdf.page,
                    pages: pdf.pages,
                    width: pdf.width,
                    height: pdf.height,
                },
                Err(message) => Preview::Unsupported(message.into()),
            },
            Err(_) => Preview::Unsupported(t("no preview for this file").into()),
        }
    } else if is_audio(&file.name) {
        match vault.read_file(file) {
            Ok(bytes) => Preview::Audio {
                bytes: Arc::new(bytes.to_vec()),
            },
            Err(_) => Preview::Unsupported(t("no preview for this file").into()),
        }
    } else if is_video(&file.name) {
        Preview::Unsupported(t("no video preview — save it to play").into())
    } else if is_archive(&file.name) {
        Preview::Unsupported(t("no preview for this file").into())
    } else if let Some((text, cut)) = as_text(&prefix) {
        Preview::Text {
            body: text.into(),
            truncated: cut || (file.bytes() > prefix.len() && file.bytes() > TEXT_LIMIT),
        }
    } else {
        Preview::Unsupported(t("no preview for this file").into())
    };
    CachedPreview { key, data }
}

pub fn load_pdf_page(vault: &Vault, file: &File, page: usize) -> CachedPreview {
    let key = preview_key(file);
    let data = if file.bytes() as u64 > PREVIEW_LIMIT {
        Preview::Unsupported(t("too large to preview — save it to open").into())
    } else {
        match vault.read_file(file) {
            Ok(bytes) => match render_pdf(bytes.to_vec(), page) {
                Ok(pdf) => Preview::Pdf {
                    image: pdf.image,
                    page: pdf.page,
                    pages: pdf.pages,
                    width: pdf.width,
                    height: pdf.height,
                },
                Err(message) => Preview::Unsupported(message.into()),
            },
            Err(_) => Preview::Unsupported(t("no preview for this file").into()),
        }
    };
    CachedPreview { key, data }
}
