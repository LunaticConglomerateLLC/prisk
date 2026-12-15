#![no_main]

use libfuzzer_sys::fuzz_target;
use prisk_testkit::untrusted::{exercise, Target};

fuzz_target!(|data: &[u8]| exercise(Target::Manifest, data));
