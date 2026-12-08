//! Category and product pages.

use lidl::Reason;
use lidl::support::HttpResponse;
use lidl::testing::{FakeLidl, PageFactory, TileFactory};
use serde_json::{Value, json};

use super::common::{assert_reason, html_response};

const CATEGORY: &str = "/h/groenten-fruit/h10071012";
const PRODUCT: &str = "/p/avocado-ready-to-eat/p11150915";

fn tile(id: i64, title: &str, price: f64) -> TileFactory {
    TileFactory::new(id).title(title).price(price)
}

#[tokio::test]
async fn a_category_page_maps_its_tiles_in_page_order() {
    let fake = FakeLidl::new();
    fake.seed_page(&PageFactory::category(
        "Groenten & fruit",
        &[
            tile(1, "Een", 1.0).build(),
            tile(2, "Twee", 2.0).lidl_plus_price(1.5).build(),
            tile(3, "Drie", 3.0).old_price(4.0).build(),
        ],
    ));

    let page = fake.client().catalogue().category(CATEGORY).await.unwrap();

    assert_eq!(page.url, "https://www.lidl.nl/h/groenten-fruit/h10071012");
    assert_eq!(page.title.as_deref(), Some("Groenten & fruit"));
    let ids: Vec<i64> = page.items.iter().map(|item| item.id).collect();
    assert_eq!(ids, [1, 2, 3]);
    assert_eq!(page.items[0].price_cents, 100);
    assert!(page.items[0].lidl_plus.is_none());
    let plus = page.items[1].lidl_plus.as_ref().unwrap();
    assert_eq!(plus.price_cents, 150);
    assert_eq!(plus.label.as_deref(), Some("met Lidl Plus"));
    assert_eq!(plus.valid_from.as_deref(), Some("2026-12-02T23:00Z"));
    assert_eq!(page.items[2].previous_price_cents, Some(400));
    assert_eq!(page.items[2].discount_percent, Some(25));
    assert!(page.items[0].in_store_only);
    assert_eq!(page.items[0].packaging.as_deref(), Some("2 Stk."));
    assert_eq!(
        page.items[0].url.as_deref(),
        Some("https://www.lidl.nl/p/een/p1")
    );
    assert_eq!(
        page.items[0].image_url.as_deref(),
        Some("https://www.lidl.nl/assets/gcp1.png")
    );
    assert_eq!(
        fake.transport().urls()[0],
        "https://www.lidl.nl/h/groenten-fruit/h10071012"
    );
}

#[tokio::test]
async fn the_real_category_fixture_maps() {
    let fake = FakeLidl::new();
    fake.transport()
        .queue(html_response("category-groenten-fruit.html"));

    let page = fake.client().catalogue().category(CATEGORY).await.unwrap();

    assert_ne!(page.items.len(), 0);
    let mut ids: Vec<i64> = page.items.iter().map(|item| item.id).collect();
    let total = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), total);
}

#[tokio::test]
async fn full_urls_are_accepted_and_duplicates_keep_the_first_tile() {
    let fake = FakeLidl::new();
    fake.seed_page(&PageFactory::category(
        "X",
        &[
            tile(5, "Eerste", 1.0).build(),
            tile(5, "Tweede", 2.0).build(),
        ],
    ));

    let page = fake
        .client()
        .catalogue()
        .category("https://www.lidl.nl/h/groenten-fruit/h10071012")
        .await
        .unwrap();

    assert_eq!(page.items.len(), 1);
    assert_eq!(page.items[0].title, "Eerste");
}

