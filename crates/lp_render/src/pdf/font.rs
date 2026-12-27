//! TrueType fonts for the ebook PDF (Node `pipeline/abm-lp/pdf-font.ts`). Reads a .ttf (glyf outlines), measures
//! WinAnsi text with its real widths and writes a subset (only the glyphs the PDF uses, plus their composite parts).
//! No dependency. A font without glyf outlines (CFF) or that fails to parse gives `None` and the caller falls back.
//!
//! WinAnsi text is held as a Rust `String` whose chars are all below U+0100 (Node: a latin1 JS string).

use std::collections::{BTreeMap, BTreeSet};

/// WinAnsi codes 0x80–0x9F → Unicode (the rest of 0x20–0xFF is Latin-1).
const WIN_HIGH: [(u32, u32); 27] = [
    (0x80, 0x20ac),
    (0x82, 0x201a),
    (0x83, 0x0192),
    (0x84, 0x201e),
    (0x85, 0x2026),
    (0x86, 0x2020),
    (0x87, 0x2021),
    (0x88, 0x02c6),
    (0x89, 0x2030),
    (0x8a, 0x0160),
    (0x8b, 0x2039),
    (0x8c, 0x0152),
    (0x8e, 0x017d),
    (0x91, 0x2018),
    (0x92, 0x2019),
    (0x93, 0x201c),
    (0x94, 0x201d),
    (0x95, 0x2022),
    (0x96, 0x2013),
    (0x97, 0x2014),
    (0x98, 0x02dc),
    (0x99, 0x2122),
    (0x9a, 0x0161),
    (0x9b, 0x203a),
    (0x9c, 0x0153),
    (0x9e, 0x017e),
    (0x9f, 0x0178),
];

/// A WinAnsi code → its Unicode code point (0 for the unused codes).
pub fn win_to_uni(c: u32) -> u32 {
    if (0x80..=0x9f).contains(&c) {
        WIN_HIGH
            .iter()
            .find(|(k, _)| *k == c)
            .map_or(0, |(_, v)| *v)
    } else {
        c
    }
}

/// Unicode text → WinAnsi (chars below U+0100); what WinAnsi can't hold becomes a plain stand-in.
pub fn to_win_ansi(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        let alt = match ch {
            '→' => Some("->"),
            '←' => Some("<-"),
            '₹' => Some("Rs "),
            '✓' => Some("\u{95}"),
            '×' => Some("x"),
            '≈' => Some("~"),
            '−' => Some("-"),
            '\u{a0}' | '\u{2009}' | '\u{202f}' => Some(" "),
            _ => None,
        };
        let u = ch as u32;
        if let Some(a) = alt {
            out.push_str(a);
        } else if (0x20..0x80).contains(&u) || (0xa0..=0xff).contains(&u) {
            out.push(ch);
        } else if let Some((k, _)) = WIN_HIGH.iter().find(|(_, v)| *v == u) {
            out.push(char::from_u32(*k).unwrap_or('?'));
        } else if u == 0x0a {
            out.push('\n');
        } else if u < 0x20 {
            out.push(' ');
        } else {
            out.push('?');
        }
    }
    out
}

/// JS `Math.round` (halves toward +∞).
pub(crate) fn js_round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// A big-endian reader that fails (like Node's `Buffer.read*` throwing) past the end.
#[derive(Clone, Copy)]
pub(crate) struct Be<'a>(pub &'a [u8]);
impl Be<'_> {
    pub fn u8(&self, o: usize) -> Option<u8> {
        self.0.get(o).copied()
    }
    pub fn u16(&self, o: usize) -> Option<u16> {
        Some(u16::from_be_bytes([*self.0.get(o)?, *self.0.get(o + 1)?]))
    }
    pub fn i16(&self, o: usize) -> Option<i16> {
        self.u16(o).map(|v| v as i16)
    }
    pub fn u32(&self, o: usize) -> Option<u32> {
        Some(u32::from_be_bytes([
            *self.0.get(o)?,
            *self.0.get(o + 1)?,
            *self.0.get(o + 2)?,
            *self.0.get(o + 3)?,
        ]))
    }
    pub fn i32(&self, o: usize) -> Option<i32> {
        self.u32(o).map(|v| v as i32)
    }
}

