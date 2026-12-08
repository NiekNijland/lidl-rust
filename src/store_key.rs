//! The static `x-apikey` of the stores API. A configured key is used as is. Otherwise it is read
//! once per client from the public JavaScript of the site's own store finder and kept in memory
//! only: never written to disk, logged, put in an error or printed.

use std::fmt;
use std::sync::{Arc, LazyLock};

use regex::Regex;

use crate::error::{Error, Reason, Result};
use crate::http::HttpClient;
use crate::input::{STORE_INDEX_PATH, STORE_INDEX_PATTERN, STORE_SCRIPT_PATTERN};
use crate::text::regex;

static VERSION: LazyLock<Regex> =
    LazyLock::new(|| regex("storesearch-frontend/([0-9]+_[0-9]+_[0-9]+)/"));
static KEY: LazyLock<Regex> = LazyLock::new(|| regex("x-apikey`,`([A-Za-z0-9]{32})"));

pub(crate) struct StoreKey {
    http: Arc<HttpClient>,
    discovered: tokio::sync::Mutex<Option<String>>,
}

impl fmt::Debug for StoreKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StoreKey")
            .field("user_supplied", &self.is_user_supplied())
            .finish_non_exhaustive()
    }
}

impl StoreKey {
    pub(crate) fn new(http: Arc<HttpClient>) -> Self {
        Self {
            http,
            discovered: tokio::sync::Mutex::new(None),
        }
    }

    pub(crate) fn is_user_supplied(&self) -> bool {
        self.http.config().stores_api_key().is_some()
    }

    /// The key to send: the supplied one, or the discovered one (discovering it first when
    /// needed).
    pub(crate) async fn current(&self) -> Result<String> {
        if let Some(key) = self.http.config().stores_api_key() {
            return Ok(key.to_owned());
        }

        let key = {
            let mut discovered = self.discovered.lock().await;
            if let Some(key) = discovered.as_ref() {
                return Ok(key.clone());
            }
            let key = self.discover().await?;
            *discovered = Some(key.clone());
            key
        };

        Ok(key)
    }

    /// Forgets a discovered key so the next [`StoreKey::current`] call reads it again.
    pub(crate) async fn forget(&self) {
        *self.discovered.lock().await = None;
    }

    async fn discover(&self) -> Result<String> {
        let index = self
            .fetch(STORE_INDEX_PATH, &STORE_INDEX_PATTERN, "text/html")
            .await?;
        let version = VERSION
            .captures(&index)
            .and_then(|captures| captures.get(1))
            .ok_or_else(unavailable)?;
        let path = format!(
            "/s/storesearch-frontend/{}/entry/index.js",
            version.as_str()
        );
        let script = self
            .fetch(&path, &STORE_SCRIPT_PATTERN, "text/javascript")
            .await?;

        KEY.captures(&script)
            .and_then(|captures| captures.get(1))
            .map(|key| key.as_str().to_owned())
            .ok_or_else(unavailable)
    }

    async fn fetch(&self, path: &str, pattern: &Regex, accept: &str) -> Result<String> {
        self.http
            .get_page(path, pattern, accept)
            .await
            .map_err(|error| {
                if error.reason() == Reason::NotFound {
                    unavailable()
                } else {
                    error
                }
            })
    }
}

fn unavailable() -> Error {
    Error::new(
        Reason::KeyUnavailable,
        "The Lidl store API key could not be found. Supply stores_api_key.",
    )
}
