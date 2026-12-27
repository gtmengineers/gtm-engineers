//! LinkedIn's views (the app's `lib/views/linkedin.ts`): the week's posts, results, trends, talking points, comments,
//! talks, a post's text, the Library's posts and engagers, and the post search tool.
use super::kit::*;
use crate::toolkit::js;
use serde_json::{Value, json};

pub const VIEWS: &[&str] = &[
    "linkedin.home",
    "linkedin.profile",
    "linkedin.week",
    "linkedin.results",
    "linkedin.trends",
    "linkedin.points",
    "linkedin.comments",
    "linkedin.talk",
];
pub const THINGS: &[&str] = &["linkedin.post"];
pub const LISTS: &[&str] = &["linkedin.libraryPosts", "linkedin.engagers"];
pub const TOOLS: &[&str] = &["linkedin.postSearch"];

/// A planned post whose day has gone by didn't go out (the demo's LinkedIn is signed out): "Held", never "Planned".
fn past_due(date: &Value, status: &Value, now_ms: f64) -> Value {
    let st = t(status);
    if st != "Planned" && st != "To approve" {
        return status.clone();
    }
    let year = chrono::DateTime::from_timestamp_millis(now_ms as i64)
        .map_or(1970, |d| chrono::Datelike::year(&d));
    let at = js::parse_date(&format!("{}, {year} 23:59", t(date))).unwrap_or(f64::NAN);
    if at < now_ms {
        json!("Held")
    } else {
        status.clone()
    }
}
/// `[...xs]`: a list, or a throw when there's nothing to spread.
fn spread(v: &Value) -> Result<&[Value], Crash> {
    match v {
        Value::Array(a) => Ok(a),
        _ => Err(Crash("xs is not iterable".into())),
    }
}
fn week(f: &Fx) -> Vec<Value> {
    let who = f.v("WHO_NAME");
    f.a("WEEK")
        .iter()
        .map(|p| {
            let w = g(who, &t(g(p, "who")));
            let mut m = with(p, vec![]);
            if let Some(m) = m.as_object_mut() {
                if w.is_null() {
                    m.shift_remove("whoName");
                } else {
                    m.insert("whoName".into(), w.clone());
                }
            }
            m
        })
        .collect()
}
/// The demo posts' texts by id.
fn post_text(f: &Fx, id: &str) -> Value {
    match id {
        "soc2" => f.v("SOC2_POST").clone(),
        "soc2-tofix" => f.v("SOC2_TOFIX").clone(),
        "carousel" => f.v("CAROUSEL_POST").clone(),
        "marcus" => f.v("MARCUS_POST").clone(),
        "poll" => {
            json!("Quick one for legal and ops folks: how far ahead do you start a renewal review?")
        }
        "page" => json!(
            "Brightwell Legal had missed three renewals in a year. Three months after moving their contracts to Fernway: zero.\n\nTheir ops lead on what changed 👇 fernway.io/customers/brightwell"
        ),
        _ => Value::Null,
    }
}

