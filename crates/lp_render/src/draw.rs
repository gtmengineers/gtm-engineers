//! The two pictures Node draws: a hosted page's 1200×630 link preview (`pipeline/abm-lp/share.ts` `drawShare`, made
//! with next/og) and a 1:1 ad (`pipeline/abm-ads/ads.ts` `renderAd`, sharp + SVG text). There is no SVG or font
//! renderer among this app's crates, so this file carries a small one: TrueType outlines from the bundled Geist
//! (`pdf::font`), flattened and filled with coverage accumulation, and shapes drawn from distance fields. The layout
//! (sizes, positions, colors, wrapping) follows the Node code; the pixels differ (other font engine, Geist where
//! sharp's SVG asked for Inter/Helvetica, Satori's exact flex metrics approximated).

use crate::pdf::font::{Be, Ttf};
use image::{
    ExtendedColorType, ImageEncoder, codecs::jpeg::JpegEncoder, codecs::png::PngEncoder,
    imageops::FilterType,
};
use serde_json::Value;

/// The link preview's size.
pub const SHARE_W: u32 = 1200;
pub const SHARE_H: u32 = 630;

// ---- colors (lib/lp-render/helpers.ts) -----------------------------------------------------------------------------------------

fn chans(c: &str) -> [f64; 3] {
    let p = |i: usize| {
        c.get(i..i + 2)
            .and_then(|s| u8::from_str_radix(s, 16).ok())
            .unwrap_or(0) as f64
    };
    [p(1), p(3), p(5)]
}
fn js_round(x: f64) -> f64 {
    crate::pdf::font::js_round(x)
}
/// `c` mixed toward `to` keeping `k` of `c` (Node `tint`).
pub fn tint(c: &str, k: f64, to: &str) -> String {
    let (a, b) = (chans(c), chans(to));
    let v: String = (0..3)
        .map(|i| format!("{:02x}", js_round(a[i] * k + b[i] * (1.0 - k)) as i64))
        .collect();
    format!("#{v}")
}
fn lum(c: &str) -> f64 {
    let [r, g, b] = chans(c).map(|x| {
        let v = x / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}
/// WCAG contrast (Node `contrast`).
pub fn contrast(a: &str, b: &str) -> f64 {
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
/// The accent darkened until it reads on white (Node `readableOnWhite`).
pub fn readable_on_white(c: &str) -> String {
    let (mut k, mut x) = (1.0f64, c.to_string());
    while contrast(&x, "#ffffff") < 5.2 && k > 0.2 {
        k -= 0.05;
        x = tint(c, k, "#000000");
    }
    x
}
fn rgb_of(c: &str) -> [f32; 3] {
    chans(c).map(|x| x as f32 / 255.0)
}

// ---- canvas ------------------------------------------------------------------------------------------------------------------

struct Canvas {
    w: usize,
    h: usize,
    px: Vec<[f32; 3]>,
}
impl Canvas {
    fn new(w: u32, h: u32, c: [f32; 3]) -> Self {
        Canvas {
            w: w as usize,
            h: h as usize,
            px: vec![c; (w * h) as usize],
        }
    }
    fn blend(&mut self, x: usize, y: usize, c: [f32; 3], a: f32) {
        if x < self.w && y < self.h && a > 0.0 {
            let p = &mut self.px[y * self.w + x];
            let a = a.min(1.0);
            for i in 0..3 {
                p[i] = p[i] * (1.0 - a) + c[i] * a;
            }
        }
    }
    /// A rounded rectangle (radius `r`), anti-aliased from its distance field.
    #[allow(clippy::too_many_arguments)]
    fn round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: [f32; 3], alpha: f32) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        let (x0, y0) = ((x.floor() as i64).max(0), (y.floor() as i64).max(0));
        let (x1, y1) = (
            ((x + w).ceil() as i64).min(self.w as i64),
            ((y + h).ceil() as i64).min(self.h as i64),
        );
        let (cx, cy, hw, hh) = (x + w / 2.0, y + h / 2.0, w / 2.0, h / 2.0);
        for py in y0..y1 {
            for px in x0..x1 {
                let qx = ((px as f32 + 0.5) - cx).abs() - (hw - r);
                let qy = ((py as f32 + 0.5) - cy).abs() - (hh - r);
                let out =
                    (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
                let cov = (0.5 - out).clamp(0.0, 1.0);
                self.blend(px as usize, py as usize, c, cov * alpha);
            }
        }
    }
    fn circle(&mut self, cx: f32, cy: f32, r: f32, c: [f32; 3], alpha: f32) {
        self.round_rect(cx - r, cy - r, 2.0 * r, 2.0 * r, r, c, alpha);
    }
    fn image(&mut self, img: &image::RgbaImage, x: i64, y: i64) {
        for (ix, iy, p) in img.enumerate_pixels() {
            let (px, py) = (x + ix as i64, y + iy as i64);
            if px >= 0 && py >= 0 {
                let c = [
                    p[0] as f32 / 255.0,
                    p[1] as f32 / 255.0,
                    p[2] as f32 / 255.0,
                ];
                self.blend(px as usize, py as usize, c, p[3] as f32 / 255.0);
            }
        }
    }
    fn bytes(&self) -> Vec<u8> {
        self.px
            .iter()
            .flat_map(|p| p.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8))
            .collect()
    }
    fn png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let _ = PngEncoder::new(&mut out).write_image(
            &self.bytes(),
            self.w as u32,
            self.h as u32,
            ExtendedColorType::Rgb8,
        );
        out
    }
    fn jpeg(&self, q: u8) -> Vec<u8> {
        let mut out = Vec::new();
        let _ = JpegEncoder::new_with_quality(&mut out, q).encode(
            &self.bytes(),
            self.w as u32,
            self.h as u32,
            ExtendedColorType::Rgb8,
        );
        out
    }
}

