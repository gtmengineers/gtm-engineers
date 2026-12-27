//! Search publishing through the company's connected GitHub or Webflow account.
use super::{
    Search,
    gsc::{ToolError, dig},
    jre, s, str_max,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use gtm_db::effects::{self, Act, Fail, Key, Saved, Who};
use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization;

pub fn matches(re: &str, text: &str) -> bool {
    jre(re, "").is_match(text)
}
pub fn repo_ok(v: &str) -> bool {
    matches(r"^[\w.-]+/[\w.-]+$", v)
}
pub fn traversal(v: &str) -> bool {
    matches(r"(^|/)\.\.(/|$)", v)
}
/// A title as an address: plain a-z where the title is in Latin letters, else its own letters ("合同续签"), which
/// browsers and Google read as they are. `slugFor` in web/src/lib/markdown.ts is the browser's twin.
pub fn slug_for(v: &str) -> String {
    let t: String = v
        .to_lowercase()
        .nfkd()
        .filter(|c| !(('\u{300}'..='\u{36f}').contains(c)))
        .nfc()
        .collect();
    let keep = if jre(r"[\p{L}--\p{Latin}]", "").is_match(&t) {
        r"[^\p{L}\p{M}\p{N}]+"
    } else {
        "[^a-z0-9]+"
    };
    let t = jre(keep, "").replace_all(&t, "-");
    let out: String = t.trim_matches('-').chars().take(80).collect();
    let out = out.trim_end_matches('-');
    if out.is_empty() {
        "page".into()
    } else {
        out.into()
    }
}
/// The same for Webflow, which only takes a-z, 0-9 and dashes: the plain part of the title, and a short code from the
/// whole title so two of them never share an address.
fn ascii_slug(slug: &str) -> String {
    if slug.is_ascii() {
        return slug.to_owned();
    }
    let plain = jre("[^a-z0-9]+", "").replace_all(slug, "-");
    let plain = plain.trim_matches('-');
    let code = &Key::content_revision(&json!(slug))[..6];
    format!("{}-{code}", if plain.is_empty() { "page" } else { plain })
}
pub fn clean_merger(v: &Value) -> Option<String> {
    let t: String = v
        .as_str()?
        .chars()
        .filter(|c| !c.is_ascii_control() && *c != '<' && *c != '>')
        .collect();
    let t = crate::toolkit::js::trim(&t);
    (t.encode_utf16().count() <= 120).then(|| t.into())
}
fn field(v: &Value) -> Option<String> {
    v.as_str()
        .filter(|s| matches(r"^[\w-]{1,60}$", s))
        .map(str::to_owned)
}
pub fn parse_target(t: &Value) -> Option<Value> {
    if !crate::toolkit::js::truthy(&t["found"]) {
        return None;
    }
    if t["kind"] == "github" {
        let repo = str_max(&t["repo"], 200);
        if !repo_ok(&repo) {
            return None;
        }
        let folder = str_max(&t["folder"], 200).trim_matches('/').to_owned();
        let mut fm = serde_json::Map::new();
        for (k, v) in t["frontMatter"].as_object().into_iter().flatten().take(30) {
            if matches(r"^[A-Za-z_][\w-]{0,40}$", k) {
                fm.insert(k.clone(), json!(str_max(v, 200)));
            }
        }
        let branch = str_max(&t["branch"], 100);
        // An HTML site keeps its format and the count of posts found.
        let html = t["format"] == "html";
        let mut out = json!({"kind":"github","found":true,"repo":repo,"branch":if branch.is_empty(){"main"}else{&branch},"folder":if traversal(&folder){""}else{&folder},"ext":if html {"html".into()} else if ["md","mdx","markdown"].contains(&t["ext"].as_str().unwrap_or("")){s(&t["ext"])}else{"md".into()}});
        if html {
            out["format"] = json!("html");
        }
        if let Some(n) = t["posts"].as_f64().filter(|n| *n >= 0.) {
            out["posts"] = crate::toolkit::js::jnum(n.floor());
        }
        out["filename"] = json!(if ["date-slug", "slug", "slug/index"]
            .contains(&t["filename"].as_str().unwrap_or(""))
        {
            s(&t["filename"])
        } else {
            "slug".into()
        });
        out["frontMatter"] = json!(fm);
        out["fmStyle"] = json!(if t["fmStyle"] == "toml" {
            "toml"
        } else {
            "yaml"
        });
        out["alternatives"] = json!([]);
        Some(out)
    } else if t["kind"] == "webflow" {
        let id = str_max(&t["collectionId"], 60);
        if !matches("(?i)^[a-f0-9]{24}$", &id) {
            return None;
        }
        let f = &t["fields"];
        let body = field(&f["body"])?;
        let mut fields = json!({"name":field(&f["name"]).unwrap_or("name".into()),"slug":field(&f["slug"]).unwrap_or("slug".into()),"body":body});
        for k in ["summary", "image", "date", "author"] {
            if let Some(v) = field(&f[k]) {
                fields[k] = json!(v);
            }
        }
        let name = str_max(&t["collectionName"], 100);
        let mut out = json!({"kind":"webflow","found":true,"siteId":str_max(&t["siteId"],60),"siteName":str_max(&t["siteName"],200),"collectionId":id,"collectionName":if name.is_empty(){"Blog"}else{&name},"fields":fields,"alternatives":[]});
        if let Some(slug) = field(&t["collectionSlug"]) {
            out["collectionSlug"] = json!(slug);
        }
        Some(out)
    } else {
        None
    }
}
pub async fn saved_target(search: &Search, company: &str, kind: &str) -> Option<Value> {
    let raw: Value = sqlx::query_scalar(
        "select prefs->'publish_target' from connections where company_id::text=$1 and tool_key=$2",
    )
    .bind(company)
    .bind(kind)
    .fetch_optional(&search.db)
    .await
    .ok()
    .flatten()?;
    let mut t = parse_target(&raw)?;
    if t["kind"] != kind {
        return None;
    }
    let max = if kind == "github" { 12 } else { 50 };
    t["alternatives"] = json!(
        raw["alternatives"]
            .as_array()
            .map(|a| a.iter().take(max).cloned().collect::<Vec<_>>())
            .unwrap_or_default()
    );
    if kind == "github" && raw["posts"].is_number() {
        t["posts"] = raw["posts"].clone();
    }
    if kind == "github" {
        if let Some(n) = raw["newest"].as_str().filter(|n| !n.is_empty()) {
            t["newest"] = json!(crate::toolkit::js::slice(n, 140));
        }
        if let Some(at) = raw["savedAt"]
            .as_str()
            .filter(|a| crate::toolkit::js::parse_date(a).is_some())
        {
            t["savedAt"] = json!(at);
        }
        // Read back from the team's saved place, so it is saved.
        t["saved"] = json!(true);
    }
    if kind == "webflow"
        && let Some(a) = raw["sites"].as_array()
    {
        t["sites"] = json!(a.iter().take(50).collect::<Vec<_>>());
    }
    Some(t)
}
/// Keep a found target (only a usable one). Whether a connection row took it.
pub async fn save_target(search: &Search, company: &str, t: &Value) -> Result<bool, sqlx::Error> {
    if parse_target(t).is_none() {
        return Ok(false);
    }
    let mut keep = t.clone();
    if let Some(m) = keep.as_object_mut() {
        m.remove("repos");
        if t["kind"] == "github" && !t["savedAt"].is_string() {
            let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
            m.insert("savedAt".into(), json!(now));
        }
    }
    for (k, n) in [
        ("alternatives", if t["kind"] == "github" { 12 } else { 50 }),
        ("sites", 50),
    ] {
        if let Some(a) = keep[k].as_array() {
            keep[k] = json!(a.iter().take(n).collect::<Vec<_>>());
        }
    }
    let r = sqlx::query("update connections set prefs=coalesce(prefs,'{}'::jsonb)||jsonb_build_object('publish_target',$3::jsonb) where company_id::text=$1 and tool_key=$2").bind(company).bind(s(&t["kind"])).bind(keep).execute(&search.db).await?;
    Ok(r.rows_affected() > 0)
}
pub fn parse_input(b: &Value) -> Result<Value, String> {
    let kind = s(&b["kind"]);
    if kind != "github" && kind != "webflow" && kind != "wordpress" {
        return Err("Pick GitHub, Webflow or WordPress in publish settings".into());
    }
    let mut settings = json!({});
    for (k, n) in [
        ("repo", 200),
        ("folder", 200),
        ("branch", 100),
        ("site", 200),
        ("collection", 100),
        ("bodyField", 60),
        ("summaryField", 60),
    ] {
        settings[k] = json!(str_max(&b["settings"][k], n));
    }
    if let Some(t) = parse_target(&b["settings"]["target"])
        && t["kind"] == kind
    {
        if kind == "github" {
            for k in ["repo", "branch", "folder"] {
                settings[k] = t[k].clone();
            }
        } else {
            settings["collection"] = t["collectionId"].clone();
        }
        settings["target"] = t;
    }
    let title = str_max(&b["title"], 300);
    let id = str_max(&b["pageId"], 100);
    // a page of theirs is replaced only when they picked it and confirmed it on the page.
    let replace_url = str_max(&b["replaceUrl"], 300);
    let mut replace: Option<String> = None;
    if !replace_url.is_empty()
        && matches(r"^(https?://[^/]+)?/[^\s]*$", &replace_url)
        && !replace_url.contains("..")
    {
        let path = super::article::path_of(&replace_url);
        if kind == "webflow" {
            return Err(format!(
                "We can only add new items in Webflow, not change {path}. Nothing was sent. Copy the text into that page in Webflow, or publish this as a new article"
            ));
        }
        if b["replaceOk"] != json!(true) {
            return Err(format!(
                "Confirm on the page that this replaces your page at {path}"
            ));
        }
        replace = Some(replace_url);
    }
    let keyword = crate::toolkit::js::truthy(&b["keyword"]).then(|| str_max(&b["keyword"], 120));
    if id.is_empty() || title.is_empty() {
        return Err("The page needs a title first".into());
    }
    let markdown = b["markdown"].as_str().unwrap_or("");
    let html = b["html"].as_str().unwrap_or("");
    if kind == "github" {
        if !repo_ok(&normalize_repo(&s(&settings["repo"]))) {
            return Err("Pick a GitHub repository like owner/name in publish settings".into());
        }
        let html_site =
            settings["target"]["kind"] == "github" && settings["target"]["format"] == "html";
        if (if html_site { html } else { markdown }).trim().is_empty() {
            return Err("The page is empty".into());
        }
        if traversal(&s(&settings["folder"])) {
            return Err("Pick a folder inside the repository".into());
        }
    } else if kind == "wordpress" {
        if html.trim().is_empty() {
            return Err("The page is empty".into());
        }
    } else {
        if s(&settings["collection"]).is_empty() {
            return Err("Pick a Webflow collection in publish settings".into());
        }
        if html.trim().is_empty() {
            return Err("The page is empty".into());
        }
    }
    // Never a page with a blank or leftover filler in it (the editor blocks approval; this is the last look).
    if let Some(l) = super::article::leftovers_in_text(&format!("{html}\n{markdown}")).first() {
        return Err(if l == super::article::NO_TEXT {
            "The page has no text yet. Write it in the editor, then publish".to_owned()
        } else if l.starts_with('[') {
            format!(
                "The page still has a blank to fill in ({l}). Fix it in the editor, then publish"
            )
        } else {
            format!("The page still has leftover text (“{l}”). Fix it in the editor, then publish")
        });
    }
    let slug = str_max(&b["slug"], 200);
    let slug = slug_for(if slug.is_empty() { &title } else { &slug });
    let slug = if kind == "webflow" {
        ascii_slug(&slug)
    } else {
        slug
    };
    let images: Vec<Value> = b["images"]
        .as_array()
        .into_iter()
        .flatten()
        .take(20)
        .map(|x| json!({"key":str_max(&x["key"],300),"path":str_max(&x["path"],120)}))
        .filter(|x| {
            !s(&x["key"]).is_empty()
                && matches(r"^images/[a-z0-9-]+\.(png|jpg|webp)$", &s(&x["path"]))
        })
        .collect();
    let mut out = json!({"kind":kind,"pageId":id,"title":title,"meta":str_max(&b["meta"],400),"slug":slug,"markdown":markdown,"html":html,"settings":settings,"images":images});
    if let Some(r) = replace {
        out["replaceUrl"] = json!(r);
    }
    if let Some(k) = keyword {
        out["keyword"] = json!(k);
    }
    Ok(out)
}
fn normalize_repo(s: &str) -> String {
    s.strip_prefix("https://github.com/")
        .unwrap_or(s)
        .strip_suffix(".git")
        .unwrap_or(s.strip_prefix("https://github.com/").unwrap_or(s))
        .into()
}
pub fn post_path(t: &Value, slug: &str, day: &str) -> String {
    let ext = t["ext"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("md")
        .trim_start_matches('.');
    let name = match t["filename"].as_str() {
        Some("date-slug") => format!("{day}-{slug}.{ext}"),
        Some("slug/index") => format!("{slug}/index.{ext}"),
        _ => format!("{slug}.{ext}"),
    };
    let folder = t["folder"].as_str().unwrap_or("").trim_matches('/');
    if folder.is_empty() {
        name
    } else {
        format!("{folder}/{name}")
    }
}
fn found(v: &Value, k: &str) -> Value {
    dig(v, k, 5).unwrap_or(Value::Null)
}
fn refused(m: impl Into<String>) -> ToolError {
    ToolError::new("refused", m)
}
/// An answer that doesn't say whether the page was made.
const UNSURE: &str = "unsure";
fn unsure(m: &str) -> ToolError {
    ToolError::new(UNSURE, m)
}
fn fail_of(e: ToolError) -> Fail {
    if e.code == UNSURE {
        return Fail::Uncertain(e.message);
    }
    match e.detail {
        Some(d) if Fail::from_text(d.clone()).is_uncertain() => Fail::Uncertain(e.message),
        _ => Fail::Refused(format!("{}\u{0}{}", e.code, e.message)),
    }
}
fn error_of(a: &Act) -> ToolError {
    match a {
        Act::Refused(w) => match w.split_once('\u{0}') {
            Some(("not_connected", m)) => ToolError::new("not_connected", m),
            Some(("not_configured", m)) => ToolError::new("not_configured", m),
            Some(("no_access", m)) => ToolError::new("no_access", m),
            Some((_, m)) => refused(m),
            None => refused(w.clone()),
        },
        a => refused(a.why()),
    }
}

/// The pull request on one of our branches: (link, number, still useful). None: there is none.
async fn pr_on(
    search: &Search,
    company: &str,
    repo: &str,
    head: &str,
) -> Result<Option<(String, Value, bool)>, ToolError> {
    let (owner, name) = repo.split_once('/').unwrap_or(("", ""));
    let v = search
        .run_tool(
            company,
            "github",
            "GITHUB_LIST_PULL_REQUESTS",
            &json!({ "owner": owner, "repo": name, "head": format!("{owner}:{head}"), "state": "all", "per_page": 5 }),
        )
        .await?;
    let Some(list) = v.as_array() else {
        return Err(unsure("GitHub didn't list the pull requests"));
    };
    Ok(list.iter().find(|p| s(&p["head"]["ref"]) == head).map(|p| {
        (
            s(&p["html_url"]),
            p["number"].clone(),
            p["state"] != "closed" || !p["merged_at"].is_null(),
        )
    }))
}

/// One thing made on their site, once per target and approved content: a retry or another window gets the
/// saved result. After a lost answer the site is asked first; when it can't say, the person checks. A pull request
/// they closed without merging may be opened again by the next yes.
struct Once<'a> {
    search: &'a Search,
    company: &'a str,
    kind: &'a str,
    target: &'a str,
    rev: String,
    what: String,
    input: Value,
}
impl Once<'_> {
    async fn go<F, Fut, G, Gut>(&self, look: G, make: F) -> Result<Value, ToolError>
    where
        F: Fn(String) -> Fut,
        Fut: Future<Output = Result<Value, ToolError>>,
        G: Fn(Saved) -> Gut,
        Gut: Future<Output = Result<Option<(Value, bool)>, ToolError>>,
    {
        let db = &self.search.db;
        let wrong = |e: sqlx::Error| {
            eprintln!("{} claim: {e}", self.kind);
            refused("Couldn't start that. Try again in a minute")
        };
        for n in 1..=30 {
            let rev = if n == 1 {
                self.rev.clone()
            } else {
                format!("{}:{n}", self.rev)
            };
            let key = Key::new(self.company, self.kind, self.target, &rev);
            // Our own name on what is made, the same for every try of this revision.
            let tag =
                Key::content_revision(&json!([self.company, self.target, rev]))[..6].to_owned();
            let mut input = self.input.clone();
            input["tag"] = json!(tag);
            let who = Who::approval(None, self.target);
            for again in [true, false] {
                let a = effects::act(db, &key, &who, &self.what, &input, |_| async {
                    let v = make(tag.clone()).await.map_err(fail_of)?;
                    let id = [&v["prUrl"], &v["itemId"], &v["postId"]]
                        .into_iter()
                        .find(|x| !x.is_null())
                        .map(s);
                    Ok((id, v))
                })
                .await
                .map_err(wrong)?;
                match &a {
                    Act::Did(_, v) => return Ok(v.clone()),
                    Act::Already(x) => match look(x.clone()).await {
                        Ok(Some((_, false))) => break,
                        _ => return Ok(x.result.clone()),
                    },
                    Act::Uncertain(_) => {
                        let open = effects::open_for(db, self.company, self.kind, self.target)
                            .await
                            .map_err(wrong)?;
                        let Some(x) = open.filter(|_| again) else {
                            return Err(error_of(&a));
                        };
                        match look(x.clone()).await {
                            Ok(Some((v, _))) => {
                                effects::settle_found(db, self.company, &x.id, None, &v)
                                    .await
                                    .map_err(wrong)?;
                            }
                            Ok(None) if x.age > effects::SETTLE_SECONDS => {
                                effects::settle_not_found(db, self.company, &x.id)
                                    .await
                                    .map_err(wrong)?;
                            }
                            _ => return Err(error_of(&a)),
                        }
                    }
                    _ => return Err(error_of(&a)),
                }
            }
        }
        Err(refused("This page was opened and closed too many times"))
    }
}

