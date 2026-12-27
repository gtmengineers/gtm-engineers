//! Where a company sells: one table of countries and languages for every Google, AI-answer and data check, so a country
//! is never quietly swapped for the United States. Codes are Google's own geo targets
//! (developers.google.com/google-ads/api/data/geotargets, 6 Oct 2026), which the data tools use too.
//!
//! A country or language someone set and we don't know is said, in words they can act on. Nothing set: the company's
//! profile (Search's context). Nothing there either: we ask. A language left out is the country's main one.
use serde_json::Value;
use sqlx::PgPool;

/// (Google's country code in lower case, name, geo target, the main language of its searches).
const COUNTRIES: &[(&str, &str, u32, &str)] = &[
    ("us", "United States", 2840, "en"),
    ("gb", "United Kingdom", 2826, "en"),
    ("ca", "Canada", 2124, "en"),
    ("au", "Australia", 2036, "en"),
    ("ie", "Ireland", 2372, "en"),
    ("in", "India", 2356, "en"),
    ("de", "Germany", 2276, "de"),
    ("fr", "France", 2250, "fr"),
    ("nl", "Netherlands", 2528, "nl"),
    ("es", "Spain", 2724, "es"),
    ("sg", "Singapore", 2702, "en"),
    ("ae", "United Arab Emirates", 2784, "en"),
    ("af", "Afghanistan", 2004, "fa"),
    ("al", "Albania", 2008, "en"),
    ("dz", "Algeria", 2012, "ar"),
    ("as", "American Samoa", 2016, "en"),
    ("ad", "Andorra", 2020, "en"),
    ("ao", "Angola", 2024, "pt"),
    ("ag", "Antigua and Barbuda", 2028, "en"),
    ("ar", "Argentina", 2032, "es"),
    ("am", "Armenia", 2051, "en"),
    ("at", "Austria", 2040, "de"),
    ("az", "Azerbaijan", 2031, "en"),
    ("bs", "Bahamas", 2044, "en"),
    ("bh", "Bahrain", 2048, "ar"),
    ("bd", "Bangladesh", 2050, "en"),
    ("bb", "Barbados", 2052, "en"),
    ("by", "Belarus", 2112, "ru"),
    ("be", "Belgium", 2056, "nl"),
    ("bz", "Belize", 2084, "en"),
    ("bj", "Benin", 2204, "fr"),
    ("bt", "Bhutan", 2064, "en"),
    ("bo", "Bolivia", 2068, "es"),
    ("ba", "Bosnia and Herzegovina", 2070, "hr"),
    ("bw", "Botswana", 2072, "en"),
    ("br", "Brazil", 2076, "pt"),
    ("bn", "Brunei", 2096, "ms"),
    ("bg", "Bulgaria", 2100, "bg"),
    ("bf", "Burkina Faso", 2854, "fr"),
    ("bi", "Burundi", 2108, "fr"),
    ("cv", "Cabo Verde", 2132, "pt"),
    ("kh", "Cambodia", 2116, "en"),
    ("cm", "Cameroon", 2120, "fr"),
    ("bq", "Caribbean Netherlands", 2535, "nl"),
    ("cf", "Central African Republic", 2140, "fr"),
    ("td", "Chad", 2148, "fr"),
    ("cl", "Chile", 2152, "es"),
    ("cn", "China", 2156, "zh-CN"),
    ("co", "Colombia", 2170, "es"),
    ("km", "Comoros", 2174, "fr"),
    ("ck", "Cook Islands", 2184, "en"),
    ("cr", "Costa Rica", 2188, "es"),
    ("ci", "Cote d'Ivoire", 2384, "fr"),
    ("hr", "Croatia", 2191, "hr"),
    ("cw", "Curacao", 2531, "nl"),
    ("cy", "Cyprus", 2196, "el"),
    ("cz", "Czechia", 2203, "cs"),
    ("cd", "Democratic Republic of the Congo", 2180, "fr"),
    ("dk", "Denmark", 2208, "da"),
    ("dj", "Djibouti", 2262, "fr"),
    ("dm", "Dominica", 2212, "en"),
    ("do", "Dominican Republic", 2214, "es"),
    ("ec", "Ecuador", 2218, "es"),
    ("eg", "Egypt", 2818, "ar"),
    ("sv", "El Salvador", 2222, "es"),
    ("gq", "Equatorial Guinea", 2226, "es"),
    ("er", "Eritrea", 2232, "en"),
    ("ee", "Estonia", 2233, "et"),
    ("sz", "Eswatini", 2748, "en"),
    ("et", "Ethiopia", 2231, "en"),
    ("fj", "Fiji", 2242, "en"),
    ("fi", "Finland", 2246, "fi"),
    ("pf", "French Polynesia", 2258, "fr"),
    ("ga", "Gabon", 2266, "fr"),
    ("gm", "Gambia", 2270, "en"),
    ("ge", "Georgia", 2268, "en"),
    ("gh", "Ghana", 2288, "en"),
    ("gr", "Greece", 2300, "el"),
    ("gd", "Grenada", 2308, "en"),
    ("gu", "Guam", 2316, "en"),
    ("gt", "Guatemala", 2320, "es"),
    ("gg", "Guernsey", 2831, "en"),
    ("gn", "Guinea", 2324, "fr"),
    ("gw", "Guinea-Bissau", 2624, "pt"),
    ("gy", "Guyana", 2328, "en"),
    ("ht", "Haiti", 2332, "fr"),
    ("hn", "Honduras", 2340, "es"),
    ("hk", "Hong Kong", 2344, "zh-TW"),
    ("hu", "Hungary", 2348, "hu"),
    ("is", "Iceland", 2352, "en"),
    ("id", "Indonesia", 2360, "id"),
    ("iq", "Iraq", 2368, "ar"),
    ("im", "Isle of Man", 2833, "en"),
    ("il", "Israel", 2376, "he"),
    ("it", "Italy", 2380, "it"),
    ("jm", "Jamaica", 2388, "en"),
    ("jp", "Japan", 2392, "ja"),
    ("je", "Jersey", 2832, "en"),
    ("jo", "Jordan", 2400, "ar"),
    ("kz", "Kazakhstan", 2398, "ru"),
    ("ke", "Kenya", 2404, "en"),
    ("ki", "Kiribati", 2296, "en"),
    ("kw", "Kuwait", 2414, "ar"),
    ("kg", "Kyrgyzstan", 2417, "ru"),
    ("la", "Laos", 2418, "en"),
    ("lv", "Latvia", 2428, "lv"),
    ("lb", "Lebanon", 2422, "ar"),
    ("ls", "Lesotho", 2426, "en"),
    ("lr", "Liberia", 2430, "en"),
    ("ly", "Libya", 2434, "ar"),
    ("li", "Liechtenstein", 2438, "de"),
    ("lt", "Lithuania", 2440, "lt"),
    ("lu", "Luxembourg", 2442, "fr"),
    ("mo", "Macao", 2446, "en"),
    ("mg", "Madagascar", 2450, "fr"),
    ("mw", "Malawi", 2454, "en"),
    ("my", "Malaysia", 2458, "en"),
    ("mv", "Maldives", 2462, "en"),
    ("ml", "Mali", 2466, "fr"),
    ("mt", "Malta", 2470, "en"),
    ("mh", "Marshall Islands", 2584, "en"),
    ("mr", "Mauritania", 2478, "ar"),
    ("mu", "Mauritius", 2480, "en"),
    ("mx", "Mexico", 2484, "es"),
    ("fm", "Micronesia", 2583, "en"),
    ("md", "Moldova", 2498, "ro"),
    ("mc", "Monaco", 2492, "fr"),
    ("mn", "Mongolia", 2496, "en"),
    ("me", "Montenegro", 2499, "sr"),
    ("ma", "Morocco", 2504, "ar"),
    ("mz", "Mozambique", 2508, "pt"),
    ("mm", "Myanmar", 2104, "en"),
    ("na", "Namibia", 2516, "en"),
    ("nr", "Nauru", 2520, "en"),
    ("np", "Nepal", 2524, "en"),
    ("nc", "New Caledonia", 2540, "fr"),
    ("nz", "New Zealand", 2554, "en"),
    ("ni", "Nicaragua", 2558, "es"),
    ("ne", "Niger", 2562, "fr"),
    ("ng", "Nigeria", 2566, "en"),
    ("mk", "North Macedonia", 2807, "en"),
    ("mp", "Northern Mariana Islands", 2580, "en"),
    ("no", "Norway", 2578, "no"),
    ("om", "Oman", 2512, "ar"),
    ("pk", "Pakistan", 2586, "en"),
    ("pw", "Palau", 2585, "en"),
    ("pa", "Panama", 2591, "es"),
    ("pg", "Papua New Guinea", 2598, "en"),
    ("py", "Paraguay", 2600, "es"),
    ("pe", "Peru", 2604, "es"),
    ("ph", "Philippines", 2608, "en"),
    ("pl", "Poland", 2616, "pl"),
    ("pt", "Portugal", 2620, "pt"),
    ("pr", "Puerto Rico", 2630, "es"),
    ("qa", "Qatar", 2634, "ar"),
    ("cg", "Republic of the Congo", 2178, "fr"),
    ("ro", "Romania", 2642, "ro"),
    ("ru", "Russia", 2643, "ru"),
    ("rw", "Rwanda", 2646, "en"),
    ("kn", "Saint Kitts and Nevis", 2659, "en"),
    ("lc", "Saint Lucia", 2662, "en"),
    ("pm", "Saint Pierre and Miquelon", 2666, "fr"),
    ("vc", "Saint Vincent and the Grenadines", 2670, "en"),
    ("ws", "Samoa", 2882, "en"),
    ("sm", "San Marino", 2674, "it"),
    ("st", "Sao Tome and Principe", 2678, "pt"),
    ("sa", "Saudi Arabia", 2682, "ar"),
    ("sn", "Senegal", 2686, "fr"),
    ("rs", "Serbia", 2688, "sr"),
    ("sc", "Seychelles", 2690, "en"),
    ("sl", "Sierra Leone", 2694, "en"),
    ("sx", "Sint Maarten", 2534, "nl"),
    ("sk", "Slovakia", 2703, "sk"),
    ("si", "Slovenia", 2705, "sl"),
    ("sb", "Solomon Islands", 2090, "en"),
    ("so", "Somalia", 2706, "ar"),
    ("za", "South Africa", 2710, "en"),
    ("kr", "South Korea", 2410, "ko"),
    ("ss", "South Sudan", 2728, "en"),
    ("lk", "Sri Lanka", 2144, "en"),
    ("sd", "Sudan", 2736, "ar"),
    ("sr", "Suriname", 2740, "nl"),
    ("se", "Sweden", 2752, "sv"),
    ("ch", "Switzerland", 2756, "de"),
    ("sy", "Syria", 2760, "ar"),
    ("tw", "Taiwan", 2158, "zh-TW"),
    ("tj", "Tajikistan", 2762, "ru"),
    ("tz", "Tanzania", 2834, "en"),
    ("th", "Thailand", 2764, "th"),
    ("tl", "Timor-Leste", 2626, "pt"),
    ("tg", "Togo", 2768, "fr"),
    ("to", "Tonga", 2776, "en"),
    ("tt", "Trinidad and Tobago", 2780, "en"),
    ("tn", "Tunisia", 2788, "ar"),
    ("tr", "Turkey", 2792, "tr"),
    ("tm", "Turkmenistan", 2795, "ru"),
    ("tv", "Tuvalu", 2798, "en"),
    ("ug", "Uganda", 2800, "en"),
    ("ua", "Ukraine", 2804, "uk"),
    ("uy", "Uruguay", 2858, "es"),
    ("uz", "Uzbekistan", 2860, "ru"),
    ("vu", "Vanuatu", 2548, "en"),
    ("va", "Vatican City", 2336, "it"),
    ("ve", "Venezuela", 2862, "es"),
    ("vn", "Vietnam", 2704, "vi"),
    ("ye", "Yemen", 2887, "ar"),
    ("zm", "Zambia", 2894, "en"),
    ("zw", "Zimbabwe", 2716, "en"),
];
/// (code, English name, the name people there use).
const LANGUAGES: &[(&str, &str, &str)] = &[
    ("en", "english", "english"),
    ("de", "german", "deutsch"),
    ("fr", "french", "français"),
    ("nl", "dutch", "nederlands"),
    ("es", "spanish", "español"),
    ("it", "italian", "italiano"),
    ("pt", "portuguese", "português"),
    ("sv", "swedish", "svenska"),
    ("da", "danish", "dansk"),
    ("no", "norwegian", "norsk"),
    ("fi", "finnish", "suomi"),
    ("pl", "polish", "polski"),
    ("ja", "japanese", "日本語"),
    ("ko", "korean", "한국어"),
    ("zh-CN", "chinese", "中文"),
    ("zh-CN", "simplified chinese", "简体中文"),
    ("zh-TW", "traditional chinese", "繁體中文"),
    ("hi", "hindi", "हिन्दी"),
    ("ar", "arabic", "العربية"),
    ("he", "hebrew", "עברית"),
    ("tr", "turkish", "türkçe"),
    ("cs", "czech", "čeština"),
    ("sk", "slovak", "slovenčina"),
    ("hu", "hungarian", "magyar"),
    ("ro", "romanian", "română"),
    ("bg", "bulgarian", "български"),
    ("hr", "croatian", "hrvatski"),
    ("sr", "serbian", "српски"),
    ("sl", "slovenian", "slovenščina"),
    ("el", "greek", "ελληνικά"),
    ("ru", "russian", "русский"),
    ("uk", "ukrainian", "українська"),
    ("id", "indonesian", "bahasa indonesia"),
    ("ms", "malay", "bahasa melayu"),
    ("vi", "vietnamese", "tiếng việt"),
    ("th", "thai", "ไทย"),
    ("et", "estonian", "eesti"),
    ("lv", "latvian", "latviešu"),
    ("lt", "lithuanian", "lietuvių"),
    ("fa", "persian", "فارسی"),
    ("bn", "bengali", "বাংলা"),
    ("ta", "tamil", "தமிழ்"),
    ("te", "telugu", "తెలుగు"),
    ("ur", "urdu", "اردو"),
    ("ca", "catalan", "català"),
    ("tl", "filipino", "filipino"),
    ("sw", "swahili", "kiswahili"),
    ("af", "afrikaans", "afrikaans"),
    ("is", "icelandic", "íslenska"),
];
/// Asked when no country is known at all.
pub const WHICH_COUNTRY: &str =
    "Which country should this check? Set your main market in Company, then run it again";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// "us", "gb", "de" (lower case).
    pub code: &'static str,
    pub name: &'static str,
    /// Google's geo target ("location code").
    pub loc: u32,
    /// "en", "de", "zh-TW".
    pub lang: &'static str,
}
impl Place {
    /// The country code in capitals ("GB").
    pub fn upper(&self) -> String {
        self.code.to_uppercase()
    }
    /// The keyword database for the country ("g_us", "g_uk").
    pub fn se(&self) -> String {
        format!("g_{}", if self.code == "gb" { "uk" } else { self.code })
    }
}

