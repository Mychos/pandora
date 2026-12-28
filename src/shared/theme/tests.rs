use super::*;
use gpui::Rgba;

fn channel(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(color: Rgba) -> f32 {
    0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
}

fn ratio(a: Rgba, b: Rgba) -> f32 {
    let (a, b) = (luminance(a) + 0.05, luminance(b) + 0.05);
    if a > b { a / b } else { b / a }
}

#[test]
fn both_schemes_keep_text_readable_on_surfaces() {
    for scheme in Scheme::ALL {
        let p = palette_of(scheme);
        for surface in [p.paper, p.panel, p.elev] {
            assert!(ratio(p.text, surface) >= 4.5, "{scheme:?} text contrast");
            assert!(ratio(p.muted, surface) >= 3.0, "{scheme:?} muted contrast");
        }
    }
}
