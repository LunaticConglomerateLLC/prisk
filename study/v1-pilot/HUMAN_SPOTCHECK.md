# Human spot-check (A4)

The role audit (`role_audit.py`) was adjudicated by a model. Criterion A4 asks
for a human spot-check of at least 20 % of the audited files. This page is the
maintainer's runbook; the labeller receives only the package it produces.

**Status: not done (checked 2026-12-15).** The blind package is ready
(`a4-package/`, 60 rows, `SHA256SUMS` verified, scorer tests pass), no human has
labelled it, and `data/` holds no `role_audit_human_labels*.csv`. Until a human
returns labels and `score` has run, the role accuracy figures are
model-adjudicated, no report may call them human-verified, and criterion A4 is
**incomplete**. No model agent may fill, review or adjudicate these labels.

## Prepare and send

```sh
python3 human_spotcheck.py package a4-package   # already generated and committed; regenerate only if the sheet changes
```

writes `README.md` (self-contained instructions and the role table),
`role_audit_human_sheet.csv` (60 rows chosen by a fixed hash from the frozen
holdout: repository, pull request, path, a link to the pull request's files, and
empty `role`, `confidence` and `note` columns) and `SHA256SUMS`. It contains no
PRisk output, no model label and no expected answer. Send exactly that directory
to someone who has not seen the audit's labels; ideally also to a second person
who labels independently.

## Receive and score

Save the returned sheet as `data/role_audit_human_labels.csv` (and the second
person's anywhere, for example `data/role_audit_human_labels_second.csv`), then:

```sh
python3 human_spotcheck.py score --labeller "Name" \
    [--second data/role_audit_human_labels_second.csv --second-labeller "Name 2"]
```

The scorer refuses an unnamed labeller, missing, incomplete or invalid labels
(unknown role, unknown confidence). It prints human-vs-PRisk, human-vs-model and
model-vs-PRisk agreement with Wilson intervals, writes
`data/role_audit_human_results.json` (labeller named, with a status line that
model adjudications are not human-verified) and writes
`data/role_audit_human_disagreements.csv`.

## Recording disagreements

Every row where the human differs from PRisk or from the model is listed in the
disagreement log with the human label unchanged, the labeller's confidence and
note, both tool and model labels, the second labeller's label when there is one,
and an empty `resolution` column for whoever adjudicates. Nothing in this
process overwrites a human label, and nothing copies a model label into the
human column.

## Adjudication process

Run in this order, by people only:

1. **Collect.** One labeller returns the sheet; ideally a second labels the same
   sheet independently, with no discussion until both are finished. Verify the
   returned sheet's rows against `a4-package/SHA256SUMS` (only the `role`,
   `confidence` and `note` columns may differ).
2. **Score.** Run `human_spotcheck.py score`. It writes the results file and the
   disagreement log; it changes no label.
3. **Humans against each other.** For every row where two human labels differ, the
   two labellers discuss that row and record an agreed role in the `resolution`
   column with their initials. If they cannot agree, a third person who has seen
   neither the tool's nor the model's label decides, and is named.
4. **Humans against PRisk and the model.** For each row where the (resolved) human
   label differs from PRisk, the maintainer records in `resolution` one of
   `tool wrong` (a classification defect, goes to the backlog), `label disputed`
   (the labeller's own note or the definition makes both defensible) or
   `table unclear` (the role table needs an amendment). The human label is never
   overwritten.
5. **Publish.** Add a short section to
   [study 002](../../docs/research/study-002-product-audits.md) with the labellers'
   names, the number of rows marked `low`, the three agreement figures with
   intervals, kappa between humans when there are two, and every
   disagreement with its resolution. Link the disagreement log. State plainly
   whether the human figure confirms or contradicts the model-adjudicated one.

A4 is complete only when step 5 is done. If no human review takes place before
the release, the release report must say A4 is incomplete, and the role accuracy
figure must keep the words "model-adjudicated".

## Reporting rules

- Report the three agreement figures next to the holdout result; do not replace it.
- The study record names the labeller(s) and states how many rows were marked `low`.
- With a second labeller, report agreement and Cohen's kappa between the humans
  before comparing either with PRisk or the model.
- If the human check contradicts the model adjudication, say so; do not re-adjudicate
  silently.

## Roles

Defined in the package README, generated from `ROLES` in `human_spotcheck.py`.
