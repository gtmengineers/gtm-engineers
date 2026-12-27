//! `/api/install`: Settings › Email and files (the app's app/api/install/route.ts). The install's own email server, file
//! storage and where Claude Code runs, set once by whoever runs it (our staff, or the owner of the install's first
//! company). Saved sealed in `install_settings`; passwords and keys never come back to the browser.
//!
//! Send test email sends through the server as typed (nothing saved). Trying the file bucket or a test machine is
//! not in this build: those answer `{ ok: false, error }` and nothing is saved.

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::abm_linkedin::util::{abm_key_from_env, seal};
use gtm_auth::member::{Member, Role};
use serde_json::{Value, json};

const EMAIL_KEY: &str = "email.smtp";
const FILES_KEY: &str = "files.bucket";
const AI_HOST_KEY: &str = "ai.host";
const NOT_HERE: &str = "Trying it from here isn't in this version yet";

/// The host and port each service gives for SMTP (the app's EMAIL_PRESETS).
fn presets() -> Value {
    json!([
        { "key": "gmail", "name": "Gmail", "host": "smtp.gmail.com", "port": 465, "user": "you@gmail.com", "note": "Use an app password (Google Account › Security › App passwords; needs 2-step verification). About 500 emails a day.", "help": "https://support.google.com/accounts/answer/185833" },
        { "key": "workspace", "name": "Google Workspace", "host": "smtp.gmail.com", "port": 465, "user": "you@yourcompany.com", "note": "Your Workspace address with an app password.", "help": "https://support.google.com/a/answer/176600" },
        { "key": "resend", "name": "Resend", "host": "smtp.resend.com", "port": 465, "user": "resend", "note": "User is resend, password is your API key. Sends from your own domain once it's verified. 3,000 a month free.", "help": "https://resend.com/docs/send-with-smtp" },
        { "key": "brevo", "name": "Brevo", "host": "smtp-relay.brevo.com", "port": 587, "user": "your Brevo login", "note": "Password is an SMTP key from Brevo › SMTP & API.", "help": "https://help.brevo.com/hc/en-us/articles/7924908994450" },
        { "key": "postmark", "name": "Postmark", "host": "smtp.postmarkapp.com", "port": 587, "user": "your server token", "note": "User and password are both your server API token.", "help": "https://postmarkapp.com/developer/user-guide/send-email-with-smtp" },
        { "key": "mailgun", "name": "Mailgun", "host": "smtp.mailgun.org", "port": 587, "user": "postmaster@yourdomain.com", "note": "From Mailgun › Sending › Domain settings › SMTP credentials.", "help": "https://documentation.mailgun.com/docs/mailgun/user-manual/sending-messages/send-smtp" },
        { "key": "ses", "name": "Amazon SES", "host": "email-smtp.us-east-1.amazonaws.com", "port": 587, "user": "SMTP user name", "note": "Create SMTP credentials in SES; change the region in the host to yours.", "help": "https://docs.aws.amazon.com/ses/latest/dg/smtp-credentials.html" },
        { "key": "m365", "name": "Microsoft 365", "host": "smtp.office365.com", "port": 587, "user": "you@yourcompany.com", "note": "May be blocked: Microsoft turns off password sign-in for SMTP by default from December 2026.", "help": "https://learn.microsoft.com/en-us/exchange/clients-and-mobile-in-exchange-online/authenticated-client-smtp-submission" },
    ])
}

