//! The HTTP pipeline: spacing, retries, redirects, status mapping, challenges and limits.

use std::sync::Arc;
use std::time::Duration;

use lidl::support::{HttpResponse, MAX_BODY_BYTES, TransportError};
use lidl::testing::{
    FAKE_STORES_API_KEY, FakeClock, FakeLidl, FakeTransport, LEAFLET_PATH, LeafletFactory,
    PageFactory, TileFactory,
};
use lidl::{Config, Lidl, Reason};
use serde_json::json;

use super::common::assert_reason;

const CATEGORY: &str = "/h/groenten-fruit/h10071012";
const SLUG: &str = "hah-wk50-2026";

fn leaflet_ok() -> HttpResponse {
    HttpResponse::json(
        200,
        &json!({"success": true, "flyer": LeafletFactory::default_flyer()}),
    )
}

fn config() -> Config {
    Config::new().with_stores_api_key(FAKE_STORES_API_KEY)
}

fn without_spacing(attempts: u32) -> FakeLidl {
    FakeLidl::with_config(
        config()
            .with_request_interval(Duration::ZERO)
            .with_read_attempts(attempts),
    )
    .unwrap()
}

fn plain(status: u16) -> HttpResponse {
    HttpResponse::new(status, "")
}

async fn get(fake: &FakeLidl) -> lidl::Result<lidl::data::Leaflet> {
    fake.client().leaflets().get(SLUG).await
}

async fn category(fake: &FakeLidl) -> lidl::Result<lidl::data::CategoryPage> {
    fake.client().catalogue().category(CATEGORY).await
}

/// A client whose transport and clock can be reached from scripted responders.
struct Rig {
    client: Lidl,
    transport: Arc<FakeTransport>,
    clock: Arc<FakeClock>,
}

fn rig() -> Rig {
    let transport = Arc::new(FakeTransport::new());
    let clock = Arc::new(FakeClock::starting_at(1_800_000_000));
    let client = Lidl::builder()
        .config(config())
        .transport(Arc::<FakeTransport>::clone(&transport))
        .clock(Arc::<FakeClock>::clone(&clock))
        .build()
        .unwrap();

    Rig {
        client,
        transport,
        clock,
    }
}

#[tokio::test]
async fn api_requests_are_plain_gets_with_an_honest_user_agent_and_no_cookies() {
    let fake = FakeLidl::new();
    fake.seed_leaflet(&LeafletFactory::default_flyer());

    get(&fake).await.unwrap();

    let request = &fake.requests()[0];
    assert_eq!(
        request.url,
        "https://endpoints.leaflets.schwarz/v4/flyer?flyer_identifier=hah-wk50-2026"
    );
    assert_eq!(request.header("Accept"), Some("application/json"));
    assert_eq!(request.header("User-Agent"), Some(lidl::DEFAULT_USER_AGENT));
    assert!(request.header("Cookie").is_none());
    assert!(request.header("Authorization").is_none());
    assert!(!lidl::DEFAULT_USER_AGENT.contains('\u{2014}'));
}

#[tokio::test]
async fn page_requests_ask_for_html_with_the_configured_user_agent() {
    let fake = FakeLidl::with_config(config().with_user_agent("my-app/1.0")).unwrap();
    fake.seed_page(&PageFactory::category("Groente", &[]));

    category(&fake).await.unwrap();

    let request = &fake.requests()[0];
    assert_eq!(
        request.url,
        "https://www.lidl.nl/h/groenten-fruit/h10071012"
    );
    assert_eq!(request.header("Accept"), Some("text/html"));
    assert_eq!(request.header("User-Agent"), Some("my-app/1.0"));
}

#[tokio::test]
async fn requests_are_spaced_across_hosts_with_the_exact_sleep_sequence() {
    let fake = FakeLidl::new();
    fake.transport().queue(leaflet_ok());
    fake.transport()
        .queue(HttpResponse::html(200, PageFactory::category("A", &[])));
    fake.transport().queue(leaflet_ok());

    get(&fake).await.unwrap();
    category(&fake).await.unwrap();
    get(&fake).await.unwrap();

    assert_eq!(fake.clock().sleeps_millis(), [500, 500]);
}

