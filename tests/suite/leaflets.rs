//! Folders: slugs, ISO weeks, fallbacks and mapping.

use lidl::support::HttpResponse;
use lidl::testing::{FakeLidl, LEAFLET_PATH, LeafletFactory};
use lidl::{Config, Reason};
use serde_json::{Value, json};
use time::OffsetDateTime;

use super::common::{assert_reason, json_response};

fn requested_slugs(fake: &FakeLidl) -> Vec<String> {
    fake.requests()
        .iter()
        .map(|request| request.query("flyer_identifier").unwrap_or_default())
        .collect()
}

fn found() -> HttpResponse {
    HttpResponse::json(
        200,
        &json!({"success": true, "flyer": LeafletFactory::default_flyer()}),
    )
}

fn not_found() -> HttpResponse {
    HttpResponse::json(404, &json!({"success": false}))
}

#[tokio::test]
async fn the_slug_is_computed_from_the_iso_week_and_iso_year() {
    let cases = [
        ("2026-12-08", "hah-wk50-2026"),
        ("2026-12-07", "hah-wk50-2026"),
        ("2026-12-13", "hah-wk50-2026"),
        ("2026-12-14", "hah-wk51-2026"),
        ("2026-12-31", "hah-wk53-2026"),
        ("2027-01-01", "hah-wk53-2026"),
        ("2027-01-03", "hah-wk53-2026"),
        ("2027-01-04", "hah-wk01-2027"),
        ("2024-12-30", "hah-wk01-2025"),
        ("2021-01-03", "hah-wk53-2020"),
        ("2026-03-02", "hah-wk10-2026"),
        ("2026-03-01", "hah-wk09-2026"),
        ("2028-02-29", "hah-wk09-2028"),
    ];

    for (date, slug) in cases {
        let fake = FakeLidl::new();
        fake.seed_leaflet(&LeafletFactory::default_flyer());

        let leaflet = fake
            .client()
            .leaflets()
            .current_for_date(date)
            .await
            .unwrap();

        assert_eq!(leaflet.slug, slug, "{date}");
        assert_eq!(requested_slugs(&fake), [slug], "{date}");
    }
}

#[tokio::test]
async fn a_moment_is_converted_to_the_amsterdam_calendar_date() {
    let fake = FakeLidl::new();
    fake.seed_leaflet(&LeafletFactory::default_flyer());
    let moment = OffsetDateTime::from_unix_timestamp(1_796_599_800).unwrap();

    fake.client().leaflets().current_at(moment).await.unwrap();

    assert_eq!(requested_slugs(&fake), ["hah-wk50-2026"]);
}

#[tokio::test]
async fn a_moment_before_midnight_amsterdam_is_still_the_previous_week() {
    let fake = FakeLidl::new();
    fake.seed_leaflet(&LeafletFactory::default_flyer());
    let moment = OffsetDateTime::from_unix_timestamp(1_796_596_200).unwrap();

    fake.client().leaflets().current_at(moment).await.unwrap();

    assert_eq!(requested_slugs(&fake), ["hah-wk49-2026"]);
}

#[tokio::test]
async fn the_default_date_is_today_in_amsterdam_from_the_injected_clock() {
    let fake = FakeLidl::new();
    fake.clock().set_now(1_796_599_800);
    fake.seed_leaflet(&LeafletFactory::default_flyer());

    fake.client().leaflets().current().await.unwrap();

    assert_eq!(requested_slugs(&fake), ["hah-wk50-2026"]);
}

#[tokio::test]
async fn weeks_one_to_nine_try_the_padded_slug_first_and_then_the_unpadded_one() {
    let fake = FakeLidl::new();
    fake.transport().on(LEAFLET_PATH, not_found());
    fake.transport().on(LEAFLET_PATH, found());

    let leaflet = fake
        .client()
        .leaflets()
        .current_for_date("2026-01-28")
        .await
        .unwrap();

    assert_eq!(leaflet.slug, "hah-wk5-2026");
    assert_eq!(requested_slugs(&fake), ["hah-wk05-2026", "hah-wk5-2026"]);
    assert_eq!(fake.clock().sleeps_millis(), [500]);
}

