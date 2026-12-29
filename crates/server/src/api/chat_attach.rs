//! A file attached in any agent's chat. Its text is
//! read here once (PDF, Word, PowerPoint, Excel, CSV, text) and kept as a record of the company; the ask carries a
//! short line naming it, and the agent reads it with its `attachment` tool, in parts. A picture is kept as it is and shown to the person's own Claude
//! Code or Codex (the desktop app) by the same tool; an AI key's chat doesn't take pictures.
use super::{Api, error};
use axum::{
    Json,
    body::Body,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use sqlx::PgPool;

/// The records attachments are kept in, in their own area so no screen loads them.
pub const KIND: &str = "frame.ATTACHMENT";
/// The largest file a chat takes.
pub const MAX_BYTES: usize = 50 * 1024 * 1024;
/// How much one `attachment` call gives back, as the JSON it travels in: under what a tool's result may hold, so a part is
/// never cut on its way (`chat_tools::CAP` for an API-key chat, `chat_tools::WHOLE_CAP` for the person's own Claude Code).
const PART: usize = 7_000;
const PART_WHOLE: usize = 90_000;
/// What Claude takes as one picture: 5 MB as base64 (so 3.75 MB as a file), 8,000 pixels a side. A larger PNG or JPG is
/// made smaller to fit.
const PICTURE_MAX: usize = 5 * 1024 * 1024 / 4 * 3;
const PICTURE_SIDE: u32 = 8_000;
const PICTURE_FIT: u32 = 2_400;

/// POST /api/chat/attach, the file as the body, its name in `x-file-name`: `{ id, name, chars }`.
pub async fn attach(State(api): State<Api>, headers: HeaderMap, body: Body) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let name = headers
        .get("x-file-name")
        .and_then(|v| v.to_str().ok())
        .map(|v| percent_decode(v.trim()))
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "file.txt".into());
    let Ok(bytes) = axum::body::to_bytes(body, MAX_BYTES + 1).await else {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "Keep the file under 50 MB");
    };
    if bytes.len() > MAX_BYTES {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "Keep the file under 50 MB");
    }
    if bytes.is_empty() {
        return error(StatusCode::BAD_REQUEST, "That file is empty");
    }
    let pictures = super::actions::chat_mcp::on_own_cli(&api.db, &m.user.id, &m.company_id).await;
    match save(&api.db, &m.company_id, &name, &bytes, pictures).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => error(StatusCode::UNPROCESSABLE_ENTITY, &e),
    }
}

/// GET /api/chat/attach/{id}: an attached picture, for the message it was sent with.
pub async fn show(
    State(api): State<Api>,
    axum::extract::Path(id): axum::extract::Path<String>,
    headers: HeaderMap,
) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let row: Option<(Option<String>, Option<String>)> = sqlx::query_as(
        "select doc->'value'->>'mime', doc->'value'->>'picture' from wh.records where company_id::text = $1 and kind = $2 and key = $3",
    )
    .bind(&m.company_id)
    .bind(KIND)
    .bind(&id)
    .fetch_optional(&api.db)
    .await
    .ok()
    .flatten();
    use base64::Engine;
    let Some((Some(mime), Some(b))) = row else {
        return error(StatusCode::NOT_FOUND, "No attached picture with that id");
    };
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b) else {
        return error(StatusCode::NOT_FOUND, "No attached picture with that id");
    };
    (
        [
            ("content-type", mime.as_str()),
            ("x-content-type-options", "nosniff"),
            ("cache-control", "private, max-age=31536000, immutable"),
        ],
        bytes,
    )
        .into_response()
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(x) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(x);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A picture as the AI takes it: `(mime, bytes)`, as it is when it fits, a large PNG or JPG made smaller, else why not.
fn picture(bytes: &[u8]) -> Result<(&'static str, Vec<u8>), String> {
    let mime = match bytes {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xff, 0xd8, ..] => "image/jpeg",
        [b'G', b'I', b'F', ..] => "image/gif",
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => "image/webp",
        _ => return Err("That picture can't be read. Attach a PNG, JPG, WebP or GIF.".into()),
    };
    if !matches!(mime, "image/png" | "image/jpeg") {
        if bytes.len() > PICTURE_MAX {
            return Err("The AI takes pictures up to 3.7 MB. Save it smaller, or as a PNG or JPG, and attach it again.".into());
        }
        return Ok((mime, bytes.to_vec()));
    }
    let broken = |_| "That picture can't be read: the file looks damaged.".to_owned();
    let img = image::load_from_memory(bytes).map_err(broken)?;
    if bytes.len() <= PICTURE_MAX && img.width().max(img.height()) <= PICTURE_SIDE {
        return Ok((mime, bytes.to_vec()));
    }
    let small = img.resize(
        PICTURE_FIT.min(img.width()),
        PICTURE_FIT.min(img.height()),
        image::imageops::FilterType::Triangle,
    );
    let mut out = std::io::Cursor::new(vec![]);
    image::DynamicImage::ImageRgb8(small.to_rgb8())
        .write_to(&mut out, image::ImageFormat::Jpeg)
        .map_err(|_| "That picture couldn't be made small enough for the AI.".to_owned())?;
    Ok(("image/jpeg", out.into_inner()))
}

