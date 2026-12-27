//! A newsletter through the customer's own Mailchimp or Kit: every call here goes the whole way through the action map
//! to a fake Composio, which answers for the tool in the tool's own shapes (a 204 has no body).
use crate::tests_sends_once::{World, lost, post, world};
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use serde_json::{Value, json};
use tower::ServiceExt;
use wiremock::{
    Mock, ResponseTemplate,
    matchers::{method, path},
};

const MC: &str = "https://us20.api.mailchimp.com/3.0";
const KIT: &str = "https://api.kit.com/v4";

/// One call the tool saw: "METHOD address", its body and its query.
type Call = (String, Value, Value);

/// The fake: `answer` gives the tool's status and body for "METHOD address"; None loses the answer.
async fn tool(w: &World, answer: impl Fn(&str) -> Option<(u16, Value)> + Send + Sync + 'static) {
    Mock::given(method("GET"))
        .and(path("/api/v3/connected_accounts/ca_1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": "ca_1",
            "state": { "authScheme": "OAUTH2", "val": { "status": "ACTIVE", "subdomain": "us20" } } })))
        .mount(&w.net)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v3/tools/execute/proxy"))
        .respond_with(move |r: &wiremock::Request| {
            let b: Value = serde_json::from_slice(&r.body).expect("json");
            assert_eq!(b["connected_account_id"], "ca_1");
            match answer(&name(&b)) {
                Some((status, data)) => ResponseTemplate::new(200)
                    .set_body_json(json!({ "status": status, "data": data, "headers": {} })),
                None => lost(),
            }
        })
        .mount(&w.net)
        .await;
}
fn name(b: &Value) -> String {
    let s = |k: &str| b[k].as_str().unwrap_or("").to_owned();
    format!("{} {}", s("method"), s("endpoint"))
}
async fn calls(w: &World) -> Vec<Call> {
    let all = w.net.received_requests().await.expect("requests");
    all.iter()
        .filter(|r| r.url.path().ends_with("/proxy"))
        .map(|r| {
            let b: Value = serde_json::from_slice(&r.body).expect("json");
            (name(&b), b["body"].clone(), b["parameters"].clone())
        })
        .collect()
}
async fn get(w: &World, uri: &str) -> (StatusCode, Value) {
    let req = Request::builder()
        .uri(uri)
        .header("host", "app.test")
        .body(Body::empty())
        .expect("req");
    let r = w.app.clone().oneshot(req).await.expect("res");
    let st = r.status();
    let b = axum::body::to_bytes(r.into_body(), 1 << 22)
        .await
        .expect("body");
    (st, serde_json::from_slice(&b).unwrap_or(Value::Null))
}
fn issue(tool: &str, action: &str) -> Value {
    let at = (chrono::Utc::now() + chrono::Duration::hours(3)).to_rfc3339();
    json!({ "action": action, "tool": tool, "issueId": "iss_1", "campaignId": "", "listId": "l1", "segmentId": "77", "subject": "December",
        "preview": "What's new", "title": "December issue", "fromName": "Fernway", "replyTo": "hi@fernway.com", "html": "<p>Hello</p>", "sendAt": at })
}
/// A campaign as Mailchimp reads it back.
fn campaign(status: &str, list: &str, segment: Option<u32>) -> Value {
    let mut r = json!({ "list_id": list, "segment_opts": { "match": "any" }, "segments": { "targets": [], "excluded": [] } });
    if let Some(s) = segment {
        r["segment_opts"] = json!({ "saved_segment_id": s, "match": "all" });
        r["segments"]["targets"] = json!([{ "id": s.to_string(), "type": "saved" }]);
    }
    json!({ "id": "c1", "status": status, "recipients": r })
}
/// Mailchimp doing everything it's asked.
fn mailchimp(call: &str) -> Option<(u16, Value)> {
    Some(match call.strip_prefix("POST ") {
        Some(x) if x == format!("{MC}/campaigns") => (200, json!({ "id": "c1", "web_id": 5 })),
        Some(_) => (204, Value::Null),
        None if call.starts_with("GET ") => (200, campaign("save", "l1", Some(77))),
        None => (200, json!({ "id": "c1" })),
    })
}

