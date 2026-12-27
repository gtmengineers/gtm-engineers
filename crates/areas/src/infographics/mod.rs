//! Infographics, all AI-made (Node `pipeline/infographics/`). Two job kinds the screen polls: `engine` (make from a
//! post, pasted text or an idea in a look; edit in plain words; a sample of a new look) and `illustrate` (our drawing of
//! each slide, redrawn by the image model). Every picture is checked before anyone sees it: the words are read back
//! by an AI that can see, the colors are measured against the brand's, and the brand look is judged; one retry with
//! what went wrong.
//!
//! Differences from Node: the spelling check (Tesseract reading the letters as drawn) has no reader on this server, so
//! the words check is the AI's read-back alone; and look examples go to the model as the WebP files they are.

pub mod checks;
pub mod design;
pub mod engine;
pub mod illustrate;
pub mod maker;

use crate::write::Ai;
use gtm_engine::ledger::Credits;
use image::{DynamicImage, Rgba, RgbaImage, imageops::FilterType};
use serde_json::Value;
use sqlx::PgPool;
use std::sync::Arc;

/// Safe for a storage key: letters, digits, `_` and `-`, 40 at most.
pub fn safe(s: &str) -> String {
    let out: String = s
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(40)
        .collect();
    if out.is_empty() { "x".into() } else { out }
}
pub fn company_prefix(company: &str) -> String {
    format!("infographics/{}/", safe(company))
}

/// An AI-made picture of this company (a style reference, a slide to post). Other companies' keys: None.
pub async fn read_company_image(
    files: &gtm_files::Store,
    company: &str,
    key: &str,
) -> Option<Vec<u8>> {
    if !key.starts_with(&company_prefix(company)) {
        return None;
    }
    files.read(key).await
}

/// The brand guidelines (Brand page): the core of every request and of the brand check.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Brand {
    pub name: String,
    pub colors: Vec<String>,
    pub head: String,
    pub body: String,
    pub style: String,
    pub tone: String,
    pub dos: Vec<String>,
    pub donts: Vec<String>,
}
impl Brand {
    /// From the JSON shape the vectors use (`fonts: {head, body}`).
    pub fn from_json(v: &Value) -> Self {
        let list = |k: &str| {
            v[k].as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect()
        };
        let s = |v: &Value| v.as_str().unwrap_or("").to_owned();
        Self {
            name: s(&v["name"]),
            colors: list("colors"),
            head: s(&v["fonts"]["head"]),
            body: s(&v["fonts"]["body"]),
            style: s(&v["style"]),
            tone: s(&v["tone"]),
            dos: list("dos"),
            donts: list("donts"),
        }
    }
}

/// Everything the jobs need from outside.
#[derive(Clone)]
pub struct Ig {
    pub db: PgPool,
    pub files: gtm_files::Store,
    pub ai: Arc<dyn Ai>,
    pub maker: Arc<maker::Maker>,
    pub credits: Credits,
    /// Where our looks' example pictures are (`public/infographics/looks`).
    pub looks_dir: std::path::PathBuf,
}
impl Ig {
    pub fn from_env(db: PgPool) -> Self {
        let credits = std::env::var("CREDIT_USD")
            .ok()
            .and_then(|v| v.parse().ok())
            .and_then(|v| Credits::new(v).ok())
            .unwrap_or_default();
        let files = gtm_files::Store::from_env();
        Self {
            maker: Arc::new(maker::Maker::from_env(files.clone())),
            files,
            db,
            ai: Arc::new(crate::write::ServerAi::from_env()),
            credits,
            looks_dir: std::env::current_dir()
                .unwrap_or_default()
                .join("public/infographics/looks"),
        }
    }
}

/// The picture's size: the image API draws square until 4:5 is priced.
pub const SIZE: (u32, u32) = (1080, 1080);

/// The model's picture, cut to the final size (cover, centred), as PNG.
pub fn fit(raw: &[u8]) -> Result<Vec<u8>, String> {
    let img =
        image::load_from_memory(raw).map_err(|_| "The picture couldn't be read".to_owned())?;
    crate::ads::make::png(&img.resize_to_fill(SIZE.0, SIZE.1, FilterType::Lanczos3))
}

