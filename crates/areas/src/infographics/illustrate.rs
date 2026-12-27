//! The AI-made infographic from our drawing of each slide (Node `pipeline/infographics/illustrate.ts`): every word
//! that must appear and a layout to start from, the brand's look as references, a fixed prompt we own. Slide 1 once
//! made is the reference for the others. "create" designs its own composition; "polish" keeps our layout. What
//! the check finds is shown with the picture; it never buys another one.

use super::checks::{Eyes, check_brand, check_colour, check_text};
use super::engine::{jpeg90, push_try};
use super::{Brand, Ig, fit, pdf_from_jpegs, safe};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

#[derive(Debug, Clone, Default)]
pub struct Slide {
    pub blueprint: Vec<u8>,
    pub words: Vec<String>,
    pub role: String,
}
#[derive(Debug, Clone, Default)]
pub struct Style {
    pub name: String,
    pub hint: String,
    pub font: String,
    pub hand: String,
}
#[derive(Debug, Clone, Default)]
pub struct IllustrateIn {
    pub company: String,
    pub user: String,
    pub ig_id: String,
    pub slides: Vec<Slide>,
    pub refs: Vec<Vec<u8>>,
    pub palette: Vec<String>,
    pub style: Style,
    pub brand: Brand,
    /// (name, hint)
    pub template: (String, String),
    /// create | polish
    pub mode: String,
}

/// One slide's prompt.
pub struct PromptIn<'a> {
    pub words: &'a [String],
    pub palette: &'a [String],
    pub style: &'a Style,
    pub brand: &'a Brand,
    pub template: &'a (String, String),
    pub mode: &'a str,
    pub ref_count: usize,
    /// (n, of, role, anchor)
    pub slide: Option<(usize, usize, &'a str, bool)>,
    pub fix: Option<&'a str>,
}
fn first_font(f: &str) -> String {
    f.split(',').next().unwrap_or("").replace('\'', "")
}
pub fn build_prompt(p: &PromptIn) -> String {
    let mut words: Vec<String> = vec![];
    for w in p
        .words
        .iter()
        .map(|w| crate::toolkit::js::trim(w).to_owned())
        .filter(|w| !w.is_empty())
    {
        if !words.contains(&w) {
            words.push(w);
        }
    }
    let what = match p.slide {
        Some((n, of, role, _)) if of > 1 => format!(
            "slide {n} of {of} of a LinkedIn carousel{}",
            if role.is_empty() {
                String::new()
            } else {
                format!(" (the {role} slide)")
            }
        ),
        _ => "a LinkedIn infographic".into(),
    };
    let refs = if p.ref_count > 0 {
        format!(
            " Images 2 to {} show this brand's finished look: match their finish and feel, not their words.",
            p.ref_count + 1
        )
    } else {
        String::new()
    };
    let anchor = if p.slide.is_some_and(|s| s.3) {
        " The LAST image is slide 1 of this same carousel: match it exactly (background, header, margins, fonts, colors, decorations, illustration style), so the slides read as one set."
    } else {
        ""
    };
    let head = if p.brand.head.is_empty() {
        first_font(&p.style.font)
    } else {
        p.brand.head.clone()
    };
    let body = if p.brand.body.is_empty() {
        first_font(&p.style.font)
    } else {
        p.brand.body.clone()
    };
    let mut v = vec![
        "Generate ONE image and save it as ./out.png in the current folder. Portrait, 4:5 (for example 1024x1280).".to_owned(),
        String::new(),
        format!("You are designing {what} for a brand, in its \"{}\" style ({}).", p.style.name, p.style.hint),
        if p.mode == "polish" {
            format!("Image 1 is the exact layout and every word: redraw it as a polished, illustrated version, keeping its layout (same regions, same places, same order).{refs}{anchor}")
        } else {
            format!(
                "Image 1 is a plain draft with every word that must appear and what they mean, laid out as a {} ({}). Design your own, better composition of that idea: you may move, resize and regroup things, add illustration, simple icons without text, and visual hierarchy, as long as the meaning and every word stay.{refs}{anchor}",
                p.template.0, p.template.1
            )
        },
        String::new(),
        "Rules:".into(),
        format!(
            "1. Words: use every one of these exactly, and no other text at all. Do not add, remove, translate, abbreviate or rephrase anything: {}.",
            words.iter().map(|w| format!("\"{w}\"")).collect::<Vec<_>>().join(", ")
        ),
        format!(
            "2. Colors: only {}'s colors, plus lighter and darker shades of them for shading: {}. No other colors. The brand colors lead: {}.",
            p.brand.name,
            p.palette.join(", "),
            p.brand.colors.join(", ")
        ),
        format!("3. Type: headlines in a font like {head}, everything else like {body}; handwriting only for short notes. Text must be crisp, large and easy to read on a phone."),
        "4. Finish: soft illustrated shading, gentle texture and highlights; clean and flat overall. Not photorealistic, not a 3D render, no clip art.".into(),
        "5. Never: logos or brand marks, watermarks, signatures, drawn or photographed people with faces (simple person icons are fine), icons that contain text, cropped edges, text running off the image. Keep the top-right corner (about 15% of the width) clear of text: the logo is placed there afterwards.".into(),
    ];
    if !p.brand.dos.is_empty() || !p.brand.donts.is_empty() {
        v.push(String::new());
        v.push(format!(
            "{}'s brand guidelines (follow them; the don'ts are absolute):",
            p.brand.name
        ));
        v.extend(p.brand.dos.iter().map(|d| format!("- Do: {d}")));
        v.extend(p.brand.donts.iter().map(|d| format!("- Don't: {d}")));
    }
    if let Some(f) = p.fix {
        v.push(String::new());
        v.push(format!("Last time this went wrong, fix it: {f}"));
    }
    v.join("\n")
}