#[tokio::test]
async fn mailchimp_lists_and_segments() {
    let Some(w) = world("mailchimp").await else {
        return;
    };
    tool(&w, |c| {
        Some(if c.ends_with("/lists") {
            (200, json!({ "lists": [{ "id": "l1", "name": "Customers", "stats": { "member_count": 420 } }], "total_items": 1 }))
        } else {
            (200, json!({ "segments": [{ "id": 77, "name": "Active", "member_count": 60 }], "list_id": "l1" }))
        })
    })
    .await;
    let (st, v) = get(&w, "/api/newsletter?what=audiences").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        v,
        json!({ "tool": "mailchimp", "name": "Mailchimp", "lists": [{ "id": "l1", "name": "Customers", "count": 420.0 }],
            "segments": [{ "id": "77", "name": "Active", "count": 60.0, "listId": "l1" }] })
    );
    let count = json!([{ "type": "query", "name": "count", "value": "100" }]);
    assert_eq!(
        calls(&w).await,
        [
            (format!("GET {MC}/lists"), Value::Null, count.clone()),
            (format!("GET {MC}/lists/l1/segments"), Value::Null, count),
        ]
    );
}

#[tokio::test]
async fn mailchimp_create_content_schedule_then_off() {
    let Some(w) = world("mailchimp").await else {
        return;
    };
    tool(&w, mailchimp).await;
    let b = issue("mailchimp", "push");
    let (st, v) = post(&w.app, "/api/newsletter", &b).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (&v["state"], &v["campaignId"]),
        (&json!("scheduled"), &json!("c1"))
    );
    let got = calls(&w).await;
    let at = v["sendAt"].clone();
    assert_eq!(
        got.iter()
            .map(|c| (c.0.clone(), c.1.clone()))
            .collect::<Vec<_>>(),
        [
            (
                format!("POST {MC}/campaigns"),
                json!({ "type": "regular", "recipients": { "list_id": "l1", "segment_opts": { "saved_segment_id": 77 } },
                    "settings": { "subject_line": "December", "preview_text": "What's new", "title": "December issue", "from_name": "Fernway", "reply_to": "hi@fernway.com" } })
            ),
            (
                format!("PUT {MC}/campaigns/c1/content"),
                json!({ "html": "<p>Hello</p>" })
            ),
            (
                format!("POST {MC}/campaigns/c1/actions/schedule"),
                json!({ "schedule_time": at })
            ),
        ]
    );
    // The same press again: the campaign is updated, never made or scheduled twice.
    let (st, v) = post(&w.app, "/api/newsletter", &b).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let again = calls(&w).await;
    assert_eq!(
        again[3..].iter().map(|c| c.0.as_str()).collect::<Vec<_>>(),
        [
            format!("GET {MC}/campaigns/c1"),
            format!("PATCH {MC}/campaigns/c1"),
            format!("PUT {MC}/campaigns/c1/content"),
            format!("GET {MC}/campaigns/c1")
        ]
    );
    assert_eq!(again[4].1["settings"]["subject_line"], "December");
    assert_eq!(
        again[4].1["recipients"],
        Value::Null,
        "the same audience isn't written again"
    );
    let (st, v) = post(&w.app, "/api/newsletter", &issue("mailchimp", "unschedule")).await;
    assert_eq!((st, v), (StatusCode::OK, json!({ "ok": true })));
    let off = calls(&w).await;
    assert_eq!(
        off[7..],
        [(
            format!("POST {MC}/campaigns/c1/actions/unschedule"),
            Value::Null,
            Value::Null
        )]
    );
}

