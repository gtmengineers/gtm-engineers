//! Proactive suggestions' buttons (`gtm_areas::b::suggest`): Done, Not now, Undo, Spend (a paid card, after a yes to
//! its price), turn a kind off (or keep it after the nudge), quiet hours, the morning brief's time, and look now. Looking is free (database reads only), so it never asks.
//! The agents' messages (`suggest_deliver`, `suggest_learn`): mark them shown or notified, answer one (Not now,
//! Already done, Not useful, Wrong), What I watch (set, preview), steer in plain words, the global controls, pause today.
use super::{AR, Cx, bad, g, sv};
use gtm_areas::b::suggest as S;
use gtm_areas::b::suggest_learn as L;
use gtm_core::i18n::{render, tr};
use serde_json::{Value, json};

pub const NAMES: &[&str] = &[
    "chief.suggestionDone",
    "chief.suggestionHide",
    "chief.suggestionUndo",
    "chief.suggestionSpend",
    "chief.suggestionsMute",
    "chief.suggestionsQuiet",
    "chief.suggestionsBrief",
    "chief.suggestionsRun",
    "chief.suggestionsKeep",
    "chief.inboxSeen",
    "chief.suggestionAnswer",
    "chief.watcherSet",
    "chief.watcherPreview",
    "chief.steer",
    "chief.suggestionPrefsSet",
    "chief.pauseToday",
];

