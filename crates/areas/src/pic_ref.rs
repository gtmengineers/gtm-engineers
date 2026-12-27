//! Pictures (and sound) sent along to a picture or video model, in a form each payer's provider takes.
//!
//! With shared storage every provider gets a signed link. On a person's own computer nothing outside can open the
//! files, so they travel with the request as `data:` addresses, and each payer's route turns those into what its
//! provider takes, just before sending and before anything is held or paid for:
//! - fal takes `data:` addresses as they are;
//! - Higgsfield takes links only: the file goes through its own upload (`/files/generate-upload-url`, then a PUT);
//! - the wallet's picture model takes links only too: the file is hosted by the gateway (`/media`, unlisted, 7 days).
use base64::Engine as _;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Duration;

/// Pictures over this size or edge are made smaller before they travel (the models work at 1–2K).
const BIG_BYTES: usize = 2_000_000;
const LONG_EDGE: u32 = 2048;
/// The most any of them takes.
const MAX_BYTES: usize = 30_000_000;

pub fn data_url(mime: &str, bytes: &[u8]) -> String {
    format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    )
}
fn read_data_url(u: &str) -> Option<(String, Vec<u8>)> {
    let (mime, b64) = u.strip_prefix("data:")?.split_once(";base64,")?;
    let b = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    Some((mime.to_owned(), b))
}

/// The picture at a size worth sending: a big one becomes at most 2,048 px on its long edge (JPEG, or PNG when parts
/// of it are see-through). One that can't be read here goes as it is.
pub fn small(b: &[u8]) -> (&'static str, Vec<u8>) {
    let mime = gtm_files::sniff_image(b).map_or("image/jpeg", |x| x.1);
    let as_is = || (mime, b.to_vec());
    if b.len() <= BIG_BYTES {
        return as_is();
    }
    let Ok(img) = image::load_from_memory(b) else {
        return as_is();
    };
    let img = if img.width().max(img.height()) > LONG_EDGE {
        img.resize(LONG_EDGE, LONG_EDGE, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let clear = img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p.0[3] < 255);
    let mut out = std::io::Cursor::new(vec![]);
    let (mime, done) = if clear {
        ("image/png", img.write_to(&mut out, image::ImageFormat::Png))
    } else {
        let e = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90);
        (
            "image/jpeg",
            image::DynamicImage::ImageRgb8(img.to_rgb8()).write_with_encoder(e),
        )
    };
    match done {
        Ok(()) if out.get_ref().len() < b.len() => (mime, out.into_inner()),
        _ => as_is(),
    }
}

/// A stored picture for a model to look at: a signed link, else the picture itself (made smaller when it's big).
pub async fn link(files: &gtm_files::Store, key: &str) -> Result<String, String> {
    if let Some(u) = files.signed_url(key) {
        return Ok(u);
    }
    let b = files.read(key).await.ok_or("The picture is missing")?;
    let (mime, b) = small(&b);
    Ok(data_url(mime, &b))
}
/// The same at its exact size: an edit's picture and its mask must match pixel for pixel.
pub async fn link_exact(files: &gtm_files::Store, key: &str) -> Result<String, String> {
    if let Some(u) = files.signed_url(key) {
        return Ok(u);
    }
    let b = files.read(key).await.ok_or("The picture is missing")?;
    let mime = gtm_files::sniff_image(&b).map_or("image/png", |x| x.1);
    Ok(data_url(mime, &b))
}

