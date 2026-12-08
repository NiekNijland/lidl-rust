# AGENTS.md

Unofficial, anonymous, read-only async Rust client for Lidl Netherlands (`lidl.nl`, the leaflet service, the stores gateway). Repository: `https://github.com/NiekNijland/lidl-rust`. It shares behaviour, error reasons, validation bounds and the `golden/` files with the PHP port (`lidl-php`) and follows the cross-language Lidl spec (including its Clarifications section). No login, no writes, no search, no paging, no arbitrary URL fetch.

- Run `scripts/check.sh` (`FULL=1` adds the coverage floor of 85% lines). It must exit 0 with zero findings. The MSRV (1.89) is declared in `Cargo.toml`, `clippy.toml` and `.github/workflows/ci.yml`; change all three together.
- Lints are strict (see `Cargo.toml`, `clippy.toml`). No `#[allow]`; use `#[expect(lint, reason = "...")]` sparingly. No `unwrap`, `expect`, `panic!` or indexing in library code.
- Every request goes through `http::HttpClient`: spacing, retries, `Retry-After`, status mapping, challenge detection, the page redirect policy and the body limit. Never bypass it and never add a "fetch any URL" method.
- Page paths are validated in `input.rs` against fixed patterns before any request (categories `^/h/[a-z0-9-]{1,100}/h[0-9]{5,10}$`, products `^/p/[a-z0-9-]{1,150}/p[0-9]{6,12}$`, store pages `^/s/nl-NL/winkel/[a-z0-9-]{1,80}/[a-z0-9-]{1,80}/?$`). No query strings, no `/user-api/`, no search or paging. This keeps the client within `robots.txt`.
- Reads retry (`read_attempts`, clamped to 1-3). Connection errors retry after `250ms x attempt`; 429 and 5xx retry only when `Retry-After` is absent or at most 2 seconds. 403 and bot challenges are never retried and never worked around. All sleeping goes through the `Clock`; tests assert exact sleep sequences.
- API redirects are not followed (`redirect`). Page redirects are followed at most twice, only to the configured website origin and a path matching the same guard pattern.
- The store API key is discovered from the public store search script, cached in memory only and sent as `x-apikey` to the stores gateway and nowhere else. Never write a real key into code, tests, fixtures, docs, logs, errors or `Debug` output; tests use `test-key-000000000000000000000000`. `Config` redacts it in `Debug`.
- Error messages are fixed strings. Never put response bodies, headers, the key or URLs in them.
- Offline tests only through `testing::FakeLidl` (and the local-server tests of the default transport). Live tests in `tests/live.rs` are `#[ignore]` and need `LIDL_LIVE_TESTS=1`; they are anonymous and read-only and stop on any bot challenge. Never read `.env` files.
- `golden/` is canonical JSON (declared key order, 2-space indent, unescaped slashes and unicode, trailing newline), byte-identical across the ports. Regenerate with `UPDATE_GOLDEN=1 cargo test --all-features --test suite golden` only for an intended change.
- Fixtures in `tests/fixtures/` are real public captures of December 2026. Never edit or re-record them.
- `DEFAULT_CATEGORIES` holds canonical category paths verified live on 2026-12-08. The unpadded week slug fallback (weeks 1 to 9) is unverified.
- No comments beyond doc comments, no em-dashes anywhere.
