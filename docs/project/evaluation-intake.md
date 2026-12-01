# Collect offline evaluation cases

This procedure prepares assessment snapshots for a reviewer study or the
[observational public-review study](../reference/public-review-evaluation.md). It
does not validate risk thresholds, estimate false-positive rates, or decide
whether a pull request should merge. Keep corpus data and results outside this
repository: snapshots can contain paths and other project metadata.

Use a trusted PRisk binary built separately from every repository under study.
Do not build or run code from a case repository. The collector does not check
out candidate revisions or fetch from the network. The operator supplies
local Git repositories with both commits already present.

## Manifest

Write a UTF-8 JSON file outside the repository. This example uses illustrative
commit IDs and must be replaced with actual immutable 40-character lowercase
commit SHAs and paths to local repositories:

```json
{
  "format_version": 1,
  "cases": [
    {
      "id": "example-development",
      "repository": "../corpus/repository-one",
      "base_sha": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      "head_sha": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
      "split": "development"
    },
    {
      "id": "example-holdout",
      "repository": "../corpus/repository-two",
      "base_sha": "cccccccccccccccccccccccccccccccccccccccc",
      "head_sha": "dddddddddddddddddddddddddddddddddddddddd",
      "split": "holdout"
    }
  ]
}
```

Paths are relative to the manifest's directory unless absolute. Each case
needs a unique portable ID, distinct pinned base and head commits, and a
development or holdout split (both required for the historical pilot), **or**
use `observational` on every case for the separate public-review study. Never
mix the two designs in one manifest. Labels and other
fields are rejected. Duplicate JSON keys and repeated comparisons are also
rejected, including a comparison assigned to both splits. This catches exact
duplicates but not equivalent changes at different commits; check for those
before drawing conclusions. The limits are 1 MiB per manifest, 64 cases,
a 30-second wait per case, and 8 MiB per captured snapshot. Collection stops a
noisy process when its output crosses the snapshot limit. On POSIX it stops
trusted subprocesses in the same process group when a descendant keeps stdout
open, but it does not enforce a hard wall-clock or memory limit for a detached
descendant. Use only a lawful,
appropriately licensed corpus; do not commit private case data or
machine-specific results.

## Collect

Run the script and binary from a trusted source checkout, passing the binary
explicitly. It must not be inside any case repository:

```sh
python3 scripts/v4_corpus.py \
  --manifest /path/to/private/corpus.json \
  --prisk-bin /path/to/trusted/prisk \
  > /path/to/private/evaluation.json
```

The JSON result contains sorted cases, a SHA-256 digest of the manifest bytes,
the complete versioned assessment snapshot for each assessed case, and counts
of native file and external report gaps. `status: collected` only means the
binary returned a snapshot for every case; inspect the snapshots' coverage
and report gaps before interpreting any assessment. If a case fails, the
result instead has `status: incomplete`, that case has a generic `reason` and
no snapshot, and the script exits nonzero. No candidate stderr is copied into
the result.

This is an intake tool, not a benchmark result. Before calibrating thresholds
or reporting accuracy, obtain independent reviewer ratings with consent,
define a fair baseline on the same cases, and freeze the development/holdout
split. Determine thresholds using development cases only; do not use holdout
outcomes to tune them. Publish methodology, uncertainty, missed signals,
coverage gaps and false-positive rates only when those observations exist.
Public GitHub reviews do not provide priority-negative reviewer labels, so
the observational mode cannot calibrate or report a false-positive rate.

The [frozen public PR sample](../../study/README.md) contains only public
repository and pull-request metadata with exact commit IDs. It is not a local
manifest: acquire its Git objects into isolated, no-checkout repositories and
record any unavailable revisions before supplying local paths to this collector.
Keep snapshots and reviewer ratings out of this repository until publication
consent and the study's data-handling terms are settled.

The [historical study methodology](../../study/methodology.md) specifies the blinded
reviewer packet, private rating schema, preregistered same-case baseline and
development-only threshold freeze. It is a protocol, not an observed result.
