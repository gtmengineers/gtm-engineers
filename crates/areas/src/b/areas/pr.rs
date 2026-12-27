//! PR & Media's views (the app's `lib/views/pr.ts`): story ideas (less the dismissed ones), journalists, pitches,
//! coverage, a journalist's page, the Library's press list and the news tool.
use super::kit::*;
use serde_json::{Value, json};

pub const VIEWS: &[&str] = &[
    "pr.home",
    "pr.profile",
    "pr.ideas",
    "pr.journalists",
    "pr.pitches",
    "pr.coverage",
    "pr.find",
    "pr.pitch",
    "pr.spokes",
];
pub const THINGS: &[&str] = &["pr.journalist"];
pub const LISTS: &[&str] = &["pr.legalPress"];
pub const TOOLS: &[&str] = &["pr.tool.news"];

/// The pitch's opening line for a journalist (null when none).
fn opening<'a>(f: &'a Fx, j: &Value) -> &'a Value {
    let id = g(j, "id");
    find(a(g(f.v("PITCH"), "openings")), |o| {
        crate::toolkit::js::strict_eq(g(o, "jid"), id)
    })
}
/// Coverage that came from a pitch to this journalist.
fn coverage_of(f: &Fx, j: &Value) -> Result<Vec<Value>, Crash> {
    let who = format!("({})", t(g(j, "name")));
    let mut out = vec![];
    for c in f.a("COVERAGE") {
        if text(g(c, "pitch"), "includes")?.contains(&who) {
            out.push(c.clone());
        }
    }
    Ok(out)
}
fn email_text(j: &Value) -> &'static str {
    match g(j, "email").as_str() {
        Some("found") => "found",
        Some("none") => "none found · not charged",
        _ => "not looked up · $0.01 to find",
    }
}
/// A journalist's card: the journalist and four facts.
fn card(f: &Fx, j: &Value) -> Result<Value, Crash> {
    let o = opening(f, j);
    let w = coverage_of(f, j)?.into_iter().next();
    let pitched = if !o.is_null() {
        if truthy(g(o, "approved")) {
            "EU AI Act · opening approved".to_owned()
        } else {
            "EU AI Act · needs your look".to_owned()
        }
    } else if truthy(g(j, "cool")) {
        format!("cool-down until {}", t(g(j, "cool")))
    } else {
        "not yet".to_owned()
    };
    let mut facts = vec![
        json!({ "label": "Latest", "text": format!("{} · {}", t(g(j, "latest")), t(g(j, "latestDate"))) }),
        json!({ "label": "Email", "text": email_text(j) }),
        json!({ "label": "Pitched", "text": pitched }),
    ];
    if let Some(w) = w {
        facts.push(json!({ "label": "Coverage", "text": format!("{} · {}", t(g(&w, "outlet")), t(g(&w, "date"))) }));
    }
    Ok(with(j, vec![("facts", Value::Array(facts))]))
}

