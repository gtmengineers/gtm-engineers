//! An article asked for in chat, on the editor's own page (the one record an article has: `pages[]` of Search's
//! workspace). The chat, the plan board, Work, the jobs that write it and the editor all read its stage here. Before
//! 27 Dec the chat kept its articles as separate plan items (`wh.records` kind "plan") the editor never opened; those
//! come in as pages the first time the workspace is read ([`with_old_plan`]).
//!
//! While a job writes the page it carries `byJob` (`{ id, at, was, rewrite?, about? }`): the engine's own clock
//! leaves it alone, and if the job ends without a draft the page goes back to what it was ([`release`]).
use super::kit::{
    current_blocks_ref, leftover_line, leftovers, notify, open_count, page_log, score_own_keyword,
    settle_ask, to_page,
};
use super::{Cx, R, arr, list, num, page_at, page_mut, set, set_opt, st, truthy, unset};
use crate::search::markdown::{keep_media, markdown_to_blocks, plain_text, title_in};
use crate::toolkit::js;
use serde_json::{Value, json};

/// Where a page is, in the plan's words.
pub fn stage(p: &Value) -> &'static str {
    match st(&p["state"]) {
        "proposed" => "Idea",
        "researching" => "Brief",
        "waiting_claude" | "writing" | "changes" => "Writing",
        "review" => "Your turn",
        "approved" | "pr" => "Approved",
        "published" => "Published",
        "stopped" => "Removed",
        _ => "Planned",
    }
}

/// The stages a step may start from (`again`: the person asked for a written page to be updated). One list for the
/// step itself and for the check a late yes gets first. None: no such step.
pub fn stages_for(step: &str, again: bool) -> Option<&'static [&'static str]> {
    Some(match step {
        "plan" => &["Idea"],
        "write" if again => &[
            "Planned",
            "Brief",
            "Writing",
            "Your turn",
            "Approved",
            "Published",
        ],
        "write" => &["Planned", "Brief", "Writing"],
        "approve" => &["Your turn"],
        "publish" => &["Approved"],
        _ => return None,
    })
}

/// What a page is called: its outline's title, the one it was asked for with, else its keyword.
pub fn title_of(p: &Value) -> String {
    [&p["outline"]["title"], &p["planTitle"]]
        .into_iter()
        .filter_map(Value::as_str)
        .find(|t| !t.trim().is_empty())
        .map_or_else(|| super::kit::upper_first(st(&p["keyword"])), str::to_owned)
}

/// Something is writing it right now: the job that has it, else the engine.
pub fn under_way(p: &Value) -> bool {
    truthy(&p["byJob"]) || ["researching", "writing", "changes"].contains(&st(&p["state"]))
}

/// The page's row on the plan board.
pub fn plan_row(p: &Value) -> Value {
    json!({ "id": p["id"], "title": title_of(p), "kw": p["keyword"], "stage": stage(p), "due": p["due"] })
}

// ---- articles written the old way --------------------------------------------------------------------------------

/// The plan items that aren't pages yet. One that was never written gives way to a page on the same keyword.
fn missing<'a>(pages: &[Value], recs: &'a [Value]) -> Vec<&'a Value> {
    recs.iter()
        .filter(|r| {
            let id = js::string(&r["id"]);
            let written = !["Idea", "Planned", "Brief", "Writing"].contains(&st(&r["stage"]));
            let kw = st(&r["kw"]).trim().to_lowercase();
            !id.is_empty()
                && !truthy(&r["moved"])
                && !pages.iter().any(|p| {
                    p["id"].as_str() == Some(&id)
                        || (!written
                            && !kw.is_empty()
                            && st(&p["keyword"]).trim().to_lowercase() == kw)
                })
        })
        .collect()
}

/// An outline for a text that came without one: its own headings.
fn outline_of(title: &str, meta: &str, blocks: &[Value]) -> Value {
    let sections: Vec<Value> = blocks
        .iter()
        .filter(|b| b["kind"] == "h2")
        .map(|b| json!({ "h": b["text"], "tag": "everyone", "question": b["text"], "terms": [], "block": "paragraph" }))
        .collect();
    json!({ "angle": "", "angles": [], "titles": [title], "title": title, "meta": meta, "sections": sections,
        "linksOut": [], "linksIn": [], "schema": "Article", "target": words_of(blocks) })
}
/// An article's links, on the page's own list.
fn add_links(outline: &mut Value, links: Vec<(String, String)>) {
    if !outline["linksOut"].is_array() {
        set(outline, "linksOut", json!([]));
    }
    for (anchor, url) in links {
        let all = arr(outline, "linksOut");
        all.retain(|l| l["url"] != json!(url));
        all.push(json!({ "url": url, "anchor": anchor, "placed": true }));
    }
}
/// The words in a text's blocks, its title left out.
pub fn words_of(blocks: &[Value]) -> usize {
    blocks
        .iter()
        .filter(|b| b["kind"] != "h1")
        .map(|b| st(&b["text"]).split_whitespace().count())
        .sum()
}

