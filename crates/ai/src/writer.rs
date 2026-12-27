//! Table writing doorway. Missing keys and mock mode always stay local.
use crate::{ChatOptions, Client, Error};
use serde_json::{Value, json};
fn string(v: &Value) -> String {
    v.as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| v.to_string())
}
fn field<'a>(c: &'a Value, k: &str, default: &'a str) -> String {
    c.get(k)
        .filter(|v| !v.is_null())
        .map(string)
        .unwrap_or_else(|| default.into())
}
pub fn mock_write(c: &Value) -> Value {
    let first = c
        .get("first_name")
        .filter(|v| !v.is_null())
        .map(string)
        .unwrap_or_else(|| {
            field(c, "contact", "there")
                .split(' ')
                .next()
                .unwrap_or("")
                .into()
        });
    let co = c
        .get("company")
        .or_else(|| c.get("new_company"))
        .filter(|v| !v.is_null())
        .map(string)
        .unwrap_or_else(|| "your team".into());
    let text = if let Some(rep) = c.get("report").filter(|r| r.is_object()) {
        let sig = rep
            .pointer("/signals/0/text")
            .and_then(Value::as_str)
            .unwrap_or("");
        let sig = sig
            .find('(')
            .filter(|_| sig.ends_with(')'))
            .map(|p| sig[..p].trim_end())
            .unwrap_or(sig);
        let sig = sig.strip_suffix('.').unwrap_or(sig);
        let gap = rep
            .pointer("/gaps/text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .strip_suffix('.')
            .unwrap_or(
                rep.pointer("/gaps/text")
                    .and_then(Value::as_str)
                    .unwrap_or(""),
            );
        let low = |s: &str| {
            let mut cs = s.chars();
            cs.next()
                .map(|c| c.to_lowercase().collect::<String>() + cs.as_str())
                .unwrap_or_default()
        };
        let mut bits = vec![];
        if !sig.is_empty() {
            bits.push(format!("Lead with this: {}.", low(sig)));
        }
        if !gap.is_empty() && gap != "Not found" {
            bits.push(format!("It fits because {}.", low(gap)));
        }
        if bits.is_empty() {
            if let Some(co) = c.get("company") {
                format!("Lead with what {} sells.", string(co))
            } else {
                "Lead with what they sell.".into()
            }
        } else {
            bits.join(" ")
        }
    } else if let Some(r) = c
        .get("referred_by")
        .filter(|v| !v.is_null() && *v != false && *v != "")
    {
        format!(
            "Hi {first}, {} said you're the right person to talk to about this at {co}.",
            string(r)
                .split(|c: char| c.is_whitespace() || c == '@')
                .next()
                .unwrap_or("")
        )
    } else if c["circle_back"] == true {
        format!(
            "Hi {first}, a different thought since my last note: teams like {co} usually lose a few hours a week here, and we take that off their plate."
        )
    } else if let Some(role) = c
        .pointer("/hiring/title")
        .or_else(|| c.pointer("/hire/title"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        format!(
            "Hi {first}, saw {co} is hiring a {}. Teams adding that role often hit the same bottleneck, and we help with exactly that.",
            role.to_lowercase()
        )
    } else if let Some(co) = c
        .get("new_company")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        format!(
            "Hi {first}, congrats on the new role at {co}. Happy to show what worked for your old team, if useful."
        )
    } else {
        let r = c
            .get("angle")
            .filter(|v| !v.is_null())
            .or_else(|| c.get("about"));
        let fact = r.and_then(|r| {
            r.as_str().or_else(|| {
                r.get("answer")
                    .filter(|v| !v.is_null())
                    .or_else(|| r.get("summary"))
                    .and_then(Value::as_str)
            })
        });
        if let Some(fact) = fact.filter(|s| !s.is_empty()) {
            let fact = fact.strip_suffix('.').unwrap_or(fact);
            let domain_end = [".com", ".co", ".io", ".ai"]
                .iter()
                .find_map(|ext| fact.to_lowercase().find(ext).map(|p| p + ext.len()));
            let fact = if let Some(end) = domain_end.filter(|end| {
                fact[..*end]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".-".contains(c))
            }) {
                format!("{co} {}", fact[end..].trim_start())
            } else {
                fact.into()
            };
            format!("Hi {first}, read that {fact}. Thought a short note might be timely.")
        } else {
            format!(
                "Hi {first}, teams like {co} usually reach a point where this gets painful. Worth a short chat?"
            )
        }
    };
    json!({"text":text})
}
/// The prompt that fills one table field. Extraction is left as it is; the style lines are defaults for copy, and
/// `outreach` adds the short length of a cold line. The person's own instruction wins over all of them.
pub fn field_prompt(
    prompt: &str,
    context: &Value,
    schema: Option<&Value>,
    outreach: bool,
) -> String {
    let schema = schema
        .filter(|s| !s.is_null())
        .map(Value::to_string)
        .unwrap_or_else(|| {
            r#"{"type":"object","properties":{"text":{"type":"string"}},"required":["text"]}"#
                .into()
        });
    let length = if outreach { " under 30 words," } else { "" };
    format!(
        "You write or extract one field for a B2B prospecting table. Never invent facts beyond those given.\nWhen you extract, keep the words, length and punctuation exactly as they are given.\nWhen you write copy, use plain words,{length} no em dashes, no exclamation marks and no flattery, unless the instruction below asks for something else: the instruction decides.\n\n{prompt}\n\nFacts (JSON):\n{}\n\nReply with only a JSON object matching this schema, nothing else:\n{schema}",
        serde_json::to_string_pretty(context).unwrap_or_default()
    )
}
/// Text that still has a variable or a placeholder in it: never usable as it is.
pub fn unfilled(text: &str) -> bool {
    copy_problems(text).contains(&"unfilled variable")
}
pub fn copy_problems(text: &str) -> Vec<&'static str> {
    let mut p = vec![];
    if text.contains(['—', '–']) {
        p.push("contains a dash character");
    }
    if text.contains("{{") || text.contains(['[', ']']) {
        p.push("unfilled variable");
    }
    if text.split_whitespace().count() > 45 {
        p.push("too long");
    }
    p
}
impl Client {
    pub async fn write_or_extract(
        &self,
        prompt: &str,
        schema: Option<&Value>,
        context: &Value,
    ) -> Result<Value, Error> {
        if self.config.mock || self.config.writer_mock || self.config.key.is_empty() {
            return Ok(mock_write(context));
        }
        let prompt = field_prompt(prompt, context, schema, false);
        let text = self
            .complete(
                &prompt,
                None,
                true,
                &ChatOptions {
                    timeout_ms: Some(120_000),
                    ..Default::default()
                },
            )
            .await?;
        let start = text
            .find('{')
            .ok_or_else(|| Error::new("The writer did not return JSON"))?;
        let end = text
            .rfind('}')
            .filter(|end| *end >= start)
            .ok_or_else(|| Error::new("The writer did not return JSON"))?;
        serde_json::from_str(&text[start..=end]).map_err(|e| Error::new(e.to_string()))
    }
    pub async fn cli_turn(
        &self,
        prompt: &str,
        system: Option<&str>,
        fast: bool,
        o: &ChatOptions,
    ) -> Result<Value, Error> {
        if self.config.writer_mock || self.config.mock {
            return Err(Error::new("cliTurn is not used with WRITER=mock"));
        }
        Ok(json!({"text":self.complete(prompt,system,fast,o).await?,"sessionId":null}))
    }
}

