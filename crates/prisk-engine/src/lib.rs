//! PRisk shared analysis engine.
//!
//! This crate is the deterministic, offline-first core that both the CLI
//! (`prisk`) and the GitHub Action adapter will build upon. It is intentionally
//! a placeholder during milestone **M0 — Bootstrap**: no change-intelligence
//! product logic lives here yet. Feature work begins in **V0 — Change
//! Intelligence** (git acquisition, classification, assessment snapshots, …).
//!
//! See the project planning documents for the confirmed module boundaries
//! (`git`, `classification`, `syntax`, `risk`, `evidence`, `assessment`,
//! `reporting`) — those are conceptual and not yet realized as code.

// "PRisk" is the product name, not a code identifier, so the pedantic
// doc_markdown lint's backtick suggestion does not apply here.
#![allow(clippy::doc_markdown)]

/// The assessment-snapshot schema version this engine emits and understands.
///
/// Defined here as the single source of truth so adapters and tests can refer
/// to it before the snapshot schema itself is designed (TASK-43). It is `0`
/// during bootstrap to signal that nothing is stable yet.
pub const SNAPSHOT_SCHEMA_VERSION: u32 = 0;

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
    fn snapshot_schema_is_unstable_during_bootstrap() {
        assert_eq!(SNAPSHOT_SCHEMA_VERSION, 0);
    }
}
