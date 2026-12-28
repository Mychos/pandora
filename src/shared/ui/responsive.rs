use std::cell::Cell;

use crate::shared::theme;

thread_local! {
    static WIDTH: Cell<f32> = const { Cell::new(1000.0) };
}

pub fn set_width(width: f32) {
    WIDTH.with(|current| current.set(width));
}

pub fn width() -> f32 {
    WIDTH.with(Cell::get)
}

pub fn compact() -> bool {
    width() < theme::BREAKPOINT
}

pub fn grow(size: f32) -> f32 {
    if compact() { size.max(18.0) } else { size }
}

pub fn grow_target(side: f32) -> f32 {
    if compact() { side.max(48.0) } else { side }
}

pub fn target() -> f32 {
    if compact() { 48.0 } else { 28.0 }
}

pub fn glyph() -> f32 {
    if compact() { 18.0 } else { 15.0 }
}
