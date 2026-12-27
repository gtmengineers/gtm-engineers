//! Paid shots and voices, only ever on the customer's own key (fal or Higgsfield for the picture, ElevenLabs for the
//! voice). The app's `video/lib/gen.ts` `ownKey` and `video/lib/voice.ts`, the same addresses and bodies. The key is
//! read when the job runs and handed to nothing but these requests: never to the AI's CLI, never to a file.
//!
//! Every one of them goes through the spending guard first: its listed price is
//! held for the job it works for (a paused plan, a plan past its limit or a job past its approved maximum refuses it),
//! and the shots and photos keep their provider handle (`crate::own_gen`) so a restart polls them instead of buying
//! them again.
use serde_json::{Value, json};
use std::time::Duration;

/// Listed prices (own-key work counts at these; the provider bills the customer). Kept at the high end of each
/// provider's published price, so a hold is never smaller than what it can cost.
/// A Seedance 2.5 shot at 480p, per second.
pub const SHOT_USD_PER_SECOND: f64 = 0.1;
/// A tall presenter photo.
pub const PICTURE_USD: f64 = 0.05;
/// An ElevenLabs voice, per 1,000 characters (at least one cent).
pub const VOICE_USD_PER_1K: f64 = 0.3;
/// Listening to a recording (ElevenLabs Scribe or OpenAI Whisper), per minute.
pub const HEAR_USD_PER_MINUTE: f64 = 0.007;

/// The listed price of reading `text` aloud.
pub fn voice_usd(text: &str) -> f64 {
    (text.chars().count() as f64 / 1000. * VOICE_USD_PER_1K).max(0.01)
}

/// Where an own-key request keeps its handle and how it is known after a restart.
pub struct Keep<'a> {
    pub db: &'a sqlx::PgPool,
    pub company: &'a str,
    pub request_key: String,
}

#[derive(Clone, Debug)]
pub struct Gen {
    pub fal: String,
    pub higgsfield: String,
    pub eleven: String,
    /// Seconds between looks at a shot being made (10 in the app; tests use 0).
    pub poll: Duration,
}
impl Default for Gen {
    fn default() -> Self {
        Self::from_env()
    }
}
impl Gen {
    pub fn from_env() -> Self {
        let get = |k: &str, d: &str| {
            std::env::var(k)
                .ok()
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| d.to_owned())
        };
        Gen {
            fal: get("FAL_QUEUE_URL", "https://queue.fal.run"),
            higgsfield: get("HIGGSFIELD_URL", "https://api.higgsfield.ai"),
            eleven: get("ELEVENLABS_URL", "https://api.elevenlabs.io"),
            poll: Duration::from_secs(10),
        }
    }
}

/// One shot to make.
#[derive(Clone, Debug, Default)]
pub struct Shot {
    pub prompt: String,
    pub seconds: u32,
    /// Pictures and sound the shot is built from, as links or data: addresses (@image1, @audio1 in the prompt).
    pub images: Vec<String>,
    pub audios: Vec<String>,
    /// The model makes the voice with the picture.
    pub audio: bool,
    pub size: String,
}

fn client() -> reqwest::Client {
    gtm_providers::http_builder()
        .timeout(Duration::from_secs(120))
        .build()
        .unwrap_or_default()
}
pub fn who(pay: &str) -> &'static str {
    if pay == "fal" { "fal" } else { "Higgsfield" }
}