/// A country by its name or code, with its main language. None when we don't know it.
pub fn country(v: &str) -> Option<Place> {
    // What a name means is read in one place for the whole app; this table only adds what Google calls it.
    let code = gtm_core::countries::resolve(v)?;
    COUNTRIES
        .iter()
        .find(|c| c.0.eq_ignore_ascii_case(code))
        .map(|c| Place {
            code: c.0,
            name: c.1,
            loc: c.2,
            lang: c.3,
        })
}
/// Every country's name, the ones picked most first (what a country picker offers).
pub fn names() -> Vec<&'static str> {
    COUNTRIES.iter().map(|c| c.1).collect()
}
/// A language by its name or code ("German", "de", "de-DE", "English (UK)"). None when we don't know it.
pub fn language(v: &str) -> Option<&'static str> {
    let t = v.trim().to_lowercase().replace('_', "-");
    let t = t.split('(').next().unwrap_or("").trim();
    let t = match t {
        "zh-tw" | "zh-hk" | "zh-hant" => "traditional chinese",
        "zh" | "zh-cn" | "zh-hans" => "chinese",
        "nb" | "nn" | "bokmål" => "no",
        "iw" => "he",
        x => x,
    };
    let by = |k: &str| {
        LANGUAGES
            .iter()
            .find(|l| l.0 == k || l.1 == k || l.2 == k)
            .map(|l| l.0)
    };
    by(t).or_else(|| t.split_once('-').and_then(|(base, _)| by(base)))
}
/// A language code's English name ("de" → "German").
pub fn language_name(code: &str) -> Option<String> {
    let n = LANGUAGES.iter().find(|l| l.0 == code)?.1;
    let mut c = n.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// Where to check, from a country and a language as set. A missing language is the country's main one.
pub fn place(country_set: &str, language_set: &str) -> Result<Place, String> {
    let c = country_set.trim();
    if c.is_empty() {
        return Err(WHICH_COUNTRY.into());
    }
    let mut p = country(c).ok_or_else(|| {
        format!("We don't know the country “{c}”. Type its full name in Company, like Germany, then run it again")
    })?;
    let l = language_set.trim();
    if !l.is_empty() {
        p.lang = language(l).ok_or_else(|| {
            format!(
                "We can't check in “{l}” yet. Pick another language in Company, then run it again"
            )
        })?;
    }
    Ok(p)
}
/// The market in a Search workspace document (`context.country`, `context.language`).
pub fn of_doc(doc: &Value) -> Result<Place, String> {
    let t = |k: &str| doc["context"][k].as_str().unwrap_or("").to_owned();
    place(&t("country"), &t("language"))
}
/// The company's own market, from its profile: Search's copy, else "Where you sell" on Company.
pub async fn company(db: &PgPool, company: &str) -> Result<Place, String> {
    let doc = search_doc(db, company).await.map_err(|e| e.to_string())?;
    if doc["context"]["country"]
        .as_str()
        .is_none_or(|c| c.trim().is_empty())
    {
        let a = crate::b::profile::load_a(db, company).await;
        return place(a.company["market"].as_str().unwrap_or(""), "");
    }
    of_doc(&doc)
}
async fn search_doc(db: &PgPool, company: &str) -> Result<Value, sqlx::Error> {
    let doc: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id::text = $1 and key = 'search'",
    )
    .bind(company)
    .fetch_optional(db)
    .await?;
    Ok(doc.unwrap_or(Value::Null))
}

