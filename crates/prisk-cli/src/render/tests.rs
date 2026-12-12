use super::{percent, text, untrusted};
use prisk_core::canon::Json;

#[test]
fn untrusted_strings_are_quoted_and_control_and_bidi_characters_escaped() {
    assert_eq!(untrusted("plain/path.rs"), "\"plain/path.rs\"");
    assert_eq!(untrusted("a\"b\\c"), "\"a\\\"b\\\\c\"");
    assert_eq!(untrusted("\u{1b}[31m\n"), "\"\\u{1b}[31m\\u{a}\"");
    assert_eq!(
        untrusted("x\u{202e}y\u{200b}z\u{feff}"),
        "\"x\\u{202e}y\\u{200b}z\\u{feff}\""
    );
    assert_eq!(untrusted("caf\u{e9}"), "\"caf\u{e9}\"");
}

#[test]
fn permille_renders_with_one_decimal() {
    assert_eq!(percent(0), "0.0%");
    assert_eq!(percent(5), "0.5%");
    assert_eq!(percent(300), "30.0%");
    assert_eq!(percent(333), "33.3%");
    assert_eq!(percent(1000), "100.0%");
}

#[test]
fn text_view_says_when_rename_detection_was_skipped() {
    let doc = |detection: &str| {
        Json::object([(
            "input",
            Json::object([(
                "diff",
                Json::object([("rename_detection", Json::str(detection))]),
            )]),
        )])
    };
    assert!(text(&doc("skipped")).contains("rename detection skipped"));
    assert!(!text(&doc("complete")).contains("rename detection skipped"));
}