#[derive(Clone, Copy, Debug)]
struct Table {
    off: usize,
    len: usize,
}

#[derive(Clone, Copy, Debug)]
struct Cmap {
    off: usize,
    fmt: u16,
}

/// A parsed TrueType font (Node `Ttf`).
#[derive(Clone, Debug)]
pub struct Ttf {
    pub name: String,
    pub units_per_em: u16,
    pub bbox: [i64; 4],
    pub ascent: i64,
    pub descent: i64,
    pub cap_height: i64,
    pub italic_angle: f64,
    pub weight: u16,
    pub num_glyphs: u16,
    /// Advance width (1/1000 em) per WinAnsi code 32–255.
    pub widths: Vec<i64>,
    bytes: Vec<u8>,
    tables: BTreeMap<String, Table>,
    cmap: Cmap,
    long_loca: bool,
    n_h: u16,
}

impl Ttf {
    fn b(&self) -> Be<'_> {
        Be(&self.bytes)
    }
    fn t(&self, k: &str) -> Table {
        self.tables[k]
    }

    /// A Unicode code point → glyph id (0 when the font has none).
    pub fn glyph_for(&self, u: u32) -> u32 {
        self.cmap_lookup(u).unwrap_or(0)
    }

    fn cmap_lookup(&self, u: u32) -> Option<u32> {
        let b = self.b();
        let o = self.cmap.off;
        if self.cmap.fmt == 12 {
            let groups = b.u32(o + 12)? as usize;
            for i in 0..groups {
                let g = o + 16 + i * 12;
                let s = b.u32(g)?;
                let e = b.u32(g + 4)?;
                if u >= s && u <= e {
                    return Some(b.u32(g + 8)?.wrapping_add(u - s));
                }
                if s > u {
                    break;
                }
            }
            return Some(0);
        }
        let seg_x2 = b.u16(o + 6)? as usize;
        let ends = o + 14;
        let starts = ends + seg_x2 + 2;
        let deltas = starts + seg_x2;
        let ranges = deltas + seg_x2;
        for i in 0..seg_x2 / 2 {
            let end = b.u16(ends + i * 2)? as u32;
            if u > end {
                continue;
            }
            let start = b.u16(starts + i * 2)? as u32;
            if u < start {
                return Some(0);
            }
            let delta = b.i16(deltas + i * 2)? as i64;
            let ro = b.u16(ranges + i * 2)? as usize;
            if ro == 0 {
                return Some(((u as i64 + delta) & 0xffff) as u32);
            }
            let gi = b.u16(ranges + i * 2 + ro + (u - start) as usize * 2)? as i64;
            return Some(if gi != 0 {
                ((gi + delta) & 0xffff) as u32
            } else {
                0
            });
        }
        Some(0)
    }

    /// WinAnsi code → glyph id.
    pub fn glyph_of(&self, code: u32) -> u32 {
        let u = win_to_uni(code);
        if u == 0 { 0 } else { self.glyph_for(u) }
    }

    /// A glyph's advance width in font units.
    pub fn advance(&self, g: u32) -> u16 {
        let i = (g as usize).min(self.n_h.saturating_sub(1) as usize);
        self.b().u16(self.t("hmtx").off + 4 * i).unwrap_or(0)
    }

    fn loca(&self, g: usize) -> Option<usize> {
        let b = self.b();
        let l = self.t("loca").off;
        Some(if self.long_loca {
            b.u32(l + g * 4)? as usize
        } else {
            b.u16(l + g * 2)? as usize * 2
        })
    }

    /// A glyph's raw `glyf` record (None when it is empty or out of range).
    pub fn glyph_data(&self, g: u32) -> Option<&[u8]> {
        let s = self.loca(g as usize)?;
        let e = self.loca(g as usize + 1)?;
        if e <= s {
            return None;
        }
        let o = self.t("glyf").off;
        self.bytes.get(o + s..o + e)
    }

    /// A subset font file holding only these WinAnsi codes' glyphs (Node `subset`).
    pub fn subset(&self, codes: impl IntoIterator<Item = u32>) -> Vec<u8> {
        self.subset_inner(codes).unwrap_or_default()
    }

    fn subset_inner(&self, codes: impl IntoIterator<Item = u32>) -> Option<Vec<u8>> {
        let b = self.b();
        let mut keep: BTreeSet<u32> = BTreeSet::from([0]);
        let mut queue: Vec<u32> = vec![0];
        for c in codes {
            let g = self.glyph_of(c);
            if g != 0 && keep.insert(g) {
                queue.push(g);
            }
        }
        // Node seeds the queue with the whole set; the order doesn't change the result.
        let glyf = self.t("glyf").off;
        while let Some(g) = queue.pop() {
            let s = self.loca(g as usize)?;
            let e = self.loca(g as usize + 1)?;
            if e <= s {
                continue;
            }
            let go = glyf + s;
            if b.i16(go)? >= 0 {
                continue;
            }
            let mut p = go + 10;
            loop {
                let flags = b.u16(p)?;
                let gi = b.u16(p + 2)? as u32;
                p += 4;
                if keep.insert(gi) {
                    queue.push(gi);
                }
                p += if flags & 1 != 0 { 4 } else { 2 };
                if flags & 8 != 0 {
                    p += 2;
                } else if flags & 0x40 != 0 {
                    p += 4;
                } else if flags & 0x80 != 0 {
                    p += 8;
                }
                if flags & 0x20 == 0 {
                    break;
                }
            }
        }
        let mut glyf_out: Vec<u8> = Vec::new();
        let mut offs: Vec<u32> = Vec::new();
        for g in 0..self.num_glyphs as usize {
            offs.push(glyf_out.len() as u32);
            if !keep.contains(&(g as u32)) {
                continue;
            }
            let s = self.loca(g)?;
            let e = self.loca(g + 1)?;
            if e <= s {
                continue;
            }
            let data = self.bytes.get(glyf + s..(glyf + e).min(self.bytes.len()))?;
            glyf_out.extend_from_slice(data);
            glyf_out.resize(glyf_out.len() + (4 - data.len() % 4) % 4, 0);
        }
        offs.push(glyf_out.len() as u32);
        let loca_buf: Vec<u8> = offs.iter().flat_map(|o| o.to_be_bytes()).collect();
        let copy = |t: &str| -> Option<Vec<u8>> {
            self.tables.get(t).and_then(|x| {
                self.bytes
                    .get(x.off..(x.off + x.len).min(self.bytes.len()))
                    .map(<[u8]>::to_vec)
            })
        };
        let head = self.t("head");
        let mut head_buf = self.bytes.get(head.off..head.off + head.len)?.to_vec();
        head_buf
            .get_mut(50..52)?
            .copy_from_slice(&1i16.to_be_bytes());
        head_buf
            .get_mut(8..12)?
            .copy_from_slice(&0u32.to_be_bytes());
        let mut post = vec![0u8; 32];
        post[0..4].copy_from_slice(&0x0003_0000u32.to_be_bytes());
        post[4..8]
            .copy_from_slice(&(js_round(self.italic_angle * 65536.0) as i64 as i32).to_be_bytes());
        let tables: Vec<(&str, Vec<u8>)> = [
            ("OS/2", copy("OS/2")),
            ("cmap", copy("cmap")),
            ("cvt ", copy("cvt ")),
            ("fpgm", copy("fpgm")),
            ("glyf", Some(glyf_out)),
            ("head", Some(head_buf)),
            ("hhea", copy("hhea")),
            ("hmtx", copy("hmtx")),
            ("loca", Some(loca_buf)),
            ("maxp", copy("maxp")),
            ("name", copy("name")),
            ("post", Some(post)),
            ("prep", copy("prep")),
        ]
        .into_iter()
        .filter_map(|(k, v)| v.map(|v| (k, v)))
        .collect();
        let nt = tables.len();
        let (mut sr, mut es) = (1usize, 0u16);
        while sr * 2 <= nt {
            sr *= 2;
            es += 1;
        }
        let mut dir = vec![0u8; 12 + nt * 16];
        dir[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
        dir[4..6].copy_from_slice(&(nt as u16).to_be_bytes());
        dir[6..8].copy_from_slice(&((sr * 16) as u16).to_be_bytes());
        dir[8..10].copy_from_slice(&es.to_be_bytes());
        dir[10..12].copy_from_slice(&((nt * 16 - sr * 16) as u16).to_be_bytes());
        let mut body: Vec<u8> = Vec::new();
        let mut off = dir.len();
        for (i, (tag, data)) in tables.iter().enumerate() {
            let mut padded = data.clone();
            padded.resize(data.len() + (4 - data.len() % 4) % 4, 0);
            let mut sum: u32 = 0;
            for k in (0..padded.len()).step_by(4) {
                sum = sum.wrapping_add(u32::from_be_bytes([
                    padded[k],
                    padded[k + 1],
                    padded[k + 2],
                    padded[k + 3],
                ]));
            }
            let r = 12 + i * 16;
            dir[r..r + 4].copy_from_slice(&tag.as_bytes()[..4]);
            dir[r + 4..r + 8].copy_from_slice(&sum.to_be_bytes());
            dir[r + 8..r + 12].copy_from_slice(&(off as u32).to_be_bytes());
            dir[r + 12..r + 16].copy_from_slice(&(data.len() as u32).to_be_bytes());
            off += padded.len();
            body.extend_from_slice(&padded);
        }
        dir.extend_from_slice(&body);
        Some(dir)
    }
}

