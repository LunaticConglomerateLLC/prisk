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

mod properties {
    use super::{draft, finalize};
    use proptest::prelude::*;

    fn drafts() -> impl Strategy<Value = Vec<(String, String, String, u64)>> {
        prop::collection::vec(("[a-c]{1,2}", "[a-c]{1,2}", "[a-c]{1,2}", 1u64..4), 0..12)
    }

    fn build(items: &[(String, String, String, u64)]) -> Vec<crate::facts::FactDraft> {
        items
            .iter()
            .map(|(path, kind, subject, line)| {
                let kind: &'static str = match kind.as_str() {
                    "a" | "aa" | "ab" => "ka",
                    _ => "kb",
                };
                draft(path, kind, subject).head(*line, *line)
            })
            .collect()
    }

    proptest! {
        #[test]
        fn finalised_facts_do_not_depend_on_input_order(items in drafts(), seed in any::<u64>()) {
            let mut shuffled = items.clone();
            let len = shuffled.len().max(1);
            for i in 0..shuffled.len() {
                let j = usize::try_from(seed.wrapping_mul(i as u64 + 1) % len as u64).unwrap();
                shuffled.swap(i, j);
            }
            let a: Vec<String> = finalize(build(&items)).into_iter().map(|f| f.id).collect();
            let b: Vec<String> = finalize(build(&shuffled)).into_iter().map(|f| f.id).collect();
            prop_assert_eq!(a, b);
        }

        #[test]
        fn ids_are_unique(items in drafts()) {
            let ids: Vec<String> = finalize(build(&items)).into_iter().map(|f| f.id).collect();
            let unique: std::collections::BTreeSet<&String> = ids.iter().collect();
            prop_assert_eq!(unique.len(), ids.len());
        }
    }
}
