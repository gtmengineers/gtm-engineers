//! The influencer finder (the app's `lib/influencers.ts`): launches like yours → who quoted and reposted them →
//! today's price asks (email first, DMs on a ramp) → their prices → who to pay within the budget. Launches and people
//! are `Value`s in the app's shapes (`Launch`, `Booster`, `Outreach`).
use super::{days_between, jmax, jmin, n, obj, s, seeded, tru};
use crate::toolkit::js;
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::collections::HashMap;

/// X post links pasted by the person → launches `{ key, url, title, source: "yours" }` (the post id is the key; a
/// repeated id keeps its first place and its last link).
pub fn launch_links(text: &str) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for m in rx!(
        r"https?:\/\/(?:www\.|mobile\.)?(?:x|twitter)\.com\/([A-Za-z0-9_]{1,15})\/status(?:es)?\/(\d{6,25})",
        "g"
    )
    .captures_iter(text)
    {
        let l = json!({
            "key": &m[2],
            "url": format!("https://x.com/{}/status/{}", &m[1], &m[2]),
            "title": format!("@{}'s launch", &m[1]),
            "source": "yours",
        });
        match out.iter_mut().find(|x| x["key"] == m[2]) {
            Some(was) => *was = l,
            None => out.push(l),
        }
    }
    out
}

const MAKERS: [&str; 22] = [
    "Plainform",
    "Ledgerly",
    "Shiftboard",
    "Quillstack",
    "Northpass",
    "Tallyho",
    "Briefcase",
    "Relaywork",
    "Ordinal",
    "Patchbay",
    "Keelson",
    "Trellis",
    "Loomwise",
    "Fieldnote",
    "Copperline",
    "Sundial",
    "Waypost",
    "Harborly",
    "Mintlane",
    "Gridstone",
    "Larkspur",
    "Kitebase",
];
const FIRST: [&str; 24] = [
    "Maya", "Jordan", "Priya", "Sam", "Elena", "Marcus", "Dana", "Theo", "Aisha", "Lucas", "Nora",
    "Omar", "Grace", "Ben", "Ivy", "Caleb", "Zoe", "Leo", "Hana", "Rafael", "Chloe", "Diego",
    "Tara", "Nate",
];
const LAST: [&str; 18] = [
    "Chen",
    "Brooks",
    "Patel",
    "Rivera",
    "Kim",
    "Okafor",
    "Lindqvist",
    "Hart",
    "Nguyen",
    "Silva",
    "Moreau",
    "Walsh",
    "Ito",
    "Reyes",
    "Shah",
    "Cole",
    "Bauer",
    "Ford",
];
const BIOS: [&str; 10] = [
    "Building in public. Ex-PM.",
    "Founder · writing about B2B growth",
    "Ops nerd. Tools I actually use.",
    "Indie hacker · 3 exits",
    "Product videos and launch teardowns",
    "SaaS marketing, weekly threads",
    "Dev tools · open source",
    "Angel investor · seed stage B2B",
    "No-code builder, ops automations",
    "RevOps · what works in pipeline",
];
/// `xs[Math.floor(r * xs.length)]`.
fn pick<'a>(xs: &[&'a str], r: f64) -> &'a str {
    xs.get((r * xs.len() as f64).floor() as usize)
        .copied()
        .unwrap_or("")
}

/// Launches like yours from the launch-video directory (recorded sample while reads are off); `n` at most 22.
pub fn sample_launches(offer: &str, count: usize) -> Vec<Value> {
    let mut r = seeded(&format!("launches:{offer}"));
    MAKERS
        .iter()
        .take(count)
        .enumerate()
        .map(|(i, m)| {
            let id = js::num_str(1_800_000_000_000_000_000. + i as f64 * 7919.);
            let kind = ["launch video", "public launch", "v2 launch", "launch day"][i % 4];
            json!({
                "key": format!("t{id}"),
                "url": format!("https://x.com/{}/status/{id}", m.to_lowercase()),
                "title": format!("{m}: {kind}"),
                "source": "picked",
                "views": js::jnum(js::round(100_000. + r() * 1_900_000.)),
                "test": true,
            })
        })
        .collect()
}

