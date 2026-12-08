use serde::Serialize;
use serde_json::{Number, Value};

use crate::error::{Error, Result};
use crate::json::{self, Object};
use crate::text;

/// A product page, read from its schema.org `Product` JSON-LD.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Product {
    /// Product id (the SKU).
    pub id: i64,
    /// Product name.
    pub title: String,
    /// Brand name.
    pub brand: Option<String>,
    /// GTIN (EAN) as a string.
    pub gtin: Option<String>,
    /// Price of the first offer in cents.
    pub price_cents: Option<i64>,
    /// Currency code of the first offer, `EUR` when absent.
    pub currency: String,
    /// Availability of the first offer without the schema.org prefix, for example
    /// `InStoreOnly`.
    pub availability: Option<String>,
    /// True when the availability is `InStoreOnly`.
    pub in_store_only: bool,
    /// Image URLs (https only).
    pub image_urls: Vec<String>,
    /// Average rating as the page wrote it.
    pub rating_value: Option<Number>,
    /// Number of ratings.
    pub rating_count: Option<i64>,
    /// Description with tags removed and entities decoded.
    pub description: Option<String>,
    /// The JSON-LD URL when it is an absolute URL, else the requested URL.
    pub url: String,
}

impl Product {
    /// Maps the schema.org `Product` of a product page.
    pub(crate) fn from_json_ld(data: &Object, requested_url: &str) -> Result<Self> {
        let id = json::optional_integer(json::get(data, "sku")).filter(|id| *id >= 1);
        let (Some(id), Some(Value::String(title))) = (id, json::get(data, "name")) else {
            return Err(Error::layout_changed());
        };

        let offer = first(json::get(data, "offers"));
        let availability = json::optional_string(json::get(offer, "availability")).map(|value| {
            let rest = value
                .strip_prefix("https://schema.org/")
                .or_else(|| value.strip_prefix("http://schema.org/"));

            rest.map_or_else(|| value.clone(), str::to_owned)
        });
        let rating = first(json::get(data, "aggregateRating"));
        let brand = first(json::get(data, "brand"));

        Ok(Self {
            id,
            title: title.clone(),
            brand: json::optional_string(json::get(brand, "name")),
            gtin: gtin(data),
            price_cents: text::cents(json::get(offer, "price")),
            currency: json::optional_string(json::get(offer, "priceCurrency"))
                .unwrap_or_else(|| "EUR".to_owned()),
            in_store_only: availability.as_deref() == Some("InStoreOnly"),
            availability,
            image_urls: image_urls(json::get(data, "image")),
            rating_value: json::optional_number(json::get(rating, "ratingValue")),
            rating_count: json::optional_integer(json::get(rating, "ratingCount")),
            description: text::clean(
                json::optional_string(json::get(data, "description")).as_deref(),
            ),
            url: text::absolute_url(json::get(data, "url"))
                .unwrap_or_else(|| requested_url.to_owned()),
        })
    }
}

/// An object, or the first object of a list; the empty object otherwise.
fn first(value: Option<&Value>) -> &Object {
    let value = match value {
        Some(Value::Array(list)) => list.first(),
        other => other,
    };

    match value {
        Some(Value::Object(object)) => object,
        _ => json::empty(),
    }
}

fn gtin(data: &Object) -> Option<String> {
    match json::get(data, "gtin13") {
        Some(Value::Array(list)) => {
            if let Some(Value::String(first)) = list.first() {
                return Some(first.clone());
            }
        }
        Some(Value::String(single)) => return Some(single.clone()),
        _ => {}
    }

    json::optional_string(json::get(data, "gtin"))
}

fn image_urls(image: Option<&Value>) -> Vec<String> {
    let candidates: &[Value] = match image {
        Some(Value::Array(list)) => list,
        Some(other) => std::slice::from_ref(other),
        None => &[],
    };

    candidates
        .iter()
        .filter_map(Value::as_str)
        .filter(|url| url.starts_with("https://"))
        .map(str::to_owned)
        .collect()
}