// ---- glyphs --------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Pt {
    x: f32,
    y: f32,
    on: bool,
}

/// A glyph's contours in font units (y up), composites resolved.
fn outline(f: &Ttf, g: u32, depth: u8, out: &mut Vec<Vec<Pt>>) -> Option<()> {
    let d = match f.glyph_data(g) {
        Some(d) => d,
        None => return Some(()),
    };
    let b = Be(d);
    let n = b.i16(0)?;
    if n >= 0 {
        let n = n as usize;
        let mut ends = Vec::with_capacity(n);
        for i in 0..n {
            ends.push(b.u16(10 + i * 2)? as usize);
        }
        let count = ends.last().map_or(0, |e| e + 1);
        let mut p = 10 + n * 2;
        p += 2 + b.u16(p)? as usize;
        let mut flags = Vec::with_capacity(count);
        while flags.len() < count {
            let f = b.u8(p)?;
            p += 1;
            flags.push(f);
            if f & 8 != 0 {
                let r = b.u8(p)?;
                p += 1;
                for _ in 0..r {
                    flags.push(f);
                }
            }
        }
        flags.truncate(count);
        let mut coord = |short: u8, same: u8| -> Option<Vec<f32>> {
            let mut v = 0i32;
            let mut out = Vec::with_capacity(count);
            for &f in &flags {
                if f & short != 0 {
                    let d = b.u8(p)? as i32;
                    p += 1;
                    v += if f & same != 0 { d } else { -d };
                } else if f & same == 0 {
                    v += b.i16(p)? as i32;
                    p += 2;
                }
                out.push(v as f32);
            }
            Some(out)
        };
        let xs = coord(2, 0x10)?;
        let ys = coord(4, 0x20)?;
        let mut s = 0;
        for e in ends {
            if e < s || e >= count {
                return None;
            }
            out.push(
                (s..=e)
                    .map(|i| Pt {
                        x: xs[i],
                        y: ys[i],
                        on: flags[i] & 1 != 0,
                    })
                    .collect(),
            );
            s = e + 1;
        }
        return Some(());
    }
    if depth > 4 {
        return Some(());
    }
    let mut p = 10;
    loop {
        let flags = b.u16(p)?;
        let gi = b.u16(p + 2)? as u32;
        p += 4;
        let (dx, dy) = if flags & 1 != 0 {
            let v = (b.i16(p)? as f32, b.i16(p + 2)? as f32);
            p += 4;
            v
        } else {
            let v = (b.u8(p)? as i8 as f32, b.u8(p + 1)? as i8 as f32);
            p += 2;
            v
        };
        let (dx, dy) = if flags & 2 != 0 { (dx, dy) } else { (0.0, 0.0) };
        let f2 = |o: usize| b.i16(o).map(|v| v as f32 / 16384.0);
        let (mut a, mut bb, mut c, mut dd) = (1.0, 0.0, 0.0, 1.0);
        if flags & 8 != 0 {
            a = f2(p)?;
            dd = a;
            p += 2;
        } else if flags & 0x40 != 0 {
            a = f2(p)?;
            dd = f2(p + 2)?;
            p += 4;
        } else if flags & 0x80 != 0 {
            a = f2(p)?;
            bb = f2(p + 2)?;
            c = f2(p + 4)?;
            dd = f2(p + 6)?;
            p += 8;
        }
        let mut parts = Vec::new();
        outline(f, gi, depth + 1, &mut parts)?;
        for ct in parts {
            out.push(
                ct.into_iter()
                    .map(|q| Pt {
                        x: a * q.x + c * q.y + dx,
                        y: bb * q.x + dd * q.y + dy,
                        on: q.on,
                    })
                    .collect(),
            );
        }
        if flags & 0x20 == 0 {
            break;
        }
    }
    Some(())
}

