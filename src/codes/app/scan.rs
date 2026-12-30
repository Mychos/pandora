use std::path::Path;
use std::sync::mpsc;

use gpui::Context;
use pandora_core::vault::model::{Otp, now_secs};
use pandora_core::vault::totp;
use zeroize::Zeroizing;

use crate::boxes::domain::Tab;
use crate::shell::views::state::{App, Pick};
#[cfg(not(target_os = "android"))]
use pandora_core::shared::i18n::t;
use pandora_core::shared::i18n::tf;
impl App {
    pub fn scan_code(&mut self, cx: &mut Context<Self>) {
        if self.pick_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let paths = crate::shared::picker::FileDialog::new()
                .add_filter("Image", &["png", "jpg", "jpeg", "webp"])
                .pick_file()
                .into_iter()
                .collect();
            let _ = tx.send(paths);
        });
        self.pick_rx = Some((Pick::QrImage, rx));
        cx.notify();
    }

    #[cfg(target_os = "android")]
    pub fn grab_code(&mut self, cx: &mut Context<Self>) {
        self.scan_code(cx)
    }
    #[cfg(not(target_os = "android"))]
    pub fn grab_code(&mut self, cx: &mut Context<Self>) {
        if self.qr_rx.is_some() {
            return;
        }
        self.set_status(
            t("Reading the QR code…"),
            crate::boxes::domain::StatusKind::Info,
        );
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("pandora-qr".into())
            .spawn(move || {
                let result = (|| -> Result<(Option<String>, String), String> {
                    let mut board = arboard::Clipboard::new().map_err(|e| e.to_string())?;
                    let image = board.get_image().map_err(|e| match e {
                        arboard::Error::ContentNotAvailable => {
                            t("the clipboard holds no image").to_owned()
                        }
                        other => other.to_string(),
                    })?;
                    let img = image::RgbaImage::from_raw(
                        image.width as u32,
                        image.height as u32,
                        image.bytes.into_owned(),
                    )
                    .ok_or_else(|| t("the clipboard image is malformed").to_owned())?;
                    let text =
                        crate::codes::app::read_qr_text(&image::DynamicImage::ImageRgba8(img))?;
                    totp::at(&text, now_secs())
                        .map_err(|e| format!("That QR code is not a one-time seed: {e}"))?;
                    Ok((totp::label(&text), text))
                })();
                let _ = tx.send(result);
            })
            .ok();
        self.qr_rx = Some(rx);
        cx.notify();
    }

    pub fn import_qr_image(&mut self, path: &Path, cx: &mut Context<Self>) {
        if self.qr_rx.is_some() {
            return;
        }
        self.set_status(
            t("Reading the QR code…"),
            crate::boxes::domain::StatusKind::Info,
        );
        let path = path.to_path_buf();
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("pandora-qr".into())
            .spawn(move || {
                let result = std::fs::read(&path)
                    .map_err(|e| format!("Could not read the image: {e}"))
                    .and_then(|bytes| {
                        image::load_from_memory(&bytes)
                            .map_err(|e| format!("That image cannot be read: {e}"))
                    })
                    .and_then(|img| read_qr_text(&img))
                    .and_then(|text| {
                        totp::at(&text, now_secs())
                            .map_err(|e| format!("That QR code is not a one-time seed: {e}"))?;
                        Ok((totp::label(&text), text))
                    });
                let _ = tx.send(result);
            })
            .ok();
        self.qr_rx = Some(rx);
        cx.notify();
    }

    pub(crate) fn land_code(&mut self, name: Option<String>, seed: String, cx: &mut Context<Self>) {
        if let Some(s) = self.boxes.session.as_mut() {
            let mut otp = Otp::new(now_secs());
            if let Some(name) = name {
                otp.name = name;
            }
            otp.secret = Zeroizing::new(seed);
            let id = otp.id.clone();
            s.vault.otps.push(otp);
            s.selected = Some(id);
            s.tab = Tab::Codes;
            s.mark_now();
        }
        cx.notify();
    }
}

pub fn read_qr_text(img: &image::DynamicImage) -> Result<String, String> {
    const READ_AT: u32 = 1600;
    let working = if img.width().max(img.height()) > READ_AT {
        img.resize(READ_AT, READ_AT, image::imageops::FilterType::Gaussian)
    } else {
        img.clone()
    };
    let rgba = working.to_rgba8();
    let (width, height) = rgba.dimensions();
    let mut luma = Vec::with_capacity((width as usize) * (height as usize));
    for pixel in rgba.pixels() {
        let [red, green, blue, alpha] = pixel.0;
        luma.push(if alpha == 0 {
            0xFF
        } else {
            ((306 * (red as u64) + 601 * (green as u64) + 117 * (blue as u64) + 0x200) >> 10) as u8
        });
    }
    let source = rxing::Luma8LuminanceSource::new(luma, width, height)
        .map_err(|e| tf("that image cannot be read: {error}", &[("error", &e)]))?;
    let mut bitmap = rxing::BinaryBitmap::new(rxing::common::HybridBinarizer::new(source));
    let hints = rxing::DecodeHints {
        TryHarder: Some(true),
        PossibleFormats: Some(std::collections::HashSet::from([
            rxing::BarcodeFormat::QR_CODE,
        ])),
        ..Default::default()
    };
    match rxing::Reader::decode_with_hints(
        &mut rxing::MultiFormatReader::default(),
        &mut bitmap,
        &hints,
    ) {
        Ok(found) => Ok(found.getText().trim().to_owned()),
        Err(rxing::Exceptions::NotFoundException(_)) => {
            Err("No QR code found in that image".to_owned())
        }
        Err(e) => Err(format!("That QR code cannot be read: {e}")),
    }
}
