//! The resilience layer around one [`Transport`]. Everything here is a read: `GET` only,
//! request spacing across all hosts, bounded retries, no redirects for APIs, a validated
//! redirect policy for pages, status mapping and bot challenge detection. It can only request
//! URLs its callers build from the configured base URLs plus fixed paths.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use regex::Regex;
use serde_json::Value;

use crate::config::Config;
use crate::error::{Error, Reason, Result};
use crate::json::{self, Object};
use crate::support::{
    Clock, HttpRequest, HttpResponse, MAX_BODY_BYTES, Transport, TransportError, parse_retry_after,
};
use crate::text::regex;

const MAX_PAGE_REDIRECTS: u8 = 2;

static CHALLENGE: LazyLock<Regex> =
    LazyLock::new(|| regex("(?i-u)just a moment|access denied|captcha|are you a robot"));
static BLOCK_OPEN: LazyLock<Regex> = LazyLock::new(|| regex("(?i)<(script|style)\\b[^>]*>"));
static SCRIPT_CLOSE: LazyLock<Regex> = LazyLock::new(|| regex("(?i)</script\\s*>"));
static STYLE_CLOSE: LazyLock<Regex> = LazyLock::new(|| regex("(?i)</style\\s*>"));

pub(crate) struct HttpClient {
    transport: Arc<dyn Transport>,
    clock: Arc<dyn Clock>,
    config: Config,
    last_exchange_end: tokio::sync::Mutex<Option<u64>>,
}

impl HttpClient {
    pub(crate) fn new(
        transport: Arc<dyn Transport>,
        clock: Arc<dyn Clock>,
        config: Config,
    ) -> Self {
        Self {
            transport,
            clock,
            config,
            last_exchange_end: tokio::sync::Mutex::new(None),
        }
    }

    pub(crate) fn config(&self) -> &Config {
        &self.config
    }

