use std::fmt;
use std::sync::Arc;

use crate::data::{Store, StorePage};
use crate::error::{Error, Reason, Result};
use crate::geocoding::Geocoder;
use crate::http::HttpClient;
use crate::input::{self, STORE_PAGE_PATTERN};
use crate::json::{self, Object};
use crate::store_key::StoreKey;
use crate::text;

const FAILED_KEY_MARKER: &str = "FailedToResolveAPIKey";

/// Search area and result size of a store search: a radius of 1 to 50 km (default 5) and a limit
/// of 1 to 250 stores (default 10). Values are checked when the search runs.
///
/// ```
/// use lidl::StoreSearch;
///
/// let search = StoreSearch::new().with_radius_km(10).with_limit(3);
///
/// assert_eq!((search.radius_km(), search.limit()), (10, 3));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreSearch {
    radius_km: u32,
    limit: u32,
}

impl Default for StoreSearch {
    fn default() -> Self {
        Self {
            radius_km: 5,
            limit: 10,
        }
    }
}

impl StoreSearch {
    /// Creates a search with a radius of 5 km and a limit of 10 stores.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the radius in kilometres (1 to 50).
    #[must_use]
    pub const fn with_radius_km(mut self, radius_km: u32) -> Self {
        self.radius_km = radius_km;
        self
    }

    /// Sets the maximum number of stores (1 to 250).
    #[must_use]
    pub const fn with_limit(mut self, limit: u32) -> Self {
        self.limit = limit;
        self
    }

    /// The radius in kilometres.
    #[must_use]
    pub const fn radius_km(self) -> u32 {
        self.radius_km
    }

    /// The maximum number of stores.
    #[must_use]
    pub const fn limit(self) -> u32 {
        self.limit
    }
}

/// Stores with opening hours.
///
/// The JSON API needs the site's own store key, which the client discovers once and keeps in
/// memory (see [`Config::with_stores_api_key`](crate::Config::with_stores_api_key)).
/// [`Stores::page`] is the keyless fallback that reads the JSON-LD of a store page.
///
/// ```no_run
/// use lidl::{Lidl, StoreSearch};
///
/// # async fn run() -> Result<(), lidl::Error> {
/// let lidl = Lidl::new()?;
/// let stores = lidl.stores().by_postal_code("1012 JS", &StoreSearch::new()).await?;
///
/// if let Some(store) = stores.first() {
///     println!("{} {:?} km", store.name, store.distance_km);
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Stores {
    http: Arc<HttpClient>,
    key: Arc<StoreKey>,
    geocoder: Arc<dyn Geocoder>,
}

impl fmt::Debug for Stores {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stores").finish_non_exhaustive()
    }
}

impl Stores {
    pub(crate) const fn new(
        http: Arc<HttpClient>,
        key: Arc<StoreKey>,
        geocoder: Arc<dyn Geocoder>,
    ) -> Self {
        Self {
            http,
            key,
            geocoder,
        }
    }

    /// Stores within the radius of a point, nearest first.
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` for a latitude outside -90 to 90, a longitude outside -180
    /// to 180, a radius outside 1 to 50 or a limit outside 1 to 250 (nothing is sent), and
    /// `authentication`, `key_unavailable` or the usual transport errors otherwise.
    pub async fn near(
        &self,
        latitude: f64,
        longitude: f64,
        search: &StoreSearch,
    ) -> Result<Vec<Store>> {
        input::latitude(latitude)?;
        input::longitude(longitude)?;
        let radius_km = input::radius_km(search.radius_km)?;
        let limit = input::limit(search.limit)?;
        let nearby = format!(
            "{},{}:{radius_km}",
            text::coordinate(latitude),
            text::coordinate(longitude)
        );

        self.items(limit, ("nearby", nearby))
            .await?
            .iter()
            .map(Store::from_item)
            .collect()
    }

    /// Stores near a Dutch postal code, geocoded with the injected [`Geocoder`] (PDOK by
    /// default).
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` for an invalid postal code, radius or limit, `not_found`
    /// ("Postal code not found.") for an unknown postal code, and the errors of
    /// [`Stores::near`].
    pub async fn by_postal_code(
        &self,
        postal_code: &str,
        search: &StoreSearch,
    ) -> Result<Vec<Store>> {
        let normalised = input::postal_code(postal_code)?;
        input::radius_km(search.radius_km)?;
        input::limit(search.limit)?;
        let location = self.geocoder.locate(&normalised).await?;

        self.near(location.latitude, location.longitude, search)
            .await
    }

    /// One store by object number, for example `NL00135`. `distance_km` is `None`.
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` for an invalid object number, `not_found` ("Store not
    /// found.") when there is no such store, and the errors of [`Stores::near`].
    pub async fn get(&self, object_number: &str) -> Result<Store> {
        let number = input::object_number(object_number)?;
        let items = self.items(1, ("object_number", number.to_owned())).await?;

        items
            .first()
            .ok_or_else(|| Error::not_found("Store not found.", None))
            .and_then(Store::from_item)
    }

    /// Reads the JSON-LD of a store page (no store key needed): address, coordinates,
    /// services and regular opening hours.
    ///
    /// `path` is `/s/nl-NL/winkel/<city>/<street>/`, or the full `https://www.lidl.nl` URL.
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` for a path outside the guard pattern, `invalid_response`
    /// ("The Lidl page layout changed.") when the page has no `GroceryStore`, and the usual
    /// transport errors.
    pub async fn page(&self, path: &str) -> Result<StorePage> {
        let path = input::store_page_path(path)?;
        let page = self
            .http
            .get_page(&path, &STORE_PAGE_PATTERN, "text/html")
            .await?;

        StorePage::from_html(&path, &page)
    }

    async fn items(&self, limit: u32, filter: (&str, String)) -> Result<Vec<Object>> {
        let query = json::query_string(&[
            ("limit", limit.to_string()),
            ("offset", "0".to_owned()),
            ("country_code", "NL".to_owned()),
            ("type", "STORE".to_owned()),
            ("expand", "GENERAL_HOURS".to_owned()),
            (filter.0, filter.1),
        ]);
        let url = format!(
            "{}/odj/stores-api/v2/myapi/stores-frontend/stores?{query}",
            self.http.config().stores_base_url()
        );
        let body = self.request(&url).await?;
        let items = json::get(&body, "items").ok_or_else(Error::malformed)?;

        Ok(json::objects(items)?.into_iter().cloned().collect())
    }

    async fn request(&self, url: &str) -> Result<Object> {
        let mut rediscovered = false;

        loop {
            let key = self.key.current().await?;
            let response = self
                .http
                .exchange(url, "application/json", &[("x-apikey", &key)])
                .await?;

            if response.status != 401 {
                return self.http.decode_json(&response);
            }
            if self.key.is_user_supplied() {
                return Err(Error::new(
                    Reason::Authentication,
                    "Lidl rejected the supplied store API key.",
                )
                .with_status(401));
            }
            if !response.body.contains(FAILED_KEY_MARKER) {
                return Err(self.http.failure(&response));
            }
            if rediscovered {
                return Err(Error::new(
                    Reason::KeyUnavailable,
                    "The Lidl store API key was rejected after rediscovery. Supply stores_api_key.",
                )
                .with_status(401));
            }
            rediscovered = true;
            self.key.forget().await;
        }
    }
}
