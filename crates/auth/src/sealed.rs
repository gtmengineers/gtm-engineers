//! Sealed secrets, version 2 (security plan item 15, hole 11).
//!
//! What changed from the v1 wire format in [`crate::compat::seal`] (`iv.tag.body`, key = one SHA-256 of a setting):
//! - Every value says what it is: `v2.<kid>.<iv>.<tag>.<body>` (version label + key id).
//! - Each purpose gets its own key, made with HKDF-SHA256 from its secret (`ABM_SECRET_KEY`, `CONNECTIONS_SECRET_KEY`,
//!   `X_TOKEN_KEY`, `GEN_KEYS_SECRET`, else `SEAL_MASTER_KEY`). Meta, WordPress and own media keys share the gen secret
//!   but not a key.
//! - Each value is tied to where it is kept: the caller's context (table, row, field) is authenticated as associated
//!   data, so a value copied into another row, company or field does not open.
//! - No guessable fallbacks. A missing secret in a live app means sealing refuses (and the server refuses to start,
//!   [`live_refusal`]); outside live a random master key is made once and kept in `.dev/seal-master.key` (or
//!   `SEAL_KEY_FILE`), this user only.
//! - v1 values still open (with the old key derivations, fallbacks included, only for reading) and report `stale`, so
//!   the caller writes them back as v2.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hkdf::Hkdf;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::Mutex;

/// What a key is for. Each has its own key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// ABM, client secrets (`client_secrets`), LinkedIn, Google Ads, Slack, install settings, AI keys.
    Abm,
    /// The Composio key and its webhook secret (`CONNECTIONS_SECRET_KEY`).
    Connections,
    /// X (Twitter) import tokens (`X_TOKEN_KEY`).
    X,
    /// The company's own fal / Higgsfield keys (`gen_keys`).
    Gen,
    /// Meta page tokens.
    Meta,
    /// WordPress application passwords.
    Wp,
}

impl Purpose {
    fn label(self) -> &'static str {
        match self {
            Purpose::Abm => "abm",
            Purpose::Connections => "connections",
            Purpose::X => "x",
            Purpose::Gen => "gen",
            Purpose::Meta => "meta",
            Purpose::Wp => "wp",
        }
    }
    /// The settings that hold this purpose's secret, in order (then `SEAL_MASTER_KEY`).
    fn settings(self) -> &'static [&'static str] {
        match self {
            Purpose::Abm => &["ABM_SECRET_KEY"],
            Purpose::Connections => &["CONNECTIONS_SECRET_KEY"],
            Purpose::X => &["X_TOKEN_KEY"],
            Purpose::Gen | Purpose::Meta | Purpose::Wp => &["GEN_KEYS_SECRET", "X_TOKEN_KEY"],
        }
    }
    /// The v1 keys this purpose's old values may have been sealed with (reading only; fallbacks included on purpose,
    /// so values saved before v2 still open once and are sealed again). Both with and without the purpose's own
    /// setting: an install that only now got one (desktop's connections and X keys) still opens what the fallback
    /// sealed.
    fn legacy(self, get: &dyn Fn(&str) -> Option<String>) -> Vec<[u8; 32]> {
        use crate::compat::{abm_key_material, provider_key_material, x_key_material};
        let set = |k: &str| get(k).filter(|v| !v.is_empty());
        let mut out: Vec<[u8; 32]> = Vec::new();
        let mut add = |k: [u8; 32]| {
            if !out.contains(&k) {
                out.push(k);
            }
        };
        match self {
            Purpose::Abm => {
                let (sr, db) = (get("SUPABASE_SERVICE_ROLE_KEY"), get("DATABASE_URL"));
                add(abm_key_material(
                    get("ABM_SECRET_KEY").as_deref(),
                    sr.as_deref(),
                    db.as_deref(),
                ));
                add(abm_key_material(None, sr.as_deref(), db.as_deref()));
            }
            Purpose::Connections => {
                let fallback = set("SUPABASE_SERVICE_ROLE_KEY")
                    .or_else(|| set("DATABASE_URL"))
                    .map_or_else(|| "connections:dev".into(), |v| format!("connections:{v}"));
                if let Some(k) = set("CONNECTIONS_SECRET_KEY") {
                    add(Sha256::digest(k.as_bytes()).into());
                }
                add(Sha256::digest(fallback.as_bytes()).into());
            }
            Purpose::X => {
                let cs = get("X_CLIENT_SECRET");
                add(x_key_material(get("X_TOKEN_KEY").as_deref(), cs.as_deref()));
                add(x_key_material(None, cs.as_deref()));
            }
            Purpose::Gen | Purpose::Meta => {
                let meta = self == Purpose::Meta;
                let (g, x) = (get("GEN_KEYS_SECRET"), get("X_TOKEN_KEY"));
                for k in [
                    provider_key_material(meta, g.as_deref(), x.as_deref()),
                    provider_key_material(meta, g.as_deref(), None),
                    provider_key_material(meta, None, x.as_deref()),
                ]
                .into_iter()
                .flatten()
                {
                    add(k);
                }
            }
            Purpose::Wp => {
                for s in [set("GEN_KEYS_SECRET"), set("X_TOKEN_KEY")]
                    .into_iter()
                    .flatten()
                {
                    add(Sha256::digest(format!("wp-keys:{s}")).into());
                }
                add(Sha256::digest(b"wp-keys:dev-only").into());
            }
        }
        out
    }
}

