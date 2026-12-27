//! `lib/lp-results-more.ts`: meetings by source, CRM company / booking → account matching, and how far each company
//! read. Pure.
use crate::lp::js;
use crate::proof::{WS, re};
use regex::Regex;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::LazyLock;

pub const MEETING_SOURCES: [&str; 4] = ["deal", "meeting", "booking", "click"];
pub fn meeting_label(s: &str) -> Option<&'static str> {
    Some(match s {
        "deal" => "CRM deal",
        "meeting" => "CRM meeting",
        "booking" => "Calendar booking",
        "click" => "Clicked Book a time",
        _ => return None,
    })
}
pub fn meeting_hint(s: &str) -> Option<&'static str> {
    Some(match s {
        "deal" => "A deal at this company was created in your CRM after its first page view",
        "meeting" => "A meeting with this company was logged in your CRM after its first page view",
        "booking" => {
            "Someone at this company booked through your calendar after its first page view"
        }
        "click" => "Someone clicked the page's booking link",
        _ => return None,
    })
}
/// The card's title and hover: `{ k, v, hint }` from `{ crm, n, by, fills }`.
pub fn meetings_card(m: &Value) -> Value {
    let parts: Vec<String> = MEETING_SOURCES
        .iter()
        .filter(|s| js::truthy(&m["by"][**s]))
        .map(|s| {
            format!(
                "{}: {}",
                meeting_label(s).unwrap_or(""),
                js::s(&m["by"][*s])
            )
        })
        .collect();
    let crm = js::truthy(&m["crm"]);
    if crm || js::truthy(&m["n"]) {
        return json!({ "k": "Meetings", "v": m["n"], "hint": format!("{}. Counted once per company, after its first page view.{}",
            if parts.is_empty() { "None yet".to_string() } else { parts.join(" · ") }, if crm { "" } else { " Connect your CRM to count its deals and meetings." }) });
    }
    json!({ "k": "Form fills", "v": m["fills"], "hint": "Companies whose people filled the form. No CRM connected, so meetings can’t be counted yet." })
}

static NON_AN: LazyLock<Regex> = LazyLock::new(|| re("[^a-z0-9 ]+"));
static SUFFIX: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?-u:\b)(the|inc|incorporated|llc|l\.l\.c|ltd|limited|corp|corporation|co|company|plc|gmbh|ag|sa|nv|bv|pty|holdings?|group|technologies|technology)(?-u:\b)",
    )
});
static WSR: LazyLock<Regex> = LazyLock::new(|| re(&format!("[{WS}]+")));
/// "The Parker-Hannifin Corp." → "parker hannifin".
pub fn norm_name(s: &Value) -> String {
    let x = js::s(s).to_lowercase().replace('&', " and ");
    let x = NON_AN.replace_all(&x, " ");
    let x = SUFFIX.replace_all(&x, " ");
    js::trim(&WSR.replace_all(&x, " ")).to_string()
}
pub fn host_of(d: &Value) -> String {
    let x = js::trim(&js::s(d)).to_lowercase();
    let x = x
        .strip_prefix("https://")
        .or_else(|| x.strip_prefix("http://"))
        .unwrap_or(&x)
        .to_string();
    let x = x.strip_prefix("www.").unwrap_or(&x).to_string();
    x.split(['/', '?', '#']).next().unwrap_or("").to_string()
}
pub static PERSONAL_MAIL: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"^(gmail|googlemail|outlook|hotmail|live|msn|yahoo|ymail|icloud|me|mac|aol|proton|protonmail|pm|gmx|mail|zohomail|yandex|fastmail|hey|tutanota|comcast|att|verizon|sbcglobal)\.[a-z.]+$",
    )
});