#[tokio::test]
async fn mailchimp_test_email() {
    let Some(w) = world("mailchimp").await else {
        return;
    };
    tool(&w, mailchimp).await;
    let mut b = issue("mailchimp", "test");
    b["emails"] = json!(["ann@fernway.com", "not an address"]);
    b["once"] = json!("press-1");
    for _ in 0..2 {
        let (st, v) = post(&w.app, "/api/newsletter", &b).await;
        assert_eq!(st, StatusCode::OK, "{v}");
        assert_eq!(v, json!({ "campaignId": "c1", "to": ["ann@fernway.com"] }));
    }
    let tests: Vec<Call> = calls(&w)
        .await
        .into_iter()
        .filter(|c| c.0.ends_with("/actions/test"))
        .collect();
    assert_eq!(
        tests,
        [(
            format!("POST {MC}/campaigns/c1/actions/test"),
            json!({ "test_emails": ["ann@fernway.com"], "send_type": "html" }),
            Value::Null
        )],
        "one press, one test"
    );
}

#[tokio::test]
async fn mailchimp_results() {
    let Some(w) = world("mailchimp").await else {
        return;
    };
    tool(&w, |c| {
        Some(if c.ends_with("/click-details") {
            (200, json!({ "urls_clicked": [{ "url": "https://fernway.com/a", "total_clicks": 9 }] }))
        } else if c.ends_with("/reports/c1") {
            (200, json!({ "id": "c1", "emails_sent": 100, "unsubscribed": 2, "bounces": { "hard_bounces": 1, "soft_bounces": 2, "syntax_errors": 0 },
                "opens": { "opens_total": 60, "unique_opens": 40 }, "clicks": { "clicks_total": 9, "unique_subscriber_clicks": 7 } }))
        } else {
            (404, json!({ "title": "Resource Not Found", "status": 404, "detail": "The requested resource could not be found." }))
        })
    })
    .await;
    let (st, v) = get(&w, "/api/newsletter?what=report&tool=mailchimp&campaign=c1").await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        v["report"],
        json!({ "sent": 100, "delivered": 97, "opens": 40, "clicks": 7, "unsubs": 2, "links": [{ "url": "https://fernway.com/a", "clicks": 9 }] })
    );
    assert_eq!(
        calls(&w).await[1].0,
        format!("GET {MC}/reports/c1/click-details")
    );
    let (st, v) = get(&w, "/api/newsletter?what=report&tool=mailchimp&campaign=c2").await;
    assert_eq!((st, v), (StatusCode::OK, json!({ "report": null })));
}

/// A free plan: the draft is there, the reason is in plain words, and trying again after an upgrade is allowed.
#[tokio::test]
async fn mailchimp_schedule_refused_on_a_free_plan() {
    let Some(w) = world("mailchimp").await else {
        return;
    };
    tool(&w, |c| {
        if c.ends_with("/actions/schedule") {
            return Some((403, json!({ "type": "https://mailchimp.com/developer/marketing/docs/errors/", "title": "Authorization Failure",
                "status": 403, "detail": "User does not have access to the requested operation", "instance": "i-1" })));
        }
        mailchimp(c)
    })
    .await;
    let b = issue("mailchimp", "push");
    for n in 1..=2 {
        let (st, v) = post(&w.app, "/api/newsletter", &b).await;
        assert_eq!(st, StatusCode::OK, "{v}");
        assert_eq!(
            (&v["state"], &v["campaignId"]),
            (&json!("draft"), &json!("c1"))
        );
        assert_eq!(
            v["note"],
            "Saved as a draft in Mailchimp; it couldn't be scheduled (scheduling needs a paid Mailchimp plan and a Mailchimp user who can send). Send it from Mailchimp."
        );
        let asked = w.hits(|_, b| name(b).ends_with("/actions/schedule")).await;
        assert_eq!(asked, n, "a sure no can be tried again");
    }
}

/// Mailchimp's own reason reaches the person when it isn't about the plan.
#[tokio::test]
async fn mailchimp_schedule_refused_for_another_reason() {
    let Some(w) = world("mailchimp").await else {
        return;
    };
    tool(&w, |c| {
        if c.ends_with("/actions/schedule") {
            return Some((400, json!({ "type": "https://mailchimp.com/developer/marketing/docs/errors/", "title": "Bad Request",
                "status": 400, "detail": "Your Campaign is not ready to send." })));
        }
        mailchimp(c)
    })
    .await;
    let (_, v) = post(&w.app, "/api/newsletter", &issue("mailchimp", "push")).await;
    let note = v["note"].as_str().unwrap_or("");
    assert!(
        note.contains("Mailchimp said: Your Campaign is not ready to send."),
        "{v}"
    );
}

