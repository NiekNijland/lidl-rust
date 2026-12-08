//! Opt-in live checks. They are anonymous and read-only, run at low volume with the default
//! honest user agent and the default request spacing, and stop on any bot challenge instead of
//! working around it.
//!
//! Run with `LIDL_LIVE_TESTS=1 cargo test --all-features --test live -- --ignored --test-threads=1`.
#![cfg(test)]
#![cfg(feature = "testing")]

use std::time::Duration;

use lidl::data::OfferKind;
use lidl::{Config, DEFAULT_CATEGORIES, Lidl, Reason, StoreSearch};

const CATEGORY: &str = "/h/groenten-fruit/h10071012";

fn enabled() -> bool {
    let on = std::env::var("LIDL_LIVE_TESTS").is_ok_and(|value| value == "1");
    if !on {
        eprintln!("Opt in with LIDL_LIVE_TESTS=1. Live tests only read public Lidl data.");
    }

    on
}

/// Pauses between tests so the whole run stays at a low request rate.
async fn pause() {
    tokio::time::sleep(Duration::from_secs(2)).await;
}

#[tokio::test]
#[ignore = "talks to the real Lidl services; opt in with LIDL_LIVE_TESTS=1"]
async fn live_current_leaflet() {
    if !enabled() {
        return;
    }

    let leaflet = Lidl::new().unwrap().leaflets().current().await.unwrap();

    let slug = regex::Regex::new("^hah-wk[0-9]{1,2}-[0-9]{4}$").unwrap();
    assert!(slug.is_match(&leaflet.slug), "{}", leaflet.slug);
    assert_ne!(leaflet.id, "");
    assert_ne!(leaflet.pages.len(), 0);
    assert_ne!(leaflet.products.len(), 0);
    pause().await;
}

#[tokio::test]
#[ignore = "talks to the real Lidl services; opt in with LIDL_LIVE_TESTS=1"]
async fn live_stores_near_amsterdam_discover_the_key_and_keep_it_for_the_client() {
    if !enabled() {
        return;
    }
    let lidl = Lidl::new().unwrap();
    let search = StoreSearch::new().with_radius_km(5).with_limit(5);

    let stores = lidl.stores().near(52.3676, 4.9041, &search).await.unwrap();

    assert_ne!(stores.len(), 0);
    let pattern = regex::Regex::new("^NL[0-9]{5}$").unwrap();
    assert!(pattern.is_match(&stores[0].id), "{}", stores[0].id);
    assert_ne!(stores[0].opening_days.len(), 0);
    assert_eq!(
        lidl.stores().get(&stores[0].id).await.unwrap().id,
        stores[0].id
    );
    pause().await;
}

#[tokio::test]
#[ignore = "talks to the real Lidl services; opt in with LIDL_LIVE_TESTS=1"]
async fn live_postal_code_lookup() {
    if !enabled() {
        return;
    }
    let search = StoreSearch::new().with_radius_km(5).with_limit(3);

    let stores = Lidl::new()
        .unwrap()
        .stores()
        .by_postal_code("1012 JS", &search)
        .await
        .unwrap();

    assert_ne!(stores.len(), 0);
    assert!(stores[0].distance_km.is_some());
    pause().await;
}

#[tokio::test]
#[ignore = "talks to the real Lidl services; opt in with LIDL_LIVE_TESTS=1"]
async fn live_store_page() {
    if !enabled() {
        return;
    }

    let page = Lidl::new()
        .unwrap()
        .stores()
        .page("/s/nl-NL/winkel/amsterdam/hemonylaan-25a/")
        .await
        .unwrap();

    assert!(
        page.name
            .as_deref()
            .unwrap_or_default()
            .contains("Hemonylaan")
    );
    assert_ne!(page.opening_hours.len(), 0);
    pause().await;
}

#[tokio::test]
#[ignore = "talks to the real Lidl services; opt in with LIDL_LIVE_TESTS=1"]
async fn live_category_and_product_pages() {
    if !enabled() {
        return;
    }
    let lidl = Lidl::new().unwrap();

    let category = lidl.catalogue().category(CATEGORY).await.unwrap();

    assert_ne!(category.items.len(), 0);
    let item = &category.items[0];
    let url = item
        .url
        .as_deref()
        .expect("the first item has a product url");
    let path = url.strip_prefix("https://www.lidl.nl").unwrap_or(url);
    let product = lidl.catalogue().product(path).await.unwrap();
    assert_eq!(product.id, item.id);
    assert_eq!(product.currency, "EUR");
    pause().await;
}

#[tokio::test]
#[ignore = "talks to the real Lidl services; opt in with LIDL_LIVE_TESTS=1"]
async fn live_a_wrong_slug_is_redirected_and_a_wrong_id_is_not_found() {
    if !enabled() {
        return;
    }
    let lidl = Lidl::new().unwrap();

    let page = lidl
        .catalogue()
        .category("/h/verkeerde-slug/h10071012")
        .await
        .unwrap();
    assert_ne!(page.items.len(), 0);

    let error = lidl
        .catalogue()
        .category("/h/groenten-fruit/h99999999")
        .await
        .unwrap_err();
    assert_eq!(error.reason(), Reason::NotFound);
    pause().await;
}

#[tokio::test]
#[ignore = "talks to the real Lidl services; opt in with LIDL_LIVE_TESTS=1"]
async fn live_offers_from_two_categories() {
    if !enabled() {
        return;
    }

    let offers = Lidl::new()
        .unwrap()
        .offers()
        .current(&[CATEGORY, "/h/kaas-zuivel-eieren/h10095761"])
        .await
        .unwrap();

    assert_ne!(offers.len(), 0);
    for offer in &offers {
        assert!(matches!(
            offer.kind,
            OfferKind::LidlPlus | OfferKind::Markdown
        ));
        assert!(offer.price_cents > 0);
    }
    pause().await;
}

#[tokio::test]
#[ignore = "talks to the real Lidl services; opt in with LIDL_LIVE_TESTS=1"]
async fn live_default_categories_all_resolve() {
    if !enabled() {
        return;
    }
    let lidl =
        Lidl::with_config(Config::new().with_request_interval(Duration::from_secs(1))).unwrap();

    let offers = lidl.offers().current(&DEFAULT_CATEGORIES).await.unwrap();

    assert!(offers.iter().all(|offer| offer.price_cents > 0));
    pause().await;
}
