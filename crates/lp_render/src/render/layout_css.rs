//! The layouts' CSS, cut down to the rules a page's layouts use (Node `lib/lp-render/layout-css.ts`).

use super::helpers::{tint, tpl};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

const APP: [&str; 16] = [
    "app", "abar", "url", "abody", "aside", "am", "an", "amain", "ahd", "avs", "akpi", "achart",
    "ax", "arows", "ar", "dk",
];
/// The classes each layout's HTML uses that only layouts style.
pub static LAYOUT_CLASSES: LazyLock<Vec<(&'static str, Vec<&'static str>)>> = LazyLock::new(|| {
    let with_app = |a: &[&'static str], b: &[&'static str]| -> Vec<&'static str> {
        a.iter()
            .copied()
            .chain(APP)
            .chain(b.iter().copied())
            .collect()
    };
    let v = |a: &[&'static str]| a.to_vec();
    vec![
        ("nav:links", v(&["nlinks"])),
        ("nav:notice", v(&["ntc"])),
        (
            "hero:center",
            with_app(&["hctr", "hw", "hshot"], &["fc", "f1", "f2"]),
        ),
        ("hero:form", v(&["hform"])),
        ("hero:logos", v(&["hctr", "hw", "hwall"])),
        (
            "hero:dark",
            with_app(&["hdark", "glowbox", "g1", "g2", "grid"], &[]),
        ),
        ("hero:picture", v(&["hpic", "art", "pchip", "c1", "c2"])),
        (
            "hero:video",
            with_app(
                &[
                    "hctr", "hw", "vframe", "vpost", "vshade", "play", "vgen", "vt", "vb",
                ],
                &[],
            ),
        ),
        (
            "hero:cobrand",
            with_app(
                &["hctr", "hw", "hco", "lock", "lt", "x", "g1", "g2", "hshot"],
                &[],
            ),
        ),
        ("hero:stats", v(&["hctr", "hw", "hstats"])),
        ("hero:ebook", v(&["hbook", "book", "bk", "mk2", "bn", "g1"])),
        ("logos:grid", v(&["lgrid"])),
        ("logos:marquee", v(&["mq", "mqr"])),
        ("logos:quote", v(&["lq", "lgrid", "g3", "who"])),
        ("case:stats", v(&["case2", "srow", "two", "qcard", "who"])),
        ("case:quote", v(&["case2", "cq", "cqn", "who"])),
        (
            "case:beforeafter",
            v(&["case2", "ba", "bef", "aft", "tag", "chips", "qline"]),
        ),
        (
            "case:three",
            v(&["case2", "three", "mc", "co", "mcp", "mcph"]),
        ),
        (
            "benefits:rows",
            v(&[
                "alt", "arow", "apic", "aph", "ibl", "mck", "mkh", "bars", "mkr", "ring",
            ]),
        ),
        (
            "benefits:bento",
            v(&[
                "bento", "bt", "bbig", "ibi", "ibl", "mck", "mkh", "bars", "mkr", "ring", "mvt",
                "mva", "mvb", "mvs", "mvl",
            ]),
        ),
        ("benefits:icons", v(&["ibg", "ib", "ibi", "ibl"])),
        (
            "benefits:visual",
            v(&[
                "vcg", "vc", "vz", "vzp", "vct", "ibi", "ibl", "mck", "mkh", "bars", "mkr", "ring",
                "mvt", "mva", "mvb", "mvs", "mvl",
            ]),
        ),
        ("speakers:photos", v(&["spg", "spk", "spi", "spm"])),
        ("benefits:checklist", v(&["ck2", "tkb"])),
        ("steps:line", v(&["sline", "dot"])),
        ("steps:timeline", v(&["tl2", "tl"])),
        ("steps:panel", v(&["spanel"])),
        ("quote:cards", v(&["qcards", "qc"])),
        ("quote:wall", v(&["qwall", "qc"])),
        ("quote:split", v(&["qsplit", "por", "qm", "by", "nof"])),
        ("numbers:band", v(&["ngrid", "nband"])),
        ("numbers:accent", v(&["ngrid", "nacc"])),
        ("numbers:split", v(&["ngrid", "nsplit"])),
        ("asset:cover", v(&["acov", "tall"])),
        ("asset:card", v(&["acard", "al", "fcard"])),
        ("asset:inline", v(&["ainl", "mini", "at"])),
        ("faq:side", v(&["fside"])),
        ("faq:grid", v(&["fgrid"])),
        ("compare:columns", v(&["vs", "old", "new", "vh"])),
        ("compare:highlight", v(&["hlt"])),
        ("cta:card", v(&["ccard", "r1", "r2"])),
        ("cta:split", v(&["csplit"])),
        ("cta:form", v(&["cform", "cf"])),
        ("problem:split", v(&["psplit"])),
        ("problem:callout", v(&["pcall", "pi"])),
        ("form:band", v(&["L-band", "fcard"])),
        (
            "footer:columns",
            v(&["ftr", "fcols", "fbrand", "ftag", "fh", "flegal", "fsoc"]),
        ),
        (
            "footer:simple",
            v(&["ftr", "fsimple", "frow", "fl", "flegal", "fsoc"]),
        ),
        (
            "footer:cta",
            v(&[
                "ftr", "fcta", "fbig", "fbt", "fcols", "fbrand", "ftag", "fh", "flegal", "fsoc",
            ]),
        ),
        (
            "pricing:cards",
            v(&["prc", "pcs", "pc", "hot", "pop", "pp", "pnote"]),
        ),
        (
            "pricing:dark",
            v(&["prc", "prdk", "pcs", "pc", "hot", "pop", "pp", "pnote"]),
        ),
        (
            "video:wide",
            v(&[
                "vwide", "vframe", "vshade", "play", "vgen", "vt", "vb", "vlen",
            ]),
        ),
        (
            "video:split",
            v(&[
                "vsplit", "vframe", "vshade", "play", "vgen", "vt", "vb", "vlen",
            ]),
        ),
    ]
});
static OWNED: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    LAYOUT_CLASSES
        .iter()
        .flat_map(|(_, v)| v.iter().copied())
        .collect()
});
static CLASS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\.([A-Za-z][A-Za-z0-9_-]*)").expect("re"));

