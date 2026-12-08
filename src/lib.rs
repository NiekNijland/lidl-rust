//! Unofficial, anonymous, read-only async client for Lidl Netherlands (`lidl.nl`).
//!
//! This crate is not affiliated with Lidl or the Schwarz Group. It reads the weekly folder,
//! stores with opening hours, the in-store catalogue pages, product pages and a derived
//! "current offers" list. There is no login, no write, no search, no paging and no arbitrary URL
//! fetch: page paths are checked against fixed patterns that stay inside what `robots.txt`
//! allows, and a 403 or a bot challenge is reported, never bypassed.
//!
//! ```no_run
//! use lidl::{Lidl, StoreSearch};
//!
//! # async fn run() -> Result<(), lidl::Error> {
//! let lidl = Lidl::new()?;
//!
//! let folder = lidl.leaflets().current().await?;
//! println!("{:?}: {} pages", folder.title, folder.pages.len());
//!
//! let stores = lidl.stores().by_postal_code("1012 JS", &StoreSearch::new()).await?;
//! println!("{} stores nearby", stores.len());
//!
//! let page = lidl.catalogue().category("/h/groenten-fruit/h10071012").await?;
//! for item in &page.items {
//!     println!("{}: {} cents", item.title, item.price_cents);
//! }
//! # Ok(())
//! # }
//! ```
//!
//! Enable the `testing` feature for `testing::FakeLidl`, fakes and factories.

mod client;
mod config;
pub mod data;
mod error;
mod geocoding;
mod html;
mod http;
mod input;
mod json;
pub mod resources;
mod store_key;
pub mod support;
#[cfg(feature = "testing")]
pub mod testing;
mod text;

pub use client::{Lidl, LidlBuilder};
pub use config::{Config, DEFAULT_USER_AGENT};
pub use data::{
    CatalogueItem, CategoryPage, Leaflet, LeafletLink, LeafletPage, LeafletProduct, LidlPlusPrice,
    Offer, OfferKind, OpeningDay, Product, RelatedLeaflet, Store, StorePage, StorePageHours,
    TimeRange,
};
pub use error::{Error, Reason, Result};
pub use geocoding::{Coordinates, Geocoder, PdokGeocoder};
pub use json::to_canonical_json;
pub use resources::{DEFAULT_CATEGORIES, StoreSearch};