    /// One read with spacing and retries. Returns the final response of any status; only a
    /// failure to get a response is an error.
    pub(crate) async fn exchange(
        &self,
        url: &str,
        accept: &str,
        headers: &[(&str, &str)],
    ) -> Result<HttpResponse> {
        let mut all = vec![
            ("Accept".to_owned(), accept.to_owned()),
            ("User-Agent".to_owned(), self.config.user_agent().to_owned()),
        ];
        all.extend(
            headers
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned())),
        );
        let request = HttpRequest {
            url: url.to_owned(),
            headers: all,
        };
        let attempts = self.config.attempts();

        for attempt in 1..=attempts {
            let response = match self.send_paced(&request).await {
                Ok(response) => response,
                Err(TransportError::TooLarge) => {
                    return Err(Error::new(
                        Reason::InvalidResponse,
                        "The Lidl response is too large.",
                    ));
                }
                Err(TransportError::Connection { .. }) if attempt < attempts => {
                    self.clock
                        .sleep(Duration::from_millis(250 * u64::from(attempt)))
                        .await;
                    continue;
                }
                Err(TransportError::Connection { .. }) => {
                    return Err(Error::new(
                        Reason::Connection,
                        "Cannot reach Lidl. Check connectivity before trying again.",
                    ));
                }
            };
            let status = response.status;
            let retry_after = self.retry_after(&response);

            if (status >= 500 || status == 429)
                && attempt < attempts
                && retry_after.is_none_or(|seconds| seconds <= 2)
            {
                self.clock
                    .sleep(Duration::from_secs(retry_after.unwrap_or(1)))
                    .await;
                continue;
            }

            return Ok(response);
        }

        Err(Error::malformed())
    }

    /// `GET`s a JSON API endpoint (never follows redirects) and returns the decoded top-level
    /// object.
    pub(crate) async fn get_json(&self, url: &str, headers: &[(&str, &str)]) -> Result<Object> {
        let response = self.exchange(url, "application/json", headers).await?;

        self.decode_json(&response)
    }

    /// Checks and decodes a response of a JSON endpoint: success status, a JSON content type,
    /// the size limit and a top-level object.
    pub(crate) fn decode_json(&self, response: &HttpResponse) -> Result<Object> {
        self.assert_successful(response)?;
        if !response
            .header("content-type")
            .to_ascii_lowercase()
            .contains("json")
        {
            return Err(Error::access_denied(response.status));
        }
        assert_size(response)?;

        match serde_json::from_str::<Value>(&response.body) {
            Ok(Value::Null) | Err(_) => Err(Error::new(
                Reason::InvalidResponse,
                "Lidl returned a non-JSON response.",
            )
            .with_status(response.status)),
            Ok(value) => json::object(&value).cloned(),
        }
    }

    /// `GET`s one page of the Lidl website. Up to two redirects are followed, each only to the
    /// same origin and to a path that matches `pattern` again (a slug fix is allowed). HTML is
    /// checked for bot challenges. `accept` is `text/html` or `text/javascript`.
    pub(crate) async fn get_page(
        &self,
        path: &str,
        pattern: &Regex,
        accept: &str,
    ) -> Result<String> {
        let mut path = path.to_owned();

        for redirects in 0..=MAX_PAGE_REDIRECTS {
            let url = format!("{}{path}", self.config.website_base_url());
            let response = self.exchange(&url, accept, &[]).await?;

            if !(300..400).contains(&response.status) {
                return self.decode_page(&response, accept);
            }
            if redirects == MAX_PAGE_REDIRECTS {
                return Err(
                    Error::new(Reason::Redirect, "Lidl returned too many redirects.")
                        .with_status(response.status),
                );
            }
            path = self.redirect_path(&response, pattern)?;
        }

        Err(Error::malformed())
    }

    /// Maps a failed response to its error.
    pub(crate) fn failure(&self, response: &HttpResponse) -> Error {
        let status = response.status;
        let retry_after = self.retry_after(response);

        if (300..400).contains(&status) {
            return Error::new(
                Reason::Redirect,
                "Lidl redirected an API request. Redirects are not followed.",
            )
            .with_status(status);
        }

        match status {
            403 => Error::access_denied(403),
            404 => Error::not_found("Lidl request failed (HTTP 404).", Some(404)),
            429 => Error::new(Reason::RateLimited, "Lidl request failed (HTTP 429).")
                .with_status(429)
                .with_retry_after(retry_after),
            _ => Error::new(
                Reason::Upstream,
                format!("Lidl request failed (HTTP {status})."),
            )
            .with_status(status)
            .with_retry_after(retry_after),
        }
    }

    fn assert_successful(&self, response: &HttpResponse) -> Result<()> {
        if response.successful() {
            Ok(())
        } else {
            Err(self.failure(response))
        }
    }

    fn decode_page(&self, response: &HttpResponse, accept: &str) -> Result<String> {
        self.assert_successful(response)?;
        let expected = accept
            .split_once('/')
            .map_or(accept, |(_, subtype)| subtype);
        if !response
            .header("content-type")
            .to_ascii_lowercase()
            .contains(expected)
        {
            return Err(Error::access_denied(response.status));
        }
        assert_size(response)?;
        if accept == "text/html" && looks_like_challenge(&response.body) {
            return Err(Error::access_denied(response.status));
        }

        Ok(response.body.clone())
    }

    async fn send_paced(
        &self,
        request: &HttpRequest,
    ) -> std::result::Result<HttpResponse, TransportError> {
        let mut last_end = self.last_exchange_end.lock().await;
        self.pace(*last_end).await;
        let result = self.transport.send(request.clone()).await;
        *last_end = Some(self.clock.monotonic_millis());

        result
    }

    async fn pace(&self, last_end: Option<u64>) {
        let interval = u64::try_from(self.config.request_interval().as_millis()).unwrap_or(0);
        let Some(last_end) = last_end else {
            return;
        };
        if interval == 0 {
            return;
        }

        let elapsed = self.clock.monotonic_millis().saturating_sub(last_end);
        if let Some(wait) = interval.checked_sub(elapsed).filter(|wait| *wait > 0) {
            self.clock.sleep(Duration::from_millis(wait)).await;
        }
    }

    fn retry_after(&self, response: &HttpResponse) -> Option<u64> {
        let header = response.header("retry-after");

        (!header.is_empty())
            .then(|| parse_retry_after(header, self.clock.now()))
            .flatten()
    }

    fn redirect_path(&self, response: &HttpResponse, pattern: &Regex) -> Result<String> {
        local_path(
            response.header("location"),
            self.config.website_base_url(),
            pattern,
        )
        .ok_or_else(|| {
            Error::new(
                Reason::Redirect,
                "Lidl redirected to an unexpected location.",
            )
            .with_status(response.status)
        })
    }
}

