//! Per-page steps (lib/store/actions-page.ts, actions-import.ts, actions-publish.ts, publish.ts): proof, notes, flags,
//! versions, approval and publishing, page checks, the content audit, the outline, imported articles, pull requests.
use super::kit::{
    self, current_blocks, folder_of, is_article_path, leftover_line, leftovers, new_version,
    notify, open_count, page_log, page_path, path_of, redate, repurpose_drafts, score_own_keyword,
    search_for, settle_ask, slug_for, spent, to_page, toast,
};
use super::live::{ensure_job, job_key, market_of, start_live_audit};
use super::{
    Args, Cx, R, arr, crash, list, map_at, need_page, num, obj, page_at, page_mut, set, set_opt,
    spread, st, truthy, unset,
};
use crate::toolkit::js;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

fn or(v: &Value, d: Value) -> Value {
    if v.is_null() { d } else { v.clone() }
}
fn is_site_kind(k: &str) -> bool {
    matches!(k, "github" | "webflow" | "wordpress")
}
fn is_publishing(cx: &Cx, p: &Value) -> bool {
    let t = &p["publish"]["publishing"];
    truthy(t) && (cx.now as f64 - num(t)) < 120_000.
}

/// `publishLive(s, p, kind)` as it runs on the server: the page waits on the publish the tab sends (the server's own
/// request goes to a relative address and never lands in the saved copy).
fn publish_live(cx: &Cx, s: &mut Value, i: usize, kind: &str) {
    let p = page_mut(s, i);
    set(p, "state", json!("approved"));
    set(p, "publish", json!({ "kind": kind, "publishing": cx.now }));
    page_log(
        cx,
        p,
        match kind {
            "github" => "Opening the pull request",
            "wordpress" => "Saving a draft in WordPress",
            _ => "Publishing to Webflow",
        },
    );
}
/// `publishNow(s, p, kind)` (live: no new demo suggestion).
pub fn publish_now(cx: &mut Cx, s: &mut Value, i: usize, kind: &str) {
    let site = if s["context"]["site"].is_null() {
        "yoursite.com".to_owned()
    } else {
        js::string(&s["context"]["site"])
    };
    let mut bare = s["pages"][i].clone();
    unset(&mut bare, "publish");
    let path = page_path(&bare, &s["connections"]);
    let gsc = truthy(&s["connections"]["searchConsole"]);
    let at = cx.stamp();
    let p = page_mut(s, i);
    set(p, "state", json!("published"));
    let base = if p["publish"].is_null() {
        json!({ "kind": kind })
    } else {
        p["publish"].clone()
    };
    let pb = spread(
        &base,
        &json!({ "kind": kind, "liveUrl": format!("https://{site}{path}"), "publishedAt": at }),
    );
    set(p, "publish", pb);
    set(p, "results", json!({ "weeks": [], "ai": [] }));
    page_log(
        cx,
        p,
        &format!(
            "{}{}",
            if kind == "export" {
                "We checked the page is live"
            } else {
                "Live · indexable"
            },
            if gsc {
                " · Google asked to index it"
            } else {
                ""
            }
        ),
    );
    let (id, kw) = (js::string(&p["id"]), js::string(&p["keyword"]));
    notify(
        cx,
        s,
        &format!("“{kw}” is live. First ranking check on Monday."),
        &format!("/content/{id}"),
    );
}

/// `recheck(s, p, blockId)`: a number in a rewritten block that isn't in the person's examples is flagged.
fn recheck(cx: &mut Cx, s: &mut Value, i: usize, block_id: &Value) -> R<()> {
    static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b\d+(?:[.,]\d+)?\b").expect("re"));
    let Some(b) = kit::current_blocks_ref(&s["pages"][i])
        .and_then(|bl| bl.iter().find(|x| js::strict_eq(&x["id"], block_id)))
        .cloned()
    else {
        return Ok(());
    };
    let text = js::string(&b["text"]);
    let sourced = |n: &str| {
        list(&s["proof"])
            .iter()
            .any(|x| js::string(&x["fact"]).contains(n))
            || list(&s["context"]["productFacts"])
                .iter()
                .any(|x| js::string(x).contains(n))
    };
    let bad: Vec<&str> = NUM
        .find_iter(&text)
        .map(|m| m.as_str())
        .filter(|n| !sourced(n) && !["30", "60", "90", "10"].contains(n))
        .collect();
    if let Some(first) = bad.first() {
        let re = fancy_regex::Regex::new(&format!(r"[^.]*\b{first}\b[^.]*\.\s*")).expect("re");
        let fix = re.replace(&text, "").into_owned();
        let id = cx.uid();
        arr(page_mut(s, i), "flags").push(json!({ "id": id, "level": "red", "blockId": block_id, "kind": "No source",
            "text": format!("The rewrite says “{first}” without a source."), "fix": fix, "state": "open" }));
    }
    Ok(())
}

pub const PLACEHOLDER: &str =
    "[Add a customer result here: a real number or story from one of your customers.]";
/// `addExample(s, p, bl, fact, blockId, save, source)`: a real customer result into the draft, word for word.
fn add_example(
    cx: &mut Cx,
    s: &mut Value,
    i: usize,
    fact: &str,
    block_id: &Value,
    save: bool,
) -> R<String> {
    let source = "Added by you while reviewing";
    let kw = js::string(&s["pages"][i]["keyword"]);
    if save
        && !list(&s["proof"])
            .iter()
            .any(|x| js::trim(&js::string(&x["fact"])) == js::trim(fact))
    {
        let id = cx.uid();
        arr(s, "proofSources").push(json!({ "id": id, "kind": "text", "label": format!("Added while reviewing “{kw}”"), "status": "read" }));
        let pid = cx.uid();
        let month = js::slice(&cx.today(), 7);
        arr(s, "proof").push(json!({ "id": pid, "sourceId": id, "fact": fact, "type": "case study", "date": month, "topics": [kw] }));
    }
    let short = fact.strip_suffix('.').unwrap_or(fact);
    let bl = current_blocks(page_mut(s, i))?;
    if bl.iter().any(|b| js::string(&b["text"]).contains(short)) {
        return Ok("That result is already in the page (in the customer results section), so I didn't add it twice.".into());
    }
    static WHAT: LazyLock<fancy_regex::Regex> =
        LazyLock::new(|| fancy_regex::Regex::new(r"^What (?!is)|in practice").expect("re"));
    static WHAT0: LazyLock<fancy_regex::Regex> =
        LazyLock::new(|| fancy_regex::Regex::new(r"^What (?!is)").expect("re"));
    let ph = bl.iter().position(|b| b["text"] == PLACEHOLDER);
    let h = bl
        .iter()
        .position(|b| b["kind"] == "h2" && WHAT.is_match(st(&b["text"])).unwrap_or(false));
    if let Some(x) = ph {
        let b = &mut bl[x];
        set(b, "text", json!(fact));
        set(b, "changed", json!(true));
        set(b, "source", json!(source));
    } else {
        let nb =
            json!({ "id": cx.uid(), "kind": "p", "text": fact, "changed": true, "source": source });
        if let Some(h) = h {
            let mut end = h + 1;
            while end < bl.len() && bl[end]["kind"] != "h2" {
                end += 1;
            }
            while end > h + 1 && st(&bl[end - 1]["text"]).starts_with("Related: ") {
                end -= 1;
            }
            bl.insert(end, nb);
            if WHAT0.is_match(st(&bl[h]["text"])).unwrap_or(false) {
                set(&mut bl[h], "text", json!("What customers saw"));
                set(&mut bl[h], "changed", json!(true));
            }
        } else {
            let at = bl
                .iter()
                .position(|b| js::strict_eq(&b["id"], block_id))
                .map_or(bl.len(), |x| x + 1);
            bl.insert(at, nb);
        }
    }
    for f in arr(page_mut(s, i), "flags").iter_mut() {
        if f["kind"] == "Customer result needed" && f["state"] == "open" {
            set(f, "state", json!("fixed"));
        }
    }
    Ok(format!(
        "Added it word for word as its own paragraph in the customer results section{}.{}",
        if ph.is_some() {
            " (it replaced the placeholder)"
        } else {
            ""
        },
        if save {
            " Saved to your examples too."
        } else {
            " Not saved to your examples; add it in Settings → Examples to reuse it."
        }
    ))
}

