//! The ebook PDF, written directly (Node `pipeline/abm-lp/pdf.ts`): no headless Chrome and no PDF library. Brand
//! Google fonts (else the bundled Geist, OFL) are embedded as subset TrueType; the cover and body pages follow the
//! reader's look. Pure: fetching a brand's fonts and logo is the caller's (see [`pdf_assets`], which takes the
//! loaders; Node's loaders refuse private hosts, see [`fetch_allowed`]).

pub mod font;
pub mod image;

use font::{Ttf, js_round, parse_ttf, to_win_ansi};
use image::{PdfImage, deflate, pdf_image};
use serde_json::Value;
use std::collections::BTreeSet;
use std::future::Future;
use std::sync::{Arc, OnceLock};

/// Bump when the PDF's look changes: published editions are rebuilt once with the new look.
pub const PDF_LOOK: u32 = 2;

/// One drawing block (Node `PdfBlock`).
#[derive(Clone, Debug, PartialEq)]
pub enum PdfBlock {
    H {
        text: String,
        kicker: Option<String>,
    },
    P {
        text: String,
    },
    Ul {
        items: Vec<String>,
        check: bool,
    },
    /// `(value, label)` pairs.
    Stats {
        stats: Vec<(String, String)>,
    },
    Quote {
        text: String,
        who: Option<String>,
    },
    Gap,
    Panel {
        on: bool,
    },
}

/// The three faces a PDF uses.
#[derive(Clone, Debug)]
pub struct PdfFonts {
    pub body: Arc<Ttf>,
    pub semi: Arc<Ttf>,
    pub head: Arc<Ttf>,
}

/// What a PDF says (Node `PdfDoc`). `brand` "" = none; `year` None = this year.
#[derive(Clone, Debug, Default)]
pub struct PdfDoc {
    pub title: String,
    pub subtitle: Option<String>,
    pub edition: String,
    pub brand: String,
    pub meta: Option<String>,
    pub accent: String,
    pub blocks: Vec<PdfBlock>,
    pub fonts: Option<PdfFonts>,
    pub logo: Option<PdfImage>,
    /// The logo is the brand's dark-background one: drawn straight on the cover, no white chip.
    pub logo_on_dark: bool,
    pub year: Option<i32>,
}

/// The brand's fonts and logo, ready for the PDF (Node `pdfAssets`' answer).
#[derive(Clone, Debug)]
pub struct PdfAssets {
    pub fonts: PdfFonts,
    pub logo: Option<PdfImage>,
    pub logo_on_dark: bool,
}

const REGULAR: &[u8] = include_bytes!("../../fonts/Geist-Regular.ttf");
const SEMIBOLD: &[u8] = include_bytes!("../../fonts/Geist-SemiBold.ttf");
const BOLD: &[u8] = include_bytes!("../../fonts/Geist-Bold.ttf");

/// Geist (OFL), shipped with the app.
pub fn bundled_fonts() -> PdfFonts {
    static F: OnceLock<PdfFonts> = OnceLock::new();
    F.get_or_init(|| {
        let f = |b: &[u8], n: &str| {
            Arc::new(parse_ttf(b, &format!("Geist-{n}")).expect("bundled Geist parses"))
        };
        PdfFonts {
            body: f(REGULAR, "Regular"),
            semi: f(SEMIBOLD, "SemiBold"),
            head: f(BOLD, "Bold"),
        }
    })
    .clone()
}

/// The bundled Geist files, for other drawing code: (regular, semibold, bold).
pub fn geist_bytes() -> (&'static [u8], &'static [u8], &'static [u8]) {
    (REGULAR, SEMIBOLD, BOLD)
}

/// Node `privateHost`: hosts a PDF asset is never fetched from.
pub fn private_host(h: &str) -> bool {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    R.get_or_init(|| {
        regex::Regex::new(r"(?i)^(localhost|127\.|10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.|169\.254\.|0\.|\[?::1\]?|.*\.internal$|.*\.local$)").expect("re")
    })
    .is_match(h)
}

/// Node `getBytes`' guard on a parsed URL: http(s), and a host that isn't private (localhost and 127.* allowed).
pub fn fetch_allowed(protocol: &str, hostname: &str) -> bool {
    let local = hostname == "localhost" || hostname.starts_with("127.");
    (protocol == "http:" || protocol == "https:") && (!private_host(hostname) || local)
}

/// Node's size caps: a font file 3 MB, a logo 2 MB.
pub const FONT_MAX_BYTES: usize = 3_000_000;
pub const IMAGE_MAX_BYTES: usize = 2_000_000;

/// The Google Fonts CSS URL Node asks for a family's static TTF.
pub fn google_font_css_url(family: &str, weight: u32) -> String {
    let enc: String = family
        .bytes()
        .map(|c| {
            if c.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&c) {
                (c as char).to_string()
            } else {
                format!("%{c:02X}")
            }
        })
        .collect();
    format!("https://fonts.googleapis.com/css2?family={enc}:wght@{weight}")
}

/// The first `fonts.gstatic.com` .ttf link in that CSS.
pub fn ttf_url_from_css(css: &str) -> Option<String> {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    let r = R.get_or_init(|| {
        regex::Regex::new(r"url\((https://fonts\.gstatic\.com/[^)]+\.ttf)\)").expect("re")
    });
    r.captures(css).map(|c| c[1].to_string())
}

