use super::*;
use gpui::Rgba;
pub fn tag_color(kind: pandora_core::vault::model::Kind) -> Rgba {
    use pandora_core::vault::model::Kind;
    let p = palette();
    match kind {
        Kind::Login | Kind::Passkey => ACCENT,
        Kind::Note => p.note,
        Kind::File => p.file,
        Kind::Otp => p.otp,
    }
}

pub fn kind_icon(kind: pandora_core::vault::model::Kind) -> Icon {
    use pandora_core::vault::model::Kind;
    match kind {
        Kind::Login | Kind::Passkey => Icon::Key,
        Kind::Note => Icon::Note,
        Kind::File => Icon::File,
        Kind::Otp => Icon::RefreshCw,
    }
}

pub fn alpha(color: Rgba, alpha: f32) -> Rgba {
    Rgba {
        a: color.a * alpha.clamp(0.0, 1.0),
        ..color
    }
}

pub fn mix(from: Rgba, to: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    Rgba {
        r: from.r + (to.r - from.r) * t,
        g: from.g + (to.g - from.g) * t,
        b: from.b + (to.b - from.b) * t,
        a: from.a + (to.a - from.a) * t,
    }
}
