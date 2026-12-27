//! Creatives makes pictures and videos from chat. Three chat tools, names kept stable for the Chief's
//! hand-offs: `make_image`, `make_video` and `open_maker`.
//!
//! - With a picture key (the person's own fal or Higgsfield key in Settings › Pictures, or their data key when it
//!   makes pictures), making asks first: an Approve card with the cost. The yes queues one `creatives.make` job, which
//!   makes the versions with the ad engine (`gads::make`, the same engine as Make › Ad), keeps them in Make as drafts,
//!   puts a "ready" item in Work and posts the pictures back into the chat.
//! - With no key, nothing is spent: the maker opens filled in from the chat, and one line says where to add a key.
//! - A video ask that names no kind gets the kinds back, each a link to its maker, filled in.
//!
//! What the chat wrote is kept as a brief (a draft with a `fill`), so every maker opens with the chat's words in it:
//! `/agent/creatives?open=make:fill:<draft id>[:<maker>]`.
use super::chat_tools::{At, Out};
use super::runner::{Done, JobCtx};
use super::{AErr, AR, Cx, bad, sv};
use gtm_areas::ads::make::{self as m, BrandLook, Fonts};
use gtm_areas::b::records;
use gtm_areas::gads::make::MakeAd;
use gtm_areas::toolkit::js;
use serde_json::{Value, json};

/// The chat tools (stable: other agents hand work to them by these names).
pub const TOOLS: &[&str] = &["make_image", "make_video", "open_maker"];
/// The action an Approve card runs, and the job it queues.
pub const ACTION: &str = "creatives.make";
pub const JOB: &str = "creatives.make";
/// Where the person adds a picture or video key (a real Settings tab: settings.tsx "pictures").
pub const KEY_PLACE: &str = "Settings › Pictures";
/// The one line said when there is no key.
pub const NO_KEY_LINE: &str =
    "To make it here from the chat, add your own picture key in Settings › Pictures.";

/// The makers a chat can open, and what each is for (the video kinds the owner listed).
const VIDEO_KINDS: &[(&str, &str, &str)] = &[
    (
        "motion_ad",
        "An ad with motion graphics",
        "no footage needed: your words on a moving picture, 6-second clips",
    ),
    (
        "demo",
        "A product demo",
        "a presenter walks through the product from a script",
    ),
    (
        "explainer",
        "An explainer",
        "an illustrated scene that moves, 6-second clips",
    ),
    (
        "talking_head",
        "A talking head from your recording",
        "upload your clip; it's cut and captioned",
    ),
    (
        "ad15",
        "A 15-second video ad",
        "3 scenes of 5 seconds, made and joined",
    ),
];

/// The kind words for the 15-second video ad (several scenes; made and joined; owner's open item).
fn is_ad15(kind: &str) -> bool {
    matches!(
        kind,
        "ad15" | "15s" | "15_second" | "15-second" | "multi_scene" | "scenes" | "long_ad"
    )
}
/// The least scenes in a video ad made in scenes, each about 5 seconds: no most, each is priced on the card.
const SCENES_MIN: usize = 2;
/// Each scene's length when there are 3 (3 × 5 s = 15 s); 2 scenes keep their whole 6 seconds.
const SCENE_SECS: f64 = 5.0;

/// The scenes the chat wrote: what each shows, its words on screen and what moves.
fn scenes_of(a: &Value) -> Vec<Value> {
    a["scenes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| {
            if x.is_string() {
                json!({ "about": clean(x, ABOUT_MAX), "headline": "", "motion": "" })
            } else {
                json!({ "about": clean(&x["about"], ABOUT_MAX), "headline": clean(&x["headline"], WORDS_MAX), "motion": clean(&x["motion"], MOTION_MAX) })
            }
        })
        .filter(|x| !sv(&x["about"]).is_empty() || !sv(&x["headline"]).is_empty())
        .collect()
}
fn ad_secs(n: usize) -> u32 {
    if n >= 3 {
        n as u32 * SCENE_SECS as u32
    } else {
        12
    }
}

/// The longest a brief, a scene or a script can be; words drawn on the picture; what moves. Past these the AI is told
/// (`too_long`): a brief is never cut quietly.
const ABOUT_MAX: usize = 10_000;
const WORDS_MAX: usize = 500;
const MOTION_MAX: usize = 3_000;

/// The first part of a brief that is too long to use whole, in words for the AI.
fn too_long(a: &Value) -> Option<String> {
    let over = |v: &Value, name: &str, max: usize| {
        let n = js::trim(&sv(v)).encode_utf16().count();
        (n > max).then(|| format!("{name} is {n} characters and {max} is the most: shorten it with the person. Nothing was cut or made"))
    };
    let part = |x: &Value, of: &str| {
        over(&x["about"], &format!("{of}about"), ABOUT_MAX)
            .or_else(|| over(&x["headline"], &format!("{of}the headline"), WORDS_MAX))
            .or_else(|| over(&x["button"], &format!("{of}the button"), WORDS_MAX))
            .or_else(|| over(&x["motion"], &format!("{of}motion"), MOTION_MAX))
    };
    part(a, "")
        .or_else(|| over(&a["script"], "the script", ABOUT_MAX))
        .or_else(|| {
            a["scenes"]
                .as_array()?
                .iter()
                .enumerate()
                .find_map(|(i, x)| {
                    let of = format!("scene {}: ", i + 1);
                    if x.is_string() {
                        over(x, &of, ABOUT_MAX)
                    } else {
                        part(x, &of)
                    }
                })
        })
}

fn clean(v: &Value, max: usize) -> String {
    js::slice(js::trim(&sv(v)), max).to_owned()
}

/// A size word (or an ad size id) as the ad engine's size id; None when it isn't one of them.
fn size_named(v: &Value) -> Option<&'static str> {
    Some(match sv(v).to_lowercase().trim() {
        "" | "square" | "1:1" | "li-1x1" => "li-1x1",
        "tall" | "portrait" | "4:5" | "li-4x5" => "li-4x5",
        "wide" | "landscape" | "1.91:1" | "li-1.91" => "li-1.91",
        "story" | "vertical" | "9:16" | "reel" | "meta-9x16" => "meta-9x16",
        _ => return None,
    })
}
fn size_id(v: &Value) -> &'static str {
    size_named(v).unwrap_or_else(|| nearest_size(&sv(v)))
}
/// The size nearest in shape to one we don't have ("16:9", "1200x628", "3:4"); square when it says no shape.
fn nearest_size(want: &str) -> &'static str {
    let n: Vec<f64> = want
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter_map(|x| x.parse().ok())
        .filter(|x| *x > 0.0)
        .collect();
    let [w, h] = n[..] else { return "li-1x1" };
    [
        ("li-1x1", 1.0),
        ("li-4x5", 0.8),
        ("li-1.91", 1.91),
        ("meta-9x16", 0.5625),
    ]
    .into_iter()
    .min_by(|a, b| {
        let d = |r: f64| (w / h / r).ln().abs();
        d(a.1).total_cmp(&d(b.1))
    })
    .map_or("li-1x1", |x| x.0)
}
/// The word the tools take for a size.
fn size_word(id: &str) -> &'static str {
    match id {
        "li-4x5" => "tall",
        "li-1.91" => "wide",
        "meta-9x16" => "story",
        _ => "square",
    }
}
fn size_name(id: &str) -> &'static str {
    match id {
        "li-4x5" => "tall 4:5",
        "li-1.91" => "wide 1.91:1",
        "meta-9x16" => "story 9:16",
        _ => "square 1:1",
    }
}

