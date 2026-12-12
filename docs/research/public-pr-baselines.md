# Public PR baselines

These are the descriptive observations from [study-001](study-001-public-pr-pilot.md)
that motivate a facts-first product. They describe 300 merged pull requests from
ten public repositories (30 each, merged 2026-01-01 to 2026-08-31, sampled by a
fixed-seed hash). They are **not** estimates for open source in general, and
language and repository are confounded.

## What a changeset looks like

| Measure (300 PRs) | median | p75 | p90 | p99 | max |
|---|---|---|---|---|---|
| Files changed | 2 | 5 | 10 | 54 | 84 |
| Lines changed (added + deleted) | 34.5 | 165 | 444 | 2,750 | 11,972 |
| Production-code lines changed | 8 | 31 | 115 | 452 | 1,103 |

Pooled over all changed lines: test 35.3%, docs 30.5%, **production code 19.9%**,
lockfile 9.4%, manifest 0.9%, CI 1.3%, data 0.4%, other 2.3%. 62% of PRs
(185/300) have less than half their lines in production code, and 27% (80/300)
have none. Among PRs with any production code, the ratio of raw lines to
production lines has median 1.9 and p90 11.6.

This is the observation behind `summary.production_code_permille` and the
role-split lines: the figure most tools quote, lines changed, overstates the code
under review by a large and highly variable factor, and the correction can be
computed without understanding any language. The roles in the study come from the
pilot's own path rules, which were not audited for precision; PRisk's role rules
(see [Facts](../reference/facts.md#roles)) are a separate, versioned
implementation.

## Coverage gaps are common

10.3% of PRs contained at least one file the pilot could not analyse (unsupported
language, binary, oversize or parse failure), and 20.7% had no analysable
production-code line. A tool that reports "clean" when it did not analyse would
have been wrong on a large share of these PRs. This is why every PRisk result
carries a [coverage ledger](../reference/coverage-ledger.md).

## Language coverage

No small language set covers most PRs of a multi-language sample. Of 241 PRs
touching a programming language, TypeScript + JavaScript + Python fully cover 84;
adding Go, Rust and Java raises that to 182. The table in the study measures
which repositories were drawn, not market share. For choosing the first
languages the study is not evidence; external usage data is (section 8 of the
record), which points to TypeScript/JavaScript and Python.

## Review activity

| Outcome | Events / n | Rate | 95% Wilson interval |
|---|---|---|---|
| Any human review before merge | 180 / 300 | 60% | n/a |
| Changes requested | 22 / 174 | 12.6% | 8.5% to 18.4% |
| At least one inline comment | 72 / 174 | 41.4% | 34.3% to 48.8% |
| Two or more review rounds | 52 / 174 | 29.9% | 23.6% to 37.1% |
| Revert within 60 days | 1 / 300 | 0.3% | 0.06% to 1.9% |
| Follow-up fix within 60 days | 6 / 300 | 2.0% | 0.9% to 4.3% |

Review coverage differs sharply between repositories (from 1 of 30 PRs reviewed
to 30 of 30), so outcome frequencies describe project review culture before they
describe changes. Reverts and follow-up fixes are too rare in a random sample to
use as outcomes.

## Size baselines

Every size-derived quantity separated review outcomes only weakly (AUC 0.58 to
0.71), and no candidate structural signal separated from changed lines: all
intervals for the difference include zero. The pilot is underpowered to detect a
0.05 lift, so the supportable statement is "no evidence of lift", not "no lift".
This is why PRisk does not ship a ranking or score.

## Limitations

See [Methodology](methodology.md#threats-to-validity-summary) and section 7 of the
[study record](study-001-public-pr-pilot.md#7-limits-stated-not-hidden).