fn flag_at(p: &Value, id: &str) -> Option<usize> {
    list(&p["flags"]).iter().position(|f| f["id"] == id)
}
fn note_at(p: &Value, id: &str) -> Option<usize> {
    list(&p["notes"]).iter().position(|n| n["id"] == id)
}

/// `approvePage` / `approveAsDownload`'s repurpose drafts.
pub(super) fn repurpose_if_none(cx: &Cx, s: &mut Value, i: usize) {
    if !list(&s["pages"][i]["repurpose"]).is_empty() {
        return;
    }
    let site = s["context"]["site"].as_str().map(str::to_owned);
    let drafts = repurpose_drafts(cx, &s["pages"][i], site.as_deref());
    let p = page_mut(s, i);
    set(p, "repurpose", drafts);
    page_log(
        cx,
        p,
        "Ready to repurpose: LinkedIn post, carousel, short video, newsletter section",
    );
}

/// A rewrite's or a supporting article's plan page from the content audit.
fn audit_page<'a>(s: &'a Value, url: &str) -> Option<&'a Value> {
    list(&s["audit"]["pages"]).iter().find(|x| x["url"] == url)
}
fn max_order(s: &Value, from: f64) -> f64 {
    list(&s["pages"])
        .iter()
        .map(|x| num(&x["order"]))
        .fold(from, f64::max)
}