/// Why a value couldn't be sealed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SealError {
    /// No secret for this purpose (a live app with the setting missing).
    NotSetUp,
    /// The random number source or the cipher failed.
    Failed,
}

impl std::fmt::Display for SealError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            SealError::NotSetUp => "Key storage isn't set up yet",
            SealError::Failed => "Couldn't seal",
        })
    }
}
impl std::error::Error for SealError {}

/// An opened value. `stale` = sealed the old way (v1): write it back with [`Keys::seal`].
#[derive(Debug)]
pub struct Opened {
    pub plain: Vec<u8>,
    pub stale: bool,
}

#[derive(Clone)]
struct Current {
    key: [u8; 32],
    kid: String,
}

/// The keys of one purpose: the current v2 key (None when its secret is missing in live) and the v1 keys old values
/// may have been sealed with. Never printed.
#[derive(Clone)]
pub struct Keys {
    purpose: Purpose,
    current: Option<Current>,
    /// Keys being rotated out (`SEAL_PREVIOUS_KEYS`, `<SETTING>_PREVIOUS`): they still open, never seal.
    previous: Vec<Current>,
    legacy: Vec<[u8; 32]>,
}

impl std::fmt::Debug for Keys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Keys")
            .field("purpose", &self.purpose)
            .field("kid", &self.current.as_ref().map(|c| c.kid.as_str()))
            .finish_non_exhaustive()
    }
}

fn derive(purpose: Purpose, secret: &[u8]) -> Current {
    let hk = Hkdf::<Sha256>::new(Some(b"gtme/seal/v2"), secret);
    let mut key = [0u8; 32];
    // 32 bytes is far below HKDF-SHA256's limit (8160), so expand cannot fail.
    let _ = hk.expand(
        format!("gtme/seal/v2/{}", purpose.label()).as_bytes(),
        &mut key,
    );
    let mut h = Sha256::new();
    h.update(b"gtme/kid/v2");
    h.update(key);
    let kid = crate::compat::hex(&h.finalize()[..4]);
    Current { key, kid }
}

fn is_live(get: &dyn Fn(&str) -> Option<String>) -> bool {
    get("APP_MODE")
        .or_else(|| get("NEXT_PUBLIC_APP_MODE"))
        .as_deref()
        == Some("live")
}

/// The configured secret for a purpose (its own settings, then `SEAL_MASTER_KEY`), never a made-up one.
fn configured(purpose: Purpose, get: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    purpose
        .settings()
        .iter()
        .chain(&["SEAL_MASTER_KEY"])
        .find_map(|k| get(k).filter(|v| !v.trim().is_empty()))
}