pub const PAGE_KIND: &str = "search.publish";
pub const TEST_KIND: &str = "search.test_page";

/// Publish an approved page, once per page, place and content.
pub async fn publish(
    search: &Search,
    store: &gtm_files::Store,
    company: &str,
    i: &Value,
) -> Result<Value, ToolError> {
    let set = &i["settings"];
    let place = json!([
        i["kind"],
        normalize_repo(&s(&set["repo"])),
        set["branch"],
        set["folder"],
        set["target"]["folder"],
        set["collection"],
        set["target"]["collectionId"]
    ]);
    let content = json!([
        i["title"],
        i["meta"],
        i["slug"],
        i["markdown"],
        i["html"],
        i["replaceUrl"],
        i["images"]
    ]);
    let page = s(&i["pageId"]);
    let once = Once {
        search,
        company,
        kind: PAGE_KIND,
        target: &page,
        rev: Key::content_revision(&json!([place, content])),
        what: format!("Publish “{}”", s(&i["title"])),
        input: json!({ "kind": i["kind"], "title": i["title"], "slug": i["slug"], "repo": normalize_repo(&s(&set["repo"])), "place": place,
            "collection": set["target"]["collectionId"], "stem": i["slug"] }),
    };
    once.go(
        |x| async move { look_for(search, company, &x).await },
        |tag| async move { make_page(search, store, company, i, &tag).await },
    )
    .await
}

