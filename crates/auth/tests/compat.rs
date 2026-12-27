use gtm_auth::compat::*;
use serde_json::{Value, json};
use std::{error::Error, path::Path, process::Command};

type Result = std::result::Result<(), Box<dyn Error>>;
fn vectors() -> std::result::Result<Value, serde_json::Error> {
    serde_json::from_str(include_str!("../vectors/golden.json"))
}

#[test]
fn real_ts_hash_and_token_vectors() -> Result {
    let v = vectors()?;
    for row in v["hashes"].as_array().ok_or("hashes")? {
        let input = row["input"].as_str().ok_or("input")?;
        let hash = hash_token(input);
        assert_eq!(hash, row["hash"]);
        assert_eq!(hash, row["oauth"]);
        assert_eq!(hash, row["api"]);
        assert_eq!(hash, row["linkedin"]);
        assert_eq!(pkce_challenge(input), row["pkce"]);
    }
    let entropy: [u8; 24] = std::array::from_fn(|i| i as u8);
    let (raw, prefix, hash) = workspace_key(&entropy);
    assert_eq!(raw, v["apiKey"]["token"]);
    assert_eq!(prefix, v["inserted"][0]["params"][3]);
    assert_eq!(hash, v["inserted"][0]["params"][4]);
    assert_eq!(token("", &entropy), v["tokens"]["invite"]);
    let entropy32: [u8; 32] = std::array::from_fn(|i| i as u8);
    for (field, prefix) in [("code", "gtmk_"), ("access", "gtmo_"), ("refresh", "gtmr_")] {
        assert_eq!(token(prefix, &entropy32), v["tokens"][field]);
    }
    Ok(())
}

#[test]
fn node_values_verify_in_rust() -> Result {
    let v = vectors()?;
    let secret = v["secret"].as_str().ok_or("secret")?;
    assert_eq!(
        shared_who(Some("test-salt-0001"), "ws", "dental|us", "maps"),
        v["shared"]
    );
    assert_eq!(ip_hash(secret, "127.0.0.1", "ws", "2026-12-18"), v["ip"]);
    assert_eq!(account_token(secret, "ws", "id12345678901"), v["account"]);
    assert_eq!(reader_path(secret, "pub", "base"), v["reader"]);
    assert_eq!(
        signed_token_id(secret, "ws", v["account"].as_str().ok_or("account")?),
        Some("id12345678901")
    );
    assert!(signed_token_id(secret, "wrong", v["account"].as_str().ok_or("account")?).is_none());
    let edit = v["edit"].as_str().ok_or("edit")?;
    assert_eq!(edit_token(secret, "ws", "page", 1_700_000_000_123), edit);
    assert_eq!(
        read_edit_token(secret, edit, 1_700_000_000_123),
        Some(("ws".into(), "page".into()))
    );
    assert!(read_edit_token(secret, edit, 1_700_007_200_000).is_none());
    assert!(read_edit_token("wrong", edit, 1_700_000_000_123).is_none());
    assert!(read_edit_token(secret, "bad.bad", 0).is_none());
    Ok(())
}

#[test]
fn rust_values_verify_with_real_ts() -> Result {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    // Needs the Node app's copy (`.oss-ref`, local only): on CI the saved vectors cover Node → Rust.
    if !root.join(".oss-ref/node_modules/.bin/tsx").exists() {
        eprintln!("skipped: .oss-ref is not here");
        return Ok(());
    }
    let home = root.join(".dev/codex-home");
    std::fs::create_dir_all(&home)?;
    let secret = "test-salt-0001-long";
    let v = vectors()?;
    let content = v["content"]
        .as_array()
        .ok_or("content")?
        .iter()
        .map(content_value)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let supplied = json!({
        "seals":rust_seals(&v)?,
        "assets":rust_assets(&v)?,
        "content":content,
        "edit":edit_token(secret,"ws","page",1_700_000_000_123),
        "account":account_token(secret,"ws","id12345678901"),
        "reader":reader_path(secret,"pub","base"),
        "shared":shared_who(Some("test-salt-0001"),"ws","dental|us","maps")
    });
    let output = Command::new("env")
        .arg("-i")
        .arg(format!("PATH={}", std::env::var("PATH")?))
        .arg(format!("HOME={}", home.display()))
        .args(["node", "crates/auth/vectors/gen.mjs", &supplied.to_string()])
        .current_dir(root)
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

#[test]
fn explicit_fallbacks() {
    assert_eq!(tag_secret(None, None), hash_token("abm-tag:dev"));
    assert_eq!(tag_secret(Some("short"), Some("")), hash_token("abm-tag:"));
    assert_eq!(
        tag_secret(Some("😀😀😀😀😀😀😀😀"), None),
        "😀😀😀😀😀😀😀😀"
    );
    assert_eq!(
        shared_who(None, "w", "m", "p"),
        shared_who(Some(""), "w", "m", "p")
    );
    assert_eq!(hex(&[0, 15, 16, 255]), "000f10ff");
}

#[test]
fn node_key_derivations() -> Result {
    let v = vectors()?;
    assert_eq!(
        hex(&abm_key_material(Some("test-salt-0001"), None, None)),
        v["keys"]["abm"]
    );
    assert_eq!(
        hex(&x_key_material(Some("test-salt-0001"), None)),
        v["keys"]["x"]
    );
    assert_eq!(
        hex(&provider_key_material(false, Some("test-salt-0001"), None)?),
        v["keys"]["gen"]
    );
    assert_eq!(
        hex(&provider_key_material(true, Some("test-salt-0001"), None)?),
        v["keys"]["meta"]
    );
    assert_eq!(
        provider_key_material(false, None, None),
        Err("Key storage isn't set up yet")
    );
    assert_eq!(
        hex(&abm_key_material(None, Some(""), Some("unused"))),
        hash_token("abm-secrets:")
    );
    assert_eq!(
        hex(&x_key_material(None, None)),
        hash_token("x-tokens:undefined")
    );
    Ok(())
}

fn vector_key(name: &str) -> std::result::Result<[u8; 32], &'static str> {
    match name {
        "abm" => Ok(abm_key_material(Some("test-salt-0001"), None, None)),
        "x" => Ok(x_key_material(Some("test-salt-0001"), None)),
        "gen" | "meta" => provider_key_material(name == "meta", Some("test-salt-0001"), None),
        _ => Err("unknown seal"),
    }
}