/// A maker's name as the person knows it.
fn maker_name(maker: &str) -> &'static str {
    match maker {
        "video_ad" | "motion_ad" => "the video ad maker",
        "cartoon" => "the picture maker, as a cartoon panel",
        "slide" | "carousel" => "the carousel maker",
        "social" => "the picture maker",
        "demo" => "the presenter video maker",
        "explainer" => "the video maker, as an explainer",
        "talking_head" => "the talking-head video maker",
        "video" => "the video kinds",
        _ => "the ad maker",
    }
}

/// The maker a tool's kind opens.
fn maker_of(tool: &str, kind: &str) -> &'static str {
    match (tool, kind) {
        ("make_image", "cartoon") => "cartoon",
        ("make_image", "slide") => "slide",
        ("make_image", "social") => "social",
        ("make_image", _) => "ad",
        ("make_video", "motion_ad" | "ad") => "video_ad",
        ("make_video", k) if is_ad15(k) => "video_ad",
        ("make_video", "demo") => "demo",
        ("make_video", "explainer" | "cartoon") => "explainer",
        ("make_video", "talking_head") => "talking_head",
        ("make_video", _) => "video",
        (_, "video_ad" | "motion_ad") => "video_ad",
        (_, k) => match k {
            "cartoon" => "cartoon",
            "slide" => "slide",
            "carousel" => "carousel",
            "social" => "social",
            "demo" => "demo",
            "explainer" => "explainer",
            "talking_head" => "talking_head",
            "video" => "video",
            _ => "ad",
        },
    }
}

/// What the picture is asked to be, for each maker (the person's words follow).
fn brief_for(maker: &str, about: &str) -> String {
    use gtm_areas::ads::make as m;
    let lead = match maker {
        "cartoon" => m::CARTOON_LEAD,
        "slide" | "carousel" => m::SLIDE_LEAD,
        "social" => m::SOCIAL_LEAD,
        "explainer" => m::EXPLAINER_LEAD,
        _ => "",
    };
    [lead, about]
        .iter()
        .filter(|x| !x.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ")
}

/// A link that opens Settings › Pictures on the agent's own page.
fn settings_link(agent: &str) -> String {
    if agent == "chief" || agent.is_empty() {
        "/agent?settings=pictures".into()
    } else {
        format!("/agent/{agent}?settings=pictures")
    }
}

/// A link to a maker, filled in from the chat's brief.
pub fn maker_link(fill: &str, maker: Option<&str>) -> String {
    match maker {
        Some(mk) => format!("/agent/creatives?open=make:fill:{fill}:{mk}"),
        None => format!("/agent/creatives?open=make:fill:{fill}"),
    }
}

/// The fields the chat wrote, as the makers read them (`fill` on the brief draft).
fn fill_of(tool: &str, a: &Value) -> Value {
    let kind = clean(&a["kind"], 30).to_lowercase();
    let maker = if tool == "open_maker" {
        maker_of(tool, &clean(&a["maker"], 30).to_lowercase())
    } else {
        maker_of(tool, &kind)
    };
    let video = matches!(maker, "video_ad" | "explainer");
    let versions = a["versions"]
        .as_f64()
        .or_else(|| sv(&a["versions"]).trim().parse().ok())
        .unwrap_or(if video { 1.0 } else { 2.0 })
        .max(1.0)
        .floor();
    let mut f = json!({
        "maker": maker,
        "kind": if video { "video" } else { "image" },
        "about": clean(&a["about"], ABOUT_MAX),
        "headline": clean(&a["headline"], WORDS_MAX),
        "button": clean(&a["button"], WORDS_MAX),
        "size": size_id(&a["size"]),
        "versions": versions,
        "motion": clean(&a["motion"], MOTION_MAX),
        "script": clean(&a["script"], ABOUT_MAX),
    });
    if let Some(b) = match &a["for_post"] {
        Value::Bool(b) => Some(*b),
        Value::String(t) => t.parse().ok(),
        _ => None,
    } {
        f["forPost"] = json!(b);
    }
    let scenes = scenes_of(a);
    if tool == "make_video" && is_ad15(&kind) && !scenes.is_empty() {
        f["scenes"] = Value::Array(scenes);
    }
    f
}

/// The brief kept as a draft (Drafts, `chief.drafts`), with the fields every maker reads. The same brief again (a
/// retry, a Continue) is the draft already kept, once.
async fn keep_fill(at: &At<'_>, cx: &Cx<'_>, fill: &Value) -> Result<String, String> {
    let (db, co) = (cx.db(), cx.co());
    let about = sv(&fill["about"]);
    let headline = sv(&fill["headline"]);
    let maker = sv(&fill["maker"]);
    let what = match maker.as_str() {
        "video_ad" | "explainer" | "demo" | "talking_head" | "video" => "Video brief",
        "carousel" | "slide" => "Carousel brief",
        "cartoon" => "Cartoon brief",
        _ => "Ad brief",
    };
    let name = if headline.is_empty() {
        js::slice(&about, 60).to_owned()
    } else {
        headline.clone()
    };
    let title = format!("{what}: {name}");
    let mut body = vec![];
    for (k, label) in [
        ("headline", "Headline"),
        ("about", "What it's about"),
        ("button", "Button"),
        ("motion", "What moves"),
        ("script", "Script"),
    ] {
        let v = sv(&fill[k]);
        if !v.is_empty() {
            body.push(format!("{label}: {v}"));
        }
    }
    for (k, x) in fill["scenes"].as_array().into_iter().flatten().enumerate() {
        let words = [sv(&x["about"]), sv(&x["headline"]), sv(&x["motion"])]
            .into_iter()
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        body.push(format!("Scene {}: {words}", k + 1));
    }
    body.push(format!("Size: {}", size_name(&sv(&fill["size"]))));
    let body = body.join("\n");
    if let Ok(v) = gtm_areas::b::chief::drafts(db, co, None).await
        && let Some(d) = v["rows"].as_array().and_then(|a| {
            a.iter()
                .find(|d| d["fill"] == *fill && d["body"].as_str() == Some(body.as_str()))
        })
    {
        return Ok(sv(&d["id"]));
    }
    let id = format!("d-{}", &uuid::Uuid::new_v4().simple().to_string()[..12]);
    let now = chrono::Utc::now();
    let doc = json!({ "value": {
        "id": id, "agent": "creatives", "kind": "other", "title": js::slice(&title, 120), "body": body,
        "at": now.to_rfc3339(), "by": at.user, "fill": fill,
    } });
    let rec = records::Rec {
        key: id.clone(),
        doc,
        sort: -(now.timestamp() as i32),
    };
    records::put(db, co, "chief", "frame.DRAFT", &[rec], false)
        .await
        .map_err(|e| e.to_string())?;
    Ok(id)
}

/// How pictures are paid for this company: its own key's provider ("fal" | "higgsfield"), or "credits" for its data
/// key when that makes pictures. None: no key, nothing can be made from the chat.
pub async fn pay_route(api: &crate::api::Api, co: &str) -> Option<String> {
    let st = api.gads.key_status(co).await.ok();
    let keys: Vec<String> = st
        .as_ref()
        .and_then(|s| s["keys"].as_object())
        .map(|k| k.keys().cloned().collect())
        .unwrap_or_default();
    let picked = st.as_ref().and_then(|s| s["pay"].as_str()).unwrap_or("");
    if keys.iter().any(|k| k == picked) {
        return Some(picked.to_owned());
    }
    for p in gtm_areas::gads::keys::PROVIDERS {
        if keys.iter().any(|k| k == p) {
            return Some(p.to_owned());
        }
    }
    (api.gads.pictures_on_data_key(co) && api.ads.ports.live(co)).then(|| "credits".to_owned())
}

/// The listed price of one version (the price list's, else the seeded one).
async fn each_usd(db: &gtm_db::PgPool, video: bool) -> f64 {
    let key = if video {
        "creatives.ad_video"
    } else {
        "creatives.ad_image"
    };
    let listed = sqlx::query_scalar::<_, f64>(
        "select est_usd::float8 from price_list where action_key = $1",
    )
    .bind(key)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    listed.unwrap_or_else(|| {
        gtm_engine::ledger::PRICE_SEED
            .iter()
            .find(|s| s[0] == key)
            .and_then(|s| s[5].as_f64())
            .unwrap_or(if video { 0.22 } else { 0.01 })
    })
}

fn money(x: f64) -> String {
    if x < 1.0 {
        format!("${x:.2}")
    } else {
        format!("${x:.2}").trim_end_matches(".00").to_owned()
    }
}

fn who_bills(pay: &str) -> &'static str {
    match pay {
        "fal" => " · billed to your fal account",
        "higgsfield" => " · billed to your Higgsfield account",
        // The data key makes them when there's no picture key: said, never a supplier's name.
        _ => " · on your data key",
    }
}

