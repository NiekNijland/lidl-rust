use indexmap::IndexMap;
use serde::Serialize;
use serde_json::Number;

use crate::error::Result;
use crate::json::{self, Object};

/// A Lidl store with opening hours, from the stores API.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Store {
    /// Object number such as `NL00135`.
    pub id: String,
    /// Store name.
    pub name: String,
    /// Object type, for example `STORE`.
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// Street name.
    pub street: Option<String>,
    /// House number.
    pub house_number: Option<String>,
    /// Postal code.
    pub postal_code: Option<String>,
    /// City.
    pub city: Option<String>,
    /// Province.
    pub state: Option<String>,
    /// Latitude as the upstream wrote it.
    pub latitude: Option<Number>,
    /// Longitude as the upstream wrote it.
    pub longitude: Option<Number>,
    /// Distance in kilometres. Set for searches, `None` for a single store lookup.
    pub distance_km: Option<Number>,
    /// Status such as `open` or `closed`.
    pub status: Option<String>,
    /// Time zone of the store.
    pub time_zone: Option<String>,
    /// The next days with their time ranges and reason, in upstream order.
    pub opening_days: Vec<OpeningDay>,
    /// Regular opening hours per lower-case weekday name in upstream order (`HH:MM` ranges).
    /// `None` when the upstream has none, an empty map when it is empty.
    pub regular_hours: Option<RegularHours>,
    /// Offer region number.
    pub offer_region: Option<i64>,
    /// Offer region name.
    pub offer_region_name: Option<String>,
    /// Names of the store's services, in upstream order.
    pub services: Vec<String>,
    /// Last modification, as the upstream wrote it.
    pub modified_at: Option<String>,
}

impl Store {
    pub(crate) fn from_item(item: &Object) -> Result<Self> {
        let address = json::section(json::get(item, "address"))?;
        let hours = json::section(json::get(item, "openingHours"))?;
        let marketing = json::section(json::get(item, "marketingData"))?;
        let general = json::section(json::get(item, "generalOpeningHours"))?;
        let status = json::section(json::get(item, "status"))?;

        let services = json::optional_objects(json::get(marketing, "infoIcons"))?
            .into_iter()
            .filter_map(|icon| json::optional_string(json::get(icon, "name")))
            .collect();
        let string = |object: &Object, key: &str| json::optional_string(json::get(object, key));

        Ok(Self {
            id: json::string(json::get(item, "objectNumber"))?.to_owned(),
            name: json::string(json::get(item, "storeName"))?.to_owned(),
            kind: string(item, "objectType"),
            street: string(address, "streetName"),
            house_number: string(address, "streetNumber"),
            postal_code: string(address, "zip"),
            city: string(address, "city"),
            state: string(address, "state"),
            latitude: json::optional_number(json::get(address, "latitude")),
            longitude: json::optional_number(json::get(address, "longitude")),
            distance_km: json::optional_number(json::get(item, "distance")),
            status: string(status, "name"),
            time_zone: string(hours, "timeZone"),
            opening_days: json::optional_objects(json::get(hours, "items"))?
                .into_iter()
                .map(OpeningDay::from_object)
                .collect::<Result<_>>()?,
            regular_hours: regular_hours(json::get(general, "regular"))?,
            offer_region: json::optional_integer(json::get(marketing, "offerRegion")),
            offer_region_name: string(marketing, "offerRegionName"),
            services,
            modified_at: string(item, "modifiedAt"),
        })
    }
}

fn regular_hours(regular: Option<&serde_json::Value>) -> Result<Option<RegularHours>> {
    let Some(regular) = regular else {
        return Ok(None);
    };
    let mut days = IndexMap::new();

    for (day, ranges) in json::object(regular)? {
        let ranges = json::objects(ranges)?
            .into_iter()
            .map(TimeRange::from_object)
            .collect::<Result<_>>()?;
        days.insert(day.clone(), ranges);
    }

    Ok(Some(days))
}

/// The regular opening hours: time ranges per weekday name, in the order of the upstream.
pub type RegularHours = IndexMap<String, Vec<TimeRange>>;

/// One day of opening hours.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct OpeningDay {
    /// The date, as the upstream wrote it.
    pub date: Option<String>,
    /// Why the day looks like this, for example `REGULAR`.
    pub reason: Option<String>,
    /// Time ranges as local timestamps without offset, as the upstream wrote them.
    pub ranges: Vec<TimeRange>,
}

impl OpeningDay {
    fn from_object(data: &Object) -> Result<Self> {
        Ok(Self {
            date: json::optional_string(json::get(data, "date")),
            reason: json::optional_string(json::get(data, "reason")),
            ranges: json::optional_objects(json::get(data, "timeRanges"))?
                .into_iter()
                .map(TimeRange::from_object)
                .collect::<Result<_>>()?,
        })
    }
}

/// A time range, verbatim from the upstream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct TimeRange {
    /// Start.
    pub from: String,
    /// End.
    pub to: String,
}

impl TimeRange {
    fn from_object(data: &Object) -> Result<Self> {
        Ok(Self {
            from: json::string(json::get(data, "from"))?.to_owned(),
            to: json::string(json::get(data, "to"))?.to_owned(),
        })
    }
}
