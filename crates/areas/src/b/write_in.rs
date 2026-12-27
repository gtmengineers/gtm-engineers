//! "Write in": the language the agents write the company's own content in (emails, posts, pages, ads,
//! briefs), separate from each person's app language. Per company (`workspaces.write_in`); when not picked, the
//! company's market language (Search's market: `company_state` 'search' → context.language / context.country), else
//! English (US). So a German speaker selling to the US still gets English emails.
//!
//! Every content-writing prompt adds `line(code)` (one sentence, formality as the website's variants). A person can
//! still ask for one draft in another language in chat: the chat prompts add `chat_line`, which says the request wins.
use super::R;
use serde_json::{Value, json};
use sqlx::PgPool;

/// The languages and regions with their own line; anything else is written as the person typed it.
const LINES: &[(&str, &str)] = &[
    ("en", "US English"),
    ("en-GB", "British English"),
    ("en-AU", "Australian English"),
    ("en-CA", "Canadian English"),
    ("en-IN", "Indian English"),
    ("de", "German (Germany), formal \"Sie\""),
    ("de-AT", "German (Austria), formal \"Sie\""),
    (
        "de-CH",
        "German (Switzerland, \"ss\" and never \"ß\"), formal \"Sie\"",
    ),
    ("fr", "French (France), using \"vous\""),
    ("fr-CA", "French (Canada), using \"vous\""),
    ("es", "Spanish (Spain), using \"tú\""),
    ("es-MX", "Spanish (Latin America), using \"tú\""),
    ("it", "Italian (Italy), using \"tu\""),
    ("nl", "Dutch (Netherlands), using \"je/jij\""),
    ("nl-BE", "Dutch (Belgium), using \"je/jij\""),
    ("pt", "European Portuguese (Portugal, not Brazil)"),
    (
        "pt-BR",
        "Brazilian Portuguese (Brazil, not Portugal), using \"você\"",
    ),
    ("sv", "Swedish, using \"du\""),
    ("da", "Danish, using \"du\""),
    ("no", "Norwegian Bokmål, using \"du\""),
    ("fi", "standard Finnish"),
    ("ja", "Japanese, polite です/ます style"),
    ("pl", "Polish"),
    ("cs", "Czech"),
    ("sk", "Slovak"),
    ("hu", "Hungarian"),
    ("ro", "Romanian"),
    ("bg", "Bulgarian"),
    ("hr", "Croatian"),
    ("sr", "Serbian"),
    ("sl", "Slovenian"),
    ("et", "Estonian"),
    ("lv", "Latvian"),
    ("lt", "Lithuanian"),
    ("el", "Greek"),
    ("tr", "Turkish"),
    ("uk", "Ukrainian"),
    ("ru", "Russian"),
    ("ar", "Modern Standard Arabic"),
    ("he", "Hebrew"),
    ("hi", "Hindi"),
    ("id", "Indonesian"),
    ("ms", "Malay"),
    ("ko", "Korean, polite 합니다 style"),
    ("zh-CN", "Mandarin Chinese (Simplified characters)"),
    ("zh-TW", "Mandarin Chinese (Traditional characters, Taiwan)"),
    ("th", "Thai"),
    ("vi", "Vietnamese"),
];
fn known(code: &str) -> Option<&'static str> {
    LINES
        .iter()
        .map(|l| l.0)
        .find(|l| l.eq_ignore_ascii_case(code))
}

