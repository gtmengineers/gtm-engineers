//! The checks every picture gets (Node `illustrate.ts` checks and `eyes.ts`): the words read back by an AI that can
//! see, the colors measured against the brand's, the brand look judged. Who looks: the server's AI, then the backup.

use super::{Brand, Ig};
use crate::toolkit::js;
use crate::write::t;
use image::imageops::FilterType;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

/// The AIs that can look, in order: "your-ai" (the server's AI) then "backup".
pub struct Eyes {
    pub order: Vec<&'static str>,
    ig: Ig,
    company: String,
}
/// Smaller pictures for looking: at most 1080 px wide, as JPEG. A picture this server can't read goes as it is.
fn for_looking(b: &[u8]) -> Vec<u8> {
    let Ok(img) = image::load_from_memory(b) else {
        return b.to_vec();
    };
    let img = if img.width() > 1080 {
        img.resize(1080, u32::MAX, FilterType::Lanczos3)
    } else {
        img
    };
    let mut out = std::io::Cursor::new(Vec::new());
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85);
    match image::DynamicImage::ImageRgb8(img.to_rgb8()).write_with_encoder(enc) {
        Ok(()) => out.into_inner(),
        Err(_) => b.to_vec(),
    }
}
impl Eyes {
    pub fn new(ig: &Ig, company: &str) -> Self {
        let mut order = vec![];
        if ig.ai.ready() {
            order.push("your-ai");
        }
        if ig.maker.live(company) {
            order.push("backup");
        }
        Self {
            order,
            ig: ig.clone(),
            company: company.into(),
        }
    }
    /// The first that answers: (text, who looked).
    pub async fn see(
        &self,
        prompt: &str,
        images: &[Vec<u8>],
    ) -> Result<(String, &'static str), String> {
        if self.order.is_empty() {
            return Err("No AI is connected to check the picture".into());
        }
        let small: Vec<Vec<u8>> = images.iter().map(|b| for_looking(b)).collect();
        let mut last = "Couldn't check the picture".to_owned();
        for by in &self.order {
            let r = if *by == "your-ai" {
                self.ig.ai.see(prompt, &small).await
            } else {
                self.ig
                    .maker
                    .see_backup(&self.company, prompt, &small)
                    .await
            };
            match r {
                // An answer that says it couldn't see the picture at all: the next one looks (eyes.ts CANT_SEE).
                Ok(text)
                    if CANT_SEE.is_match(&text)
                        && !text.chars().take(400).any(|c| c == '[' || c == '{') =>
                {
                    last = "Couldn't look at the picture".into();
                }
                Ok(text) => return Ok((text, by)),
                Err(e) => last = e,
            }
        }
        Err(last)
    }
}

fn check(ok: bool, note: impl Into<String>) -> Value {
    json!({ "ok": ok, "note": note.into() })
}
fn with_by(mut v: Value, by: Option<&str>) -> Value {
    if let Some(b) = by {
        v["by"] = json!(b);
    }
    v
}

/// An answer that says it couldn't see the picture at all (Node `CANT_SEE`).
pub static CANT_SEE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(could ?n[o']t|can ?n[o']t|unable to|failed to) (be )?(load|open|read|view|see|access|process)[^.]{0,40}(image|file|picture|attachment)|image \d+ (could not|couldn't) be loaded|rejected the (file|image)|no image (was )?(attached|provided|found)").expect("re")
});
static NOT_ALNUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z0-9]+").expect("re"));
static ARRAY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\[.*\]").expect("re"));
static OBJECT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\{.*\}").expect("re"));
fn norm(s: &str) -> String {
    let s: String = s
        .to_lowercase()
        .nfkd()
        .filter(|c| *c != '’' && *c != '\'')
        .collect();
    js::trim(&NOT_ALNUM.replace_all(&s, " ")).to_owned()
}
fn tokens(ss: &[String]) -> Vec<String> {
    ss.iter()
        .flat_map(|s| norm(s).split(' ').map(str::to_owned).collect::<Vec<_>>())
        .filter(|t| crate::write::len16(t) > 1 || t.chars().any(|c| c.is_ascii_digit()))
        .collect()
}