/// Is what this claim made (or may have made) there? With whether it still stands.
async fn look_for(
    search: &Search,
    company: &str,
    x: &Saved,
) -> Result<Option<(Value, bool)>, ToolError> {
    let i = &x.input;
    if i["kind"] == "github" {
        let head = match x.result["branch"].as_str() {
            Some(b) => b.to_owned(),
            None => format!("gtm/{}-{}", s(&i["stem"]), s(&i["tag"])),
        };
        return Ok(pr_on(search, company, &s(&i["repo"]), &head)
            .await?
            .map(|(url, number, stands)| {
                (
                    json!({ "kind": "github", "prUrl": url, "number": number, "branch": head, "path": x.result["path"] }),
                    stands,
                )
            }));
    }
    if x.state == "done" {
        return Ok(None);
    }
    // One made by an earlier claim isn't this one.
    let known: Vec<String> = sqlx::query_scalar(
        "select result_id from external_actions where company_id = $1::uuid and kind = $2 and state = 'done' and result_id is not null",
    )
    .bind(company)
    .bind(PAGE_KIND)
    .fetch_all(&search.db)
    .await
    .map_err(|e| refused(e.to_string()))?;
    let slug = s(&i["slug"]);
    if i["kind"] == "wordpress" {
        return Ok(super::wordpress::find_draft(search, company, &slug, &known)
            .await?
            .map(|v| (v, true)));
    }
    let col = s(&i["collection"]);
    if col.is_empty() {
        return Err(unsure("No collection to look in"));
    }
    for page in 0..50 {
        let v = search
            .run_tool(
                company,
                "webflow",
                "WEBFLOW_LIST_COLLECTION_ITEMS",
                &json!({ "collection_id": col, "limit": 100, "offset": page * 100 }),
            )
            .await?;
        let Some(items) = v["items"].as_array() else {
            return Err(unsure("Webflow didn't list the collection"));
        };
        if let Some(it) = items
            .iter()
            .find(|it| s(&it["fieldData"]["slug"]) == slug && !known.contains(&s(&it["id"])))
        {
            return Ok(Some((
                json!({ "kind": "webflow", "itemId": s(&it["id"]), "slug": slug }),
                true,
            )));
        }
        if items.len() < 100 {
            return Ok(None);
        }
    }
    Err(unsure("Too many items to look through"))
}