/// Keeps the file (its text, or the picture when this chat's AI can see one, `pictures`): `{ id, name, chars }`, or what
/// to tell the person.
pub async fn save(
    db: &PgPool,
    co: &str,
    name: &str,
    bytes: &[u8],
    pictures: bool,
) -> Result<Value, String> {
    let read = gtm_areas::search::plan_import::read_file(name, bytes)?;
    let shown = match read.images.first() {
        Some(_) if !pictures => {
            return Err("Pictures can only be read by Claude Code or Codex in the desktop app, and this chat runs on an AI key or a server. Describe the picture, or attach a PDF, Word, text or spreadsheet file.".into());
        }
        Some(b) => Some(picture(b)?),
        None => None,
    };
    // All of it: it is read in parts, and a cut file gave wrong counts.
    let text = read.text;
    if shown.is_none() && text.trim().is_empty() {
        return Err("No text could be read from that file.".into());
    }
    let id = format!(
        "att-{}",
        gtm_areas::abm_linkedin::util::rand_bytes::<6>()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    let chars = text.chars().count();
    let mut value = json!({ "name": name, "text": text, "chars": chars, "at": chrono::Utc::now().to_rfc3339() });
    if let Some((mime, b)) = shown {
        use base64::Engine;
        value["mime"] = json!(mime);
        value["picture"] = json!(base64::engine::general_purpose::STANDARD.encode(b));
    }
    sqlx::query(
        "insert into wh.records (company_id, area, kind, key, doc, sort)
         values ($1::uuid, 'chat', $2, $3, jsonb_build_object('value', $4::jsonb), 0)
         on conflict (company_id, kind, key) do update set doc = excluded.doc",
    )
    .bind(co)
    .bind(KIND)
    .bind(&id)
    .bind(&value)
    .execute(db)
    .await
    .map_err(|e| e.to_string())?;
    Ok(json!({ "id": id, "name": name, "chars": chars }))
}

/// How long a character is inside JSON text.
fn json_len(c: char) -> usize {
    match c {
        '"' | '\\' | '\n' | '\r' | '\t' => 2,
        c if c.is_control() => 6,
        _ => 1,
    }
}

/// The `attachment` chat tool: one part of an attached file's text, as much as one result holds (`whole`: the person's own
/// Claude Code, which takes far more), with where the next part starts and how long the whole file is.
pub async fn read(db: &PgPool, co: &str, id: &str, offset: usize, whole: bool) -> Value {
    let row: Option<(Value,)> = sqlx::query_as(
        "select doc from wh.records where company_id::text = $1 and kind = $2 and key = $3",
    )
    .bind(co)
    .bind(KIND)
    .bind(id.trim())
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    let Some((doc,)) = row else {
        return json!({ "error": "No attached file with that id in this company" });
    };
    if doc["value"]["picture"].is_string() {
        return if whole {
            json!({ "name": doc["value"]["name"], "mime": doc["value"]["mime"], "picture": doc["value"]["picture"] })
        } else {
            json!({ "name": doc["value"]["name"], "error": "This is a picture and this chat's AI can't see it. Say so, and ask the person to describe it." })
        };
    }
    let text = doc["value"]["text"].as_str().unwrap_or("");
    let chars = text.chars().count();
    let mut room = if whole { PART_WHOLE } else { PART };
    let part: String = text
        .chars()
        .skip(offset)
        .take_while(|c| {
            let n = json_len(*c);
            let fits = n <= room;
            room = room.saturating_sub(n);
            fits
        })
        .collect();
    let end = offset.min(chars) + part.chars().count();
    json!({ "name": doc["value"]["name"], "chars": chars, "lines": text.lines().count(), "offset": offset,
        "more": end < chars, "nextOffset": end, "fileText": part })
}