pub fn run(cx: &mut Cx, s: &mut Value, name: &str, a: &Args) -> Option<R> {
    Some(match name {
        "excludeSerp" => (|| {
            let i = need_page(s, &a.s(0))?;
            let url = a.v(1).clone();
            let p = page_mut(s, i);
            let Some(ri) = list(&p["research"]["serp"])
                .iter()
                .position(|x| js::strict_eq(&x["url"], &url))
            else {
                return Ok(Value::Null);
            };
            let r = &mut arr(&mut obj(p)["research"], "serp")[ri];
            let ex = !truthy(&r["excluded"]);
            set(r, "excluded", json!(ex));
            let mut kept: Vec<f64> = list(&p["research"]["serp"])
                .iter()
                .filter(|x| truthy(&x["readable"]) && !truthy(&x["excluded"]))
                .take(5)
                .map(|x| num(&x["words"]))
                .collect();
            kept.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            if let (Some(lo), Some(hi)) = (kept.first(), kept.last()) {
                let range = json!([
                    js::jnum(js::round(lo * 0.95 / 10.) * 10.),
                    js::jnum(js::round(hi * 1.02 / 10.) * 10.)
                ]);
                set(&mut obj(p)["research"], "wordRange", range);
            }
            Ok(Value::Null)
        })(),
        "answerProof" => (|| {
            let i = need_page(s, &a.s(0))?;
            if truthy(a.v(1)) {
                let fact = a.v(1).clone();
                let id = cx.uid();
                arr(s, "proofSources").push(json!({ "id": id, "kind": "text", "label": "Added for this page", "status": "read" }));
                let iid = cx.uid();
                let kw = s["pages"][i]["keyword"].clone();
                let month = js::slice(&cx.today(), 7);
                arr(s, "proof").push(json!({ "id": iid, "sourceId": id, "fact": fact, "type": "case study", "date": month, "topics": [kw] }));
                let p = page_mut(s, i);
                arr(p, "proofIds").push(json!(iid));
                set(p, "askProof", json!("answered"));
                page_log(cx, p, "You added proof");
            } else {
                let p = page_mut(s, i);
                set(p, "askProof", json!("skipped"));
                let level = (num(&p["level"]) - 1.).max(1.);
                set(p, "level", js::jnum(level));
                page_log(cx, p, "Skipped first-hand proof");
            }
            let p = page_mut(s, i);
            set(p, "state", json!("writing"));
            set(p, "t", json!(cx.now));
            Ok(Value::Null)
        })(),
        "useProofItem" => (|| {
            let i = need_page(s, &a.s(0))?;
            let item = a.v(1).clone();
            let Some(fact) = list(&s["proof"])
                .iter()
                .find(|x| js::strict_eq(&x["id"], &item))
                .map(|x| js::string(&x["fact"]))
            else {
                return Ok(Value::Null);
            };
            let p = page_mut(s, i);
            arr(p, "proofIds").push(item);
            set(p, "askProof", json!("answered"));
            set(p, "state", json!("writing"));
            set(p, "t", json!(cx.now));
            page_log(
                cx,
                p,
                &format!("You picked an example: {}…", js::slice(&fact, 50)),
            );
            Ok(Value::Null)
        })(),
        "answerExampleFlag" => (|| {
            let i = need_page(s, &a.s(0))?;
            let fid = a.s(1);
            let fact = js::trim(&a.text(2)?).to_owned();
            let block = flag_at(&s["pages"][i], &fid)
                .map(|f| s["pages"][i]["flags"][f]["blockId"].clone())
                .unwrap_or(Value::Null);
            current_blocks(page_mut(s, i))?;
            add_example(cx, s, i, &fact, &block, true)?;
            let p = page_mut(s, i);
            if let Some(f) = flag_at(p, &fid) {
                set(&mut arr(p, "flags")[f], "state", json!("fixed"));
            }
            page_log(cx, p, "You added a customer example");
            Ok(Value::Null)
        })(),
        "removePlaceholder" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            let Some(f) = flag_at(p, &a.s(1)) else {
                return Ok(Value::Null);
            };
            let bid = p["flags"][f]["blockId"].clone();
            let bl = current_blocks(p)?;
            if let Some(x) = bl.iter().position(|b| js::strict_eq(&b["id"], &bid)) {
                let h2 = x > 0 && bl[x - 1]["kind"] == "h2";
                bl.remove(x);
                if h2 {
                    bl.remove(x - 1);
                }
            }
            set(&mut arr(p, "flags")[f], "state", json!("fixed"));
            page_log(cx, p, "Removed the customer-result section");
            Ok(Value::Null)
        })(),
        "addNote" => (|| {
            let i = need_page(s, &a.s(0))?;
            let id = cx.uid();
            let p = page_mut(s, i);
            let round = p["round"].clone();
            let n = list(&p["notes"])
                .iter()
                .filter(|n| js::strict_eq(&n["round"], &round))
                .count()
                + 1;
            let mut note = json!({ "id": id, "n": n, "round": round });
            set_opt(
                &mut note,
                "blockId",
                a.opt(2).filter(|v| !v.is_null()).cloned(),
            );
            set_opt(
                &mut note,
                "quote",
                a.opt(3).filter(|v| !v.is_null()).cloned(),
            );
            set(&mut note, "text", a.v(1).clone());
            set(&mut note, "status", json!("draft"));
            arr(p, "notes").push(note);
            Ok(Value::Null)
        })(),
        "removeNote" => (|| {
            let i = need_page(s, &a.s(0))?;
            let id = a.v(1).clone();
            arr(page_mut(s, i), "notes").retain(|n| !js::strict_eq(&n["id"], &id));
            Ok(Value::Null)
        })(),
        "sendNotes" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            let mut n = 0;
            for x in arr(p, "notes").iter_mut() {
                if x["status"] == "draft" {
                    set(x, "status", json!("sent"));
                    n += 1;
                }
            }
            if n == 0 {
                return Ok(Value::Null);
            }
            set(p, "state", json!("changes"));
            set(p, "t", json!(cx.now));
            page_log(
                cx,
                p,
                &format!("You sent {n} note{}", if n > 1 { "s" } else { "" }),
            );
            Ok(Value::Null)
        })(),
        "reopenNote" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            let round = p["round"].clone();
            if let Some(x) = note_at(p, &a.s(1)) {
                let n = &mut arr(p, "notes")[x];
                set(n, "status", json!("draft"));
                set(n, "round", round);
                unset(n, "reply");
            }
            Ok(Value::Null)
        })(),
        "forceNote" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            let Some(x) = note_at(p, &a.s(1)) else {
                return Ok(Value::Null);
            };
            let bid = p["notes"][x]["blockId"].clone();
            new_version(cx, p, "claude", |bl| {
                if let Some(k) = bl.iter().position(|b| js::strict_eq(&b["id"], &bid)) {
                    bl.remove(k);
                }
            })?;
            let n = &mut arr(p, "notes")[x];
            set(n, "status", json!("changed"));
            set(n, "reply", json!("Removed, as you asked."));
            page_log(cx, p, "Removed a part you asked to remove");
            Ok(Value::Null)
        })(),
        "answerNeeds" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            let round = p["round"].clone();
            let Some(x) = note_at(p, &a.s(1)) else {
                return Ok(Value::Null);
            };
            let n = &mut arr(p, "notes")[x];
            set(n, "status", json!("draft"));
            let text = format!("{} → {}", js::tpl(&n["text"]), js::tpl(a.v(2)));
            set(n, "text", json!(text));
            set(n, "round", round);
            unset(n, "reply");
            Ok(Value::Null)
        })(),
        "fixFlag" => (|| {
            let i = need_page(s, &a.s(0))?;
            let Some(f) = flag_at(&s["pages"][i], &a.s(1)) else {
                return Ok(Value::Null);
            };
            let fl = s["pages"][i]["flags"][f].clone();
            let p = page_mut(s, i);
            if let Some(b) = current_blocks(p)?
                .iter_mut()
                .find(|x| js::strict_eq(&x["id"], &fl["blockId"]))
            {
                set(b, "text", fl["fix"].clone());
                set(b, "changed", json!(true));
            }
            set(&mut arr(p, "flags")[f], "state", json!("fixed"));
            recheck(cx, s, i, &fl["blockId"])?;
            page_log(
                cx,
                page_mut(s, i),
                &format!("Fixed: {}", js::tpl(&fl["kind"])),
            );
            Ok(Value::Null)
        })(),
        "dismissFlag" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            let Some(f) = flag_at(p, &a.s(1)) else {
                return Ok(Value::Null);
            };
            let fl = &mut arr(p, "flags")[f];
            set(fl, "state", json!("dismissed"));
            set(fl, "reason", a.v(2).clone());
            let kind = js::tpl(&fl["kind"]);
            page_log(cx, p, &format!("Dismissed “{kind}”: {}", js::tpl(a.v(2))));
            Ok(Value::Null)
        })(),
        "editBlock" => (|| {
            let i = need_page(s, &a.s(0))?;
            let bid = a.v(1).clone();
            let text = a.v(2).clone();
            let p = page_mut(s, i);
            let Some(b) = current_blocks(p)?
                .iter_mut()
                .find(|b| js::strict_eq(&b["id"], &bid))
            else {
                return Ok(Value::Null);
            };
            if js::strict_eq(&b["text"], &text) {
                return Ok(Value::Null);
            }
            set(b, "text", text);
            set(b, "changed", json!(false));
            for f in arr(p, "flags").iter_mut() {
                if js::strict_eq(&f["blockId"], &bid)
                    && f["state"] == "open"
                    && f["level"] == "amber"
                {
                    set(f, "state", json!("fixed"));
                }
            }
            page_log(cx, p, "You edited the draft");
            Ok(Value::Null)
        })(),
        "setBlockImage" => (|| {
            let i = need_page(s, &a.s(0))?;
            let bid = a.v(1).clone();
            let img = a.v(2).clone();
            let p = page_mut(s, i);
            let Some(b) = current_blocks(p)?
                .iter_mut()
                .find(|b| js::strict_eq(&b["id"], &bid))
            else {
                return Ok(Value::Null);
            };
            if truthy(&img) {
                set(b, "img", img.clone());
            } else {
                unset(b, "img");
            }
            set(b, "changed", json!(false));
            let line = if truthy(&img) {
                format!(
                    "Image {}: {}",
                    if img["by"] == "made" { "made" } else { "added" },
                    js::slice(&js::tpl(&img["alt"]), 60)
                )
            } else {
                "Image removed".into()
            };
            page_log(cx, p, &line);
            Ok(Value::Null)
        })(),
        "restoreVersion" => (|| {
            let i = need_page(s, &a.s(0))?;
            let v = a.v(1).clone();
            let p = page_mut(s, i);
            let Some(old) = list(&p["versions"])
                .iter()
                .find(|x| js::strict_eq(&x["v"], &v))
                .cloned()
            else {
                return Ok(Value::Null);
            };
            let n = list(&p["versions"]).len() + 1;
            let at = cx.stamp();
            arr(p, "versions")
                .push(json!({ "v": n, "at": at, "blocks": old["blocks"], "by": "you" }));
            page_log(cx, p, &format!("Restored version {}", js::tpl(&v)));
            Ok(Value::Null)
        })(),
        "changeAngle" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            if !truthy(&p["outline"]) {
                return Ok(Value::Null);
            }
            set(&mut obj(p)["outline"], "angle", a.v(1).clone());
            set(p, "state", json!("writing"));
            set(p, "t", json!(cx.now));
            page_log(cx, p, "You changed the angle: rewriting");
            Ok(Value::Null)
        })(),
        "setMeta" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            if truthy(&p["outline"]) {
                set(&mut obj(p)["outline"], "meta", a.v(1).clone());
            }
            Ok(Value::Null)
        })(),
        "pickTitle" => (|| {
            let i = need_page(s, &a.s(0))?;
            let title = a.v(1).clone();
            let p = page_mut(s, i);
            if !truthy(&p["outline"]) {
                return Ok(Value::Null);
            }
            set(&mut obj(p)["outline"], "title", title.clone());
            if let Some(h) = current_blocks(p)?.iter_mut().find(|b| b["kind"] == "h1") {
                set(h, "text", title);
            }
            Ok(Value::Null)
        })(),
        "linkIn" => (|| {
            let i = need_page(s, &a.s(0))?;
            let k = a.n(1);
            let p = page_mut(s, i);
            if k >= 0.
                && k.fract() == 0.
                && (k as usize) < list(&p["outline"]["linksIn"]).len()
                && truthy(&p["outline"]["linksIn"][k as usize])
            {
                set(
                    &mut obj(p)["outline"]["linksIn"][k as usize],
                    "accepted",
                    a.v(2).clone(),
                );
            }
            Ok(Value::Null)
        })(),
        "askTeammate" => {
            // The first half runs here; the email is sent from the tab (its answer lands in the tab's copy only).
            let to = js::trim(&a.s(2)).to_lowercase();
            if to.contains('@')
                && let Some(i) = page_at(s, &a.s(0))
            {
                let what = a.v(1).clone();
                let me = a.opt(3).filter(|v| !v.is_null()).cloned();
                let p = page_mut(s, i);
                let sent = if p["ask"]["email"] == to.as_str() {
                    p["ask"]["sentAt"].clone()
                } else {
                    json!(js::iso(cx.now as f64).unwrap_or_default())
                };
                let mut ask = json!({ "what": what, "email": to, "sentAt": sent });
                set_opt(&mut ask, "by", me);
                set(&mut ask, "sending", json!(true));
                set(p, "ask", ask);
                if what == "draft" {
                    set(p, "reviewer", json!(to));
                }
            }
            Ok(Value::Null)
        }
        "cancelAsk" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            if truthy(&p["ask"]) {
                let e = js::tpl(&p["ask"]["email"]);
                page_log(cx, p, &format!("Stopped waiting for {e}"));
            }
            unset(p, "ask");
            Ok(Value::Null)
        })(),
        "pickMeaning" => (|| {
            let i = need_page(s, &a.s(0))?;
            let label = a.s(1);
            let p = page_mut(s, i);
            let m = p["research"]["meaning"].clone();
            if !truthy(&m) {
                return Ok(Value::Null);
            }
            let not: Vec<Value> = list(&m["options"])
                .iter()
                .map(|o| o["label"].clone())
                .filter(|l| l != &json!(label))
                .collect();
            set(
                p,
                "meaning",
                json!({ "term": m["term"], "label": label, "not": not }),
            );
            let term = js::tpl(&m["term"]);
            if m["top"] == label.as_str() {
                page_log(cx, p, &format!("“{term}” means {label} here"));
                set(p, "t", json!(cx.now));
                return Ok(Value::Null);
            }
            let search = search_for(&js::string(&p["keyword"]), &term, &label);
            set(p, "searchAs", json!(search));
            unset(p, "research");
            unset(p, "outline");
            set(p, "briefOk", json!(false));
            set(p, "t", json!(cx.now));
            let id = js::string(&p["id"]);
            if let Some(j) = s.get_mut("jobs").and_then(Value::as_object_mut) {
                j.shift_remove(&job_key("research", &id));
                j.shift_remove(&job_key("outline", &id));
            }
            let p = page_mut(s, i);
            page_log(
                cx,
                p,
                &format!("“{term}” means {label} here · rewriting the brief for “{search}”"),
            );
            Ok(Value::Null)
        })(),
        "writeYourself" => (|| {
            let i = need_page(s, &a.s(0))?;
            page_log(cx, page_mut(s, i), "You chose to write it yourself");
            Ok(Value::Null)
        })(),
        "confirmReplace" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            if p["action"] != "improve" || !truthy(&p["url"]) {
                return Ok(Value::Null);
            }
            let ok = a.b(1);
            set_opt(p, "replaceOk", ok.then(|| json!(true)));
            let url = js::tpl(&p["url"]);
            page_log(
                cx,
                p,
                &if ok {
                    format!("You confirmed it replaces your article at {url}")
                } else {
                    "Replacing the live article unticked".into()
                },
            );
            Ok(Value::Null)
        })(),
        "approvePage" => (|| {
            let i = need_page(s, &a.s(0))?;
            let by = a.opt(1).filter(|v| truthy(v)).map(js::string);
            let p = &s["pages"][i];
            if open_count(p, "red") > 0 {
                return Ok(Value::Null);
            }
            let (id, url) = (js::string(&p["id"]), js::tpl(&p["url"]));
            if p["action"] == "improve" && truthy(&p["url"]) && !truthy(&p["replaceOk"]) {
                toast(
                    cx,
                    s,
                    Some(&format!("/content/{id}")),
                    &format!("Tick “Replace my article at {url}” first"),
                );
                return Ok(Value::Null);
            }
            let Some(blocks) = kit::current_blocks_ref(p) else {
                return crash("Cannot read properties of undefined (reading 'blocks')");
            };
            let left = leftovers(blocks);
            if let Some(l) = left.first() {
                let t = format!(
                    "{} to fix before approving: {}",
                    left.len(),
                    leftover_line(l)
                );
                toast(cx, s, Some(&format!("/content/{id}")), &t);
                return Ok(Value::Null);
            }
            set(page_mut(s, i), "state", json!("approved"));
            settle_ask(cx, s, i, "draft", by.as_deref());
            let line = match &by {
                Some(b) => format!("Approved for publishing by {b}"),
                None => "Approved for publishing".into(),
            };
            page_log(cx, page_mut(s, i), &line);
            repurpose_if_none(cx, s, i);
            let target = if s["connections"]["publish"]["kind"].is_null() {
                "export".to_owned()
            } else {
                js::string(&s["connections"]["publish"]["kind"])
            };
            if is_site_kind(&target) {
                publish_live(cx, s, i, &target);
            } else {
                set(page_mut(s, i), "publish", json!({ "kind": "export" }));
            }
            Ok(Value::Null)
        })(),
        "publishAgain" => (|| {
            let i = need_page(s, &a.s(0))?;
            let k = js::tpl(&s["connections"]["publish"]["kind"]);
            if s["pages"][i]["state"] == "approved"
                && is_site_kind(&k)
                && !is_publishing(cx, &s["pages"][i])
            {
                publish_live(cx, s, i, &k);
            }
            Ok(Value::Null)
        })(),
        "exported" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            let base = or(&p["publish"], json!({ "kind": "export" }));
            set(
                p,
                "publish",
                spread(&base, &json!({ "kind": "export", "downloaded": true })),
            );
            page_log(cx, p, "Downloaded");
            Ok(Value::Null)
        })(),
        "markLive" => (|| {
            let i = need_page(s, &a.s(0))?;
            let url = a.v(1).clone();
            let p = page_mut(s, i);
            let mut pb = or(&p["publish"], json!({ "kind": "export" }));
            set(&mut pb, "checking", url.clone());
            unset(&mut pb, "checkError");
            set(p, "publish", pb);
            let id = js::string(&p["id"]);
            if let Some(j) = s.get_mut("jobs").and_then(Value::as_object_mut) {
                j.shift_remove(&job_key("check_live", &id));
            }
            let title = or(
                &s["pages"][i]["outline"]["title"],
                s["pages"][i]["keyword"].clone(),
            );
            let input = json!({ "url": url, "site": or(&s["context"]["site"], json!("")), "title": title, "pageId": a.s(0) });
            ensure_job(cx, s, "check_live", &id, |_| input);
            Ok(Value::Null)
        })(),
        "approveAsDownload" => (|| {
            let i = need_page(s, &a.s(0))?;
            let by = a.opt(1).filter(|v| truthy(v)).map(js::string);
            let p = &s["pages"][i];
            let Some(blocks) = kit::current_blocks_ref(p) else {
                if open_count(p, "red") > 0 {
                    return Ok(Value::Null);
                }
                return crash("Cannot read properties of undefined (reading 'blocks')");
            };
            if open_count(p, "red") > 0 || !leftovers(blocks).is_empty() {
                return Ok(Value::Null);
            }
            let q = page_mut(s, i);
            set(q, "state", json!("approved"));
            set(q, "publish", json!({ "kind": "export", "chose": true }));
            settle_ask(cx, s, i, "draft", by.as_deref());
            page_log(cx, page_mut(s, i), "Approved for download");
            repurpose_if_none(cx, s, i);
            Ok(Value::Null)
        })(),
        "switchToExport" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            set(p, "state", json!("approved"));
            set(p, "publish", json!({ "kind": "export", "chose": true }));
            page_log(cx, p, "Switched to download instead of the pull request");
            Ok(Value::Null)
        })(),
        "publishToSite" => (|| {
            let i = need_page(s, &a.s(0))?;
            let k = js::tpl(&s["connections"]["publish"]["kind"]);
            if s["pages"][i]["state"] != "approved"
                || !is_site_kind(&k)
                || is_publishing(cx, &s["pages"][i])
            {
                return Ok(Value::Null);
            }
            publish_live(cx, s, i, &k);
            Ok(Value::Null)
        })(),
        "prMerged" => (|| {
            let i = need_page(s, &a.s(0))?;
            publish_now(cx, s, i, "github");
            Ok(Value::Null)
        })(),
        "refreshPage" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            set(p, "state", json!("researching"));
            set(p, "refresh", json!(true));
            unset(p, "research");
            unset(p, "outline");
            unset(p, "briefOk");
            set(p, "t", json!(cx.now));
            page_log(cx, p, "Refresh started: reading the top 10 again");
            Ok(Value::Null)
        })(),
        "setReviewSeen" => {
            let id = a.s(0);
            for n in arr(s, "notifs").iter_mut() {
                if js::string(&n["href"]).contains(&id) {
                    set(n, "read", json!(true));
                }
            }
            Ok(Value::Null)
        }
        "readAll" => {
            for n in arr(s, "notifs").iter_mut() {
                set(n, "read", json!(true));
            }
            Ok(Value::Null)
        }
        "advanceWeek" => {
            let d = num(&s["dayOffset"]) + 7.;
            set(s, "dayOffset", js::jnum(d));
            for p in arr(s, "pages").iter_mut() {
                if ["researching", "writing", "changes"].contains(&st(&p["state"])) {
                    set(p, "t", json!(0));
                }
            }
            Ok(Value::Null)
        }
        "setBasis" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            set(p, "basisTop", a.v(1).clone());
            page_log(
                cx,
                p,
                &format!("Targets now from the top {} pages", js::tpl(a.v(1))),
            );
            Ok(Value::Null)
        })(),
        "insertBlock" => (|| {
            let i = need_page(s, &a.s(0))?;
            let after = a.v(1).clone();
            let id = cx.uid();
            let bl = current_blocks(page_mut(s, i))?;
            let at = bl
                .iter()
                .position(|b| js::strict_eq(&b["id"], &after))
                .map_or(0, |x| x + 1);
            bl.insert(at, json!({ "id": id, "kind": a.v(2), "text": a.v(3) }));
            Ok(Value::Null)
        })(),
        "okCompetitors" => (|| {
            let i = need_page(s, &a.s(0))?;
            let names: Vec<String> = list(a.v(1)).iter().map(js::string).collect();
            let p = page_mut(s, i);
            let mut ok: Vec<Value> = list(&p["competitorsOk"]).to_vec();
            for n in &names {
                let v = json!(n.to_lowercase());
                if !ok.contains(&v) {
                    ok.push(v);
                }
            }
            set(p, "competitorsOk", Value::Array(ok));
            page_log(
                cx,
                p,
                &format!("You said yes to naming {}", names.join(", ")),
            );
            Ok(Value::Null)
        })(),
        "setBlockKind" => (|| {
            let i = need_page(s, &a.s(0))?;
            let (bid, kind) = (a.v(1).clone(), a.v(2).clone());
            let p = page_mut(s, i);
            let Some(b) = current_blocks(p)?
                .iter_mut()
                .find(|b| js::strict_eq(&b["id"], &bid))
            else {
                return Ok(Value::Null);
            };
            if b["kind"] == "h1" || js::strict_eq(&b["kind"], &kind) {
                return Ok(Value::Null);
            }
            set(b, "kind", kind.clone());
            set(b, "changed", json!(true));
            page_log(
                cx,
                p,
                if kind == "h2" {
                    "Made a paragraph a heading"
                } else {
                    "Changed a block's type"
                },
            );
            Ok(Value::Null)
        })(),
        "deleteBlock" => (|| {
            let i = need_page(s, &a.s(0))?;
            let bid = a.v(1).clone();
            let p = page_mut(s, i);
            let bl = current_blocks(p)?;
            if let Some(k) = bl
                .iter()
                .position(|b| js::strict_eq(&b["id"], &bid))
                .filter(|k| *k > 0)
            {
                bl.remove(k);
            }
            arr(p, "flags").retain(|f| !js::strict_eq(&f["blockId"], &bid) || f["state"] != "open");
            Ok(Value::Null)
        })(),
        "applyEdits" => (|| {
            let i = need_page(s, &a.s(0))?;
            let edits = list(a.v(1)).to_vec();
            if edits.is_empty() {
                return Ok(Value::Null);
            }
            let p = page_mut(s, i);
            new_version(cx, p, "claude", |bl| {
                for e in &edits {
                    if let Some(b) = bl
                        .iter_mut()
                        .find(|x| js::strict_eq(&x["id"], &e["blockId"]))
                    {
                        set(b, "text", e["text"].clone());
                        set(b, "changed", json!(true));
                    }
                }
            })?;
            let n = list(&p["versions"]).len();
            page_log(
                cx,
                p,
                &format!(
                    "Claude optimized the draft: {} · version {n}",
                    js::tpl(a.v(2))
                ),
            );
            Ok(Value::Null)
        })(),
        "placeLinks" => (|| {
            let i = need_page(s, &a.s(0))?;
            let urls = list(a.v(1)).to_vec();
            let p = page_mut(s, i);
            if !truthy(&p["outline"]) {
                return Ok(Value::Null);
            }
            let text = current_blocks(p)?
                .iter()
                .filter(|b| !st(&b["text"]).starts_with("Related: "))
                .map(|b| js::string(&b["text"]))
                .collect::<Vec<_>>()
                .join("\n")
                .to_lowercase();
            for l in arr(&mut obj(p)["outline"], "linksOut").iter_mut() {
                if urls.iter().any(|u| js::strict_eq(u, &l["url"]))
                    && text.contains(&js::string(&l["anchor"]).to_lowercase())
                {
                    set(l, "placed", json!(true));
                }
            }
            Ok(Value::Null)
        })(),
        "unplaceLink" => (|| {
            let i = need_page(s, &a.s(0))?;
            let url = a.v(1).clone();
            let p = page_mut(s, i);
            if p["outline"]["linksOut"].is_array()
                && let Some(l) = arr(&mut obj(p)["outline"], "linksOut")
                    .iter_mut()
                    .find(|x| js::strict_eq(&x["url"], &url))
            {
                set(l, "placed", json!(false));
            }
            Ok(Value::Null)
        })(),
        "share" => (|| {
            let i = need_page(s, &a.s(0))?;
            if !truthy(&s["pages"][i]["shareId"]) {
                let id = cx.uid();
                let p = page_mut(s, i);
                set(p, "shareId", json!(id));
                page_log(cx, p, "Share link created (view and comment)");
            }
            Ok(Value::Null)
        })(),
        "runPageCheck" => (|| {
            static HOST: LazyLock<Regex> = LazyLock::new(|| {
                Regex::new(r"(?i)^(https?://)?(www\.)?[a-z0-9-]+(\.[a-z0-9-]+)+(/|$)").expect("re")
            });
            let url = a.text(0)?;
            let keyword = js::trim(&a.text(1)?).to_lowercase();
            let t = js::trim(&url);
            // `(?=\/|$)`: the slash stays.
            let u = match HOST.captures(t) {
                Some(c) => {
                    let m = c.get(0).map_or(0, |m| m.end());
                    let slash = c.get(4).is_some_and(|x| x.as_str() == "/");
                    t[if slash { m - 1 } else { m }..].to_owned()
                }
                None => t.to_owned(),
            };
            let u = u.strip_suffix('/').map(str::to_owned).unwrap_or(u);
            let u = if u.is_empty() { "/".to_owned() } else { u };
            let given = a.opt(2).filter(|v| truthy(v)).map(js::string);
            let mut out = given.clone().unwrap_or_default();
            let existing = given.as_ref().and_then(|id| {
                list(&s["pageChecks"])
                    .iter()
                    .position(|x| x["id"] == id.as_str())
            });
            arr(s, "pageChecks");
            let cid = if let Some(e) = existing {
                set(&mut arr(s, "pageChecks")[e], "state", json!("running"));
                js::string(&s["pageChecks"][e]["id"])
            } else {
                out = cx.uid();
                arr(s, "pageChecks").insert(0, json!({ "id": out, "url": u, "keyword": keyword, "state": "running", "score": 0, "topAvg": 0,
                    "words": { "body": 0, "headings": 0, "paragraphs": 0, "bold": 0 }, "wordRange": [0, 0], "terms": [],
                    "exact": { "title": 0, "h1": 0, "body": 0, "range": [0, 0] }, "partial": { "body": 0, "range": [0, 0] },
                    "structure": { "h1": 0, "h2": 0, "h2Range": [0, 0], "images": 0, "imageRange": [0, 0], "missingAlt": 0 },
                    "titleLength": 0, "metaLength": 0, "linkIdeas": [], "ttfb": 0, "load": 0 }));
                out.clone()
            };
            if let Some(j) = s.get_mut("jobs").and_then(Value::as_object_mut) {
                j.shift_remove(&job_key("page_check", &cid));
            }
            let input = json!({ "url": u, "keyword": keyword, "market": market_of(s, None), "site": or(&s["context"]["site"], json!("")),
                "company": or(&s["context"]["company"], json!("")), "offerings": or(&s["context"]["offerings"], json!([])) });
            ensure_job(cx, s, "page_check", &cid, |_| input);
            Ok(json!(out))
        })(),
        "runTool" => {
            let (kind, r) = (a.v(0).clone(), a.v(1).clone());
            let mut runs: Vec<Value> = list(&s["toolRuns"])
                .iter()
                .filter(|x| !(js::strict_eq(&x["kind"], &kind) && js::strict_eq(&x["ref"], &r)))
                .cloned()
                .collect();
            let out = cx.uid();
            runs.insert(0, json!({ "id": out, "kind": kind, "ref": r, "state": "running", "startedAt": js::iso(cx.now as f64).unwrap_or_default() }));
            runs.truncate(30);
            set(s, "toolRuns", Value::Array(runs));
            let due = cx.now + if kind == "serp" { 8000 } else { 3000 };
            arr(s, "pending").push(json!({ "kind": "toolRun", "due": due, "data": { "id": out } }));
            Ok(json!(out))
        }
        "sharePageCheck" => {
            let id = a.s(0);
            let need = list(&s["pageChecks"])
                .iter()
                .position(|c| c["id"] == id.as_str() && !truthy(&c["shareId"]));
            if let Some(k) = need {
                let sid = cx.uid();
                set(&mut arr(s, "pageChecks")[k], "shareId", json!(sid));
            }
            Ok(Value::Null)
        }
        "setGoal" => {
            if truthy(a.v(0)) {
                let today = cx.today();
                set(
                    s,
                    "trafficGoal",
                    json!({ "pct": a.v(0), "months": a.v(1), "from": a.v(2), "set": today }),
                );
            } else {
                unset(s, "trafficGoal");
            }
            Ok(Value::Null)
        }
        "setAuditPages" => {
            set(
                s,
                "audit",
                json!({ "state": "done", "ranAt": a.v(1), "pages": a.v(0) }),
            );
            Ok(Value::Null)
        }
        "addCandidate" => {
            let mut k = a.v(0).clone();
            unset(&mut k, "inPlan");
            if !list(&s["candidates"])
                .iter()
                .any(|x| js::strict_eq(&x["keyword"], &k["keyword"]))
            {
                let why = if truthy(&k["why"]) {
                    k["why"].clone()
                } else {
                    json!("Added by you")
                };
                let c = spread(
                    &k,
                    &json!({ "section": "new", "ticked": false, "why": why }),
                );
                arr(s, "candidates").insert(0, c);
            }
            Ok(Value::Null)
        }
        "runAudit" => {
            start_live_audit(cx, s, a.v(0).as_u64());
            Ok(Value::Null)
        }
        "setAuditChoice" => {
            let url = a.s(0);
            let patch = a.v(1).clone();
            let all = map_at(s, "auditChoices");
            let c = all
                .entry(url)
                .or_insert_with(|| json!({ "off": [], "notes": "" }));
            if truthy(&patch["toggle"]) {
                let t = patch["toggle"].clone();
                let mut off = list(&c["off"]).to_vec();
                if off.iter().any(|x| js::strict_eq(x, &t)) {
                    off.retain(|x| !js::strict_eq(x, &t));
                } else {
                    off.push(t);
                }
                set(c, "off", Value::Array(off));
            }
            if patch.get("notes").is_some() {
                set(c, "notes", patch["notes"].clone());
            }
            if patch.get("skipped").is_some() {
                set(c, "skipped", patch["skipped"].clone());
            }
            Ok(Value::Null)
        }
        "improveFromAudit" => improve_from_audit(cx, s, a),
        "outlineMove" => (|| {
            let i = need_page(s, &a.s(0))?;
            let (k, d) = (a.n(1), a.n(2));
            let p = page_mut(s, i);
            if !truthy(&p["outline"]) {
                return Ok(Value::Null);
            }
            let secs = arr(&mut obj(p)["outline"], "sections");
            let j = k + d;
            if j < 0. || j >= secs.len() as f64 || k < 0. || k >= secs.len() as f64 {
                return Ok(Value::Null);
            }
            let x = secs.remove(k as usize);
            secs.insert(j as usize, x);
            Ok(Value::Null)
        })(),
        "outlineRemove" => (|| {
            let i = need_page(s, &a.s(0))?;
            let k = a.n(1);
            let p = page_mut(s, i);
            if !truthy(&p["outline"]) {
                return Ok(Value::Null);
            }
            let secs = arr(&mut obj(p)["outline"], "sections");
            if k >= 0. && (k as usize) < secs.len() {
                let x = secs.remove(k as usize);
                page_log(cx, p, &format!("Outline: removed “{}”", js::tpl(&x["h"])));
            }
            Ok(Value::Null)
        })(),
        "outlineRename" => (|| {
            let i = need_page(s, &a.s(0))?;
            let k = a.n(1);
            let h = a.v(2).clone();
            let p = page_mut(s, i);
            let ok = k >= 0. && (k as usize) < list(&p["outline"]["sections"]).len();
            if !ok || !truthy(&p["outline"]["sections"][k as usize]) {
                return Ok(Value::Null);
            }
            if js::trim(&js::string(&h)).is_empty()
                || js::strict_eq(&p["outline"]["sections"][k as usize]["h"], &h)
            {
                return Ok(Value::Null);
            }
            let x = &mut arr(&mut obj(p)["outline"], "sections")[k as usize];
            let was = js::tpl(&x["h"]);
            if !truthy(&x["orig"]) {
                let o = x["h"].clone();
                set(x, "orig", o);
            }
            set(x, "h", h.clone());
            page_log(
                cx,
                p,
                &format!("Outline: renamed “{was}” to “{}”", js::tpl(&h)),
            );
            Ok(Value::Null)
        })(),
        "outlineAdd" => (|| {
            let i = need_page(s, &a.s(0))?;
            let (h, q) = (a.v(1).clone(), a.v(2).clone());
            let p = page_mut(s, i);
            if !truthy(&p["outline"])
                || list(&p["outline"]["sections"])
                    .iter()
                    .any(|x| js::strict_eq(&x["h"], &h))
            {
                return Ok(Value::Null);
            }
            let secs = arr(&mut obj(p)["outline"], "sections");
            let at = secs
                .iter()
                .position(|x| x["h"] == "FAQ")
                .unwrap_or(secs.len());
            secs.insert(at, json!({ "h": h, "question": if truthy(&q) { q } else { h.clone() }, "tag": "ours", "terms": [], "block": "paragraph", "added": true }));
            page_log(cx, p, &format!("Outline: added “{}”", js::tpl(&h)));
            Ok(Value::Null)
        })(),
        // actions-import.ts
        "importContent" => import_content(cx, s, a),
        "checkTop" => (|| {
            let Some(i) = page_at(s, &a.s(0)) else {
                return Ok(Value::Null);
            };
            let p = &s["pages"][i];
            let id = js::string(&p["id"]);
            let checking = truthy(&p["checkingTop"])
                && s["jobs"].get(job_key("research", &id)).is_some_and(truthy);
            if checking {
                return Ok(Value::Null);
            }
            let kw = js::tpl(&p["keyword"]);
            let q = page_mut(s, i);
            set(q, "checkingTop", json!(cx.now));
            page_log(cx, q, &format!("Checking it against the top 10 for “{kw}”"));
            let p = &s["pages"][i];
            let input = json!({ "keyword": p["keyword"], "market": market_of(s, Some(p)), "site": or(&s["context"]["site"], json!("")),
                "basisTop": or(&p["basisTop"], json!(10)), "company": or(&s["context"]["company"], json!("")), "offerings": or(&s["context"]["offerings"], json!([])) });
            ensure_job(cx, s, "research", &id, |_| input);
            Ok(Value::Null)
        })(),
        "setTitle" => (|| {
            let i = need_page(s, &a.s(0))?;
            let title = a.v(1).clone();
            let p = page_mut(s, i);
            if !truthy(&p["outline"]) {
                return Ok(Value::Null);
            }
            let mut titles = vec![title.clone()];
            titles.extend(
                list(&p["outline"]["titles"])
                    .iter()
                    .skip(1)
                    .filter(|t| !js::strict_eq(t, &title))
                    .cloned(),
            );
            let o = &mut obj(p)["outline"];
            set(o, "title", title.clone());
            set(o, "titles", Value::Array(titles));
            if let Some(v) = p["versions"].as_array_mut().and_then(|v| v.last_mut())
                && let Some(h) = arr(v, "blocks").iter_mut().find(|b| b["kind"] == "h1")
            {
                set(h, "text", title);
            }
            Ok(Value::Null)
        })(),
        // actions-publish.ts
        "prStatus" => {
            let status = a.s(1);
            if let Some(i) = page_at(s, &a.s(0))
                && s["pages"][i]["state"] == "pr"
                && s["pages"][i]["publish"]["kind"] == "github"
            {
                let p = page_mut(s, i);
                let n = if truthy(&p["publish"]["prNumber"]) {
                    format!(" #{}", js::tpl(&p["publish"]["prNumber"]))
                } else {
                    String::new()
                };
                if status == "merged" {
                    set(p, "state", json!("approved"));
                    let mut pb = spread(&p["publish"], &json!({ "merged": cx.now }));
                    unset(&mut pb, "prClosed");
                    unset(&mut pb, "checkError");
                    set(&mut pb, "afterMergeChecks", json!(0));
                    set(p, "publish", pb);
                    page_log(cx, p, &format!("Pull request{n} merged"));
                    let (id, kw) = (js::string(&p["id"]), js::string(&p["keyword"]));
                    notify(
                        cx,
                        s,
                        &format!("“{kw}” was merged. Checking it's live."),
                        &format!("/content/{id}"),
                    );
                    let guess = s["pages"][i]["publish"]["liveGuess"].clone();
                    if truthy(&guess) {
                        check_after_merge(cx, s, i, &guess);
                    }
                } else if status == "closed" {
                    set(p, "state", json!("approved"));
                    let mut pb = spread(&p["publish"], &json!({ "prClosed": true }));
                    unset(&mut pb, "checkError");
                    set(p, "publish", pb);
                    page_log(
                        cx,
                        p,
                        &format!("Pull request{n} was closed without merging"),
                    );
                }
            }
            Ok(Value::Null)
        }
        "recheckAfterMerge" => {
            if let Some(i) = page_at(s, &a.s(0)) {
                let pb = &s["pages"][i]["publish"];
                let go = s["pages"][i]["state"] == "approved"
                    && truthy(&pb["merged"])
                    && !truthy(&pb["checking"])
                    && truthy(&pb["checkError"])
                    && truthy(&pb["liveGuess"])
                    && num(&pb["afterMergeChecks"]) < 4.
                    && cx.now as f64 - num(&pb["afterMergeAt"]) >= 180_000.;
                if go {
                    let guess = pb["liveGuess"].clone();
                    check_after_merge(cx, s, i, &guess);
                }
            }
            Ok(Value::Null)
        }
        _ => return None,
    })
}