pub fn build(f: &Fx, tk: &Tk, kind: Kind, id: &str, arg: &Value) -> Option<Out> {
    let out = match (kind, id) {
        (Kind::Views, "linkedin.home") => Ok(media_home(tk, f.a("WORK"))),
        (Kind::Views, "linkedin.profile") => Ok(media_profile(tk, f, "linkedin")),
        (Kind::Views, "linkedin.week") => {
            let rows = week(f);
            let st = |s: &str| count(&rows, |r| is(g(r, "status"), s));
            let next = find(&rows, |r| {
                let s = g(r, "status");
                !(is(s, "Held") || is(s, "Didn't write"))
            });
            let next_when = if next.is_null() {
                Value::Null
            } else {
                json!(format!(
                    "{} {}, {}",
                    t(g(next, "day")),
                    t(g(next, "date")),
                    t(g(next, "time"))
                ))
            };
            let days: Vec<Value> = f
                .a("DAYS")
                .iter()
                .map(|d| {
                    json!([
                        a(d).first().cloned().unwrap_or(Value::Null),
                        a(d).get(1).cloned().unwrap_or(Value::Null)
                    ])
                })
                .collect();
            Ok(tk.page(
                json!({
                    "total": rows.len(), "toApprove": st("To approve"), "held": st("Held"), "youPost": st("You post this"),
                    "nextWhen": next_when, "days": days, "planIds": ["p1", "p3", "p5", "p6"],
                }),
                rows,
            ))
        }
        (Kind::Views, "linkedin.results") => (|| {
            let r = f.v("RESULTS");
            let posts = spread(p(r, "posts")?)?;
            let (imp, fol) = (spread(p(r, "impressions")?)?, spread(p(r, "followers")?)?);
            let mut sorted = posts.to_vec();
            sorted.sort_by(|a, b| {
                let d = n(g(b, "impressions")) - n(g(a, "impressions"));
                d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
            });
            let last = |xs: &[Value], k: usize| n(from_end(xs, k));
            let len1 = posts.len().max(1) as f64;
            let mut s = serde_json::Map::new();
            put(&mut s, "weeks", g(r, "weeks").clone());
            put(&mut s, "impressions", Value::Array(imp.to_vec()));
            put(&mut s, "followers", Value::Array(fol.to_vec()));
            if let Some(v) = def(from_end(imp, 1)) {
                put(&mut s, "impressionsNow", v);
            }
            put(
                &mut s,
                "impressionsChange",
                jn(js::round(
                    ((last(imp, 1) - last(imp, 2)) / last(imp, 2)) * 100.0,
                )),
            );
            if let Some(v) = def(from_end(fol, 1)) {
                put(&mut s, "followersNow", v);
            }
            put(&mut s, "followersNew", jn(last(fol, 1) - last(fol, 2)));
            put(&mut s, "posted", json!(posts.len()));
            put(
                &mut s,
                "impressionsTotal",
                jn(sum(posts, |x| n(g(x, "impressions")))),
            );
            put(
                &mut s,
                "commentsTotal",
                jn(sum(posts, |x| n(g(x, "comments")))),
            );
            put(
                &mut s,
                "reactionsPerPost",
                jn(js::round(sum(posts, |x| n(g(x, "reactions"))) / len1)),
            );
            put(
                &mut s,
                "commentsPerPost",
                jn(js::round(sum(posts, |x| n(g(x, "comments"))) / len1)),
            );
            put(
                &mut s,
                "best",
                sorted.first().map_or(Value::Null, |b| g(b, "t").clone()),
            );
            put(&mut s, "profileViews", json!(212));
            Ok(tk.page(Value::Object(s), posts.to_vec()))
        })(),
        (Kind::Views, "linkedin.trends") => {
            let tr = f.a("TRENDS");
            Ok(tk.page(json!({ "total": tr.len(), "topics": distinct(tr.iter().map(|x| g(x, "topic").clone())) }), tr.to_vec()))
        }
        (Kind::Views, "linkedin.points") => Ok(tk.page(
            json!({ "total": f.a("POINTS").len() }),
            f.a("POINTS").to_vec(),
        )),
        (Kind::Views, "linkedin.comments") => {
            let (picks, replies) = (f.a("PICKS"), f.a("REPLIES"));
            let tagged = |k: &str, x: &Value| {
                let mut m = serde_json::Map::new();
                m.insert("kind".into(), json!(k));
                if let Value::Object(o) = x {
                    for (a, b) in o {
                        m.insert(a.clone(), b.clone());
                    }
                }
                Value::Object(m)
            };
            let rows = picks
                .iter()
                .map(|x| tagged("pick", x))
                .chain(replies.iter().map(|x| tagged("reply", x)))
                .collect();
            Ok(tk.page(json!({ "picks": picks.len(), "replies": replies.len(), "total": picks.len() + replies.len() }), rows))
        }
        (Kind::Views, "linkedin.talk") => {
            let tp = f.a("TALK_POSTS");
            Ok(tk.page(
                json!({ "total": tp.len(), "on": count(tp, |x| truthy(g(x, "on"))) }),
                tp.to_vec(),
            ))
        }
        (Kind::Things, "linkedin.post") => {
            let id = t(arg);
            let own = g(f.v("POST_TEXT"), &id);
            let text = if own.is_null() {
                post_text(f, &id)
            } else {
                own.clone()
            };
            Ok(tk.page(
                json!({ "text": if text.is_null() { json!("") } else { text } }),
                vec![],
            ))
        }
        (Kind::Lists, "linkedin.libraryPosts") => (|| {
            let who = f.v("WHO_NAME");
            let mut list: Vec<Value> = f
                .a("WEEK")
                .iter()
                .map(|x| {
                    json!({
                        "title": g(x, "title"), "who": g(who, &t(g(x, "who"))),
                        "when": format!("{} {}, {}", t(g(x, "day")), t(g(x, "date")), t(g(x, "time"))),
                        "status": past_due(g(x, "date"), g(x, "status"), tk.now_ms),
                    })
                })
                .collect();
            for x in a(p(f.v("RESULTS"), "posts")?) {
                list.push(json!({ "title": g(x, "t"), "who": "Sarah", "when": g(x, "d"), "status": "Posted" }));
            }
            Ok(table_page(
                tk,
                "LinkedIn posts",
                ["post", "posts"],
                vec![
                    col("title", "Post", "text", 320, false),
                    col("who", "Posts as", "person", 140, false),
                    col("when", "When", "text", 150, false),
                    col("status", "Status", "pick", 130, false),
                ],
                &list,
            ))
        })(),
        (Kind::Lists, "linkedin.engagers") => {
            let people = [
                ["Nina Raman", "GC", "Lumen Pay", "Commented"],
                ["Tom Becker", "Legal ops lead", "Northwind", "Liked"],
                ["Jen Walsh", "Procurement director", "Acme Cloud", "Liked"],
                [
                    "Chris Taylor",
                    "CLM consultant",
                    "Taylor Advisory",
                    "Reposted",
                ],
                ["Lauren Price", "Deputy GC", "Harbor Health", "Commented"],
                ["David Morales", "COO", "Brightline Agency", "Liked"],
            ];
            let list: Vec<Value> = people
                .iter()
                .map(|[a, b, c, d]| json!({ "person": a, "title": b, "company": c, "did": d }))
                .collect();
            Ok(table_page_of(
                tk,
                "Engagers: Our SOC 2 report is out",
                ["person", "people"],
                vec![
                    col("person", "Person", "person", 170, false),
                    col("title", "Title", "text", 230, false),
                    col("company", "Company", "text", 170, false),
                    col("did", "Engaged", "pick", 110, false),
                ],
                &list,
                88,
            ))
        }
        (Kind::Actions, "linkedin.postSearch") => {
            let list: Vec<Value> = f
                .a("TRENDS")
                .iter()
                .map(|x| json!({ "author": g(x, "who"), "post": g(x, "snippet"), "reactions": g(x, "reactions"), "age": g(x, "age") }))
                .collect();
            Ok(table_page(
                tk,
                &format!("Posts on {}", t(g(arg, "topic"))),
                ["post", "posts"],
                vec![
                    col("author", "Author", "person", 160, false),
                    col("post", "Post", "text", 380, false),
                    col("reactions", "Reactions", "number", 100, true),
                    col("age", "Posted", "text", 90, false),
                ],
                &list,
            ))
        }
        _ => return None,
    };
    Some(out)
}