/// The public path a Markdown file is usually served at ("src/content/blog/2026-01-02-x.md" → "blog/x").
fn served_at(file: &str) -> Option<String> {
    let f = file.to_lowercase();
    let f = [".md", ".mdx", ".markdown"]
        .iter()
        .find_map(|e| f.strip_suffix(e))?;
    let mut f = f
        .strip_suffix("/index")
        .or_else(|| f.strip_suffix("/_index"))
        .unwrap_or(f);
    while let Some(x) = ["src/", "content/", "pages/", "_pages/", "public/", "app/"]
        .iter()
        .find_map(|r| f.strip_prefix(r))
    {
        f = x;
    }
    let f = f
        .strip_prefix("_posts/")
        .map_or_else(|| f.to_owned(), |x| format!("blog/{x}"));
    Some(
        jre(r"(^|/)\d{4}-\d{2}-\d{2}-([^/]+)$", "")
            .replace(&f, "$1$2")
            .into_owned(),
    )
}
/// The file behind one of their addresses: the one served there, else the one post in the publishing folder with that
/// name. None when there's no such file or more than one.
pub fn file_behind(files: &[String], url: &str, folder: &str) -> Option<String> {
    let path = percent(&super::article::path_of(url)).to_lowercase();
    let path = path.trim_matches('/');
    let name = path.rsplit('/').next().filter(|n| !n.is_empty())?;
    let one = |hit: &dyn Fn(&str, &str) -> bool| {
        let mut m = files
            .iter()
            .filter(|f| served_at(f).is_some_and(|at| hit(f, &at)));
        m.next().filter(|_| m.next().is_none()).cloned()
    };
    let inside = format!("{}/", folder.trim_matches('/').to_lowercase());
    one(&|_, at| at == path).or_else(|| {
        one(&|f, at| {
            inside.len() > 1
                && f.to_lowercase().starts_with(&inside)
                && at.rsplit('/').next() == Some(name)
        })
    })
}
fn percent(s: &str) -> String {
    percent_encoding::percent_decode_str(s)
        .decode_utf8_lossy()
        .into_owned()
}
/// Where the page goes in their repository, and its address: the file behind the page they confirmed replacing, else a
/// new file whose name nothing there has yet ("renewals-2").
pub fn pick_path(files: &[String], i: &Value, day: &str) -> Result<(String, String), String> {
    let settings = &i["settings"];
    let t = if settings["target"].is_object() {
        settings["target"].clone()
    } else {
        let f = s(&settings["folder"]);
        json!({ "folder": if f.is_empty() { "content/blog".into() } else { f } })
    };
    let slug = s(&i["slug"]);
    let url = s(&i["replaceUrl"]);
    if !url.is_empty() {
        let page = super::article::path_of(&url);
        return file_behind(files, &url, &s(&t["folder"]))
            .map(|f| (f, slug))
            .ok_or_else(|| {
                format!(
                    "We couldn't find the Markdown file behind {page} in your repository, so nothing was sent. Download the page and put it in place yourself, or publish it as a new article"
                )
            });
    }
    let dated = t["filename"] == "date-slug";
    let has = |path: &str| {
        // A dated name is taken on any day.
        let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
        files.iter().any(|f| {
            f.eq_ignore_ascii_case(path)
                || (dated
                    && f.rsplit_once('/').unwrap_or(("", f)).0 == dir
                    && f.rsplit('/').next().and_then(|n| n.get(11..)) == name.get(11..))
        })
    };
    let mut n = 1;
    loop {
        let sl = if n == 1 {
            slug.clone()
        } else {
            format!("{slug}-{n}")
        };
        let path = post_path(&t, &sl, day);
        if !has(&path) {
            return Ok((path, sl));
        }
        n += 1;
    }
}
/// The branch pages go to: the one picked, else the repository's own.
async fn branch_of(search: &Search, company: &str, i: &Value) -> Result<String, ToolError> {
    let branch = s(&i["settings"]["branch"]);
    if !branch.is_empty() {
        return Ok(branch);
    }
    let repo = normalize_repo(&s(&i["settings"]["repo"]));
    let (owner, name) = repo.split_once('/').unwrap_or(("", ""));
    let r = search
        .run_tool(
            company,
            "github",
            "GITHUB_GET_A_REPOSITORY",
            &json!({"owner":owner,"repo":name}),
        )
        .await?;
    Ok(found(&r, "default_branch")
        .as_str()
        .unwrap_or("main")
        .into())
}
/// `pick_path` with the repository's files read first (nothing is written): never over a page that is there already.
async fn place_for(
    search: &Search,
    company: &str,
    i: &Value,
    branch: &str,
) -> Result<(String, String), ToolError> {
    let repo = normalize_repo(&s(&i["settings"]["repo"]));
    let (owner, name) = repo.split_once('/').unwrap_or(("", ""));
    let tree = search
        .run_tool(
            company,
            "github",
            "GITHUB_GET_A_TREE",
            &json!({ "owner": owner, "repo": name, "tree_sha": branch, "recursive": "true" }),
        )
        .await?;
    let list = found(&tree, "tree");
    let Some(list) = list.as_array() else {
        return Err(refused(
            "GitHub didn't list the files in your repository, so nothing was sent. Try again in a minute",
        ));
    };
    if found(&tree, "truncated") == json!(true) {
        return Err(refused(
            "Your repository is too big for GitHub to list, so we can't check the page is new. Nothing was sent. Download the page and add it yourself",
        ));
    }
    let files: Vec<String> = list
        .iter()
        .filter(|x| x["type"] == "blob")
        .map(|x| s(&x["path"]))
        .collect();
    pick_path(
        &files,
        i,
        &chrono::Utc::now().format("%Y-%m-%d").to_string(),
    )
    .map_err(refused)
}

