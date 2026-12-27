//! Infographics, all AI-made (Node `pipeline/infographics/engine.ts`). Three jobs:
//!   make: the AI turns the content (a post, pasted text, or an idea) into the picture's words, fitted to the look; the
//!         image model draws it from the look's example in the brand's colors; then the checks.
//!   edit: the AI turns "what to change" into the new words and a one-line change; the model redraws the current
//!         picture with only that change; checked again.
//!   look: a sample of a new look from a description and/or an example picture.

use super::checks::{Eyes, check_brand, check_colour, check_text};
use super::maker::{Meter, Own};
use super::{Brand, Ig, brand_logo, fit, pdf_from_jpegs, read_company_image, safe, with_logo};
use crate::toolkit::js;
use crate::write::{knowledge, t};
use gtm_engine::ledger;
use regex::Regex;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

const STRUCTURES: &str = "a numbered list, steps along a path, a checklist, a comparison table, before and after, do and don't, myth vs fact, an iceberg, a funnel, a pyramid, big numbers, a 2×2 matrix, a timeline, a cycle, a Venn diagram, a mind map";
const RULES: &str = "Plain words. No em dashes, no exclamation marks, no hashtags, no emoji. Never invent numbers, names or results that the source doesn't give.";

/// A look the image model copies: one of ours (no layout) or one the brand saved (its example in the company's folder).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LookIn {
    pub id: Option<String>,
    pub name: String,
    pub layout: String,
    pub finish: String,
    /// single | carousel
    pub kind: String,
    pub example_key: Option<String>,
}
impl LookIn {
    pub fn from_json(v: &Value) -> Self {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_owned();
        Self {
            id: v["id"].as_str().map(str::to_owned),
            name: s("name"),
            layout: s("layout"),
            finish: s("finish"),
            kind: s("kind"),
            example_key: v["exampleKey"].as_str().map(str::to_owned),
        }
    }
    pub fn to_json(&self) -> Value {
        let mut o = json!({});
        if let Some(id) = &self.id {
            o["id"] = json!(id);
        }
        o["name"] = json!(self.name);
        o["layout"] = json!(self.layout);
        o["finish"] = json!(self.finish);
        o["kind"] = json!(self.kind);
        if let Some(k) = &self.example_key {
            o["exampleKey"] = json!(k);
        }
        o
    }
}
#[derive(Debug, Clone, Default)]
pub struct Who {
    pub name: String,
    pub site: Option<String>,
}

/// Our ten looks (Node `lib/ig-looks.ts`): id, name, finish.
pub const LOOKS: [(&str, &str, &str); 10] = [
    (
        "minimal",
        "Minimalist",
        "Swiss minimalism: a plain white or off-white background, huge amounts of empty space, a strict grid, thin precise sans-serif type with a very large light headline, hairline rules, small numbers, one single accent color used sparingly. No illustration, no shadows, no texture.",
    ),
    (
        "handwritten",
        "Handwritten",
        "Handwritten notebook: lined or dotted paper texture, everything in a natural marker and pen handwriting, hand-drawn boxes, arrows, underlines, circles and small doodles, a highlighter swipe on key words, slightly imperfect lines. It should feel like a page from someone's real notebook.",
    ),
    (
        "pop",
        "Bold pop",
        "Neo-brutalist pop: thick black outlines on everything, flat bright color blocks, chunky heavy sans-serif type, hard offset black shadows, simple bold icons, stickers and starbursts. Loud and confident.",
    ),
    (
        "editorial",
        "Editorial",
        "Magazine editorial: elegant high-contrast serif headline, refined serif body, generous margins, thin column rules, small caps labels, a drop cap or pull quote, subtle paper texture, fine line illustrations at most. Like a page from a quality business magazine.",
    ),
    (
        "watercolour",
        "Watercolor",
        "Soft watercolor illustration: painted washes with visible paper grain, gentle bleeding edges, a central illustrated metaphor, rounded friendly sans-serif labels on soft pill chips, handwritten side notes with arrows.",
    ),
    (
        "neon",
        "Dark neon",
        "Dark mode tech: a near-black background with a subtle grid or noise, glowing neon gradients, frosted-glass cards with thin luminous borders, modern geometric sans-serif, small line icons that glow. Futuristic but readable.",
    ),
    (
        "clay",
        "3D clay",
        "Soft 3D clay render: rounded matte clay shapes and objects with soft shadows and gentle lighting, pastel colors, chunky rounded sans-serif, everything looks touchable and toy-like.",
    ),
    (
        "riso",
        "Risograph print",
        "Risograph print: grainy textured inks, two or three spot colors that overprint and slightly misregister, halftone dot shading, bold condensed display type, rough poster energy.",
    ),
    (
        "collage",
        "Paper collage",
        "Cut-paper collage: torn and cut colored paper shapes, visible paper fibres, strips of tape, paper clips, stickers, typewriter and cut-out letter labels, layered with soft drop shadows like a scrapbook.",
    ),
    (
        "blueprint",
        "Blueprint",
        "Technical blueprint: a deep blue background with a fine white grid, white line drawings, dimension lines and callouts, monospace and technical sans-serif labels, engineering-drawing feel.",
    ),
];
pub fn look_of(id: &str) -> Option<(&'static str, &'static str, &'static str)> {
    LOOKS.iter().copied().find(|l| l.0 == id)
}