/// What a make tool came to: a result for the AI, or an Approve card.
pub enum Step {
    Got(Value),
    Ask(Out),
}

/// `make_image`, `make_video` and `open_maker`.
pub async fn tool(at: &At<'_>, cx: &Cx<'_>, name: &str, a: &Value) -> Step {
    if let Some(m) = too_long(a) {
        return Step::Got(json!({ "failed": m }));
    }
    if size_named(&a["size"]).is_none() {
        let near = nearest_size(&sv(&a["size"]));
        return Step::Got(json!({
            "failed": format!(
                "“{}” isn't a size this makes. The sizes are square 1:1, tall 4:5, wide 1.91:1 and story 9:16; the nearest is {}. Tell the person and ask if that's fine, then call again with size \"{}\". Nothing was made",
                sv(&a["size"]), size_name(near), size_word(near)
            ),
        }));
    }
    let fill = fill_of(name, a);
    let maker = sv(&fill["maker"]);
    let about = sv(&fill["about"]);
    let headline = sv(&fill["headline"]);
    // A video with no kind: the kinds, each a link to its maker filled in.
    if maker == "video" {
        let id = match keep_fill(at, cx, &fill).await {
            Ok(id) => id,
            Err(e) => return Step::Got(json!({ "failed": e })),
        };
        let kinds: Vec<Value> = VIDEO_KINDS
            .iter()
            .map(|(k, label, line)| {
                let mk = maker_of("make_video", k);
                json!({ "kind": k, "label": label, "line": line, "link": maker_link(&id, Some(mk)) })
            })
            .collect();
        return Step::Got(json!({
            "askWhich": kinds,
            "say": "Ask which kind of video in one short line and list these, each as a Markdown link to its maker (already filled in from this chat). When they pick motion_ad, explainer or ad15, call make_video again with that kind to make it (ad15: write the 3 scenes first and pass them as scenes)",
        }));
    }
    let needs_words = matches!(
        maker.as_str(),
        "ad" | "cartoon" | "slide" | "social" | "video_ad" | "explainer"
    );
    if name != "open_maker" && needs_words && about.is_empty() && headline.is_empty() {
        return Step::Got(
            json!({ "failed": "say what it's about (and the headline): write the words first, then call again" }),
        );
    }
    if name == "make_video" && is_ad15(&clean(&a["kind"], 30).to_lowercase()) {
        let n = fill["scenes"].as_array().map_or(0, Vec::len);
        if n < SCENES_MIN {
            return Step::Got(json!({
                "failed": "write the scenes first (3 make a 15-second ad, 2 at least, as many as the person asked for), each with what it shows (about), the words on screen (headline) and what moves (motion), then call make_video again with kind ad15 and scenes",
            }));
        }
    }
    let id = match keep_fill(at, cx, &fill).await {
        Ok(id) => id,
        Err(e) => return Step::Got(json!({ "failed": e })),
    };
    let link = maker_link(&id, None);
    let paid_maker = matches!(
        maker.as_str(),
        "ad" | "cartoon" | "slide" | "social" | "video_ad" | "explainer"
    );
    // Opening a maker, or a kind made in its own maker (a presenter demo, a talking head, a whole carousel).
    if name == "open_maker" || !paid_maker {
        return Step::Got(json!({
            "ok": true, "opened": maker_name(&maker), "link": link, "linkText": "Open the maker",
            "note": "The maker is filled in from this chat; nothing is made or spent until the person presses its button. Put the link in your answer as a Markdown link",
        }));
    }
    let Some(pay) = pay_route(cx.api, cx.co()).await else {
        return Step::Got(json!({
            "ok": true, "noKey": true, "link": link, "linkText": "Open the ad maker",
            "keyPlace": KEY_PLACE, "keyLink": settings_link(at.agent), "sayOnce": NO_KEY_LINE,
            "note": "Nothing was made or spent. Give the person the link (Markdown) to the maker, filled in from this chat, and say the one line in sayOnce about where to add a key, with keyLink as its link. Don't say you can't make pictures",
        }));
    };
    if name == "make_video" && is_ad15(&clean(&a["kind"], 30).to_lowercase()) {
        return ad15_card(cx, &fill, &id, &link, &pay).await;
    }
    let video = sv(&fill["kind"]) == "video";
    let n = fill["versions"].as_f64().unwrap_or(1.0);
    let usd = each_usd(cx.db(), video).await * n;
    let size = sv(&fill["size"]);
    let things = match (video, n as i64) {
        (true, 1) => "1 video".to_owned(),
        (true, k) => format!("{k} videos"),
        (false, 1) => "1 picture".to_owned(),
        (false, k) => format!("{k} pictures"),
    };
    let name_it = if headline.is_empty() {
        js::slice(&about, 50).to_owned()
    } else {
        headline.clone()
    };
    let title = format!("Make {things} · {name_it}");
    let line = format!(
        "About {}{}{}{}",
        money(usd),
        who_bills(&pay),
        if n > 1.0 {
            format!(" · {} × {}", n as i64, money(usd / n))
        } else {
            String::new()
        },
        if video { " · 6-second clips" } else { "" }
    );
    let body = json!({
        "fill": id, "maker": maker, "kind": fill["kind"], "size": size, "versions": n, "pay": pay,
        "about": about, "headline": headline, "button": fill["button"], "motion": fill["motion"], "forPost": fill["forPost"],
        // Its listed price: a plan's yes checks it fits the monthly limit.
        "estUsd": (usd * 1000.0).round() / 1000.0,
    });
    Step::Ask(Out::Asked {
        text: format!(
            "I can make {things} ({}) for “{name_it}”. It needs your yes first: Approve to start; they land in Make as drafts and come back here. Or [change the words in the maker]({link}).",
            size_name(&size)
        ),
        title,
        line,
        // Its structured price on the card too, as every paid card has.
        action: json!({ "name": ACTION, "body": body, "estUsd": (usd * 1000.0).round() / 1000.0 }),
    })
}

