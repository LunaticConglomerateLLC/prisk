# Evaluation evidence

These twelve constructed cases show how PRisk's initial role and size rules
behave compared with a size-only baseline. The authors assigned the expected
labels. This is a rule check, **not** an evaluation of accuracy on real pull
requests. The Time column is wall-clock time on one run and varies by machine;
it is not a throughput claim.

| Fixture | Category | Expected risk | PRisk risk | Baseline risk | Expected load | PRisk load | Baseline load | Time |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| pure docs edit | docs | none | none | low | small | small | small | 33.3µs |
| pure test addition | tests | none | none | low | small | small | small | 5.0µs |
| one-line dependency bump | dependencies | high | high | none | trivial | trivial | trivial | 10.1µs |
| 100-file mechanical rename | refactor (structural only) | low | low | high | small | small | trivial | 1.3ms |
| database migration | database | high | high | low | small | small | small | 11.1µs |
| CI workflow change | infra | high | high | low | small | small | small | 11.5µs |
| binary asset addition | generated/binary | medium | medium | none | trivial | trivial | trivial | 20.0µs |
| unrecognized file extensions | unknown | medium | medium | none | small | small | trivial | 29.9µs |
| submodule pointer update | submodule | high | high | none | trivial | trivial | trivial | 12.1µs |
| large legitimate refactor | production (large) | low | low | medium | large | large | large | 174.3µs |
| mixed bag: mostly docs, one infra file | mixed | high | high | medium | large | large | medium | 162.7µs |
| empty changeset | degenerate | none | none | none | none | none | none | 333.0ns |

## Agreement with expected labels

| | PRisk | Size-only baseline |
| --- | --- | --- |
| Risk | 12/12 | 1/12 |
| Review load | 12/12 | 9/12 |

## What this does and does not show

The role-aware indicators and the size-only baseline differ most on the
one-line dependency bump, database migration, submodule change, and mixed-bag
fixture. The baseline cannot distinguish a one-line `Cargo.toml` edit from a
one-line comment edit.

Review-load results are closer when the size of the diff dominates. A
mechanical rename of 100 files has a small review-load floor in PRisk. The
size-only baseline also calls it small, but cannot distinguish that rename
from an edit to 100 files. Neither fixture proves that the rules match a real
reviewer's judgment.

## What the rename case checks

The original pure-rename rule gave both 100 and 100,000 zero-diff renames a
`trivial` review load. A reviewer still needs to check which files moved.
PRisk applies a floor: 0 to 50 renames are `trivial`, 51 to 500 are `small`,
and 501 or more are `medium`.
The 100-file fixture checks that rule.

## Limitations

- There are 12 illustrative fixtures, not a statistically powered sample.
- The labels were assigned by the indicator authors, not independent
  reviewers.
- The fixtures test specific rules; they are not a sample of real pull
  requests.
- Per-fixture timings are too short to support a performance claim.

See the [manual](https://wearelunatic.com/prisk) for how to interpret an
assessment; these numbers are not a defect-rate estimate.
