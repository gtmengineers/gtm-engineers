//! The two human reviews, enforced on the server (the app's `lib/server/review-gate.ts`, SPEC decision 7):
//!
//! 1. Outline approval before writing: a page only leaves the brief for writing once its outline was approved.
//! 2. Draft approval before publishing: a page only becomes approved/pr/published from a draft that was reviewed, and
//!    only by someone whose access on Search is "approve".
//!
//! The browser refuses both too, but that's a convenience: a request made with curl, an old tab or a script skips it.
//! These pure functions are the rule, called from PUT /api/state, POST /api/search/jobs and POST /api/search/publish.
//! They read the saved Search workspace (`company_state` key `search`), so they need no table of their own.

use serde_json::{Value, json};

/// What the customer is told. Plain, no internals.
pub const OUTLINE_REFUSED: &str =
    "The outline hasn't been approved yet. Approve it before the writing starts.";
pub const DRAFT_REFUSED: &str =
    "The draft hasn't been approved yet. Approve it before it's published.";
pub const ROLE_REFUSED: &str = "You need approve access on Search for this";

/// A refusal: which gate ("outline", "draft" or "role"), the words, and the page when there is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub gate: &'static str,
    pub reason: &'static str,
    pub page_id: Option<String>,
}
impl Refused {
    fn new(gate: &'static str, reason: &'static str, page: Option<&str>) -> Self {
        Refused {
            gate,
            reason,
            page_id: page.filter(|p| !p.is_empty()).map(str::to_owned),
        }
    }
    /// The 403 body: `{ error, refused, pageId? }`.
    pub fn body(&self) -> Value {
        let mut v = json!({ "error": self.reason, "refused": self.gate });
        if let Some(p) = &self.page_id {
            v["pageId"] = json!(p);
        }
        v
    }
}
pub type Gate = Result<(), Refused>;

/// States that mean "the writing has started or the page is past it".
const WRITE_STATES: [&str; 2] = ["writing", "waiting_claude"];
/// States that mean "the draft was approved".
const PUBLISHED_STATES: [&str; 3] = ["approved", "pr", "published"];
/// A draft exists and is being looked at: the only place the draft approval may come from.
const REVIEW_STATES: [&str; 2] = ["review", "changes"];

fn st(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
/// JavaScript truthiness for the outline field (`!!p.outline`).
fn truthy(v: &Value) -> bool {
    crate::toolkit::js::truthy(v)
}

/// Outline approval is on unless the workspace turned it off on purpose (unset = on).
pub fn outline_check_on(doc: Option<&Value>) -> bool {
    doc.is_none_or(|d| d.pointer("/checks/outline") != Some(&Value::Bool(false)))
}
/// The document's pages (objects only).
pub fn pages_of(doc: Option<&Value>) -> Vec<&Value> {
    doc.and_then(|d| d.get("pages"))
        .and_then(Value::as_array)
        .map(|a| a.iter().filter(|x| x.is_object()).collect())
        .unwrap_or_default()
}
pub fn page_by_id<'a>(doc: Option<&'a Value>, id: &str) -> Option<&'a Value> {
    pages_of(doc).into_iter().find(|p| st(&p["id"]) == id)
}
/// May this person approve a review step at all? (level "approve" on Search.)
pub fn can_approve(level: &str) -> bool {
    level == "approve"
}
/// The page's outline is in and nobody approved it, so nothing may be written from it yet.
pub fn outline_waiting(doc: Option<&Value>, p: Option<&Value>) -> bool {
    let Some(p) = p else { return false };
    outline_check_on(doc) && truthy(&p["outline"]) && p["briefOk"] != Value::Bool(true)
}

/// A job the browser asks for: only `draft` (the outline → write step) is gated.
pub fn check_job_gate(doc: Option<&Value>, kind: &str, page_ref: &str) -> Gate {
    if kind != "draft" {
        return Ok(());
    }
    let Some(p) = page_by_id(doc, page_ref) else {
        return Ok(());
    };
    if outline_waiting(doc, Some(p)) {
        Err(Refused::new("outline", OUTLINE_REFUSED, Some(page_ref)))
    } else {
        Ok(())
    }
}

/// Publishing (a pull request, a Webflow item, a WordPress draft) only after the draft was approved.
pub fn check_publish_gate(doc: Option<&Value>, page_id: &str, level: &str) -> Gate {
    if !can_approve(level) {
        return Err(Refused::new("role", ROLE_REFUSED, Some(page_id)));
    }
    let Some(p) = page_by_id(doc, page_id) else {
        return Ok(());
    };
    if PUBLISHED_STATES.contains(&st(&p["state"])) {
        Ok(())
    } else {
        Err(Refused::new("draft", DRAFT_REFUSED, Some(page_id)))
    }
}

