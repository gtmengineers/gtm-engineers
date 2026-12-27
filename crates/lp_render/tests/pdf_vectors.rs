//! The ebook PDF writer gives Node's answers (vectors/pdf.json from vectors/gen-pdf.mts). zlib (Node) and flate2 may
//! compress differently, so PDFs are compared object by object: same objects in the same order, same dictionaries
//! (a compressed stream's /Length aside), same inflated stream bytes, same trailer; and the cross-reference table must
//! point at every object.
use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::read::ZlibDecoder;
use gtm_lp_render::pdf::{self, PdfBlock, PdfDoc, font, image};
use serde_json::Value;
use std::io::Read;
use std::sync::OnceLock;

fn v() -> &'static Value {
    static V: OnceLock<Value> = OnceLock::new();
    V.get_or_init(|| serde_json::from_str(include_str!("../vectors/pdf.json")).expect("vectors"))
}
fn b64(s: &Value) -> Vec<u8> {
    STANDARD.decode(s.as_str().expect("b64")).expect("b64")
}
fn inflate(b: &[u8]) -> Vec<u8> {
    let mut o = Vec::new();
    ZlibDecoder::new(b).read_to_end(&mut o).expect("inflate");
    o
}
fn find(h: &[u8], n: &[u8], from: usize) -> Option<usize> {
    h.get(from..)?
        .windows(n.len())
        .position(|w| w == n)
        .map(|p| p + from)
}

#[derive(Debug, PartialEq)]
struct Obj {
    head: String,
    body: Vec<u8>,
}

/// The objects (dictionary text with a compressed stream's /Length blanked, and inflated stream bytes) and the
/// trailer; checks the cross-reference table on the way.
fn split(pdf: &[u8]) -> (Vec<Obj>, String) {
    let mut objs = Vec::new();
    let mut p = find(pdf, b"\n1 0 obj\n", 0).expect("first object") + 1;
    let mut offs = Vec::new();
    loop {
        let tag = format!("{} 0 obj\n", objs.len() + 1);
        if !pdf[p..].starts_with(tag.as_bytes()) {
            break;
        }
        offs.push(p);
        let start = p + tag.len();
        let end = find(pdf, b"\nendobj\n", start).expect("endobj");
        let stream = find(pdf, b">>\nstream\n", start).filter(|s| *s < end);
        if let Some(s) = stream {
            let head = String::from_utf8_lossy(&pdf[start..s + 2]).to_string();
            let len: usize = head
                .rsplit("/Length ")
                .next()
                .expect("len")
                .trim_end_matches(" >>")
                .parse()
                .expect("len");
            let data = &pdf[s + 10..s + 10 + len];
            assert!(
                pdf[s + 10 + len..].starts_with(b"\nendstream\nendobj\n"),
                "stream length"
            );
            let flate = head.contains("/FlateDecode");
            let head = if flate {
                format!("{} >>", head.rsplit_once(" /Length ").expect("len").0)
            } else {
                head
            };
            objs.push(Obj {
                head,
                body: if flate { inflate(data) } else { data.to_vec() },
            });
            p = s + 10 + len + "\nendstream\nendobj\n".len();
        } else {
            objs.push(Obj {
                head: String::from_utf8_lossy(&pdf[start..end]).to_string(),
                body: Vec::new(),
            });
            p = end + "\nendobj\n".len();
        }
    }
    let rest = String::from_utf8_lossy(&pdf[p..]).to_string();
    assert!(rest.starts_with("xref\n"), "xref follows the objects");
    let rows: Vec<usize> = rest
        .lines()
        .filter(|l| l.ends_with(" 00000 n "))
        .map(|l| l[..10].parse().expect("off"))
        .collect();
    assert_eq!(rows, offs, "cross-reference offsets");
    let sx: usize = rest
        .rsplit("startxref\n")
        .next()
        .expect("sx")
        .trim_end_matches("\n%%EOF")
        .parse()
        .expect("sx");
    assert_eq!(sx, p, "startxref");
    let trailer = rest[rest.find("trailer").expect("trailer")..rest.find("startxref").expect("sx")]
        .to_string();
    (objs, trailer)
}