/// The schedule went out and its answer was lost, as a 5xx or as an empty answer: never sent again.
#[tokio::test]
async fn mailchimp_lost_schedule_is_never_repeated() {
    for empty in [false, true] {
        let Some(w) = world("mailchimp").await else {
            return;
        };
        if empty {
            Mock::given(path("/api/v3/tools/execute/proxy"))
                .and(wiremock::matchers::body_partial_json(
                    json!({ "endpoint": format!("{MC}/campaigns/c1/actions/schedule") }),
                ))
                .respond_with(ResponseTemplate::new(200))
                .with_priority(1)
                .mount(&w.net)
                .await;
        }
        tool(&w, |c| {
            if c.ends_with("/actions/schedule") {
                return None;
            }
            mailchimp(c)
        })
        .await;
        for _ in 0..2 {
            let (st, v) = post(&w.app, "/api/newsletter", &issue("mailchimp", "push")).await;
            assert_eq!(st, StatusCode::BAD_GATEWAY, "{v}");
            assert_eq!(v["code"], "unsure", "{v}");
        }
        let asked = w.hits(|_, b| name(b).ends_with("/actions/schedule")).await;
        assert_eq!(asked, 1, "empty answer: {empty}");
        assert_eq!(
            w.hits(|_, b| name(b) == format!("POST {MC}/campaigns"))
                .await,
            1
        );
    }
}

#[tokio::test]
async fn kit_segments_schedule_results_and_off() {
    let Some(w) = world("kit").await else { return };
    tool(&w, |c| {
        Some(match c.split_once(' ').expect("call").0 {
            "POST" => (201, json!({ "broadcast": { "id": 31, "subject": "December", "email_template": { "id": 2, "name": "Text only" } } })),
            "DELETE" => (204, Value::Null),
            _ if c.ends_with("/stats") => (200, json!({ "broadcast": { "id": 31, "stats": { "recipients": 200, "open_rate": 40.0, "click_rate": 5.0,
                "unsubscribes": 1, "total_clicks": 12, "status": "completed", "progress": 1.0 } } })),
            _ => (200, json!({ "segments": [{ "id": 14, "name": "Segment B", "created_at": "2023-02-17T11:43:55Z" }], "pagination": {} })),
        })
    })
    .await;
    let (_, v) = get(&w, "/api/newsletter?what=audiences").await;
    assert_eq!(
        v["segments"],
        json!([{ "id": "14", "name": "Segment B", "count": null }])
    );
    let mut b = issue("kit", "push");
    b["segmentId"] = json!("14");
    let (st, v) = post(&w.app, "/api/newsletter", &b).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (&v["state"], &v["campaignId"]),
        (&json!("scheduled"), &json!("31"))
    );
    let (_, r) = get(&w, "/api/newsletter?what=report&tool=kit&campaign=31").await;
    assert_eq!(
        r["report"],
        json!({ "sent": 200, "delivered": 200, "opens": 80, "clicks": 10, "unsubs": 1, "links": [] })
    );
    let (st, off) = post(&w.app, "/api/newsletter", &issue("kit", "unschedule")).await;
    assert_eq!((st, off), (StatusCode::OK, json!({ "ok": true })));
    let got: Vec<(String, Value)> = calls(&w).await.into_iter().map(|c| (c.0, c.1)).collect();
    assert_eq!(
        got,
        [
            (format!("GET {KIT}/segments"), Value::Null),
            (
                format!("POST {KIT}/broadcasts"),
                json!({ "subject": "December", "content": "<p>Hello</p>", "preview_text": "What's new", "description": "December issue", "public": false,
                    "send_at": v["sendAt"], "subscriber_filter": [{ "all": [{ "type": "segment", "ids": [14] }], "any": null, "none": null }] })
            ),
            (format!("GET {KIT}/broadcasts/31/stats"), Value::Null),
            (format!("DELETE {KIT}/broadcasts/31"), Value::Null),
        ]
    );
}

