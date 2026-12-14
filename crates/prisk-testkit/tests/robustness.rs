//! Bounded robustness smoke tests for the parsers of untrusted input.
//!
//! These run a fixed number of deterministic inputs through each entry point on
//! every `cargo test`. They find crashes and non-determinism on the inputs
//! tried. They do not show the absence of either: for open-ended search use the
//! coverage-guided targets in `fuzz/` (see `docs/architecture/fuzzing.md`).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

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

/// Generous so that a slow runner does not trip it: the fixture that motivated
/// it took about 94 s before its fix and well under a second after.
const FIXTURE_TIME_LIMIT: Duration = Duration::from_secs(30);

fn regressions_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("regressions")
}

/// Every file under `regressions/<target>/` is an input that once broke, or
/// nearly broke, that target, kept byte for byte as the fuzzer wrote it (the
/// first byte is the selector).
#[test]
fn regression_fixtures_replay_through_their_target() {
    let mut replayed = 0;
    for target in Target::ALL {
        let dir = regressions_root().join(target.name());
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries {
            let path = entry.expect("readable directory entry").path();
            let input = std::fs::read(&path).expect("readable fixture");
            let started = Instant::now();
            exercise(target, &input);
            let took = started.elapsed();
            assert!(
                took < FIXTURE_TIME_LIMIT,
                "{} took {took:?}, over {FIXTURE_TIME_LIMIT:?}: a slowdown is a regression",
                path.display()
            );
            replayed += 1;
        }
    }
    assert!(replayed > 0, "no regression fixture was replayed");
}

#[test]
fn regression_directories_are_named_after_targets() {
    let known: Vec<&str> = Target::ALL.iter().map(|t| t.name()).collect();
    let entries = std::fs::read_dir(regressions_root()).expect("regressions directory");
    for entry in entries {
        let path = entry.expect("readable directory entry").path();
        if path.is_dir() {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            assert!(known.contains(&name), "{name} is not a fuzz target");
        }
    }
}