impl Client {
    pub async fn see(
        &self,
        prompt: &str,
        images: &[Vec<u8>],
        o: &ChatOptions,
    ) -> Result<String, Error> {
        let mut parts = vec![json!({"type":"text","text":prompt})];
        for image in images {
            let mime = if image.starts_with(&[0x89, 0x50]) {
                "image/png"
            } else if image.starts_with(&[0x47, 0x49]) {
                "image/gif"
            } else if image.starts_with(&[0x52, 0x49]) && image.get(8) == Some(&0x57) {
                "image/webp"
            } else {
                "image/jpeg"
            };
            parts.push(json!({"type":"image_url","image_url":{"url":format!("data:{mime};base64,{}",base64(image))}}));
        }
        let mut o = o.clone();
        if o.timeout_ms.is_none() {
            o.timeout_ms = Some(180_000);
        }
        Ok(self
            .chat(&[json!({"role":"user","content":parts})], &o)
            .await?
            .text)
    }
}
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = ((c[0] as u32) << 16)
            | ((c.get(1).copied().unwrap_or(0) as u32) << 8)
            | c.get(2).copied().unwrap_or(0) as u32;
        out.push(ALPHABET[(n >> 18) as usize] as char);
        out.push(ALPHABET[((n >> 12) & 63) as usize] as char);
        out.push(if c.len() > 1 {
            ALPHABET[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            ALPHABET[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}
