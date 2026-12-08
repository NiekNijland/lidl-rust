//! The testing module and the PDOK geocoder through the client.

use std::time::Duration;

use lidl::support::{Clock, HttpRequest, HttpResponse, Transport, TransportError};
use lidl::testing::{
    FakeClock, FakeLidl, FakeTransport, GEOCODER_PATH, LEAFLET_PATH, LeafletFactory, START_TIME,
    StoreFactory,
};
use lidl::{Error, Reason, StoreSearch};
use serde_json::{Value, json};

use super::common::{assert_reason, json_response};

fn request(url: &str) -> HttpRequest {
    HttpRequest {
        url: url.to_owned(),
        headers: vec![("x-apikey".to_owned(), "secret-key-value".to_owned())],
    }
}

#[tokio::test]
async fn the_real_fixture_gives_the_centroid_as_latitude_and_longitude() {
    let fake = FakeLidl::new();
    fake.transport()
        .on(GEOCODER_PATH, json_response("pdok-postcode-1012JS.json"));
    fake.seed_stores(&[]);

    fake.client()
        .stores()
        .by_postal_code("1012JS", &StoreSearch::new())
        .await
        .unwrap();

    assert!(
        fake.requests()[1]
            .url
            .contains("nearby=52.372911%2C4.894106%3A5")
    );
}

#[tokio::test]
async fn a_seeded_geocode_is_used() {
    let fake = FakeLidl::new();
    fake.seed_geocode(51.5, -4.25);
    fake.seed_stores(&[]);

    fake.client()
        .stores()
        .by_postal_code("5611AA", &StoreSearch::new())
        .await
        .unwrap();

    assert!(fake.requests()[1].url.contains("nearby=51.5%2C-4.25%3A5"));
}

#[tokio::test]
async fn unusable_geocoder_answers() {
    let cases: Vec<(&str, Value, Reason)> = vec![
        ("no response key", json!({"x": 1}), Reason::InvalidResponse),
        (
            "docs missing",
            json!({"response": {"numFound": 1}}),
            Reason::InvalidResponse,
        ),
        (
            "docs is an object",
            json!({"response": {"docs": {"a": 1}}}),
            Reason::InvalidResponse,
        ),
        (
            "no docs",
            json!({"response": {"docs": []}}),
            Reason::NotFound,
        ),
        (
            "no centroid",
            json!({"response": {"docs": [{"type": "postcode"}]}}),
            Reason::NotFound,
        ),
        (
            "centroid is not a point",
            json!({"response": {"docs": [{"centroide_ll": "LINESTRING(1 2)"}]}}),
            Reason::NotFound,
        ),
        (
            "latitude out of range",
            json!({"response": {"docs": [{"centroide_ll": "POINT(4.9 95.0)"}]}}),
            Reason::NotFound,
        ),
        (
            "longitude out of range",
            json!({"response": {"docs": [{"centroide_ll": "POINT(190 52)"}]}}),
            Reason::NotFound,
        ),
    ];

    for (name, body, reason) in cases {
        let fake = FakeLidl::new();
        fake.respond(GEOCODER_PATH, &body, 200);

        let error = fake
            .client()
            .stores()
            .by_postal_code("1012JS", &StoreSearch::new())
            .await
            .unwrap_err();

        assert_eq!(error.reason(), reason, "{name}");
    }
}

#[tokio::test]
async fn a_seeded_leaflet_is_read_through_the_client() {
    let fake = FakeLidl::new();
    fake.clock().set_now(1_796_731_200);
    fake.seed_leaflet(&LeafletFactory::flyer("id", "Folder", &[], &json!({})));

    let leaflet = fake.client().leaflets().current().await.unwrap();

    assert_eq!(leaflet.title.as_deref(), Some("Folder"));
    assert_eq!(
        fake.transport().urls()[0],
        "https://endpoints.leaflets.schwarz/v4/flyer?flyer_identifier=hah-wk50-2026"
    );
}

#[tokio::test]
async fn a_missing_leaflet_is_not_found() {
    let fake = FakeLidl::new();
    fake.seed_missing_leaflet();

    let error = fake
        .client()
        .leaflets()
        .get("hah-wk50-2026")
        .await
        .unwrap_err();

    assert_reason(&error, Reason::NotFound);
}

#[test]
fn store_items_carry_the_given_values() {
    let item = StoreFactory::item("NL00002", "Zwolle", 52.5, 6.08, Some(4.2));

    assert_eq!(item["objectNumber"], "NL00002");
    assert_eq!(item["storeName"], "Zwolle");
    assert_eq!(item["distance"], 4.2);
    assert_eq!(
        StoreFactory::item("NL1", "X", 1.0, 2.0, None)["distance"],
        Value::Null
    );
}

