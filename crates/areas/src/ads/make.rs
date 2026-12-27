//! Making an ad picture (Node `pipeline/ads/make.ts`): the sizes, the fixed prompt (the customer's words go in quoted,
//! to be drawn exactly), the request kept with each picture, and fitting the generated picture to the final size.
//! Pictures are handled with the pure-Rust `image` crate.

use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage, imageops::FilterType};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::Cursor;

#[derive(Debug)]
pub struct Size {
    pub id: &'static str,
    pub label: &'static str,
    /// The size the model makes.
    pub model: (u32, u32),
    /// The final file.
    pub out: (u32, u32),
    /// The centred part kept (defaults to `out`).
    pub crop: Option<(u32, u32)>,
    pub keep: &'static str,
}
const KEEP_191: &str = "The top 110 px and bottom 110 px will be cut off: put every word, the logo and the main subject inside the middle 1536x804 band; the cut bands are plain background only.";
const KEEP_45: &str = "The top 128 px and bottom 128 px will be cut off: put every word, the logo and the main subject inside the middle 1024x1280 area; the cut bands are plain background only.";
pub const AD_SIZES: &[Size] = &[
    Size {
        id: "meta-1x1",
        label: "Meta 1:1",
        model: (1024, 1024),
        out: (1080, 1080),
        crop: Some((1024, 1024)),
        keep: "",
    },
    Size {
        id: "meta-4x5",
        label: "Meta 4:5",
        model: (1024, 1536),
        out: (1080, 1350),
        crop: Some((1024, 1280)),
        keep: KEEP_45,
    },
    Size {
        id: "meta-9x16",
        label: "Meta 9:16 (Stories, Reels)",
        model: (1024, 1536),
        out: (1080, 1920),
        crop: Some((864, 1536)),
        keep: "The left 80 px and right 80 px will be cut off, and the top 250 px and bottom 300 px sit under the app's buttons: put every word, the logo and the main subject inside the middle 864x986 area.",
    },
    Size {
        id: "li-1x1",
        label: "1:1",
        model: (1024, 1024),
        out: (1024, 1024),
        crop: None,
        keep: "",
    },
    Size {
        id: "li-4x5",
        label: "4:5",
        model: (1024, 1536),
        out: (1024, 1280),
        crop: None,
        keep: KEEP_45,
    },
    Size {
        id: "li-1.91",
        label: "1.91:1",
        model: (1536, 1024),
        out: (1536, 804),
        crop: None,
        keep: KEEP_191,
    },
    // Google's display sizes (creative sets): landscape 1.91:1 and portrait 4:5, cut like LinkedIn's.
    Size {
        id: "google-1.91",
        label: "Google 1.91:1",
        model: (1536, 1024),
        out: (1200, 628),
        crop: Some((1536, 804)),
        keep: KEEP_191,
    },
    Size {
        id: "google-4x5",
        label: "Google 4:5",
        model: (1024, 1536),
        out: (960, 1200),
        crop: Some((1024, 1280)),
        keep: KEEP_45,
    },
];
pub fn size(id: &str) -> Option<&'static Size> {
    AD_SIZES.iter().find(|s| s.id == id)
}
impl Size {
    pub fn gen_str(&self) -> String {
        format!("{}x{}", self.model.0, self.model.1)
    }
    pub fn kept(&self) -> (u32, u32) {
        self.crop.unwrap_or(self.out)
    }
    /// What a picture of this size costs through the gateway (square is priced higher).
    pub fn usd(&self) -> f64 {
        if self.model == (1024, 1024) {
            0.01
        } else {
            0.008
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Fonts {
    #[serde(default)]
    pub head: String,
    #[serde(default)]
    pub body: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct BrandLook {
    pub name: String,
    #[serde(default)]
    pub colors: Vec<String>,
    #[serde(default)]
    pub fonts: Fonts,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<String>,
}
#[derive(Debug, Clone)]
pub struct AdIn {
    pub company: String,
    pub size: &'static Size,
    pub headline: String,
    pub sub: Option<String>,
    pub cta: Option<String>,
    pub brief: String,
    pub brand: BrandLook,
    pub ref_key: Option<String>,
    /// The person chose "Add company name": stamped on the finished picture (`name_overlay`), never drawn by the AI.
    pub show_name: bool,
}

impl AdIn {
    /// As saved with a durable job (never a secret).
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({ "companyId": self.company, "size": self.size.id, "headline": self.headline, "sub": self.sub, "cta": self.cta,
            "brief": self.brief, "brand": self.brand, "refKey": self.ref_key, "showName": self.show_name })
    }
    pub fn from_json(v: &serde_json::Value) -> Option<Self> {
        let s = |k: &str| v[k].as_str().map(str::to_owned);
        Some(Self {
            company: s("companyId")?,
            size: size(v["size"].as_str()?)?,
            headline: s("headline").unwrap_or_default(),
            sub: s("sub"),
            cta: s("cta"),
            brief: s("brief").unwrap_or_default(),
            brand: serde_json::from_value(v["brand"].clone()).ok()?,
            ref_key: s("refKey"),
            show_name: v["showName"] == true,
        })
    }
}

/// Picture files for a company live under ads/<company>/.
pub fn ad_prefix(company: &str) -> String {
    format!(
        "ads/{}/",
        company
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect::<String>()
    )
}

/// What a chat's picture is asked to be; the brief starts with one of these. a cartoon was asked for as "one finished LinkedIn sponsored-content ad image" with a headline and a button, so the
/// cartoon system would get ads. The prompt now opens with the kind and its look.
pub const CARTOON_LEAD: &str = "A cartoon: clean line art, flat colors, expressive characters, one clear joke or moment; one panel, or the panels the brief describes.";
pub const SLIDE_LEAD: &str = "One carousel slide: a bold, readable layout with lots of space.";
pub const SOCIAL_LEAD: &str = "A social media image that stops the scroll.";
pub const EXPLAINER_LEAD: &str =
    "An illustrated explainer scene: flat illustration, simple shapes, one idea.";

/// The kind of picture a brief asks for and how it should look; None for an ad.
fn picture_kind(brief: &str) -> Option<(&'static str, &'static str)> {
    let b = brief.trim_start();
    if b.starts_with(CARTOON_LEAD) {
        Some((
            "cartoon",
            "Drawn like a magazine or comic-strip cartoon, not an ad: no buttons, no stock-photo look. Any words are short captions or speech.",
        ))
    } else if b.starts_with(SLIDE_LEAD) {
        Some((
            "carousel slide",
            "Clean editorial layout, high contrast, readable on a phone, generous margins.",
        ))
    } else if b.starts_with(SOCIAL_LEAD) {
        Some((
            "social media image",
            "Polished, modern B2B, readable on a phone, generous margins.",
        ))
    } else if b.starts_with(EXPLAINER_LEAD) {
        Some((
            "illustrated explainer picture",
            "Flat illustration, simple shapes, readable on a phone, not an ad: no buttons.",
        ))
    } else {
        None
    }
}

/// The fixed prompt. Never typed by the customer; their words go in as quoted text to draw exactly.
pub fn ad_prompt(a: &AdIn, has_ref: bool, n: usize) -> String {
    let kind = picture_kind(&a.brief);
    let s = a.size;
    let words: Vec<String> = [Some(&a.headline), a.sub.as_ref(), a.cta.as_ref()]
        .into_iter()
        .flatten()
        .map(|w| w.trim().to_owned())
        .filter(|w| !w.is_empty())
        .collect();
    let cta = a.cta.as_ref().filter(|c| !c.is_empty());
    let lines = [
        match kind {
            Some((what, _)) => format!(
                "Design one finished {what} for {}, {} by {} pixels.",
                a.brand.name, s.model.0, s.model.1
            ),
            None => format!(
                "Design one finished {} ad image for {}, {} by {} pixels.",
                if s.id.starts_with("meta") {
                    "Facebook and Instagram feed"
                } else if s.id.starts_with("google") {
                    "Google display"
                } else {
                    "LinkedIn sponsored-content"
                },
                a.brand.name,
                s.model.0,
                s.model.1
            ),
        },
        if has_ref {
            "Image 1 is another company's ad, given only as a reference for composition, hierarchy and feel. Do NOT copy its words, logo, brand name, people, product or colors. Make something clearly original for this brand.".into()
        } else {
            String::new()
        },
        format!("What {} is about: {}", if kind.is_some() { "it" } else { "the ad" }, a.brief),
        if words.is_empty() {
            "No words at all in the image.".into()
        } else {
            format!(
                "Draw exactly these words, spelled exactly as given, and no other words: {}. {}{}",
                words.iter().map(|w| format!("\"{w}\"")).collect::<Vec<_>>().join(", "),
                match kind {
                    Some(("cartoon", _)) => "They are the cartoon's caption or speech, hand-lettered.",
                    _ => "The first is the headline (largest).",
                },
                cta.filter(|_| !matches!(kind, Some(("cartoon", _)))).map(|c| format!(" \"{c}\" sits on a button or pill.")).unwrap_or_default()
            )
        },
        if a.brand.colors.is_empty() { String::new() } else { format!("Use only the brand's colors: {}, plus white and near-black.", a.brand.colors.join(", ")) },
        format!(
            "Type: {} for the headline, {} for the rest.",
            if a.brand.fonts.head.is_empty() { "a clean geometric sans" } else { &a.brand.fonts.head },
            if a.brand.fonts.body.is_empty() { "the same family" } else { &a.brand.fonts.body }
        ),
        a.brand.tone.as_ref().filter(|t| !t.is_empty()).map(|t| format!("Brand feel: {t}.")).unwrap_or_default(),
        match kind {
            Some((_, look)) => format!("Don't draw the brand name or any logo. {look} No fake UI text, no lorem ipsum, no watermarks."),
            None => "Don't draw the brand name or any logo. Polished, modern B2B, high contrast, readable on a phone, generous margins. No fake UI text, no lorem ipsum, no watermarks.".into(),
        },
        if a.show_name { "Keep the top-left corner plain: the brand name is added there afterwards.".into() } else { String::new() },
        s.keep.into(),
        if n > 0 { format!("This is version {}: try a clearly different composition from the obvious one.", n + 1) } else { String::new() },
    ];
    lines
        .into_iter()
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

pub const IMAGE_ENDPOINT: &str = "reapi.image-gen.gpt-image-2-5";
pub const IMAGE_MODEL: &str = "gpt-image-2.5-sunburst-official";

/// The exact request a picture is made from (kept with the creative, so it can be made again or remixed).
pub fn ad_request(a: &AdIn, ref_url: Option<&str>, n: usize) -> Value {
    let mut r = json!({ "endpoint": IMAGE_ENDPOINT, "model": IMAGE_MODEL, "quality": "medium", "size": a.size.gen_str(), "prompt": ad_prompt(a, ref_url.is_some(), n) });
    if let Some(u) = ref_url {
        r["image_urls"] = json!([u]);
    }
    r
}

pub fn decode(bytes: &[u8]) -> Result<DynamicImage, String> {
    image::load_from_memory(bytes).map_err(|_| "The picture couldn't be read".to_owned())
}
fn encode(img: &DynamicImage, format: ImageFormat) -> Result<Vec<u8>, String> {
    let mut out = Cursor::new(Vec::new());
    match format {
        ImageFormat::Jpeg => DynamicImage::ImageRgb8(img.to_rgb8()).write_to(&mut out, format),
        _ => img.write_to(&mut out, format),
    }
    .map_err(|e| format!("The picture couldn't be saved ({e})"))?;
    Ok(out.into_inner())
}
pub fn jpeg(img: &DynamicImage) -> Result<Vec<u8>, String> {
    encode(img, ImageFormat::Jpeg)
}
pub fn png(img: &DynamicImage) -> Result<Vec<u8>, String> {
    encode(img, ImageFormat::Png)
}

/// Keep the centred crop of a generated picture and scale it to the size's final file (Meta's are 1080 wide).
pub fn fit_to(bytes: &[u8], s: &Size) -> Result<Vec<u8>, String> {
    let img = decode(bytes)?;
    let (w, h) = s.kept();
    let left = ((img.width() as f64 - w as f64) / 2.).round().max(0.) as u32;
    let top = ((img.height() as f64 - h as f64) / 2.).round().max(0.) as u32;
    let cut = img.crop_imm(left, top, w.min(img.width()), h.min(img.height()));
    let out = if s.out != (w, h) {
        cut.resize_exact(s.out.0, s.out.1, FilterType::Lanczos3)
    } else {
        cut
    };
    jpeg(&out)
}

fn hex(c: &str) -> Rgb<u8> {
    let h = c.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0);
    if h.len() == 6 {
        Rgb([p(0), p(2), p(4)])
    } else {
        Rgb([0x3b, 0x5b, 0xdb])
    }
}

/// Without the gateway: a plain brand card per version so the flow can be shown (a band where the words go). Node
/// draws the headline in the band; drawing text needs a font renderer, so the stand-in shows the band only.
pub fn stand_in(a: &AdIn, n: usize, reference: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let (w, h) = a.size.out;
    let colors = &a.brand.colors;
    let c = colors
        .get(n % colors.len().max(1))
        .map_or(Rgb([0x3b, 0x5b, 0xdb]), |c| hex(c));
    let mut img = match reference.and_then(|r| decode(r).ok()) {
        Some(r) => r
            .resize_to_fill(w, h, FilterType::Triangle)
            .huerotate((n * 40) as i32)
            .to_rgb8(),
        None => RgbImage::from_pixel(w, h, c),
    };
    let top = (h as f64 * 0.62) as u32;
    for y in top..h {
        for x in 0..w {
            let p = img.get_pixel_mut(x, y);
            for i in 0..3 {
                p[i] = ((p[i] as f64) * 0.08 + (c[i] as f64) * 0.92).round() as u8;
            }
        }
    }
    jpeg(&DynamicImage::ImageRgb8(img))
}

/// For an edit: the generated-size picture rebuilt from the final one (scaled back and padded with white) so the
/// marked box lines up, and the mask (opaque everywhere, transparent where the change goes).
pub fn edit_inputs(
    final_bytes: &[u8],
    s: &Size,
    box_px: (u32, u32, u32, u32),
) -> Result<(Vec<u8>, Vec<u8>), String> {
    let (gw, gh) = s.model;
    let (cw, ch) = s.kept();
    let left = ((gw as f64 - cw as f64) / 2.).round() as i64;
    let top = ((gh as f64 - ch as f64) / 2.).round() as i64;
    let inner = decode(final_bytes)?
        .resize_exact(cw, ch, FilterType::Triangle)
        .to_rgb8();
    let mut model = RgbImage::from_pixel(gw, gh, Rgb([255, 255, 255]));
    image::imageops::overlay(&mut model, &inner, left, top);
    let mut mask = RgbaImage::from_pixel(gw, gh, Rgba([0, 0, 0, 255]));
    let (bx, by, bw, bh) = box_px;
    for y in by..(by + bh).min(gh) {
        for x in bx..(bx + bw).min(gw) {
            mask.put_pixel(x, y, Rgba([0, 0, 0, 0]));
        }
    }
    Ok((
        png(&DynamicImage::ImageRgb8(model))?,
        png(&DynamicImage::ImageRgba8(mask))?,
    ))
}

/// No live data: show where an edit would go (the marked area lightened and outlined in blue) on the parent.
pub fn outline(final_bytes: &[u8], s: &Size, b: (f64, f64, f64, f64)) -> Result<Vec<u8>, String> {
    let (fw, fh) = s.out;
    let mut img = decode(final_bytes)?
        .resize_exact(fw, fh, FilterType::Triangle)
        .to_rgb8();
    let (x0, y0) = ((b.0 * fw as f64) as i64, (b.1 * fh as f64) as i64);
    let (x1, y1) = (x0 + (b.2 * fw as f64) as i64, y0 + (b.3 * fh as f64) as i64);
    for y in (y0 - 3).max(0)..(y1 + 3).min(fh as i64) {
        for x in (x0 - 3).max(0)..(x1 + 3).min(fw as i64) {
            let edge = (x - x0).abs() < 3
                || (x - x1).abs() < 3
                || (y - y0).abs() < 3
                || (y - y1).abs() < 3;
            let p = img.get_pixel_mut(x as u32, y as u32);
            if edge {
                *p = Rgb([0x2f, 0x6b, 0xff]);
            } else if x > x0 && x < x1 && y > y0 && y < y1 {
                for i in 0..3 {
                    p[i] = ((p[i] as f64) * 0.65 + 255. * 0.35).round() as u8;
                }
            }
        }
    }
    jpeg(&DynamicImage::ImageRgb8(img))
}

const NAME_FONT: &[u8] = include_bytes!("../../../lp_render/fonts/Geist-SemiBold.ttf");

fn luma(c: Rgb<u8>) -> f32 {
    0.299 * c[0] as f32 + 0.587 * c[1] as f32 + 0.114 * c[2] as f32
}

/// "Add company name": the name stamped small in the top-left corner of a finished picture, on a white pill, in the
/// brand's first colour when it reads on white (else near-black). Real lettering, so it's always spelled right.
pub fn name_overlay(bytes: &[u8], name: &str, colors: &[String]) -> Result<Vec<u8>, String> {
    use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Ok(bytes.to_vec());
    }
    let mut img = decode(bytes)?.to_rgb8();
    let (w, h) = img.dimensions();
    let font = FontRef::try_from_slice(NAME_FONT)
        .map_err(|_| "The lettering couldn't be loaded".to_owned())?;
    let short = w.min(h) as f32;
    let layout = |px: f32| {
        let f = font.as_scaled(PxScale::from(px));
        let (mut x, mut prev, mut out) = (0f32, None, vec![]);
        for c in name.chars() {
            let id = f.glyph_id(c);
            if let Some(p) = prev {
                x += f.kern(p, id);
            }
            out.push(id.with_scale_and_position(px, point(x, f.ascent())));
            x += f.h_advance(id);
            prev = Some(id);
        }
        (out, x, f.ascent() - f.descent())
    };
    let mut px = (short * 0.034).max(14.);
    let (mut glyphs, mut tw, mut th) = layout(px);
    let widest = w as f32 * 0.6;
    if tw > widest {
        px *= widest / tw;
        (glyphs, tw, th) = layout(px);
    }
    let (pad_x, pad_y, margin) = (px * 0.7, px * 0.38, short * 0.04);
    let (bx, by) = (margin, margin);
    let (bw, bh) = (tw + 2. * pad_x, th + 2. * pad_y);
    let r = bh / 2.;
    let ink = colors
        .first()
        .map(|c| hex(c))
        .filter(|c| luma(*c) < 140.)
        .unwrap_or(Rgb([0x11, 0x11, 0x11]));
    let blend = |p: &mut Rgb<u8>, c: Rgb<u8>, a: f32| {
        for i in 0..3 {
            p[i] = (p[i] as f32 * (1. - a) + c[i] as f32 * a).round() as u8;
        }
    };
    for y in by.floor() as u32..((by + bh).ceil() as u32).min(h) {
        for x in bx.floor() as u32..((bx + bw).ceil() as u32).min(w) {
            let (fx, fy) = (x as f32 + 0.5 - bx, y as f32 + 0.5 - by);
            let cx = fx.clamp(r, bw - r);
            let d = ((fx - cx).powi(2) + (fy - r).powi(2)).sqrt();
            let a = (r - d + 0.5).clamp(0., 1.) * 0.92;
            if a > 0. {
                blend(img.get_pixel_mut(x, y), Rgb([255, 255, 255]), a);
            }
        }
    }
    let (ox, oy) = (bx + pad_x, by + pad_y);
    for g in glyphs {
        if let Some(o) = font.outline_glyph(g) {
            let b = o.px_bounds();
            o.draw(|gx, gy, cov| {
                let (x, y) = (
                    (ox + b.min.x) as i64 + gx as i64,
                    (oy + b.min.y) as i64 + gy as i64,
                );
                if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
                    blend(
                        img.get_pixel_mut(x as u32, y as u32),
                        ink,
                        cov.clamp(0., 1.),
                    );
                }
            });
        }
    }
    jpeg(&DynamicImage::ImageRgb8(img))
}

#[cfg(test)]
mod name_tests {
    use super::*;

