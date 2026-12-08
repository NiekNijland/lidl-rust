---
title: Introduction
weight: 1
---

Unofficial, anonymous, read-only async Rust client for Lidl Netherlands (`lidl.nl`). It is not affiliated with Lidl or the Schwarz Group.

- Reads the weekly folder (pages with alt text and key words, linked non-food products, related folders), stores with opening hours (nearby search, postal code search, one store, store page details), in-store catalogue category pages and product pages.
- Derives a "current offers" list (Lidl Plus prices and markdowns) from the category tiles. It is what the catalogue shows, not a complete list ([Data sources](data-sources.md)).
- Stays anonymous and read-only: no login, no writes, no search, no paging, no arbitrary URL fetch. Page paths are validated against fixed patterns that stay inside what `robots.txt` allows.
- Retries reads in a bounded way, spaces requests, and reports a block or bot challenge instead of working around it ([Resilience](resilience.md)).
- Pluggable HTTP transport, clock and geocoder, so tests never need the network ([Testing](testing.md)).

```rust,no_run
use lidl::Lidl;

# async fn run() -> Result<(), lidl::Error> {
let lidl = Lidl::new()?;
println!("{:?}", lidl.leaflets().current().await?.title);
# Ok(())
# }
```

This is the Rust member of a family of packages that share one behaviour (the Lidl spec). Field names, error reasons, validation bounds and the `golden/` files are identical; idioms differ.

## Idioms and deviations from the shared specification

| Specification | Rust |
|---|---|
| `leaflets.current(date = today)` | Three methods: `current()` (today in Europe/Amsterdam from the clock), `current_for_date(&str)` (`YYYY-MM-DD`) and `current_at(time::OffsetDateTime)` |
| Default arguments of `near` and `by_postal_code` | A `StoreSearch` value (`with_radius_km`, `with_limit`; radius 1-50 and limit 1-250 are validated when the call is made); the defaults are 5 km and 10 stores |
| `offers.current(categories = default)` | `current(&[S])` and `current_default()`; the defaults are the `DEFAULT_CATEGORIES` constant |
| `Store.type` | The field is `kind` (`type` is a keyword) and is serialised as `"type"` |
| Config in snake_case with milliseconds and seconds | `Config` with `with_*` setters; timeouts and the request interval are `std::time::Duration` |
| Error `reason` string | `Error::reason()` is the `Reason` enum; `Reason::as_str()` and `Display` give the snake_case string |
| Resources as properties | `lidl.leaflets()`, `stores()`, `catalogue()` and `offers()` borrow the resource (`&Leaflets` and so on) |
| "Category paths must be strings." | Not representable: the type system rules it out, so there is no such error |
| `transport` reason | `Reason::Transport` exists for parity but is never raised; every failure to get a response is `connection` |
| Clock | `Clock` has `sleep`, `now` (unix seconds) and `monotonic_millis` (the spacing is measured on a monotonic clock) |
| Geocoder | `Geocoder` trait returning a boxed future; `PdokGeocoder::new(config, transport, clock)` is public |

## Not supported on purpose

Lidl Plus (coupons, digital receipts), login of any kind, search, paging and sorting of the catalogue, nutrition and allergen data, any write, and any endpoint that is not listed in [Usage](usage.md).
