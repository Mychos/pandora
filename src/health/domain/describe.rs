use pandora_core::shared::i18n::{t, tf};
use pandora_core::vault::health::Concern;
pub fn describe(concern: &Concern) -> String {
    match concern {
        Concern::Weak => t("weak password").to_owned(),
        Concern::Reused(count) => tf("the same password in {count} records", &[("count", count)]),
        Concern::Stale(days) => tf("not changed in {days} days", &[("days", days)]),
        Concern::OddCode { digits, period } => tf(
            "code of {digits} digits every {period} s",
            &[("digits", digits), ("period", period)],
        ),
        Concern::BrokenCode => t("this seed gives no code").to_owned(),
        Concern::Breached(count) => tf(
            "found in public breaches {count} times",
            &[("count", count)],
        ),
    }
}