/// Kit won't take back what already started sending, and says so.
#[tokio::test]
async fn kit_says_why_it_cannot_take_an_issue_off() {
    let Some(w) = world("kit").await else { return };
    tool(&w, |c| {
        Some(if c.starts_with("DELETE") {
            (
                422,
                json!({ "errors": ["Broadcast has already started sending"] }),
            )
        } else {
            (201, json!({ "broadcast": { "id": 31 } }))
        })
    })
    .await;
    post(&w.app, "/api/newsletter", &issue("kit", "push")).await;
    let (st, v) = post(&w.app, "/api/newsletter", &issue("kit", "unschedule")).await;
    assert_eq!(st, StatusCode::BAD_GATEWAY);
    assert_eq!(
        v["error"],
        "Kit said: Broadcast has already started sending"
    );
}

/// An issue already scheduled to a segment (c1), then approved for the whole list. `off` answers the unschedule.
async fn to_the_whole_list(w: &World, off: Option<(u16, Value)>) -> (StatusCode, Value) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let made = AtomicUsize::new(0);
    tool(w, move |c| {
        if c == format!("POST {MC}/campaigns") {
            let n = made.fetch_add(1, Ordering::SeqCst) + 1;
            return Some((200, json!({ "id": format!("c{n}") })));
        }
        if c.ends_with("/actions/unschedule") {
            return off.clone();
        }
        if c == format!("GET {MC}/campaigns/c1") {
            return Some((200, campaign("schedule", "l1", Some(77))));
        }
        mailchimp(c)
    })
    .await;
    let (st, v) = post(&w.app, "/api/newsletter", &issue("mailchimp", "push")).await;
    assert_eq!(
        (st, &v["campaignId"]),
        (StatusCode::OK, &json!("c1")),
        "{v}"
    );
    let mut b = issue("mailchimp", "push");
    b["segmentId"] = json!("");
    b["campaignId"] = json!("c1");
    post(&w.app, "/api/newsletter", &b).await
}
async fn count(w: &World, call: &str) -> usize {
    calls(w).await.iter().filter(|c| c.0 == call).count()
}

#[tokio::test]
async fn mailchimp_segment_back_to_the_whole_list() {
    let Some(w) = world("mailchimp").await else {
        return;
    };
    let (st, v) = to_the_whole_list(&w, Some((204, Value::Null))).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (&v["state"], &v["campaignId"], &v["note"]),
        (
            &json!("scheduled"),
            &json!("c2"),
            &json!(
                "The earlier campaign stays in Mailchimp as a draft, because it was for a different audience."
            )
        )
    );
    let got = calls(&w).await;
    assert_eq!(
        got[3..].iter().map(|c| c.0.as_str()).collect::<Vec<_>>(),
        [
            format!("GET {MC}/campaigns/c1"),
            format!("POST {MC}/campaigns/c1/actions/unschedule"),
            format!("POST {MC}/campaigns"),
            format!("PUT {MC}/campaigns/c2/content"),
            format!("POST {MC}/campaigns/c2/actions/schedule"),
        ],
        "off the schedule first; the earlier campaign itself is never changed"
    );
    assert_eq!(got[5].1["recipients"], json!({ "list_id": "l1" }));
    // The issue points at the new one from now on, even for a browser that still names the old one.
    let mut off = issue("mailchimp", "unschedule");
    off["campaignId"] = json!("c1");
    let (st, _) = post(&w.app, "/api/newsletter", &off).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        calls(&w).await.last().expect("call").0,
        format!("POST {MC}/campaigns/c2/actions/unschedule")
    );
}