/// The live check after a merge, counted as one run.
fn check_after_merge(cx: &mut Cx, s: &mut Value, i: usize, url: &Value) {
    let p = page_mut(s, i);
    let n = num(&p["publish"]["afterMergeChecks"]) + 1.;
    let mut pb = spread(&p["publish"], &json!({ "checking": url }));
    unset(&mut pb, "checkError");
    set(&mut pb, "afterMergeChecks", js::jnum(n));
    set(&mut pb, "afterMergeAt", json!(cx.now));
    set(p, "publish", pb);
    let id = js::string(&p["id"]);
    if let Some(j) = s.get_mut("jobs").and_then(Value::as_object_mut) {
        j.shift_remove(&job_key("check_live", &id));
    }
    let p = &s["pages"][i];
    let title = or(&p["outline"]["title"], p["keyword"].clone());
    let input = json!({ "url": url, "site": or(&s["context"]["site"], json!("")), "title": title, "pageId": id });
    ensure_job(cx, s, "check_live", &id, |_| input);
}

/// "Improve this page" from the Content Audit: a rewrite for an article, a supporting article for anything else.
fn improve_from_audit(cx: &mut Cx, s: &mut Value, a: &Args) -> R {
    let url = a.s(0);
    let open = a.b(1);
    let plan = a.v(2).clone();
    let brief = if truthy(&plan) {
        let mut lines = vec!["Make only these changes:".to_owned()];
        lines.extend(
            list(&plan["changes"])
                .iter()
                .map(|c| format!("- {}", js::tpl(c))),
        );
        let notes = js::trim(&js::string(&plan["notes"])).to_owned();
        if !notes.is_empty() {
            lines.push(format!("Notes: {notes}"));
        }
        Some(lines.join("\n"))
    } else {
        None
    };
    let Some(sp) = audit_page(s, &url).cloned() else {
        return Ok(json!(""));
    };
    if truthy(&sp["unscored"]) {
        return Ok(json!(""));
    }
    let kw = js::string(&sp["keyword"]);
    let fmt_pos = |sep: &str| -> String {
        if truthy(&sp["position"]) {
            format!("{sep}{}", js::tpl(&sp["position"]))
        } else {
            String::new()
        }
    };
    // The person can pick any page of theirs to rewrite; it's confirmed again before it replaces anything.
    let article = is_article_path(&url, &folder_of(s));
    if !article && !a.b(3) {
        let p0 = path_of(&url);
        let path = if p0.is_empty() { url.clone() } else { p0 };
        if let Some(had) = list(&s["pages"]).iter().find(|x| {
            x["linksTo"] == path.as_str()
                && js::strict_eq(&x["keyword"], &sp["keyword"])
                && x["state"] != "stopped"
        }) {
            return Ok(had["id"].clone());
        }
        let c = score_own_keyword(cx, &kw);
        let why = format!(
            "A supporting article for your {path} page, which scores {} against {} for the top pages{}. Your page stays as it is.",
            js::tpl(&sp["score"]),
            js::tpl(&sp["topAvg"]),
            fmt_pos(" and ranks #")
        );
        let mut c = spread(
            &c,
            &json!({ "volume": sp["volume"], "action": "new", "linksTo": path, "mine": false, "ranks": { "you": null }, "why": why }),
        );
        unset(&mut c, "position");
        if sp.get("volume").is_none() {
            unset(&mut c, "volume");
        }
        let order = max_order(s, 0.) + 1.;
        let mut np = to_page(cx, &c, order, "", "queued");
        set(
            &mut np,
            "log",
            json!([{ "at": cx.stamp(), "text": format!("Added as a supporting article: a new page that links to {path}") }]),
        );
        let id = js::string(&np["id"]);
        arr(s, "pages").push(np);
        redate(cx, s)?;
        if open {
            let n = list(&s["pages"]).len() - 1;
            set(page_mut(s, n), "go", json!(true));
            toast(
                cx,
                s,
                Some(&format!("/content/{id}")),
                &format!(
                    "Started a new article that links to {path}: research, then an outline for your OK."
                ),
            );
            return Ok(json!(id));
        }
        toast(
            cx,
            s,
            Some("/board"),
            &format!(
                "Added a new article that links to {path} to your plan. Your page stays as it is."
            ),
        );
        return Ok(json!(id));
    }
    if let Some(e) = list(&s["pages"]).iter().position(|x| {
        x["url"] == url.as_str() && x["action"] == "improve" && x["state"] != "stopped"
    }) {
        let id = s["pages"][e]["id"].clone();
        if !article {
            set(page_mut(s, e), "rewriteOk", json!(true));
        }
        if let Some(b) = brief {
            set(page_mut(s, e), "instructions", json!(b));
        }
        return Ok(id);
    }
    let c = score_own_keyword(cx, &kw);
    let vol = if truthy(&sp["volume"]) {
        sp["volume"].clone()
    } else {
        c["volume"].clone()
    };
    let why = format!(
        "From the Content Audit: Content Score {} against {} for the top pages{}.",
        js::tpl(&sp["score"]),
        js::tpl(&sp["topAvg"]),
        fmt_pos(", ranking #")
    );
    let ranks = if sp.get("position").is_some() {
        json!({ "you": sp["position"] })
    } else {
        json!({})
    };
    let mut c = spread(
        &c,
        &json!({ "volume": vol, "action": "improve", "url": url, "position": sp["position"], "mine": false, "ranks": ranks, "why": why }),
    );
    if sp["position"].is_null() {
        unset(&mut c, "position");
    }
    let order = max_order(s, 0.) + 1.;
    let mut np = to_page(cx, &c, order, "", "queued");
    let line = if truthy(&plan) {
        let n = list(&plan["changes"]).len();
        format!(
            "Added from the Content Audit · {n} changes{}",
            if js::trim(&js::string(&plan["notes"])).is_empty() {
                ""
            } else {
                " · with your notes"
            }
        )
    } else {
        "Added from the Content Audit".into()
    };
    set(&mut np, "log", json!([{ "at": cx.stamp(), "text": line }]));
    if !article {
        set(&mut np, "rewriteOk", json!(true));
    }
    if let Some(b) = brief {
        set(&mut np, "instructions", json!(b));
    }
    let id = js::string(&np["id"]);
    arr(s, "pages").push(np);
    redate(cx, s)?;
    if open {
        let n = list(&s["pages"]).len() - 1;
        set(page_mut(s, n), "go", json!(true));
        toast(
            cx,
            s,
            Some(&format!("/content/{id}")),
            &format!("Started the rewrite of {url}: research, then your AI's draft for review."),
        );
        return Ok(json!(id));
    }
    let due = js::string(&s["pages"][list(&s["pages"]).len() - 1]["due"]);
    let day = chrono::NaiveDate::parse_from_str(&due, "%Y-%m-%d")
        .ok()
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .map(|d| {
            let t = cx.local(d.and_utc().timestamp_millis());
            format!("{} {}", t.format("%a,"), t.format("%b %-d"))
        })
        .unwrap_or_else(|| "Invalid Date".into());
    toast(
        cx,
        s,
        Some("/board"),
        &format!(
            "Added the rewrite of {url} to your plan. It starts {day}: brief, Claude's draft, your review, then it replaces the page."
        ),
    );
    Ok(json!(id))
}

