# Lidl Rust

[![CI](https://img.shields.io/github/actions/workflow/status/NiekNijland/lidl-rust/ci.yml?branch=main&label=ci&style=flat-square)](https://github.com/NiekNijland/lidl-rust/actions/workflows/ci.yml)

Unofficial, anonymous, read-only async Rust client for Lidl Netherlands (`lidl.nl`): the weekly folder, stores with opening hours, the in-store catalogue pages, product pages and a derived "current offers" list. Tokio for async, reqwest behind an injectable transport, an injectable clock and geocoder.

This project is unofficial and is not affiliated with, endorsed by or sponsored by Lidl or the Schwarz Group. It reads public, undocumented endpoints that can change or disappear without notice. It is meant for personal, non-commercial use: cache what you fetch, keep the default request spacing and do not hammer the services. Check Lidl's terms of use before you build anything on top of it.

Requires Rust 1.89 or newer.

## Installation

The crate is not published on crates.io. Depend on it from GitHub:

```toml
[dependencies]
lidl = { git = "https://github.com/NiekNijland/lidl-rust", tag = "v0.1.0" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Enable the `testing` feature in your dev-dependencies for the fakes ([Testing](docs/testing.md)):

```toml
[dev-dependencies]
lidl = { git = "https://github.com/NiekNijland/lidl-rust", tag = "v0.1.0", features = ["testing"] }
```

## Quick start

```rust,no_run
use lidl::{Lidl, StoreSearch};

#[tokio::main]
async fn main() -> Result<(), lidl::Error> {
    let lidl = Lidl::new()?;

    let folder = lidl.leaflets().current().await?; // this week's folder
    println!("{}: {} pages", folder.title.as_deref().unwrap_or("-"), folder.pages.len());

    let stores = lidl.stores().by_postal_code("1012 JS", &StoreSearch::new()).await?;
    println!("{} {:?} km", stores[0].name, stores[0].distance_km);

    let page = lidl.catalogue().category("/h/groenten-fruit/h10071012").await?;
    for item in &page.items {
        println!("{}: {:.2} EUR", item.title, item.price_cents as f64 / 100.0);
    }

    let offers = lidl.offers().current_default().await?; // Lidl Plus prices and markdowns from the food categories
    println!("{} offers", offers.len());

    Ok(())
}
```

## What it can do

| Accessor | Methods | Source |
|---|---|---|
| `leaflets()` | `current()`, `current_for_date("YYYY-MM-DD")`, `current_at(OffsetDateTime)` (the main folder of an ISO week), `get(slug)` | folder service |
| `stores()` | `near(lat, lon, &StoreSearch)`, `by_postal_code(code, &StoreSearch)` (geocoded with the open PDOK service), `get(object_number)`, `page(path)` (store page details) | stores gateway, store pages |
| `catalogue()` | `category(path)` (the first batch of tiles), `product(path)` (JSON-LD of a product page) | lidl.nl pages |
| `offers()` | `current(&[categories])`, `current_default()` | derived from the category tiles |

Results are typed read-only values (`Leaflet`, `Store`, `CategoryPage`, `CatalogueItem`, `Product`, `Offer`, ...) that implement `serde::Serialize` with a stable key order. Prices are integer cents.

## Limits you should know

- The catalogue is partial. Lidl serves the first batch of tiles of a category (4 to 75 items); paging, search and sorting are disallowed by `robots.txt` and are not offered. `offers().current()` is "offers visible in the catalogue", not a complete list. The folder's key words and alt text are the complete textual source of the week's offers.
- The Lidl Plus app (coupons, digital receipts) needs a login and is not supported. There is no search, no nutrition or allergen data, no basket or any other write.
- The store API needs a public key that Lidl embeds in its own website. The client finds it once per client from the public script and keeps it in memory only; you can also pass it with `Config::with_stores_api_key`. See [Data sources](docs/data-sources.md).

## Safety notes

- Everything is anonymous and read-only. There is no login, no cookie, no write and no way to fetch an arbitrary URL: page paths are checked against fixed patterns that stay inside what `robots.txt` allows.
- The client does not work around blocks. A 403 or a bot challenge fails with `access_denied` and is never retried. Requests are spaced (default 500 ms) and use an honest `User-Agent` that names this crate.
- The store API key is never logged, put in an error message, shown by `Debug` or written to disk.
- Run the live tests only deliberately: they make about 35 real requests.

## Errors

Every failure is a `lidl::Error` with a `reason()` (`Reason` enum), a safe `message()`, an optional `status()` and an optional `retry_after()` in seconds:

```rust,no_run
use lidl::{Lidl, Reason};

# async fn run(lidl: Lidl) {
match lidl.leaflets().get("hah-wk01-2099").await {
    Ok(folder) => println!("{}", folder.slug),
    Err(error) => match error.reason() {
        Reason::NotFound => println!("No such folder"),
        Reason::RateLimited => println!("Retry in {:?} seconds", error.retry_after()),
        reason => println!("{reason}: {error}"),
    },
}
# }
```

## Testing your code

`testing::FakeLidl` wires a real client to a scripted transport and a clock that records sleeps:

```rust
use lidl::testing::{FakeLidl, PageFactory, TileFactory};

# #[tokio::main(flavor = "current_thread")]
# async fn main() -> Result<(), lidl::Error> {
let fake = FakeLidl::new();
fake.seed_page(&PageFactory::category(
    "Groenten & fruit",
    &[TileFactory::new(1).title("Avocado").price(1.99).lidl_plus_price(1.49).build()],
));

let offers = fake.client().offers().current(&["/h/groenten-fruit/h10071012"]).await?;

assert_eq!(offers[0].price_cents, 149);
# Ok(())
# }
```

See [Testing](docs/testing.md).

## Documentation

[Introduction](docs/introduction.md), [Installation and setup](docs/installation-and-setup.md), [Usage](docs/usage.md), [Data sources](docs/data-sources.md), [Resilience](docs/resilience.md), [Testing](docs/testing.md), [Changelog](docs/changelog.md).

## Development

```bash
scripts/check.sh                 # fmt, clippy, nextest, doctests, rustdoc, deny, machete, typos
FULL=1 scripts/check.sh          # plus cargo llvm-cov with the 85% floor
LIDL_LIVE_TESTS=1 cargo test --all-features --test live -- --ignored --test-threads=1
```

## Changelog

Please see [CHANGELOG](CHANGELOG.md) for more information on what has changed recently.

## Security

Please see [SECURITY](SECURITY.md) for how to report vulnerabilities.

## License

The MIT License (MIT). Please see [License File](LICENSE.md) for more information.
