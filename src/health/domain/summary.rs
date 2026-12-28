use pandora_core::shared::i18n::{t, tf};
use pandora_core::vault::health::Report;
pub fn summary(report: &Report) -> String {
    match report.findings.len() {
        1 => t("1 thing to look at").to_owned(),
        count => tf("things to look at: {count}", &[("count", &count)]),
    }
}