#[tokio::test]
async fn tile_variants() {
    let fake = FakeLidl::new();
    let tiles = [
        tile(1, "Online", 1.0)
            .online(true)
            .with_field("fullTitle", Value::Null)
            .with_field("title", json!("Short title"))
            .build(),
        tile(2, "Numeric strings", 1.0)
            .with_field("productId", json!("2"))
            .with_field("price", json!({"price": "2.49"}))
            .build(),
        tile(3, "No extras", 1.0)
            .with_field("canonicalUrl", json!("javascript:x"))
            .with_field("image", json!("http://x"))
            .with_field("imageList", json!([5, "https://www.lidl.nl/a.png"]))
            .with_field("keyfacts", json!("x"))
            .with_field("category", json!(5))
            .build(),
        tile(4, "Plus without price", 1.0)
            .with_field("lidlPlus", json!([{"highlightText": "-10%"}]))
            .build(),
        tile(5, "Regions", 1.0)
            .lidl_plus_price(0.9)
            .with_field(
                "regionsPrices",
                json!({
                    "abc": {"currentLidlPlusPrice": {"price": {"startDate": "wrong"}}},
                    "3": {"currentLidlPlusPrice": {"price": {"startDate": "three", "endDate": "three-end"}}},
                    "2": {"currentLidlPlusPrice": {"price": {"startDate": "two", "endDate": "two-end"}}},
                }),
            )
            .build(),
        tile(6, "Empty regions", 1.0)
            .lidl_plus_price(0.9)
            .with_field("regionsPrices", json!({"x": 1}))
            .build(),
        tile(7, "Plus as list item", 1.0)
            .lidl_plus_price(0.9)
            .with_field("lidlPlus", json!(["nope"]))
            .build(),
        tile(8, "Discount only", 1.0)
            .with_field(
                "price",
                json!({"price": 1.0, "discount": {"deletedPrice": 1.5, "percentageDiscount": "33"}}),
            )
            .build(),
    ];
    fake.seed_page(&PageFactory::category("X", &tiles));

    let items = fake
        .client()
        .catalogue()
        .category(CATEGORY)
        .await
        .unwrap()
        .items;

    assert_eq!(items[0].title, "Short title");
    assert!(!items[0].in_store_only);
    assert_eq!(items[1].price_cents, 249);
    assert_eq!(items[1].packaging, None);
    assert_eq!(items[2].url, None);
    assert_eq!(items[2].category, None);
    assert_eq!(items[2].category_path, None);
    assert_eq!(
        items[2].image_url.as_deref(),
        Some("https://www.lidl.nl/a.png")
    );
    assert!(items[3].lidl_plus.is_none());
    let regions = items[4].lidl_plus.as_ref().unwrap();
    assert_eq!(regions.valid_from.as_deref(), Some("two"));
    assert_eq!(regions.valid_until.as_deref(), Some("two-end"));
    assert_eq!(items[5].lidl_plus.as_ref().unwrap().valid_from, None);
    assert!(items[6].lidl_plus.is_none());
    assert_eq!(items[7].previous_price_cents, Some(150));
    assert_eq!(items[7].discount_percent, Some(33));
}

#[tokio::test]
async fn a_broken_tile_means_the_layout_changed() {
    let broken = [
        ("no product id", ("productId", Value::Null)),
        ("product id zero", ("productId", json!(0))),
        ("product id text", ("productId", json!("abc"))),
        ("title is a number", ("fullTitle", json!(5))),
        ("no price", ("price", json!([]))),
        ("price is a list", ("price", json!([1]))),
        ("price is text", ("price", json!({"price": "gratis"}))),
    ];

    for (name, (key, value)) in broken {
        let fake = FakeLidl::new();
        fake.seed_page(&PageFactory::category(
            "X",
            &[
                TileFactory::new(1).build(),
                TileFactory::new(2).with_field(key, value).build(),
            ],
        ));

        let error = fake
            .client()
            .catalogue()
            .category(CATEGORY)
            .await
            .unwrap_err();

        assert_reason(&error, Reason::InvalidResponse);
        assert_eq!(error.message(), "The Lidl page layout changed.", "{name}");
    }

    let fake = FakeLidl::new();
    fake.seed_page(&PageFactory::category(
        "X",
        &[TileFactory::new(2)
            .with_field("fullTitle", Value::Null)
            .with_field("title", Value::Null)
            .build()],
    ));
    let error = fake
        .client()
        .catalogue()
        .category(CATEGORY)
        .await
        .unwrap_err();
    assert_reason(&error, Reason::InvalidResponse);
}

