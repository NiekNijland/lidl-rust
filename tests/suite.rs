//! Offline test suite: every module drives the crate through the fake transport and clock.
#![cfg(test)]
#![cfg(feature = "testing")]

#[path = "suite/catalogue.rs"]
mod catalogue;
#[path = "suite/common.rs"]
mod common;
#[path = "suite/config.rs"]
mod config;
#[path = "suite/fakes.rs"]
mod fakes;
#[path = "suite/golden.rs"]
mod golden;
#[path = "suite/leaflets.rs"]
mod leaflets;
#[path = "suite/offers.rs"]
mod offers;
#[path = "suite/redaction.rs"]
mod redaction;
#[path = "suite/resilience.rs"]
mod resilience;
#[path = "suite/store_key.rs"]
mod store_key;
#[path = "suite/stores.rs"]
mod stores;
#[path = "suite/transport.rs"]
mod transport;
