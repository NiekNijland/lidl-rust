//! The accessors of the client: one per resource.

mod catalogue;
mod leaflets;
mod offers;
mod stores;

pub use catalogue::Catalogue;
pub use leaflets::Leaflets;
pub use offers::{DEFAULT_CATEGORIES, Offers};
pub use stores::{StoreSearch, Stores};
