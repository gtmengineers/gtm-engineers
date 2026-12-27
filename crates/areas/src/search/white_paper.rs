//! A written white paper becomes an ebook and an editable report download page.
use super::{jre, s};
use serde_json::{Value, json};
fn cut(t: &str, n: usize) -> String {
    crate::toolkit::js::slice(t, n)
}
pub fn plain(t: &str) -> String {
    let t = jre(r"!\[[^\]]*\]\([^)]*\)", "").replace_all(t, "");
    let t = jre(r"\[([^\]]+)\]\([^)]*\)", "").replace_all(&t, "$1");
    let t = jre(r"\*\*([^*]+)\*\*|__([^_]+)__", "").replace_all(&t, "$1$2");
    let t = jre(r"(^|\s)[*_]([^*_\n]+)[*_]", "").replace_all(&t, "$1$2");
    let t = jre(r"`([^`]+)`", "").replace_all(&t, "$1");
    let t = jre(r"^\s*[-*+]\s+", "m").replace_all(&t, "• ");
    let t = jre(r"^#{3,6}\s+", "m").replace_all(&t, "");
    let t = jre(r"<[^>]*>", "").replace_all(&t, "");
    jre(r"\n{3,}", "").replace_all(&t, "\n\n").trim().into()
}
pub fn ebook_from_draft(md: &str, fallback: &str) -> Value {
    let text = md.replace('\r', "");
    let h1 = jre(r"^#\s+(.+)$", "m")
        .captures(&text)
        .map(|c| c[1].trim().to_owned());
    let title = h1
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(if fallback.is_empty() {
            "White paper"
        } else {
            fallback
        });
    let title = cut(&jre("[*_`]", "").replace_all(title, ""), 160);
    let body = if h1.is_some() {
        jre(r"^#\s+.+$", "m").replace(&text, "").into_owned()
    } else {
        text
    };
    let parts: Vec<_> = jre(r"^##\s+", "m")
        .split(&body)
        .map(str::to_owned)
        .collect();
    let intro = plain(parts.first().map(String::as_str).unwrap_or(""));
    let subtitle = cut(
        &intro
            .char_indices()
            .find(|(i, c)| c.is_whitespace() && intro[..*i].ends_with(['.', '!', '?']))
            .map(|(i, _)| intro[..i].to_owned())
            .unwrap_or(intro.clone()),
        200,
    );
    let mut blocks = vec![json!({"kind":"cover","title":title,"text":subtitle})];
    if !intro.is_empty() {
        blocks.push(json!({"kind":"intro","title":"Introduction","text":cut(&intro,6000)}));
    }
    let chapters: Vec<_> = parts
        .iter()
        .skip(1)
        .filter_map(|p| {
            let (t, b) = p.split_once('\n').unwrap_or((p, ""));
            let title = cut(&plain(t), 160);
            if title.is_empty() {
                None
            } else {
                Some(json!({"kind":"chapter","title":title,"text":cut(&plain(b),6000)}))
            }
        })
        .take(30)
        .collect();
    if !chapters.is_empty() {
        blocks.extend(chapters);
    } else if intro.is_empty() {
        blocks.push(json!({"kind":"chapter","title":title,"text":cut(&plain(&body),6000)}));
    }
    json!({"title":title,"subtitle":subtitle,"blocks":blocks})
}
pub fn download_sections(e: &Value, id: &str, meta: &str) -> Value {
    let inside: Vec<_> = e["blocks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| x["kind"] == "chapter")
        .map(|x| s(&x["title"]))
        .filter(|x| !x.is_empty())
        .take(5)
        .collect();
    let mut out = vec![
        json!({"id":"wp_hero","kind":"hero","layout":"ebook","f":{"eyebrow":"White paper","headline":e["title"],"sub":e["subtitle"],"button":"Get the white paper","link":"#wp_get","note":"","meta":meta}}),
    ];
    if inside.len() >= 2 {
        out.push(json!({"id":"wp_inside","kind":"takeaways","f":{"title":"What’s inside","items":inside.join("\n")}}));
    }
    out.push(json!({"id":"wp_get","kind":"asset","f":{"edition":"White paper","title":e["title"],"items":inside.iter().take(4).cloned().collect::<Vec<_>>().join("\n"),"meta":meta,"form_title":"Get your copy","fields":"Work email\nCompany","button":"Send me the white paper","asset":id}}));
    json!(out)
}
pub async fn create(
    lp: &crate::abm_lp::Lp,
    company: &str,
    text: &str,
    title: &str,
) -> Result<Value, crate::abm_lp::LpError> {
    let e = ebook_from_draft(text, title);
    let meta = format!("{} · White paper", chrono::Local::now().format("%Y"));
    let mut draft = e.clone();
    draft["meta"] = json!(meta);
    let ebook = crate::abm_lp::proof::create_ebook(lp, company, &draft).await?;
    let page = crate::abm_lp::pages::create_page(
        lp,
        company,
        &json!({"template":"report","name":format!("{} · download",cut(&s(&e["title"]),60))}),
    )
    .await?;
    let ebook_id = s(&ebook["id"]);
    let page_id = s(&page["id"]);
    crate::abm_lp::pages::save_page(lp,company,&page_id,&json!({"sections":download_sections(&e,&ebook_id,&meta),"seo":{"title":cut(&s(&e["title"]),90),"description":cut(&s(&e["subtitle"]),200)},"rev":page["rev"]})).await?;
    Ok(
        json!({"ebookId":ebook_id,"pageId":page_id,"pdf":format!("/pages/ebooks/{ebook_id}"),"page":format!("/pages/{page_id}")}),
    )
}
