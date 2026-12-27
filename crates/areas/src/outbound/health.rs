//! Daily domain checks (Node `outbound/health.ts`): MX, SPF, DKIM, DMARC per sending domain, and that the domain
//! redirects to the customer's site. Public DNS (a small UDP resolver on the system's name server) and one web
//! request. Mock mode answers from a fixed table so screens and tests don't need the network.

use super::Result;
use super::sender::{Out, sender_for};
use serde_json::{Map, Value, json};
use sqlx::PgPool;

const SELECTORS: [&str; 9] = [
    "google",
    "selector1",
    "selector2",
    "s1",
    "s2",
    "k1",
    "default",
    "dkim",
    "mail",
];
pub const CHECKS: [&str; 5] = ["mx", "spf", "dkim", "dmarc", "redirect"];

fn c(ok: bool, detail: impl Into<String>) -> Value {
    json!({ "ok": ok, "detail": detail.into() })
}

/// The mock data's answers: one domain (fernwayhq) has no DKIM.
pub fn mock_checks(d: &str) -> Map<String, Value> {
    let bad = d.contains("fernwayhq");
    let mut m = Map::new();
    m.insert("mx".into(), c(true, "Google Workspace"));
    m.insert("spf".into(), c(true, "v=spf1 include:_spf.google.com ~all"));
    m.insert(
        "dkim".into(),
        c(
            !bad,
            if bad {
                "No DKIM key found"
            } else {
                "google._domainkey"
            },
        ),
    );
    m.insert("dmarc".into(), c(true, "v=DMARC1; p=none"));
    m.insert("redirect".into(), c(true, "→ fernway.io"));
    m
}

pub async fn check_domain(o: &Out, domain: &str) -> Value {
    let d = crate::toolkit::js::trim(&domain.to_lowercase()).to_owned();
    let checks = if o.mock || !o.live_dns {
        if o.mock {
            mock_checks(&d)
        } else {
            let mut m = Map::new();
            for k in CHECKS {
                m.insert(k.into(), c(false, "Not checked"));
            }
            m
        }
    } else {
        live_checks(&d).await
    };
    let ok = ["mx", "spf", "dkim", "dmarc"]
        .iter()
        .all(|k| checks[*k]["ok"] == true);
    json!({ "domain": d, "checks": checks, "ok": ok, "checked_at": chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string() })
}

async fn live_checks(d: &str) -> Map<String, Value> {
    let mx = dns::mx(d).await;
    let spf = dns::txt(d)
        .await
        .into_iter()
        .find(|t| t.to_lowercase().starts_with("v=spf1"));
    let dmarc = dns::txt(&format!("_dmarc.{d}"))
        .await
        .into_iter()
        .find(|t| t.to_lowercase().starts_with("v=dmarc1"));
    let mut dkim = None;
    for sel in SELECTORS {
        if dns::txt(&format!("{sel}._domainkey.{d}"))
            .await
            .iter()
            .any(|t| t.contains("p="))
        {
            dkim = Some(format!("{sel}._domainkey"));
            break;
        }
    }
    let redirect = match gtm_providers::http_builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .ok()
        .map(|h| h.get(format!("http://{d}")))
    {
        Some(rq) => match rq.send().await {
            Ok(r) => {
                let host = r
                    .url()
                    .host_str()
                    .unwrap_or("")
                    .trim_start_matches("www.")
                    .to_owned();
                if !host.is_empty() && host != d {
                    c(true, format!("→ {host}"))
                } else {
                    c(false, "Doesn't redirect to your site")
                }
            }
            Err(_) => c(false, "Didn't load"),
        },
        None => c(false, "Didn't load"),
    };
    let mut m = Map::new();
    let mut mx = mx;
    mx.sort_by_key(|x| x.0);
    m.insert(
        "mx".into(),
        match mx.first() {
            Some((_, ex)) => c(true, ex.clone()),
            None => c(false, "No MX records"),
        },
    );
    m.insert(
        "spf".into(),
        match spf {
            Some(t) => c(true, t),
            None => c(false, "No SPF record"),
        },
    );
    m.insert(
        "dkim".into(),
        match dkim {
            Some(t) => c(true, t),
            None => c(false, "No DKIM key on common selectors"),
        },
    );
    m.insert(
        "dmarc".into(),
        match dmarc {
            Some(t) => c(true, t),
            None => c(false, "No DMARC record"),
        },
    );
    m.insert("redirect".into(), redirect);
    m
}

