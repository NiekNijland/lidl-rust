//! Strict accessors over generic JSON values.
//!
//! The semantics follow the reference implementation: a JSON `null` is treated like a missing
//! key, an empty list is accepted where an object is expected (some upstream services encode
//! an empty map as `[]`), and wrongly typed required fields fail the whole call.

use std::fmt::Write as _;
use std::sync::LazyLock;

use serde::Serialize;
use serde_json::{Map, Number, Value};

use crate::error::{Error, Result};

pub(crate) type Object = Map<String, Value>;

static EMPTY: LazyLock<Object> = LazyLock::new(Map::new);

/// The empty object used for absent sections.
pub(crate) fn empty() -> &'static Object {
    &EMPTY
}

/// Looks up `key` and treats JSON `null` like a missing key.
pub(crate) fn get<'a>(object: &'a Object, key: &str) -> Option<&'a Value> {
    object.get(key).filter(|v| !v.is_null())
}

/// A value that must be an object. An empty list counts as an empty object.
pub(crate) fn object(value: &Value) -> Result<&Object> {
    match value {
        Value::Object(map) => Ok(map),
        Value::Array(items) if items.is_empty() => Ok(empty()),
        _ => Err(Error::malformed()),
    }
}

/// An optional section: absent is the empty object, anything present must be an object.
pub(crate) fn section(value: Option<&Value>) -> Result<&Object> {
    value.map_or_else(|| Ok(empty()), object)
}

/// A value that must be a list of objects.
pub(crate) fn objects(value: &Value) -> Result<Vec<&Object>> {
    value
        .as_array()
        .ok_or_else(Error::malformed)?
        .iter()
        .map(object)
        .collect()
}

/// A list of objects, where an absent value is an empty list.
pub(crate) fn optional_objects(value: Option<&Value>) -> Result<Vec<&Object>> {
    value.map_or_else(|| Ok(Vec::new()), objects)
}

pub(crate) fn string(value: Option<&Value>) -> Result<&str> {
    value.and_then(Value::as_str).ok_or_else(Error::malformed)
}

pub(crate) fn integer(value: Option<&Value>, minimum: i64) -> Result<i64> {
    value
        .and_then(Value::as_i64)
        .filter(|n| *n >= minimum)
        .ok_or_else(Error::malformed)
}

/// A string, or `None` when the value is absent or not a string.
pub(crate) fn optional_string(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_owned)
}

/// An integer (also a digit-only string or an integral float), or `None`.
pub(crate) fn optional_integer(value: Option<&Value>) -> Option<i64> {
    match value? {
        Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_f64().and_then(integral)),
        Value::String(text) => digits_to_integer(text),
        _ => None,
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the value is integral and below 1e15, so it fits an i64 exactly"
)]
fn integral(value: f64) -> Option<i64> {
    (value.is_finite() && value.fract() == 0.0 && value.abs() < 1e15).then_some(value as i64)
}

fn digits_to_integer(text: &str) -> Option<i64> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits.is_empty() || digits.len() > 15 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }

    text.parse().ok()
}

/// A finite number as the upstream wrote it (an integer stays an integer), or `None`.
pub(crate) fn optional_number(value: Option<&Value>) -> Option<Number> {
    match value? {
        Value::Number(number) => Some(number.clone()),
        _ => None,
    }
}

pub(crate) fn optional_boolean(value: Option<&Value>) -> Option<bool> {
    value.and_then(Value::as_bool)
}

/// Serialises a value as canonical JSON.
///
/// Keys keep their declared order, the indent is two spaces, slashes and unicode (including
/// U+2028 and U+2029) are not escaped, numbers keep their upstream form and a newline follows.
/// This is the format of the `golden/` files.
///
/// # Errors
///
/// Returns [`Error`] with reason `invalid_response` when the value cannot be serialised.
pub fn to_canonical_json<T: Serialize + ?Sized>(value: &T) -> Result<String> {
    let mut json = serde_json::to_string_pretty(value).map_err(|_error| Error::malformed())?;
    json.push('\n');

    Ok(json)
}