/// JS `String(v ?? "")` for the plain values a document holds.
fn js_str(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.as_f64().map_or_else(|| n.to_string(), js_num),
        Value::Array(a) => a.iter().map(js_str).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}
fn truthy_str(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(str::to_string)
}
fn font_ok(f: &Value) -> bool {
    let s = js_str(f);
    let n = s.chars().count();
    (2..=40).contains(&n) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ')
}

async fn brand_font<LF, FF>(load: &LF, family: &str, weights: &[u32]) -> Option<Ttf>
where
    LF: Fn(String, u32) -> FF,
    FF: Future<Output = Option<Vec<u8>>>,
{
    let compact: String = family.chars().filter(|c| !c.is_whitespace()).collect();
    for &w in weights {
        if let Some(b) = load(family.to_string(), w).await
            && let Some(t) = parse_ttf(&b, &format!("{compact}-{w}"))
        {
            return Some(t);
        }
    }
    None
}

/// The brand's fonts (each falling back to Geist on its own) and its logo (Node `pdfAssets`). `load_font(family,
/// weight)` answers a TTF's bytes (Node: Google Fonts, see [`google_font_css_url`]), `load_image(url)` a picture's
/// bytes. Node keeps parsed brand fonts in a 60-entry cache per process; a caller that wants that keeps the answer.
pub async fn pdf_assets<LF, FF, LI, FI>(brand: &Value, load_font: LF, load_image: LI) -> PdfAssets
where
    LF: Fn(String, u32) -> FF,
    FF: Future<Output = Option<Vec<u8>>>,
    LI: Fn(String) -> FI,
    FI: Future<Output = Option<Vec<u8>>>,
{
    let g = bundled_fonts();
    let fonts = &brand["fonts"];
    let head = if font_ok(&fonts["head"]) {
        js_str(&fonts["head"])
    } else {
        String::new()
    };
    let body = if font_ok(&fonts["body"]) {
        js_str(&fonts["body"])
    } else {
        String::new()
    };
    let h = if head.is_empty() {
        None
    } else {
        brand_font(&load_font, &head, &[800, 700]).await
    };
    let b = if body.is_empty() {
        None
    } else {
        brand_font(&load_font, &body, &[400]).await
    };
    let s = if body.is_empty() {
        None
    } else {
        brand_font(&load_font, &body, &[600, 500, 700]).await
    };
    let dark_bytes = match truthy_str(&brand["logoDarkUrl"]) {
        Some(u) => load_image(u).await,
        None => None,
    };
    let logo_bytes = match truthy_str(&brand["logoUrl"]) {
        Some(u) => load_image(u).await,
        None => None,
    };
    let dark = pdf_image(dark_bytes.as_deref());
    let on_dark = dark.is_some();
    PdfAssets {
        fonts: PdfFonts {
            head: h.map_or(g.head, Arc::new),
            body: b.map_or(g.body, Arc::new),
            semi: s.map_or(g.semi, Arc::new),
        },
        logo: dark.or_else(|| pdf_image(logo_bytes.as_deref())),
        logo_on_dark: on_dark,
    }
}

/// Bundled fonts, no logo: what [`pdf_assets`] answers when nothing loads.
pub fn plain_assets() -> PdfAssets {
    PdfAssets {
        fonts: bundled_fonts(),
        logo: None,
        logo_on_dark: false,
    }
}

// ---- the blocks of an edition -----------------------------------------------------------------------------------------------

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn or_str(v: &Value, d: &str) -> String {
    if truthy(v) { js_str(v) } else { d.to_string() }
}
fn stats_of(v: &Value) -> Vec<(String, String)> {
    v.as_array().map_or_else(Vec::new, |a| {
        a.iter()
            .map(|s| (js_str(&s["value"]), js_str(&s["label"])))
            .collect()
    })
}
fn items_of(v: &Value) -> Vec<String> {
    v.as_array()
        .map_or_else(Vec::new, |a| a.iter().map(js_str).collect())
}
fn len_of(v: &Value) -> usize {
    match v {
        Value::Array(a) => a.len(),
        Value::String(s) => s.encode_utf16().count(),
        _ => 0,
    }
}

