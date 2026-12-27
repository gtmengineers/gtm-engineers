//! Design palettes (Node `lib/lp-themes.ts`): each full-page design carries its own palette and type on the hero's
//! `theme` field. The hero's `colors` field set to "brand" keeps the design's neutrals, type and shape but takes the
//! customer's brand color.

use crate::render::helpers::{contrast, js_trim, on_color, readable_on_white, tint, tpl};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    pub key: &'static str,
    pub name: &'static str,
    /// Buttons, highlights, numbers.
    pub accent: &'static str,
    /// mode "dark" (else "light").
    pub dark: bool,
    pub bg: &'static str,
    pub soft: Option<&'static str>,
    pub card: Option<&'static str>,
    pub line: Option<&'static str>,
    pub ink: Option<&'static str>,
    pub muted: Option<&'static str>,
    pub band: &'static str,
    /// "glow" | "plain" | "grid" | "solid".
    pub hero: &'static str,
    pub hero_color: Option<&'static str>,
    pub hero_ink: Option<&'static str>,
    pub hero_ac: Option<&'static str>,
    pub hero_hl: Option<&'static str>,
    pub head: &'static str,
    pub body: &'static str,
    pub weight: Option<u32>,
    pub italic: bool,
    pub radius: Option<u32>,
    pub big: bool,
}
impl Theme {
    pub fn mode(&self) -> &'static str {
        if self.dark { "dark" } else { "light" }
    }
}