/// Checks every domain the workspace sends from (from its sending tool's mailboxes) and saves the results.
pub async fn check_workspace(db: &PgPool, ws: &str) -> Result<Vec<Value>> {
    let Some(snd) = sender_for(db, ws, "instantly").await? else {
        return Ok(vec![]);
    };
    let o = Out::for_ws(ws);
    let mut domains: Vec<String> = vec![];
    for m in snd.mailboxes().await? {
        let d = m.email.split('@').nth(1).unwrap_or("").to_owned();
        if !d.is_empty() && !domains.contains(&d) {
            domains.push(d);
        }
    }
    let mut out = vec![];
    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    for d in domains {
        let h = check_domain(&o, &d).await;
        sqlx::query("insert into outbound_domains (workspace_id, domain, checks, ok, checked_at) values ($1::uuid,$2,$3,$4,now()) on conflict (workspace_id, domain) do update set checks = excluded.checks, ok = excluded.ok, checked_at = now()")
            .bind(ws)
            .bind(&d)
            .bind(&h["checks"])
            .bind(h["ok"] == true)
            .execute(db)
            .await?;
        if h["ok"] != true {
            let failing: Vec<String> = CHECKS
                .iter()
                .filter(|k| **k != "redirect" && h["checks"][**k]["ok"] != true)
                .map(|k| k.to_uppercase())
                .collect();
            sqlx::query("insert into outbound_cards (workspace_id, rule, key, title, why, next, action) values ($1::uuid,'domain',$2,$3,$4,$5,$6) on conflict do nothing")
                .bind(ws)
                .bind(format!("{d}:{today}"))
                .bind(format!("{d}: {} failing", failing.join(", ")))
                .bind(format!("Mail from {d} is more likely to land in spam until it's fixed"))
                .bind("Open the domain checks")
                .bind(json!({ "kind": "checklist" }))
                .execute(db)
                .await?;
        }
        out.push(h);
    }
    Ok(out)
}

pub async fn saved_health(db: &PgPool, ws: &str) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(
        "select to_jsonb(x) from (select domain, checks, ok, checked_at from outbound_domains where workspace_id::text = $1 order by ok, domain) x",
    )
    .bind(ws)
    .fetch_all(db)
    .await?)
}

pub async fn health_tick(db: &PgPool) -> Result<()> {
    let rows: Vec<String> = sqlx::query_scalar(
        "select workspace_id::text from client_secrets where name = 'INSTANTLY_API_KEY'",
    )
    .fetch_all(db)
    .await?;
    for ws in rows {
        let _ = check_workspace(db, &ws).await;
    }
    Ok(())
}

/// A small DNS client (TXT and MX over UDP to the system's first name server), as Node's `dns.resolveTxt/resolveMx`.
mod dns {
    fn server() -> String {
        std::fs::read_to_string("/etc/resolv.conf")
            .ok()
            .and_then(|t| {
                t.lines()
                    .filter_map(|l| l.trim().strip_prefix("nameserver"))
                    .map(|x| x.trim().to_owned())
                    .find(|x| x.parse::<std::net::IpAddr>().is_ok())
            })
            .map(|ip| {
                if ip.contains(':') {
                    format!("[{ip}]:53")
                } else {
                    format!("{ip}:53")
                }
            })
            .unwrap_or_else(|| "127.0.0.1:53".into())
    }

