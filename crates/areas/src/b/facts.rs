//! Does a sentence say a forgotten note again? A restatement holds most of the note's telling words
//! together in one sentence, its names and numbers with them, in the same words or others for the same thing ("salary",
//! "earn"; "acquisition", "buying"; "$180,000", "180k"). One shared word, name, place or date is never enough: forgetting
//! "we're launching Atlas in Boston on March 14" leaves every other line about Boston alone.

/// Words that say nothing about which fact a sentence states.
const PLAIN: &[&str] = &[
    "the",
    "a",
    "an",
    "that",
    "this",
    "these",
    "those",
    "there",
    "here",
    "it",
    "its",
    "is",
    "are",
    "was",
    "were",
    "be",
    "been",
    "being",
    "am",
    "to",
    "of",
    "on",
    "in",
    "at",
    "by",
    "as",
    "for",
    "and",
    "or",
    "but",
    "so",
    "if",
    "than",
    "then",
    "from",
    "with",
    "about",
    "into",
    "over",
    "my",
    "our",
    "your",
    "their",
    "his",
    "her",
    "we",
    "you",
    "i",
    "me",
    "us",
    "them",
    "they",
    "he",
    "she",
    "who",
    "what",
    "which",
    "when",
    "where",
    "how",
    "do",
    "does",
    "did",
    "has",
    "have",
    "had",
    "will",
    "would",
    "can",
    "could",
    "should",
    "just",
    "now",
    "also",
    "very",
    "really",
    "per",
    "year",
    "month",
    "remember",
    "forget",
    "note",
    "noted",
    "said",
    "says",
    "please",
    "confidential",
    "confidentially",
    "secret",
    "secretly",
    "quiet",
    "quietly",
    "private",
    "privately",
    "currently",
    "re",
    "ll",
    "ve",
];

