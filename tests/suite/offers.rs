//! Offers: Lidl Plus prices and markdowns across category pages.

use std::time::Duration;

use lidl::data::OfferKind;
use lidl::support::HttpResponse;
use lidl::testing::{FakeLidl, PageFactory, TileFactory};
use lidl::{Config, DEFAULT_CATEGORIES, Reason};

use super::common::assert_reason;

const FIRST: &str = "/h/groenten-fruit/h10071012";
const SECOND: &str = "/h/kaas-zuivel-eieren/h10095761";

fn tile(id: i64, title: &str, price: f64) -> TileFactory {
    TileFactory::new(id).title(title).price(price)
}

fn without_spacing() -> FakeLidl {
    FakeLidl::with_config(Config::new().with_request_interval(Duration::ZERO)).unwrap()
}

#[tokio::test]
async fn offers_split_lidl_plus_markdown_and_plain_items() {
    let fake = FakeLidl::new();
    fake.seed_page(&PageFactory::category(
        "A",
        &[
            tile(1, "Plain", 1.0).build(),
            tile(2, "Plus", 2.0)
                .lidl_plus_price(1.5)
                .highlight("-25%")
                .build(),
            tile(3, "Markdown", 3.0).old_price(4.0).build(),
            tile(4, "Both", 3.0)
                .lidl_plus_price(2.0)
                .old_price(4.0)
                .highlight("")
                .build(),
            tile(5, "Higher old price", 3.0).old_price(2.0).build(),
        ],
    ));

    let offers = fake.client().offers().current(&[FIRST]).await.unwrap();

    let ids: Vec<i64> = offers.iter().map(|offer| offer.id).collect();
    assert_eq!(ids, [2, 3, 4]);
    assert_eq!(offers[0].kind, OfferKind::LidlPlus);
    assert_eq!(offers[0].price_cents, 150);
    assert_eq!(offers[0].previous_price_cents, Some(200));
    assert_eq!(offers[0].discount_percent, Some(25));
    assert_eq!(offers[0].category_path, FIRST);
    assert_eq!(
        offers[0].valid_until.as_deref(),
        Some("2026-12-13T22:59:59Z")
    );
    assert_eq!(offers[1].kind, OfferKind::Markdown);
    assert_eq!(offers[1].price_cents, 300);
    assert_eq!(offers[1].previous_price_cents, Some(400));
    assert_eq!(offers[1].discount_percent, Some(25));
    assert_eq!(offers[1].valid_from, None);
    assert_eq!(offers[2].kind, OfferKind::LidlPlus);
    assert_eq!(offers[2].price_cents, 200);
    assert_eq!(offers[2].previous_price_cents, Some(300));
    assert_eq!(offers[2].discount_percent, Some(33));
}

#[tokio::test]
async fn a_zero_regular_price_gives_no_computed_percentage() {
    let fake = FakeLidl::new();
    fake.seed_page(&PageFactory::category(
        "A",
        &[tile(1, "Free", 0.0)
            .lidl_plus_price(0.5)
            .highlight("")
            .build()],
    ));

    let offers = fake.client().offers().current(&[FIRST]).await.unwrap();

    assert_eq!(offers[0].discount_percent, None);
}

#[tokio::test]
async fn categories_are_fetched_in_order_and_the_first_category_wins_duplicates() {
    let fake = FakeLidl::new();
    fake.seed_page(&PageFactory::category(
        "A",
        &[tile(1, "One", 1.0).lidl_plus_price(0.5).build()],
    ));
    fake.seed_page(&PageFactory::category(
        "B",
        &[
            tile(1, "One again", 1.0).lidl_plus_price(0.4).build(),
            tile(2, "Two", 1.0).lidl_plus_price(0.5).build(),
        ],
    ));
    let second_url = format!("https://www.lidl.nl{SECOND}");

    let offers = fake
        .client()
        .offers()
        .current(&[FIRST, second_url.as_str()])
        .await
        .unwrap();

    let titles: Vec<&str> = offers.iter().map(|offer| offer.title.as_str()).collect();
    assert_eq!(titles, ["One", "Two"]);
    let paths: Vec<&str> = offers
        .iter()
        .map(|offer| offer.category_path.as_str())
        .collect();
    assert_eq!(paths, [FIRST, SECOND]);
    assert_eq!(
        fake.transport().urls(),
        [format!("https://www.lidl.nl{FIRST}"), second_url]
    );
    assert_eq!(fake.clock().sleeps_millis(), [500]);
}

