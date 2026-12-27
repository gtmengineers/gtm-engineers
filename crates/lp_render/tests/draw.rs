//! The pictures: Node's line fitting for 1:1 ads (vectors/pdf.json `fit`), and the drawn link preview and ad decode,
//! have the right size, and have words where the layout puts them (pixels can't match Node's renderers).
use gtm_lp_render::draw;
use serde_json::{Value, json};

fn v() -> Value {
    serde_json::from_str(include_str!("../vectors/pdf.json")).expect("vectors")
}

#[test]
fn fit_matches_node() {
    for c in v()["fit"].as_array().expect("fit") {
        let (lines, size) = draw::fit(
            c["t"].as_str().expect("t"),
            c["w"].as_f64().expect("w"),
            c["s"].as_f64().expect("s"),
            c["m"].as_u64().expect("m") as usize,
            c["mi"].as_f64().expect("mi"),
        );
        assert_eq!(json!(lines), c["out"]["lines"], "{} {}", c["t"], c["w"]);
        assert_eq!(
            size,
            c["out"]["size"].as_f64().expect("size"),
            "{} {}",
            c["t"],
            c["w"]
        );
    }
}

/// How many pixels in the box differ from the box's first pixel by more than `tol`.
fn busy(img: &image::RgbImage, x0: u32, y0: u32, x1: u32, y1: u32) -> usize {
    let mut n = 0;
    let bg = *img.get_pixel(x0, y0);
    for y in y0..y1 {
        for x in x0..x1 {
            let p = img.get_pixel(x, y);
            if (0..3)
                .map(|i| (p[i] as i32 - bg[i] as i32).abs())
                .max()
                .unwrap_or(0)
                > 60
            {
                n += 1;
            }
        }
    }
    n
}

fn tiny_png(w: u32, h: u32, c: [u8; 4]) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba(c));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png)
        .expect("png");
    out.into_inner()
}

#[test]
fn share_picture() {
    let input = json!({ "headline": "Close the books in three days", "accent": "not ten", "eyebrow": "For finance teams", "brand": "Fernway", "color": "#3b45e0", "logoUrl": "https://x/l.png", "where": "pages.fernway.com" });
    assert_eq!(
        draw::share_logo_url(&input).as_deref(),
        Some("https://x/l.png")
    );
    let png = draw::draw_share(&input, None);
    if let Ok(dir) = std::env::var("DRAW_OUT") {
        std::fs::write(format!("{dir}/share.png"), &png).expect("write");
        let t = json!({ "headline": "Acme closes the books in 3 days", "line": "Finance teams like yours cut close time by 40%.", "button": "See how" });
        for l in ["left", "over", "quote"] {
            let j = draw::draw_ad(
                &json!({ "brief": { "layout": l } }),
                &t,
                "wide",
                &json!({ "name": "Fernway", "colors": ["#3b45e0"] }),
                None,
                None,
            );
            std::fs::write(format!("{dir}/ad-{l}.jpg"), &j).expect("write");
        }
    }
    let img = image::load_from_memory(&png).expect("png").to_rgb8();
    assert_eq!((img.width(), img.height()), (draw::SHARE_W, draw::SHARE_H));
    assert!(busy(&img, 80, 64, 600, 120) > 400, "the brand mark");
    assert!(busy(&img, 80, 200, 700, 480) > 3000, "the headline");
    assert!(busy(&img, 130, 540, 500, 580) > 200, "where the page lives");
    let p = img.get_pixel(5, 300);
    assert!(
        p[2] > 180 && p[0] < 100,
        "the brand stripe on the left: {p:?}"
    );

    // A dark design page with a dark logo; a webp logo is skipped (Node too).
    let dark = json!({ "headline": "A much longer headline that needs to wrap across more than one line on the card", "accent": "", "eyebrow": "", "brand": "", "color": "#f59e0b", "bg": "#0b0b12", "ink": "#ffffff", "logoUrl": "https://x/l.png", "logoDarkUrl": "https://x/d.png", "where": "fernway.com/resources" });
    assert_eq!(
        draw::share_logo_url(&dark).as_deref(),
        Some("https://x/d.png")
    );
    let png = draw::draw_share(&dark, Some(&tiny_png(120, 40, [250, 250, 250, 255])));
    let img = image::load_from_memory(&png).expect("png").to_rgb8();
    assert!(img.get_pixel(300, 300)[0] < 60, "dark background");
    let p = img.get_pixel(160, 92);
    assert!(p[0] > 230 && p[1] > 230, "the logo drawn at the top: {p:?}");
    let webp = b"RIFF\0\0\0\0WEBPVP8 xxxxxxxx";
    assert_eq!(draw::sniff_image(webp), Some(("webp", "image/webp")));
    let _ = draw::draw_share(&dark, Some(webp));
}

#[test]
fn ad_pictures() {
    let brand = json!({ "name": "Fernway", "colors": ["#ffffff", "#3b45e0"] });
    assert_eq!(draw::ad_accent(&brand), "#3b45e0");
    assert_eq!(
        draw::ad_accent(&json!({ "colors": ["#eeeeee"] })),
        "#1f2a44"
    );
    let text = json!({ "headline": "Acme closes the books in 3 days", "line": "Finance teams like yours cut close time by 40%.", "button": "See how" });
    for layout in ["left", "over", "number", "quote"] {
        for size in ["wide", "square"] {
            let m = json!({ "brief": { "layout": layout } });
            let pic = tiny_png(64, 48, [20, 120, 60, 255]);
            let jpg = draw::draw_ad(
                &m,
                &text,
                size,
                &brand,
                Some(&pic),
                Some(&tiny_png(16, 16, [200, 0, 0, 255])),
            );
            let img = image::load_from_memory(&jpg).expect("jpeg").to_rgb8();
            assert_eq!(
                (img.width(), img.height()),
                draw::ad_size(size),
                "{layout} {size}"
            );
            let (w, h) = draw::ad_size(size);
            assert!(
                busy(&img, 0, 0, w / 2, h) > 2000,
                "{layout} {size}: words on the picture"
            );
            // The logo chip at the top right is white around a red middle.
            let s = (w as f64 * if size == "wide" { 0.06 } else { 0.09 }).round() as u32;
            let pad = (w as f64 * 0.06).round() as u32;
            let c = img.get_pixel(w - pad - s / 2, (pad as f64 * 0.5).round() as u32 + s / 2);
            assert!(c[0] > 150 && c[1] < 90, "{layout} {size}: logo {c:?}");
        }
    }
    // No picture: the accent fills the ad.
    let jpg = draw::draw_ad(
        &json!({ "brief": { "layout": "left" } }),
        &text,
        "wide",
        &brand,
        None,
        None,
    );
    let img = image::load_from_memory(&jpg).expect("jpeg").to_rgb8();
    let p = img.get_pixel(1150, 600);
    assert!(p[2] > 180 && p[0] < 100, "accent background: {p:?}");
}
