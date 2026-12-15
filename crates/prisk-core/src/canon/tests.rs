use super::Json;

fn bytes(value: &Json) -> String {
    String::from_utf8(value.to_canonical_bytes()).unwrap()
}

#[test]
fn scalars() {
    assert_eq!(bytes(&Json::Null), "null");
    assert_eq!(bytes(&Json::Bool(true)), "true");
    assert_eq!(bytes(&Json::Bool(false)), "false");
    assert_eq!(bytes(&Json::Int(0)), "0");
    assert_eq!(bytes(&Json::Int(-42)), "-42");
    assert_eq!(bytes(&Json::Int(i64::MIN)), "-9223372036854775808");
    assert_eq!(bytes(&Json::uint(u64::MAX)), "9223372036854775807");
}

#[test]
fn object_keys_sort_by_bytes_not_insertion() {
    let a = Json::object([
        ("b", Json::Int(1)),
        ("a", Json::Int(2)),
        ("B", Json::Int(3)),
    ]);
    let b = Json::object([
        ("B", Json::Int(3)),
        ("a", Json::Int(2)),
        ("b", Json::Int(1)),
    ]);
    assert_eq!(bytes(&a), r#"{"B":3,"a":2,"b":1}"#);
    assert_eq!(a.to_canonical_bytes(), b.to_canonical_bytes());
}

#[test]
fn non_ascii_keys_sort_after_ascii_by_utf8_bytes() {
    let value = Json::object([("é", Json::Null), ("z", Json::Null), ("€", Json::Null)]);
    assert_eq!(bytes(&value), "{\"z\":null,\"é\":null,\"€\":null}");
}

#[test]
fn strings_escape_quote_backslash_and_controls_only() {
    let value = Json::str("a\"b\\c\n\t\u{1}\u{1f}/é€😀\u{7f}\u{2028}");
    assert_eq!(
        bytes(&value),
        "\"a\\\"b\\\\c\\u000a\\u0009\\u0001\\u001f/é€😀\u{7f}\u{2028}\""
    );
}

#[test]
fn arrays_and_nesting_have_no_whitespace() {
    let value = Json::object([
        (
            "list",
            Json::Arr(vec![
                Json::Int(1),
                Json::Arr(vec![]),
                Json::Obj(std::collections::BTreeMap::default()),
            ]),
        ),
        ("none", Json::Null),
    ]);
    assert_eq!(bytes(&value), r#"{"list":[1,[],{}],"none":null}"#);
}

#[test]
fn repeated_object_key_keeps_last_value() {
    let value = Json::object([("k", Json::Int(1)), ("k", Json::Int(2))]);
    assert_eq!(bytes(&value), r#"{"k":2}"#);
}

#[test]
fn optional_helpers() {
    assert_eq!(bytes(&Json::opt_str(None)), "null");
    assert_eq!(bytes(&Json::opt_str(Some("x"))), "\"x\"");
    assert_eq!(bytes(&Json::opt_uint(None)), "null");
    assert_eq!(bytes(&Json::opt_uint(Some(7))), "7");
}

#[test]
fn accessors_navigate_objects_arrays_strings_and_integers() {
    let value = Json::object([
        ("name", Json::str("x")),
        ("n", Json::Int(7)),
        ("list", Json::Arr(vec![Json::Null])),
    ]);
    assert_eq!(value.get("name").and_then(Json::as_str), Some("x"));
    assert_eq!(value.get("n").and_then(Json::as_int), Some(7));
    assert_eq!(
        value.get("list").and_then(Json::as_arr).map(<[Json]>::len),
        Some(1)
    );
    assert!(value.get("missing").is_none());
    assert!(Json::Null.get("name").is_none());
    assert_eq!(Json::Null.as_str(), None);
    assert_eq!(Json::Null.as_int(), None);
    assert_eq!(Json::Null.as_arr(), None);
}

mod properties {
    use super::{bytes, Json};
    use proptest::prelude::*;

    fn to_serde(value: &Json) -> serde_json::Value {
        match value {
            Json::Null => serde_json::Value::Null,
            Json::Bool(b) => serde_json::Value::Bool(*b),
            Json::Int(n) => serde_json::Value::from(*n),
            Json::Str(s) => serde_json::Value::String(s.clone()),
            Json::Arr(items) => serde_json::Value::Array(items.iter().map(to_serde).collect()),
            Json::Obj(map) => serde_json::Value::Object(
                map.iter().map(|(k, v)| (k.clone(), to_serde(v))).collect(),
            ),
        }
    }

    fn json() -> impl Strategy<Value = Json> {
        let leaf = prop_oneof![
            Just(Json::Null),
            any::<bool>().prop_map(Json::Bool),
            any::<i64>().prop_map(Json::Int),
            any::<String>().prop_map(Json::Str),
        ];
        leaf.prop_recursive(3, 24, 4, |inner| {
            prop_oneof![
                prop::collection::vec(inner.clone(), 0..4).prop_map(Json::Arr),
                prop::collection::btree_map(any::<String>(), inner, 0..4).prop_map(Json::Obj),
            ]
        })
    }

    proptest! {
        #[test]
        fn canonical_bytes_are_valid_json_that_round_trips(value in json()) {
            let text = bytes(&value);
            let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
            prop_assert_eq!(parsed, to_serde(&value));
        }

        #[test]
        fn canonical_bytes_contain_no_raw_control_characters(value in json()) {
            prop_assert!(!bytes(&value).chars().any(|c| (c as u32) < 0x20));
        }
    }
}
