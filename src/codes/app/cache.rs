use gpui::SharedString;

use crate::codes::domain::{CodeRow, CodesCache, code_at};
use crate::shell::views::state::App;

impl App {
    pub fn ensure_codes(&mut self, now: u64) {
        let Some(s) = self.boxes.session.as_ref() else {
            self.codes_cache = None;
            return;
        };
        if self.codes_cache.as_ref().is_some_and(|cache| {
            cache.path == s.path && cache.revision == s.edit_version && cache.second == now
        }) {
            return;
        }
        let fingerprint = fingerprint(&s.vault);
        if self.codes_cache.as_ref().is_some_and(|cache| {
            cache.path == s.path && cache.second == now && cache.fingerprint == fingerprint
        }) {
            if let Some(cache) = self.codes_cache.as_mut() {
                cache.revision = s.edit_version;
            }
            return;
        }
        let rows: Vec<CodeRow> = s
            .vault
            .otps
            .iter()
            .map(|otp| {
                let (code, left) = match code_at(otp.secret.as_str(), now) {
                    Ok((code, left)) => (
                        Some((
                            SharedString::from(code.as_str().to_owned()),
                            SharedString::from(format!("{left:02} s")),
                        )),
                        left,
                    ),
                    Err(_) => (None, 0),
                };
                let period = pandora_core::vault::totp::shape(otp.secret.as_str())
                    .map_or(30, |shape| shape.period)
                    .max(1);
                CodeRow {
                    id: SharedString::from(otp.id.clone()),
                    name: SharedString::from(otp.name.clone()),
                    element_id: SharedString::from(format!("otp-{}", otp.id)),
                    number_id: SharedString::from(format!("code-number-{}", otp.id)),
                    copy_button_id: SharedString::from(format!("code-copy-{}", otp.id)),
                    code,
                    left,
                    period,
                }
            })
            .collect();
        self.codes_cache = Some(CodesCache {
            path: s.path.clone(),
            revision: s.edit_version,
            fingerprint,
            second: now,
            rows,
        });
    }
}

fn fingerprint(vault: &pandora_core::vault::model::Vault) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for otp in &vault.otps {
        otp.id.hash(&mut hasher);
        otp.name.hash(&mut hasher);
        otp.secret.hash(&mut hasher);
    }
    hasher.finish()
}
