use serde::Serialize;
use serde_json::Value;

use crate::error::{Error, Result};
use crate::json::{self, Object};
use crate::text;

/// The weekly folder, including pages with alt text and key words and the linked non-food
/// products.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Leaflet {
    /// Upstream identifier of the folder.
    pub id: String,
    /// The requested slug.
    pub slug: String,
    /// Internal name.
    pub name: Option<String>,
    /// Title, for example the week range `07/12 - 13/12`.
    pub title: Option<String>,
    /// Locale such as `nl-NL`.
    pub locale: Option<String>,
    /// Folder category.
    pub category: Option<String>,
    /// Folder subcategory.
    pub subcategory: Option<String>,
    /// Whether the folder is active.
    pub is_active: Option<bool>,
    /// Status such as `current`.
    pub status: Option<String>,
    /// Start of the folder, as the upstream wrote it.
    pub start_date: Option<String>,
    /// End of the folder, as the upstream wrote it.
    pub end_date: Option<String>,
    /// Start of the offers, as the upstream wrote it.
    pub offer_start_date: Option<String>,
    /// End of the offers, as the upstream wrote it.
    pub offer_end_date: Option<String>,
    /// Absolute URL of the online folder.
    pub url: Option<String>,
    /// URL of the PDF version. It is never downloaded by this crate.
    pub pdf_url: Option<String>,
    /// URL of the thumbnail.
    pub thumbnail_url: Option<String>,
    /// The pages in upstream order.
    pub pages: Vec<LeafletPage>,
    /// Linked non-food products in upstream order.
    pub products: Vec<LeafletProduct>,
    /// Related folders.
    pub related: Vec<RelatedLeaflet>,
}

impl Leaflet {
    pub(crate) fn from_flyer(slug: &str, flyer: &Object) -> Result<Self> {
        let products = json::get(flyer, "products")
            .map(json::object)
            .transpose()?
            .map(|map| {
                map.iter()
                    .map(|(id, product)| LeafletProduct::from_value(id, product))
                    .collect::<Result<Vec<_>>>()
            })
            .transpose()?
            .unwrap_or_default();
        let string = |key: &str| json::optional_string(json::get(flyer, key));

        Ok(Self {
            id: json::string(json::get(flyer, "id"))?.to_owned(),
            slug: slug.to_owned(),
            name: string("name"),
            title: string("title"),
            locale: string("locale"),
            category: string("category"),
            subcategory: string("subcategory"),
            is_active: json::optional_boolean(json::get(flyer, "isActive")),
            status: string("status"),
            start_date: string("startDate"),
            end_date: string("endDate"),
            offer_start_date: string("offerStartDate"),
            offer_end_date: string("offerEndDate"),
            url: string("flyerUrlAbsolute"),
            pdf_url: string("pdfUrl"),
            thumbnail_url: string("thumbnailUrl"),
            pages: json::optional_objects(json::get(flyer, "pages"))?
                .into_iter()
                .map(LeafletPage::from_object)
                .collect::<Result<_>>()?,
            products,
            related: json::optional_objects(json::get(flyer, "relatedFlyers"))?
                .into_iter()
                .map(RelatedLeaflet::from_object)
                .collect::<Result<_>>()?,
        })
    }
}

/// One page of a folder.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct LeafletPage {
    /// Page number.
    pub number: i64,
    /// Image width in pixels.
    pub width: Option<i64>,
    /// Image height in pixels.
    pub height: Option<i64>,
    /// Page type.
    pub r#type: Option<String>,
    /// Complete textual description of the page, verbatim.
    pub alt_text: Option<String>,
    /// Key words of the page, verbatim.
    pub key_words: Option<String>,
    /// URL of the page image.
    pub image_url: Option<String>,
    /// URL of the zoomable image.
    pub zoom_url: Option<String>,
    /// URL of the thumbnail.
    pub thumbnail_url: Option<String>,
    /// Links on the page.
    pub links: Vec<LeafletLink>,
}

