use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use serde_json::Value;

use crate::data::{CatalogueItem, CategoryPage, Product};
use crate::error::{Error, Reason, Result};
use crate::html;
use crate::http::HttpClient;
use crate::input::{self, CATEGORY_PATTERN, PRODUCT_PATTERN};
use crate::text::CANONICAL_ORIGIN;

/// The in-store catalogue pages of `lidl.nl`.
///
/// Only the first batch of tiles of a category is available (4 to 75 items): paging, search and
/// sorting are disallowed by `robots.txt` and cannot be requested.
///
/// ```no_run
/// use lidl::Lidl;
///
/// # async fn run() -> Result<(), lidl::Error> {
/// let lidl = Lidl::new()?;
/// let page = lidl.catalogue().category("/h/groenten-fruit/h10071012").await?;
///
/// for item in &page.items {
///     println!("{}: {} cents", item.title, item.price_cents);
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct Catalogue {
    http: Arc<HttpClient>,
}

impl fmt::Debug for Catalogue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Catalogue").finish_non_exhaustive()
    }
}

impl Catalogue {
    pub(crate) const fn new(http: Arc<HttpClient>) -> Self {
        Self { http }
    }

    /// A category page: the first batch of tiles, de-duplicated by product id (the first tile
    /// wins).
    ///
    /// `path` is `/h/<slug>/h<id>`, or the full `https://www.lidl.nl` URL of such a page.
    /// Lidl redirects a category with an outdated slug to the current one, which is followed.
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` for a path outside the guard pattern, `not_found` ("Page not
    /// found.") for an unknown id, `invalid_response` ("The Lidl page layout changed.") when a
    /// tile has no numeric product id, title or price, and the usual transport errors.
    pub async fn category(&self, path: &str) -> Result<CategoryPage> {
        let path = input::category_path(path)?;
        let page = self.page(&path, &CATEGORY_PATTERN).await?;

        let mut seen = BTreeSet::new();
        let mut items = Vec::new();
        for data in html::grid_data(&page) {
            let item = CatalogueItem::from_tile(&tile(&data)?)?;
            if seen.insert(item.id) {
                items.push(item);
            }
        }

        Ok(CategoryPage {
            url: format!("{CANONICAL_ORIGIN}{path}"),
            title: html::title(&page),
            items,
        })
    }

    /// A product page, read from its schema.org JSON-LD.
    ///
    /// `path` is `/p/<slug>/p<id>`, or the full `https://www.lidl.nl` URL of such a page.
    ///
    /// # Errors
    ///
    /// Returns `invalid_argument` for a path outside the guard pattern, `not_found` ("Page not
    /// found.") for an unknown product, `invalid_response` ("The Lidl page layout changed.")
    /// when the page has no usable `Product`, and the usual transport errors.
    pub async fn product(&self, path: &str) -> Result<Product> {
        let path = input::product_path(path)?;
        let page = self.page(&path, &PRODUCT_PATTERN).await?;
        let product =
            html::first_json_ld_of_type(&page, "Product").ok_or_else(Error::layout_changed)?;

        Product::from_json_ld(&product, &format!("{CANONICAL_ORIGIN}{path}"))
    }

    async fn page(&self, path: &str, pattern: &regex::Regex) -> Result<String> {
        match self.http.get_page(path, pattern, "text/html").await {
            Err(error) if error.reason() == Reason::NotFound => {
                Err(Error::not_found("Page not found.", Some(404)))
            }
            other => other,
        }
    }
}

fn tile(data: &str) -> Result<crate::json::Object> {
    match serde_json::from_str::<Value>(data) {
        Ok(Value::Object(tile)) => Ok(tile),
        _ => Err(Error::layout_changed()),
    }
}
