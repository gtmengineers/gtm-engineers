//! Plan steps (lib/store/actions-plan.ts): keyword ideas and review, the content plan and the Board, uploaded plans.
use super::kit::{
    keyword_key, keyword_title, needs_meaning, page_log, redate, score_own_keyword, settle_ask,
    to_page, toast,
};
use super::{
    Args, Cx, R, arr, list, need_page, num, obj, page_at, page_mut, set, set_opt, spread, st,
    truthy, unset,
};
use crate::toolkit::js;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

/// The reason on ideas you hid yourself; they stay hidden when the plan refreshes.
pub const NOT_RELEVANT: &str = "You marked it not relevant";

fn cand_at(s: &Value, id: &Value) -> Option<usize> {
    list(&s["candidates"])
        .iter()
        .position(|c| js::strict_eq(&c["id"], id))
}
fn cand(s: &mut Value, i: usize) -> &mut Value {
    &mut arr(s, "candidates")[i]
}
fn or(v: &Value, d: Value) -> Value {
    if v.is_null() { d } else { v.clone() }
}

/// `planKeywords(ids)`: these ideas join the plan at the person's pace. Returns the new page ids.
fn plan_keywords(cx: &mut Cx, s: &mut Value, ids: &[Value]) -> R<Vec<String>> {
    // `keywordKey(p.keyword)` throws on a page without one (a workspace the app never writes, but it can be stored).
    if list(&s["pages"])
        .iter()
        .any(|p| p["state"] != "stopped" && !p["keyword"].is_string())
    {
        return super::crash("Cannot read properties of undefined (reading 'toLowerCase')");
    }
    let mut taken: Vec<String> = list(&s["pages"])
        .iter()
        .filter(|p| p["state"] != "stopped")
        .map(|p| keyword_key(&js::string(&p["keyword"])))
        .collect();
    let mut picked: Vec<usize> = vec![];
    for (i, c) in list(&s["candidates"]).iter().enumerate() {
        if !ids.iter().any(|x| js::strict_eq(x, &c["id"])) {
            continue;
        }
        let k = keyword_key(&js::string(&c["keyword"]));
        if taken.contains(&k) {
            continue;
        }
        taken.push(k);
        picked.push(i);
    }
    let base = list(&s["pages"])
        .iter()
        .map(|p| num(&p["order"]))
        .fold(-1., f64::max)
        + 1.;
    let mut out = vec![];
    for (n, &ci) in picked.iter().enumerate() {
        let c = s["candidates"][ci].clone();
        let mut np = to_page(cx, &c, base + n as f64, "", "queued");
        set(
            &mut np,
            "log",
            json!([{ "at": cx.stamp(), "text": "Planned from Recommendations" }]),
        );
        out.push(js::string(&np["id"]));
        arr(s, "pages").push(np);
    }
    let keep: Vec<Value> = list(&s["candidates"])
        .iter()
        .enumerate()
        .filter(|(i, _)| !picked.contains(i))
        .map(|(_, c)| c.clone())
        .collect();
    set(s, "candidates", Value::Array(keep));
    redate(cx, s)?;
    if let Some(first) = out.first().and_then(|id| page_at(s, id)) {
        let text = if out.len() > 1 {
            format!("Added {} to your plan", out.len())
        } else {
            format!(
                "Added “{}” to your plan",
                keyword_title(&js::string(&s["pages"][first]["keyword"]))
            )
        };
        toast(cx, s, None, &text);
    }
    Ok(out)
}

/// `addFromCompetitor(keyword, topic, volume, kd, who, pos, fit)`.
fn add_from_competitor(cx: &mut Cx, s: &mut Value, a: &Args) {
    let keyword = a.v(0).clone();
    if list(&s["candidates"])
        .iter()
        .any(|c| js::strict_eq(&c["keyword"], &keyword))
    {
        return;
    }
    let (topic, volume, kd, who, pos, fit) = (
        a.v(1).clone(),
        a.n(2),
        a.v(3).clone(),
        a.s(4),
        a.v(5).clone(),
        a.n(6),
    );
    let mut c = score_own_keyword(cx, &js::string(&keyword));
    let mut ranks = c["ranks"].as_object().cloned().unwrap_or_default();
    ranks.insert("you".into(), Value::Null);
    ranks.insert(who.clone(), pos.clone());
    let why = format!(
        "Found on {who}: they rank #{} and it isn't in your map. You don't rank.",
        js::tpl(&pos)
    );
    c = spread(
        &c,
        &json!({ "topic": topic, "volume": a.v(2), "tp": js::jnum(js::round(volume * 2.2)), "kd": kd, "bp": a.v(6), "mine": false,
            "ticked": fit >= 2., "section": if fit >= 2. { "new" } else { "later" }, "gap": "missing", "ranks": ranks, "why": why }),
    );
    arr(s, "candidates").push(c);
    if let Some(t) = arr(s, "topics")
        .iter_mut()
        .find(|t| js::strict_eq(&t["id"], &topic))
    {
        set(t, "on", json!(true));
    }
}

