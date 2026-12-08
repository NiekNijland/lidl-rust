//! Store key discovery, caching and rejection handling.

use lidl::support::HttpResponse;
use lidl::testing::{FAKE_STORES_API_KEY, FakeLidl, PageFactory, STORES_PATH, StoreFactory};
use lidl::{Config, Reason, StoreSearch};
use serde_json::json;

use super::common::{assert_reason, fixture};

/// Fake keys: 32 alphanumeric characters, like the shape the real key has.
const DISCOVERED: &str = "fake00discovered00key0000000000a";
const ROTATED: &str = "fake00rotated0000key00000000000b";
const INDEX: &str = "/s/nl-NL/winkel/";
const SCRIPT: &str = "/s/storesearch-frontend/26_23_4/entry/index.js";
const ROTATED_SCRIPT: &str = "/s/storesearch-frontend/26_24_0/entry/index.js";
const MESSAGE: &str = "The Lidl store API key could not be found. Supply stores_api_key.";

/// A discovery scenario: name, the index page answer and an optional script answer.
type DiscoveryStep = (&'static str, HttpResponse, Option<HttpResponse>);

fn index_page() -> HttpResponse {
    HttpResponse::html(
        200,
        "<html><head><link href=\"/s/storesearch-frontend/26_23_4/base.css\"></head></html>",
    )
}

fn script(key: &str) -> HttpResponse {
    HttpResponse::new(
        200,
        format!(
            "const e={{headers:{{`x-apikey`,`{key}`,\"Content-Type\":\"application/json\"}}}};"
        ),
    )
    .with_header("content-type", "text/javascript")
}

fn unauthorized() -> HttpResponse {
    HttpResponse::new(401, fixture("stores-error-401.json"))
        .with_header("content-type", "application/json")
}

fn empty_stores() -> HttpResponse {
    HttpResponse::json(200, &json!({"items": []}))
}

fn discovering() -> FakeLidl {
    FakeLidl::with_config(Config::new()).unwrap()
}

async fn near(fake: &FakeLidl) -> lidl::Result<Vec<lidl::data::Store>> {
    fake.client()
        .stores()
        .near(52.0, 4.0, &StoreSearch::new())
        .await
}

#[tokio::test]
async fn the_key_is_discovered_from_the_public_javascript_and_cached() {
    let fake = discovering();
    fake.transport().on(INDEX, index_page());
    fake.transport().on(SCRIPT, script(DISCOVERED));
    fake.transport().on(STORES_PATH, empty_stores());
    fake.transport().on(STORES_PATH, empty_stores());

    near(&fake).await.unwrap();
    fake.client()
        .stores()
        .near(52.1, 4.1, &StoreSearch::new())
        .await
        .unwrap();

    let stores = "https://live.api.schwarz/odj/stores-api/v2/myapi/stores-frontend/stores?limit=10&offset=0&country_code=NL&type=STORE&expand=GENERAL_HOURS&nearby=";
    assert_eq!(
        fake.transport().urls(),
        [
            "https://www.lidl.nl/s/nl-NL/winkel/".to_owned(),
            "https://www.lidl.nl/s/storesearch-frontend/26_23_4/entry/index.js".to_owned(),
            format!("{stores}52%2C4%3A5"),
            format!("{stores}52.1%2C4.1%3A5"),
        ]
    );
    let requests = fake.requests();
    assert_eq!(requests[2].header("x-apikey"), Some(DISCOVERED));
    assert_eq!(requests[3].header("x-apikey"), Some(DISCOVERED));
    assert_eq!(requests[0].header("Accept"), Some("text/html"));
    assert_eq!(requests[1].header("Accept"), Some("text/javascript"));
    assert_eq!(fake.clock().sleeps_millis(), [500, 500, 500]);
}

#[tokio::test]
async fn a_supplied_key_is_used_as_is_and_nothing_is_discovered() {
    let fake = FakeLidl::new();
    fake.seed_stores(&[]);

    near(&fake).await.unwrap();

    assert_eq!(fake.transport().request_count(), 1);
    assert_eq!(
        fake.requests()[0].header("x-apikey"),
        Some(FAKE_STORES_API_KEY)
    );
}

#[tokio::test]
async fn discovery_only_runs_for_store_calls_that_need_a_key() {
    let fake = discovering();
    fake.seed_leaflet(&json!({"id": "x"}));
    fake.seed_page("<title>x</title><h1>x</h1>");
    fake.seed_page(&PageFactory::store("Lidl"));
    fake.seed_page(&PageFactory::product(
        11_150_915, "Avocado", 1.99, "InStock",
    ));

    fake.client().leaflets().get("hah-wk50-2026").await.unwrap();
    fake.client()
        .catalogue()
        .category("/h/groenten-fruit/h10071012")
        .await
        .unwrap();
    fake.client()
        .stores()
        .page("/s/nl-NL/winkel/amsterdam/hemonylaan-25a/")
        .await
        .unwrap();
    fake.client()
        .catalogue()
        .product("/p/avocado-ready-to-eat/p11150915")
        .await
        .unwrap();

    assert_eq!(fake.transport().request_count(), 4);
    assert!(
        fake.transport()
            .urls()
            .iter()
            .all(|url| !url.contains("storesearch") && !url.ends_with("/winkel/"))
    );
}

#[tokio::test]
async fn a_rejected_discovered_key_is_forgotten_rediscovered_and_the_call_retried_once() {
    let fake = discovering();
    fake.transport().on(INDEX, index_page());
    fake.transport().on(INDEX, index_page());
    fake.transport().on(SCRIPT, script(DISCOVERED));
    fake.transport().on(SCRIPT, script(ROTATED));
    fake.transport().on(STORES_PATH, unauthorized());
    fake.transport().on(
        STORES_PATH,
        HttpResponse::json(
            200,
            &json!({"items": [StoreFactory::item("NL00001", "X", 52.0, 4.0, None)]}),
        ),
    );

    let stores = near(&fake).await.unwrap();

    assert_eq!(stores.len(), 1);
    let requests = fake.requests();
    assert_eq!(requests.len(), 6);
    assert_eq!(requests[2].header("x-apikey"), Some(DISCOVERED));
    assert_eq!(requests[5].header("x-apikey"), Some(ROTATED));

    fake.transport().on(STORES_PATH, empty_stores());
    near(&fake).await.unwrap();
    assert_eq!(fake.requests()[6].header("x-apikey"), Some(ROTATED));
}

#[tokio::test]
async fn a_key_that_is_still_rejected_after_rediscovery_is_unavailable() {
    let fake = discovering();
    fake.transport().on(INDEX, index_page());
    fake.transport().on(INDEX, index_page());
    fake.transport().on(SCRIPT, script(DISCOVERED));
    fake.transport().on(SCRIPT, script(ROTATED));
    fake.transport().on(STORES_PATH, unauthorized());
    fake.transport().on(STORES_PATH, unauthorized());

    let error = near(&fake).await.unwrap_err();

    assert_reason(&error, Reason::KeyUnavailable);
    assert_eq!(
        error.message(),
        "The Lidl store API key was rejected after rediscovery. Supply stores_api_key."
    );
    assert_eq!(error.status(), Some(401));
    assert_eq!(fake.transport().request_count(), 6);
    let printed = format!("{error} {error:?}");
    assert!(!printed.contains(DISCOVERED) && !printed.contains(ROTATED));
}

#[tokio::test]
async fn a_401_on_a_supplied_key_is_an_authentication_error_without_rediscovery() {
    let fake = FakeLidl::new();
    fake.transport().always(STORES_PATH, unauthorized());

    let error = near(&fake).await.unwrap_err();

    assert_reason(&error, Reason::Authentication);
    assert_eq!(error.message(), "Lidl rejected the supplied store API key.");
    assert_eq!(error.status(), Some(401));
    assert_eq!(fake.transport().request_count(), 1);
    assert!(!format!("{error} {error:?}").contains(FAKE_STORES_API_KEY));
}

#[tokio::test]
async fn a_401_without_the_key_marker_is_a_plain_upstream_error() {
    let fake = discovering();
    fake.transport().on(INDEX, index_page());
    fake.transport().on(SCRIPT, script(DISCOVERED));
    fake.transport().on(
        STORES_PATH,
        HttpResponse::new(401, r#"{"errorResponse":{"info":"Other"}}"#)
            .with_header("content-type", "application/json"),
    );

    let error = near(&fake).await.unwrap_err();

    assert_reason(&error, Reason::Upstream);
    assert_eq!(error.status(), Some(401));
    assert_eq!(fake.transport().request_count(), 3);
}

#[tokio::test]
async fn discovery_fails_with_key_unavailable_when_a_step_finds_nothing() {
    let steps: Vec<DiscoveryStep> = vec![
        (
            "no version in the index page",
            HttpResponse::html(200, "<html>nothing</html>"),
            None,
        ),
        (
            "a version in the wrong shape",
            HttpResponse::html(200, "storesearch-frontend/26.23.4/"),
            None,
        ),
        (
            "no key in the script",
            index_page(),
            Some(
                HttpResponse::new(200, "x-apikey is mentioned but no value follows")
                    .with_header("content-type", "text/javascript"),
            ),
        ),
        (
            "a key that is too short",
            index_page(),
            Some(script("tooshort")),
        ),
        (
            "a key with other characters",
            index_page(),
            Some(script("fake00discovered00key-000000000a")),
        ),
        ("the index page is gone", HttpResponse::html(404, ""), None),
        (
            "the script is gone",
            index_page(),
            Some(HttpResponse::new(404, "")),
        ),
    ];

    for (name, index, script) in steps {
        let fake = discovering();
        fake.transport().on(INDEX, index);
        fake.transport()
            .on(SCRIPT, script.unwrap_or_else(|| HttpResponse::new(500, "")));

        let error = near(&fake).await.unwrap_err();

        assert_reason(&error, Reason::KeyUnavailable);
        assert_eq!(error.message(), MESSAGE, "{name}");
        assert!(
            fake.transport().requests_to(STORES_PATH).is_empty(),
            "{name}"
        );
    }
}

#[tokio::test]
async fn other_discovery_failures_keep_their_own_reason() {
    let blocked = discovering();
    blocked
        .transport()
        .on(INDEX, HttpResponse::html(403, "<html></html>"));
    let error = near(&blocked).await.unwrap_err();
    assert_reason(&error, Reason::AccessDenied);
    assert!(
        error
            .message()
            .contains("Bypassing bot protection is not supported.")
    );

    let down = discovering();
    for _ in 0..5 {
        down.transport().on_error(INDEX);
    }
    let error = near(&down).await.unwrap_err();
    assert_reason(&error, Reason::Connection);

    let wrong_type = discovering();
    wrong_type.transport().on(INDEX, index_page());
    wrong_type
        .transport()
        .on(SCRIPT, HttpResponse::html(200, "<html></html>"));
    let error = near(&wrong_type).await.unwrap_err();
    assert_reason(&error, Reason::AccessDenied);
}

#[tokio::test]
async fn the_script_may_redirect_only_within_its_own_pattern() {
    let fake = discovering();
    fake.transport().on(INDEX, index_page());
    fake.transport().on(
        SCRIPT,
        HttpResponse::new(302, "").with_header("Location", ROTATED_SCRIPT),
    );
    fake.transport().on(ROTATED_SCRIPT, script(ROTATED));
    fake.transport().on(STORES_PATH, empty_stores());

    near(&fake).await.unwrap();

    assert_eq!(fake.requests()[3].header("x-apikey"), Some(ROTATED));

    let evil = discovering();
    evil.transport().on(INDEX, index_page());
    evil.transport().on(
        SCRIPT,
        HttpResponse::new(302, "").with_header("Location", "https://evil.example/entry/index.js"),
    );
    let error = near(&evil).await.unwrap_err();
    assert_reason(&error, Reason::Redirect);
}

#[tokio::test]
async fn concurrent_calls_discover_the_key_once() {
    let fake = discovering();
    fake.transport().on(INDEX, index_page());
    fake.transport().on(SCRIPT, script(DISCOVERED));
    fake.transport().on(STORES_PATH, empty_stores());
    fake.transport().on(STORES_PATH, empty_stores());

    let (first, second) = tokio::join!(near(&fake), near(&fake));

    first.unwrap();
    second.unwrap();
    assert_eq!(fake.transport().requests_to(INDEX).len(), 1);
    assert_eq!(fake.transport().requests_to(SCRIPT).len(), 1);
}
