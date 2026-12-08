use std::fmt;
use std::time::Duration;

use crate::error::{Error, Result};

/// The default `User-Agent`: honest about what this is and where it lives.
pub const DEFAULT_USER_AGENT: &str = concat!(
    "lidl-rust/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/NiekNijland/lidl-rust)"
);

const DEFAULT_LEAFLETS_BASE_URL: &str = "https://endpoints.leaflets.schwarz";
const DEFAULT_STORES_BASE_URL: &str = "https://live.api.schwarz";
const DEFAULT_WEBSITE_BASE_URL: &str = "https://www.lidl.nl";
const DEFAULT_GEOCODER_BASE_URL: &str = "https://api.pdok.nl";

/// Client configuration. Invalid values are rejected when the client is built, with reason
/// `configuration`.
///
/// The `Debug` output never shows the store API key.
///
/// ```
/// use std::time::Duration;
///
/// use lidl::Config;
///
/// let config = Config::new()
///     .with_user_agent("my-app/1.0 (+https://example.com/contact)")
///     .with_request_interval(Duration::from_secs(1))
///     .with_read_attempts(3);
///
/// assert_eq!(config.read_attempts(), 3);
/// assert!(config.validate().is_ok());
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct Config {
    user_agent: String,
    timeout: Duration,
    connect_timeout: Duration,
    read_attempts: u32,
    request_interval: Duration,
    stores_api_key: Option<String>,
    leaflets_base_url: String,
    stores_base_url: String,
    website_base_url: String,
    geocoder_base_url: String,
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("user_agent", &self.user_agent)
            .field("timeout", &self.timeout)
            .field("connect_timeout", &self.connect_timeout)
            .field("read_attempts", &self.read_attempts)
            .field("request_interval", &self.request_interval)
            .field(
                "stores_api_key",
                &self.stores_api_key.as_ref().map(|_| "[redacted]"),
            )
            .field("leaflets_base_url", &self.leaflets_base_url)
            .field("stores_base_url", &self.stores_base_url)
            .field("website_base_url", &self.website_base_url)
            .field("geocoder_base_url", &self.geocoder_base_url)
            .finish()
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            user_agent: DEFAULT_USER_AGENT.to_owned(),
            timeout: Duration::from_secs(20),
            connect_timeout: Duration::from_secs(5),
            read_attempts: 2,
            request_interval: Duration::from_millis(500),
            stores_api_key: None,
            leaflets_base_url: DEFAULT_LEAFLETS_BASE_URL.to_owned(),
            stores_base_url: DEFAULT_STORES_BASE_URL.to_owned(),
            website_base_url: DEFAULT_WEBSITE_BASE_URL.to_owned(),
            geocoder_base_url: DEFAULT_GEOCODER_BASE_URL.to_owned(),
        }
    }
}

impl Config {
    /// Creates a configuration with the defaults: [`DEFAULT_USER_AGENT`], timeout 20 s, connect
    /// timeout 5 s, 2 read attempts, a request interval of 500 ms, no store API key (it is
    /// discovered from the public site) and the public base URLs.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the `User-Agent` of every request. Keep it honest and add a way to contact you.
    #[must_use]
    pub fn with_user_agent<S: Into<String>>(mut self, user_agent: S) -> Self {
        self.user_agent = user_agent.into();
        self
    }

    /// Sets the total request timeout (at least one second).
    #[must_use]
    pub const fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Sets the connect timeout (at least one second).
    #[must_use]
    pub const fn with_connect_timeout(mut self, connect_timeout: Duration) -> Self {
        self.connect_timeout = connect_timeout;
        self
    }

    /// Sets the number of attempts of reads (clamped to 1 through 3 when used).
    #[must_use]
    pub const fn with_read_attempts(mut self, read_attempts: u32) -> Self {
        self.read_attempts = read_attempts;
        self
    }

    /// Sets the minimum spacing between two requests of one client, across all hosts. Zero
    /// disables the spacing; the maximum is 60 seconds.
    #[must_use]
    pub const fn with_request_interval(mut self, request_interval: Duration) -> Self {
        self.request_interval = request_interval;
        self
    }

    /// Supplies the store API key instead of discovering it. It must be 8 to 200 printable
    /// ASCII characters without spaces. Keep it out of source control.
    #[must_use]
    pub fn with_stores_api_key<S: Into<String>>(mut self, stores_api_key: S) -> Self {
        self.stores_api_key = Some(stores_api_key.into());
        self
    }

