#![no_main]

use libfuzzer_sys::fuzz_target;

#[path = "../../crates/prisk-git/tests/malformed/mod.rs"]
mod malformed;

fuzz_target!(|data: &[u8]| malformed::exercise(data));
