# How assessment works

This page explains what `prisk assess` actually measures and how it turns
that into a risk level and a review-load level. It is written for someone
reading PRisk's output, not someone reading its source — see
`prisk_engine::indicators` for the implementation.

!!! warning "Heuristic, not a validated probability"

    Everything below is a rule-based heuristic, stated as such. See
    [the indicator benchmark](benchmark.md) for what has actually been
    checked, and its Limitations section for what has not.

## What is measured

For every file in the comparison, PRisk:

1. Classifies the path into one of nine roles (production, tests, docs,
   config, infra, database, dependencies, generated, unknown) — see
   [classification](modules.md#modules-implemented-so-far).
2. Assigns that role a baseline severity: `database`, `infra` and
   `dependencies` are **high**; `config` and an **unclassified** path are
   **medium**; `production` and `generated` are **low**; `tests` and `docs`
   are **none**.
3. Raises that severity further from structural facts, independent of role:
   a deleted file is always at least **low**; a submodule boundary change is
   always **high**.

An unclassified path is deliberately **medium**, not **none** — PRisk never
treats "we cannot tell what this is" as safe by default.

## Why the overall result is a maximum, not an average

The risk level reported for the whole changeset is the **single highest**
per-file severity — never a blend. One `database`-role file among a hundred
`docs`-role files still reads as high risk.

This is the central design choice behind PRisk's risk reporting: averaging
would let a critical finding hide behind everything calm around it. A tool
whose job is to surface risk cannot let volume dilute severity.

Review load follows the same principle, computed independently from risk:
two tiers — total changed lines, and the count of files with a real content
change — are each bucketed (trivial, small, medium, large, very large), and
the **higher** of the two tiers wins. A changeset with many lightly-touched
files reads as heavy even if no single file's diff is large, and vice
versa.

One file-count tier exclusion is worth knowing: a pure rename with **no**
line-level change does not count toward the file-count tier itself at all —
a mechanical rename of many files should not read as a heavy review just
because many paths changed. It is not a full exclusion, though: beyond 50
pure renames in one changeset, a separate floor applies (small beyond 50,
medium beyond 500), so a sufficiently large rename batch still registers as
worth a skim rather than reading as trivial regardless of scale. (See
[the benchmark](benchmark.md#resolved-finding) for the gap this floor
closed.)

## Syntax-aware complexity

For every changed file in a supported language (Rust, Python, JavaScript —
see [backend evaluation](backend-evaluation.md)), PRisk parses both sides of
the comparison and computes each function's cyclomatic and cognitive
complexity, before and after, with a signed delta. A function that got
simpler contributes nothing further — only increases are a signal here.

This always raises review load, independent of role: a function that got
substantially more complex is more effort to review no matter what kind of
file it lives in. It raises **risk** only in combination with a role whose
baseline severity is already medium or above — a test or docs file getting
more complex is still review effort, but it is not treated as risk.

Both escalations follow the same maximum rule as everything else: a large
complexity increase can raise the final risk or review-load result above
what role and size alone produced, never below it, and never by averaging.

Every extension outside the supported three — along with binary content, an
oversized file, a symlink, or a parse failure — is an explicit coverage gap
in the snapshot, never a silent skip.

Cognitive complexity here is a deliberately simplified approximation, not a
certified score — see `prisk_engine::syntax` for exactly how it diverges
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
as `production`, not `tests` — gating on role would silently miss exactly
the pattern this engine's own source uses.

!!! warning "Weakening is not inadequacy"

    A removed, disabled, or thinner test is reported as a measured fact
    about a change in verification coverage. It is never translated into a
    claim that the remaining tests are insufficient, that the removal was
    wrong, or that the change is unsafe — the same distinction PRisk draws
    between review readiness and merge readiness, applied here to tests
    specifically.

A brand-new test, even one that starts out skipped, is not "newly" anything
— there is no prior state to regress from. Only a test that existed and
changed state counts.

## Review readiness

PRisk checks whether verification evidence accompanies the sensitive parts
of a changeset — a role with baseline severity above `none` (production,
config, database, infra, dependencies, or unclassified; tests, docs and
generated code are never counted as sensitive here) — and reports one of
three states:

- **Not applicable** — nothing sensitive changed; there is nothing to check.
- **Missing** — something sensitive changed and *no* test-related change
  exists anywhere in the changeset. This is a direct, measured fact.
- **Unavailable** — something sensitive changed and tests *were* touched,
  but whether those tests exercise the changed code, or whether they pass,
  is not something PRisk can tell from Git content alone. Even if a caller
  supplies optional external test or coverage reports, PRisk cannot attest
  that they refer to this Git revision or include the relevant tests. It
  remains unavailable, never silently upgraded to "satisfied".

The correlation is deliberately coarse: **changeset-level**, "was any test
touched at all", not file-to-file, "does this specific file have a matching
test file". Precise file-to-test correlation would mean guessing a project's
naming convention, and a wrong guess would produce a false "missing" finding
— exactly the kind of overclaim this engine exists to avoid. The honest,
coarser signal is kept instead.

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
    this change safe to merge". Risk is computed entirely independently
    (role, complexity, test weakening); a changeset can be low risk with
    missing evidence, or high risk with evidence present. Neither implies
    the other, and PRisk never tells you whether to merge.

## Change coherence

PRisk reports how scattered or clustered a changeset is, from two
independent structural signals computed over the changed paths alone — no
content is parsed for this dimension:

- **Directory-prefix depth ratio** — how much of each path's directory
  depth is shared as a common prefix across every changed file. A changeset
  confined to one directory has a ratio of 1; one spread across unrelated
  top-level directories has a ratio near 0.
- **Filename-stem relatedness** — the fraction of changed files whose
  filename stem (with common test/spec affixes stripped, e.g. `_test`,
  `.spec`, a leading `test_`) matches another changed file's stem. This
  catches the common case a directory-based signal alone would miss: a
  feature file and its test living in entirely different top-level
  directories (`src/payments.rs` and `tests/payments_test.rs`) still read
  as related by name, even though they share no directory prefix at all.

The two signals are each bucketed into a tier (mixed, moderate, focused),
and the **higher** of the two — in the same never-average spirit as risk and
review load — decides the reported tier. A changeset that is
directory-scattered but name-coherent, or directory-clustered but
name-unrelated, is not penalized by whichever signal happens to look worse;
it is credited for whichever signal shows the real relationship.

A single changed file is trivially **focused** — there is nothing to
compare it against. An empty changeset reports coherence as not applicable.

!!! warning "A structural proxy, not a semantic one"

    This measures whether changed files *look* related by where they live
    and what they are named — not whether the code within them is
    conceptually related. A changeset that touches unrelated functions in
    the same file, or a deliberately broad refactor that genuinely spans
    many directories for a sound reason, can both read as a tier that does
    not match a human's intuition of "focused". The signal is reported as
    exactly what it is: a directory and naming heuristic, not a judgment
    about whether the change *should* have been structured differently.

## Risk and review load move independently

Because they are computed from different facts (role and structural facts
for risk; size for review load), they can — and routinely do — disagree. A
one-line change to `Cargo.toml` is **high risk** and **trivial** review
load at the same time. A 750-line refactor of plain application code is
**low risk** and **large** review load at the same time. Neither number
implies the other; this is intentional, not a bug to reconcile.

## Comparing snapshots across PR revisions

A single assessment answers "what does this changeset look like right now".
`prisk compare` answers a different question: "has anything material
changed since the last time this PR was assessed" — comparing today's
snapshot against one saved from an earlier run (e.g. a prior CI invocation
on the same pull request).

Only risk and review load are compared, and only by their structured,
ordinal values (`assessment.risk_severity`, `assessment.review_load_tier`)
— never by diffing the free-text summaries character by character. A
summary's wording can change (a different file list, a different count)
without the underlying severity changing at all; treating every wording
difference as "material" would flag nearly every push, which defeats the
feature's purpose. Comparing the ordinal value instead means the result is
exact, not a guess at what changed in a sentence.

Coherence and review readiness are out of scope for this comparison today:
neither carries a structured ordinal value in the schema yet.

An unchanged dimension is omitted from the result entirely, never reported
as "unchanged" — only what changed is shown. Comparison is symmetric: a
risk level dropping is reported just as plainly as one rising.

!!! warning "Refused across an incompatible schema, never guessed"

    Two snapshots may come from different tool versions. Per the schema's
    own versioning policy, only a **major** version change can alter an
    existing field's meaning or type. When the two snapshots' schema major
    versions differ, or either version string cannot be parsed, comparison
    is refused outright and reported as such — never attempted on the
    unverified assumption that the shapes still line up.

## Declared AI agent provenance

PRisk reads commit authors, committers, and `Co-authored-by` trailers — and,
when supplied, the identity that triggered the run (e.g. GitHub Actions'
`GITHUB_ACTOR`) — for an **explicitly declared** marker of AI-assistant
involvement. It reports one of three states: **declared ai-assisted** (a
known assistant was named), **conventional bot only** (a `[bot]`-suffixed
automation account, e.g. `dependabot[bot]`, with no assistant named — fixed
automation, not generative coding), or **undetermined**.

!!! warning "Never guessed, never scored"

    "Undetermined" does not mean no AI assistance occurred — only that none
    was declared. PRisk never infers AI authorship from code style, commit
    message phrasing, or any other indirect signal; that is a stated
    non-goal. This evidence carries **no risk weight whatsoever** — finding
    a declared marker does not raise or lower risk, review load, or any
    other dimension. It is reported as plain evidence, not folded into an
    assessment.

The known-marker list is explicitly incomplete and will never claim to be
otherwise — new assistants appear faster than any list can track.

## What every reported fact actually is

Every number behind a result — a line count, a file count — is recorded as
**measured** evidence: a direct fact PRisk observed.

Every judgment that turns a fact into a severity — a role implying elevated
risk, a line count implying review burden — is recorded as **heuristic**
evidence: PRisk's own rule, not a measurement, and not yet validated beyond
[the indicator benchmark](benchmark.md).

The full JSON output (`--format json`) includes both, distinguished, for
every finding — see the [assessment snapshot](assessment-snapshot.md)
reference.

## What this does not do

- It does not produce a merge-readiness recommendation, a defect
  probability, or a single combined score. Risk and review load are kept
  separate by design — see the project's non-goals in the
  [home page](../index.md).
