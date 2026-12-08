//! Configuration through the public client constructors.

use std::time::Duration;

use lidl::{Config, DEFAULT_USER_AGENT, Lidl, Reason};

use super::common::assert_reason;

#[test]
fn the_defaults_are_documented_values() {
    let config = Config::new();

    assert_eq!(config.user_agent(), DEFAULT_USER_AGENT);
    assert_eq!(
        DEFAULT_USER_AGENT,
        "lidl-rust/0.1.0 (+https://github.com/NiekNijland/lidl-rust)"
    );
    assert_eq!(config.timeout(), Duration::from_secs(20));
    assert_eq!(config.connect_timeout(), Duration::from_secs(5));
    assert_eq!(config.read_attempts(), 2);
    assert_eq!(config.request_interval(), Duration::from_millis(500));
    assert_eq!(config.stores_api_key(), None);
    assert_eq!(
        config.leaflets_base_url(),
        "https://endpoints.leaflets.schwarz"
    );
    assert_eq!(config.stores_base_url(), "https://live.api.schwarz");
    assert_eq!(config.website_base_url(), "https://www.lidl.nl");
    assert_eq!(config.geocoder_base_url(), "https://api.pdok.nl");
}

#[test]
fn attempts_are_clamped_and_base_urls_lose_trailing_slashes() {
    assert_eq!(Config::new().with_read_attempts(0).attempts(), 1);
    assert_eq!(Config::new().with_read_attempts(9).attempts(), 3);
    assert_eq!(
        Config::new()
            .with_website_base_url("http://localhost:8080//")
            .website_base_url(),
        "http://localhost:8080"
    );
    assert_eq!(
        Config::new()
            .with_request_interval(Duration::ZERO)
            .request_interval(),
        Duration::ZERO
    );
}

#[test]
fn invalid_values_fail_when_the_client_is_built() {
    let invalid = [
        ("empty user agent", Config::new().with_user_agent("")),
        (
            "multi-line user agent",
            Config::new().with_user_agent("a\nb"),
        ),
        ("timeout zero", Config::new().with_timeout(Duration::ZERO)),
        (
            "connect timeout zero",
            Config::new().with_connect_timeout(Duration::ZERO),
        ),
        (
            "huge interval",
            Config::new().with_request_interval(Duration::from_millis(60_001)),
        ),
        ("short key", Config::new().with_stores_api_key("short")),
        (
            "key with a space",
            Config::new().with_stores_api_key("abcdefgh ijkl"),
        ),
        (
            "key with a newline",
            Config::new().with_stores_api_key("abcdefghij\n"),
        ),
        (
            "key too long",
            Config::new().with_stores_api_key("a".repeat(201)),
        ),
        ("empty key", Config::new().with_stores_api_key("")),
        (
            "ftp base url",
            Config::new().with_leaflets_base_url("ftp://example.test"),
        ),
        ("no host", Config::new().with_stores_base_url("https://")),
        (
            "credentials in url",
            Config::new().with_website_base_url("https://user:pass@example.test"),
        ),
        (
            "query in url",
            Config::new().with_geocoder_base_url("https://example.test?x=1"),
        ),
        (
            "fragment in url",
            Config::new().with_website_base_url("https://example.test#x"),
        ),
        (
            "space in url",
            Config::new().with_website_base_url("https://exa mple.test"),
        ),
        ("not a url", Config::new().with_website_base_url("nonsense")),
    ];

    for (name, config) in invalid {
        let error = Lidl::with_config(config).unwrap_err();

        assert_reason(&error, Reason::Configuration);
        assert!(!error.message().contains("abcdefgh"), "{name}");
    }
}

#[test]
fn the_client_exposes_its_resources() {
    let client = Lidl::new().unwrap();

    let first = std::ptr::from_ref(client.leaflets());
    let second = std::ptr::from_ref(client.leaflets());
    assert_eq!(first, second);
    assert!(format!("{:?}", client.offers()).contains("Offers"));
    assert!(format!("{:?}", client.stores()).contains("Stores"));
    assert!(format!("{:?}", client.catalogue()).contains("Catalogue"));
}

#[test]
fn reasons_have_stable_machine_readable_names() {
    let names: Vec<&str> = [
        Reason::Authentication,
        Reason::KeyUnavailable,
        Reason::AccessDenied,
        Reason::RateLimited,
        Reason::Upstream,
        Reason::Connection,
        Reason::Redirect,
        Reason::NotFound,
        Reason::InvalidArgument,
        Reason::InvalidResponse,
        Reason::Configuration,
        Reason::Transport,
    ]
    .iter()
    .map(|reason| reason.as_str())
    .collect();

    assert_eq!(
        names,
        [
            "authentication",
            "key_unavailable",
            "access_denied",
            "rate_limited",
            "upstream",
            "connection",
            "redirect",
            "not_found",
            "invalid_argument",
            "invalid_response",
            "configuration",
            "transport",
        ]
    );
}