/// A plan item as the page it should have been. The same item always gives the same page (ids included).
fn old_page(cx: &mut Cx, r: &Value, order: f64, site: &str) -> Value {
    let id = js::string(&r["id"]);
    let title = js::string(&r["title"]);
    let kw = match st(&r["kw"]).trim() {
        "" => title.to_lowercase(),
        k => k.to_owned(),
    };
    let mut c = score_own_keyword(cx, &kw);
    set(&mut c, "id", json!(id));
    set(&mut c, "keyword", json!(kw));
    let was = st(&r["stage"]);
    let text = |k: &str| r[k].as_str().filter(|t| !t.trim().is_empty());
    let dry = st(&r["note"]).starts_with("Dry run");
    let state = match was {
        "Idea" => "proposed",
        "Your turn" => "review",
        "Approved" => "approved",
        // "Published" with publishing off pushed nothing: it's approved, and can be published now.
        "Published" if dry => "approved",
        "Published" => "published",
        _ => "queued",
    };
    let mut p = to_page(cx, &c, order, st(&r["due"]), state);
    set(&mut p, "planTitle", json!(title));
    set(
        &mut p,
        "log",
        json!([{ "at": "", "text": "Asked for in chat" }]),
    );
    set_opt(&mut p, "slug", text("slug").map(|s| json!(s)));
    set_opt(&mut p, "instructions", text("about").map(|s| json!(s)));
    // A draft still queued from it is written from its brief.
    set_opt(&mut p, "briefText", text("brief").map(|s| json!(s)));
    let written = ["review", "approved", "published"].contains(&state);
    let mut texts: Vec<&str> = [text("previousDraft"), text("draft")]
        .into_iter()
        .flatten()
        .collect();
    if written && texts.is_empty() {
        texts.push("");
    }
    let mut links = vec![];
    let versions: Vec<Value> = texts
        .iter()
        .enumerate()
        .map(|(v, md)| {
            let mut n = 0;
            let mut bid = || {
                n += 1;
                format!("{id}-{}-{n}", v + 1)
            };
            let (md, l) = plain_text(md);
            links = l;
            let t = title_in(&md).unwrap_or_else(|| title.clone());
            json!({ "v": v + 1, "at": "", "blocks": markdown_to_blocks(&md, &t, &mut bid), "by": "claude" })
        })
        .collect();
    if let Some(last) = versions.last() {
        let blocks = list(&last["blocks"]).to_vec();
        let t = js::string(&blocks[0]["text"]);
        let mut o = outline_of(&t, "", &blocks);
        add_links(&mut o, links);
        set(&mut p, "outline", o);
        set(&mut p, "round", json!(versions.len()));
    }
    set(&mut p, "versions", Value::Array(versions));
    match state {
        "approved" => set(&mut p, "publish", json!({ "kind": "export" })),
        "published" => {
            let path = st(&r["url"]);
            let live = if path.starts_with('/') && !site.is_empty() {
                format!("https://{site}{path}")
            } else {
                path.to_owned()
            };
            set(
                &mut p,
                "publish",
                json!({ "kind": "export", "liveUrl": live }),
            );
            set(&mut p, "results", json!({ "weeks": [], "ai": [] }));
        }
        _ => {}
    }
    p
}

/// The workspace with every article the chat kept the old way as a page of it. True: some came in.
pub fn with_old_plan(s: &mut Value, recs: &[Value]) -> bool {
    let add: Vec<Value> = missing(list(&s["pages"]), recs)
        .into_iter()
        .cloned()
        .collect();
    if add.is_empty() {
        return false;
    }
    let mut cx = Cx::new(0, |_| 0, Some("old"));
    let site = js::tpl(&s["context"]["site"]);
    let site = if s["context"]["site"].is_string() {
        site
    } else {
        String::new()
    };
    let from = list(&s["pages"])
        .iter()
        .map(|x| num(&x["order"]))
        .fold(0., f64::max);
    for (i, r) in add.iter().enumerate() {
        let p = old_page(&mut cx, r, from + 1. + i as f64, &site);
        arr(s, "pages").push(p);
    }
    true
}

