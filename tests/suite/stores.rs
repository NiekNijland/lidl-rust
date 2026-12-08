//! Stores: the gateway, the postal code flow and store pages.

use std::sync::{Arc, Mutex};

use lidl::support::{BoxFuture, HttpResponse};
use lidl::testing::{
    FAKE_STORES_API_KEY, FakeLidl, GEOCODER_PATH, PageFactory, STORES_PATH, StoreFactory,
};
use lidl::{Config, Coordinates, Geocoder, Lidl, Reason, StoreSearch};
use serde_json::{Value, json};

use super::common::{assert_reason, html_response, json_response};

const PAGE: &str = "/s/nl-NL/winkel/amsterdam/hemonylaan-25a/";
const STORES_URL: &str =
    "https://live.api.schwarz/odj/stores-api/v2/myapi/stores-frontend/stores?limit=";

fn stores_url(limit: u32, filter: &str) -> String {
    format!("{STORES_URL}{limit}&offset=0&country_code=NL&type=STORE&expand=GENERAL_HOURS&{filter}")
}

fn discovering() -> FakeLidl {
    FakeLidl::with_config(Config::new()).unwrap()
}

#[tokio::test]
async fn near_requests_the_documented_url_with_the_store_key() {
    let fake = FakeLidl::new();
    fake.transport()
        .on(STORES_PATH, json_response("stores-nearby.json"));

    let stores = fake
        .client()
        .stores()
        .near(52.3676, 4.9041, &StoreSearch::new())
        .await
        .unwrap();

    assert_eq!(stores.len(), 3);
    let request = &fake.requests()[0];
    assert_eq!(request.url, stores_url(10, "nearby=52.3676%2C4.9041%3A5"));
    assert_eq!(request.header("x-apikey"), Some(FAKE_STORES_API_KEY));
    assert_eq!(request.header("Accept"), Some("application/json"));
    assert_eq!(stores[0].id, "NL00135");
    assert_eq!(
        stores[0]
            .distance_km
            .as_ref()
            .and_then(serde_json::Number::as_f64),
        Some(1.1)
    );
    let ids: Vec<&str> = stores.iter().map(|store| store.id.as_str()).collect();
    assert_eq!(ids, ["NL00135", "NL00624", "NL00423"]);
}

#[tokio::test]
async fn near_formats_coordinates_radius_and_limit() {
    let fake = FakeLidl::new();
    fake.seed_stores(&[]);

    let stores = fake
        .client()
        .stores()
        .near(
            52.123_456_789,
            -4.0,
            &StoreSearch::new().with_radius_km(50).with_limit(250),
        )
        .await
        .unwrap();

    assert_eq!(stores.len(), 0);
    assert_eq!(
        fake.requests()[0].url,
        stores_url(250, "nearby=52.123457%2C-4%3A50")
    );
}

#[tokio::test]
async fn invalid_arguments_fail_before_any_io() {
    let cases = [
        ("latitude too high", 90.5, 4.0, 5, 10),
        ("latitude too low", -91.0, 4.0, 5, 10),
        ("latitude NaN", f64::NAN, 4.0, 5, 10),
        ("longitude too high", 52.0, 181.0, 5, 10),
        ("longitude infinite", 52.0, f64::INFINITY, 5, 10),
        ("radius zero", 52.0, 4.0, 0, 10),
        ("radius too large", 52.0, 4.0, 51, 10),
        ("limit zero", 52.0, 4.0, 5, 0),
        ("limit too large", 52.0, 4.0, 5, 251),
    ];

    for (name, latitude, longitude, radius, limit) in cases {
        let fake = discovering();
        let search = StoreSearch::new().with_radius_km(radius).with_limit(limit);

        let error = fake
            .client()
            .stores()
            .near(latitude, longitude, &search)
            .await
            .unwrap_err();

        assert_reason(&error, Reason::InvalidArgument);
        assert!(fake.requests().is_empty(), "{name}");
    }
}