impl LeafletPage {
    fn from_object(data: &Object) -> Result<Self> {
        let string = |key: &str| json::optional_string(json::get(data, key));

        Ok(Self {
            number: json::integer(json::get(data, "number"), 0)?,
            width: json::optional_integer(json::get(data, "width")),
            height: json::optional_integer(json::get(data, "height")),
            r#type: string("type"),
            alt_text: string("altText"),
            key_words: string("keyWords"),
            image_url: string("image"),
            zoom_url: string("zoom"),
            thumbnail_url: string("thumbnail"),
            links: json::optional_objects(json::get(data, "links"))?
                .into_iter()
                .map(LeafletLink::from_object)
                .collect::<Result<_>>()?,
        })
    }
}

/// A link on a folder page.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct LeafletLink {
    /// Display type.
    pub display_type: Option<String>,
    /// Link title.
    pub title: Option<String>,
    /// Link URL.
    pub url: Option<String>,
    /// The linked product id as a string.
    pub product_id: Option<String>,
}

impl LeafletLink {
    fn from_object(data: &Object) -> Result<Self> {
        let product_id = match json::get(data, "productDetails") {
            None => None,
            Some(details) => json::get(json::object(details)?, "productId").cloned(),
        };
        let product_id = match product_id {
            Some(Value::Number(number)) if number.is_i64() || number.is_u64() => {
                Some(number.to_string())
            }
            other => json::optional_string(other.as_ref()),
        };

        Ok(Self {
            display_type: json::optional_string(json::get(data, "displayType")),
            title: json::optional_string(json::get(data, "title")),
            url: json::optional_string(json::get(data, "url")),
            product_id,
        })
    }
}

/// A non-food product linked from a folder.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct LeafletProduct {
    /// The key of the product in the folder.
    pub id: String,
    /// The product id.
    pub product_id: String,
    /// Product title, verbatim.
    pub title: String,
    /// Brand.
    pub brand: Option<String>,
    /// Price in cents.
    pub price_cents: Option<i64>,
    /// Currency code, `EUR` when absent.
    pub currency: String,
    /// Absolute URL of the product page.
    pub url: Option<String>,
    /// Primary category.
    pub category: Option<String>,
    /// URL of the product image.
    pub image_url: Option<String>,
    /// Description with tags removed and entities decoded.
    pub description: Option<String>,
}

impl LeafletProduct {
    fn from_value(id: &str, product: &Value) -> Result<Self> {
        let data = json::object(product)?;
        let product_id = match json::get(data, "productId") {
            Some(Value::Number(number)) if number.is_i64() || number.is_u64() => number.to_string(),
            Some(Value::String(text)) if !text.is_empty() => text.clone(),
            _ => return Err(Error::malformed()),
        };

        Ok(Self {
            id: id.to_owned(),
            product_id,
            title: json::string(json::get(data, "title"))?.to_owned(),
            brand: json::optional_string(json::get(data, "brand")),
            price_cents: text::cents(json::get(data, "price")),
            currency: json::optional_string(json::get(data, "currencyText"))
                .unwrap_or_else(|| "EUR".to_owned()),
            url: text::absolute_url(json::get(data, "canonicalUrl")),
            category: json::optional_string(json::get(data, "categoryPrimary")),
            image_url: json::optional_string(json::get(data, "image")),
            description: text::clean(
                json::optional_string(json::get(data, "description")).as_deref(),
            ),
        })
    }
}

/// A folder related to another folder.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct RelatedLeaflet {
    /// Upstream identifier.
    pub id: Option<String>,
    /// Slug, usable with [`Leaflets::get`](crate::resources::Leaflets::get).
    pub slug: String,
    /// Internal name.
    pub name: Option<String>,
    /// Title.
    pub title: Option<String>,
    /// Absolute URL of the online folder.
    pub url: Option<String>,
    /// URL of the PDF version.
    pub pdf_url: Option<String>,
    /// Start of the folder.
    pub start_date: Option<String>,
    /// End of the folder.
    pub end_date: Option<String>,
}

impl RelatedLeaflet {
    fn from_object(data: &Object) -> Result<Self> {
        let string = |key: &str| json::optional_string(json::get(data, key));

        Ok(Self {
            id: string("id"),
            slug: json::string(json::get(data, "slug"))?.to_owned(),
            name: string("name"),
            title: string("title"),
            url: string("url"),
            pdf_url: string("pdfUrl"),
            start_date: string("startDate"),
            end_date: string("endDate"),
        })
    }
}