pub const THEMES: &[Theme] = &[
    Theme {
        key: "night",
        name: "Navy + lime",
        accent: "#c6f432",
        dark: true,
        bg: "#0a1630",
        soft: None,
        card: None,
        line: None,
        ink: None,
        muted: None,
        band: "#0f1f42",
        hero: "glow",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Inter Tight",
        body: "Inter",
        weight: Some(800),
        italic: false,
        radius: Some(8),
        big: false,
    },
    Theme {
        key: "ember",
        name: "Black + orange",
        accent: "#ff6b2c",
        dark: true,
        bg: "#0c0b0a",
        soft: None,
        card: None,
        line: None,
        ink: None,
        muted: None,
        band: "#181412",
        hero: "glow",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Archivo",
        body: "Inter",
        weight: Some(800),
        italic: false,
        radius: Some(999),
        big: false,
    },
    Theme {
        key: "graphite",
        name: "Graphite",
        accent: "#7cc4ff",
        dark: true,
        bg: "#1b1c20",
        soft: None,
        card: None,
        line: None,
        ink: None,
        muted: None,
        band: "#24262c",
        hero: "grid",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Manrope",
        body: "Manrope",
        weight: Some(800),
        italic: false,
        radius: Some(10),
        big: false,
    },
    Theme {
        key: "forest",
        name: "Forest + serif",
        accent: "#efdfae",
        dark: true,
        bg: "#0f2a1f",
        soft: None,
        card: None,
        line: None,
        ink: None,
        muted: None,
        band: "#14362a",
        hero: "glow",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Fraunces",
        body: "Inter",
        weight: Some(600),
        italic: true,
        radius: Some(4),
        big: false,
    },
    Theme {
        key: "harbor",
        name: "Deep teal",
        accent: "#4fe0c2",
        dark: true,
        bg: "#07282a",
        soft: None,
        card: None,
        line: None,
        ink: None,
        muted: None,
        band: "#0c3538",
        hero: "glow",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Plus Jakarta Sans",
        body: "Plus Jakarta Sans",
        weight: Some(800),
        italic: false,
        radius: Some(12),
        big: false,
    },
    Theme {
        key: "plum",
        name: "Plum + pink",
        accent: "#ff7ab8",
        dark: true,
        bg: "#1a0f2e",
        soft: None,
        card: None,
        line: None,
        ink: None,
        muted: None,
        band: "#251640",
        hero: "glow",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Sora",
        body: "Inter",
        weight: Some(700),
        italic: false,
        radius: Some(999),
        big: false,
    },
    Theme {
        key: "gold",
        name: "Black + gold",
        accent: "#e3b34c",
        dark: true,
        bg: "#0b0b0d",
        soft: None,
        card: None,
        line: None,
        ink: None,
        muted: None,
        band: "#161618",
        hero: "glow",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Playfair Display",
        body: "Inter",
        weight: Some(700),
        italic: true,
        radius: Some(2),
        big: false,
    },
    Theme {
        key: "abyss",
        name: "Ocean",
        accent: "#38bdf8",
        dark: true,
        bg: "#061826",
        soft: None,
        card: None,
        line: None,
        ink: None,
        muted: None,
        band: "#0b2236",
        hero: "glow",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Lexend",
        body: "Inter",
        weight: Some(700),
        italic: false,
        radius: Some(10),
        big: false,
    },
    Theme {
        key: "linen",
        name: "Cream + serif",
        accent: "#1f1a16",
        dark: false,
        bg: "#f5efe4",
        soft: Some("#ece3d3"),
        card: Some("#fbf8f2"),
        line: Some("#e2d7c4"),
        ink: Some("#2a2119"),
        muted: Some("#6b5d4f"),
        band: "#2a2119",
        hero: "plain",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Playfair Display",
        body: "Inter",
        weight: Some(600),
        italic: true,
        radius: Some(4),
        big: false,
    },
    Theme {
        key: "sand",
        name: "Sand + brown",
        accent: "#7a4a26",
        dark: false,
        bg: "#efe3cf",
        soft: Some("#e6d6bd"),
        card: Some("#f8f1e5"),
        line: Some("#dccaae"),
        ink: Some("#3b2a1a"),
        muted: Some("#6e5844"),
        band: "#3b2a1a",
        hero: "plain",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Newsreader",
        body: "Inter",
        weight: Some(600),
        italic: true,
        radius: Some(999),
        big: false,
    },
    Theme {
        key: "meadow",
        name: "White + green",
        accent: "#15803d",
        dark: false,
        bg: "#ffffff",
        soft: Some("#f0f7f1"),
        card: None,
        line: Some("#e1ece4"),
        ink: Some("#0f1f15"),
        muted: Some("#4b5b50"),
        band: "#0f2a1a",
        hero: "glow",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Plus Jakarta Sans",
        body: "Inter",
        weight: Some(800),
        italic: false,
        radius: Some(10),
        big: false,
    },
    Theme {
        key: "blush",
        name: "Blush",
        accent: "#e0245e",
        dark: false,
        bg: "#fdf1f2",
        soft: Some("#fbe4e8"),
        card: Some("#ffffff"),
        line: Some("#f3d3da"),
        ink: Some("#3a1520"),
        muted: Some("#7a5560"),
        band: "#3a1520",
        hero: "plain",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Outfit",
        body: "Outfit",
        weight: Some(700),
        italic: false,
        radius: Some(999),
        big: false,
    },
    Theme {
        key: "mint",
        name: "Mint",
        accent: "#0f766e",
        dark: false,
        bg: "#effaf6",
        soft: Some("#ddf3eb"),
        card: Some("#ffffff"),
        line: Some("#cdeadf"),
        ink: Some("#0d2b25"),
        muted: Some("#4a6660"),
        band: "#0d2b25",
        hero: "glow",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Figtree",
        body: "Figtree",
        weight: Some(800),
        italic: false,
        radius: Some(12),
        big: false,
    },
    Theme {
        key: "press",
        name: "Editorial serif",
        accent: "#d92d20",
        dark: false,
        bg: "#fbfaf7",
        soft: Some("#f2efe7"),
        card: Some("#ffffff"),
        line: Some("#e2ddd1"),
        ink: Some("#111111"),
        muted: Some("#4a4a4a"),
        band: "#111111",
        hero: "plain",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Source Serif 4",
        body: "Inter",
        weight: Some(700),
        italic: false,
        radius: Some(2),
        big: false,
    },
    Theme {
        key: "glacier",
        name: "Pale blue",
        accent: "#2457d6",
        dark: false,
        bg: "#eef4ff",
        soft: Some("#e1ebff"),
        card: Some("#ffffff"),
        line: Some("#d3e0fa"),
        ink: Some("#0d1b3a"),
        muted: Some("#4a5878"),
        band: "#0d1b3a",
        hero: "glow",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Manrope",
        body: "Manrope",
        weight: Some(800),
        italic: false,
        radius: Some(10),
        big: false,
    },
    Theme {
        key: "lilac",
        name: "Lilac",
        accent: "#7c3aed",
        dark: false,
        bg: "#f8f5ff",
        soft: Some("#efe9ff"),
        card: Some("#ffffff"),
        line: Some("#e4dcfb"),
        ink: Some("#1d1238"),
        muted: Some("#5b5275"),
        band: "#1d1238",
        hero: "glow",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Urbanist",
        body: "Urbanist",
        weight: Some(800),
        italic: false,
        radius: Some(999),
        big: false,
    },
    Theme {
        key: "tangerine",
        name: "White + orange",
        accent: "#ea580c",
        dark: false,
        bg: "#ffffff",
        soft: Some("#fff4ec"),
        card: None,
        line: Some("#f5e1d3"),
        ink: Some("#1c1410"),
        muted: Some("#5e5049"),
        band: "#1c1410",
        hero: "glow",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Sora",
        body: "Inter",
        weight: Some(700),
        italic: false,
        radius: Some(10),
        big: false,
    },
    Theme {
        key: "sage",
        name: "Sage + serif",
        accent: "#4d6b2f",
        dark: false,
        bg: "#f1f3ea",
        soft: Some("#e5e9da"),
        card: Some("#fafbf6"),
        line: Some("#d9dfc8"),
        ink: Some("#1f2a14"),
        muted: Some("#59634b"),
        band: "#1f2a14",
        hero: "plain",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Fraunces",
        body: "Inter",
        weight: Some(600),
        italic: true,
        radius: Some(999),
        big: false,
    },
    Theme {
        key: "peach",
        name: "Peach + rust",
        accent: "#c2410c",
        dark: false,
        bg: "#fff3ea",
        soft: Some("#ffe6d5"),
        card: Some("#ffffff"),
        line: Some("#f6d6c0"),
        ink: Some("#3a1a0c"),
        muted: Some("#6f4f40"),
        band: "#3a1a0c",
        hero: "plain",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Epilogue",
        body: "Inter",
        weight: Some(800),
        italic: false,
        radius: Some(8),
        big: false,
    },
    Theme {
        key: "mono",
        name: "Black + white",
        accent: "#111111",
        dark: false,
        bg: "#ffffff",
        soft: Some("#f4f4f4"),
        card: None,
        line: Some("#e4e4e4"),
        ink: Some("#111111"),
        muted: Some("#555555"),
        band: "#111111",
        hero: "plain",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Schibsted Grotesk",
        body: "Inter",
        weight: Some(800),
        italic: false,
        radius: Some(0),
        big: true,
    },
    Theme {
        key: "stone",
        name: "Warm gray + amber",
        accent: "#b45309",
        dark: false,
        bg: "#f6f5f3",
        soft: Some("#ecebe7"),
        card: Some("#ffffff"),
        line: Some("#e0ded8"),
        ink: Some("#1c1917"),
        muted: Some("#57534e"),
        band: "#1c1917",
        hero: "grid",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Inter",
        body: "Inter",
        weight: Some(700),
        italic: false,
        radius: Some(6),
        big: false,
    },
    Theme {
        key: "aqua",
        name: "Aqua",
        accent: "#0e7490",
        dark: false,
        bg: "#ecfbfd",
        soft: Some("#d9f4f8"),
        card: Some("#ffffff"),
        line: Some("#c8eaf0"),
        ink: Some("#0b2a33"),
        muted: Some("#4a6a73"),
        band: "#0b2a33",
        hero: "glow",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Lexend",
        body: "Inter",
        weight: Some(700),
        italic: false,
        radius: Some(12),
        big: false,
    },
    Theme {
        key: "butter",
        name: "Butter + green",
        accent: "#166534",
        dark: false,
        bg: "#fffbea",
        soft: Some("#fdf3c4"),
        card: Some("#ffffff"),
        line: Some("#f0e5b0"),
        ink: Some("#1d2410"),
        muted: Some("#5d5a3e"),
        band: "#1d2410",
        hero: "plain",
        hero_color: None,
        hero_ink: None,
        hero_ac: None,
        hero_hl: None,
        head: "Bricolage Grotesque",
        body: "Inter",
        weight: Some(800),
        italic: false,
        radius: Some(999),
        big: false,
    },
    Theme {
        key: "violet",
        name: "Solid purple",
        accent: "#6d28d9",
        dark: false,
        bg: "#ffffff",
        soft: Some("#f5f3ff"),
        card: None,
        line: Some("#e9e3fb"),
        ink: None,
        muted: None,
        band: "#2e1065",
        hero: "solid",
        hero_color: Some("#5b21b6"),
        hero_ink: Some("#ffffff"),
        hero_ac: Some("#facc15"),
        hero_hl: Some("#fde047"),
        head: "Bricolage Grotesque",
        body: "Inter",
        weight: Some(800),
        italic: false,
        radius: Some(10),
        big: false,
    },
    Theme {
        key: "taxi",
        name: "Yellow + black",
        accent: "#111111",
        dark: false,
        bg: "#ffffff",
        soft: Some("#fffbe0"),
        card: None,
        line: Some("#efe8c4"),
        ink: None,
        muted: None,
        band: "#111111",
        hero: "solid",
        hero_color: Some("#ffd400"),
        hero_ink: Some("#111111"),
        hero_ac: Some("#111111"),
        hero_hl: Some("#111111"),
        head: "Archivo",
        body: "Inter",
        weight: Some(800),
        italic: false,
        radius: Some(6),
        big: true,
    },
    Theme {
        key: "signal",
        name: "Red",
        accent: "#d7261e",
        dark: false,
        bg: "#ffffff",
        soft: Some("#fff1ef"),
        card: None,
        line: Some("#f6dcd8"),
        ink: None,
        muted: None,
        band: "#1f0a08",
        hero: "solid",
        hero_color: Some("#d7261e"),
        hero_ink: Some("#ffffff"),
        hero_ac: Some("#ffffff"),
        hero_hl: Some("#ffd9d2"),
        head: "Inter Tight",
        body: "Inter",
        weight: Some(800),
        italic: false,
        radius: Some(8),
        big: false,
    },
    Theme {
        key: "teal",
        name: "Teal",
        accent: "#0f766e",
        dark: false,
        bg: "#ffffff",
        soft: Some("#ecf8f6"),
        card: None,
        line: Some("#d4ece8"),
        ink: None,
        muted: None,
        band: "#062e2a",
        hero: "solid",
        hero_color: Some("#0f6e66"),
        hero_ink: Some("#ffffff"),
        hero_ac: Some("#fde68a"),
        hero_hl: Some("#fde68a"),
        head: "DM Sans",
        body: "DM Sans",
        weight: Some(700),
        italic: false,
        radius: Some(999),
        big: false,
    },
    Theme {
        key: "coral",
        name: "Coral",
        accent: "#d9472f",
        dark: false,
        bg: "#ffffff",
        soft: Some("#fff1ec"),
        card: None,
        line: Some("#f7dcd3"),
        ink: None,
        muted: None,
        band: "#2a1410",
        hero: "solid",
        hero_color: Some("#ff7a5c"),
        hero_ink: Some("#1f1f1f"),
        hero_ac: Some("#1f1f1f"),
        hero_hl: Some("#1f1f1f"),
        head: "Poppins",
        body: "Inter",
        weight: Some(700),
        italic: false,
        radius: Some(999),
        big: false,
    },
    Theme {
        key: "cobalt",
        name: "Cobalt",
        accent: "#1d4ed8",
        dark: false,
        bg: "#ffffff",
        soft: Some("#eef3ff"),
        card: None,
        line: Some("#dbe4fb"),
        ink: None,
        muted: None,
        band: "#0b1b4d",
        hero: "solid",
        hero_color: Some("#1e3fae"),
        hero_ink: Some("#ffffff"),
        hero_ac: Some("#ffffff"),
        hero_hl: Some("#a5c8ff"),
        head: "Plus Jakarta Sans",
        body: "Inter",
        weight: Some(800),
        italic: false,
        radius: Some(8),
        big: false,
    },
    Theme {
        key: "berry",
        name: "Berry",
        accent: "#be185d",
        dark: false,
        bg: "#ffffff",
        soft: Some("#fdf0f6"),
        card: None,
        line: Some("#f6dbe7"),
        ink: None,
        muted: None,
        band: "#3b0a20",
        hero: "solid",
        hero_color: Some("#9d174d"),
        hero_ink: Some("#ffffff"),
        hero_ac: Some("#ffffff"),
        hero_hl: Some("#fbcfe8"),
        head: "Outfit",
        body: "Inter",
        weight: Some(800),
        italic: false,
        radius: Some(999),
        big: false,
    },
];
pub fn theme_of(v: Option<&str>) -> Option<&'static Theme> {
    let k = js_trim(v.unwrap_or("")).to_lowercase();
    if k.is_empty() {
        None
    } else {
        THEMES.iter().find(|t| t.key == k)
    }
}
/// "brand" on the hero's `colors` field: the design's look with the customer's brand color.
pub fn brand_colors(v: Option<&str>) -> bool {
    js_trim(v.unwrap_or("")).to_lowercase() == "brand"
}
/// The two dots a gallery card shows for a theme.
pub fn swatch_of(t: &Theme) -> (&'static str, &'static str) {
    let a = if t.hero == "solid" {
        t.hero_color.unwrap_or("")
    } else if t.dark {
        t.bg
    } else if t.bg == "#ffffff" {
        t.ink.unwrap_or("#111")
    } else {
        t.bg
    };
    (
        a,
        if t.hero == "solid" {
            t.hero_ac.unwrap_or("")
        } else {
            t.accent
        },
    )
}