#[tokio::test]
async fn tiles_that_are_not_json_objects_mean_the_layout_changed() {
    for data in ["not json", "5", "\"text\"", "null", "[1,2]"] {
        let fake = FakeLidl::new();
        fake.seed_page(&format!(
            "<title>x</title><div data-grid-data=\"{}\"></div>",
            html_escape::encode_double_quoted_attribute(data)
        ));

        let error = fake
            .client()
            .catalogue()
            .category(CATEGORY)
            .await
            .unwrap_err();

        assert_reason(&error, Reason::InvalidResponse);
    }
}

#[tokio::test]
async fn a_page_without_tiles_is_an_empty_category_with_no_title() {
    let fake = FakeLidl::new();
    fake.seed_page("<html><body>no tiles</body></html>");

    let page = fake.client().catalogue().category(CATEGORY).await.unwrap();

    assert_eq!(page.items.len(), 0);
    assert_eq!(page.title, None);
}

#[tokio::test]
async fn hostile_paths_fail_before_any_io() {
    let fake = FakeLidl::new();
    let categories = [
        "",
        "/h/x/h1",
        "/h/groenten-fruit/h10071012?page=2",
        "/h/groenten-fruit/h10071012/",
        "/h/../h10071012",
        "/p/avocado/p11150915",
        "https://evil.example/h/groenten-fruit/h10071012",
        "//evil.example/h/a/h12345",
        "/h/a/h12345\n",
        "/h/groenten-fruit/h10071012#x",
    ];
    for path in categories {
        let error = fake.client().catalogue().category(path).await.unwrap_err();
        assert_reason(&error, Reason::InvalidArgument);
    }

    let products = [
        "",
        "/p/x/p1",
        "/p/avocado/p11150915?x=1",
        "/h/groenten-fruit/h10071012",
        "https://www.lidl.nl/p/../p11150915",
    ];
    for path in products {
        let error = fake.client().catalogue().product(path).await.unwrap_err();
        assert_reason(&error, Reason::InvalidArgument);
    }

    assert_eq!(fake.requests().len(), 0);
}

#[tokio::test]
async fn a_missing_page_is_not_found() {
    let fake = FakeLidl::new();
    fake.seed_page_with_status("<title>Niet gevonden</title>", 404);

    let error = fake
        .client()
        .catalogue()
        .category(CATEGORY)
        .await
        .unwrap_err();

    assert_reason(&error, Reason::NotFound);
    assert_eq!(error.message(), "Page not found.");
    assert_eq!(error.status(), Some(404));
}

#[tokio::test]
async fn a_product_page_maps_the_json_ld() {
    let fake = FakeLidl::new();
    fake.transport()
        .queue(html_response("product-food-11150915.html"));

    let product = fake.client().catalogue().product(PRODUCT).await.unwrap();

    assert_eq!(product.id, 11_150_915);
    assert_eq!(product.currency, "EUR");
    assert_ne!(product.image_urls.len(), 0);
    assert_eq!(
        fake.transport().urls()[0],
        "https://www.lidl.nl/p/avocado-ready-to-eat/p11150915"
    );
}

#[tokio::test]
async fn a_full_product_maps_every_field() {
    let fake = FakeLidl::new();
    fake.seed_page(&PageFactory::with_json_ld(
        &json!({
            "@type": "Product",
            "sku": 100_042,
            "name": "Blender mixer",
            "brand": {"name": "Silvercrest"},
            "gtin13": ["4056489000000"],
            "image": "https://www.lidl.nl/a.png",
            "description": "  Krachtig \n  en stil ",
            "url": "https://www.lidl.nl/p/blender/p100042",
            "offers": {"price": "19.99", "priceCurrency": "EUR", "availability": "https://schema.org/InStock"},
            "aggregateRating": {"ratingValue": 4.5, "ratingCount": "12"},
        }),
        "x",
    ));

    let first = fake
        .client()
        .catalogue()
        .product("/p/blender/p100042")
        .await
        .unwrap();

    assert_eq!(first.id, 100_042);
    assert_eq!(first.title, "Blender mixer");
    assert_eq!(first.brand.as_deref(), Some("Silvercrest"));
    assert_eq!(first.gtin.as_deref(), Some("4056489000000"));
    assert_eq!(first.price_cents, Some(1999));
    assert_eq!(first.availability.as_deref(), Some("InStock"));
    assert!(!first.in_store_only);
    assert_eq!(first.image_urls, ["https://www.lidl.nl/a.png"]);
    assert_eq!(
        first
            .rating_value
            .as_ref()
            .and_then(serde_json::Number::as_f64),
        Some(4.5)
    );
    assert_eq!(first.rating_count, Some(12));
    assert_eq!(first.description.as_deref(), Some("Krachtig en stil"));
    assert_eq!(first.url, "https://www.lidl.nl/p/blender/p100042");
}

