//! The page CSS (once per document) and the Google Fonts URL (Node `lib/lp-render/css.ts`).

use super::helpers::{
    brand_accent, encode_uri_component, font_ok, https_url, js_str, on_color, readable_on_dark,
    readable_on_white, tint, tpl,
};
use super::layout_css::pick_layout_css;
use super::marks::LOGO_CSS;
use crate::looks::{look_css, mock_css};
use crate::themes::{theme_css, theme_of, theme_phone_css};
use serde_json::Value;

/// The CSS: the base page plus the layout rules for `layouts` ("kind:layout" keys plus "look:", "bg:", "mock:" and
/// "theme:" keys; `None` = "all", for the editor's library and picker, which passes the page's palette as `all_theme`).
pub fn lp_css(
    brand: &Value,
    accent: Option<&str>,
    layouts: Option<&[String]>,
    all_theme: Option<&str>,
) -> String {
    let accent = accent.map_or_else(|| brand_accent(brand), str::to_string);
    let accent = accent.as_str();
    let head = font_ok(brand["fonts"]["head"].as_str());
    let body = font_ok(brand["fonts"]["body"].as_str());
    let is_pre = |k: &str, pre: &[&str]| pre.iter().any(|p| k.starts_with(&format!("{p}:")));
    let extra: Option<Vec<String>> = layouts.map(|ks| {
        ks.iter()
            .filter(|k| is_pre(k, &["look", "bg", "mock"]))
            .cloned()
            .collect()
    });
    let lay: Option<Vec<String>> = layouts.map(|ks| {
        ks.iter()
            .filter(|k| !is_pre(k, &["look", "bg", "mock", "theme"]))
            .cloned()
            .collect()
    });
    let tk: Option<Vec<String>> = match layouts {
        None => all_theme.map(|t| {
            std::iter::once("theme".to_string())
                .chain(t.split(':').map(str::to_string))
                .collect()
        }),
        Some(ks) => ks
            .iter()
            .find(|k| k.starts_with("theme:"))
            .map(|k| k.split(':').map(str::to_string).collect()),
    };
    let th = theme_of(tk.as_ref().and_then(|t| t.get(1)).map(String::as_str));
    let theme = match th {
        Some(th) => format!(
            "\n{}{}",
            theme_css(
                th,
                accent,
                tk.as_ref()
                    .and_then(|t| t.get(2))
                    .is_some_and(|x| x == "brand")
            ),
            if th.big {
                format!(
                    "\n@container lp (max-width:720px){{{}}}",
                    theme_phone_css(th)
                )
            } else {
                String::new()
            }
        ),
        None => String::new(),
    };
    let polish = match &extra {
        None => format!(
            "\n{}\n{}",
            mock_css(None, &head),
            look_css(None, accent, &head, &readable_on_dark(accent))
        ),
        Some(ex) if !ex.is_empty() => {
            let mocks: Vec<String> = ex
                .iter()
                .filter(|k| k.starts_with("mock:"))
                .map(|k| k[5..].to_string())
                .collect();
            format!(
                "\n{}\n{}",
                mock_css(Some(&mocks), &head),
                look_css(Some(ex), accent, &head, &readable_on_dark(accent))
            )
        }
        _ => String::new(),
    };
    let logo = if https_url(&js_str(&brand["logoDarkUrl"])).is_empty() {
        String::new()
    } else {
        format!("\n{}", *LOGO_CSS)
    };
    let layc = pick_layout_css(accent, &head, lay.as_deref());
    tpl(
        X_22,
        &[
            ("accent", accent),
            ("0", &tint(accent, 0.8, Some("#000000"))),
            ("1", &tint(accent, 0.12, None)),
            ("2", &brand_accent(brand)),
            ("3", &readable_on_white(accent)),
            ("4", &on_color(accent)),
            ("body", &body),
            ("head", &head),
            ("5", &logo),
            ("6", &tint(accent, 0.1, None)),
            ("7", &tint(accent, 0.04, None)),
            ("8", &tint(accent, 0.07, None)),
            ("9", &layc),
            ("polish", &polish),
            ("theme", &theme),
        ],
    )
}
/// The Google Fonts URL for the brand's fonts (plus a look's serif; `ital_head`: the heading font's italics).
pub fn font_href_of(brand: &Value, serif: &str, ital_head: bool) -> String {
    let mut fams: Vec<String> = vec![];
    for f in [
        font_ok(brand["fonts"]["head"].as_str()),
        font_ok(brand["fonts"]["body"].as_str()),
    ] {
        if !fams.contains(&f) {
            fams.push(f);
        }
    }
    let (mut ital, mut serif) = (ital_head, serif);
    if fams.iter().any(|f| f == serif) {
        ital = true;
        serif = "";
    }
    let axes = |f: &str| {
        if ital && f == fams[0] {
            "ital,wght@0,400;0,500;0,600;0,700;0,800;1,400;1,500;1,600"
        } else {
            "wght@400;500;600;700;800"
        }
    };
    let extra = match serif {
        "Instrument Serif" => "&family=Instrument+Serif:ital@0;1",
        "Fraunces" => "&family=Fraunces:ital,opsz,wght@0,9..144,500;0,9..144,600;1,9..144,500",
        _ => "",
    };
    format!(
        "https://fonts.googleapis.com/css2?{}{extra}&display=swap",
        fams.iter()
            .map(|f| format!("family={}:{}", encode_uri_component(f), axes(f)))
            .collect::<Vec<_>>()
            .join("&")
    )
}

