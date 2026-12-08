//! Typed, read-only values returned by the client.
//!
//! All of them serialise to JSON with camelCase keys in declaration order; `None` is `null`,
//! empty lists stay `[]` and numbers keep their upstream form. Prices are integer cents.

mod catalogue;
mod leaflet;
mod offer;
mod product;
mod store;
mod store_page;

pub use catalogue::{CatalogueItem, CategoryPage, LidlPlusPrice};
pub use leaflet::{Leaflet, LeafletLink, LeafletPage, LeafletProduct, RelatedLeaflet};
pub use offer::{Offer, OfferKind};
pub use product::Product;
pub use store::{OpeningDay, RegularHours, Store, TimeRange};
pub use store_page::{StorePage, StorePageHours};
