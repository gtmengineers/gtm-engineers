//! The plan a video is made from, checked and turned into fixed instructions.
//!
//! The customer's AI decides: which moments, each clip's title and hook, what to drop, where the speaker is in the
//! picture, words it misheard. This file never decides anything: it checks the AI's `plan.json` against the recording
//! (times inside it, lengths allowed, short texts), then works out the mechanical part the same way every time: kept
//! pieces snapped to whole words, pauses tightened, captions timed to the words in the brand's colour.
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub s: f64,
    pub e: f64,
    pub w: String,
}

/// `words.tsv` (start, end, word), as the recipe's listen step writes it.
pub fn read_words(tsv: &str) -> Vec<Word> {
    tsv.lines()
        .filter_map(|l| {
            let mut p = l.split('\t');
            let (s, e, w) = (p.next()?, p.next()?, p.next()?.trim());
            let (s, e) = (s.parse::<f64>().ok()?, e.parse::<f64>().ok()?);
            (!w.is_empty() && s.is_finite() && e.is_finite()).then(|| Word {
                s,
                e: e.max(s + 0.05),
                w: w.to_owned(),
            })
        })
        .collect()
}

/// The finished picture's size in pixels.
pub fn size_px(size: &str) -> (u32, u32) {
    match size {
        "1:1" => (1080, 1080),
        "16:9" => (1920, 1080),
        _ => (1080, 1920),
    }
}

fn r2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}
fn text(v: &Value, max: usize) -> String {
    let t: String = v
        .as_str()
        .unwrap_or("")
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    t.chars().take(max).collect()
}
fn num(v: &Value) -> Option<f64> {
    v.as_f64().filter(|x| x.is_finite())
}

/// What the customer chose before the plan was made.
#[derive(Debug, Clone)]
pub struct Limits {
    /// talk | webinar | finish
    pub kind: String,
    /// Shortest and longest clip in seconds (webinar clips).
    pub clip_secs: (f64, f64),
    pub max_clips: usize,
}