/// Who quoted and reposted each launch, deduped (recorded sample): about 55 a launch, most followed first.
pub fn sample_people(launches: &[Value], key: &str) -> Vec<Value> {
    let mut r = seeded(&format!("people:{key}"));
    let mut people: Vec<Value> = vec![];
    let mut at: HashMap<String, usize> = HashMap::new();
    for l in launches {
        let lk = l["key"].clone();
        let count = 40. + (r() * 30.).floor();
        let mut i = 0.;
        while i < count {
            i += 1.;
            let f = pick(&FIRST, r());
            let la = pick(&LAST, r());
            let mut handle = format!("{f}{la}").to_lowercase();
            if r() < 0.4 {
                handle.push('_');
                handle.push_str(pick(&["builds", "ops", "growth", "ships", "hq"], r()));
            }
            let quoted = r() < 0.45;
            if let Some(&w) = at.get(&handle) {
                let was = &mut people[w];
                if let Some(ls) = was["launches"].as_array_mut()
                    && !ls.contains(&lk)
                {
                    ls.push(lk.clone());
                }
                if (was["how"] == "quoted") != quoted {
                    was["how"] = json!("both");
                }
                continue;
            }
            // About half list an email (own draw: the people stay the same).
            let e = seeded(&format!("email:{handle}"))();
            let followers = js::round((6.5 + r() * 5.2).exp());
            let bio = pick(&BIOS, r());
            let email = (e < 0.55).then(|| {
                let domain = if e < 0.3 {
                    format!("{}.co", la.to_lowercase())
                } else {
                    "gmail.com".to_owned()
                };
                json!(format!("{}@{domain}", f.to_lowercase()))
            });
            at.insert(handle.clone(), people.len());
            people.push(obj(vec![
                ("key", s(handle.clone())),
                ("name", s(format!("{f} {la}"))),
                ("handle", s(handle)),
                ("followers", n(followers)),
                ("bio", s(bio)),
                ("launches", Some(json!([lk]))),
                ("how", s(if quoted { "quoted" } else { "reposted" })),
                ("state", s("new")),
                ("test", Some(json!(true))),
                ("email", email),
            ]));
        }
    }
    people.sort_by(|a, b| cmp_num(num(b, "followers") - num(a, "followers")));
    people
}

fn num(p: &Value, k: &str) -> f64 {
    p[k].as_f64().unwrap_or(f64::NAN)
}
fn launches_of(p: &Value) -> f64 {
    p["launches"]
        .as_array()
        .map_or(f64::NAN, |a| a.len() as f64)
}
/// A JavaScript comparator's number as an order (NaN reads as equal).
fn cmp_num(d: f64) -> Ordering {
    d.partial_cmp(&0.).unwrap_or(Ordering::Equal)
}
/// `a || b` for comparator numbers.
fn or(a: f64, b: impl FnOnce() -> f64) -> f64 {
    if tru(a) { a } else { b() }
}
fn truthy(p: &Value, k: &str) -> bool {
    js::truthy(&p[k])
}
fn state(p: &Value) -> &str {
    p["state"].as_str().unwrap_or("")
}

/// The order they're asked in, as the app's comparator number: more launches like yours first, then reach.
pub fn ask_order(a: &Value, b: &Value) -> f64 {
    or(launches_of(b) - launches_of(a), || {
        num(b, "followers") - num(a, "followers")
    })
}

/// "Founder name" → "Founder" (`name.split(" ")[0]`).
fn first_name(p: &Value) -> String {
    js::tpl(&p["name"])
        .split(' ')
        .next()
        .unwrap_or("")
        .to_owned()
}
/// `o`: `{ company, offer, by?, link? }`.
fn launch_when(o: &Value) -> String {
    match o["by"].as_str().filter(|b| !b.is_empty()) {
        Some(b) => format!(" on {b}"),
        None => " soon".to_owned(),
    }
}
fn link_of(o: &Value) -> Option<&str> {
    o["link"].as_str().filter(|l| !l.is_empty())
}

/// The price ask the person sends from their own X account. `p`: `{ name }`; `o`: `{ company, offer, by?, link? }`.
pub fn ask_message(p: &Value, o: &Value) -> String {
    format!(
        "Hi {}, we're launching {}{}: {}. You shared a few launches like ours, so I wanted to ask: do you take paid quote posts? What's your price for a quote post, a post or a thread?{}",
        first_name(p),
        js::tpl(&o["company"]),
        launch_when(o),
        js::tpl(&o["offer"]),
        link_of(o).map_or(String::new(), |l| format!(
            " Reply here, or put it in this 30-second form: {l}"
        ))
    )
}

/// A typed reply's price: "$300", "300 for a quote", "250 per thread" → `{ price, format? }`.
pub fn read_price(text: &str) -> Option<Value> {
    let m = rx!(r"\$?\s?(\d[\d,]*(?:\.\d+)?)\s*(k\b)?", "i").captures(text)?;
    let price = dollars(&format!("{}{}", &m[1], m.get(2).map_or("", |x| x.as_str())))?;
    let format = if rx!(r"thread", "i").is_match(text) {
        Some("thread")
    } else if rx!(r"quote", "i").is_match(text) {
        Some("quote")
    } else if rx!(r"post|tweet", "i").is_match(text) {
        Some("post")
    } else {
        None
    };
    Some(obj(vec![
        ("price", n(price)),
        ("format", format.and_then(s)),
    ]))
}

