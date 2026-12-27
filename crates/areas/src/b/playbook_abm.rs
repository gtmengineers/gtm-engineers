//! Where a playbook's people come from and where its finds go: the recorded LinkedIn engagers (the app's
//! `pipeline/providers/engagers.ts`) and the company's own ABM document (`pipeline/abm-flow/real.ts` addFromPlaybook,
//! visitedPeople).
use super::{Error, R};
use crate::toolkit::js;
use serde_json::{Value, json};
use sqlx::PgPool;

/// What one engager read costs (a person).
pub const ENGAGER_PRICE: f64 = 0.01;

/// One person who liked or commented on a watched page's posts (or a row of the company's own ABM).
#[derive(Debug, Clone, Default)]
pub struct Engager {
    pub id: String,
    pub name: String,
    pub title: String,
    pub company: String,
    pub domain: String,
    pub size: String,
    pub did: String,
    pub post: String,
    pub profile: String,
}

const FIRST: [&str; 20] = [
    "Dana", "Luis", "Ana", "Theo", "Mia", "Omar", "Grace", "Ivan", "Nora", "Sam", "Leah", "Ravi",
    "Ella", "Ben", "Zoe", "Kai", "Iris", "Noah", "Ruth", "Hugo",
];
const LAST: [&str; 20] = [
    "Whitfield",
    "Romero",
    "Brooks",
    "Grant",
    "Chen",
    "Haddad",
    "Okafor",
    "Petrov",
    "Lindqvist",
    "Ortega",
    "Moss",
    "Iyer",
    "Fischer",
    "Clarke",
    "Navarro",
    "Sato",
    "Keller",
    "Adler",
    "Bauer",
    "Quinn",
];
const TITLES: [&str; 14] = [
    "General Counsel",
    "Chief Financial Officer",
    "Head of Legal Operations",
    "Director, Legal Ops",
    "VP Procurement",
    "Contracts Manager",
    "Talent Partner",
    "Account Executive",
    "Marketing Manager",
    "Student",
    "Founder",
    "Software Engineer",
    "Chief Procurement Officer",
    "Paralegal",
];
const COMPANIES: [(&str, &str, &str); 8] = [
    (
        "Harbor Point Health",
        "harborpointhealth.example",
        "2,400 people",
    ),
    (
        "Summit Ridge Bank",
        "summitridgebank.example",
        "3,100 people",
    ),
    (
        "Lakeside Hospital Group",
        "lakesidehospitals.example",
        "5,200 people",
    ),
    ("Copperline Logistics", "copperline.example", "800 people"),
    ("Bright Path Studio", "brightpath.example", "12 people"),
    (
        "Northfield Credit Union",
        "northfieldcu.example",
        "1,200 people",
    ),
    ("Pinecrest Medical", "pinecrestmed.example", "1,900 people"),
    ("Freelance", "", "1 person"),
];

/// The last 3 days' likers and commenters of a LinkedIn page, newest first: recorded answers (the same people for the
/// same link) while outside calls are off. `own` is the watched page's company (its staff come back too). The bool:
/// a dry run (recorded, never a real read).
pub fn read_engagers(url: &str, own: (&str, &str)) -> R<(Vec<Engager>, bool)> {
    if super::ai::live_for("data") {
        return Err(Error::Other(
            "Live LinkedIn engager reads aren't switched on for playbooks yet".into(),
        ));
    }
    let h = u64::from(super::js_hash(url));
    let n = 30 + (h % 12);
    let people = (0..n)
        .map(|i| {
            let k = (h >> (i % 16)) + i * 7;
            let staff = i % 6 == 0;
            let (company, domain, size) = if staff {
                (own.0, own.1, "600 people")
            } else {
                COMPANIES[(k % 8) as usize]
            };
            let name = format!(
                "{} {}",
                FIRST[((k + i) % 20) as usize],
                LAST[((k * 3 + i) % 20) as usize]
            );
            let profile = format!(
                "https://www.linkedin.com/in/{}-{i}",
                name.to_lowercase()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join("-")
            );
            Engager {
                id: format!("e{}-{i}", h % 1000),
                title: TITLES[((k + i * 5) % 14) as usize].into(),
                company: company.into(),
                domain: domain.into(),
                size: size.into(),
                did: if i % 3 == 0 { "commented" } else { "liked" }.into(),
                post: format!("Post {}", 1 + (i % 4)),
                profile,
                name,
            }
        })
        .collect();
    Ok((people, true))
}

