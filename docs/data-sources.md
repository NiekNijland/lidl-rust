---
title: Data sources
weight: 4
---

The client reads four public sources. None of them is a documented API, so any of them can change.

| Source | Host | Used for |
|---|---|---|
| Folder service | `endpoints.leaflets.schwarz` | `leaflets()` |
| Stores gateway | `live.api.schwarz` | `stores().near`, `by_postal_code`, `get` |
| Website pages | `www.lidl.nl` | `stores().page`, `catalogue()`, `offers()`, store key discovery |
| Geocoder | `api.pdok.nl` | `stores().by_postal_code` (open Dutch government service) |

## The catalogue is partial

Lidl's catalogue pages only list the first batch of products of a category, between 4 and 75 items, and only the products in the assortment of the week. Paging, search and sorting parameters are disallowed by `robots.txt`, so the client does not send them and cannot offer them. Consequences:

- `catalogue().category()` is a sample of a category, not the whole assortment.
- `offers().current()` is "offers visible in the catalogue". For the complete list of the week's offers, read the folder: `leaflets().current()` carries the alt text and key words of every page.
- Some categories hold very few items (for example drinks and coffee).

## Store key discovery

The stores gateway needs an `x-apikey` header. Lidl's own store search page ships that key in a public script, so the client does what the page does:

1. A supplied key (`Config::with_stores_api_key`) is used as is. A 401 then fails with `authentication` ("Lidl rejected the supplied store API key.").
2. Otherwise, once per client, it reads `/s/nl-NL/winkel/`, finds the version in `storesearch-frontend/<version>/`, reads that version's `entry/index.js` and takes the 32 character value that follows `x-apikey`. Nothing found: `key_unavailable` ("The Lidl store API key could not be found. Supply stores_api_key.").
3. The key is kept in memory only. A 401 with `FailedToResolveAPIKey` forgets it, discovers it again once and retries once; a second rejection is `key_unavailable` ("The Lidl store API key was rejected after rediscovery. Supply stores_api_key."). Concurrent calls share one discovery.

The key is not a credential of yours and not a secret of Lidl's visitors, but the crate still treats it as one: it is never logged, shown by `Debug`, put in errors or written to disk.

## robots.txt by construction

Every page path is checked against a fixed pattern before a request is made (categories `/h/<slug>/h<id>`, products `/p/<slug>/p<id>`, store pages `/s/nl-NL/winkel/<city>/<street>/`). Query strings, `/user-api/`, search and other disallowed areas cannot be requested at all. Redirects of pages are followed at most twice and only to a path on the same origin that matches the same pattern.

## Not possible

- Lidl Plus: coupons and digital receipts sit behind a login with two-factor authentication and bot protection. Not supported, not probed.
- Search of the catalogue: disallowed and not offered.
- Nutrition, ingredients and allergens: not part of the public pages the client reads.
- Complete assortment, stock levels and prices per store.
- Any write or account feature.

## Quirks worth knowing

- Descriptions (folder products, product pages) and page titles can contain HTML entities (`&reg;`, `&trade;`, `&ndash;`) and markup; they are cleaned (tags removed, entities decoded, whitespace collapsed). Other text such as alt text and key words is passed through verbatim, including oddities like `&Amp` in key words.
- A Lidl Plus price can be an integer in the JSON, and a tile can carry up to three price regions; the validity window comes from the lowest numeric region.
- A folder slug for a week from 1 to 9 is tried with a padded week first (`hah-wk01-2027`), then unpadded (`hah-wk1-2027`). Which form Lidl uses could not be confirmed in December (unverified).
