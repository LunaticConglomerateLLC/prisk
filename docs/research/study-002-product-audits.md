# Study 002: v1 detector and classification audits

Status: **research record, not a product claim**. These audits check whether
PRisk's own outputs are *correct*; they say nothing about whether any fact
predicts defects or improves review.

| Field | Value |
|---|---|
| Study identifier | `study-002` |
| Product under test | `prisk` built from commit `049d5c6` (role rules version 2, detector rules version 1), release profile, macOS arm64 |
| Code and data | `study/v1-pilot/role_audit.py`, `study/v1-pilot/firing_audit.py`, `study/v1-pilot/data/role_audit_*` and `firing_audit_*` |
| Adjudication | Independent model subagents working from an evidence sheet only. In the role audit they were blind to PRisk's classification; in the firing audit they judged PRisk's claims against the diff |
| Human review | **Not done.** A 20 % human spot-check was planned and has not happened; every verdict below is a model verdict |

## 1. Role accuracy

Question: does the path-based [role classification](../reference/facts.md#roles)
agree with an independent reading of the path?

**Audit A (exploratory, development set).** 300 files sampled from the
default-branch trees of the ten pilot repositories, 30 per repository, ranked by
a seeded hash. Against role rules version 1 this scored 229/300 = 76.3 %
(Wilson 95 % 71.2 to 80.8 %). A tree is not weighted by how often files change
and over-represents fixture directories, so this sample was used to find
*general* rule defects: fixture directories (`testdata`, `fixtures`,
`__fixtures__`, `__mocks__`), CI configuration nested below the repository root,
`*.lock` files and images under `docs/`. Rules version 2 fixes those. Audit A
is a development set and is not evidence of v2 accuracy.

**Audit B (fresh, frozen).** 300 files sampled from the 1,694 files changed by
the 300 merged pull requests of study 001 (seeded hash rank, first 300), never
used to design a rule. Against role rules version 2:

| Result | Value |
|---|---|
| Agreement | **283/300 = 94.3 %** |
| Wilson 95 % interval | 91.1 to 96.4 % |
| Target set before the audit | at least 95 % |
| Verdict | **Not met** (point estimate 0.7 points under the target; the interval spans it) |

The target was not lowered and the rules were not tuned on this sample.
Disagreements by kind (17 files): documentation Markdown that is really a test
specification (`resources/mdtest/*.md`, 4); `AUTHORS` files (3); a generated
JSON schema classified as data (2); test or benchmark harness code under
non-standard names such as `playground/`, `benches/` (2); `*.caddyfiletest`
and a `dockerTest` resource (2); an image inside a `playground/` directory (1);
documentation pages named `testing/*.adoc` (2); tutorial snippets under
`docs_src/` (1). Several of these are judgement calls on which a second
reviewer could differ; they are exactly the cases a path-only heuristic cannot
settle. Per-file disagreements are in `study/v1-pilot/data/role_audit_pilot_results.json`.

## 2. Detector-firing precision

Question: when a detector fires, is the fact true of the diff?

Method: PRisk was run over 120 single-parent first-parent commits (at most 40
files each) from the recent history of `pytest`, `fastapi` and `vite`
(40 per repository, ranked by a seeded hash). Of the facts that fired, 50 were
sampled by seeded hash rank and judged against the diff. `*_touched` and
`*_unchanged` facts are excluded because they restate the ledger.

**Run 1** used a sheet whose diffs were cut at 120 lines. The adjudicator
could not see the claimed definitions for 13 firings and marked them false as
unverifiable; one more claim was a copy case (below), so 14 were marked
incorrect. Result 36/50 = 72.0 %.
This measured the *sheet*, not the detectors, and is kept as
`firing_audit_run1_*`.

**Run 2** used the same 50 firings (identical identifiers) with complete diffs,
rename and copy detection as PRisk applies it, the comparison path, and the
definition source at the fact's spans. A fresh adjudicator judged:

| Kind | Correct |
|---|---|
| `definition_added` | 8/8 |
| `definition_body_changed` | 17/17 |
| `definition_removed` | 3/3 |
| `definition_signature_changed` | 9/9 |
| `export_removed` | 6/6 |
| `dependency_added` | 1/1 |
| `dependency_version_changed` | 6/6 |
| **Total** | **50/50 = 100 %** (Wilson 95 % 92.9 to 100 %; target 48/50) |

Changing the sheet after seeing run 1 is a protocol deviation. It was justified
because the defect was in the evidence presented, not in the sample or the
detector, and both runs are reported.

### Finding: facts on copied files compare against the copy source

One firing (`definition_removed` for `generateVisualizationLink` in
`playground/vitestSetupUtils.ts`) is true but misleading. The commit *copied*
`vitestSetup.ts` to a new file and edited the copy; PRisk compares a copied
file with its source, so a function absent from the copy is a removal even
though the file is new and the function still exists in the source. This is
documented in [Limitations](../product/limitations.md). It is a semantic
property of copy detection, not a wrong fact, but it can mislead a reader.

## 3. Reproduction

```sh
cargo build --release
python3 study/v1-pilot/role_audit.py pilot sample          # reads study 001 features and the GitHub API (read-only)
python3 study/v1-pilot/role_audit.py pilot classify target/release/prisk
python3 study/v1-pilot/role_audit.py pilot blind           # paths only, shuffled, for the adjudicator
python3 study/v1-pilot/role_audit.py pilot score           # after writing data/role_audit_pilot_adjudication.json
python3 study/v1-pilot/firing_audit.py sample <clones-dir> target/release/prisk   # bare clones of pytest, fastapi, vite
python3 study/v1-pilot/firing_audit.py score
```

Sampling is deterministic given the repository state; the committed `data/`
files are the record of the run reported here. Run 1 is kept as
`firing_audit_run1_*`.

## 4. Limits

- Model adjudicators, no human check. Agreement between a model and PRisk's
  rules is not ground truth.
- The firing sample covers only seven of the fact kinds. No `export_added`,
  execution-surface, lockfile, manifest-change or test-weakening facts were
  drawn, so those detectors have **no natural-precision evidence** here. They
  have unit, oracle and fixture tests only.
- Two languages' worth of repositories (Python, TypeScript/JavaScript) were
  sampled; Go, Java, Ruby and PHP files were never parsed by a pack.
- The firing commits come from recent default-branch history, not the study 001
  pull requests.
- One macOS machine and one build.