#[tokio::test]
async fn mailchimp_new_audience_stops_when_the_old_one_stays_scheduled() {
    let Some(w) = world("mailchimp").await else {
        return;
    };
    let no =
        json!({ "title": "Bad Request", "status": 400, "detail": "Campaign is already sending." });
    let (st, v) = to_the_whole_list(&w, Some((400, no))).await;
    assert_eq!(st, StatusCode::BAD_GATEWAY, "{v}");
    assert_eq!(
        v["error"],
        "The earlier campaign is still scheduled for the old audience (Mailchimp said: Campaign is already sending.). Nothing new was made. Take it off in Mailchimp, then try again"
    );
    assert_eq!(count(&w, &format!("POST {MC}/campaigns")).await, 1);
}

#[tokio::test]
async fn mailchimp_new_audience_stops_when_unscheduling_is_unclear() {
    let Some(w) = world("mailchimp").await else {
        return;
    };
    let (st, v) = to_the_whole_list(&w, None).await;
    assert_eq!(st, StatusCode::BAD_GATEWAY, "{v}");
    assert_eq!(v["code"], "unsure");
    assert_eq!(
        v["error"],
        "Mailchimp didn't confirm the earlier campaign is off the schedule, so it may still go to the old audience. Nothing new was made. Check it in Mailchimp, then try again"
    );
    assert_eq!(count(&w, &format!("POST {MC}/campaigns")).await, 1);
}

/// The first schedule's own answer was lost: nobody knows if the earlier campaign goes out, so no second one is made.
#[tokio::test]
async fn mailchimp_new_audience_waits_for_an_unclear_schedule() {
    let Some(w) = world("mailchimp").await else {
        return;
    };
    tool(&w, |c| {
        if c.ends_with("/actions/schedule") {
            return None;
        }
        mailchimp(c)
    })
    .await;
    post(&w.app, "/api/newsletter", &issue("mailchimp", "push")).await;
    let mut b = issue("mailchimp", "push");
    b["listId"] = json!("l2");
    b["segmentId"] = json!("");
    let (_, v) = post(&w.app, "/api/newsletter", &b).await;
    assert_eq!(v["code"], "unsure", "{v}");
    assert_eq!(count(&w, &format!("POST {MC}/campaigns")).await, 1);
}

/// Another segment of the same list can be set on the same campaign; what Mailchimp kept is read back before scheduling.
#[tokio::test]
async fn mailchimp_never_schedules_for_an_audience_nobody_approved() {
    let Some(w) = world("mailchimp").await else {
        return;
    };
    tool(&w, mailchimp).await;
    let mut b = issue("mailchimp", "push");
    let at = b["sendAt"].take();
    let (st, v) = post(&w.app, "/api/newsletter", &b).await;
    assert_eq!((st, &v["state"]), (StatusCode::OK, &json!("draft")), "{v}");
    // Mailchimp answers the update with a yes and still has segment 77.
    b["segmentId"] = json!("88");
    b["sendAt"] = at;
    let (st, v) = post(&w.app, "/api/newsletter", &b).await;
    assert_eq!(st, StatusCode::BAD_GATEWAY, "{v}");
    assert_eq!(
        v["error"],
        "Not scheduled: in Mailchimp this campaign goes to a different list or segment than the one you approved. Check it there first"
    );
    let patch = calls(&w)
        .await
        .into_iter()
        .find(|c| c.0.starts_with("PATCH"))
        .expect("updated");
    assert_eq!(
        patch.1["recipients"],
        json!({ "list_id": "l1", "segment_opts": { "saved_segment_id": 88 } })
    );
    assert_eq!(
        count(&w, &format!("POST {MC}/campaigns/c1/actions/schedule")).await,
        0
    );
}

/// Kit's rates are percentages, small ones too.
#[tokio::test]
async fn kit_rates_are_percentages() {
    for (rate, opens) in [(0.5, 5), (1.0, 10), (40.5, 405)] {
        let Some(w) = world("kit").await else { return };
        tool(&w, move |_| {
            Some((200, json!({ "broadcast": { "id": 31, "stats": { "recipients": 1000, "open_rate": rate, "click_rate": rate,
                "unsubscribes": 0, "total_clicks": 900, "status": "completed" } } })))
        })
        .await;
        let (_, v) = get(&w, "/api/newsletter?what=report&tool=kit&campaign=31").await;
        assert_eq!(
            (&v["report"]["opens"], &v["report"]["clicks"]),
            (&json!(opens), &json!(opens)),
            "{rate}%"
        );
    }
}

