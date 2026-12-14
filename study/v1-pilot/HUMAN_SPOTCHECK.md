# Human spot-check (A4)

The role audit (`role_audit.py`) was adjudicated by a model. Criterion A4 asks
for a human spot-check of at least 20 % of the audited files. This page is the
maintainer's runbook; the labeller receives only the package it produces.

**Status: not done.** Until a human returns labels and `score` has run, the role
accuracy figures are model-adjudicated, and no report may call them human-verified.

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

## Reporting rules

- Report the three agreement figures next to the holdout result; do not replace it.
- The study record names the labeller(s) and states how many rows were marked `low`.
- With a second labeller, report agreement and Cohen's kappa between the humans
  before comparing either with PRisk or the model.
- If the human check contradicts the model adjudication, say so; do not re-adjudicate
  silently.

## Roles

Defined in the package README, generated from `ROLES` in `human_spotcheck.py`.
