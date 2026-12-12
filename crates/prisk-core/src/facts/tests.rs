use super::{finalize, FactDraft};
use crate::canon::Json;

fn draft(path: &str, kind: &'static str, subject: &str) -> FactDraft {
    FactDraft::new("demo", 1, kind, path, subject)
}

#[test]
fn ids_follow_detector_version_path_kind_subject() {
    let facts = finalize(vec![draft("a.rs", "thing", "x")]);
    assert_eq!(facts.first().unwrap().id, "demo/1:a.rs:thing:x");
    assert_eq!(facts.first().unwrap().detector, "demo");
    assert_eq!(facts.first().unwrap().detector_version, 1);
}

#[test]
fn facts_are_sorted_by_path_detector_kind_subject_then_spans() {
    let facts = finalize(vec![
        draft("b.rs", "k", "s"),
        draft("a.rs", "z", "s"),
        draft("a.rs", "k", "t"),
        draft("a.rs", "k", "s").head(5, 6),
        draft("a.rs", "k", "s").head(2, 3),
    ]);
    let order: Vec<String> = facts
        .iter()
        .map(|f| format!("{}:{}:{}:{:?}", f.path, f.kind, f.subject, f.head_span))
        .collect();
    assert_eq!(
        order,
        [
            "a.rs:k:s:Some((2, 3))",
            "a.rs:k:s:Some((5, 6))",
            "a.rs:k:t:None",
            "a.rs:z:s:None",
            "b.rs:k:s:None",
        ]
    );
}

#[test]
fn colliding_ids_get_numbered_suffixes_in_sorted_order() {
    let facts = finalize(vec![
        draft("a.rs", "k", "s").head(9, 9),
        draft("a.rs", "k", "s").head(1, 1),
        draft("a.rs", "k", "s").head(4, 4),
    ]);
    let ids: Vec<&str> = facts.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(
        ids,
        ["demo/1:a.rs:k:s", "demo/1:a.rs:k:s#2", "demo/1:a.rs:k:s#3"]
    );
    assert_eq!(facts.first().unwrap().head_span, Some((1, 1)));
}

#[test]
fn values_break_remaining_ties_and_are_carried() {
    let facts = finalize(vec![
        draft("a", "k", "s").value("n", Json::Int(2)),
        draft("a", "k", "s").value("n", Json::Int(1)),
    ]);
    assert_eq!(facts.first().unwrap().values.get("n"), Some(&Json::Int(1)));
    assert_eq!(facts.get(1).unwrap().values.get("n"), Some(&Json::Int(2)));
}

#[test]
fn input_order_does_not_matter() {
    let drafts = vec![
        draft("b", "k", "1"),
        draft("a", "k", "2"),
        draft("a", "j", "3"),
    ];
    let mut reversed = drafts.clone();
    reversed.reverse();
    assert_eq!(finalize(drafts), finalize(reversed));
}