/// A file of theirs as it is now. Nothing is replaced when it can't be read whole.
async fn page_text(
    search: &Search,
    company: &str,
    (owner, name, branch): (&str, &str, &str),
    path: &str,
) -> Result<String, ToolError> {
    let d = search
        .run_tool(
            company,
            "github",
            "GITHUB_GET_REPOSITORY_CONTENT",
            &json!({"owner":owner,"repo":name,"path":path,"ref":branch}),
        )
        .await?;
    let raw = s(&found(&d, "content"));
    let text = if found(&d, "encoding") == "base64" {
        let raw: String = raw.split_whitespace().collect();
        STANDARD
            .decode(raw)
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
    } else {
        Some(raw)
    };
    text.filter(|t| !t.is_empty()).ok_or_else(|| {
        refused(format!(
            "GitHub didn't give us the page as it is now ({path}), so nothing was sent. Try again in a minute"
        ))
    })
}

async fn make_page(
    search: &Search,
    store: &gtm_files::Store,
    company: &str,
    i: &Value,
    tag: &str,
) -> Result<Value, ToolError> {
    let settings = &i["settings"];
    let target = &settings["target"];
    let title = s(&i["title"]);
    let meta = s(&i["meta"]);
    let slug = s(&i["slug"]);
    // WordPress: a draft post the customer reviews and publishes in WordPress.
    if i["kind"] == "wordpress" {
        return super::wordpress::create_draft(
            search,
            company,
            &title,
            &s(&i["html"]),
            &slug,
            &meta,
        )
        .await;
    }
    if i["kind"] == "github" && target["kind"] == "github" && target["format"] == "html" {
        // Publishing into a plain HTML site (the app's publish-html.ts) isn't in this version yet.
        return Err(ToolError::new(
            "refused",
            "Publishing to an HTML site isn't available here yet. Publish from Markdown, or download the page",
        ));
    }
    if i["kind"] == "github" {
        let repo = normalize_repo(&s(&settings["repo"]));
        let (owner, name) = repo.split_once('/').unwrap_or(("", ""));
        let branch = branch_of(search, company, i).await?;
        let (path, slug) = place_for(search, company, i, &branch).await?;
        let replaces = !s(&i["replaceUrl"]).is_empty();
        // The same branch for every try of this approved page: GitHub takes one pull request per branch.
        let stem = s(&i["slug"]);
        let head = format!("gtm/{stem}-{tag}");
        let mut markdown = s(&i["markdown"]);
        if slug != stem {
            // The address in the page's own header follows the file's.
            let own = jre(
                &format!(
                    r#"^(slug\s*[:=]\s*["']?){}(["']?\s*)$"#,
                    regex::escape(&stem)
                ),
                "m",
            );
            markdown = own
                .replace(&markdown, |c: &regex::Captures| {
                    format!("{}{slug}{}", &c[1], &c[2])
                })
                .into_owned();
        }
        let mut kept = vec![];
        if replaces {
            // Their page keeps its own header and imports; only its text is new.
            let was = page_text(search, company, (owner, name, &branch), &path).await?;
            let k = super::page_header::replace_text(
                &was,
                &markdown,
                &s(&i["title"]),
                &meta,
                path.to_lowercase().ends_with(".mdx"),
                chrono::Utc::now(),
            )
            .map_err(refused)?;
            (markdown, kept) = (k.text, k.notes);
        }
        let mut upserts = vec![json!({"path":path,"content":markdown,"encoding":"utf-8"})];
        for im in i["images"].as_array().into_iter().flatten() {
            let key = s(&im["key"]);
            if !key.starts_with(&crate::infographics::company_prefix(company)) {
                continue;
            }
            if let Some(data) = store.read(&key).await {
                let dir = path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
                upserts.push(json!({"path":if dir.is_empty(){s(&im["path"])}else{format!("{dir}/{}",s(&im["path"]))},"content":STANDARD.encode(data),"encoding":"base64"}));
            }
        }
        search.run_tool(company,"github","GITHUB_COMMIT_MULTIPLE_FILES",&json!({"owner":owner,"repo":name,"branch":head,"base_branch":branch,"message":super::str_max(&json!(format!("{} {title}", if replaces { "Replace" } else { "Add" })),120),"upserts":upserts})).await?;
        let body = format!(
            "**{title}**\n\n{}{}Approved for publishing. Merge this pull request to put the page live.",
            if meta.is_empty() {
                String::new()
            } else {
                format!("{meta}\n\n")
            },
            if replaces {
                format!(
                    "This replaces the text of `{path}`. {} Check the difference before merging.\n\n",
                    kept.join(" ")
                )
            } else {
                String::new()
            }
        );
        let pr=search.run_tool(company,"github","GITHUB_CREATE_A_PULL_REQUEST",&json!({"owner":owner,"repo":name,"title":str_max(&i["title"],200),"head":head,"base":branch,"body":body,"draft":false})).await?;
        let url = s(&found(&pr, "html_url"));
        if !url.starts_with("https://github.com/") {
            return Err(unsure(
                "GitHub didn't confirm the pull request. Check the repository",
            ));
        }
        return Ok(
            json!({"kind":"github","prUrl":url,"number":found(&pr,"number"),"branch":head,"path":path,"slug":slug}),
        );
    }
    let t = if target.is_object() {
        target.clone()
    } else {
        legacy_webflow(search, company, settings).await?
    };
    let f = &t["fields"];
    let mut fields = json!({});
    fields[f["name"].as_str().unwrap_or("name")] = json!(title);
    fields[f["slug"].as_str().unwrap_or("slug")] = json!(slug);
    fields[f["body"].as_str().unwrap_or("post-body")] = i["html"].clone();
    if let Some(k) = f["summary"].as_str()
        && !meta.is_empty()
    {
        fields[k] = json!(meta);
    }
    if let Some(k) = f["date"].as_str() {
        fields[k] = json!(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
    }
    if !crate::toolkit::js::truthy(&fields["name"]) || !crate::toolkit::js::truthy(&fields["slug"])
    {
        return Err(refused("The page needs a name and a slug for Webflow"));
    }
    let data = search
        .run_tool(
            company,
            "webflow",
            "WEBFLOW_CREATE_LIVE_COLLECTION_ITEM",
            &json!({"collection_id":t["collectionId"],"field_data":fields}),
        )
        .await?;
    let id = s(&found(&data, "id"));
    if id.is_empty() {
        return Err(unsure(
            "Webflow didn't confirm the new item. Check the collection",
        ));
    }
    let fd = dig(&data, "fieldData", 5)
        .or_else(|| dig(&data, "field_data", 5))
        .unwrap_or(Value::Null);
    let mut out = json!({"kind":"webflow","itemId":id,"slug":fd["slug"].as_str().unwrap_or(&slug),"collection":t["collectionName"]});
    if let Some(v) = t.get("collectionSlug") {
        out["collectionSlug"] = v.clone();
    }
    Ok(out)
}
async fn legacy_webflow(search: &Search, company: &str, s: &Value) -> Result<Value, ToolError> {
    let mut id = super::s(&s["collection"]);
    let mut name = id.clone();
    let mut site = super::s(&s["site"]);
    let mut slug = Value::Null;
    if !matches("(?i)^[a-f0-9]{24}$", &id) {
        if !matches("(?i)^[a-f0-9]{24}$", &site) {
            let data = search
                .run_tool(company, "webflow", "WEBFLOW_LIST_WEBFLOW_SITES", &json!({}))
                .await?;
            let list = found(&data, "sites");
            let list = list.as_array().cloned().unwrap_or_default();
            let want = super::clean_domain(&site);
            let hit = list
                .iter()
                .find(|x| {
                    let mut hosts = vec![
                        super::clean_domain(&super::s(&x["previewUrl"])),
                        format!("{}.webflow.io", super::s(&x["shortName"]).to_lowercase()),
                        super::s(&x["shortName"]).to_lowercase(),
                        super::s(&x["displayName"]).to_lowercase(),
                    ];
                    for d in x["customDomains"].as_array().into_iter().flatten() {
                        hosts.push(super::clean_domain(&super::s(d.get("url").unwrap_or(d))));
                    }
                    hosts.contains(&want)
                })
                .or_else(|| if list.len() == 1 { list.first() } else { None });
            site=hit.map(|x|super::s(&x["id"])).filter(|x|!x.is_empty()).ok_or_else(||refused(if want.is_empty(){"Pick your Webflow site in publish settings".into()}else{format!("Your Webflow account has no site for {want}. Check the site in publish settings")}))?;
        }
        let data = search
            .run_tool(
                company,
                "webflow",
                "WEBFLOW_LIST_COLLECTIONS",
                &json!({"site_id":site}),
            )
            .await?;
        let cols = found(&data, "collections");
        let want = id.to_lowercase().trim().to_owned();
        let c=cols.as_array().into_iter().flatten().find(|x|["displayName","singularName","slug"].iter().any(|k|super::s(&x[k]).to_lowercase().trim()==want)).ok_or_else(||refused(format!("Your Webflow site has no collection called “{id}”. Check the collection in publish settings")))?;
        id = super::s(&c["id"]);
        name = c["displayName"].as_str().unwrap_or(&name).into();
        slug = c["slug"].clone();
    }
    let mut body = super::s(&s["bodyField"]);
    let mut summary = super::s(&s["summaryField"]);
    if body.is_empty() {
        let data = search
            .run_tool(
                company,
                "webflow",
                "WEBFLOW_GET_COLLECTION",
                &json!({"collection_id":id}),
            )
            .await
            .unwrap_or(Value::Null);
        let fields = found(&data, "fields");
        body = fields
            .as_array()
            .into_iter()
            .flatten()
            .find(|f| f["type"] == "RichText")
            .map(|f| super::s(&f["slug"]))
            .unwrap_or("post-body".into());
        if summary.is_empty() {
            summary = fields
                .as_array()
                .into_iter()
                .flatten()
                .find(|f| {
                    f["type"] == "PlainText"
                        && jre("summary|excerpt|description|meta", "i")
                            .is_match(&super::s(&f["slug"]))
                })
                .map(|f| super::s(&f["slug"]))
                .unwrap_or_default();
        }
    }
    let mut out = json!({"collectionId":id,"collectionName":name,"fields":{"name":"name","slug":"slug","body":body}});
    if !summary.is_empty() {
        out["fields"]["summary"] = json!(summary);
    }
    if !slug.is_null() {
        out["collectionSlug"] = slug;
    }
    Ok(out)
}

/// What publishing would add to or replace on their site, before anything is sent (the app's `previewPage`).
/// Nothing is written. Null for Webflow and WordPress.
pub async fn preview(search: &Search, company: &str, i: &Value) -> Result<Value, ToolError> {
    if i["kind"] != "github" || i["settings"]["target"]["format"] == "html" {
        return Ok(Value::Null);
    }
    let branch = branch_of(search, company, i).await?;
    let (path, _) = place_for(search, company, i, &branch).await?;
    Ok(json!({ "path": path, "files": [path], "changes": [] }))
}

/// A GitHub pull request link: (owner, repo, number), or None.
pub fn pr_ref(url: &str) -> Option<(String, String, u32)> {
    let c = jre(
        r"^https://github\.com/([\w.-]+)/([\w.-]+)/pull/(\d{1,7})/?$",
        "",
    )
    .captures(crate::toolkit::js::trim(url))?;
    Some((c[1].to_owned(), c[2].to_owned(), c[3].parse().ok()?))
}
/// Where a published page's pull request stands: open, merged, closed or unknown.
pub async fn pr_status(
    search: &Search,
    company: &str,
    (owner, repo, number): &(String, String, u32),
) -> Result<&'static str, ToolError> {
    let args = json!({ "owner": owner, "repo": repo, "pull_number": number });
    let pr = search
        .run_tool(company, "github", "GITHUB_GET_A_PULL_REQUEST", &args)
        .await?;
    let state = crate::toolkit::js::string(&found(&pr, "state")).to_lowercase();
    let state = if found(&pr, "state").is_null() {
        String::new()
    } else {
        state
    };
    let merged = found(&pr, "merged");
    let merged_at = dig(&pr, "merged_at", 5);
    if merged == json!(true)
        || merged_at
            .as_ref()
            .and_then(Value::as_str)
            .is_some_and(|x| !x.is_empty())
    {
        return Ok("merged");
    }
    if state == "open" {
        return Ok("open");
    }
    if state != "closed" {
        return Ok("unknown");
    }
    if merged == json!(false) || merged_at == Some(Value::Null) {
        return Ok("closed");
    }
    match search
        .run_tool(
            company,
            "github",
            "GITHUB_CHECK_IF_A_PULL_REQUEST_HAS_BEEN_MERGED",
            &args,
        )
        .await
    {
        Ok(m) => {
            let v = dig(&m, "merged", 5)
                .filter(|v| !v.is_null())
                .or_else(|| dig(&m, "is_merged", 5));
            Ok(match v {
                Some(Value::Bool(true)) => "merged",
                Some(Value::Bool(false)) => "closed",
                _ => "unknown",
            })
        }
        Err(_) => Ok("unknown"),
    }
}