#[tokio::test]
async fn the_padded_slug_wins_when_it_exists() {
    let fake = FakeLidl::new();
    fake.seed_leaflet(&LeafletFactory::default_flyer());

    let leaflet = fake
        .client()
        .leaflets()
        .current_for_date("2026-01-28")
        .await
        .unwrap();

    assert_eq!(leaflet.slug, "hah-wk05-2026");
    assert_eq!(fake.transport().request_count(), 1);
}

#[tokio::test]
async fn no_folder_for_the_week_is_not_found_after_the_last_attempt() {
    let early = FakeLidl::new();
    early.transport().on(LEAFLET_PATH, not_found());
    early.transport().on(LEAFLET_PATH, not_found());
    let error = early
        .client()
        .leaflets()
        .current_for_date("2026-01-28")
        .await
        .unwrap_err();
    assert_reason(&error, Reason::NotFound);
    assert_eq!(error.message(), "No folder is published for this week.");
    assert_eq!(early.transport().request_count(), 2);

    let late = FakeLidl::new();
    late.seed_missing_leaflet();
    let error = late
        .client()
        .leaflets()
        .current_for_date("2026-12-14")
        .await
        .unwrap_err();
    assert_reason(&error, Reason::NotFound);
    assert_eq!(error.message(), "No folder is published for this week.");
    assert_eq!(late.transport().request_count(), 1);
}

#[tokio::test]
async fn other_errors_do_not_trigger_the_unpadded_fallback() {
    let fake = FakeLidl::with_config(
        Config::new()
            .with_stores_api_key("test-key-000000000000000000000000")
            .with_read_attempts(1),
    )
    .unwrap();
    fake.transport()
        .on(LEAFLET_PATH, HttpResponse::new(403, ""));
    fake.transport().on(LEAFLET_PATH, found());

    let error = fake
        .client()
        .leaflets()
        .current_for_date("2026-01-28")
        .await
        .unwrap_err();

    assert_reason(&error, Reason::AccessDenied);
    assert_eq!(fake.transport().request_count(), 1);
}

#[tokio::test]
async fn invalid_dates_are_rejected_before_any_request() {
    let fake = FakeLidl::new();

    for date in [
        "2026-02-30",
        "2026-13-01",
        "26-01-01",
        "2026-1-1",
        "tomorrow",
        "",
        "2026-12-08\n",
        "2026/12/08",
    ] {
        let error = fake
            .client()
            .leaflets()
            .current_for_date(date)
            .await
            .unwrap_err();
        assert_reason(&error, Reason::InvalidArgument);
    }

    assert_eq!(fake.requests().len(), 0);
}

#[tokio::test]
async fn get_validates_the_slug_before_any_request() {
    let fake = FakeLidl::new();
    let long = "a".repeat(81);

    for slug in [
        "",
        "a",
        "HAH-WK50",
        "a&flyer_identifier=b",
        "../etc",
        long.as_str(),
    ] {
        let error = fake.client().leaflets().get(slug).await.unwrap_err();
        assert_reason(&error, Reason::InvalidArgument);
    }

    assert_eq!(fake.requests().len(), 0);
}

#[tokio::test]
async fn get_maps_an_unknown_folder_to_not_found() {
    let fake = FakeLidl::new();
    let mut response = json_response("flyer-error-404.json");
    response.status = 404;
    fake.transport().on(LEAFLET_PATH, response);

    let error = fake
        .client()
        .leaflets()
        .get("hah-wk49-2026")
        .await
        .unwrap_err();

    assert_reason(&error, Reason::NotFound);
    assert_eq!(error.message(), "Folder not found.");
    assert_eq!(error.status(), Some(404));
}