fn assert_size(response: &HttpResponse) -> Result<()> {
    if response.body.len() > MAX_BODY_BYTES {
        return Err(
            Error::new(Reason::InvalidResponse, "The Lidl response is too large.")
                .with_status(response.status),
        );
    }

    Ok(())
}

/// Case-insensitive "just a moment", "access denied", "captcha" or "are you a robot" in the
/// markup. Script and style blocks are ignored: real pages carry a captcha site key in their
/// inline configuration.
fn looks_like_challenge(html: &str) -> bool {
    CHALLENGE.is_match(&strip_blocks(html))
}

fn strip_blocks(html: &str) -> String {
    let mut markup = String::with_capacity(html.len());
    let mut kept_from = 0;
    let mut search_from = 0;
    let mut unclosed_script = false;
    let mut unclosed_style = false;

    while let Some(opening) = BLOCK_OPEN.captures_at(html, search_from) {
        let (Some(whole), Some(name)) = (opening.get(0), opening.get(1)) else {
            break;
        };
        let is_script = name.as_str().eq_ignore_ascii_case("script");
        let closing = match (is_script, unclosed_script, unclosed_style) {
            (true, true, _) | (false, _, true) => None,
            (true, false, _) => SCRIPT_CLOSE.find_at(html, whole.end()),
            (false, _, false) => STYLE_CLOSE.find_at(html, whole.end()),
        };

        if let Some(closing) = closing {
            markup.push_str(html.get(kept_from..whole.start()).unwrap_or_default());
            markup.push(' ');
            kept_from = closing.end();
            search_from = closing.end();
        } else {
            unclosed_script |= is_script;
            unclosed_style |= !is_script;
            search_from = whole.start() + 1;
        }
    }
    markup.push_str(html.get(kept_from..).unwrap_or_default());

    markup
}

/// The path of a redirect target when it stays on the configured website origin and matches
/// the pattern: either a path starting with a single `/`, or an absolute URL with the scheme,
/// host and port of the base URL and no userinfo, query, fragment, control characters or
/// backslash.
fn local_path(location: &str, base_url: &str, pattern: &Regex) -> Option<String> {
    if location.starts_with('/') && !location.starts_with("//") {
        return pattern.is_match(location).then(|| location.to_owned());
    }
    if location
        .chars()
        .any(|c| c <= ' ' || c == '\u{7f}' || c == '\\')
    {
        return None;
    }

    let target = UrlParts::parse(location)?;
    let base = UrlParts::parse(base_url)?;
    let same_origin = target.scheme == base.scheme
        && target.host.eq_ignore_ascii_case(base.host)
        && target.port == base.port;

    (same_origin
        && !target.has_userinfo
        && !target.has_query_or_fragment
        && pattern.is_match(target.path))
    .then(|| target.path.to_owned())
}

struct UrlParts<'a> {
    scheme: &'a str,
    host: &'a str,
    port: Option<u16>,
    path: &'a str,
    has_userinfo: bool,
    has_query_or_fragment: bool,
}

impl<'a> UrlParts<'a> {
    fn parse(url: &'a str) -> Option<Self> {
        let (scheme, rest) = url.split_once("://")?;
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = rest.get(..authority_end)?;
        let after = rest.get(authority_end..)?;
        let path_end = after.find(['?', '#']).unwrap_or(after.len());
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) => (host, Some(port.parse::<u16>().ok()?)),
            None => (authority, None),
        };

        (!scheme.is_empty() && !host.is_empty()).then_some(Self {
            scheme,
            host,
            port,
            path: after.get(..path_end)?,
            has_userinfo: authority.contains('@'),
            has_query_or_fragment: path_end < after.len(),
        })
    }
}