pub const TEST_PR_TITLE: &str = "Test page from GTM Engineers (close without merging)";
/// Open the test pull request on the saved place (a Markdown site): a sample page to check where new pages go and how
/// they look. The app's `sendTestPage`.
pub async fn send_test_page(search: &Search, company: &str, t: &Value) -> Result<Value, ToolError> {
    if t["format"] == "html" {
        return Err(refused(
            "Test pages for HTML sites aren't available here yet. Publish from Markdown",
        ));
    }
    let repo = s(&t["repo"]);
    let once = Once {
        search,
        company,
        kind: TEST_KIND,
        target: &repo,
        rev: Key::content_revision(&json!([t["folder"], t["branch"], t["ext"], t["filename"]])),
        what: format!("Test pull request in {repo}"),
        input: json!({ "kind": "github", "repo": repo, "stem": "test-page" }),
    };
    once.go(
        |x| async move { look_for(search, company, &x).await },
        |tag| async move { make_test_page(search, company, t, &tag).await },
    )
    .await
}
async fn make_test_page(
    search: &Search,
    company: &str,
    t: &Value,
    tag: &str,
) -> Result<Value, ToolError> {
    let repo = s(&t["repo"]);
    let (owner, name) = repo.split_once('/').unwrap_or(("", ""));
    let slug = format!("test-page-from-gtm-engineers-{tag}");
    let path = post_path(t, &slug, &chrono::Utc::now().format("%Y-%m-%d").to_string());
    let title = "Test page from GTM Engineers";
    let meta = "A sample page to check where new pages go and how they look on your site.";
    let markdown = format!(
        "---\ntitle: \"{title}\"\ndescription: \"{meta}\"\nslug: \"{slug}\"\n---\n\nThis is a test page from GTM Engineers. It shows where new pages go on your site and how they look in your layout.\n\n## What to check\n\nThe page sits in the same folder as your other posts, and uses your header, menu, footer and styles.\n\nClose this pull request without merging. Approved pages arrive the same way, one pull request each.\n"
    );
    let branch = s(&t["branch"]);
    let base = if branch.is_empty() {
        "main".to_owned()
    } else {
        branch
    };
    let head = format!("gtm/test-page-{tag}");
    search
        .run_tool(
            company,
            "github",
            "GITHUB_COMMIT_MULTIPLE_FILES",
            &json!({"owner":owner,"repo":name,"branch":head,"base_branch":base,"message":"Add a test page","upserts":[{"path":path,"content":markdown,"encoding":"utf-8"}]}),
        )
        .await?;
    let body = format!(
        "A test page from GTM Engineers, to check where new pages go and how they look on your site. No article and nothing else changed.\n\nFiles:\n- `{path}`\n\n**Close this pull request without merging.**"
    );
    let pr = search
        .run_tool(
            company,
            "github",
            "GITHUB_CREATE_A_PULL_REQUEST",
            &json!({"owner":owner,"repo":name,"title":TEST_PR_TITLE,"head":head,"base":base,"body":body,"draft":false}),
        )
        .await?;
    let url = s(&found(&pr, "html_url"));
    if !url.starts_with("https://github.com/") {
        return Err(unsure(
            "GitHub didn't confirm the pull request. Check the repository",
        ));
    }
    let number = found(&pr, "number");
    Ok(
        json!({ "prUrl": url, "number": if number.is_number() { number } else { Value::Null }, "path": path, "branch": head }),
    )
}
