//! Text and number helpers shared by every mapper.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

/// The canonical origin of the Lidl website; page paths are resolved against it.
pub(crate) const CANONICAL_ORIGIN: &str = "https://www.lidl.nl";

/// Whitespace as defined for [`clean`]: the same set in every port.
const WHITESPACE: &str = "[\\x{0009}-\\x{000D}\\x{0020}\\x{0085}\\x{00A0}\\x{1680}\\x{2000}-\\x{200A}\\x{2028}\\x{2029}\\x{202F}\\x{205F}\\x{3000}]+";

/// Compiles a literal pattern. Every pattern of this crate is a literal that the tests compile.
#[expect(
    clippy::expect_used,
    reason = "patterns are literals, so compiling them cannot fail"
)]
pub(crate) fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("literal pattern is a valid regex")
}

static TAGS: LazyLock<Regex> = LazyLock::new(|| regex("<[^>]*>"));
static SPACES: LazyLock<Regex> = LazyLock::new(|| regex(WHITESPACE));
static PERCENT: LazyLock<Regex> = LazyLock::new(|| regex("([0-9]{1,3}) ?%"));

/// Longest entity name (`CounterClockwiseContourIntegral`) plus room for leading zeros.
const MAX_ENTITY_LENGTH: usize = 40;

/// Euros (a JSON number or a numeric string) to whole cents, rounded half away from zero.
/// `None` when the value is absent, negative, not finite, above 1e12 or not numeric.
pub(crate) fn cents(value: Option<&Value>) -> Option<i64> {
    match value? {
        Value::Number(number) => {
            if let Some(euros) = number.as_i64() {
                return (0..=1_000_000_000_000)
                    .contains(&euros)
                    .then(|| euros.saturating_mul(100));
            }

            number.as_f64().and_then(float_to_cents)
        }
        Value::String(text) => numeric_string(text).and_then(float_to_cents),
        _ => None,
    }
}

fn numeric_string(text: &str) -> Option<f64> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, "0"));
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());

    (digits(whole) && digits(fraction))
        .then(|| text.parse().ok())
        .flatten()
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the value is range checked to 0..=1e12 before the cast, so the cents fit an i64"
)]
fn float_to_cents(euros: f64) -> Option<i64> {
    (euros.is_finite() && (0.0..=1e12).contains(&euros)).then(|| (euros * 100.0).round() as i64)
}

/// `https://www.lidl.nl` plus a path starting with `/`; `https://` URLs are kept; anything
/// else is `None`.
pub(crate) fn absolute_url(value: Option<&Value>) -> Option<String> {
    let text = value?.as_str()?;

    if text.starts_with('/') {
        return Some(format!("{CANONICAL_ORIGIN}{text}"));
    }

    text.starts_with("https://").then(|| text.to_owned())
}

/// Strips tags (each becomes one space), decodes HTML entities, collapses whitespace and trims.
/// `None` when nothing is left.
pub(crate) fn clean(html: Option<&str>) -> Option<String> {
    let html = html?;
    let without_tags = TAGS.replace_all(html, " ");
    let decoded = decode_entities(&without_tags);
    let collapsed = SPACES.replace_all(&decoded, " ");
    let text = collapsed.trim_matches([' ', '\t', '\n', '\r', '\0', '\u{b}']);

    (!text.is_empty()).then(|| text.to_owned())
}

/// The first `NN%` (one to three digits, an optional space before the sign) as an integer.
pub(crate) fn percent(text: Option<&str>) -> Option<i64> {
    PERCENT
        .captures(text?)
        .and_then(|captures| captures.get(1))
        .and_then(|digits| digits.as_str().parse().ok())
}

