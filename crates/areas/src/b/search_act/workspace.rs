//! Workspace steps (lib/store/actions-workspace.ts): toasts, competitor watch, sharing and repurposing, outreach, the
//! team and invites, Home, the Company Brain and Brand › Knowledge.
use super::kit::{page_log, repurpose_drafts, repurpose_label, repurpose_one, toast};
use super::live::ensure_job;
use super::{Args, Cx, R, arr, list, need_page, page_mut, set, set_opt, spread, truthy, unset};
use crate::toolkit::js;
use serde_json::{Map, Value, json};

fn watch_defaults() -> Value {
    json!({ "freq": { "Website": "Daily", "Google Ads": "Daily", "Meta": "Daily", "LinkedIn": "Daily", "TikTok": "Weekly", "Social": "Weekly", "Hiring & news": "Weekly" },
        "email": true, "slack": false, "home": true, "dismissed": [] })
}
fn owner_only() -> Value {
    json!([{ "email": "you", "role": "Owner", "state": "active" }])
}
fn by_id<'a>(list: &'a mut [Value], k: &str, id: &Value) -> Option<&'a mut Value> {
    list.iter_mut().find(|x| js::strict_eq(&x[k], id))
}
fn mem<'a>(s: &'a mut Value, id: &Value) -> Option<&'a mut Value> {
    s.get_mut("brain")
        .and_then(|b| b.get_mut("mems"))
        .and_then(Value::as_array_mut)
        .and_then(|m| m.iter_mut().find(|x| js::strict_eq(&x["id"], id)))
}
fn repurpose_at(s: &mut Value, i: usize, kind: &Value) -> Option<usize> {
    list(&s["pages"][i]["repurpose"])
        .iter()
        .position(|x| js::strict_eq(&x["kind"], kind))
}

