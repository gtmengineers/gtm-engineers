//! The app's secrets in the system keychain (stage 7.3f; Electron kept them with safeStorage). One item per data folder
//! holds { "secrets": the database password and sealing keys, "backup_code": … }, so the keychain asks at most once.
//! Files from before (local-secrets.json, backup-code.txt) move in on first start and are deleted once read back. When
//! the keychain can't be used (Linux for now, a refusal, GTM_KEYCHAIN=off for checks) they stay in private files
//! (this user only), as before.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const SERVICE: &str = "GTM Engineers";

static CACHE: Mutex<Option<(PathBuf, Value)>> = Mutex::new(None);
/// The keychain was there but wouldn't give the keys (the person clicked Deny, or a new unsigned build).
static REFUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// True when this start couldn't read the keychain: the caller must not make new keys over an install that has some.
pub fn refused() -> bool {
    REFUSED.load(std::sync::atomic::Ordering::Relaxed)
}

fn account(data: &Path) -> String {
    format!("app keys: {}", data.display())
}

fn keychain_on() -> bool {
    // Never from tests: they must not touch the person's keychain.
    cfg!(not(test))
        && cfg!(any(target_os = "macos", windows))
        && std::env::var("GTM_KEYCHAIN").as_deref() != Ok("off")
}

#[cfg(any(target_os = "macos", windows))]
fn kc_get(data: &Path) -> Result<Option<String>, String> {
    let e = keyring::Entry::new(SERVICE, &account(data)).map_err(|e| e.to_string())?;
    match e.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(any(target_os = "macos", windows))]
fn kc_set(data: &Path, v: &str) -> Result<(), String> {
    keyring::Entry::new(SERVICE, &account(data))
        .and_then(|e| e.set_password(v))
        .map_err(|e| e.to_string())
}

