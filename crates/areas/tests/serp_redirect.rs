//! Google redirect links in the fallback SERP: the address in the link, else where Google's redirect points (Node
//! `resolveGoogle` in pipeline/search/serp.ts). "google.com" resolves to a public address here, and connects to a fake
//! server: nothing leaves this computer.
use gtm_areas::search::serp::resolve_google_live;
use std::sync::Arc;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn google_redirects_resolve() {
    let server = MockServer::start().await;
    let local = *server.address();
    gtm_providers::safe_fetch::set_test_net(
        Some(Arc::new(|_: &str| vec!["8.8.8.8".parse().expect("ip")])),
        Some(Arc::new(move |_| local)),
    );
    Mock::given(method("GET"))
        .and(path("/url"))
        .respond_with(
            ResponseTemplate::new(302).insert_header("location", "https://acme.com/guide"),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/goto"))
        .respond_with(
            ResponseTemplate::new(302).insert_header("location", "https://www.google.com/url?x=1"),
        )
        .mount(&server)
        .await;
    // The address in the link wins, without opening it.
    assert_eq!(
        resolve_google_live("https://www.google.com/url?q=https://rival.com/a&sa=U")
            .await
            .as_deref(),
        Some("https://rival.com/a")
    );
    // No address in the link: the redirect header.
    assert_eq!(
        resolve_google_live("http://www.google.com/url?sa=t&rct=j")
            .await
            .as_deref(),
        Some("https://acme.com/guide")
    );
    // A redirect to another Google redirect isn't an answer.
    assert_eq!(
        resolve_google_live("http://www.google.com/goto?id=7").await,
        None
    );
    // Not a Google link: never opened.
    assert_eq!(
        resolve_google_live("http://example.com/url?id=7").await,
        None
    );
    gtm_providers::safe_fetch::set_test_net(None, None);
}