pub fn run(cx: &mut Cx, s: &mut Value, name: &str, a: &Args) -> Option<R> {
    Some(match name {
        "setNewSearch" => {
            set(s, "newSearch", a.v(0).clone());
            Ok(Value::Null)
        }
        "clearToast" => {
            unset(s, "toast");
            Ok(Value::Null)
        }
        "notify" => {
            let mut t = json!({ "at": cx.now, "text": a.v(0) });
            set_opt(&mut t, "href", a.opt(1).filter(|v| !v.is_null()).cloned());
            set(s, "toast", t);
            Ok(Value::Null)
        }
        "setWatch" => {
            let w = spread(&spread(&watch_defaults(), &s["watch"]), a.v(0));
            set(s, "watch", w);
            Ok(Value::Null)
        }
        "dismissChange" | "undismissChange" => {
            let w = spread(&watch_defaults(), &s["watch"]);
            let id = a.v(0).clone();
            let mut d = list(&w["dismissed"]).to_vec();
            if name == "dismissChange" {
                d.push(id);
            } else {
                d.retain(|x| !js::strict_eq(x, &id));
            }
            set(s, "watch", spread(&w, &json!({ "dismissed": d })));
            Ok(Value::Null)
        }
        // Social and Email drafts from a page: the demo's stand-in texts; live never reaches it from the chat screens
        // with anything but these same words, so they're kept as the app writes them.
        "shareIt" => (|| {
            let i = need_page(s, &a.s(0))?;
            let page_id = a.v(0).clone();
            if list(&s["shares"])
                .iter()
                .any(|x| js::strict_eq(&x["pageId"], &page_id))
            {
                arr(s, "shares");
                return Ok(Value::Null);
            }
            let p = s["pages"][i].clone();
            let t = if p["outline"]["title"].is_null() {
                js::string(&p["keyword"])
            } else {
                js::string(&p["outline"]["title"])
            };
            let url = if p["publish"]["liveUrl"].is_null() {
                String::new()
            } else {
                js::string(&p["publish"]["liveUrl"])
            };
            let facts: Vec<String> = list(&s["context"]["productFacts"])
                .iter()
                .map(js::string)
                .filter(|f| !f.contains("NOT"))
                .take(2)
                .map(|f| f.to_lowercase())
                .collect();
            let today = cx.today();
            let meta = if p["outline"]["meta"].is_null() {
                String::new()
            } else {
                js::string(&p["outline"]["meta"])
            };
            let a1 = json!({ "id": cx.uid(), "agent": "Social", "pageId": page_id, "title": format!("LinkedIn post: {t}"), "state": "draft", "at": today,
                "text": format!("New on our site: {t}.\n\nThe short version for small teams: {}.\n\nRead it here: {url}", facts.join(", and it ")) });
            let a2 = json!({ "id": cx.uid(), "agent": "Email", "pageId": page_id, "title": format!("Newsletter item: {t}"), "state": "draft", "at": today,
                "text": format!("This month: {t}. {meta} Read it: {url}") });
            arr(s, "shares").push(a1);
            arr(s, "shares").push(a2);
            toast(
                cx,
                s,
                Some("/board"),
                "LinkedIn and Newsletter drafted a post and an item from it. Review them on the Board; nothing is posted without you.",
            );
            Ok(Value::Null)
        })(),
        "shareCoverage" => {
            let c = a.v(0).clone();
            if list(&s["shares"])
                .iter()
                .any(|x| js::strict_eq(&x["pageId"], &c["key"]))
            {
                arr(s, "shares");
                return Some(Ok(Value::Null));
            }
            let (outlet, title, url) = (
                js::tpl(&c["outlet"]),
                js::tpl(&c["title"]),
                js::tpl(&c["url"]),
            );
            let today = cx.today();
            let a1 = json!({ "id": cx.uid(), "agent": "Social", "pageId": c["key"], "title": format!("LinkedIn post: {outlet} coverage"), "state": "draft", "at": today,
                "text": format!("{outlet} wrote about us: \"{title}\".\n\nThanks for the conversation.\n\nRead it: {url}") });
            let a2 = json!({ "id": cx.uid(), "agent": "Email", "pageId": c["key"], "title": format!("Newsletter item: {outlet} coverage"), "state": "draft", "at": today,
                "text": format!("In the news: {outlet}, \"{title}\". Read it: {url}") });
            arr(s, "shares").push(a1);
            arr(s, "shares").push(a2);
            toast(
                cx,
                s,
                Some("/board"),
                "LinkedIn and Newsletter drafted a post and an item from it. Review them on the Board; nothing is posted without you.",
            );
            Ok(Value::Null)
        }
        "editRepurpose" => (|| {
            let i = need_page(s, &a.s(0))?;
            if let Some(k) = repurpose_at(s, i, a.v(1)) {
                set(
                    &mut arr(page_mut(s, i), "repurpose")[k],
                    "text",
                    a.v(2).clone(),
                );
            }
            Ok(Value::Null)
        })(),
        "markRepurpose" => (|| {
            let i = need_page(s, &a.s(0))?;
            let Some(k) = repurpose_at(s, i, a.v(1)) else {
                return Ok(Value::Null);
            };
            let state = a.v(2).clone();
            let p = page_mut(s, i);
            let r = &mut arr(p, "repurpose")[k];
            set(r, "state", state.clone());
            for (key, at) in [("postId", 3), ("href", 4)] {
                if truthy(a.v(at)) {
                    set(r, key, a.v(at).clone());
                }
            }
            let what = if state == "sent" {
                format!(
                    "sent to {}",
                    if a.v(5).is_null() {
                        "LinkedIn drafts".into()
                    } else {
                        js::string(a.v(5))
                    }
                )
            } else if state == "copied" {
                "copied".into()
            } else {
                "back to draft".into()
            };
            page_log(cx, p, &format!("{}: {what}", repurpose_label(&a.s(1))));
            Ok(Value::Null)
        })(),
        "setRepurpose" => (|| {
            let i = need_page(s, &a.s(0))?;
            if let Some(k) = repurpose_at(s, i, a.v(1)) {
                let r = &mut arr(page_mut(s, i), "repurpose")[k];
                if let Some(m) = a.v(2).as_object() {
                    for (key, v) in m {
                        set(r, key, v.clone());
                    }
                }
            }
            Ok(Value::Null)
        })(),
        "addRepurpose" => (|| {
            let i = need_page(s, &a.s(0))?;
            arr(page_mut(s, i), "repurpose");
            if repurpose_at(s, i, a.v(1)).is_none() {
                let site = s["context"]["site"].as_str().map(str::to_owned);
                let r = repurpose_one(cx, &s["pages"][i], &a.s(1), site.as_deref(), 1200);
                arr(page_mut(s, i), "repurpose").push(r);
            }
            Ok(Value::Null)
        })(),
        "removeRepurpose" => (|| {
            let i = need_page(s, &a.s(0))?;
            let kind = a.v(1).clone();
            let keep: Vec<Value> = list(&s["pages"][i]["repurpose"])
                .iter()
                .filter(|x| !js::strict_eq(&x["kind"], &kind) || x["state"] == "sent")
                .cloned()
                .collect();
            set(page_mut(s, i), "repurpose", Value::Array(keep));
            Ok(Value::Null)
        })(),
        "remakeRepurpose" => (|| {
            let i = need_page(s, &a.s(0))?;
            let kind = a.v(1).clone();
            let site = s["context"]["site"].as_str().map(str::to_owned);
            let p = s["pages"][i].clone();
            let out: Vec<Value> = list(&p["repurpose"])
                .iter()
                .map(|x| {
                    if js::strict_eq(&x["kind"], &kind) {
                        repurpose_one(cx, &p, &a.s(1), site.as_deref(), 1200)
                    } else {
                        x.clone()
                    }
                })
                .collect();
            set(page_mut(s, i), "repurpose", Value::Array(out));
            Ok(Value::Null)
        })(),
        "startRepurpose" => (|| {
            let i = need_page(s, &a.s(0))?;
            if list(&s["pages"][i]["repurpose"]).is_empty() {
                let site = s["context"]["site"].as_str().map(str::to_owned);
                let d = repurpose_drafts(cx, &s["pages"][i], site.as_deref());
                set(page_mut(s, i), "repurpose", d);
            }
            Ok(Value::Null)
        })(),
        "editShare" => {
            if let Some(x) = s
                .get_mut("shares")
                .and_then(Value::as_array_mut)
                .and_then(|l| by_id(l, "id", a.v(0)))
            {
                set(x, "text", a.v(1).clone());
            }
            Ok(Value::Null)
        }
        "markShared" => {
            let today = cx.today();
            if let Some(x) = s
                .get_mut("shares")
                .and_then(Value::as_array_mut)
                .and_then(|l| by_id(l, "id", a.v(0)))
            {
                set(x, "state", json!("done"));
                set(x, "at", json!(today));
            }
            Ok(Value::Null)
        }
        "markDone" => (|| {
            let i = need_page(s, &a.s(0))?;
            let p = page_mut(s, i);
            let d = !truthy(&p["done"]);
            set(p, "done", json!(d));
            Ok(Value::Null)
        })(),
        "draftOutreach" => {
            draft_outreach(cx, s, a);
            Ok(Value::Null)
        }
        "editOutreach" => {
            if let Some(o) = s
                .get_mut("outreach")
                .and_then(Value::as_array_mut)
                .and_then(|l| by_id(l, "domain", a.v(0)))
            {
                set(o, "body", a.v(1).clone());
            }
            Ok(Value::Null)
        }
        "markOutreachSent" => {
            let today = cx.today();
            let at = js::iso(cx.now as f64).unwrap_or_default();
            if let Some(o) = s
                .get_mut("outreach")
                .and_then(Value::as_array_mut)
                .and_then(|l| by_id(l, "domain", a.v(0)))
            {
                set(o, "state", json!("sent"));
                set(o, "at", json!(today));
                set(o, "sentAt", json!(at));
            }
            Ok(Value::Null)
        }
        "unmarkOutreachSent" => {
            if let Some(o) = s
                .get_mut("outreach")
                .and_then(Value::as_array_mut)
                .and_then(|l| by_id(l, "domain", a.v(0)))
                && o["state"] == "sent"
            {
                set(o, "state", json!("draft"));
                unset(o, "sentAt");
            }
            Ok(Value::Null)
        }
        "dropOutreach" => {
            let d = a.v(0).clone();
            let keep: Vec<Value> = list(&s["outreach"])
                .iter()
                .filter(|x| !js::strict_eq(&x["domain"], &d) || x["state"] == "sent")
                .cloned()
                .collect();
            set(s, "outreach", Value::Array(keep));
            Ok(Value::Null)
        }
        "invite" => {
            if s["members"].is_null() {
                set(s, "members", owner_only());
            }
            let (email, role) = (a.v(0).clone(), a.v(1).clone());
            if !list(&s["members"])
                .iter()
                .any(|m| js::strict_eq(&m["email"], &email))
            {
                let mut m = json!({ "email": email, "role": role, "state": "invited" });
                if role == "Member" {
                    let acc = if a.v(2).is_null() {
                        json!({ "search": "edit" })
                    } else {
                        a.v(2).clone()
                    };
                    set(&mut m, "access", acc);
                }
                arr(s, "members").push(m);
            }
            Ok(Value::Null)
        }
        "setRole" => {
            let role = a.v(1).clone();
            if let Some(m) = s
                .get_mut("members")
                .and_then(Value::as_array_mut)
                .and_then(|l| by_id(l, "email", a.v(0)))
                && m["role"] != "Owner"
            {
                set(m, "role", role.clone());
                if role == "Member" && m["access"].is_null() {
                    set(m, "access", json!({ "search": "edit" }));
                }
            }
            Ok(Value::Null)
        }
        "setAccess" => {
            let (agent, level) = (a.s(1), a.v(2).clone());
            if let Some(m) = s
                .get_mut("members")
                .and_then(Value::as_array_mut)
                .and_then(|l| by_id(l, "email", a.v(0)))
                && m["role"] == "Member"
            {
                let mut acc: Map<String, Value> =
                    m["access"].as_object().cloned().unwrap_or_default();
                acc.insert(agent, level);
                set(m, "access", Value::Object(acc));
            }
            Ok(Value::Null)
        }
        "inviteCard" => {
            if s["members"].is_null() {
                set(s, "members", owner_only());
            }
            let (email, card) = (a.v(0).clone(), a.v(1).clone());
            if !list(&s["members"])
                .iter()
                .any(|m| js::strict_eq(&m["email"], &email))
            {
                let mut m = json!({ "email": email });
                if truthy(a.v(3)) {
                    set(&mut m, "name", a.v(3).clone());
                }
                set(
                    &mut m,
                    "role",
                    json!(if card == "admin" { "Admin" } else { "Member" }),
                );
                set(&mut m, "card", card.clone());
                set(&mut m, "state", json!("invited"));
                set(
                    &mut m,
                    "invitedAt",
                    json!(js::iso(cx.now as f64).unwrap_or_default()),
                );
                if card != "admin" && !a.v(2).is_null() {
                    set(&mut m, "access", a.v(2).clone());
                }
                arr(s, "members").push(m);
            }
            Ok(Value::Null)
        }
        "cancelInvite" => {
            let e = a.v(0).clone();
            let keep: Vec<Value> = list(&s["members"])
                .iter()
                .filter(|m| !(js::strict_eq(&m["email"], &e) && m["state"] == "invited"))
                .cloned()
                .collect();
            set(s, "members", Value::Array(keep));
            Ok(Value::Null)
        }
        "resendInvite" => {
            let at = js::iso(cx.now as f64).unwrap_or_default();
            if let Some(m) = s
                .get_mut("members")
                .and_then(Value::as_array_mut)
                .and_then(|l| by_id(l, "email", a.v(0)))
            {
                set(m, "invitedAt", json!(at));
            }
            Ok(Value::Null)
        }
        "addInviteLink" => {
            let now = cx.now as f64;
            let mut links: Vec<Value> = list(&s["inviteLinks"])
                .iter()
                .filter(|x| {
                    !truthy(&x["revoked"]) && x["expiresAt"].as_f64().is_some_and(|e| e > now)
                })
                .cloned()
                .collect();
            links.push(a.v(0).clone());
            set(s, "inviteLinks", Value::Array(links));
            Ok(Value::Null)
        }
        "revokeInviteLink" => {
            if let Some(l) = s
                .get_mut("inviteLinks")
                .and_then(Value::as_array_mut)
                .and_then(|l| by_id(l, "id", a.v(0)))
            {
                set(l, "revoked", json!(true));
            }
            Ok(Value::Null)
        }
        "acceptInviteLink" => {
            let (email, nm) = (a.v(1).clone(), a.v(2).clone());
            let now = cx.now as f64;
            let Some(li) = list(&s["inviteLinks"])
                .iter()
                .position(|x| js::strict_eq(&x["id"], a.v(0)))
            else {
                return Some(Ok(Value::Null));
            };
            let l = s["inviteLinks"][li].clone();
            if truthy(&l["revoked"])
                || l["expiresAt"].as_f64().is_some_and(|e| e < now)
                || truthy(&l["usedBy"])
            {
                return Some(Ok(Value::Null));
            }
            set(&mut arr(s, "inviteLinks")[li], "usedBy", email.clone());
            if s["members"].is_null() {
                set(s, "members", owner_only());
            }
            if !list(&s["members"])
                .iter()
                .any(|m| js::strict_eq(&m["email"], &email))
            {
                let mut m = json!({ "email": email, "name": nm, "role": if l["card"] == "admin" { "Admin" } else { "Member" }, "card": l["card"], "state": "active", "access": l["access"], "lastActive": "just now" });
                for k in ["card", "access"] {
                    if l.get(k).is_none() {
                        unset(&mut m, k);
                    }
                }
                arr(s, "members").push(m);
            }
            Ok(Value::Null)
        }
        "setDomainJoin" => {
            set(s, "domainJoin", json!({ "on": a.v(0), "domain": a.v(1) }));
            Ok(Value::Null)
        }
        "setMemberCard" => {
            let card = a.v(1).clone();
            let access = a.v(2).clone();
            if let Some(m) = s
                .get_mut("members")
                .and_then(Value::as_array_mut)
                .and_then(|l| by_id(l, "email", a.v(0)))
                && m["role"] != "Owner"
            {
                set(m, "card", card.clone());
                set(
                    m,
                    "role",
                    json!(if card == "admin" { "Admin" } else { "Member" }),
                );
                set_opt(
                    m,
                    "access",
                    (card != "admin" && !access.is_null()).then_some(access),
                );
            }
            Ok(Value::Null)
        }
        "setViewAs" => {
            let v = a.v(0).clone();
            set_opt(s, "viewAs", truthy(&v).then_some(v));
            Ok(Value::Null)
        }
        "setHome" => {
            let h = spread(&s["home"], a.v(0));
            set(s, "home", h);
            Ok(Value::Null)
        }
        "assignCard" => {
            let mut m = s["assignees"].as_object().cloned().unwrap_or_default();
            m.insert(a.s(0), a.v(1).clone());
            set(s, "assignees", Value::Object(m));
            Ok(Value::Null)
        }
        "markSeen" => {
            let mut m = s["seen"].as_object().cloned().unwrap_or_default();
            let at = cx.now as f64 + s["dayOffset"].as_f64().unwrap_or(0.) * 86_400_000.;
            m.insert(a.s(0), js::jnum(at));
            set(s, "seen", Value::Object(m));
            Ok(Value::Null)
        }
        "replayIntro" => {
            set(s, "seen", json!({}));
            Ok(Value::Null)
        }
        // ---- Company Brain
        "brainSeed" => {
            if !truthy(&s["brain"]) {
                set(s, "brain", a.v(0).clone());
            }
            Ok(Value::Null)
        }
        "brainPin" => {
            if let Some(m) = mem(s, a.v(0)) {
                let p = !truthy(&m["pinned"]);
                set(m, "pinned", json!(p));
            }
            Ok(Value::Null)
        }
        "brainEdit" => {
            let text = a.s(1);
            if let Some(m) = mem(s, a.v(0))
                && !js::trim(&text).is_empty()
                && m["text"] != text.as_str()
            {
                set(m, "text", json!(js::trim(&text)));
                set(m, "user_edited", json!(true));
                set(m, "origin", json!("you"));
            }
            Ok(Value::Null)
        }
        "brainDelete" => {
            let id = a.v(0).clone();
            if truthy(&s["brain"])
                && let Some(k) = list(&s["brain"]["mems"])
                    .iter()
                    .position(|x| js::strict_eq(&x["id"], &id))
            {
                let b = s.get_mut("brain").expect("brain");
                let m = arr(b, "mems").remove(k);
                set(b, "removed", json!({ "m": m, "at": cx.now }));
            }
            Ok(Value::Null)
        }
        "brainUndoDelete" => {
            if truthy(&s["brain"]["removed"]) {
                let b = s.get_mut("brain").expect("brain");
                let m = b["removed"]["m"].clone();
                arr(b, "mems").push(m);
                unset(b, "removed");
            }
            Ok(Value::Null)
        }
        "brainOk" => {
            if let Some(m) = mem(s, a.v(0)) {
                unset(m, "review");
                unset(m, "pending");
            }
            Ok(Value::Null)
        }
        "brainKeepEdited" => {
            let text = a.s(1);
            if let Some(m) = mem(s, a.v(0))
                && !js::trim(&text).is_empty()
            {
                if js::trim(&text) != js::string(&m["text"]) {
                    set(m, "text", json!(js::trim(&text)));
                    set(m, "user_edited", json!(true));
                    set(m, "origin", json!("you"));
                }
                unset(m, "review");
                unset(m, "pending");
            }
            Ok(Value::Null)
        }
        // Live: the writer records what it used where it runs.
        "brainUsed" => Ok(Value::Null),
        "brainSeen" => {
            if let Some(m) = mem(s, a.v(0)) {
                set(m, "seen", json!(true));
            }
            Ok(Value::Null)
        }
        "brainAdd" => {
            let m = a.v(0).clone();
            let t = js::trim(&js::string(&m["text"])).to_owned();
            if truthy(&s["brain"]) && !t.is_empty() {
                let b = s.get_mut("brain").expect("brain");
                arr(b, "mems").push(spread(&m, &json!({ "text": t })));
            }
            Ok(Value::Null)
        }
        "brainKeepConflict" => {
            if let Some(m) = mem(s, a.v(0)) {
                unset(m, "conflict");
            }
            Ok(Value::Null)
        }
        "brainUndoReplace" => {
            let old_id = a.v(0).clone();
            let today = cx.today();
            if let Some(ms) = s
                .get_mut("brain")
                .and_then(|b| b.get_mut("mems"))
                .and_then(Value::as_array_mut)
                && let Some(oi) = ms.iter().position(|x| js::strict_eq(&x["id"], &old_id))
            {
                let ni = ms.iter().position(|x| {
                    js::strict_eq(&x["supersedes"], &old_id) && x["status"] != "outdated"
                });
                set(&mut ms[oi], "status", json!("active"));
                unset(&mut ms[oi], "valid_to");
                if let Some(ni) = ni {
                    let nid = ms[ni]["id"].clone();
                    set(&mut ms[ni], "status", json!("outdated"));
                    set(&mut ms[ni], "valid_to", json!(today));
                    unset(&mut ms[ni], "supersedes");
                    set(&mut ms[oi], "supersedes", nid);
                }
            }
            Ok(Value::Null)
        }
        // ---- Brand › Knowledge
        "knowSeed" => {
            if !truthy(&s["knowledge"]) {
                set(s, "knowledge", a.v(0).clone());
            }
            Ok(Value::Null)
        }
        "knowAdd" => {
            let mut k = vec![a.v(0).clone()];
            k.extend(list(&s["knowledge"]).iter().cloned());
            set(s, "knowledge", Value::Array(k));
            Ok(Value::Null)
        }
        "knowKind" => {
            if let Some(k) = s
                .get_mut("knowledge")
                .and_then(Value::as_array_mut)
                .and_then(|l| by_id(l, "id", a.v(0)))
            {
                set(k, "kind", a.v(1).clone());
            }
            Ok(Value::Null)
        }
        "knowRemove" => {
            let id = a.v(0).clone();
            if let Some(k) = list(&s["knowledge"])
                .iter()
                .find(|x| js::strict_eq(&x["id"], &id))
                .cloned()
            {
                arr(s, "knowledge").retain(|x| !js::strict_eq(&x["id"], &id));
                set(s, "knowRemoved", json!({ "k": k, "at": cx.now }));
                if truthy(&s["brain"]) {
                    let b = s.get_mut("brain").expect("brain");
                    arr(b, "mems").retain(|m| !js::strict_eq(&m["sourceId"], &id));
                }
            }
            Ok(Value::Null)
        }
        "knowUndo" => {
            if truthy(&s["knowRemoved"]) {
                let mut k = vec![s["knowRemoved"]["k"].clone()];
                k.extend(list(&s["knowledge"]).iter().cloned());
                set(s, "knowledge", Value::Array(k));
                unset(s, "knowRemoved");
            }
            Ok(Value::Null)
        }
        // A function argument can't come over the wire: nothing to add.
        "knowSync" => Ok(Value::Null),
        "removeMember" => {
            let e = a.v(0).clone();
            let keep: Vec<Value> = list(&s["members"])
                .iter()
                .filter(|m| !js::strict_eq(&m["email"], &e) || m["role"] == "Owner")
                .cloned()
                .collect();
            set(s, "members", Value::Array(keep));
            if js::strict_eq(&s["viewAs"], &e) {
                unset(s, "viewAs");
            }
            Ok(Value::Null)
        }
        _ => return None,
    })
}