/// A price typed by a person: "300", "$1,200", "1.5k". Commas only between thousands; $1 to $1,000,000; else None.
pub fn dollars(text: &str) -> Option<f64> {
    let t = rx!(r"[$\s]", "").replace_all(text, "").to_lowercase();
    let m = rx!(r"^(\d{1,3}(?:,\d{3})+|\d+)(\.\d{1,2})?(k)?$", "").captures(&t)?;
    let digits = format!(
        "{}{}",
        m[1].replace(',', ""),
        m.get(2).map_or("", |x| x.as_str())
    );
    let k = js::to_number(&json!(digits)) * if m.get(3).is_some() { 1000. } else { 1. };
    let v = js::round(k * 100.) / 100.;
    (v.is_finite() && (1. ..=1_000_000.).contains(&v)).then_some(v)
}

/// Cost per 1,000 followers (Infinity without a price or followers).
pub fn per_k(p: &Value) -> f64 {
    let (price, followers) = (num(p, "price"), num(p, "followers"));
    if tru(price) && tru(followers) {
        (price / followers) * 1000.
    } else {
        f64::INFINITY
    }
}

/// Who to pay within the budget: cheapest reach first, more launches boosted ahead at the same price; never over.
/// `{ keys, total, reach, line }`.
pub fn pick_within(people: &[Value], budget: f64) -> Value {
    let score = |p: &Value| per_k(p) / (1. + 0.25 * (launches_of(p) - 1.));
    let mut priced: Vec<&Value> = people
        .iter()
        .filter(|p| truthy(p, "price") && matches!(state(p), "price" | "picked"))
        .collect();
    priced.sort_by(|a, b| cmp_num(score(a) - score(b)));
    let mut keys: Vec<Value> = vec![];
    let (mut total, mut reach) = (0., 0.);
    for p in priced {
        let price = num(p, "price");
        if total + price <= budget {
            keys.push(p["key"].clone());
            total += price;
            reach += num(p, "followers");
        }
    }
    let line = if keys.is_empty() {
        "No one fits the budget yet".to_owned()
    } else {
        format!(
            "{} people for ${} of ${}: {} followers, ${} per 1,000",
            keys.len(),
            js::locale(total),
            js::locale(budget),
            js::locale(reach),
            js::to_fixed(total / reach * 1000., 2)
        )
    };
    json!({ "keys": keys, "total": js::jnum(total), "reach": js::jnum(reach), "line": line })
}

const GROUPS: [&str; 6] = ["asked", "price", "picked", "new", "no", "all"];
fn rank(st: &str) -> f64 {
    match st {
        "picked" => 0.,
        "price" => 1.,
        "asked" => 2.,
        "new" => 3.,
        "no" => 4.,
        _ => f64::NAN,
    }
}
/// One group of people for the page (300 at most) and the count of every group: `{ state, counts, rows }`.
pub fn finder_group(people: &[Value], want: Option<&str>) -> Value {
    let count = |g: &str| {
        if g == "all" {
            people.len()
        } else {
            people.iter().filter(|p| state(p) == g).count()
        }
    };
    let counts = json!({
        "asked": count("asked"), "price": count("price"), "picked": count("picked"),
        "new": count("new"), "no": count("no"), "all": people.len(),
    });
    let st = match want {
        Some(w) if GROUPS.contains(&w) && count(w) > 0 => w,
        _ => GROUPS
            .iter()
            .copied()
            .find(|k| count(k) > 0)
            .unwrap_or("all"),
    };
    let mut rows: Vec<Value> = people
        .iter()
        .filter(|p| st == "all" || state(p) == st)
        .cloned()
        .collect();
    rows.sort_by(|a, b| {
        cmp_num(or(rank(state(a)) - rank(state(b)), || {
            or(launches_of(b) - launches_of(a), || {
                num(b, "followers") - num(a, "followers")
            })
        }))
    });
    rows.truncate(300);
    json!({ "state": st, "counts": counts, "rows": rows })
}

