---
title: Installation and setup
weight: 2
---

Requires Rust 1.89 or newer. The crate is not published on crates.io; depend on it from GitHub:

```toml
[dependencies]
lidl = { git = "https://github.com/NiekNijland/lidl-rust", tag = "v0.1.0" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Dependencies: `reqwest` (rustls) for HTTP, `tokio`, `serde` and `serde_json` (with `preserve_order`), `regex`, `html-escape`, `indexmap` and `time`.

## Building a client

```rust,no_run
use std::time::Duration;

use lidl::{Config, Lidl};

# fn run() -> Result<(), lidl::Error> {
let lidl = Lidl::with_config(
    Config::new()
        .with_user_agent("my-app/1.0 (+https://example.com/contact)")
        .with_request_interval(Duration::from_millis(1000)),
)?;
# Ok(())
# }
```

| Option | Default | Meaning |
|---|---|---|
| `with_user_agent` | `lidl-rust/0.1.0 (+https://github.com/NiekNijland/lidl-rust)` | `User-Agent` of every request. Keep it honest; add a way to contact you |
| `with_timeout` | 20 s | Whole request |
| `with_connect_timeout` | 5 s | Connect timeout |
| `with_read_attempts` | 2 | Attempts for reads, clamped to 1-3 |
| `with_request_interval` | 500 ms | Minimum time between two requests of one client (all hosts), zero disables, at most 60 s |
| `with_stores_api_key` | none | The store API key. When absent it is discovered from the public site once per client |
| `with_leaflets_base_url` | `https://endpoints.leaflets.schwarz` | Folder service (for tests and proxies); http or https, no credentials, query or fragment |
| `with_stores_base_url` | `https://live.api.schwarz` | Stores gateway |
| `with_website_base_url` | `https://www.lidl.nl` | Website pages and key discovery |
| `with_geocoder_base_url` | `https://api.pdok.nl` | PDOK Locatieserver for postal codes |

Invalid values fail when the client is built with an error of reason `configuration`. The store API key must be 8 to 200 printable characters without spaces. `Debug` output of a `Config` shows `[redacted]` instead of the key.

`Lidl::builder()` also accepts a custom `transport`, `clock` and `geocoder`:

```rust,no_run
use std::sync::Arc;

use lidl::support::ReqwestTransport;
use lidl::{Config, Lidl};

# fn run() -> Result<(), lidl::Error> {
let config = Config::new();
let lidl = Lidl::builder()
    .transport(Arc::new(ReqwestTransport::new(&config)?))
    .config(config)
    .build()?;
# Ok(())
# }
```

## The store API key

You normally do not need to do anything: the client finds the key Lidl's own store search page uses and keeps it in memory for the life of the client. If Lidl changes the page and discovery fails, calls that need the key fail with `key_unavailable`; then supply it yourself. See [Data sources](data-sources.md).

```rust,no_run
use lidl::Config;

let config = Config::new().with_stores_api_key(std::env::var("LIDL_STORES_API_KEY").unwrap_or_default());
```

Keep the key out of source control. The crate never writes it anywhere.

## HTTP transport

`ReqwestTransport` is the default: redirects and cookies are disabled (the client handles redirects itself), gzip is accepted, and bodies over 8,000,000 bytes are cut off while downloading.

Implement the `Transport` trait (`send(HttpRequest) -> BoxFuture<Result<HttpResponse, TransportError>>`) for another client. It must perform exactly one `GET`, not follow redirects or retry, return error statuses as responses, and return `TransportError::Connection` (without URLs or secrets in the message) when no response arrived, or `TransportError::TooLarge` above the size limit.

## Geocoder

`by_postal_code()` turns a postal code into coordinates with PDOK Locatieserver, an open Dutch government service. Implement the `Geocoder` trait (`locate(&str) -> BoxFuture<Result<Coordinates>>`) and pass it to `Lidl::builder().geocoder(...)` to use another service or a cache. It receives the normalised postal code (`1012JS`).