#[tokio::test]
async fn the_interval_can_be_disabled_or_changed() {
    let off = without_spacing(2);
    off.transport().queue(leaflet_ok());
    off.transport().queue(leaflet_ok());
    get(&off).await.unwrap();
    get(&off).await.unwrap();
    assert_eq!(off.clock().sleeps().len(), 0);

    let custom =
        FakeLidl::with_config(config().with_request_interval(Duration::from_millis(1200))).unwrap();
    custom.transport().queue(leaflet_ok());
    custom.transport().queue(leaflet_ok());
    get(&custom).await.unwrap();
    get(&custom).await.unwrap();
    assert_eq!(custom.clock().sleeps_millis(), [1200]);
}

#[tokio::test]
async fn time_spent_in_a_request_counts_towards_the_interval() {
    let rig = rig();
    let clock = Arc::clone(&rig.clock);
    rig.transport.queue(leaflet_ok());
    rig.transport.queue_responder(move |_| {
        clock.advance_millis(200);

        Ok(leaflet_ok())
    });
    rig.transport.queue(leaflet_ok());

    for _ in 0..3 {
        rig.client.leaflets().get(SLUG).await.unwrap();
    }

    assert_eq!(rig.clock.sleeps_millis(), [500, 500]);
    rig.clock.advance_millis(5000);
    rig.transport.queue(leaflet_ok());
    rig.client.leaflets().get(SLUG).await.unwrap();
    assert_eq!(rig.clock.sleeps_millis(), [500, 500]);
}

#[tokio::test]
async fn connection_errors_are_retried_after_250_ms_times_the_attempt() {
    let fake = without_spacing(3);
    fake.transport().on_error(LEAFLET_PATH);
    fake.transport().on_error(LEAFLET_PATH);
    fake.transport().on(LEAFLET_PATH, leaflet_ok());

    get(&fake).await.unwrap();

    assert_eq!(fake.clock().sleeps_millis(), [250, 500]);
    assert_eq!(fake.transport().request_count(), 3);
}

#[tokio::test]
async fn retry_delays_count_towards_the_request_interval() {
    let fake = FakeLidl::with_config(config().with_read_attempts(3)).unwrap();
    fake.transport().on_error(LEAFLET_PATH);
    fake.transport()
        .on(LEAFLET_PATH, plain(503).with_header("Retry-After", "2"));
    fake.transport().on(LEAFLET_PATH, leaflet_ok());

    get(&fake).await.unwrap();

    assert_eq!(fake.clock().sleeps_millis(), [250, 250, 2000]);
}

#[tokio::test]
async fn exhausted_connection_errors_fail_with_the_connection_reason() {
    let fake = without_spacing(2);
    fake.transport().on_error(LEAFLET_PATH);
    fake.transport().on_error(LEAFLET_PATH);

    let error = get(&fake).await.unwrap_err();

    assert_reason(&error, Reason::Connection);
    assert_eq!(
        error.message(),
        "Cannot reach Lidl. Check connectivity before trying again."
    );
    assert_eq!(fake.clock().sleeps_millis(), [250]);
}

#[tokio::test]
async fn read_attempts_are_clamped_between_one_and_three() {
    let one = without_spacing(0);
    for _ in 0..5 {
        one.transport().on_error(LEAFLET_PATH);
    }
    assert_reason(&get(&one).await.unwrap_err(), Reason::Connection);
    assert_eq!(one.transport().request_count(), 1);

    let three = without_spacing(9);
    for _ in 0..5 {
        three.transport().on_error(LEAFLET_PATH);
    }
    assert_reason(&get(&three).await.unwrap_err(), Reason::Connection);
    assert_eq!(three.transport().request_count(), 3);
    assert_eq!(three.clock().sleeps_millis(), [250, 500]);
}

#[tokio::test]
async fn transient_statuses_are_retried_with_the_retry_after_rule() {
    let fake = without_spacing(3);
    fake.transport().on(LEAFLET_PATH, plain(503));
    fake.transport()
        .on(LEAFLET_PATH, plain(429).with_header("Retry-After", "2"));
    fake.transport().on(LEAFLET_PATH, leaflet_ok());

    get(&fake).await.unwrap();

    assert_eq!(fake.clock().sleeps_millis(), [1000, 2000]);
}

