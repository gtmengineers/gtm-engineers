//! Blog discovery and GitHub pickers. All requests use Search::run_tool.
use super::{
    Search,
    gsc::{ToolError, dig},
    jre,
    publish::{matches, repo_ok},
    s,
};
use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
use gtm_connections::google_ads::locale_cmp;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    sync::{LazyLock, Mutex},
    time::Instant,
};
fn get(v: &Value, k: &str) -> Value {
    dig(v, k, 5).unwrap_or(Value::Null)
}
fn arr(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}
pub fn host(v: &Value) -> String {
    let d = super::clean_domain(&s(v).trim().to_lowercase());
    d.split(['?', '#']).next().unwrap_or("").into()
}
fn lc(v: &Value) -> String {
    s(v).trim().to_lowercase()
}
fn list(v: &Value, keys: &[&str]) -> Vec<Value> {
    if v.is_array() {
        arr(v)
    } else {
        keys.iter()
            .find_map(|k| dig(v, k, 5))
            .map(|v| arr(&v))
            .unwrap_or_default()
    }
}
fn to_repo(v: &Value) -> Value {
    let full = s(&v["full_name"]);
    json!({"full":full,"name":v["name"].as_str().unwrap_or(full.split('/').nth(1).unwrap_or("")),"homepage":v["homepage"].as_str().unwrap_or(""),"branch":v["default_branch"].as_str().unwrap_or("main"),"pushed":v["pushed_at"].as_str().unwrap_or(""),"private":crate::toolkit::js::truthy(&v["private"])})
}
type RepoCache = HashMap<(String, String, String), (Instant, Vec<Value>)>;
static CACHE: LazyLock<Mutex<RepoCache>> = LazyLock::new(|| Mutex::new(HashMap::new()));
pub async fn repos(search: &Search, company: &str, fresh: bool) -> Result<Vec<Value>, ToolError> {
    let key = (
        search
            .db
            .connect_options()
            .get_database()
            .unwrap_or("")
            .into(),
        search.composio_base.clone(),
        company.into(),
    );
    if !fresh
        && let Some((at, v)) = CACHE.lock().ok().and_then(|c| c.get(&key).cloned())
        && at.elapsed().as_secs() < 300
    {
        return Ok(v);
    }
    let mut out: Vec<Value> = vec![];
    for page in 1..=10 {
        let raw = search
            .run_tool(
                company,
                "github",
                "GITHUB_LIST_REPOSITORIES_FOR_THE_AUTHENTICATED_USER",
                &json!({"per_page":100,"sort":"pushed","page":page}),
            )
            .await;
        let raw = match raw {
            Ok(v) => v,
            Err(e) if page == 1 => return Err(e),
            Err(_) => break,
        };
        let rows = list(&raw, &["repositories", "items", "data", "details"]);
        let rows: Vec<_> = rows
            .into_iter()
            .filter(|r| crate::toolkit::js::truthy(&r["full_name"]))
            .collect();
        let before = out.len();
        merge(&mut out, &rows);
        if rows.len() < 100 || before == out.len() {
            break;
        }
    }
    let orgs = search
        .run_tool(
            company,
            "github",
            "GITHUB_LIST_ORGANIZATIONS_FOR_THE_AUTHENTICATED_USER",
            &json!({"per_page":100,"page":1}),
        )
        .await
        .unwrap_or(Value::Null);
    let seen: HashSet<String> = out
        .iter()
        .map(|r| s(&r["full"]).split('/').next().unwrap_or("").to_lowercase())
        .collect();
    for org in list(&orgs, &["organizations", "items", "data", "details"])
        .iter()
        .map(|o| s(&o["login"]))
        .filter(|o| !o.is_empty() && !seen.contains(&o.to_lowercase()))
        .take(20)
    {
        for page in 1..=5 {
            let Ok(raw) = search
                .run_tool(
                    company,
                    "github",
                    "GITHUB_LIST_ORGANIZATION_REPOSITORIES",
                    &json!({"org":org,"per_page":100,"page":page,"sort":"pushed"}),
                )
                .await
            else {
                break;
            };
            let rows = list(&raw, &["repositories", "items", "data", "details"]);
            let before = out.len();
            merge(&mut out, &rows);
            if rows.len() < 100 || before == out.len() {
                break;
            }
        }
    }
    out.sort_by(|a, b| {
        locale_cmp(&s(&b["pushed"]), &s(&a["pushed"]))
            .then_with(|| locale_cmp(&s(&a["full"]), &s(&b["full"])))
    });
    if let Ok(mut c) = CACHE.lock() {
        c.insert(key, (Instant::now(), out.clone()));
    }
    Ok(out)
}
fn merge(out: &mut Vec<Value>, rows: &[Value]) {
    for r in rows {
        if !r["full_name"].is_string() {
            continue;
        }
        let v = to_repo(r);
        if let Some(old) = out.iter_mut().find(|o| lc(&o["full"]) == lc(&v["full"])) {
            *old = v;
        } else {
            out.push(v);
        }
    }
}
pub async fn branches(search: &Search, company: &str, repo: &str) -> Result<Value, ToolError> {
    let (owner, name) = repo.split_once('/').unwrap_or(("", ""));
    let info = search
        .run_tool(
            company,
            "github",
            "GITHUB_GET_A_REPOSITORY",
            &json!({"owner":owner,"repo":name}),
        )
        .await?;
    let default = get(&info, "default_branch")
        .as_str()
        .unwrap_or("main")
        .to_owned();
    let mut names = vec![default.clone()];
    for page in 1..=5 {
        let Ok(d) = search
            .run_tool(
                company,
                "github",
                "GITHUB_LIST_BRANCHES",
                &json!({"owner":owner,"repo":name,"per_page":100,"page":page}),
            )
            .await
        else {
            break;
        };
        let rows = list(&d, &["branches", "items", "data", "details"]);
        let before = names.len();
        for r in &rows {
            let n = s(&r["name"]);
            if !n.is_empty() && !names.contains(&n) {
                names.push(n);
            }
        }
        if rows.len() < 100 || names.len() == before {
            break;
        }
    }
    Ok(json!({"branches":names,"default":default}))
}
pub fn post_folders(paths: &[String]) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for p in paths {
        if !jre(r"\.(mdx|md|markdown)$","i").is_match(p)||jre(r"(^|/)(node_modules|\.github|vendor|dist|build|\.next|public/static)(/|$)","i").is_match(p)||jre(r"(^|/)(readme|changelog|license|contributing|code_of_conduct|security|claude|agents)\.mdx?$","i").is_match(p){continue;}
        let parts: Vec<_> = p.split('/').collect();
        let file = parts.last().copied().unwrap_or("");
        let ext = file.rsplit('.').next().unwrap_or("md").to_lowercase();
        let index = jre(r"^index\.(mdx?|markdown)$", "i").is_match(file) && parts.len() >= 3;
        let folder = parts[..parts.len() - if index { 2 } else { 1 }].join("/");
        if folder.is_empty() {
            continue;
        }
        let dated = matches(
            r"^\d{4}-\d{2}-\d{2}-",
            if index { parts[parts.len() - 2] } else { file },
        );
        let at=out.iter().position(|o|o["folder"]==folder).unwrap_or_else(||{let preferred=if jre(r"(^|/)blog(/|$)","i").is_match(&folder){0}else if jre(r"(^|/)(blog|_posts|posts|articles|insights)(/|$)","i").is_match(&folder){1}else if jre(r"(^|/)(news|resources|guides|writing|journal|updates|stories)(/|$)","i").is_match(&folder){2}else{9};out.push(json!({"folder":folder,"files":[],"index":0,"dated":0,"exts":{},"preferred":preferred}));out.len()-1});
        let o = &mut out[at];
        o["files"].as_array_mut().expect("files").push(json!(p));
        o["index"] = json!(o["index"].as_u64().unwrap_or(0) + u64::from(index));
        o["dated"] = json!(o["dated"].as_u64().unwrap_or(0) + u64::from(dated));
        o["exts"][&ext] = json!(o["exts"][&ext].as_u64().unwrap_or(0) + 1);
    }
    for o in &mut out {
        let n = o["files"].as_array().map(Vec::len).unwrap_or(0);
        o["count"] = json!(n);
        o["layout"] = json!(if o["index"].as_u64().unwrap_or(0) as usize > n / 2 {
            "slug/index"
        } else if o["dated"].as_u64().unwrap_or(0) as usize > n / 2 {
            "date-slug"
        } else {
            "slug"
        });
        let ext = o["exts"]
            .as_object()
            .into_iter()
            .flatten()
            .max_by(|a, b| {
                a.1.as_u64()
                    .cmp(&b.1.as_u64())
                    .then(std::cmp::Ordering::Greater)
            })
            .map(|(k, _)| k.clone())
            .unwrap_or("md".into());
        o["ext"] = json!(ext);
    }
    out.sort_by(|a, b| {
        a["preferred"]
            .as_u64()
            .cmp(&b["preferred"].as_u64())
            .then_with(|| b["count"].as_u64().cmp(&a["count"].as_u64()))
            .then_with(|| locale_cmp(&s(&a["folder"]), &s(&b["folder"])))
    });
    out
}
pub fn front_matter(text: &str) -> Option<Value> {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text.lines();
    let fence = lines.next()?;
    if fence != "---" && fence != "+++" {
        return None;
    }
    let mut keys = serde_json::Map::new();
    let mut last = String::new();
    let mut closed = false;
    let re = if fence == "+++" {
        jre(r"^([A-Za-z_][\w-]*)\s*=\s*(.*)$", "")
    } else {
        jre(r"^([A-Za-z_][\w-]*)\s*:\s*(.*)$", "")
    };
    for l in lines {
        if l.trim_end() == fence {
            closed = true;
            break;
        }
        if let Some(c) = re.captures(l) {
            last = c[1].into();
            keys.insert(last.clone(), json!(c[2].trim()));
        } else if let Some(c) = jre(r"^\s+-\s+(.*)$", "").captures(l) {
            let prev = s(keys.get(&last).unwrap_or(&Value::Null));
            if !last.is_empty() && (prev.is_empty() || prev.starts_with("[[")) {
                keys.insert(
                    last.clone(),
                    json!(if prev.is_empty() {
                        format!("[[{}]]", &c[1])
                    } else {
                        format!("{}, {}]]", prev.trim_end_matches("]]"), &c[1])
                    }),
                );
            }
        }
    }
    if !closed {
        return None;
    }
    for v in keys.values_mut() {
        let t = s(v);
        if t.starts_with("[[") {
            *v = json!(format!("[{}]", &t[2..t.len() - 2]));
        }
    }
    Some(json!({"style":if fence=="+++"{"toml"}else{"yaml"},"keys":keys}))
}
pub fn map_fields(fields: &Value) -> Value {
    let f = arr(fields);
    let mut out = json!({"name":"name","slug":"slug","body":"post-body"});
    let named = |types: &str, names: &str, skip: &str| {
        f.iter()
            .find(|x| {
                !s(&x["slug"]).is_empty()
                    && jre(types, "").is_match(&s(&x["type"]))
                    && jre(names, "").is_match(&format!(
                        "{} {}",
                        lc(&x["slug"]),
                        lc(&x["displayName"])
                    ))
                    && x["slug"] != skip
            })
            .map(|x| s(&x["slug"]))
    };
    let body = named("^RichText$", "body|content|post|article", "")
        .or_else(|| {
            f.iter()
                .find(|x| x["type"] == "RichText" && x["slug"].is_string())
                .map(|x| s(&x["slug"]))
        })
        .unwrap_or("post-body".into());
    out["body"] = json!(body);
    for (k, t, n) in [
        (
            "summary",
            "^(PlainText|RichText)$",
            "summary|excerpt|description|intro",
        ),
        ("image", "^Image$", "main|hero|thumbnail|cover|image"),
        ("date", "^(Date|DateTime)$", "publish|date"),
        ("author", "^PlainText$", "author"),
    ] {
        if let Some(v) = named(t, n, if k == "summary" { &body } else { "" }) {
            out[k] = json!(v);
        }
    }
    out
}
pub async fn webflow(
    search: &Search,
    company: &str,
    domain: &str,
    pick: &Value,
) -> Result<Value, ToolError> {
    let d = search
        .run_tool(company, "webflow", "WEBFLOW_LIST_WEBFLOW_SITES", &json!({}))
        .await?;
    let sites = arr(&get(&d, "sites"));
    if sites.is_empty() {
        return Err(ToolError::new(
            "refused",
            "Your Webflow account has no sites we can see. Reconnect it and pick the site",
        ));
    }
    let hosts = |x: &Value| {
        let mut h: Vec<String> = arr(&x["customDomains"])
            .iter()
            .map(|d| host(d.get("url").unwrap_or(d)))
            .filter(|s| !s.is_empty())
            .collect();
        let preview = host(&x["previewUrl"]);
        if !preview.is_empty() {
            h.push(preview);
        }
        if !s(&x["shortName"]).is_empty() {
            h.push(format!("{}.webflow.io", lc(&x["shortName"])));
        }
        h
    };
    let id = |x: &Value| {
        s(x.get("id")
            .or_else(|| x.get("site_id"))
            .or_else(|| x.get("_id"))
            .unwrap_or(&Value::Null))
    };
    let want = host(&json!(domain));
    let brand = want.split('.').next().unwrap_or("");
    let site = sites
        .iter()
        .find(|x| !s(&pick["siteId"]).is_empty() && id(x) == s(&pick["siteId"]))
        .or_else(|| {
            sites
                .iter()
                .find(|x| !want.is_empty() && hosts(x).contains(&want))
        })
        .or_else(|| {
            sites
                .iter()
                .find(|x| !want.is_empty() && lc(&x["shortName"]) == brand)
        })
        .unwrap_or(&sites[0]);
    let site_id = id(site);
    let site_name = hosts(site).first().cloned().unwrap_or_else(|| {
        site["displayName"]
            .as_str()
            .or_else(|| site["name"].as_str())
            .unwrap_or("your Webflow site")
            .into()
    });
    let d = search
        .run_tool(
            company,
            "webflow",
            "WEBFLOW_LIST_COLLECTIONS",
            &json!({"site_id":site_id}),
        )
        .await?;
    let cols:Vec<Value>=arr(&get(&d,"collections")).into_iter().map(|c|json!({"id":c["id"].as_str().or_else(||c["_id"].as_str()).unwrap_or(""),"name":c["displayName"].as_str().or_else(||c["name"].as_str()).or_else(||c["slug"].as_str()).unwrap_or(""),"slug":c["slug"],"singular":c["singularName"]})).filter(|c|!s(&c["id"]).is_empty()).collect();
    let mut col = cols
        .iter()
        .find(|c| !s(&pick["collectionId"]).is_empty() && c["id"] == pick["collectionId"])
        .cloned();
    let mut fields = None;
    if col.is_none() {
        col = cols
            .iter()
            .filter_map(|c| {
                let label = format!(
                    "{} {} {}",
                    lc(&c["name"]),
                    lc(&c["slug"]),
                    lc(&c["singular"])
                );
                [
                    "blog",
                    r"posts?\b|articles?",
                    "insights?|news|resources?|stories|journal|updates",
                ]
                .iter()
                .position(|re| matches(re, &label))
                .map(|rank| (rank, c))
            })
            .min_by_key(|(rank, _)| *rank)
            .map(|(_, c)| c.clone());
    }
    if col.is_none() {
        let mut best = -1.0;
        for c in cols.iter().take(10) {
            let d = search
                .run_tool(
                    company,
                    "webflow",
                    "WEBFLOW_GET_COLLECTION",
                    &json!({"collection_id":c["id"]}),
                )
                .await?;
            let f = get(&d, "fields");
            if !arr(&f).iter().any(|f| f["type"] == "RichText") {
                continue;
            }
            let n = search
                .run_tool(
                    company,
                    "webflow",
                    "WEBFLOW_LIST_COLLECTION_ITEMS",
                    &json!({"collection_id":c["id"],"limit":1,"offset":0}),
                )
                .await
                .map(|d| get(&d, "total").as_f64().unwrap_or(0.0))
                .unwrap_or(0.0);
            if n > best {
                best = n;
                col = Some(c.clone());
                fields = Some(f);
            }
        }
    }
    let mut out = json!({"kind":"webflow","found":col.is_some(),"siteId":site_id,"siteName":site_name,"collectionId":"","collectionName":"","fields":{"name":"name","slug":"slug","body":"post-body"},"alternatives":cols.iter().map(|c|json!({"id":c["id"],"name":c["name"]})).collect::<Vec<_>>()});
    if sites.len() > 1 {
        out["sites"]=json!(sites.iter().map(|x|json!({"id":id(x),"name":hosts(x).first().cloned().unwrap_or_else(||x["displayName"].as_str().or_else(||x["name"].as_str()).unwrap_or("Site").into())})).filter(|x|!s(&x["id"]).is_empty()).collect::<Vec<_>>());
    }
    if let Some(c) = col {
        let f = match fields {
            Some(f) => f,
            None => search
                .run_tool(
                    company,
                    "webflow",
                    "WEBFLOW_GET_COLLECTION",
                    &json!({"collection_id":c["id"]}),
                )
                .await
                .map(|d| get(&d, "fields"))
                .unwrap_or(json!([])),
        };
        out["collectionId"] = c["id"].clone();
        out["collectionName"] = c["name"].clone();
        out["fields"] = map_fields(&f);
        if crate::toolkit::js::truthy(&c["slug"]) {
            out["collectionSlug"] = c["slug"].clone();
        }
    }
    Ok(out)
}
pub async fn github(
    search: &Search,
    company: &str,
    domain: &str,
    pick: &Value,
) -> Result<Value, ToolError> {
    let mut all = vec![];
    let mut out = json!({"kind":"github","found":false,"repo":"","branch":"main","folder":"","ext":"md","filename":"slug","frontMatter":{},"alternatives":[]});
    let repo = if repo_ok(&s(&pick["repo"])) {
        let r = s(&pick["repo"]);
        let (owner, name) = r.split_once('/').unwrap_or(("", ""));
        let d = search
            .run_tool(
                company,
                "github",
                "GITHUB_GET_A_REPOSITORY",
                &json!({"owner":owner,"repo":name}),
            )
            .await?;
        let full = get(&d, "full_name");
        json!({"full":if repo_ok(&s(&full)){s(&full)}else{r},"branch":get(&d,"default_branch").as_str().unwrap_or("main")})
    } else {
        all = repos(search, company, true).await?;
        if all.is_empty() {
            return Err(ToolError::new(
                "refused",
                "Your GitHub connection can't see any repositories. Reconnect it and allow your website's repository",
            ));
        }
        let want = host(&json!(domain));
        let brand = want.split('.').next().unwrap_or("");
        let named: Vec<_> = all
            .iter()
            .filter(|r| {
                !brand.is_empty()
                    && (lc(&r["name"]).contains(brand)
                        || lc(&r["full"]).split('/').next().unwrap_or("") == brand)
            })
            .collect();
        let hit=all.iter().find(|r|!s(&r["homepage"]).is_empty()&&host(&r["homepage"])==want).or_else(||all.iter().find(|r|lc(&r["name"])==want||lc(&r["name"])==want.replace('.',"-"))).or_else(||named.iter().copied().find(|r|lc(&r["name"])==brand||matches(r"(^|[-_.])(website|site|www|web|marketing|blog|landing|homepage|home)([-_.]|$)",&lc(&r["name"])))).or_else(||if named.len()==1{named.first().copied()}else if all.len()==1{all.first()}else{None});
        let Some(hit) = hit else {
            out["repos"] = json!(
                all.iter()
                    .take(30)
                    .map(|r| r["full"].clone())
                    .collect::<Vec<_>>()
            );
            return Ok(out);
        };
        hit.clone()
    };
    let full = s(&repo["full"]);
    let (owner, name) = full.split_once('/').unwrap_or(("", ""));
    let branch = if s(&pick["branch"]).is_empty() {
        s(&repo["branch"])
    } else {
        s(&pick["branch"])
    };
    let tree = search
        .run_tool(
            company,
            "github",
            "GITHUB_GET_A_TREE",
            &json!({"owner":owner,"repo":name,"tree_sha":branch,"recursive":"true"}),
        )
        .await?;
    let paths: Vec<_> = arr(&get(&tree, "tree"))
        .iter()
        .filter(|x| x["type"] == "blob" && x["path"].is_string())
        .map(|x| s(&x["path"]))
        .collect();
    let folders = post_folders(&paths);
    let want = s(&pick["folder"]).trim_matches('/').to_owned();
    out["repo"] = json!(full);
    out["branch"] = json!(branch);
    out["alternatives"] = json!(
        folders
            .iter()
            .take(12)
            .map(|f| json!({"folder":f["folder"],"count":f["count"]}))
            .collect::<Vec<_>>()
    );
    if all.len() > 1 {
        out["repos"] = json!(
            all.iter()
                .take(30)
                .map(|r| r["full"].clone())
                .collect::<Vec<_>>()
        );
    }
    let f = if want.is_empty() {
        folders
            .iter()
            .find(|f| f["preferred"].as_u64().unwrap_or(9) < 9)
    } else {
        folders.iter().find(|f| f["folder"] == want)
    };
    let Some(f) = f else {
        if !want.is_empty() {
            out["found"] = json!(true);
            out["folder"] = json!(want);
            out["ext"] = folders
                .first()
                .map(|f| f["ext"].clone())
                .unwrap_or(json!("md"));
            out["posts"] = json!(0);
        } else {
            out["suggest"] = json!(if paths.iter().any(|p| p.starts_with("src/content/")) {
                "src/content/blog"
            } else if paths
                .iter()
                .any(|p| matches(r"^(hugo|config)\.(toml|ya?ml)$", p))
                && !paths.iter().any(|p| p.starts_with("content/blog/"))
            {
                "content/posts"
            } else if paths.iter().any(|p| matches(r"^_config\.ya?ml$", p)) {
                "_posts"
            } else {
                "content/blog"
            });
        }
        return Ok(out);
    };
    out["found"] = json!(true);
    out["folder"] = f["folder"].clone();
    out["ext"] = f["ext"].clone();
    out["filename"] = f["layout"].clone();
    out["posts"] = f["count"].clone();
    let mut files: Vec<_> = arr(&f["files"]).into_iter().map(|p| s(&p)).collect();
    files.sort();
    files.reverse();
    let mut best: Option<(i64, Value)> = None;
    for path in files
        .iter()
        .take(if f["layout"] == "date-slug" { 1 } else { 3 })
    {
        let Ok(d) = search
            .run_tool(
                company,
                "github",
                "GITHUB_GET_REPOSITORY_CONTENT",
                &json!({"owner":owner,"repo":name,"path":path,"ref":branch}),
            )
            .await
        else {
            continue;
        };
        let text = decode(&d);
        if let Some(fm) = front_matter(&text) {
            let date = fm["keys"]
                .as_object()
                .into_iter()
                .flatten()
                .find(|(k, _)| {
                    jre(
                        "^(date|pubDate|publishDate|published_?at|publishedAt|date_published)$",
                        "i",
                    )
                    .is_match(k)
                })
                .map(|(_, v)| s(v).trim_matches(['\'', '"']).to_owned())
                .unwrap_or_default();
            let n = post_date(&date);
            if best.as_ref().is_none_or(|(b, _)| n > *b) {
                best = Some((n, fm));
            }
        }
    }
    if let Some((_, fm)) = best {
        out["frontMatter"] = fm["keys"].clone();
        out["fmStyle"] = fm["style"].clone();
    }
    Ok(out)
}

