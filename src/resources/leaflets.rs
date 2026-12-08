use std::fmt;
use std::sync::Arc;

use time::{Date, OffsetDateTime};

use crate::data::Leaflet;
use crate::error::{Error, Reason, Result};
use crate::http::HttpClient;
use crate::input;
use crate::json;
use crate::support::{Clock, dates};

/// The weekly folder (leaflet), including pages with alt text and key words and the linked
/// non-food products.
///
/// ```no_run
/// use lidl::Lidl;
///
/// # async fn run() -> Result<(), lidl::Error> {
/// let lidl = Lidl::new()?;
/// let folder = lidl.leaflets().current().await?;
///
/// println!("{}: {} pages", folder.slug, folder.pages.len());
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Leaflets {
    http: Arc<HttpClient>,
    clock: Arc<dyn Clock>,
}

impl fmt::Debug for Leaflets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Leaflets").finish_non_exhaustive()
    }
}

impl Leaflets {
    pub(crate) const fn new(http: Arc<HttpClient>, clock: Arc<dyn Clock>) -> Self {
        Self { http, clock }
    }

    /// The main folder of the ISO week of today in Europe/Amsterdam.
    ///
    /// The slug is `hah-wk<WW>-<YYYY>` (ISO week and ISO year). For weeks 1 to 9 the padded
    /// slug is tried first, then the unpadded one (which form Lidl uses is unverified).
    ///
    /// # Errors
    ///
    /// Returns `not_found` ("No folder is published for this week.") when no folder exists
    /// for that week, and the usual transport and mapping errors otherwise.
    pub async fn current(&self) -> Result<Leaflet> {
        self.current_on(dates::amsterdam_date(self.clock.now()))
            .await
    }

    /// The main folder of the ISO week of a calendar date written as `YYYY-MM-DD`.
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` for a string that is not a real `YYYY-MM-DD` date, and the
    /// errors of [`Leaflets::current`].
    pub async fn current_for_date(&self, date: &str) -> Result<Leaflet> {
        let day = dates::parse_date(date)
            .ok_or_else(|| Error::invalid_argument("The date must be a valid YYYY-MM-DD date."))?;

        self.current_on(day).await
    }

    /// The main folder of the ISO week of a moment, converted to Europe/Amsterdam.
    ///
    /// # Errors
    ///
    /// The errors of [`Leaflets::current`].
    pub async fn current_at(&self, moment: OffsetDateTime) -> Result<Leaflet> {
        self.current_on(dates::amsterdam_date(moment.unix_timestamp()))
            .await
    }

    /// A folder by slug, for example `hah-wk50-2026` or `special-deluxe-kerst-2026`.
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` for a slug that does not match `^[a-z0-9][a-z0-9-]{2,79}$`,
    /// `not_found` ("Folder not found.") for an unknown folder, and the usual transport and
    /// mapping errors otherwise.
    pub async fn get(&self, slug: &str) -> Result<Leaflet> {
        match self.fetch(input::slug(slug)?).await {
            Err(error) if error.reason() == Reason::NotFound => {
                Err(Error::not_found("Folder not found.", Some(404)))
            }
            other => other,
        }
    }

    async fn current_on(&self, day: Date) -> Result<Leaflet> {
        for slug in dates::week_slugs(day) {
            match self.fetch(&slug).await {
                Err(error) if error.reason() == Reason::NotFound => {}
                other => return other,
            }
        }

        Err(Error::not_found(
            "No folder is published for this week.",
            Some(404),
        ))
    }

    async fn fetch(&self, slug: &str) -> Result<Leaflet> {
        let query = json::query_string(&[("flyer_identifier", slug.to_owned())]);
        let url = format!(
            "{}/v4/flyer?{query}",
            self.http.config().leaflets_base_url()
        );
        let body = self.http.get_json(&url, &[]).await?;

        if json::get(&body, "success") != Some(&serde_json::Value::Bool(true)) {
            return Err(Error::malformed());
        }
        let flyer = json::get(&body, "flyer").ok_or_else(Error::malformed)?;

        Leaflet::from_flyer(slug, json::object(flyer)?)
    }
}
