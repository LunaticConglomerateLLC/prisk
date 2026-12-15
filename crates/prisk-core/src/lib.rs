//! Pure, deterministic analysis of changesets.
//!
//! This crate performs no I/O, reads no clock, spawns no threads and uses no
//! hash-ordered collections or floating point. Given the same inputs it
//! produces the same bytes on every platform.

pub mod assess;
pub mod canon;
pub mod changeset;
pub mod detect;
pub mod document;
pub mod facts;
pub mod limits;
pub mod model;
pub mod pack;
pub mod roles;
pub mod text;