/// The contour as line segments (quadratics flattened), in pixels.
fn segments(ct: &[Pt], scale: f32, ox: f32, oy: f32, lines: &mut Vec<[f32; 4]>) {
    if ct.is_empty() {
        return;
    }
    let tp = |p: Pt| (ox + p.x * scale, oy - p.y * scale);
    let n = ct.len();
    let mid = |a: Pt, b: Pt| Pt {
        x: (a.x + b.x) / 2.0,
        y: (a.y + b.y) / 2.0,
        on: true,
    };
    let start = if ct[0].on {
        ct[0]
    } else if ct[n - 1].on {
        ct[n - 1]
    } else {
        mid(ct[n - 1], ct[0])
    };
    let mut cur = tp(start);
    let first = cur;
    let mut ctrl: Option<(f32, f32)> = None;
    let quad = |from: (f32, f32), c: (f32, f32), to: (f32, f32), lines: &mut Vec<[f32; 4]>| {
        let steps = ((((c.0 - from.0).abs()
            + (c.1 - from.1).abs()
            + (to.0 - c.0).abs()
            + (to.1 - c.1).abs())
            / 3.0)
            .ceil() as usize)
            .clamp(1, 32);
        let mut prev = from;
        for s in 1..=steps {
            let t = s as f32 / steps as f32;
            let u = 1.0 - t;
            let p = (
                u * u * from.0 + 2.0 * u * t * c.0 + t * t * to.0,
                u * u * from.1 + 2.0 * u * t * c.1 + t * t * to.1,
            );
            lines.push([prev.0, prev.1, p.0, p.1]);
            prev = p;
        }
    };
    let skip_first = ct[0].on;
    let order: Vec<Pt> = if skip_first {
        ct[1..]
            .iter()
            .copied()
            .chain(std::iter::once(ct[0]))
            .collect()
    } else {
        ct.iter().copied().chain(std::iter::once(start)).collect()
    };
    for p in order {
        let q = tp(p);
        if p.on {
            match ctrl.take() {
                Some(c) => quad(cur, c, q, lines),
                None => lines.push([cur.0, cur.1, q.0, q.1]),
            }
            cur = q;
        } else if let Some(c) = ctrl {
            let m = ((c.0 + q.0) / 2.0, (c.1 + q.1) / 2.0);
            quad(cur, c, m, lines);
            cur = m;
            ctrl = Some(q);
        } else {
            ctrl = Some(q);
        }
    }
    if let Some(c) = ctrl {
        quad(cur, c, first, lines);
    } else if (cur.0 - first.0).abs() > 1e-4 || (cur.1 - first.1).abs() > 1e-4 {
        lines.push([cur.0, cur.1, first.0, first.1]);
    }
}

/// Coverage accumulation (signed area per cell, then a running sum per row).
fn fill(lines: &[[f32; 4]], w: usize, h: usize) -> Vec<f32> {
    let mut a = vec![0f32; w * h + 2];
    for l in lines {
        let (mut p0, mut p1) = ((l[0], l[1]), (l[2], l[3]));
        if (p0.1 - p1.1).abs() < 1e-6 {
            continue;
        }
        let dir = if p0.1 < p1.1 {
            1.0
        } else {
            std::mem::swap(&mut p0, &mut p1);
            -1.0
        };
        let dxdy = (p1.0 - p0.0) / (p1.1 - p0.1);
        let mut x = p0.0;
        let y0 = p0.1.max(0.0) as usize;
        if p0.1 < 0.0 {
            x -= p0.1 * dxdy;
        }
        let y1 = (p1.1.ceil().max(0.0) as usize).min(h);
        for y in y0..y1 {
            let ls = y * w;
            let dy = ((y + 1) as f32).min(p1.1) - (y as f32).max(p0.1);
            let xnext = x + dxdy * dy;
            let d = dy * dir;
            let (x0, x1) = if x < xnext { (x, xnext) } else { (xnext, x) };
            let x0f = x0.floor();
            let x0i = x0f.max(0.0) as usize;
            let x1c = x1.ceil();
            let x1i = (x1c.max(0.0) as usize).min(w);
            let at = |i: usize| ls + i.min(w.saturating_sub(1));
            if x1i <= x0i + 1 {
                let xm = 0.5 * (x + xnext) - x0f;
                a[at(x0i)] += d - d * xm;
                a[at(x0i) + 1] += d * xm;
            } else {
                let s = 1.0 / (x1 - x0);
                let x0frac = x0 - x0f;
                let a0 = 0.5 * s * (1.0 - x0frac) * (1.0 - x0frac);
                let x1frac = x1 - x1c + 1.0;
                let am = 0.5 * s * x1frac * x1frac;
                a[at(x0i)] += d * a0;
                if x1i == x0i + 2 {
                    a[at(x0i) + 1] += d * (1.0 - a0 - am);
                } else {
                    let a1 = s * (1.5 - x0frac);
                    a[at(x0i) + 1] += d * (a1 - a0);
                    for xi in x0i + 2..x1i - 1 {
                        a[at(xi)] += d * s;
                    }
                    let a2 = a1 + (x1i - x0i - 3) as f32 * s;
                    a[at(x1i - 1)] += d * (1.0 - a2 - am);
                }
                a[at(x1i)] += d * am;
            }
            x = xnext;
        }
    }
    let mut out = vec![0f32; w * h];
    for y in 0..h {
        let mut acc = 0f32;
        for x in 0..w {
            acc += a[y * w + x];
            out[y * w + x] = acc.abs().min(1.0);
        }
    }
    out
}