fn post_date(date: &str) -> i64 {
    let date = date.replacen(' ', "T", 1);
    let date = jre(r" ([+-]\d{2})(\d{2})$", "").replace(&date, "$1:$2");
    if let Ok(d) = chrono::DateTime::parse_from_rfc3339(&date) {
        return d.timestamp_millis();
    }
    for fmt in [
        "%Y-%m-%dT%H:%M:%S %:z",
        "%Y-%m-%dT%H:%M:%S%:z",
        "%Y-%m-%dT%H:%M:%S%z",
    ] {
        if let Ok(d) = chrono::DateTime::parse_from_str(&date, fmt) {
            return d.timestamp_millis();
        }
    }
    for fmt in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M"] {
        if let Ok(d) = chrono::NaiveDateTime::parse_from_str(&date, fmt) {
            return d.and_utc().timestamp_millis();
        }
    }
    for fmt in ["%Y-%m-%d", "%Y/%m/%d", "%B %d, %Y", "%b %d, %Y"] {
        if let Ok(d) = chrono::NaiveDate::parse_from_str(&date, fmt) {
            return d
                .and_hms_opt(0, 0, 0)
                .expect("date")
                .and_utc()
                .timestamp_millis();
        }
    }
    0
}

/// GitHub content replies use Node's tolerant base64 decoding (including unpadded samples).
pub fn decode(data: &Value) -> String {
    let raw = get(data, "content");
    let Some(raw) = raw.as_str() else {
        return data.as_str().unwrap_or("").into();
    };
    let enc = get(data, "encoding");
    let looks64 = matches(r"^[A-Za-z0-9+/=\r\n]+$", raw)
        && !raw.starts_with("---")
        && !raw.starts_with("+++");
    if enc != "base64" && (enc == "utf-8" || !looks64) {
        return raw.into();
    }
    let mut clean: String = raw
        .chars()
        .take_while(|c| *c != '=')
        .filter_map(|c| match c {
            '-' => Some('+'),
            '_' => Some('/'),
            c if c.is_ascii_alphanumeric() || c == '+' || c == '/' => Some(c),
            _ => None,
        })
        .collect();
    if clean.len() % 4 == 1 {
        clean.pop();
    }
    String::from_utf8_lossy(&STANDARD_NO_PAD.decode(clean).unwrap_or_default()).into_owned()
}