/// A carousel as a PDF: one page per slide, each a JPEG filling the page (Node `lib/pdf.ts`, byte for byte).
pub fn pdf_from_jpegs(jpegs: &[Vec<u8>], w: u32, h: u32) -> Vec<u8> {
    let mut out: Vec<u8> = vec![];
    let mut offsets = vec![0usize; 3 + jpegs.len() * 3];
    fn obj(out: &mut Vec<u8>, offsets: &mut [usize], n: usize, body: &[&[u8]]) {
        offsets[n] = out.len();
        out.extend_from_slice(format!("{n} 0 obj\n").as_bytes());
        for b in body {
            out.extend_from_slice(b);
        }
        out.extend_from_slice(b"\nendobj\n");
    }
    let n = jpegs.len();
    let page_id = |i: usize| 3 + i * 3;
    // The header's high bytes, as TextEncoder writes "\xE2\xE3\xCF\xD3" (each a two-byte UTF-8 letter).
    out.extend_from_slice("%PDF-1.4\n%\u{e2}\u{e3}\u{cf}\u{d3}\n".as_bytes());
    obj(
        &mut out,
        &mut offsets,
        1,
        &[b"<< /Type /Catalog /Pages 2 0 R >>"],
    );
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", page_id(i))).collect();
    obj(
        &mut out,
        &mut offsets,
        2,
        &[format!("<< /Type /Pages /Count {n} /Kids [{}] >>", kids.join(" ")).as_bytes()],
    );
    for (i, jpg) in jpegs.iter().enumerate() {
        let p = page_id(i);
        let draw = format!("q {w} 0 0 {h} 0 0 cm /Im0 Do Q");
        obj(&mut out, &mut offsets, p, &[format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << /XObject << /Im0 {} 0 R >> >> /Contents {} 0 R >>",
            p + 2,
            p + 1
        )
        .as_bytes()]);
        obj(
            &mut out,
            &mut offsets,
            p + 1,
            &[format!("<< /Length {} >>\nstream\n{draw}\nendstream", draw.len()).as_bytes()],
        );
        let head = format!(
            "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            jpg.len()
        );
        obj(
            &mut out,
            &mut offsets,
            p + 2,
            &[head.as_bytes(), jpg, b"\nendstream"],
        );
    }
    let total = 3 + n * 3;
    let xref = out.len();
    let mut x = format!("xref\n0 {total}\n0000000000 65535 f \n");
    for o in offsets.iter().skip(1).take(total - 1) {
        x.push_str(&format!("{o:010} 00000 n \n"));
    }
    out.extend_from_slice(x.as_bytes());
    out.extend_from_slice(
        format!("trailer\n<< /Size {total} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

/// The company's logo: the uploaded one (Company › Brand), else the one read from their site.
pub async fn brand_logo(ig: &Ig, company: &str) -> Option<Vec<u8>> {
    let doc: Value =
        sqlx::query_scalar("select doc from company_state where company_id = $1 and key = 'gtm'")
            .bind(company)
            .fetch_optional(&ig.db)
            .await
            .ok()
            .flatten()?;
    let b = &doc["creatives"]["brand"];
    if let Some(f) = b["logoFile"].as_str().filter(|f| !f.is_empty())
        && let Some(bytes) = ig.files.read(f).await
    {
        return Some(bytes);
    }
    let u = b["logoUrl"]
        .as_str()
        .filter(|u| u.starts_with("https://"))?;
    // The brand's logo link: public addresses only, every redirect checked.
    let (p, bytes) = crate::site::safe_fetch::get_bytes(
        u,
        &[],
        std::time::Duration::from_secs(8),
        10 * 1024 * 1024,
    )
    .await
    .ok()?;
    (200..300).contains(&p.status).then_some(bytes)
}

/// The logo small in the top-right corner, on a white rounded chip so it reads on any background.
pub fn with_logo(img: &[u8], logo: &[u8]) -> Result<Vec<u8>, String> {
    let base = image::load_from_memory(img).map_err(|e| e.to_string())?;
    let mark = image::load_from_memory(logo).map_err(|e| e.to_string())?;
    let w = base.width() as f64;
    let ratio = (mark.width().max(1) as f64 / mark.height().max(1) as f64).clamp(1., 4.);
    let pad = (w * 0.035).round();
    let ih = (w * if ratio > 1.6 { 0.045 } else { 0.075 }).round();
    let iw = (ih * ratio).round().min((w * 0.22).round());
    let px = (ih * 0.4).round();
    let (bw, bh) = (iw + px * 2., ih + px * 2.);
    let mut out = base.to_rgba8();
    let (left, top) = (w - pad - bw, pad);
    let r = (bh * 0.25).round();
    for y in 0..bh as i64 {
        for x in 0..bw as i64 {
            let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
            let cx = fx.clamp(r, bw - r);
            let cy = fy.clamp(r, bh - r);
            if (fx - cx).powi(2) + (fy - cy).powi(2) > r * r {
                continue;
            }
            let (ox, oy) = (left as i64 + x, top as i64 + y);
            if ox < 0 || oy < 0 || ox >= out.width() as i64 || oy >= out.height() as i64 {
                continue;
            }
            let p = out.get_pixel_mut(ox as u32, oy as u32);
            for i in 0..3 {
                p[i] = (p[i] as f64 * 0.06 + 255. * 0.94).round() as u8;
            }
        }
    }
    // Contain: the logo scaled to fit iw × ih, centred on a clear box.
    let scaled = mark
        .resize(iw as u32, ih as u32, FilterType::Lanczos3)
        .to_rgba8();
    let mut boxed = RgbaImage::from_pixel(iw as u32, ih as u32, Rgba([255, 255, 255, 0]));
    image::imageops::overlay(
        &mut boxed,
        &scaled,
        ((iw as i64 - scaled.width() as i64) / 2).max(0),
        ((ih as i64 - scaled.height() as i64) / 2).max(0),
    );
    image::imageops::overlay(&mut out, &boxed, (left + px) as i64, (top + px) as i64);
    crate::ads::make::png(&DynamicImage::ImageRgba8(out))
}