/// A face of the bundled Geist.
#[derive(Clone, Copy, PartialEq)]
pub enum Weight {
    Regular,
    SemiBold,
    Bold,
}
fn face(w: Weight) -> std::sync::Arc<Ttf> {
    let f = crate::pdf::bundled_fonts();
    match w {
        Weight::Regular => f.body,
        Weight::SemiBold => f.semi,
        Weight::Bold => f.head,
    }
}

/// One run of text: font, size (px), letter spacing (px after each character).
#[derive(Clone, Copy)]
struct Font {
    w: Weight,
    size: f32,
    ls: f32,
}
fn text_width(s: &str, f: Font) -> f32 {
    let t = face(f.w);
    let k = f.size / t.units_per_em as f32;
    s.chars()
        .map(|c| t.advance(t.glyph_for(c as u32)) as f32 * k + f.ls)
        .sum()
}
/// The font's ascent and descent as fractions of the size.
fn metrics(w: Weight) -> (f32, f32) {
    let t = face(w);
    (t.ascent as f32 / 1000.0, t.descent as f32 / 1000.0)
}
/// Draw `s` with its baseline at `y`, starting at `x`; answers the end x.
fn draw_text(
    cv: &mut Canvas,
    s: &str,
    x: f32,
    y: f32,
    f: Font,
    color: [f32; 3],
    alpha: f32,
) -> f32 {
    let t = face(f.w);
    let k = f.size / t.units_per_em as f32;
    let mut pen = x;
    for ch in s.chars() {
        let g = t.glyph_for(ch as u32);
        let mut cts = Vec::new();
        if outline(&t, g, 0, &mut cts).is_some() && !cts.is_empty() {
            let (mut minx, mut miny, mut maxx, mut maxy) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for p in cts.iter().flatten() {
                minx = minx.min(pen + p.x * k);
                maxx = maxx.max(pen + p.x * k);
                miny = miny.min(y - p.y * k);
                maxy = maxy.max(y - p.y * k);
            }
            let bx = minx.floor() as i64 - 1;
            let by = miny.floor() as i64 - 1;
            let bw = (maxx.ceil() as i64 - bx + 2).max(1) as usize;
            let bh = (maxy.ceil() as i64 - by + 2).max(1) as usize;
            if bw < 4096 && bh < 4096 {
                let mut lines = Vec::new();
                for ct in &cts {
                    segments(ct, k, pen - bx as f32, y - by as f32, &mut lines);
                }
                let cov = fill(&lines, bw, bh);
                for yy in 0..bh {
                    for xx in 0..bw {
                        let c = cov[yy * bw + xx];
                        let (px, py) = (bx + xx as i64, by + yy as i64);
                        if c > 0.0 && px >= 0 && py >= 0 {
                            cv.blend(px as usize, py as usize, color, c * alpha);
                        }
                    }
                }
            }
        }
        pen += t.advance(g) as f32 * k + f.ls;
    }
    pen
}
/// Draw a line of text in a box `lh` tall whose top is `top` (CSS-style: the glyphs centred in the line box).
fn text_in_line(
    cv: &mut Canvas,
    s: &str,
    x: f32,
    top: f32,
    lh: f32,
    f: Font,
    color: [f32; 3],
) -> f32 {
    let (asc, desc) = metrics(f.w);
    let content = (asc - desc) * f.size;
    draw_text(
        cv,
        s,
        x,
        top + (lh - content) / 2.0 + asc * f.size,
        f,
        color,
        1.0,
    )
}

// ---- pictures in --------------------------------------------------------------------------------------------------------------