static SAME_BYTES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
fn same_pdf(got: &[u8], want: &[u8], name: &str) {
    assert!(
        got.starts_with(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n"),
        "{name}: header"
    );
    if got == want {
        SAME_BYTES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        return;
    }
    let (g, gt) = split(got);
    let (w, wt) = split(want);
    assert_eq!(g.len(), w.len(), "{name}: object count");
    for (i, (a, b)) in g.iter().zip(&w).enumerate() {
        assert_eq!(a.head, b.head, "{name}: object {} dictionary", i + 1);
        if a.body != b.body {
            panic!(
                "{name}: object {} stream differs:\n got {}\nwant {}",
                i + 1,
                String::from_utf8_lossy(&a.body),
                String::from_utf8_lossy(&b.body)
            );
        }
    }
    assert_eq!(gt, wt, "{name}: trailer");
}

fn block(b: &Value) -> PdfBlock {
    let s = |k: &str| b[k].as_str().unwrap_or("").to_string();
    match b["t"].as_str().expect("t") {
        "h" => PdfBlock::H {
            text: s("text"),
            kicker: b["kicker"].as_str().map(str::to_string),
        },
        "p" => PdfBlock::P { text: s("text") },
        "ul" => PdfBlock::Ul {
            items: b["items"]
                .as_array()
                .expect("items")
                .iter()
                .map(|x| x.as_str().unwrap_or("").to_string())
                .collect(),
            check: b["check"] == true,
        },
        "stats" => PdfBlock::Stats {
            stats: b["stats"]
                .as_array()
                .expect("stats")
                .iter()
                .map(|x| {
                    (
                        x["value"].as_str().unwrap_or("").into(),
                        x["label"].as_str().unwrap_or("").into(),
                    )
                })
                .collect(),
        },
        "quote" => PdfBlock::Quote {
            text: s("text"),
            who: b["who"].as_str().map(str::to_string),
        },
        "gap" => PdfBlock::Gap,
        "panel" => PdfBlock::Panel {
            on: b["on"] == true,
        },
        t => panic!("block {t}"),
    }
}

#[test]
fn win_ansi() {
    for c in v()["winAnsi"].as_array().expect("w") {
        assert_eq!(
            font::to_win_ansi(c["in"].as_str().expect("in")),
            c["out"].as_str().expect("out"),
            "{}",
            c["in"]
        );
    }
}

#[test]
fn fonts() {
    assert!(v()["notFont"] == true);
    assert!(font::parse_ttf(b"OTTO-a-cff-font-here-and-more-bytes", "X").is_none());
    let (r, s, b) = pdf::geist_bytes();
    for f in v()["fonts"].as_array().expect("fonts") {
        let file = f["file"].as_str().expect("file");
        let bytes = match file {
            "Geist-Regular.ttf" => r,
            "Geist-SemiBold.ttf" => s,
            _ => b,
        };
        let t = font::parse_ttf(bytes, file.trim_end_matches(".ttf")).expect("parses");
        assert_eq!(t.name, f["name"].as_str().expect("n"));
        assert_eq!(t.units_per_em as u64, f["unitsPerEm"].as_u64().expect("u"));
        assert_eq!(serde_json::to_value(t.bbox).expect("j"), f["bbox"]);
        assert_eq!(t.ascent, f["ascent"].as_i64().expect("a"));
        assert_eq!(t.descent, f["descent"].as_i64().expect("d"));
        assert_eq!(t.cap_height, f["capHeight"].as_i64().expect("c"));
        assert_eq!(t.italic_angle, f["italicAngle"].as_f64().expect("i"));
        assert_eq!(t.weight as u64, f["weight"].as_u64().expect("w"));
        assert_eq!(t.num_glyphs as u64, f["numGlyphs"].as_u64().expect("g"));
        assert_eq!(serde_json::to_value(&t.widths).expect("j"), f["widths"]);
        let glyphs: Vec<u32> = (0..256).map(|c| t.glyph_of(c)).collect();
        assert_eq!(serde_json::to_value(glyphs).expect("j"), f["glyphs"]);
        let codes: Vec<u32> = f["subsetCodes"]
            .as_array()
            .expect("c")
            .iter()
            .map(|x| x.as_u64().expect("c") as u32)
            .collect();
        assert!(t.subset(codes) == b64(&f["subset"]), "{file}: subset bytes");
    }
}

#[test]
fn pictures() {
    for c in v()["images"].as_array().expect("images") {
        let name = c["name"].as_str().expect("name");
        let got = image::pdf_image(Some(&b64(&c["in"])));
        match (&got, &c["out"]) {
            (None, Value::Null) => {}
            (Some(g), w) if w.is_object() => {
                assert_eq!(g.w as u64, w["w"].as_u64().expect("w"), "{name}");
                assert_eq!(g.h as u64, w["h"].as_u64().expect("h"), "{name}");
                assert_eq!(g.dict, w["dict"].as_str().expect("dict"), "{name}");
                let data = if g.dict.contains("FlateDecode") {
                    inflate(&g.data)
                } else {
                    g.data.clone()
                };
                assert!(data == b64(&w["data"]), "{name}: data");
                match (&g.smask, &w["smask"]) {
                    (None, Value::Null) => {}
                    (Some((d, m)), s) => {
                        assert_eq!(d, s["dict"].as_str().expect("d"), "{name}");
                        assert!(inflate(m) == b64(&s["data"]), "{name}: mask");
                    }
                    (g, w) => panic!("{name}: mask {g:?} vs {w}"),
                }
            }
            (g, w) => panic!("{name}: got {:?}, want {w}", g.as_ref().map(|x| &x.dict)),
        }
    }
}

#[test]
fn documents() {
    let imgs = v()["images"].as_array().expect("images");
    for c in v()["docs"].as_array().expect("docs") {
        let name = c["name"].as_str().expect("name");
        let d = &c["doc"];
        let logo = c["logo"].as_str().map(|n| {
            let i = imgs.iter().find(|x| x["name"] == n).expect("img");
            image::pdf_image(Some(&b64(&i["in"]))).expect("logo")
        });
        let doc = PdfDoc {
            title: d["title"].as_str().unwrap_or("").into(),
            subtitle: d["subtitle"].as_str().map(str::to_string),
            edition: d["edition"].as_str().unwrap_or("").into(),
            brand: d["brand"].as_str().unwrap_or("").into(),
            meta: d["meta"].as_str().map(str::to_string),
            accent: d["accent"].as_str().unwrap_or("").into(),
            blocks: d["blocks"]
                .as_array()
                .expect("blocks")
                .iter()
                .map(block)
                .collect(),
            fonts: None,
            logo,
            logo_on_dark: d["logoOnDark"] == true,
            year: d["year"].as_i64().map(|y| y as i32),
        };
        same_pdf(&pdf::ebook_pdf(&doc), &b64(&c["out"]), name);
    }
    eprintln!(
        "byte-identical PDFs: {}",
        SAME_BYTES.load(std::sync::atomic::Ordering::Relaxed)
    );
}

#[test]
fn edition_blocks() {
    for c in v()["blocks"].as_array().expect("blocks") {
        let got = pdf::pdf_blocks(&v()["ebook"], c["ed"].as_str().expect("ed"), &v()["lib"]);
        let want: Vec<PdfBlock> = c["out"]
            .as_array()
            .expect("out")
            .iter()
            .map(block)
            .collect();
        assert_eq!(got, want, "{}", c["ed"]);
    }
}

fn run<F: std::future::Future>(f: F) -> F::Output {
    // The loaders below never wait, so one poll finishes the future.
    let w = std::task::Waker::noop();
    let mut cx = std::task::Context::from_waker(w);
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut cx) {
        std::task::Poll::Ready(v) => v,
        std::task::Poll::Pending => panic!("pending"),
    }
}