/// Kit with one broadcast, remembered as it's changed. `put` answers the nth change: None loses the answer (`saved`: it
/// was made all the same); `read` false: Kit can't be read either.
async fn kit_changing(
    w: &World,
    put: impl Fn(usize) -> Option<(u16, Value)> + Send + Sync + 'static,
    read: bool,
) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let n = AtomicUsize::new(0);
    let made = AtomicUsize::new(0);
    tool(w, move |c| {
        if c.starts_with("POST") {
            let id = 31 + made.fetch_add(1, Ordering::SeqCst);
            return Some((201, json!({ "broadcast": { "id": id } })));
        }
        if c.starts_with("PUT") {
            return put(n.fetch_add(1, Ordering::SeqCst));
        }
        read.then(|| {
            (
                200,
                json!({ "broadcast": { "id": 31, "subject": "December", "content": "<p>Hello</p>", "preview_text": "What's new", "description": "December issue",
                    "send_at": "2027-01-04T14:00:00Z", "subscriber_filter": [{ "all": [{ "type": "segment", "ids": [77] }] }] } }),
            )
        })
    })
    .await;
}
fn changed(subject: &str) -> Value {
    let mut b = issue("kit", "push");
    b["subject"] = json!(subject);
    b
}
/// Whatever happened, the earlier copy was never deleted and no second one was made.
async fn one_copy(w: &World) {
    assert_eq!(count(w, &format!("POST {KIT}/broadcasts")).await, 1);
    assert_eq!(count(w, &format!("DELETE {KIT}/broadcasts/31")).await, 0);
}

#[tokio::test]
async fn a_changed_issue_changes_its_one_kit_broadcast() {
    let Some(w) = world("kit").await else { return };
    kit_changing(
        &w,
        |_| Some((200, json!({ "broadcast": { "id": 31, "subject": "December", "send_at": "2027-01-04T14:00:00Z", "subscriber_filter": [] } }))),
        true,
    )
    .await;
    let mut first = issue("kit", "push");
    first["sendAt"] = json!("2027-01-04T14:00:00Z");
    let (st, _) = post(&w.app, "/api/newsletter", &first).await;
    assert_eq!(st, StatusCode::OK);
    // Now for everyone, with a new preview line.
    let mut all = first.clone();
    all["segmentId"] = json!("");
    all["preview"] = json!("Changed");
    let (st, v) = post(&w.app, "/api/newsletter", &all).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (&v["campaignId"], &v["state"]),
        (&json!("31"), &json!("scheduled"))
    );
    let put = calls(&w)
        .await
        .into_iter()
        .find(|c| c.0 == format!("PUT {KIT}/broadcasts/31"))
        .expect("changed in place");
    assert_eq!(put.1["subscriber_filter"], json!([]), "everyone, said so");
    assert!(put.1.get("id").is_none());
    one_copy(&w).await;
}

#[tokio::test]
async fn a_refused_kit_change_leaves_the_earlier_issue_scheduled() {
    let Some(w) = world("kit").await else { return };
    kit_changing(
        &w,
        |_| Some((422, json!({ "errors": ["Subject is too long"] }))),
        true,
    )
    .await;
    post(&w.app, "/api/newsletter", &issue("kit", "push")).await;
    let (st, v) = post(&w.app, "/api/newsletter", &changed("January")).await;
    assert_eq!(st, StatusCode::BAD_GATEWAY);
    assert_eq!(
        v["error"],
        "Kit said: Subject is too long. The earlier version is still in Kit, scheduled for Jan 4, 14:00 UTC"
    );
    one_copy(&w).await;
}

