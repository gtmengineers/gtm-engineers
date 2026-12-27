//! Website-ready pages (Node `lib/lp-seo.ts`): where a page lives, whether it shows on Google, the head tags (robots,
//! canonical, Open Graph, Twitter card, JSON-LD), the JSON-LD shape check, sitemap.xml / robots.txt, and the
//! reverse-proxy snippets for "your own domain at a path". Sites are `{host, prefix}`; images `{url, width, height, alt?}`.

use crate::render::helpers::{js_str, js_trim, json_str, truthy};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

fn esc_with(s: &str, apos: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str(apos),
            c => o.push(c),
        }
    }
    o
}
fn esc_a(s: &str) -> String {
    esc_with(s, "&#39;")
}
fn esc_x(s: &str) -> String {
    esc_with(s, "&apos;")
}
static TAGS_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{\{[^}]*\}\}").expect("re"));
static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("re"));
/// Markers and tags out, spaces folded.
pub fn strip(s: &str) -> String {
    let a = crate::tags::strip_hl(s);
    let b = TAGS_RE.replace_all(&a, "");
    let c = WS.replace_all(&b, " ");
    js_trim(&c).to_string()
}
fn stripv(v: &Value) -> String {
    strip(&js_str(v))
}

/// `Date.parse(s)` → `toISOString()` (None when it can't be read).
pub fn iso_date(s: &str) -> Option<String> {
    use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
    let s = s.trim();
    let dt: DateTime<Utc> = if let Ok(d) = DateTime::parse_from_rfc3339(s) {
        d.with_timezone(&Utc)
    } else if let Ok(d) = DateTime::parse_from_rfc2822(s) {
        d.with_timezone(&Utc)
    } else if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        d.and_hms_opt(0, 0, 0)?.and_utc()
    } else if let Ok(d) = NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f") {
        d.and_utc()
    } else if let Ok(d) = DateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S%.f%#z") {
        d.with_timezone(&Utc)
    } else {
        return None;
    };
    Some(dt.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
}

// ---- addresses ---------------------------------------------------------------------------------------------------------
static HOST_HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^https?://[^/]+").expect("re"));
static QH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[?#].*$").expect("re"));
static PART: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9][a-z0-9-]{0,40}$").expect("re"));
/// "/Resources/Guides/" → "/resources/guides"; "" or "/" → "". At most 3 parts of a-z, 0-9 and dashes.
pub fn norm_prefix(p: &str) -> Option<String> {
    let s = js_trim(p).to_lowercase();
    let s = HOST_HEAD.replace(&s, "");
    let s = QH.replace(&s, "");
    let s = s.trim_end_matches('/');
    if s.is_empty() || s == "/" {
        return Some(String::new());
    }
    let parts: Vec<&str> = s.trim_start_matches('/').split('/').collect();
    if parts.len() > 3 || parts.iter().any(|x| !PART.is_match(x)) {
        return None;
    }
    Some(format!("/{}", parts.join("/")))
}
static SCHEME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^https?://").expect("re"));
static PORT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r":\d+$").expect("re"));
static HOSTNAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9-]+(\.[a-z0-9-]+)+$").expect("re"));
/// "https://www.acme.com/resources/" → `{host: "www.acme.com", prefix: "/resources"}` (None when it isn't an address).
pub fn parse_site_address(s: &str) -> Option<Value> {
    let raw = js_trim(s).to_lowercase();
    let raw = SCHEME.replace(&raw, "").into_owned();
    let i = raw.find('/');
    let h0 = match i {
        Some(i) => &raw[..i],
        None => raw.as_str(),
    };
    let h1 = PORT.replace(h0, "");
    let host = h1.strip_suffix('.').unwrap_or(&h1).to_string();
    if !HOSTNAME.is_match(&host) {
        return None;
    }
    let prefix = norm_prefix(i.map_or("", |i| &raw[i..]))?;
    Some(json!({ "host": host, "prefix": prefix }))
}
fn host(s: &Value) -> String {
    js_str(&s["host"])
}
fn prefix(s: &Value) -> String {
    js_str(&s["prefix"])
}
pub fn site_origin(s: &Value) -> String {
    format!("https://{}", host(s))
}
pub fn page_url(s: &Value, slug: &str) -> String {
    format!("https://{}{}/{slug}", host(s), prefix(s))
}
pub fn sitemap_url(s: &Value) -> String {
    format!("https://{}{}/sitemap.xml", host(s), prefix(s))
}
/// The company's own site for Organization.url: the path site's host, or a subdomain's parent (go.acme.com → acme.com).
pub fn org_url(s: &Value) -> String {
    let h = host(s);
    let parts: Vec<&str> = h.split('.').collect();
    let o = if !prefix(s).is_empty() || parts.len() <= 2 {
        h.clone()
    } else {
        parts[1..].join(".")
    };
    format!("https://{o}")
}
/// Does this page show on Google? `{google?, onSite, personal, preview?}`.
pub fn shows_on_google(o: &Value) -> bool {
    truthy(&o["onSite"])
        && !truthy(&o["personal"])
        && !truthy(&o["preview"])
        && o["google"] != false
}

