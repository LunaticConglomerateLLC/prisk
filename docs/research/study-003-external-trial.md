# Study 003: external trial on two public repositories

Status: **research record, not a product claim**. The trial looks for
integration and correctness problems before publication. It does not show that
any fact predicts defects or improves review.

| Field | Value |
|---|---|
| Study identifier | `study-003` |
| Product under test | `prisk 0.0.0` release build, macOS arm64. The first run used role rules 3 and manifest rules 1; the numbers below are from a re-run after the fix in section 3 (role rules 4, manifest rules 2) |
| Repositories | `pallets/flask` at `49943b5a94413a530761350f04e896f76e8d620e` (Python, 5,566 commits); `colinhacks/zod` at `3202cedf255f9cb1df1b790ae481b8aa04009813` (TypeScript, 3,303 commits). Neither is one of the ten pilot repositories |
| Code and data | `study/external-trial/trial.py`, `study/external-trial/results.json` |
| Human review | **Not done.** Spot-checks of facts against diffs were made by the author of the trial |

## 1. Method

Full clones, never checked out beyond the pinned head, never built. For each
repository: the last 50 first-parent commits, one changeset each, and six
ranges up to the last 1,000 first-parent commits (112 changesets in total).
Each changeset was analysed twice (JSON, compared byte for byte), once as text,
and timed three times. The exact procedure is in `study/external-trial/README.md`.

## 2. Results

| Check | Flask | Zod |
|---|---|---|
| Changesets run / non-zero exits | 56 / 0 | 56 / 0 |
| Byte-identical on repeat | all | all |
| Text output lists gaps whenever the JSON has gaps | all | all |
| Files modified in the repository | 0 | 0 |
| Per-commit time, median / p95 / max | 34 / 64 / 91 ms | 50 / 89 / 124 ms |
| Last 1,000 first-parent commits | 339 files, 1,670 facts, 0.24 s | 613 files, 1,549 facts, 0.87 s |
| Gaps in the 50 commits | 0 | 28 in 22 commits (all `parse_error`) |
| Gaps in the 1,000-commit range | 20: 14 binary, 1 submodule, 1 unsupported language | 74: 22 binary, 3 symlink, `syntax_error_base` on 5 files |

Dispositions over the 50 commits: Flask 88 analysed, 86 inventory only; Zod 118
analysed, 25 parse errors, 18 inventory only, 3 excluded by role. Facts were
spot-checked against `git show` for a sample: removal of the `greenlet`
dependency and its tests (Flask `06ea505ce2`), `sphinx` becoming `sphinx<9`
(reported with an empty `version_before`, meaning unconstrained; Flask
`eb58d862cc`), `uv.lock` changing without `pyproject.toml` (Flask
`954f5684e4`), and `assertions_removed` in two Zod test files (`6be58242b6`,
`4e12d59318`). All matched the diffs. The remaining facts in the dump were not
individually checked.

## 3. Findings

**F1: TypeScript files with variance annotations fail to parse (limitation).**
Zod's `schemas.ts` files declare type parameters such as `interface X<out O = unknown>`.
The latest official `tree-sitter-typescript` crate (0.23.2) produces error nodes
for `in`/`out` variance modifiers, so the file is reported as a `parse_error`
gap (`syntax_error_base`) and gets no definition facts. Behaviour matches
invariant 3 (the gap is explicit and listed in text and JSON), but coverage
suffers: these are the largest files of the repository and 22 of 50 commits are
affected. Not fixed; documented in [limitations](../product/limitations.md).

**F2: a parse-failed file leaves the production-code share (design note).**
For files that cannot be parsed, PRisk discards the diff line counts it already
has, so they count as `lines_unknown_files` and drop out of the denominator of the
production-code share. This follows the documented behaviour but loses known
information. Recorded for a later rules version, not changed here.

**F3: role heuristics are path-based (limitation).** Zod's `packages/docs/`
contains a Next.js application and is classified `docs` (excluded from
analysis); Flask's `.github/SECURITY.md` is `ci`; `.pre-commit-config.yaml`
and `tsconfig*.json` are `data`. Other roles inspected looked correct.

**F4: pip-tools requirements were misclassified (fixed).** Flask keeps its pins
in `requirements/*.txt` and `requirements/*.in`. They were classified `docs` and
`other`, so dependency pin changes produced no manifest facts, and an existing
unit test asserted that no format applied. Fixed in role rules 4 and manifest
rules 2: a `.txt` or `.in` file named `requirements*` or under a `requirements*`
directory is a manifest. Because manifest rules changed, fact ids are now
`manifest/2:...` and the v1 golden baselines were regenerated; no release
existed. The two role-audit samples of study 002 contain no path that this
rule changes, so the recorded role agreement is unaffected (the samples were not
re-audited).

**F5: count-based test weakening can flag consolidation.** In Zod commit
`4e12d59318` separate `expect` calls were folded into one that checks the same things;
`assertions_removed` fires. The fact is descriptive (a
count changed) and this is within the documented design, but a reader should not
treat it as proof of a weaker test.

## 4. What the trial does not show

Two repositories, Python and TypeScript, one machine, one author. The trial does
not measure precision or recall, and does not cover other languages (which
PRisk inventories only), very large changesets, or Windows.

## Re-run on the final build

The trial was repeated unchanged (same commits, same runner) after the export-surface rules (definitions rules 2) and the
governing-lockfile pairing (manifest rules 3) replaced the earlier rules. Both repositories again produced 112 changesets with
no failure, all byte-identical on repeat, no repository modified; gaps are identical. Flask facts are identical. In Zod the
export facts changed as intended: `export_added` 400 to 343, `export_removed` 115 to 111, and new `export_declaration_added` (61),
`export_declaration_removed` (2), `export_wildcard_added` (8) and `export_wildcard_removed` (14). The table above and
`study/external-trial/results.json` hold the re-run figures; timing is from one run on one macOS machine and moves by a few
milliseconds between runs.