/// Node `sniffImage`: "jpg" | "png" | "webp" by the first bytes.
pub fn sniff_image(b: &[u8]) -> Option<(&'static str, &'static str)> {
    let at = |i: usize| b.get(i).copied().unwrap_or(0);
    if at(0) == 0xff && at(1) == 0xd8 && at(2) == 0xff {
        return Some(("jpg", "image/jpeg"));
    }
    if at(0) == 0x89 && at(1) == 0x50 && at(2) == 0x4e && at(3) == 0x47 {
        return Some(("png", "image/png"));
    }
    if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        return Some(("webp", "image/webp"));
    }
    None
}
fn decode(b: &[u8]) -> Option<image::DynamicImage> {
    image::load_from_memory(b).ok()
}

// ---- the link preview ---------------------------------------------------------------------------------------------------------

fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}
fn opt(v: &Value, k: &str) -> Option<String> {
    v[k].as_str().map(str::to_string)
}
fn u16_len(s: &str) -> usize {
    s.encode_utf16().count()
}
fn u16_slice(s: &str, n: usize) -> String {
    String::from_utf16_lossy(&s.encode_utf16().take(n).collect::<Vec<_>>())
}

/// Whether the preview is drawn dark (white words read better on its color).
fn share_dark(i: &Value) -> bool {
    let bg = opt(i, "bg").unwrap_or_else(|| "#ffffff".into());
    contrast("#ffffff", &bg) > contrast("#12121a", &bg)
}
/// The logo the preview shows: the dark-background one on a dark picture, else the plain one (fetch it, then pass the
/// bytes to [`draw_share`]).
pub fn share_logo_url(i: &Value) -> Option<String> {
    let dark = share_dark(i);
    let d = opt(i, "logoDarkUrl").filter(|x| !x.is_empty());
    if dark && d.is_some() {
        d
    } else {
        opt(i, "logoUrl").filter(|x| !x.is_empty())
    }
}

