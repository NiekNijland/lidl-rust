# Changelog

All notable changes to `lidl` will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## Unreleased

## 0.1.0 - Unreleased

### Added

- Unofficial, anonymous, read-only async client for Lidl Netherlands: `leaflets()` (the main folder of an ISO week by date, moment or slug, with pages, alt text, key words, linked products and related folders), `stores()` (nearby search by coordinates or postal code, one store by object number, store page details), `catalogue()` (category pages and product pages) and `offers()` (Lidl Plus prices and markdowns derived from the category tiles).
- Store API key discovery from the public site, cached in memory per client, rediscovered once after a rejection; optional `Config::with_stores_api_key`.
- Page path guards that keep every request inside what `robots.txt` allows; no arbitrary URL fetch.
- Resilience: bounded read retries, `Retry-After` handling, request spacing (`with_request_interval`), no redirects from APIs, a small redirect policy for pages, bot challenges are reported and never retried.
- A single `Error` type with a `Reason`, optional HTTP status and `retry_after`.
- Pluggable `Transport` (reqwest with rustls by default), `Clock` and `Geocoder` (PDOK by default).
- `testing` feature with `FakeLidl`, a scripted transport, a recording clock and factories.
- Canonical JSON serialisation (`to_canonical_json`) and `golden/` files shared with the other language ports.