#[derive(Debug, Clone, Default)]
pub struct IlJob {
    pub id: String,
    pub company: String,
    /// making | checking | ready | failed
    pub state: String,
    pub step: String,
    pub slides: Vec<Value>,
    pub keys: Option<Vec<String>>,
    pub pdf_key: Option<String>,
    pub error: Option<String>,
    pub key: Option<String>,
    pub text: Option<Value>,
    pub colour: Option<Value>,
    pub look: Option<Value>,
    pub attempts: u32,
    pub started: Option<std::time::Instant>,
    pub done: Option<std::time::Instant>,
}
type Shared = Arc<Mutex<IlJob>>;
static JOBS: LazyLock<Mutex<HashMap<String, Shared>>> = LazyLock::new(Default::default);
pub fn get_job(id: &str) -> Option<IlJob> {
    JOBS.lock()
        .expect("jobs")
        .get(id)
        .map(|j| j.lock().expect("job").clone())
}

fn say(j: &mut IlJob) {
    let n = j.slides.len();
    if n > 1 {
        let done = j.slides.iter().filter(|s| s["state"] == "ready").count();
        j.step = format!("Making the slides: {done} of {n} done");
    } else if j.slides.first().is_some_and(|s| s["state"] == "checking") {
        j.step = "Checking the words, colors and brand look".into();
    } else if j
        .slides
        .first()
        .is_some_and(|s| s["attempts"].as_u64().unwrap_or(0) > 1)
    {
        j.step = "No picture came back, trying once more".into();
    } else {
        j.step = "Making the infographic".into();
    }
}

pub fn start_illustration(ig: Ig, i: IllustrateIn) -> IlJob {
    let id = uuid::Uuid::new_v4().simple().to_string()[..16].to_owned();
    let job = IlJob {
        id: id.clone(),
        company: i.company.clone(),
        state: "making".into(),
        step: "Starting".into(),
        slides: i
            .slides
            .iter()
            .map(|_| json!({ "state": "waiting", "attempts": 0 }))
            .collect(),
        started: Some(std::time::Instant::now()),
        ..Default::default()
    };
    let shared: Shared = Arc::new(Mutex::new(job.clone()));
    JOBS.lock().expect("jobs").insert(id, shared.clone());
    tokio::spawn(gtm_engine::spend::carry(async move {
        let r = run(&ig, &i, &shared).await;
        let mut j = shared.lock().expect("job");
        match r {
            Ok(()) => {
                j.state = "ready".into();
                j.step = "Ready".into();
                j.key = j.keys.as_ref().and_then(|k| k.first().cloned());
                j.text = j
                    .slides
                    .first()
                    .map(|s| s["text"].clone())
                    .filter(|v| !v.is_null());
                j.colour = j
                    .slides
                    .first()
                    .map(|s| s["colour"].clone())
                    .filter(|v| !v.is_null());
                j.look = j
                    .slides
                    .first()
                    .map(|s| s["look"].clone())
                    .filter(|v| !v.is_null());
                j.attempts = j
                    .slides
                    .first()
                    .and_then(|s| s["attempts"].as_u64())
                    .unwrap_or(0) as u32;
            }
            Err(e) => {
                j.state = "failed".into();
                j.step = "Kept the clean version".into();
                j.error = Some(if e.is_empty() {
                    "Something went wrong".into()
                } else {
                    e
                });
                j.text = j
                    .slides
                    .first()
                    .map(|s| s["text"].clone())
                    .filter(|v| !v.is_null());
                j.colour = j
                    .slides
                    .first()
                    .map(|s| s["colour"].clone())
                    .filter(|v| !v.is_null());
            }
        }
        j.done = Some(std::time::Instant::now());
    }));
    job
}