/// The 15-second video ad's Approve card: its scenes, the price of every scene's clip, and where it's billed.
async fn ad15_card(cx: &Cx<'_>, fill: &Value, id: &str, link: &str, pay: &str) -> Step {
    let scenes = fill["scenes"].as_array().cloned().unwrap_or_default();
    let n = scenes.len();
    let secs = ad_secs(n);
    let usd = each_usd(cx.db(), true).await * n as f64;
    let headline = sv(&fill["headline"]);
    let name_it = if headline.is_empty() {
        js::slice(&sv(&scenes[0]["about"]), 50).to_owned()
    } else {
        headline
    };
    let size = sv(&fill["size"]);
    let body = json!({
        "fill": id, "maker": "video15", "kind": "video", "size": size, "versions": 1, "pay": pay,
        "about": fill["about"], "headline": fill["headline"], "button": fill["button"], "scenes": scenes,
        "estUsd": (usd * 1000.0).round() / 1000.0,
    });
    Step::Ask(Out::Asked {
        text: format!(
            "I can make a {secs}-second video ad ({}) for “{name_it}”: {n} scenes, each made and then joined. It needs your yes first: Approve to start; it lands in Make as a draft and comes back here. Or [change the words in the maker]({link}).",
            size_name(&size)
        ),
        title: format!("Make a {secs}-second video ad · {name_it}"),
        line: format!(
            "About {}{} · {n} scenes × {}, joined",
            money(usd),
            who_bills(pay),
            money(usd / n as f64)
        ),
        action: json!({ "name": ACTION, "body": body, "estUsd": (usd * 1000.0).round() / 1000.0 }),
    })
}

// ---- a picture with its LinkedIn post ----------------------------------------------------------------------------

/// Which picture(s) each waiting post of a plan's run gets: a picture ask each (its versions kept, the first shown),
/// or, with more posts than asks, one picture each in order.
fn pair_up(posts: usize, asks: &[Vec<Value>]) -> Vec<Vec<Value>> {
    if posts <= asks.len() {
        return asks.iter().take(posts).cloned().collect();
    }
    asks.iter()
        .flatten()
        .take(posts)
        .map(|x| vec![x.clone()])
        .collect()
}

/// The pictures a plan's run made go on that run's LinkedIn drafts (and its post went out as text): the file is kept with the company's post pictures, so it shows on the draft and
/// is posted with it. Called when a picture is made and when a draft is saved, whichever comes last. Only a post still
/// waiting for review; never one the person took the picture off or gave another. Returns each post it's on: (id, title).
pub(crate) async fn attach_pictures(
    api: &crate::api::Api,
    co: &str,
    plan: &str,
    round: i32,
) -> Result<Vec<(String, String)>, String> {
    let db = &api.db;
    let of_run = |x: &Value| x["plan"] == json!(plan) && x["round"].as_i64() == Some(round.into());
    let doc: Option<Value> =
        sqlx::query_scalar("select doc from company_state where company_id = $1 and key = 'gtm'")
            .bind(co)
            .fetch_optional(db)
            .await
            .map_err(|e| e.to_string())?;
    let doc = doc.unwrap_or(Value::Null);
    let has_posts = doc["social"]["posts"]
        .as_array()
        .is_some_and(|a| a.iter().any(|p| of_run(p) && p["state"] == "review"));
    if !has_posts {
        return Ok(vec![]);
    }
    // An ad picture is for the post unless the plan also runs ads (or it was made for something else).
    let runs_ads: bool = sqlx::query_scalar(
        "select exists (select 1 from goal_plans p, jsonb_array_elements(p.steps) s
           where p.company_id::text = $1 and p.id::text = $2 and s->>'agent' in ('ads', 'abm'))",
    )
    .bind(co)
    .bind(plan)
    .fetch_one(db)
    .await
    .map_err(|e| e.to_string())?;
    let mut mine: Vec<Value> = doc["creatives"]["made"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| {
            of_run(x)
                && x["kind"] == "image"
                && x["key"].is_string()
                && x["state"] != "discarded"
                && match x["forPost"].as_bool() {
                    Some(yes) => yes,
                    None => x["maker"] != "ad" || !runs_ads,
                }
        })
        .cloned()
        .collect();
    // Oldest ask first (Make lists the newest first), its versions in order.
    mine.sort_by_key(|x| (x["t"].as_i64().unwrap_or(0), sv(&x["id"])));
    let mut asks: Vec<Vec<Value>> = vec![];
    for x in mine {
        let id = sv(&x["id"]);
        let ask = id
            .rsplit_once('-')
            .map_or(id.as_str(), |(a, _)| a)
            .to_owned();
        match asks.iter_mut().find(|a| a[0]["_ask"] == json!(ask)) {
            Some(a) => a.push(x),
            None => {
                let mut x = x;
                x["_ask"] = json!(ask);
                asks.push(vec![x]);
            }
        }
    }
    if asks.is_empty() {
        return Ok(vec![]);
    }
    // Each picture's own copy with the post pictures (where a post's picture is shown and posted from).
    let mut kept = std::collections::HashMap::new();
    for x in asks.iter().flatten() {
        let from = sv(&x["key"]);
        let ext = from.rsplit('.').next().unwrap_or("jpg");
        let to = format!(
            "{}made-{}.{ext}",
            gtm_areas::infographics::company_prefix(co),
            sv(&x["id"])
        );
        if api.ads.files.read(&to).await.is_none() {
            let bytes = api
                .ads
                .files
                .read(&from)
                .await
                .ok_or("The picture's file is missing")?;
            let mime = match ext {
                "jpg" | "jpeg" => "image/jpeg",
                "webp" => "image/webp",
                _ => "image/png",
            };
            api.ads
                .files
                .put(&to, &bytes, mime)
                .await
                .map_err(|e| e.to_string())?;
        }
        kept.insert(sv(&x["id"]), to);
    }
    super::outbound_jobs::edit_gtm(db, co, "creatives", |g| {
        if !g["social"]["infographics"].is_array() {
            g["social"]["infographics"] = json!([]);
        }
        let igs = g["social"]["infographics"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        // Put there by this and still as it was put (the person hasn't picked another version).
        let ours = |p: &Value| {
            igs.iter().any(|i| {
                i["id"] == p["infographicId"] && i["plan_run"].is_string() && i["cur"] == json!(0)
            })
        };
        let waiting: Vec<usize> = g["social"]["posts"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .filter(|(_, p)| {
                of_run(p)
                    && p["state"] == "review"
                    && p["igOff"] != json!(true)
                    && !p["creativeId"].is_string()
                    && (!p["infographicId"].is_string() || ours(p))
            })
            .map(|(i, _)| i)
            .collect();
        let mut on = vec![];
        for (i, pics) in waiting.iter().zip(pair_up(waiting.len(), &asks)) {
            let now = chrono::Utc::now();
            let at = gtm_areas::b::now_iso();
            let versions: Vec<Value> = pics
                .iter()
                .map(|x| {
                    json!({ "keys": [kept.get(&sv(&x["id"]))], "at": x["at"], "note": "Made for this post", "lookId": "",
                        "kind": "single", "plan": { "title": x["headline"], "slides": [] }, "checks": [] })
                })
                .collect();
            let post = &mut g["social"]["posts"][*i];
            let (pid, title) = (sv(&post["id"]), sv(&post["title"]));
            let id = format!("ig-{pid}");
            let new = post["infographicId"] != json!(id);
            post["infographicId"] = json!(id);
            post["kind"] = json!("image");
            if new && let Some(log) = post["log"].as_array_mut() {
                log.push(json!({ "at": at, "text": "The plan's picture was added: it goes out with the post" }));
            }
            let ig = json!({ "id": id, "title": pics[0]["headline"], "idea": pics[0]["brief"], "format": "list", "points": [],
                "theme": "light", "state": "ready", "v2": true, "kind": "single", "versions": versions, "cur": 0, "postId": pid,
                "from": "Creatives", "account": post["account"], "t": now.timestamp_millis(), "plan_run": format!("{plan}:{round}"),
                "log": [{ "at": at, "text": "Made by Creatives for this post" }] });
            if let Some(l) = g["social"]["infographics"].as_array_mut() {
                l.retain(|x| x["id"] != json!(id));
                l.push(ig);
            }
            on.push((pid, title));
        }
        on
    })
    .await
}

/// The line that says which draft a picture went on.
pub(crate) fn on_posts_line(on: &[(String, String)]) -> String {
    let l: Vec<String> = on
        .iter()
        .map(|(id, title)| format!("[{title}](/agent/linkedin?open=post:{id})"))
        .collect();
    match l.len() {
        0 => String::new(),
        1 => format!("It's on the post, and goes out with it: {}.", l[0]),
        _ => format!(
            "They're on the posts, and go out with them: {}.",
            l.join(", ")
        ),
    }
}

/// The plan run a job works for (the work graph's owner on every job, migration 0105).
pub(crate) async fn plan_of_job(db: &gtm_db::PgPool, job: &str) -> Option<(String, i32)> {
    sqlx::query_as::<_, (Option<String>, Option<i32>)>(
        "select plan_id::text, plan_round from jobs where id::text = $1",
    )
    .bind(job)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .and_then(|(p, r)| Some((p?, r?)))
}

// ---- the yes: queue the job --------------------------------------------------------------------------------------

/// What a waiting card's pictures cost now, how its line says it, and who is billed. None: no key can make them.
pub(crate) async fn price_now(cx: &Cx<'_>, b: &Value) -> Option<(f64, String, String)> {
    let pay = pay_route(cx.api, cx.co()).await?;
    let video = sv(&b["kind"]) == "video";
    // A video ad in scenes: one clip per scene.
    let n = match b["scenes"].as_array() {
        Some(sc) if !sc.is_empty() => sc.len() as f64,
        _ => b["versions"].as_f64().unwrap_or(1.0).max(1.0),
    };
    let usd = each_usd(cx.db(), video).await * n;
    let line = format!(
        "About {}{}{}",
        money(usd),
        who_bills(&pay),
        if video { " · 6-second clips" } else { "" }
    );
    Some((usd, line, pay))
}

/// `creatives.make` (an Approve card's action): the key checked again, then one job that makes the versions.
pub async fn run_action(cx: &Cx<'_>, b: &Value) -> AR {
    let co = cx.co();
    let Some(pay) = pay_route(cx.api, co).await else {
        return Err(bad(format!(
            "There's no picture key any more: add one in {KEY_PLACE} first"
        )));
    };
    let mut input = b.clone();
    // Its listed price, kept with the job: a plan's monthly limit counts it while it waits, and for the person's own
    // key (charged there, not in the ledger) once it may have been made.
    let video = sv(&b["kind"]) == "video";
    // The 15-second ad: one clip per scene.
    let n = match b["scenes"].as_array() {
        Some(sc) if !sc.is_empty() => sc.len() as f64,
        _ => b["versions"].as_f64().unwrap_or(1.0).max(1.0),
    };
    let est = (each_usd(cx.db(), video).await * n * 1000.0).round() / 1000.0;
    if let Some(m) = input.as_object_mut() {
        m.insert("estUsd".into(), json!(est));
        m.insert("pay".into(), json!(pay));
        if let Some(u) = cx.user_id() {
            m.insert("userId".into(), json!(u));
        }
    }
    let (id, _) = gtm_areas::b::jobs::enqueue(
        cx.db(),
        co,
        JOB,
        &input,
        gtm_areas::b::jobs::Opts {
            user_id: cx.user_id(),
            many: true,
            ..Default::default()
        },
    )
    .await
    .map_err(|e| AErr::Other(e.to_string()))?;
    Ok(json!({ "jobId": id }))
}

// ---- the job -----------------------------------------------------------------------------------------------------

/// The company's brand look, as Make › Ad sends it (Company › Brand).
async fn brand(db: &gtm_db::PgPool, co: &str) -> BrandLook {
    let doc: Option<Value> =
        sqlx::query_scalar("select doc from company_state where company_id = $1 and key = 'gtm'")
            .bind(co)
            .fetch_optional(db)
            .await
            .ok()
            .flatten();
    let b = doc
        .as_ref()
        .map(|d| d["creatives"]["brand"].clone())
        .unwrap_or(Value::Null);
    let name: String = sqlx::query_scalar("select name from workspaces where id::text = $1")
        .bind(co)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    BrandLook {
        name: Some(clean(&b["logoText"], 60))
            .filter(|n| !n.is_empty())
            .or_else(|| Some(name).filter(|n| !n.is_empty()))
            .unwrap_or_else(|| "the brand".into()),
        colors: b["colors"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|c| clean(c, 7))
                    .filter(|c| c.len() == 7 && c.starts_with('#'))
                    .take(6)
                    .collect()
            })
            .unwrap_or_default(),
        fonts: Fonts {
            head: clean(&b["fonts"]["head"], 60),
            body: clean(&b["fonts"]["body"], 60),
        },
        tone: Some(clean(&b["tone"], 200)).filter(|t| !t.is_empty()),
    }
}

