use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;

use crate::error::{Error, Result};
use crate::json::{self, Object};
use crate::text;

/// A category page: the first batch of tiles of the category.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CategoryPage {
    /// Absolute URL of the requested page.
    pub url: String,
    /// The cleaned first `<h1>`, else the cleaned `<title>`.
    pub title: Option<String>,
    /// The first batch of tiles only, in document order, without duplicate product ids.
    pub items: Vec<CatalogueItem>,
}

/// One tile of a category page.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct CatalogueItem {
    /// Product id.
    pub id: i64,
    /// Full title, else the title.
    pub title: String,
    /// Absolute URL of the product page.
    pub url: Option<String>,
    /// Category name.
    pub category: Option<String>,
    /// Category path, for example `Werelden van nood/Eten en dichtbij voedsel/...`.
    pub category_path: Option<String>,
    /// False for tiles that can also be ordered online.
    pub in_store_only: bool,
    /// Price in cents.
    pub price_cents: i64,
    /// Previous price in cents, when there is a markdown.
    pub previous_price_cents: Option<i64>,
    /// Percentage of the markdown.
    pub discount_percent: Option<i64>,
    /// Packaging text such as `2 Stk.`.
    pub packaging: Option<String>,
    /// Unit price text such as `1 kg = 3.98`.
    pub unit_price_text: Option<String>,
    /// Start of the price validity, as the upstream wrote it.
    pub price_valid_from: Option<String>,
    /// End of the price validity, as the upstream wrote it.
    pub price_valid_until: Option<String>,
    /// The Lidl Plus price, when the tile carries one.
    pub lidl_plus: Option<LidlPlusPrice>,
    /// URL of the product image.
    pub image_url: Option<String>,
}

impl CatalogueItem {
    /// Maps one `data-grid-data` tile. A tile without a numeric product id, title or price
    /// means the layout changed.
    pub(crate) fn from_tile(tile: &Object) -> Result<Self> {
        let id = json::optional_integer(json::get(tile, "productId")).filter(|id| *id >= 1);
        let name = json::get(tile, "fullTitle").or_else(|| json::get(tile, "title"));
        let price = section(json::get(tile, "price"));
        let price_cents = text::cents(json::get(price, "price"));
        let discount = section(json::get(price, "discount"));

        let (Some(id), Some(Value::String(label)), Some(price_cents)) = (id, name, price_cents)
        else {
            return Err(Error::layout_changed());
        };
        let keyfacts = section(json::get(tile, "keyfacts"));
        let base_price = section(json::get(price, "basePrice"));
        let string = |object: &Object, key: &str| json::optional_string(json::get(object, key));

        Ok(Self {
            id,
            title: label.clone(),
            url: text::absolute_url(json::get(tile, "canonicalUrl")),
            category: string(tile, "category"),
            category_path: string(keyfacts, "wonCategoryPrimary"),
            in_store_only: json::get(tile, "online") != Some(&Value::Bool(true)),
            price_cents,
            previous_price_cents: text::cents(json::get(price, "oldPrice"))
                .or_else(|| text::cents(json::get(discount, "deletedPrice"))),
            discount_percent: json::optional_integer(json::get(discount, "percentageDiscount")),
            packaging: packaging(price),
            unit_price_text: string(base_price, "text"),
            price_valid_from: string(price, "startDate"),
            price_valid_until: string(price, "endDate"),
            lidl_plus: LidlPlusPrice::from_tile(tile),
            image_url: image_url(tile),
        })
    }
}

/// A nested object, or the empty object when the value is absent or not an object.
fn section(value: Option<&Value>) -> &Object {
    match value {
        Some(Value::Object(object)) => object,
        _ => json::empty(),
    }
}

fn packaging(price: &Object) -> Option<String> {
    match json::get(price, "packaging") {
        Some(Value::Object(packaging)) => json::optional_string(json::get(packaging, "text")),
        _ => None,
    }
}

fn is_https(value: &Value) -> Option<&str> {
    value.as_str().filter(|url| url.starts_with("https://"))
}

fn image_url(tile: &Object) -> Option<String> {
    json::get(tile, "image")
        .and_then(is_https)
        .or_else(|| {
            json::get(tile, "imageList")
                .and_then(Value::as_array)
                .and_then(|list| list.iter().find_map(is_https))
        })
        .map(str::to_owned)
}

/// The Lidl Plus price of a tile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct LidlPlusPrice {
    /// Price in cents.
    pub price_cents: i64,
    /// Packaging text.
    pub packaging: Option<String>,
    /// Label such as `met Lidl Plus`.
    pub label: Option<String>,
    /// Highlight text such as `-35%`.
    pub highlight: Option<String>,
    /// Start of the validity window, as the upstream wrote it.
    pub valid_from: Option<String>,
    /// End of the validity window, as the upstream wrote it.
    pub valid_until: Option<String>,
}

impl LidlPlusPrice {
    /// The Lidl Plus price of a tile, or `None` unless `lidlPlus` is a non-empty list whose
    /// first element has a numeric `price.price`. The validity window comes from the lowest
    /// numeric price region.
    fn from_tile(tile: &Object) -> Option<Self> {
        let Value::Object(entry) = json::get(tile, "lidlPlus")?.as_array()?.first()? else {
            return None;
        };
        let price = section(json::get(entry, "price"));
        let price_cents = text::cents(json::get(price, "price"))?;
        let window = window(json::get(tile, "regionsPrices"));
        let string = |object: &Object, key: &str| json::optional_string(json::get(object, key));

        Some(Self {
            price_cents,
            packaging: packaging(price),
            label: string(entry, "lidlPlusText"),
            highlight: string(entry, "highlightText"),
            valid_from: string(window, "startDate"),
            valid_until: string(window, "endDate"),
        })
    }
}

fn window(regions: Option<&Value>) -> &Object {
    let Some(Value::Object(regions)) = regions else {
        return json::empty();
    };
    let mut numeric: BTreeMap<i64, &Value> = BTreeMap::new();
    for (key, region) in regions {
        if !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit()) {
            numeric.insert(key.parse().unwrap_or(i64::MAX), region);
        }
    }
    let region = numeric.values().next().copied();
    let plus = match region {
        Some(Value::Object(region)) => json::get(region, "currentLidlPlusPrice"),
        _ => None,
    };
    let price = match plus {
        Some(Value::Object(plus)) => json::get(plus, "price"),
        _ => None,
    };

    section(price)
}