#[tokio::test]
async fn a_400_from_the_leaflet_service_is_an_upstream_error() {
    let fake = FakeLidl::new();
    let mut response = json_response("flyer-error-400.json");
    response.status = 400;
    fake.transport().on(LEAFLET_PATH, response);

    let error = fake
        .client()
        .leaflets()
        .get("hah-wk50-2026")
        .await
        .unwrap_err();

    assert_reason(&error, Reason::Upstream);
    assert_eq!(error.status(), Some(400));
    assert!(!error.message().contains("flyer_identifier"));
}

#[tokio::test]
async fn the_fixture_maps_pages_products_and_related_folders() {
    let fake = FakeLidl::new();
    fake.transport()
        .on(LEAFLET_PATH, json_response("flyer-hah-wk50-2026.json"));

    let leaflet = fake.client().leaflets().get("hah-wk50-2026").await.unwrap();

    assert_eq!(leaflet.slug, "hah-wk50-2026");
    assert_eq!(leaflet.id, "01a22ca1-5c4c-7877-ac31-70751c493070");
    assert_eq!(leaflet.is_active, Some(true));
    assert_eq!(leaflet.offer_start_date.as_deref(), Some("2026-12-07"));
    assert_eq!(leaflet.pages.len(), 4);
    assert_eq!(
        leaflet.pages[0].links[0].product_id.as_deref(),
        Some("100397597")
    );
    assert_eq!(leaflet.products.len(), 6);
    assert_eq!(leaflet.products[0].product_id, "100397597");
    assert_eq!(leaflet.products[0].price_cents, Some(1999));
    assert_eq!(
        leaflet.products[1].id,
        "01a24141-ea52-7530-8aec-04d4bccd6805"
    );
    assert_eq!(
        leaflet.products[0].url.as_deref(),
        Some("https://www.lidl.nl/p/hasbro-gezelschapsspellen/p100397597")
    );
    let description = leaflet.products[1].description.as_deref().unwrap();
    assert!(description.contains("RECCO\u{ae}"));
    assert!(!description.contains("&reg;"));
    assert_eq!(leaflet.related.len(), 4);
    assert_eq!(leaflet.related[1].slug, "hah-wk50-nf-2026");
    assert!(
        leaflet.pages[1]
            .key_words
            .as_deref()
            .unwrap()
            .contains("&Amp")
    );
}

#[tokio::test]
async fn optional_fields_become_null_and_lists_stay_empty() {
    let fake = FakeLidl::new();
    fake.seed_leaflet(&json!({
        "id": "abc", "name": 5, "isActive": "yes", "pages": null, "products": [], "relatedFlyers": null,
    }));

    let leaflet = fake.client().leaflets().get("hah-wk50-2026").await.unwrap();

    assert_eq!(leaflet.name, None);
    assert_eq!(leaflet.is_active, None);
    assert_eq!(leaflet.title, None);
    assert_eq!(leaflet.pages.len(), 0);
    assert_eq!(leaflet.products.len(), 0);
    assert_eq!(leaflet.related.len(), 0);
    let json = serde_json::to_string_pretty(&leaflet).unwrap();
    assert!(json.contains("\"products\": []"));
}