/// The PDF's blocks from an edition's blocks (as `lib/lp-ebook.ts` `editionBlocks` gives them).
pub fn pdf_blocks_from(blocks: &[Value]) -> Vec<PdfBlock> {
    let mut out = Vec::new();
    let mut ch = 0;
    for b in blocks {
        match b["kind"].as_str().unwrap_or("") {
            "intro" => {
                out.push(PdfBlock::H {
                    text: or_str(&b["title"], "Introduction"),
                    kicker: None,
                });
                out.push(PdfBlock::P {
                    text: js_str(&b["text"]),
                });
            }
            "chapter" => {
                ch += 1;
                out.push(PdfBlock::H {
                    text: js_str(&b["title"]),
                    kicker: Some(format!("Chapter {ch}")),
                });
                if truthy(&b["text"]) {
                    out.push(PdfBlock::P {
                        text: js_str(&b["text"]),
                    });
                }
                if len_of(&b["items"]) > 0 {
                    out.push(PdfBlock::Ul {
                        items: items_of(&b["items"]),
                        check: false,
                    });
                }
            }
            "checklist" => {
                out.push(PdfBlock::H {
                    text: or_str(&b["title"], "Checklist"),
                    kicker: None,
                });
                out.push(PdfBlock::Ul {
                    items: items_of(&b["items"]),
                    check: true,
                });
            }
            "case" if truthy(&b["title"]) => {
                out.push(PdfBlock::Panel { on: true });
                let cust = if truthy(&b["customer"]) {
                    format!(" · {}", js_str(&b["customer"]))
                } else {
                    String::new()
                };
                out.push(PdfBlock::H {
                    text: js_str(&b["title"]),
                    kicker: Some(format!("Customer story{cust}")),
                });
                if truthy(&b["text"]) {
                    out.push(PdfBlock::P {
                        text: js_str(&b["text"]),
                    });
                }
                if len_of(&b["stats"]) > 0 {
                    out.push(PdfBlock::Stats {
                        stats: stats_of(&b["stats"]),
                    });
                }
                if truthy(&b["quote"]) {
                    let who = if b["who"].is_null() {
                        None
                    } else {
                        Some(js_str(&b["who"]))
                    };
                    out.push(PdfBlock::Quote {
                        text: js_str(&b["quote"]),
                        who,
                    });
                }
                out.push(PdfBlock::Panel { on: false });
            }
            "stats" if len_of(&b["stats"]) > 0 => {
                if truthy(&b["title"]) {
                    out.push(PdfBlock::H {
                        text: js_str(&b["title"]),
                        kicker: None,
                    });
                }
                out.push(PdfBlock::Stats {
                    stats: stats_of(&b["stats"]),
                });
            }
            _ => {}
        }
    }
    out
}

/// Node `pdfBlocks`: the PDF's blocks for one edition, the same blocks in the same order and words as the reader.
pub fn pdf_blocks(e: &Value, ed: &str, lib: &Value) -> Vec<PdfBlock> {
    let b = crate::ebook::edition_blocks(e, Some(ed), lib);
    pdf_blocks_from(b.as_array().map_or(&[][..], Vec::as_slice))
}

fn hex_ok(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
}
fn accent_of_brand(b: &Value) -> String {
    b["colors"]
        .as_array()
        .and_then(|a| {
            a.iter().map(js_str).find(|x| {
                hex_ok(x) && !matches!(x.as_bytes().get(1), Some(b'f' | b'F' | b'e' | b'E'))
            })
        })
        .unwrap_or_else(|| "#3b45e0".into())
}

/// The edition's PDF with the brand's fonts and logo (Node `ebookPdfFor`; publish, and the editor's "Download PDF").
/// `year` None = this year (Node always uses the clock).
pub fn ebook_pdf_for(
    e: &Value,
    edition_id: Option<&str>,
    brand: &Value,
    lib: &Value,
    assets: &PdfAssets,
    year: Option<i32>,
) -> Vec<u8> {
    let ed = match edition_id {
        Some(id) if !id.is_empty() && id != "base" => e["editions"]
            .as_array()
            .and_then(|a| a.iter().find(|x| x["id"].as_str() == Some(id))),
        _ => None,
    };
    let ed_id = ed.map_or_else(|| "base".to_string(), |x| js_str(&x["id"]));
    let all = crate::ebook::edition_blocks(e, Some(&ed_id), lib);
    let blocks = all.as_array().map_or(&[][..], Vec::as_slice);
    let cover = blocks.iter().find(|b| b["kind"] == "cover");
    let get = |k: &str| cover.map_or(&Value::Null, |c| &c[k]);
    let title = if truthy(get("title")) {
        js_str(get("title"))
    } else {
        js_str(&e["title"])
    };
    let subtitle = if truthy(get("text")) {
        Some(js_str(get("text")))
    } else if e["subtitle"].is_null() {
        None
    } else {
        Some(js_str(&e["subtitle"]))
    };
    let brand_name = js_str(&brand["name"]);
    let edition = match ed.map(|x| &x["name"]).filter(|v| !v.is_null()) {
        Some(n) => js_str(n),
        None if !brand_name.is_empty() => format!("{brand_name} playbook"),
        None => "Playbook".into(),
    };
    let accent = match ed.map(|x| &x["color"]).filter(|v| !v.is_null()) {
        Some(c) => js_str(c),
        None => accent_of_brand(brand),
    };
    ebook_pdf(&PdfDoc {
        title,
        subtitle,
        edition,
        brand: brand_name,
        meta: if e["meta"].is_null() {
            None
        } else {
            Some(js_str(&e["meta"]))
        },
        accent,
        blocks: pdf_blocks_from(blocks),
        fonts: Some(assets.fonts.clone()),
        logo: assets.logo.clone(),
        logo_on_dark: assets.logo_on_dark,
        year,
    })
}

// ---- drawing -----------------------------------------------------------------------------------------------------------------