pub(crate) const X_22: &str = r#".lpw{container:lp/inline-size;width:100%}
.lp{--ac:⟦accent⟧;--ac2:⟦0⟧;--acs:⟦1⟧;--bm:⟦2⟧;--act:⟦3⟧;--on:⟦4⟧;--vc:#7c3aed;font-family:'⟦body⟧',Inter,system-ui,sans-serif;color:#12121a;background:#fff;font-size:15px;line-height:1.5;-webkit-font-smoothing:antialiased}
.lp *{box-sizing:border-box}.lp h1,.lp h2,.lp h3,.lp .brand,.lp .wm,.lp .stepc b,.lp .kpi b{font-family:'⟦head⟧',Inter,system-ui,sans-serif}
.lp a{color:inherit;text-decoration:none}.lp img{max-width:100%;height:auto}⟦5⟧
.lp .in{max-width:1180px;margin:0 auto;padding:0 40px}
.lp .nav{border-bottom:1px solid #efeff4;background:#fff}.lp .nav .in{display:flex;align-items:center;gap:18px;padding-top:14px;padding-bottom:14px}
.lp .brand{display:flex;gap:8px;align-items:center;font-weight:800;font-size:17px;letter-spacing:-.02em}.lp .brand img{height:28px;width:auto;display:block}
.lp .bmark{width:26px;height:26px;border-radius:7px;background:var(--bm);color:#fff;display:grid;place-items:center;font-size:13px;font-weight:800}
.lp .pills{display:flex;gap:4px;margin-left:20px;background:#f4f4f8;border-radius:999px;padding:3px}
.lp .pills a{font-size:12px;padding:4px 10px;border-radius:999px;color:#555}.lp .pills a:first-child{background:#fff;color:#12121a;box-shadow:0 1px 2px rgb(0 0 0/.08);font-weight:600}
.lp .navcta{margin-left:auto;background:#12121a;color:#fff!important;border-radius:8px;padding:8px 14px;font-weight:600;font-size:13px;white-space:nowrap}
.lp .hero{position:relative;overflow:hidden}.lp .heroBg{position:absolute;inset:0;z-index:0;background:linear-gradient(135deg,⟦6⟧ 0%,⟦7⟧ 55%,#fff 100%)}
.lp .heroBg .illo{position:absolute;right:0;bottom:0;width:620px;height:330px;max-width:60%;opacity:.6}
.lp .hero .in{position:relative;z-index:1;padding-top:52px;padding-bottom:44px;display:grid;grid-template-columns:minmax(0,1fr) minmax(0,520px);gap:36px;align-items:center}
.lp .hero.solo .in{grid-template-columns:minmax(0,1fr)}
.lp .cobrand{display:inline-flex;gap:10px;align-items:center;background:#fff;border-radius:999px;padding:6px 14px 6px 8px;box-shadow:0 2px 10px rgb(0 0 0/.08);font-weight:800;font-size:14px;margin-bottom:16px}
.lp .cobrand .x{color:#999;font-weight:400}.lp .colog{display:inline-flex;gap:6px;align-items:center}
.lp .colog i,.lp .cmk{width:22px;height:22px;border-radius:6px;display:inline-grid;place-items:center;color:#fff;font-style:normal;font-size:10px;font-weight:800;flex:none}.lp .colog img{width:22px;height:22px;border-radius:6px;object-fit:contain;background:#fff}
.lp .eyebrow{font-size:12px;font-weight:700;letter-spacing:.08em;text-transform:uppercase;margin-bottom:10px;color:var(--ac)}
.lp h1{font-size:46px;line-height:1.06;letter-spacing:-.03em;margin:0 0 14px;font-weight:800}.lp h1 .hl{color:var(--ac)}
.lp .heroSub{font-size:17px;color:#45455a;max-width:50ch;margin:0 0 22px}
.lp .ctas{display:flex;gap:10px;flex-wrap:wrap}
.lp .cta1{display:inline-block;background:var(--ac);color:#fff!important;border-radius:10px;padding:12px 18px;font-weight:700;border:0;font:inherit;font-weight:700;cursor:pointer}
.lp .cta2{display:inline-block;background:#fff;border:1px solid #ddd;border-radius:10px;padding:12px 18px;font-weight:600}
.lp .prep{font-size:12px;color:#6a6a7a;margin-top:14px}
.lp .pshot{border-radius:14px;background:#fff;box-shadow:0 30px 60px rgb(20 20 40/.18),0 0 0 1px rgb(0 0 0/.05);overflow:hidden}
.lp .pshot .top{display:flex;gap:8px;align-items:center;padding:10px 14px;border-bottom:1px solid #f0f0f4;font-weight:700;font-size:13px}
.lp .pshot .dot3 i{width:8px;height:8px;border-radius:50%;background:#e3e3ea;display:inline-block;margin-right:4px}
.lp .pshot .ttl{display:flex;gap:8px;align-items:center;min-width:0}.lp .pshot .ttl .cmk{width:18px;height:18px;font-size:9px;border-radius:5px}
.lp .kpis{display:grid;grid-template-columns:repeat(3,1fr);gap:8px;padding:12px 14px 4px}.lp .kpi{border-radius:10px;padding:9px 10px;background:#f5f5fa}
.lp .kpi:nth-child(2){background:var(--acs)}.lp .kpi:nth-child(3){background:#f0faf5}.lp .kpi b{display:block;font-size:20px;letter-spacing:-.02em}.lp .kpi span{font-size:11px;color:#555}
.lp .rows{padding:6px 14px 14px;display:grid;gap:6px}
.lp .rw{display:grid;grid-template-columns:26px minmax(0,1fr) auto;gap:10px;align-items:center;padding:8px 10px;border:1px solid #f0f0f4;border-radius:9px;font-size:13px}
.lp .rw .ic{width:26px;height:26px;border-radius:7px;display:grid;place-items:center;font-size:11px;font-weight:800;color:#fff}.lp .rw .s{font-size:11px;color:#6a6a7a}
.lp .flag{font-size:11px;font-weight:700;padding:3px 8px;border-radius:999px;white-space:nowrap}
.lp .f-warn{background:#fff4d6;color:#9a6400}.lp .f-risk{background:#fdeceb;color:#c2342b}.lp .f-ok{background:#e7f5ee;color:#13795b}.lp .f-info{background:var(--acs);color:var(--ac2)}
.lp .sk{display:block;height:10px;border-radius:5px;background:#ececf2}.lp .himg{width:100%;border-radius:14px;box-shadow:0 30px 60px rgb(20 20 40/.18);display:block}
.lp .logos .in{padding-top:26px;padding-bottom:26px;display:grid;gap:14px}.lp .logos{border-top:1px solid #f0f0f4}
.lp .logos .t{font-size:13px;color:#6a6a7a;text-align:center}.lp .logos .row{display:flex;justify-content:space-between;gap:18px;align-items:center;flex-wrap:wrap}
.lp .wm{font-weight:800;letter-spacing:-.02em;font-size:19px;color:#6e6e82;display:inline-flex;gap:6px;align-items:center;text-transform:uppercase}
.lp .wm i{width:16px;height:16px;border-radius:4px;background:#c9c9d4;display:inline-block}.lp .wm .gl{flex:none;opacity:.85}.lp .logos .row .wm{text-transform:none;color:#62627a;gap:8px}.lp .wm img{height:28px;width:auto;filter:grayscale(1);opacity:.7}
.lp .sec .in{padding-top:44px;padding-bottom:44px}.lp h2{font-size:30px;line-height:1.12;letter-spacing:-.02em;margin:0 0 14px}
.lp .lbl{font-size:12px;font-weight:700;letter-spacing:.08em;text-transform:uppercase;color:var(--ac)}
.lp .case .in{padding-top:10px}.lp .casep{border-radius:18px;padding:30px;display:grid;grid-template-columns:1.1fr 1fr;gap:28px;background:⟦8⟧}
.lp .casep h2{font-size:28px;margin:8px 0 14px}.lp .casep .body{color:#45455a;margin:0 0 14px}
.lp .quote{background:#fff;border-radius:12px;padding:14px 16px;display:grid;grid-template-columns:44px 1fr;gap:12px;border-left:4px solid var(--ac)}
.lp .av{width:44px;height:44px;border-radius:50%;display:grid;place-items:center;color:#fff;font-weight:800;background:var(--ac)}
.lp .quote p{margin:0 0 6px;font-size:14px}.lp .quote small{color:#6a6a7a}
.lp .steps4{display:grid;grid-template-columns:1fr 1fr;gap:10px;align-content:start}
.lp .stepc{background:#fff;border-radius:12px;padding:14px;display:grid;gap:4px}.lp .stepc .n{font-size:11px;font-weight:700;color:#6e6e82}
.lp .stepc b{font-size:24px;letter-spacing:-.02em;line-height:1.15}.lp .stepc span{font-size:12px;color:#555}
.lp .stepc.win{background:var(--ac);color:#fff}.lp .stepc.win span,.lp .stepc.win .n{color:rgb(255 255 255/.85)}
.lp .asset .in{padding-top:26px;padding-bottom:26px}.lp .assetp{display:grid;grid-template-columns:220px minmax(0,1fr) 340px;gap:26px;align-items:center;border:1px solid #ececf2;border-radius:18px;padding:24px}
.lp .cover{height:270px;border-radius:8px 12px 12px 8px;color:#fff;padding:20px 18px;display:flex;flex-direction:column;justify-content:space-between;box-shadow:8px 10px 0 rgb(0 0 0/.08),inset 6px 0 0 rgb(0 0 0/.18);position:relative;overflow:hidden;background:linear-gradient(160deg,var(--ac2),var(--ac))}
.lp .cover .ed{font-size:11px;font-weight:800;letter-spacing:.08em;text-transform:uppercase;opacity:.9}.lp .cover b{font-size:22px;line-height:1.1;letter-spacing:-.02em}
.lp .cover .meta{font-size:11px;opacity:.85}.lp .cover .mk{position:absolute;right:-30px;bottom:-30px;width:150px;height:150px;border-radius:50%;background:rgb(255 255 255/.12)}
.lp .asset h3,.lp .asset h2.at{margin:0 0 8px;font-size:24px;letter-spacing:-.02em;line-height:1.15}.lp .asset ul{margin:0;padding-left:18px;color:#45455a;display:grid;gap:4px}
.lp .form{background:#f7f7fb;border-radius:12px;padding:16px;display:grid;gap:8px;margin:0}.lp .form b{font-size:15px}
.lp .form label{display:grid;gap:4px;font-size:12px;color:#45455a}
.lp .form input,.lp .form select{font:inherit;font-size:13px;background:#fff;border:1px solid #e3e3ea;border-radius:8px;padding:9px 10px;color:#12121a;width:100%}
.lp .form .cta1{width:100%;text-align:center;border-radius:9px;padding:11px}.lp .form .nt{font-size:12px;color:#6a6a7a}
.lp .ok{background:#e7f5ee;color:#13795b;padding:14px;border-radius:10px;font-weight:600}
.lp .formsec .in{display:grid;grid-template-columns:minmax(0,1fr) 400px;gap:36px;align-items:start}.lp .formsec.solo .in{grid-template-columns:minmax(0,560px);justify-content:center}
.lp .cards{display:grid;grid-template-columns:repeat(auto-fit,minmax(220px,1fr));gap:14px;margin-top:8px}
.lp .card{background:#fff;border:1px solid #ececf2;border-radius:14px;padding:20px;display:grid;gap:6px;align-content:start}
.lp .card .num{width:30px;height:30px;border-radius:9px;background:var(--acs);color:var(--ac);font-weight:800;display:grid;place-items:center;font-size:13px}
.lp .card h3{margin:0;font-size:17px;letter-spacing:-.01em}.lp .card p{margin:0;color:#55556a;font-size:14px}
.lp .big{font-size:40px;font-weight:800;letter-spacing:-.03em;color:var(--ac);line-height:1.05}
.lp .tk{list-style:none;padding:0;margin:0;display:grid;gap:10px}.lp .tk li{display:flex;gap:10px;align-items:flex-start;color:#33334a}
.lp .tk li:before{content:"✓";flex:0 0 22px;height:22px;border-radius:11px;background:var(--acs);color:var(--ac);font-weight:800;font-size:12px;display:grid;place-items:center;margin-top:1px}
.lp .qbig{max-width:820px;margin:0 auto;text-align:center}.lp .qbig blockquote{margin:0 0 16px;font-size:26px;line-height:1.35;letter-spacing:-.01em;font-family:'⟦head⟧',Inter,sans-serif;font-weight:700}
.lp .qbig .who{display:inline-flex;gap:10px;align-items:center;color:#55556a;font-size:14px}.lp .qbig .av{width:36px;height:36px;font-size:13px}
.lp table{border-collapse:collapse;width:100%;font-size:14px}.lp td,.lp th{padding:12px;border-bottom:1px solid #ececf2;text-align:left}.lp th{font-size:12px;color:#6a6a7a;text-transform:uppercase;letter-spacing:.06em}
.lp td.us{color:var(--ac);font-weight:700}
.lp details{border-bottom:1px solid #ececf2;padding:12px 0}.lp summary{font-weight:600;cursor:pointer}.lp details p{color:#55556a;margin:8px 0 0}
.lp .foot{background:var(--ac);color:#fff;text-align:center;margin-top:10px}.lp .foot .in{padding-top:40px;padding-bottom:40px}.lp .foot h2{margin:0 0 14px}
.lp .foot .cta1{background:#fff;color:var(--ac)!important}
.lp .secSub{color:#55556a;font-size:16px;margin:-6px 0 22px;max-width:60ch}.lp .eyebrow,.lp h1 .hl,.lp .lbl,.lp .card .num,.lp td.us,.lp .big{color:var(--act)}.lp .cta1,.lp .cta1:visited{color:var(--on)!important}.lp .foot,.lp .stepc.win,.lp .stepc.win span,.lp .stepc.win .n{color:var(--on)}
.lp a:focus-visible,.lp button:focus-visible,.lp summary:focus-visible{outline:3px solid var(--act);outline-offset:3px;border-radius:6px}.lp input:focus-visible,.lp select:focus-visible{outline:2px solid var(--act);outline-offset:1px}
.lp .soft{background:#fafafc}.lp .muted{color:#6a6a7a;font-size:14px}.lp .note2{color:#6e6e82;font-size:13px}
.lp .pfoot .in{padding-top:28px;padding-bottom:28px;color:#6e6e82;font-size:12px;border-top:1px solid #f0f0f4}
.lp .tok{background:#efe9ff;color:#6d3fd6;border-radius:6px;padding:0 6px;box-shadow:inset 0 0 0 1px #d9ccff}
.lp mark.pz{background:rgba(124,58,237,.10);color:inherit;border-radius:5px;box-shadow:0 0 0 1px rgba(124,58,237,.38);padding:0 3px}.lp mark.fb{background:#fef3c7;box-shadow:0 0 0 1px #f59e0b}.lp mark.ai{background:rgba(11,125,85,.07);box-shadow:none;outline:1.5px dashed #0b7d55;outline-offset:1px}
.lp [data-sid]{position:relative}.lp.showchg .chg:before{content:"";position:absolute;inset:0;border:2px dashed var(--vc);z-index:4;pointer-events:none}
.lp.showchg .chg:after{content:"Changed";position:absolute;top:8px;right:8px;z-index:5;background:var(--vc);color:#fff;font-size:11px;font-weight:700;border-radius:6px;padding:2px 8px}
.lp .isHidden{opacity:.35}
@container lp (max-width:720px){
.lp{font-size:14px}.lp .in{padding:0 18px}.lp .nav .in{padding-top:12px;padding-bottom:12px}.lp .pills{display:none}
.lp .hero .in{grid-template-columns:minmax(0,1fr);padding-top:28px;padding-bottom:28px;gap:22px}.lp h1{font-size:30px}.lp .heroSub{font-size:15px}
.lp .heroBg .illo{max-width:100%;width:100%;height:200px;opacity:.35}
.lp .logos .in{padding-top:20px;padding-bottom:20px}.lp .logos .row{justify-content:center;gap:12px 18px}.lp .wm{font-size:15px}
.lp .case .in{padding:8px 14px 0}.lp .casep{padding:18px;grid-template-columns:minmax(0,1fr)}.lp .casep h2,.lp h2{font-size:22px}
.lp .asset .in{padding:18px 14px}.lp .assetp{grid-template-columns:minmax(0,1fr);padding:16px}.lp .cover{height:200px}
.lp .kpi b{font-size:16px}.lp .stepc b{font-size:20px}.lp .formsec .in{grid-template-columns:minmax(0,1fr)}.lp .sec .in{padding-top:30px;padding-bottom:30px}
.lp .qbig blockquote{font-size:20px}.lp .big{font-size:32px}.lp .navcta{padding:7px 11px;font-size:12px}}
⟦9⟧⟦polish⟧⟦theme⟧"#;