/// Seedance 2.5 on the customer's own account: start, wait (up to 20 minutes), return the finished video's bytes.
pub async fn shot(
    g: &Gen,
    keep: Keep<'_>,
    pay: &str,
    key: &str,
    s: &Shot,
) -> Result<Vec<u8>, String> {
    let refs = !s.images.is_empty() || !s.audios.is_empty();
    let how = if refs {
        "reference-to-video"
    } else {
        "text-to-video"
    };
    // fal and Higgsfield name references @Image1 / @Audio1.
    let prompt = s
        .prompt
        .replace("@image", "@Image")
        .replace("@audio", "@Audio");
    let mut body = json!({
        "prompt": prompt, "resolution": "480p",
        "aspect_ratio": if s.size.is_empty() { "9:16" } else { s.size.as_str() },
        "generate_audio": s.audio,
    });
    if !s.images.is_empty() {
        body["image_urls"] = json!(s.images);
    }
    if !s.audios.is_empty() {
        body["audio_urls"] = json!(s.audios);
    }
    let path = if pay == "fal" {
        body["duration"] = json!(s.seconds.to_string());
        format!("bytedance/seedance-2.5/us/{how}")
    } else {
        body["duration"] = json!(s.seconds);
        format!("bytedance/seedance-2.5/{how}")
    };
    let usd = SHOT_USD_PER_SECOND * f64::from(s.seconds.max(1));
    let (db, asked) = (keep.db, keep.request_key.clone());
    let done = own(g, keep, pay, key, &path, &body, (g.poll, 120), usd).await?;
    let v = done["video"]["url"].as_str().ok_or("No video came back")?;
    // The finished file: fetched without the key (it's a plain link on their file store).
    let r = client()
        .get(v)
        .timeout(Duration::from_secs(300))
        .send()
        .await
        .map_err(|_| "The video couldn't be downloaded".to_owned())?;
    if matches!(r.status().as_u16(), 403 | 404 | 410) {
        // Made and paid for, but its file is gone.
        crate::own_gen::lost(db, &asked).await;
        return Err(crate::own_gen::gone(pay, usd));
    }
    let bytes = r
        .bytes()
        .await
        .map_err(|_| "The video couldn't be downloaded".to_owned())?;
    if bytes.len() < 1000 {
        return Err("No video came back".into());
    }
    Ok(bytes.to_vec())
}

/// One job on the customer's fal or Higgsfield queue, under the spending guard at `listed` dollars, its handle kept
/// under `keep.request_key` (a restart polls it again; one that may have been sent without a saved handle isn't sent
/// again).
#[allow(clippy::too_many_arguments)]
async fn own(
    g: &Gen,
    keep: Keep<'_>,
    pay: &str,
    key: &str,
    path: &str,
    body: &Value,
    (wait, tries): (Duration, u32),
    listed: f64,
) -> Result<Value, String> {
    crate::own_gen::run(crate::own_gen::OwnRun {
        db: keep.db,
        company: keep.company,
        request_key: keep.request_key,
        provider: if pay == "fal" { "fal" } else { "higgsfield" },
        api_key: key,
        base: if pay == "fal" { &g.fal } else { &g.higgsfield },
        path,
        input: body,
        wait,
        polls: tries as usize,
        listed_usd: listed,
    })
    .await
    .map_err(|e| {
        if e.contains("didn't accept your key") {
            format!("Your {} key was refused", who(pay))
        } else {
            e
        }
    })
}

/// A made-up presenter's photo (1024×1536 JPEG) on the customer's own account: GPT Image 2.5 on fal, Grok Imagine on
/// Higgsfield, as the app's `tallPicture` with an own key.
pub async fn picture(
    g: &Gen,
    keep: Keep<'_>,
    pay: &str,
    key: &str,
    prompt: &str,
) -> Result<Vec<u8>, String> {
    let (path, body) = if pay == "fal" {
        (
            "openai/gpt-image-2.5/sunburst/text-to-image",
            json!({ "prompt": prompt, "image_size": { "width": 1024, "height": 1536 }, "quality": "medium", "num_images": 1, "output_format": "jpeg" }),
        )
    } else {
        (
            "xai/grok-imagine-image-2.0",
            json!({ "prompt": prompt, "aspect_ratio": "2:3", "resolution": "1k", "quality": "medium" }),
        )
    };
    let wait = g.poll.min(Duration::from_secs(3));
    let done = own(g, keep, pay, key, path, &body, (wait, 90), PICTURE_USD).await?;
    let u = done["images"][0]["url"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("{} returned no picture", who(pay)))?;
    let bytes = client()
        .get(u)
        .send()
        .await
        .map_err(|_| "The photo couldn't be downloaded".to_owned())?
        .bytes()
        .await
        .map_err(|_| "The photo couldn't be downloaded".to_owned())?;
    Ok(bytes.to_vec())
}

