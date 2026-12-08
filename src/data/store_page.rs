use serde::Serialize;
use serde_json::{Number, Value};

use crate::error::{Error, Result};
use crate::html;
use crate::json::{self, Object};
use crate::text::CANONICAL_ORIGIN;

/// Details of a store page, read from its JSON-LD. Needs no store API key.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct StorePage {
    /// Absolute URL of the page.
    pub url: String,
    /// Store name.
    pub name: Option<String>,
    /// Street and house number.
    pub street: Option<String>,
    /// City.
    pub city: Option<String>,
    /// Region.
    pub region: Option<String>,
    /// Postal code.
    pub postal_code: Option<String>,
    /// Latitude as the page wrote it.
    pub latitude: Option<Number>,
    /// Longitude as the page wrote it.
    pub longitude: Option<Number>,
    /// Names of the offered services, in page order.
    pub services: Vec<String>,
    /// Regular opening hours.
    pub opening_hours: Vec<StorePageHours>,
}

/// Opening hours of one or more weekdays on a store page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct StorePageHours {
    /// Weekday names as the page wrote them.
    pub days: Vec<String>,
    /// Opening time.
    pub opens: Option<String>,
    /// Closing time.
    pub closes: Option<String>,
}

impl StorePage {
    pub(crate) fn from_html(path: &str, page: &str) -> Result<Self> {
        let store =
            html::first_json_ld_of_type(page, "GroceryStore").ok_or_else(Error::layout_changed)?;
        let address = json::section(json::get(&store, "address"))?;
        let geo = json::section(json::get(&store, "geo"))?;
        let string = |object: &Object, key: &str| json::optional_string(json::get(object, key));

        Ok(Self {
            url: format!("{CANONICAL_ORIGIN}{path}"),
            name: string(&store, "name"),
            street: string(address, "streetAddress"),
            city: string(address, "addressLocality"),
            region: string(address, "addressRegion"),
            postal_code: string(address, "postalCode"),
            latitude: json::optional_number(json::get(geo, "latitude")),
            longitude: json::optional_number(json::get(geo, "longitude")),
            services: services(json::get(&store, "hasOfferCatalog"))?,
            opening_hours: opening_hours(json::get(&store, "openingHoursSpecification"))?,
        })
    }
}

/// An object as a one element list, a list of objects as it is, absent as an empty list.
fn list_of(value: Option<&Value>) -> Result<Vec<&Object>> {
    match value {
        None => Ok(Vec::new()),
        Some(Value::Object(object)) => Ok(vec![object]),
        Some(other) => json::objects(other),
    }
}

fn services(catalogs: Option<&Value>) -> Result<Vec<String>> {
    let mut services = Vec::new();

    for catalog in list_of(catalogs)? {
        for offer in list_of(json::get(catalog, "itemListElement"))? {
            let offered = json::section(json::get(offer, "itemOffered"))?;
            if let Some(name) = json::optional_string(json::get(offered, "name")) {
                services.push(name);
            }
        }
    }

    Ok(services)
}

fn opening_hours(specifications: Option<&Value>) -> Result<Vec<StorePageHours>> {
    let mut hours = Vec::new();

    for specification in list_of(specifications)? {
        let days = match json::get(specification, "dayOfWeek") {
            None => Vec::new(),
            Some(Value::String(day)) => vec![day.clone()],
            Some(Value::Array(days)) => days
                .iter()
                .filter_map(|day| json::optional_string(Some(day)))
                .collect(),
            Some(_) => return Err(Error::malformed()),
        };

        hours.push(StorePageHours {
            days,
            opens: json::optional_string(json::get(specification, "opens")),
            closes: json::optional_string(json::get(specification, "closes")),
        });
    }

    Ok(hours)
}