#[cfg(any(target_os = "macos", windows))]
pub fn forget(data: &Path) -> Result<(), String> {
    match keyring::Entry::new(SERVICE, &account(data)).and_then(|e| e.delete_credential()) {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
fn kc_get(_: &Path) -> Result<Option<String>, String> {
    Err("no keychain here".into())
}

#[cfg(not(any(target_os = "macos", windows)))]
fn kc_set(_: &Path, _: &str) -> Result<(), String> {
    Err("no keychain here".into())
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn forget(_: &Path) -> Result<(), String> {
    Ok(())
}

pub fn write_private(file: &Path, text: &str) -> Result<(), String> {
    std::fs::write(file, text).map_err(|e| format!("can't write {}: {e}", file.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// The files the values live in when the keychain isn't used (and came from before it was).
fn files(data: &Path) -> [(&'static str, PathBuf); 3] {
    [
        ("secrets", data.join("local-secrets.json")),
        ("backup_code", data.join("backup-code.txt")),
        ("other", data.join("local-keys.json")),
    ]
}

fn from_files(data: &Path) -> Value {
    let mut v = json!({});
    let [(_, s), (_, c), (_, o)] = files(data);
    // Anything else (the tunnel token): one JSON object.
    if let Some(Value::Object(m)) = std::fs::read_to_string(o)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    {
        for (k, x) in m {
            v[k] = x;
        }
    }
    if let Some(x) = std::fs::read_to_string(s)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    {
        v["secrets"] = x;
    }
    if let Ok(x) = std::fs::read_to_string(c) {
        v["backup_code"] = json!(x.trim());
    }
    v
}

fn to_files(data: &Path, v: &Value) -> Result<(), String> {
    let [(_, s), (_, c), (_, o)] = files(data);
    let other: serde_json::Map<String, Value> = v
        .as_object()
        .map(|m| {
            m.iter()
                .filter(|(k, _)| !matches!(k.as_str(), "secrets" | "backup_code"))
                .map(|(k, x)| (k.clone(), x.clone()))
                .collect()
        })
        .unwrap_or_default();
    if !other.is_empty() {
        write_private(&o, &Value::Object(other).to_string())?;
    }
    if v["secrets"].is_object() {
        write_private(&s, &v["secrets"].to_string())?;
    }
    if let Some(x) = v["backup_code"].as_str() {
        write_private(&c, x)?;
    }
    Ok(())
}

/// Everything, from the keychain (moving old files in) or the files. Read once, then kept in memory.
fn load(data: &Path) -> Value {
    if let Ok(g) = CACHE.lock()
        && let Some((d, v)) = g.as_ref()
        && d == data
    {
        return v.clone();
    }
    let files_now = from_files(data);
    let v = if keychain_on() {
        match kc_get(data) {
            Ok(Some(t)) => {
                let old = serde_json::from_str(&t).unwrap_or_else(|_| json!({}));
                let (v, changed) = merge(old, &files_now);
                if changed {
                    let _ = store(data, &v);
                } else {
                    remove_files(data);
                }
                v
            }
            Ok(None) => {
                if files_now != json!({}) {
                    let _ = store(data, &files_now);
                }
                files_now
            }
            Err(e) => {
                eprintln!("gtm desktop: keychain unavailable ({e}); keys stay in private files");
                REFUSED.store(true, std::sync::atomic::Ordering::Relaxed);
                files_now
            }
        }
    } else {
        files_now
    };
    if let Ok(mut g) = CACHE.lock() {
        *g = Some((data.to_owned(), v.clone()));
    }
    v
}

/// The keychain's values with the files' taken in. A file is only there when it was written after the keychain's copy
/// (the keychain was refused, or the data folder was put back from elsewhere), so on a difference the file's value is
/// the one in use; the keychain's stays beside it as `<name>_before`, never lost.
fn merge(mut v: Value, files: &Value) -> (Value, bool) {
    let mut changed = false;
    for (k, x) in files.as_object().into_iter().flatten() {
        if v[k] == *x {
            continue;
        }
        if !v[k].is_null() {
            v[format!("{k}_before")] = v[k].clone();
        }
        v[k] = x.clone();
        changed = true;
    }
    (v, changed)
}

fn remove_files(data: &Path) {
    for (_, f) in files(data) {
        let _ = std::fs::remove_file(f);
    }
}

/// Save to the keychain (and, once it reads back the same, delete the files), else to the files. Err when neither
/// took it (a full disk, a locked keychain): the caller must not say it was saved.
fn store(data: &Path, v: &Value) -> Result<(), String> {
    if keychain_on() {
        let text = v.to_string();
        if kc_set(data, &text).is_ok()
            && kc_get(data).ok().flatten().as_deref() == Some(text.as_str())
        {
            remove_files(data);
            return Ok(());
        }
        eprintln!("gtm desktop: couldn't save to the keychain; keys stay in private files");
    }
    to_files(data, v).map_err(|e| {
        eprintln!("gtm desktop: {e}");
        format!("Couldn't save the app's keys on this computer: {e}")
    })
}

pub fn get(data: &Path, key: &str) -> Option<Value> {
    let v = load(data);
    (!v[key].is_null()).then(|| v[key].clone())
}

/// Save one value. Err (and nothing kept, not even for this session) when it couldn't be saved.
pub fn set(data: &Path, key: &str, value: Value) -> Result<(), String> {
    let mut v = load(data);
    v[key] = value;
    store(data, &v)?;
    if let Ok(mut g) = CACHE.lock() {
        *g = Some((data.to_owned(), v));
    }
    Ok(())
}

/// `set`, then read back from where they are kept (not the cache): Ok only when the keys are saved for sure.
pub fn set_checked(data: &Path, key: &str, value: Value) -> Result<(), String> {
    set(data, key, value.clone())?;
    if let Ok(mut g) = CACHE.lock() {
        *g = None;
    }
    if load(data)[key] != value {
        return Err("the keys didn't read back after saving".into());
    }
    Ok(())
}

/// Where the keys are now, for the menu and checks.
pub fn place(data: &Path) -> &'static str {
    if files(data).iter().any(|(_, f)| f.exists()) {
        "private files"
    } else {
        "the keychain"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_differs_from_the_keychain_wins_and_nothing_is_lost() {
        let old = json!({ "secrets": { "db": "old" }, "backup_code": "same" });
        let (v, changed) = merge(
            old,
            &json!({ "secrets": { "db": "now" }, "backup_code": "same", "tunnel": "t" }),
        );
        assert!(changed);
        assert_eq!(v["secrets"], json!({ "db": "now" }));
        assert_eq!(v["secrets_before"], json!({ "db": "old" }));
        assert_eq!(v["tunnel"], "t");
        assert!(v["backup_code_before"].is_null());
        assert!(!merge(json!({ "a": 1 }), &json!({ "a": 1 })).1);
    }

    /// Tests never use the keychain: values go to private files, survive a fresh read, and the old files are what's read.
    #[test]
    fn files_when_the_keychain_is_off() {
        let d = std::env::temp_dir().join(format!("gtm-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("dir");
        assert!(get(&d, "secrets").is_none());
        set(&d, "secrets", json!({ "DB_PASSWORD": "pw" })).expect("saved");
        set(&d, "backup_code", json!("ABCD-EFGH")).expect("saved");
        set(&d, "tunnel_token", json!("tok")).expect("saved");
        *CACHE.lock().expect("lock") = None;
        assert_eq!(get(&d, "secrets"), Some(json!({ "DB_PASSWORD": "pw" })));
        assert_eq!(get(&d, "backup_code"), Some(json!("ABCD-EFGH")));
        assert_eq!(get(&d, "tunnel_token"), Some(json!("tok")));
        assert_eq!(place(&d), "private files");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let m = std::fs::metadata(d.join("local-secrets.json"))
                .expect("file")
                .permissions()
                .mode();
            assert_eq!(m & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
