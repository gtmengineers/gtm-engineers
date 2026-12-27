//! Node's careers-page job boards (pipeline/abm/job-boards.ts) on fixed inputs, against the Rust port: which board a
//! page links to, each board's feed read into roles, and the feed addresses. Vectors: `vectors/job-boards.json`, made
//! by `vectors/gen-job-boards.mts`.
use gtm_areas::abm::job_boards::{board_in, feed_url, parse_board};
use serde_json::{Value, json};

fn vectors() -> Value {
    serde_json::from_str(include_str!("../vectors/job-boards.json")).expect("vectors")
}

#[test]
fn pages_name_their_board() {
    for p in vectors()["pages"].as_array().expect("pages") {
        let got = board_in(p["html"].as_str().expect("html"))
            .map(|(b, s)| json!({ "board": b, "slug": s }))
            .unwrap_or(Value::Null);
        assert_eq!(got, p["hit"], "{}", p["html"]);
    }
}

#[test]
fn feeds_become_roles() {
    for b in vectors()["boards"].as_array().expect("boards") {
        let board = b["board"].as_str().expect("board");
        let got = match b["body"].as_str() {
            // The board didn't answer: nothing read.
            None => Value::Null,
            Some(t) => parse_board(board, t)
                .map(|j| Value::Array(j.iter().map(|x| x.to_json()).collect()))
                .unwrap_or(Value::Null),
        };
        assert_eq!(got, b["jobs"], "{board} {}", b["body"]);
    }
    let urls: Vec<String> = ["greenhouse", "lever", "ashby", "workable"]
        .iter()
        .map(|b| feed_url(b, "a b/c"))
        .collect();
    assert_eq!(json!(urls), vectors()["urls"]);
}
