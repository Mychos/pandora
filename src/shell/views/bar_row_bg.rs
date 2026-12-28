use std::cell::RefCell;
use std::collections::HashMap;

use crate::shared::theme::{self};
fn mix(a: f32, b: f32, t: f32) -> f32 {
    ((a + (b - a) * t) * 255.0 + 0.5).floor() / 255.0
}

fn compute(height: f32, len: usize) -> Vec<gpui::Rgba> {
    let p = theme::palette();
    (0..len)
        .map(|row| {
            let t = (row as f32 + 0.6) / height;
            gpui::Rgba {
                r: mix(p.elev.r, p.panel.r, t),
                g: mix(p.elev.g, p.panel.g, t),
                b: mix(p.elev.b, p.panel.b, t),
                a: 1.0,
            }
        })
        .collect()
}

type Cache = RefCell<HashMap<(u8, u32), Vec<gpui::Rgba>>>;
thread_local! {
    static ROWS: Cache = Cache::new(HashMap::new());
}

pub(crate) fn bar_row_bg(height: f32, row: usize) -> gpui::Rgba {
    let key = (theme::scheme() as u8, height.to_bits());
    let found = ROWS.with(|cache| {
        let mut cache = cache.borrow_mut();
        let rows = cache.entry(key).or_insert_with(|| {
            let len = (height.ceil() as usize).max(1) + 16;
            compute(height, len)
        });
        rows.get(row).copied()
    });
    found.unwrap_or_else(|| {
        let p = theme::palette();
        let t = (row as f32 + 0.6) / height;
        gpui::Rgba {
            r: mix(p.elev.r, p.panel.r, t),
            g: mix(p.elev.g, p.panel.g, t),
            b: mix(p.elev.b, p.panel.b, t),
            a: 1.0,
        }
    })
}