#[derive(Clone)]
struct Sel {
    sel: String,
    owned: Vec<String>,
}
#[derive(Clone)]
struct Rule {
    sels: Vec<Sel>,
    body: String,
}
fn parse_rules(css: &str) -> Vec<Rule> {
    let mut out = vec![];
    let mut i = 0usize;
    while i < css.len() {
        let Some(open) = css[i..].find('{').map(|x| x + i) else {
            break;
        };
        let close = css[open..].find('}').map_or(css.len(), |x| x + open);
        let sel = css[i..open].trim();
        let body = &css[open + 1..close];
        if !sel.is_empty() {
            out.push(Rule {
                body: body.to_string(),
                sels: sel
                    .split(',')
                    .map(|x| Sel {
                        sel: x.trim().to_string(),
                        owned: CLASS_RE
                            .captures_iter(x)
                            .map(|m| m[1].to_string())
                            .filter(|k| OWNED.contains(k.as_str()))
                            .collect(),
                    })
                    .collect(),
            });
        }
        i = close + 1;
    }
    out
}
struct Parsed {
    desk: Vec<Rule>,
    phone: Vec<Rule>,
    tab: Vec<Rule>,
}
static CACHE: LazyLock<Mutex<HashMap<String, std::sync::Arc<Parsed>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// The layout rules for `layouts` ("kind:layout" keys; `None` = all, for the editor).
pub fn pick_layout_css(accent: &str, head: &str, layouts: Option<&[String]>) -> String {
    let key = format!("{accent}|{head}");
    let cached = CACHE.lock().ok().and_then(|m| m.get(&key).cloned());
    let r = match cached {
        Some(r) => r,
        None => {
            let all = layout_css(accent, head);
            let at = all.find("@container").unwrap_or(all.len());
            let ph_start = all[at..].find('{').map_or(all.len(), |x| x + at + 1);
            let ph_end = all.rfind('}').unwrap_or(all.len()).max(ph_start);
            let p = std::sync::Arc::new(Parsed {
                desk: parse_rules(&all[..at]),
                phone: parse_rules(&all[ph_start..ph_end]),
                tab: parse_rules(TABLET),
            });
            if let Ok(mut m) = CACHE.lock() {
                if m.len() > 50 {
                    m.clear();
                }
                m.insert(key, p.clone());
            }
            p
        }
    };
    let used: HashSet<&str> = match layouts {
        None => OWNED.clone(),
        Some(ks) => ks
            .iter()
            .flat_map(|k| {
                LAYOUT_CLASSES
                    .iter()
                    .find(|(n, _)| n == k)
                    .map(|(_, v)| v.clone())
                    .unwrap_or_default()
            })
            .collect(),
    };
    if layouts.is_some() && used.is_empty() {
        return String::new();
    }
    let emit = |rules: &[Rule]| -> String {
        rules
            .iter()
            .map(|x| {
                let sels: Vec<&str> = x
                    .sels
                    .iter()
                    .filter(|s| s.owned.iter().all(|k| used.contains(k.as_str())))
                    .map(|s| s.sel.as_str())
                    .collect();
                if sels.is_empty() {
                    String::new()
                } else {
                    format!("{}{{{}}}", sels.join(","), x.body)
                }
            })
            .collect()
    };
    let ph = emit(&r.phone);
    let tb = emit(&r.tab);
    format!(
        "{}{}{}",
        emit(&r.desk),
        if tb.is_empty() {
            String::new()
        } else {
            format!("\n@container lp (min-width:721px) and (max-width:1000px){{{tb}}}")
        },
        if ph.is_empty() {
            String::new()
        } else {
            format!("\n@container lp (max-width:720px){{{ph}}}")
        }
    )
}
fn layout_css(accent: &str, head: &str) -> String {
    let dk = "#0b0c18";
    let t = |k: f64, to: Option<&str>| tint(accent, k, to);
    let n: Vec<String> = vec![
        t(0.25, None),
        t(0.14, None),
        t(0.16, None),
        t(0.06, None),
        t(0.7, Some("#22d3ee")),
        t(0.16, None),
        t(0.05, None),
        t(0.22, None),
        t(0.08, None),
        t(0.5, Some(dk)),
        t(0.45, Some(dk)),
        t(0.7, Some("#ffffff")),
        t(0.6, Some("#000000")),
        t(0.07, None),
        t(0.07, None),
        t(0.08, None),
        t(0.35, None),
        t(0.14, None),
        t(0.04, None),
        t(0.12, None),
        t(0.03, None),
        t(0.4, None),
        t(0.25, None),
        t(0.25, None),
        t(0.07, None),
        t(0.75, None),
        t(0.07, None),
        t(0.14, None),
        t(0.04, None),
        t(0.13, None),
        t(0.03, None),
        t(0.3, None),
    ];
    let idx: Vec<String> = (0..n.len()).map(|i| i.to_string()).collect();
    let t60 = t(0.55, None);
    let glow = t(0.9, Some("#ffffff"));
    let mut args: Vec<(&str, &str)> = vec![
        ("head", head),
        ("glow", &glow),
        ("dk", dk),
        ("accent", accent),
        ("t60", &t60),
    ];
    for (i, v) in n.iter().enumerate() {
        args.push((&idx[i], v));
    }
    tpl(X_55, &args)
}

const TABLET: &str = r#".lp .bento{grid-template-columns:repeat(2,minmax(0,1fr))}.lp .bt.bbig{grid-column:span 2;grid-row:auto}.lp .bento.n4 .bt:last-child{grid-column:span 2}
.lp .hctr h1{font-size:48px}.lp .glowbox .aside{display:none}.lp .glowbox .abody{grid-template-columns:minmax(0,1fr)}.lp .ngrid{grid-template-columns:repeat(2,minmax(0,1fr));row-gap:18px}.lp .ngrid>div:nth-child(3){border-left:0}
.lp .acard,.lp .cq,.lp .ainl{grid-template-columns:minmax(0,1fr)}.lp .qcards,.lp .three,.lp .ibg,.lp .vcg{grid-template-columns:repeat(2,minmax(0,1fr))}.lp .spg.n4{grid-template-columns:repeat(2,minmax(0,1fr))}.lp .fc{display:none}.lp .hd h2{font-size:34px}"#;

