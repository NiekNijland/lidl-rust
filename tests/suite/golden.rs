//! The golden files in `golden/`: canonical JSON produced from the fixtures through the real
//! client. They are shared byte for byte with the other ports. Run with `UPDATE_GOLDEN=1` to
//! rewrite them, for an intended change only.

use std::sync::Arc;

use lidl::support::Clock;
use lidl::testing::{FakeClock, FakeLidl, FakeTransport, GEOCODER_PATH, LEAFLET_PATH, STORES_PATH};
use lidl::{Config, Geocoder, PdokGeocoder, StoreSearch, to_canonical_json};
use serde::Serialize;

use super::common::{html_response, json_response};

const GROENTEN_FRUIT: &str = "/h/groenten-fruit/h10071012";
const KAAS_ZUIVEL_EIEREN: &str = "/h/kaas-zuivel-eieren/h10095761";

fn check<T: Serialize + ?Sized>(name: &str, value: &T) {
    let actual = to_canonical_json(value).unwrap();
    let path = format!("{}/golden/{name}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!("golden file {name} is missing ({e}); run with UPDATE_GOLDEN=1")
    });

    assert_eq!(actual, expected, "golden file {name} differs");
    assert!(actual.ends_with("}\n") || actual.ends_with("]\n"));
    assert!(!actual.contains("\\u") && !actual.contains("\\/") && !actual.contains('\t'));
    assert!(!actual.contains("x-apikey") && !actual.contains("test-key-"));
}

#[tokio::test]
async fn it_writes_the_leaflet_golden() {
    let fake = FakeLidl::new();
    fake.transport()
        .on(LEAFLET_PATH, json_response("flyer-hah-wk50-2026.json"));

    let leaflet = fake.client().leaflets().get("hah-wk50-2026").await.unwrap();

    check("leaflet.json", &leaflet);
}

#[tokio::test]
async fn it_writes_the_stores_near_golden() {
    let fake = FakeLidl::new();
    fake.transport()
        .on(STORES_PATH, json_response("stores-nearby.json"));

    let stores = fake
        .client()
        .stores()
        .near(
            52.3676,
            4.9041,
            &StoreSearch::new().with_radius_km(5).with_limit(3),
        )
        .await
        .unwrap();

    check("stores-near.json", &stores);
}

#[tokio::test]
async fn it_writes_the_store_golden() {
    let fake = FakeLidl::new();
    fake.transport()
        .on(STORES_PATH, json_response("store-single-NL00135.json"));

    let store = fake.client().stores().get("NL00135").await.unwrap();

    check("store.json", &store);
}

#[tokio::test]
async fn it_writes_the_store_page_golden() {
    let fake = FakeLidl::new();
    fake.transport()
        .queue(html_response("store-page-amsterdam-hemonylaan-25a.html"));

    let page = fake
        .client()
        .stores()
        .page("/s/nl-NL/winkel/amsterdam/hemonylaan-25a/")
        .await
        .unwrap();

    check("store-page.json", &page);
}

#[tokio::test]
async fn it_writes_the_category_goldens() {
    for (golden, path, fixture) in [
        (
            "category-groenten-fruit.json",
            GROENTEN_FRUIT,
            "category-groenten-fruit.html",
        ),
        (
            "category-kaas-zuivel-eieren.json",
            KAAS_ZUIVEL_EIEREN,
            "category-kaas-zuivel-eieren.html",
        ),
        (
            "category-nonfood.json",
            "/h/vershoudbakjes-en-voorraadpotten/h10070711",
            "category-nonfood-vershoudbakjes.html",
        ),
    ] {
        let fake = FakeLidl::new();
        fake.transport().queue(html_response(fixture));

        let page = fake.client().catalogue().category(path).await.unwrap();

        check(golden, &page);
    }
}

#[tokio::test]
async fn it_writes_the_product_goldens() {
    for (golden, path, fixture) in [
        (
            "product-food.json",
            "/p/avocado-ready-to-eat/p11150915",
            "product-food-11150915.html",
        ),
        (
            "product-nonfood.json",
            "/p/livarno-home-kunstkerstboom-180-cm/p100395734",
            "product-nonfood-100395734.html",
        ),
    ] {
        let fake = FakeLidl::new();
        fake.transport().queue(html_response(fixture));

        let product = fake.client().catalogue().product(path).await.unwrap();

        check(golden, &product);
    }
}

#[tokio::test]
async fn it_writes_the_offers_golden() {
    let fake = FakeLidl::new();
    fake.transport()
        .queue(html_response("category-groenten-fruit.html"))
        .queue(html_response("category-kaas-zuivel-eieren.html"));

    let offers = fake
        .client()
        .offers()
        .current(&[GROENTEN_FRUIT, KAAS_ZUIVEL_EIEREN])
        .await
        .unwrap();

    check("offers.json", &offers);
}

#[tokio::test]
async fn it_writes_the_geocode_golden() {
    let transport = Arc::new(FakeTransport::new());
    transport.on(GEOCODER_PATH, json_response("pdok-postcode-1012JS.json"));
    let clock: Arc<dyn Clock> = Arc::new(FakeClock::new());
    let geocoder = PdokGeocoder::new(&Config::new(), transport, clock).unwrap();

    let coordinates = geocoder.locate("1012JS").await.unwrap();

    check("geocode.json", &coordinates);
}

#[test]
fn it_keeps_the_golden_set_complete_and_free_of_stray_files() {
    let mut names: Vec<String> =
        std::fs::read_dir(format!("{}/golden", env!("CARGO_MANIFEST_DIR")))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
    names.sort();

    assert_eq!(
        names,
        [
            "category-groenten-fruit.json",
            "category-kaas-zuivel-eieren.json",
            "category-nonfood.json",
            "geocode.json",
            "leaflet.json",
            "offers.json",
            "product-food.json",
            "product-nonfood.json",
            "store-page.json",
            "store.json",
            "stores-near.json",
        ]
    );
}