#[tokio::test]
async fn invalid_argument_messages_are_exact() {
    let fake = FakeLidl::new();
    let near = |latitude: f64, longitude: f64, radius: u32, limit: u32| {
        let search = StoreSearch::new().with_radius_km(radius).with_limit(limit);
        let client = fake.client();
        async move {
            client
                .stores()
                .near(latitude, longitude, &search)
                .await
                .unwrap_err()
        }
    };

    assert_eq!(
        near(52.0, 4.0, 0, 10).await.message(),
        "The radius must be between 1 and 50."
    );
    assert_eq!(
        near(52.0, 4.0, 5, 0).await.message(),
        "The limit must be between 1 and 250."
    );
}

#[tokio::test]
async fn get_requests_one_store_by_object_number() {
    let fake = FakeLidl::new();
    fake.transport()
        .on(STORES_PATH, json_response("store-single-NL00135.json"));

    let store = fake.client().stores().get("NL00135").await.unwrap();

    assert_eq!(
        fake.requests()[0].url,
        stores_url(1, "object_number=NL00135")
    );
    assert_eq!(store.name, "Amsterdam");
    assert_eq!(store.street.as_deref(), Some("Hemonylaan"));
    assert_eq!(store.house_number.as_deref(), Some("25A"));
    assert_eq!(store.postal_code.as_deref(), Some("1074 BJ"));
    assert_eq!(
        store.latitude.as_ref().and_then(serde_json::Number::as_f64),
        Some(52.35791)
    );
    assert!(store.distance_km.is_none());
    assert_eq!(store.status.as_deref(), Some("open"));
    assert_eq!(store.time_zone.as_deref(), Some("Europe/Amsterdam"));
    assert_eq!(store.opening_days.len(), 7);
    assert_eq!(
        store.opening_days[5].reason.as_deref(),
        Some("SUNDAY_REPEAT")
    );
    assert_eq!(store.opening_days[5].ranges[0].from, "2026-12-13T09:00:00");
    let regular = store.regular_hours.as_ref().unwrap();
    let days: Vec<&str> = regular.keys().map(String::as_str).collect();
    assert_eq!(
        days,
        [
            "monday",
            "tuesday",
            "wednesday",
            "thursday",
            "friday",
            "saturday",
            "sunday"
        ]
    );
    assert_eq!(regular["sunday"][0].from, "09:00");
    assert_eq!(store.offer_region, Some(4));
    assert_eq!(store.offer_region_name.as_deref(), Some("4 - Almere"));
    assert_eq!(store.services, ["shopNGo", "lidlPlus", "bake"]);
    assert_eq!(store.modified_at.as_deref(), Some("2026-12-06T03:12:51Z"));
}

#[tokio::test]
async fn an_unknown_store_is_not_found_and_validation_comes_first() {
    let fake = FakeLidl::new();
    fake.seed_stores(&[]);

    let error = fake.client().stores().get("NL99999").await.unwrap_err();
    assert_reason(&error, Reason::NotFound);
    assert_eq!(error.message(), "Store not found.");

    let before = fake.transport().request_count();
    for value in [
        "",
        "nl00135",
        "NL0013",
        "NL001355",
        "NL00135\n",
        "NL00135&limit=9",
    ] {
        let error = fake.client().stores().get(value).await.unwrap_err();
        assert_reason(&error, Reason::InvalidArgument);
    }
    assert_eq!(fake.transport().request_count(), before);
}

#[tokio::test]
async fn the_stores_fixture_with_a_missing_distance_and_total_maps() {
    let fake = FakeLidl::new();
    fake.transport()
        .on(STORES_PATH, json_response("stores-total.json"));

    let stores = fake
        .client()
        .stores()
        .near(53.1, 6.1, &StoreSearch::new())
        .await
        .unwrap();

    assert_eq!(stores[0].id, "NL00103");
    assert!(stores[0].regular_hours.is_none());
    assert!(stores[0].distance_km.is_none());
    assert_eq!(
        stores[0].services,
        ["eCharger", "shopNGo", "lidlPlus", "bake"]
    );
    assert_eq!(stores[0].offer_region, Some(1));
}

