//! Postal code geocoding for [`Stores::by_postal_code`](crate::resources::Stores::by_postal_code).

use std::fmt;
use std::sync::{Arc, LazyLock};

use regex::Regex;
use serde::Serialize;

use crate::config::Config;
use crate::error::{Error, Result};
use crate::http::HttpClient;
use crate::json;
use crate::support::{BoxFuture, Clock, Transport};
use crate::text::regex;

static POINT: LazyLock<Regex> =
    LazyLock::new(|| regex("^POINT\\((-?[0-9]+(?:\\.[0-9]+)?) (-?[0-9]+(?:\\.[0-9]+)?)\\)$"));

/// A latitude and longitude in degrees.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Coordinates {
    /// Latitude in degrees.
    pub latitude: f64,
    /// Longitude in degrees.
    pub longitude: f64,
}

/// Resolves a Dutch postal code to coordinates.
///
/// The default implementation is [`PdokGeocoder`]. Inject another one with
/// [`LidlBuilder::geocoder`](crate::LidlBuilder::geocoder) to use another service or a cache.
/// Never log the postal code.
pub trait Geocoder: Send + Sync {
    /// Resolves a normalised postal code (for example `1012JS`).
    ///
    /// # Errors
    ///
    /// Implementations return an error with reason `not_found` when the postal code is unknown.
    fn locate<'a>(&'a self, postal_code: &'a str) -> BoxFuture<'a, Result<Coordinates>>;
}

/// Resolves postal codes with PDOK Locatieserver, the open Dutch government geocoder. The
/// postal code is only sent in the request URL and never logged or put in an error.
pub struct PdokGeocoder {
    http: Arc<HttpClient>,
}

impl fmt::Debug for PdokGeocoder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PdokGeocoder").finish_non_exhaustive()
    }
}

impl PdokGeocoder {
    /// Creates a geocoder with its own request pipeline (spacing, retries, redirects) over the
    /// given transport and clock. The client builder wires the default geocoder to its own
    /// pipeline instead, so that spacing is shared across all hosts.
    ///
    /// # Errors
    ///
    /// Returns `configuration` when the configuration is invalid.
    pub fn new(
        config: &Config,
        transport: Arc<dyn Transport>,
        clock: Arc<dyn Clock>,
    ) -> Result<Self> {
        config.validate()?;

        Ok(Self::with_http(Arc::new(HttpClient::new(
            transport,
            clock,
            config.clone(),
        ))))
    }

    pub(crate) const fn with_http(http: Arc<HttpClient>) -> Self {
        Self { http }
    }

    async fn resolve(&self, postal_code: &str) -> Result<Coordinates> {
        let query = json::query_string(&[
            ("q", postal_code.to_owned()),
            ("rows", "1".to_owned()),
            ("fq", "type:postcode".to_owned()),
            ("fl", "weergavenaam,centroide_ll,type".to_owned()),
        ]);
        let url = format!(
            "{}/bzk/locatieserver/search/v3_1/free?{query}",
            self.http.config().geocoder_base_url()
        );
        let body = self.http.get_json(&url, &[]).await?;
        let response = json::get(&body, "response").ok_or_else(Error::malformed)?;
        let docs = json::get(json::object(response)?, "docs")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(Error::malformed)?;
        let point = match docs.first() {
            None => None,
            Some(doc) => json::get(json::object(doc)?, "centroide_ll").and_then(|v| v.as_str()),
        };
        let not_found = || Error::not_found("Postal code not found.", None);

        let captures = point
            .and_then(|point| POINT.captures(point))
            .ok_or_else(not_found)?;
        let number = |index: usize| {
            captures
                .get(index)
                .and_then(|group| group.as_str().parse::<f64>().ok())
        };
        let (longitude, latitude) = number(1).zip(number(2)).ok_or_else(not_found)?;

        if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
            return Err(not_found());
        }

        Ok(Coordinates {
            latitude,
            longitude,
        })
    }
}

impl Geocoder for PdokGeocoder {
    fn locate<'a>(&'a self, postal_code: &'a str) -> BoxFuture<'a, Result<Coordinates>> {
        Box::pin(async move { self.resolve(postal_code).await })
    }
}