/// Where Claude Code can run (the app's HOSTS, in HOST_IDS order).
fn hosts() -> Vec<(
    &'static str,
    &'static str,
    &'static str,
    Vec<&'static str>,
    &'static str,
)> {
    vec![
        (
            "server",
            "This server",
            "Free · uses this server's memory",
            vec![],
            "",
        ),
        (
            "sprites",
            "Fly Sprites",
            "About $0.06 an hour while it runs · sleeps when idle",
            vec!["token"],
            "sprites.dev › Account › Tokens",
        ),
        (
            "e2b",
            "E2B",
            "About $0.12 an hour while it runs · free while paused",
            vec!["token"],
            "e2b.dev › Dashboard › API keys",
        ),
        (
            "daytona",
            "Daytona",
            "About $0.08 an hour while it runs · stops after 15 idle minutes",
            vec!["token", "apiUrl"],
            "app.daytona.io › Keys",
        ),
        (
            "vercel",
            "Vercel Sandbox",
            "About $0.13 an hour while it runs · files kept between runs",
            vec!["token", "teamId", "projectId"],
            "vercel.com › Account settings › Tokens; team and project IDs in their settings",
        ),
    ]
}

fn env_on(k: &str) -> bool {
    std::env::var(k).is_ok_and(|v| !v.is_empty())
}

/// A saved install setting, opened (None when missing or unreadable).
pub(crate) async fn get_install(api: &Api, key: &str) -> Option<Value> {
    gtm_areas::b::mail::install_get(&api.db, key)
        .await
        .filter(|v| !v.is_null())
}
async fn put_install(api: &Api, key: &str, value: Option<&Value>, by: &str) -> Result<(), String> {
    let r = match value {
        None => {
            sqlx::query("delete from install_settings where key = $1")
                .bind(key)
                .execute(&api.db)
                .await
        }
        Some(v) => {
            let sealed = seal(
                &abm_key_from_env(),
                &gtm_areas::b::mail::install_ctx(key),
                v,
            )
            .map_err(|e| e.to_string())?;
            sqlx::query("insert into install_settings (key, value, updated_by, updated_at) values ($1, $2, $3, now())
                on conflict (key) do update set value = excluded.value, updated_by = excluded.updated_by, updated_at = now()")
                .bind(key)
                .bind(sealed)
                .bind(by)
                .execute(&api.db)
                .await
        }
    };
    r.map(|_| ()).map_err(|e| e.to_string())
}

/// Our staff (admin), or the owner of the install's first company.
async fn install_admin(api: &Api, m: &Member) -> bool {
    if super::public::staff_role(&api.db, &m.user.email).await == Some("admin") {
        return true;
    }
    if m.role != Role::Owner {
        return false;
    }
    let first: Option<String> = sqlx::query_scalar(
        "select id::text from workspaces order by created_at asc, id asc limit 1",
    )
    .fetch_optional(&api.db)
    .await
    .ok()
    .flatten();
    first.as_deref() == Some(m.company_id.as_str())
}

fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_owned()
}