/// The finder's numbers: `{ launches, people, asked, prices, picked, spent, budget, test }`.
pub fn finder_summary(launches: &[Value], people: &[Value], budget: f64) -> Value {
    let picked: Vec<&Value> = people.iter().filter(|p| state(p) == "picked").collect();
    let asked = people
        .iter()
        .filter(|p| {
            matches!(state(p), "asked" | "price" | "picked")
                || (state(p) == "no" && truthy(p, "askedOn"))
        })
        .count();
    let spent = picked
        .iter()
        .fold(0., |a, p| a + p["price"].as_f64().unwrap_or(0.));
    json!({
        "launches": launches.len(),
        "people": people.len(),
        "asked": asked,
        "prices": people.iter().filter(|p| truthy(p, "price")).count(),
        "picked": picked.len(),
        "spent": js::jnum(spent),
        "budget": js::jnum(budget),
        "test": launches.iter().any(|l| truthy(l, "test")) || people.iter().any(|p| truthy(p, "test")),
    })
}

/// Price replies while the price form isn't built (demo and test): about 31% of the asked reply with a price.
pub fn sample_replies(people: &[Value], key: &str) -> Vec<Value> {
    let mut r = seeded(&format!("replies:{key}"));
    people
        .iter()
        .map(|p| {
            if state(p) != "asked" || r() > 0.31 {
                return p.clone();
            }
            let mut q = p.clone();
            q["state"] = json!("price");
            let price = jmax(
                40.,
                js::round((num(p, "followers") / 1000.) * (2. + r() * 9.) / 10.) * 10.,
            );
            q["price"] = js::jnum(price);
            q["format"] = json!(["quote", "post", "thread"][(r() * 3.).floor() as usize % 3]);
            q
        })
        .collect()
}

// ── Sending the asks: email where there's one, a DM from their own X account otherwise ───────────────────────────
/// DMs a day from an X account that hasn't been sending them, by sending day.
pub const DM_RAMP: [f64; 9] = [8., 12., 18., 24., 30., 35., 40., 45., 50.];
/// Today's DM cap. `o`: `{ warmed?, max? }`.
pub fn dm_cap(days_sent: f64, o: Option<&Value>) -> f64 {
    let o = o.unwrap_or(&Value::Null);
    let max = jmin(50., o["max"].as_f64().unwrap_or(40.));
    if truthy(o, "warmed") {
        return max;
    }
    let i = jmin(days_sent, (DM_RAMP.len() - 1) as f64);
    let ramp = if i >= 0. && i.fract() == 0. {
        DM_RAMP[i as usize]
    } else {
        f64::NAN
    };
    jmin(max, ramp)
}
/// Days the person has sent DMs on before today (the ramp counts sending days).
pub fn dm_days(people: &[Value], today: &str) -> usize {
    let mut days: Vec<&str> = people
        .iter()
        .filter_map(|p| p["dmSentOn"].as_str())
        .filter(|d| !d.is_empty() && *d < today)
        .collect();
    days.sort_unstable();
    days.dedup();
    days.len()
}
/// Emailed, no answer two days later: they go on the DM list too.
pub const EMAIL_THEN_DM_DAYS: f64 = 2.;

/// Today's asks: `{ day, cap, sent, due, add, email, left }` — everyone with an email not yet emailed; today's DMs
/// (already on the list, then the next ones up to the cap). `o`: the `Outreach` settings.
pub fn ready_today(people: &[Value], today: &str, o: Option<&Value>) -> Value {
    let day = dm_days(people, today) as f64;
    let cap = dm_cap(day, o);
    let mut email: Vec<&Value> = people
        .iter()
        .filter(|p| state(p) == "new" && truthy(p, "email") && !truthy(p, "emailedOn"))
        .collect();
    email.sort_by(|a, b| cmp_num(ask_order(a, b)));
    let sent = people
        .iter()
        .filter(|p| p["dmSentOn"].as_str() == Some(today))
        .count() as f64;
    let due: Vec<&Value> = people
        .iter()
        .filter(|p| {
            p["dmDue"].as_str() == Some(today) && !truthy(p, "dmSentOn") && state(p) != "no"
        })
        .collect();
    let mut next: Vec<&Value> = people
        .iter()
        .filter(|p| {
            if truthy(p, "dmDue") || truthy(p, "dmSentOn") {
                return false;
            }
            let fresh = state(p) == "new" && !truthy(p, "email");
            let quiet = state(p) == "asked"
                && truthy(p, "emailedOn")
                && (p["emailAnswer"] == "bounced"
                    || (!truthy(p, "emailAnswer")
                        && days_between(&js::tpl(&p["emailedOn"]), today) >= EMAIL_THEN_DM_DAYS));
            fresh || quiet
        })
        .collect();
    // Emailed and quiet first (they've heard of us), then the rest in ask order.
    next.sort_by(|a, b| {
        let e = |p: &Value| f64::from(u8::from(truthy(p, "emailedOn")));
        cmp_num(or(e(b) - e(a), || ask_order(a, b)))
    });
    let room = jmax(0., cap - sent - due.len() as f64);
    let add: Vec<&Value> = next.iter().take(room as usize).copied().collect();
    json!({
        "day": js::jnum(day + 1.),
        "cap": js::jnum(cap),
        "sent": js::jnum(sent),
        "due": due,
        "add": add,
        "email": email,
        "left": js::jnum(jmax(0., next.len() as f64 - room)),
    })
}

