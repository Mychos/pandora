use gpui::{Div, ParentElement, Rgba, Styled, div, px};

use crate::shared::theme::{self};
fn premult(color: &Rgba, scheme: theme::Scheme, strength: f32) -> ([u8; 3], u8, bool) {
    let pal = theme::palette_of(scheme);
    let on_panel = (color.r - pal.panel.r).abs() < 1e-4
        && (color.g - pal.panel.g).abs() < 1e-4
        && (color.b - pal.panel.b).abs() < 1e-4;
    let scale = |c: f32| (c * strength + 0.5).floor().clamp(0.0, 255.0) as u8;
    (
        [
            scale(color.r * 255.0),
            scale(color.g * 255.0),
            scale(color.b * 255.0),
        ],
        scale(255.0),
        on_panel,
    )
}

fn compute_fade_row(
    scheme: theme::Scheme,
    pb: [u8; 3],
    ab: u8,
    on_panel: bool,
    s: f32,
) -> Option<(Rgba, Option<Rgba>)> {
    let pb = [pb[0] as f32, pb[1] as f32, pb[2] as f32];
    let ab = ab as f32;
    let base = (s * ab + 0.4).floor().clamp(0.0, ab);
    if base <= 0.0 {
        return None;
    }
    let pal = theme::palette_of(scheme);
    let refs = [
        [
            pal.paper.r * 255.0,
            pal.paper.g * 255.0,
            pal.paper.b * 255.0,
        ],
        [
            pal.panel.r * 255.0,
            pal.panel.g * 255.0,
            pal.panel.b * 255.0,
        ],
        [pal.elev.r * 255.0, pal.elev.g * 255.0, pal.elev.b * 255.0],
        [pal.text.r * 255.0, pal.text.g * 255.0, pal.text.b * 255.0],
    ];
    let weights = if on_panel {
        [1.0_f32, 10.0, 3.0, 12.0]
    } else {
        [13.0_f32, 1.0, 10.0, 12.0]
    };
    let a0 = base / 255.0;
    let quant = [
        (s * pb[0] + 0.43).floor().max(0.0),
        (s * pb[1] + 0.43).floor().max(0.0),
        (s * pb[2] + 0.43).floor().max(0.0),
    ];
    let mut targets = [[0.0_f32; 3]; 4];
    for (ri, bgc) in refs.iter().enumerate() {
        for c in 0..3 {
            targets[ri][c] = (quant[c] + bgc[c] * (1.0 - a0) + 0.5).floor();
        }
    }
    let mut best: Option<(f32, f32, f32, [f32; 3], u32)> = None;
    for da in -6..=6 {
        let alpha = base as i32 + da;
        if alpha <= 0 || alpha > 254 {
            continue;
        }
        let a = alpha as f32;
        let inv = 1.0 / a;
        let mut qs = [0.0_f32; 3];
        let mut cost = 0.0_f32;
        let mut margin = f32::INFINITY;
        for c in 0..3 {
            let mut qbest: Option<(f32, f32, f32, usize)> = None;
            for q in 0..=255usize {
                let qf = q as f32;
                let mut miss = 0.0_f32;
                let mut mn = f32::INFINITY;
                for (ri, bgc) in refs.iter().enumerate() {
                    let v = (qf * a + bgc[c] * (255.0 - a)) / 255.0;
                    if (v + 0.5).floor() != targets[ri][c] {
                        miss += weights[ri];
                    }
                    mn = mn.min(0.5 - (v - v.round()).abs());
                }
                let dev = (qf - quant[c] * 255.0 * inv).abs();
                let better = match qbest {
                    None => true,
                    Some((m, mm, d, _)) => {
                        miss < m || (miss == m && mn > mm) || (miss == m && mn == mm && dev < d)
                    }
                };
                if better {
                    qbest = Some((miss, mn, dev, q));
                }
            }
            let (miss, mn, _, q) = qbest.unwrap();
            cost += miss;
            margin = margin.min(mn);
            qs[c] = q as f32 / 255.0;
        }
        let dbase = (alpha - base as i32).abs() as f32;
        let better = match best {
            None => true,
            Some((bc, bm, bd, _, _)) => {
                cost < bc
                    || (cost == bc && -margin < bm)
                    || (cost == bc && -margin == bm && dbase < bd)
            }
        };
        if better {
            best = Some((cost, -margin, dbase, qs, alpha as u32));
        }
    }
    let (cost, _, _, qs, alpha) = best?;
    let first = Rgba {
        r: qs[0],
        g: qs[1],
        b: qs[2],
        a: alpha as f32 / 255.0,
    };
    if cost == 0.0 {
        return Some((first, None));
    }
    let blend = |base: f32, q: f32, a: i32| -> f32 {
        ((q * a as f32 + base * (255 - a) as f32) / 255.0 + 0.5).floor()
    };
    let a1 = base as i32;
    let a2 = 1;
    let mut q1s = [0.0_f32; 3];
    let mut q2s = [0.0_f32; 3];
    let mut solved = true;
    for c in 0..3 {
        let mut found = None;
        for q1 in 0..=255_i32 {
            let mids = [
                blend(refs[0][c], q1 as f32, a1),
                blend(refs[1][c], q1 as f32, a1),
                blend(refs[2][c], q1 as f32, a1),
            ];
            let mut lo = 0.0_f32;
            let mut hi = 255.0_f32;
            for ri in 0..3 {
                let offset = mids[ri] * (255 - a2) as f32;
                let l = ((targets[ri][c] - 0.5) * 255.0 - offset) / a2 as f32;
                let h = ((targets[ri][c] + 0.5) * 255.0 - offset) / a2 as f32;
                lo = lo.max(l.ceil());
                hi = hi.min(h.floor());
            }
            if lo > hi {
                continue;
            }
            let q2 = ((lo + hi) * 0.5).clamp(0.0, 255.0).round();
            let ok = (0..3).all(|ri| blend(mids[ri], q2, a2) == targets[ri][c]);
            if ok {
                found = Some((q1 as f32 / 255.0, q2 / 255.0));
                break;
            }
        }
        let Some((q1, q2)) = found else {
            solved = false;
            break;
        };
        q1s[c] = q1;
        q2s[c] = q2;
    }
    if !solved {
        return Some((first, None));
    }
    let second = Rgba {
        r: q2s[0],
        g: q2s[1],
        b: q2s[2],
        a: a2 as f32 / 255.0,
    };
    Some((
        Rgba {
            r: q1s[0],
            g: q1s[1],
            b: q1s[2],
            a: a1 as f32 / 255.0,
        },
        Some(second),
    ))
}