#[tokio::test]
async fn retry_after_may_be_an_http_date_measured_with_the_clock() {
    let fake = without_spacing(2);
    fake.clock().set_now(1_789_387_200);
    fake.transport().on(
        LEAFLET_PATH,
        plain(503).with_header("Retry-After", "Mon, 14 Sep 2026 12:00:02 GMT"),
    );
    fake.transport().on(LEAFLET_PATH, leaflet_ok());

    get(&fake).await.unwrap();

    assert_eq!(fake.clock().sleeps_millis(), [2000]);
}

#[tokio::test]
async fn a_long_retry_after_is_returned_and_never_slept() {
    for (status, reason) in [(429, Reason::RateLimited), (503, Reason::Upstream)] {
        let fake = FakeLidl::new();
        fake.transport()
            .on(LEAFLET_PATH, plain(status).with_header("Retry-After", "3"));

        let error = get(&fake).await.unwrap_err();

        assert_reason(&error, reason);
        assert_eq!(error.retry_after(), Some(3));
        assert_eq!(error.status(), Some(status));
        assert_eq!(fake.clock().sleeps().len(), 0);
        assert_eq!(fake.transport().request_count(), 1);
    }
}

#[tokio::test]
async fn statuses_that_keep_failing_stop_after_the_attempts() {
    let fake = without_spacing(2);
    fake.transport()
        .always(LEAFLET_PATH, HttpResponse::new(500, "secret body"));

    let error = get(&fake).await.unwrap_err();

    assert_reason(&error, Reason::Upstream);
    assert_eq!(error.message(), "Lidl request failed (HTTP 500).");
    assert_eq!(fake.transport().request_count(), 2);
    assert_eq!(fake.clock().sleeps_millis(), [1000]);
}

#[tokio::test]
async fn access_denied_is_never_retried_and_says_bypassing_is_not_supported() {
    let fake = without_spacing(3);
    fake.transport()
        .always(LEAFLET_PATH, HttpResponse::new(403, "blocked"));

    let error = get(&fake).await.unwrap_err();

    assert_reason(&error, Reason::AccessDenied);
    assert_eq!(
        error.message(),
        "Lidl denied the request (HTTP 403). Bypassing bot protection is not supported."
    );
    assert_eq!(error.status(), Some(403));
    assert_eq!(fake.transport().request_count(), 1);
    assert_eq!(fake.clock().sleeps().len(), 0);
}