fn find(v: &Value, out: &mut BTreeMap<String, String>) {
    match v {
        Value::String(s) if s.starts_with("data:") => {
            out.insert(s.clone(), String::new());
        }
        Value::Array(a) => a.iter().for_each(|x| find(x, out)),
        Value::Object(o) => o.values().for_each(|x| find(x, out)),
        _ => {}
    }
}
fn swap(v: &mut Value, urls: &BTreeMap<String, String>) {
    match v {
        Value::String(s) => {
            if let Some(u) = urls.get(s) {
                *s = u.clone();
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|x| swap(x, urls)),
        Value::Object(o) => o.values_mut().for_each(|x| swap(x, urls)),
        _ => {}
    }
}
fn file(u: &str) -> Result<(String, Vec<u8>), String> {
    let (mime, b) = read_data_url(u).ok_or("The picture couldn't be read")?;
    if b.len() > MAX_BYTES {
        return Err("That picture is too big to send (30 MB at most)".into());
    }
    Ok((mime, b))
}

/// The wallet's route: files in `body` are hosted by the gateway (free) and their links take their place.
pub async fn host_on_wallet(
    p: &gtm_providers::Providers,
    company: &str,
    body: &mut Value,
) -> Result<(), String> {
    let mut urls = BTreeMap::new();
    find(body, &mut urls);
    for (u, link) in &mut urls {
        let (mime, b) = file(u)?;
        *link = p.host_file(company, &mime, b).await.map_err(|e| {
            format!("The picture couldn't be sent ({e}) · nothing was made or charged")
        })?;
    }
    swap(body, &urls);
    Ok(())
}

/// The company's own Higgsfield account: files in `input` go through its upload and their links take their place.
pub async fn upload_to_higgsfield(base: &str, key: &str, input: &mut Value) -> Result<(), String> {
    let mut urls = BTreeMap::new();
    find(input, &mut urls);
    let http = gtm_providers::http();
    for (u, link) in &mut urls {
        let (mime, b) = file(u)?;
        let no = |why: String| {
            format!("Higgsfield didn't take the picture ({why}) · nothing was made or charged")
        };
        let r = http
            .post(format!(
                "{}/files/generate-upload-url",
                base.trim_end_matches('/')
            ))
            .header("authorization", format!("Key {key}"))
            .json(&json!({ "content_type": mime }))
            .timeout(Duration::from_secs(60))
            .send()
            .await
            .map_err(|_| no("it couldn't be reached".into()))?;
        let st = r.status().as_u16();
        if st == 401 || st == 403 {
            return Err(
                "Higgsfield didn't accept your key · check it in Settings › Pictures".into(),
            );
        }
        let j: Value = r.json().await.unwrap_or(Value::Null);
        let (Some(to), Some(public)) = (j["upload_url"].as_str(), j["public_url"].as_str()) else {
            return Err(no(st.to_string()));
        };
        // The address is signed: it gets the headers Higgsfield names, never the account's key.
        let mut put = http.put(to).timeout(Duration::from_secs(120)).body(b);
        let mut typed = false;
        for (k, v) in j["upload_headers"].as_object().into_iter().flatten() {
            if let Some(v) = v.as_str() {
                typed |= k.eq_ignore_ascii_case("content-type");
                put = put.header(k, v);
            }
        }
        if !typed {
            put = put.header("content-type", &mime);
        }
        let r = put
            .send()
            .await
            .map_err(|_| no("the upload didn't go through".into()))?;
        if !r.status().is_success() {
            return Err(no(r.status().as_u16().to_string()));
        }
        *link = public.to_owned();
    }
    swap(input, &urls);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_pictures_travel_smaller() {
        // Noise, so the file is really big.
        let mut n = 7_u32;
        let img = image::RgbImage::from_fn(2600, 1300, |_, _| {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            image::Rgb([(n >> 8) as u8, (n >> 16) as u8, (n >> 24) as u8])
        });
        let mut png = std::io::Cursor::new(vec![]);
        img.write_to(&mut png, image::ImageFormat::Png)
            .expect("png");
        let big = png.into_inner();
        let (mime, b) = small(&big);
        assert_eq!(mime, "image/jpeg");
        let out = image::load_from_memory(&b).expect("jpeg");
        assert_eq!((out.width(), out.height()), (2048, 1024));
        assert!(b.len() < big.len());
        // A small one goes as it is.
        assert_eq!(
            small(b"\x89PNG tiny"),
            ("image/png", b"\x89PNG tiny".to_vec())
        );
    }

    #[test]
    fn a_data_address_reads_back() {
        let u = data_url("image/png", b"abc");
        assert_eq!(
            read_data_url(&u),
            Some(("image/png".into(), b"abc".to_vec()))
        );
        assert!(file("data:image/png,plain").is_err());
    }
}
