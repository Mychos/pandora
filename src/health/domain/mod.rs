mod describe;
mod summary;

pub use describe::describe;
pub use summary::summary;

use pandora_core::shared::i18n::{t, tf};

/// What the optional breach lookup is doing, in its own words.
pub fn breach(check: &pandora_core::hibp::Check) -> String {
    if check.running() {
        return t("checking passwords…").to_owned();
    }
    if let Some(error) = &check.error {
        return tf("could not check passwords: {error}", &[("error", error)]);
    }
    tf(
        "{checked} passwords checked, {found} in breaches",
        &[("checked", &check.asked), ("found", &check.found.len())],
    )
}
