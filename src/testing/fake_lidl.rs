use std::fmt;
use std::sync::Arc;

use serde_json::{Value, json};

use super::{FakeClock, FakeTransport};
use crate::Lidl;
use crate::config::Config;
use crate::error::Result;
use crate::support::{HttpRequest, HttpResponse};

/// The fake store API key that [`FakeLidl::new`] configures, so no key discovery has to be
/// scripted. Use [`FakeLidl::with_config`] with a [`Config`] without a key to exercise
/// discovery.
pub const FAKE_STORES_API_KEY: &str = "test-key-000000000000000000000000";

/// The path of the folder service.
pub const LEAFLET_PATH: &str = "/v4/flyer";

/// The path of the stores gateway.
pub const STORES_PATH: &str = "/odj/stores-api/v2/myapi/stores-frontend/stores";

/// The path of the postal code geocoder.
pub const GEOCODER_PATH: &str = "/bzk/locatieserver/search/v3_1/free";

/// The unix time (2027-01-15 08:00:00 UTC) a [`FakeLidl`] clock starts at.
pub const START_TIME: u64 = 1_800_000_000;

/// A real [`Lidl`] client wired to a scripted transport and a clock that records sleeps.
///
/// ```
/// use lidl::testing::{FakeLidl, PageFactory, TileFactory};
///
/// # #[tokio::main(flavor = "current_thread")]
/// # async fn main() -> Result<(), lidl::Error> {
/// let fake = FakeLidl::new();
/// fake.seed_page(&PageFactory::category(
///     "Groenten & fruit",
///     &[TileFactory::new(1).title("Avocado").price(1.99).lidl_plus_price(1.49).build()],
/// ));
///
/// let offers = fake.client().offers().current(&["/h/groenten-fruit/h10071012"]).await?;
///
/// assert_eq!(offers[0].price_cents, 149);
/// assert_eq!(fake.transport().request_count(), 1);
/// # Ok(())
/// # }
/// ```
pub struct FakeLidl {
    client: Lidl,
    transport: Arc<FakeTransport>,
    clock: Arc<FakeClock>,
}

impl fmt::Debug for FakeLidl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FakeLidl").finish_non_exhaustive()
    }
}

impl Default for FakeLidl {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeLidl {
    /// Creates a client with the default configuration plus the fake store key, an empty
    /// transport and a clock at [`START_TIME`].
    ///
    /// # Panics
    ///
    /// Never in practice: the default configuration is valid.
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "the default configuration with the fake key is always valid, so building cannot fail"
    )]
    pub fn new() -> Self {
        Self::with_config(Config::new().with_stores_api_key(FAKE_STORES_API_KEY))
            .expect("the default configuration is valid")
    }

    /// Creates a client with a custom configuration. Whatever the configuration says about
    /// the store key is used as given.
    ///
    /// # Errors
    ///
    /// Returns `configuration` when the configuration is invalid.
    pub fn with_config(config: Config) -> Result<Self> {
        let transport = Arc::new(FakeTransport::new());
        let clock = Arc::new(FakeClock::starting_at(START_TIME));
        let client = Lidl::builder()
            .config(config)
            .transport(Arc::<FakeTransport>::clone(&transport))
            .clock(Arc::<FakeClock>::clone(&clock))
            .build()?;

        Ok(Self {
            client,
            transport,
            clock,
        })
    }

    /// The client.
    #[must_use]
    pub const fn client(&self) -> &Lidl {
        &self.client
    }

    /// The scripted transport.
    #[must_use]
    pub fn transport(&self) -> &FakeTransport {
        &self.transport
    }

    /// The clock that records sleeps.
    #[must_use]
    pub fn clock(&self) -> &FakeClock {
        &self.clock
    }

    /// All requests sent through the transport.
    #[must_use]
    pub fn requests(&self) -> Vec<HttpRequest> {
        self.transport.requests()
    }

    /// The paths of all requests, in order.
    #[must_use]
    pub fn paths(&self) -> Vec<String> {
        self.transport
            .requests()
            .iter()
            .map(HttpRequest::path)
            .collect()
    }

    /// Queues a JSON response for a path.
    pub fn respond(&self, path: &str, payload: &Value, status: u16) {
        self.transport.on(path, HttpResponse::json(status, payload));
    }

    /// Queues a folder service answer carrying a flyer (see
    /// [`LeafletFactory::flyer`](super::LeafletFactory::flyer)).
    pub fn seed_leaflet(&self, flyer: &Value) {
        self.respond(
            LEAFLET_PATH,
            &json!({"success": true, "message": "Requested Flyer found.", "flyer": flyer}),
            200,
        );
    }

    /// Queues the folder service's answer for an unknown folder (HTTP 404, `not_found`).
    pub fn seed_missing_leaflet(&self) {
        self.respond(
            LEAFLET_PATH,
            &json!({"success": false, "message": "There is no data for given filters."}),
            404,
        );
    }

    /// Queues a stores API answer carrying raw items (see
    /// [`StoreFactory::item`](super::StoreFactory::item)).
    pub fn seed_stores(&self, items: &[Value]) {
        self.respond(
            STORES_PATH,
            &json!({"meta": {"total": items.len()}, "items": items}),
            200,
        );
    }

    /// Queues the geocoder's answer for a postal code lookup.
    pub fn seed_geocode(&self, latitude: f64, longitude: f64) {
        self.respond(
            GEOCODER_PATH,
            &json!({"response": {"docs": [{
                "type": "postcode",
                "centroide_ll": format!("POINT({longitude} {latitude})"),
            }]}}),
            200,
        );
    }

    /// Queues an HTML page for the website (a category, product or store page; see
    /// [`PageFactory`](super::PageFactory)). Pages are answered in the order they are seeded.
    pub fn seed_page(&self, html: &str) {
        self.seed_page_with_status(html, 200);
    }

    /// Queues an HTML page with a status.
    pub fn seed_page_with_status(&self, html: &str, status: u16) {
        self.transport.queue(HttpResponse::html(status, html));
    }
}
