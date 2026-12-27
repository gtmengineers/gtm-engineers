//! The carousel design skill (Node `pipeline/infographics/design.ts`): how a LinkedIn carousel is laid out, used by the
//! planner (which layout each slide takes, how many words) and by the picture prompt (sizes, margins, footer,
//! per-layout rules). Change the rules here, not in the prompts.

/// The layouts a point slide can take. The planner picks one per slide; never the same twice in a row.
pub const LAYOUTS: [(&str, &str); 8] = [
    (
        "big-number",
        "one figure very large (about a quarter of the slide's height) in the accent color, one line saying what it counts below it, the source small in gray",
    ),
    (
        "numbered-point",
        "the step number very large in the accent color at the top left, a bold mini-headline under it, one or two short lines of body under that, left-aligned",
    ),
    (
        "checklist",
        "a mini-headline, then 3 to 5 items each with a simple drawn check box or tick, left-aligned, evenly spaced",
    ),
    (
        "do-dont",
        "two stacked or side-by-side panels: a muted one marked with a simple ✕ for the wrong way, an accent one marked with a ✓ for the right way",
    ),
    (
        "comparison",
        "a clean two-column table, column names in the header row filled with the accent color, up to 4 rows, thin lines, generous padding",
    ),
    (
        "flow",
        "3 or 4 rounded boxes joined by arrows, left to right or top to bottom, one short label in each box",
    ),
    (
        "quote",
        "one short quote set large between big quotation marks, the name and role small under it",
    ),
    (
        "icon-line",
        "one simple flat icon (a single consistent line style, no words inside it) at least a sixth of the slide wide, a bold line beside or under it, one supporting line",
    ),
];
/// A layout's description, when `s` names one.
pub fn layout(s: &str) -> Option<&'static str> {
    LAYOUTS.iter().find(|l| l.0 == s).map(|l| l.1)
}

/// What the words may be, per slide role.
const WORDS_COVER: &str = "the cover: a title of 4 to 10 words that names a specific outcome, number or tension (never 'Tips for…' or a question nobody asks), and optionally one sub-line of up to 12 words";
const WORDS_POINT: &str = "a point slide: a mini-headline of up to 8 words and a body of up to 25 words; checklist items up to 6 words each; table cells and flow boxes up to 3 words; numbers keep what they count";
const WORDS_CLOSING: &str = "the last slide: the takeaway restated in up to 15 words, then ONE next step that isn't bait: a real question about the topic, or what to do this week. Not 'Follow … for more', 'Save this', 'Repost', 'Like', 'Comment' or 'Thanks for reading', unless the source asks for that closing line";

/// The planner's part: how many slides, which layouts, what the closing says.
pub fn plan_rules() -> Vec<String> {
    let layouts = LAYOUTS
        .iter()
        .map(|(k, v)| format!("{k} ({})", v.split(',').next().unwrap_or(v)))
        .collect::<Vec<_>>()
        .join("; ");
    vec![
        "Make 8 to 12 slides: one cover, 6 to 10 point slides, one closing slide. When the source asks for a number of slides or is already written slide by slide, make exactly those (LinkedIn takes up to 20). Otherwise use more only if it truly has more distinct points; never pad.".into(),
        "One idea per slide. If a point needs two columns of words, it is two slides.".into(),
        format!("Give every point slide a \"layout\", one of: {layouts}. Pick what the content is: a number → big-number, steps → numbered-point, several short items → checklist, a wrong and a right way → do-dont, two options → comparison, a process → flow. Never the same layout on two slides in a row; use at least 4 different layouts."),
        format!("Words: {WORDS_COVER}. {WORDS_POINT}. {WORDS_CLOSING}."),
    ]
}

/// Every slide, every look: the frame, the type, the footer. Told to the image model with each slide.
pub const FRAME_RULES: [&str; 6] = [
    "Margins: at least 7% of the width on the left, right and top, and 9% at the bottom; nothing touches an edge. Keep the bottom-right corner (about 18% wide, 9% high) empty: LinkedIn puts its page counter there.",
    "Type that reads on a phone: body text at least 4% of the slide's width tall (about 44 px on 1080), mini-headlines at least 7%, nothing smaller than 2.5% (the footer).",
    "At least a third of the slide is empty space. High contrast: dark text on light or light text on dark, never text over a busy picture.",
    "One deck style for every slide: the same grid, margins, type sizes and positions, at most 3 colors plus neutrals, one heading font style and one body font style, one icon style. Point slides are left-aligned; only the cover, big-number and quote slides are centered.",
    "Flat shapes and solid fills. Never glossy 3D, purple-blue gradients, lens flares, stock photos of people, fake app screens or fake logos.",
    "The footer sits in the same place on every slide: the slide number (like 3/10) small at the bottom left, the website next to it if there is one. No person's name beyond the words given for the slide, and no faces.",
];

/// The cover and the closing slide.
pub fn role_rule(role: &str) -> &'static str {
    match role {
        "cover" => {
            "This is the COVER. The title is the biggest text in the whole deck (about 10–14% of the width tall, at most 4 lines), in the upper or middle part of the slide, with one visual hook that shows the topic (a big 'vs' split, a big number, or one simple symbolic shape), not a generic illustration. It may use the accent color as its background so it stands out from the slides after it. Put 'Swipe →' small on the right side, above the empty bottom-right corner."
        }
        "closing" => {
            "This is the LAST slide. The takeaway is set large (about 7–9% of the width tall); the next step sits under it, smaller. No 'Swipe', no arrow pointing on, and nothing like 'Follow', 'Like', 'Repost' or 'Save' beyond the words given."
        }
        _ => "",
    }
}