/// JS `Number#toString` for the finite values a PDF holds.
pub(crate) fn js_num(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    if x.is_nan() {
        return "NaN".into();
    }
    format!("{x}")
}
fn chan(hex: &str) -> [u32; 3] {
    let p = |i: usize| {
        hex.get(i..i + 2)
            .and_then(|s| u32::from_str_radix(s, 16).ok())
            .unwrap_or(0)
    };
    [p(1), p(3), p(5)]
}
fn rgb(hex: &str) -> String {
    chan(hex)
        .iter()
        .map(|&x| format!("{:.3}", x as f64 / 255.0))
        .collect::<Vec<_>>()
        .join(" ")
}
fn tint(hex: &str, k: f64) -> String {
    let c: String = chan(hex)
        .iter()
        .map(|&x| format!("{:02x}", js_round(x as f64 * k + 255.0 * (1.0 - k)) as i64))
        .collect();
    format!("#{c}")
}
fn shade(hex: &str, k: f64) -> String {
    let c: String = chan(hex)
        .iter()
        .map(|&x| format!("{:02x}", js_round(x as f64 * k) as i64))
        .collect();
    format!("#{c}")
}
fn n2(x: f64) -> String {
    js_num(js_round(x * 100.0) / 100.0)
}
/// A rounded rectangle path (x, y = bottom left).
fn rr(x: f64, y: f64, w: f64, h: f64, r: f64) -> String {
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = r * 0.5523;
    [
        format!("{} {} m", n2(x + r), n2(y)),
        format!("{} {} l", n2(x + w - r), n2(y)),
        format!(
            "{} {} {} {} {} {} c",
            n2(x + w - r + k),
            n2(y),
            n2(x + w),
            n2(y + r - k),
            n2(x + w),
            n2(y + r)
        ),
        format!("{} {} l", n2(x + w), n2(y + h - r)),
        format!(
            "{} {} {} {} {} {} c",
            n2(x + w),
            n2(y + h - r + k),
            n2(x + w - r + k),
            n2(y + h),
            n2(x + w - r),
            n2(y + h)
        ),
        format!("{} {} l", n2(x + r), n2(y + h)),
        format!(
            "{} {} {} {} {} {} c",
            n2(x + r - k),
            n2(y + h),
            n2(x),
            n2(y + h - r + k),
            n2(x),
            n2(y + h - r)
        ),
        format!("{} {} l", n2(x), n2(y + r)),
        format!(
            "{} {} {} {} {} {} c",
            n2(x),
            n2(y + r - k),
            n2(x + r - k),
            n2(y),
            n2(x + r),
            n2(y)
        ),
        "h".into(),
    ]
    .join(" ")
}
fn circle(cx: f64, cy: f64, r: f64) -> String {
    rr(cx - r, cy - r, 2.0 * r, 2.0 * r, r)
}

const PW: f64 = 612.0;
const PH: f64 = 792.0;
const M: f64 = 60.0;
const CW: f64 = PW - 2.0 * M;
const INK: &str = "0.086 0.086 0.122";
const BODY: &str = "0.2 0.2 0.29";
const MUTE: &str = "0.42 0.42 0.48";
const FAINT: &str = "0.6 0.6 0.66";

#[derive(Clone, Copy)]
enum Fk {
    F1 = 0,
    F2 = 1,
    F3 = 2,
}

/// JS `s.length` / `s.slice(0, n)` (UTF-16 units; a split pair becomes U+FFFD, which WinAnsi turns into "?").
fn u16_len(s: &str) -> usize {
    s.encode_utf16().count()
}
fn u16_slice(s: &str, n: usize) -> String {
    let u: Vec<u16> = s.encode_utf16().take(n).collect();
    String::from_utf16_lossy(&u)
}
/// JS `\s` within WinAnsi.
fn js_ws(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}')
}

struct Pen<'a> {
    f: [&'a Ttf; 3],
    used: [BTreeSet<u32>; 3],
}
impl Pen<'_> {
    fn width(&self, s: &str, size: f64, f: Fk, tc: f64) -> f64 {
        let mut w = 0.0;
        let mut n = 0usize;
        for ch in s.chars() {
            n += 1;
            let c = ch as u32;
            w += if (32..=255).contains(&c) {
                self.f[f as usize].widths[(c - 32) as usize] as f64
            } else {
                500.0
            };
        }
        (w * size) / 1000.0 + tc * n as f64
    }
    fn wrap(&self, text: &str, size: f64, max: f64, f: Fk) -> Vec<String> {
        let mut out = Vec::new();
        for para in to_win_ansi(text).split('\n') {
            let mut line = String::new();
            for w in para.split(js_ws).filter(|x| !x.is_empty()) {
                let next = if line.is_empty() {
                    w.to_string()
                } else {
                    format!("{line} {w}")
                };
                if self.width(&next, size, f, 0.0) <= max || line.is_empty() {
                    line = next;
                } else {
                    out.push(std::mem::replace(&mut line, w.to_string()));
                }
            }
            if !line.is_empty() {
                out.push(line);
            }
        }
        out
    }
    /// A text show op; `s` is already WinAnsi.
    #[allow(clippy::too_many_arguments)]
    fn show(&mut self, s: &str, x: f64, y: f64, size: f64, f: Fk, color: &str, tc: f64) -> String {
        for ch in s.chars() {
            self.used[f as usize].insert(ch as u32);
        }
        let name = ["F1", "F2", "F3"][f as usize];
        format!(
            "{color} rg BT /{name} {} Tf {} Tc {} {} Td ({}) Tj ET",
            js_num(size),
            js_num(tc),
            n2(x),
            n2(y),
            s.replace('\\', "\\\\")
                .replace('(', "\\(")
                .replace(')', "\\)")
        )
    }
}

