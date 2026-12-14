use super::{percent, text};
use prisk_core::canon::Json;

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