#[test]
fn ebook_pdf_for() {
    let imgs = v()["images"].as_array().expect("images");
    let img = |n: &str| b64(&imgs.iter().find(|x| x["name"] == n).expect("img")["in"]);
    let (r, s, b) = pdf::geist_bytes();
    for c in v()["forCases"].as_array().expect("cases") {
        let name = c["name"].as_str().expect("name");
        let loader = c["loader"].as_str().expect("loader").to_string();
        let l2 = loader.clone();
        let assets = run(pdf::pdf_assets(
            &c["brand"],
            |fam: String, w: u32| {
                let out: Option<Vec<u8>> = match (loader.as_str(), fam.as_str(), w) {
                    ("brand", "Brandy Sans", 700) => Some(b.to_vec()),
                    ("brand", "Body Face", 500) => Some(s.to_vec()),
                    ("brand", "Body Face", 400) => Some(r.to_vec()),
                    _ => None,
                };
                async move { out }
            },
            |url: String| {
                let out = match l2.as_str() {
                    "logo" => Some(img("testPng40")),
                    "brand" => Some(if url.contains("dark") {
                        img("jpegRgb")
                    } else {
                        img("testPng")
                    }),
                    _ => None,
                };
                async move { out }
            },
        ));
        let got = pdf::ebook_pdf_for(
            &v()["ebook"],
            c["ed"].as_str(),
            &c["brand"],
            &v()["lib"],
            &assets,
            c["year"].as_i64().map(|y| y as i32),
        );
        same_pdf(&got, &b64(&c["out"]), name);
    }
}
