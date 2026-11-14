//! PRisk shared analysis engine.
//!
//! This crate is the deterministic, offline-first core that both the CLI
//! (`prisk`) and the GitHub Action adapter build upon. The [`snapshot`]
//! module defines the assessment snapshot — PRisk's versioned public output
//! contract. The [`git`] module acquires changes from a repository on disk,
//! [`classification`] assigns each changed path a role, and [`indicators`]
//! turns a classified changeset into all four assessment dimensions: risk,
//! review load, coherence, and review readiness — kept separate, never
//! averaged. [`syntax`] adds per-function cyclomatic and cognitive
//! complexity, [`test_weakening`] detects removed or disabled tests and
//! assertion loss, [`coherence`] measures structural dispersion, and
//! [`provenance`] reads declared AI-assistant markers (evidence only, never
//! a dimension). [`orchestrate`] ties these together into a complete
//! snapshot from a repository on disk, and [`reporting`] renders one as
//! compact text.
//!
//! [`compare`] compares two snapshots — e.g. across consecutive CI runs on
//! the same pull request — for a material change in risk or review load,
//! refusing to compare across an incompatible schema version rather than
//! guessing.
//!
//! The documented module boundaries (`git`, `classification`, `syntax`,
//! `risk`, `evidence`, `assessment`, `reporting`) are conceptual and not yet
//! fully realized as code.

// "PRisk" is the product name, not a code identifier, so the pedantic
// doc_markdown lint's backtick suggestion does not apply here.
#![allow(clippy::doc_markdown)]

pub mod classification;
pub mod coherence;
pub mod compare;
mod contextual;
mod contracts;
mod correlation;
pub mod external_reports;
pub mod git;
pub mod indicators;
pub mod orchestrate;
pub mod provenance;
pub mod reporting;
mod reversibility;
pub mod snapshot;
pub mod syntax;
pub mod test_weakening;

pub use snapshot::{AssessmentSnapshot, SCHEMA_VERSION as SNAPSHOT_SCHEMA_VERSION};

/// Returns the engine's semantic version string (`CARGO_PKG_VERSION`).
///
/// Adapters record this in assessment snapshots so results remain traceable to
/// the exact engine build that produced them.
#[must_use]
pub fn engine_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_version_is_reported() {
        assert_eq!(engine_version(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn snapshot_schema_version_is_reexported() {
        assert_eq!(SNAPSHOT_SCHEMA_VERSION, "0.4.0");
    }
}