/// The AI's `plan.json` for footage (talking-head, webinar clips, a finished ad), checked. Returns the clean plan, or
/// one plain line saying what's wrong (sent back to the AI once to fix).
pub fn check_plan(raw: &Value, words: &[Word], lim: &Limits) -> Result<Value, String> {
    let end = words.last().map_or(0.0, |w| w.e);
    let list = raw["clips"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("plan.json needs a \"clips\" list with at least one clip")?;
    if list.len() > lim.max_clips {
        return Err(format!("at most {} clips", lim.max_clips));
    }
    let mut clips = vec![];
    for (i, c) in list.iter().enumerate() {
        let n = i + 1;
        let (Some(s), Some(e)) = (num(&c["start"]), num(&c["end"])) else {
            return Err(format!("clip {n}: start and end must be seconds"));
        };
        if s < 0.0 || e > end + 1.0 || e - s < 2.0 {
            return Err(format!(
                "clip {n}: start {s} and end {e} must be inside the recording (0 to {end:.1}) and at least 2 seconds apart"
            ));
        }
        let mut drop = vec![];
        for d in c["drop"].as_array().into_iter().flatten().take(40) {
            let (Some(a), Some(b)) = (num(&d[0]), num(&d[1])) else {
                return Err(format!("clip {n}: each drop is [start, end] in seconds"));
            };
            if a >= b || a < s - 0.5 || b > e + 0.5 {
                return Err(format!("clip {n}: drop [{a}, {b}] must be inside the clip"));
            }
            drop.push(json!([r2(a), r2(b)]));
        }
        let title = text(&c["title"], 80);
        if title.is_empty() {
            return Err(format!("clip {n}: needs a title"));
        }
        let mut clip = json!({
            "n": n, "title": title, "hook": text(&c["hook"], 48), "why": text(&c["why"], 160),
            "start": r2(s), "end": r2(e), "drop": drop,
            "speaker_x": r2(num(&c["speaker_x"]).unwrap_or(0.5).clamp(0.0, 1.0)),
        });
        let segs = segments(&clip, words, "tight");
        let secs: f64 = segs.iter().map(|x| x.e - x.s).sum();
        if segs.is_empty() || secs < 2.0 {
            return Err(format!("clip {n}: nothing is said between {s} and {e}"));
        }
        if lim.kind == "webinar" && (secs < lim.clip_secs.0 * 0.6 || secs > lim.clip_secs.1 * 1.25)
        {
            return Err(format!(
                "clip {n}: runs {secs:.0} seconds; the customer asked for {:.0} to {:.0}",
                lim.clip_secs.0, lim.clip_secs.1
            ));
        }
        clip["seconds"] = json!(secs.round());
        clip["text"] = json!(kept_text(&clip, words));
        clips.push(clip);
    }
    let fixes: Vec<Value> = raw["fixes"]
        .as_array()
        .into_iter()
        .flatten()
        .take(40)
        .filter_map(|f| {
            let (h, m) = (text(&f["heard"], 60), text(&f["meant"], 60));
            (!h.is_empty() && !m.is_empty() && h != m).then(|| json!({ "heard": h, "meant": m }))
        })
        .collect();
    Ok(json!({ "clips": clips, "fixes": fixes, "notes": text(&raw["notes"], 200) }))
}

/// How long one shot can be, in seconds: Seedance 2.5's own limit (fal's API schema, "4 to 30 seconds").
pub const SHOT_SECS: (u32, u32) = (4, 30);

/// The AI's storyboard for "Recreate a video ad", checked: up to 8 shots of 4 to 30 seconds.
pub fn check_board(raw: &Value) -> Result<Value, String> {
    let list = raw["shots"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("plan.json needs a \"shots\" list")?;
    if list.len() > 8 {
        return Err("at most 8 shots".into());
    }
    let mut shots = vec![];
    for (i, s) in list.iter().enumerate() {
        let n = i + 1;
        let shows = text(&s["shows"], 300);
        if shows.len() < 12 {
            return Err(format!("shot {n}: say what the camera shows"));
        }
        let says = text(&s["says"], 260);
        if says.split_whitespace().count() > 32 {
            return Err(format!("shot {n}: at most 32 spoken words"));
        }
        let secs = num(&s["seconds"])
            .unwrap_or(5.0)
            .round()
            .clamp(f64::from(SHOT_SECS.0), f64::from(SHOT_SECS.1));
        shots.push(json!({ "n": n, "seconds": secs, "shows": shows, "says": says, "onscreen": text(&s["onscreen"], 60) }));
    }
    Ok(json!({
        "shots": shots,
        "reference": { "hook": text(&raw["reference"]["hook"], 160), "why": text(&raw["reference"]["why"], 300), "seconds": num(&raw["reference"]["seconds"]).unwrap_or(0.0).round() },
        "notes": text(&raw["notes"], 200),
    }))
}

/// A presenter's script in pieces of up to ~28 words (about 11 seconds), at sentence ends where possible (the app's
/// `piecesOf`).
pub fn pieces_of(script: &str, max: usize) -> Vec<String> {
    let s = script.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut sentences: Vec<String> = vec![];
    let mut cur = String::new();
    for ch in s.chars() {
        cur.push(ch);
        if matches!(ch, '.' | '!' | '?') {
            sentences.push(std::mem::take(&mut cur));
        }
    }
    if !cur.trim().is_empty() {
        sentences.push(cur);
    }
    // Closing quotes and the like stay with their sentence.
    let mut out: Vec<String> = vec![];
    let mut cur = String::new();
    for s0 in sentences {
        let s = s0.trim();
        if s.is_empty() {
            continue;
        }
        if !cur.is_empty() && format!("{cur} {s}").split(' ').count() > max {
            out.push(std::mem::take(&mut cur));
            cur = s.to_owned();
        } else if cur.is_empty() {
            cur = s.to_owned();
        } else {
            cur = format!("{cur} {s}");
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out.into_iter()
        .flat_map(|p| {
            let w: Vec<&str> = p.split(' ').collect();
            if w.len() <= max + 6 {
                vec![p]
            } else {
                w.chunks(max).map(|c| c.join(" ")).collect()
            }
        })
        .collect()
}

/// One kept piece of the recording, and how far it pushes in (1 = not at all).
#[derive(Debug, Clone, PartialEq)]
pub struct Seg {
    pub s: f64,
    pub e: f64,
    pub zoom: f64,
}

fn kept_words<'a>(clip: &Value, words: &'a [Word]) -> Vec<&'a Word> {
    let (s, e) = (
        clip["start"].as_f64().unwrap_or(0.0),
        clip["end"].as_f64().unwrap_or(0.0),
    );
    let drops: Vec<(f64, f64)> = clip["drop"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| Some((d[0].as_f64()?, d[1].as_f64()?)))
        .collect();
    words
        .iter()
        .filter(|w| {
            let mid = f64::midpoint(w.s, w.e);
            mid >= s - 0.05 && mid <= e + 0.05 && !drops.iter().any(|(a, b)| mid >= *a && mid <= *b)
        })
        .collect()
}
fn kept_text(clip: &Value, words: &[Word]) -> String {
    kept_words(clip, words)
        .iter()
        .map(|w| w.w.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The pieces of the recording a clip keeps: whole words only, dropped parts out, pauses longer than the pace allows
/// closed. Every other piece pushes in slightly so a cut reads as a change of shot, not a glitch.
pub fn segments(clip: &Value, words: &[Word], pace: &str) -> Vec<Seg> {
    let gap = if pace == "natural" { 0.9 } else { 0.45 };
    let (lead, tail) = (0.08, 0.16);
    let kept = kept_words(clip, words);
    let mut runs: Vec<(f64, f64)> = vec![];
    for (i, w) in kept.iter().enumerate() {
        // Joined to the word before only when nothing was dropped between them and the pause is short.
        let joined = i > 0 && w.s - kept[i - 1].e <= gap && {
            let prev = kept[i - 1];
            !words
                .iter()
                .any(|x| x.s > prev.s && x.s < w.s && !std::ptr::eq(x, prev))
        };
        match runs.last_mut() {
            Some(r) if joined => r.1 = w.e,
            _ => runs.push((w.s, w.e)),
        }
    }
    let merged = runs;
    let n = merged.len();
    (0..n)
        .map(|i| {
            let (s, e) = merged[i];
            let floor = if i == 0 { 0.0 } else { merged[i - 1].1 + tail };
            let s2 = (s - lead).max(floor).max(0.0);
            // A single short word still gets time to be seen (never into the next kept word).
            let want = (e + tail).max(s + 0.45);
            let e2 = if i + 1 < n {
                want.min(merged[i + 1].0 - lead).max(e)
            } else {
                want + 0.1
            };
            // Never into a word that was dropped: the cut sits in the silence beside it.
            let before = words.iter().rev().find(|x| x.e <= s + 0.01).map(|x| x.e);
            let after = words.iter().find(|x| x.s >= e - 0.01).map(|x| x.s);
            let s2 = before.map_or(s2, |b| s2.max(b.min(s)));
            let e2 = after.map_or(e2, |a| e2.min(a.max(e)));
            Seg {
                s: r2(s2.min(s)),
                e: r2(e2),
                zoom: if i % 2 == 1 { 1.06 } else { 1.0 },
            }
        })
        .collect()
}

/// A clip's words on the finished clip's own clock, with the AI's corrections applied.
pub fn timed_words(clip: &Value, words: &[Word], segs: &[Seg], fixes: &Value) -> Vec<Word> {
    let mut out: Vec<Word> = vec![];
    let mut at = 0.0;
    let kept = kept_words(clip, words);
    for g in segs {
        for w in kept.iter().filter(|w| {
            let mid = f64::midpoint(w.s, w.e);
            mid >= g.s && mid <= g.e
        }) {
            out.push(Word {
                s: r2(at + (w.s - g.s).max(0.0)),
                e: r2(at + (w.e - g.s).min(g.e - g.s)),
                w: w.w.clone(),
            });
        }
        at += g.e - g.s;
    }
    apply_fixes(&mut out, fixes);
    out
}

fn bare(w: &str) -> String {
    w.chars()
        .filter(|c| c.is_alphanumeric() || *c == '\'')
        .collect::<String>()
        .to_lowercase()
}

/// "heard" → "meant", wherever the heard words appear in a row (punctuation and capitals ignored). The corrected words
/// share the time of the ones they replace.
fn apply_fixes(words: &mut Vec<Word>, fixes: &Value) {
    for f in fixes.as_array().into_iter().flatten() {
        let heard: Vec<String> = f["heard"]
            .as_str()
            .unwrap_or("")
            .split_whitespace()
            .map(bare)
            .filter(|x| !x.is_empty())
            .collect();
        let meant: Vec<&str> = f["meant"]
            .as_str()
            .unwrap_or("")
            .split_whitespace()
            .collect();
        if heard.is_empty() || meant.is_empty() {
            continue;
        }
        let mut i = 0;
        while i + heard.len() <= words.len() {
            if (0..heard.len()).all(|k| bare(&words[i + k].w) == heard[k]) {
                let (s, e) = (words[i].s, words[i + heard.len() - 1].e);
                // Punctuation that ended the heard words stays at the end.
                let last = &words[i + heard.len() - 1].w;
                let punct: String = last
                    .chars()
                    .rev()
                    .take_while(|c| matches!(c, '.' | ',' | '!' | '?' | ';' | ':'))
                    .collect();
                let step = (e - s) / meant.len() as f64;
                let new: Vec<Word> = meant
                    .iter()
                    .enumerate()
                    .map(|(k, m)| Word {
                        s: r2(s + step * k as f64),
                        e: r2(s + step * (k + 1) as f64),
                        w: if k + 1 == meant.len()
                            && !m.ends_with(|c: char| c.is_ascii_punctuation())
                        {
                            format!("{m}{punct}")
                        } else {
                            (*m).to_owned()
                        },
                    })
                    .collect();
                let n = new.len();
                words.splice(i..i + heard.len(), new);
                i += n;
            } else {
                i += 1;
            }
        }
    }
}

fn ass_time(t: f64) -> String {
    let cs = (t.max(0.0) * 100.0).round() as u64;
    format!(
        "{}:{:02}:{:02}.{:02}",
        cs / 360_000,
        (cs / 6000) % 60,
        (cs / 100) % 60,
        cs % 100
    )
}
fn ass_text(t: &str) -> String {
    t.chars()
        .filter(|c| !matches!(c, '{' | '}' | '\\') && !c.is_control())
        .collect()
}
/// "#RRGGBB" → (r, g, b); anything else is our blue.
pub fn rgb(hex: &str) -> (u8, u8, u8) {
    let h = hex.trim().trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or(""), 16).ok();
    match (h.len(), p(0), p(2), p(4)) {
        (6, Some(r), Some(g), Some(b)) => (r, g, b),
        _ => (0x1a, 0x7a, 0xf2),
    }
}
fn ass_colour((r, g, b): (u8, u8, u8)) -> String {
    format!("&H00{b:02X}{g:02X}{r:02X}")
}
fn luma((r, g, b): (u8, u8, u8)) -> f64 {
    0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b)
}

/// The hook in at most three lines of about 20 letters.
fn hook_lines(hook: &str) -> String {
    let mut lines: Vec<String> = vec![String::new()];
    for w in hook.split_whitespace() {
        let n = lines.len();
        let cur = lines.last_mut().expect("line");
        if !cur.is_empty() && cur.chars().count() + w.chars().count() + 1 > 20 && n < 3 {
            lines.push(w.to_owned());
        } else {
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(w);
        }
    }
    lines.join("\\N")
}

/// Captions for one clip as an ASS file: two or three words at a time, low in the picture, the word being said in the
/// brand's colour; the hook in a brand-coloured box at the top for the first three seconds. Fixed sizes and places per
/// picture size, so every video of a company looks the same.
pub fn captions_ass(
    words: &[Word],
    hook: &str,
    brand: &str,
    size: &str,
    captions: bool,
    total: f64,
) -> String {
    let (w, h) = size_px(size);
    let brand_rgb = rgb(brand);
    // The said word needs to stand out on white letters: a brand colour too dark or too pale gives way to yellow.
    let l = luma(brand_rgb);
    let hi = if (70.0..=200.0).contains(&l) {
        brand_rgb
    } else {
        (0xff, 0xd6, 0x0a)
    };
    let hook_ink = if l > 150.0 {
        (0x10, 0x10, 0x10)
    } else {
        (0xff, 0xff, 0xff)
    };
    let (cap_px, margin_v, hook_px, hook_top) = match size {
        "16:9" => (62, 70, 58, 60),
        "1:1" => (68, 110, 62, 70),
        _ => (82, 540, 64, 170),
    };
    let side = w / 14;
    let mut o = String::new();
    o.push_str(&format!("[Script Info]\nScriptType: v4.00+\nPlayResX: {w}\nPlayResY: {h}\nWrapStyle: 2\nScaledBorderAndShadow: yes\n\n"));
    o.push_str("[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n");
    o.push_str(&format!("Style: Cap,Arial,{cap_px},&H00FFFFFF,&H00FFFFFF,&H00101010,&H80000000,-1,0,0,0,100,100,0,0,1,6,2,2,{side},{side},{margin_v},1\n"));
    o.push_str(&format!("Style: Hook,Arial,{hook_px},{},{},{},{},-1,0,0,0,100,100,0,0,3,16,0,8,{side},{side},{hook_top},1\n\n", ass_colour(hook_ink), ass_colour(hook_ink), ass_colour(brand_rgb), ass_colour(brand_rgb)));
    o.push_str("[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n");
    let hook = ass_text(hook);
    if !hook.trim().is_empty() {
        o.push_str(&format!(
            "Dialogue: 1,{},{},Hook,,0,0,0,,{{\\fad(120,180)}}{}\n",
            ass_time(0.0),
            ass_time(total.min(3.0)),
            hook_lines(&hook)
        ));
    }
    if !captions {
        return o;
    }
    // Groups: up to 3 words or 18 letters, never across a sentence end or a pause.
    let mut groups: Vec<Vec<&Word>> = vec![];
    for wd in words {
        let new = match groups.last() {
            None => true,
            Some(g) => {
                let last = g.last().expect("word");
                let letters: usize = g.iter().map(|x| x.w.chars().count() + 1).sum();
                g.len() >= 3
                    || letters + wd.w.chars().count() > 18
                    || wd.s - last.e > 0.45
                    || last.w.ends_with(['.', '!', '?'])
            }
        };
        if new {
            groups.push(vec![wd]);
        } else {
            groups.last_mut().expect("group").push(wd);
        }
    }
    let white = "&HFFFFFF&";
    let hi = format!("&H{:02X}{:02X}{:02X}&", hi.2, hi.1, hi.0);
    for (gi, g) in groups.iter().enumerate() {
        let next = groups.get(gi + 1).map(|n| n[0].s);
        for (k, wd) in g.iter().enumerate() {
            let from = wd.s;
            let to = if k + 1 < g.len() {
                g[k + 1].s
            } else {
                // The last word stays until the next group, unless a pause follows.
                match next {
                    Some(n) if n - wd.e < 0.4 => n,
                    _ => (wd.e + 0.25).min(next.unwrap_or(total.max(wd.e + 0.25))),
                }
            };
            if to <= from {
                continue;
            }
            let line: Vec<String> = g
                .iter()
                .enumerate()
                .map(|(j, x)| {
                    let t = ass_text(&x.w);
                    if j == k {
                        format!("{{\\c{hi}}}{t}{{\\c{white}}}")
                    } else {
                        t
                    }
                })
                .collect();
            o.push_str(&format!(
                "Dialogue: 0,{},{},Cap,,0,0,0,,{}\n",
                ass_time(from),
                ass_time(to),
                line.join(" ")
            ));
        }
    }
    o
}

/// How much of the script was said, in order (0–1): the app's word check for made videos.
pub fn word_score(meant: &str, heard: &str) -> f64 {
    let a: Vec<String> = meant
        .split_whitespace()
        .map(bare)
        .filter(|x| !x.is_empty())
        .collect();
    let b: Vec<String> = heard
        .split_whitespace()
        .map(bare)
        .filter(|x| !x.is_empty())
        .collect();
    if a.is_empty() {
        return 1.0;
    }
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            d[i][j] = if a[i - 1] == b[j - 1] {
                d[i - 1][j - 1] + 1
            } else {
                d[i - 1][j].max(d[i][j - 1])
            };
        }
    }
    d[a.len()][b.len()] as f64 / a.len() as f64
}