/// This year, UTC.
pub fn this_year() -> i32 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    // Civil year from days since 1970 (Howard Hinnant's algorithm).
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2)) as i32
}

fn latin1(s: &str) -> Vec<u8> {
    s.chars().map(|c| c as u32 as u8).collect()
}

struct Body {
    c: Vec<String>,
    y: f64,
    /// (where the panel's fill goes in `c`, its top)
    panel: Option<(usize, f64)>,
}
impl Body {
    fn close_panel(&mut self, ac: &str, bottom: f64) {
        if let Some((idx, top)) = self.panel {
            self.c.insert(
                idx,
                format!(
                    "{} rg {} f",
                    rgb(&tint(ac, 0.07)),
                    rr(M - 18.0, bottom, CW + 36.0, top - bottom, 12.0)
                ),
            );
        }
    }
    fn start(&mut self) {
        self.c = Vec::new();
        self.y = PH - 84.0;
        if self.panel.is_some() {
            self.panel = Some((0, self.y + 10.0));
        }
    }
    fn flush(&mut self, ac: &str, pages: &mut Vec<String>) {
        if self.panel.is_some() {
            self.close_panel(ac, M + 26.0);
        }
        pages.push(self.c.join("\n"));
        self.start();
    }
    fn need(&mut self, ac: &str, pages: &mut Vec<String>, h: f64) {
        if self.y - h < M + 34.0 {
            self.flush(ac, pages);
        }
    }
}

enum Obj {
    S(String),
    Stream(String, Vec<u8>),
}

