use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use super::Catalogue;
use crate::data::{CatalogueItem, Offer};
use crate::error::Result;
use crate::input;

/// Food categories in request order, with the canonical slugs `lidl.nl` redirects to (checked
/// live on 2026-12-08; `ontbijtgranen/h10096153` was dropped because it answers 404).
pub const DEFAULT_CATEGORIES: [&str; 14] = [
    "/h/groenten-fruit/h10071012",
    "/h/vlees-gevogelte/h10095752",
    "/h/vis-zeevruchten/h10071050",
    "/h/kaas-zuivel-eieren/h10095761",
    "/h/bakkerij/h10096086",
    "/h/vers-brood/h10096088",
    "/h/voorraadkast/h10096095",
    "/h/sauzen-olie-kruiden/h10096110",
    "/h/kant-en-klaar-maaltijden/h10071020",
    "/h/diepvriesvoeding-diepvriesvoeding/h10071049",
    "/h/snoep-snacks/h10096205",
    "/h/dranken/h10071022",
    "/h/koffie-thee-cacao/h10071683",
    "/h/wijn-bier-sterke-drank/h10096268",
];

/// "Current offers visible in the catalogue", derived from the food category pages.
///
/// The offers come from the first batch of tiles of each page. It is not a complete list: the
/// folder's key words and alt text are the complete textual source.
///
/// ```no_run
/// use lidl::Lidl;
///
/// # async fn run() -> Result<(), lidl::Error> {
/// let lidl = Lidl::new()?;
/// let offers = lidl.offers().current(&["/h/groenten-fruit/h10071012"]).await?;
///
/// for offer in &offers {
///     println!("{}: {} cents ({})", offer.title, offer.price_cents, offer.kind.as_str());
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Offers {
    catalogue: Catalogue,
}

impl fmt::Debug for Offers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Offers").finish_non_exhaustive()
    }
}

impl Offers {
    pub(crate) const fn new(http: Arc<crate::http::HttpClient>) -> Self {
        Self {
            catalogue: Catalogue::new(http),
        }
    }

    /// Fetches the categories one after another (with the request spacing in between),
    /// de-duplicates by product id (the first category wins) and keeps the items that carry a
    /// Lidl Plus price or a markdown.
    ///
    /// `categories` are 1 to 20 distinct category paths.
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` for an invalid list. A failing category fails the whole
    /// call: partial results are never returned.
    pub async fn current<S: AsRef<str> + Sync>(&self, categories: &[S]) -> Result<Vec<Offer>> {
        let mut seen = BTreeSet::new();
        let mut offers = Vec::new();

        for path in input::category_paths(categories)? {
            for item in self.catalogue.category(&path).await?.items {
                offers.extend(first_offer(&mut seen, &item, &path));
            }
        }

        Ok(offers)
    }

    /// The offers of the [`DEFAULT_CATEGORIES`].
    ///
    /// # Errors
    ///
    /// The errors of [`Offers::current`].
    pub async fn current_default(&self) -> Result<Vec<Offer>> {
        self.current(&DEFAULT_CATEGORIES).await
    }
}

/// The offer of an item, unless an item with the same id already became an offer. Only ids
/// that became offers are recorded, so a later category can still offer a plain item's id.
fn first_offer(seen: &mut BTreeSet<i64>, item: &CatalogueItem, path: &str) -> Option<Offer> {
    if seen.contains(&item.id) {
        return None;
    }
    let offer = Offer::from_item(item, path)?;
    seen.insert(item.id);

    Some(offer)
}