    fn query(name: &str, qtype: u16, id: u16) -> Vec<u8> {
        let mut q = vec![];
        q.extend(id.to_be_bytes());
        q.extend([0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0]);
        for label in name.trim_end_matches('.').split('.') {
            q.push(label.len().min(63) as u8);
            q.extend(label.as_bytes().iter().take(63));
        }
        q.push(0);
        q.extend(qtype.to_be_bytes());
        q.extend(1u16.to_be_bytes());
        q
    }

    /// A name at `pos` (with compression pointers); returns the name and the position after it.
    fn name_at(buf: &[u8], mut pos: usize) -> Option<(String, usize)> {
        let mut labels = vec![];
        let mut end = None;
        for _ in 0..64 {
            let len = *buf.get(pos)? as usize;
            if len == 0 {
                pos += 1;
                break;
            }
            if len & 0xC0 == 0xC0 {
                let ptr = ((len & 0x3F) << 8) | *buf.get(pos + 1)? as usize;
                end.get_or_insert(pos + 2);
                pos = ptr;
                continue;
            }
            labels.push(String::from_utf8_lossy(buf.get(pos + 1..pos + 1 + len)?).into_owned());
            pos += 1 + len;
        }
        Some((labels.join("."), end.unwrap_or(pos)))
    }

    /// Answer records of one type: (rdata start, rdata length).
    fn answers(buf: &[u8], qtype: u16) -> Vec<(usize, usize)> {
        let mut out = vec![];
        let Some(hdr) = buf.get(..12) else {
            return out;
        };
        let qd = u16::from_be_bytes([hdr[4], hdr[5]]);
        let an = u16::from_be_bytes([hdr[6], hdr[7]]);
        let mut pos = 12;
        for _ in 0..qd {
            let Some((_, p)) = name_at(buf, pos) else {
                return out;
            };
            pos = p + 4;
        }
        for _ in 0..an {
            let Some((_, p)) = name_at(buf, pos) else {
                return out;
            };
            let Some(h) = buf.get(p..p + 10) else {
                return out;
            };
            let t = u16::from_be_bytes([h[0], h[1]]);
            let len = u16::from_be_bytes([h[8], h[9]]) as usize;
            if t == qtype {
                out.push((p + 10, len));
            }
            pos = p + 10 + len;
        }
        out
    }

    async fn ask(name: &str, qtype: u16) -> Option<Vec<u8>> {
        let sock = tokio::net::UdpSocket::bind("0.0.0.0:0").await.ok()?;
        let mut idb = [0u8; 2];
        getrandom::fill(&mut idb).ok()?;
        let id = u16::from_be_bytes(idb);
        sock.send_to(&query(name, qtype, id), server()).await.ok()?;
        let mut buf = vec![0u8; 4096];
        let n = tokio::time::timeout(std::time::Duration::from_secs(5), sock.recv(&mut buf))
            .await
            .ok()?
            .ok()?;
        buf.truncate(n);
        (buf.get(..2) == Some(&id.to_be_bytes()[..])).then_some(buf)
    }

    pub async fn txt(name: &str) -> Vec<String> {
        let Some(buf) = ask(name, 16).await else {
            return vec![];
        };
        answers(&buf, 16)
            .into_iter()
            .map(|(start, len)| {
                let mut s = vec![];
                let mut p = start;
                while p < start + len {
                    let l = buf.get(p).copied().unwrap_or(0) as usize;
                    s.extend(buf.get(p + 1..p + 1 + l).unwrap_or(&[]));
                    p += 1 + l;
                }
                String::from_utf8_lossy(&s).into_owned()
            })
            .collect()
    }

    pub async fn mx(name: &str) -> Vec<(u16, String)> {
        let Some(buf) = ask(name, 15).await else {
            return vec![];
        };
        answers(&buf, 15)
            .into_iter()
            .filter_map(|(start, _)| {
                let pref = u16::from_be_bytes([*buf.get(start)?, *buf.get(start + 1)?]);
                Some((pref, name_at(&buf, start + 2)?.0))
            })
            .collect()
    }
}