#[tokio::test]
async fn a_bare_product_falls_back_to_defaults() {
    let fake = FakeLidl::new();
    fake.seed_page(&PageFactory::with_json_ld(
        &json!({
            "@type": "Product",
            "sku": "100043",
            "name": "Kaal",
            "gtin": "123",
            "gtin13": "4056489111111",
            "image": ["http://insecure", 7],
            "offers": "none",
            "url": "javascript:x",
        }),
        "x",
    ));

    let second = fake
        .client()
        .catalogue()
        .product("/p/kaal/p100043")
        .await
        .unwrap();

    assert_eq!(second.gtin.as_deref(), Some("4056489111111"));
    assert_eq!(second.price_cents, None);
    assert_eq!(second.currency, "EUR");
    assert_eq!(second.availability, None);
    assert_eq!(second.image_urls.len(), 0);
    assert_eq!(second.url, "https://www.lidl.nl/p/kaal/p100043");
}

#[tokio::test]
async fn a_product_falls_back_to_the_plain_gtin_and_ignores_a_list_rating() {
    let fake = FakeLidl::new();
    fake.seed_page(&PageFactory::with_json_ld(
        &json!({
            "@type": "Product",
            "sku": "100044",
            "name": "Alleen gtin",
            "gtin": "99",
            "brand": "x",
            "aggregateRating": [{"ratingValue": 5}],
        }),
        "x",
    ));

    let third = fake
        .client()
        .catalogue()
        .product("/p/alleen-gtin/p100044")
        .await
        .unwrap();

    assert_eq!(third.gtin.as_deref(), Some("99"));
    assert_eq!(third.brand, None);
    assert_eq!(
        third
            .rating_value
            .as_ref()
            .and_then(serde_json::Number::as_i64),
        Some(5)
    );
}

#[tokio::test]
async fn a_product_page_without_a_usable_product_means_the_layout_changed() {
    let bodies = [
        "<title>x</title>".to_owned(),
        PageFactory::with_json_ld(&json!({"@type": "Organization"}), "x"),
        PageFactory::with_json_ld(&json!({"@type": "Product", "name": "No sku"}), "x"),
        PageFactory::with_json_ld(
            &json!({"@type": "Product", "sku": "0", "name": "Zero"}),
            "x",
        ),
        PageFactory::with_json_ld(&json!({"@type": "Product", "sku": "5"}), "x"),
    ];

    for body in bodies {
        let fake = FakeLidl::new();
        fake.seed_page(&body);

        let error = fake
            .client()
            .catalogue()
            .product(PRODUCT)
            .await
            .unwrap_err();

        assert_reason(&error, Reason::InvalidResponse);
    }
}

#[tokio::test]
async fn a_wrong_content_type_or_challenge_page_is_access_denied() {
    let fake = FakeLidl::new();
    fake.transport()
        .queue(HttpResponse::new(200, "{}").with_header("content-type", "application/json"));
    let error = fake
        .client()
        .catalogue()
        .category(CATEGORY)
        .await
        .unwrap_err();
    assert_reason(&error, Reason::AccessDenied);

    fake.transport().queue(HttpResponse::html(
        200,
        "<html><title>Just a moment...</title></html>",
    ));
    let error = fake
        .client()
        .catalogue()
        .category(CATEGORY)
        .await
        .unwrap_err();
    assert_reason(&error, Reason::AccessDenied);
}
