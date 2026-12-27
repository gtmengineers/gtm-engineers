//! The first run's site read and the one company profile it fills: `frame.readSite` starts a free read of the
//! company's website answered by its own AI, `frame.confirmProfile` saves what the person confirmed to both copies of
//! the profile (set-up's records and Search's workspace) so no agent asks again.
use super::{AR, Cx, arr, bad, g, str_};
use gtm_areas::b::{profile, site_first};
use serde_json::{Value, json};

pub const NAMES: &[&str] = &["frame.readSite", "frame.confirmProfile"];

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    match name {
        "frame.readSite" => read_site(cx, b).await,
        "frame.confirmProfile" => confirm(cx, b).await,
        _ => Err(super::AErr::Other(format!("no action {name}"))),
    }
}

/// `{ site }` → `{ id }`; poll `frame.siteRead?id=`.
async fn read_site(cx: &Cx<'_>, b: &Value) -> AR {
    let mut site = str_(g(b, "site"), 2048);
    if site.is_empty() {
        site = str_(g(b, "url"), 2048);
    }
    if site.is_empty() {
        return Err(bad("Enter your website, like yourcompany.com"));
    }
    let deps = site_first::live_deps(cx.db(), cx.co(), cx.user_id()).await;
    let id = site_first::start_for(cx.db().clone(), cx.co(), cx.user_id(), &site, deps).await?;
    Ok(json!({ "id": id }))
}

/// `{ facts, edited? }` → `{ ok, edited }`.
async fn confirm(cx: &Cx<'_>, b: &Value) -> AR {
    let facts = g(b, "facts");
    if !facts.is_object() {
        return Err(bad("Nothing to save"));
    }
    if super::size(facts) > 100_000 {
        return Err(bad("That's too much to save at once"));
    }
    let edited: Vec<String> = arr(g(b, "edited"))
        .map(|a| a.iter().map(|x| str_(x, 40)).collect())
        .unwrap_or_default();
    let edited = profile::confirm_a(cx.db(), cx.co(), facts, &edited).await?;
    let f = facts.clone();
    super::search_act::with_state(cx.api, cx.co(), None, false, move |e, s| {
        profile::apply_to_search(e, s, &f).map(|()| Value::Null)
    })
    .await?;
    Ok(json!({ "ok": true, "edited": edited }))
}