/// The words: the AI reads the picture back and every expected word must be there (Node also checks the spelling with
/// two OCR passes; this server has no OCR reader, so that part is left out).
pub async fn check_text(img: &[u8], words: &[String], eyes: &Eyes) -> Value {
    let out = match eyes
        .see(
            "Transcribe every piece of text in image 1, exactly as it is drawn, letter by letter, including small text. Do NOT correct spelling, grammar or typos: if a word is misspelled in the image, write it misspelled. Reply with ONLY a JSON array of strings, one per separate text item, and nothing else.",
            &[img.to_vec()],
        )
        .await
    {
        Ok(o) => o,
        // Nobody could look: not checked, and it says so (a checker that can't run never blocks a slide).
        Err(e) => {
            let mut v = check(
                true,
                format!(
                    "Words not checked: {}",
                    if e.is_empty() { "no one could look" } else { e.as_str() }
                ),
            );
            v["unchecked"] = json!(true);
            return v;
        }
    };
    let (text, by) = out;
    let read: Vec<Value> =
        match serde_json::from_str::<Value>(ARRAY.find(&text).map_or("[]", |m| m.as_str())) {
            Ok(Value::Array(a)) => a,
            _ => {
                let mut v = check(true, "Words not checked: the answer couldn't be read");
                v["unchecked"] = json!(true);
                return with_by(v, Some(by));
            }
        };
    let read_s: Vec<String> = read.iter().map(t).collect();
    let mut got: Vec<String> = vec![];
    for x in tokens(&read_s) {
        if !got.contains(&x) {
            got.push(x);
        }
    }
    let want = tokens(words);
    let mut missing: Vec<String> = vec![];
    for x in &want {
        if !got.contains(x) && !missing.contains(x) {
            missing.push(x.clone());
        }
    }
    let extra: Vec<&String> = got
        .iter()
        .filter(|x| {
            !want.contains(x)
                && crate::write::len16(x) > 2
                && !x.chars().all(|c| c.is_ascii_digit())
        })
        .collect();
    let mut r = if !missing.is_empty() {
        check(
            false,
            format!(
                "Words wrong or missing: {}",
                missing
                    .iter()
                    .take(8)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        )
    } else if extra.len() > 4 {
        check(
            false,
            format!(
                "Extra words appeared: {}",
                extra
                    .iter()
                    .take(6)
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        )
    } else {
        let mut uniq: Vec<&String> = vec![];
        for w in &want {
            if !uniq.contains(&w) {
                uniq.push(w);
            }
        }
        // The app also checks spelling with two OCR passes; this server has none, so it says so (Node: presence ok
        // without the OCR answer).
        check(
            true,
            format!("All {} words match · spelling not checked", uniq.len()),
        )
    };
    r["read"] = json!(read);
    with_by(r, Some(by))
}

const NEVER: [&str; 1] =
    ["Drawn or photographed people with faces (simple person icons and silhouettes are fine)"];

/// Does it look like this brand? Scored 1–5; a broken don't always fails; 3 or more passes.
pub async fn check_brand(img: &[u8], refs: &[Vec<u8>], brand: &Brand, eyes: &Eyes) -> Value {
    let mut ask = vec![
        format!(
            "You are a strict brand reviewer for {}. Image 1 is a new infographic.{}",
            brand.name,
            if refs.is_empty() {
                String::new()
            } else {
                format!(
                    " Images 2 to {} are examples of the brand's look. They may be plain drafts: compare colours, mood and style family with them, not the level of polish, the illustration or the layout.",
                    refs.len() + 1
                )
            }
        ),
        format!(
            "Brand colors: {}. Fonts: headlines like {}, body like {}, though the infographic's chosen style may use its own typeface; short handwritten notes are part of the house style and are fine.",
            brand.colors.join(", "),
            brand.head,
            brand.body
        ),
    ];
    ask.extend(brand.dos.iter().map(|d| format!("Do: {d}")));
    ask.extend(brand.donts.iter().map(|d| format!("Don't: {d}")));
    ask.extend(NEVER.iter().map(|d| format!("Never: {d}")));
    ask.extend([
        "Judge image 1 only on brand consistency: colors, type, finish, overall look versus the examples, and the do's and don'ts. Ignore the words' meaning. The do's are guidance: a missed one lowers the score by one point at most.".to_owned(),
        "The title, the slide number (like 3/9), the website and \"Swipe →\" are required parts of the design: they are not signatures, watermarks or logos.".into(),
        "Only report a guideline as broken if you can point to the exact thing in image 1 that breaks it. Do not list guidelines that are followed. Lighter tints and darker shades of a brand color count as that brand color.".into(),
        "Score: 5 = clearly the same brand; 4 = the same brand, small differences; 3 = recognisably the brand, with clear differences; 2 = mostly another brand; 1 = a different brand.".into(),
        r#"Reply with ONLY JSON: {"score": 1-5, "broken": [{"rule": "the guideline, quoted", "evidence": "what in image 1 breaks it"}], "notes": "one short sentence"}"#.into(),
    ]);
    let mut images = vec![img.to_vec()];
    images.extend(refs.iter().take(3).cloned());
    let (text, by) = match eyes.see(&ask.join("\n"), &images).await {
        Ok(o) => o,
        Err(e) => {
            return check(
                false,
                if e.is_empty() {
                    "Couldn't judge the brand look".into()
                } else {
                    e
                },
            );
        }
    };
    let j: Value = match serde_json::from_str(OBJECT.find(&text).map_or("{}", |m| m.as_str())) {
        Ok(v) => v,
        Err(_) => return with_by(check(false, "Couldn't judge the brand look"), Some(by)),
    };
    let score = js::to_number(&j["score"]);
    let score = if score.is_nan() { 0. } else { score };
    let required = Regex::new(r"(?i)required parts|not signatures").expect("re");
    let broken: Vec<(String, String)> = j["broken"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|b| {
            Some((
                b["rule"].as_str()?.to_owned(),
                b["evidence"].as_str()?.to_owned(),
            ))
        })
        .filter(|(rule, ev)| crate::write::len16(js::trim(ev)) > 8 && !required.is_match(rule))
        .collect();
    let colour = Regex::new(r"(?i)colou?r").expect("re");
    let dont = Regex::new(r"(?i)^\s*(don'?t|never)\b").expect("re");
    let hard: Vec<&(String, String)> = broken
        .iter()
        .filter(|(rule, _)| !colour.is_match(rule))
        .filter(|(rule, _)| {
            dont.is_match(rule)
                || brand.donts.iter().any(|d| {
                    rule.to_lowercase()
                        .contains(&js::slice(&d.to_lowercase(), 18))
                })
        })
        .collect();
    let mut r = if !hard.is_empty() {
        check(
            false,
            format!(
                "Breaks the brand guidelines: {}",
                hard.iter()
                    .take(2)
                    .map(|(r, e)| format!("{r} ({e})"))
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        )
    } else if score >= 3. {
        let soft = if broken.is_empty() {
            String::new()
        } else {
            format!(
                " · could be closer: {}",
                broken
                    .iter()
                    .take(2)
                    .map(|(r, _)| r.as_str())
                    .collect::<Vec<_>>()
                    .join("; ")
            )
        };
        check(
            true,
            format!("Looks like {} ({}/5){soft}", brand.name, js::num_str(score)),
        )
    } else {
        let notes = if j["notes"].is_null() {
            String::new()
        } else {
            t(&j["notes"])
        };
        check(
            false,
            js::trim(&format!(
                "Doesn't look enough like {} ({}/5): {notes}",
                brand.name,
                js::num_str(score)
            ))
            .to_owned(),
        )
    };
    r["score"] = js::jnum(score);
    with_by(r, Some(by))
}

fn hsv(r: u8, g: u8, b: u8) -> (f64, f64, f64) {
    let (r, g, b) = (r as f64 / 255., g as f64 / 255., b as f64 / 255.);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    let mut h = 0.;
    if d != 0. {
        h = if mx == r {
            ((g - b) / d) % 6.
        } else if mx == g {
            (b - r) / d + 2.
        } else {
            (r - g) / d + 4.
        };
        h *= 60.;
        if h < 0. {
            h += 360.;
        }
    }
    (h, if mx != 0. { d / mx } else { 0. }, mx)
}

/// Strong colors in the picture must sit within 14° of a brand color's hue; grays, whites, tints and shades pass.
pub fn check_colour(img: &[u8], palette: &[String]) -> Value {
    let hues: Vec<f64> = palette
        .iter()
        .filter_map(|p| u32::from_str_radix(p.trim_start_matches('#'), 16).ok())
        .map(|n| hsv((n >> 16) as u8, (n >> 8 & 255) as u8, (n & 255) as u8))
        .filter(|c| c.1 > 0.12 && c.2 > 0.15)
        .map(|c| c.0)
        .collect();
    if hues.is_empty() {
        return check(true, "Brand colors are neutral");
    }
    let arc = |a: f64, b: f64| {
        let d = ((b - a) % 360. + 360.) % 360.;
        if d <= 180. { (a, d) } else { (b, 360. - d) }
    };
    let mut arcs = vec![];
    for (i, a) in hues.iter().enumerate() {
        for b in &hues[i + 1..] {
            let (from, d) = arc(*a, *b);
            if d > 0. && d <= 75. {
                arcs.push((from, d));
            }
        }
    }
    let between = |h: f64| {
        arcs.iter()
            .any(|(from, d)| ((h - from) % 360. + 360.) % 360. <= *d)
    };
    let Ok(pic) = image::load_from_memory(img) else {
        return check(false, "The picture couldn't be read");
    };
    let px = pic.resize_exact(108, 135, FilterType::Lanczos3).to_rgb8();
    let (mut strong, mut off) = (0u32, 0u32);
    for p in px.pixels() {
        let (h, s, v) = hsv(p[0], p[1], p[2]);
        if s < 0.3 || v < 0.25 {
            continue;
        }
        strong += 1;
        let dist = hues
            .iter()
            .map(|x| (x - h).abs().min(360. - (x - h).abs()))
            .fold(f64::INFINITY, f64::min);
        if dist > 14. && !between(h) {
            off += 1;
        }
    }
    let share = if strong > 0 {
        off as f64 / strong as f64
    } else {
        0.
    };
    if share > 0.12 {
        check(
            false,
            format!(
                "{}% of the color is off-brand",
                js::num_str(js::round(share * 100.))
            ),
        )
    } else {
        check(true, "Colors match the brand")
    }
}