/// Target accounts indexed once (TS `bookingMatcher` / `accountMatcher`).
pub struct Matcher {
    by_email: HashMap<String, String>,
    by_id: HashMap<String, String>,
    by_host: HashMap<String, String>,
    by_name: HashMap<String, Option<String>>,
}
fn index(accounts: &[Value], ids: bool) -> Matcher {
    let mut m = Matcher {
        by_email: HashMap::new(),
        by_id: HashMap::new(),
        by_host: HashMap::new(),
        by_name: HashMap::new(),
    };
    for a in accounts {
        let id = js::s(&a["id"]);
        if ids {
            if js::truthy(&a["crmId"]) {
                m.by_id.insert(
                    format!("hubspot:company:{}", js::s(&a["crmId"])),
                    id.clone(),
                );
            }
            if js::truthy(&a["zohoId"]) {
                m.by_id.insert(
                    format!("zoho_crm:account:{}", js::s(&a["zohoId"])),
                    id.clone(),
                );
            }
        } else {
            for e in js::strs(&a["emails"]) {
                m.by_email.insert(js::trim(&e).to_lowercase(), id.clone());
            }
        }
        let h = host_of(&a["domain"]);
        if !h.is_empty() {
            m.by_host.insert(h, id.clone());
        }
        let n = norm_name(&a["name"]);
        if js::len(&n) >= 2 {
            let v = match m.by_name.get(&n) {
                Some(prev) if prev.as_deref() != Some(id.as_str()) => None,
                _ => Some(id.clone()),
            };
            m.by_name.insert(n, v);
        }
    }
    m
}
pub fn booking_matcher(accounts: &[Value]) -> Matcher {
    index(accounts, false)
}
pub fn account_matcher(accounts: &[Value]) -> Matcher {
    index(accounts, true)
}
impl Matcher {
    /// A booking `{ dom, email?, company? }` → `{ id, by: email | website | company }` or Null.
    pub fn booking(&self, b: &Value) -> Value {
        let e = js::trim(&js::s(&b["email"])).to_lowercase();
        if let Some(id) = (!e.is_empty()).then(|| self.by_email.get(&e)).flatten() {
            return json!({ "id": id, "by": "email" });
        }
        let dom = js::s(&b["dom"]);
        let h = host_of(&if !dom.is_empty() {
            Value::String(dom)
        } else {
            e.split('@')
                .nth(1)
                .map_or(Value::Null, |x| Value::String(x.into()))
        });
        if !h.is_empty()
            && !PERSONAL_MAIL.is_match(&h)
            && let Some(id) = self.by_host.get(&h)
        {
            return json!({ "id": id, "by": "website" });
        }
        let n = norm_name(&b["company"]);
        match (js::len(&n) >= 2).then(|| self.by_name.get(&n)).flatten() {
            Some(Some(id)) => json!({ "id": id, "by": "company" }),
            _ => Value::Null,
        }
    }
    /// A CRM company `{ key?, name?, ids? }` → `{ id, by: id | website | name }` or Null.
    pub fn company(&self, c: &Value) -> Value {
        static SRC: LazyLock<Regex> =
            LazyLock::new(|| re("^(hubspot|zoho_crm|salesforce|pipedrive):"));
        for x in js::strs(&c["ids"]) {
            let k = if SRC.is_match(&x) {
                x
            } else {
                format!("hubspot:{x}")
            };
            if let Some(id) = self.by_id.get(&k) {
                return json!({ "id": id, "by": "id" });
            }
        }
        let h = host_of(&c["key"]);
        if let Some(id) = (!h.is_empty()).then(|| self.by_host.get(&h)).flatten() {
            return json!({ "id": id, "by": "website" });
        }
        let n = norm_name(&c["name"]);
        match (js::len(&n) >= 2).then(|| self.by_name.get(&n)).flatten() {
            Some(Some(id)) => json!({ "id": id, "by": "name" }),
            _ => Value::Null,
        }
    }
}

fn plain(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "nav" => "Top bar",
        "hero" => "Top of the page",
        "logos" => "Customer logos",
        "case" => "Customer story",
        "asset" => "Ebook and form",
        "cta" => "Final button",
        "quote" => "Testimonials",
        "form" => "Form",
        _ => return None,
    })
}
static TAGS: LazyLock<Regex> = LazyLock::new(|| re(r"\{\{[^}]*\}\}"));
static MARKS: LazyLock<Regex> = LazyLock::new(|| re(r"<[^>]*>|[*_=~]{1,2}"));
/// The section's own short title, else a plain name for its kind.
pub fn section_label(s: Option<&Value>) -> String {
    let Some(s) = s else { return String::new() };
    let t = TAGS.replace_all(&js::s(&s["f"]["title"]), "").into_owned();
    let t = MARKS.replace_all(&t, "").into_owned();
    let t = js::trim(&WSR.replace_all(&t, " ")).to_string();
    let kind = js::s(&s["kind"]);
    if !t.is_empty() && js::len(&t) <= 32 && !["hero", "nav", "asset"].contains(&kind.as_str()) {
        return t;
    }
    plain(&kind)
        .map(String::from)
        .or_else(|| {
            crate::lp::kind_label()[kind.as_str()]
                .as_str()
                .map(String::from)
        })
        .unwrap_or(kind)
}
/// The furthest reached section (page order) and how many distinct sections were seen:
/// `{ readTo?, readToId?, seen?, sections }`.
pub fn read_to(sections: &[Value], reaches: &[Value], seens: &[Value]) -> Value {
    let mut order: HashMap<String, usize> = HashMap::new();
    for (i, s) in sections.iter().enumerate() {
        order.insert(js::s(&s["id"]), i);
    }
    let flat: Vec<String> = seens.iter().flat_map(js::strs).collect();
    let mut far: i64 = -1;
    for r in reaches
        .iter()
        .filter(|r| js::truthy(r))
        .map(js::s)
        .chain(flat.iter().cloned())
    {
        if r.is_empty() {
            continue;
        }
        if let Some(i) = order.get(&r)
            && *i as i64 > far
        {
            far = *i as i64;
        }
    }
    let seen = js::uniq(flat.into_iter().filter(|x| order.contains_key(x)).collect());
    if far < 0 {
        return json!({ "sections": sections.len() });
    }
    let s = &sections[far as usize];
    json!({ "readTo": section_label(Some(s)), "readToId": s["id"], "seen": seen.len().max(1), "sections": sections.len() })
}
