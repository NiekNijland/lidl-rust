---
title: Usage
weight: 3
---

All methods are read-only and anonymous. Invalid input fails with `invalid_argument` before any request is made. The examples assume `let lidl = Lidl::new()?;` inside an async function.

## Folder (leaflets)

```rust,no_run
# async fn run(lidl: lidl::Lidl) -> Result<(), lidl::Error> {
let folder = lidl.leaflets().current().await?;                       // the main folder of this ISO week (Europe/Amsterdam)
let folder = lidl.leaflets().current_for_date("2026-12-24").await?;  // the week of a date
let special = lidl.leaflets().get("special-deluxe-kerst-2026").await?;

println!("{}", folder.slug);                    // hah-wk50-2026
println!("{:?}", folder.title);                 // Some("07/12 - 13/12")
println!("{:?}", folder.pages[0].alt_text);     // complete textual description of the page
println!("{:?}", folder.pages[0].key_words);
println!("{}", folder.products.len());          // linked non-food products (LeafletProduct), in upstream order
println!("{}", folder.related.len());           // related folders (RelatedLeaflet)
# Ok(())
# }
```

`current_at(time::OffsetDateTime)` converts a moment to the calendar date in Europe/Amsterdam first. The week slug is `hah-wk<WW>-<YYYY>` (ISO week and ISO year). A week without a published folder is `not_found` ("No folder is published for this week."). Slugs match `^[a-z0-9][a-z0-9-]{2,79}$`.

## Stores

```rust,no_run
use lidl::StoreSearch;

# async fn run(lidl: lidl::Lidl) -> Result<(), lidl::Error> {
let search = StoreSearch::new().with_radius_km(5).with_limit(10);
let stores = lidl.stores().near(52.3676, 4.9041, &search).await?;
let stores = lidl.stores().by_postal_code("1012 JS", &StoreSearch::new()).await?;
let store = lidl.stores().get("NL00135").await?;
let page = lidl.stores().page("/s/nl-NL/winkel/amsterdam/hemonylaan-25a/").await?;

println!("{}", store.name);                    // Amsterdam
println!("{:?}", store.distance_km);           // set for searches, None for get()
println!("{:?}", store.opening_days[0].ranges); // the next days with their time ranges and reason
println!("{:?}", store.regular_hours);         // monday...sunday, or None
println!("{:?}", store.services);              // ["shopNGo", "lidlPlus", "bake"]
println!("{:?}", page.opening_hours);
# Ok(())
# }
```

Bounds: latitude -90 to 90, longitude -180 to 180, radius 1-50 km, limit 1-250, postal code `^[1-9][0-9]{3} ?[A-Za-z]{2}$`, store object number `^NL[0-9]{5}$`. An unknown store or postal code is `not_found`. Searches and `get()` need the store API key ([Data sources](data-sources.md)); `page()` does not.

## Catalogue

```rust,no_run
# async fn run(lidl: lidl::Lidl) -> Result<(), lidl::Error> {
let page = lidl.catalogue().category("/h/groenten-fruit/h10071012").await?;

for item in &page.items {
    let plus = item.lidl_plus.as_ref().map(|plus| plus.price_cents);
    println!("{} {} {:?}", item.title, item.price_cents, plus);
}

let product = lidl.catalogue().product("/p/avocado-ready-to-eat/p11150915").await?;
println!("{:?}", product.price_cents);
# Ok(())
# }
```

Paths can also be given as full `https://www.lidl.nl/...` URLs. Category paths match `/h/<slug>/h<id>` and product paths `/p/<slug>/p<id>`. Lidl redirects a category with an outdated slug to the current one and answers 404 for an unknown id; the client follows the redirect.

A category page holds only the first batch of tiles (4 to 75 items). Items are de-duplicated by product id, the first tile wins. `in_store_only` is false for tiles that can also be ordered online. A tile without a numeric product id, title or price means the page layout changed (`invalid_response`).

## Offers

```rust,no_run
# async fn run(lidl: lidl::Lidl) -> Result<(), lidl::Error> {
let offers = lidl.offers().current_default().await?;                           // the 14 default food categories
let offers = lidl.offers().current(&["/h/groenten-fruit/h10071012"]).await?;  // 1 to 20 distinct category paths

for offer in &offers {
    println!("{} {} {} (was {:?})", offer.kind.as_str(), offer.title, offer.price_cents, offer.previous_price_cents);
}
# Ok(())
# }
```

The categories are fetched one after another, with the request spacing in between. An offer is a Lidl Plus price (`kind` `lidl_plus`, wins over a markdown) or a markdown (`markdown`: a previous price above the current one). The first category wins duplicates. If one category fails the whole call fails.

## JSON

Every result value implements `serde::Serialize`; `lidl::to_canonical_json(&value)` gives the byte-exact form used by `golden/`.
