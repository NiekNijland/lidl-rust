use std::fmt::Write;

use serde_json::{Map, Value, json};

/// Builds the `flyer` object of a folder service answer.
#[derive(Debug, Clone, Copy)]
pub struct LeafletFactory;

impl LeafletFactory {
    /// A flyer with the given id, title, pages and products (a JSON object keyed by product
    /// key; use `json!({})` for none).
    #[must_use]
    pub fn flyer(id: &str, title: &str, pages: &[Value], products: &Value) -> Value {
        json!({
            "id": id,
            "name": "Folder - Week 50",
            "title": title,
            "locale": "nl-NL",
            "isActive": true,
            "status": "current",
            "startDate": "2026-12-03",
            "endDate": "2026-12-13",
            "offerStartDate": "2026-12-07",
            "offerEndDate": "2026-12-13",
            "flyerUrlAbsolute": "https://www.lidl.nl/l/folders/hah-wk50-2026/ar/0",
            "pages": pages,
            "products": products,
            "relatedFlyers": [],
        })
    }

    /// A flyer for the week 50 folder without pages and products.
    #[must_use]
    pub fn default_flyer() -> Value {
        Self::flyer(
            "01a22ca1-5c4c-7877-ac31-70751c493070",
            "07/12 - 13/12",
            &[],
            &json!({}),
        )
    }
}

/// Builds the small HTML documents the client reads: category pages, product pages and store
/// pages.
#[derive(Debug, Clone, Copy)]
pub struct PageFactory;

impl PageFactory {
    /// A category page with one `data-grid-data` tile per entry (see [`TileFactory`]).
    #[must_use]
    pub fn category(title: &str, tiles: &[Value]) -> String {
        let items = tiles.iter().fold(String::new(), |mut items, tile| {
            let _ = write!(
                items,
                "<li><div data-grid-data=\"{}\"></div></li>",
                html_escape::encode_double_quoted_attribute(&tile.to_string())
            );
            items
        });
        let escaped = html_escape::encode_text(title);

        format!(
            "<!DOCTYPE html><html><head><title>{escaped}</title></head><body><h1>{escaped}</h1>\
             <ol>{items}</ol></body></html>"
        )
    }

    /// A page carrying one JSON-LD script.
    #[must_use]
    pub fn with_json_ld(json_ld: &Value, title: &str) -> String {
        format!(
            "<!DOCTYPE html><html><head><title>{}</title>\
             <script type=\"application/ld+json\">{json_ld}</script></head><body></body></html>",
            html_escape::encode_text(title)
        )
    }

    /// A product page with a schema.org `Product`.
    #[must_use]
    pub fn product(sku: i64, name: &str, price: f64, availability: &str) -> String {
        Self::with_json_ld(
            &json!({
                "@type": "Product",
                "sku": sku.to_string(),
                "name": name,
                "image": [format!("https://www.lidl.nl/assets/gcp{sku}.png")],
                "offers": [{
                    "@type": "Offer",
                    "price": price,
                    "priceCurrency": "EUR",
                    "availability": availability,
                }],
            }),
            &format!("{name} | Lidl"),
        )
    }

    /// A store page with a schema.org `GroceryStore`.
    #[must_use]
    pub fn store(name: &str) -> String {
        Self::with_json_ld(
            &json!({
                "@type": "GroceryStore",
                "name": name,
                "address": {
                    "streetAddress": "Hemonylaan 25A",
                    "addressLocality": "Amsterdam",
                    "addressRegion": "Provincie Noord-Holland",
                    "postalCode": "1074 BJ",
                },
                "geo": {"latitude": 52.35791, "longitude": 4.90147},
                "openingHoursSpecification": [
                    {"dayOfWeek": ["Monday", "Tuesday"], "opens": "08:00", "closes": "22:00"},
                ],
            }),
            name,
        )
    }
}

/// Builds raw store API items.
#[derive(Debug, Clone, Copy)]
pub struct StoreFactory;

impl StoreFactory {
    /// A store item with the given object number, name, coordinates and distance.
    #[must_use]
    pub fn item(
        object_number: &str,
        name: &str,
        latitude: f64,
        longitude: f64,
        distance: Option<f64>,
    ) -> Value {
        json!({
            "objectNumber": object_number,
            "objectType": "STORE",
            "storeName": name,
            "distance": distance,
            "address": {
                "streetName": "Hemonylaan",
                "streetNumber": "25A",
                "city": name,
                "zip": "1074 BJ",
                "state": "Noord-Holland",
                "longitude": longitude,
                "latitude": latitude,
            },
            "status": {"name": "open", "from": null, "to": null},
            "openingHours": {"timeZone": "Europe/Amsterdam", "items": [{
                "date": "2026-12-08",
                "timeRanges": [{"from": "2026-12-08T08:00:00", "to": "2026-12-08T22:00:00"}],
                "reason": "REGULAR",
            }]},
            "generalOpeningHours": {
                "timezone": "Europe/Amsterdam",
                "regular": {"monday": [{"from": "08:00", "to": "22:00"}]},
                "special": [],
            },
            "marketingData": {
                "offerRegion": 4,
                "offerRegionName": "4 - Almere",
                "infoIcons": [{"id": 10, "name": "lidlPlus", "category": "service"}],
            },
            "modifiedAt": "2026-12-06T03:12:51Z",
        })
    }
}