/// The language and region of a market country ("Germany" → "de", "Brazil" → "pt-BR"); None when we don't know it.
pub fn lang_of_country(country: &str) -> Option<&'static str> {
    let c = country.trim().to_lowercase();
    Some(match c.as_str() {
        "germany" | "deutschland" => "de",
        "austria" | "österreich" => "de-AT",
        "switzerland" => "de-CH",
        "france" | "belgium (fr)" | "luxembourg" => "fr",
        "spain" | "españa" => "es",
        "mexico" | "méxico" | "argentina" | "colombia" | "chile" | "peru" | "ecuador"
        | "uruguay" | "costa rica" | "panama" | "guatemala" => "es-MX",
        "italy" | "italia" => "it",
        "netherlands" | "the netherlands" | "nederland" => "nl",
        "belgium" => "nl-BE",
        "portugal" => "pt",
        "brazil" | "brasil" => "pt-BR",
        "sweden" | "sverige" => "sv",
        "denmark" | "danmark" => "da",
        "norway" | "norge" => "no",
        "finland" | "suomi" => "fi",
        "japan" => "ja",
        "poland" | "polska" => "pl",
        "czech republic" | "czechia" => "cs",
        "slovakia" => "sk",
        "hungary" => "hu",
        "romania" => "ro",
        "bulgaria" => "bg",
        "croatia" => "hr",
        "serbia" => "sr",
        "slovenia" => "sl",
        "estonia" => "et",
        "latvia" => "lv",
        "lithuania" => "lt",
        "greece" => "el",
        "turkey" | "türkiye" => "tr",
        "ukraine" => "uk",
        "israel" => "he",
        "saudi arabia" | "egypt" => "ar",
        "indonesia" => "id",
        "south korea" | "korea" => "ko",
        "china" => "zh-CN",
        "taiwan" => "zh-TW",
        "thailand" => "th",
        "vietnam" => "vi",
        "united kingdom" | "uk" | "ireland" => "en-GB",
        "australia" | "new zealand" => "en-AU",
        "canada" => "en-CA",
        "india" => "en-IN",
        "united states"
        | "usa"
        | "us"
        | "singapore"
        | "united arab emirates"
        | "south africa"
        | ""
        | "global"
        | "worldwide"
        | "international"
        | "europe"
        | "emea"
        | "apac" => "en",
        _ => return None,
    })
}
/// The language from a language name or code ("German", "de", "de-DE", "pt-BR").
pub fn lang_of_name(name: &str) -> Option<&'static str> {
    let n = name.trim().to_lowercase().replace('_', "-");
    let by_name = match n.as_str() {
        "english" | "us english" | "american english" => Some("en"),
        "british english" | "uk english" => Some("en-GB"),
        "german" | "deutsch" => Some("de"),
        "french" | "français" => Some("fr"),
        "spanish" | "español" => Some("es"),
        "latin american spanish" => Some("es-MX"),
        "italian" | "italiano" => Some("it"),
        "dutch" | "nederlands" => Some("nl"),
        "portuguese" | "português" => Some("pt"),
        "brazilian portuguese" | "portuguese (brazil)" | "português (brasil)" => Some("pt-BR"),
        "swedish" | "svenska" => Some("sv"),
        "danish" | "dansk" => Some("da"),
        "norwegian" | "norsk" | "bokmål" => Some("no"),
        "finnish" | "suomi" => Some("fi"),
        "japanese" | "日本語" => Some("ja"),
        "arabic" => Some("ar"),
        "korean" => Some("ko"),
        "chinese" | "mandarin" => Some("zh-CN"),
        _ => None,
    };
    by_name.or_else(|| known(&n)).or_else(|| {
        LINES
            .iter()
            .find(|l| l.1.to_lowercase() == n)
            .map(|l| l.0)
            .or_else(|| {
                // A code with a region we have no line for ("de-DE"): its language.
                let (base, _) = n.split_once('-')?;
                known(if base == "nb" || base == "nn" {
                    "no"
                } else {
                    base
                })
            })
    })
}

/// The company's market language (what "Write in" is when nobody picked one).
pub async fn market_lang(db: &PgPool, co: &str) -> R<String> {
    let ctx: Option<Value> = sqlx::query_scalar(
        "select doc->'context' from company_state where company_id::text = $1 and key = 'search'",
    )
    .bind(co)
    .fetch_optional(db)
    .await?
    .flatten();
    let ctx = ctx.unwrap_or(Value::Null);
    let said = |k: &str| {
        ctx[k]
            .as_str()
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .map(str::to_owned)
    };
    let (language, country) = (said("language"), said("country"));
    let here = country.as_deref().and_then(lang_of_country);
    let base = |c: &str| c.split('-').next().unwrap_or("").to_owned();
    Ok(match (language, country) {
        (Some(l), _) => match lang_of_name(&l) {
            // The country says which kind: Portuguese in Brazil, English in the UK.
            Some(c) => here.filter(|h| base(h) == base(c)).unwrap_or(c).to_owned(),
            None => l,
        },
        // A country we have no language for is said to the writer, never turned into English.
        (None, Some(c)) => here.map_or_else(
            || format!("the main business language of {c}"),
            str::to_owned,
        ),
        (None, None) => "en".into(),
    })
}

