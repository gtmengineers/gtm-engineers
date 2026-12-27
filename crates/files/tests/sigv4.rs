//! Our R2 signatures equal aws4fetch's (Node's), for a fixed clock: a presigned GET and a PUT's authorization.
use gtm_files::{R2, sigv4};
use serde_json::Value;

fn sig(s: &str) -> &str {
    s.rsplit("Signature=").next().unwrap_or("")
}

#[test]
fn same_signatures_as_node() {
    let v: Value = serde_json::from_str(include_str!("../vectors/sigv4.json")).expect("vectors");
    let r = R2 {
        account: "acct123".into(),
        id: "AKIDEXAMPLE".into(),
        secret: "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY".into(),
        bucket: "bucket".into(),
        endpoint: "https://acct123.r2.cloudflarestorage.com".into(),
    };
    let url = "https://acct123.r2.cloudflarestorage.com/bucket/ads/co_1/pic%20one.png";
    let at = chrono::DateTime::parse_from_rfc3339("2026-12-18T09:00:00Z")
        .expect("t")
        .to_utc();
    let pre = sigv4::presign(&r, "GET", url, 7200, at);
    assert_eq!(sig(&pre), sig(v["presign"].as_str().expect("p")), "{pre}");
    let hs = sigv4::sign_headers(
        &r,
        "PUT",
        url,
        &[
            ("content-type", "image/png"),
            ("cache-control", "private, max-age=31536000, immutable"),
        ],
        b"hello",
        at,
    );
    let auth = hs
        .iter()
        .find(|h| h.0 == "authorization")
        .map(|h| h.1.clone())
        .expect("auth");
    assert_eq!(auth, v["put_auth"].as_str().expect("a"));
}

#[tokio::test]
async fn local_folder_round_trip() {
    let dir = std::env::temp_dir().join(format!("gtm-files-{}", std::process::id()));
    let s = gtm_files::Store {
        r2: None,
        local: dir.clone(),
        production: false,
    };
    assert!(s.put("../escape.png", b"x", "image/png").await.is_err());
    s.put("ads/co_1/a.png", &[0x89, 0x50, 0x4e, 0x47], "image/png")
        .await
        .expect("put");
    let b = s.read("ads/co_1/a.png").await.expect("read");
    assert_eq!(gtm_files::sniff_image(&b).map(|x| x.0), Some("png"));
    assert!(s.signed_url("ads/co_1/a.png").is_none());
    s.delete("ads/co_1/a.png").await.expect("delete");
    assert!(s.read_local("ads/co_1/a.png").await.is_none());
    let prod = gtm_files::Store {
        r2: None,
        local: dir.clone(),
        production: true,
    };
    assert!(
        prod.put("ads/co_1/b.png", b"x", "image/png").await.is_err(),
        "production needs R2"
    );
    let _ = std::fs::remove_dir_all(dir);
}