/// Builds raw catalogue tiles (the JSON of one `data-grid-data` attribute) in the shape
/// `lidl.nl` serves them.
///
/// ```
/// use lidl::testing::TileFactory;
///
/// let tile = TileFactory::new(11_150_915)
///     .title("Avocado ready to eat")
///     .price(1.99)
///     .lidl_plus_price(1.29)
///     .build();
///
/// assert_eq!(tile["productId"], 11_150_915);
/// ```
#[derive(Debug, Clone)]
pub struct TileFactory {
    id: i64,
    title: String,
    price: f64,
    lidl_plus_price: Option<f64>,
    old_price: Option<f64>,
    highlight: String,
    online: bool,
    overrides: Map<String, Value>,
}

impl TileFactory {
    /// Starts a tile for a product id: title `Avocado ready to eat`, price 1.99, no offer.
    #[must_use]
    pub fn new(id: i64) -> Self {
        Self {
            id,
            title: "Avocado ready to eat".to_owned(),
            price: 1.99,
            lidl_plus_price: None,
            old_price: None,
            highlight: "-35%".to_owned(),
            online: false,
            overrides: Map::new(),
        }
    }

    /// Sets the title.
    #[must_use]
    pub fn title<S: Into<String>>(mut self, title: S) -> Self {
        self.title = title.into();
        self
    }

    /// Sets the regular price in euros.
    #[must_use]
    pub const fn price(mut self, price: f64) -> Self {
        self.price = price;
        self
    }

    /// Adds a Lidl Plus entry with this price in euros.
    #[must_use]
    pub const fn lidl_plus_price(mut self, price: f64) -> Self {
        self.lidl_plus_price = Some(price);
        self
    }

    /// Adds a markdown: the previous price in euros and its percentage.
    #[must_use]
    pub const fn old_price(mut self, price: f64) -> Self {
        self.old_price = Some(price);
        self
    }

    /// Sets the highlight text of the Lidl Plus entry.
    #[must_use]
    pub fn highlight<S: Into<String>>(mut self, highlight: S) -> Self {
        self.highlight = highlight.into();
        self
    }

    /// Marks the tile as also available online.
    #[must_use]
    pub const fn online(mut self, online: bool) -> Self {
        self.online = online;
        self
    }

    /// Replaces a top-level tile key.
    #[must_use]
    pub fn with_field<S: Into<String>>(mut self, key: S, value: Value) -> Self {
        self.overrides.insert(key.into(), value);
        self
    }

    /// Builds the tile.
    #[must_use]
    pub fn build(self) -> Value {
        let id = self.id;
        let mut price = json!({
            "currencyCode": "EUR",
            "price": self.price,
            "packaging": {"text": "2 Stk."},
        });
        if let (Some(old), Some(map)) = (self.old_price, price.as_object_mut()) {
            map.insert("oldPrice".to_owned(), json!(old));
            map.insert(
                "discount".to_owned(),
                json!({
                    "deletedPrice": old,
                    "percentageDiscount": percentage(self.price, old),
                    "showPercentage": true,
                }),
            );
        }
        let (lidl_plus, regions) = match self.lidl_plus_price {
            Some(plus) => (
                json!([{
                    "price": {"price": plus, "packaging": {"text": "2 Stk."}},
                    "lidlPlusText": "met Lidl Plus",
                    "highlightText": self.highlight,
                }]),
                json!({"1": {"currentLidlPlusPrice": {"price": {
                    "price": plus,
                    "startDate": "2026-12-02T23:00Z",
                    "endDate": "2026-12-13T22:59:59Z",
                }}}}),
            ),
            None => (json!([]), json!([])),
        };

        let mut tile = json!({
            "productId": id,
            "erpNumber": id.to_string(),
            "fullTitle": self.title,
            "canonicalUrl": format!("/p/{}/p{id}", slug(&self.title)),
            "category": "Food",
            "online": self.online,
            "price": price,
            "lidlPlus": lidl_plus,
            "keyfacts": {
                "title": self.title,
                "wonCategoryPrimary":
                    "Werelden van nood/Eten en dichtbij voedsel/Groenten & fruit/Fruit",
            },
            "image": format!("https://www.lidl.nl/assets/gcp{id}.png"),
            "regionsPrices": regions,
        });
        if let Some(map) = tile.as_object_mut() {
            map.extend(self.overrides);
        }

        tile
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a rounded percentage is a small number"
)]
fn percentage(price: f64, old: f64) -> i64 {
    ((1.0 - price / old) * 100.0).round() as i64
}

fn slug(title: &str) -> String {
    let mut slug = String::new();
    for character in title.to_ascii_lowercase().chars() {
        if character.is_ascii_lowercase() || character.is_ascii_digit() {
            slug.push(character);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }

    slug.trim_matches('-').to_owned()
}