fn hour(lang: &str, v: &Value) -> Result<Option<i16>, super::AErr> {
    match v {
        Value::Null => Ok(None),
        Value::Number(n) => n
            .as_i64()
            .filter(|h| (0..=23).contains(h))
            .map(|h| Some(h as i16))
            .ok_or_else(|| bad(tr(lang, "Pick a start and an end hour", &[]))),
        _ => Err(bad(tr(lang, "Pick a start and an end hour", &[]))),
    }
}

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    let (db, co, who) = (cx.db(), cx.co(), cx.who());
    let id = sv(g(b, "id"));
    let lang = cx.lang();
    match name {
        "chief.suggestionDone" => match S::done(db, co, &id, &who).await? {
            S::Next::Open(o, said) => {
                Ok(json!({ "ok": true, "open": o, "said": render(lang, &said) }))
            }
            S::Next::Run { action, args, said } => {
                // A free action, run as the person who clicked (their role decides, as for a click).
                let out = super::run_as_click(cx, &action, &args, "work").await?;
                S::mark_done(db, co, &id, &who).await?;
                let mut r = json!({ "ok": true, "said": render(lang, &said) });
                if let Some(j) = g(&out, "jobId").as_str() {
                    r["jobId"] = json!(j);
                }
                Ok(r)
            }
        },
        "chief.suggestionHide" => {
            S::hide(db, co, &id, &who, chrono::Utc::now()).await?;
            Ok(json!({ "ok": true, "said": tr(lang, "Hidden for today", &[]) }))
        }
        "chief.suggestionUndo" => {
            S::undo(db, co, &id).await?;
            Ok(json!({ "ok": true }))
        }
        "chief.suggestionSpend" => {
            let cents = g(b, "cents")
                .as_i64()
                .or_else(|| g(b, "cents").as_f64().map(|x| x.round() as i64))
                .ok_or_else(|| bad(tr(lang, "Say yes to the price shown", &[])))?;
            let (job, said) = S::spend(db, co, cx.user_id(), &who, &id, cents).await?;
            let mut r = json!({ "ok": true, "said": render(lang, &said) });
            if let Some(j) = job {
                r["jobId"] = json!(j);
            }
            Ok(r)
        }
        "chief.suggestionsMute" => {
            let kind = sv(g(b, "kind"));
            let on = g(b, "on").as_bool() != Some(false);
            let muted = S::mute(db, co, &kind, on).await?;
            Ok(json!({ "ok": true, "muted": muted }))
        }
        "chief.suggestionsQuiet" => {
            S::quiet(db, co, hour(lang, g(b, "from"))?, hour(lang, g(b, "to"))?).await?;
            Ok(json!({ "ok": true }))
        }
        "chief.suggestionsBrief" => {
            // Settings › Notifications: "HH:MM" (the company's time) or "off".
            let at = sv(g(b, "at"));
            if !gtm_areas::b::suggest_prefs::brief_ok(at.trim()) {
                return Err(bad(tr(lang, "Pick a time for the morning brief", &[])));
            }
            let at = gtm_areas::b::suggest_prefs::set_brief(db, co, at.trim()).await?;
            Ok(json!({ "ok": true, "briefAt": at }))
        }
        // "Stop suggesting this?" → Keep: don't ask again until it's hidden 3 more times.
        "chief.suggestionsKeep" => {
            let kind = sv(g(b, "kind"));
            if !S::KINDS.contains(&kind.as_str()) {
                return Err(bad(tr(lang, "No suggestions of that kind", &[])));
            }
            gtm_areas::b::coworker::keep(db, co, &kind).await?;
            Ok(json!({ "ok": true }))
        }
        "chief.inboxSeen" => {
            gtm_areas::b::suggest_deliver::seen(db, co, g(b, "ids"), g(b, "notified")).await?;
            Ok(json!({ "ok": true }))
        }
        "chief.suggestionAnswer" => {
            let answer = sv(g(b, "answer"));
            let note = g(b, "note").as_str();
            let a = L::answer(db, co, &id, &answer, note, &who, chrono::Utc::now()).await?;
            let mut r = json!({ "ok": true, "said": render(lang, &a.said) });
            if let Some(u) = a.until {
                r["until"] = json!(gtm_areas::b::iso(u));
            }
            Ok(r)
        }
        "chief.watcherSet" => {
            let kind = sv(g(b, "kind"));
            let threshold = match g(b, "threshold") {
                Value::Null => None,
                v => Some(
                    v.as_f64()
                        .ok_or_else(|| bad(tr(lang, "Pick a number", &[])))?,
                ),
            };
            L::watcher_set(
                db,
                co,
                &kind,
                g(b, "on").as_bool(),
                g(b, "lane").as_str(),
                threshold,
            )
            .await?;
            Ok(json!({ "ok": true }))
        }
        "chief.watcherPreview" => {
            let kind = sv(g(b, "kind"));
            let (count, samples) = L::preview(
                db,
                co,
                &kind,
                g(b, "threshold").as_f64(),
                chrono::Utc::now(),
            )
            .await?;
            let samples: Vec<Value> = samples
                .into_iter()
                .map(|(at, line)| json!({ "at": gtm_areas::b::iso(at), "line": line }))
                .collect();
            Ok(json!({ "count": count, "samples": samples }))
        }
        "chief.steer" => {
            let text = sv(g(b, "text"));
            let ai = gtm_areas::b::suggest_deliver::live_writer(db, co, "auto")
                .await
                .map(|w| w.ai);
            let (said, changed) = L::steer(db, co, &text, ai, chrono::Utc::now()).await?;
            let changed: Vec<Value> = changed
                .into_iter()
                .map(|c| match c.kind {
                    Some(k) => json!({ "kind": k, "what": tr(lang, &c.what, &[]) }),
                    None => json!({ "what": tr(lang, &c.what, &[]) }),
                })
                .collect();
            Ok(json!({ "ok": true, "said": render(lang, &said), "changed": changed }))
        }
        "chief.suggestionPrefsSet" => {
            L::prefs_set(db, co, b).await?;
            Ok(json!({ "ok": true }))
        }
        "chief.pauseToday" => {
            let until = L::pause_today(db, co, chrono::Utc::now()).await?;
            Ok(json!({ "until": gtm_areas::b::iso(until) }))
        }
        "chief.suggestionsRun" => {
            let p = S::run(db, co, chrono::Utc::now()).await?;
            Ok(json!({ "ok": true, "posted": p.posted, "folded": p.folded, "expired": p.expired }))
        }
        _ => Err(bad(tr(lang, "{name} isn't wired yet", &[("name", name)]))),
    }
}