/// A file of the company's, as the app serves it.
fn file_url(key: &str) -> String {
    format!(
        "/api/ads/file?k={}",
        url::form_urlencoded::byte_serialize(key.as_bytes()).collect::<String>()
    )
}

/// The made versions kept in Make as drafts (the company's `gtm` document, `creatives.made`, the list Make › Ad's own
/// runs add to; same ids, so a screen that watched the run too adds nothing twice).
async fn keep_made(db: &gtm_db::PgPool, co: &str, made: &[Value]) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    let doc: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id = $1 and key = 'gtm' for update",
    )
    .bind(co)
    .fetch_optional(&mut *tx)
    .await?;
    let mut doc = doc.unwrap_or_else(|| json!({}));
    if !doc.is_object() {
        doc = json!({});
    }
    if !doc["creatives"].is_object() {
        doc["creatives"] = json!({});
    }
    let have: Vec<Value> = doc["creatives"]["made"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut list: Vec<Value> = made
        .iter()
        .filter(|x| !have.iter().any(|h| h["id"] == x["id"]))
        .cloned()
        .collect();
    list.extend(have);
    doc["creatives"]["made"] = Value::Array(list);
    sqlx::query(
        "insert into company_state (company_id, key, doc, version, updated_by) values ($1, 'gtm', $2::jsonb, 1, 'creatives')
         on conflict (company_id, key) do update set doc = excluded.doc, version = company_state.version + 1, updated_at = now(), updated_by = 'creatives'",
    )
    .bind(co)
    .bind(gtm_areas::wh::store::stringify(&doc))
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

/// The job: the versions made with the ad engine, kept in Make, a Work item, and the pictures posted into the chat.
/// Done once: the ad job is saved on this job the moment it starts, and a run carried on after a restart follows that
/// one instead of making (and paying for) it again.
pub async fn make_job(ctx: &JobCtx<'_>) -> Result<Done, String> {
    if ctx.input["scenes"]
        .as_array()
        .is_some_and(|a| !a.is_empty())
    {
        return scenes_job(ctx).await;
    }
    let api = ctx.api;
    let (db, co) = (&api.db, ctx.company.as_str());
    let i = &ctx.input;
    let video = sv(&i["kind"]) == "video";
    let maker = sv(&i["maker"]);
    let about = clean(&i["about"], ABOUT_MAX);
    let headline = clean(&i["headline"], WORDS_MAX);
    let n = i["versions"].as_f64().unwrap_or(1.0).max(1.0);
    let things = match (video, n as i64) {
        (true, 1) => "1 video".to_owned(),
        (true, k) => format!("{k} videos"),
        (false, 1) => "1 picture".to_owned(),
        (false, k) => format!("{k} pictures"),
    };
    let name_it = if headline.is_empty() {
        js::slice(&about, 50).to_owned()
    } else {
        headline.clone()
    };
    let prog: Value = sqlx::query_scalar("select progress from jobs where id::text = $1")
        .bind(&ctx.id)
        .fetch_optional(db)
        .await
        .map_err(|e| e.to_string())?
        .unwrap_or(Value::Null);
    let ad_job = match prog["adJob"].as_str() {
        Some(j) => j.to_owned(),
        None if prog["starting"] == true => {
            return Err(
                "This may have started before the app stopped: check Creatives › Make before making it again"
                    .into(),
            );
        }
        None => {
            let pay = sv(&i["pay"]);
            let own = if pay == "fal" || pay == "higgsfield" {
                let key = api
                    .gads
                    .get_key(co, &pay)
                    .await
                    .ok()
                    .flatten()
                    .ok_or_else(|| {
                        format!("Your picture key isn't there any more: add it in {KEY_PLACE}")
                    })?;
                Some((pay.clone(), key))
            } else {
                None
            };
            let size = m::size(&sv(&i["size"]))
                .or_else(|| m::size("li-1x1"))
                .ok_or("No such size")?;
            ctx.save(&json!({ "starting": true, "title": format!("Making {things} · {name_it}") }))
                .await?;
            let motion = clean(&i["motion"], MOTION_MAX);
            let job = api
                .gads
                .start_ad(
                    &api.ads,
                    MakeAd {
                        company: co.to_owned(),
                        video,
                        size,
                        versions: n,
                        headline: headline.clone(),
                        sub: None,
                        cta: Some(clean(&i["button"], WORDS_MAX)).filter(|c| !c.is_empty()),
                        brief: {
                            let b = brief_for(&maker, &about);
                            if b.is_empty() { headline.clone() } else { b }
                        },
                        motion: Some(motion).filter(|x| !x.is_empty()).or_else(|| {
                            (maker == "explainer").then(|| {
                                "Characters and shapes move gently, like a short animation; every word stays perfectly still and sharp."
                                    .to_owned()
                            })
                        }),
                        brand: brand(db, co).await,
                        ref_key: None,
                        show_name: false,
                        own,
                        user: ctx.user.clone(),
                    },
                )
                .await;
            ctx.save(&json!({ "adJob": job.id })).await?;
            job.id
        }
    };
    // Wait for the versions (the ad engine runs them on its own durable job).
    let pause = std::time::Duration::from_millis(api.gads.poll_ms.unwrap_or(2000).max(20));
    let mut j = None;
    // Half an hour, and more for a long list (a few are made at a time).
    for _ in 0..900 * (1 + n as usize / 6) {
        match api.gads.get_ad_job(&ad_job).await {
            Some(x) if x.state != "making" => {
                j = Some(x);
                break;
            }
            Some(_) => {}
            None => return Err("The pictures couldn't be found".into()),
        }
        tokio::time::sleep(pause).await;
    }
    let Some(j) = j else {
        return Err("The pictures took too long: look in Creatives › Make".into());
    };
    let ready: Vec<(usize, &Value)> = j
        .versions
        .iter()
        .enumerate()
        .filter(|(_, v)| v["state"] == "ready" && v["key"].is_string())
        .collect();
    if ready.is_empty() {
        let why = j
            .versions
            .iter()
            .find_map(|v| v["error"].as_str())
            .unwrap_or("nothing came back");
        return Err(format!(
            "The {} didn't come out: {why}",
            if video { "video" } else { "pictures" }
        ));
    }
    let at = gtm_areas::b::now_iso();
    // The plan run this was made for, kept with each picture.
    let plan = plan_of_job(db, &ctx.id).await;
    let made: Vec<Value> = ready
        .iter()
        .map(|(k, v)| {
            let mut x = json!({ "id": format!("{}-{k}", j.id), "kind": if video { "video" } else { "image" }, "headline": if headline.is_empty() { js::slice(&about, 60).to_owned() } else { headline.clone() },
                "brief": about, "size": j.size, "key": v["key"], "video": v["video"], "state": "draft", "at": at, "maker": maker,
                "t": chrono::Utc::now().timestamp_millis() });
            if let Some(b) = i["forPost"].as_bool() {
                x["forPost"] = json!(b);
            }
            if let Some((p, r)) = &plan {
                x["plan"] = json!(p);
                x["round"] = json!(r);
            }
            x
        })
        .collect();
    keep_made(db, co, &made).await.map_err(|e| e.to_string())?;
    // A plan's picture goes on the plan's post (now, or when that post is written).
    let on = match &plan {
        Some((p, r)) if !video => attach_pictures(api, co, p, *r).await.unwrap_or_else(|e| {
            eprintln!("a plan's picture couldn't go on its post: {e}");
            vec![]
        }),
        _ => vec![],
    };
    let got = match (video, ready.len()) {
        (true, 1) => "1 video".to_owned(),
        (true, k) => format!("{k} videos"),
        (false, 1) => "1 picture".to_owned(),
        (false, k) => format!("{k} pictures"),
    };
    let _ = super::work::put_need_db(db, co, &json!({
        "id": format!("creatives:made:{}", j.id), "agent": "creatives", "grp": "needs",
        "title": format!("{got} ready: {}", js::slice(&name_it, 70)),
        "sub": "Made from a chat · approve or discard them in Make", "primary": { "label": "Open them", "open": "make" },
        "source": format!("job:{}", ctx.id),
    }))
    .await;
    let previews: Vec<String> = ready
        .iter()
        .enumerate()
        .map(|(k, (_, v))| format!("![Version {}]({})", k + 1, file_url(&sv(&v["key"]))))
        .collect();
    let clips: Vec<String> = ready
        .iter()
        .filter_map(|(_, v)| v["video"].as_str())
        .enumerate()
        .map(|(k, key)| format!("[Play clip {}]({})", k + 1, file_url(key)))
        .collect();
    let chat_line = format!(
        "Done: made {got} for “{name_it}”.\n\n{}{}\n\nThey're drafts in [Make](/agent/creatives?open=make): approve the ones you like and they move to [Approved creatives](/agent/creatives?open=approved).",
        previews.join(" "),
        if clips.is_empty() {
            String::new()
        } else {
            format!("\n\n{}", clips.join(" · "))
        }
    );
    let chat_line = if on.is_empty() {
        chat_line
    } else {
        format!("{chat_line} {}", on_posts_line(&on))
    };
    let failed = j.versions.len() - ready.len();
    let note = format!(
        "Made {got} for “{name_it}”{} · drafts in Creatives › Make",
        if failed > 0 {
            format!(" ({failed} didn't come out)")
        } else {
            String::new()
        }
    );
    Ok(Done {
        note,
        cost_usd: 0.0,
        provider: Some(if j.pay == "credits" {
            "creatives".into()
        } else {
            j.pay.clone()
        }),
        progress: json!({ "chatLine": chat_line, "made": made.iter().map(|x| x["id"].clone()).collect::<Vec<_>>() }),
    })
}

/// The person's own picture key for a job's pay route (None: the data key).
async fn own_key(
    api: &crate::api::Api,
    co: &str,
    pay: &str,
) -> Result<Option<(String, String)>, String> {
    if pay != "fal" && pay != "higgsfield" {
        return Ok(None);
    }
    let key = api
        .gads
        .get_key(co, pay)
        .await
        .ok()
        .flatten()
        .ok_or_else(|| format!("Your picture key isn't there any more: add it in {KEY_PLACE}"))?;
    Ok(Some((pay.to_owned(), key)))
}

/// The 15-second video ad's job: one clip per scene with the ad engine (each started once; its id saved on this job
/// the moment it starts, so a run carried on after a crash follows it instead of making and paying again), then the
/// clips joined into one video, kept in Make as a draft and posted back into the chat.
async fn scenes_job(ctx: &JobCtx<'_>) -> Result<Done, String> {
    let api = ctx.api;
    let (db, co) = (&api.db, ctx.company.as_str());
    let i = &ctx.input;
    let scenes = scenes_of(i);
    let n = scenes.len();
    if n < SCENES_MIN {
        return Err("A video ad in scenes needs 2 or more".into());
    }
    let secs = ad_secs(n);
    let headline = clean(&i["headline"], WORDS_MAX);
    let name_it = if headline.is_empty() {
        js::slice(&sv(&scenes[0]["about"]), 50).to_owned()
    } else {
        headline.clone()
    };
    let size = m::size(&sv(&i["size"]))
        .or_else(|| m::size("li-1x1"))
        .ok_or("No such size")?;
    let prog: Value = sqlx::query_scalar("select progress from jobs where id::text = $1")
        .bind(&ctx.id)
        .fetch_optional(db)
        .await
        .map_err(|e| e.to_string())?
        .unwrap_or(Value::Null);
    let mut ids: Vec<String> = prog["adJobs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect();
    // Cut off between "starting scene k" and its id: it may have started, so nothing is made twice.
    if let Some(k) = prog["startingScene"].as_u64()
        && k as usize >= ids.len()
    {
        return Err(
            "This may have started before the app stopped: check Creatives › Make before making it again"
                .into(),
        );
    }
    if ids.len() < n {
        let own = own_key(api, co, &sv(&i["pay"])).await?;
        let look = brand(db, co).await;
        ctx.save(&json!({ "title": format!("Making a {secs}-second video ad · {name_it}") }))
            .await?;
        for (k, sc) in scenes.iter().enumerate().skip(ids.len()) {
            ctx.save(&json!({ "startingScene": k })).await?;
            let words = sv(&sc["headline"]);
            let job = api
                .gads
                .start_ad(
                    &api.ads,
                    MakeAd {
                        company: co.to_owned(),
                        video: true,
                        size,
                        versions: 1.0,
                        headline: words.clone(),
                        sub: None,
                        cta: (k + 1 == n)
                            .then(|| clean(&i["button"], WORDS_MAX))
                            .filter(|c| !c.is_empty()),
                        brief: {
                            let about = sv(&sc["about"]);
                            if about.is_empty() {
                                words.clone()
                            } else {
                                about
                            }
                        },
                        motion: Some(sv(&sc["motion"])).filter(|x| !x.is_empty()),
                        brand: look.clone(),
                        ref_key: None,
                        show_name: false,
                        own: own.clone(),
                        user: ctx.user.clone(),
                    },
                )
                .await;
            ids.push(job.id);
            ctx.save(&json!({ "adJobs": ids, "startingScene": Value::Null }))
                .await?;
        }
    }
    // Wait for every scene (the ad engine makes them on its own durable jobs).
    let pause = std::time::Duration::from_millis(api.gads.poll_ms.unwrap_or(2000).max(20));
    let mut done = vec![];
    for id in &ids {
        let mut got = None;
        for _ in 0..900 * (1 + n / 6) {
            match api.gads.get_ad_job(id).await {
                Some(x) if x.state != "making" => {
                    got = Some(x);
                    break;
                }
                Some(_) => {}
                None => return Err("A scene couldn't be found".into()),
            }
            tokio::time::sleep(pause).await;
        }
        done.push(got.ok_or("The scenes took too long: look in Creatives › Make")?);
    }
    let mut clips = vec![];
    for (k, j) in done.iter().enumerate() {
        let v = j.versions.first().cloned().unwrap_or(Value::Null);
        let Some(video) = v["video"].as_str().filter(|_| v["state"] == "ready") else {
            let why = v["error"].as_str().unwrap_or("nothing came back");
            return Err(format!("Scene {} didn't come out: {why}", k + 1));
        };
        let bytes = api
            .ads
            .files
            .read(video)
            .await
            .ok_or_else(|| format!("Scene {}'s clip is missing", k + 1))?;
        clips.push((sv(&v["key"]), bytes));
    }
    let ffmpeg = gtm_areas::video::Video::from_env(db.clone())
        .ffmpeg()
        .await?;
    let joined = gtm_areas::video::join_scenes(
        &ffmpeg,
        &clips.iter().map(|c| c.1.clone()).collect::<Vec<_>>(),
        size.out,
        (n >= 3).then_some(SCENE_SECS),
    )
    .await?;
    let vkey = format!("{}{}-ad.mp4", m::ad_prefix(co), ctx.id);
    api.ads
        .files
        .put(&vkey, &joined, "video/mp4")
        .await
        .map_err(|e| e.to_string())?;
    let at = gtm_areas::b::now_iso();
    let mut made = json!({ "id": format!("{}-ad", ctx.id), "kind": "video", "headline": name_it, "brief": scenes.iter().map(|x| sv(&x["about"])).collect::<Vec<_>>().join(" / "),
        "size": size.id, "key": clips[0].0, "video": vkey, "state": "draft", "at": at, "maker": "video15", "scenes": n });
    if let Some((p, r)) = plan_of_job(db, &ctx.id).await {
        made["plan"] = json!(p);
        made["round"] = json!(r);
    }
    keep_made(db, co, std::slice::from_ref(&made))
        .await
        .map_err(|e| e.to_string())?;
    let _ = super::work::put_need_db(db, co, &json!({
        "id": format!("creatives:made:{}", ctx.id), "agent": "creatives", "grp": "needs",
        "title": format!("{secs}-second video ad ready: {}", js::slice(&name_it, 70)),
        "sub": "Made from a chat · approve or discard it in Make", "primary": { "label": "Open it", "open": "make" },
        "source": format!("job:{}", ctx.id),
    }))
    .await;
    let chat_line = format!(
        "Done: made a {secs}-second video ad for “{name_it}” ({n} scenes, joined).\n\n![First scene]({})\n\n[Play the video]({})\n\nIt's a draft in [Make](/agent/creatives?open=make): approve it and it moves to [Approved creatives](/agent/creatives?open=approved).",
        file_url(&clips[0].0),
        file_url(&vkey)
    );
    Ok(Done {
        note: format!(
            "Made a {secs}-second video ad for “{name_it}” · a draft in Creatives › Make"
        ),
        cost_usd: 0.0,
        provider: Some(if done[0].pay == "credits" {
            "creatives".into()
        } else {
            done[0].pay.clone()
        }),
        progress: json!({ "chatLine": chat_line, "made": [made["id"].clone()] }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kinds_open_the_right_maker() {
        assert_eq!(maker_of("make_image", "cartoon"), "cartoon");
        assert_eq!(maker_of("make_image", ""), "ad");
        assert_eq!(maker_of("make_video", ""), "video");
        assert_eq!(maker_of("make_video", "motion_ad"), "video_ad");
        assert_eq!(maker_of("make_video", "talking_head"), "talking_head");
        assert_eq!(maker_of("open_maker", "carousel"), "carousel");
        assert_eq!(size_id(&json!("story")), "meta-9x16");
        assert_eq!(size_id(&json!("")), "li-1x1");
        // A size we don't make: the nearest is offered, never square without a word.
        assert_eq!(size_named(&json!("16:9")), None);
        assert_eq!(nearest_size("16:9"), "li-1.91");
        assert_eq!(nearest_size("1080x1920"), "meta-9x16");
        assert_eq!(nearest_size("3:4"), "li-4x5");
        // A brief is used whole or sent back, never cut.
        assert_eq!(
            too_long(&json!({ "about": "x".repeat(10_000), "headline": "Hi" })),
            None
        );
        assert!(
            too_long(&json!({ "about": "x".repeat(10_001) })).is_some_and(|m| m.contains("10001"))
        );
        assert!(
            too_long(&json!({ "scenes": [{ "about": "a" }, { "headline": "h".repeat(600) }] }))
                .is_some_and(|m| m.starts_with("scene 2"))
        );
        assert_eq!(
            maker_link("d-1", Some("demo")),
            "/agent/creatives?open=make:fill:d-1:demo"
        );
        // Every size a tool can pick is one the ad engine makes.
        for s in ["square", "tall", "wide", "story"] {
            assert!(m::size(size_id(&json!(s))).is_some(), "{s}");
        }
        assert!(NO_KEY_LINE.contains(KEY_PLACE));
    }
}

/// Every Settings path the chat's prompts, tool descriptions and key messages name is a real Settings tab (the AI sent people to "Settings › Connections" for a picture key that isn't there).
#[cfg(test)]
mod settings_paths {
    const WEB_SETTINGS: &str =
        include_str!("../../../../../web/src/components/agent-frame/settings.tsx");
    /// The sources whose words reach the person through the chat or a maker.
    const SOURCES: &[(&str, &str)] = &[
        ("chat_tools.rs", include_str!("chat_tools.rs")),
        ("chat_mcp.rs", include_str!("chat_mcp.rs")),
        ("creatives_make.rs", include_str!("creatives_make.rs")),
        ("delegate.rs", include_str!("delegate.rs")),
        ("runner.rs", include_str!("runner.rs")),
        ("ads_keys.rs", include_str!("../ads_keys.rs")),
        ("ads_new.rs", include_str!("../ads_new.rs")),
        ("infographics.rs", include_str!("../infographics.rs")),
        (
            "gads/make.rs",
            include_str!("../../../../areas/src/gads/make.rs"),
        ),
        (
            "gads/keys.rs",
            include_str!("../../../../areas/src/gads/keys.rs"),
        ),
        (
            "video/mod.rs",
            include_str!("../../../../areas/src/video/mod.rs"),
        ),
        (
            "infographics/maker.rs",
            include_str!("../../../../areas/src/infographics/maker.rs"),
        ),
        (
            "infographics/engine.rs",
            include_str!("../../../../areas/src/infographics/engine.rs"),
        ),
    ];

    /// The Settings tabs' labels (SETTINGS_TABS and COMPANY_LINKS in settings.tsx).
    fn labels() -> Vec<String> {
        let start = WEB_SETTINGS
            .find("export const SETTINGS_TABS")
            .expect("SETTINGS_TABS in settings.tsx");
        let end = WEB_SETTINGS[start..]
            .find("const GROUPS")
            .map_or(WEB_SETTINGS.len(), |e| start + e);
        let re = regex::Regex::new(r#"(?:msg\(|\[")(?:"|)([A-Z][^"]+)""#).expect("re");
        re.captures_iter(&WEB_SETTINGS[start..end])
            .map(|c| c[1].to_owned())
            .collect()
    }

    #[test]
    fn every_settings_path_named_is_a_real_tab() {
        let labels = labels();
        for must in [
            "Connections",
            "Your AI",
            "Pictures",
            "Where data comes from",
        ] {
            assert!(labels.iter().any(|l| l == must), "{must} not in {labels:?}");
        }
        let re = regex::Regex::new(r"(.{0,2})Settings › ([A-Z][^\x22\\.,:;()]*)").expect("re");
        let mut bad = vec![];
        // A string continued on the next line (a backslash at the end) is read as one line, as Rust reads it.
        let joined = regex::Regex::new(r"\\\n\s*").expect("re");
        for (file, src) in SOURCES {
            let src = joined.replace_all(src, "");
            for line in src.lines() {
                let l = line.trim_start();
                if l.starts_with("//") {
                    continue;
                }
                for c in re.captures_iter(l) {
                    // Another product's own settings ("Instantly › Settings › API") aren't ours.
                    if c[1].ends_with("› ") {
                        continue;
                    }
                    let rest = c[2].trim();
                    let ok = labels.iter().any(|lab| {
                        rest.strip_prefix(lab.as_str()).is_some_and(|after| {
                            after.is_empty() || !after.starts_with(|ch: char| ch.is_alphanumeric())
                        })
                    });
                    if !ok {
                        bad.push(format!("{file}: Settings › {rest}"));
                    }
                }
            }
        }
        assert!(
            bad.is_empty(),
            "Settings paths with no such tab:\n{}",
            bad.join("\n")
        );
    }
}

/// "the idea is to not offer predetermined cartoon stuff, but … if I come up with something like that
/// and build a workflow around it, it should allow me to do it." A cartoon asked for is made as one; nothing offers it:
/// no plays entry, no screen's starting point, no video kind to pick, no ready-made plan.
#[cfg(test)]
mod cartoons_are_never_offered {
    use super::*;
    const PLAYS: &[(&str, &str)] = &[
        (
            "plays-catalogue.json (server)",
            include_str!("../../../../areas/src/b/pb/plays-catalogue.json"),
        ),
        (
            "plays-catalogue.json (web)",
            include_str!("../../../../../web/src/lib/plays-catalogue.json"),
        ),
    ];
    /// The Creatives screens' words (flows, the Make menu, the kinds of video).
    const SCREENS: &[(&str, &str)] = &[
        (
            "creatives spec.tsx",
            include_str!("../../../../../web/src/app/agent/creatives/_ui/spec.tsx"),
        ),
        (
            "creatives live.tsx",
            include_str!("../../../../../web/src/app/agent/creatives/_ui/live.tsx"),
        ),
        (
            "creatives live-fill.tsx",
            include_str!("../../../../../web/src/app/agent/creatives/_ui/live-fill.tsx"),
        ),
        (
            "flows-library.tsx",
            include_str!("../../../../../web/src/components/agent-frame/flows-library.tsx"),
        ),
    ];

    #[test]
    fn made_when_asked_and_never_offered() {
        assert_eq!(maker_of("make_image", "cartoon"), "cartoon");
        assert_eq!(maker_of("open_maker", "cartoon"), "cartoon");
        for (k, label, line) in VIDEO_KINDS {
            for w in [k, label, line] {
                assert!(!w.to_lowercase().contains("cartoon"), "video kind: {w}");
            }
        }
        let mut bad = vec![];
        for (f, src) in PLAYS {
            if src.to_lowercase().contains("cartoon") {
                bad.push(format!("{f} names a cartoon"));
            }
        }
        let words = regex::Regex::new(r#"\b(?:msg|t)\("([^"]*)""#).expect("re");
        for (f, src) in SCREENS {
            for c in words.captures_iter(src) {
                if c[1].to_lowercase().contains("cartoon") {
                    bad.push(format!("{f}: {}", &c[1]));
                }
            }
        }
        assert!(bad.is_empty(), "cartoons offered:\n{}", bad.join("\n"));
    }
}

/// The data key makes pictures when there's no picture key: its card says so, never a supplier's name.
#[cfg(test)]
mod data_key {
    use super::*;
    #[test]
    fn the_data_key_card_names_the_data_key_only() {
        assert_eq!(who_bills("credits"), " · on your data key");
        assert!(who_bills("fal").contains("fal"));
        for w in [who_bills("credits"), NO_KEY_LINE] {
            assert!(
                !w.to_lowercase().contains("treg") && !w.to_lowercase().contains("credit"),
                "{w}"
            );
        }
        assert!(is_ad15("ad15") && !is_ad15("motion_ad"));
        assert_eq!(ad_secs(3), 15);
        let a = json!({ "scenes": ["one", { "about": "two", "headline": "Two" }, { "about": "" }, "four", "five"] });
        assert_eq!(scenes_of(&a).len(), 4, "every scene, empty ones dropped");
        assert_eq!(ad_secs(4), 20);
    }
}