#[tokio::test]
async fn optional_store_fields_become_null_and_empty_regular_hours_stay_an_object() {
    let fake = FakeLidl::new();
    fake.seed_stores(&[
        json!({
            "objectNumber": "NL00001", "storeName": "X",
            "address": {"latitude": "north", "longitude": 4, "streetName": 7},
            "generalOpeningHours": {"regular": []},
            "marketingData": {"offerRegion": "x", "infoIcons": [{"name": "a"}, {"name": 5}, {"id": 1}]},
            "distance": "3",
        }),
        json!({
            "objectNumber": "NL00002", "storeName": "Y",
            "generalOpeningHours": {"regular": {"monday": []}},
        }),
    ]);

    let stores = fake
        .client()
        .stores()
        .near(52.0, 4.0, &StoreSearch::new())
        .await
        .unwrap();

    assert!(stores[0].latitude.is_none());
    assert_eq!(
        stores[0]
            .longitude
            .as_ref()
            .and_then(serde_json::Number::as_i64),
        Some(4)
    );
    assert_eq!(stores[0].street, None);
    assert!(stores[0].distance_km.is_none());
    assert_eq!(stores[0].offer_region, None);
    assert_eq!(stores[0].services, ["a"]);
    assert_eq!(stores[0].opening_days.len(), 0);
    assert!(
        serde_json::to_string_pretty(&stores[0])
            .unwrap()
            .contains("\"regularHours\": {}")
    );
    assert!(
        serde_json::to_string_pretty(&stores[1])
            .unwrap()
            .contains("\"monday\": []")
    );
}

#[tokio::test]
async fn the_store_kind_is_serialised_as_type() {
    let fake = FakeLidl::new();
    fake.seed_stores(&[StoreFactory::item(
        "NL00001",
        "Utrecht",
        52.09,
        5.12,
        Some(2.5),
    )]);

    let stores = fake
        .client()
        .stores()
        .near(52.09, 5.12, &StoreSearch::new())
        .await
        .unwrap();
    let value = serde_json::to_value(&stores[0]).unwrap();

    assert_eq!(value["type"], "STORE");
    assert!(value.get("kind").is_none());
}

#[tokio::test]
async fn malformed_upstream_data_fails_the_whole_call() {
    let bodies: Vec<(&str, Value)> = vec![
        ("no items", json!({"meta": {"total": 0}})),
        ("items is an object", json!({"items": {"a": []}})),
        ("items is a string", json!({"items": "none"})),
        ("item is not an object", json!({"items": ["NL00001"]})),
        (
            "item without object number",
            json!({"items": [{"storeName": "X"}]}),
        ),
        (
            "item without name",
            json!({"items": [{"objectNumber": "NL00001"}]}),
        ),
        (
            "object number wrong type",
            json!({"items": [{"objectNumber": 1, "storeName": "X"}]}),
        ),
        (
            "address is a string",
            json!({"items": [{"objectNumber": "NL00001", "storeName": "X", "address": "here"}]}),
        ),
        (
            "opening hours items is a string",
            json!({"items": [{"objectNumber": "NL00001", "storeName": "X", "openingHours": {"items": "x"}}]}),
        ),
        (
            "time range without to",
            json!({"items": [{"objectNumber": "NL00001", "storeName": "X", "openingHours": {"items": [{"date": "d", "timeRanges": [{"from": "a"}]}]}}]}),
        ),
        (
            "regular hours is a string",
            json!({"items": [{"objectNumber": "NL00001", "storeName": "X", "generalOpeningHours": {"regular": "x"}}]}),
        ),
        (
            "regular day is a string",
            json!({"items": [{"objectNumber": "NL00001", "storeName": "X", "generalOpeningHours": {"regular": {"monday": "x"}}}]}),
        ),
        (
            "info icons is a string",
            json!({"items": [{"objectNumber": "NL00001", "storeName": "X", "marketingData": {"infoIcons": "x"}}]}),
        ),
    ];

    for (name, body) in bodies {
        let fake = FakeLidl::new();
        fake.respond(STORES_PATH, &body, 200);

        let error = fake
            .client()
            .stores()
            .near(52.0, 4.0, &StoreSearch::new())
            .await
            .unwrap_err();

        assert_reason(&error, Reason::InvalidResponse);
        assert!(!error.message().is_empty(), "{name}");
    }
}

