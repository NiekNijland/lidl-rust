//! Shared helpers for the test modules.

use lidl::support::HttpResponse;
use lidl::{Error, Reason};

pub(crate) const FAKE_KEY: &str = "test-key-000000000000000000000000";

pub(crate) fn fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));

    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("fixture {path} must exist: {e}"))
}

/// A fixture served as `application/json`.
pub(crate) fn json_response(name: &str) -> HttpResponse {
    HttpResponse::new(200, fixture(name)).with_header("content-type", "application/json")
}

/// A fixture served as `text/html; charset=utf-8`.
pub(crate) fn html_response(name: &str) -> HttpResponse {
    HttpResponse::html(200, fixture(name))
}

pub(crate) fn assert_reason(error: &Error, reason: Reason) {
    assert_eq!(error.reason(), reason, "{error:?}");
}
