//! The live Content Score (the app's `lib/score.ts`): measured from the draft text itself, against the top pages the
//! person chose. SEO side: terms in range, structure, keyword in title and headings, meta. AI-answers side: facts
//! covered, and whether the page answers the main question in its first paragraph. The browser recomputes it on every
//! keystroke; the server uses it when the customer's AI saves a draft (search_draft_save).
use crate::toolkit::js;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

fn arr(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn st(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn n(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.)
}
fn truthy(v: &Value) -> bool {
    js::truthy(v)
}

static QA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^Q:|^A:").expect("re"));
static TABLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[|-]").expect("re"));
static WORDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z0-9’'$%-]+").expect("re"));
static ALPHA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z]+").expect("re"));
static NONSPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\S+").expect("re"));
static VOWELS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[aeiouy]+").expect("re"));
static FINAL_E: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"e(?-u:\b)").expect("re"));

fn text_of(b: &Value) -> String {
    if b["kind"] == "table" {
        TABLE.replace_all(st(&b["text"]), " ").into_owned()
    } else {
        QA.replace_all(st(&b["text"]), "").into_owned()
    }
}

/// Counts a term and its plural ("reminder" / "reminders"), case-insensitive.
fn count_in(hay: &str, needle: &str) -> usize {
    let re = format!(r"(?i)(?-u:\b){}(s|es)?(?-u:\b)", regex::escape(needle));
    Regex::new(&re).map_or(0, |r| r.find_iter(hay).count())
}

/// `hash`: x = (x * 31 + code) >>> 0 over UTF-16 code units.
fn hash(s: &str) -> u32 {
    s.encode_utf16()
        .fold(0u32, |x, c| x.wrapping_mul(31).wrapping_add(u32::from(c)))
}

/// Sections to aim for: the chosen top pages' main-content sections (20th–80th percentile), at least 3–5.
pub fn heading_target(h: (f64, f64)) -> (f64, f64) {
    let lo = h.0.max(3.);
    (lo, (lo + 2.).max(5.).max(h.1))
}

/// Targets from the chosen top pages (top 3, 5 or 10, minus any excluded): (pool, words, headings).
pub fn basis(r: &Value, top: usize) -> (Vec<Value>, (f64, f64), (f64, f64)) {
    let pool: Vec<Value> = arr(&r["serp"])
        .iter()
        .filter(|x| truthy(&x["readable"]) && !truthy(&x["excluded"]) && !truthy(&x["mine"]))
        .take(top)
        .cloned()
        .collect();
    let mut words: Vec<f64> = pool.iter().map(|x| n(&x["words"])).collect();
    words.sort_by(f64::total_cmp);
    let mut heads: Vec<f64> = pool.iter().map(|x| n(&x["headings"])).collect();
    heads.sort_by(f64::total_cmp);
    let q = |a: &[f64], f: f64| -> f64 {
        if a.is_empty() {
            return 0.;
        }
        let i = js::round((a.len() - 1) as f64 * f).max(0.) as usize;
        a[i.min(a.len() - 1)]
    };
    let mut lo = js::round(q(&words, 0.2) / 100.) * 100.;
    let mut hi = js::round(q(&words, 0.8) / 100.) * 100.;
    // A few similar top pages give a range with equal ends ("600–600"): widen it to the middle ±15%, in fifties.
    let mid = (lo + hi) / 2.;
    if mid != 0. && hi - lo < 100f64.max(mid * 0.15) {
        lo = 50f64.max(js::round(mid * 0.85 / 50.) * 50.);
        hi = js::round(mid * 1.15 / 50.) * 50.;
    }
    (pool, (lo, hi), (q(&heads, 0.2), q(&heads, 0.8)))
}

/// Each top page's Content Score for a keyword (live research carries each page's measured score; the demo derives a
/// stable one from the URL), calibrated to `known` when the page is one of yours.
fn page_scores(r: &Value, keyword: &str, known: Option<f64>) -> Vec<(String, f64)> {
    let mut rows: Vec<(String, f64)> = arr(&r["serp"])
        .iter()
        .filter(|x| truthy(&x["readable"]) && !truthy(&x["mine"]))
        .map(|x| {
            let url = st(&x["url"]).to_owned();
            let s = x["score"]
                .as_f64()
                .unwrap_or_else(|| 55. + f64::from(hash(&format!("{url}{keyword}")) % 36));
            (url, s)
        })
        .collect();
    if arr(&r["serp"]).iter().any(|x| !x["score"].is_null()) {
        return rows;
    }
    if let Some(k) = known.filter(|k| *k != 0.) {
        let top5: Vec<f64> = rows.iter().take(5).map(|x| x.1).collect();
        let off = k - top5.iter().sum::<f64>() / (top5.len().max(1) as f64);
        for x in &mut rows {
            x.1 = js::round(x.1 + off).clamp(40., 96.);
        }
    }
    rows
}