/// The screen's view: what is set, never a password or key.
async fn view(api: &Api, can_set: bool) -> Value {
    let smtp = get_install(api, EMAIL_KEY).await.unwrap_or(Value::Null);
    let b = get_install(api, FILES_KEY).await.unwrap_or(Value::Null);
    let has = |v: &Value, k: &str| !s(v, k).is_empty();
    let email_how = if has(&smtp, "host") {
        json!("smtp")
    } else if env_on("RESEND_API_KEY") {
        json!("env")
    } else {
        Value::Null
    };
    let r2 = [
        "R2_ACCOUNT_ID",
        "R2_ACCESS_KEY_ID",
        "R2_SECRET_ACCESS_KEY",
        "R2_BUCKET",
    ]
    .iter()
    .all(|k| env_on(k));
    let saved = get_install(api, AI_HOST_KEY).await;
    let ids: Vec<&str> = hosts().iter().map(|h| h.0).collect();
    let host = match &saved {
        Some(v) if ids.contains(&s(v, "host").as_str()) => json!(s(v, "host")),
        _ if env_on("SPRITES_TOKEN") => json!("sprites"),
        _ if std::env::var("NODE_ENV").as_deref() == Ok("production")
            && !env_on("GTM_DESKTOP")
            && !env_on("DESKTOP_LOCAL") =>
        {
            json!("server")
        }
        _ => Value::Null,
    };
    let sv = saved.clone().unwrap_or(Value::Null);
    json!({
        "canSet": can_set,
        "presets": presets(),
        "email": {
            "ready": env_on("RESEND_API_KEY") || has(&smtp, "host"),
            "how": email_how,
            "host": s(&smtp, "host"),
            "port": smtp["port"].as_f64().map_or(json!(465), gtm_areas::toolkit::js::jnum),
            "user": s(&smtp, "user"),
            "from": s(&smtp, "from"),
            "hasPass": has(&smtp, "pass"),
        },
        "files": {
            "how": if has(&b, "bucket") { "bucket" } else if r2 { "env" } else { "folder" },
            "endpoint": s(&b, "endpoint"), "region": s(&b, "region"), "bucket": s(&b, "bucket"), "id": s(&b, "id"),
            "hasSecret": has(&b, "secret"),
            "folder": env_on("FILES_DIR"),
            "desktop": std::env::var("GTM_DESKTOP").as_deref() == Ok("1"),
        },
        "ai": {
            "host": host,
            "saved": saved.is_some(),
            "fromEnv": saved.is_none() && host == json!("sprites"),
            "hasToken": has(&sv, "token"),
            "teamId": s(&sv, "teamId"), "projectId": s(&sv, "projectId"), "apiUrl": s(&sv, "apiUrl"),
            "options": hosts().into_iter().map(|(id, name, cost, keys, where_)| json!({ "id": id, "name": name, "cost": cost, "keys": keys, "where": where_ })).collect::<Vec<_>>(),
        },
    })
}

/// GET /api/install
pub async fn get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let can = install_admin(&api, &m).await;
    Json(view(&api, can).await).into_response()
}

/// The app's `str(v, n)`: a trimmed string cut at n, "" for anything else.
fn st(v: &Value, n: usize) -> String {
    v.as_str()
        .map(|x| gtm_areas::toolkit::js::slice(gtm_areas::toolkit::js::trim(x), n).to_owned())
        .unwrap_or_default()
}

fn host_ok(h: &str) -> bool {
    let Some((name, tld)) = h.rsplit_once('.') else {
        return false;
    };
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        && tld.len() >= 2
        && tld.chars().all(|c| c.is_ascii_alphabetic())
}

