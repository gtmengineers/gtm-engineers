//! Section layouts (Node `lib/lp-layouts.ts`): each section kind has a few named layouts, drawn by the renderer as kind +
//! layout. The first layout of a kind is its default, so pages saved before layouts existed render unchanged.

use serde_json::{Value, json};
use std::sync::LazyLock;

/// One layout of a kind; `uses`: the fields it shows (the rest are kept).
#[derive(Debug, Clone)]
pub struct LayoutDef {
    pub key: &'static str,
    pub name: &'static str,
    pub hint: &'static str,
    pub uses: Vec<&'static str>,
}
impl LayoutDef {
    pub fn to_json(&self) -> Value {
        json!({ "key": self.key, "name": self.name, "hint": self.hint, "uses": self.uses })
    }
}

const HERO_WORDS: &[&str] = &[
    "eyebrow", "headline", "accent", "sub", "button", "link", "button2", "link2", "note",
];
const SHOT: &[&str] = &["shot_title", "kpis", "rows", "image"];

fn l(
    key: &'static str,
    name: &'static str,
    hint: &'static str,
    uses: &[&'static str],
) -> LayoutDef {
    LayoutDef {
        key,
        name,
        hint,
        uses: uses.to_vec(),
    }
}
fn cat(parts: &[&[&'static str]]) -> Vec<&'static str> {
    parts.iter().flat_map(|p| p.iter().copied()).collect()
}
fn lv(
    key: &'static str,
    name: &'static str,
    hint: &'static str,
    uses: Vec<&'static str>,
) -> LayoutDef {
    LayoutDef {
        key,
        name,
        hint,
        uses,
    }
}

/// Every kind's layouts, in order (`LAYOUTS`).
pub static LAYOUTS: LazyLock<Vec<(&'static str, Vec<LayoutDef>)>> = LazyLock::new(|| {
    let mut all = vec![
        (
            "nav",
            vec![
                l(
                    "pills",
                    "Section links",
                    "Logo, links as pills, button",
                    &["links", "button", "link"],
                ),
                l(
                    "simple",
                    "Logo + button",
                    "Nothing to click away to",
                    &["button", "link"],
                ),
                l(
                    "links",
                    "Plain links",
                    "Logo, text links, button",
                    &["links", "button", "link"],
                ),
                l(
                    "notice",
                    "With announcement bar",
                    "A strip on top for the offer",
                    &["notice", "links", "button", "link"],
                ),
            ],
        ),
        (
            "hero",
            vec![
                lv(
                    "split",
                    "Split · product shot",
                    "Words left, product right",
                    cat(&[HERO_WORDS, &["illo"], SHOT]),
                ),
                lv(
                    "center",
                    "Centered · shot below",
                    "Big headline, product underneath",
                    cat(&[HERO_WORDS, SHOT]),
                ),
                l(
                    "form",
                    "Form in the hero",
                    "Demo request without scrolling",
                    &[
                        "eyebrow",
                        "headline",
                        "accent",
                        "sub",
                        "points",
                        "form_title",
                        "fields",
                        "button",
                        "note",
                    ],
                ),
                lv(
                    "logos",
                    "Headline + logo wall",
                    "Proof right under the promise",
                    cat(&[HERO_WORDS, &["logos"]]),
                ),
                lv(
                    "dark",
                    "Dark gradient",
                    "Dark, glowing, product right",
                    cat(&[HERO_WORDS, SHOT]),
                ),
                lv(
                    "picture",
                    "Picture on the right",
                    "A photo or illustration",
                    cat(&[HERO_WORDS, &["illo", "image", "kpis"]]),
                ),
                lv(
                    "video",
                    "Video",
                    "Headline over a video",
                    cat(&[
                        HERO_WORDS,
                        &["video", "image", "shot_title", "kpis", "rows"],
                    ]),
                ),
                lv(
                    "cobrand",
                    "Co-branded (1:1)",
                    "Your logo × theirs",
                    cat(&[&["partner"], HERO_WORDS, &["shot_title", "kpis", "rows"]]),
                ),
                lv(
                    "stats",
                    "Stats band",
                    "Headline, then the numbers",
                    cat(&[HERO_WORDS, &["stats"]]),
                ),
                lv(
                    "ebook",
                    "Report cover",
                    "A report or ebook, cover right",
                    cat(&[HERO_WORDS, &["meta"]]),
                ),
            ],
        ),
        (
            "logos",
            vec![
                l("strip", "Strip", "One quiet row", &["title", "names"]),
                l("grid", "Logo grid", "Logos on tiles", &["title", "names"]),
                l(
                    "marquee",
                    "Two rows, large",
                    "A bigger, staggered wall",
                    &["title", "names"],
                ),
                l(
                    "quote",
                    "Logos + quote",
                    "A customer line beside the logos",
                    &["title", "names", "quote", "who"],
                ),
            ],
        ),
        (
            "case",
            vec![
                l(
                    "panel",
                    "Story + numbers",
                    "Quote left, 4 numbers right",
                    &["label", "title", "body", "quote", "who", "stats", "metric"],
                ),
                l(
                    "stats",
                    "Numbers first",
                    "Big numbers, then the story",
                    &["label", "title", "body", "quote", "who", "stats"],
                ),
                l(
                    "quote",
                    "Big quote",
                    "Their words, one big number",
                    &["label", "title", "quote", "who", "stats"],
                ),
                l(
                    "beforeafter",
                    "Before / after",
                    "The challenge and the outcome",
                    &["label", "title", "before", "after", "stats", "quote", "who"],
                ),
                l(
                    "three",
                    "Three mini cases",
                    "Three customers, one number each",
                    &["label", "title", "cases"],
                ),
            ],
        ),
        (
            "benefits",
            vec![
                l(
                    "cards",
                    "3 columns",
                    "Icon, title, one line",
                    &["title", "sub", "items"],
                ),
                l(
                    "rows",
                    "Alternating rows",
                    "A picture beside each point",
                    &["title", "sub", "items"],
                ),
                l(
                    "bento",
                    "Bento grid",
                    "One big tile, smaller ones",
                    &["title", "sub", "items"],
                ),
                l(
                    "checklist",
                    "Checklist",
                    "Title left, ticks right",
                    &["title", "sub", "items"],
                ),
                l(
                    "icons",
                    "Icon grid",
                    "Icon, title, line and sub-points",
                    &["title", "sub", "items"],
                ),
                l(
                    "visual",
                    "Cards with pictures",
                    "A small product picture on every card",
                    &["title", "sub", "items"],
                ),
            ],
        ),
        (
            "speakers",
            vec![
                l(
                    "cards",
                    "Name cards",
                    "Initials, name and role",
                    &["title", "when", "items"],
                ),
                l(
                    "photos",
                    "Photo cards",
                    "A big photo of each speaker",
                    &["title", "when", "items"],
                ),
            ],
        ),
        (
            "steps",
            vec![
                l(
                    "cards",
                    "Numbered cards",
                    "Three numbered cards",
                    &["title", "items"],
                ),
                l(
                    "line",
                    "Connected steps",
                    "Numbers joined by a line",
                    &["title", "items"],
                ),
                l(
                    "timeline",
                    "Timeline",
                    "Week by week, down the page",
                    &["title", "items"],
                ),
                l(
                    "panel",
                    "On a color panel",
                    "White cards on your color",
                    &["title", "items"],
                ),
            ],
        ),
        (
            "quote",
            vec![
                l(
                    "big",
                    "Single big quote",
                    "One quote, centered",
                    &["quote", "who"],
                ),
                l(
                    "cards",
                    "Quote cards",
                    "Three customers side by side",
                    &["title", "items"],
                ),
                l(
                    "wall",
                    "Wall of quotes",
                    "Many short quotes",
                    &["title", "items"],
                ),
                l(
                    "split",
                    "Quote + portrait",
                    "Their face, their words",
                    &["quote", "who", "image"],
                ),
            ],
        ),
        (
            "numbers",
            vec![
                l("cards", "Number cards", "Light cards", &["title", "items"]),
                l(
                    "band",
                    "Dark band",
                    "Big numbers on dark",
                    &["title", "items"],
                ),
                l(
                    "split",
                    "Title + numbers",
                    "Title left, numbers right",
                    &["title", "items"],
                ),
                l(
                    "accent",
                    "On your color",
                    "Numbers on your brand color",
                    &["title", "items"],
                ),
            ],
        ),
        (
            "asset",
            vec![
                l(
                    "panel",
                    "Cover, list, form",
                    "All three in one row",
                    &[
                        "edition",
                        "title",
                        "items",
                        "meta",
                        "form_title",
                        "fields",
                        "button",
                        "note",
                    ],
                ),
                l(
                    "cover",
                    "Big cover left",
                    "The cover, then what’s inside and the form",
                    &[
                        "edition",
                        "title",
                        "items",
                        "meta",
                        "form_title",
                        "fields",
                        "button",
                        "note",
                    ],
                ),
                l(
                    "card",
                    "Form card on color",
                    "Your color, a white form card",
                    &[
                        "edition",
                        "title",
                        "items",
                        "meta",
                        "form_title",
                        "fields",
                        "button",
                        "note",
                    ],
                ),
                l(
                    "inline",
                    "Inline strip",
                    "Cover, title and one email box",
                    &["edition", "title", "meta", "fields", "button", "note"],
                ),
            ],
        ),
        (
            "faq",
            vec![
                l(
                    "list",
                    "Accordion",
                    "Questions that open",
                    &["title", "items"],
                ),
                l(
                    "side",
                    "Title on the left",
                    "Title left, questions right",
                    &["title", "items"],
                ),
                l(
                    "grid",
                    "Two columns, open",
                    "Every answer showing",
                    &["title", "items"],
                ),
            ],
        ),
        (
            "compare",
            vec![
                l(
                    "table",
                    "Table",
                    "Rows of us vs them",
                    &["title", "them", "rows"],
                ),
                l(
                    "columns",
                    "Old way vs new",
                    "Two cards side by side",
                    &["title", "them", "rows"],
                ),
                l(
                    "highlight",
                    "Highlighted column",
                    "Your column lifted out",
                    &["title", "them", "rows"],
                ),
            ],
        ),
        (
            "cta",
            vec![
                l(
                    "band",
                    "Color band",
                    "Full-width, one button",
                    &["title", "button", "link"],
                ),
                l(
                    "card",
                    "Gradient card",
                    "A card with two buttons",
                    &["title", "sub", "button", "link", "button2", "link2"],
                ),
                l(
                    "form",
                    "With email form",
                    "Their email, one click",
                    &["title", "sub", "fields", "button", "note"],
                ),
                l(
                    "split",
                    "Dark split",
                    "Words left, buttons right",
                    &["title", "sub", "button", "link", "button2", "link2"],
                ),
            ],
        ),
        (
            "problem",
            vec![
                l(
                    "center",
                    "Text",
                    "A title and a paragraph",
                    &["title", "body"],
                ),
                l(
                    "split",
                    "Title on the left",
                    "Title left, words right",
                    &["title", "body"],
                ),
                l(
                    "callout",
                    "Callout",
                    "A tinted card with a bar",
                    &["title", "body"],
                ),
            ],
        ),
        (
            "form",
            vec![
                l(
                    "beside",
                    "Form",
                    "With what they get beside it",
                    &["title", "fields", "button", "note"],
                ),
                l(
                    "band",
                    "On a color band",
                    "A white card on your color",
                    &["title", "fields", "button", "note"],
                ),
            ],
        ),
        (
            "pricing",
            vec![
                l(
                    "cards",
                    "Plan cards",
                    "Three plans, the middle one lifted",
                    &["title", "sub", "plans", "note"],
                ),
                l(
                    "dark",
                    "Plans on dark",
                    "The same plans on a dark band",
                    &["title", "sub", "plans", "note"],
                ),
            ],
        ),
        (
            "footer",
            vec![
                l(
                    "columns",
                    "Link columns",
                    "Logo, columns of links, legal line",
                    &["tagline", "links", "legal", "legal_links", "social"],
                ),
                l(
                    "simple",
                    "One row",
                    "Logo, a few links, legal",
                    &["links", "legal", "legal_links", "social"],
                ),
                l(
                    "cta",
                    "Closing line + links",
                    "A last call to act, then the links",
                    &[
                        "title",
                        "button",
                        "link",
                        "tagline",
                        "links",
                        "legal",
                        "legal_links",
                        "social",
                    ],
                ),
            ],
        ),
        (
            "video",
            vec![
                l(
                    "wide",
                    "Wide video",
                    "Title over a big video",
                    &["title", "sub", "link", "image", "length"],
                ),
                l(
                    "split",
                    "Text + video",
                    "Words left, video right",
                    &["title", "sub", "link", "image", "length", "button"],
                ),
            ],
        ),
    ];
    for (k, ls) in all.iter_mut() {
        if *k == "hero" {
            for l in ls.iter_mut() {
                l.uses.push("look");
                if l.uses.contains(&"shot_title") {
                    l.uses.push("mock");
                }
            }
        }
        if [
            "logos", "case", "benefits", "steps", "quote", "faq", "compare", "speakers", "video",
            "problem",
        ]
        .contains(k)
        {
            for l in ls.iter_mut() {
                l.uses.push("bg");
            }
        }
    }
    all
});
static DEFAULT_ONE: LazyLock<Vec<LayoutDef>> =
    LazyLock::new(|| vec![l("default", "Default", "", &[])]);

fn own(kind: &str) -> Option<&'static Vec<LayoutDef>> {
    LAYOUTS.iter().find(|(k, _)| *k == kind).map(|(_, v)| v)
}
/// The layouts a kind has (one default entry for kinds without a set).
pub fn layouts_for(kind: &str) -> &'static [LayoutDef] {
    own(kind).unwrap_or(&DEFAULT_ONE)
}
pub fn default_layout(kind: &str) -> &'static str {
    layouts_for(kind)[0].key
}
/// A section's layout key: its own when valid, else the default.
pub fn layout_of(s: &Value) -> &'static str {
    let kind = s["kind"].as_str().unwrap_or("");
    let ls = layouts_for(kind);
    match s["layout"].as_str() {
        Some(x) if !x.is_empty() => ls.iter().find(|l| l.key == x).map_or(ls[0].key, |l| l.key),
        _ => ls[0].key,
    }
}
pub fn layout_def(s: &Value) -> &'static LayoutDef {
    let k = layout_of(s);
    layouts_for(s["kind"].as_str().unwrap_or(""))
        .iter()
        .find(|l| l.key == k)
        .expect("layout")
}
/// Is `key` a layout of this kind (the server keeps only these)?
pub fn is_layout(kind: &str, key: &Value) -> bool {
    key.as_str()
        .is_some_and(|k| own(kind).is_some_and(|ls| ls.iter().any(|l| l.key == k)))
}
/// Does the section's layout show this field? Kinds without layouts show every field.
pub fn uses_field(s: &Value, key: &str) -> bool {
    own(s["kind"].as_str().unwrap_or("")).is_none() || layout_def(s).uses.contains(&key)
}
pub fn layout_count(kind: &str) -> usize {
    own(kind).map_or(1, Vec::len)
}