/// `addOwn(keyword, { plan, startOn, selfWrite })`: your own idea, into Ideas or straight into the plan.
fn add_own(cx: &mut Cx, s: &mut Value, keyword: &str, opts: &Value) -> R<Option<String>> {
    let k = js::trim(keyword).to_lowercase();
    if k.is_empty() {
        return Ok(None);
    }
    if !list(&s["candidates"])
        .iter()
        .any(|c| c["keyword"] == k.as_str())
    {
        let mut c = score_own_keyword(cx, &k);
        set(&mut c, "section", json!("new"));
        set(&mut c, "why", json!("Added by you"));
        arr(s, "candidates").insert(0, c);
    }
    if !truthy(&opts["plan"]) {
        return Ok(None);
    }
    let Some(c) = list(&s["candidates"])
        .iter()
        .find(|c| c["keyword"] == k.as_str())
        .map(|c| c["id"].clone())
    else {
        return Ok(None);
    };
    let Some(id) = plan_keywords(cx, s, &[c])?.into_iter().next() else {
        return Ok(None);
    };
    let i = need_page(s, &id)?;
    let at = cx.stamp();
    let p = page_mut(s, i);
    arr(p, "log").push(json!({ "at": at, "text": "Added by you" }));
    if truthy(&opts["startOn"]) {
        set(p, "startOn", opts["startOn"].clone());
        set(p, "due", opts["startOn"].clone());
    }
    if truthy(&opts["selfWrite"]) {
        set(p, "selfWrite", json!(true));
    }
    Ok(Some(id))
}

// ---- lib/plan-import.ts ---------------------------------------------------------------------------------------------

/// Tracked competitors the person named themselves when they asked for this page: that is their yes to name them.
fn named_by(s: &Value, keyword: &str, notes: &str) -> Option<Value> {
    let said = format!("{keyword}\n{notes}");
    let names: Vec<Value> = list(&s["competitors"])
        .iter()
        .filter_map(|c| {
            let d = st(&c["domain"]);
            let n = d
                .strip_prefix("www.")
                .unwrap_or(d)
                .split('.')
                .next()?
                .to_lowercase();
            (n.len() >= 3 && crate::search::write::asks_to_name(&said, &n)).then(|| json!(n))
        })
        .collect();
    (!names.is_empty()).then_some(Value::Array(names))
}

