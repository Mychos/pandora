pub(crate) fn feather(color: gpui::Rgba, bg: gpui::Rgba, alpha: u16) -> gpui::Rgba {
    let channel = |c: gpui::Rgba, b: f32, f: fn(&gpui::Rgba) -> f32| {
        let v = (f(&c) * 255.0).round() as u16;
        let bv = (b * 255.0).round() as u16;
        let p = v * alpha + 128;
        let premult = ((p + (p >> 8)) >> 8) as f32;
        (premult + bv as f32 * (255 - alpha) as f32 / 255.0 + 0.5).floor() / 255.0
    };
    gpui::Rgba {
        r: channel(color, bg.r, |c| c.r),
        g: channel(color, bg.g, |c| c.g),
        b: channel(color, bg.b, |c| c.b),
        a: 1.0,
    }
}