    /// Sets the base URL of the folder service, for tests and proxies.
    #[must_use]
    pub fn with_leaflets_base_url<S: Into<String>>(mut self, base_url: S) -> Self {
        self.leaflets_base_url = base_url.into();
        self
    }

    /// Sets the base URL of the stores gateway.
    #[must_use]
    pub fn with_stores_base_url<S: Into<String>>(mut self, base_url: S) -> Self {
        self.stores_base_url = base_url.into();
        self
    }

    /// Sets the base URL of the website, used for pages and store key discovery.
    #[must_use]
    pub fn with_website_base_url<S: Into<String>>(mut self, base_url: S) -> Self {
        self.website_base_url = base_url.into();
        self
    }

    /// Sets the base URL of the geocoder used for postal codes.
    #[must_use]
    pub fn with_geocoder_base_url<S: Into<String>>(mut self, base_url: S) -> Self {
        self.geocoder_base_url = base_url.into();
        self
    }

    /// The `User-Agent`.
    #[must_use]
    pub fn user_agent(&self) -> &str {
        &self.user_agent
    }

    /// The total request timeout.
    #[must_use]
    pub const fn timeout(&self) -> Duration {
        self.timeout
    }

    /// The connect timeout.
    #[must_use]
    pub const fn connect_timeout(&self) -> Duration {
        self.connect_timeout
    }

    /// The configured number of read attempts, before clamping.
    #[must_use]
    pub const fn read_attempts(&self) -> u32 {
        self.read_attempts
    }

    /// The request spacing.
    #[must_use]
    pub const fn request_interval(&self) -> Duration {
        self.request_interval
    }

    /// The supplied store API key, when there is one. Handle it as a secret.
    #[must_use]
    pub fn stores_api_key(&self) -> Option<&str> {
        self.stores_api_key.as_deref()
    }

    /// The folder service base URL without trailing slashes.
    #[must_use]
    pub fn leaflets_base_url(&self) -> &str {
        self.leaflets_base_url.trim_end_matches('/')
    }

    /// The stores gateway base URL without trailing slashes.
    #[must_use]
    pub fn stores_base_url(&self) -> &str {
        self.stores_base_url.trim_end_matches('/')
    }

    /// The website base URL without trailing slashes.
    #[must_use]
    pub fn website_base_url(&self) -> &str {
        self.website_base_url.trim_end_matches('/')
    }

    /// The geocoder base URL without trailing slashes.
    #[must_use]
    pub fn geocoder_base_url(&self) -> &str {
        self.geocoder_base_url.trim_end_matches('/')
    }

    /// The number of attempts used for reads: `read_attempts` clamped to 1 through 3.
    #[must_use]
    pub fn attempts(&self) -> u32 {
        self.read_attempts.clamp(1, 3)
    }

    /// Checks every value.
    ///
    /// # Errors
    ///
    /// Returns an error with reason `configuration` when the user agent is empty or not a
    /// single line, a timeout is below one second, the request interval is above 60 seconds,
    /// the store API key is not 8 to 200 printable characters without spaces, or a base URL is
    /// not an http(s) URL without credentials, query, fragment or spaces.
    pub fn validate(&self) -> Result<()> {
        if self.user_agent.is_empty() || self.user_agent.chars().any(|c| c.is_ascii_control()) {
            return Err(Error::configuration(
                "The user agent must be a non-empty single line.",
            ));
        }
        if self.timeout < Duration::from_secs(1) || self.connect_timeout < Duration::from_secs(1) {
            return Err(Error::configuration(
                "Timeouts must be at least one second.",
            ));
        }
        if self.request_interval > Duration::from_secs(60) {
            return Err(Error::configuration(
                "The request interval must be between 0 and 60000 milliseconds.",
            ));
        }
        if let Some(key) = &self.stores_api_key
            && (!(8..=200).contains(&key.len()) || !key.bytes().all(|b| (0x21..=0x7e).contains(&b)))
        {
            return Err(Error::configuration(
                "The stores API key must be 8 to 200 printable characters without spaces.",
            ));
        }

        base_url("leaflets", &self.leaflets_base_url)?;
        base_url("stores", &self.stores_base_url)?;
        base_url("website", &self.website_base_url)?;
        base_url("geocoder", &self.geocoder_base_url)
    }
}

