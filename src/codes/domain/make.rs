use pandora_core::vault::model::{Otp, now_secs};
use zeroize::Zeroizing;
pub fn make(name: &str, secret: &str) -> Otp {
    let mut otp = Otp::new(now_secs());
    otp.name = name.trim().to_owned();
    otp.secret = Zeroizing::new(secret.trim().to_owned());
    otp
}
