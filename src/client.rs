use std::fmt;
use std::sync::Arc;

use crate::config::Config;
use crate::error::Result;
use crate::geocoding::{Geocoder, PdokGeocoder};
use crate::http::HttpClient;
use crate::resources::{Catalogue, Leaflets, Offers, Stores};
use crate::store_key::StoreKey;
use crate::support::{Clock, ReqwestTransport, TokioClock, Transport};

/// Unofficial, anonymous, read-only client for Lidl Netherlands.
///
/// One accessor per resource: [`Lidl::leaflets`], [`Lidl::stores`], [`Lidl::catalogue`] and
/// [`Lidl::offers`]. Cloning is cheap and clones share the request spacing and the discovered
/// store key, so share one client and cache what you fetch.
///
/// ```no_run
/// use lidl::Lidl;
///
/// # async fn run() -> Result<(), lidl::Error> {
/// let lidl = Lidl::new()?;
/// let folder = lidl.leaflets().current().await?;
///
/// println!("{:?}", folder.title);
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Lidl {
    leaflets: Leaflets,
    stores: Stores,
    catalogue: Catalogue,
    offers: Offers,
}

impl fmt::Debug for Lidl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lidl").finish_non_exhaustive()
    }
}

impl Lidl {
    /// Creates a client with the default configuration.
    ///
    /// # Errors
    ///
    /// Returns `configuration` when the HTTP client cannot be built.
    pub fn new() -> Result<Self> {
        Self::builder().build()
    }

    /// Creates a client with the given configuration.
    ///
    /// # Errors
    ///
    /// Returns `configuration` when the configuration is invalid.
    pub fn with_config(config: Config) -> Result<Self> {
        Self::builder().config(config).build()
    }

    /// Starts a builder to inject the transport, clock or geocoder.
    #[must_use]
    pub fn builder() -> LidlBuilder {
        LidlBuilder::default()
    }

    /// The weekly folder.
    #[must_use]
    pub const fn leaflets(&self) -> &Leaflets {
        &self.leaflets
    }

    /// Stores with opening hours.
    #[must_use]
    pub const fn stores(&self) -> &Stores {
        &self.stores
    }

    /// Category pages and product pages.
    #[must_use]
    pub const fn catalogue(&self) -> &Catalogue {
        &self.catalogue
    }

    /// Offers derived from the category pages.
    #[must_use]
    pub const fn offers(&self) -> &Offers {
        &self.offers
    }
}

/// Builder of a [`Lidl`] client.
#[derive(Default)]
pub struct LidlBuilder {
    config: Config,
    transport: Option<Arc<dyn Transport>>,
    clock: Option<Arc<dyn Clock>>,
    geocoder: Option<Arc<dyn Geocoder>>,
}

impl fmt::Debug for LidlBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LidlBuilder")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl LidlBuilder {
    /// Sets the configuration.
    #[must_use]
    pub fn config(mut self, config: Config) -> Self {
        self.config = config;
        self
    }

    /// Replaces the HTTP transport.
    #[must_use]
    pub fn transport(mut self, transport: Arc<dyn Transport>) -> Self {
        self.transport = Some(transport);
        self
    }

    /// Replaces the clock (time and sleeping).
    #[must_use]
    pub fn clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = Some(clock);
        self
    }

    /// Replaces the postal code geocoder.
    #[must_use]
    pub fn geocoder(mut self, geocoder: Arc<dyn Geocoder>) -> Self {
        self.geocoder = Some(geocoder);
        self
    }

    /// Builds the client.
    ///
    /// # Errors
    ///
    /// Returns `configuration` when the configuration is invalid or the default HTTP client
    /// cannot be built.
    pub fn build(self) -> Result<Lidl> {
        self.config.validate()?;
        let clock = self.clock.unwrap_or_else(|| Arc::new(TokioClock::new()));
        let transport = match self.transport {
            Some(transport) => transport,
            None => Arc::new(ReqwestTransport::new(&self.config)?),
        };
        let http = Arc::new(HttpClient::new(transport, Arc::clone(&clock), self.config));
        let key = Arc::new(StoreKey::new(Arc::clone(&http)));
        let geocoder = self
            .geocoder
            .unwrap_or_else(|| Arc::new(PdokGeocoder::with_http(Arc::clone(&http))));

        Ok(Lidl {
            leaflets: Leaflets::new(Arc::clone(&http), clock),
            stores: Stores::new(Arc::clone(&http), key, geocoder),
            catalogue: Catalogue::new(Arc::clone(&http)),
            offers: Offers::new(http),
        })
    }
}