/// The PDF bytes (Node `ebookPdf`). Without `fonts`, the bundled Geist.
pub fn ebook_pdf(d: &PdfDoc) -> Vec<u8> {
    let ac = if hex_ok(&d.accent) {
        d.accent.to_lowercase()
    } else {
        "#3b45e0".to_string()
    };
    let ac = ac.as_str();
    let fonts = d.fonts.clone().unwrap_or_else(bundled_fonts);
    let mut pen = Pen {
        f: [&fonts.body, &fonts.head, &fonts.semi],
        used: Default::default(),
    };
    let w_ = to_win_ansi;
    let mut pages: Vec<String> = Vec::new();

    // ---- cover
    {
        let mut c: Vec<String> = Vec::new();
        c.push(format!(
            "q 0 0 {} {} re W n /Sh1 sh Q",
            js_num(PW),
            js_num(PH)
        ));
        c.push(format!(
            "q /GS1 gs 1 1 1 rg {} f {} f Q",
            circle(PW - 40.0, 70.0, 230.0),
            circle(PW - 10.0, PH - 120.0, 70.0)
        ));
        let mut top = PH - 64.0;
        if let Some(logo) = &d.logo {
            let (max_w, max_h) = (170.0, 34.0);
            let k = (max_w / logo.w as f64).min(max_h / logo.h as f64);
            let (w, h) = (logo.w as f64 * k, logo.h as f64 * k);
            let pad = 12.0;
            if !d.logo_on_dark {
                c.push(format!(
                    "1 1 1 rg {} f",
                    rr(M - pad, top - h - pad, w + 2.0 * pad, h + 2.0 * pad, 10.0)
                ));
            }
            c.push(format!(
                "q {} 0 0 {} {} {} cm /Im1 Do Q",
                n2(w),
                n2(h),
                n2(M),
                n2(top - h)
            ));
            top -= h + 2.0 * pad + 26.0;
        } else if !d.brand.is_empty() {
            c.push(pen.show(&w_(&d.brand), M, top - 18.0, 20.0, Fk::F2, "1 1 1", 0.0));
            top -= 52.0;
        }
        let ed = w_(&d.edition.to_uppercase());
        let ew = pen.width(&ed, 9.0, Fk::F3, 1.2) + 24.0;
        c.push(format!(
            "q /GS2 gs 1 1 1 rg {} f Q",
            rr(M, top - 22.0, ew, 22.0, 11.0)
        ));
        c.push(pen.show(&ed, M + 12.0, top - 15.0, 9.0, Fk::F3, "1 1 1", 1.2));
        let tl: Vec<String> = pen
            .wrap(&d.title, 40.0, CW - 30.0, Fk::F2)
            .into_iter()
            .take(5)
            .collect();
        let sl: Vec<String> = pen
            .wrap(d.subtitle.as_deref().unwrap_or(""), 15.0, CW - 90.0, Fk::F1)
            .into_iter()
            .take(4)
            .collect();
        let mut y = (PH * 0.56).max(230.0 + tl.len() as f64 * 46.0 + sl.len() as f64 * 21.0);
        for l in &tl {
            c.push(pen.show(l, M, y, 40.0, Fk::F2, "1 1 1", 0.0));
            y -= 46.0;
        }
        y -= 6.0;
        for l in &sl {
            c.push(pen.show(l, M, y, 15.0, Fk::F1, "0.94 0.94 0.98", 0.0));
            y -= 21.0;
        }
        c.push(format!(
            "q /GS2 gs 1 1 1 rg {} 118 {} 0.8 re f Q",
            js_num(M),
            js_num(CW)
        ));
        if !d.brand.is_empty() {
            c.push(pen.show(&w_(&d.brand), M, 92.0, 13.0, Fk::F2, "1 1 1", 0.0));
        }
        if let Some(meta) = d.meta.as_deref().filter(|m| !m.is_empty()) {
            c.push(pen.show(&w_(meta), M, 74.0, 10.0, Fk::F1, "0.9 0.9 0.95", 0.0));
        }
        pages.push(c.join("\n"));
    }

    // ---- body pages
    let mut s = Body {
        c: Vec::new(),
        y: 0.0,
        panel: None,
    };
    s.start();
    for b in &d.blocks {
        match b {
            PdfBlock::Panel { on } => {
                if *on {
                    s.need(ac, &mut pages, 200.0);
                    s.y -= 8.0;
                    s.panel = Some((s.c.len(), s.y + 4.0));
                    s.y -= 18.0;
                } else if s.panel.is_some() {
                    s.y -= 6.0;
                    let y = s.y;
                    s.close_panel(ac, y);
                    s.panel = None;
                    s.y -= 18.0;
                }
            }
            PdfBlock::Gap => s.y -= 10.0,
            PdfBlock::H { text, kicker } => {
                let lines = pen.wrap(
                    text,
                    22.0,
                    CW - if s.panel.is_some() { 8.0 } else { 0.0 },
                    Fk::F2,
                );
                // Keep a heading with the start of what follows.
                s.need(
                    ac,
                    &mut pages,
                    28.0 + lines.len() as f64 * 27.0
                        + if kicker.is_some() { 20.0 } else { 0.0 }
                        + 50.0,
                );
                s.y -= 14.0;
                if let Some(k) = kicker {
                    s.c.push(pen.show(&w_(&k.to_uppercase()), M, s.y, 8.5, Fk::F3, &rgb(ac), 1.1));
                    s.y -= 22.0;
                }
                for l in &lines {
                    s.c.push(pen.show(l, M, s.y, 22.0, Fk::F2, INK, 0.0));
                    s.y -= 27.0;
                }
                s.c.push(format!(
                    "{} rg {} {} 32 3 re f",
                    rgb(ac),
                    js_num(M),
                    n2(s.y + 10.0)
                ));
                s.y -= 12.0;
            }
            PdfBlock::P { text } => {
                for l in pen.wrap(text, 11.0, CW, Fk::F1) {
                    s.need(ac, &mut pages, 17.0);
                    s.c.push(pen.show(&l, M, s.y, 11.0, Fk::F1, BODY, 0.0));
                    s.y -= 17.0;
                }
                s.y -= 8.0;
            }
            PdfBlock::Ul { items, check } => {
                for it in items {
                    let ls = pen.wrap(it, 11.0, CW - 24.0, Fk::F1);
                    s.need(ac, &mut pages, ls.len() as f64 * 17.0 + 6.0);
                    let y = s.y;
                    if *check {
                        s.c.push(format!(
                            "{} rg {} f",
                            rgb(&tint(ac, 0.16)),
                            circle(M + 7.0, y + 3.5, 7.5)
                        ));
                        s.c.push(format!(
                            "q {} RG 1.6 w 1 J 1 j {} {} m {} {} l {} {} l S Q",
                            rgb(ac),
                            n2(M + 3.6),
                            n2(y + 3.6),
                            n2(M + 6.2),
                            n2(y + 1.0),
                            n2(M + 10.6),
                            n2(y + 6.6)
                        ));
                    } else {
                        s.c.push(format!(
                            "{} rg {} f",
                            rgb(ac),
                            circle(M + 4.0, y + 3.5, 2.6)
                        ));
                    }
                    for (k, l) in ls.iter().enumerate() {
                        s.c.push(pen.show(l, M + 24.0, s.y, 11.0, Fk::F1, BODY, 0.0));
                        if k + 1 < ls.len() {
                            s.y -= 17.0;
                        }
                    }
                    s.y -= if *check { 23.0 } else { 20.0 };
                }
                s.y -= 4.0;
            }
            PdfBlock::Stats { stats } => {
                let st: Vec<&(String, String)> = stats.iter().take(4).collect();
                let n = st.len();
                if n == 0 {
                    continue;
                }
                let gap = 10.0;
                let w = (CW - gap * (n as f64 - 1.0)) / n as f64;
                let h = 84.0;
                s.need(ac, &mut pages, h + 18.0);
                s.y -= 4.0;
                let y = s.y;
                for (k, (value, label)) in st.iter().enumerate() {
                    let x = M + k as f64 * (w + gap);
                    let last = k == n - 1;
                    if last {
                        s.c.push(format!("{} rg {} f", rgb(ac), rr(x, y - h, w, h, 10.0)));
                    } else {
                        s.c.push(format!("1 1 1 rg {} f", rr(x, y - h, w, h, 10.0)));
                        s.c.push(format!(
                            "q 0.925 0.925 0.953 RG 0.8 w {} S Q",
                            rr(x, y - h, w, h, 10.0)
                        ));
                    }
                    let col = if last { "1 1 1" } else { INK };
                    let mut vs = 24.0;
                    let vl = w_(value);
                    while vs > 13.0 && pen.width(&vl, vs, Fk::F2, 0.0) > w - 24.0 {
                        vs -= 1.0;
                    }
                    s.c.push(pen.show(&vl, x + 12.0, y - 34.0, vs, Fk::F2, col, 0.0));
                    for (j, l) in pen
                        .wrap(label, 9.0, w - 24.0, Fk::F1)
                        .into_iter()
                        .take(3)
                        .enumerate()
                    {
                        s.c.push(pen.show(
                            &l,
                            x + 12.0,
                            y - 52.0 - j as f64 * 11.5,
                            9.0,
                            Fk::F1,
                            if last { "0.95 0.95 0.98" } else { MUTE },
                            0.0,
                        ));
                    }
                }
                s.y -= h + 18.0;
            }
            PdfBlock::Quote { text, who } => {
                let ls = pen.wrap(&format!("“{text}”"), 13.5, CW - 44.0, Fk::F1);
                let who = who.as_deref().filter(|w| !w.is_empty());
                let h = ls.len() as f64 * 20.0 + if who.is_some() { 24.0 } else { 6.0 } + 26.0;
                s.need(ac, &mut pages, h + 10.0);
                s.c.push(format!("1 1 1 rg {} f", rr(M, s.y - h + 8.0, CW, h, 10.0)));
                s.c.push(format!(
                    "{} rg {} f",
                    rgb(ac),
                    rr(M, s.y - h + 8.0, 4.0, h, 2.0)
                ));
                s.y -= 14.0;
                for l in &ls {
                    s.c.push(pen.show(l, M + 22.0, s.y, 13.5, Fk::F1, INK, 0.0));
                    s.y -= 20.0;
                }
                if let Some(wh) = who {
                    s.y -= 2.0;
                    s.c.push(pen.show(&w_(wh), M + 22.0, s.y, 9.5, Fk::F1, MUTE, 0.0));
                    s.y -= 18.0;
                }
                s.y -= 16.0;
            }
        }
    }
    // A closing line, like the reader's foot.
    s.need(ac, &mut pages, 40.0);
    s.y -= 10.0;
    s.c.push(format!(
        "0.94 0.94 0.96 rg {} {} {} 0.8 re f",
        js_num(M),
        n2(s.y),
        js_num(CW)
    ));
    let year = d.year.unwrap_or_else(this_year);
    let brand_tail = if d.brand.is_empty() {
        String::new()
    } else {
        format!(" {}", d.brand)
    };
    s.c.push(pen.show(
        &w_(&format!("© {year}{brand_tail}")),
        M,
        s.y - 18.0,
        9.0,
        Fk::F1,
        FAINT,
        0.0,
    ));
    pages.push(s.c.join("\n"));

    // Running head, color bar and page numbers (not on the cover).
    let total = pages.len();
    let foot = w_(&if u16_len(&d.title) > 70 {
        format!("{}…", u16_slice(&d.title, 68))
    } else {
        d.title.clone()
    });
    let mut body: Vec<String> = Vec::with_capacity(total);
    for (i, p) in pages.iter().enumerate() {
        if i == 0 {
            body.push(p.clone());
            continue;
        }
        let head = w_(&d.brand);
        let edn = w_(&d.edition);
        let num = w_(&format!("{} / {total}", i + 1));
        let head_line = if head.is_empty() {
            String::new()
        } else {
            pen.show(&head, M, PH - 40.0, 8.5, Fk::F3, MUTE, 0.0)
        };
        let ex = PW - M - pen.width(&edn, 8.5, Fk::F1, 0.0);
        let edn_line = pen.show(&edn, ex, PH - 40.0, 8.5, Fk::F1, FAINT, 0.0);
        let foot_line = pen.show(&foot, M, 28.0, 8.5, Fk::F1, FAINT, 0.0);
        let nx = PW - M - pen.width(&num, 8.5, Fk::F3, 0.0);
        let num_line = pen.show(&num, nx, 28.0, 8.5, Fk::F3, MUTE, 0.0);
        body.push(
            [
                format!(
                    "{} rg 0 {} {} 6 re f",
                    rgb(ac),
                    js_num(PH - 6.0),
                    js_num(PW)
                ),
                head_line,
                edn_line,
                format!(
                    "0.93 0.93 0.95 rg {} {} {} 0.6 re f",
                    js_num(M),
                    js_num(PH - 50.0),
                    js_num(CW)
                ),
                p.clone(),
                format!("0.93 0.93 0.95 rg {} 44 {} 0.6 re f", js_num(M), js_num(CW)),
                foot_line,
                num_line,
            ]
            .join("\n"),
        );
    }

    // ---- objects
    let mut objs: Vec<Obj> = Vec::new();
    let add = |objs: &mut Vec<Obj>, o: Obj| {
        objs.push(o);
        objs.len()
    };
    let catalog = add(&mut objs, Obj::S(String::new()));
    let pages_ref = add(&mut objs, Obj::S(String::new()));
    let tag = |i: usize| -> String {
        format!("{i:06}")
            .bytes()
            .map(|x| char::from(b'A' + (x - b'0')))
            .collect()
    };
    let mut font_refs = [0usize; 3];
    let order = [
        (Fk::F1, &fonts.body),
        (Fk::F2, &fonts.head),
        (Fk::F3, &fonts.semi),
    ];
    for (i, (k, t)) in order.iter().enumerate() {
        let mut codes = pen.used[*k as usize].clone();
        codes.insert(32);
        let file = t.subset(codes);
        let ff = add(
            &mut objs,
            Obj::Stream(
                format!("/Length1 {} /Filter /FlateDecode", file.len()),
                deflate(&file),
            ),
        );
        let name = format!("{}+{}", tag(i + 1), t.name);
        let bbox = t
            .bbox
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(" ");
        let desc = add(
            &mut objs,
            Obj::S(format!(
                "<< /Type /FontDescriptor /FontName /{name} /Flags 32 /FontBBox [{bbox}] /ItalicAngle {} /Ascent {} /Descent {} /CapHeight {} /StemV {} /FontFile2 {ff} 0 R >>",
                js_num(t.italic_angle),
                t.ascent,
                t.descent,
                t.cap_height,
                if t.weight >= 600 { 140 } else { 80 }
            )),
        );
        let widths = t
            .widths
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(" ");
        font_refs[*k as usize] = add(
            &mut objs,
            Obj::S(format!(
                "<< /Type /Font /Subtype /TrueType /BaseFont /{name} /FirstChar 32 /LastChar 255 /Widths [{widths}] /Encoding /WinAnsiEncoding /FontDescriptor {desc} 0 R >>"
            )),
        );
    }
    let sh = add(
        &mut objs,
        Obj::S(format!(
            "<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 {} {} 0] /Function << /FunctionType 2 /Domain [0 1] /C0 [{}] /C1 [{}] /N 1 >> /Extend [true true] >>",
            js_num(PH),
            js_num(PW * 0.7),
            rgb(&shade(ac, 0.55)),
            rgb(ac)
        )),
    );
    let gs1 = add(&mut objs, Obj::S("<< /Type /ExtGState /ca 0.09 >>".into()));
    let gs2 = add(&mut objs, Obj::S("<< /Type /ExtGState /ca 0.2 >>".into()));
    let mut im = 0;
    if let Some(logo) = &d.logo {
        let sm = match &logo.smask {
            Some((dict, data)) => add(&mut objs, Obj::Stream(dict.clone(), data.clone())),
            None => 0,
        };
        let dict = if sm != 0 {
            format!("{} /SMask {sm} 0 R", logo.dict)
        } else {
            logo.dict.clone()
        };
        im = add(&mut objs, Obj::Stream(dict, logo.data.clone()));
    }
    let res = format!(
        "/Font << /F1 {} 0 R /F2 {} 0 R /F3 {} 0 R >> /ExtGState << /GS1 {gs1} 0 R /GS2 {gs2} 0 R >> /Shading << /Sh1 {sh} 0 R >>{}",
        font_refs[0],
        font_refs[1],
        font_refs[2],
        if im != 0 {
            format!(" /XObject << /Im1 {im} 0 R >>")
        } else {
            String::new()
        }
    );
    let mut kids: Vec<usize> = Vec::new();
    for content in &body {
        let cs = add(&mut objs, Obj::Stream(String::new(), latin1(content)));
        kids.push(add(
            &mut objs,
            Obj::S(format!(
                "<< /Type /Page /Parent {pages_ref} 0 R /MediaBox [0 0 {} {}] /Resources << {res} >> /Contents {cs} 0 R >>",
                js_num(PW),
                js_num(PH)
            )),
        ));
    }
    objs[catalog - 1] = Obj::S(format!("<< /Type /Catalog /Pages {pages_ref} 0 R >>"));
    objs[pages_ref - 1] = Obj::S(format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        kids.iter()
            .map(|k| format!("{k} 0 R"))
            .collect::<Vec<_>>()
            .join(" "),
        kids.len()
    ));

    let mut out: Vec<u8> = latin1("%PDF-1.4\n%\u{e2}\u{e3}\u{cf}\u{d3}\n");
    let mut offs: Vec<usize> = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        match o {
            Obj::S(s) => out.extend(latin1(&format!("{} 0 obj\n{s}\nendobj\n", i + 1))),
            Obj::Stream(dict, data) => {
                out.extend(latin1(&format!(
                    "{} 0 obj\n<< {dict} /Length {} >>\nstream\n",
                    i + 1,
                    data.len()
                )));
                out.extend_from_slice(data);
                out.extend(latin1("\nendstream\nendobj\n"));
            }
        }
    }
    let xref = out.len();
    let info = format!(
        "({})",
        w_(&format!("{} · {}", d.title, d.edition))
            .replace('\\', "\\\\")
            .replace('(', "\\(")
            .replace(')', "\\)")
    );
    let rows: String = offs.iter().map(|o| format!("{o:010} 00000 n \n")).collect();
    out.extend(latin1(&format!(
        "xref\n0 {}\n0000000000 65535 f \n{rows}trailer\n<< /Size {} /Root {catalog} 0 R /Info << /Title {info} /Producer (GTM Engineers) >> >>\nstartxref\n{xref}\n%%EOF",
        objs.len() + 1,
        objs.len() + 1
    )));
    out
}