#[tokio::test]
async fn postal_codes_are_normalised_geocoded_and_searched() {
    let fake = FakeLidl::new();
    fake.transport()
        .on(GEOCODER_PATH, json_response("pdok-postcode-1012JS.json"));
    fake.transport()
        .on(STORES_PATH, json_response("stores-nearby.json"));

    let stores = fake
        .client()
        .stores()
        .by_postal_code(
            "1012 js",
            &StoreSearch::new().with_radius_km(3).with_limit(3),
        )
        .await
        .unwrap();

    assert_eq!(stores.len(), 3);
    let requests = fake.requests();
    assert_eq!(
        requests[0].url,
        "https://api.pdok.nl/bzk/locatieserver/search/v3_1/free?q=1012JS&rows=1&fq=type%3Apostcode&fl=weergavenaam%2Ccentroide_ll%2Ctype"
    );
    assert_eq!(
        requests[1].url,
        stores_url(3, "nearby=52.372911%2C4.894106%3A3")
    );
    assert!(requests[0].header("x-apikey").is_none());
    assert_eq!(fake.clock().sleeps_millis(), [500]);
}

struct RecordingGeocoder {
    received: Arc<Mutex<Option<String>>>,
}

impl Geocoder for RecordingGeocoder {
    fn locate<'a>(&'a self, postal_code: &'a str) -> BoxFuture<'a, lidl::Result<Coordinates>> {
        *self.received.lock().unwrap() = Some(postal_code.to_owned());

        Box::pin(async {
            Ok(Coordinates {
                latitude: 51.5,
                longitude: 5.25,
            })
        })
    }
}

#[tokio::test]
async fn the_geocoder_is_injectable_and_receives_the_normalised_postal_code() {
    let received = Arc::new(Mutex::new(None));
    let transport = Arc::new(lidl::testing::FakeTransport::new());
    let client = Lidl::builder()
        .config(Config::new().with_stores_api_key(FAKE_STORES_API_KEY))
        .transport(Arc::<lidl::testing::FakeTransport>::clone(&transport))
        .clock(Arc::new(lidl::testing::FakeClock::starting_at(
            1_800_000_000,
        )))
        .geocoder(Arc::new(RecordingGeocoder {
            received: Arc::clone(&received),
        }))
        .build()
        .unwrap();
    transport.on(STORES_PATH, HttpResponse::json(200, &json!({"items": []})));

    client
        .stores()
        .by_postal_code("5611 aa", &StoreSearch::new())
        .await
        .unwrap();

    assert_eq!(received.lock().unwrap().as_deref(), Some("5611AA"));
    assert_eq!(transport.request_count(), 1);
    assert!(transport.urls()[0].contains("nearby=51.5%2C5.25%3A5"));
}

#[tokio::test]
async fn postal_code_errors_come_before_any_io() {
    let fake = FakeLidl::new();

    for postal_code in ["", "12345", "1012", "AB1012", "0123 AB", "1012JS\n"] {
        let error = fake
            .client()
            .stores()
            .by_postal_code(postal_code, &StoreSearch::new())
            .await
            .unwrap_err();
        assert_reason(&error, Reason::InvalidArgument);
    }
    for search in [
        StoreSearch::new().with_radius_km(51),
        StoreSearch::new().with_limit(251),
    ] {
        let error = fake
            .client()
            .stores()
            .by_postal_code("1012JS", &search)
            .await
            .unwrap_err();
        assert_reason(&error, Reason::InvalidArgument);
    }

    assert_eq!(fake.requests().len(), 0);
}

