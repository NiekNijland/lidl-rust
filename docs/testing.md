---
title: Testing
weight: 6
---

## In your application

Enable the `testing` feature. `testing::FakeLidl` builds a real `Lidl` wired to a scripted transport and a clock that records sleeps, so your code runs through the real validation, store key handling and resilience layers without network or sleeping:

```rust
use lidl::testing::{FakeLidl, LeafletFactory, PageFactory, StoreFactory, TileFactory};
use lidl::StoreSearch;
use serde_json::json;

# #[tokio::main(flavor = "current_thread")]
# async fn main() -> Result<(), lidl::Error> {
let fake = FakeLidl::new(); // uses the fake store key test-key-000000000000000000000000

fake.seed_leaflet(&LeafletFactory::flyer("id", "07/12 - 13/12", &[], &json!({})));
fake.seed_stores(&[StoreFactory::item("NL00135", "Amsterdam", 52.35, 4.9, Some(1.2))]);
fake.seed_page(&PageFactory::category(
    "Groenten & fruit",
    &[TileFactory::new(1).title("Avocado").price(1.99).lidl_plus_price(1.49).build()],
));

let lidl = fake.client();
let folder = lidl.leaflets().get("hah-wk50-2026").await?;
let stores = lidl.stores().near(52.35, 4.9, &StoreSearch::new()).await?;
let offers = lidl.offers().current(&["/h/groenten-fruit/h10071012"]).await?;

assert_eq!(folder.title.as_deref(), Some("07/12 - 13/12"));
assert_eq!(stores[0].id, "NL00135");
assert_eq!(offers[0].price_cents, 149);
assert_eq!(fake.paths().len(), 3);
# Ok(())
# }
```

- `seed_leaflet`, `seed_missing_leaflet`, `seed_stores`, `seed_geocode`, `seed_page`, `seed_page_with_status` and `respond(path, &json, status)` queue answers. Pages are answered in the order they are seeded.
- `fake.transport()` queues responses per path (`on`, `on_error`, `on_responder`, `always`) or globally (`queue`, `queue_error`, `queue_failure`, `queue_responder`) and records every request (`requests`, `requests_to`, `urls`, `request_count`). A request without a scripted response fails with a connection error instead of reaching the network.
- `fake.clock()` records the sleeps (`sleeps`, `sleeps_millis`) and can `advance_millis` or `set_now`.
- `FakeLidl::with_config(Config::new())` keeps whatever the configuration says about the store key (no key: discovery runs against the scripted transport).
- Factories: `LeafletFactory`, `PageFactory`, `StoreFactory` and the `TileFactory` builder.

`FakeTransport` and `FakeClock` also work on their own: pass them to `Lidl::builder()`.

## This crate's tests

```bash
scripts/check.sh                 # fmt, clippy, nextest, doctests, rustdoc, deny, machete, typos
FULL=1 scripts/check.sh          # plus cargo llvm-cov with the 85% floor
cargo nextest run --all-features # the offline suite only
```

The suite covers the transport and its resilience rules (exact sleep sequences, request spacing, long `Retry-After` returned not slept, challenges and 403 never retried, size limit, redirect rules), the default transport against a local server, store key discovery and rediscovery, the store key never appearing in errors or debug output, every resource (leaflets, stores, catalogue, offers), the path guards, the geocoder, configuration, the fakes, property tests of the parsers and the golden files.

### Fixtures

`tests/fixtures/` holds real public captures of December 2026 (folder, stores, category pages, product pages, a store page, a PDOK answer and the error bodies). They are not edited or re-recorded; the tests map them through the real client.

### Golden files

`golden/` contains canonical JSON produced from the fixtures through the real client: `leaflet.json`, `stores-near.json`, `store.json`, `store-page.json`, `category-groenten-fruit.json`, `category-kaas-zuivel-eieren.json`, `category-nonfood.json`, `product-food.json`, `product-nonfood.json`, `offers.json` and `geocode.json`. Keys are camelCase in declaration order, 2-space indent, UTF-8 with unescaped slashes and unicode, numbers keep their upstream form, trailing newline. The `golden` tests assert that the implementation reproduces them byte for byte. The other ports produce the same files; regenerate with `UPDATE_GOLDEN=1 cargo test --all-features --test suite golden` only for an intended change.

### Live tests

Live tests are opt-in and never run by default:

```bash
LIDL_LIVE_TESTS=1 cargo test --all-features --test live -- --ignored --test-threads=1
```

Without `LIDL_LIVE_TESTS=1` they return early and pass, so check that they really ran. They are anonymous and read-only, use the default honest `User-Agent` and request spacing with extra pauses, and make about 35 requests: the current folder, stores near Amsterdam (including key discovery), a postal code lookup, a store page, a category and one of its products, a redirected category slug and an unknown id, offers from two categories, and all default categories. No credentials are read from the repository or the environment. If Lidl blocks a request, stop and do not retry.