type FadeColor = (Rgba, Option<Rgba>);
type FadeKey = (u8, [u8; 3], u8, bool, u32);
type FadeCache = std::cell::RefCell<std::collections::HashMap<FadeKey, Option<FadeColor>>>;

fn fade_row(
    scheme: theme::Scheme,
    pb: [u8; 3],
    ab: u8,
    on_panel: bool,
    s: f32,
) -> Option<FadeColor> {
    thread_local! {
        static CACHE: FadeCache = FadeCache::new(std::collections::HashMap::new());
    }
    let key = (scheme as u8, pb, ab, on_panel, s.to_bits());
    if let Some(found) = CACHE.with(|c| c.borrow().get(&key).copied()) {
        return found;
    }
    let row = compute_fade_row(scheme, pb, ab, on_panel, s);
    CACHE.with(|c| {
        let mut map = c.borrow_mut();
        if map.len() >= 8192 {
            map.clear();
        }
        map.insert(key, row);
    });
    row
}

pub fn scroll_fade(handle: &gpui::ScrollHandle, bg: Rgba) -> Div {
    let handle = handle.clone();
    div()
        .absolute()
        .inset_0()
        .child(gpui::container_query(move |_, _, _| {
            div().size_full().relative().child(fade(&handle, bg))
        }))
}

fn fade(handle: &gpui::ScrollHandle, bg: Rgba) -> Div {
    let max = handle.max_offset().y.as_f32();
    let offset = (-handle.offset().y.as_f32()).clamp(0.0, max);
    let mut out = div().absolute().top_0().bottom_0().left_0().right_0();
    if max <= 0.0 {
        return out;
    }
    let scheme = theme::scheme();
    let fade = 20.0;
    let bottom = ((max - offset) / fade).clamp(0.0, 1.0) * 0.5;
    if bottom > 0.0 {
        let (pb, ab, on_panel) = premult(&bg, scheme, bottom);
        for i in 0..20 {
            let s = (i as f32 + 0.5) / 20.0;
            if let Some((color, fix)) = fade_row(scheme, pb, ab, on_panel, s) {
                out = out.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom(px((19 - i) as f32))
                        .h(px(1.0))
                        .bg(color),
                );
                if let Some(fix) = fix {
                    out = out.child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom(px((19 - i) as f32))
                            .h(px(1.0))
                            .bg(fix),
                    );
                }
            }
        }
    }
    if offset > 0.0 {
        let top = (offset / fade).clamp(0.0, 1.0) * 0.5;
        let (pb, ab, on_panel) = premult(&bg, scheme, top);
        for i in 0..20 {
            let s = 1.0 - (i as f32 + 0.5) / 20.0;
            if let Some((color, fix)) = fade_row(scheme, pb, ab, on_panel, s) {
                out = out.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(i as f32))
                        .h(px(1.0))
                        .bg(color),
                );
                if let Some(fix) = fix {
                    out = out.child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(px(i as f32))
                            .h(px(1.0))
                            .bg(fix),
                    );
                }
            }
        }
    }
    out
}
