//! Small, script-free extraction helpers over server-rendered HTML.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::json::Object;
use crate::text::{self, decode_entities, regex};

static JSON_LD: LazyLock<Regex> = LazyLock::new(|| {
    regex("(?is)<script\\b[^>]*\\btype\\s*=\\s*[\"']application/ld\\+json[\"'][^>]*>(.*?)</script>")
});
static GRID_DATA: LazyLock<Regex> = LazyLock::new(|| regex("data-grid-data=\"([^\"]*)\""));
static H1: LazyLock<Regex> = LazyLock::new(|| regex("(?is)<h1\\b[^>]*>(.*?)</h1>"));
static TITLE: LazyLock<Regex> = LazyLock::new(|| regex("(?is)<title\\b[^>]*>(.*?)</title>"));

/// The decoded objects of every `application/ld+json` script, in document order. Scripts that
/// do not parse to an object are skipped.
pub(crate) fn json_ld(html: &str) -> Vec<Object> {
    JSON_LD
        .captures_iter(html)
        .filter_map(|captures| captures.get(1))
        .filter_map(
            |script| match serde_json::from_str::<Value>(script.as_str()) {
                Ok(Value::Object(object)) => Some(object),
                _ => None,
            },
        )
        .collect()
}

/// The first JSON-LD object with the given `@type`.
pub(crate) fn first_json_ld_of_type(html: &str, kind: &str) -> Option<Object> {
    json_ld(html)
        .into_iter()
        .find(|object| object.get("@type").and_then(Value::as_str) == Some(kind))
}

/// The entity-decoded values of every `data-grid-data` attribute, in document order.
pub(crate) fn grid_data(html: &str) -> Vec<String> {
    GRID_DATA
        .captures_iter(html)
        .filter_map(|captures| captures.get(1))
        .map(|value| decode_entities(value.as_str()))
        .collect()
}

/// The cleaned first `<h1>`, else the cleaned `<title>`.
pub(crate) fn title(html: &str) -> Option<String> {
    [&H1, &TITLE].into_iter().find_map(|pattern| {
        let inner = pattern
            .captures(html)
            .and_then(|captures| captures.get(1))?;

        text::clean(Some(inner.as_str()))
    })
}

#[cfg(test)]
mod tests {
    use super::{first_json_ld_of_type, grid_data, json_ld, title};

    #[test]
    fn it_returns_json_ld_objects_in_document_order_and_skips_junk() {
        let html = r#"
            <script type="application/ld+json">{"@type": "A", "n": 1}</script>
            <script type='application/ld+json'>not json</script>
            <script type="application/ld+json">[1, 2]</script>
            <script type="application/ld+json">"text"</script>
            <script>{"@type": "NoType"}</script>
            <SCRIPT data-x="y" TYPE = "application/ld+json" >{"@type": "B"}</SCRIPT>
            <script type="application/ld+json">{"@type": "C"}"#;

        let types: Vec<_> = json_ld(html)
            .iter()
            .map(|o| {
                o.get("@type")
                    .and_then(serde_json::Value::as_str)
                    .unwrap()
                    .to_owned()
            })
            .collect();

        assert_eq!(types, ["A", "B"]);
        assert_eq!(first_json_ld_of_type(html, "B").unwrap().len(), 1);
        assert!(first_json_ld_of_type(html, "C").is_none());
        assert!(first_json_ld_of_type(html, "Missing").is_none());
    }

    #[test]
    fn it_decodes_grid_data_in_document_order() {
        let html = r#"<div data-grid-data="{&quot;a&quot;:1,&quot;t&quot;:&quot;x &amp; y&quot;}"></div>
            <div data-grid-data=""></div><div data-grid-data="{}"></div><div data-other="x"></div>"#;

        assert_eq!(grid_data(html), [r#"{"a":1,"t":"x & y"}"#, "", "{}"]);
        assert_eq!(grid_data("<div></div>"), Vec::<String>::new());
    }

    #[test]
    fn it_prefers_the_first_h1_and_falls_back_to_the_title() {
        assert_eq!(
            title(
                "<title>T</title><h1 class=\"a\">  Groenten &amp; <b>fruit</b> </h1><h1>Second</h1>"
            )
            .as_deref(),
            Some("Groenten & fruit")
        );
        assert_eq!(
            title("<TITLE>Only title</TITLE>").as_deref(),
            Some("Only title")
        );
        assert_eq!(
            title("<h1> </h1><title>Fallback</title>").as_deref(),
            Some("Fallback")
        );
        assert_eq!(title("<h1><span></span></h1>"), None);
        assert_eq!(title("<h10>x</h10>"), None);
        assert_eq!(title("<p>nothing</p>"), None);
    }
}