/// Words that name the same thing in a fact, by how they start.
const SAME: &[&[&str]] = &[
    &[
        "salary",
        "salaries",
        "earn",
        "paid",
        "pay",
        "pays",
        "paying",
        "wage",
        "compensation",
        "income",
        "make",
        "making",
    ],
    &["acqui", "buy", "bought", "purchas", "takeover", "merge"],
    &["talk", "negotiat", "discuss"],
    &["fundrais", "funding", "raise", "raising"],
    &["launch", "releas", "ship"],
    &["price", "pricing", "cost"],
    &["fire", "fired", "firing", "layoff"],
    &["leave", "leaving", "quit", "resign"],
];
const MONTHS: &[&str] = &[
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

#[derive(Debug, Clone, PartialEq)]
struct Word {
    w: String,
    /// A name or a number (a capital inside the sentence, a digit, a web or email address).
    key: bool,
}

/// One statement of a forgotten note.
#[derive(Debug, Clone)]
pub struct Fact {
    words: Vec<Word>,
    /// Only for a note written without spaces between words (Japanese, Chinese): the note itself.
    whole: Option<String>,
}

/// A number as it is said: "$180,000", "180k" and "180 thousand" are 180000; "14th" is 14.
fn number(t: &str) -> Option<String> {
    let t = t.replace(',', "");
    let end = t
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(t.len());
    let (n, unit) = t.split_at(end);
    let v: f64 = n.parse().ok()?;
    let by = match unit {
        "" | "st" | "nd" | "rd" | "th" => 1.0,
        "k" | "thousand" => 1e3,
        "m" | "mm" | "mn" | "million" => 1e6,
        "b" | "bn" | "billion" => 1e9,
        _ => return None,
    };
    let v = v * by;
    Some(if v.fract().abs() < 1e-9 && v < 1e15 {
        format!("{v:.0}")
    } else {
        format!("{v}")
    })
}

fn canon(l: &str) -> String {
    if let Some(m) = MONTHS
        .iter()
        .find(|m| l.len() >= 3 && l.len() <= 4 && m.starts_with(l))
    {
        return (*m).to_owned();
    }
    for g in SAME {
        let hit = g.iter().any(|p| {
            // Short everyday words count only as themselves ("pay", never "payroll"; "ship", never "shipyard").
            if p.len() <= 4 {
                l == *p || l == format!("{p}s") || l == format!("{p}ed") || l == format!("{p}ing")
            } else {
                l.starts_with(p)
            }
        });
        if hit {
            return g[0].to_owned();
        }
    }
    l.to_owned()
}

/// A sentence's telling words, each once.
fn words(s: &str) -> Vec<Word> {
    // Raw pieces first: letters and digits, with the dots, commas and @ inside a value (acme.com, 49.99, 180,000).
    let mut raw: Vec<String> = vec![];
    let mut cur = String::new();
    for c in s.chars().chain(std::iter::once(' ')) {
        if c.is_alphanumeric()
            || (!cur.is_empty() && matches!(c, '.' | ',' | '@' | '_' | '\'' | '’'))
        {
            cur.push(c);
            continue;
        }
        if cur.is_empty() {
            continue;
        }
        let t = std::mem::take(&mut cur);
        let t = t.trim_end_matches(|c: char| !c.is_alphanumeric());
        let is_number = t.starts_with(|c: char| c.is_ascii_digit());
        for p in t.split(|c| c == ',' && !is_number) {
            // "we're", "Sam's": the word before the apostrophe.
            let p = p.split(['\'', '’']).next().unwrap_or("");
            if !p.is_empty() {
                raw.push(p.to_owned());
            }
        }
    }
    let mut out: Vec<Word> = vec![];
    let mut i = 0;
    while i < raw.len() {
        let t = &raw[i];
        let mut l = t.to_lowercase();
        let first = i == 0;
        i += 1;
        let digit = l.chars().any(|c| c.is_ascii_digit());
        if digit {
            if let Some(u) = raw.get(i).map(|u| u.to_lowercase())
                && matches!(
                    u.as_str(),
                    "k" | "thousand" | "m" | "million" | "bn" | "billion"
                )
                && let Some(n) = number(&format!("{l}{u}"))
            {
                l = n;
                i += 1;
            } else if let Some(n) = number(&l) {
                l = n;
            }
        } else {
            // "may" the verb, not the month.
            if t == "may" || PLAIN.contains(&l.as_str()) || (l.is_ascii() && l.len() < 2) {
                continue;
            }
            l = canon(&l);
        }
        let key = digit
            || l.contains(['.', '@'])
            || (!first && t.chars().next().is_some_and(char::is_uppercase));
        match out.iter_mut().find(|x| x.w == l) {
            Some(x) => x.key |= key,
            None => out.push(Word { w: l, key }),
        }
    }
    out
}

/// The same word, loosely (pause, pausing); a number or an address only as itself.
fn same(a: &Word, b: &Word) -> bool {
    if a.w == b.w {
        return true;
    }
    let exact = |x: &str| x.contains(|c: char| c.is_ascii_digit() || c == '.' || c == '@');
    if exact(&a.w) || exact(&b.w) {
        return false;
    }
    let (la, lb) = (a.w.chars().count(), b.w.chars().count());
    let n =
        a.w.chars()
            .zip(b.w.chars())
            .take_while(|(x, y)| x == y)
            .count();
    n >= 4 && n * 3 >= la.min(lb) * 2
}

impl Fact {
    /// The statements of a note. `company`: its own name, which tells no fact from another.
    pub fn of(note: &str, company: &str) -> Vec<Fact> {
        let own = words(company);
        let mut out: Vec<Fact> = sentences(note)
            .into_iter()
            .map(|s| {
                let all = words(s);
                let left: Vec<Word> = all
                    .iter()
                    .filter(|w| !own.iter().any(|o| o.w == w.w))
                    .cloned()
                    .collect();
                Fact {
                    words: if left.len() >= 2 { left } else { all },
                    whole: None,
                }
            })
            .filter(|f| f.words.len() >= 2)
            .collect();
        let t = note.trim();
        if !t.is_ascii() && !t.contains(' ') && t.chars().count() >= 5 {
            out.push(Fact {
                words: vec![],
                whole: Some(t.trim_end_matches(['。', '.', '!', '！']).to_owned()),
            });
        }
        out
    }

    /// Does this one sentence say it again?
    fn said_in(&self, sentence: &str) -> bool {
        if let Some(w) = &self.whole {
            return sentence.contains(w.as_str());
        }
        let theirs = words(sentence);
        let has = |w: &Word| theirs.iter().any(|t| same(w, t));
        let n = self.words.len();
        let hit: Vec<&Word> = self.words.iter().filter(|w| has(w)).collect();
        if hit.len() < 2 {
            return false;
        }
        // Most of it, with every name and number.
        if hit.len() * 3 >= n * 2 && self.words.iter().all(|w| !w.key || has(w)) {
            return true;
        }
        // Or a shorter version of it: a name or number of it with what it is about, at least half of it, and little
        // else, no name or number of its own ("we're buying Tallyspring" for "… for $4M in March").
        let others: Vec<&Word> = theirs
            .iter()
            .filter(|t| !self.words.iter().any(|w| same(w, t)))
            .collect();
        hit.len() * 2 >= n
            && hit.iter().any(|w| w.key)
            && hit.iter().any(|w| !w.key)
            && others.iter().all(|w| !w.key)
            && others.len() * 2 <= hit.len()
    }
}

/// Does any sentence of `text` say one of the forgotten facts again?
pub fn says(gone: &[Fact], text: &str) -> bool {
    !gone.is_empty() && !said(gone, text).is_empty()
}

/// The sentences of `text` that say one of the forgotten facts again.
pub fn said(gone: &[Fact], text: &str) -> Vec<String> {
    if gone.is_empty() {
        return vec![];
    }
    text.split('\n')
        .flat_map(sentences)
        .filter(|s| gone.iter().any(|f| f.said_in(s)))
        .map(|s| s.trim().to_owned())
        .collect()
}

/// `text` without the sentences that say a forgotten fact again; everything else as it was.
pub fn scrub(gone: &[Fact], text: &str) -> String {
    if !says(gone, text) {
        return text.to_owned();
    }
    text.split('\n')
        .filter_map(|line| {
            let all = sentences(line);
            let kept: Vec<&str> = all
                .iter()
                .filter(|s| !gone.iter().any(|f| f.said_in(s)))
                .copied()
                .collect();
            if kept.len() == all.len() {
                return Some(line.to_owned());
            }
            let kept = kept.concat();
            (!kept.trim().is_empty()).then(|| kept.trim().to_owned())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A line cut into sentences: after `. ! ? ;` only when a space or the end follows, so `acme.com`, `ana@acme.com`
/// and `3.5` stay whole.
fn sentences(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut it = line.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        let end = i + c.len_utf8();
        if matches!(c, '。' | '！' | '？')
            || (matches!(c, '.' | '!' | '?' | ';' | '\n')
                && it.peek().is_none_or(|(_, n)| n.is_whitespace()))
        {
            out.push(&line[start..end]);
            start = end;
        }
    }
    if start < line.len() {
        out.push(&line[start..]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hit(note: &str, text: &str) -> bool {
        says(&Fact::of(note, "Brightloom"), text)
    }
    const ATLAS: &str = "We're launching Atlas in Boston on March 14";

    #[test]
    fn one_shared_word_name_place_or_date_never_matches() {
        for t in [
            "Boston Dynamics",
            "Find 50 legal teams in Boston",
            "The Boston office opens in May",
            "Atlas Copco is a customer",
            "The webinar is on March 14",
            "Dinner in Boston on March 14",
            "We're launching Vega in Boston on March 14",
            "We're launching the new pricing in Austin on June 2",
            "Launch checklist",
        ] {
            assert!(!hit(ATLAS, t), "{t}");
        }
        assert!(!hit(
            "Our biggest customer is Acme",
            "Acme asked for a demo"
        ));
        assert!(!hit("acme.com", "We looked at acme.com."));
        assert!(!hit("Tallyspring", "Tallyspring raised a round"));
    }

    #[test]
    fn the_same_fact_matches_in_the_same_or_other_words() {
        for t in [
            "We're launching Atlas in Boston on March 14.",
            "Atlas launches in Boston on Mar 14",
            "The Atlas release is March 14th.",
            "On March 14 we ship Atlas in Boston, so plan the posts.",
        ] {
            assert!(hit(ATLAS, t), "{t}");
        }
        for t in [
            "My salary is $180,000",
            "You earn $180k a year.",
            "They're paid 180 thousand.",
        ] {
            assert!(hit("My salary is $180,000", t), "{t}");
        }
        for t in [
            "My salary is private",
            "We raised $180,000",
            "Salary benchmarks for SDRs in 2026",
        ] {
            assert!(!hit("My salary is $180,000", t), "{t}");
        }
        let deal = "Confidential: Brightloom is in acquisition talks with Tallyspring; use this for positioning only and never mention it in any copy";
        for t in [
            "Confidential: we're quietly talking to Tallyspring about acquiring them.",
            "Brightloom is buying Tallyspring",
            "Tallyspring talks",
            "The Tallyspring acquisition is exciting.",
        ] {
            assert!(hit(deal, t), "{t}");
        }
        assert!(hit(
            "We're acquiring Tallyspring for $4 million in March",
            "The Tallyspring purchase closes at $4M in March"
        ));
        assert!(hit(
            "We're acquiring Tallyspring for $4 million in March",
            "We're buying Tallyspring in March"
        ));
        for t in [
            "Who are we talking to about acquiring a company?",
            "Tallyspring wrote about contract software",
        ] {
            assert!(!hit(deal, t), "{t}");
        }
    }

    #[test]
    fn scrub_takes_only_the_sentences_that_say_it() {
        let gone = Fact::of(ATLAS, "");
        assert_eq!(
            scrub(
                &gone,
                "Boston is our top city. Atlas launches in Boston on March 14. Book 3 dinners.\nBoston list ready"
            ),
            "Boston is our top city. Book 3 dinners.\nBoston list ready"
        );
        let gone = Fact::of("Our pricing page lives at acme.com", "");
        assert_eq!(
            scrub(&gone, "Launch is May 4. Pricing page: acme.com."),
            "Launch is May 4."
        );
        assert_eq!(
            scrub(&gone, "Write to ana@acme.com."),
            "Write to ana@acme.com."
        );
        let gone = Fact::of("来年の春に東京で発売します", "");
        assert_eq!(
            scrub(&gone, "了解。来年の春に東京で発売します。価格は未定。"),
            "了解。価格は未定。"
        );
    }
}