#[tokio::test]
async fn an_item_that_is_not_an_offer_does_not_block_a_later_offer_with_the_same_id() {
    let fake = without_spacing();
    fake.seed_page(&PageFactory::category(
        "A",
        &[tile(1, "Plain", 1.0).build()],
    ));
    fake.seed_page(&PageFactory::category(
        "B",
        &[tile(1, "Offer", 1.0).lidl_plus_price(0.5).build()],
    ));

    let offers = fake
        .client()
        .offers()
        .current(&[FIRST, SECOND])
        .await
        .unwrap();

    assert_eq!(offers.len(), 1);
    assert_eq!(offers[0].title, "Offer");
    assert_eq!(offers[0].category_path, SECOND);
}

#[tokio::test]
async fn the_default_categories_are_fetched_when_none_are_given() {
    let fake = without_spacing();
    for _ in DEFAULT_CATEGORIES {
        fake.seed_page(&PageFactory::category("X", &[]));
    }

    let offers = fake.client().offers().current_default().await.unwrap();

    assert_eq!(offers.len(), 0);
    assert_eq!(fake.transport().request_count(), 14);
    let expected: Vec<String> = DEFAULT_CATEGORIES
        .iter()
        .map(|path| format!("https://www.lidl.nl{path}"))
        .collect();
    assert_eq!(fake.transport().urls(), expected);
}

#[test]
fn the_default_categories_are_valid_distinct_paths() {
    let mut paths = DEFAULT_CATEGORIES.to_vec();
    paths.sort_unstable();
    paths.dedup();
    assert_eq!(paths.len(), 14);
    let pattern = regex::Regex::new("^/h/[a-z0-9-]{1,100}/h[0-9]{5,10}$").unwrap();
    for path in DEFAULT_CATEGORIES {
        assert!(pattern.is_match(path), "{path}");
    }
}

#[tokio::test]
async fn invalid_category_lists_fail_before_any_io() {
    let fake = FakeLidl::new();
    let none: [&str; 0] = [];
    let too_many: Vec<String> = (0..21).map(|_| FIRST.to_owned()).collect();
    let too_many_distinct: Vec<String> = (0..21)
        .map(|i| format!("/h/cat-{i}/h{}", 10_000 + i))
        .collect();

    let error = fake.client().offers().current(&none).await.unwrap_err();
    assert_reason(&error, Reason::InvalidArgument);
    let error = fake
        .client()
        .offers()
        .current(&[FIRST, FIRST])
        .await
        .unwrap_err();
    assert_reason(&error, Reason::InvalidArgument);
    let error = fake
        .client()
        .offers()
        .current(&["/h/a/h1"])
        .await
        .unwrap_err();
    assert_reason(&error, Reason::InvalidArgument);
    let error = fake.client().offers().current(&too_many).await.unwrap_err();
    assert_reason(&error, Reason::InvalidArgument);
    let error = fake
        .client()
        .offers()
        .current(&too_many_distinct)
        .await
        .unwrap_err();
    assert_reason(&error, Reason::InvalidArgument);

    assert_eq!(fake.requests().len(), 0);
}

#[tokio::test]
async fn a_failing_category_fails_the_whole_call() {
    let fake = FakeLidl::new();
    fake.seed_page(&PageFactory::category(
        "A",
        &[tile(1, "One", 1.0).lidl_plus_price(0.5).build()],
    ));
    fake.transport().queue(HttpResponse::html(404, ""));

    let error = fake
        .client()
        .offers()
        .current(&[FIRST, SECOND])
        .await
        .unwrap_err();

    assert_reason(&error, Reason::NotFound);
}