/// Secrets being rotated out: `<SETTING>_PREVIOUS` for this purpose's settings (and `SEAL_MASTER_KEY_PREVIOUS`), then
/// `SEAL_PREVIOUS_KEYS`; each a comma- or newline-separated list.
fn previous_secrets(purpose: Purpose, get: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let names = purpose
        .settings()
        .iter()
        .chain(&["SEAL_MASTER_KEY"])
        .map(|k| format!("{k}_PREVIOUS"))
        .chain(["SEAL_PREVIOUS_KEYS".to_owned()]);
    for n in names {
        for v in get(&n).unwrap_or_default().split([',', '\n']) {
            let v = v.trim();
            if !v.is_empty() && !out.iter().any(|x| x == v) {
                out.push(v.to_owned());
            }
        }
    }
    out
}

static DEV_MASTER: Mutex<Option<(PathBuf, Vec<u8>)>> = Mutex::new(None);

/// Outside live only: a random master key made once and kept in a file this user alone can read.
fn dev_master(get: &dyn Fn(&str) -> Option<String>) -> Option<Vec<u8>> {
    let path = get("SEAL_KEY_FILE")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".dev").join("seal-master.key"));
    let mut g = DEV_MASTER.lock().ok()?;
    if let Some((p, k)) = g.as_ref()
        && *p == path
    {
        return Some(k.clone());
    }
    let read = |p: &std::path::Path| {
        std::fs::read_to_string(p)
            .ok()
            .and_then(|s| URL_SAFE_NO_PAD.decode(s.trim()).ok())
            .filter(|k| k.len() == 32)
    };
    let key = match read(&path) {
        Some(k) => k,
        None => {
            let mut k = [0u8; 32];
            getrandom::fill(&mut k).ok()?;
            if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir).ok()?;
            }
            // Written to a temporary name, then linked into place: two processes starting together agree on one key.
            let tmp = path.with_extension(format!("tmp{}", std::process::id()));
            let mut o = std::fs::OpenOptions::new();
            o.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                o.mode(0o600);
            }
            let _ = std::fs::remove_file(&tmp);
            {
                use std::io::Write;
                let mut f = o.open(&tmp).ok()?;
                f.write_all(URL_SAFE_NO_PAD.encode(k).as_bytes()).ok()?;
                f.sync_all().ok()?;
            }
            let linked = std::fs::hard_link(&tmp, &path);
            let _ = std::fs::remove_file(&tmp);
            match linked {
                Ok(()) => k.to_vec(),
                Err(_) => read(&path)?,
            }
        }
    };
    *g = Some((path, key.clone()));
    Some(key)
}

impl Keys {
    /// The keys for a purpose from this process's settings.
    pub fn from_env(purpose: Purpose) -> Keys {
        Self::from_lookup(purpose, &|k| std::env::var(k).ok())
    }

    pub fn from_lookup(purpose: Purpose, get: &dyn Fn(&str) -> Option<String>) -> Keys {
        let secret = configured(purpose, get)
            .map(String::into_bytes)
            .or_else(|| (!is_live(get)).then(|| dev_master(get)).flatten());
        let prev = previous_secrets(purpose, get);
        let mut legacy = purpose.legacy(get);
        for p in &prev {
            // A secret rotated out may also have sealed v1 values (SHA-256 of it, as before v2).
            let only = |k: &str| purpose.settings().contains(&k).then(|| p.clone());
            for k in purpose.legacy(&only) {
                if !legacy.contains(&k) {
                    legacy.push(k);
                }
            }
        }
        let current = secret.map(|s| derive(purpose, &s));
        let previous = prev
            .iter()
            .map(|p| derive(purpose, p.as_bytes()))
            .filter(|p| current.as_ref().is_none_or(|c| c.kid != p.kid))
            .collect();
        Keys {
            purpose,
            current,
            previous,
            legacy,
        }
    }

    /// Keys from a secret the caller holds (tests, fixed vectors). `legacy` are v1 keys that may still open old values.
    pub fn from_secret(purpose: Purpose, secret: &[u8], legacy: Vec<[u8; 32]>) -> Keys {
        Keys {
            purpose,
            current: Some(derive(purpose, secret)),
            previous: vec![],
            legacy,
        }
    }

    /// From one 32-byte key: v2 keys derived from it, and it opens v1 values sealed with it directly.
    pub fn fixed(purpose: Purpose, key: [u8; 32]) -> Keys {
        Self::from_secret(purpose, &key, vec![key])
    }

    /// Can new values be sealed?
    pub fn ready(&self) -> bool {
        self.current.is_some()
    }

