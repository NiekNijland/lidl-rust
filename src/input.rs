//! Validation of caller input. Every failure is an error with reason `invalid_argument`, raised
//! before any I/O.
//!
//! The path patterns are the URL guard: only these shapes can ever be requested from
//! `www.lidl.nl`, which keeps search, paging, sorting and `id=` style URLs (disallowed by
//! `robots.txt`) out of reach.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::error::{Error, Result};
use crate::text::{CANONICAL_ORIGIN, regex};

pub(crate) static CATEGORY_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| regex("^/h/[a-z0-9-]{1,100}/h[0-9]{5,10}$"));
pub(crate) static PRODUCT_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| regex("^/p/[a-z0-9-]{1,150}/p[0-9]{6,12}$"));
pub(crate) static STORE_PAGE_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| regex("^/s/nl-NL/winkel/[a-z0-9-]{1,80}/[a-z0-9-]{1,80}/?$"));
pub(crate) static STORE_INDEX_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| regex("^/s/nl-NL/winkel/$"));
pub(crate) static STORE_SCRIPT_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| regex("^/s/storesearch-frontend/[0-9]+_[0-9]+_[0-9]+/entry/index\\.js$"));

/// The path of the store finder page, which carries the version of the store search script.
pub(crate) const STORE_INDEX_PATH: &str = "/s/nl-NL/winkel/";

static OBJECT_NUMBER: LazyLock<Regex> = LazyLock::new(|| regex("^NL[0-9]{5}$"));
static SLUG: LazyLock<Regex> = LazyLock::new(|| regex("^[a-z0-9][a-z0-9-]{2,79}$"));
static POSTAL_CODE: LazyLock<Regex> = LazyLock::new(|| regex("^[1-9][0-9]{3} ?[A-Za-z]{2}$"));

pub(crate) fn latitude(value: f64) -> Result<f64> {
    if !value.is_finite() || !(-90.0..=90.0).contains(&value) {
        return Err(Error::invalid_argument(
            "The latitude must be between -90 and 90.",
        ));
    }

    Ok(value)
}

pub(crate) fn longitude(value: f64) -> Result<f64> {
    if !value.is_finite() || !(-180.0..=180.0).contains(&value) {
        return Err(Error::invalid_argument(
            "The longitude must be between -180 and 180.",
        ));
    }

    Ok(value)
}

pub(crate) fn radius_km(value: u32) -> Result<u32> {
    range(value, 1, 50, "The radius")
}

pub(crate) fn limit(value: u32) -> Result<u32> {
    range(value, 1, 250, "The limit")
}

pub(crate) fn object_number(value: &str) -> Result<&str> {
    if !OBJECT_NUMBER.is_match(value) {
        return Err(Error::invalid_argument(
            "The store object number must look like NL00135.",
        ));
    }

    Ok(value)
}

pub(crate) fn slug(value: &str) -> Result<&str> {
    if !SLUG.is_match(value) {
        return Err(Error::invalid_argument(
            "The folder slug must be 3 to 80 lower-case letters, digits or hyphens.",
        ));
    }

    Ok(value)
}

/// Normalises a Dutch postal code to `1012JS` (no space, upper case).
pub(crate) fn postal_code(value: &str) -> Result<String> {
    if !POSTAL_CODE.is_match(value) {
        return Err(Error::invalid_argument(
            "Supply a Dutch postal code such as 1012 JS.",
        ));
    }

    Ok(value.replace(' ', "").to_ascii_uppercase())
}

pub(crate) fn category_path(value: &str) -> Result<String> {
    path(
        value,
        &CATEGORY_PATTERN,
        "Supply a category path such as /h/groenten-fruit/h10071012.",
    )
}

pub(crate) fn product_path(value: &str) -> Result<String> {
    path(
        value,
        &PRODUCT_PATTERN,
        "Supply a product path such as /p/avocado-ready-to-eat/p11150915.",
    )
}

pub(crate) fn store_page_path(value: &str) -> Result<String> {
    path(
        value,
        &STORE_PAGE_PATTERN,
        "Supply a store page path such as /s/nl-NL/winkel/amsterdam/hemonylaan-25a/.",
    )
}

