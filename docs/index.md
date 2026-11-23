# PRisk

PRisk reads Git changes and reports what a reviewer may need to examine. It
keeps risk, review load, coherence, and verification evidence separate. The
CLI and GitHub Action share one engine and can save the result as a versioned
JSON snapshot.

[Open the PRisk manual](https://wearelunatic.com/prisk) or use the guides below.

!!! note "Published version"

    Version 3.0.0 is published with optional SARIF, LCOV, and JUnit report
    inputs. All four assessment dimensions are implemented. Their severity
    rules are heuristics, not validated probabilities; see the
    [indicator benchmark](reference/benchmark.md).

## The four questions

| Dimension | Question |
| --- | --- |
| Risk | What might the change affect? |
| Review load | How much work might reviewing it take? |
| Coherence | Do the changed paths and names appear related? |
| Review readiness | Is verification evidence available for the changed surfaces? |

Review readiness does not say whether a change is safe to merge. PRisk keeps
measurements, heuristics, and untrusted external reports distinct. If a file
or report cannot be analyzed, it records a gap instead of silently reporting
low risk.

PRisk does not write reviews, replace test runners or scanners, rank
contributors, guess AI authorship, host dashboards, or estimate defect
probabilities.

## How it works

- The native assessment reads local Git data without a mandatory service or
  network call. An optional online GitHub check is needed to authenticate
  protected-base policy.
- Given the same immutable Git revisions, effective policy, report bytes, and
  engine build, the assessment is deterministic. A snapshot records the
  comparison, evidence, configuration fingerprint, and coverage gaps.
- File and report size bounds are enforced. The broader time and memory limits
  in the [threat model](security/threat-model.md#resource-bounds) remain
  proposals, not implemented guarantees.

## Start here

- [Install PRisk](getting-started/installation.md) from crates.io or source.
- [Assess a pull request locally](getting-started/usage.md#assess-a-pull-request)
  without checking out its head commit.
- [Find an in-repository PR review](examples/github-action.md#review-a-pr-in-this-repository)
  in an Actions run, or learn when to use the composite Action.
- [Compare saved snapshots](getting-started/usage.md#comparing-snapshots-across-pr-revisions).
- [Read the snapshot reference](reference/assessment-snapshot.md) for the
  versioned output and its limitations.
- [Review the threat model](security/threat-model.md) for trust boundaries.

The [manual](https://wearelunatic.com/prisk) is the entry point for these guides.
