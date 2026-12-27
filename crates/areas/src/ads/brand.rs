//! A company's brand for ads and pages (Node `abm-lp/serve.ts` brandOf): the name, logos, colors and fonts saved in
//! Creatives › Brand, falling back to the company's name from setup, then the workspace name.

use super::make::{BrandLook, Fonts};
use serde_json::Value;
use sqlx::PgPool;

#[derive(Debug, Clone, Default)]
pub struct Brand {
    pub name: String,
    pub logo_url: Option<String>,
    pub logo_dark_url: Option<String>,
    pub colors: Vec<String>,
    pub fonts: Fonts,
}
impl Brand {
    pub fn look(&self) -> BrandLook {
        BrandLook {
            name: self.name.clone(),
            colors: self.colors.clone(),
            fonts: self.fonts.clone(),
            tone: None,
        }
    }
}

pub fn app_origin() -> String {
    std::env::var("APP_URL")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "http://localhost:3300".into())
        .trim_end_matches('/')
        .to_owned()
}

async fn doc(db: &PgPool, company: &str, key: &str) -> Value {
    sqlx::query_scalar::<_, Value>(
        "select doc from company_state where company_id::text = $1 and key = $2",
    )
    .bind(company)
    .bind(key)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .unwrap_or(Value::Null)
}

pub async fn brand_of(db: &PgPool, company: &str) -> Brand {
    let g = doc(db, company, "gtm").await;
    let b = &g["creatives"]["brand"];
    let nonempty = |v: &Value| v.as_str().filter(|s| !s.is_empty()).map(str::to_owned);
    let mut name = nonempty(&b["logoText"]).unwrap_or_default();
    if name.is_empty() {
        name =
            nonempty(&doc(db, company, "search").await["context"]["company"]).unwrap_or_default();
    }
    if name.is_empty() {
        name = sqlx::query_scalar::<_, String>("select name from workspaces where id::text = $1")
            .bind(company)
            .fetch_optional(db)
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
    }
    // An uploaded logo wins over the one read from the site, through the public logo route.
    let public = |file: &Value, url: &Value| match nonempty(file) {
        Some(f) => Some(format!(
            "{}/api/brand/logo/public?k={}",
            app_origin(),
            urlencoding(&f)
        )),
        None => nonempty(url),
    };
    let logo_url = public(&b["logoFile"], &b["logoUrl"]);
    let logo_dark_url =
        public(&b["logoDarkFile"], &b["logoDarkUrl"]).filter(|d| Some(d) != logo_url.as_ref());
    let colors = b["colors"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|c| c.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let fonts = if b["fonts"]["head"].as_str().is_some_and(|h| !h.is_empty()) {
        Fonts {
            head: b["fonts"]["head"].as_str().unwrap_or("").into(),
            body: b["fonts"]["body"].as_str().unwrap_or("").into(),
        }
    } else {
        Fonts {
            head: "Inter".into(),
            body: "Inter".into(),
        }
    };
    Brand {
        name,
        logo_url,
        logo_dark_url,
        colors,
        fonts,
    }
}

/// JS encodeURIComponent.
pub fn urlencoding(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