/// The plan board's rows: the pages (not the removed ones), then the old plan items that aren't pages yet.
pub fn plan_rows(pages: &[Value], recs: &[Value]) -> Vec<Value> {
    let mut on: Vec<&Value> = pages.iter().filter(|p| p["state"] != "stopped").collect();
    on.sort_by(|a, b| {
        num(&a["order"])
            .partial_cmp(&num(&b["order"]))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut out: Vec<Value> = on.into_iter().map(plan_row).collect();
    out.extend(missing(pages, recs).into_iter().map(|r| {
        let dry = r["stage"] == "Published" && st(&r["note"]).starts_with("Dry run");
        json!({ "id": r["id"], "title": r["title"], "kw": r["kw"], "stage": if dry { json!("Approved") } else { r["stage"].clone() }, "due": r["due"] })
    }));
    out
}

// ---- asked for, taken by a job, given back -----------------------------------------------------------------------

/// A page for a title asked for in chat, first in the plan. Its id. `beside`: another page is on this keyword already,
/// so this one gets an address of its own and never replaces the first on the site.
pub fn add(
    cx: &mut Cx,
    s: &mut Value,
    title: &str,
    keyword: &str,
    due: &str,
    beside: bool,
) -> R<String> {
    let c = match list(&s["candidates"])
        .iter()
        .find(|c| !beside && c["keyword"] == keyword)
    {
        Some(c) => c.clone(),
        None => score_own_keyword(cx, keyword),
    };
    let order = list(&s["pages"])
        .iter()
        .map(|x| num(&x["order"]))
        .fold(0., f64::min)
        - 1.;
    let mut p = to_page(cx, &c, order, due, "queued");
    let id = js::string(&p["id"]);
    set(&mut p, "planTitle", json!(title));
    set(&mut p, "dueFixed", json!(true));
    if beside {
        set(
            &mut p,
            "slug",
            json!(format!("{keyword} {}", js::slice(&id, 4))),
        );
    }
    set(
        &mut p,
        "log",
        json!([{ "at": cx.stamp(), "text": "Asked for in chat" }]),
    );
    if !beside {
        arr(s, "candidates").retain(|x| x["keyword"] != keyword);
    }
    arr(s, "pages").push(p);
    Ok(id)
}

/// The page is a job's from now on (`job` empty: about to be queued). `rewrite`: update the text it has.
pub fn take(cx: &Cx, s: &mut Value, i: usize, job: &str, rewrite: bool, about: &str) {
    let p = page_mut(s, i);
    if truthy(&p["byJob"]) {
        // Asked again while it is being written: what they added is kept for the text still to come.
        let mut b = p["byJob"].clone();
        if !job.is_empty() {
            set(&mut b, "id", json!(job));
            set(&mut b, "at", json!(cx.now));
        }
        let had = st(&b["about"]).to_owned();
        if !about.is_empty() && !had.contains(about) {
            let all = if had.is_empty() {
                about.to_owned()
            } else {
                format!("{had}\n{about}")
            };
            set(&mut b, "about", json!(all));
        }
        set(p, "byJob", b);
        return;
    }
    let was = match st(&p["state"]) {
        // Never back to a state something else would have to finish.
        "researching" | "writing" | "changes" => "queued".to_owned(),
        x => x.to_owned(),
    };
    let mut b = json!({ "id": job, "at": cx.now, "was": was });
    // What they asked for last time and never got (it stopped before the draft) still stands.
    let kept = st(&p["askedFor"]).to_owned();
    let about = if about.is_empty() { &kept } else { about };
    if rewrite {
        set(&mut b, "rewrite", json!(true));
    }
    if !about.is_empty() {
        set(&mut b, "about", json!(about));
        // A new article's brief stays with it: its later rounds of notes are written to it too.
        if !rewrite {
            set(p, "instructions", json!(about));
        }
    }
    set(p, "byJob", b);
    set(p, "state", json!("researching"));
    set(p, "t", json!(cx.now));
    if p["startedOn"].is_null() {
        set(p, "startedOn", json!(cx.today()));
    }
    for k in ["go", "startOn", "startError"] {
        unset(p, k);
    }
    page_log(
        cx,
        p,
        if rewrite {
            "Update started: reading the top 10 again"
        } else {
            "Research started"
        },
    );
}

/// The job ended without a draft: the page is what it was, and says why.
pub fn release(cx: &Cx, s: &mut Value, i: usize, why: &str) {
    let p = page_mut(s, i);
    let was = st(&p["byJob"]["was"]).to_owned();
    // An update that stopped is still wanted, said in words or not: trying it again carries it on.
    if truthy(&p["byJob"]["about"]) || truthy(&p["byJob"]["rewrite"]) {
        let a = json!(st(&p["byJob"]["about"]));
        set(p, "askedFor", a);
    }
    unset(p, "byJob");
    if p["state"] == "stopped" || p["state"] == "paused" {
        return;
    }
    let was = if was.is_empty() { "queued" } else { &was };
    set(p, "state", json!(was));
    if was == "queued" {
        set(p, "go", json!(false));
        set(p, "startError", json!(why));
    }
    page_log(cx, p, why);
}

/// What the editor's research of a page is asked with. The person already said go: a keyword that can mean two things
/// doesn't stop to ask (their own words go to the writer).
pub fn research_input(s: &Value, p: &Value) -> Value {
    let mut i = super::live::research_input(s, p);
    set(&mut i, "meaningPicked", json!(true));
    i
}
/// The demo company's recorded results as research (nothing was read, so there's nothing to compare lengths with).
pub fn recorded_research(p: &Value, items: &[Value]) -> Value {
    let serp: Vec<Value> = items
        .iter()
        .map(|x| json!({ "pos": x["pos"], "url": x["url"], "title": x["title"], "authority": null, "refDomains": null, "words": 0,
            "headings": 0, "faq": false, "updated": "", "readable": false }))
        .collect();
    json!({ "serp": serp, "wordRange": [0, 0], "headings": [], "terms": [{ "term": p["keyword"], "min": 2, "max": 12 }], "questions": [],
        "entities": [], "contentType": "guide", "aiOverview": { "present": false, "text": "", "cited": [] }, "aiAnswers": [] })
}
/// The research a job paid for, on its page at once: tried again within the day, the job reads it from here.
pub fn add_research(cx: &Cx, s: &mut Value, i: usize, got: &Value, usd: f64) {
    let p = page_mut(s, i);
    set(p, "research", got["research"].clone());
    if !list(&got["sources"]["steps"]).is_empty() {
        set(p, "sources", got["sources"].clone());
    }
    set(p, "researchFor", json!(cx.now));
    let n = list(&p["research"]["serp"]).len();
    page_log(
        cx,
        p,
        &format!(
            "Researched {n} ranking pages{}",
            super::kit::spent(&json!(usd))
        ),
    );
}

/// What the page's writer is given besides the brief: the searches' own words, the company, its rules and its proof.
pub fn material(s: &Value, p: &Value) -> String {
    let r = &p["research"];
    let words = |v: &Value, k: &str, n: usize| -> Vec<String> {
        list(v)
            .iter()
            .take(n)
            .filter_map(|x| x.as_str().or_else(|| x[k].as_str()))
            .map(str::to_owned)
            .collect()
    };
    let mut out = String::new();
    let mut line = |label: &str, v: &str| {
        if !v.trim().is_empty() {
            out.push_str(&format!("\n\n{label}: {v}"));
        }
    };
    line(
        "Headings the top pages share",
        &words(&r["headings"], "h", 12).join("; "),
    );
    line(
        "Questions people ask",
        &words(&r["questions"], "", 10).join(" | "),
    );
    line(
        "Words the top pages use",
        &words(&r["terms"], "term", 30).join(", "),
    );
    let range = list(&r["wordRange"]);
    if let (Some(lo), Some(hi)) = (range.first().map(num), range.get(1).map(num))
        && hi > 0.
    {
        line(
            "How long the top pages are",
            &format!("{lo:.0} to {hi:.0} words"),
        );
    }
    let c = &s["context"];
    line(
        "The company",
        &[&c["company"], &c["pitch"]]
            .into_iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(": "),
    );
    line("How it writes", c["voice"].as_str().unwrap_or(""));
    line("Its rules", &words(&s["rules"], "text", 40).join("; "));
    line(
        "Customer results you may use, word for word (never make one up)",
        &words(&s["proof"], "fact", 12).join(" | "),
    );
    out
}

/// The article is written: a new version on its page (every earlier one stays), checked as the editor checks one, and
/// waiting for the person. None: the page is gone.
/// `site`: the text of the company's own website, a source for what the article says about it.
pub fn add_draft(cx: &mut Cx, s: &mut Value, id: &str, md: &str, site: &str) -> R<Option<Value>> {
    let Some(i) = page_at(s, id) else {
        return Ok(None);
    };
    let (plain, links) = plain_text(md);
    let (body, meta) = split_meta(&plain);
    let (context, proof, rules) = (s["context"].clone(), s["proof"].clone(), s["rules"].clone());
    let competitors: Vec<Value> = list(&s["competitors"])
        .iter()
        .map(|c| c["domain"].clone())
        .collect();
    let p = &s["pages"][i];
    let title = title_in(&body).unwrap_or_else(|| title_of(p));
    let mut blocks = markdown_to_blocks(&body, &title, &mut || cx.uid());
    if let Some(old) = current_blocks_ref(p) {
        keep_media(old, &mut blocks);
    }
    let n = list(&p["versions"]).len();
    // What the person said for it and the text it had count as sources, like their company facts.
    let mut asked: Vec<String> = [
        &p["byJob"]["about"],
        &p["instructions"],
        &p["askedFor"],
        &context["pitch"],
    ]
    .into_iter()
    .filter_map(Value::as_str)
    .map(str::to_owned)
    .collect();
    asked.push(site.to_owned());
    if let Some(old) = current_blocks_ref(p) {
        asked.extend(
            old.iter()
                .filter_map(|b| b["text"].as_str())
                .map(str::to_owned),
        );
    }
    let mut outline = if p["outline"].is_object() && !truthy(&p["byJob"]["rewrite"]) {
        p["outline"].clone()
    } else {
        let mut o = outline_of(&title, st(&p["outline"]["meta"]), &blocks);
        for k in ["linksOut", "linksIn"] {
            if p["outline"][k].is_array() {
                set(&mut o, k, p["outline"][k].clone());
            }
        }
        o
    };
    set(&mut outline, "title", json!(title));
    // Its links, where the editor keeps a page's links: publishing puts each on its words.
    add_links(&mut outline, links);
    if let Some(m) = meta {
        set(&mut outline, "meta", json!(m));
    }
    let flags = crate::search::write::check_draft(
        &json!({ "keyword": p["keyword"], "blocks": blocks, "outline": outline,
        "research": p["research"], "context": context, "proof": proof, "rules": rules, "competitors": competitors, "namesOk": p["competitorsOk"], "asked": asked.join("\n") }),
    );
    if n > 0 {
        for b in &mut blocks {
            set(b, "changed", json!(true));
        }
    }
    let at = cx.stamp();
    let p = page_mut(s, i);
    let was = st(&p["byJob"]["was"]).to_owned();
    arr(p, "versions").push(json!({ "v": n + 1, "at": at, "blocks": blocks, "by": "claude" }));
    set(p, "flags", Value::Array(flags));
    set(p, "outline", outline);
    // The chat said the draft follows the brief: nothing waits on the outline.
    set(p, "briefOk", json!(true));
    super::live::auto_fix(p)?;
    let cut = taken_out(p);
    let round = num(&p["round"]) + 1.;
    set(p, "round", js::jnum(round));
    for k in ["byJob", "askedFor", "researchFor"] {
        unset(p, k);
    }
    if was == "published" || was == "pr" {
        set(p, "refresh", json!(true));
    }
    let line = format!(
        "Draft {} ready · {} must-fix, {} to consider",
        n + 1,
        open_count(p, "red"),
        open_count(p, "amber")
    );
    page_log(cx, p, &line);
    if p["state"] != "stopped" {
        set(p, "state", json!("review"));
        let t = title_of(p);
        notify(
            cx,
            s,
            &format!("Draft ready: “{t}”"),
            &format!("/content/{id}"),
        );
    }
    let p = &s["pages"][i];
    let blocks = current_blocks_ref(p).cloned().unwrap_or_default();
    let score = crate::search::score::live_score(p, &blocks, &[], 5, None);
    Ok(Some(json!({
        "title": title_of(p), "words": words_of(&blocks), "score": score.map(|x| x["total"].clone()),
        "removed": p["state"] == "stopped",
        // Sentences the checks took out (a number or quote with no source).
        "cut": cut,
    })))
}
/// What the checks took out of this draft, sentence by sentence: said in the chat, since it can be put back.
fn taken_out(p: &Value) -> Vec<String> {
    let kinds = ["No source", "Quote with no source"];
    let now = current_blocks_ref(p).map(Vec::as_slice).unwrap_or_default();
    let mut out: Vec<String> = vec![];
    for f in list(&p["flags"]) {
        if !truthy(&f["auto"]) || !kinds.contains(&st(&f["kind"])) {
            continue;
        }
        let text = now
            .iter()
            .find(|b| b["id"] == f["blockId"])
            .map_or("", |b| st(&b["text"]));
        for s in crate::search::write::sentences(st(&f["was"])) {
            if !text.contains(&s) && !out.contains(&s) {
                out.push(s);
            }
        }
    }
    out
}
/// "Meta description: …" on a line of its own is the page's description, not its text.
fn split_meta(md: &str) -> (String, Option<String>) {
    let is = |l: &str| {
        let l = l.trim().trim_matches('*');
        l.to_lowercase()
            .starts_with("meta description:")
            .then(|| {
                l["meta description:".len()..]
                    .trim_matches(['*', ' '])
                    .to_owned()
            })
            .filter(|m| !m.is_empty())
    };
    let Some(at) = md.lines().position(|l| is(l).is_some()) else {
        return (md.to_owned(), None);
    };
    let meta = md.lines().nth(at).and_then(is);
    let body: Vec<&str> = md
        .lines()
        .enumerate()
        .filter(|(i, _)| *i != at)
        .map(|(_, l)| l)
        .collect();
    (body.join("\n").trim().to_owned(), meta)
}

// ---- approved outside the editor ---------------------------------------------------------------------------------

/// What has to be put right in the editor before this draft can be approved.
pub fn blocked(p: &Value) -> Option<String> {
    let red = open_count(p, "red");
    if red > 0 {
        return Some(if red == 1 {
            "1 thing to fix first".into()
        } else {
            format!("{red} things to fix first")
        });
    }
    if p["action"] == "improve" && truthy(&p["url"]) && !truthy(&p["replaceOk"]) {
        return Some(format!(
            "Tick “Replace my article at {}” first",
            js::tpl(&p["url"])
        ));
    }
    let blocks = current_blocks_ref(p)?;
    let left = leftovers(blocks);
    left.first().map(|l| {
        format!(
            "{} to fix before approving: {}",
            left.len(),
            leftover_line(l)
        )
    })
}

/// Approve the draft away from its page (a Work card): the editor's own checks, then approved with its publishing
/// still to choose. Only an open page can send itself to the site, so nothing is left "publishing" here.
pub fn approve(cx: &mut Cx, s: &mut Value, i: usize, by: &str) -> Result<(), String> {
    if let Some(why) = blocked(&s["pages"][i]) {
        return Err(why);
    }
    let p = page_mut(s, i);
    set(p, "state", json!("approved"));
    set(p, "publish", json!({ "kind": "export" }));
    let by = (!by.is_empty()).then_some(by);
    settle_ask(cx, s, i, "draft", by);
    let line = by.map_or_else(
        || "Approved for publishing".to_owned(),
        |b| format!("Approved for publishing by {b}"),
    );
    page_log(cx, page_mut(s, i), &line);
    super::page::repurpose_if_none(cx, s, i);
    Ok(())
}

// ---- sent to the site ------------------------------------------------------------------------------------------------

/// The site section a committed file usually shows under: its folder's name ("content/blog/x.md" → "blog").
fn section_of(path: &str, slug: &str) -> String {
    let mut parts: Vec<&str> = path.split('/').collect();
    parts.pop();
    if parts.last() == Some(&slug) {
        parts.pop();
    }
    let d = parts.pop().unwrap_or("blog");
    let d = d.strip_prefix('_').unwrap_or(d);
    if d == "posts" { "blog" } else { d }.to_owned()
}

/// What the site answered, on the page (lib/store/publish.ts `publishLive`'s `done`): the server has the answer first,
/// and only what it keeps is still there on the next screen. `asked`: what was sent.
pub fn sent(cx: &mut Cx, s: &mut Value, id: &str, asked: &Value, res: &Value) {
    let Some(i) = page_at(s, id).filter(|i| s["pages"][*i]["state"] != "stopped") else {
        return;
    };
    let site = s["context"]["site"].as_str().unwrap_or("").to_owned();
    let slug = [&res["slug"], &asked["slug"]]
        .into_iter()
        .filter_map(Value::as_str)
        .find(|x| !x.is_empty())
        .unwrap_or("")
        .to_owned();
    let on = |section: &str| (!site.is_empty()).then(|| format!("https://{site}/{section}{slug}"));
    let kw = js::string(&s["pages"][i]["keyword"]);
    let kind = st(&res["kind"]).to_owned();
    let (publish, line, told) = match kind.as_str() {
        "github" => {
            let p = &s["pages"][i];
            let repo = st(&asked["settings"]["repo"]).to_owned();
            let live = res["liveUrl"].as_str().map(str::to_owned).or_else(|| {
                if p["action"] == "improve" && truthy(&p["url"]) && !site.is_empty() {
                    return Some(format!(
                        "https://{site}{}",
                        super::kit::path_of(st(&p["url"]))
                    ));
                }
                on(&format!("{}/", section_of(st(&res["path"]), &slug)))
            });
            let mut pb = json!({ "kind": kind, "prUrl": res["prUrl"], "prOpenedAt": cx.now, "prRepo": repo, "path": res["path"], "slug": slug });
            set_opt(
                &mut pb,
                "prNumber",
                res["number"].is_number().then(|| res["number"].clone()),
            );
            set_opt(&mut pb, "liveGuess", live.map(|l| json!(l)));
            let n = res["number"]
                .as_i64()
                .map(|n| format!(" #{n}"))
                .unwrap_or_default();
            let merger = st(&s["connections"]["publish"]["merger"]);
            let told = (!merger.is_empty()).then(|| format!("Asked {merger} to merge “{kw}”"));
            (pb, format!("Pull request{n} opened on {repo}"), told)
        }
        "wordpress" => {
            let mut pb = json!({ "kind": kind, "itemId": js::string(&res["postId"]), "slug": slug, "editUrl": res["editUrl"] });
            set_opt(&mut pb, "liveGuess", on("").map(|l| json!(l)));
            (
                pb,
                format!("Draft saved in WordPress · /{slug}"),
                Some(format!(
                    "“{kw}” is a draft in WordPress. Publish it there, then check it's live."
                )),
            )
        }
        _ => {
            let col = js::string(&res["collection"]);
            let section = match res["collectionSlug"].as_str() {
                Some(c) => c.to_owned(),
                None if res["collection"].is_string() => super::kit::slug_for(&col),
                None => "guides".into(),
            };
            let mut pb = json!({ "kind": kind, "itemId": res["itemId"], "slug": slug });
            set_opt(
                &mut pb,
                "liveGuess",
                on(&format!("{section}/")).map(|l| json!(l)),
            );
            (
                pb,
                format!("Published to Webflow · {col} · /{slug}"),
                Some(format!(
                    "“{kw}” is live on Webflow. Check it's live to start tracking."
                )),
            )
        }
    };
    let p = page_mut(s, i);
    // Asked again and it was there already (the answer was lost): said once.
    let known = ["prUrl", "itemId"]
        .iter()
        .any(|k| truthy(&publish[*k]) && p["publish"][*k] == publish[*k]);
    if known {
        return;
    }
    if kind == "github" {
        set(p, "state", json!("pr"));
    }
    set(p, "publish", publish);
    page_log(cx, p, &line);
    if let Some(t) = told {
        notify(cx, s, &t, &format!("/content/{id}"));
    }
}

/// It didn't go: the page says why and can be sent again.
pub fn not_sent(cx: &Cx, s: &mut Value, id: &str, kind: &str, why: &str) {
    let Some(i) = page_at(s, id) else { return };
    let p = page_mut(s, i);
    if !truthy(&p["publish"]["publishing"]) {
        return;
    }
    set(p, "publish", json!({ "kind": kind, "checkError": why }));
    page_log(cx, p, &format!("Couldn't publish: {why}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cx() -> Cx {
        Cx::new(1_766_800_000_000, |_| 0, Some("test"))
    }
    fn old() -> Vec<Value> {
        vec![
            json!({ "id": "pl-1", "title": "CRM for law firms", "kw": "crm for law firms", "stage": "Your turn", "due": "2026-12-30",
                "draft": "# CRM for law firms: a guide\n\nNew text.\n\n## Pricing\n\nIt varies.", "previousDraft": "Old text.", "slug": "crm for law firms ab12" }),
            json!({ "id": "pl-2", "title": "Dry", "kw": "dry", "stage": "Published", "note": "Dry run: nothing was pushed (publishing is off)", "draft": "Text." }),
            json!({ "id": "pl-3", "title": "Mine already", "kw": "Taken", "stage": "Planned" }),
            json!({ "id": "pl-4", "title": "Live one", "kw": "live", "stage": "Published", "url": "/guides/live", "draft": "Text." }),
        ]
    }

    #[test]
    fn an_article_written_the_old_way_is_a_page_the_editor_opens() {
        let mut s = json!({ "context": { "site": "acme.com" }, "pages": [{ "id": "p1", "keyword": "taken", "state": "queued", "order": 3 }] });
        assert!(with_old_plan(&mut s, &old()));
        let ids: Vec<&str> = list(&s["pages"]).iter().map(|p| st(&p["id"])).collect();
        assert_eq!(
            ids,
            ["p1", "pl-1", "pl-2", "pl-4"],
            "an unwritten twin gives way"
        );
        let p = &s["pages"][1];
        assert_eq!((stage(p), &p["order"]), ("Your turn", &json!(4)));
        assert_eq!(title_of(p), "CRM for law firms: a guide");
        assert_eq!(p["versions"][0]["blocks"][1]["text"], "Old text.");
        assert_eq!(p["versions"][1]["blocks"][3]["text"], "It varies.");
        assert_eq!(p["slug"], "crm for law firms ab12");
        // Nothing was pushed: approved, not published.
        assert_eq!(stage(&s["pages"][2]), "Approved");
        assert_eq!(
            s["pages"][3]["publish"]["liveUrl"],
            "https://acme.com/guides/live"
        );
        // The same again: nothing twice, and one the person removed stays removed.
        s["pages"][1]["state"] = json!("stopped");
        let before = s.clone();
        assert!(!with_old_plan(&mut s, &old()));
        assert_eq!(s, before);
        // The board says the same before and after they came in.
        let rows = plan_rows(&[], &old());
        assert_eq!(rows[1]["stage"], "Approved");
        assert_eq!(plan_rows(list(&s["pages"]), &old()).len(), 3);
    }

    #[test]
    fn a_job_takes_a_page_and_gives_it_back_as_it_was() {
        let (mut c, mut s) = (cx(), super::super::initial());
        let id = add(&mut c, &mut s, "Crm", "crm", "2026-12-30", false).expect("ok");
        take(&c, &mut s, 0, "j1", false, "for small firms");
        assert_eq!(
            (stage(&s["pages"][0]), under_way(&s["pages"][0])),
            ("Brief", true)
        );
        assert_eq!(s["pages"][0]["instructions"], "for small firms");
        take(&c, &mut s, 0, "", false, "with prices");
        assert_eq!(
            s["pages"][0]["byJob"]["about"],
            "for small firms\nwith prices"
        );
        assert_eq!(s["pages"][0]["byJob"]["id"], "j1");
        release(&c, &mut s, 0, "It stopped");
        assert_eq!(
            (stage(&s["pages"][0]), &s["pages"][0]["startError"]),
            ("Planned", &json!("It stopped"))
        );
        assert!(s["pages"][0]["byJob"].is_null());
        // Written, then an update that fails: still the draft it was.
        take(&c, &mut s, 0, "j2", false, "");
        let d = add_draft(
            &mut c,
            &mut s,
            &id,
            "# My CRM\n\n**Text** [here](/blog/crm).\n\nMeta description: All about it.",
            "",
        )
        .expect("ok")
        .expect("ok");
        assert_eq!((&d["title"], &d["words"]), (&json!("My CRM"), &json!(2)));
        assert_eq!(s["pages"][0]["outline"]["meta"], "All about it.");
        assert_eq!(
            s["pages"][0]["outline"]["linksOut"],
            json!([{ "url": "/blog/crm", "anchor": "here", "placed": true }])
        );
        assert_eq!(stage(&s["pages"][0]), "Your turn");
        take(&c, &mut s, 0, "j3", true, "add pricing");
        release(&c, &mut s, 0, "It stopped");
        assert_eq!(stage(&s["pages"][0]), "Your turn");
        assert_eq!(list(&s["pages"][0]["versions"]).len(), 1);
        // The update lands as version 2, the first one kept.
        take(&c, &mut s, 0, "j4", true, "add pricing");
        add_draft(&mut c, &mut s, &id, "# My CRM\n\nText with prices.", "").expect("ok");
        assert_eq!(
            s["pages"][0]["versions"][0]["blocks"][1]["text"],
            "Text here."
        );
        assert_eq!(
            s["pages"][0]["versions"][1]["blocks"][1]["text"],
            "Text with prices."
        );
        approve(&mut c, &mut s, 0, "Asha").expect("ok");
        assert_eq!(
            (stage(&s["pages"][0]), &s["pages"][0]["publish"]),
            ("Approved", &json!({ "kind": "export" }))
        );
    }

    #[test]
    fn a_price_the_person_gave_stays_and_what_is_taken_out_is_counted() {
        let (mut c, mut s) = (cx(), super::super::initial());
        let id = add(&mut c, &mut s, "Crm", "crm", "2026-12-30", false).expect("added");
        take(&c, &mut s, 0, "j1", false, "say it costs $20 a seat");
        let md = "# My CRM\n\nIt costs $20 a seat. Others cost $95 a seat. It took 77 days. Reminders come 90 days ahead, so by Oct 2. The trial is 14 days.";
        let site = "We remind the owner 90, 60 and 30 days before. A 14-day trial.";
        let d = add_draft(&mut c, &mut s, &id, md, site)
            .expect("ran")
            .expect("there");
        assert_eq!(
            d["cut"],
            json!(["Others cost $95 a seat.", "It took 77 days."])
        );
        assert_eq!(
            s["pages"][0]["versions"][0]["blocks"][1]["text"],
            "It costs $20 a seat. Reminders come 90 days ahead, so by Oct 2. The trial is 14 days."
        );
        // An update asked for something else keeps the price the article had.
        take(&c, &mut s, 0, "j2", true, "make it shorter");
        let d = add_draft(&mut c, &mut s, &id, "# My CRM\n\nJust $20 a seat.", "")
            .expect("ran")
            .expect("there");
        assert_eq!(d["cut"], json!([]));
        assert_eq!(
            s["pages"][0]["versions"][1]["blocks"][1]["text"],
            "Just $20 a seat."
        );
    }

    #[test]
    fn a_removed_page_stays_removed_when_its_draft_lands() {
        let (mut c, mut s) = (cx(), super::super::initial());
        let id = add(&mut c, &mut s, "Crm", "crm", "2026-12-30", false).expect("ok");
        take(&c, &mut s, 0, "j1", false, "");
        s["pages"][0]["state"] = json!("stopped");
        let d = add_draft(&mut c, &mut s, &id, "Text.", "")
            .expect("ok")
            .expect("ok");
        assert_eq!(
            (stage(&s["pages"][0]), &d["removed"]),
            ("Removed", &json!(true))
        );
    }

    #[test]
    fn what_the_site_answered_is_kept_on_the_page() {
        let mut cx = Cx::new(1_798_000_000_000, |_| 0, Some("t"));
        let mut s = json!({ "context": { "site": "acme.com" }, "connections": {}, "notifs": [], "pages": [
            { "id": "a", "keyword": "crm", "state": "approved", "publish": { "kind": "github", "publishing": 1 }, "log": [] },
            { "id": "b", "keyword": "erp", "state": "approved", "publish": { "kind": "webflow", "publishing": 1 }, "log": [] },
            { "id": "c", "keyword": "hr", "state": "approved", "publish": { "kind": "webflow", "publishing": 1 }, "log": [] }] });
        let asked = json!({ "slug": "crm", "settings": { "repo": "team/site" } });
        let pr = json!({ "kind": "github", "prUrl": "https://github.com/team/site/pull/7", "number": 7, "path": "content/blog/crm.md" });
        sent(&mut cx, &mut s, "a", &asked, &pr);
        sent(&mut cx, &mut s, "a", &asked, &pr);
        let a = &s["pages"][0];
        assert_eq!(
            (&a["state"], &a["publish"]["prNumber"]),
            (&json!("pr"), &json!(7))
        );
        assert_eq!(a["publish"]["liveGuess"], "https://acme.com/blog/crm");
        assert!(a["publish"]["publishing"].is_null());
        assert_eq!(list(&a["log"]).len(), 1, "said once");
        sent(
            &mut cx,
            &mut s,
            "b",
            &json!({ "slug": "erp" }),
            &json!({ "kind": "webflow", "itemId": "i1", "slug": "erp", "collection": "Blog posts" }),
        );
        let b = &s["pages"][1];
        assert_eq!(
            (&b["state"], &b["publish"]["itemId"]),
            (&json!("approved"), &json!("i1"))
        );
        assert_eq!(b["publish"]["liveGuess"], "https://acme.com/blog-posts/erp");
        not_sent(&cx, &mut s, "c", "webflow", "Webflow didn't answer");
        assert_eq!(
            s["pages"][2]["publish"],
            json!({ "kind": "webflow", "checkError": "Webflow didn't answer" })
        );
    }
}
