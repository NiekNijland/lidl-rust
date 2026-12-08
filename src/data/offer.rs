use serde::Serialize;

use super::catalogue::{CatalogueItem, LidlPlusPrice};
use crate::text;

/// The kind of an [`Offer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum OfferKind {
    /// A Lidl Plus price.
    LidlPlus,
    /// A markdown: a previous price above the current one.
    Markdown,
}

impl OfferKind {
    /// The `snake_case` name used in JSON.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LidlPlus => "lidl_plus",
            Self::Markdown => "markdown",
        }
    }
}

/// An offer visible in the catalogue, derived from a [`CatalogueItem`].
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Offer {
    /// Product id.
    pub id: i64,
    /// Title.
    pub title: String,
    /// Absolute URL of the product page.
    pub url: Option<String>,
    /// The requested category path the item was found in.
    pub category_path: String,
    /// Lidl Plus price or markdown.
    pub kind: OfferKind,
    /// Offer price in cents.
    pub price_cents: i64,
    /// Regular price in cents.
    pub previous_price_cents: Option<i64>,
    /// Discount in percent.
    pub discount_percent: Option<i64>,
    /// Packaging text.
    pub packaging: Option<String>,
    /// Unit price text.
    pub unit_price_text: Option<String>,
    /// Start of the validity window.
    pub valid_from: Option<String>,
    /// End of the validity window.
    pub valid_until: Option<String>,
    /// URL of the product image.
    pub image_url: Option<String>,
}

impl Offer {
    /// Derives an offer from a catalogue item: a Lidl Plus price wins over a markdown; an item
    /// without either is not an offer.
    pub(crate) fn from_item(item: &CatalogueItem, category_path: &str) -> Option<Self> {
        if let Some(plus) = &item.lidl_plus {
            return Some(Self {
                id: item.id,
                title: item.title.clone(),
                url: item.url.clone(),
                category_path: category_path.to_owned(),
                kind: OfferKind::LidlPlus,
                price_cents: plus.price_cents,
                previous_price_cents: Some(item.price_cents),
                discount_percent: text::percent(plus.highlight.as_deref())
                    .or_else(|| computed_percent(plus, item.price_cents)),
                packaging: plus.packaging.clone().or_else(|| item.packaging.clone()),
                unit_price_text: item.unit_price_text.clone(),
                valid_from: plus.valid_from.clone(),
                valid_until: plus.valid_until.clone(),
                image_url: item.image_url.clone(),
            });
        }

        let previous = item
            .previous_price_cents
            .filter(|previous| *previous > item.price_cents)?;

        Some(Self {
            id: item.id,
            title: item.title.clone(),
            url: item.url.clone(),
            category_path: category_path.to_owned(),
            kind: OfferKind::Markdown,
            price_cents: item.price_cents,
            previous_price_cents: Some(previous),
            discount_percent: item.discount_percent,
            packaging: item.packaging.clone(),
            unit_price_text: item.unit_price_text.clone(),
            valid_from: item.price_valid_from.clone(),
            valid_until: item.price_valid_until.clone(),
            image_url: item.image_url.clone(),
        })
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "prices are far below 2^53 cents and the percentage is a small rounded number"
)]
fn computed_percent(plus: &LidlPlusPrice, regular_cents: i64) -> Option<i64> {
    (regular_cents > 0)
        .then(|| ((1.0 - plus.price_cents as f64 / regular_cents as f64) * 100.0).round() as i64)
}
