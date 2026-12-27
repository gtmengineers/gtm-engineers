//! Mock sending tool (Node `sender/mock.ts`): a made-up Instantly, so the screens and tests read like a real week. Same
//! answers as Node's; nothing leaves the machine. Campaigns, the inbox, replies sent, paused mailboxes and caps last for
//! the life of the process, per workspace.

use super::{Mailbox, PushResult, ReceivedEmail, Reply, SenderLead};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

pub const BASE: [(&str, &str); 2] = [
    ("c1a7e2d0-0000-4000-8000-000000000001", "Q4 outbound"),
    ("c1a7e2d0-0000-4000-8000-000000000002", "Hiring signals"),
];

#[derive(Default)]
struct State {
    /// The two base campaigns' state (Node mutates the shared list): id → (status, active).
    base: HashMap<String, (String, bool)>,
    made: HashMap<String, Vec<(String, String, String, bool)>>,
    inbox: HashMap<String, Vec<ReceivedEmail>>,
    sent: HashMap<String, Vec<Reply>>,
    paused: HashMap<String, HashSet<String>>,
    limits: HashMap<String, HashMap<String, f64>>,
}
static S: LazyLock<Mutex<State>> = LazyLock::new(Default::default);

fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    let mut s = S.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut s)
}

/// Tests: a reply waiting in the mock inbox.
pub fn mock_receive(ws: &str, e: ReceivedEmail) {
    with(|s| s.inbox.entry(ws.into()).or_default().push(e));
}
/// Tests: what the mock "sent" back.
pub fn mock_replies(ws: &str) -> Vec<Reply> {
    with(|s| s.sent.get(ws).cloned().unwrap_or_default())
}
/// Tests: paused mailboxes and caps.
pub fn mock_mailbox_state(ws: &str) -> (Vec<String>, HashMap<String, f64>) {
    with(|s| {
        let mut p: Vec<String> = s
            .paused
            .get(ws)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .collect();
        p.sort();
        (p, s.limits.get(ws).cloned().unwrap_or_default())
    })
}

pub fn check(ws: &str) -> (String, usize, usize) {
    let mine = with(|s| s.made.get(ws).map(Vec::len).unwrap_or(0));
    ("Fernway".into(), 12, BASE.len() + mine)
}

pub fn mailboxes(ws: &str) -> Vec<Mailbox> {
    with(|s| {
        let mut out = vec![];
        for n in ["maya", "maya.ross", "tom", "tom.hale"] {
            for d in ["getfernway.com", "tryfernway.com", "fernwayhq.com"] {
                let email = format!("{n}@{d}");
                let paused = s.paused.get(ws).is_some_and(|p| p.contains(&email));
                let lim = s
                    .limits
                    .get(ws)
                    .and_then(|l| l.get(&email))
                    .copied()
                    .unwrap_or(15.);
                out.push(Mailbox {
                    email,
                    status: if paused { "Paused" } else { "Active" }.into(),
                    warmup: "On".into(),
                    daily_limit: Some(lim),
                });
            }
        }
        out.truncate(12);
        out
    })
}

pub fn campaigns(ws: &str) -> Vec<Value> {
    with(|s| {
        let mut out: Vec<Value> = BASE
            .iter()
            .enumerate()
            .map(|(i, (id, name))| {
                let (st, on) = s.base.get(*id).cloned().unwrap_or_else(|| {
                    if i == 0 {
                        ("Active".into(), true)
                    } else {
                        ("Paused".into(), false)
                    }
                });
                json!({ "id": id, "name": name, "status": st, "active": on })
            })
            .collect();
        for (id, name, st, on) in s.made.get(ws).into_iter().flatten() {
            out.push(json!({ "id": id, "name": name, "status": st, "active": on }));
        }
        out
    })
}

pub fn create_campaign(ws: &str, name: &str) -> (String, String) {
    with(|s| {
        let list = s.made.entry(ws.into()).or_default();
        let id = format!(
            "demo-{}-{}",
            radix36(chrono::Utc::now().timestamp_millis() as u64),
            list.len()
        );
        list.push((id.clone(), name.into(), "Draft".into(), false));
        (id, name.into())
    })
}

fn radix36(mut n: u64) -> String {
    let d = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = vec![];
    loop {
        out.push(d[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

pub fn set_active(ws: &str, id: &str, on: bool) {
    let st = if on { "Active" } else { "Paused" };
    with(|s| {
        if BASE.iter().any(|(b, _)| *b == id) {
            s.base.insert(id.into(), (st.into(), on));
        }
        for c in s.made.entry(ws.into()).or_default() {
            if c.0 == id {
                c.2 = st.into();
                c.3 = on;
            }
        }
    });
}

/// Each email goes in once per workspace (the same seen-list the Review push uses).
pub fn add_leads(ws: &str, leads: &[SenderLead]) -> PushResult {
    let re = regex::Regex::new(r"^[^@\s]+@[^@\s]+\.[^@\s]+$").expect("re");
    let mut out = PushResult::default();
    let mut batch = HashSet::new();
    crate::plays::destinations::mock_seen(ws, |seen| {
        for l in leads {
            let em = l.email.to_lowercase();
            if !re.is_match(&em) {
                out.skipped[2] += 1;
                continue;
            }
            if !batch.insert(em.clone()) {
                out.skipped[3] += 1;
                continue;
            }
            if !seen.insert(em.clone()) {
                out.skipped[1] += 1;
                continue;
            }
            out.added += 1;
            out.ids.insert(em.clone(), format!("lead-{em}"));
        }
    });
    out
}

pub fn received(ws: &str, lead: Option<&str>) -> Vec<ReceivedEmail> {
    with(|s| {
        s.inbox
            .get(ws)
            .into_iter()
            .flatten()
            .filter(|e| lead.is_none_or(|l| l.is_empty() || e.from == l.to_lowercase()))
            .cloned()
            .collect()
    })
}

pub fn reply(ws: &str, r: &Reply) -> String {
    with(|s| {
        let v = s.sent.entry(ws.into()).or_default();
        v.push(r.clone());
        format!("demo-reply-{}", v.len())
    })
}

pub fn pause_box(ws: &str, email: &str, on: bool) {
    with(|s| {
        let p = s.paused.entry(ws.into()).or_default();
        if on {
            p.insert(email.into());
        } else {
            p.remove(email);
        }
    });
}

pub fn set_limit(ws: &str, email: &str, limit: f64) {
    with(|s| {
        s.limits
            .entry(ws.into())
            .or_default()
            .insert(email.into(), limit);
    });
}