#[tokio::test]
async fn the_fake_transport_routes_queues_and_records() {
    let transport = FakeTransport::new();
    transport.on("/a", HttpResponse::json(200, &json!({"a": 1})));
    transport.on_responder("/b", |request| {
        Ok(HttpResponse::json(200, &json!({"url": request.url})))
    });
    transport.always("/d", HttpResponse::new(200, "always"));
    transport.on_error("/c");
    transport.queue_error();
    transport.queue(HttpResponse::json(200, &json!({"q": 1})));
    transport.queue_responder(|_| Ok(HttpResponse::new(200, "dynamic")));

    let a = transport
        .send(request("https://x.test/a?x=1"))
        .await
        .unwrap();
    let b = transport.send(request("https://x.test/b")).await.unwrap();
    let c = transport.send(request("https://x.test/c")).await;
    let global_error = transport.send(request("https://x.test/anything")).await;
    let queued = transport
        .send(request("https://x.test/anything"))
        .await
        .unwrap();
    let dynamic = transport
        .send(request("https://x.test/anything"))
        .await
        .unwrap();
    let d1 = transport.send(request("https://x.test/d")).await.unwrap();
    let d2 = transport.send(request("https://x.test/d")).await.unwrap();

    assert_eq!(
        serde_json::from_str::<Value>(&a.body).unwrap(),
        json!({"a": 1})
    );
    assert_eq!(b.body, r#"{"url":"https://x.test/b"}"#);
    assert!(matches!(c, Err(TransportError::Connection { .. })));
    assert!(matches!(
        global_error,
        Err(TransportError::Connection { .. })
    ));
    assert_eq!(queued.body, r#"{"q":1}"#);
    assert_eq!(dynamic.body, "dynamic");
    assert_eq!((d1.body.as_str(), d2.body.as_str()), ("always", "always"));
    assert_eq!(transport.request_count(), 8);
    assert_eq!(transport.requests_to("/a").len(), 1);
    assert_eq!(transport.urls()[1], "https://x.test/b");
    assert!(format!("{transport:?}").contains("FakeTransport"));
}

#[tokio::test]
async fn the_fake_transport_fails_without_a_scripted_response() {
    let transport = FakeTransport::new();

    let result = transport.send(request("https://x.test/none")).await;

    assert!(matches!(result, Err(TransportError::Connection { .. })));
}

#[tokio::test]
async fn the_fake_clock_records_sleeps_and_moves_time() {
    let clock = FakeClock::starting_at(100);

    clock.sleep(Duration::from_millis(250)).await;
    clock.advance_millis(1000);

    assert_eq!(clock.monotonic_millis(), 101_250);
    assert_eq!(clock.now(), 101);
    assert_eq!(clock.sleeps_millis(), [250]);
    assert_eq!(clock.sleeps(), [Duration::from_millis(250)]);

    clock.set_now(5);

    assert_eq!(clock.monotonic_millis(), 5_000);
    assert_eq!(FakeClock::new().now(), 0);
}

#[test]
fn the_fake_client_starts_at_the_documented_time() {
    let fake = FakeLidl::default();

    assert_eq!(fake.clock().now(), i64::try_from(START_TIME).unwrap());
    assert_eq!(fake.paths().len(), 0);
    assert!(format!("{fake:?}").contains("FakeLidl"));
}

#[test]
fn errors_are_typed() {
    let error = Error::access_denied(403);

    assert_reason(&error, Reason::AccessDenied);
    assert_eq!(error.status(), Some(403));
    assert!(
        error
            .message()
            .contains("Bypassing bot protection is not supported.")
    );
    assert_eq!(error.retry_after(), None);
    assert_eq!(
        Error::malformed().message(),
        "Lidl returned an unexpected response shape. The upstream contract may have changed."
    );
    assert_eq!(
        Error::layout_changed().message(),
        "The Lidl page layout changed."
    );
    let limited = Error::new(Reason::RateLimited, "m")
        .with_status(429)
        .with_retry_after(Some(7));
    assert_eq!(
        (limited.status(), limited.retry_after()),
        (Some(429), Some(7))
    );
    assert_eq!(limited.reason().to_string(), "rate_limited");
}

#[test]
fn request_debug_output_hides_headers() {
    let request = request("https://x.test/?postcode=1012JS");

    let debug = format!("{request:?}");

    assert!(!debug.contains("secret-key-value"));
    assert!(!debug.contains("1012JS"));
    assert_eq!(request.header("X-ApiKey"), Some("secret-key-value"));
    assert_eq!(request.header("missing"), None);
    assert_eq!(request.query("postcode").as_deref(), Some("1012JS"));
    assert_eq!(request.path(), "/");
    assert_eq!(LEAFLET_PATH, "/v4/flyer");
}