/// The whole workspace document on its way into the database, compared page by page with what is stored: no page
/// moves past either review by writing the state it wants, and only someone who may approve sets an approval or
/// changes the review settings.
pub fn check_state_write(before: Option<&Value>, after: Option<&Value>, level: &str) -> Gate {
    let ok = can_approve(level);
    if let (Some(b), Some(a)) = (before, after)
        && b.get("checks").unwrap_or(&Value::Null) != a.get("checks").unwrap_or(&Value::Null)
        && !ok
    {
        return Err(Refused::new("role", ROLE_REFUSED, None));
    }
    let stored = pages_of(before);
    let knows_its_pages = !stored.is_empty();
    for p in pages_of(after) {
        let id = st(&p["id"]);
        if id.is_empty() {
            continue;
        }
        let Some(was) = stored.iter().find(|x| st(&x["id"]) == id) else {
            // An id this workspace has never stored may only arrive before the first review.
            let to = st(&p["state"]);
            let published = PUBLISHED_STATES.contains(&to);
            if knows_its_pages
                && (WRITE_STATES.contains(&to) || REVIEW_STATES.contains(&to) || published)
            {
                return Err(if published {
                    Refused::new("draft", DRAFT_REFUSED, Some(id))
                } else {
                    Refused::new("outline", OUTLINE_REFUSED, Some(id))
                });
            }
            if p["briefOk"] == Value::Bool(true) && !ok {
                return Err(Refused::new("role", ROLE_REFUSED, Some(id)));
            }
            continue;
        };
        let (from, to) = (st(&was["state"]), st(&p["state"]));
        let ok_now = p["briefOk"] == Value::Bool(true);
        let ok_was = was["briefOk"] == Value::Bool(true);
        if ok_now && !ok_was && !ok {
            return Err(Refused::new("role", ROLE_REFUSED, Some(id)));
        }
        let approved_now = ok_was || (ok_now && ok);
        let outline = match &p["outline"] {
            Value::Null => &was["outline"],
            o => o,
        };
        if WRITE_STATES.contains(&to)
            && !WRITE_STATES.contains(&from)
            && outline_check_on(before)
            && truthy(outline)
            && !approved_now
        {
            return Err(Refused::new("outline", OUTLINE_REFUSED, Some(id)));
        }
        if PUBLISHED_STATES.contains(&to) && to != from {
            if !REVIEW_STATES.contains(&from) && !PUBLISHED_STATES.contains(&from) {
                return Err(Refused::new("draft", DRAFT_REFUSED, Some(id)));
            }
            if !ok {
                return Err(Refused::new("role", ROLE_REFUSED, Some(id)));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc(pages: Value) -> Value {
        json!({ "pages": pages })
    }
    #[test]
    fn outline_gate_on_jobs() {
        let d = doc(json!([{ "id": "p1", "outline": ["a"], "briefOk": false }]));
        assert_eq!(
            check_job_gate(Some(&d), "draft", "p1")
                .expect_err("refused")
                .gate,
            "outline"
        );
        assert!(check_job_gate(Some(&d), "serp", "p1").is_ok());
        assert!(check_job_gate(Some(&d), "draft", "nope").is_ok());
        let off =
            json!({ "checks": { "outline": false }, "pages": [{ "id": "p1", "outline": ["a"] }] });
        assert!(check_job_gate(Some(&off), "draft", "p1").is_ok());
    }
    #[test]
    fn draft_gate_on_publish() {
        let d = doc(json!([{ "id": "p1", "state": "review" }, { "id": "p2", "state": "pr" }]));
        assert_eq!(
            check_publish_gate(Some(&d), "p1", "approve")
                .expect_err("refused")
                .gate,
            "draft"
        );
        assert!(check_publish_gate(Some(&d), "p2", "approve").is_ok());
        assert_eq!(
            check_publish_gate(Some(&d), "p2", "edit")
                .expect_err("refused")
                .gate,
            "role"
        );
    }
    #[test]
    fn saved_document() {
        let before = doc(
            json!([{ "id": "p1", "state": "brief", "outline": ["a"] }, { "id": "p2", "state": "review" }]),
        );
        let write =
            doc(json!([{ "id": "p1", "state": "writing" }, { "id": "p2", "state": "review" }]));
        assert_eq!(
            check_state_write(Some(&before), Some(&write), "approve")
                .expect_err("refused")
                .gate,
            "outline"
        );
        let publish =
            doc(json!([{ "id": "p1", "state": "brief" }, { "id": "p2", "state": "approved" }]));
        assert!(check_state_write(Some(&before), Some(&publish), "approve").is_ok());
        assert_eq!(
            check_state_write(Some(&before), Some(&publish), "edit")
                .expect_err("refused")
                .gate,
            "role"
        );
        let renamed = doc(json!([{ "id": "p9", "state": "published" }]));
        assert_eq!(
            check_state_write(Some(&before), Some(&renamed), "approve")
                .expect_err("refused")
                .gate,
            "draft"
        );
        assert!(check_state_write(None, Some(&renamed), "view").is_ok());
    }
}