#[tokio::test]
async fn an_unknown_postal_code_is_not_found() {
    let fake = FakeLidl::new();
    fake.respond(
        GEOCODER_PATH,
        &json!({"response": {"numFound": 0, "docs": []}}),
        200,
    );

    let error = fake
        .client()
        .stores()
        .by_postal_code("9999 ZZ", &StoreSearch::new())
        .await
        .unwrap_err();

    assert_reason(&error, Reason::NotFound);
    assert_eq!(error.message(), "Postal code not found.");
    assert!(!error.message().contains("9999"));
    assert_eq!(fake.transport().request_count(), 1);
}

#[tokio::test]
async fn store_errors_never_contain_the_store_key_or_urls() {
    let fake = FakeLidl::with_config(
        Config::new()
            .with_stores_api_key(FAKE_STORES_API_KEY)
            .with_request_interval(std::time::Duration::ZERO),
    )
    .unwrap();
    fake.transport().always(
        STORES_PATH,
        HttpResponse::new(500, format!("x-apikey {FAKE_STORES_API_KEY}")),
    );

    let error = fake
        .client()
        .stores()
        .near(52.0, 4.0, &StoreSearch::new())
        .await
        .unwrap_err();

    assert_reason(&error, Reason::Upstream);
    assert!(!format!("{error} {error:?}").contains(FAKE_STORES_API_KEY));
    assert!(!error.message().contains("schwarz"));
}

#[tokio::test]
async fn page_reads_the_json_ld_of_a_store_page_without_a_key() {
    let fake = discovering();
    fake.transport()
        .queue(html_response("store-page-amsterdam-hemonylaan-25a.html"));

    let page = fake.client().stores().page(PAGE).await.unwrap();

    assert_eq!(
        page.url,
        "https://www.lidl.nl/s/nl-NL/winkel/amsterdam/hemonylaan-25a/"
    );
    assert_eq!(
        page.name.as_deref(),
        Some("Lidl - Amsterdam, Hemonylaan 25A")
    );
    assert_eq!(page.region.as_deref(), Some("Provincie Noord-Holland"));
    assert_eq!(
        page.services,
        ["Zelfscankassa\u{2019}s", "Lidl Plus", "Warme Bakker"]
    );
    assert_eq!(page.opening_hours.len(), 2);
    assert_eq!(page.opening_hours[1].days, ["Sunday"]);
    assert_eq!(fake.transport().request_count(), 1);
    assert_eq!(fake.requests()[0].url, page.url);
    assert!(fake.requests()[0].header("x-apikey").is_none());
}

#[tokio::test]
async fn page_accepts_urls_and_paths_without_a_trailing_slash() {
    let fake = FakeLidl::new();
    fake.seed_page(&PageFactory::store("Lidl"));
    fake.seed_page(&PageFactory::store("Lidl"));

    let first = fake
        .client()
        .stores()
        .page("/s/nl-NL/winkel/amsterdam/hemonylaan-25a")
        .await
        .unwrap();
    let second = fake
        .client()
        .stores()
        .page("https://www.lidl.nl/s/nl-NL/winkel/amsterdam/hemonylaan-25a/")
        .await
        .unwrap();

    assert_eq!(
        first.url,
        "https://www.lidl.nl/s/nl-NL/winkel/amsterdam/hemonylaan-25a"
    );
    assert_eq!(
        second.url,
        "https://www.lidl.nl/s/nl-NL/winkel/amsterdam/hemonylaan-25a/"
    );
}

