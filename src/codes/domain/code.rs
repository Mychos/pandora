use pandora_core::vault::totp;
use zeroize::Zeroizing;
pub fn code_at(secret: &str, now: u64) -> Result<(Zeroizing<String>, u64), &'static str> {
    totp::at(secret, now)
}