pub(crate) const X_55: &str = r#".lp .wm2{color:#62627a;gap:8px;text-transform:none;letter-spacing:0;font-weight:700}.lp .wm2 .gl{flex:none;opacity:.9}.lp .stars{color:#f5a524;letter-spacing:2px;font-size:14px}
.lp .hctr .eyebrow{display:inline-flex;align-items:center;gap:8px;background:#fff;border:1px solid ⟦0⟧;border-radius:999px;padding:6px 14px 6px 10px;letter-spacing:.04em;font-size:12px;box-shadow:0 4px 14px rgb(20 20 40/.06);margin-bottom:18px}.lp .hctr .eyebrow:before{content:"";width:8px;height:8px;border-radius:50%;background:var(--ac);box-shadow:0 0 0 4px var(--acs)}
.lp .app{background:#fff;border-radius:16px;box-shadow:0 50px 100px -20px rgb(20 20 50/.25),0 0 0 1px rgb(0 0 0/.06);overflow:hidden;text-align:left;color:#12121a;font-size:12px}
.lp .abar{display:flex;align-items:center;gap:12px;padding:10px 14px;background:#f7f7fa;border-bottom:1px solid #ececf2}.lp .abar .dot3 i{width:9px;height:9px;border-radius:50%;display:inline-block;margin-right:5px;background:#e2e2ea}.lp .abar .dot3 i:first-child{background:#ff6159}.lp .abar .dot3 i:nth-child(2){background:#ffbd2e}.lp .abar .dot3 i:nth-child(3){background:#28c941}
.lp .abar .url{flex:1;max-width:280px;margin:0 auto;background:#fff;border-radius:7px;padding:3px 10px;color:#6e6e82;font-size:11px;text-align:center;box-shadow:inset 0 0 0 1px #ececf2}
.lp .abody{display:grid;grid-template-columns:150px minmax(0,1fr)}.lp .aside{border-right:1px solid #f0f0f4;padding:14px 10px;display:grid;gap:4px;align-content:start;background:#fbfbfd}
.lp .am{width:28px;height:28px;border-radius:8px;background:var(--ac);color:var(--on);font-weight:800;display:grid;place-items:center;margin:0 0 10px 6px}.lp .an{display:flex;gap:8px;align-items:center;padding:6px 8px;border-radius:7px;color:#55556a;font-weight:500}.lp .an i{width:12px;height:12px;border-radius:4px;background:#dcdce6}.lp .an.on{background:var(--acs);color:var(--act);font-weight:700}.lp .an.on i{background:var(--ac)}
.lp .amain{padding:16px;display:grid;gap:12px;min-width:0}.lp .ahd{display:flex;justify-content:space-between;align-items:center}.lp .ahd b{font-size:15px}.lp .avs{display:flex}.lp .avs i{width:24px;height:24px;border-radius:50%;color:#fff;font-style:normal;font-size:10px;font-weight:700;display:grid;place-items:center;margin-left:-6px;box-shadow:0 0 0 2px #fff}
.lp .akpi{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:10px}.lp .akpi>div{border:1px solid #efeff4;border-radius:12px;padding:10px 12px;display:grid;gap:2px}.lp .akpi span{color:#6a6a7a;font-size:11px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .akpi b{font-size:22px;letter-spacing:-.02em;font-family:'⟦head⟧',Inter,sans-serif}.lp .akpi em{font-style:normal;color:#13795b;font-size:11px;font-weight:700}
.lp .achart{border:1px solid #efeff4;border-radius:12px;padding:12px 12px 6px;color:#12121a}.lp .achart svg{width:100%;height:92px;display:block}.lp .ax{display:flex;justify-content:space-between;color:#6e6e82;font-size:10px;padding-top:4px}
.lp .arows{display:grid;gap:6px}.lp .ar{display:grid;grid-template-columns:26px minmax(0,1fr) auto;gap:10px;align-items:center;padding:7px 8px;border-radius:9px;border:1px solid #f1f1f5}.lp .ar>i{width:26px;height:26px;border-radius:50%;color:#fff;font-style:normal;font-weight:700;display:grid;place-items:center;font-size:11px}.lp .ar>span:not(.flag){display:grid;min-width:0}.lp .ar b{font-size:12px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .ar em{font-style:normal;color:#6e6e82;font-size:11px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.lp .app.dk{background:#12131f;color:#e8e8f0;box-shadow:0 0 0 1px rgb(255 255 255/.10),0 50px 100px -10px rgb(0 0 0/.6)}.lp .dk .abar{background:#191a28;border-color:#262738}.lp .dk .abar .url{background:#12131f;box-shadow:inset 0 0 0 1px #262738;color:#8a8ba6}.lp .dk .aside{background:#151624;border-color:#232436}.lp .dk .an{color:#a9aac0}.lp .dk .an i{background:#2a2b3e}.lp .dk .an.on{background:rgb(255 255 255/.07);color:#fff}
.lp .dk .akpi>div,.lp .dk .achart,.lp .dk .ar{border-color:#262738;background:#161726}.lp .dk .akpi span,.lp .dk .ar em{color:#8a8ba6}.lp .dk .akpi em{color:#34d399}.lp .dk .achart{color:#fff}.lp .dk .ax,.lp .dk .abar .url{color:#a3a4ba}.lp .dk .avs i{box-shadow:0 0 0 2px #12131f}
.lp .hshot{position:relative}.lp .fc{position:absolute;background:#fff;border-radius:14px;padding:12px 16px;box-shadow:0 24px 50px rgb(20 20 50/.18),0 0 0 1px rgb(0 0 0/.04);display:grid;gap:2px;text-align:left}.lp .fc b{font-family:'⟦head⟧',Inter,sans-serif;font-size:22px;color:var(--act);letter-spacing:-.02em}.lp .fc span{font-size:12px;color:#55556a}
.lp .fc.f1{left:-34px;top:38%}.lp .fc.f2{right:-30px;bottom:14%;grid-template-columns:22px auto;gap:10px;align-items:center}.lp .fc.f2 b{font-size:13px;color:#12121a;display:block}.lp .fc.f2 em{font-style:normal;font-size:11px;color:#13795b;font-weight:700}.lp .fc.f2 em.t-risk{color:#c2342b}.lp .fc.f2 em.t-warn{color:#9a6400}
.lp .hdark .grid{position:absolute;inset:0;background-image:linear-gradient(rgb(255 255 255/.05) 1px,transparent 1px),linear-gradient(90deg,rgb(255 255 255/.05) 1px,transparent 1px);background-size:44px 44px;mask-image:radial-gradient(70% 70% at 50% 40%,#000,transparent);-webkit-mask-image:radial-gradient(70% 70% at 50% 40%,#000,transparent)}
.lp .hd{margin-bottom:34px}.lp .hd h2,.lp .ck2 h2,.lp .tl2 h2,.lp .fside h2,.lp .nsplit h2,.lp .psplit h2{font-size:40px;line-height:1.08;letter-spacing:-.025em}.lp .hd .lbl{margin-bottom:10px}
.lp section[class*=" L-"].sec>.in,.lp .prc>.in,.lp .sec[data-kind="video"]>.in{padding-top:88px;padding-bottom:88px}
.lp .hform .form label{font-size:11px;font-weight:700;letter-spacing:.06em;text-transform:uppercase;color:#6a6a7a}.lp .hform .form input,.lp .hform .form select,.lp .fcard .form input,.lp .fcard .form select{background:#f5f5f8;border-color:#ececf2;height:44px;font-size:14px;border-radius:10px}
.lp .hform .form .cta1,.lp .fcard .form .cta1{height:50px;font-size:15px;border-radius:12px;margin-top:6px}.lp .hform .form .cta1:after,.lp .fcard .form .cta1:after{content:" →"}.lp .hform .form .nt,.lp .fcard .form .nt{text-align:center}.lp .hform .form b,.lp .fcard .form b{font-size:20px}.lp .hd.ctr{text-align:center}.lp .hd.ctr .secSub{margin-left:auto;margin-right:auto}.lp .hd h2{margin-bottom:10px}
.lp .yn{width:22px;height:22px;border-radius:50%;display:inline-grid;place-items:center;flex:none}.lp .yn.y{background:var(--acs);color:var(--act)}.lp .yn.n{background:#f1f1f5;color:#6e6e82}.lp .yn.w{background:#fff4d6}
.lp .ntc{background:#12121a;color:#fff;text-align:center;font-size:13px;padding:8px 16px;display:flex;gap:10px;justify-content:center;flex-wrap:wrap}.lp .ntc a{font-weight:700;color:⟦glow⟧}
.lp .nlinks{display:flex;gap:22px;margin-left:28px;font-size:14px;color:#45455a}.lp .nlinks a:hover{color:#12121a}
.lp .hero.hctr .in{grid-template-columns:minmax(0,1fr);justify-items:center;text-align:center;padding-top:72px;padding-bottom:64px;gap:44px}
.lp .hctr .hw{max-width:860px;display:flex;flex-direction:column;align-items:center}.lp .hctr h1{font-size:62px;line-height:1.04;max-width:17ch}.lp .hctr .heroSub{font-size:19px;max-width:56ch;margin-left:auto;margin-right:auto}.lp .hctr .ctas{justify-content:center}
.lp .hctr .heroBg{background:radial-gradient(80% 60% at 50% 0%,⟦1⟧ 0%,#fff 70%)}
.lp .hero:has(.hform) .heroBg{background:radial-gradient(60% 80% at 85% 20%,⟦2⟧ 0%,transparent 60%),linear-gradient(180deg,⟦3⟧,#fff)}.lp .hero:has(.hform) .in{padding-top:72px;padding-bottom:72px}.lp .hero:has(.hform) h1{font-size:52px}
.lp .pshot{color:#12121a;text-align:left}.lp .hshot{width:100%;max-width:920px}.lp .hshot .pshot{box-shadow:0 40px 80px rgb(20 20 40/.16),0 0 0 1px rgb(0 0 0/.05)}.lp .hshot .kpi b{font-size:26px}.lp .hshot .rw{padding:11px 14px}
.lp .hform{background:#fff;border-radius:18px;padding:8px;box-shadow:0 30px 60px rgb(20 20 40/.14),0 0 0 1px rgb(0 0 0/.05)}.lp .hform .form{background:#fff;padding:18px 18px 16px;gap:10px}.lp .hform .form b{font-size:18px;letter-spacing:-.01em;margin-bottom:2px}
.lp .hero .tk{margin:4px 0 18px}
.lp .hwall{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:12px;width:100%;max-width:900px}.lp .hwall .wm{justify-content:center;background:#fff;border:1px solid #ececf2;border-radius:12px;height:68px;color:#6a6a7a;font-size:17px}
.lp .nav:has(+ main>.hero.hdark:first-child),.lp .nav:has(+ main>.hero.hbook:first-child){background:⟦dk⟧;border-color:rgb(255 255 255/.08);color:#fff}.lp .nav:has(+ main>.hero.hdark:first-child) .navcta,.lp .nav:has(+ main>.hero.hbook:first-child) .navcta{background:#fff;color:#12121a!important}.lp .nav:has(+ main>.hero.hdark:first-child) .pills,.lp .nav:has(+ main>.hero.hbook:first-child) .pills{background:rgb(255 255 255/.08)}.lp .nav:has(+ main>.hero.hdark:first-child) .pills a,.lp .nav:has(+ main>.hero.hbook:first-child) .pills a{color:#c4c5d6}.lp .nav:has(+ main>.hero.hdark:first-child) .nlinks,.lp .nav:has(+ main>.hero.hbook:first-child) .nlinks{color:#c4c5d6}.lp .nav:has(+ main>.hero.hdark:first-child) .pills a:first-child,.lp .nav:has(+ main>.hero.hbook:first-child) .pills a:first-child{background:rgb(255 255 255/.14);color:#fff;box-shadow:none}
.lp .hdark{background:⟦dk⟧;color:#fff}.lp .hdark .heroBg{background:⟦dk⟧;overflow:hidden}.lp .heroBg .g1,.lp .heroBg .g2{position:absolute;border-radius:50%;filter:blur(70px)}
.lp .hdark .g1{width:620px;height:620px;right:-120px;top:-260px;background:⟦accent⟧;opacity:.55}.lp .hdark .g2{width:460px;height:460px;left:-160px;bottom:-280px;background:⟦4⟧;opacity:.35}
.lp .hdark h1 .hl{color:⟦t60⟧}.lp .hdark .eyebrow{color:⟦t60⟧}.lp .hdark .heroSub{color:#b8b9cc}.lp .hdark .prep{color:#a3a4ba}.lp .hdark .cta2{background:transparent;border-color:rgb(255 255 255/.28);color:#fff}
.lp .hdark .in{padding-top:72px;padding-bottom:72px}.lp .glowbox{position:relative}.lp .glowbox .pshot{box-shadow:0 0 0 1px rgb(255 255 255/.12),0 40px 90px rgb(0 0 0/.5)}
.lp .hpic{position:relative;border-radius:22px;overflow:visible;min-height:360px}.lp .hpic>img{width:100%;height:400px;object-fit:cover;border-radius:22px;display:block}
.lp .hpic .art{height:380px;border-radius:22px;background:linear-gradient(160deg,⟦5⟧,⟦6⟧);overflow:hidden;position:relative}.lp .hpic .art .illo{position:absolute;inset:auto 0 0 0;width:100%;height:88%}
.lp .pchip{position:absolute;background:#fff;border-radius:14px;padding:12px 16px;box-shadow:0 18px 40px rgb(20 20 40/.16);display:grid;gap:2px;min-width:150px}.lp .pchip b{font-size:24px;letter-spacing:-.02em;color:var(--act);font-family:'⟦head⟧',Inter,sans-serif}.lp .pchip span{font-size:12px;color:#55556a}
.lp .pchip.c1{left:-26px;bottom:34px}.lp .pchip.c2{right:-18px;top:30px}
.lp .vframe{position:relative;display:block;width:100%;max-width:940px;aspect-ratio:16/9;border-radius:20px;overflow:hidden;box-shadow:0 40px 80px rgb(20 20 40/.2);background:⟦dk⟧}
.lp .vframe>img{width:100%;height:100%;object-fit:cover;display:block}.lp .vpost{position:absolute;inset:0;padding:7% 9%;background:linear-gradient(160deg,⟦7⟧,⟦8⟧)}.lp .vpost .pshot{transform:scale(1.02);transform-origin:top center}
.lp .vshade{position:absolute;inset:0;background:linear-gradient(180deg,rgb(10 10 20/.05),rgb(10 10 20/.35))}
.lp .play{position:absolute;left:50%;top:50%;width:84px;height:84px;margin:-42px 0 0 -42px;border-radius:50%;background:#fff;color:var(--act);display:grid;place-items:center;box-shadow:0 12px 40px rgb(0 0 0/.3),0 0 0 10px rgb(255 255 255/.25)}.lp .play svg{margin-left:4px}
.lp .vlen{position:absolute;right:14px;bottom:14px;background:rgb(0 0 0/.65);color:#fff;font-size:12px;font-weight:700;border-radius:6px;padding:3px 8px}
.lp .vgen{position:absolute;inset:0;background:radial-gradient(70% 90% at 80% 10%,⟦accent⟧ 0%,⟦9⟧ 45%,⟦dk⟧ 100%);display:flex;flex-direction:column;justify-content:flex-end;padding:7%;color:#fff;gap:10px}
.lp .vgen .brand{color:#fff}.lp .vgen .vt{font-family:'⟦head⟧',Inter,sans-serif;font-weight:800;font-size:30px;letter-spacing:-.02em;line-height:1.1;max-width:22ch}
.lp .hco .g1{width:520px;height:520px;left:8%;top:-300px;background:⟦accent⟧;opacity:.18}.lp .hco .g2{width:520px;height:520px;right:8%;top:-300px;opacity:.14}.lp .hco .heroBg{background:#fff}
.lp .lock{display:flex;align-items:center;gap:18px;margin-bottom:26px}.lp .lock .lt{display:flex;flex-direction:column;align-items:center;gap:8px;font-weight:700;font-size:14px;color:#33334a}
.lp .lock .lt i,.lp .lock .lt img{width:76px;height:76px;border-radius:20px;display:grid;place-items:center;color:#fff;font-style:normal;font-weight:800;font-size:30px;box-shadow:0 14px 34px rgb(20 20 40/.16);object-fit:contain;background:#fff}
.lp .lock .x{font-size:30px;color:#b0b0bf;font-weight:300;margin-top:-26px}
.lp .hstats{display:grid;grid-template-columns:repeat(auto-fit,minmax(0,1fr));grid-auto-flow:column;width:100%;max-width:980px;background:#fff;border-radius:18px;box-shadow:0 24px 60px rgb(20 20 40/.10),0 0 0 1px rgb(0 0 0/.05)}
.lp .hstats>div{padding:26px 22px;display:grid;gap:4px;border-left:1px solid #efeff4}.lp .hstats>div:first-child{border-left:0}.lp .hstats b{font-family:'⟦head⟧',Inter,sans-serif;font-size:42px;letter-spacing:-.03em;line-height:1;color:var(--act)}.lp .hstats span{font-size:14px;color:#55556a}
.lp .hbook{background:⟦dk⟧;color:#fff}.lp .hbook .heroBg{background:linear-gradient(120deg,⟦dk⟧ 0%,⟦10⟧ 100%)}.lp .hbook .g1{width:560px;height:560px;right:-60px;top:-120px;background:⟦accent⟧;opacity:.45}
.lp .hbook h1 .hl,.lp .hbook .eyebrow{color:⟦t60⟧}.lp .hbook .heroSub{color:#c3c4d6}.lp .hbook .prep{color:#a3a4ba}.lp .hbook .cta2{background:transparent;border-color:rgb(255 255 255/.3);color:#fff}.lp .hbook .in{padding-top:64px;padding-bottom:64px;grid-template-columns:minmax(0,1fr) minmax(0,440px)}
.lp .book{perspective:1400px;display:flex;justify-content:center;padding:10px 0}.lp .bk{position:relative;width:290px;height:390px;border-radius:4px 14px 14px 4px;padding:30px 26px;display:flex;flex-direction:column;gap:12px;overflow:hidden;color:#fff;background:linear-gradient(155deg,⟦11⟧ 0%,⟦accent⟧ 45%,⟦12⟧ 100%);transform:rotateY(-24deg) rotateX(6deg);box-shadow:-2px 0 0 rgb(255 255 255/.25) inset,10px 0 0 #e9e9f1,11px 1px 0 #cfcfd9,20px 30px 60px rgb(0 0 0/.45)}
.lp .bk:before{content:"";position:absolute;left:0;top:0;bottom:0;width:14px;background:linear-gradient(90deg,rgb(0 0 0/.28),rgb(0 0 0/0))}
.lp .bk .ed{font-size:11px;font-weight:800;letter-spacing:.1em;text-transform:uppercase;opacity:.9}.lp .bk b{font-family:'⟦head⟧',Inter,sans-serif;font-size:30px;line-height:1.05;letter-spacing:-.02em}.lp .bk .meta{font-size:12px;opacity:.85;margin-top:auto}.lp .bk .bn{font-weight:800;font-size:13px;opacity:.95}
.lp .bk .mk{position:absolute;right:-60px;bottom:40px;width:200px;height:200px;border-radius:50%;border:26px solid rgb(255 255 255/.12)}.lp .bk .mk2{position:absolute;right:30px;top:120px;width:70px;height:70px;border-radius:50%;background:rgb(255 255 255/.14)}
.lp .lgrid{display:grid;grid-template-columns:repeat(var(--n,4),minmax(0,1fr));gap:12px}.lp .lgrid .wm{justify-content:center;border:1px solid #ececf2;border-radius:12px;height:76px;background:#fff;font-size:16px;padding:0 10px;text-align:center;overflow:hidden}.lp .cover>*:not(.mk){position:relative;z-index:1}.lp .cover b{overflow-wrap:anywhere}.lp .acard .cover b{font-size:20px}.lp .lgrid.g3{grid-template-columns:repeat(3,minmax(0,1fr))}
.lp .mq{display:grid;gap:18px;mask-image:linear-gradient(90deg,transparent,#000 12%,#000 88%,transparent);-webkit-mask-image:linear-gradient(90deg,transparent,#000 12%,#000 88%,transparent);overflow:hidden}
.lp .mqr{display:flex;gap:56px;white-space:nowrap;justify-content:center}.lp .mqr:nth-child(2){transform:translateX(70px)}.lp .mq .wm{font-size:26px;color:#62627a}.lp .mq .wm i{width:22px;height:22px;border-radius:6px}
.lp .logos .lq{display:grid;grid-template-columns:1fr 1fr;gap:40px;align-items:center}.lp .lq blockquote{margin:0 0 14px;font-family:'⟦head⟧',Inter,sans-serif;font-size:22px;line-height:1.35;font-weight:700;letter-spacing:-.01em}.lp .lq .who,.lp .who{display:inline-flex;gap:10px;align-items:center;color:#55556a;font-size:14px}.lp .who .av{width:36px;height:36px;font-size:13px}.lp .lq .t{text-align:left;margin-bottom:10px}
.lp .case2 .srow{display:grid;grid-template-columns:repeat(auto-fit,minmax(0,1fr));grid-auto-flow:column;border-top:1px solid #ececf2;border-bottom:1px solid #ececf2;margin:4px 0 26px}.lp .srow>div{padding:22px 18px;border-left:1px solid #ececf2;display:grid;gap:4px}.lp .srow>div:first-child{border-left:0;padding-left:0}
.lp .srow b{font-family:'⟦head⟧',Inter,sans-serif;font-size:34px;letter-spacing:-.03em;line-height:1;color:var(--act)}.lp .srow span{color:#55556a;font-size:14px}
.lp .case2 .two{display:grid;grid-template-columns:1.2fr 1fr;gap:32px;align-items:start}.lp .case2 .body{color:#45455a;font-size:16px;margin:0}
.lp .qcard{background:⟦13⟧;border-radius:16px;padding:22px;display:grid;gap:14px}.lp .qcard p{margin:0;font-size:16px;line-height:1.5;font-weight:500}
.lp .cq{display:grid;grid-template-columns:minmax(0,1.6fr) minmax(0,1fr);gap:40px;align-items:center;background:⟦14⟧;border-radius:22px;padding:44px}
.lp .cq blockquote{margin:12px 0 20px;font-family:'⟦head⟧',Inter,sans-serif;font-size:30px;line-height:1.28;letter-spacing:-.015em;font-weight:700}
.lp .cqn{background:var(--ac);color:var(--on);border-radius:18px;padding:28px;display:grid;gap:6px}.lp .cqn>b{font-family:'⟦head⟧',Inter,sans-serif;font-size:44px;letter-spacing:-.03em;line-height:1}.lp .cqn>span{opacity:.9}.lp .cqn p{margin:10px 0 0;padding-top:10px;border-top:1px solid rgb(255 255 255/.25);font-size:14px}.lp .cqn p b{font-size:18px}
.lp .ba{display:grid;grid-template-columns:1fr 1fr;gap:16px}.lp .ba>div{border-radius:18px;padding:26px;display:grid;gap:10px;align-content:start}.lp .bef{background:#f6f6f9}.lp .aft{background:⟦15⟧;box-shadow:inset 0 0 0 1.5px ⟦16⟧}
.lp .ba .tag{display:inline-flex;gap:8px;align-items:center;font-size:12px;font-weight:800;letter-spacing:.08em;text-transform:uppercase;color:#6a6a7a}.lp .aft .tag{color:var(--act)}.lp .ba p{margin:0;font-size:16px;color:#33334a}.lp .ba ul{margin:0;padding-left:18px;display:grid;gap:6px;color:#33334a}
.lp .chips{display:flex;gap:8px;flex-wrap:wrap;margin-top:6px}.lp .chips>div{background:#fff;border-radius:10px;padding:8px 12px;display:grid}.lp .chips b{font-size:20px;color:var(--act);letter-spacing:-.02em}.lp .chips span{font-size:12px;color:#55556a}
.lp .qline{margin-top:18px;color:#33334a;font-size:16px;font-style:italic}.lp .qline span{font-style:normal;color:#6a6a7a;font-size:14px}
.lp .three{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:16px}.lp .mc{border:1px solid #ececf2;border-radius:18px;padding:24px;display:grid;gap:8px;align-content:start;background:#fff}.lp .mc .co{display:flex;gap:8px;align-items:center;font-weight:800;font-size:15px}
.lp .mc>b{font-family:'⟦head⟧',Inter,sans-serif;font-size:44px;letter-spacing:-.03em;color:var(--act);line-height:1.05;margin-top:8px}.lp .mc p{margin:0;color:#55556a}
.lp .alt{display:grid;gap:56px;margin-top:8px}.lp .arow{display:grid;grid-template-columns:1fr 1fr;gap:56px;align-items:center}.lp .arow:nth-child(even)>div:first-child{order:2}
.lp .arow h3{font-size:26px;letter-spacing:-.02em;line-height:1.15;margin:8px 0 10px}.lp .arow p{margin:0;color:#55556a;font-size:16px;max-width:44ch}.lp .arow .num{font-size:13px;font-weight:800;color:var(--act);letter-spacing:.06em}
.lp .apic{background:linear-gradient(160deg,⟦17⟧,⟦18⟧);border-radius:22px;padding:34px;min-height:250px;display:grid;align-items:center}.lp .apic>img{width:100%;border-radius:12px;display:block}
.lp .mck{background:#fff;border-radius:14px;padding:16px;box-shadow:0 18px 40px rgb(20 20 40/.10),0 0 0 1px rgb(0 0 0/.04);display:grid;gap:10px}.lp .mkh{display:flex;justify-content:space-between;align-items:center;font-size:13px}.lp .mkh span{color:#6e6e82;font-size:12px}
.lp .bars{display:flex;align-items:flex-end;gap:10px;height:130px;padding-top:6px;border-bottom:1px solid #efeff4}.lp .bars i{flex:1;border-radius:6px 6px 0 0;background:var(--acs)}.lp .bars i.on{background:var(--ac)}
.lp .mkt{font-size:12.5px;color:#45455a;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .mkt b{color:#12121a}.lp .mks{font-size:11px;font-weight:700;color:#13795b;background:#e7f5ee;border-radius:999px;padding:2px 8px;white-space:nowrap}.lp .mks.w{color:#9a6400;background:#fff4d6}.lp .yn.w{color:#9a6400;font-weight:800;font-size:12px}.lp .ring p .mkv{margin-left:auto;font-size:12.5px}.lp .ring p{gap:8px}
.lp .mkr{display:grid;grid-template-columns:22px 1fr auto;gap:10px;align-items:center;padding:6px 0;border-top:1px solid #f3f3f7}.lp .bt,.lp .apic,.lp .mck{min-width:0}.lp .ring{display:grid;grid-template-columns:120px minmax(0,1fr);gap:18px;align-items:center}.lp .ring>span{width:120px;height:120px;border-radius:50%;display:grid;place-items:center;position:relative}
.lp .ring>span:after{content:"";position:absolute;inset:16px;border-radius:50%;background:#fff}.lp .ring>span b{position:relative;z-index:1;font-size:22px;font-family:'⟦head⟧',Inter,sans-serif}.lp .ring p{display:flex;gap:8px;align-items:center;margin:8px 0}.lp .ring p i{width:10px;height:10px;border-radius:3px;flex:none}
.lp .bento{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:14px}.lp .bt{border:1px solid #ececf2;border-radius:20px;padding:24px;display:grid;gap:8px;align-content:start;background:#fff}.lp .bt h3{margin:0;font-size:18px;letter-spacing:-.01em}.lp .bt p{margin:0;color:#55556a;font-size:14px}
.lp .bt.bbig{grid-column:span 2;grid-row:span 2;background:linear-gradient(160deg,⟦19⟧,⟦20⟧);border-color:transparent}.lp .bt.bbig h3{font-size:24px}.lp .bt .mck{margin-top:12px}.lp .bento.n2 .bt.bbig,.lp .bento.n1 .bt.bbig{grid-row:span 1}.lp .bento.n4 .bt:last-child{grid-column:span 3}.lp .bento.n5 .bt:nth-child(n+4){grid-column:span 1}
.lp .ck2{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1.2fr);gap:48px;align-items:start}.lp .tk.tkb{gap:16px}.lp .tk.tkb li{font-size:15px;color:#55556a}.lp .tk.tkb b{color:#12121a;font-size:16px}
.lp .sline{display:grid;grid-template-columns:repeat(auto-fit,minmax(0,1fr));grid-auto-flow:column;gap:24px;position:relative;text-align:center}.lp .sline:before{content:"";position:absolute;left:12%;right:12%;top:26px;height:2px;background:repeating-linear-gradient(90deg,⟦21⟧ 0 8px,transparent 8px 14px)}
.lp .sline>div{position:relative;display:grid;justify-items:center;gap:8px}.lp .sline .dot{width:54px;height:54px;border-radius:50%;background:var(--ac);color:#fff;font-weight:800;font-size:20px;display:grid;place-items:center;box-shadow:0 0 0 8px #fff,0 0 0 9px ⟦22⟧}.lp .sline h3{margin:8px 0 0;font-size:18px}.lp .sline p{margin:0;color:#55556a;font-size:14px;max-width:30ch}
.lp .tl2{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1.5fr);gap:48px}.lp .tl{list-style:none;margin:0;padding:0 0 0 30px;position:relative;display:grid;gap:26px}.lp .tl:before{content:"";position:absolute;left:8px;top:6px;bottom:6px;width:2px;background:⟦23⟧}
.lp .tl li{position:relative}.lp .tl li:before{content:"";position:absolute;left:-29px;top:3px;width:16px;height:16px;border-radius:50%;background:#fff;border:4px solid var(--ac)}.lp .tl b{font-size:17px;font-family:'⟦head⟧',Inter,sans-serif}.lp .tl p{margin:4px 0 0;color:#55556a}
.lp .spanel{background:linear-gradient(140deg,var(--ac),var(--ac2));border-radius:24px;padding:40px;color:var(--on)}.lp .spanel h2{color:var(--on)}.lp .spanel .card{border:0;box-shadow:0 14px 30px rgb(0 0 0/.12);color:#12121a}
.lp .qcards{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:16px}.lp .qc{margin:0;background:#fff;border:1px solid #ececf2;border-radius:18px;padding:24px;display:flex;flex-direction:column;gap:18px;justify-content:space-between;break-inside:avoid}
.lp .qc blockquote{margin:0;font-size:16px;line-height:1.55;color:#22223a}.lp .qc figcaption{display:flex;gap:10px;align-items:center;font-size:13px;color:#6a6a7a}.lp .qc figcaption b{color:#12121a}.lp .qc .av{width:38px;height:38px;font-size:13px;flex:none}
.lp .qwall{columns:3;column-gap:16px}.lp .qwall .qc{margin-bottom:16px;display:inline-flex;width:100%}.lp .qwall .qc:nth-child(4n+2){background:var(--ac);border-color:var(--act)}.lp .qwall .qc:nth-child(4n+2) blockquote{color:var(--on);font-size:18px;font-weight:600}.lp .qwall .qc:nth-child(4n+2) figcaption,.lp .qwall .qc:nth-child(4n+2) figcaption b{color:var(--on)}.lp .qwall .qc:nth-child(4n+2) .av{box-shadow:0 0 0 2px #fff}.lp .qwall .qc:nth-child(4n+3) blockquote{font-size:18px}
.lp .qsplit{display:grid;grid-template-columns:minmax(0,300px) minmax(0,1fr);gap:56px;align-items:center}.lp .por{aspect-ratio:1/1;border-radius:22px;overflow:hidden;background:linear-gradient(160deg,var(--ac),var(--ac2));display:grid;place-items:center}.lp .por img{width:100%;height:100%;object-fit:cover}.lp .por span{font-family:'⟦head⟧',Inter,sans-serif;color:rgb(255 255 255/.9);font-size:96px;font-weight:800}
.lp .qm{font-family:Georgia,serif;font-size:90px;line-height:.6;color:var(--act);display:block;height:40px}.lp .qsplit blockquote{margin:0 0 22px;font-family:'⟦head⟧',Inter,sans-serif;font-size:30px;line-height:1.3;letter-spacing:-.015em;font-weight:700}.lp .by{display:grid;gap:2px}.lp .by span{color:#6a6a7a;font-size:14px}
.lp .ngrid{display:grid;grid-template-columns:repeat(4,minmax(0,1fr))}.lp .ngrid.n3{grid-template-columns:repeat(3,minmax(0,1fr))}.lp .ngrid.n2{grid-template-columns:repeat(2,minmax(0,1fr))}.lp .ngrid.n1{grid-template-columns:minmax(0,1fr)}
.lp .ngrid>div{padding:10px 24px;display:grid;gap:6px;border-left:1px solid #ececf2}.lp .ngrid>div:first-child{border-left:0}.lp .ngrid b{font-family:'⟦head⟧',Inter,sans-serif;font-size:48px;letter-spacing:-.03em;line-height:1;color:var(--act)}.lp .ngrid span{color:#55556a;font-size:14px}
.lp .nband{background:⟦dk⟧;color:#fff}.lp .nband .in{padding-top:56px;padding-bottom:56px}.lp .nband h2{color:#fff}.lp .nband .ngrid>div{border-color:rgb(255 255 255/.12)}.lp .nband .ngrid b{color:#fff}.lp .nband .ngrid b:after{content:"";display:block;width:28px;height:3px;border-radius:2px;background:var(--ac);margin-top:14px}.lp .nband .ngrid span{color:#a9aac0}
.lp .nacc{background:linear-gradient(120deg,var(--ac),var(--ac2));color:var(--on)}.lp .nacc .in{padding-top:52px;padding-bottom:52px}.lp .nacc h2{color:var(--on)}.lp .nacc .ngrid>div{border-color:rgb(255 255 255/.22)}.lp .nacc .ngrid b{color:var(--on)}.lp .nacc .ngrid span{color:var(--on);opacity:.85}
.lp .nsplit{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1.6fr);gap:40px;align-items:center}.lp .nsplit .ngrid{grid-template-columns:repeat(2,minmax(0,1fr));gap:12px}.lp .nsplit .ngrid>div{border:0;background:#f7f7fb;border-radius:16px;padding:22px}
.lp .acov{display:grid;grid-template-columns:320px minmax(0,1fr);gap:44px;align-items:start;padding:12px 0}.lp .cover.tall{height:420px;padding:30px 26px}.lp .cover.tall b{font-size:32px}.lp .acov .tk{margin:6px 0 20px}
.lp .acard{display:grid;grid-template-columns:minmax(0,1fr) 380px;gap:36px;align-items:center;border-radius:24px;padding:36px;background:linear-gradient(130deg,var(--ac2),var(--ac));color:var(--on)}
.lp .acard .al{display:grid;grid-template-columns:200px minmax(0,1fr);gap:28px;align-items:center}.lp .acard .cover{background:#fff;color:#12121a;box-shadow:12px 16px 0 rgb(0 0 0/.15)}.lp .acard .cover .mk{background:var(--acs)}.lp .acard .cover .ed{color:var(--act);opacity:1}
.lp .acard h3,.lp .acard h2.at{color:var(--on)}.lp .acard .tk li{color:var(--on)}.lp .acard .tk li:before{background:rgb(255 255 255/.18);color:#fff}
.lp .fcard{background:#fff;border-radius:18px;padding:8px;box-shadow:0 24px 50px rgb(0 0 0/.18);color:#12121a}.lp .fcard .form{background:#fff}
.lp .ainl{display:grid;grid-template-columns:96px minmax(0,1fr) minmax(0,440px);gap:26px;align-items:center;border:1px solid #ececf2;border-radius:18px;padding:18px 22px;background:#fafafc}
.lp .cover.mini{height:128px;padding:12px 10px;gap:4px;box-shadow:5px 6px 0 rgb(0 0 0/.08)}.lp .cover.mini b{font-size:12px}.lp .cover.mini .ed,.lp .cover.mini .meta{font-size:8px}.lp .cover.mini .mk{width:60px;height:60px;right:-14px;bottom:-14px}.lp .ainl h3,.lp .ainl h2.at{margin:0 0 4px;font-size:20px}
.lp .ainl .form,.lp .cf .form{background:transparent;padding:0;display:flex;flex-wrap:wrap;gap:8px;align-items:flex-end}.lp .ainl .form b:empty,.lp .cf .form b:empty{display:none}.lp .ainl .form label,.lp .cf .form label{flex:1 1 180px}.lp .ainl .form .cta1,.lp .cf .form .cta1{width:auto;padding:10px 18px}.lp .ainl .form .nt,.lp .cf .form .nt{flex-basis:100%}
.lp .fside{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1.6fr);gap:48px;align-items:start}.lp .fside details:first-child{padding-top:0}
.lp .fgrid{display:grid;grid-template-columns:1fr 1fr;gap:28px 40px}.lp .fgrid h3{margin:0 0 6px;font-size:17px}.lp .fgrid p{margin:0;color:#55556a}
.lp .vs{display:grid;grid-template-columns:1fr 1fr;gap:16px;max-width:980px;margin:0 auto}.lp .vs>div{border-radius:20px;padding:26px}.lp .vs ul{list-style:none;margin:0;padding:0;display:grid;gap:12px}.lp .vs li{display:flex;gap:10px;align-items:flex-start;font-size:15px}
.lp .vs .old{background:#f6f6f9;color:#55556a}.lp .vs .new{background:#fff;box-shadow:0 24px 50px rgb(20 20 40/.10),inset 0 0 0 2px var(--ac)}.lp .vh{font-family:'⟦head⟧',Inter,sans-serif;font-weight:800;font-size:18px;margin-bottom:16px}.lp .new .vh{color:var(--act)}
.lp .hlt{max-width:920px;margin:0 auto}.lp .hlt table{border-collapse:separate;border-spacing:0}.lp .hlt td,.lp .hlt th{text-align:center;padding:14px 16px}.lp .hlt td:first-child,.lp .hlt th:first-child{text-align:left}
.lp .hlt .us{background:⟦24⟧;border-left:2px solid var(--ac);border-right:2px solid var(--ac)}.lp .hlt th.us{border-top:2px solid var(--ac);border-radius:14px 14px 0 0}.lp .hlt th.us span{background:var(--ac);color:#fff;border-radius:999px;padding:5px 12px;font-size:12px;text-transform:none;letter-spacing:0}
.lp .hlt tr:last-child td.us{border-bottom:2px solid var(--ac);border-radius:0 0 14px 14px}.lp .hlt td.us{font-weight:700;color:var(--act)}
.lp .ccard{position:relative;overflow:hidden;text-align:center;border-radius:26px;padding:56px 32px;background:linear-gradient(125deg,var(--ac2),var(--ac) 60%,⟦25⟧);color:var(--on)}.lp .ccard h2{color:var(--on);font-size:36px;max-width:22ch;margin:0 auto 12px}.lp .ccard .secSub{color:var(--on);opacity:.86;margin:0 auto 24px}
.lp .ccard .ctas{justify-content:center;position:relative;z-index:1}.lp .ccard .cta1{background:#fff;color:var(--act)!important}.lp .ccard .cta2{background:transparent;border-color:currentColor;color:var(--on)}
.lp .ccard i{position:absolute;border-radius:50%;border:40px solid rgb(255 255 255/.07)}.lp .ccard .r1{width:340px;height:340px;left:-120px;bottom:-200px}.lp .ccard .r2{width:260px;height:260px;right:-80px;top:-140px}
.lp .csplit{display:grid;grid-template-columns:minmax(0,1fr) auto;gap:32px;align-items:center;background:⟦dk⟧;color:#fff;border-radius:24px;padding:40px 44px}.lp .csplit h2{color:#fff;margin:0 0 8px}.lp .csplit .secSub{color:#a9aac0;margin:0}.lp .csplit .cta2{background:transparent;border-color:rgb(255 255 255/.3);color:#fff}
.lp .cform{background:⟦26⟧}.lp .cf{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,460px);gap:40px;align-items:center}.lp .cf h2{margin:0 0 8px}.lp .cf .secSub{margin:0}
.lp .psplit{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1.3fr);gap:48px;align-items:start}.lp .psplit h2{font-size:34px}.lp .psplit .heroSub{margin:0}
.lp .pcall{display:grid;grid-template-columns:44px 1fr;gap:18px;background:#fff8ec;border-radius:18px;padding:28px;box-shadow:inset 4px 0 0 #f59e0b}.lp .pi{width:44px;height:44px;border-radius:12px;background:#fde7c2;color:#b45309;font-weight:900;font-size:22px;display:grid;place-items:center}.lp .pcall .heroSub{margin:0}
.lp .formsec.L-band{background:linear-gradient(130deg,⟦27⟧,⟦28⟧)}.lp .formsec.L-band .in{padding-top:56px;padding-bottom:56px}.lp .formsec.L-band .fcard{box-shadow:0 24px 50px rgb(20 20 40/.12)}
.lp .ftr{background:#0d0e1a;color:#c4c5d6;font-size:14px}.lp .ftr .in{padding-top:56px;padding-bottom:28px}.lp .ftr a{color:#c4c5d6}.lp .ftr a:hover{color:#fff}.lp .ftr .brand{color:#fff}
.lp .fcols{display:grid;grid-template-columns:minmax(0,1.6fr) repeat(auto-fit,minmax(130px,1fr));gap:32px;padding-bottom:36px}.lp .ftag{margin:12px 0 0;color:#a3a4ba;max-width:34ch}.lp .fcols nav{display:grid;gap:10px;align-content:start}.lp .fh{margin:0 0 4px;color:#fff;font-weight:700;font-size:13px;letter-spacing:.04em}
.lp .flegal{display:flex;gap:18px;align-items:center;flex-wrap:wrap;border-top:1px solid rgb(255 255 255/.10);padding-top:20px;font-size:13px;color:#a3a4ba}.lp .flegal nav{display:flex;gap:18px}.lp .fsoc{display:flex;gap:14px;margin-left:auto}
.lp .fsimple{background:#fff;color:#55556a;border-top:1px solid #efeff4}.lp .fsimple .in{padding-top:28px;padding-bottom:20px}.lp .fsimple a{color:#45455a}.lp .fsimple a:hover{color:#12121a}.lp .fsimple .brand{color:#12121a}.lp .frow{display:flex;gap:24px;align-items:center;flex-wrap:wrap;padding-bottom:18px}.lp .fl{display:flex;gap:22px;flex-wrap:wrap;margin-left:auto}.lp .fsimple .flegal{border-color:#efeff4;color:#6e6e82}
.lp .fbig{display:flex;justify-content:space-between;align-items:center;gap:24px;flex-wrap:wrap;padding:8px 0 44px;margin-bottom:44px;border-bottom:1px solid rgb(255 255 255/.10)}.lp .fbt{margin:0;font-family:'⟦head⟧',Inter,sans-serif;font-size:40px;line-height:1.1;letter-spacing:-.025em;font-weight:800;color:#fff;max-width:20ch}
.lp .prc .hd{margin-bottom:34px}.lp .pcs{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:18px;align-items:stretch;max-width:1080px;margin:0 auto}.lp .pcs.n2{grid-template-columns:repeat(2,minmax(0,1fr));max-width:760px}.lp .pcs.n4{grid-template-columns:repeat(4,minmax(0,1fr))}
.lp .pc{position:relative;border:1px solid #e9e9f1;border-radius:20px;padding:28px;display:grid;gap:14px;align-content:start;background:#fff}.lp .pc h3{margin:0;font-size:18px}.lp .pp{margin:0;display:flex;align-items:baseline;gap:6px}.lp .pp b{font-family:'⟦head⟧',Inter,sans-serif;font-size:44px;letter-spacing:-.03em;line-height:1}.lp .pp span{color:#6a6a7a;font-size:14px}
.lp .pc .cta1,.lp .pc .cta2{text-align:center}.lp .pc .tk{margin-top:6px;gap:9px}.lp .pc .tk li{font-size:14px}.lp .pc.hot{border:2px solid var(--ac);box-shadow:0 30px 60px -20px rgb(20 20 50/.25);transform:translateY(-8px)}.lp .pop{position:absolute;top:-13px;left:50%;transform:translateX(-50%);background:var(--ac);color:var(--on);font-size:12px;font-weight:700;border-radius:999px;padding:4px 12px;white-space:nowrap}.lp .pnote{text-align:center;color:#6a6a7a;font-size:14px;margin:26px 0 0}
.lp .prdk{background:#0d0e1a;color:#fff}.lp .prdk h2{color:#fff}.lp .prdk .secSub,.lp .prdk .pnote{color:#a9aac0}.lp .prdk .pc{background:#161726;border-color:#262738;color:#e8e8f0}.lp .prdk .pp span{color:#a9aac0}.lp .prdk .pc .tk li{color:#c4c5d6}.lp .prdk .pc .tk li:before{background:rgb(255 255 255/.08);color:#fff}.lp .prdk .cta2{background:transparent;border-color:rgb(255 255 255/.25);color:#fff}.lp .prdk .pc.hot{background:#1b1c2e}
.lp .vwide{display:flex;justify-content:center}.lp .vsplit{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1.3fr);gap:44px;align-items:center}.lp .vsplit .heroSub{margin-bottom:18px}
.lp img.av{object-fit:cover;padding:0;background:#e9e9ef}.lp .por img{display:block}.lp .qsplit.nof{grid-template-columns:minmax(0,1fr);max-width:860px;margin:0 auto;text-align:center}.lp .qsplit.nof .qm{height:56px}.lp .qsplit.nof blockquote{font-size:34px}
.lp .ibi{width:44px;height:44px;border-radius:12px;display:grid;place-items:center;background:var(--acs);color:var(--act);flex:none}.lp .ibl{list-style:none;margin:12px 0 0;padding:0;display:grid;gap:7px}.lp .ibl li{display:flex;gap:8px;align-items:flex-start;font-size:13.5px;color:#45455a}.lp .ibl li:before{content:"✓";flex:0 0 18px;height:18px;border-radius:9px;background:var(--acs);color:var(--act);font-weight:800;font-size:10px;display:grid;place-items:center;margin-top:1px}
.lp .ibg{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:18px}.lp .ibg.n4{grid-template-columns:repeat(2,minmax(0,1fr))}.lp .ib{border:1px solid #ececf2;border-radius:18px;padding:26px;display:grid;gap:8px;align-content:start;background:#fff}.lp .ib .ibi{margin-bottom:8px}.lp .ib h3{margin:0;font-size:18px;letter-spacing:-.01em}.lp .ib p{margin:0;color:#55556a;font-size:14.5px}
.lp .vcg{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:18px}.lp .vcg.n4,.lp .vcg.n2{grid-template-columns:repeat(2,minmax(0,1fr))}.lp .vc{border:1px solid #ececf2;border-radius:20px;overflow:hidden;background:#fff;display:grid;grid-template-rows:auto 1fr}.lp .vz{background:linear-gradient(160deg,⟦29⟧,⟦30⟧);padding:22px 22px 0;height:220px;overflow:hidden;min-width:0}.lp .vz .mck{border-radius:14px 14px 0 0}.lp .vz.vzp{padding:0}.lp .vz.vzp img{width:100%;height:100%;object-fit:cover;display:block}
.lp .vct{padding:22px 24px 26px;display:grid;gap:6px;align-content:start}.lp .vct .ibi{width:36px;height:36px;border-radius:10px;margin-bottom:6px}.lp .vct .ibi svg{width:18px;height:18px}.lp .vct h3{margin:0;font-size:18px;letter-spacing:-.01em}.lp .vct p{margin:0;color:#55556a;font-size:14.5px}
.lp .bt .ibi{width:38px;height:38px;border-radius:11px;margin-bottom:4px}.lp .bt .ibi svg{width:19px;height:19px}.lp .bt .ibl{margin:2px 0 4px}.lp .mvt{display:flex;justify-content:space-between;align-items:center;gap:10px;margin:0;padding:6px 0;border-top:1px solid #f3f3f7}.lp .mvt i{width:30px;height:18px;border-radius:9px;background:#dcdce6;position:relative;flex:none}.lp .mvt i:after{content:"";position:absolute;top:2px;left:2px;width:14px;height:14px;border-radius:50%;background:#fff;box-shadow:0 1px 2px rgb(0 0 0/.2)}.lp .mvt i.on{background:var(--ac)}.lp .mvt i.on:after{left:14px}
.lp .mva{display:flex;align-items:center}.lp .mva i{width:34px;height:34px;border-radius:50%;margin-right:-8px;color:#fff;font-style:normal;font-weight:700;font-size:12px;display:grid;place-items:center;box-shadow:0 0 0 3px #fff}.lp .mva span{margin-left:16px;font-size:12px;color:#6e6e82;font-weight:700}.lp .mvb{margin:4px 0 0;font-size:12.5px;color:#55556a;background:#f6f6fa;border-radius:10px;padding:8px 10px}.lp .mvb b{color:#12121a}
.lp .mvs{display:flex;align-items:baseline;gap:8px}.lp .mvs b{font-size:26px;letter-spacing:-.03em;font-family:'⟦head⟧',Inter,sans-serif}.lp .mvs em{font-style:normal;color:#13795b;background:#e7f5ee;border-radius:999px;padding:1px 7px;font-size:11px;font-weight:700}.lp .mvl{width:100%;height:50px;display:block}.lp .mvl polyline{fill:none;stroke:var(--ac);stroke-width:2.5;vector-effect:non-scaling-stroke}
.lp .apic.aph{padding:0;overflow:hidden;min-height:0}.lp .apic.aph img{border-radius:22px;aspect-ratio:3/2;object-fit:cover}
.lp .mc.mcph{padding:0;overflow:hidden}.lp .mc.mcph>:not(.mcp){margin-left:24px;margin-right:24px}.lp .mc.mcph>p{margin-bottom:24px}.lp .mcp img{display:block;width:100%;aspect-ratio:16/10;object-fit:cover}
.lp .spg{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:20px;max-width:980px;margin:0 auto}.lp .spg.n2{grid-template-columns:repeat(2,minmax(0,300px));justify-content:center}.lp .spg.n4{grid-template-columns:repeat(4,minmax(0,1fr))}.lp .spk{display:grid;gap:4px;text-align:left;align-content:start}.lp .spi{width:100%;aspect-ratio:1/1;border-radius:20px;object-fit:cover;display:block;margin-bottom:10px;background:#ececf2}.lp .spm{display:grid;place-items:center;font-size:56px;font-weight:800;color:var(--act);background:var(--acs)}.lp .spk h3{margin:0;font-size:19px}.lp .spk span{color:#55556a;font-size:14px}
@container lp (max-width:720px){
.lp .mq{mask-image:none;-webkit-mask-image:none}.lp .mq .dup{display:none}.lp .mqr{flex-wrap:wrap;white-space:normal;justify-content:center;gap:12px 24px}.lp .mqr:nth-child(2){transform:none}
.lp .ibg,.lp .ibg.n4,.lp .vcg,.lp .vcg.n4,.lp .vcg.n2{grid-template-columns:minmax(0,1fr)}.lp .ib{padding:20px}.lp .vz{height:190px}.lp .spg,.lp .spg.n2,.lp .spg.n4{grid-template-columns:1fr 1fr;gap:14px}.lp .spk h3{font-size:16px}.lp .qsplit.nof blockquote{font-size:22px}
.lp .nlinks{display:none}.lp .ntc{font-size:12px}.lp .hd h2,.lp .ck2 h2,.lp .tl2 h2,.lp .fside h2,.lp .nsplit h2,.lp .psplit h2{font-size:26px}.lp section[class*=" L-"].sec>.in,.lp .prc>.in,.lp .sec[data-kind="video"]>.in{padding-top:44px;padding-bottom:44px}.lp .hero:has(.hform) h1{font-size:32px}.lp .hero:has(.hform) .in{padding-top:32px;padding-bottom:32px}.lp .abody{grid-template-columns:minmax(0,1fr)}.lp .aside{display:none}.lp .akpi b{font-size:16px}.lp .fc{display:none}.lp .achart svg{height:60px}
.lp .hero.hctr .in{padding-top:36px;padding-bottom:36px;gap:26px}.lp .hctr h1{font-size:32px}.lp .hctr .heroSub{font-size:15px}
.lp .hwall{grid-template-columns:repeat(2,minmax(0,1fr))}.lp .hwall .wm{height:54px;font-size:14px}
.lp .hdark .in,.lp .hbook .in{padding-top:36px;padding-bottom:36px;grid-template-columns:minmax(0,1fr)}
.lp .hpic{min-height:0}.lp .hpic .art,.lp .hpic>img{height:240px}.lp .pchip{min-width:0;padding:8px 12px}.lp .pchip b{font-size:18px}.lp .pchip.c1{left:10px;bottom:10px}.lp .pchip.c2{right:10px;top:10px}
.lp .play{width:58px;height:58px;margin:-29px 0 0 -29px}.lp .vgen .vt{font-size:18px}
.lp .lock{gap:12px}.lp .lock .lt i,.lp .lock .lt img{width:56px;height:56px;font-size:22px;border-radius:15px}.lp .lock .x{font-size:22px}
.lp .hstats{grid-auto-flow:row;grid-template-columns:1fr 1fr}.lp .hstats>div{padding:16px;border-left:0;border-top:1px solid #efeff4}.lp .hstats>div:nth-child(-n+2){border-top:0}.lp .hstats>div:nth-child(even){border-left:1px solid #efeff4}.lp .hstats b{font-size:28px}
.lp .bk{width:200px;height:270px;padding:20px 18px;transform:rotateY(-14deg)}.lp .bk b{font-size:21px}
.lp .lgrid,.lp .lgrid.g3{grid-template-columns:repeat(2,minmax(0,1fr))}.lp .lgrid .wm{height:58px;font-size:14px}.lp .mq .wm{font-size:17px}
.lp .logos .lq,.lp .case2 .two,.lp .cq,.lp .ba,.lp .three,.lp .arow,.lp .ck2,.lp .tl2,.lp .qcards,.lp .qsplit,.lp .nsplit,.lp .acov,.lp .acard,.lp .acard .al,.lp .ainl,.lp .fside,.lp .fgrid,.lp .vs,.lp .csplit,.lp .cf,.lp .psplit,.lp .vsplit{grid-template-columns:minmax(0,1fr);gap:18px}
.lp .case2 .srow{grid-auto-flow:row;grid-template-columns:1fr 1fr}.lp .srow>div{padding:14px 12px 14px 0;border-left:0}.lp .srow b{font-size:28px}
.lp .cq{padding:22px}.lp .cq blockquote,.lp .qsplit blockquote{font-size:21px}.lp .cqn>b{font-size:40px}.lp .mc>b{font-size:34px}
.lp .alt{gap:30px}.lp .arow:nth-child(even)>div:first-child{order:0}.lp .arow h3{font-size:21px}.lp .apic{padding:18px;min-height:0}
.lp .bento{grid-template-columns:minmax(0,1fr)}.lp .bt.bbig,.lp .bento.n4 .bt:last-child{grid-column:auto;grid-row:auto}
.lp .sline{grid-auto-flow:row;grid-template-columns:minmax(0,1fr);text-align:left}.lp .sline:before{left:26px;right:auto;top:30px;bottom:30px;width:2px;height:auto;background:⟦31⟧}.lp .sline>div{grid-template-columns:54px 1fr;justify-items:start;column-gap:14px}.lp .sline .dot{grid-row:span 2}.lp .sline h3{margin:4px 0 0}
.lp .spanel{padding:22px 16px;border-radius:18px}.lp .qwall{columns:1}.lp .por{aspect-ratio:16/10}.lp .por span{font-size:60px}
.lp .ngrid,.lp .ngrid.n3,.lp .nsplit .ngrid{grid-template-columns:1fr 1fr;gap:10px}.lp .ngrid>div{border-left:0;padding:10px 4px}.lp .ngrid b{font-size:32px}.lp .nsplit .ngrid>div{padding:16px}
.lp .acard{padding:20px}.lp .cover.tall{height:300px}.lp .acard .al .cover{max-width:200px}.lp .ainl .cover.mini{display:none}
.lp .fcols{grid-template-columns:1fr 1fr;gap:22px}.lp .fbrand{grid-column:1/-1}.lp .fsoc{margin-left:0}.lp .fbt{font-size:26px}.lp .fl{margin-left:0;gap:14px}
.lp .pcs,.lp .pcs.n2,.lp .pcs.n4{grid-template-columns:minmax(0,1fr);gap:22px}.lp .pc.hot{transform:none}.lp .pp b{font-size:36px}
.lp .hlt td,.lp .hlt th{padding:10px 8px;font-size:13px}.lp .ccard{padding:36px 18px}.lp .ccard h2{font-size:26px}.lp .csplit{padding:26px 20px}.lp .pcall{grid-template-columns:1fr;padding:20px}}"#;