fn kind_is(b: &Value, k: &str) -> bool {
    b["kind"] == k
}

/// `liveScore(p, blocks, facts, top, knownTopAvg)`, or None when the page has no research yet.
pub fn live_score(
    p: &Value,
    blocks: &[Value],
    facts: &[Value],
    top: usize,
    known: Option<f64>,
) -> Option<Value> {
    let r = &p["research"];
    if !truthy(r) {
        return None;
    }
    let (pool, bwords, bheads) = basis(r, top);
    let body = blocks
        .iter()
        .filter(|x| !kind_is(x, "h1"))
        .map(text_of)
        .collect::<Vec<_>>()
        .join("\n");
    let words = WORDS.find_iter(&body).count() as f64;
    let headings = blocks.iter().filter(|x| kind_is(x, "h2")).count() as f64;
    let paragraphs = blocks
        .iter()
        .filter(|x| kind_is(x, "p") || kind_is(x, "list"))
        .count() as f64;
    let images = blocks
        .iter()
        .filter(|x| kind_is(x, "image") || kind_is(x, "video"))
        .count() as f64;
    let target = match (bwords.0 + bwords.1) / 2. {
        t if t == 0. || t.is_nan() => 2000.,
        t => t,
    };
    // Term ranges are for a full-length page; scale them to this draft's length so a short draft isn't told to stuff terms.
    let scale = 1f64.min(0.15f64.max(words / target));
    let terms: Vec<Value> = arr(&r["terms"])
        .iter()
        .map(|t| {
            let min = 1f64.max(js::round(n(&t["min"]) * scale));
            let max = (min + 1.).max(js::round(n(&t["max"]) * scale));
            let count = count_in(&body, st(&t["term"])) as f64;
            let state = if count == 0. {
                "missing"
            } else if count < min {
                "low"
            } else if count > max {
                "high"
            } else {
                "ok"
            };
            json!({ "term": t["term"], "count": js::jnum(count), "min": js::jnum(min), "max": js::jnum(max), "state": state })
        })
        .collect();
    let lower = body.to_lowercase();
    let fact_rows: Vec<Value> = facts
        .iter()
        .map(|f| {
            let mut x = f.clone();
            x["covered"] = json!(
                arr(&f["keys"])
                    .iter()
                    .all(|k| lower.contains(&st(k).to_lowercase()))
            );
            x
        })
        .collect();
    let first_p = blocks
        .iter()
        .find(|x| kind_is(x, "p"))
        .map(|x| st(&x["text"]).to_lowercase())
        .unwrap_or_default();
    let keyword = st(&p["keyword"]).to_lowercase();
    let kw_words: Vec<&str> = keyword
        .split(' ')
        .filter(|w| w.chars().count() > 3)
        .collect();
    let stem = |w: &str| w.strip_suffix('s').unwrap_or(w).to_owned();
    let upfront = kw_words
        .iter()
        .filter(|w| first_p.contains(&stem(w)))
        .count()
        >= 2.min(kw_words.len());
    let title = blocks
        .iter()
        .find(|x| kind_is(x, "h1"))
        .map(|x| st(&x["text"]).to_lowercase())
        .unwrap_or_default();
    let keyword_in_title = kw_words.iter().all(|w| title.contains(&stem(w)));
    let keyword_in_headings = blocks
        .iter()
        .filter(|x| {
            kind_is(x, "h2")
                && kw_words
                    .iter()
                    .any(|w| st(&x["text"]).to_lowercase().contains(&stem(w)))
        })
        .count();
    let heading_range = heading_target(bheads);
    let para_range = (
        3f64.max(js::round(target / 220.)),
        5f64.max(js::round(target / 110.)),
    );
    let image_range = (2., 3. + f64::from(hash(&keyword_raw(p)) % 3));
    let in_range = |v: f64, (lo, hi): (f64, f64)| {
        if v >= lo && v <= hi {
            1.
        } else if v < lo {
            v / lo
        } else {
            hi / v
        }
    };
    let term_score = terms
        .iter()
        .map(|t| match st(&t["state"]) {
            "ok" => 1.,
            "low" | "high" => 0.5,
            _ => 0.,
        })
        .sum::<f64>()
        / (terms.len().max(1) as f64);
    let structure = (in_range(headings, heading_range)
        + 1f64.min(images / image_range.0)
        + if paragraphs >= 3. {
            1.
        } else {
            paragraphs / 3.
        })
        / 3.;
    let meta = p["outline"]["meta"]
        .as_str()
        .map_or(0, |m| m.encode_utf16().count());
    let on_page = (f64::from(u8::from(keyword_in_title))
        + f64::from(u8::from(keyword_in_headings > 0))
        + f64::from(u8::from((120..=160).contains(&meta))))
        / 3.;
    let seo = js::round(100. * (0.55 * term_score + 0.25 * structure + 0.2 * on_page));
    let ai = (!fact_rows.is_empty()).then(|| {
        let covered = fact_rows.iter().filter(|f| f["covered"] == true).count() as f64;
        js::round(
            100. * (0.7 * (covered / fact_rows.len() as f64) + 0.3 * f64::from(u8::from(upfront))),
        )
    });
    // The main keyword missing caps the score: nobody should see 90 for a page that never says what it's about.
    let main_missing = terms.first().is_some_and(|t| t["state"] == "missing");
    let total = (if main_missing { 69f64 } else { 100f64 }).min(match ai {
        None => seo,
        Some(a) => js::round(0.6 * seo + 0.4 * a),
    });
    // Readability (Flesch reading ease) over prose blocks; sentences over 30 words are listed so you can jump to them.
    let prose: Vec<&Value> = blocks.iter().filter(|x| kind_is(x, "p")).collect();
    let mut sentences: Vec<(Value, String)> = vec![];
    for x in &prose {
        for s in split_sentences(st(&x["text"])) {
            sentences.push((x["id"].clone(), s));
        }
    }
    let sw: Vec<f64> = sentences
        .iter()
        .map(|(_, s)| NONSPACE.find_iter(s).count() as f64)
        .collect();
    let syll = |w: &str| -> f64 {
        let l = w.to_lowercase();
        let l = FINAL_E.replace(&l, "");
        (VOWELS.find_iter(&l).count() as f64).max(1.)
    };
    let all_words: Vec<String> = prose
        .iter()
        .flat_map(|x| {
            ALPHA
                .find_iter(st(&x["text"]))
                .map(|m| m.as_str().to_owned())
                .collect::<Vec<_>>()
        })
        .collect();
    let avg_sentence = if sw.is_empty() {
        0.
    } else {
        sw.iter().sum::<f64>() / sw.len() as f64
    };
    let ease = js::round(
        206.835
            - 1.015 * avg_sentence
            - 84.6
                * (all_words.iter().map(|w| syll(w)).sum::<f64>()
                    / (all_words.len().max(1) as f64)),
    );
    let label = if ease >= 70. {
        "Easy"
    } else if ease >= 50. {
        "Fairly easy"
    } else if ease >= 30. {
        "Hard"
    } else {
        "Very hard"
    };
    let ps = page_scores(r, st(&p["keyword"]), known);
    let chosen: Vec<f64> = pool
        .iter()
        .map(|x| {
            ps.iter()
                .find(|(u, _)| u == st(&x["url"]))
                .map_or(60., |(_, s)| *s)
        })
        .collect();
    let long: Vec<Value> = sentences
        .iter()
        .zip(&sw)
        .filter(|(_, w)| **w > 30.)
        .map(|((id, s), _)| json!({ "blockId": id, "sentence": s }))
        .collect();
    let j = js::jnum;
    let pair = |(a, b): (f64, f64)| json!([j(a), j(b)]);
    Some(json!({
        "total": j(total), "seo": j(seo), "ai": ai.map(j),
        "topAvg": j(js::round(chosen.iter().sum::<f64>() / (chosen.len().max(1) as f64))),
        "topHigh": j(chosen.iter().copied().fold(0., f64::max)),
        "words": j(words), "headings": j(headings), "paragraphs": j(paragraphs), "images": j(images),
        "ranges": { "words": pair(bwords), "headings": pair(heading_range), "paragraphs": pair(para_range), "images": pair(image_range) },
        "terms": terms, "facts": fact_rows, "upfront": upfront, "keywordInTitle": keyword_in_title, "keywordInHeadings": keyword_in_headings,
        "reading": { "ease": j(ease.clamp(0., 100.)), "label": label, "avgSentence": j(js::round(avg_sentence)), "long": long },
    }))
}

fn keyword_raw(p: &Value) -> String {
    st(&p["keyword"]).to_owned()
}

/// `text.split(/(?<=[.!?])\s+/).filter(Boolean)`.
fn split_sentences(t: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        cur.push(c);
        if matches!(c, '.' | '!' | '?') && chars.peek().is_some_and(|n| n.is_whitespace()) {
            while chars.peek().is_some_and(|n| n.is_whitespace()) {
                chars.next();
            }
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}