#[tokio::test]
async fn an_unclear_kit_change_says_what_is_there_and_can_be_finished() {
    // Kit can be read: it says when its one copy goes out. Then it can't be read either.
    for (read, says) in [
        (
            true,
            "Kit didn't confirm the change. It has one copy of this issue, scheduled for Jan 4, 14:00 UTC, which may still be the earlier version. Approve again to finish",
        ),
        (
            false,
            "Kit didn't confirm the change. It has one copy of this issue: the earlier version or this one. Check it in Kit, or approve again to finish",
        ),
    ] {
        let Some(w) = world("kit").await else { return };
        let b = changed("January");
        let at = b["sendAt"].clone();
        kit_changing(
            &w,
            move |n| {
                (n > 0).then(|| {
                    (
                        200,
                        json!({ "broadcast": { "id": 31, "subject": "January", "send_at": at } }),
                    )
                })
            },
            read,
        )
        .await;
        post(&w.app, "/api/newsletter", &issue("kit", "push")).await;
        let (st, v) = post(&w.app, "/api/newsletter", &b).await;
        assert_eq!(st, StatusCode::BAD_GATEWAY);
        assert_eq!(v["error"], says);
        one_copy(&w).await;
        // Approved again: the same broadcast is changed, never another.
        let (st, v) = post(&w.app, "/api/newsletter", &b).await;
        assert_eq!(st, StatusCode::OK, "{v}");
        assert_eq!(v["campaignId"], "31");
        one_copy(&w).await;
    }
}

/// The answer was lost but the change was made: reading it back settles it.
#[tokio::test]
async fn a_lost_kit_answer_is_settled_by_reading_it_back() {
    let Some(w) = world("kit").await else { return };
    kit_changing(&w, |_| None, true).await;
    let mut b = issue("kit", "push");
    b["subject"] = json!("Earlier");
    post(&w.app, "/api/newsletter", &b).await;
    b["subject"] = json!("December");
    b["sendAt"] = json!("2027-01-04T14:00:00Z");
    let (st, v) = post(&w.app, "/api/newsletter", &b).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["state"], "scheduled");
    one_copy(&w).await;
}

/// Kit kept the earlier audience: never reported as done.
#[tokio::test]
async fn kit_keeping_the_earlier_audience_is_not_called_done() {
    let Some(w) = world("kit").await else { return };
    kit_changing(
        &w,
        |_| {
            Some((200, json!({ "broadcast": { "id": 31, "subject": "December", "send_at": "2027-01-04T14:00:00Z",
                "subscriber_filter": [{ "all": [{ "type": "segment", "ids": [77] }], "any": null, "none": null }] } })))
        },
        true,
    )
    .await;
    let mut b = issue("kit", "push");
    b["sendAt"] = json!("2027-01-04T14:00:00Z");
    post(&w.app, "/api/newsletter", &b).await;
    b["segmentId"] = json!("");
    let (st, v) = post(&w.app, "/api/newsletter", &b).await;
    assert_eq!(st, StatusCode::BAD_GATEWAY);
    assert!(
        v["error"]
            .as_str()
            .unwrap_or("")
            .starts_with("Kit saved this issue differently from what you approved"),
        "{v}"
    );
    one_copy(&w).await;
}

/// Deleted in Kit since: one is made again. If that answer is lost, nothing more is made until a person says.
#[tokio::test]
async fn a_broadcast_deleted_in_kit_is_made_again_once() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let Some(w) = world("kit").await else { return };
    let made = AtomicUsize::new(0);
    tool(&w, move |c| {
        if c.starts_with("POST") {
            return (made.fetch_add(1, Ordering::SeqCst) == 0)
                .then(|| (201, json!({ "broadcast": { "id": 31 } })));
        }
        Some((404, json!({ "errors": ["Not Found"] })))
    })
    .await;
    post(&w.app, "/api/newsletter", &issue("kit", "push")).await;
    let b = changed("January");
    for _ in 0..2 {
        let (st, v) = post(&w.app, "/api/newsletter", &b).await;
        assert_eq!(st, StatusCode::BAD_GATEWAY);
        assert_eq!(v["code"], "unsure", "{v}");
    }
    assert_eq!(count(&w, &format!("POST {KIT}/broadcasts")).await, 2);
}
