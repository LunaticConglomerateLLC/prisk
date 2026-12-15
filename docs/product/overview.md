# Overview

## What it does

`prisk facts --base X --head Y` compares two Git revisions and reports verifiable
facts about the change:

- **Inventory and roles** – every changed path, its status (added, modified,
  deleted, renamed, copied, type-changed), role (code, test, docs, lockfile,
  manifest, CI, data, generated, vendored, binary, other), language and line
  counts, plus the share of changed lines that are production code.
- **Manifest and lockfile facts** – dependency additions, removals and version
  changes in `package.json`, `pyproject.toml` and pip requirements files;
  install-script changes; manifests changed without their lockfile and the
  reverse.
- **Execution-surface facts** – changes to CI workflows, containers, build
  scripts, hooks, shell scripts and code-ownership files.
- **Definition facts** – added, removed and changed functions, methods and
  classes, and export-surface changes, for TypeScript, JavaScript and Python.
- **Test-weakening facts** – removed assertions, loosened expectations, added
  skip or focus markers and deleted test files.
- **A coverage ledger** that says, for every changed path, whether it was
  analysed, only inventoried, or not analysed and why.

## Why it exists

Reviewers and automation tools need to know what a change does before they
decide how to spend attention on it. Scores and verdicts hide the reasoning and
cannot be checked. Facts can: each one carries the detector that produced it,
its version and the source lines it refers to.

The [pilot study](../research/study-001-public-pr-pilot.md) that shaped the
scope found that the share of a change that is production code differs sharply
from the raw diff size, that many changes touch files no analyser supports, and
that composite predictors did not beat simple line counts. PRisk therefore
reports the breakdown and the gaps instead of a single number.

## Intended users

- **Automation authors** (primary): CI jobs, review bots and coding agents that
  need a stable, machine-readable description of a change and an honest account
  of what was not covered.
- **Human reviewers** (secondary): the `--format text` view gives a compact
  summary.
- **Auditors**: the digest identifies exactly which output a decision was based
  on.

## How it differs

| Property | PRisk | Typical risk scorers |
|---|---|---|
| Output | Facts with evidence | Score or verdict |
| Unanalysed content | Explicit ledger entry | Usually silent |
| Determinism | Byte-identical, digest-verified | Often model- or time-dependent |
| Network | None during assessment | Often required |
| Executes analysed code | Never | Varies |

## Capabilities and limits at a glance

Supported languages for definition and test-weakening facts: TypeScript, TSX,
JavaScript, JSX, `.mjs`, `.cjs` and Python. Every other file is inventoried and
appears in the ledger as unsupported. The complete list of what is not covered
is on [Limitations](limitations.md).