/// Formats a coordinate for a query string: `.` separator, at most six decimals, no trailing
/// zeros, `-0` as `0`.
pub(crate) fn coordinate(value: f64) -> String {
    let text = format!("{value:.6}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');

    if trimmed == "-0" { "0" } else { trimmed }.to_owned()
}

/// Decodes HTML5 named and numeric entities like PHP's `html_entity_decode` with
/// `ENT_QUOTES | ENT_HTML5`: an entity needs its semicolon, and numeric references to code
/// points that HTML5 does not allow (controls other than tab, line feed and form feed, carriage
/// return, non-characters) are left as they are.
pub(crate) fn decode_entities(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut rest = input;

    while let Some((before, after)) = rest.split_once('&') {
        output.push_str(before);
        if let Some((decoded, tail)) = entity(after) {
            output.push_str(&decoded);
            rest = tail;
        } else {
            output.push('&');
            rest = after;
        }
    }
    output.push_str(rest);

    output
}

/// Decodes the entity that starts right after an `&`: its replacement and the text after it.
fn entity(after: &str) -> Option<(String, &str)> {
    let end = after
        .bytes()
        .take(MAX_ENTITY_LENGTH)
        .position(|byte| byte == b';')?;
    let name = after.get(..end)?;
    let tail = after.get(end + 1..)?;

    if let Some(number) = name.strip_prefix('#') {
        return numeric(number).map(|character| (character.to_string(), tail));
    }
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    let reference = format!("&{name};");
    let decoded = html_escape::decode_html_entities(&reference);

    (decoded != reference).then(|| (decoded.into_owned(), tail))
}

fn numeric(number: &str) -> Option<char> {
    let (digits, radix) = number
        .strip_prefix(['x', 'X'])
        .map_or((number, 10), |hex| (hex, 16));
    if digits.is_empty() || !digits.bytes().all(|b| char::from(b).is_digit(radix)) {
        return None;
    }

    let significant = digits.trim_start_matches('0');
    if significant.is_empty() {
        return None;
    }
    let code = u32::from_str_radix(significant, radix).ok()?;
    let allowed = matches!(code, 0x20..=0x7E | 0x09..=0x0A | 0x0C)
        || ((0xA0..=0x0010_FFFF).contains(&code)
            && (code & 0xFFFF) < 0xFFFE
            && !(0xFDD0..=0xFDEF).contains(&code));

    char::from_u32(code).filter(|_| allowed)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{absolute_url, cents, clean, coordinate, decode_entities, percent};

    #[test]
    fn it_converts_euros_to_cents() {
        for (value, expected) in [
            (json!(1.99), Some(199)),
            (json!(4), Some(400)),
            (json!(0), Some(0)),
            (json!(2.675), Some(268)),
            (json!(0.005), Some(1)),
            (json!("3.5"), Some(350)),
            (json!("12"), Some(1200)),
            (json!(1e12), Some(100_000_000_000_000)),
            (json!(-0.01), None),
            (json!(-1), None),
            (json!(1.0e13), None),
            (json!(10_000_000_000_000_u64), None),
            (json!(u64::MAX), None),
            (json!("abc"), None),
            (json!("-1"), None),
            (json!("1."), None),
            (json!(".5"), None),
            (json!("1e3"), None),
            (json!(""), None),
            (json!(true), None),
            (json!(null), None),
            (json!([1]), None),
        ] {
            assert_eq!(cents(Some(&value)), expected, "{value}");
        }
        assert_eq!(cents(None), None);
    }

    #[test]
    fn it_resolves_absolute_urls() {
        assert_eq!(
            absolute_url(Some(&json!("/p/a/p123456"))).as_deref(),
            Some("https://www.lidl.nl/p/a/p123456")
        );
        assert_eq!(
            absolute_url(Some(&json!("https://example.org/x"))).as_deref(),
            Some("https://example.org/x")
        );
        for value in [
            json!("http://example.org"),
            json!("x"),
            json!(""),
            json!(1),
            json!(null),
        ] {
            assert_eq!(absolute_url(Some(&value)), None, "{value}");
        }
        assert_eq!(absolute_url(None), None);
    }

    #[test]
    fn it_cleans_html() {
        for (html, expected) in [
            ("<p>Hello <b>world</b></p>", Some("Hello world")),
            ("a<br>b", Some("a b")),
            ("  a \n\t b\u{a0}c\u{2028}d  ", Some("a b c d")),
            (
                "Tom &amp; Jerry &reg; &trade; &ndash; &euro;5",
                Some("Tom & Jerry \u{ae} \u{2122} \u{2013} \u{20ac}5"),
            ),
            (
                "&lt;b&gt; &quot;x&quot; &#039;y&#039; &apos;z&apos;",
                Some("<b> \"x\" 'y' 'z'"),
            ),
            ("&#65;&#x42;&#X43;", Some("ABC")),
            ("a&nbsp;&nbsp;b", Some("a b")),
            (
                "&bogus; &#0; &#13; &#x7f; &#xD800; &#x110000; &",
                Some("&bogus; &#0; &#13; &#x7f; &#xD800; &#x110000; &"),
            ),
            ("&Amp &amp", Some("&Amp &amp")),
            ("<p></p>", None),
            ("", None),
            ("   ", None),
            ("&#32;", None),
        ] {
            assert_eq!(clean(Some(html)).as_deref(), expected, "{html}");
        }
        assert_eq!(clean(None), None);
    }

    #[test]
    fn it_decodes_numeric_references_like_php() {
        assert_eq!(decode_entities("&#x09;&#10;&#12;"), "\t\n\u{c}");
        assert_eq!(decode_entities("&#0000065;"), "A");
        assert_eq!(decode_entities("&#x1F600;"), "\u{1f600}");
        assert_eq!(
            decode_entities("&#xFFFE;&#xFDD0;&#x1FFFF;&#x80;"),
            "&#xFFFE;&#xFDD0;&#x1FFFF;&#x80;"
        );
        assert_eq!(
            decode_entities("&#;&#x;&#-1;&#+1;&#1 ;"),
            "&#;&#x;&#-1;&#+1;&#1 ;"
        );
        assert_eq!(decode_entities("&&amp;&"), "&&&");
        assert_eq!(
            decode_entities("&aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa;"),
            "&aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa;"
        );
    }

    #[test]
    fn it_finds_percentages() {
        assert_eq!(percent(Some("-35%")), Some(35));
        assert_eq!(percent(Some("35 % korting")), Some(35));
        assert_eq!(percent(Some("1234%")), Some(234));
        assert_eq!(percent(Some("5% en 10%")), Some(5));
        assert_eq!(percent(Some("korting")), None);
        assert_eq!(percent(Some("% 5")), None);
        assert_eq!(percent(None), None);
    }

    #[test]
    fn it_formats_coordinates() {
        for (value, expected) in [
            (52.3676, "52.3676"),
            (4.9041, "4.9041"),
            (52.0, "52"),
            (-0.0, "0"),
            (-0.000_000_1, "0"),
            (0.0, "0"),
            (100.0, "100"),
            (-3.5, "-3.5"),
            (52.123_456_789, "52.123457"),
            (5.1e-6, "0.000005"),
        ] {
            assert_eq!(coordinate(value), expected, "{value}");
        }
    }

    proptest::proptest! {
        #[test]
        fn it_never_panics_on_any_text(input in "\\PC*") {
            std::hint::black_box(clean(Some(&input)));
            std::hint::black_box(percent(Some(&input)));
        }

        #[test]
        fn it_leaves_text_without_ampersands_alone(input in "[^&]*") {
            proptest::prop_assert_eq!(decode_entities(&input), input);
        }

        #[test]
        fn it_never_panics_on_any_amount(amount in proptest::num::f64::ANY) {
            std::hint::black_box(cents(Some(&serde_json::json!(amount))));
            std::hint::black_box(coordinate(amount));
        }
    }
}