#[tokio::test]
async fn page_and_product_details() {
    let fake = FakeLidl::new();
    fake.seed_leaflet(&LeafletFactory::flyer(
        "abc",
        "t",
        &[json!({
            "number": 3, "width": 100.0, "height": "200", "type": 7,
            "links": [
                {"productDetails": {"productId": 12}, "url": 5},
                {"productDetails": {"title": "x"}},
                {"displayType": "link"},
            ],
        })],
        &json!({
            "k1": {"productId": 77, "title": "Thing", "price": 9.5, "currencyText": "USD",
                   "canonicalUrl": "https://elsewhere.test/x", "image": 4},
            "k2": {"productId": "78", "title": "Other", "price": "free", "canonicalUrl": "relative"},
        }),
    ));

    let leaflet = fake.client().leaflets().get("hah-wk50-2026").await.unwrap();

    let page = &leaflet.pages[0];
    assert_eq!(page.number, 3);
    assert_eq!(page.width, Some(100));
    assert_eq!(page.height, Some(200));
    assert_eq!(page.r#type, None);
    assert_eq!(page.links[0].product_id.as_deref(), Some("12"));
    assert_eq!(page.links[0].url, None);
    assert_eq!(page.links[1].product_id, None);
    assert_eq!(page.links[2].product_id, None);
    assert_eq!(leaflet.products[0].product_id, "77");
    assert_eq!(leaflet.products[0].price_cents, Some(950));
    assert_eq!(leaflet.products[0].currency, "USD");
    assert_eq!(
        leaflet.products[0].url.as_deref(),
        Some("https://elsewhere.test/x")
    );
    assert_eq!(leaflet.products[0].image_url, None);
    assert_eq!(leaflet.products[1].id, "k2");
    assert_eq!(leaflet.products[1].price_cents, None);
    assert_eq!(leaflet.products[1].currency, "EUR");
    assert_eq!(leaflet.products[1].url, None);
}

fn flyer_with(extra: &Value) -> Value {
    let mut flyer = json!({"id": "x"});
    if let (Some(target), Some(source)) = (flyer.as_object_mut(), extra.as_object()) {
        target.extend(source.clone());
    }

    json!({"success": true, "flyer": flyer})
}

#[tokio::test]
#[expect(clippy::too_many_lines, reason = "a table of malformed bodies")]
async fn malformed_upstream_data_fails_the_whole_call() {
    let bodies = [
        (
            "success false on a 200",
            json!({"success": false, "flyer": {"id": "x"}}),
        ),
        ("success missing", json!({"flyer": {"id": "x"}})),
        (
            "success as a string",
            json!({"success": "true", "flyer": {"id": "x"}}),
        ),
        ("no flyer", json!({"success": true})),
        ("flyer is a list", json!({"success": true, "flyer": [1, 2]})),
        ("flyer is a string", json!({"success": true, "flyer": "x"})),
        (
            "flyer without id",
            json!({"success": true, "flyer": {"name": "x"}}),
        ),
        (
            "flyer id wrong type",
            json!({"success": true, "flyer": {"id": 5}}),
        ),
        ("pages is a string", flyer_with(&json!({"pages": "none"}))),
        (
            "page is not an object",
            flyer_with(&json!({"pages": ["one"]})),
        ),
        (
            "page without number",
            flyer_with(&json!({"pages": [{"width": 1}]})),
        ),
        (
            "page number wrong type",
            flyer_with(&json!({"pages": [{"number": "1"}]})),
        ),
        (
            "links is a string",
            flyer_with(&json!({"pages": [{"number": 1, "links": "none"}]})),
        ),
        (
            "products is a list with items",
            flyer_with(&json!({"products": [{"productId": "1", "title": "t"}]})),
        ),
        (
            "products is a string",
            flyer_with(&json!({"products": "none"})),
        ),
        (
            "product is not an object",
            flyer_with(&json!({"products": {"k": "nope"}})),
        ),
        (
            "product without productId",
            flyer_with(&json!({"products": {"k": {"title": "t"}}})),
        ),
        (
            "product with an empty productId",
            flyer_with(&json!({"products": {"k": {"productId": "", "title": "t"}}})),
        ),
        (
            "product without title",
            flyer_with(&json!({"products": {"k": {"productId": "1"}}})),
        ),
        (
            "related is a string",
            flyer_with(&json!({"relatedFlyers": "none"})),
        ),
        (
            "related without slug",
            flyer_with(&json!({"relatedFlyers": [{"id": "y"}]})),
        ),
        (
            "product details is a string",
            flyer_with(&json!({"pages": [{"number": 1, "links": [{"productDetails": "x"}]}]})),
        ),
    ];

    for (name, body) in bodies {
        let fake = FakeLidl::new();
        fake.respond(LEAFLET_PATH, &body, 200);

        let error = fake
            .client()
            .leaflets()
            .get("hah-wk50-2026")
            .await
            .unwrap_err();

        assert_reason(&error, Reason::InvalidResponse);
        assert_eq!(
            error.message(),
            "Lidl returned an unexpected response shape. The upstream contract may have changed.",
            "{name}"
        );
    }
}