    #[test]
    fn name_is_stamped_top_left_only() {
        let base = jpeg(&DynamicImage::ImageRgb8(RgbImage::from_pixel(
            1080,
            1350,
            Rgb([20, 40, 160]),
        )))
        .expect("jpeg");
        let out =
            decode(&name_overlay(&base, "  Fernway  ", &["#0B3D2E".into()]).expect("overlay"))
                .expect("decode")
                .to_rgb8();
        assert_eq!(out.dimensions(), (1080, 1350));
        // The pill is white-ish near the top-left; the opposite corner is untouched.
        let pill = out.get_pixel(1080 * 4 / 100 + 20, 1080 * 4 / 100 + 6);
        assert!(luma(*pill) > 200., "{pill:?}");
        let far = out.get_pixel(1000, 1300);
        assert!(luma(*far) < 80., "{far:?}");
        // Some dark lettering inside the pill.
        let inked = (40..400)
            .flat_map(|x| (40..110).map(move |y| (x, y)))
            .any(|(x, y)| luma(*out.get_pixel(x, y)) < 90.);
        assert!(inked);
        assert_eq!(name_overlay(&base, "   ", &[]).expect("blank"), base);
    }

    /// A cartoon from the chat was asked for as a "LinkedIn sponsored-content ad image" with a button.
    #[test]
    fn a_cartoon_is_asked_for_as_a_cartoon_not_an_ad() {
        let a = |brief: String, cta: Option<String>| AdIn {
            company: "c".into(),
            size: size("li-1x1").or_else(|| size("meta-4x5")).expect("size"),
            headline: "Just one marketer".into(),
            sub: None,
            cta,
            brief,
            brand: BrandLook {
                name: "Fernway".into(),
                ..Default::default()
            },
            ref_key: None,
            show_name: false,
        };
        let p = ad_prompt(
            &a(
                format!("{CARTOON_LEAD} Four panels: the job ad grows."),
                None,
            ),
            false,
            0,
        );
        assert!(
            p.starts_with("Design one finished cartoon for Fernway"),
            "{p}"
        );
        assert!(
            !p.contains("ad image")
                && !p.contains("sponsored")
                && !p.contains("sits on a button")
                && !p.contains("headline (largest)"),
            "{p}"
        );
        assert!(p.contains("caption or speech, hand-lettered"), "{p}");
        assert!(p.contains("comic-strip cartoon, not an ad"), "{p}");
        // An ad stays an ad.
        let ad = ad_prompt(
            &a("Our open-source launch".into(), Some("Download".into())),
            false,
            0,
        );
        assert!(
            ad.contains("ad image") && ad.contains("sits on a button"),
            "{ad}"
        );
    }

    #[test]
    fn prompt_never_asks_for_the_name() {
        let a = AdIn {
            company: "c".into(),
            size: size("meta-4x5").expect("size"),
            headline: String::new(),
            sub: None,
            cta: None,
            brief: "b".into(),
            brand: BrandLook {
                name: "Fernway".into(),
                ..Default::default()
            },
            ref_key: None,
            show_name: true,
        };
        let p = ad_prompt(&a, false, 0);
        assert!(p.contains("No words at all in the image.\n"));
        assert!(p.contains("Don't draw the brand name"));
        assert!(p.contains("top-left corner plain"));
        assert!(
            !ad_prompt(
                &AdIn {
                    show_name: false,
                    ..a
                },
                false,
                0
            )
            .contains("top-left")
        );
    }
}