fn base_url(name: &str, value: &str) -> Result<()> {
    let invalid = || {
        Error::configuration(format!(
            "The {name} base URL must be an http(s) URL without credentials, query or fragment."
        ))
    };
    if value.chars().any(|c| c.is_ascii_control() || c == ' ') {
        return Err(invalid());
    }
    let url = reqwest::Url::parse(value).map_err(|_error| invalid())?;
    let acceptable = matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some_and(|host| !host.is_empty())
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none();

    if acceptable { Ok(()) } else { Err(invalid()) }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Config, DEFAULT_USER_AGENT};
    use crate::error::Reason;

    #[test]
    fn it_has_the_documented_defaults() {
        let config = Config::new();

        assert_eq!(
            config.user_agent(),
            "lidl-rust/0.1.0 (+https://github.com/NiekNijland/lidl-rust)"
        );
        assert_eq!(config.user_agent(), DEFAULT_USER_AGENT);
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
        assert!(config.validate().is_ok());
    }

    #[test]
    fn it_clamps_read_attempts_and_trims_base_urls() {
        assert_eq!(Config::new().with_read_attempts(0).attempts(), 1);
        assert_eq!(Config::new().with_read_attempts(9).attempts(), 3);
        assert_eq!(Config::new().with_read_attempts(2).attempts(), 2);
        let config = Config::new()
            .with_leaflets_base_url("http://127.0.0.1:8080///")
            .with_stores_base_url("https://example.org/prefix/")
            .with_website_base_url("http://localhost:3000/")
            .with_geocoder_base_url("https://geo.example.org");

        assert!(config.validate().is_ok());
        assert_eq!(config.leaflets_base_url(), "http://127.0.0.1:8080");
        assert_eq!(config.stores_base_url(), "https://example.org/prefix");
        assert_eq!(config.website_base_url(), "http://localhost:3000");
    }

    #[test]
    fn it_accepts_the_boundaries() {
        let config = Config::new()
            .with_timeout(Duration::from_secs(1))
            .with_connect_timeout(Duration::from_secs(1))
            .with_request_interval(Duration::ZERO)
            .with_stores_api_key("12345678");

        assert!(config.validate().is_ok());
        assert!(
            Config::new()
                .with_request_interval(Duration::from_secs(60))
                .with_stores_api_key("k".repeat(200))
                .validate()
                .is_ok()
        );
    }

    #[test]
    fn it_rejects_invalid_values() {
        let invalid = [
            Config::new().with_user_agent(""),
            Config::new().with_user_agent("a\nb"),
            Config::new().with_timeout(Duration::from_millis(999)),
            Config::new().with_connect_timeout(Duration::ZERO),
            Config::new().with_request_interval(Duration::from_millis(60_001)),
            Config::new().with_stores_api_key("short"),
            Config::new().with_stores_api_key("k".repeat(201)),
            Config::new().with_stores_api_key("has space in it"),
            Config::new().with_stores_api_key("tab\tinside-key"),
            Config::new().with_stores_api_key("unicode-\u{e9}-key"),
            Config::new().with_leaflets_base_url("ftp://example.org"),
            Config::new().with_stores_base_url("https://"),
            Config::new().with_website_base_url("https://user@example.org"),
            Config::new().with_website_base_url("https://user:pw@example.org"),
            Config::new().with_geocoder_base_url("https://example.org?x=1"),
            Config::new().with_geocoder_base_url("https://example.org#frag"),
            Config::new().with_geocoder_base_url("https://exa mple.org"),
            Config::new().with_leaflets_base_url("https://example.org\n"),
            Config::new().with_leaflets_base_url("not a url"),
            Config::new().with_leaflets_base_url(""),
        ];

        for config in invalid {
            let error = config.validate().unwrap_err();

            assert_eq!(error.reason(), Reason::Configuration, "{config:?}");
        }
    }

    #[test]
    fn it_names_the_invalid_base_url() {
        let error = Config::new()
            .with_stores_base_url("ftp://x")
            .validate()
            .unwrap_err();

        assert_eq!(
            error.message(),
            "The stores base URL must be an http(s) URL without credentials, query or fragment."
        );
    }

    #[test]
    fn it_redacts_the_store_key_in_debug_output() {
        let config = Config::new().with_stores_api_key("test-key-000000000000000000000000");
        let debug = format!("{config:?} {config:#?}");

        assert!(!debug.contains("test-key"));
        assert!(debug.contains("[redacted]"));
        assert!(!format!("{:?}", Config::new()).contains("[redacted]"));
    }
}