/// Parse a TrueType font (Node `parseTtf`): `None` for CFF fonts or anything that fails to parse.
pub fn parse_ttf(bytes: &[u8], fallback_name: &str) -> Option<Ttf> {
    let b = Be(bytes);
    let ver = b.u32(0)?;
    if ver != 0x0001_0000 && ver != 0x7472_7565 {
        return None;
    }
    let n = b.u16(4)? as usize;
    let mut t: BTreeMap<String, Table> = BTreeMap::new();
    for i in 0..n {
        let o = 12 + i * 16;
        let tag: String = bytes.get(o..o + 4)?.iter().map(|&c| c as char).collect();
        t.insert(
            tag,
            Table {
                off: b.u32(o + 8)? as usize,
                len: b.u32(o + 12)? as usize,
            },
        );
    }
    for k in ["head", "hhea", "hmtx", "maxp", "cmap", "glyf", "loca"] {
        if !t.contains_key(k) {
            return None;
        }
    }
    let head = t["head"].off;
    let upm = match b.u16(head + 18)? {
        0 => 1000,
        v => v,
    };
    let bbox_raw = [
        b.i16(head + 36)?,
        b.i16(head + 38)?,
        b.i16(head + 40)?,
        b.i16(head + 42)?,
    ];
    let long_loca = b.i16(head + 50)? == 1;
    let hhea = t["hhea"].off;
    let n_h = b.u16(hhea + 34)?;
    let num_glyphs = b.u16(t["maxp"].off + 4)?;
    let mut ascent = b.i16(hhea + 4)? as f64;
    let mut descent = b.i16(hhea + 6)? as f64;
    let mut cap_height = js_round(ascent * 0.7);
    let mut weight = 400;
    if let Some(os2) = t.get("OS/2") {
        let o = os2.off;
        let v = b.u16(o)?;
        weight = b.u16(o + 4)?;
        if os2.len >= 78 {
            ascent = b.i16(o + 68)? as f64;
            descent = b.i16(o + 70)? as f64;
        }
        if v >= 2 && os2.len >= 90 {
            cap_height = b.i16(o + 88)? as f64;
        }
    }
    let italic_angle = match t.get("post") {
        Some(p) => b.i32(p.off + 4)? as f64 / 65536.0,
        None => 0.0,
    };
    let cm = t["cmap"].off;
    let mut subs: Vec<(u16, u16, usize)> = Vec::new();
    for i in 0..b.u16(cm + 2)? as usize {
        subs.push((
            b.u16(cm + 4 + i * 8)?,
            b.u16(cm + 6 + i * 8)?,
            cm + b.u32(cm + 8 + i * 8)? as usize,
        ));
    }
    let fmt_at = |o: usize| b.u16(o);
    let mut pick = None;
    for s in &subs {
        if fmt_at(s.2)? == 12 && (s.0 == 3 || s.0 == 0) {
            pick = Some(s.2);
            break;
        }
    }
    if pick.is_none() {
        for s in &subs {
            if fmt_at(s.2)? == 4 && ((s.0 == 3 && s.1 == 1) || s.0 == 0) {
                pick = Some(s.2);
                break;
            }
        }
    }
    let pick = pick?;
    let fmt = b.u16(pick)?;
    let mut f = Ttf {
        name: String::new(),
        units_per_em: upm,
        bbox: [0; 4],
        ascent: 0,
        descent: 0,
        cap_height: 0,
        italic_angle,
        weight,
        num_glyphs,
        widths: Vec::new(),
        bytes: bytes.to_vec(),
        tables: t,
        cmap: Cmap { off: pick, fmt },
        long_loca,
        n_h,
    };
    let mut widths = Vec::with_capacity(224);
    for c in 32..=255u32 {
        let g = match win_to_uni(c) {
            0 => 0,
            u => f.cmap_lookup(u)?,
        };
        let i = (g as usize).min(n_h.saturating_sub(1) as usize);
        let adv = b.u16(f.t("hmtx").off + 4 * i)? as f64;
        widths.push(js_round(adv * 1000.0 / upm as f64) as i64);
    }
    let mut name = fallback_name.to_string();
    if let Some(nt) = f.tables.get("name").copied() {
        let o = nt.off;
        let cnt = b.u16(o + 2)? as usize;
        let so = o + b.u16(o + 4)? as usize;
        for i in 0..cnt {
            let r = o + 6 + i * 12;
            if b.u16(r + 6)? != 6 {
                continue;
            }
            let pid = b.u16(r)?;
            let len = b.u16(r + 8)? as usize;
            let off = so + b.u16(r + 10)? as usize;
            let raw = &bytes[off.min(bytes.len())..(off + len).min(bytes.len())];
            let s: String = if pid == 3 || pid == 0 {
                let mut s = String::new();
                for k in 0..len / 2 {
                    let c = Be(raw).u16(k * 2)?;
                    s.push(char::from_u32(c as u32).unwrap_or('\u{fffd}'));
                }
                s
            } else {
                raw.iter().map(|&c| c as char).collect()
            };
            if !s.is_empty() && s.chars().all(|c| ('\x21'..='\x7e').contains(&c)) {
                name = s;
                break;
            }
        }
    }
    let name: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(60)
        .collect();
    f.name = if name.is_empty() { "Font".into() } else { name };
    let k = |x: f64| js_round(x * 1000.0 / upm as f64) as i64;
    f.bbox = [
        k(bbox_raw[0] as f64),
        k(bbox_raw[1] as f64),
        k(bbox_raw[2] as f64),
        k(bbox_raw[3] as f64),
    ];
    f.ascent = k(ascent);
    f.descent = k(descent);
    f.cap_height = k(cap_height);
    f.widths = widths;
    Some(f)
}