/// Percent-encodes a string like PHP's `rawurlencode` (RFC 3986).
pub(crate) fn rfc3986(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }

    encoded
}

/// Builds a query string `a=b&c=d` with RFC 3986 encoding, in the given order.
pub(crate) fn query_string(pairs: &[(&str, String)]) -> String {
    pairs
        .iter()
        .map(|(name, value)| format!("{}={}", rfc3986(name), rfc3986(value)))
        .collect::<Vec<_>>()
        .join("&")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        integer, object, objects, optional_integer, optional_number, rfc3986, section, string,
        to_canonical_json,
    };

    #[test]
    fn it_encodes_like_rawurlencode() {
        assert_eq!(rfc3986("a b/é~-._,:"), "a%20b%2F%C3%A9~-._%2C%3A");
    }

    #[test]
    fn it_accepts_an_empty_list_as_an_empty_object_only() {
        assert!(object(&json!([])).unwrap().is_empty());
        assert!(object(&json!({})).unwrap().is_empty());
        assert!(object(&json!([1])).is_err());
        assert!(object(&json!("x")).is_err());
        assert!(section(None).unwrap().is_empty());
        assert!(section(Some(&json!(3))).is_err());
    }

    #[test]
    fn it_requires_lists_of_objects() {
        assert_eq!(objects(&json!([{"a": 1}, []])).unwrap().len(), 2);
        assert!(objects(&json!({"a": 1})).is_err());
        assert!(objects(&json!([1])).is_err());
    }

    #[test]
    fn it_reads_typed_required_values() {
        assert_eq!(string(Some(&json!("x"))).unwrap(), "x");
        assert!(string(Some(&json!(1))).is_err());
        assert!(string(None).is_err());
        assert_eq!(integer(Some(&json!(3)), 0).unwrap(), 3);
        assert!(integer(Some(&json!(-1)), 0).is_err());
        assert!(integer(Some(&json!(3.0)), 0).is_err());
        assert!(integer(Some(&json!("3")), 0).is_err());
    }

    #[test]
    fn it_reads_optional_integers_leniently() {
        assert_eq!(optional_integer(Some(&json!(4))), Some(4));
        assert_eq!(optional_integer(Some(&json!("12"))), Some(12));
        assert_eq!(optional_integer(Some(&json!("-12"))), Some(-12));
        assert_eq!(optional_integer(Some(&json!(7.0))), Some(7));
        for value in [
            json!(7.5),
            json!("1.5"),
            json!("1234567890123456"),
            json!("-"),
            json!(""),
            json!("12a"),
            json!(1e15),
            json!(true),
            json!(null),
            json!([1]),
            json!(u64::MAX),
        ] {
            assert_eq!(optional_integer(Some(&value)), None, "{value}");
        }
        assert_eq!(optional_integer(None), None);
    }

    #[test]
    fn it_keeps_number_literals_in_their_upstream_form() {
        let value: serde_json::Value =
            serde_json::from_str(r#"{"a": 3.9, "b": 100.0, "c": 4}"#).unwrap();
        let numbers: Vec<_> = ["a", "b", "c"]
            .iter()
            .map(|key| optional_number(value.get(key)).unwrap())
            .collect();

        assert_eq!(
            to_canonical_json(&numbers).unwrap(),
            "[\n  3.9,\n  100.0,\n  4\n]\n"
        );
        assert!(optional_number(Some(&json!("1"))).is_none());
    }

    #[test]
    fn it_writes_canonical_json_without_escaping() {
        let json =
            to_canonical_json(&json!({"url": "https://a/b", "t": "é\u{2028}\u{2029}<&>"})).unwrap();

        assert_eq!(
            json,
            "{\n  \"url\": \"https://a/b\",\n  \"t\": \"é\u{2028}\u{2029}<&>\"\n}\n"
        );
    }

    proptest::proptest! {
        #[test]
        fn it_only_emits_unreserved_characters_and_escapes(input in "\\PC*") {
            let encoded = rfc3986(&input);

            proptest::prop_assert!(encoded
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'%')));
        }
    }
}