// ---- the company's own ABM ----------------------------------------------------------------------------------------

/// A playbook's find for ABM (the app's `PlaybookFind`).
#[derive(Debug, Clone, Default)]
pub struct Find {
    pub id: String,
    pub name: String,
    pub title: String,
    pub company: String,
    pub domain: String,
    pub employees: Option<f64>,
    pub did: String,
    pub profile: Option<String>,
    pub post: Option<String>,
}

/// Where each find landed in ABM: row id → (account id, person id, has a work email).
pub type InAbm = Vec<(String, (String, String, bool))>;
/// What a playbook's run added to ABM.
#[derive(Debug, Clone, Default)]
pub struct Added {
    pub accounts: usize,
    pub people: usize,
    pub signals: usize,
    pub ids: InAbm,
}

/// A site's host without `www.`, lower case ("" when it doesn't read).
fn host(u: &str) -> String {
    let full = if u.starts_with("http:") || u.starts_with("https:") {
        u.to_owned()
    } else {
        format!("https://{u}")
    };
    url::Url::parse(&full)
        .ok()
        .and_then(|x| x.host_str().map(str::to_owned))
        .map(|h| h.strip_prefix("www.").unwrap_or(&h).to_lowercase())
        .unwrap_or_default()
}
/// A company name without its legal words and punctuation.
fn norm(s: &str) -> String {
    let words = crate::search::jre(
        r"\b(inc|llc|ltd|limited|gmbh|corp|corporation|co|company|group|the)\b\.?",
        "g",
    );
    let other = crate::search::jre(r"[^a-z0-9]+", "g");
    let s = s.to_lowercase();
    let s = words.replace_all(&s, "");
    js::trim(&other.replace_all(&s, " ")).to_owned()
}
/// A buying role from a title (ABM's words).
fn role_of(title: &str) -> &'static str {
    let rx = |s: &str| crate::search::jre(s, "i");
    for (re, role) in [
        (
            r"\b(cfo|chief financial|vp finance|general counsel|chief procurement|cpo|ceo|coo)\b",
            "Economic buyer",
        ),
        (r"\bprocurement\b", "Procurement"),
        (r"\b(it|security|engineer|cto|technical)\b", "Technical"),
        (r"\b(head|director|vp)\b", "Champion"),
    ] {
        if rx(re).is_match(title) {
            return role;
        }
    }
    "User"
}
/// A name as an ABM account id (letters and digits only).
fn id_of(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect()
}
/// `String(v ?? "")`.
fn or_empty(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js::string(v)
    }
}
/// An empty research block for a new account.
fn empty_research() -> Value {
    json!({ "goal": "", "goalFrom": "", "help": [], "sells": [], "position": { "now": "–", "read": "" }, "howSell": [], "doing": [], "channels": [], "ads": [], "people": [] })
}

