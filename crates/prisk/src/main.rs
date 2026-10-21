//! PRisk command-line interface.
//!
//! Placeholder binary. It links the shared [`prisk_engine`] and prints version
//! information so the end-to-end build, lint, and test pipeline has something
//! real to exercise. The actual change-intelligence commands — analysing refs
//! and staged changes, emitting JSON snapshots — are not implemented yet.

// "PRisk" is the product name, not a code identifier, so the pedantic
// doc_markdown lint's backtick suggestion does not apply here.
#![allow(clippy::doc_markdown)]

fn main() {
    println!(
        "prisk {} (engine {}, snapshot schema v{})",
        env!("CARGO_PKG_VERSION"),
        prisk_engine::engine_version(),
        prisk_engine::SNAPSHOT_SCHEMA_VERSION,
    );
    println!("PRisk is pre-release; no analysis commands are available yet.");
}