// ---- head tags ---------------------------------------------------------------------------------------------------------
/// robots + canonical + Open Graph + Twitter card + JSON-LD, ready for <head>. `h`: `{index, canonical?, title,
/// description, siteName?, url?, image?, jsonLd?}`.
pub fn seo_head(h: &Value) -> String {
    let t = stripv(&h["title"]);
    let d = stripv(&h["description"]);
    let mut out: Vec<String> = vec![];
    if !truthy(&h["index"]) {
        out.push(r#"<meta name="robots" content="noindex,nofollow">"#.into());
    }
    if truthy(&h["canonical"]) {
        out.push(format!(
            r#"<link rel="canonical" href="{}">"#,
            esc_a(&js_str(&h["canonical"]))
        ));
    }
    out.push(r#"<meta property="og:type" content="website">"#.into());
    out.push(format!(
        r#"<meta property="og:title" content="{}">"#,
        esc_a(&t)
    ));
    if !d.is_empty() {
        out.push(format!(
            r#"<meta property="og:description" content="{}">"#,
            esc_a(&d)
        ));
    }
    if truthy(&h["url"]) {
        out.push(format!(
            r#"<meta property="og:url" content="{}">"#,
            esc_a(&js_str(&h["url"]))
        ));
    }
    if truthy(&h["siteName"]) {
        out.push(format!(
            r#"<meta property="og:site_name" content="{}">"#,
            esc_a(&stripv(&h["siteName"]))
        ));
    }
    out.push(r#"<meta property="og:locale" content="en_US">"#.into());
    let img = &h["image"];
    let has_img = truthy(&img["url"]);
    if has_img {
        out.push(format!(
            r#"<meta property="og:image" content="{}">"#,
            esc_a(&js_str(&img["url"]))
        ));
        out.push(format!(
            r#"<meta property="og:image:width" content="{}">"#,
            js_str_undef(&img["width"])
        ));
        out.push(format!(
            r#"<meta property="og:image:height" content="{}">"#,
            js_str_undef(&img["height"])
        ));
        if truthy(&img["alt"]) || !t.is_empty() {
            let a = stripv(&img["alt"]);
            out.push(format!(
                r#"<meta property="og:image:alt" content="{}">"#,
                esc_a(if a.is_empty() { &t } else { &a })
            ));
        }
    }
    out.push(format!(
        r#"<meta name="twitter:card" content="{}">"#,
        if has_img {
            "summary_large_image"
        } else {
            "summary"
        }
    ));
    out.push(format!(
        r#"<meta name="twitter:title" content="{}">"#,
        esc_a(&t)
    ));
    if !d.is_empty() {
        out.push(format!(
            r#"<meta name="twitter:description" content="{}">"#,
            esc_a(&d)
        ));
    }
    if has_img {
        out.push(format!(
            r#"<meta name="twitter:image" content="{}">"#,
            esc_a(&js_str(&img["url"]))
        ));
    }
    if truthy(&h["jsonLd"]) {
        out.push(format!(
            r#"<script type="application/ld+json">{}</script>"#,
            ld_json(&h["jsonLd"])
        ));
    }
    out.join("")
}
/// `${x}` of a possibly missing value ("undefined").
fn js_str_undef(v: &Value) -> String {
    if v.is_null() {
        "undefined".into()
    } else {
        js_str(v)
    }
}
/// JSON for a <script> block: "<", ">", "&" and line separators escaped so the text can't close the tag.
pub fn ld_json(o: &Value) -> String {
    serde_json::to_string(o)
        .unwrap_or_default()
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

// ---- structured data ---------------------------------------------------------------------------------------------------
/// A page's FAQ pairs (every visible FAQ section, "Question | answer" per line) → `[{q, a}]`.
pub fn faq_pairs(sections: &Value) -> Value {
    let mut out = vec![];
    for s in sections.as_array().into_iter().flatten() {
        if s["kind"] != "faq" || truthy(&s["hidden"]) {
            continue;
        }
        for l in js_str(&s["f"]["items"]).split('\n') {
            let c: Vec<String> = l.split('|').map(strip).collect();
            if !c[0].is_empty() && c.len() > 1 && !c[1].is_empty() {
                out.push(json!({ "q": c[0], "a": c[1..].join(" | ") }));
            }
        }
    }
    out.truncate(30);
    Value::Array(out)
}
/// Organization + WebPage always; FAQPage when the page has questions; BreadcrumbList when it lives under a path.
/// `o`: `{url, title, description, brand: {name, logoUrl?}, site?, image?, faq?, updatedAt?}`.
pub fn json_ld_for(o: &Value) -> Value {
    let url = js_str(&o["url"]);
    let site = if o["site"].is_object() {
        Some(&o["site"])
    } else {
        None
    };
    let mut org = Map::new();
    org.insert("@type".into(), json!("Organization"));
    org.insert(
        "@id".into(),
        json!(format!(
            "{}#organization",
            site.map_or(url.clone(), org_url)
        )),
    );
    let mut name = stripv(&o["brand"]["name"]);
    if name.is_empty() {
        name = site.map_or(String::new(), |s| {
            org_url(s).trim_start_matches("https://").to_string()
        });
    }
    if name.is_empty() {
        name = url::Url::parse(&url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_default();
    }
    org.insert("name".into(), json!(name));
    if let Some(s) = site {
        org.insert("url".into(), json!(org_url(s)));
    }
    if o["brand"]["logoUrl"]
        .as_str()
        .is_some_and(|l| l.starts_with("https://"))
    {
        org.insert("logo".into(), o["brand"]["logoUrl"].clone());
    }
    let mut page = Map::new();
    page.insert("@type".into(), json!("WebPage"));
    page.insert("@id".into(), json!(url));
    page.insert("url".into(), json!(url));
    page.insert("name".into(), json!(stripv(&o["title"])));
    page.insert("inLanguage".into(), json!("en-US"));
    page.insert("publisher".into(), json!({ "@id": org["@id"] }));
    let d = stripv(&o["description"]);
    if !d.is_empty() {
        page.insert("description".into(), json!(d));
    }
    if truthy(&o["image"]) {
        page.insert(
            "primaryImageOfPage".into(),
            json!({ "@type": "ImageObject", "url": o["image"] }),
        );
    }
    if let Some(iso) = o["updatedAt"]
        .as_str()
        .filter(|s| !s.is_empty())
        .and_then(iso_date)
    {
        page.insert("dateModified".into(), json!(iso));
    }
    let mut extra = vec![];
    if let Some(faq) = o["faq"].as_array().filter(|f| !f.is_empty()) {
        extra.push(json!({ "@type": "FAQPage", "@id": format!("{url}#faq"), "url": url, "mainEntity": faq.iter().map(|x| json!({ "@type": "Question", "name": x["q"], "acceptedAnswer": { "@type": "Answer", "text": x["a"] } })).collect::<Vec<_>>() }));
    }
    if let Some(s) = site.filter(|s| !prefix(s).is_empty()) {
        let id = format!("{url}#breadcrumb");
        extra.push(json!({ "@type": "BreadcrumbList", "@id": id, "itemListElement": [
            { "@type": "ListItem", "position": 1, "name": "Home", "item": format!("{}/", site_origin(s)) },
            { "@type": "ListItem", "position": 2, "name": stripv(&o["title"]), "item": url }] }));
        page.insert("breadcrumb".into(), json!({ "@id": id }));
    }
    let mut graph = vec![Value::Object(org), Value::Object(page)];
    graph.extend(extra);
    json!({ "@context": "https://schema.org", "@graph": graph })
}

static ABS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^https://[^\s"<>]+$"#).expect("re"));
/// schema.org shape check. Returns plain problems; empty = valid.
pub fn check_json_ld(doc: &Value) -> Vec<String> {
    let mut bad: Vec<String> = vec![];
    let Some(o) = doc.as_object() else {
        return vec!["not an object".into()];
    };
    if o.get("@context") != Some(&json!("https://schema.org")) {
        bad.push("@context must be https://schema.org".into());
    }
    let nodes: Vec<Value> = match o.get("@graph") {
        Some(Value::Array(a)) => a.clone(),
        _ => vec![doc.clone()],
    };
    let abs = |u: &Value| u.as_str().is_some_and(|u| ABS.is_match(u));
    let txt = |u: &Value| u.as_str().is_some_and(|u| !js_trim(u).is_empty());
    let ids: Vec<Value> = nodes
        .iter()
        .map(|n| n["@id"].clone())
        .filter(truthy)
        .collect();
    let has = |v: &Value| ids.contains(v);
    for n in &nodes {
        let t = &n["@type"];
        if !txt(t) {
            bad.push("a node has no @type".into());
            continue;
        }
        let t = t.as_str().unwrap_or("");
        if n.get("@id").is_some() && !txt(&n["@id"]) {
            bad.push(format!("{t}: @id must be text"));
        }
        match t {
            "Organization" => {
                if !txt(&n["name"]) {
                    bad.push("Organization.name missing".into());
                }
                if n.get("url").is_some() && !abs(&n["url"]) {
                    bad.push("Organization.url must be an absolute https URL".into());
                }
                if n.get("logo").is_some() && !abs(&n["logo"]) {
                    bad.push("Organization.logo must be an absolute https URL".into());
                }
            }
            "WebPage" => {
                if !txt(&n["name"]) {
                    bad.push("WebPage.name missing".into());
                }
                if !abs(&n["url"]) {
                    bad.push("WebPage.url must be an absolute https URL".into());
                }
                if truthy(&n["publisher"])
                    && truthy(&n["publisher"]["@id"])
                    && !has(&n["publisher"]["@id"])
                {
                    bad.push("WebPage.publisher points at nothing".into());
                }
                if truthy(&n["breadcrumb"]) && !has(&n["breadcrumb"]["@id"]) {
                    bad.push("WebPage.breadcrumb points at nothing".into());
                }
                if n.get("dateModified").is_some()
                    && n["dateModified"].as_str().and_then(iso_date).is_none()
                {
                    bad.push("WebPage.dateModified isn't a date".into());
                }
            }
            "FAQPage" => {
                let Some(me) = n["mainEntity"].as_array().filter(|a| !a.is_empty()) else {
                    bad.push("FAQPage.mainEntity must list questions".into());
                    continue;
                };
                for (i, q) in me.iter().enumerate() {
                    if q["@type"] != "Question" {
                        bad.push(format!(
                            "FAQPage question {}: @type must be Question",
                            i + 1
                        ));
                    }
                    if !txt(&q["name"]) {
                        bad.push(format!("FAQPage question {}: name missing", i + 1));
                    }
                    if q["acceptedAnswer"]["@type"] != "Answer"
                        || !txt(&q["acceptedAnswer"]["text"])
                    {
                        bad.push(format!(
                            "FAQPage question {}: acceptedAnswer must be an Answer with text",
                            i + 1
                        ));
                    }
                }
            }
            "BreadcrumbList" => {
                let Some(it) = n["itemListElement"].as_array().filter(|a| a.len() >= 2) else {
                    bad.push("BreadcrumbList needs at least 2 items".into());
                    continue;
                };
                for (i, x) in it.iter().enumerate() {
                    if x["@type"] != "ListItem" {
                        bad.push(format!("Breadcrumb {}: @type must be ListItem", i + 1));
                    }
                    if x["position"].as_f64() != Some((i + 1) as f64) {
                        bad.push(format!("Breadcrumb {}: position must be {}", i + 1, i + 1));
                    }
                    if !txt(&x["name"]) {
                        bad.push(format!("Breadcrumb {}: name missing", i + 1));
                    }
                    if !abs(&x["item"]) && i < it.len() - 1 {
                        bad.push(format!(
                            "Breadcrumb {}: item must be an absolute https URL",
                            i + 1
                        ));
                    }
                }
            }
            _ => bad.push(format!("unexpected @type {t}")),
        }
    }
    bad
}

// ---- sitemap / robots --------------------------------------------------------------------------------------------------
/// `entries`: `[{url, lastmod?}]`.
pub fn sitemap_xml(entries: &Value) -> String {
    let es = entries.as_array().cloned().unwrap_or_default();
    let rows: Vec<String> = es
        .iter()
        .map(|e| {
            let day = e["lastmod"]
                .as_str()
                .filter(|s| !s.is_empty())
                .and_then(iso_date)
                .map(|d| d[..10].to_string())
                .unwrap_or_default();
            format!(
                "  <url><loc>{}</loc>{}</url>",
                esc_x(&js_str(&e["url"])),
                if day.is_empty() {
                    String::new()
                } else {
                    format!("<lastmod>{day}</lastmod>")
                }
            )
        })
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n{}{}</urlset>\n",
        rows.join("\n"),
        if es.is_empty() { "" } else { "\n" }
    )
}
/// robots.txt for a subdomain we serve whole.
pub fn robots_txt(site: &Value) -> String {
    format!(
        "User-agent: *\nAllow: /\nDisallow: {}/a/\n\nSitemap: {}\n",
        prefix(site),
        sitemap_url(site)
    )
}

// ---- your own domain at a path -----------------------------------------------------------------------------------------
pub fn proxy_base(target: &str, host: &str) -> String {
    format!("https://{target}/lp-site/{host}")
}
/// `(key, label, file)`.
pub const PROXY_HOSTS: [(&str, &str, &str); 4] = [
    ("vercel", "Vercel", "vercel.json"),
    ("netlify", "Netlify", "_redirects"),
    ("cloudflare", "Cloudflare", "Worker"),
    ("nginx", "Nginx", "server block"),
];
/// The exact snippet per host for "send <host><prefix>/… to our pages".
pub fn proxy_snippet(kind: &str, site: &Value, target: &str) -> String {
    let to = proxy_base(target, &host(site));
    let p = prefix(site);
    match kind {
        "vercel" => serde_json::to_string_pretty(&json!({ "rewrites": [{ "source": format!("{p}/:path*"), "destination": format!("{to}/:path*") }] })).unwrap_or_default(),
        "netlify" => format!("{p}/*  {to}/:splat  200!"),
        "nginx" => format!("location {p}/ {{\n  proxy_pass {to}/;\n  proxy_set_header Host {target};\n  proxy_ssl_server_name on;\n  proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;\n}}"),
        _ => format!(
            "// Worker route: {}{p}/*\nexport default {{\n  async fetch(req) {{\n    const u = new URL(req.url);\n    const rest = u.pathname.slice({}.length);\n    return fetch({} + rest + u.search, req);\n  }},\n}};",
            host(site),
            json_str(&p),
            json_str(&to)
        ),
    }
}