/// The email ask: `{ subject, body, followup }` — same words as the DM, and one follow-up three days later.
pub fn email_ask(p: &Value, o: &Value) -> Value {
    let first = first_name(p);
    let company = js::tpl(&o["company"]);
    let link = link_of(o);
    json!({
        "subject": format!("Paid post for {company}'s launch?"),
        "body": format!(
            "Hi {first},\n\nWe're launching {company}{}: {}. You shared a few launches like ours on X, so I wanted to ask: do you take paid posts? What would you charge for a quote post, a post or a thread?\n\n{}Thanks!",
            launch_when(o),
            js::tpl(&o["offer"]),
            link.map_or(String::new(), |l| format!("It takes 30 seconds here: {l}\n\n"))
        ),
        "followup": format!(
            "Hi {first}, just bringing this back up in case it got buried.{}",
            link.map_or(String::new(), |l| format!(" If you're open to it, your price goes here: {l}"))
        ),
    })
}

/// The finder's "today" (`day`: the app's `new Date().toISOString().slice(0, 10)` by default): the DM list, the
/// ramp, emails ready and how they go out.
pub fn today_of(people: &[Value], o: &Value, day: &str) -> Value {
    let r = ready_today(people, day, Some(o));
    let mut dms: Vec<&Value> = people
        .iter()
        .filter(|p| p["dmDue"].as_str() == Some(day) && state(p) != "no")
        .collect();
    dms.sort_by_key(|p| truthy(p, "dmSentOn"));
    dms.truncate(60);
    let email = r["email"].as_array().cloned().unwrap_or_default();
    let or_null = |k: &str| {
        o.get(k)
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or(Value::Null)
    };
    json!({
        "day": r["day"], "cap": r["cap"], "sent": r["sent"], "dms": dms,
        "toAdd": r["add"].as_array().map_or(0, Vec::len),
        "emailReady": email.len(),
        "emailPreview": email.iter().take(5).collect::<Vec<_>>(),
        "emailed": people.iter().filter(|p| truthy(p, "emailedOn")).count(),
        "withEmail": people.iter().filter(|p| truthy(p, "email")).count(),
        "sender": or_null("sender"), "inboxes": or_null("inboxes"), "perDay": or_null("perDay"),
        "warmed": truthy(o, "warmed"),
    })
}

fn answer_rank(k: &str) -> u8 {
    match k {
        "bounced" => 1,
        "unsubscribed" => 2,
        "replied" => 3,
        _ => 0,
    }
}
/// Answers to the price-ask emails (`[{ email, kind }]`) onto the people: the strongest answer wins.
/// `{ people, changed }`.
pub fn with_email_answers(people: &[Value], answers: &[Value]) -> Value {
    let mut by: Vec<(String, String)> = vec![];
    for a in answers {
        let k = js::tpl(&a["email"]).to_lowercase();
        let kind = js::tpl(&a["kind"]);
        match by.iter_mut().find(|(e, _)| *e == k) {
            Some(was) => {
                if answer_rank(&kind) > answer_rank(&was.1) {
                    was.1 = kind;
                }
            }
            None => by.push((k, kind)),
        }
    }
    let mut changed: Vec<Value> = vec![];
    let out: Vec<Value> = people
        .iter()
        .map(|p| {
            let a = if truthy(p, "email") && truthy(p, "emailedOn") {
                let e = js::tpl(&p["email"]).to_lowercase();
                by.iter().find(|(x, _)| *x == e).map(|(_, k)| k.clone())
            } else {
                None
            };
            let Some(a) = a else {
                return p.clone();
            };
            if let Some(was) = p["emailAnswer"].as_str().filter(|w| !w.is_empty())
                && answer_rank(was) >= answer_rank(&a)
            {
                return p.clone();
            }
            let mut q = p.clone();
            q["emailAnswer"] = json!(a);
            if a == "unsubscribed" && state(p) == "asked" {
                q["state"] = json!("no");
            }
            changed.push(q.clone());
            q
        })
        .collect();
    json!({ "people": out, "changed": changed })
}
