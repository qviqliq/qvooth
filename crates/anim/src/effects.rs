//! The pictures of every effect, computed on the processor. Nothing here knows about Windows.

/// Premultiplied BGRA, one `u32` a pixel.
#[derive(Clone)]
pub struct Image {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

impl Image {
    pub fn new(w: i32, h: i32) -> Image {
        Image { w, h, px: vec![0; (w.max(0) * h.max(0)) as usize] }
    }
    pub fn clear(&mut self) {
        self.px.fill(0);
    }
    /// Cuts the corners as Windows 11 rounds them.
    pub fn round(&mut self, r: i32) {
        for y in 0..r.min(self.h) {
            for x in 0..r.min(self.w) {
                let (dx, dy) = ((r - x) as f32 - 0.5, (r - y) as f32 - 0.5);
                if dx * dx + dy * dy > (r * r) as f32 {
                    for (px, py) in [(x, y), (self.w - 1 - x, y), (x, self.h - 1 - y), (self.w - 1 - x, self.h - 1 - y)] {
                        self.px[(py * self.w + px) as usize] = 0;
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Draws the part `from` of `src` stretched over `to`, nearest pixel, at strength `a`.
fn blit(out: &mut Image, src: &Image, from: Area, to: Area, a: f32) {
    let a = (a.clamp(0.0, 1.0) * 256.0) as u32;
    if a == 0 || to.w <= 0.0 || to.h <= 0.0 {
        return;
    }
    let (x0, x1) = (to.x.round().max(0.0) as i32, ((to.x + to.w).round() as i32).min(out.w));
    let (y0, y1) = (to.y.round().max(0.0) as i32, ((to.y + to.h).round() as i32).min(out.h));
    let (sx, sy) = (from.w / to.w, from.h / to.h);
    for y in y0..y1 {
        let v = ((from.y + (y as f32 + 0.5 - to.y) * sy) as i32).clamp(0, src.h - 1);
        let line = &src.px[(v * src.w) as usize..((v + 1) * src.w) as usize];
        for x in x0..x1 {
            let u = ((from.x + (x as f32 + 0.5 - to.x) * sx) as i32).clamp(0, src.w - 1);
            let p = line[u as usize];
            if p >> 24 == 0 {
                continue;
            }
            let p = if a >= 256 { p } else { (((p & 0x00ff_00ff) * a) >> 8) & 0x00ff_00ff | (((p >> 8) & 0x00ff_00ff) * a) & 0xff00_ff00 };
            out.px[(y * out.w + x) as usize] = p;
        }
    }
}

/// Takes what is drawn inside `area` towards white.
fn brighten(out: &mut Image, area: Area, by: f32) {
    let k = (by.clamp(0.0, 1.0) * 256.0) as u32;
    let (x0, x1) = (area.x.round().max(0.0) as i32, ((area.x + area.w).round() as i32).min(out.w));
    let (y0, y1) = (area.y.round().max(0.0) as i32, ((area.y + area.h).round() as i32).min(out.h));
    for y in y0..y1 {
        for x in x0..x1 {
            let p = &mut out.px[(y * out.w + x) as usize];
            let a = *p >> 24;
            let up = |shift: u32| {
                let c = (*p >> shift) & 255;
                (c + ((a.saturating_sub(c) * k) >> 8)) << shift
            };
            *p = a << 24 | up(16) | up(8) | up(0);
        }
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// The same number for the same piece every time, 0..1.
fn chance(n: u32) -> f32 {
    let n = n.wrapping_mul(0x9E37_79B1);
    let n = (n ^ (n >> 15)).wrapping_mul(0x85EB_CA77);
    ((n ^ (n >> 13)) % 10_000) as f32 / 10_000.0
}

pub use qvoosth_core::config::{Fold, Gone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Fold(Fold),
    Gone(Gone),
    /// Grows in while it appears: for switching windows.
    Pop,
}

/// One frame into `out`, which is cleared first. `t` goes from 0, the window as it was, to 1, nothing.
/// `at` is where the window stood and `to` the point on the bar, both in `out`'s own pixels.
pub fn frame(out: &mut Image, src: &Image, effect: Effect, t: f32, at: Area, to: (f32, f32)) {
    out.clear();
    let t = t.clamp(0.0, 1.0);
    let all = Area { x: 0.0, y: 0.0, w: src.w as f32, h: src.h as f32 };
    let scaled = |k: f32| Area { x: at.x + at.w * (1.0 - k) / 2.0, y: at.y + at.h * (1.0 - k) / 2.0, w: at.w * k, h: at.h * k };
    match effect {
        Effect::Pop => blit(out, src, all, scaled(1.0 - 0.07 * t), 1.0 - t),
        Effect::Fold(Fold::Swell) => blit(out, src, all, scaled(1.0 + 0.12 * smooth(t)), 1.0 - smooth(t)),
        Effect::Fold(Fold::Shrink) => {
            let e = smooth(t);
            let w = mix(at.w, 48.0, e);
            let h = mix(at.h, 30.0, e);
            let cx = mix(at.x + at.w / 2.0, to.0, e);
            let cy = mix(at.y + at.h / 2.0, to.1, e);
            blit(out, src, all, Area { x: cx - w / 2.0, y: cy - h / 2.0, w, h }, 1.0 - t * t);
        }
        Effect::Fold(Fold::Genie) => {
            // The lower edge is drawn to the bar first and pinches; the upper one follows.
            let bend = smooth(t * 2.0);
            let slide = smooth((t - 0.3) / 0.7);
            let top = mix(at.y, to.1, slide);
            let bottom = mix(at.y + at.h, to.1, bend);
            let reach = (to.1 - at.y).max(1.0);
            let mut y = top.floor();
            while y < bottom {
                let v = ((y - top) / (bottom - top).max(1.0)).clamp(0.0, 1.0);
                let k = smooth((y - at.y) / reach) * bend;
                let left = mix(at.x, to.0 - 14.0, k);
                let right = mix(at.x + at.w, to.0 + 14.0, k);
                let row = Area { x: 0.0, y: v * (src.h - 1) as f32, w: src.w as f32, h: 1.0 };
                blit(out, src, row, Area { x: left, y, w: right - left, h: 1.0 }, 1.0);
                y += 1.0;
            }
        }
        Effect::Fold(Fold::Stripes) => {
            let n = 24;
            for i in 0..n {
                let p = smooth(t * 1.6 - 0.6 * i as f32 / n as f32);
                let w = at.w / n as f32;
                let from = Area { x: all.w / n as f32 * i as f32, y: 0.0, w: all.w / n as f32, h: all.h };
                let h = at.h * (1.0 - p);
                blit(out, src, from, Area { x: at.x + w * i as f32, y: at.y + (at.h - h) * if i % 2 == 0 { 0.0 } else { 1.0 }, w: w + 1.0, h }, 1.0);
            }
        }
        Effect::Gone(Gone::Shatter) => pieces(out, src, at, 28.0, |n, fx, _| {
            let dx = (fx - 0.5) * 380.0 + (chance(n) - 0.5) * 220.0;
            let dy = (chance(n + 7) - 0.75) * 300.0;
            (dx * t, dy * t + 520.0 * t * t, 1.0 - t * t, 1.0 - 0.5 * t)
        }),
        Effect::Gone(Gone::Thanos) => pieces(out, src, at, 5.0, |n, fx, _| {
            let p = ((t - fx * 0.55 - chance(n) * 0.15) / 0.3).clamp(0.0, 1.0);
            (p * (40.0 + 90.0 * chance(n + 1)), -p * p * (30.0 + 110.0 * chance(n + 2)), 1.0 - p, 1.0)
        }),
        Effect::Gone(Gone::Tv) => {
            let squash = smooth(t / 0.6);
            let close = smooth((t - 0.6) / 0.4);
            let h = mix(at.h, 3.0, squash);
            let w = mix(at.w, 6.0, close);
            let to = Area { x: at.x + (at.w - w) / 2.0, y: at.y + (at.h - h) / 2.0, w, h };
            blit(out, src, all, to, 1.0 - close * close);
            // The line grows bright as it flattens.
            brighten(out, to, squash * squash);
        }
        Effect::Gone(Gone::Melt) => {
            let step = 6.0;
            let n = (at.w / step).ceil() as u32;
            for i in 0..n {
                let late = chance(i) * 0.6;
                let p = (t * 1.6 - late).max(0.0);
                let x = i as f32 * step;
                let from = Area { x: x / at.w * all.w, y: 0.0, w: step / at.w * all.w, h: all.h };
                blit(out, src, from, Area { x: at.x + x, y: at.y + p * p * at.h, w: step.min(at.w - x), h: at.h * (1.0 + p * 0.3) }, 1.0 - smooth(t));
            }
        }
    }
}

/// Cuts the window into squares; `f` says for each how far it has moved, how strong and how big it is.
fn pieces(out: &mut Image, src: &Image, at: Area, size: f32, f: impl Fn(u32, f32, f32) -> (f32, f32, f32, f32)) {
    let (nx, ny) = ((at.w / size).ceil() as u32, (at.h / size).ceil() as u32);
    for j in 0..ny {
        for i in 0..nx {
            let (x, y) = (i as f32 * size, j as f32 * size);
            let (dx, dy, a, k) = f(j * nx + i, x / at.w, y / at.h);
            let (w, h) = (size.min(at.w - x), size.min(at.h - y));
            let from = Area { x: x / at.w * src.w as f32, y: y / at.h * src.h as f32, w: w / at.w * src.w as f32, h: h / at.h * src.h as f32 };
            blit(out, src, from, Area { x: at.x + x + dx, y: at.y + y + dy, w: w * k, h: h * k }, a);
        }
    }
}

/// A made-up window to show the effects on.
#[cfg(test)]
pub fn sample(w: i32, h: i32) -> Image {
    let mut i = Image::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let bar = y < h / 8;
            let line = !bar && x > w / 12 && x < w * 3 / 4 && (y * 10 / h) % 2 == 1 && (y * 40 / h) % 4 < 2;
            i.px[(y * w + x) as usize] = if bar { 0xff_2b_57_9a } else if line { 0xff_55_5a_66 } else { 0xff_f2_f3_f5 };
        }
    }
    i.round(8);
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(i: &Image) -> usize {
        i.px.iter().filter(|p| *p >> 24 > 8).count()
    }

    #[test]
    fn every_effect_begins_whole_and_ends_with_nothing() {
        let src = sample(160, 120);
        let at = Area { x: 100.0, y: 60.0, w: 160.0, h: 120.0 };
        let mut out = Image::new(360, 320);
        let every = Fold::ALL.iter().map(|f| Effect::Fold(*f)).chain(Gone::ALL.iter().map(|g| Effect::Gone(*g))).chain([Effect::Pop]);
        for e in every {
            frame(&mut out, &src, e, 0.0, at, (180.0, 300.0));
            assert!(lit(&out) > 160 * 120 * 9 / 10, "{e:?} starts with {}", lit(&out));
            frame(&mut out, &src, e, 1.0, at, (180.0, 300.0));
            // A genie ends as a sliver on the bar, a pop as nothing.
            assert!(lit(&out) < 200, "{e:?} ends with {}", lit(&out));
        }
    }

    #[test]
    fn the_television_keeps_the_picture_while_it_flattens() {
        let src = sample(160, 120);
        let mut out = Image::new(200, 160);
        frame(&mut out, &src, Effect::Gone(Gone::Tv), 0.25, Area { x: 20.0, y: 20.0, w: 160.0, h: 120.0 }, (100.0, 150.0));
        // Bright, but the title bar is still darker than the page.
        let mut seen: Vec<u32> = out.px.iter().copied().filter(|p| p >> 24 == 255).collect();
        seen.sort();
        seen.dedup();
        assert!(seen.len() > 1, "one flat colour: {seen:x?}");
    }

    #[test]
    fn half_strength_halves_every_channel() {
        let white = Image { w: 1, h: 1, px: vec![0xffff_ffff] };
        let mut out = Image::new(1, 1);
        let one = Area { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };
        blit(&mut out, &white, one, one, 0.5);
        assert_eq!(out.px[0], 0x7f7f_7f7f);
    }
}
