//! Test doubles and factories for code that depends on this crate.
//!
//! Available with the `testing` cargo feature. [`FakeLidl`] wires a real [`Lidl`] client to a
//! scripted transport and a clock that records sleeps, so the whole request pipeline (validation,
//! store key handling, retries, spacing, error mapping, parsing) runs without the network and
//! without sleeping.
//!
//! [`Lidl`]: crate::Lidl

mod factories;
mod fake_clock;
mod fake_lidl;
mod fake_transport;

pub use factories::{LeafletFactory, PageFactory, StoreFactory, TileFactory};
pub use fake_clock::FakeClock;
pub use fake_lidl::{
    FAKE_STORES_API_KEY, FakeLidl, GEOCODER_PATH, LEAFLET_PATH, START_TIME, STORES_PATH,
};
pub use fake_transport::FakeTransport;