fn texts(s: &Value) -> Vec<String> {
    s["texts"].as_array().into_iter().flatten().map(t).collect()
}
fn fixed(w: &Who, role: &str, n: usize, of: usize) -> Vec<String> {
    let site = w.site.iter().cloned();
    // What we add ourselves is the company's site and the slide number only: no byline, no "Repost to help someone".
    if role == "single" {
        site.collect()
    } else {
        let mut v: Vec<String> = std::iter::once(format!("{n}/{of}")).chain(site).collect();
        if role != "closing" {
            v.push("Swipe →".into());
        }
        v
    }
}
/// Every word slide n must show: what the AI wrote, plus the byline, footer and site we add.
pub fn words_on(plan: &Value, n: usize, w: &Who) -> Vec<String> {
    let slides = plan["slides"].as_array().map_or(&[][..], Vec::as_slice);
    let s = &slides[n];
    let swipe = regex::Regex::new(r"(?i)^swipe( left| right| on)?\W*$").expect("re");
    let mut out: Vec<String> = vec![];
    for x in texts(s)
        .into_iter()
        .filter(|t| !swipe.is_match(t))
        .chain(fixed(
            w,
            s["role"].as_str().unwrap_or(""),
            n + 1,
            slides.len(),
        ))
    {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

fn plan_prompt(look: &LookIn, kind: &str, text: &str, w: &Who) -> String {
    let carousel = look.kind == "carousel";
    [
        format!("You write the words for a LinkedIn {} by {}, drawn in a style called \"{}\".", if carousel { "carousel" } else { "infographic" }, w.name, look.name),
        if carousel {
            String::new()
        } else if !look.layout.is_empty() {
            format!("Its layout: {}", look.layout)
        } else {
            format!("Pick the structure that fits the content best ({STRUCTURES}) and say it in the arrangement. Keep it to what fits one phone screen: usually 4 to 8 items.")
        },
        if kind == "idea" {
            format!("There is only an idea. Write the content yourself, as an expert in the field would, from general knowledge. {RULES}\nIdea: {text}")
        } else {
            format!(
                "Use this {} as the source; keep its points and its numbers. {RULES}\nSource:\n{}",
                if kind == "post" { "LinkedIn post" } else { "content" },
                text
            )
        },
        if carousel { "First decide what it says: pick 3 to 6 claims from the source; keep the one that is most specific, new to the reader, can be shown as steps or a framework, and is backed by a number. Build every slide around that one angle. Pick one arc: problem, why, steps, proof, recap; or mistakes then fixes; or before, after, how. Slide 2 pays off the cover straight away. The cover title names a specific outcome or number.".into() } else { String::new() },
        if carousel { super::design::plan_rules().join("\n") } else { String::new() },
        if carousel { "Each text appears on the slide exactly as written. Labels (column names, stage names, numbers, checklist items) are texts too, in reading order.".into() } else { "Each text appears on the picture exactly as written: the title up to 9 words, every other text up to 7 words. Labels (column names, stage names, numbers) are texts too.".into() },
        format!("People's names: put one on the picture only where the {} gives it as a credit or asks for it (a quote keeps the name and role it came with). Don't add {}'s name as a byline yourself. Do not include the website, the slide number or 'Swipe': those are added.", if kind == "idea" { "idea" } else { "source" }, w.name),
        "What the source asks for (which words, how many slides, a credit, a closing line) wins over the length and style advice above.".into(),
        if carousel {
            r#"Reply with ONLY JSON: {"title": "...", "slides": [{"role": "cover", "texts": ["the title", "optional sub-line"], "arrangement": "..."}, {"role": "point", "layout": "numbered-point", "texts": ["1", "mini-headline", "the body"], "arrangement": "..."}, ... 6 to 10 point slides, each with its layout ..., {"role": "closing", "texts": ["the takeaway", "the one next step"], "arrangement": "..."}]}. "arrangement" says in one sentence where each text goes on that slide, following its layout."#.into()
        } else {
            r#"Reply with ONLY JSON: {"title": "...", "texts": ["the title", "every other text, in reading order"], "arrangement": "2 to 4 sentences saying which text goes where, following the layout"}"#.into()
        },
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join("\n\n")
}

fn clean(v: &Value) -> String {
    js::trim(&t(v).replace(['—', '–'], "-")).to_owned()
}
/// The most pictures LinkedIn takes in one post, which is how a carousel goes out from here.
pub const MAX_SLIDES: usize = crate::social::publish::MAX_PICTURES;
/// Said before any picture is made or paid for: slides are never cut off the end.
pub fn too_many(n: usize) -> String {
    format!(
        "That's {n} slides, and LinkedIn takes {MAX_SLIDES} in one post. Nothing was made. Ask for {MAX_SLIDES} or fewer, or make it as two carousels."
    )
}
/// The AI's JSON as a plan.
pub fn to_plan(j: &Value, kind: &str) -> Result<Value, String> {
    if kind == "carousel" {
        let slides: Vec<Value> = j["slides"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|s| s["texts"].is_array())
            .map(|s| {
                let role = s["role"]
                    .as_str()
                    .filter(|r| ["cover", "point", "closing"].contains(r))
                    .unwrap_or("point");
                let tx: Vec<String> = s["texts"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(clean)
                    .filter(|x| !x.is_empty())
                    .collect();
                let mut o =
                    json!({ "role": role, "texts": tx, "arrangement": clean(&s["arrangement"]) });
                if let Some(l) = s["layout"]
                    .as_str()
                    .filter(|l| s["role"] == "point" && super::design::layout(l).is_some())
                {
                    o["layout"] = json!(l);
                }
                o
            })
            .collect();
        if slides.len() < 3 {
            return Err("Your AI's carousel came back too short".into());
        }
        if slides.len() > MAX_SLIDES {
            return Err(too_many(slides.len()));
        }
        let title = clean(&j["title"]);
        let title = if title.is_empty() {
            t(&slides[0]["texts"][0])
        } else {
            title
        };
        return Ok(json!({ "title": title, "slides": slides }));
    }
    let tx: Vec<String> = j["texts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(clean)
        .filter(|x| !x.is_empty())
        .collect();
    if tx.len() < 3 {
        return Err("Your AI's words came back too short".into());
    }
    let title = clean(&j["title"]);
    Ok(
        json!({ "title": if title.is_empty() { tx[0].clone() } else { title },
        "slides": [{ "role": "single", "texts": tx, "arrangement": clean(&j["arrangement"]) }] }),
    )
}

/// One picture's prompt inputs.
pub struct PicIn<'a> {
    pub look: &'a LookIn,
    pub brand: &'a Brand,
    pub w: &'a Who,
    pub plan: &'a Value,
    pub n: usize,
    pub has_example: bool,
    pub anchor: bool,
}
fn brand_lines(b: &Brand) -> Vec<String> {
    let mut v = vec![format!(
        "Colors: only {}'s colors ({}), lighter and darker shades of them, and plain neutrals (off-white, white, light gray, near-black). Nothing else: if the example uses other colors, swap them for these.",
        b.name,
        b.colors.join(", ")
    )];
    if !b.head.is_empty() {
        v.push(format!(
            "Type: headlines in a font like {}, the rest like {}, unless the look's finish calls for another kind of type (serif, handwriting, marker).",
            b.head,
            if b.body.is_empty() { &b.head } else { &b.body }
        ));
    }
    v.extend(b.dos.iter().map(|d| format!("Do: {d}")));
    v.extend(b.donts.iter().map(|d| format!("Don't (absolute): {d}")));
    v.push("Never: logos or brand marks, watermarks, signatures, drawn or photographed people with faces (simple person icons are fine), icons that contain text, cropped edges, text running off the image. Keep the top-right corner (about 15% of the width) clear of text: the logo is placed there afterwards.".into());
    v
}
fn quoted(ws: &[String]) -> String {
    ws.iter()
        .map(|t| format!("\"{t}\""))
        .collect::<Vec<_>>()
        .join(", ")
}
pub fn make_prompt(p: &PicIn) -> String {
    let slides = p.plan["slides"].as_array().map_or(&[][..], Vec::as_slice);
    let s = &slides[p.n];
    let role = s["role"].as_str().unwrap_or("");
    let what = if role == "single" {
        "a LinkedIn infographic".to_owned()
    } else {
        format!(
            "slide {} of {} of a LinkedIn carousel (the {role} slide)",
            p.n + 1,
            slides.len()
        )
    };
    let mut v = vec![
        "Generate ONE image and save it as ./out.png in the current folder. Portrait, 4:5 (for example 1024x1280).".to_owned(),
        format!(
            "Design {what} in the style \"{}\".{}{}",
            p.look.name,
            if p.has_example {
                format!(
                    " Image 1 shows that style: copy its finish, type, texture and decoration closely{}; never copy its words or its colours.",
                    if p.look.layout.is_empty() { ", but not its structure (that comes from the words below)" } else { " and its layout" }
                )
            } else {
                String::new()
            },
            if p.anchor { " The LAST image is the cover of this same carousel: match its fonts, colours, margins, footer, texture and decoration so the slides read as one set (the cover's own background and big title layout are for the cover only)." } else { "" }
        ),
        if role == "single" && !p.look.layout.is_empty() {
            format!("Layout: {}", p.look.layout)
        } else {
            String::new()
        },
    ];
    if role != "single" {
        v.extend(super::design::FRAME_RULES.iter().map(|x| (*x).to_owned()));
    }
    let lay = s["layout"].as_str().unwrap_or("");
    v.extend([
        super::design::role_rule(role).to_owned(),
        match super::design::layout(lay) {
            Some(d) if role == "point" => format!("Layout of this slide ({lay}): {d}."),
            _ => String::new(),
        },
        format!("Style: {}", p.look.finish),
        format!("Words: use every one of these exactly, and no other text: {}.", quoted(&words_on(p.plan, p.n, p.w))),
        s["arrangement"].as_str().filter(|a| !a.is_empty()).map(|a| format!("Where they go: {a}")).unwrap_or_default(),
        // The last slide copied slide 1's "Swipe →" footer in a live test.
        if role == "closing" { "This is the LAST slide: no \"Swipe\", no arrow and no hint to swipe anywhere on it; keep the rest of the footer.".into() } else { String::new() },
        "Text must be crisp, large and easy to read on a phone. It should look like a top LinkedIn creator's infographic: polished, balanced, worth saving.".into(),
    ]);
    v.extend(brand_lines(p.brand));
    v.into_iter()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}
fn edit_prompt(p: &PicIn, change: &str) -> String {
    let mut v = vec![
        "Generate ONE image and save it as ./out.png in the current folder. Portrait, 4:5 (for example 1024x1280).".to_owned(),
        format!("Image 1 is the current infographic. Make this change and nothing else: {change}"),
        "Keep the layout, colors, finish and every other part exactly as they are.".into(),
        format!("After the change, the words must be exactly these, and no other text: {}.", quoted(&words_on(p.plan, p.n, p.w))),
    ];
    v.extend(brand_lines(p.brand));
    v.into_iter()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}
fn edit_plan_prompt(plan: &Value, instruction: &str, kind: &str) -> String {
    [
        "Someone wants a change to their LinkedIn infographic. These are its words now (JSON):".to_owned(),
        plan.to_string(),
        format!("The change they asked for: \"{}\"", instruction),
        format!("If the change affects the words, rewrite only the texts it affects. {RULES} Each text up to 7 words (the title up to 9), unless they ask for more. Keep every slide and text they didn't mention, word for word."),
        format!(
            r#"Reply with ONLY JSON: {{"change": "the change, said as one clear instruction to a designer"{}}}"#,
            if kind == "carousel" {
                r#", "title": "...", "slides": [the slides, same shape, changed only where needed]"#
            } else {
                r#", "title": "...", "texts": [every text, changed only where needed], "arrangement": "where they go""#
            }
        ),
    ]
    .join("\n\n")
}

// ---- jobs --------------------------------------------------------------------------------------------------------
#[derive(Debug, Clone, Default)]
pub struct EngineJob {
    pub id: String,
    pub company: String,
    pub action: String,
    /// writing | making | ready | failed
    pub state: String,
    pub step: String,
    pub plan: Option<Value>,
    pub slides: Vec<Value>,
    pub keys: Option<Vec<String>>,
    pub pdf_key: Option<String>,
    pub look: Value,
    pub error: Option<String>,
    pub started: Option<std::time::Instant>,
    pub done: Option<std::time::Instant>,
}
type Shared = Arc<Mutex<EngineJob>>;
static JOBS: LazyLock<Mutex<HashMap<String, Shared>>> = LazyLock::new(Default::default);
pub fn get_engine_job(id: &str) -> Option<EngineJob> {
    JOBS.lock()
        .expect("jobs")
        .get(id)
        .map(|j| j.lock().expect("job").clone())
}
/// A job by id, only for its company: from this process, else as saved (the process may have restarted, or the worker
/// is carrying it on). Node `findEngineJob`.
pub async fn find_engine_job(db: &sqlx::PgPool, id: &str, company: &str) -> Option<EngineJob> {
    if let Some(j) = get_engine_job(id) {
        return (j.company == company).then_some(j);
    }
    let r = crate::durable::get(db, "infographic", id, company).await?;
    let mut j = EngineJob::from_json(&r.progress["job"])?;
    if r.state == "failed" && (j.state == "writing" || j.state == "making") {
        j.state = "failed".into();
        j.step = "Stopped".into();
        j.error = Some(r.error.unwrap_or_else(|| crate::durable::STOPPED.into()));
    }
    Some(j)
}
fn ms_of(i: Option<std::time::Instant>) -> Option<i64> {
    let now = chrono::Utc::now().timestamp_millis();
    i.map(|i| now - i.elapsed().as_millis() as i64)
}
fn instant_of(v: &Value) -> Option<std::time::Instant> {
    let ms = v.as_i64()?;
    let ago = (chrono::Utc::now().timestamp_millis() - ms).max(0) as u64;
    std::time::Instant::now().checked_sub(std::time::Duration::from_millis(ago))
}
impl EngineJob {
    pub fn to_json(&self) -> Value {
        json!({ "id": self.id, "companyId": self.company, "action": self.action, "state": self.state, "step": self.step,
            "plan": self.plan, "slides": self.slides, "keys": self.keys, "pdfKey": self.pdf_key, "look": self.look,
            "error": self.error, "startedAt": ms_of(self.started), "doneAt": ms_of(self.done) })
    }
    pub fn from_json(v: &Value) -> Option<Self> {
        let o = |k: &str| v[k].as_str().map(str::to_owned);
        Some(Self {
            id: o("id")?,
            company: o("companyId").unwrap_or_default(),
            action: o("action").unwrap_or_default(),
            state: o("state").unwrap_or_default(),
            step: o("step").unwrap_or_default(),
            plan: (!v["plan"].is_null()).then(|| v["plan"].clone()),
            slides: v["slides"].as_array().cloned().unwrap_or_default(),
            keys: v["keys"].as_array().map(|a| a.iter().map(t).collect()),
            pdf_key: o("pdfKey"),
            look: v["look"].clone(),
            error: o("error"),
            started: instant_of(&v["startedAt"]),
            done: instant_of(&v["doneAt"]),
        })
    }
}
impl Brand {
    fn to_json(&self) -> Value {
        json!({ "name": self.name, "colors": self.colors, "fonts": { "head": self.head, "body": self.body },
            "style": self.style, "tone": self.tone, "dos": self.dos, "donts": self.donts })
    }
}
/// What a job saves to carry on: everything but the customer's own key (read again) and the example picture (saved
/// as a file first).
fn saved_in(i: &EngineIn, look_picture_key: Option<String>) -> Value {
    json!({ "action": i.action, "companyId": i.company, "userId": i.user, "igId": i.ig_id,
        "who": { "name": i.who.name, "site": i.who.site }, "brand": i.brand.to_json(), "look": i.look.to_json(),
        "source": i.source.as_ref().map(|(k, x)| json!({ "kind": k, "text": x })), "plan": i.plan,
        "instruction": i.instruction, "current": i.current, "ownProvider": i.own.as_ref().map(|o| o.provider.clone()),
        "lookPictureKey": look_picture_key, "reservation": i.reservation })
}
async fn engine_in(ig: &Ig, v: &Value) -> Result<EngineIn, String> {
    let o = |k: &str| v[k].as_str().map(str::to_owned);
    let company = o("companyId").unwrap_or_default();
    let own = match o("ownProvider") {
        Some(p) => match super::maker::own_key(&ig.db, &company, &p).await {
            Some(key) => Some(Own { provider: p, key }),
            None => {
                return Err(format!(
                    "Your {} key isn't connected any more · connect it in Settings › Pictures",
                    if p == "fal" { "fal" } else { "Higgsfield" }
                ));
            }
        },
        None => None,
    };
    let look_picture = match o("lookPictureKey") {
        Some(k) => read_company_image(&ig.files, &company, &k).await,
        None => None,
    };
    Ok(EngineIn {
        action: o("action").unwrap_or_default(),
        user: o("userId").unwrap_or_default(),
        ig_id: o("igId").unwrap_or_default(),
        who: Who {
            name: v["who"]["name"].as_str().unwrap_or("").to_owned(),
            site: v["who"]["site"].as_str().map(str::to_owned),
        },
        brand: Brand::from_json(&v["brand"]),
        look: LookIn::from_json(&v["look"]),
        source: v["source"]["kind"]
            .as_str()
            .map(|k| (k.to_owned(), t(&v["source"]["text"]))),
        plan: (!v["plan"].is_null()).then(|| v["plan"].clone()),
        instruction: o("instruction"),
        current: v["current"]
            .as_array()
            .map(|a| a.iter().map(t).collect())
            .unwrap_or_default(),
        look_picture,
        own,
        reservation: o("reservation"),
        company,
    })
}
/// The runner that carries an infographic job on (the worker registers it; a job started here runs the same).
pub fn infographic_runner(ig: Ig) -> crate::durable::Runner {
    Arc::new(move |c: crate::durable::Ctx| {
        let ig = ig.clone();
        Box::pin(async move {
            let i = engine_in(&ig, &c.input).await?;
            let p = c.progress();
            let mut job = EngineJob::from_json(&p["job"]).unwrap_or_default();
            if job.id.is_empty() {
                job.id = c.id.clone();
                job.company = i.company.clone();
            }
            if c.resumed {
                job.step = format!(
                    "{} (carrying on)",
                    job.step.trim_end_matches(" (carrying on)")
                );
            }
            let slide_keys: Vec<Option<String>> = p["slideKeys"]
                .as_array()
                .map(|a| a.iter().map(|x| x.as_str().map(str::to_owned)).collect())
                .unwrap_or_default();
            let shared: Shared = Arc::new(Mutex::new(job));
            JOBS.lock()
                .expect("jobs")
                .insert(c.id.clone(), shared.clone());
            let keys = Arc::new(Mutex::new(slide_keys));
            run(ig, i, shared.clone(), keys.clone(), Some(c.clone())).await;
            let j = shared.lock().expect("job").clone();
            let out = json!({ "job": j.to_json(), "slideKeys": *keys.lock().expect("keys") });
            if j.state == "failed" {
                c.save(out).await;
                return Err(j.error.unwrap_or_default());
            }
            Ok(Some(out))
        })
    })
}

#[derive(Debug, Clone, Default)]
pub struct EngineIn {
    /// make | edit | look
    pub action: String,
    pub company: String,
    pub user: String,
    pub ig_id: String,
    pub who: Who,
    pub brand: Brand,
    pub look: LookIn,
    /// (kind, text)
    pub source: Option<(String, String)>,
    pub plan: Option<Value>,
    pub instruction: Option<String>,
    pub current: Vec<String>,
    pub look_picture: Option<Vec<u8>>,
    pub own: Option<Own>,
    pub reservation: Option<String>,
}

async fn write(ig: &Ig, company: &str, prompt: &str) -> Result<String, String> {
    let k = knowledge::knowledge_for(&ig.db, company, "social").await;
    // The words on the picture are the company's post: in its "Write in" language.
    let prompt = format!(
        "{prompt}\n{}",
        crate::b::write_in::line_for(&ig.db, company).await
    );
    let reply = ig.ai.write(&knowledge::with_knowledge(&prompt, &k)).await?;
    Ok(knowledge::take_used(&reply, &k).0)
}
/// The JSON in a reply. No braces: our message; braces that don't parse: a code error (shown as the generic line).
fn json_in(out: &str) -> Result<Value, String> {
    let (Some(a), Some(b)) = (out.find('{'), out.rfind('}')) else {
        return Err("Your AI didn't return the words".into());
    };
    if b < a {
        return Err("Your AI didn't return the words".into());
    }
    serde_json::from_str(&out[a..=b]).map_err(|e| format!("\u{0}{e}"))
}
async fn look_example(ig: &Ig, company: &str, look: &LookIn) -> Option<Vec<u8>> {
    if let Some(k) = &look.example_key {
        return read_company_image(&ig.files, company, k).await;
    }
    let id = look.id.as_ref()?;
    tokio::fs::read(ig.looks_dir.join(format!("{id}.webp")))
        .await
        .ok()
}
fn palette(b: &Brand) -> Vec<String> {
    b.colors
        .iter()
        .cloned()
        .chain(["#FFFFFF", "#F7F5F0", "#1F2328", "#8A8F98", "#E4E2DC"].map(str::to_owned))
        .collect()
}

/// Start a job: saved first (durable), then run here. Returns it at once.
pub async fn start_engine(ig: Ig, i: EngineIn) -> Result<EngineJob, String> {
    let id = uuid::Uuid::new_v4().simple().to_string()[..16].to_owned();
    let step = match i.action.as_str() {
        "look" => "Making a sample of the new look",
        "edit" => "Your AI is working out the change",
        _ => "Your AI is writing the words",
    };
    let job = EngineJob {
        id: id.clone(),
        company: i.company.clone(),
        action: i.action.clone(),
        state: "writing".into(),
        step: step.into(),
        look: i.look.to_json(),
        started: Some(std::time::Instant::now()),
        ..Default::default()
    };
    let mut look_key = None;
    if let Some(pic) = &i.look_picture {
        let k = format!("infographics/{}/jobs/{id}-look.png", safe(&i.company));
        if ig.files.put(&k, pic, "image/png").await.is_ok() {
            look_key = Some(k);
        }
    }
    let shared: Shared = Arc::new(Mutex::new(job.clone()));
    JOBS.lock()
        .expect("jobs")
        .insert(id.clone(), shared.clone());
    let saved = saved_in(&i, look_key);
    let progress = json!({ "job": job.to_json(), "slideKeys": [] });
    // Started here: the live input (own key, picture in memory) and the job the screen is already polling.
    let (db, ig2) = (ig.db.clone(), ig.clone());
    let cell = Arc::new(Mutex::new(Some((i, shared))));
    let runner: crate::durable::Runner = Arc::new(move |c: crate::durable::Ctx| {
        let (ig, cell) = (ig2.clone(), cell.clone());
        Box::pin(async move {
            let Some((i, shared)) = cell.lock().expect("cell").take() else {
                return infographic_runner(ig)(c).await;
            };
            let keys = Arc::new(Mutex::new(vec![]));
            run(ig, i, shared.clone(), keys.clone(), Some(c.clone())).await;
            let j = shared.lock().expect("job").clone();
            let out = json!({ "job": j.to_json(), "slideKeys": *keys.lock().expect("keys") });
            if j.state == "failed" {
                c.save(out).await;
                return Err(j.error.unwrap_or_default());
            }
            Ok(Some(out))
        })
    });
    crate::durable::start(
        &db,
        "infographic",
        &job.company,
        saved,
        progress,
        Some(id),
        runner,
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(job)
}

async fn run(
    ig: Ig,
    mut i: EngineIn,
    job: Shared,
    keys: Arc<Mutex<Vec<Option<String>>>>,
    ctx: Option<crate::durable::Ctx>,
) {
    // The run's bound: the pictures its hold priced (repair attempts included);
    // on the company's own key, two tries per slide, each held at its listed price as it is sent.
    let reserved_units: Option<f64> = match &i.reservation {
        Some(r) => sqlx::query_scalar("select units::float8 from ledger where id::text = $1")
            .bind(r)
            .fetch_optional(&ig.db)
            .await
            .ok()
            .flatten(),
        None => None,
    };
    // Carried on after a restart: its paid requests are still part of the hold made when it was asked for.
    if let Some(r) = &i.reservation {
        gtm_engine::spend::resume(&i.company, r);
    }
    let job_id = job.lock().expect("job").id.clone();
    let meter = Arc::new(Mutex::new(Meter {
        max: reserved_units.map_or(0, |u| u.max(1.) as u32),
        db: Some(ig.db.clone()),
        job: job_id,
        ..Meter::default()
    }));
    let r = make(&ig, &mut i, &job, &meter, &keys, ctx.as_ref()).await;
    {
        let mut j = job.lock().expect("job");
        match r {
            Ok(()) => {
                j.state = "ready".into();
                j.step = "Ready".into();
            }
            Err(e) => {
                let plain = !e.starts_with('\u{0}') && !e.is_empty();
                if !plain {
                    eprintln!(
                        "infographic job {}: {}",
                        j.id,
                        e.trim_start_matches('\u{0}')
                    );
                }
                j.state = "failed".into();
                j.step = "Couldn't make it".into();
                j.error = Some(if plain {
                    e
                } else {
                    "Something went wrong while making it. Try again.".into()
                });
            }
        }
        j.done = Some(std::time::Instant::now());
        // This process's copy goes after 10 minutes; the saved job stays for the screen.
        let id = j.id.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(600)).await;
            JOBS.lock().expect("jobs").remove(&id);
        });
    }
    // Cost: what the pictures really cost, at least 1 cent; nothing made, nothing taken.
    if let Some(res) = &i.reservation {
        let (usd, pictures) = {
            let m = meter.lock().expect("meter");
            (m.usd, m.pictures)
        };
        let note = format!("{pictures} picture{}", if pictures == 1 { "" } else { "s" });
        if pictures == 0 {
            let _ = ledger::refund(&ig.db, res).await;
        } else if usd > 0. {
            let _ = ledger::settle(&ig.db, res, usd, None, Some(&note), None, ig.credits).await;
        } else {
            let note = format!("{note} (cost not reported)");
            let _ = ledger::settle(
                &ig.db,
                res,
                0.,
                Some(2. * pictures as f64),
                Some(&note),
                None,
                ig.credits,
            )
            .await;
        }
    }
}

async fn make(
    ig: &Ig,
    i: &mut EngineIn,
    job: &Shared,
    meter: &Arc<Mutex<Meter>>,
    slide_keys: &Arc<Mutex<Vec<Option<String>>>>,
    ctx: Option<&crate::durable::Ctx>,
) -> Result<(), String> {
    // Progress saved as it goes, so a restart carries the job on from here.
    let save = || async {
        if let Some(c) = ctx {
            let j = job.lock().expect("job").to_json();
            let k = slide_keys.lock().expect("keys").clone();
            c.save(json!({ "job": j, "slideKeys": k })).await;
        }
    };
    save().await;
    let eyes = Eyes::new(ig, &i.company);
    let example = look_example(ig, &i.company, &i.look).await;
    let mut plan = i.plan.clone();
    let mut change: Option<String> = None;
    if i.action == "look"
        && let Some(pic) = &i.look_picture
    {
        let (text, _) = eyes
            .see(
                r#"Image 1 is an infographic. Describe its look so a designer could make a new one in the same style about a different topic. Reply with ONLY JSON: {"layout": "the structure: what goes where, in 1 to 2 sentences", "finish": "how it is drawn: illustration style, type, decoration, in 1 sentence"}. Do not mention its colors or its words."#,
                std::slice::from_ref(pic),
            )
            .await?;
        let d = json_in(&text)?;
        let finish = js::slice(&t(&d["finish"]), 300);
        let note = js::trim(&i.look.layout).to_owned();
        i.look.layout = String::new();
        i.look.finish = if note.is_empty() {
            finish
        } else {
            format!("{finish} Also: {note}")
        };
    } else if i.action == "look" && i.look.finish.is_empty() {
        i.look.finish = std::mem::take(&mut i.look.layout);
    }
    job.lock().expect("job").look = i.look.to_json();
    if i.action == "edit" {
        let (Some(p), Some(instr)) = (&plan, &i.instruction) else {
            return Err("Nothing to change".into());
        };
        let j = json_in(&write(ig, &i.company, &edit_plan_prompt(p, instr, &i.look.kind)).await?)?;
        change = Some(if j["change"].is_null() {
            instr.clone()
        } else {
            t(&j["change"])
        });
        if !j["texts"].is_null() || !j["slides"].is_null() {
            plan = Some(to_plan(&j, &i.look.kind)?);
        }
    } else if plan.is_none() {
        let (kind, text) = i.source.clone().unwrap_or((
            "idea".into(),
            "Five practical tips for our audience, in a list".into(),
        ));
        let text = crate::write::format::whole(ig.ai.as_ref(), &text).await?;
        plan = Some(to_plan(
            &json_in(&write(ig, &i.company, &plan_prompt(&i.look, &kind, &text, &i.who)).await?)?,
            &i.look.kind,
        )?);
    }
    let plan = plan.ok_or("Nothing to change")?;
    let count = plan["slides"].as_array().map_or(0, Vec::len);
    {
        let mut m = meter.lock().expect("meter");
        if m.max == 0 {
            m.max = (2 * count.max(1)) as u32;
        }
        let made = slide_keys.lock().expect("keys");
        m.first = (0..count.max(1))
            .filter(|n| made.get(*n).is_none_or(Option::is_none))
            .count() as u32;
    }
    {
        let mut j = job.lock().expect("job");
        j.plan = Some(plan.clone());
        j.state = "making".into();
        if j.slides.len() != count {
            j.slides = (0..count)
                .map(|_| json!({ "state": "waiting", "attempts": 0 }))
                .collect();
        }
    }
    // A resumed "make" keeps the words it already has.
    if i.action == "make" {
        i.plan = Some(plan.clone());
    }
    save().await;
    let mut current: Vec<Option<Vec<u8>>> = vec![];
    if i.action == "edit" {
        for k in &i.current {
            current.push(read_company_image(&ig.files, &i.company, k).await);
        }
    }
    let reference = i.look_picture.clone().or(example);
    let many = count > 1;
    job.lock().expect("job").step = if many {
        format!("Making the slides: 0 of {count} done")
    } else {
        "Making the picture".into()
    };
    let one = |n: usize, anchor: Option<Vec<u8>>| {
        let (plan, change, current, reference, i) = (&plan, &change, &current, &reference, &*i);
        let eyes = &eyes;
        async move {
            let pic = || {
                let p = PicIn {
                    look: &i.look,
                    brand: &i.brand,
                    w: &i.who,
                    plan,
                    n,
                    has_example: reference.is_some(),
                    anchor: anchor.is_some(),
                };
                if let (Some(c), Some(Some(cur))) = (change, current.get(n)) {
                    return (vec![cur.clone()], edit_prompt(&p, c));
                }
                let images: Vec<Vec<u8>> = reference
                    .iter()
                    .cloned()
                    .chain(anchor.iter().cloned())
                    .collect();
                (images, make_prompt(&p))
            };
            // A slide made before a restart is read back instead of made again.
            let had = slide_keys.lock().expect("keys").get(n).cloned().flatten();
            if let Some(k) = had
                && let Some(img) = read_company_image(&ig.files, &i.company, &k).await
            {
                let mut j = job.lock().expect("job");
                if j.slides[n]["state"] != "failed" {
                    j.slides[n]["state"] = json!("ready");
                }
                return Some(img);
            }
            let img = make_checked(ig, i, job, eyes, n, &pic, anchor.as_deref(), meter).await;
            if let Some(b) = &img {
                let k = format!(
                    "infographics/{}/jobs/{}-{}.png",
                    safe(&i.company),
                    job.lock().expect("job").id,
                    n + 1
                );
                if ig.files.put(&k, b, "image/png").await.is_ok() {
                    let mut ks = slide_keys.lock().expect("keys");
                    if ks.len() <= n {
                        ks.resize(n + 1, None);
                    }
                    ks[n] = Some(k);
                }
            }
            save().await;
            img
        }
    };
    let first = one(0, None).await;
    let Some(first) = first else {
        let e = job.lock().expect("job").slides[0]["error"]
            .as_str()
            .unwrap_or("The picture couldn't be made")
            .to_owned();
        return Err(format!("{}{e}", if many { "Slide 1: " } else { "" }));
    };
    let mut imgs: Vec<Option<Vec<u8>>> = vec![Some(first.clone())];
    // The rest three at a time, each matching slide 1.
    let rest: Vec<usize> = (1..count).collect();
    for chunk in rest.chunks(3) {
        let made =
            futures::future::join_all(chunk.iter().map(|&n| one(n, Some(first.clone())))).await;
        imgs.extend(made);
        let mut j = job.lock().expect("job");
        let ready = j.slides.iter().filter(|s| s["state"] == "ready").count();
        j.step = format!("Making the slides: {ready} of {count} done");
    }
    if let Some(bad) = imgs.iter().position(Option::is_none) {
        let e = job.lock().expect("job").slides[bad]["error"]
            .as_str()
            .unwrap_or("The picture couldn't be made")
            .to_owned();
        return Err(format!("Slide {}: {e}", bad + 1));
    }
    let mut imgs: Vec<Vec<u8>> = imgs.into_iter().flatten().collect();
    let base = format!(
        "infographics/{}/{}-{}",
        safe(&i.company),
        safe(&i.ig_id),
        chrono::Utc::now().timestamp_millis()
    );
    if let Some(logo) = brand_logo(ig, &i.company).await {
        for img in &mut imgs {
            if let Ok(x) = with_logo(img, &logo) {
                *img = x;
            }
        }
    }
    let mut keys = vec![];
    for (n, img) in imgs.iter().enumerate() {
        let k = if many {
            format!("{base}-{}.png", n + 1)
        } else {
            format!("{base}.png")
        };
        ig.files
            .put(&k, img, "image/png")
            .await
            .map_err(|e| e.to_string())?;
        keys.push(k);
    }
    job.lock().expect("job").keys = Some(keys);
    if many {
        let jpgs: Vec<Vec<u8>> = imgs
            .iter()
            .map(|b| {
                image::load_from_memory(b)
                    .map_err(|e| format!("\u{0}{e}"))
                    .and_then(|x| jpeg90(&x))
            })
            .collect::<Result<_, _>>()?;
        let k = format!("{base}.pdf");
        ig.files
            .put(
                &k,
                &pdf_from_jpegs(&jpgs, super::SIZE.0, super::SIZE.1),
                "application/pdf",
            )
            .await
            .map_err(|e| e.to_string())?;
        job.lock().expect("job").pdf_key = Some(k);
    }
    Ok(())
}

pub(crate) fn jpeg90(img: &image::DynamicImage) -> Result<Vec<u8>, String> {
    let mut out = std::io::Cursor::new(Vec::new());
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90);
    image::DynamicImage::ImageRgb8(img.to_rgb8())
        .write_with_encoder(enc)
        .map_err(|e| format!("\u{0}{e}"))?;
    Ok(out.into_inner())
}

/// Make one picture and check it (words, colors, brand look). What the check finds is shown with the picture; making it
/// again costs money, so that is the person's click. Tried twice only when no picture came back.
#[allow(clippy::too_many_arguments)]
async fn make_checked(
    ig: &Ig,
    i: &EngineIn,
    job: &Shared,
    eyes: &Eyes,
    n: usize,
    pic: &(dyn Fn() -> (Vec<Vec<u8>>, String) + Sync),
    anchor: Option<&[u8]>,
    meter: &Arc<Mutex<Meter>>,
) -> Option<Vec<u8>> {
    let t0 = std::time::Instant::now();
    let set = |f: &dyn Fn(&mut Value)| f(&mut job.lock().expect("job").slides[n]);
    let mut error: Option<String> = None;
    let plan = job.lock().expect("job").plan.clone().unwrap_or(Value::Null);
    for attempt in 1..=2 {
        if !meter.lock().expect("meter").may_try(attempt) {
            break;
        }
        set(&|s| {
            s["state"] = json!("making");
            s["attempts"] = json!(attempt);
        });
        let (images, prompt) = pic();
        meter.lock().expect("meter").slot = format!("{n}:{attempt}");
        let raw = match ig
            .maker
            .picture(
                &i.company,
                &i.ig_id,
                &images,
                &prompt,
                i.own.as_ref(),
                Some(meter),
            )
            .await
        {
            Ok(r) => r,
            Err(e) => {
                let f = if e.is_empty() {
                    "The picture couldn't be made".to_owned()
                } else {
                    e
                };
                set(&|s| push_try(s, "create", &f));
                error = Some(f);
                continue;
            }
        };
        let Ok(img) = fit(&raw) else {
            error = Some("The picture couldn't be read".into());
            break;
        };
        set(&|s| s["state"] = json!("checking"));
        let colour = check_colour(&img, &palette(&i.brand));
        let words = words_on(&plan, n, &i.who);
        let refs: Vec<Vec<u8>> = anchor.iter().map(|a| a.to_vec()).collect();
        let (text, look) = futures::join!(
            check_text(&img, &words, eyes),
            check_brand(&img, &refs, &i.brand, eyes)
        );
        let text = read_back_checks(text, &img, &plan, n, &i.who, eyes).await;
        set(&|s| {
            s["colour"] = colour.clone();
            s["text"] = text.clone();
            s["look"] = look.clone();
        });
        let secs = t0.elapsed().as_secs_f64().round();
        set(&|s| {
            s["state"] = json!("ready");
            s["seconds"] = json!(secs as i64);
        });
        return Some(img);
    }
    let secs = t0.elapsed().as_secs_f64().round();
    set(&|s| {
        s["state"] = json!("failed");
        s["error"] = json!(error);
        s["seconds"] = json!(secs as i64);
    });
    None
}
/// What the words read back must not show unless the plan has it: a swipe hint on the last slide, the author's name.
async fn read_back_checks(
    mut text: Value,
    img: &[u8],
    plan: &Value,
    n: usize,
    who: &Who,
    eyes: &Eyes,
) -> Value {
    if text["ok"] != true || text["unchecked"] == true {
        return text;
    }
    let read: Vec<String> = text["read"]
        .as_array()
        .map(|a| a.iter().map(t).collect())
        .unwrap_or_default();
    static SWIPE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\bswipe\b|→|->").expect("re"));
    static YES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\W*yes\b").expect("re"));
    let planned = texts(&plan["slides"][n]).join("\n");
    if plan["slides"][n]["role"] == "closing" && !SWIPE.is_match(&planned) {
        let swipe = read.iter().any(|x| SWIPE.is_match(x))
            || match eyes
                .see(
                    r#"Look at image 1, including the small text along the bottom edge. Does it show the word "Swipe" or an arrow pointing right (→)? Reply with ONLY yes or no."#,
                    &[img.to_vec()],
                )
                .await
            {
                Ok((a, _)) => YES.is_match(a.trim()),
                Err(_) => false,
            };
        if swipe {
            let by = text["by"].clone();
            text = json!({ "ok": false, "note": "The last slide shows a swipe hint" });
            if !by.is_null() {
                text["by"] = by;
            }
            return text;
        }
    }
    let first = who.name.split_whitespace().next().unwrap_or("");
    if crate::write::len16(first) > 2 && !first.eq_ignore_ascii_case("the") {
        let name = Regex::new(&format!(r"(?i)\b{}\b", regex::escape(first))).ok();
        if let Some(name) = name
            && !name.is_match(&planned)
            && read.iter().any(|x| name.is_match(x))
        {
            let by = text["by"].clone();
            text = json!({ "ok": false, "note": format!("The author's name ({first}) is on the picture and wasn't in its words") });
            if !by.is_null() {
                text["by"] = by;
            }
        }
    }
    text
}

pub(crate) fn push_try(s: &mut Value, mode: &str, failed: &str) {
    if !s["tries"].is_array() {
        s["tries"] = json!([]);
    }
    if let Some(a) = s["tries"].as_array_mut() {
        a.push(json!({ "mode": mode, "failed": failed }));
    }
}
