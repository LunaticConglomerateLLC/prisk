//! Fact construction: drafts from detectors become identified, ordered facts.

use std::collections::{BTreeMap, HashMap};

use crate::canon::Json;
use crate::document::{Fact, Span};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactDraft {
    detector: &'static str,
    version: u32,
    kind: &'static str,
    path: String,
    subject: String,
    base_span: Option<Span>,
    head_span: Option<Span>,
    values: BTreeMap<String, Json>,
}

impl FactDraft {
    #[must_use]
    pub fn new(
        detector: &'static str,
        version: u32,
        kind: &'static str,
        path: &str,
        subject: &str,
    ) -> Self {
        Self {
            detector,
            version,
            kind,
            path: path.to_owned(),
            subject: subject.to_owned(),
            base_span: None,
            head_span: None,
            values: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn base(mut self, start: u64, end: u64) -> Self {
        self.base_span = Some((start, end));
        self
    }

    #[must_use]
    pub fn head(mut self, start: u64, end: u64) -> Self {
        self.head_span = Some((start, end));
        self
    }

    #[must_use]
    pub fn value(mut self, key: &str, value: Json) -> Self {
        self.values.insert(key.to_owned(), value);
        self
    }

    fn sort_key(&self) -> (&str, &str, &str, &str, Option<Span>, Option<Span>, Vec<u8>) {
        (
            &self.path,
            self.detector,
            self.kind,
            &self.subject,
            self.head_span,
            self.base_span,
            Json::Obj(self.values.clone()).to_canonical_bytes(),
        )
    }
}

/// Orders drafts totally and assigns ids. Input order never affects the result.
#[must_use]
pub fn finalize(mut drafts: Vec<FactDraft>) -> Vec<Fact> {
    drafts.sort_by(|a, b| a.sort_key().cmp(&b.sort_key()));
    let mut seen: HashMap<String, u32> = HashMap::new();
    drafts
        .into_iter()
        .map(|draft| {
            let base_id = format!(
                "{}/{}:{}:{}:{}",
                draft.detector, draft.version, draft.path, draft.kind, draft.subject
            );
            let count = seen.entry(base_id.clone()).or_insert(0);
            *count += 1;
            let id = if *count == 1 {
                base_id
            } else {
                format!("{base_id}#{count}")
            };
            Fact {
                id,
                detector: draft.detector.to_owned(),
                detector_version: draft.version,
                kind: draft.kind.to_owned(),
                path: draft.path,
                subject: draft.subject,
                base_span: draft.base_span,
                head_span: draft.head_span,
                values: draft.values,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