fn content_value(row: &Value) -> std::result::Result<String, Box<dyn Error>> {
    let input = row["input"].as_str().ok_or("content input")?;
    Ok(match row["format"].as_str().ok_or("format")? {
        "migration_checksum" => hash_token(input),
        "warehouse_hash" => warehouse_hash(input),
        "dimensions_key" => dimensions_key(input),
        "provider_cache_key" => provider_cache_key("test.operation", input),
        "short_hash" => short_hash(input),
        "share_hash" => share_hash(input),
        "job_revision" => job_revision(input),
        "edge_token_key" => edge_token_key(input),
        "edge_version_file" => edge_file('v', input),
        "edge_held_file" => edge_file('h', input),
        "page_hash" => page_hash(input),
        "keyword_id" => keyword_id(input),
        "research_id" => research_id(input),
        "plan_source_id" => plan_source_id(input),
        "plan_step_id" => plan_step_id(input),
        "normalized_contact_hash" => normalized_contact_hash(input),
        "snapshot_stamp" => snapshot_stamp(input),
        "ebook_stamp" => ebook_stamp(input),
        "file_hash" => file_hash(&[0, 255, 128, 13, 10]),
        "sender_event_key" => sender_event_key(input),
        _ => return Err("unknown content format".into()),
    })
}

fn rust_seals(v: &Value) -> std::result::Result<Vec<String>, Box<dyn Error>> {
    let iv = std::array::from_fn(|i| i as u8);
    v["seals"]
        .as_array()
        .ok_or("seals")?
        .iter()
        .map(|row| {
            let key = vector_key(row["name"].as_str().ok_or("seal name")?)?;
            seal(
                &key,
                &iv,
                row["plaintext"].as_str().ok_or("plaintext")?.as_bytes(),
            )
            .map_err(|_| "seal failed".into())
        })
        .collect()
}

fn rust_assets(v: &Value) -> std::result::Result<Vec<String>, Box<dyn Error>> {
    v["assets"]
        .as_array()
        .ok_or("assets")?
        .iter()
        .map(|row| {
            asset_signed_url(
                "vector-account",
                "vector-bucket",
                row["key"].as_str().ok_or("asset key")?,
                "TESTACCESS",
                "test-only-secret",
                1_700_000_000_123,
            )
            .ok_or_else(|| "sign failed".into())
        })
        .collect()
}

#[test]
fn node_seals_and_content_open_in_rust() -> Result {
    let v = vectors()?;
    let seals = rust_seals(&v)?;
    for (row, sealed) in v["seals"].as_array().ok_or("seals")?.iter().zip(seals) {
        let key = vector_key(row["name"].as_str().ok_or("name")?)?;
        assert_eq!(sealed, row["sealed"]);
        assert_eq!(
            open(&key, row["sealed"].as_str().ok_or("sealed")?),
            Some(
                row["plaintext"]
                    .as_str()
                    .ok_or("plaintext")?
                    .as_bytes()
                    .to_vec()
            )
        );
        assert!(open(&[255; 32], &sealed).is_none());
        let mut tampered = sealed.into_bytes();
        tampered[17] = if tampered[17] == b'A' { b'B' } else { b'A' };
        assert!(open(&key, std::str::from_utf8(&tampered)?).is_none());
    }
    for bad in ["", "a.b", "a.b.c", "%%.%%.%%"] {
        assert!(open(&[0; 32], bad).is_none());
    }
    for (row, url) in v["assets"]
        .as_array()
        .ok_or("assets")?
        .iter()
        .zip(rust_assets(&v)?)
    {
        assert_eq!(url, row["url"]);
        assert_eq!(
            Some(url),
            asset_signed_url(
                "vector-account",
                "vector-bucket",
                row["key"].as_str().ok_or("key")?,
                "TESTACCESS",
                "test-only-secret",
                1_700_002_799_999
            )
        );
    }
    for row in v["content"].as_array().ok_or("content")? {
        assert_eq!(content_value(row)?, row["expected"], "{}", row["format"]);
    }
    Ok(())
}