fn type_label(t: &str) -> &'static str {
    match t {
        "blog" => "Blog post",
        "comparison" => "Compare page",
        "feature" => "Feature page",
        "case_study" => "Case study",
        "white_paper" => "White paper",
        "pillar" => "Pillar page",
        "social" => "LinkedIn post",
        "newsletter" => "Newsletter",
        "team" => "Your team",
        _ => "undefined",
    }
}
fn type_kind(t: &str) -> Option<&'static str> {
    Some(match t {
        "blog" => "blog post",
        "comparison" => "comparison",
        "feature" => "feature",
        "case_study" => "case study",
        "white_paper" => "white paper (long-form, downloadable)",
        "pillar" => "pillar (the hub its posts link to)",
        "social" => "LinkedIn post",
        "newsletter" => "newsletter",
        "team" => "team",
        _ => return None,
    })
}
fn not_written(t: &str) -> bool {
    matches!(t, "social" | "newsletter" | "team")
}
fn rules_for(t: &str) -> &'static str {
    match t {
        "comparison" => {
            "A comparison page. Be fair: say where each option is the better pick. Every fact about a competitor (price, plan, feature) must come from the research or their own site, with the month you saw it; never guess. A table comparing the options side by side, then who each one suits."
        }
        "feature" => {
            "A feature or product page for buyers: the problem, what it does, how it works, proof, one clear next step. Only claims about the product that are in the company's facts or proof; never invent a feature, number or integration."
        }
        "case_study" => {
            "A customer case study: the customer, their problem before, what they did, the results, a quote. Use only the facts, numbers and quotes in the notes below and the proof. Never invent a number, result or quote: where one is missing, leave a [Needs: …] placeholder."
        }
        "white_paper" => {
            "A white paper or report, long-form: an executive summary, the problem with evidence, the approach, practical steps, a conclusion. Every claim and number has a source (the research, the proof or the notes). It will be offered as a download."
        }
        "pillar" => {
            "A pillar page: the complete overview of the topic, one section per subtopic, each section short with a link to its own post. Written before the posts under it."
        }
        _ => "",
    }
}
/// `notesFor(r)`: the type's rules, then the plan's own title, outline and notes.
fn notes_for(r: &Value) -> String {
    let t = st(&r["type"]);
    let title = js::string(&r["title"]);
    let outline: Vec<String> = list(&r["outline"])
        .iter()
        .map(|h| format!("- {}", js::tpl(h)))
        .collect();
    [
        rules_for(t).to_owned(),
        if truthy(&r["title"]) && title.to_lowercase() != js::string(&r["keyword"]) {
            format!("The plan's title: {title}")
        } else {
            String::new()
        },
        if outline.is_empty() {
            String::new()
        } else {
            format!(
                "Use this outline from the company's plan (keep its sections and order):\n{}",
                outline.join("\n")
            )
        },
        if truthy(&r["notes"]) {
            format!("From the company's plan: {}", js::string(&r["notes"]))
        } else {
            String::new()
        },
    ]
    .into_iter()
    .filter(|x| !x.is_empty())
    .collect::<Vec<_>>()
    .join("\n\n")
}
fn norm_url(u: &str) -> String {
    static A: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^https?://").expect("re"));
    static B: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^www\.").expect("re"));
    static C: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[?#].*$").expect("re"));
    static D: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/+$").expect("re"));
    let x = u.to_lowercase();
    let x = A.replace(&x, "");
    let x = B.replace(&x, "");
    let x = C.replace(&x, "");
    D.replace(&x, "").into_owned()
}
/// `ownPath(url, site)`: the path of a page on the company's own site, or None for another site.
fn own_path(url: &str, site: &str) -> Option<String> {
    let t = js::trim(url);
    if t.is_empty() {
        return None;
    }
    if t.starts_with('/') {
        let x = t.trim_end_matches('/');
        return Some(if x.is_empty() { "/".into() } else { x.into() });
    }
    let (u, s) = (norm_url(url), norm_url(site));
    if !s.is_empty() && (u == s || u.starts_with(&format!("{s}/"))) {
        let x = &u[s.len()..];
        return Some(if x.is_empty() { "/".into() } else { x.into() });
    }
    None
}
/// `checkRow(r, s, all).needs`.
fn row_needs(r: &Value, s: &Value, _all: &[Value]) -> Vec<String> {
    let mut needs = vec![];
    let t = st(&r["type"]);
    let path = own_path(
        &js::string(&r["url"]),
        &js::string(&or(&s["context"]["site"], json!(""))),
    );
    if truthy(&r["keywordGuessed"]) && !not_written(t) {
        needs.push("Check the keyword (made from the title)".to_owned());
    }
    let notes_len = js::string(&r["notes"]).encode_utf16().count();
    if t == "case_study" && notes_len < 80 && list(&r["outline"]).is_empty() {
        needs.push("Customer notes or numbers".into());
    }
    if t == "case_study" {
        needs.push("The customer's yes before publishing".into());
    }
    if t == "white_paper" && notes_len < 80 {
        needs.push("Source material or your own data".into());
    }
    if t == "comparison" {
        let hay = format!("{} {}", js::tpl(&r["keyword"]), js::tpl(&r["title"])).to_lowercase();
        let named: Vec<String> = list(&s["competitors"])
            .iter()
            .map(|c| {
                let d = js::string(&c["domain"]);
                let d = d.strip_prefix("www.").unwrap_or(&d);
                d.split('.').next().unwrap_or("").to_lowercase()
            })
            .filter(|n| n.chars().count() > 2 && hay.contains(n.as_str()))
            .collect();
        if !named.is_empty() {
            let names: Vec<String> = named.iter().map(|n| super::kit::upper_first(n)).collect();
            needs.push(format!(
                "Your yes to name {} (asked in review)",
                names.join(", ")
            ));
        }
    }
    if truthy(&r["url"]) && path.is_none() {
        needs.push("The page link is on another site".into());
    }
    needs
}

pub fn run(cx: &mut Cx, s: &mut Value, name: &str, a: &Args) -> Option<R> {
    Some(match name {
        "notRelevant" => {
            for k in list(a.v(0)).to_vec() {
                if let Some(i) = cand_at(s, &k) {
                    let c = cand(s, i);
                    if c["section"] != "notfor" {
                        let was = c["section"].clone();
                        set_opt(c, "was", (!was.is_null()).then_some(was));
                    }
                    set(c, "section", json!("notfor"));
                    set(c, "ticked", json!(false));
                    set(c, "notForReason", json!(NOT_RELEVANT));
                } else {
                    let mut h: Vec<Value> = list(&s["hiddenIdeas"]).to_vec();
                    if !h.contains(&k) {
                        h.push(k);
                    }
                    set(s, "hiddenIdeas", Value::Array(h));
                }
            }
            Ok(Value::Null)
        }
        "closePlanSources" => {
            if truthy(&s["planSources"]) {
                set(&mut obj(s)["planSources"], "closed", json!(true));
            }
            Ok(Value::Null)
        }
        "relevantAgain" => {
            let key = a.v(0).clone();
            if let Some(i) = cand_at(s, &key) {
                let c = cand(s, i);
                let back = or(&c["was"], json!("new"));
                set(c, "section", back);
                unset(c, "was");
                unset(c, "notForReason");
            } else {
                let h: Vec<Value> = list(&s["hiddenIdeas"])
                    .iter()
                    .filter(|k| !js::strict_eq(k, &key))
                    .cloned()
                    .collect();
                set(s, "hiddenIdeas", Value::Array(h));
            }
            Ok(Value::Null)
        }
        "setKwStep" => {
            set(s, "kwStep", a.v(0).clone());
            Ok(Value::Null)
        }
        "toggleTopic" => {
            let id = a.v(0).clone();
            if let Some(t) = arr(s, "topics")
                .iter_mut()
                .find(|t| js::strict_eq(&t["id"], &id))
            {
                let on = !truthy(&t["on"]);
                set(t, "on", json!(on));
                if !on {
                    for c in arr(s, "candidates").iter_mut() {
                        if js::strict_eq(&c["topic"], &id) {
                            set(c, "ticked", json!(false));
                        }
                    }
                }
            }
            Ok(Value::Null)
        }
        "addTopic" => (|| {
            let name = js::trim(&a.text(0)?).to_owned();
            let id = format!("t-{}", cx.uid());
            arr(s, "topics").push(json!({ "id": id, "name": name, "offering": "Added by you", "why": "You added this topic.", "on": true, "mine": true }));
            let mut c = score_own_keyword(cx, &name.to_lowercase());
            set(&mut c, "topic", json!(id));
            set(
                &mut c,
                "why",
                json!(
                    "From the topic you added. We'll find more searches in it on the next research run."
                ),
            );
            arr(s, "candidates").push(c);
            Ok(Value::Null)
        })(),
        "addFromCompetitor" => {
            add_from_competitor(cx, s, a);
            Ok(Value::Null)
        }
        "tick" => {
            if let Some(i) = cand_at(s, a.v(0))
                && s["candidates"][i]["section"] != "notfor"
            {
                let c = cand(s, i);
                let t = !truthy(&c["ticked"]);
                set(c, "ticked", json!(t));
            }
            Ok(Value::Null)
        }
        "changeMain" => {
            let kw = a.v(1).clone();
            if let Some(i) = cand_at(s, a.v(0)) {
                let c = cand(s, i);
                let mut rel = vec![c["keyword"].clone()];
                rel.extend(
                    list(&c["related"])
                        .iter()
                        .filter(|r| !js::strict_eq(r, &kw))
                        .cloned(),
                );
                set(c, "related", Value::Array(rel));
                set(c, "keyword", kw);
                let v = js::round(num(&c["volume"]) * 0.7);
                set(c, "volume", js::jnum(v));
            }
            Ok(Value::Null)
        }
        "split" => {
            let kw = a.v(1).clone();
            if let Some(i) = cand_at(s, a.v(0)) {
                let rel: Vec<Value> = list(&s["candidates"][i]["related"])
                    .iter()
                    .filter(|r| !js::strict_eq(r, &kw))
                    .cloned()
                    .collect();
                set(cand(s, i), "related", Value::Array(rel));
                let c = s["candidates"][i].clone();
                let n = score_own_keyword(cx, &js::string(&kw));
                let n = spread(
                    &n,
                    &json!({ "bp": c["bp"], "why": format!("Split out of “{}”", js::tpl(&c["keyword"])), "mine": false }),
                );
                arr(s, "candidates").insert(i + 1, n);
            }
            Ok(Value::Null)
        }
        "merge" => {
            let (ai, bi) = (cand_at(s, a.v(0)), cand_at(s, a.v(1)));
            if let (Some(ai), Some(bi)) = (ai, bi) {
                let x = s["candidates"][ai].clone();
                let b = cand(s, bi);
                let mut rel = list(&b["related"]).to_vec();
                rel.push(x["keyword"].clone());
                rel.extend(list(&x["related"]).iter().cloned());
                set(b, "related", Value::Array(rel));
                let tp = num(&b["tp"]) + js::round(num(&x["tp"]) / 2.);
                set(b, "tp", js::jnum(tp));
                let id = a.v(0).clone();
                arr(s, "candidates").retain(|c| !js::strict_eq(&c["id"], &id));
            }
            Ok(Value::Null)
        }
        "addOwnKeyword" => (|| {
            let k = a.text(0)?;
            if !js::trim(&k).is_empty() {
                let c = score_own_keyword(cx, &k);
                arr(s, "candidates").insert(0, c);
            }
            Ok(Value::Null)
        })(),
        "notFor" => {
            let (reason, as_rule) = (a.v(1).clone(), a.b(2));
            if let Some(i) = cand_at(s, a.v(0)) {
                let c = cand(s, i);
                set(c, "section", json!("notfor"));
                set(c, "ticked", json!(false));
                let r = if truthy(&reason) {
                    reason.clone()
                } else {
                    json!("You said it's not for you")
                };
                set(c, "notForReason", r);
                if as_rule && truthy(&reason) {
                    arr(s, "rules").push(json!(format!("Not for us: {}", js::tpl(&reason))));
                }
            }
            Ok(Value::Null)
        }
        "bringBack" => {
            if let Some(i) = cand_at(s, a.v(0)) {
                let c = cand(s, i);
                set(c, "section", json!("new"));
                unset(c, "notForReason");
            }
            Ok(Value::Null)
        }
        "addKeywordNote" => {
            let text = a.v(0).clone();
            let cid = a.opt(1).filter(|v| truthy(v)).cloned();
            let quote = cid
                .as_ref()
                .and_then(|id| cand_at(s, id))
                .map(|i| s["candidates"][i]["keyword"].clone());
            let round = s["keywordRound"].clone();
            let n = list(&s["keywordNotes"])
                .iter()
                .filter(|n| js::strict_eq(&n["round"], &round))
                .count()
                + 1;
            let mut note = json!({ "id": cx.uid(), "n": n, "round": round });
            set_opt(
                &mut note,
                "blockId",
                a.opt(1).filter(|v| !v.is_null()).cloned(),
            );
            set_opt(&mut note, "quote", quote);
            set(&mut note, "text", text);
            set(&mut note, "status", json!("draft"));
            arr(s, "keywordNotes").push(note);
            Ok(Value::Null)
        }
        "removeKeywordNote" => {
            let id = a.v(0).clone();
            arr(s, "keywordNotes").retain(|n| !js::strict_eq(&n["id"], &id));
            Ok(Value::Null)
        }
        "sendKeywordNotes" => {
            for n in arr(s, "keywordNotes").iter_mut() {
                if n["status"] == "draft" {
                    set(n, "status", json!("sent"));
                }
            }
            let due = cx.now + 1800;
            arr(s, "pending").push(json!({ "kind": "keywordNotes", "due": due, "data": {} }));
            Ok(Value::Null)
        }
        "answerKeywordNote" => {
            static GUIDE: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"(?i)guide|how").expect("re"));
            let answer = a.s(1);
            let id = a.v(0).clone();
            if let Some(n) = arr(s, "keywordNotes")
                .iter_mut()
                .find(|n| js::strict_eq(&n["id"], &id))
            {
                set(n, "status", json!("changed"));
                let reply = if GUIDE.is_match(&answer) {
                    "Kept to guides: no new comparison pages, and future suggestions lean to how-tos.".to_owned()
                } else {
                    format!("Got it: {answer}.")
                };
                set(n, "reply", json!(reply));
                set(n, "ruleOffered", json!(true));
                let t = format!("{} → {answer}", js::tpl(&n["text"]));
                set(n, "text", json!(t));
            }
            Ok(Value::Null)
        }
        "noteOk" => {
            let id = a.v(0).clone();
            if let Some(n) = arr(s, "keywordNotes")
                .iter_mut()
                .find(|n| js::strict_eq(&n["id"], &id))
            {
                set(n, "status", json!("ok"));
            } else {
                'pages: for p in arr(s, "pages").iter_mut() {
                    for n in arr(p, "notes").iter_mut() {
                        if js::strict_eq(&n["id"], &id) {
                            set(n, "status", json!("ok"));
                            break 'pages;
                        }
                    }
                }
            }
            Ok(Value::Null)
        }
        "makeRule" => {
            let text = a.v(0).clone();
            if !list(&s["rules"]).contains(&text) {
                arr(s, "rules").push(text.clone());
            }
            for n in arr(s, "keywordNotes").iter_mut() {
                if js::strict_eq(&n["text"], &text) {
                    set(n, "ruleOffered", json!(false));
                }
            }
            for p in arr(s, "pages").iter_mut() {
                if !p["notes"].is_array() {
                    continue;
                }
                for n in arr(p, "notes").iter_mut() {
                    if js::strict_eq(&n["text"], &text) {
                        set(n, "ruleOffered", json!(false));
                    }
                }
            }
            Ok(Value::Null)
        }
        "newContent" => (|| {
            let o = a.v(0).clone();
            let k = js::trim(&js::string(&o["keyword"])).to_lowercase();
            let c = match list(&s["candidates"])
                .iter()
                .find(|x| x["keyword"] == k.as_str())
            {
                Some(c) => c.clone(),
                None => score_own_keyword(cx, &k),
            };
            arr(s, "candidates").retain(|x| x["keyword"] != k.as_str());
            let order = list(&s["pages"])
                .iter()
                .map(|x| num(&x["order"]))
                .fold(0., f64::min)
                - 1.;
            let today = cx.today();
            let mut np = to_page(cx, &c, order, &today, "queued");
            let market = &o["market"];
            let other = truthy(market)
                && (!js::strict_eq(&market["country"], &s["context"]["country"])
                    || !js::strict_eq(&market["language"], &s["context"]["language"]));
            let urls: Option<Value> = o["sourceUrls"]
                .as_array()
                .map(|u| Value::Array(u.iter().filter(|x| truthy(x)).cloned().collect()));
            for (k2, v) in [
                (
                    "template",
                    Some(o["template"].clone()).filter(|v| !v.is_null()),
                ),
                ("folder", Some(o["folder"].clone()).filter(truthy)),
                (
                    "instructions",
                    Some(o["instructions"].clone()).filter(truthy),
                ),
                ("sourceUrls", urls),
                (
                    "selfWrite",
                    Some(o["selfWrite"].clone()).filter(|v| !v.is_null()),
                ),
                ("market", other.then(|| market.clone())),
                ("competitorsOk", named_by(s, &k, st(&o["instructions"]))),
                ("state", Some(json!("researching"))),
                ("t", Some(json!(cx.now))),
                ("startedOn", Some(json!(today))),
            ] {
                set_opt(&mut np, k2, v);
            }
            let from = if o["from"].is_null() {
                "in the Content Editor".to_owned()
            } else {
                js::string(&o["from"])
            };
            let who = if truthy(&o["selfWrite"]) {
                "you write it"
            } else {
                "your AI writes it"
            };
            set(
                &mut np,
                "log",
                json!([{ "at": cx.stamp(), "text": format!("Created {from} · {} · {who}", js::tpl(&o["template"])) }]),
            );
            let id = js::string(&np["id"]);
            arr(s, "pages").push(np);
            redate(cx, s)?;
            Ok(json!(id))
        })(),
        "candidateIds" => {
            let want: Vec<String> = list(a.v(0))
                .iter()
                .map(|k| js::trim(&js::string(k).to_lowercase()).to_owned())
                .collect();
            Ok(Value::Array(
                list(&s["candidates"])
                    .iter()
                    .filter(|c| want.contains(&js::string(&c["keyword"]).to_lowercase()))
                    .map(|c| c["id"].clone())
                    .collect(),
            ))
        }
        "planKeywords" => (|| {
            let ids = list(a.v(0)).to_vec();
            Ok(json!(plan_keywords(cx, s, &ids)?))
        })(),
        "planIdea" => (|| {
            add_from_competitor(cx, s, a);
            let kw = a.v(0).clone();
            let Some(id) = list(&s["candidates"])
                .iter()
                .find(|x| js::strict_eq(&x["keyword"], &kw))
                .map(|c| c["id"].clone())
            else {
                return Ok(Value::Null);
            };
            Ok(plan_keywords(cx, s, &[id])?
                .into_iter()
                .next()
                .map_or(Value::Null, Value::String))
        })(),
        "approveKeywords" => (|| {
            let picked: Vec<Value> = list(&s["candidates"])
                .iter()
                .filter(|c| truthy(&c["ticked"]) && c["section"] != "notfor")
                .cloned()
                .collect();
            let base = list(&s["pages"]).len();
            for (i, c) in picked.iter().enumerate() {
                let due = super::kit::due_for(cx, s, base + i)?;
                let p = to_page(cx, c, (base + i) as f64, &due, "queued");
                arr(s, "pages").push(p);
            }
            arr(s, "candidates").retain(|c| !truthy(&c["ticked"]) || c["section"] == "notfor");
            Ok(Value::Null)
        })(),
        "move" => (|| {
            let id = a.v(0).clone();
            let dir = a.n(1);
            let mut q: Vec<usize> = list(&s["pages"])
                .iter()
                .enumerate()
                .filter(|(_, p)| p["state"] == "queued")
                .map(|(i, _)| i)
                .collect();
            q.sort_by(|x, y| {
                num(&s["pages"][*x]["order"])
                    .partial_cmp(&num(&s["pages"][*y]["order"]))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let Some(i) = q
                .iter()
                .position(|&k| js::strict_eq(&s["pages"][k]["id"], &id))
            else {
                return Ok(Value::Null);
            };
            let j = i as f64 + dir;
            if j < 0. || j >= q.len() as f64 {
                return Ok(Value::Null);
            }
            let (pi, pj) = (q[i], q[j as usize]);
            let (oi, oj) = (
                s["pages"][pi]["order"].clone(),
                s["pages"][pj]["order"].clone(),
            );
            set(page_mut(s, pi), "order", oj);
            set(page_mut(s, pj), "order", oi);
            redate(cx, s)?;
            Ok(Value::Null)
        })(),
        "doNext" => (|| {
            let i = need_page(s, &a.s(0))?;
            let min = list(&s["pages"])
                .iter()
                .map(|x| num(&x["order"]))
                .fold(f64::INFINITY, f64::min);
            let today = cx.today();
            let p = page_mut(s, i);
            set(p, "order", js::jnum(min - 1.));
            set(p, "due", json!(today));
            redate(cx, s)?;
            let p = page_mut(s, i);
            set(p, "due", json!(today));
            page_log(cx, p, "Moved to next");
            Ok(Value::Null)
        })(),
        "findKeywordIdeas" => {
            unset(s, "planError");
            set(s, "discovery", json!("running"));
            set(s, "discoveryStep", json!(0));
            set(s, "discoveryAt", json!(cx.now));
            Ok(Value::Null)
        }
        "setMode" => {
            let mode = a.v(0).clone();
            set(s, "mode", mode.clone());
            toast(
                cx,
                s,
                None,
                if mode == "manual" {
                    "Manual: nothing starts until you press Start"
                } else {
                    "Autopilot: pages start at your pace"
                },
            );
            Ok(Value::Null)
        }
        "setCheck" => {
            let checks = spread(&s["checks"], &json!({ a.s(0): a.v(1) }));
            set(s, "checks", checks);
            Ok(Value::Null)
        }
        "startPage" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            if p["state"] == "paused" {
                set(p, "state", json!("queued"));
            }
            let retry = truthy(&p["startError"]);
            set(p, "go", json!(true));
            unset(p, "startError");
            page_log(
                cx,
                p,
                if retry {
                    "You tried again"
                } else {
                    "You started it"
                },
            );
            Ok(Value::Null)
        })(),
        "startOn" => (|| {
            let i = need_page(s, &a.s(0))?;
            let day = a.v(1).clone();
            let p = page_mut(s, i);
            set_opt(p, "startOn", truthy(&day).then(|| day.clone()));
            if truthy(&day) {
                set(p, "due", day.clone());
            }
            let line = if truthy(&day) {
                format!("Set to start on {}", js::tpl(&day))
            } else {
                "Start day cleared".into()
            };
            page_log(cx, p, &line);
            Ok(Value::Null)
        })(),
        "backToIdeas" => (|| {
            let i = need_page(s, &a.s(0))?;
            if !["queued", "paused", "proposed"].contains(&st(&s["pages"][i]["state"])) {
                return Ok(Value::Null);
            }
            let p = page_mut(s, i);
            set(p, "state", json!("stopped"));
            page_log(cx, p, "Moved back to ideas");
            let p = s["pages"][i].clone();
            if !list(&s["candidates"])
                .iter()
                .any(|c| js::strict_eq(&c["keyword"], &p["keyword"]))
            {
                let c = score_own_keyword(cx, &js::string(&p["keyword"]));
                let mut patch = json!({ "section": "new", "ticked": false, "volume": p["volume"], "kd": p["kd"], "tp": p["tp"], "ranks": p["ranks"], "topic": p["topic"] });
                for k in ["volume", "kd", "tp", "ranks", "topic"] {
                    if p.get(k).is_none() {
                        unset(&mut patch, k);
                    }
                }
                let mut c = spread(&c, &patch);
                for k in ["volume", "kd", "tp", "ranks", "topic"] {
                    if p.get(k).is_none() {
                        unset(&mut c, k);
                    }
                }
                arr(s, "candidates").insert(0, c);
            }
            Ok(Value::Null)
        })(),
        "addOwn" => (|| {
            let k = a.text(0)?;
            let opts = a.v(1).clone();
            Ok(add_own(cx, s, &k, &opts)?.map_or(Value::Null, Value::String))
        })(),
        "importPlan" => import_plan(cx, s, a),
        "setDownload" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            set(p, "download", a.v(1).clone());
            page_log(cx, p, "Made into a download: a PDF and a sign-up page");
            Ok(Value::Null)
        })(),
        "addPageNotes" => (|| {
            let t = js::trim(&a.text(1)?).to_owned();
            if t.is_empty() {
                return Ok(Value::Null);
            }
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            let mut parts = vec![];
            if truthy(&p["instructions"]) {
                parts.push(js::string(&p["instructions"]));
            }
            parts.push(format!("From you: {t}"));
            set(p, "instructions", json!(parts.join("\n\n")));
            page_log(cx, p, "Notes added for the writer");
            Ok(Value::Null)
        })(),
        "doneNeed" => (|| {
            static YES: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"(?i)customer's yes").expect("re"));
            let i = need_page(s, &a.s(0))?;
            let need = a.v(1).clone();
            let p = page_mut(s, i);
            let keep: Vec<Value> = list(&p["needs"])
                .iter()
                .filter(|x| !js::strict_eq(x, &need))
                .cloned()
                .collect();
            set(p, "needs", Value::Array(keep));
            if YES.is_match(&js::string(&need)) {
                set(p, "customerOk", json!(true));
            }
            page_log(cx, p, &format!("Done: {}", js::tpl(&need)));
            Ok(Value::Null)
        })(),
        "approveBrief" => (|| {
            let i = need_page(s, &a.s(0))?;
            if needs_meaning(&s["pages"][i]) {
                return Ok(Value::Null);
            }
            let by = a.opt(1).filter(|v| truthy(v)).map(js::string);
            let claude = truthy(&s["connections"]["claude"]);
            let p = page_mut(s, i);
            set(p, "briefOk", json!(true));
            if p["state"] == "researching" && truthy(&p["research"]) && truthy(&p["outline"]) {
                set(
                    p,
                    "state",
                    json!(if claude { "writing" } else { "waiting_claude" }),
                );
                set(p, "t", json!(cx.now));
            }
            settle_ask(cx, s, i, "outline", by.as_deref());
            let line = match &by {
                Some(b) => format!("Outline approved by {b}"),
                None => "Outline approved".into(),
            };
            page_log(cx, page_mut(s, i), &line);
            Ok(Value::Null)
        })(),
        "pausePage" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            let paused = p["state"] != "paused";
            set(p, "state", json!(if paused { "paused" } else { "queued" }));
            page_log(cx, p, if paused { "Paused" } else { "Resumed" });
            Ok(Value::Null)
        })(),
        "removePage" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            set(p, "state", json!("stopped"));
            page_log(cx, p, "Removed (kept 90 days)");
            Ok(Value::Null)
        })(),
        "bringBackPage" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            set(p, "state", json!("queued"));
            page_log(cx, p, "Brought back");
            redate(cx, s)?;
            Ok(Value::Null)
        })(),
        "editQueuedKeyword" => (|| {
            let i = need_page(s, &a.s(0))?;
            let kw = a.text(1)?;
            let t = js::trim(&kw).to_owned();
            if t.is_empty() {
                return Ok(Value::Null);
            }
            let p = page_mut(s, i);
            let mut rel = vec![p["keyword"].clone()];
            rel.extend(
                list(&p["related"])
                    .iter()
                    .filter(|r| r.as_str() != Some(kw.as_str()))
                    .cloned(),
            );
            set(p, "related", Value::Array(rel));
            set(p, "keyword", json!(t));
            unset(p, "research");
            unset(p, "outline");
            page_log(cx, p, &format!("Main keyword changed to “{t}”"));
            Ok(Value::Null)
        })(),
        "mergePages" => (|| {
            let ai = need_page(s, &a.s(0))?;
            let bi = need_page(s, &a.s(1))?;
            let (ak, bk) = (
                js::string(&s["pages"][ai]["keyword"]),
                js::string(&s["pages"][bi]["keyword"]),
            );
            let arel = list(&s["pages"][ai]["related"]).to_vec();
            let b = page_mut(s, bi);
            let mut rel = list(&b["related"]).to_vec();
            rel.push(json!(ak));
            rel.extend(arel);
            set(b, "related", Value::Array(rel));
            set(page_mut(s, ai), "state", json!("stopped"));
            page_log(cx, page_mut(s, ai), &format!("Merged into “{bk}”"));
            page_log(cx, page_mut(s, bi), &format!("“{ak}” merged in"));
            Ok(Value::Null)
        })(),
        "approveProposed" => (|| {
            let i = need_page(s, &a.s(0))?;
            let max = list(&s["pages"])
                .iter()
                .map(|x| num(&x["order"]))
                .fold(f64::NEG_INFINITY, f64::max);
            let p = page_mut(s, i);
            set(p, "state", json!("queued"));
            set(p, "order", js::jnum(max + 1.));
            redate(cx, s)?;
            page_log(cx, page_mut(s, i), "Approved from Proposed");
            Ok(Value::Null)
        })(),
        "rejectProposed" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            set(p, "state", json!("stopped"));
            set(p, "notForReason", json!("Not for us"));
            page_log(cx, p, "Not for us");
            Ok(Value::Null)
        })(),
        "pauseAll" => {
            set(s, "paused", a.v(0).clone());
            Ok(Value::Null)
        }
        "removeRule" => {
            let r = a.v(0).clone();
            arr(s, "rules").retain(|x| !js::strict_eq(x, &r));
            Ok(Value::Null)
        }
        _ => return None,
    })
}