async fn run(ig: &Ig, i: &IllustrateIn, job: &Shared) -> Result<(), String> {
    let eyes = Eyes::new(ig, &i.company);
    let many = i.slides.len() > 1;
    let first = make_slide(ig, i, job, 0, None, &eyes).await;
    let Some(first) = first else {
        let e = job.lock().expect("job").slides[0]["error"]
            .as_str()
            .unwrap_or("The picture couldn't be made")
            .to_owned();
        return Err(format!("{}{e}", if many { "Slide 1: " } else { "" }));
    };
    let mut imgs = vec![Some(first.clone())];
    let rest: Vec<usize> = (1..i.slides.len()).collect();
    for chunk in rest.chunks(3) {
        let made = futures::future::join_all(
            chunk
                .iter()
                .map(|&n| make_slide(ig, i, job, n, Some(&first), &eyes)),
        )
        .await;
        imgs.extend(made);
    }
    if let Some(bad) = imgs.iter().position(Option::is_none) {
        let e = job.lock().expect("job").slides[bad]["error"]
            .as_str()
            .unwrap_or("The picture couldn't be made")
            .to_owned();
        return Err(format!("Slide {}: {e}", bad + 1));
    }
    let imgs: Vec<Vec<u8>> = imgs.into_iter().flatten().collect();
    let base = format!(
        "infographics/{}/{}-{}",
        safe(&i.company),
        safe(&i.ig_id),
        chrono::Utc::now().timestamp_millis()
    );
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
                    .map_err(|e| e.to_string())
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

async fn make_slide(
    ig: &Ig,
    i: &IllustrateIn,
    job: &Shared,
    n: usize,
    anchor: Option<&Vec<u8>>,
    eyes: &Eyes,
) -> Option<Vec<u8>> {
    let s = &i.slides[n];
    let t0 = std::time::Instant::now();
    let set = |f: &dyn Fn(&mut Value)| {
        let mut j = job.lock().expect("job");
        f(&mut j.slides[n]);
        say(&mut j);
    };
    let mut error: Option<String> = None;
    let mode = i.mode.clone();
    for attempt in 1..=2 {
        set(&|r| {
            r["state"] = json!("making");
            r["attempts"] = json!(attempt);
            r["mode"] = json!(mode);
        });
        let refs: Vec<Vec<u8>> = i.refs.iter().take(3).cloned().collect();
        let prompt = build_prompt(&PromptIn {
            words: &s.words,
            palette: &i.palette,
            style: &i.style,
            brand: &i.brand,
            template: &i.template,
            mode: &mode,
            ref_count: refs.len(),
            slide: Some((n + 1, i.slides.len(), &s.role, anchor.is_some())),
            fix: None,
        });
        let mut images = vec![s.blueprint.clone()];
        images.extend(refs);
        images.extend(anchor.cloned());
        let raw = match ig
            .maker
            .picture(&i.company, &i.ig_id, &images, &prompt, None, None)
            .await
        {
            Ok(r) => r,
            Err(e) => {
                let f = if e.is_empty() {
                    "The picture couldn't be made".to_owned()
                } else {
                    e
                };
                set(&|r| push_try(r, &mode, &f));
                error = Some(f);
                continue;
            }
        };
        let Ok(img) = fit(&raw) else {
            error = Some("The picture couldn't be read".into());
            break;
        };
        set(&|r| r["state"] = json!("checking"));
        let colour = check_colour(&img, &i.palette);
        let look_refs: Vec<Vec<u8>> = anchor
            .into_iter()
            .cloned()
            .chain(i.refs.iter().cloned())
            .take(3)
            .collect();
        let look_refs = if anchor.is_some() {
            look_refs
        } else {
            i.refs.clone()
        };
        let (text, look) = futures::join!(
            check_text(&img, &s.words, eyes),
            check_brand(&img, &look_refs, &i.brand, eyes)
        );
        set(&|r| {
            r["colour"] = colour.clone();
            r["text"] = text.clone();
            r["look"] = look.clone();
        });
        let secs = t0.elapsed().as_secs_f64().round() as i64;
        set(&|r| {
            r["state"] = json!("ready");
            r["seconds"] = json!(secs);
        });
        return Some(img);
    }
    let secs = t0.elapsed().as_secs_f64().round() as i64;
    set(&|r| {
        r["state"] = json!("failed");
        r["error"] = json!(error);
        r["seconds"] = json!(secs);
    });
    None
}
