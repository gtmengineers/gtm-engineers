//! The lead form (fields, hidden inputs, thanks and ebook delivery) and the form section (Node `lib/lp-render/form.ts`).

use super::helpers::{esc, field_name, js_str, js_trim, lines, link, tpl, truthy};
use super::text::{e, w, wrap};
use super::types::Ctx;
use crate::layouts::layout_of;
use crate::tags::strip_hl;
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

static OPTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\(([^)]+/[^)]+)\)").expect("re"));
static PAREN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\(.*\)").expect("re"));
static EMAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)email").expect("re"));

pub fn form_inner(
    s: &Value,
    c: &Ctx,
    title_key: &str,
    fields_key: &str,
    button_key: &str,
    note_key: &str,
) -> String {
    let fo = &c.o["form"];
    let action = if fo.is_object() {
        js_str(&fo["action"])
    } else {
        "#".to_string()
    };
    let sent = truthy(&fo["sent"]);
    let disabled = truthy(&fo["disabled"]);
    let title = e(&w(s, title_key, c), c);
    if sent && truthy(&s["f"]["_read"]) {
        let ed = if truthy(&s["f"]["_ed"]) {
            js_str(&s["f"]["_ed"])
        } else {
            "playbook".into()
        };
        let pdf = if truthy(&s["f"]["_pdf"]) {
            format!(
                r#"<a class="cta2" style="text-align:center" href="{}">Download PDF</a>"#,
                esc(&link(&js_str(&s["f"]["_pdf"]), "#"))
            )
        } else {
            String::new()
        };
        return format!(
            r#"<div class="form"><b>{title}</b><div class="ok">Thanks, it’s yours.</div><a class="cta1" href="{}" target="_blank" rel="noopener">Read the {}</a>{pdf}</div>"#,
            esc(&link(&js_str(&s["f"]["_read"]), "#")),
            esc(&ed)
        );
    }
    if sent {
        return format!(
            r#"<div class="form"><b>{title}</b><div class="ok">Thanks, we’ve got it. We’ll be in touch shortly.</div></div>"#
        );
    }
    let company = c.o["account"]["name"].as_str().filter(|x| !x.is_empty());
    let dis = if disabled { " disabled" } else { "" };
    let fields: String = lines(&w(s, fields_key, c))
        .iter()
        .take(8)
        .map(|lab0| {
            let lab = strip_hl(lab0);
            let opts: Option<Vec<String>> = OPTS.captures(&lab).map(|m| m[1].split('/').map(|x| js_trim(x).to_string()).filter(|x| !x.is_empty()).collect());
            let name = field_name(&lab);
            let label = esc(js_trim(&PAREN.replace(&lab, "")));
            let email = EMAIL.is_match(&lab);
            let val = match company {
                Some(co) if name == "company" => format!(r#" value="{}""#, esc(co)),
                _ => String::new(),
            };
            match opts {
                Some(op) => format!(r#"<label>{label}<select name="{name}" required{dis}>{}</select></label>"#, op.iter().map(|x| format!("<option>{}</option>", esc(x))).collect::<String>()),
                None => format!(
                    r#"<label>{label}<input name="{name}" type="{}"{} maxlength="5000"{val}{dis}></label>"#,
                    if email { "email" } else { "text" },
                    if email { r#" required autocomplete="email""# } else { "" }
                ),
            }
        })
        .collect();
    let hidden: String = fo["hidden"].as_object().map_or(String::new(), |h| {
        h.iter()
            .map(|(k, x)| {
                format!(
                    r#"<input type="hidden" name="{}" value="{}">"#,
                    esc(k),
                    esc(&js_str(x))
                )
            })
            .collect()
    });
    let btn = w(s, button_key, c);
    let note = w(s, note_key, c);
    tpl(
        X_24,
        &[
            ("0", &esc(&action)),
            ("1", &title),
            ("fields", &fields),
            ("hidden", &hidden),
            ("2", dis),
            ("3", &e(if btn.is_empty() { "Send" } else { &btn }, c)),
            (
                "4",
                &if note.is_empty() {
                    String::new()
                } else {
                    format!(r#"<div class="nt">{}</div>"#, e(&note, c))
                },
            ),
        ],
    )
}
pub fn form_sec(s: &Value, c: &Ctx, side: Option<&Value>) -> String {
    let left = side.map_or(String::new(), |sd| {
        format!(
            "<div><h2>{}</h2><ul class=\"tk\">{}</ul></div>",
            e(&w(sd, "title", c), c),
            lines(&w(sd, "items", c))
                .iter()
                .map(|x| format!("<li>{}</li>", e(x, c)))
                .collect::<String>()
        )
    });
    let fi = form_inner(s, c, "title", "fields", "button", "note");
    let body = if layout_of(s) == "band" {
        format!(r#"<div class="fcard">{fi}</div>"#)
    } else {
        fi
    };
    wrap(
        s,
        c,
        &format!("sec formsec{}", if side.is_some() { "" } else { " solo" }),
        &format!(r#"<div class="in">{left}{body}</div>"#),
        r#" id="form""#,
        None,
    )
}

pub(crate) const X_24: &str = r#"<!--lp-form--><form class="form" method="post" action="⟦0⟧"><b>⟦1⟧</b>⟦fields⟧⟦hidden⟧<input name="website" tabindex="-1" autocomplete="off" style="position:absolute;left:-9999px" aria-hidden="true"><button class="cta1" type="submit"⟦2⟧>⟦3⟧</button>⟦4⟧</form><!--/lp-form-->"#;