/// A page from the customer's own article: straight In review, nothing written.
fn import_content(cx: &mut Cx, s: &mut Value, a: &Args) -> R {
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
    let blocks0 = list(&o["blocks"]).to_vec();
    let t0 = js::trim(&js::string(&o["title"])).to_owned();
    let title = if !t0.is_empty() {
        t0
    } else {
        blocks0
            .iter()
            .find(|b| b["kind"] == "h1")
            .map(|b| js::string(&b["text"]))
            .filter(|x| !x.is_empty())
            .unwrap_or_else(|| k.clone())
    };
    let blocks: Vec<Value> = blocks0
        .iter()
        .map(|b| {
            if b["kind"] == "h1" {
                spread(b, &json!({ "text": title }))
            } else {
                b.clone()
            }
        })
        .collect();
    let words: usize = blocks
        .iter()
        .filter(|b| b["kind"] != "h1")
        .map(|b| {
            js::string(&b["text"])
                .split(js::is_ws)
                .filter(|w| !w.is_empty())
                .count()
        })
        .sum();
    let market = &o["market"];
    let other = truthy(market)
        && (!js::strict_eq(&market["country"], &s["context"]["country"])
            || !js::strict_eq(&market["language"], &s["context"]["language"]));
    let sections: Vec<Value> = blocks
        .iter()
        .filter(|b| b["kind"] == "h2")
        .map(|b| json!({ "h": b["text"], "tag": "everyone", "question": b["text"], "terms": [], "block": "paragraph" }))
        .collect();
    let at = cx.stamp();
    let mut imported = json!({ "from": o["from"] });
    if truthy(&o["name"]) {
        set(
            &mut imported,
            "name",
            json!(js::slice(&js::string(&o["name"]), 300)),
        );
    }
    let fields = [
        ("state", json!("review")),
        ("round", json!(1)),
        ("flags", json!([])),
        ("startedOn", json!(today)),
        ("t", json!(cx.now)),
        (
            "folder",
            if truthy(&o["folder"]) {
                o["folder"].clone()
            } else {
                Value::Null
            },
        ),
        ("template", json!("Your own article")),
        ("selfWrite", json!(true)),
        ("market", if other { market.clone() } else { Value::Null }),
        (
            "versions",
            json!([{ "v": 1, "at": at, "blocks": blocks, "by": "you" }]),
        ),
        (
            "outline",
            json!({ "angle": "", "angles": [], "titles": [title], "title": title, "meta": js::trim(&js::string(&o["meta"])), "sections": sections,
                "linksOut": [], "linksIn": [], "schema": "Article", "target": words }),
        ),
        ("imported", imported),
    ];
    for (k2, v) in fields {
        // `undefined` values drop out of the saved copy.
        set_opt(&mut np, k2, (!v.is_null()).then_some(v));
    }
    let from = match st(&o["from"]) {
        "paste" => "pasted",
        "file" => "uploaded",
        "link" => "read from a link",
        _ => "undefined",
    };
    let name = if truthy(&o["name"]) {
        format!(" ({})", js::slice(&js::string(&o["name"]), 80))
    } else {
        String::new()
    };
    set(
        &mut np,
        "log",
        json!([{ "at": cx.stamp(), "text": format!("Your own article, {from}{name}{} · no brief, nothing written", spent(&o["costUsd"])) }]),
    );
    let id = js::string(&np["id"]);
    arr(s, "pages").push(np);
    redate(cx, s)?;
    let _ = slug_for;
    Ok(json!(id))
}