pub fn build(f: &Fx, tk: &Tk, kind: Kind, id: &str, arg: &Value) -> Option<Out> {
    let ideas = f.a("IDEAS");
    let journalists = f.a("JOURNALISTS");
    let pitches = f.a("PITCHES");
    let coverage = f.a("COVERAGE");
    let dismissed = a(f.v("DISMISSED"));
    let is_dismissed = |i: &Value| includes(dismissed, g(i, "id"));
    let out: Result<Value, Crash> = match (kind, id) {
        (Kind::Views, "pr.home") => Ok(media_home(tk, f.a("WORK"))),
        (Kind::Views, "pr.profile") => Ok(media_profile(tk, f, "pr")),
        (Kind::Views, "pr.ideas") => {
            let shown: Vec<&Value> = ideas.iter().filter(|i| !is_dismissed(i)).collect();
            let freshest = shown.first().map_or(Value::Null, |i| g(i, "fresh").clone());
            Ok(tk.page(
                json!({
                    "total": ideas.len(), "shown": shown.len(), "freshest": freshest,
                    "outlets": distinct(shown.iter().map(|i| g(i, "outlet").clone())).len(),
                    "topics": "contract AI, legal ops, procurement", "findPrice": "$0.01",
                }),
                ideas
                    .iter()
                    .map(|i| with(i, vec![("dismissed", json!(is_dismissed(i)))]))
                    .collect(),
            ))
        }
        (Kind::Views, "pr.journalists") => (|| {
            let mut rows = vec![];
            for j in journalists {
                rows.push(card(f, j)?);
            }
            let mut following = 0;
            for j in &rows {
                p(g(j, "lists"), "length")?;
                following += usize::from(!a(g(j, "lists")).is_empty());
            }
            Ok(tk.page(
                json!({
                    "total": rows.len(), "emails": count(&rows, |j| is(g(j, "email"), "found")),
                    "inPitch": count(&rows, |j| !opening(f, j).is_null()), "following": following,
                    "findPrice": "$0.03", "emailPrice": "$0.01 a found email",
                }),
                rows,
            ))
        })(),
        (Kind::Views, "pr.pitches") => {
            let sent: Vec<&Value> = pitches
                .iter()
                .filter(|x| !is(g(x, "sent"), "Not sent"))
                .collect();
            let draft = find(pitches, |x| is(g(x, "sent"), "Not sent"));
            let tot = |k: &str| jn(sent.iter().fold(0.0, |s, x| s + n(g(x, k))));
            Ok(tk.page(
                json!({
                    "total": pitches.len(), "sent": sent.len(), "to": tot("n"), "opened": tot("opened"), "replied": tot("replied"),
                    "waiting": if draft.is_null() { 0 } else { 1 },
                    "draftTitle": if draft.is_null() { Value::Null } else { or(g(draft, "title"), &NULL).clone() },
                }),
                pitches.to_vec(),
            ))
        }
        (Kind::Views, "pr.coverage") => {
            let articles = count(coverage, |c| is(g(c, "kind"), "Article"));
            let first = |k: &str| coverage.first().map_or(Value::Null, |c| g(c, k).clone());
            let or_blank = |v: Value| if v.is_null() { json!("") } else { v };
            Ok(tk.page(
                json!({
                    "total": coverage.len(), "articles": articles, "podcasts": coverage.len() - articles,
                    "latestOutlet": or_blank(first("outlet")), "latestDate": or_blank(first("date")), "checkPrice": "$0.02",
                }),
                coverage.to_vec(),
            ))
        }
        (Kind::Views, "pr.find") => Ok(tk.page(
            obj(vec![
                ("ideas", def(f.v("IDEAS"))),
                ("journalists", def(f.v("JOURNALISTS"))),
                ("more", def(f.v("MORE_JOURNALISTS"))),
                ("podcasts", def(f.v("PODCASTS"))),
                ("lists", def(f.v("LISTS"))),
                ("coverage", def(f.v("COVERAGE"))),
            ]),
            vec![],
        )),
        (Kind::Views, "pr.pitch") => {
            let pitch = f.v("PITCH");
            Ok(tk.page(
                obj(vec![
                    ("subject", def(g(pitch, "subject"))),
                    ("body", def(g(pitch, "body"))),
                    ("openings", def(g(pitch, "openings"))),
                    ("journalists", def(f.v("JOURNALISTS"))),
                    ("pitches", def(f.v("PITCHES"))),
                    ("guest", def(f.v("GUEST"))),
                    ("spokes", Some(Value::Array(f.a("SPOKES").to_vec()))),
                ]),
                vec![],
            ))
        }
        (Kind::Views, "pr.spokes") => Ok(tk.page(
            json!({ "count": f.a("SPOKES").len() }),
            f.a("SPOKES").to_vec(),
        )),
        // No such journalist and none to fall back on: the app crashes; we answer 404.
        (Kind::Things, "pr.journalist")
            if find(journalists, |x| is(g(x, "id"), &t(arg))).is_null()
                && journalists.is_empty() =>
        {
            return Some(Err(Fail::NotFound("That journalist isn't in PR".into())));
        }
        (Kind::Things, "pr.journalist") => (|| {
            let id = t(arg);
            let j = find(journalists, |x| is(g(x, "id"), &id));
            let j = if j.is_null() { at(journalists, 0) } else { j };
            let o = opening(f, j);
            let mut list = vec![];
            if !o.is_null() {
                let first = p(at(pitches, 0), "title")?;
                list.push(json!({ "id": "pc1", "title": first, "sent": "Not sent", "status": if truthy(g(o, "approved")) { "Opening approved" } else { "Needs your look" } }));
            }
            for x in pitches.iter().skip(1) {
                if includes(a(p(j, "lists")?), g(x, "list")) {
                    list.push(json!({ "id": g(x, "id"), "title": g(x, "title"), "sent": g(x, "sent"), "status": g(x, "next") }));
                }
            }
            let email = match p(j, "email")?.as_str() {
                Some("found") => {
                    let first = text(g(j, "name"), "split")?
                        .split(' ')
                        .next()
                        .unwrap_or("")
                        .to_lowercase();
                    let outlet: String = text(g(j, "outlet"), "toLowerCase")?
                        .to_lowercase()
                        .chars()
                        .filter(char::is_ascii_lowercase)
                        .collect();
                    format!("{first}@{outlet}.com")
                }
                Some("none") => "none found · not charged".into(),
                _ => "not looked up · $0.01 to find".into(),
            };
            Ok(tk.page(
                json!({
                    "journalist": j, "email": email, "opening": o,
                    "articles": [
                        { "id": "a1", "t": g(j, "latest"), "date": g(j, "latestDate") },
                        { "id": "a2", "t": "How small legal teams buy software now", "date": "Nov 19" },
                        { "id": "a3", "t": "The year contract AI got a budget line", "date": "Nov 4" },
                    ],
                    "pitches": list, "coverage": coverage_of(f, j)?,
                }),
                vec![],
            ))
        })(),
        (Kind::Lists, "pr.legalPress") => {
            let list: Vec<Value> = journalists
                .iter()
                .map(|j| json!({ "name": g(j, "name"), "outlet": g(j, "outlet"), "beat": g(j, "beat"), "latest": g(j, "latest"), "email": if is(g(j, "email"), "found") { "Found" } else { "None" } }))
                .collect();
            Ok(table_page(
                tk,
                "Legal tech press",
                ["journalist", "journalists"],
                vec![
                    col("name", "Journalist", "person", 170, false),
                    col("outlet", "Outlet", "text", 160, false),
                    col("beat", "Beat", "text", 200, false),
                    col("latest", "Latest article", "text", 300, false),
                    col("email", "Email", "pick", 100, false),
                ],
                &list,
            ))
        }
        (Kind::Actions, "pr.tool.news") => (|| {
            let list: Vec<Value> = ideas.iter().map(|i| json!({ "title": g(i, "headline"), "outlet": g(i, "outlet"), "fresh": g(i, "fresh") })).collect();
            Ok(table_page(
                tk,
                &format!("News · {}", t(p(arg, "q")?)),
                ["article", "articles"],
                vec![
                    col("title", "Headline", "text", 360, false),
                    col("outlet", "Outlet", "text", 150, false),
                    col("fresh", "When", "text", 90, false),
                ],
                &list,
            ))
        })(),
        _ => return None,
    };
    Some(out.map_err(Fail::from))
}
