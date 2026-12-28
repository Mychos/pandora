use super::*;
use gpui::Rgba;

pub fn window_icon(which: Icon, size: f32, color: Rgba, dimmed: bool) -> gpui::Svg {
    let dim_back = dimmed && which == Icon::Back && (size - 15.0).abs() < 0.01;
    icon(
        which,
        size,
        if dim_back { alpha(color, 0.5) } else { color },
    )
}