#[tokio::test]
async fn api_status_mapping() {
    let cases = [
        (
            "401 is not authentication here",
            plain(401),
            Reason::Upstream,
            401,
        ),
        (
            "400",
            HttpResponse::new(400, r#"{"success":false}"#),
            Reason::Upstream,
            400,
        ),
        ("404", plain(404), Reason::NotFound, 404),
        (
            "302 redirect",
            plain(302).with_header("Location", "https://evil.example/"),
            Reason::Redirect,
            302,
        ),
        ("301 redirect", plain(301), Reason::Redirect, 301),
        ("418", plain(418), Reason::Upstream, 418),
    ];

    for (name, response, reason, status) in cases {
        let fake = without_spacing(2);
        fake.transport().always(LEAFLET_PATH, response);

        let error = get(&fake).await.unwrap_err();

        assert_reason(&error, reason);
        assert_eq!(error.status(), Some(status), "{name}");
        assert_eq!(fake.transport().request_count(), 1, "{name}");
    }
}

#[tokio::test]
async fn api_redirects_are_never_followed() {
    let fake = FakeLidl::new();
    fake.transport().on(
        LEAFLET_PATH,
        plain(302).with_header(
            "Location",
            "https://endpoints.leaflets.schwarz/v4/flyer?flyer_identifier=other",
        ),
    );
    fake.transport().on(LEAFLET_PATH, leaflet_ok());

    let error = get(&fake).await.unwrap_err();

    assert_reason(&error, Reason::Redirect);
    assert_eq!(
        error.message(),
        "Lidl redirected an API request. Redirects are not followed."
    );
    assert_eq!(fake.transport().request_count(), 1);
}

#[tokio::test]
async fn json_endpoints_that_answer_with_other_content_are_access_denied() {
    let responses = [
        HttpResponse::html(200, "<title>Just a moment...</title>"),
        HttpResponse::new(200, "{}").with_header("content-type", "text/plain"),
        HttpResponse::new(200, "{}"),
    ];

    for response in responses {
        let fake = FakeLidl::new();
        fake.transport().on(LEAFLET_PATH, response);

        let error = get(&fake).await.unwrap_err();

        assert_reason(&error, Reason::AccessDenied);
        assert_eq!(
            error.message(),
            "Lidl returned a challenge or unexpected content (HTTP 200). Bypassing bot protection is not supported."
        );
        assert_eq!(fake.transport().request_count(), 1);
    }
}

#[tokio::test]
async fn json_content_types_with_parameters_are_accepted() {
    let fake = FakeLidl::new();
    fake.transport().on(
        LEAFLET_PATH,
        HttpResponse::new(200, r#"{"success":true,"flyer":{"id":"x"}}"#)
            .with_header("Content-Type", "application/json;charset=UTF-8"),
    );

    assert_eq!(get(&fake).await.unwrap().id, "x");
}

#[tokio::test]
async fn malformed_json_bodies_are_invalid_responses() {
    for body in ["not json", "", "[1,2]", "\"text\"", "null", "123"] {
        let fake = FakeLidl::new();
        fake.transport().on(
            LEAFLET_PATH,
            HttpResponse::new(200, body).with_header("content-type", "application/json"),
        );

        let error = get(&fake).await.unwrap_err();

        assert_reason(&error, Reason::InvalidResponse);
    }
}

#[tokio::test]
async fn oversized_bodies_are_invalid_responses_and_never_retried() {
    let fake = FakeLidl::new();
    fake.transport().on(
        LEAFLET_PATH,
        HttpResponse::new(200, "a".repeat(MAX_BODY_BYTES + 1))
            .with_header("content-type", "application/json"),
    );
    let error = get(&fake).await.unwrap_err();
    assert_reason(&error, Reason::InvalidResponse);
    assert_eq!(error.message(), "The Lidl response is too large.");

    let page = FakeLidl::new();
    page.transport()
        .queue(HttpResponse::html(200, "a".repeat(MAX_BODY_BYTES + 1)));
    assert_reason(&category(&page).await.unwrap_err(), Reason::InvalidResponse);

    let stopped = FakeLidl::new();
    stopped.transport().queue_failure(TransportError::TooLarge);
    stopped.transport().queue(leaflet_ok());
    assert_reason(&get(&stopped).await.unwrap_err(), Reason::InvalidResponse);
    assert_eq!(stopped.transport().request_count(), 1);
}

#[tokio::test]
async fn a_body_of_exactly_the_limit_is_accepted() {
    let fake = FakeLidl::new();
    let body = r#"{"success":true,"flyer":{"id":"x"}}"#;
    let padded = format!("{body}{}", " ".repeat(MAX_BODY_BYTES - body.len()));
    assert_eq!(padded.len(), MAX_BODY_BYTES);
    fake.transport().on(
        LEAFLET_PATH,
        HttpResponse::new(200, padded).with_header("content-type", "application/json"),
    );

    assert_eq!(get(&fake).await.unwrap().id, "x");
}

#[tokio::test]
async fn bot_challenges_on_html_responses_are_access_denied_and_not_retried() {
    let pages = [
        "<html><head><title>Just a moment...</title></head><body></body></html>",
        "<html><head><title>Access Denied</title></head></html>",
        "<html><body><h1>ACCESS DENIED</h1></body></html>",
        "<html><body><div class=\"g-recaptcha\">Solve the CAPTCHA</div></body></html>",
        "<html><body><p>Are you a robot?</p></body></html>",
        "<html><body><script>var a = 1;</script><p>Please wait, just a moment</p></body></html>",
    ];

    for html in pages {
        let fake = FakeLidl::with_config(config().with_read_attempts(3)).unwrap();
        fake.transport().queue(HttpResponse::html(200, html));
        fake.transport()
            .queue(HttpResponse::html(200, "<title>ok</title>"));

        let error = category(&fake).await.unwrap_err();

        assert_reason(&error, Reason::AccessDenied);
        assert!(
            error
                .message()
                .contains("Bypassing bot protection is not supported.")
        );
        assert_eq!(fake.transport().request_count(), 1);
    }
}

#[tokio::test]
async fn a_captcha_site_key_in_an_inline_script_is_not_a_challenge() {
    let html = "<html><head><title>Groente</title><script>window.cfg={friendlyCaptchaSitekey:\"X\"}</script><style>.captcha{}</style></head><body><h1>Groente</h1></body></html>";
    let fake = FakeLidl::new();
    fake.seed_page(html);

    assert_eq!(
        category(&fake).await.unwrap().title.as_deref(),
        Some("Groente")
    );
}

#[tokio::test]
async fn pages_with_another_content_type_are_access_denied() {
    let responses = [
        HttpResponse::new(200, "<html></html>").with_header("content-type", "application/json"),
        HttpResponse::new(200, "<html></html>"),
    ];

    for response in responses {
        let fake = FakeLidl::new();
        fake.transport().queue(response);

        assert_reason(&category(&fake).await.unwrap_err(), Reason::AccessDenied);
    }
}

#[tokio::test]
async fn page_redirects_to_a_corrected_slug_are_followed() {
    let redirects = [
        plain(301).with_header(
            "Location",
            "https://www.lidl.nl/h/groenten-en-fruit/h10071012",
        ),
        plain(302).with_header("Location", "/h/groenten-en-fruit/h10071012"),
        plain(308).with_header("Location", "/h/groenten-en-fruit/h10071012"),
    ];

    for redirect in redirects {
        let fake = FakeLidl::new();
        fake.transport().queue(redirect);
        fake.transport().queue(HttpResponse::html(
            200,
            PageFactory::category("Groente", &[TileFactory::new(1).build()]),
        ));

        let page = category(&fake).await.unwrap();

        assert_eq!(page.items.len(), 1);
        assert_eq!(page.url, "https://www.lidl.nl/h/groenten-fruit/h10071012");
        assert_eq!(
            fake.requests()[1].url,
            "https://www.lidl.nl/h/groenten-en-fruit/h10071012"
        );
        assert_eq!(fake.clock().sleeps_millis(), [500]);
    }
}

#[tokio::test]
async fn two_redirects_are_followed_and_a_third_is_not() {
    let hop = |slug: &str| plain(301).with_header("Location", format!("/h/{slug}/h10071012"));

    let two = FakeLidl::new();
    two.transport().queue(hop("b-b"));
    two.transport().queue(hop("c-c"));
    two.transport()
        .queue(HttpResponse::html(200, PageFactory::category("Done", &[])));
    assert_eq!(category(&two).await.unwrap().title.as_deref(), Some("Done"));

    let three = FakeLidl::new();
    three.transport().queue(hop("b-b"));
    three.transport().queue(hop("c-c"));
    three.transport().queue(hop("d-d"));
    three
        .transport()
        .queue(HttpResponse::html(200, PageFactory::category("Done", &[])));
    let error = category(&three).await.unwrap_err();
    assert_reason(&error, Reason::Redirect);
    assert_eq!(error.message(), "Lidl returned too many redirects.");
    assert_eq!(three.transport().request_count(), 3);
}

#[tokio::test]
async fn other_redirect_targets_are_refused_without_following_them() {
    let targets = [
        "https://evil.example/h/groenten-fruit/h10071012",
        "https://www.lidl.nl.evil.example/h/groenten-fruit/h10071012",
        "http://www.lidl.nl/h/groenten-fruit/h10071012",
        "https://www.lidl.nl:8443/h/groenten-fruit/h10071012",
        "https://user:pw@www.lidl.nl/h/groenten-fruit/h10071012",
        "https://www.lidl.nl/h/groenten-fruit/h10071012?offset=48",
        "/h/groenten-fruit/h10071012?offset=48",
        "https://www.lidl.nl/h/groenten-fruit/h10071012#x",
        "https://www.lidl.nl/user-api/profile",
        "/p/avocado/p11150915",
        "https://www.lidl.nl/q/search?q=melk",
        "//www.lidl.nl/h/groenten-fruit/h10071012",
        "h/groenten-fruit/h10071012",
        "",
        "https://www.lidl.nl/h/groenten fruit/h10071012",
        "https://www.lidl.nl/h/groenten\\fruit/h10071012",
        "/h/groenten-fruit/h10071012\n",
    ];

    for location in targets {
        let fake = FakeLidl::new();
        fake.transport()
            .queue(plain(302).with_header("Location", location));
        fake.transport()
            .queue(HttpResponse::html(200, PageFactory::category("Never", &[])));

        let error = category(&fake).await.unwrap_err();

        assert_reason(&error, Reason::Redirect);
        assert_eq!(
            error.message(),
            "Lidl redirected to an unexpected location.",
            "{location}"
        );
        assert_eq!(fake.transport().request_count(), 1, "{location}");
    }
}

#[tokio::test]
async fn a_redirect_without_a_location_is_refused() {
    let fake = FakeLidl::new();
    fake.transport().queue(plain(302));

    assert_reason(&category(&fake).await.unwrap_err(), Reason::Redirect);
}

#[tokio::test]
async fn redirect_targets_must_match_the_pattern_of_the_requested_kind() {
    let fake = FakeLidl::new();
    fake.transport()
        .queue(plain(302).with_header("Location", "/h/groenten-fruit/h10071012"));

    let error = fake
        .client()
        .catalogue()
        .product("/p/avocado-ready-to-eat/p11150915")
        .await
        .unwrap_err();

    assert_reason(&error, Reason::Redirect);
}

#[tokio::test]
async fn a_redirect_to_a_missing_page_is_not_found() {
    let fake = FakeLidl::new();
    fake.transport()
        .queue(plain(301).with_header("Location", "/h/other/h10096153"));
    fake.transport().queue(HttpResponse::html(
        404,
        "<title>Pagina niet gevonden</title>",
    ));

    let error = category(&fake).await.unwrap_err();

    assert_reason(&error, Reason::NotFound);
    assert_eq!(error.message(), "Page not found.");
}

#[tokio::test]
async fn page_failures_are_mapped_like_api_failures() {
    let cases = [
        (403, Reason::AccessDenied),
        (429, Reason::RateLimited),
        (500, Reason::Upstream),
        (401, Reason::Upstream),
    ];

    for (status, reason) in cases {
        let fake = without_spacing(1);
        fake.transport()
            .queue(HttpResponse::html(status, "<title>x</title>"));

        let error = category(&fake).await.unwrap_err();

        assert_reason(&error, reason);
        assert_eq!(error.status(), Some(status));
    }
}

#[tokio::test]
async fn requests_can_only_reach_the_configured_hosts() {
    let fake = FakeLidl::with_config(
        config()
            .with_website_base_url("http://localhost:8080/")
            .with_leaflets_base_url("http://localhost:8081"),
    )
    .unwrap();
    fake.seed_page(&PageFactory::category("A", &[]));
    fake.seed_leaflet(&LeafletFactory::default_flyer());

    category(&fake).await.unwrap();
    get(&fake).await.unwrap();

    assert_eq!(
        fake.transport().urls(),
        [
            "http://localhost:8080/h/groenten-fruit/h10071012",
            "http://localhost:8081/v4/flyer?flyer_identifier=hah-wk50-2026",
        ]
    );
}

#[tokio::test]
async fn redirects_on_a_custom_origin_stay_on_that_origin() {
    let fake =
        FakeLidl::with_config(config().with_website_base_url("http://localhost:8080")).unwrap();
    fake.transport()
        .queue(plain(301).with_header("Location", "http://localhost:8080/h/x-y/h10071012"));
    fake.transport()
        .queue(HttpResponse::html(200, PageFactory::category("A", &[])));
    assert_eq!(category(&fake).await.unwrap().title.as_deref(), Some("A"));

    let other =
        FakeLidl::with_config(config().with_website_base_url("http://localhost:8080")).unwrap();
    other
        .transport()
        .queue(plain(301).with_header("Location", "https://www.lidl.nl/h/x-y/h10071012"));
    assert_reason(&category(&other).await.unwrap_err(), Reason::Redirect);
}

#[tokio::test]
async fn connection_errors_carry_no_details() {
    let fake = FakeLidl::new();
    fake.transport()
        .queue_failure(TransportError::connection("boom https://secret.example"));
    fake.transport()
        .queue_failure(TransportError::connection("boom https://secret.example"));

    let error = get(&fake).await.unwrap_err();

    assert_reason(&error, Reason::Connection);
    assert!(!format!("{error} {error:?}").contains("secret.example"));
}

#[tokio::test]
async fn an_unscripted_request_fails_with_a_connection_error() {
    let fake = without_spacing(1);

    assert_reason(&get(&fake).await.unwrap_err(), Reason::Connection);
}
