# How assessment works

This page explains the rules behind a `prisk assess` result. To use the CLI
or Action, start with the [manual](https://wearelunatic.com/prisk). The
implementation lives in `prisk_engine::indicators` and the other engine
modules.

!!! warning "Heuristic, not a validated probability"

    Severity comes from rules, not a measured probability of defects. The
    [indicator benchmark](benchmark.md) uses 12 constructed fixtures; it
    has not established accuracy on real pull requests.

## What is measured

For every file in the comparison, PRisk:

1. Classifies the path into one of nine roles (production, tests, docs,
   config, infra, database, dependencies, generated, unknown). See
   [classification](modules.md#engine-modules).
2. Assigns that role a baseline severity: `database`, `infra` and
   `dependencies` are **high**; `config` and an **unclassified** path are
   **medium**; `production` and `generated` are **low**; `tests` and `docs`
   are **none**.
3. Raises that severity further from structural facts, independent of role:
   a deleted file is always at least **low**; a submodule boundary change is
   always **high**.

An unclassified path is **medium**, not **none**. PRisk does not treat an
unknown file role as evidence of safety.

## Why the overall result is a maximum, not an average

The changeset risk is its highest per-file severity. A database migration
among a hundred documentation files still reads as high risk; averaging
would bury that one file.

Review load is calculated independently from risk. PRisk buckets changed
lines and files with real content changes separately (trivial, small,
medium, large, very large), then uses the higher tier. Many small file
changes can take as much review as one large diff.

One file-count tier exclusion is worth knowing: a pure rename with **no**
line-level change does not count toward the file-count tier itself at all;
a mechanical rename of many files should not read as a heavy review just
because many paths changed. It is not a full exclusion, though: beyond 50
pure renames in one changeset, a separate floor applies (small beyond 50,
medium beyond 500), so a sufficiently large rename batch still registers as
worth a skim rather than reading as trivial regardless of scale. (See
[the benchmark](benchmark.md#resolved-finding) for the gap this floor
closed.)

## Syntax-aware complexity

For every changed Rust, Python, or JavaScript file (see
[backend evaluation](backend-evaluation.md)), PRisk parses both sides of
the comparison and computes each function's cyclomatic and cognitive
complexity, before and after, with a signed delta. A function that got
simpler contributes no escalation; only increases are a signal here.

This always raises review load, independent of role: a function that got
substantially more complex is more effort to review no matter what kind of
file it lives in. It raises **risk** only in combination with a role whose
baseline severity is already medium or above. A test or docs file getting
more complex is still review effort, but it is not treated as risk.

Both escalations follow the same maximum rule as everything else: a large
complexity increase can raise the final risk or review-load result above
what role and size alone produced, never below it, and never by averaging.

Every extension outside the supported three, as well as binary content, an
oversized file, a symlink, or a parse failure, is an explicit coverage gap
in the snapshot, never a silent skip.

Cognitive complexity here is a deliberately simplified approximation, not a
certified score; see `prisk_engine::syntax` for exactly how it diverges
from the full specification.

## Test weakening

For the same three languages, PRisk finds test functions on both sides of
the comparison and reports three things, each raising risk to at least
**medium** for the first two and **low** for the third: a test that existed
before and is gone now; a test that ran before and is now marked to skip
(`#[ignore]`, `@pytest.mark.skip`, `it.skip`, and their equivalents); and a
test that still runs but calls fewer assertions than before.

This is **not** gated by a file's classified role. Idiomatic Rust keeps
tests inline in the production file they test
(`#[cfg(test)] mod tests { ... }`), which a path-based role would classify
as `production`, not `tests`. Gating on role would silently miss exactly
the pattern this engine's own source uses.

!!! warning "Weakening is not inadequacy"

    A removed, disabled, or thinner test is reported as a measured fact
    about a change in verification coverage. It is never translated into a
    claim that the remaining tests are insufficient, that the removal was
    wrong, or that the change is unsafe. This is the same distinction PRisk draws
    between review readiness and merge readiness, applied here to tests
    specifically.

A new test has no prior state to regress from, even if it starts out skipped.
Only changes to an existing test count as weakening.

## Review readiness

PRisk checks whether a changeset touches tests when sensitive paths change.
Sensitive roles are production, configuration, database, infrastructure,
dependencies, and unclassified files. Test, docs, and generated files do not
count as sensitive for this check. The result has three states:

- **Not applicable:** nothing sensitive changed; there is nothing to check.
- **Missing:** something sensitive changed and *no* test-related change
  exists anywhere in the changeset. This is a direct, measured fact.
- **Unavailable:** something sensitive changed and tests *were* touched,
  but whether those tests exercise the changed code, or whether they pass,
  is not something PRisk can tell from Git content alone. Even if a caller
  supplies optional external test or coverage reports, PRisk cannot attest
  that they refer to this Git revision or include the relevant tests. It
  remains unavailable, never silently upgraded to "satisfied".

The check is changeset-wide: did any test change? It does not infer that a
particular test covers a particular file. That would require guessing each
project's naming conventions and could falsely report missing tests.

Optional [SARIF, LCOV and JUnit inputs](../getting-started/usage.md#optional-external-reports)
are separately labeled `external` evidence. Their presence does not change
native review-readiness or risk dimensions; missing, invalid, partial and
unsupported data remain explicit `report_gaps`, not a passing check. Report
content and paths are never used as instructions or protected-base policy.
Related external records are [grouped conservatively](assessment-snapshot.md#correlated-findings)
by changed path, report-specific identity and compatible line. Duplicate
records from one report count only once per group; independent report sources
are traceable by their content digest. An external-only concerning file may
appear as a zero-severity text priority, clearly labeled unverified. It does
not upgrade the four native dimensions or turn a passing result into proof of
safety. If no report is supplied, external status remains unknown.

!!! warning "Never a merge-readiness claim"

    Review readiness answers "is verification evidence present", not "is
    this change safe to merge". Risk is computed independently from code
    role, complexity, test weakening, reversibility, public contracts, and
    available protected-base path and history context. A changeset can be
    low risk with missing evidence, or high risk with evidence present.
    Neither implies the other, and PRisk never tells you whether to merge.

## Change coherence

PRisk uses two signals based on changed paths to describe how scattered a
changeset looks. It does not read file content for this dimension:

- **Directory-prefix depth ratio:** how much of each path's directory
  depth is shared as a common prefix across every changed file. A changeset
  confined to one directory has a ratio of 1; one spread across unrelated
  top-level directories has a ratio near 0.
- **Filename-stem relatedness:** the fraction of changed files whose
  filename stem (with common test/spec affixes stripped, e.g. `_test`,
  `.spec`, a leading `test_`) matches another changed file's stem. This
  catches the common case a directory-based signal alone would miss: a
  feature file and its test living in entirely different top-level
  directories (`src/payments.rs` and `tests/payments_test.rs`) still read
  as related by name, even though they share no directory prefix at all.

Each signal produces a tier (mixed, moderate, focused). PRisk reports the
higher tier rather than averaging them. Files spread across directories can
still look related by name. That does not prove they serve the same purpose.

A single changed file is **focused** because there is nothing to compare it
against. An empty changeset reports coherence as not applicable.

!!! warning "A structural proxy, not a semantic one"

    This measures whether changed files *look* related by where they live
    and what they are named, not whether the code within them is
    conceptually related. A changeset that touches unrelated functions in
    the same file, or a deliberately broad refactor that genuinely spans
    many directories for a sound reason, can both read as a tier that does
    not match a human's intuition of "focused". The signal is reported as
    exactly what it is: a directory and naming heuristic, not a judgment
    about whether the change *should* have been structured differently.

## Risk and review load move independently

The two dimensions use different evidence. Risk can rise because of a
sensitive file role, a weakened test, a public contract change, or a
critical path. Review load also responds to size and complexity. A one-line
dependency update can be high risk yet trivial to review. A large refactor
without an elevated risk signal can take substantial review time while
remaining low risk.

## Comparing snapshots across PR revisions

`prisk compare` reads two saved snapshots and reports changes in risk or
review load. This is useful across CI runs on the same pull request.

The comparison uses `assessment.risk_severity` and
`assessment.review_load_tier`, not the wording of their summaries. A file
list or count can change without altering either tier. This command does
not compare coherence or review readiness, and it does not check whether
the effective configuration, tool version, or analyzers match. Compare
those fields yourself before interpreting a change across runs.

An unchanged dimension is omitted from the result rather than reported as
"unchanged". A risk level dropping is reported just as plainly as one rising.

!!! warning "Refused across an incompatible schema, never guessed"

    Two snapshots may come from different tool versions. Per the schema's
    own versioning policy, only a **major** version change can alter an
    existing field's meaning or type. When the two snapshots' schema major
    versions differ, or either version string cannot be parsed, comparison
    is refused outright and reported as such, never attempted on the
    unverified assumption that the shapes still line up.

## Declared AI agent provenance

PRisk reads commit authors, committers, and `Co-authored-by` trailers and,
when supplied, the identity that triggered the run (e.g. GitHub Actions'
`GITHUB_ACTOR`) for an **explicitly declared** marker of AI-assistant
involvement. It reports one of three states: **declared ai-assisted** (a
known assistant was named), **conventional bot only** (a `[bot]`-suffixed
account, e.g. `dependabot[bot]`, with no assistant named), or
**undetermined**. A bot-only declaration does not prove how the code was
written.

!!! warning "Never guessed, never scored"

    "Undetermined" does not mean no AI assistance occurred, only that none
    was declared. PRisk never infers AI authorship from code style, commit
    message phrasing, or any other indirect signal; that is a stated
    non-goal. This evidence carries **no risk weight whatsoever**; finding
    a declared marker does not raise or lower risk, review load, or any
    other dimension. It is reported as plain evidence, not folded into an
    assessment.

The marker list is incomplete. An assistant not on the list may have been
used even when the result reads "undetermined".

## What every reported fact actually is

Native line and file counts are recorded as **measured** evidence. External
reports remain separately labeled untrusted, even when they contain numbers.

Judgments such as a file role implying elevated risk or a line count
implying review burden are recorded as **heuristic**
evidence: PRisk's own rule, not a measurement, and not yet validated beyond
[the indicator benchmark](benchmark.md).

The JSON snapshot (`--format json`) retains evidence with its reliability
and trust labels. The ranked text presentation is not serialized. See the
[assessment snapshot](assessment-snapshot.md) reference.

## What this does not do

- It does not produce a merge-readiness recommendation, a defect
  probability, or a single combined score. Risk and review load are kept
  separate by design. See the project's non-goals in the
  [home page](../index.md).