/// (the language agents write in, whether someone picked it, the market's).
pub async fn get(db: &PgPool, co: &str) -> R<(String, bool, String)> {
    let saved: Option<String> =
        sqlx::query_scalar("select write_in from workspaces where id::text = $1")
            .bind(co)
            .fetch_optional(db)
            .await?
            .flatten();
    let market = market_lang(db, co).await?;
    Ok(match saved.filter(|s| !s.trim().is_empty()) {
        Some(l) => (l, true, market),
        None => (market.clone(), false, market),
    })
}
/// What the company view shows: `{ lang, saved, market }`.
pub async fn view(db: &PgPool, co: &str) -> R<Value> {
    let (lang, saved, market) = get(db, co).await?;
    Ok(json!({ "lang": lang, "saved": saved, "market": market }))
}
/// Pick the language (None: back to the market's): one we have a line for, or the person's own words for a language,
/// region and tone ("Polish", "German, informal du").
pub async fn save(db: &PgPool, co: &str, lang: Option<&str>) -> R<()> {
    let own = lang
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty());
    if own.as_ref().is_some_and(|l| l.chars().count() > 200) {
        return Err(super::Error::Bad(
            "Keep it to the language, region and tone (up to 200 characters)".into(),
        ));
    }
    let lang = own.map(|l| lang_of_name(&l).map_or(l, str::to_owned));
    sqlx::query("update workspaces set write_in = $2 where id::text = $1")
        .bind(co)
        .bind(lang)
        .execute(db)
        .await?;
    Ok(())
}

/// The one instruction every content-writing prompt carries, e.g. `Write in German (Germany), formal "Sie", unless …`.
/// The same variants as the website and the app's translations; what the person asks for wins.
pub fn line(lang: &str) -> String {
    let what = LINES.iter().find(|l| l.0 == lang).map_or(lang, |l| l.1);
    format!(
        "Write in {what}, unless the request, the brief or the company's own voice and rules ask for another language, region or form of address: then follow those."
    )
}
/// For chat: drafts follow "Write in" unless the person asks for another language for that draft.
pub fn chat_line(lang: &str) -> String {
    format!(
        "Anything you draft for the company's buyers (emails, posts, pages, ads, briefs): {} If the person asks for a draft in another language, write that draft in the language they asked for.",
        line(lang)
    )
}
/// `line` for the company (the market's language when nobody picked one). English on a read error: writing never
/// fails over this.
pub async fn line_for(db: &PgPool, co: &str) -> String {
    line(&get(db, co).await.map_or_else(|_| "en".into(), |x| x.0))
}
/// `chat_line` for the company.
pub async fn chat_line_for(db: &PgPool, co: &str) -> String {
    chat_line(&get(db, co).await.map_or_else(|_| "en".into(), |x| x.0))
}
/// A system prompt with the company's "Write in" line added.
pub async fn with_line(db: &PgPool, co: &str, system: &str) -> String {
    format!("{system}\n{}", line_for(db, co).await)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn languages_from_markets() {
        assert_eq!(lang_of_country("Germany"), Some("de"));
        assert_eq!(lang_of_country("United States"), Some("en"));
        assert_eq!(lang_of_name("German"), Some("de"));
        assert_eq!(lang_of_name("nb-NO"), Some("no"));
        assert_eq!(lang_of_country("Brazil"), Some("pt-BR"));
        assert_eq!(lang_of_name("Polish"), Some("pl"));
        assert_eq!(lang_of_name("Swahili"), None);
        assert!(line("pt-BR").contains("Brazilian"));
        assert!(line("German, informal du").starts_with("Write in German, informal du,"));
        assert!(line("de").contains("\"Sie\""));
        assert!(chat_line("fr").contains("vous") && chat_line("fr").contains("another language"));
    }
}
