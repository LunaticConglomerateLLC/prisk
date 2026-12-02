---
hide:
  - navigation
  - toc
---

<div class="prisk-hero" markdown>
<div class="prisk-hero__content" markdown>

<span class="prisk-hero__eyebrow">Offline-first change intelligence</span>

# PRisk

PRisk reads Git changes and reports what a reviewer may need to examine. It
keeps risk, review load, coherence, and verification evidence separate.

The CLI and GitHub Action share one engine and can save the result as a
versioned JSON snapshot.

<div class="prisk-hero__actions" markdown>

[Review a pull request](examples/github-action.md#review-a-pr-in-this-repository){ .md-button .md-button--primary }
[Install the CLI](getting-started/installation.md){ .md-button }

</div>
</div>
<div class="prisk-hero__dimensions">
  <p>Four distinct dimensions</p>
  <ul>
    <li>Risk</li>
    <li>Review load</li>
    <li>Coherence</li>
    <li>Review readiness</li>
  </ul>
  <p>Missing evidence stays visible.</p>
</div>
</div>

The published CLI supports optional SARIF, LCOV, and JUnit inputs. Install the
[current release from crates.io](https://crates.io/crates/prisk) or see the
[latest release notes](https://github.com/LunaticConglomerateLLC/prisk/releases/latest).
Severity rules are heuristics, not validated probabilities; see the
[evaluation evidence](reference/benchmark.md).

## Choose a path

<div class="grid cards" markdown>

-   **Review in GitHub**

    Find the PRisk run for a pull request and read its summary. No local setup
    is needed to review a PR in this repository.

    [Find the assessment →](examples/github-action.md#review-a-pr-in-this-repository)

-   **Assess a pull request**

    Run the CLI against Git revisions without checking out the PR head.

    [Usage guide →](getting-started/usage.md#assess-a-pull-request)

-   **Understand the results**

    Learn how the four dimensions are measured and where evidence can be missing.

    [Assessment methodology →](reference/assessment-methodology.md)

-   **Understand gaps and limits**

    Check what PRisk could not analyze and what external reports cannot prove.

    [Limits and trust →](security/limits.md)

</div>

## The four questions

| Dimension | Question |
| --- | --- |
| Risk | What might the change affect? |
| Review load | How much work might reviewing it take? |
| Coherence | Do the changed paths and names appear related? |
| Review readiness | Is verification evidence available for the changed surfaces? |

When you open an assessment, check that its PR number and compared SHAs still
match the pull request. Read the four dimensions, then check coverage and
report gaps before acting on the ranked paths. If no PR is associated with a
run, [start a manual review by PR number](examples/github-action.md#review-a-pr-in-this-repository).
PRisk points out what to inspect; you make the review decision.

Review readiness does not say whether a change is safe to merge. PRisk keeps
measurements, heuristics, and untrusted external reports distinct. If a file
or report cannot be analyzed, it records a gap. A low risk label does not
mean unanalyzed content is safe.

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
- File and report size bounds are enforced. Broader time and memory limits
  are not implemented guarantees. See [limits and trust](security/limits.md).

## Explore further

- [Find an in-repository PR review](examples/github-action.md#review-a-pr-in-this-repository)
  in an Actions run, or learn when to use the composite Action.
- [Compare saved snapshots](getting-started/usage.md#comparing-snapshots-across-pr-revisions).
- [Read the snapshot reference](reference/assessment-snapshot.md) for the
  versioned output and its limitations.