/// A playbook's ICP fits into the company's ABM: each company becomes a target account (once; an account already on
/// the list keeps everything it has), each person joins its buying group, and what they did on the page is a signal.
/// None when ABM isn't set up (nothing written).
pub async fn add_from_playbook(
    db: &PgPool,
    company: &str,
    pb: (&str, &str),
    rows: &[Find],
    page: &str,
    add_accounts: bool,
) -> R<Option<Added>> {
    use crate::abm_flow::store;
    let now_ms = chrono::Utc::now().timestamp_millis();
    let now = super::iso_ms(now_ms);
    let seen_at = super::iso_ms(chrono::Utc::now().timestamp_millis() - 86_400_000);
    let (doc, version) = store::load(db, company)
        .await
        .map_err(|e| Error::Other(e.to_string()))?;
    if version == 0 || !js::truthy(&doc["setup"]["done"]) {
        return Ok(None);
    }
    let (pb_id, pb_name) = pb;
    let why = format!("From the playbook “{pb_name}”");
    let stamp = radix36(now_ms as u64);
    let out = store::mutate(db, company, |d| {
        let mut added = Added::default();
        if !d["accounts"].is_array() {
            d["accounts"] = json!([]);
        }
        for row in rows {
            let h = if row.domain.is_empty() {
                String::new()
            } else {
                host(&row.domain)
            };
            let nn = norm(&row.company);
            let accounts = d["accounts"].as_array().map_or(0, Vec::len);
            let found = d["accounts"].as_array().and_then(|l| {
                l.iter().position(|a| {
                    (!h.is_empty() && host(&js::tpl(&a["domain"])) == h)
                        || (nn.encode_utf16().count() > 2 && norm(&or_empty(&a["name"])) == nn)
                })
            });
            let ai = match found {
                Some(i) => i,
                None => {
                    if !add_accounts {
                        continue;
                    }
                    let mut id = id_of(&row.company);
                    let taken = |d: &Value, id: &str| {
                        d["accounts"]
                            .as_array()
                            .is_some_and(|l| l.iter().any(|x| x["id"].as_str() == Some(id)))
                    };
                    while taken(d, &id) {
                        id = format!("{id}-{accounts}");
                    }
                    let dom = {
                        let x = host(&row.domain);
                        if x.is_empty() { row.domain.clone() } else { x }
                    };
                    let a = json!({
                        "id": id, "name": row.company, "domain": dom, "industry": "", "employees": js::jnum(row.employees.unwrap_or(0.)),
                        "place": "", "owner": "", "stage": "target",
                        "history": [{ "to": "target", "at": now, "why": why, "by": "Playbook" }],
                        "latest": why, "next": { "who": "marketing", "text": "Find the buying group" },
                        "people": [], "others": [], "research": empty_research(), "findings": [], "checks": [],
                        "seenAt": seen_at, "notes": [], "sales": [], "picked": { "why": why, "by": "Playbook" },
                    });
                    if let Some(l) = d["accounts"].as_array_mut() {
                        l.push(a);
                    }
                    added.accounts += 1;
                    accounts
                }
            };
            let a = &mut d["accounts"][ai];
            let url = row.profile.clone().unwrap_or_default();
            let url = url.split('?').next().unwrap_or("").trim_end_matches('/').to_owned();
            if !a["people"].is_array() {
                a["people"] = json!([]);
            }
            let low = row.name.to_lowercase();
            let pi = a["people"].as_array().and_then(|l| {
                l.iter().position(|x| {
                    (!url.is_empty()
                        && x["linkedin"]
                            .as_str()
                            .is_some_and(|li| li.trim_end_matches('/') == url))
                        || js::string(&x["name"]).to_lowercase() == low
                })
            });
            let pi = match pi {
                Some(i) => {
                    if !page.is_empty() {
                        a["people"][i]["engagement"] = json!("engaged");
                    }
                    i
                }
                None => {
                    let n = a["people"].as_array().map_or(0, Vec::len);
                    let mut p = json!({
                        "id": format!("pb-{}-{n}-{stamp}", js::string(&a["id"])),
                        "name": row.name, "title": row.title, "role": role_of(&row.title),
                        "source": format!("Playbook · {pb_name}"), "engagement": if page.is_empty() { "none" } else { "engaged" },
                    });
                    if !url.is_empty() {
                        p["linkedin"] = json!(url);
                    }
                    if let Some(l) = a["people"].as_array_mut() {
                        l.push(p);
                    }
                    added.people += 1;
                    n
                }
            };
            let p = a["people"][pi].clone();
            let pid = js::string(&p["id"]);
            added.ids.push((
                row.id.clone(),
                (js::string(&a["id"]), pid.clone(), js::truthy(&p["email"])),
            ));
            if !page.is_empty() {
                let raw = format!("pb-{pb_id}-{pid}-{}", row.post.clone().unwrap_or_default());
                let sid = js::slice(&crate::search::jre(r"[^\w-]+", "g").replace_all(&raw, "-"), 120);
                let has = a["signals"]
                    .as_array()
                    .is_some_and(|l| l.iter().any(|x| x["id"].as_str() == Some(sid.as_str())));
                if !has {
                    let who = js::string(&p["name"]);
                    let what = format!(
                        "{who} {} {page}'s LinkedIn post",
                        if row.did == "commented" { "commented on" } else { "reacted to" }
                    );
                    let role = if p["role"].is_null() { json!("none") } else { p["role"].clone() };
                    let s = json!({ "id": sid, "at": now, "kind": "content", "tag": "engaged_post", "source": "li", "personId": pid, "who": who, "role": role, "what": what });
                    if !a["signals"].is_array() {
                        a["signals"] = json!([]);
                    }
                    if let Some(l) = a["signals"].as_array_mut() {
                        l.push(s);
                    }
                    let f = json!({ "id": format!("f-{sid}"), "at": now, "source": "li", "title": what, "detail": format!("Playbook · {pb_name}"), "why": "" });
                    if let Some(l) = a["findings"].as_array_mut() {
                        l.insert(0, f);
                    }
                    a["latest"] = json!(what);
                    added.signals += 1;
                }
            }
        }
        added
    })
    .await
    .map_err(|e| Error::Other(e.to_string()))?;
    Ok(out)
}

