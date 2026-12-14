use super::{untrusted, untrusted_bounded, DIAGNOSTIC_LIMIT};

#[test]
fn quotes_and_escapes_control_and_direction_characters() {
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
fn bounded_form_keeps_a_prefix_and_marks_the_cut() {
    let long = "a".repeat(DIAGNOSTIC_LIMIT + 50);
    let shown = untrusted_bounded(&long);
    assert_eq!(shown, format!("\"{}\"...", "a".repeat(DIAGNOSTIC_LIMIT)));
    assert_eq!(untrusted_bounded("short"), "\"short\"");
    let exact = "b".repeat(DIAGNOSTIC_LIMIT);
    assert!(!untrusted_bounded(&exact).ends_with("..."));
}
