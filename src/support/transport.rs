use std::fmt;
use std::pin::Pin;
use std::time::Duration;

use serde_json::Value;
use thiserror::Error;

use crate::config::Config;
use crate::error::{Error, Result};

/// Boxed, sendable future used by the object safe extension traits of this crate.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Response bodies larger than this many bytes are rejected as `invalid_response`.
pub const MAX_BODY_BYTES: usize = 8_000_000;

/// A single `GET` request handed to a [`Transport`]. Its `Debug` output shows the path and the
/// header names only, because headers can carry the store API key and queries can carry a
/// postal code.
#[derive(Clone, PartialEq, Eq)]
pub struct HttpRequest {
    /// Absolute request URL including the query string.
    pub url: String,
    /// Request headers in order.
    pub headers: Vec<(String, String)>,
}

impl fmt::Debug for HttpRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpRequest")
            .field("path", &self.path())
            .field(
                "headers",
                &self
                    .headers
                    .iter()
                    .map(|(name, _)| name)
                    .collect::<Vec<_>>(),
            )
            .finish_non_exhaustive()
    }
}

impl HttpRequest {
    /// Returns the first header value with the given name (case insensitive).
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// The URL path without query string, or an empty string when the URL does not parse.
    #[must_use]
    pub fn path(&self) -> String {
        reqwest::Url::parse(&self.url)
            .map(|url| url.path().to_owned())
            .unwrap_or_default()
    }

    /// The decoded query parameters in order.
    #[must_use]
    pub fn query_pairs(&self) -> Vec<(String, String)> {
        reqwest::Url::parse(&self.url).map_or_else(
            |_| Vec::new(),
            |url| {
                url.query_pairs()
                    .map(|(name, value)| (name.into_owned(), value.into_owned()))
                    .collect()
            },
        )
    }

    /// The value of one query parameter.
    #[must_use]
    pub fn query(&self, name: &str) -> Option<String> {
        self.query_pairs()
            .into_iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
    }
}

/// A response returned by a [`Transport`]. Its `Debug` output shows header names and the body
/// length only.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct HttpResponse {
    /// HTTP status code.
    pub status: u16,
    /// Response headers with lower-case names; repeated headers are joined with `, `.
    pub headers: Vec<(String, String)>,
    /// Response body decoded as UTF-8 (lossy).
    pub body: String,
}

impl fmt::Debug for HttpResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpResponse")
            .field("status", &self.status)
            .field(
                "headers",
                &self
                    .headers
                    .iter()
                    .map(|(name, _)| name)
                    .collect::<Vec<_>>(),
            )
            .field("body_len", &self.body.len())
            .finish()
    }
}

impl HttpResponse {
    /// Creates a response with the given status and body and no headers.
    #[must_use]
    pub fn new<S: Into<String>>(status: u16, body: S) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: body.into(),
        }
    }

    /// Creates a response with a JSON body and `Content-Type: application/json`.
    #[must_use]
    pub fn json(status: u16, body: &Value) -> Self {
        Self::new(status, body.to_string()).with_header("content-type", "application/json")
    }

    /// Creates a response with an HTML body and `Content-Type: text/html; charset=utf-8`.
    #[must_use]
    pub fn html<S: Into<String>>(status: u16, body: S) -> Self {
        Self::new(status, body).with_header("content-type", "text/html; charset=utf-8")
    }

    /// Adds a header. The name is lower-cased; an existing header of the same name is replaced.
    #[must_use]
    pub fn with_header<S: Into<String>, T: Into<String>>(mut self, name: S, value: T) -> Self {
        let name = name.into().to_ascii_lowercase();
        self.headers.retain(|(key, _)| *key != name);
        self.headers.push((name, value.into()));
        self
    }

    /// Returns the header value with the given name (case insensitive), or an empty string.
    #[must_use]
    pub fn header(&self, name: &str) -> &str {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map_or("", |(_, value)| value.as_str())
    }

    /// True for a status from 200 through 299.
    #[must_use]
    pub const fn successful(&self) -> bool {
        self.status >= 200 && self.status < 300
    }
}

/// A failure to obtain any HTTP response. The messages never contain URLs or secrets and are
/// never copied into [`struct@Error`] messages.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum TransportError {
    /// Connection, timeout or TLS failure.
    #[error("{message}")]
    Connection {
        /// Description of the failure.
        message: String,
    },
    /// The body exceeded [`MAX_BODY_BYTES`] while downloading.
    #[error("The response body is too large.")]
    TooLarge,
}

impl TransportError {
    /// Creates a connection failure.
    #[must_use]
    pub fn connection<S: Into<String>>(message: S) -> Self {
        Self::Connection {
            message: message.into(),
        }
    }
}

/// Performs a single `GET` without following redirects, without cookies and without retrying.
///
/// Implementations own their timeouts and must stop reading a body after [`MAX_BODY_BYTES`]
/// bytes (returning [`TransportError::TooLarge`]). Retries and error mapping are done by the
/// crate, so a 3xx or 5xx answer must be returned as it is.
pub trait Transport: Send + Sync {
    /// Sends the request.
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'_, std::result::Result<HttpResponse, TransportError>>;
}

/// Default transport backed by `reqwest` with rustls, without redirects and without cookies.
#[derive(Debug, Clone)]
pub struct ReqwestTransport {
    client: reqwest::Client,
}

impl ReqwestTransport {
    /// Creates a transport with the timeouts of the configuration.
    ///
    /// # Errors
    ///
    /// Returns an error with reason `configuration` when the HTTP client cannot be built.
    pub fn new(config: &Config) -> Result<Self> {
        Self::with_timeouts(config.timeout(), config.connect_timeout())
    }

    fn with_timeouts(timeout: Duration, connect_timeout: Duration) -> Result<Self> {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(timeout)
            .connect_timeout(connect_timeout)
            .build()
            .map_err(|_error| Error::configuration("Failed to build the HTTP client."))?;

        Ok(Self { client })
    }

    async fn execute(
        &self,
        request: HttpRequest,
    ) -> std::result::Result<HttpResponse, TransportError> {
        let mut builder = self.client.get(&request.url);
        for (name, value) in &request.headers {
            builder = builder.header(name, value);
        }

        let mut response = builder
            .send()
            .await
            .map_err(|e| TransportError::connection(e.without_url().to_string()))?;
        let status = response.status().as_u16();
        let mut headers: Vec<(String, String)> = Vec::new();
        for (name, value) in response.headers() {
            let value = String::from_utf8_lossy(value.as_bytes()).into_owned();
            match headers.iter_mut().find(|(key, _)| key == name.as_str()) {
                Some((_, joined)) => {
                    joined.push_str(", ");
                    joined.push_str(&value);
                }
                None => headers.push((name.as_str().to_owned(), value)),
            }
        }
        let mut body = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| TransportError::connection(e.without_url().to_string()))?
        {
            if body.len().saturating_add(chunk.len()) > MAX_BODY_BYTES {
                return Err(TransportError::TooLarge);
            }
            body.extend_from_slice(&chunk);
        }

        Ok(HttpResponse {
            status,
            headers,
            body: String::from_utf8_lossy(&body).into_owned(),
        })
    }
}

impl Transport for ReqwestTransport {
    fn send(
        &self,
        request: HttpRequest,
    ) -> BoxFuture<'_, std::result::Result<HttpResponse, TransportError>> {
        Box::pin(async move { self.execute(request).await })
    }
}