/// The theme's CSS, scoped to `.lp.t-<key>`; emitted after the look's rules so it wins. `accent` is the page's accent.
pub fn theme_css(th: &Theme, accent: &str, brand: bool) -> String {
    let p = format!(".lp.t-{}", th.key);
    let p = p.as_str();
    let mut out: Vec<String> = vec![];
    let r = th.radius.unwrap_or(10);
    let w = th.weight.unwrap_or(800);
    let nd = ".hero:not(.hdark):not(.hbook)";
    out.push(format!(
        "{p} h1,{p} h2{{font-weight:{w}}}{p} h1{{letter-spacing:{}}}{p} .cta1,{p} .cta2,{p} .navcta,{p} .form button,{p} .hform button{{border-radius:{r}px}}",
        if th.italic { "-.02em" } else { "-.035em" }
    ));
    if th.italic {
        out.push(format!(
            "{p} h1 .hl,{p} h2 em{{font-style:italic;font-weight:{}}}",
            400.max(w as i64 - 200)
        ));
    }
    out.push(format!(
        "{p} .nacc .ngrid b,{p} .nacc .ngrid span,{p} .nacc h2{{color:var(--on)}}"
    ));
    if th.big {
        out.push(format!("{p} {nd}:not(.hctr) h1{{font-size:58px;line-height:1.02}}{p} .hctr h1{{font-size:70px;line-height:1}}"));
    }
    if th.dark {
        let (bg, band) = (th.bg, th.band);
        out.push(format!("{p}{{background:{bg}}}{p} .nav,{p} .fsimple{{background:{bg}}}{p} .nband,{p} .csplit,{p} .ftr:not(.fsimple),{p} .soft,{p} .bg-soft{{background:{band}}}"));
        let hb = if th.hero == "grid" {
            format!(
                "linear-gradient(180deg,transparent,{bg} 92%),linear-gradient(rgb(255 255 255/.05) 1px,transparent 1px) 0 0/44px 44px,linear-gradient(90deg,rgb(255 255 255/.05) 1px,transparent 1px) 0 0/44px 44px,{bg}"
            )
        } else {
            format!(
                "radial-gradient(60% 70% at 80% 0%,{accent}2e,transparent 70%),radial-gradient(45% 55% at 0% 100%,{accent}1a,transparent 70%),{bg}"
            )
        };
        out.push(format!("{p} {nd} .heroBg{{background:{hb}}}"));
        out.push(format!("{p} .hdark,{p} .hdark .heroBg,{p} .hbook{{background:{bg}}}{p} .hbook .heroBg{{background:radial-gradient(60% 80% at 85% 20%,{accent}33,transparent 70%),{bg}}}"));
        out.push(format!("{p} .sline .dot{{box-shadow:0 0 0 8px {bg},0 0 0 9px rgb(255 255 255/.15)}}{p} .tl li:before{{background:{bg}}}"));
        return out.join("\n");
    }
    let bg = th.bg;
    let soft = th
        .soft
        .map_or_else(|| tint(accent, 0.06, None), str::to_string);
    let card = th.card.unwrap_or("#ffffff");
    let line = th
        .line
        .map_or_else(|| tint(accent, 0.14, None), str::to_string);
    let ink = th.ink.unwrap_or("#12121a");
    let muted = th.muted.unwrap_or("#55556a");
    let band = th.band;
    out.push(format!("{p}{{background:{bg};color:{ink}}}{p} .nav,{p} .fsimple{{background:{bg};border-color:{line}}}{p} .soft,{p} .bg-soft{{background:{soft}}}"));
    out.push(format!("{p} .card,{p} .bt,{p} .qc,{p} .mc,{p} .pc,{p} .ib,{p} .vc,{p} .spk,{p} .casep,{p} .qcard{{background:{card};border-color:{line}}}{p} details,{p} td,{p} th,{p} .logos,{p} .ngrid>div,{p} .hctr .eyebrow{{border-color:{line}}}"));
    out.push(format!("{p} {nd} .heroSub,{p} .secSub,{p} .card p,{p} .bt p,{p} .ib p,{p} .vc p,{p} details p,{p} .muted,{p} .arow p,{p} .sline p,{p} .tl p,{p} .mc p,{p} .spk span,{p} {nd} .prep{{color:{muted}}}"));
    out.push(format!(
        "{p} .nband,{p} .csplit,{p} .ftr:not(.fsimple),{p} .hdark,{p} .hdark .heroBg,{p} .hbook{{background:{band}}}{p} .hbook .heroBg{{background:radial-gradient(60% 80% at 85% 20%,{},transparent 70%),{band}}}{p} .navcta{{background:{accent};color:{}!important}}",
        tint(accent, 0.5, Some(band)),
        on_color(accent)
    ));
    if th.hero == "solid" {
        let hc = if brand {
            accent.to_string()
        } else {
            th.hero_color.unwrap_or("").to_string()
        };
        let hink = if brand {
            on_color(&hc)
        } else {
            th.hero_ink.unwrap_or("").to_string()
        };
        let light = hink != "#12121a" && contrast(&hink, "#ffffff") < 1.5;
        let hac = if brand {
            (if light { "#ffffff" } else { "#12121a" }).to_string()
        } else {
            th.hero_ac.unwrap_or("").to_string()
        };
        let hon = if brand && light {
            readable_on_white(&hc)
        } else {
            on_color(&hac)
        };
        let hhl = if brand {
            hink.clone()
        } else {
            th.hero_hl.unwrap_or("").to_string()
        };
        let l = |a: &'static str, b: &'static str| if light { a } else { b };
        out.push(format!(
            "{p} {nd}{{background:{hc};color:{hink};--ac:{hac};--on:{hon};--act:{hhl};--acs:{}}}{p} {nd} .heroBg{{background:radial-gradient(55% 80% at 90% 0%,rgb(255 255 255/{}),transparent 70%),{hc}}}",
            l("rgb(255 255 255/.16)", "rgb(0 0 0/.08)"),
            l(".14", ".28")
        ));
        out.push(format!(
            "{p} {nd} h1,{p} {nd} .eyebrow{{color:{hink}}}{p} {nd} h1 .hl{{color:{hhl}}}{p} {nd} .heroSub,{p} {nd} .prep,{p} {nd} .tk li{{color:{hink};opacity:.86}}{p} {nd} .cta2{{background:transparent;border-color:{};color:{hink}}}",
            l("rgb(255 255 255/.4)", "rgb(0 0 0/.3)")
        ));
        out.push(format!(
            "{p} {nd} .hctr .eyebrow,{p} .hctr .eyebrow{{background:{};border-color:{};box-shadow:none}}{p} {nd} .hstats{{background:{};border-color:{}}}{p} {nd} .hstats>div{{border-color:{}}}{p} {nd} .hstats b{{color:{hhl}}}{p} {nd} .hstats span{{color:{hink};opacity:.8}}",
            l("rgb(255 255 255/.12)", "rgb(0 0 0/.06)"),
            l("rgb(255 255 255/.25)", "rgb(0 0 0/.15)"),
            l("rgb(255 255 255/.1)", "rgb(255 255 255/.5)"),
            l("rgb(255 255 255/.2)", "rgb(0 0 0/.12)"),
            l("rgb(255 255 255/.2)", "rgb(0 0 0/.12)")
        ));
        out.push(format!(
            "{p} {nd} .hwall .wm{{background:{};border-color:{};color:{hink}}}{p} {nd} .wm{{color:{hink};opacity:.85}}{p} {nd} .tk li:before{{background:{};color:{hink}}}",
            l("rgb(255 255 255/.1)", "rgb(255 255 255/.45)"),
            l("rgb(255 255 255/.18)", "rgb(0 0 0/.1)"),
            l("rgb(255 255 255/.18)", "rgb(0 0 0/.1)")
        ));
        out.push(tpl(
            X_106,
            &[
                ("P", p),
                ("hc", &hc),
                ("hink", &hink),
                ("hac", &hac),
                ("hon", &hon),
                ("0", l("rgb(255 255 255/.14)", "rgb(0 0 0/.07)")),
                ("1", l("rgb(255 255 255/.5)", "transparent")),
            ],
        ));
    } else {
        let hero = if th.hero == "plain" {
            bg.to_string()
        } else if th.hero == "grid" {
            format!(
                "linear-gradient(180deg,transparent,{bg} 92%),linear-gradient({line} 1px,transparent 1px) 0 0/44px 44px,linear-gradient(90deg,{line} 1px,transparent 1px) 0 0/44px 44px,{bg}"
            )
        } else {
            format!(
                "radial-gradient(55% 70% at 88% 8%,{},transparent 70%),radial-gradient(40% 50% at 5% 95%,{},transparent 70%),{bg}",
                tint(accent, 0.16, Some(bg)),
                tint(accent, 0.08, Some(bg))
            )
        };
        out.push(format!("{p} {nd} .heroBg{{background:{hero}}}"));
    }
    out.join("\n")
}
/// On phones the big-type headline comes back to the phone size.
pub fn theme_phone_css(th: &Theme) -> String {
    if th.big {
        format!(
            ".lp.t-{} .hero h1{{font-size:34px;line-height:1.05}}",
            th.key
        )
    } else {
        String::new()
    }
}

pub(crate) const X_106: &str = r#"⟦P⟧ .nav{background:⟦hc⟧;border-color:transparent;color:⟦hink⟧}⟦P⟧ .nav .navcta{background:⟦hac⟧;color:⟦hon⟧!important}⟦P⟧ .nav .pills{background:⟦0⟧}⟦P⟧ .nav .pills a{color:⟦hink⟧}⟦P⟧ .nav .bmark{box-shadow:0 0 0 2px ⟦1⟧}⟦P⟧ .nav .brand{color:⟦hink⟧}"#;