/// A distinct list of 1 to 20 valid category paths (full `lidl.nl` URLs are normalised to
/// their path).
pub(crate) fn category_paths<S: AsRef<str>>(categories: &[S]) -> Result<Vec<String>> {
    if categories.is_empty() || categories.len() > 20 {
        return Err(Error::invalid_argument("Supply 1 to 20 category paths."));
    }

    let paths = categories
        .iter()
        .map(|category| category_path(category.as_ref()))
        .collect::<Result<Vec<_>>>()?;
    let distinct: BTreeSet<&String> = paths.iter().collect();
    if distinct.len() != paths.len() {
        return Err(Error::invalid_argument("Category paths must be distinct."));
    }

    Ok(paths)
}

fn range(value: u32, min: u32, max: u32, what: &str) -> Result<u32> {
    if !(min..=max).contains(&value) {
        return Err(Error::invalid_argument(format!(
            "{what} must be between {min} and {max}."
        )));
    }

    Ok(value)
}

fn path(value: &str, pattern: &Regex, message: &str) -> Result<String> {
    let value = value
        .strip_prefix(CANONICAL_ORIGIN)
        .filter(|rest| rest.starts_with('/'))
        .unwrap_or(value);

    if !pattern.is_match(value) {
        return Err(Error::invalid_argument(message));
    }

    Ok(value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::{
        category_path, category_paths, latitude, limit, longitude, object_number, postal_code,
        product_path, radius_km, slug, store_page_path,
    };
    use crate::error::Reason;

    fn invalid<T: std::fmt::Debug>(result: crate::error::Result<T>) -> String {
        let error = result.unwrap_err();
        assert_eq!(error.reason(), Reason::InvalidArgument);

        error.message().to_owned()
    }

    #[test]
    fn it_rejects_hostile_category_paths() {
        for path in [
            "",
            "/h/groenten-fruit/h10071012?page=2",
            "/h/groenten-fruit/h10071012#x",
            "/h/groenten-fruit/h10071012/",
            "/h/groenten-fruit/h1007",
            "/h/groenten-fruit/h100710123456",
            "/h/Groenten/h10071012",
            "/h/groenten_fruit/h10071012",
            "h/groenten-fruit/h10071012",
            "//www.lidl.nl/h/groenten-fruit/h10071012",
            "/h/groenten-fruit/h10071012\n",
            "/h/../h10071012",
            "http://www.lidl.nl/h/groenten-fruit/h10071012",
            "https://www.lidl.nl:443/h/groenten-fruit/h10071012",
            "https://user@www.lidl.nl/h/groenten-fruit/h10071012",
            "https://evil.example/h/groenten-fruit/h10071012",
            "https://www.lidl.nl.evil.example/h/groenten-fruit/h10071012",
            "https://www.lidl.nl/h/groenten-fruit/h10071012?q=a",
            "/zoeken?query=melk",
            "/p/avocado/p11150915",
            "/user-api/x",
        ] {
            assert_eq!(
                invalid(category_path(path)),
                "Supply a category path such as /h/groenten-fruit/h10071012.",
                "{path:?}"
            );
        }
    }

    #[test]
    fn it_normalises_full_urls_to_the_path() {
        assert_eq!(
            category_path("https://www.lidl.nl/h/groenten-fruit/h10071012").unwrap(),
            "/h/groenten-fruit/h10071012"
        );
        assert_eq!(category_path("/h/a/h12345").unwrap(), "/h/a/h12345");
        assert_eq!(
            product_path("https://www.lidl.nl/p/avocado-ready-to-eat/p11150915").unwrap(),
            "/p/avocado-ready-to-eat/p11150915"
        );
        assert_eq!(
            store_page_path("https://www.lidl.nl/s/nl-NL/winkel/amsterdam/hemonylaan-25a/")
                .unwrap(),
            "/s/nl-NL/winkel/amsterdam/hemonylaan-25a/"
        );
    }

    #[test]
    fn it_guards_product_and_store_page_paths() {
        for path in [
            "/p/avocado/p11150",
            "/p/avocado/p11150915?x=1",
            "/p/avocado/p11150915/",
            "/h/groenten-fruit/h10071012",
            "https://www.lidl.nl/p/avocado/p11150915#x",
        ] {
            assert_eq!(
                invalid(product_path(path)),
                "Supply a product path such as /p/avocado-ready-to-eat/p11150915.",
                "{path:?}"
            );
        }
        for path in [
            "/s/nl-NL/winkel/amsterdam",
            "/s/nl-NL/winkel/amsterdam/hemonylaan-25a/extra",
            "/s/nl-NL/winkel/Amsterdam/hemonylaan-25a/",
            "/s/nl-NL/winkel/amsterdam/hemonylaan-25a/?x=1",
            "/s/storesearch-frontend/1_2_3/entry/index.js",
            "/s/nl-NL/winkel/",
        ] {
            assert_eq!(
                invalid(store_page_path(path)),
                "Supply a store page path such as /s/nl-NL/winkel/amsterdam/hemonylaan-25a/.",
                "{path:?}"
            );
        }
        assert!(store_page_path("/s/nl-NL/winkel/amsterdam/hemonylaan-25a").is_ok());
    }

    #[test]
    fn it_checks_coordinates_radius_and_limit() {
        assert!(latitude(-90.0).is_ok() && latitude(90.0).is_ok());
        assert!(longitude(-180.0).is_ok() && longitude(180.0).is_ok());
        for value in [90.000_001, -90.000_001, f64::NAN, f64::INFINITY] {
            assert_eq!(
                invalid(latitude(value)),
                "The latitude must be between -90 and 90."
            );
        }
        for value in [180.000_001, -180.1, f64::NAN, f64::NEG_INFINITY] {
            assert_eq!(
                invalid(longitude(value)),
                "The longitude must be between -180 and 180."
            );
        }
        assert!(radius_km(1).is_ok() && radius_km(50).is_ok());
        assert_eq!(
            invalid(radius_km(0)),
            "The radius must be between 1 and 50."
        );
        assert_eq!(
            invalid(radius_km(51)),
            "The radius must be between 1 and 50."
        );
        assert!(limit(1).is_ok() && limit(250).is_ok());
        assert_eq!(invalid(limit(0)), "The limit must be between 1 and 250.");
        assert_eq!(invalid(limit(251)), "The limit must be between 1 and 250.");
    }

    #[test]
    fn it_checks_object_numbers_and_slugs() {
        assert_eq!(object_number("NL00135").unwrap(), "NL00135");
        for value in ["nl00135", "NL0013", "NL001355", "NL00135 ", "DE00135", ""] {
            assert_eq!(
                invalid(object_number(value)),
                "The store object number must look like NL00135."
            );
        }
        for value in ["hah-wk50-2026", "abc", "0ab", &"a".repeat(80)] {
            assert!(slug(value).is_ok(), "{value}");
        }
        for value in [
            "ab",
            "-abc",
            "Hah-wk",
            "hah_wk",
            "hah wk",
            "hah/wk",
            &"a".repeat(81),
            "",
        ] {
            assert_eq!(
                invalid(slug(value)),
                "The folder slug must be 3 to 80 lower-case letters, digits or hyphens.",
                "{value:?}"
            );
        }
    }

    #[test]
    fn it_normalises_postal_codes() {
        for value in ["1012JS", "1012 JS", "1012js", "1012 js"] {
            assert_eq!(postal_code(value).unwrap(), "1012JS");
        }
        for value in [
            "0123AB", "101 2JS", "1012  JS", "1012J", "1012JSX", "1012 J5", " 1012JS", "",
        ] {
            assert_eq!(
                invalid(postal_code(value)),
                "Supply a Dutch postal code such as 1012 JS."
            );
        }
    }

    #[test]
    fn it_checks_category_lists() {
        assert_eq!(
            category_paths(&["/h/a/h12345", "https://www.lidl.nl/h/b/h23456"]).unwrap(),
            ["/h/a/h12345", "/h/b/h23456"]
        );
        let none: [&str; 0] = [];
        assert_eq!(
            invalid(category_paths(&none)),
            "Supply 1 to 20 category paths."
        );
        let many: Vec<String> = (10_000..10_021).map(|id| format!("/h/a/h{id}")).collect();
        assert_eq!(
            invalid(category_paths(&many)),
            "Supply 1 to 20 category paths."
        );
        assert_eq!(category_paths(&many[..20]).unwrap().len(), 20);
        assert_eq!(
            invalid(category_paths(&[
                "/h/a/h12345",
                "https://www.lidl.nl/h/a/h12345"
            ])),
            "Category paths must be distinct."
        );
        assert_eq!(
            invalid(category_paths(&["/h/a/h12345", "/zoeken"])),
            "Supply a category path such as /h/groenten-fruit/h10071012."
        );
    }
}
