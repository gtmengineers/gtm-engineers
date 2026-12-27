use futures_util::StreamExt;
use gtm_ai::{judgments::*, writer::mock_write, *};
use serde_json::{Value, json};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, header, method, path},
};
fn client(base: &str) -> Client {
    Client::new(Config {
        key: "wiremock-only".into(),
        base_url: base.into(),
        model: "main".into(),
        fast_model: "fast".into(),
        ..Default::default()
    })
    .expect("client")
    .with_retry_delay(Duration::ZERO)
}
fn answer() -> Value {
    json!({"model":"returned","choices":[{"message":{"content":[{"text":"Hi"},{"text":" there"}],"tool_calls":[{"id":"t"}]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":10,"completion_tokens":2,"cost":0.0003}})
}
#[tokio::test]
async fn success_and_usage() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .and(header("authorization", "Bearer wiremock-only"))
        .and(body_json(json!({"model":"main","messages":[]})))
        .respond_with(ResponseTemplate::new(200).set_body_json(answer()))
        .expect(1)
        .mount(&s)
        .await;
    let r = client(&s.uri())
        .chat_with_usage(&[], &ChatOptions::default())
        .await
        .expect("reply");
    assert_eq!(r.answer.text, "Hi there");
    assert_eq!(
        r.answer.tool_calls,
        json!([{"id":"t"}]).as_array().expect("array").clone()
    );
    assert_eq!(r.answer.finish.as_deref(), Some("tool_calls"));
    assert_eq!(r.usage.expect("usage")["cost"], 0.0003);
}
#[tokio::test]
async fn retry_429() {
    let s = MockServer::start().await;
    let n = Arc::new(AtomicUsize::new(0));
    let count = n.clone();
    Mock::given(method("POST"))
        .respond_with(move |_: &wiremock::Request| {
            if count.fetch_add(1, Ordering::SeqCst) == 0 {
                ResponseTemplate::new(429).set_body_json(json!({"error":{"message":"slow down"}}))
            } else {
                ResponseTemplate::new(200).set_body_json(answer())
            }
        })
        .expect(2)
        .mount(&s)
        .await;
    assert_eq!(
        client(&s.uri())
            .chat(&[], &Default::default())
            .await
            .expect("retried")
            .text,
        "Hi there"
    );
    assert_eq!(n.load(Ordering::SeqCst), 2);
}
#[tokio::test]
async fn no_retry_and_bad_key() {
    for (status, message, connected) in [
        (400, "The AI API answered 400: no model", false),
        (
            401,
            "The AI API refused the key (401). Check the key in Settings › Your AI.",
            true,
        ),
        (
            403,
            "The AI API refused the key (403). Check the key in Settings › Your AI.",
            true,
        ),
    ] {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(status)
                    .set_body_json(json!({"error":{"message":"no model"}})),
            )
            .expect(1)
            .mount(&s)
            .await;
        let e = client(&s.uri())
            .chat(&[], &Default::default())
            .await
            .expect_err("error");
        assert_eq!(e.message, message);
        assert_eq!(e.not_connected, connected);
    }
}
#[tokio::test]
async fn streaming() {
    let s = MockServer::start().await;
    Mock::given(body_json(json!({"model":"main","messages":[],"stream":true}))).respond_with(ResponseTemplate::new(200).set_body_raw(": ping\r\ndata: {\"choices\":[{\"delta\":{\"content\":\"hé\"}}]}\r\n\r\ndata: {\"choices\":[{\"delta\":{\"content\":\"llo\"}}]}\n\ndata: [DONE]\n\n","text/event-stream")).expect(1).mount(&s).await;
    let mut stream = client(&s.uri())
        .stream(&[], &Default::default())
        .await
        .expect("stream");
    let mut out = vec![];
    while let Some(s) = stream.next().await {
        out.push(s.expect("delta"));
    }
    assert_eq!(out, ["hé", "llo"]);
}
#[tokio::test]
async fn missing_key_and_mock_never_send() {
    let s = MockServer::start().await;
    for (key, mock, writer_mock) in [
        ("", false, false),
        ("fake", true, false),
        ("fake", false, true),
    ] {
        let c = Client::new(Config {
            base_url: s.uri(),
            key: key.into(),
            mock,
            writer_mock,
            model: "main".into(),
            ..Default::default()
        })
        .expect("client");
        assert_eq!(
            c.write_or_extract("x", None, &json!({}))
                .await
                .expect("mock"),
            mock_write(&json!({}))
        );
        if key.is_empty() {
            assert!(c.chat(&[], &Default::default()).await.is_err());
            assert!(c.stream(&[], &Default::default()).await.is_err());
        }
    }
    assert!(s.received_requests().await.expect("requests").is_empty());
}
/// As Node's chat: demo (mock) data doesn't stop a set AI key and model from being used.
#[tokio::test]
async fn chat_uses_a_set_key_in_mock_mode() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"model":"main","choices":[{"message":{"content":"hi"},"finish_reason":"stop"}]}),
        ))
        .mount(&s)
        .await;
    let c = Client::new(Config {
        base_url: s.uri(),
        key: "fake".into(),
        mock: true,
        writer_mock: true,
        model: "main".into(),
        ..Default::default()
    })
    .expect("client");
    assert_eq!(
        c.chat(&[], &Default::default()).await.expect("chat").text,
        "hi"
    );
}
#[test]
fn golden_node_requests_and_mocks() {
    let data: Value = serde_json::from_str(include_str!("golden/cases.json")).expect("golden");
    let c = client("http://127.0.0.1:1");
    let records = data["records"].as_array().expect("records");
    assert_eq!(
        c.request_body(
            &[
                json!({"role":"system","content":"Brief"}),
                json!({"role":"user","content":"Hi"})
            ],
            &Default::default()
        ),
        records[0]["body"]
    );
    assert_eq!(
        c.request_body(
            &[json!({"role":"user","content":"Short"})],
            &ChatOptions {
                model: Some("fast".into()),
                ..Default::default()
            }
        ),
        records[1]["body"]
    );
    let tools = vec![
        json!({"type":"function","function":{"name":"lookup","description":"Lookup","parameters":{"type":"object"}}}),
    ];
    assert_eq!(
        c.request_body(
            &[json!({"role":"user","content":"Tool"})],
            &ChatOptions {
                tools: Some(tools),
                max_tokens: Some(128),
                temperature: Some(0.),
                json: true,
                ..Default::default()
            }
        ),
        records[2]["body"]
    );
    assert_eq!(
        c.request_body(
            records[3]["body"]["messages"].as_array().expect("messages"),
            &ChatOptions {
                tools: Some(vec![]),
                max_tokens: Some(0),
                ..Default::default()
            }
        ),
        records[3]["body"]
    );
    let context = vec![
        ("company".into(), json!("A & <B>")),
        ("employees".into(), json!(40)),
        ("nested".into(), json!({"x":1})),
    ];
    for (request, i) in [
        (judge_request("Fit?", &context, "ws"), 5),
        (
            classify_request("Route?", &["keep".into(), "drop".into()], &context, "ws"),
            6,
        ),
    ] {
        assert_eq!(request.body, records[i]["body"]);
        assert_eq!(
            request.idempotency_key,
            records[i]["opts"]["idempotencyKey"]
        );
    }
    for case in data["mocks"].as_array().expect("mocks") {
        let entries: Context = serde_json::from_value(case["entries"].clone()).expect("entries");
        assert_eq!(mock_write(&case["context"]), case["write"]);
        assert_eq!(
            mock_judge("Fit?", &entries, 0.7, 0.3),
            serde_json::from_value::<JudgeResult>(case["judge"].clone())
                .expect("recorded judgment")
        );
        assert_eq!(
            mock_classify("Route?", &["keep".into(), "drop".into()], &entries),
            case["classify"]
        );
    }
}
#[tokio::test]
async fn golden_image() {
    let data: Value = serde_json::from_str(include_str!("golden/cases.json")).expect("golden");
    let s = MockServer::start().await;
    Mock::given(body_json(data["records"][4]["body"].clone()))
        .respond_with(ResponseTemplate::new(200).set_body_json(answer()))
        .expect(1)
        .mount(&s)
        .await;
    client(&s.uri())
        .see(
            "Picture",
            &[vec![0x89, 0x50, 0x4e, 0x47, 1, 2, 3]],
            &Default::default(),
        )
        .await
        .expect("see");
}
#[test]
fn judgment_parsing() {
    let b = json!({"model":"typesafe/jev-1.13","answers":{"fit":{"noul":0.695},"route":{"choice":"keep"}}});
    let r = parse_judge(200, &b, 0.012, 0.7, 0.3).expect("judge");
    assert_eq!(r.probability, 0.7);
    assert_eq!(r.verdict, "unsure");
    assert_eq!(r.cost_usd, 0.012);
    assert_eq!(
        parse_judge(400, &b, 0., 0.7, 0.3)
            .expect_err("failed")
            .message,
        "Judge failed (400)"
    );
    assert_eq!(
        parse_classify(200, &b, 0.1, &["drop".into()])
            .expect_err("failed")
            .message,
        "Branch judge failed (200)"
    );
}
#[test]
fn golden_research() {
    let data: Value = serde_json::from_str(include_str!("golden/cases.json")).expect("golden");
    let fields = vec![
        ("category".into(), json!("One of: a, b, c")),
        ("fit".into(), json!("Fit?")),
    ];
    let request = research_request("What does acme.com sell?", Some(&fields), "ws");
    assert_eq!(request.body, data["records"][7]["body"]);
    assert_eq!(
        request.idempotency_key,
        data["records"][7]["opts"]["idempotencyKey"]
    );
    for case in data["researchMocks"].as_array().expect("research mocks") {
        let fields: Option<Context> =
            serde_json::from_value(case["entries"].clone()).expect("fields");
        assert_eq!(
            mock_research(
                case["question"].as_str().expect("question"),
                fields.as_ref()
            ),
            case["result"]
        );
    }
}
#[tokio::test]
async fn local_managed_mode() {
    let c = Client::new(Config::default()).expect("client");
    let send = |_: ManagedRequest| async {
        panic!("no provider may be called");
        #[allow(unreachable_code)]
        Ok(ManagedResponse {
            status: 200,
            body: Value::Null,
            cost_usd: 0.,
        })
    };
    assert_eq!(
        c.judge("Fit?", &vec![], 0.7, 0.3, "ws", send)
            .await
            .expect("judge"),
        mock_judge("Fit?", &vec![], 0.7, 0.3)
    );
    assert_eq!(
        c.classify("Route?", &["a".into()], &vec![], "ws", send)
            .await
            .expect("classify")["label"],
        "a"
    );
    assert!(c.research("News?", None, "ws", send).await.is_ok());
}