/// The 1200×630 PNG for a `ShareInput` (Node `drawShare`); `logo` is the bytes behind [`share_logo_url`].
pub fn draw_share(i: &Value, logo: Option<&[u8]>) -> Vec<u8> {
    let bg = opt(i, "bg").unwrap_or_else(|| "#ffffff".into());
    let ink = opt(i, "ink").unwrap_or_else(|| "#12121a".into());
    let color = s(i, "color");
    let dark = share_dark(i);
    let acc = if i["bg"].as_str().is_none() {
        readable_on_white(&color)
    } else if contrast(&color, &bg) >= 3.0 {
        color.clone()
    } else {
        ink.clone()
    };
    let soft = tint(&color, if dark { 0.16 } else { 0.1 }, &bg);
    let mid = tint(&color, if dark { 0.3 } else { 0.22 }, &bg);
    let dim = tint(&ink, 0.7, &bg);
    let (headline, accent, brand) = (s(i, "headline"), s(i, "accent"), s(i, "brand"));
    let words = if accent.is_empty() {
        headline.clone()
    } else {
        format!("{headline} {accent}")
    };
    let n = u16_len(&words);
    let size: f32 = if n <= 34 {
        76.0
    } else if n <= 60 {
        64.0
    } else if n <= 90 {
        54.0
    } else {
        46.0
    };
    let logo = logo
        .filter(|b| sniff_image(b).is_some_and(|k| k.0 != "webp"))
        .and_then(decode);
    let on_acc = if contrast("#ffffff", &color) >= 3.0 {
        "#ffffff".to_string()
    } else {
        ink.clone()
    };
    let stripe = if contrast(&color, &bg) >= 1.6 {
        color.clone()
    } else {
        ink.clone()
    };

    // Background: linear-gradient(135deg, bg 0%, bg 52%, soft 100%).
    let (b0, b1) = (rgb_of(&bg), rgb_of(&soft));
    let mut cv = Canvas::new(SHARE_W, SHARE_H, b0);
    let (w, h) = (SHARE_W as f32, SHARE_H as f32);
    let r = std::f32::consts::FRAC_1_SQRT_2;
    let len = (w + h) * r;
    for y in 0..cv.h {
        for x in 0..cv.w {
            let t = ((x as f32 + 0.5 - w / 2.0) * r + (y as f32 + 0.5 - h / 2.0) * r) / len + 0.5;
            if t > 0.52 {
                let k = ((t - 0.52) / 0.48).min(1.0);
                cv.px[y * cv.w + x] = [0, 1, 2].map(|c| b0[c] + (b1[c] - b0[c]) * k);
            }
        }
    }
    cv.circle(1080.0, 100.0, 260.0, rgb_of(&mid), 0.55);
    cv.circle(920.0, 660.0, 190.0, rgb_of(&soft), 1.0);
    cv.round_rect(0.0, 0.0, 14.0, h, 0.0, rgb_of(&stripe), 1.0);

    let (left, top, bottom) = (80.0f32, 64.0f32, h - 56.0);
    let lh = |f: Font| {
        let (a, d) = metrics(f.w);
        (a - d) * f.size
    };
    // Heights: the mark, the words, the foot.
    let mark_h = 56.0;
    let eyebrow = u16_slice(&s(i, "eyebrow"), 60);
    let ef = Font {
        w: Weight::SemiBold,
        size: 24.0,
        ls: 2.0,
    };
    let hf = Font {
        w: Weight::Bold,
        size,
        ls: -1.5,
    };
    let gap = size * 0.26;
    let mut words_list: Vec<(String, bool)> = headline
        .split(' ')
        .filter(|x| !x.is_empty())
        .map(|x| (x.to_string(), false))
        .collect();
    words_list.extend(
        accent
            .split(' ')
            .filter(|x| !x.is_empty())
            .map(|x| (x.to_string(), true)),
    );
    words_list.truncate(40);
    let mut rows: Vec<Vec<(String, bool, f32)>> = vec![Vec::new()];
    let mut row_w = 0.0f32;
    for (wd, a) in words_list {
        let ww = text_width(&wd, hf);
        let cur = rows.last_mut().expect("row");
        if !cur.is_empty() && row_w + gap + ww > 1000.0 {
            rows.push(vec![(wd, a, ww)]);
            row_w = ww;
        } else {
            row_w += if cur.is_empty() { ww } else { gap + ww };
            cur.push((wd, a, ww));
        }
    }
    rows.retain(|r| !r.is_empty());
    let line_h = size * 1.08;
    let eb_h = if eyebrow.is_empty() {
        0.0
    } else {
        lh(ef) + 18.0
    };
    let mid_h = eb_h + rows.len() as f32 * line_h;
    let ff = Font {
        w: Weight::SemiBold,
        size: 24.0,
        ls: 0.0,
    };
    let foot_h = lh(ff).max(6.0);
    let free = ((bottom - top) - (mark_h + mid_h + foot_h)).max(0.0) / 2.0;

    // The mark: the logo, or the brand's initial and name.
    if let Some(img) = logo {
        let (iw, ih) = (img.width() as f32, img.height() as f32);
        let k = (56.0 / ih).min(260.0 / iw);
        let (tw, th) = (
            (iw * k).round().max(1.0) as u32,
            (ih * k).round().max(1.0) as u32,
        );
        let small = img.resize_exact(tw, th, FilterType::Triangle).to_rgba8();
        cv.image(&small, left as i64, (top + (56.0 - th as f32) / 2.0) as i64);
    } else if !brand.trim().is_empty() {
        let y = top + 2.0;
        cv.round_rect(left, y, 52.0, 52.0, 14.0, rgb_of(&color), 1.0);
        let letter: String = brand
            .trim()
            .chars()
            .next()
            .map(|c| c.to_uppercase().collect())
            .unwrap_or_default();
        let lf = Font {
            w: Weight::Bold,
            size: 30.0,
            ls: 0.0,
        };
        let lw = text_width(&letter, lf);
        text_in_line(
            &mut cv,
            &letter,
            left + (52.0 - lw) / 2.0,
            y,
            52.0,
            lf,
            rgb_of(&on_acc),
        );
        let nf = Font {
            w: Weight::Bold,
            size: 32.0,
            ls: -0.5,
        };
        text_in_line(
            &mut cv,
            &u16_slice(&brand, 40),
            left + 52.0 + 16.0,
            y,
            52.0,
            nf,
            rgb_of(&ink),
        );
    }

    // The words.
    let mut y = top + mark_h + free;
    if !eyebrow.is_empty() {
        text_in_line(
            &mut cv,
            &eyebrow.to_uppercase(),
            left,
            y,
            lh(ef),
            ef,
            rgb_of(&acc),
        );
        y += lh(ef) + 18.0;
    }
    for row in &rows {
        let mut x = left;
        for (wd, a, ww) in row {
            text_in_line(
                &mut cv,
                wd,
                x,
                y,
                line_h,
                hf,
                rgb_of(if *a { &acc } else { &ink }),
            );
            x += ww + gap;
        }
        y += line_h;
    }

    // The foot: a short bar and where the page lives.
    let fy = bottom - foot_h;
    cv.round_rect(
        left,
        fy + (foot_h - 6.0) / 2.0,
        40.0,
        6.0,
        3.0,
        rgb_of(&stripe),
        1.0,
    );
    let foot_color = if i["bg"].as_str().is_some() {
        dim
    } else {
        "#55556a".to_string()
    };
    text_in_line(
        &mut cv,
        &u16_slice(&s(i, "where"), 70),
        left + 40.0 + 14.0,
        fy,
        foot_h,
        ff,
        rgb_of(&foot_color),
    );
    cv.png()
}