/// The people at accounts whose website visits were seen (ABM's signals from the website): (accounts, their people).
pub async fn visited_people(db: &PgPool, company: &str) -> R<(usize, Vec<Find>)> {
    let (doc, version) = crate::abm_flow::store::load(db, company)
        .await
        .map_err(|e| Error::Other(e.to_string()))?;
    let empty = vec![];
    let all = if version == 0 {
        &empty
    } else {
        doc["accounts"].as_array().unwrap_or(&empty)
    };
    let accts: Vec<&Value> = all
        .iter()
        .filter(|a| {
            a["signals"].as_array().is_some_and(|s| {
                s.iter()
                    .any(|x| x["source"] == "web" && !js::truthy(&x["ignored"]))
            })
        })
        .collect();
    let rows = accts
        .iter()
        .flat_map(|a| {
            a["people"].as_array().into_iter().flatten().map(|p| Find {
                id: js::string(&p["id"]),
                name: js::string(&p["name"]),
                title: js::string(&p["title"]),
                company: js::string(&a["name"]),
                domain: js::string(&a["domain"]),
                employees: a["employees"].as_f64(),
                did: "visited".into(),
                profile: p["linkedin"].as_str().map(str::to_owned),
                post: None,
            })
        })
        .collect();
    Ok((accts.len(), rows))
}

/// `n.toString(36)`.
pub fn radix36(mut n: u64) -> String {
    const D: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = vec![];
    loop {
        out.push(D[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn engagers_are_the_apps() {
        // node: readEngagers("https://www.linkedin.com/company/acme/", { name: "Acme", domain: "acme.example" })
        let (p, dry) = read_engagers(
            "https://www.linkedin.com/company/acme/",
            ("Acme", "acme.example"),
        )
        .expect("recorded");
        assert!(dry);
        assert!(p.len() >= 30 && p.len() < 42);
        assert_eq!(p[0].company, "Acme");
        assert_eq!(p[0].did, "commented");
        assert!(p[1].profile.ends_with("-1"));
    }
    #[test]
    fn names_and_roles() {
        assert_eq!(norm("The Acme Group, Inc."), "acme");
        assert_eq!(host("www.Acme.com/x"), "acme.com");
        assert_eq!(role_of("VP Finance"), "Economic buyer");
        assert_eq!(role_of("Head of IT"), "Technical");
        assert_eq!(id_of("Harbor Point Health"), "harborpointhealth");
    }
}