// ---- a guessed country -----------------------------------------------------------------------------------------------
/// What set-up suggests when a site gives no sign of its country (most customers are US companies). It's kept with
/// `context.countryGuessed`, shown as a guess, and counts as chosen once the person confirms or changes it.
pub const GUESS: &str = "United States";

/// The country a Search workspace document holds only as our guess.
pub fn guessed(doc: &Value) -> Option<String> {
    let c = &doc["context"];
    (c["countryGuessed"] == true)
        .then(|| c["country"].as_str().unwrap_or("").trim().to_owned())
        .filter(|c| !c.is_empty())
}
/// The company's guessed country, None once it's chosen.
pub async fn guess_of(db: &PgPool, company: &str) -> Option<String> {
    guessed(&search_doc(db, company).await.ok()?)
}
/// How a paid check's card names a guessed country.
pub fn guess_line(country: &str) -> String {
    format!("Google in {country} (our guess; change it in Company)")
}
/// The person said yes to a card that named the guessed country: it's theirs now.
pub async fn chosen(db: &PgPool, company: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update company_state set doc = doc #- '{context,countryGuessed}', version = version + 1, updated_at = now()
          where company_id::text = $1 and key = 'search' and doc->'context' ? 'countryGuessed'",
    )
    .bind(company)
    .execute(db)
    .await?;
    Ok(())
}
/// A country's main language by its English name ("Germany" → "German").
pub fn main_language(name: &str) -> Option<String> {
    language_name(country(name)?.lang)
}
/// The market a request names; what it leaves out comes from the company's profile. `{ country, language }`.
pub async fn asked(db: &PgPool, company: &str, m: &Value) -> Result<Place, String> {
    let t = |k: &str| m[k].as_str().unwrap_or("").trim().to_owned();
    let (c, l) = (t("country"), t("language"));
    if !c.is_empty() {
        return place(&c, &l);
    }
    let mut p = self::company(db, company).await?;
    if !l.is_empty() {
        p.lang = place(p.name, &l)?.lang;
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_country_is_itself_or_a_question_never_the_us() {
        let p = place("Brazil", "").expect("br");
        assert_eq!((p.code, p.loc, p.lang), ("br", 2076, "pt"));
        assert_eq!(
            place(" uk ", "German").map(|p| (p.code, p.lang)),
            Ok(("gb", "de"))
        );
        assert_eq!(place("GB", "en-US").map(|p| p.se()), Ok("g_uk".into()));
        assert_eq!(
            place("Sweden", "").map(|p| (p.loc, p.lang)),
            Ok((2752, "sv"))
        );
        assert_eq!(place("Switzerland", "French").map(|p| p.lang), Ok("fr"));
        assert_eq!(place("Taiwan", "").map(|p| p.lang), Ok("zh-TW"));
        assert!(place("Atlantis", "").is_err_and(|e| e.contains("Atlantis")));
        assert!(place("Germany", "Klingon").is_err_and(|e| e.contains("Klingon")));
        assert_eq!(place("", "English"), Err(WHICH_COUNTRY.into()));
        assert_eq!(of_doc(&json!({})), Err(WHICH_COUNTRY.into()));
    }
    #[test]
    fn every_country_has_one_code_and_a_known_language() {
        let mut seen = std::collections::HashSet::new();
        for c in COUNTRIES {
            assert!(seen.insert(c.0), "{} twice", c.0);
            assert_eq!(language(c.3), Some(c.3), "{}", c.1);
            assert_eq!(country(c.1).map(|p| p.code), Some(c.0), "{}", c.1);
            assert!(gtm_core::countries::resolve(c.0).is_some(), "{}", c.0);
        }
    }
}