#[tokio::test]
async fn page_rejects_hostile_paths_before_any_io() {
    let fake = FakeLidl::new();

    for path in [
        "/s/nl-NL/winkel/amsterdam/hemonylaan-25a/?x=1",
        "/s/nl-NL/winkel/",
        "/user-api/x",
        "https://evil.example/s/nl-NL/winkel/a/b/",
        "",
    ] {
        let error = fake.client().stores().page(path).await.unwrap_err();
        assert_reason(&error, Reason::InvalidArgument);
    }

    assert_eq!(fake.requests().len(), 0);
}

#[tokio::test]
async fn page_without_a_grocery_store_object_means_the_layout_changed() {
    let fake = FakeLidl::new();
    fake.seed_page(&PageFactory::with_json_ld(
        &json!({"@type": "Organization", "name": "Lidl"}),
        "x",
    ));

    let error = fake.client().stores().page(PAGE).await.unwrap_err();

    assert_reason(&error, Reason::InvalidResponse);
    assert_eq!(error.message(), "The Lidl page layout changed.");
}

#[tokio::test]
async fn page_takes_the_first_grocery_store_and_tolerates_single_objects_and_missing_parts() {
    let fake = FakeLidl::new();
    let organisation = PageFactory::with_json_ld(&json!({"@type": "Organization"}), "a");
    let first = PageFactory::with_json_ld(
        &json!({
            "@type": "GroceryStore",
            "name": "First",
            "hasOfferCatalog": {"itemListElement": {"itemOffered": {"name": "Bakery"}}},
            "openingHoursSpecification": {"dayOfWeek": "Monday", "opens": "08:00", "closes": 5},
            "geo": {"latitude": "52", "longitude": 4},
        }),
        "x",
    );
    let second =
        PageFactory::with_json_ld(&json!({"@type": "GroceryStore", "name": "Second"}), "x");
    fake.seed_page(&format!("{organisation}{first}{second}"));

    let page = fake.client().stores().page(PAGE).await.unwrap();

    assert_eq!(page.name.as_deref(), Some("First"));
    assert_eq!(page.services, ["Bakery"]);
    assert_eq!(page.opening_hours[0].days, ["Monday"]);
    assert_eq!(page.opening_hours[0].closes, None);
    assert!(page.latitude.is_none());
    assert_eq!(
        page.longitude.as_ref().and_then(serde_json::Number::as_i64),
        Some(4)
    );
    assert_eq!(page.street, None);
}

#[tokio::test]
async fn page_with_malformed_parts_fails() {
    for extra in [
        json!({"address": "x"}),
        json!({"openingHoursSpecification": [{"dayOfWeek": {"a": "b"}}]}),
        json!({"hasOfferCatalog": "x"}),
    ] {
        let fake = FakeLidl::new();
        let mut store = json!({"@type": "GroceryStore"});
        store
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        fake.seed_page(&PageFactory::with_json_ld(&store, "x"));

        let error = fake.client().stores().page(PAGE).await.unwrap_err();

        assert_reason(&error, Reason::InvalidResponse);
    }
}

#[tokio::test]
async fn page_failures_are_reported() {
    let fake = FakeLidl::new();
    fake.transport()
        .queue(HttpResponse::html(404, "<title>x</title>"));

    let error = fake.client().stores().page(PAGE).await.unwrap_err();

    assert_reason(&error, Reason::NotFound);
}

#[tokio::test]
async fn the_store_factory_builds_items_the_client_maps() {
    let fake = FakeLidl::new();
    fake.seed_stores(&[StoreFactory::item(
        "NL00001",
        "Utrecht",
        52.09,
        5.12,
        Some(2.5),
    )]);

    let stores = fake
        .client()
        .stores()
        .near(52.09, 5.12, &StoreSearch::new())
        .await
        .unwrap();

    assert_eq!(stores[0].name, "Utrecht");
    assert_eq!(
        stores[0]
            .distance_km
            .as_ref()
            .and_then(serde_json::Number::as_f64),
        Some(2.5)
    );
    assert_eq!(stores[0].services, ["lidlPlus"]);
}
