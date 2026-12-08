---
title: Resilience and politeness
weight: 5
---

Every request goes through one layer with the same rules as the other ports.

## Spacing

`with_request_interval` (default 500 ms, zero disables) is the minimum time between two requests of one client, across all hosts. It is measured from the end of the previous exchange on a monotonic clock, so slow responses do not add extra waiting. `offers().current_default()` with the 14 default categories therefore takes roughly 14 requests plus 13 pauses. Spacing is per client: share one client (it is cheap to clone) and cache results. Requests of one client are sent one at a time.

## Reads

Up to `read_attempts` attempts (default 2, clamped to 1-3):

- Connection errors are retried after `250 ms x attempt`.
- HTTP 429 and 5xx are retried only when `Retry-After` is absent or at most 2 seconds, sleeping the `Retry-After` value (default 1 second).
- A longer `Retry-After` is returned in `Error::retry_after()` and never slept. `Retry-After` accepts seconds or an RFC 7231 HTTP date, measured against the injected clock.
- API redirects (folder service, stores gateway) are not followed: a 3xx is a `redirect` error. Page redirects are followed at most twice, within the guard pattern of the requested page.
- The store key is rediscovered at most once per call after a rejection ([Data sources](data-sources.md)).

## Blocks and challenges

A 403, a page that is not of the expected content type, or a page that looks like a bot challenge ("just a moment", "access denied", a captcha, "are you a robot" in the visible markup, not in scripts or styles) fails with `access_denied` and the message "... Bypassing bot protection is not supported.". It is never retried and the client does not try to get around it. If you see it, stop, wait and reduce your volume.

## Limits

Bodies over 8,000,000 bytes are cut off while downloading and fail with `invalid_response`. `with_timeout` (20 s) and `with_connect_timeout` (5 s) apply to every request.

## Errors

| Reason | Meaning |
|---|---|
| `authentication` | The supplied store API key was rejected (HTTP 401) |
| `access_denied` | HTTP 403, a wrong content type or an access challenge |
| `not_found` | HTTP 404, an unknown folder, store, page or postal code |
| `rate_limited` | HTTP 429 (see `retry_after()`) |
| `upstream` | Any other non-2xx status |
| `connection` | The service could not be reached |
| `transport` | Kept for parity with the other ports; never raised by this crate |
| `invalid_response` | Malformed upstream data, not JSON, a changed page layout, or a body that is too large |
| `invalid_argument` | Invalid caller input, raised before any I/O |
| `configuration` | Invalid `Config`, raised when the client is built |
| `redirect` | An API redirected, or a page redirected too often or to an unexpected location |
| `key_unavailable` | The store API key could not be found or was rejected after rediscovery |

Messages are fixed English strings. They never contain response bodies, headers, the store key or URLs with secrets, and transport errors are never chained into them.

## Sleeping

All sleeping goes through the `Clock` trait. Tests use `testing::FakeClock` and assert exact sleep sequences ([Testing](testing.md)).

## Being a good neighbour

Use the client for personal, non-commercial purposes, cache what you fetch (the folder changes weekly, categories daily at most), keep the default spacing, and keep the honest `User-Agent` with a contact address.