// ---- the 1:1 ad -------------------------------------------------------------------------------------------------------------

/// Node `fit`: break text into lines that fit `width` at `size` (a sans averages ~0.53 em a character); shrink by 2
/// until it fits `max` lines, else one cut line at `min`.
pub fn fit(text: &str, width: f64, size: f64, max: usize, min: f64) -> (Vec<String>, f64) {
    let mut s = size;
    let len = |x: &str| x.encode_utf16().count();
    while s >= min {
        let per = ((width / (s * 0.53)).floor() as usize).max(4);
        let mut lines: Vec<String> = Vec::new();
        let mut cur = String::new();
        let parts: Vec<&str> = split_ws(text);
        for w in parts {
            let joined = format!("{cur} {w}");
            let joined = joined.trim_matches(js_trim);
            if len(joined) > per {
                if !cur.is_empty() {
                    lines.push(std::mem::take(&mut cur));
                }
                cur = w.to_string();
            } else {
                cur = joined.to_string();
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        if lines.len() <= max {
            return (lines, s);
        }
        s -= 2.0;
    }
    let per = ((width / (min * 0.53)).floor() as usize).max(4);
    let cut = (per * max).saturating_sub(1);
    (vec![format!("{}…", u16_slice(text, cut))], min)
}
/// JS `\s` (the common ones).
fn js_trim(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}
/// JS `text.split(/\s+/)`: empty pieces at the ends kept.
fn split_ws(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut in_ws = false;
    let mut ws_start = 0;
    for (i, c) in text.char_indices() {
        if js_trim(c) {
            if !in_ws {
                in_ws = true;
                ws_start = i;
            }
        } else if in_ws {
            out.push(&text[start..ws_start]);
            start = i;
            in_ws = false;
        }
    }
    if in_ws {
        out.push(&text[start..ws_start]);
        out.push("");
    } else {
        out.push(&text[start..]);
    }
    out
}

/// A 1:1 ad size: (width, height). "wide" 1200×627, "square" 1080×1080 (lib/abm-ad.ts `AD_OUT`).
pub fn ad_size(size: &str) -> (u32, u32) {
    if size == "square" {
        (1080, 1080)
    } else {
        (1200, 627)
    }
}

/// The ad's accent: the brand's first strong color (Node: `#1f2a44` when none).
pub fn ad_accent(brand: &Value) -> String {
    brand["colors"]
        .as_array()
        .and_then(|a| {
            a.iter().filter_map(Value::as_str).find(|c| {
                c.len() == 7
                    && c.starts_with('#')
                    && c[1..].chars().all(|x| x.is_ascii_hexdigit())
                    && !matches!(c.as_bytes()[1], b'f' | b'F' | b'e' | b'E')
            })
        })
        .map_or_else(|| "#1f2a44".to_string(), str::to_string)
}

/// The finished ad as a JPEG (Node `renderAd`): `master` an AdMaster (its `brief.layout`), `text` the AdText words,
/// `size` "wide" | "square", `brand` { name, colors }, `picture` the master's picture for that size, `logo` the
/// company's logo (Node: its favicon, only when the master's logo slot is on).
pub fn draw_ad(
    master: &Value,
    text: &Value,
    size: &str,
    brand: &Value,
    picture: Option<&[u8]>,
    logo: Option<&[u8]>,
) -> Vec<u8> {
    let wide = size != "square";
    let (w, h) = ad_size(if wide { "wide" } else { "square" });
    let (wf, hf) = (w as f64, h as f64);
    let accent = ad_accent(brand);
    let layout = master["brief"]["layout"].as_str().unwrap_or("");
    let mut cv = Canvas::new(w, h, rgb_of(&accent));
    if let Some(img) = picture.and_then(decode) {
        let pic = img.resize_to_fill(w, h, FilterType::Triangle).to_rgba8();
        cv.image(&pic, 0, 0);
    }
    let side = layout == "left" || layout == "number";
    let pad = js_round(wf * 0.06);
    let tw = if side {
        js_round(wf * if wide { 0.46 } else { 0.86 })
    } else {
        wf - pad * 2.0
    };
    let headline = s(text, "headline");
    let line = s(text, "line");
    let button = s(text, "button");
    let (hl, hs) = fit(
        &headline,
        tw,
        js_round(if layout == "number" { 1.25 } else { 1.0 } * if wide { 56.0 } else { 88.0 }),
        if wide { 3 } else { 4 },
        18.0,
    );
    let (ln, ls) = fit(&line, tw, if wide { 26.0 } else { 38.0 }, 2, 18.0);
    let (bh, bf, gap) = if wide {
        (52.0, 22.0, 22.0)
    } else {
        (68.0, 30.0, 30.0)
    };
    let lh = |s: f64| js_round(s * 1.15);
    let block_h = hl.len() as f64 * lh(hs) + gap + ln.len() as f64 * lh(ls) + gap + bh;
    let top = if side {
        js_round((hf - block_h) / 2.0)
    } else {
        hf - pad - block_h
    };
    let black = [0.0f32; 3];
    let ac = rgb_of(&accent);
    if side {
        if wide {
            cv.round_rect(
                0.0,
                0.0,
                js_round(wf * 0.54) as f32,
                h as f32,
                0.0,
                ac,
                0.94,
            );
        } else {
            cv.round_rect(0.0, 0.0, w as f32, h as f32, 0.0, ac, 0.62);
        }
    } else {
        // Black from 35% down to 0.78 at the bottom.
        for y in 0..cv.h {
            let t = (y as f32 + 0.5) / h as f32;
            let a = if t <= 0.35 {
                0.0
            } else {
                (t - 0.35) / 0.65 * 0.78
            };
            for x in 0..cv.w {
                cv.blend(x, y, black, a);
            }
        }
    }
    if layout == "quote" {
        cv.round_rect(
            (pad - 20.0) as f32,
            (top - 30.0) as f32,
            (wf - pad * 2.0 + 40.0) as f32,
            (block_h + 50.0) as f32,
            20.0,
            [1.0; 3],
            0.95,
        );
    }
    let txt = rgb_of(if layout == "quote" {
        "#111827"
    } else {
        "#ffffff"
    });
    let brand_name = s(brand, "name");
    if !brand_name.is_empty() {
        let f = Font {
            w: Weight::Bold,
            size: if wide { 24.0 } else { 34.0 },
            ls: 0.0,
        };
        draw_text(
            &mut cv,
            &brand_name,
            pad as f32,
            js_round(pad * 0.9) as f32,
            f,
            txt,
            0.92,
        );
    }
    let mut y = top + hs;
    for l in &hl {
        draw_text(
            &mut cv,
            l,
            pad as f32,
            y as f32,
            Font {
                w: Weight::Bold,
                size: hs as f32,
                ls: 0.0,
            },
            txt,
            1.0,
        );
        y += lh(hs);
    }
    y += gap - lh(hs) + ls;
    for l in &ln {
        draw_text(
            &mut cv,
            l,
            pad as f32,
            y as f32,
            Font {
                w: Weight::Regular,
                size: ls as f32,
                ls: 0.0,
            },
            txt,
            0.9,
        );
        y += lh(ls);
    }
    y += gap - lh(ls) + js_round(ls * 0.4);
    if !button.is_empty() {
        let bw = (bh * 3.0).max(js_round(
            button.encode_utf16().count() as f64 * bf * 0.6 + bh,
        ));
        cv.round_rect(
            pad as f32,
            y as f32,
            bw as f32,
            bh as f32,
            (bh / 2.0) as f32,
            if layout == "quote" { ac } else { [1.0; 3] },
            1.0,
        );
        let f = Font {
            w: Weight::SemiBold,
            size: bf as f32,
            ls: 0.0,
        };
        let tw = text_width(&button, f);
        let color = if layout == "quote" { [1.0; 3] } else { ac };
        draw_text(
            &mut cv,
            &button,
            (pad + bw / 2.0) as f32 - tw / 2.0,
            (y + js_round(bh * 0.64)) as f32,
            f,
            color,
            1.0,
        );
    }
    if let Some(img) = logo.and_then(decode) {
        let sz = js_round(wf * if wide { 0.06 } else { 0.09 }) as u32;
        let small = img.resize(sz, sz, FilterType::Triangle).to_rgba8();
        let mut chip = image::RgbaImage::from_pixel(sz, sz, image::Rgba([255, 255, 255, 255]));
        let (ox, oy) = ((sz - small.width()) / 2, (sz - small.height()) / 2);
        for (x, yy, p) in small.enumerate_pixels() {
            let a = p[3] as f32 / 255.0;
            let q = chip.get_pixel_mut(x + ox, yy + oy);
            for c in 0..3 {
                q[c] = (p[c] as f32 * a + 255.0 * (1.0 - a)).round() as u8;
            }
        }
        cv.image(
            &chip,
            (wf - pad) as i64 - sz as i64,
            js_round(pad * 0.5) as i64,
        );
    }
    cv.jpeg(88)
}