/// `draftOutreach(domain, brand, o)` live: the customer's own AI writes it from their company profile, as a job.
fn draft_outreach(cx: &mut Cx, s: &mut Value, a: &Args) {
    let (domain, brand, o) = (a.v(0).clone(), a.v(1).clone(), a.v(2).clone());
    arr(s, "outreach");
    let had = list(&s["outreach"])
        .iter()
        .find(|x| js::strict_eq(&x["domain"], &domain))
        .cloned();
    let again = truthy(&o["again"]);
    let page = if o["page"].is_null() {
        had.as_ref()
            .map(|h| h["page"].clone())
            .unwrap_or(Value::Null)
    } else {
        o["page"].clone()
    };
    if let Some(h) = &had {
        let same_page = js::strict_eq(&page, &h["page"]);
        if h["state"] != "writing" && !truthy(&h["error"]) && !again && same_page {
            return;
        }
        if h["state"] == "sent" && !again {
            return;
        }
    }
    if !truthy(&s["context"]) {
        return;
    }
    arr(s, "outreach").retain(|x| !js::strict_eq(&x["domain"], &domain));
    let from = [
        &o["from"],
        had.as_ref().map_or(&Value::Null, |h| &h["from"]),
    ]
    .into_iter()
    .find(|v| !v.is_null())
    .cloned()
    .unwrap_or(json!("search"));
    let mut row = json!({ "domain": domain, "brand": brand, "state": "writing", "at": cx.today(), "subject": "", "body": "" });
    if truthy(&page) {
        set(&mut row, "page", page.clone());
    }
    set(&mut row, "from", from);
    arr(s, "outreach").push(row);
    let mut input =
        json!({ "domain": domain, "brand": brand, "context": s["context"], "rules": s["rules"] });
    if truthy(&page) {
        set(&mut input, "page", page);
    }
    ensure_job(cx, s, "outreach", &js::string(&domain), |_| input);
}