    fn aad(&self, kid: &str, ctx: &str) -> Vec<u8> {
        format!("gtme/seal/v2|{}|{kid}|{ctx}", self.purpose.label()).into_bytes()
    }

    /// Seal `plain` for the place named by `ctx` (e.g. `client_secrets|<company>|<name>`).
    pub fn seal(&self, ctx: &str, plain: &[u8]) -> Result<String, SealError> {
        let cur = self.current.as_ref().ok_or(SealError::NotSetUp)?;
        let mut iv = [0u8; 12];
        getrandom::fill(&mut iv).map_err(|_| SealError::Failed)?;
        let out = Aes256Gcm::new((&cur.key).into())
            .encrypt(
                Nonce::from_slice(&iv),
                Payload {
                    msg: plain,
                    aad: &self.aad(&cur.kid, ctx),
                },
            )
            .map_err(|_| SealError::Failed)?;
        let (body, tag) = out.split_at(out.len() - 16);
        Ok(format!(
            "v2.{}.{}.{}.{}",
            cur.kid,
            URL_SAFE_NO_PAD.encode(iv),
            URL_SAFE_NO_PAD.encode(tag),
            URL_SAFE_NO_PAD.encode(body)
        ))
    }

    /// Open a value sealed for `ctx`. v2: with the current key (or one being rotated out: `stale`) and the same
    /// context. v1: with an old key (`stale` = write it back sealed as v2). None when it won't open.
    pub fn open(&self, ctx: &str, value: &str) -> Option<Opened> {
        if let Some(rest) = value.strip_prefix("v2.") {
            let mut p = rest.split('.');
            let (kid, iv, tag, body) = (p.next()?, p.next()?, p.next()?, p.next()?);
            if p.next().is_some() {
                return None;
            }
            let (cur, stale) = match self.current.as_ref().filter(|c| c.kid == kid) {
                Some(c) => (c, false),
                None => (self.previous.iter().find(|c| c.kid == kid)?, true),
            };
            let iv = URL_SAFE_NO_PAD.decode(iv).ok()?;
            let tag = URL_SAFE_NO_PAD.decode(tag).ok()?;
            let mut msg = URL_SAFE_NO_PAD.decode(body).ok()?;
            if iv.len() != 12 || tag.len() != 16 {
                return None;
            }
            msg.extend(tag);
            let plain = Aes256Gcm::new((&cur.key).into())
                .decrypt(
                    Nonce::from_slice(&iv),
                    Payload {
                        msg: &msg,
                        aad: &self.aad(kid, ctx),
                    },
                )
                .ok()?;
            return Some(Opened { plain, stale });
        }
        self.legacy
            .iter()
            .find_map(|k| crate::compat::open(k, value).map(|plain| Opened { plain, stale: true }))
    }

    /// The old (v1) format with the first old key: only for tests of installs that still hold such values.
    pub fn seal_v1(&self, plain: &[u8]) -> Result<String, SealError> {
        let k = self.legacy.first().ok_or(SealError::NotSetUp)?;
        let mut iv = [0u8; 12];
        getrandom::fill(&mut iv).map_err(|_| SealError::Failed)?;
        crate::compat::seal(k, &iv, plain).map_err(|_| SealError::Failed)
    }

    /// [`Keys::open`] as UTF-8 text, dropping the stale flag.
    pub fn open_text(&self, ctx: &str, value: &str) -> Option<String> {
        String::from_utf8(self.open(ctx, value)?.plain).ok()
    }
}