/// POST /api/install { action }: email.save|test|clear, files.save|test|clear, ai.save|test|clear.
pub async fn post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    if !install_admin(&api, &m).await {
        return error(
            StatusCode::FORBIDDEN,
            "Only the person who set up this install can change it",
        );
    }
    let b: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    let action = st(&b["action"], 20);
    let bad = |m: &str| error(StatusCode::BAD_REQUEST, m);
    let api2 = api.clone();
    let saved = |r: Result<(), String>| async move {
        match r {
            Ok(()) => Json(view(&api2, true).await).into_response(),
            Err(e) => {
                eprintln!("[install] {e}");
                error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    super::public::PLAIN_ERROR,
                )
            }
        }
    };
    let by = m.user.email.clone();
    match action.as_str() {
        "email.save" | "email.test" => {
            let was = get_install(&api, EMAIL_KEY).await.unwrap_or(Value::Null);
            let port = gtm_areas::toolkit::js::to_number(&b["port"]);
            let port = if port.is_finite() && port != 0.0 {
                port
            } else {
                465.0
            };
            let host = st(&b["host"], 200);
            let user = st(&b["user"], 200);
            let mut pass = st(&b["pass"], 500);
            if pass.is_empty() && s(&was, "host") == host && s(&was, "user") == user {
                pass = s(&was, "pass");
            }
            let from = st(&b["from"], 200);
            if !host_ok(&host) {
                return bad("Add the server's host, like smtp.gmail.com");
            }
            if !from.contains('@') {
                return bad("Add the From address, like Your name <you@yourcompany.com>");
            }
            if pass.is_empty() && !user.is_empty() {
                return bad("Paste the password again for this server");
            }
            if ![25.0, 465.0, 587.0, 2525.0].contains(&port) {
                return bad("The port is usually 465 or 587");
            }
            if action == "email.test" {
                let to = match st(&b["to"], 200) {
                    t if t.is_empty() => m.user.email.clone(),
                    t => t,
                };
                let server = gtm_areas::b::mail::Smtp {
                    host: host.clone(),
                    port: port as u16,
                    user: user.clone(),
                    pass: pass.clone(),
                    from: from.clone(),
                    secure: None,
                };
                let r = gtm_areas::b::mail::send_via(
                    &server,
                    std::slice::from_ref(&to),
                    "Test email from GTM Engineers",
                    "This is the test email from Settings › Email and files. Email works.",
                )
                .await;
                return Json(match r {
                    Ok(()) => json!({ "ok": true, "said": format!("Sent to {to}. Check the inbox (and spam).") }),
                    Err(e) => json!({ "ok": false, "error": e }),
                })
                .into_response();
            }
            let v = json!({ "host": host, "port": gtm_areas::toolkit::js::jnum(port), "user": user, "pass": pass, "from": from });
            saved(put_install(&api, EMAIL_KEY, Some(&v), &by).await).await
        }
        "email.clear" => saved(put_install(&api, EMAIL_KEY, None, &by).await).await,
        "files.save" | "files.test" => {
            let was = get_install(&api, FILES_KEY).await.unwrap_or(Value::Null);
            let endpoint = st(&b["endpoint"], 300).trim_end_matches('/').to_owned();
            let bucket = st(&b["bucket"], 100);
            let id = st(&b["id"], 200);
            let mut secret = st(&b["secret"], 300);
            if secret.is_empty() {
                secret = s(&was, "secret");
            }
            if endpoint.is_empty() || bucket.is_empty() || id.is_empty() || secret.is_empty() {
                return bad("Add the address, bucket, key ID and secret");
            }
            Json(json!({ "ok": false, "error": NOT_HERE })).into_response()
        }
        "ai.save" | "ai.test" => {
            let host = st(&b["host"], 20);
            let Some((_, name, _, keys, _)) = hosts().into_iter().find(|h| h.0 == host) else {
                return bad("Pick where it runs");
            };
            let was = get_install(&api, AI_HOST_KEY).await.unwrap_or(Value::Null);
            let same = s(&was, "host") == host;
            let mut c = serde_json::Map::new();
            let token = Some(st(&b["token"], 400))
                .filter(|t| !t.is_empty())
                .or_else(|| same.then(|| s(&was, "token")).filter(|t| !t.is_empty()));
            c.insert("token".into(), token.map_or(Value::Null, Value::from));
            for (k, n) in [("teamId", 100), ("projectId", 100), ("apiUrl", 300)] {
                let v = st(&b[k], n);
                c.insert(k.into(), if v.is_empty() { Value::Null } else { json!(v) });
            }
            for k in &keys {
                if *k != "apiUrl" && c.get(*k).is_none_or(Value::is_null) {
                    let what = match *k {
                        "token" if host == "vercel" || host == "sprites" => "token",
                        "token" => "API key",
                        "teamId" => "team ID",
                        _ => "project ID",
                    };
                    return bad(&format!("Add your {name} {what}"));
                }
            }
            if c["apiUrl"]
                .as_str()
                .is_some_and(|u| !u.starts_with("https://"))
            {
                return bad("The API address starts with https://");
            }
            Json(json!({ "ok": false, "error": NOT_HERE })).into_response()
        }
        "ai.clear" => saved(put_install(&api, AI_HOST_KEY, None, &by).await).await,
        "files.clear" => saved(put_install(&api, FILES_KEY, None, &by).await).await,
        _ => bad("Unknown action"),
    }
}