/// The sound a provider takes with a shot: MP3 on fal, WAV on Higgsfield (its upload has no MP3).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Mp3,
    Wav,
}
/// 16-bit mono samples as a WAV file.
fn wav(pcm: &[u8], rate: u32) -> Vec<u8> {
    let n = u32::try_from(pcm.len()).unwrap_or(u32::MAX - 36);
    let mut b = Vec::with_capacity(pcm.len() + 44);
    b.extend(b"RIFF");
    b.extend((36 + n).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16_u32.to_le_bytes());
    b.extend(1_u16.to_le_bytes());
    b.extend(1_u16.to_le_bytes());
    b.extend(rate.to_le_bytes());
    b.extend((rate * 2).to_le_bytes());
    b.extend(2_u16.to_le_bytes());
    b.extend(16_u16.to_le_bytes());
    b.extend(b"data");
    b.extend(n.to_le_bytes());
    b.extend(pcm);
    b
}

/// The script read by an ElevenLabs voice on the customer's key.
pub async fn voice(
    g: &Gen,
    company: &str,
    key: &str,
    text: &str,
    voice_id: Option<&str>,
    sound: Sound,
) -> Result<Vec<u8>, String> {
    use gtm_providers::spend::Ended;
    let listed = voice_usd(text);
    let ask = gtm_providers::spend::Ask {
        company: company.to_owned(),
        what: "elevenlabs:text-to-speech".into(),
        ceiling_usd: listed,
        own_key: true,
        spend_as: Some(("creatives".into(), "creatives.own_key".into())),
        parent: None,
        can_shrink: false,
    };
    gtm_providers::spend::paid(ask, async {
        match voice_request(g, key, text, voice_id, sound).await {
            Ok(b) => (Ok(b), Ended::Cost(listed)),
            Err((e, sent)) => (Err(e), if sent { Ended::Unknown } else { Ended::NotSent }),
        }
    })
    .await?
}

/// The request itself. An error says whether it may have been charged (false: refused or never reached).
async fn voice_request(
    g: &Gen,
    key: &str,
    text: &str,
    voice_id: Option<&str>,
    sound: Sound,
) -> Result<Vec<u8>, (String, bool)> {
    let v = voice_id
        .filter(|v| !v.is_empty())
        .unwrap_or("21m00Tcm4TlvDq8ikWAM");
    let url = format!(
        "{}/v1/text-to-speech/{}?output_format={}",
        g.eleven.trim_end_matches('/'),
        crate::abm_linkedin::util::encode_uri_component(v),
        if sound == Sound::Mp3 {
            "mp3_44100_128"
        } else {
            "pcm_24000"
        }
    );
    let r = client()
        .post(url)
        .header("xi-api-key", key)
        .json(&json!({ "text": text, "model_id": "eleven_multilingual_v2", "voice_settings": { "stability": 0.45, "similarity_boost": 0.8, "style": 0.2, "use_speaker_boost": true } }))
        .send()
        .await
        .map_err(|e| ("ElevenLabs couldn't be reached".to_owned(), !e.is_connect()))?;
    let st = r.status().as_u16();
    if !(200..300).contains(&st) {
        return Err((
            if st == 401 {
                "The ElevenLabs key was refused".into()
            } else if st == 402 || st == 429 {
                "Your ElevenLabs account is out of credit · Add balance there, then try again"
                    .into()
            } else {
                format!("The voice couldn't be made ({st})")
            },
            st >= 500,
        ));
    }
    r.bytes()
        .await
        .map(|b| {
            if sound == Sound::Mp3 {
                b.to_vec()
            } else {
                wav(&b, 24_000)
            }
        })
        .map_err(|_| ("The voice couldn't be made".into(), true))
}

/// A file as a data: address (each account's route sends it the way its provider takes it).
pub use crate::pic_ref::data_url;