/// The sealed shape, v1 (`iv.tag.body`, 12-byte iv, 16-byte tag) or v2 (`v2.kid.iv.tag.body`).
pub fn looks_sealed(s: &str) -> bool {
    let b64 = |x: &str| {
        x.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    let p: Vec<&str> = s.split('.').collect();
    match p.as_slice() {
        [iv, tag, body] => {
            iv.len() == 16 && tag.len() == 22 && [iv, tag, body].iter().all(|x| b64(x))
        }
        ["v2", kid, iv, tag, body] => {
            kid.len() == 8
                && kid.bytes().all(|b| b.is_ascii_hexdigit())
                && iv.len() == 16
                && tag.len() == 22
                && [iv, tag, body].iter().all(|x| b64(x))
        }
        _ => false,
    }
}

/// A live app with a sealing secret missing: what to say instead of starting (None = fine). Outside live a random
/// key is kept in a file instead, so nothing is refused there.
pub fn live_refusal(get: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    if !is_live(get) {
        return None;
    }
    let missing: Vec<&str> = [Purpose::Abm, Purpose::Connections, Purpose::X, Purpose::Gen]
        .into_iter()
        .filter(|p| configured(*p, get).is_none())
        .map(|p| p.settings()[0])
        .collect();
    (!missing.is_empty()).then(|| {
        format!(
            "a live app needs its sealing keys: set SEAL_MASTER_KEY (a long random value), or {}",
            missing.join(", ")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |k| {
            pairs
                .iter()
                .find(|(a, _)| *a == k)
                .map(|(_, v)| (*v).to_owned())
        }
    }

    #[test]
    fn v2_round_trip_label_and_kid() {
        let k = Keys::from_lookup(
            Purpose::Abm,
            &env(&[("ABM_SECRET_KEY", "s1"), ("APP_MODE", "live")]),
        );
        let s = k.seal("client_secrets|c1|key:x", b"hello").expect("seal");
        assert!(s.starts_with("v2.") && s.split('.').count() == 5 && looks_sealed(&s));
        let o = k.open("client_secrets|c1|key:x", &s).expect("open");
        assert_eq!((o.plain.as_slice(), o.stale), (&b"hello"[..], false));
    }

    #[test]
    fn moved_or_tampered_values_fail() {
        let k = Keys::from_lookup(Purpose::Abm, &env(&[("ABM_SECRET_KEY", "s1")]));
        let s = k.seal("client_secrets|c1|key:x", b"hello").expect("seal");
        assert!(
            k.open("client_secrets|c2|key:x", &s).is_none(),
            "other company"
        );
        assert!(
            k.open("client_secrets|c1|key:y", &s).is_none(),
            "other field"
        );
        // Another purpose with the same secret has another key.
        let other = Keys::from_lookup(
            Purpose::Connections,
            &env(&[("CONNECTIONS_SECRET_KEY", "s1")]),
        );
        assert!(other.open("client_secrets|c1|key:x", &s).is_none());
        // One changed letter in the body, or a forged key id.
        let mut bad = s.clone().into_bytes();
        let last = bad.len() - 1;
        bad[last] = if bad[last] == b'A' { b'B' } else { b'A' };
        assert!(
            k.open(
                "client_secrets|c1|key:x",
                &String::from_utf8(bad).expect("utf8")
            )
            .is_none()
        );
        let forged = s.replacen(&s[3..11], "00000000", 1);
        assert!(k.open("client_secrets|c1|key:x", &forged).is_none());
    }

    #[test]
    fn v1_values_open_and_are_stale() {
        let get = env(&[("DATABASE_URL", "postgres://x")]);
        let old = crate::compat::abm_key_material(None, None, Some("postgres://x"));
        let v1 = crate::compat::seal(&old, &[1; 12], b"\"old\"").expect("v1");
        let k = Keys::from_lookup(Purpose::Abm, &|n| {
            if n == "SEAL_MASTER_KEY" {
                Some("m".into())
            } else {
                get(n)
            }
        });
        let o = k.open("anything", &v1).expect("v1 opens");
        assert!(o.stale);
        let v2 = k.seal("client_secrets|c|n", &o.plain).expect("reseal");
        assert!(!k.open("client_secrets|c|n", &v2).expect("v2").stale);
        // The old "connections:dev" key still opens what it sealed, but new values never use it.
        let dev: [u8; 32] = Sha256::digest(b"connections:dev").into();
        let v1c = crate::compat::seal(&dev, &[2; 12], b"key").expect("v1");
        let c = Keys::from_lookup(Purpose::Connections, &env(&[("SEAL_MASTER_KEY", "m")]));
        assert!(c.open("x", &v1c).expect("opens").stale);
        let v2c = c.seal("x", b"key").expect("seal");
        assert!(crate::compat::open(&dev, &v2c).is_none());
    }

    /// Desktop now makes its own X and connections keys: tokens sealed before with the fallbacks still open.
    #[test]
    fn old_fallback_keys_still_open_after_a_key_is_set() {
        let x_old = crate::compat::x_key_material(None, Some("client-secret"));
        let v1 = crate::compat::seal(&x_old, &[4; 12], b"{}").expect("v1");
        let x = Keys::from_lookup(
            Purpose::X,
            &env(&[("X_TOKEN_KEY", "new"), ("X_CLIENT_SECRET", "client-secret")]),
        );
        assert!(x.open("x_import_tokens|w", &v1).expect("opens").stale);
        let c_old: [u8; 32] = Sha256::digest(b"connections:postgres://db").into();
        let v1 = crate::compat::seal(&c_old, &[5; 12], b"k").expect("v1");
        let c = Keys::from_lookup(
            Purpose::Connections,
            &env(&[
                ("CONNECTIONS_SECRET_KEY", "new"),
                ("DATABASE_URL", "postgres://db"),
            ]),
        );
        assert!(
            c.open("client_secrets|c|COMPOSIO_API_KEY", &v1)
                .expect("opens")
                .stale
        );
    }

    /// Rotation: the old secret listed as previous still opens its values (stale, so they're sealed again with the new
    /// one); without it they don't open.
    #[test]
    fn previous_keys_open_and_reseal() {
        let old = Keys::from_lookup(Purpose::Abm, &env(&[("ABM_SECRET_KEY", "old")]));
        let v2 = old.seal("c", b"v").expect("seal");
        let v1 = old.seal_v1(b"w").expect("v1");
        let bare = Keys::from_lookup(Purpose::Abm, &env(&[("ABM_SECRET_KEY", "new")]));
        assert!(bare.open("c", &v2).is_none() && bare.open("c", &v1).is_none());
        for name in ["SEAL_PREVIOUS_KEYS", "ABM_SECRET_KEY_PREVIOUS"] {
            let new = Keys::from_lookup(
                Purpose::Abm,
                &env(&[("ABM_SECRET_KEY", "new"), (name, "x, old")]),
            );
            let o = new.open("c", &v2).expect("previous opens");
            assert!(o.stale && o.plain == b"v");
            assert!(new.open("other", &v2).is_none(), "still tied to its place");
            assert!(new.open("c", &v1).expect("old v1 opens").stale);
            let again = new.seal("c", &o.plain).expect("reseal");
            assert!(!new.open("c", &again).expect("current").stale);
            assert!(bare.open("c", &again).is_some());
        }
    }

    #[test]
    fn live_without_secret_refuses_and_never_guesses() {
        let get = env(&[("APP_MODE", "live"), ("DATABASE_URL", "postgres://x")]);
        let k = Keys::from_lookup(Purpose::Connections, &get);
        assert!(!k.ready());
        assert_eq!(k.seal("x", b"v"), Err(SealError::NotSetUp));
        let why = live_refusal(&get).expect("refuses");
        assert!(why.contains("SEAL_MASTER_KEY") && why.contains("CONNECTIONS_SECRET_KEY"));
        assert!(live_refusal(&env(&[("APP_MODE", "live"), ("SEAL_MASTER_KEY", "m")])).is_none());
        assert!(live_refusal(&env(&[])).is_none());
    }

    #[test]
    fn outside_live_a_random_key_is_kept_in_a_private_file() {
        let dir = std::env::temp_dir().join(format!("gtm-seal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("seal-master.key");
        let f = file.to_string_lossy().into_owned();
        let pairs = [("SEAL_KEY_FILE", f.as_str())];
        let a = Keys::from_lookup(Purpose::Abm, &env(&pairs));
        let s = a.seal("c", b"v").expect("seal");
        *DEV_MASTER.lock().expect("lock") = None; // as a new process
        let b = Keys::from_lookup(Purpose::Abm, &env(&pairs));
        assert_eq!(b.open_text("c", &s).as_deref(), Some("v"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).expect("file").permissions().mode();
            assert_eq!(mode & 0o077, 0, "this user only");
        }
        // Not the guessable key either.
        let guess = Keys::fixed(
            Purpose::Abm,
            crate::compat::abm_key_material(None, None, None),
        );
        assert!(guess.open("c", &s).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
