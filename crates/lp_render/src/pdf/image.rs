//! Pictures for the ebook PDF (Node `pipeline/abm-lp/pdf-image.ts`): the brand logo on the cover. JPEG goes in as it
//! is (DCTDecode); PNG is unpacked (8- or 16-bit, gray / RGB / palette, with or without alpha; not interlaced) into RGB
//! plus an alpha mask, both deflated. Anything else (SVG, WebP, interlaced PNG, CMYK JPEG) gives `None` and the cover
//! shows the brand name instead.

use super::font::Be;
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use std::io::{Read, Write};

/// An image XObject's dictionary entries and data, and its alpha mask.
#[derive(Clone, Debug, PartialEq)]
pub struct PdfImage {
    pub w: u32,
    pub h: u32,
    pub dict: String,
    pub data: Vec<u8>,
    pub smask: Option<(String, Vec<u8>)>,
}

/// zlib deflate at Node's default level (6).
pub fn deflate(b: &[u8]) -> Vec<u8> {
    let mut e = ZlibEncoder::new(Vec::new(), Compression::new(6));
    let _ = e.write_all(b);
    e.finish().unwrap_or_default()
}

fn inflate(b: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    ZlibDecoder::new(b).read_to_end(&mut out).ok()?;
    Some(out)
}

fn jpeg(b: &[u8]) -> Option<PdfImage> {
    let r = Be(b);
    let mut p = 2usize;
    while p + 9 < b.len() {
        if b[p] != 0xff {
            p += 1;
            continue;
        }
        let m = b[p + 1];
        let len = r.u16(p + 2)? as usize;
        if (0xc0..=0xcf).contains(&m) && ![0xc4, 0xc8, 0xcc].contains(&m) {
            let h = r.u16(p + 5)? as u32;
            let w = r.u16(p + 7)? as u32;
            let comps = b[p + 9];
            if comps != 1 && comps != 3 {
                return None;
            }
            let cs = if comps == 1 {
                "DeviceGray"
            } else {
                "DeviceRGB"
            };
            return Some(PdfImage {
                w,
                h,
                data: b.to_vec(),
                dict: format!(
                    "/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /{cs} /BitsPerComponent 8 /Filter /DCTDecode"
                ),
                smask: None,
            });
        }
        p += 2 + len;
    }
    None
}

fn png(b: &[u8]) -> Option<PdfImage> {
    let r = Be(b);
    let mut p = 8usize;
    let (mut w, mut h, mut depth, mut ty, mut interlace) = (0u32, 0u32, 0u8, 0u8, 0u8);
    let (mut plte, mut trns): (Option<&[u8]>, Option<&[u8]>) = (None, None);
    let mut idat: Vec<u8> = Vec::new();
    while p + 8 <= b.len() {
        let len = r.u32(p)? as usize;
        let t = &b[p + 4..p + 8];
        let d = &b[(p + 8).min(b.len())..(p + 8 + len).min(b.len())];
        match t {
            b"IHDR" => {
                let dr = Be(d);
                w = dr.u32(0)?;
                h = dr.u32(4)?;
                depth = dr.u8(8)?;
                ty = dr.u8(9)?;
                interlace = dr.u8(12)?;
            }
            b"PLTE" => plte = Some(d),
            b"tRNS" => trns = Some(d),
            b"IDAT" => idat.extend_from_slice(d),
            b"IEND" => break,
            _ => {}
        }
        p += 12 + len;
    }
    if w == 0
        || h == 0
        || interlace != 0
        || (w as u64) * (h as u64) > 4_000_000
        || ![8, 16].contains(&depth)
        || (ty == 3 && depth != 8)
    {
        return None;
    }
    let chans: usize = match ty {
        0 | 3 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => return None,
    };
    let (w, h) = (w as usize, h as usize);
    let bpp = chans * (depth as usize / 8);
    let stride = w * bpp;
    let raw = inflate(&idat)?;
    let mut px = vec![0u8; h * stride];
    for y in 0..h {
        let f = raw.get(y * (stride + 1)).copied();
        let src_start = (y * (stride + 1) + 1).min(raw.len());
        let src = &raw[src_start..((y + 1) * (stride + 1)).min(raw.len())];
        for i in 0..stride {
            let a = if i >= bpp {
                px[y * stride + i - bpp] as i32
            } else {
                0
            };
            let u = if y > 0 {
                px[(y - 1) * stride + i] as i32
            } else {
                0
            };
            let c = if y > 0 && i >= bpp {
                px[(y - 1) * stride + i - bpp] as i32
            } else {
                0
            };
            // A missing byte is NaN in Node, written as 0.
            let v = match src.get(i) {
                None => 0,
                Some(&s) => {
                    let s = s as i32;
                    match f {
                        Some(1) => s + a,
                        Some(2) => s + u,
                        Some(3) => s + ((a + u) >> 1),
                        Some(4) => {
                            let pp = a + u - c;
                            let (pa, pb, pc) = ((pp - a).abs(), (pp - u).abs(), (pp - c).abs());
                            s + if pa <= pb && pa <= pc {
                                a
                            } else if pb <= pc {
                                u
                            } else {
                                c
                            }
                        }
                        _ => s,
                    }
                }
            };
            px[y * stride + i] = (v & 0xff) as u8;
        }
    }
    let n = w * h;
    let mut rgb = vec![0u8; n * 3];
    let mut alpha = vec![255u8; n];
    let mut has_alpha = false;
    let step = depth as usize / 8;
    let at = |i: usize, ch: usize| px[i * bpp + ch * step];
    for i in 0..n {
        let (rr, g, bl, al);
        if ty == 3 {
            let k = px[i] as usize;
            let pl = |j: usize| plte.and_then(|p| p.get(j).copied()).unwrap_or(0);
            rr = pl(k * 3);
            g = pl(k * 3 + 1);
            bl = pl(k * 3 + 2);
            al = match trns {
                Some(t) if k < t.len() => t[k],
                _ => 255,
            };
        } else if ty == 0 || ty == 4 {
            rr = at(i, 0);
            g = rr;
            bl = rr;
            al = if ty == 4 { at(i, 1) } else { 255 };
        } else {
            rr = at(i, 0);
            g = at(i, 1);
            bl = at(i, 2);
            al = if ty == 6 { at(i, 3) } else { 255 };
        }
        rgb[i * 3] = rr;
        rgb[i * 3 + 1] = g;
        rgb[i * 3 + 2] = bl;
        alpha[i] = al;
        if al < 255 {
            has_alpha = true;
        }
    }
    let dict = |cs: &str| {
        format!(
            "/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /{cs} /BitsPerComponent 8 /Filter /FlateDecode"
        )
    };
    Some(PdfImage {
        w: w as u32,
        h: h as u32,
        data: deflate(&rgb),
        dict: dict("DeviceRGB"),
        smask: has_alpha.then(|| (dict("DeviceGray"), deflate(&alpha))),
    })
}

/// A picture the PDF can hold, or `None` (Node `pdfImage`).
pub fn pdf_image(bytes: Option<&[u8]>) -> Option<PdfImage> {
    let b = bytes?;
    if b.len() < 16 {
        return None;
    }
    if b[0] == 0xff && b[1] == 0xd8 {
        return jpeg(b);
    }
    if Be(b).u32(0)? == 0x8950_4e47 {
        return png(b);
    }
    None
}
