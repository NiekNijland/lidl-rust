use std::fmt;

use thiserror::Error;

/// Machine readable cause of an [`struct@Error`].
///
/// The `snake_case` name returned by [`Reason::as_str`] is identical in the PHP, Go and Rust
/// packages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// HTTP 401 on a store API key supplied by the caller.
    Authentication,
    /// HTTP 403, an unexpected content type or a bot challenge. Never retried, never bypassed.
    AccessDenied,
    /// HTTP 404, or an unknown folder, store, page or postal code.
    NotFound,
    /// HTTP 429.
    RateLimited,
    /// Any other non-2xx HTTP status.
    Upstream,
    /// Lidl could not be reached.
    Connection,
    /// The HTTP client failed in another way. Kept for parity with the other ports; this crate
    /// reports every failure to obtain a response as [`Reason::Connection`].
    Transport,
    /// Lidl answered with a shape this crate does not understand.
    InvalidResponse,
    /// The caller supplied an invalid value; nothing was sent.
    InvalidArgument,
    /// The configuration is invalid.
    Configuration,
    /// An API redirected, or a page redirected too often or to an unexpected location.
    Redirect,
    /// The store API key could not be found or was rejected after rediscovery.
    KeyUnavailable,
}

impl Reason {
    /// The `snake_case` name of the reason.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Authentication => "authentication",
            Self::AccessDenied => "access_denied",
            Self::NotFound => "not_found",
            Self::RateLimited => "rate_limited",
            Self::Upstream => "upstream",
            Self::Connection => "connection",
            Self::Transport => "transport",
            Self::InvalidResponse => "invalid_response",
            Self::InvalidArgument => "invalid_argument",
            Self::Configuration => "configuration",
            Self::Redirect => "redirect",
            Self::KeyUnavailable => "key_unavailable",
        }
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The single error type of this crate.
///
/// Messages are fixed English sentences. They never contain response bodies, headers, the store
/// API key or URLs with secrets.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{message}")]
#[non_exhaustive]
pub struct Error {
    reason: Reason,
    message: String,
    status: Option<u16>,
    retry_after: Option<u64>,
}

/// Convenient result alias used throughout the crate.
pub type Result<T> = std::result::Result<T, Error>;

const ACCESS_DENIED_HINT: &str = "Bypassing bot protection is not supported.";

impl Error {
    /// Creates an error with a reason and a message.
    #[must_use]
    pub fn new<S: Into<String>>(reason: Reason, message: S) -> Self {
        Self {
            reason,
            message: message.into(),
            status: None,
            retry_after: None,
        }
    }

    /// The standard `invalid_response` error for an unexpected shape.
    #[must_use]
    pub fn malformed() -> Self {
        Self::new(
            Reason::InvalidResponse,
            "Lidl returned an unexpected response shape. The upstream contract may have changed.",
        )
    }

    /// The `invalid_response` error for a page whose layout is not what this crate expects.
    #[must_use]
    pub fn layout_changed() -> Self {
        Self::new(Reason::InvalidResponse, "The Lidl page layout changed.")
    }

    /// Creates an `invalid_argument` error.
    #[must_use]
    pub fn invalid_argument<S: Into<String>>(message: S) -> Self {
        Self::new(Reason::InvalidArgument, message)
    }

    /// Creates a `configuration` error.
    #[must_use]
    pub fn configuration<S: Into<String>>(message: S) -> Self {
        Self::new(Reason::Configuration, message)
    }

    /// Creates a `not_found` error with an optional HTTP status.
    #[must_use]
    pub fn not_found<S: Into<String>>(message: S, status: Option<u16>) -> Self {
        Self {
            status,
            ..Self::new(Reason::NotFound, message)
        }
    }

    /// Creates the `access_denied` error for a status: HTTP 403 or a challenge or unexpected
    /// content.
    #[must_use]
    pub fn access_denied(status: u16) -> Self {
        let message = if status == 403 {
            format!("Lidl denied the request (HTTP 403). {ACCESS_DENIED_HINT}")
        } else {
            format!(
                "Lidl returned a challenge or unexpected content (HTTP {status}). \
                 {ACCESS_DENIED_HINT}"
            )
        };

        Self::new(Reason::AccessDenied, message).with_status(status)
    }

    /// Sets the HTTP status.
    #[must_use]
    pub const fn with_status(mut self, status: u16) -> Self {
        self.status = Some(status);
        self
    }

    /// Sets the `Retry-After` value in seconds.
    #[must_use]
    pub const fn with_retry_after(mut self, retry_after: Option<u64>) -> Self {
        self.retry_after = retry_after;
        self
    }

    /// The machine readable reason.
    #[must_use]
    pub const fn reason(&self) -> Reason {
        self.reason
    }

    /// The human readable message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The HTTP status, when the error came from an HTTP answer.
    #[must_use]
    pub const fn status(&self) -> Option<u16> {
        self.status
    }

    /// The `Retry-After` value in seconds, when Lidl sent one. It is never slept when longer
    /// than two seconds; callers decide what to do with it.
    #[must_use]
    pub const fn retry_after(&self) -> Option<u64> {
        self.retry_after
    }
}
