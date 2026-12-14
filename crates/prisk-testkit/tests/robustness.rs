//! Bounded robustness smoke tests for the parsers of untrusted input.
//!
//! These run a fixed number of deterministic inputs through each entry point on
//! every `cargo test`. They find crashes and non-determinism on the inputs
//! tried. They do not show the absence of either: for open-ended search use the
//! coverage-guided targets in `fuzz/` (see `docs/security/fuzzing.md`).

use prisk_testkit::untrusted::{bombs, exercise, seeds, tight_limits, Mutator, Target};

/// Mutations per seed per target. A count, not a duration: the work is the same
/// on every machine.
const MUTATIONS_PER_SEED: usize = 250;

#[test]
fn seeds_run_unmodified() {
    for target in Target::ALL {
        for seed in seeds(target) {
            exercise(target, &seed);
        }
    }
}

#[test]
fn mutated_seeds_neither_crash_nor_diverge() {
    for (index, target) in Target::ALL.into_iter().enumerate() {
        let mut mutator = Mutator::new(0x5eed_0000 + index as u64);
        for seed in seeds(target) {
            for _ in 0..MUTATIONS_PER_SEED {
                exercise(target, &mutator.mutate(&seed));
            }
        }
    }
}

#[test]
fn resource_bombs_are_survived_by_every_target() {
    for bomb in bombs() {
        for target in Target::ALL {
            for selector in 0..4u8 {
                let mut input = vec![selector];
                input.extend_from_slice(&bomb);
                exercise(target, &input);
            }
        }
    }
}

#[test]
fn bombs_stay_inside_the_input_cap() {
    for bomb in bombs() {
        assert!(bomb.len() <= prisk_testkit::untrusted::MAX_INPUT_BYTES);
    }
}

#[test]
fn oversized_input_is_truncated_not_rejected() {
    exercise(Target::Source, &vec![b'('; 4 * 1024 * 1024]);
}

#[test]
fn empty_and_tiny_inputs_are_survived() {
    for target in Target::ALL {
        exercise(target, &[]);
        for byte in 0..=255u8 {
            exercise(target, &[byte]);
        }
    }
}

#[test]
fn the_limits_used_are_small() {
    let limits = tight_limits();
    assert!(limits.max_total_bytes <= 1024 * 1024);
    assert!(limits.max_node_visits <= 1_000_000);
}
