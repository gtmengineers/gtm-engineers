//! Google Ads and LinkedIn Ads on the company's own developer apps (the app's pipeline/connections/own-apps.ts). The codes
//! are pasted in Settings › Get set up › Ad accounts and kept sealed in `client_secrets` (`app.<platform>.<field>`); the
//! server's own app (env) is used only when the company has none.

use sqlx::PgPool;
use std::collections::BTreeMap;

/// The fields each platform's app needs (developer_token may be empty).
fn fields(platform: &str) -> &'static [(&'static str, &'static str)] {
    match platform {
        "google-ads" => &[
            ("client_id", "GOOGLE_ADS_CLIENT_ID"),
            ("client_secret", "GOOGLE_ADS_CLIENT_SECRET"),
            ("developer_token", "GOOGLE_ADS_DEVELOPER_TOKEN"),
        ],
        "linkedin" => &[
            ("client_id", "LINKEDIN_CLIENT_ID"),
            ("client_secret", "LINKEDIN_CLIENT_SECRET"),
        ],
        _ => &[],
    }
}

/// One saved secret as the customer gave it (the app's `getClientSecret`): sealed values opened, older plain ones as is
/// (and sealed again as v2 the first time they're read).
pub async fn client_secret(db: &PgPool, company: &str, name: &str) -> Option<String> {
    crate::keys::secrets::get(db, company, name)
        .await
        .ok()
        .flatten()
}

/// The company's own app, else the server's (env); None when neither is complete.
pub async fn app_for(
    db: &PgPool,
    company: &str,
    platform: &str,
) -> Option<BTreeMap<String, String>> {
    let need = |m: &BTreeMap<String, String>| {
        fields(platform)
            .iter()
            .filter(|f| f.0 != "developer_token")
            .all(|f| m.get(f.0).is_some_and(|v| !v.is_empty()))
    };
    if !company.is_empty() {
        let mut own = BTreeMap::new();
        for (f, _) in fields(platform) {
            let v = client_secret(db, company, &format!("app.{platform}.{f}"))
                .await
                .unwrap_or_default();
            own.insert((*f).to_owned(), v);
        }
        if need(&own) {
            return Some(own);
        }
    }
    let env: BTreeMap<String, String> = fields(platform)
        .iter()
        .map(|(f, e)| ((*f).to_owned(), std::env::var(e).unwrap_or_default()))
        .collect();
    need(&env).then_some(env)
}

/// Whether the company saved its own app.
pub async fn has_own_app(db: &PgPool, company: &str, platform: &str) -> bool {
    let Some((first, _)) = fields(platform).first() else {
        return false;
    };
    client_secret(db, company, &format!("app.{platform}.{first}"))
        .await
        .is_some()
}

#[cfg(test)]
mod tests {
    #[test]
    fn sealed_shape() {
        use gtm_auth::sealed::looks_sealed;
        assert!(looks_sealed("abcdefghijklmnop.abcdefghijklmnopqrstuv.x"));
        assert!(looks_sealed(
            "v2.0a1b2c3d.abcdefghijklmnop.abcdefghijklmnopqrstuv.x"
        ));
        assert!(!looks_sealed("abc.def.ghi"));
        assert!(!looks_sealed("plain-key"));
    }
}