/// `importPlan(rows, also)`: the rows picked from an uploaded plan. Returns how many were added.
fn import_plan(cx: &mut Cx, s: &mut Value, a: &Args) -> R {
    let rows = list(a.v(0)).to_vec();
    let also = if a.v(1).is_null() { 0. } else { a.n(1) };
    let site = js::string(&or(&s["context"]["site"], json!("")));
    let mut sorted: Vec<Value> = rows
        .iter()
        .filter(|r| r["type"] == "pillar")
        .cloned()
        .collect();
    sorted.extend(rows.iter().filter(|r| r["type"] != "pillar").cloned());
    let mut n = 0;
    for r in &sorted {
        let k = js::trim(&js::string(&r["keyword"])).to_lowercase();
        if k.is_empty() {
            continue;
        }
        if list(&s["pages"])
            .iter()
            .any(|p| p["keyword"] == k.as_str() && p["state"] != "stopped")
        {
            continue;
        }
        let t = st(&r["type"]).to_owned();
        let Some(id) = add_own(
            cx,
            s,
            &k,
            &json!({ "plan": true, "selfWrite": not_written(&t) }),
        )?
        else {
            continue;
        };
        let all = s.clone();
        let i = need_page(s, &id)?;
        let path = own_path(&js::string(&r["url"]), &site);
        let notes = notes_for(r);
        let needs = row_needs(r, &all, &rows);
        let at = cx.stamp();
        let p = page_mut(s, i);
        if truthy(&r["title"]) {
            set(p, "planTitle", r["title"].clone());
        }
        set_opt(p, "kind", type_kind(&t).map(|x| json!(x)));
        set(p, "template", json!(type_label(&t)));
        set(p, "contentType", json!(type_label(&t)));
        if !notes.is_empty() {
            set(p, "instructions", json!(notes));
        }
        if let Some(path) = path {
            set(p, "action", json!("improve"));
            set(p, "url", json!(path));
        }
        if truthy(&r["date"]) {
            set(p, "due", r["date"].clone());
            set(p, "dueFixed", json!(true));
        }
        if !needs.is_empty() {
            set(p, "needs", json!(needs));
        }
        let src = if truthy(&r["source"]) {
            format!(" · {}", js::string(&r["source"]))
        } else {
            String::new()
        };
        set(p, "why", json!(format!("From your plan{src}")));
        let src2 = if truthy(&r["source"]) {
            format!(" ({})", js::string(&r["source"]))
        } else {
            String::new()
        };
        set(
            p,
            "log",
            json!([{ "at": at, "text": format!("From your uploaded plan{src2} · {}", type_label(&t)) }]),
        );
        n += 1;
    }
    if n > 0 || also != 0. {
        if n > 0 {
            redate(cx, s)?;
        }
        let total = js::num_str(n as f64 + also);
        toast(
            cx,
            s,
            Some(if n > 0 { "/board" } else { "/social/posts" }),
            &format!("Added {total} from your plan"),
        );
    }
    Ok(json!(n))
}
