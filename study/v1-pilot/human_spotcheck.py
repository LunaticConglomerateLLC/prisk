#!/usr/bin/env python3
"""Human spot-check for the role audit (acceptance criterion A4).

The A4 protocol is agent adjudication plus a human spot-check of at least 20 %
of the audited files. This script prepares that check and scores it; it does
not perform it.

    human_spotcheck.py sheet               # data/role_audit_human_sheet.csv (blind: repo, PR and path only)
    human_spotcheck.py package <dir>       # a self-contained blind package to hand to the labeller
    human_spotcheck.py score --labeller NAME [--second FILE --second-labeller NAME]
                                           # reads data/role_audit_human_labels.csv, writes
                                           # data/role_audit_human_results.json and the disagreement log

`sheet` takes SPOT_SIZE (60 = 20 % of 300) files of the frozen holdout sample,
ranked by sha256("prisk-v1-role-audit-human/<id>"), and shuffles them. The sheet
carries no PRisk classification and no model verdict. A human fills the `role`
column with one of ROLES and saves the file as role_audit_human_labels.csv.

`score` refuses incomplete or invalid labels. It reports human-vs-PRisk
agreement, human-vs-model agreement and model-vs-PRisk agreement on the same
files, each with a Wilson interval. It does not change the A4 result: the
holdout score stays the one recorded by role_audit.py, and a human check is
reported next to it.

A human label is a human label. No model or PRisk classification is ever
copied into the labels, and the results say so: model adjudications are reported
as model adjudications, never as human-verified.

Standard library only.
"""

import csv
import hashlib
import json
import math
import os
import sys

DATA = os.path.join(os.path.dirname(os.path.abspath(__file__)), "data")
SEED = "prisk-v1-role-audit-human"
SPOT_SIZE = 60
ROLES = ["vendored", "generated", "lockfile", "ci", "test", "manifest", "docs", "binary", "code", "data", "other"]
CONFIDENCE = ["high", "medium", "low"]
SHEET_COLUMNS = ["id", "repo", "pr", "path", "pull_request_files_url", "role", "confidence", "note"]
SHEET = "role_audit_human_sheet.csv"
LABELS = "role_audit_human_labels.csv"
RESULTS = "role_audit_human_results.json"
DISAGREEMENTS = "role_audit_human_disagreements.csv"
LABEL_STATUS = (
    "Human labels are the labeller's own. PRisk and model classifications were not shown to the labeller; "
    "model adjudications are model output and are not human-verified."
)


def read(name):
    with open(os.path.join(DATA, name)) as handle:
        return json.load(handle)


def key_of(row):
    return f"{row['repo']}:{row['pr']}:{row['path']}"


def select(files, size=SPOT_SIZE):
    ranked = sorted(files, key=lambda r: hashlib.sha256(f"{SEED}/{key_of(r)}".encode()).hexdigest())
    chosen = ranked[:size]
    return sorted(chosen, key=lambda r: hashlib.sha256(f"shuffle/{SEED}/{key_of(r)}".encode()).hexdigest())


def files_url(row):
    return f"https://github.com/{row['repo']}/pull/{row['pr']}/files"


def write_sheet():
    chosen = select(read("role_audit_holdout_sample.json")["files"])
    with open(os.path.join(DATA, SHEET), "w", newline="") as handle:
        out = csv.writer(handle, lineterminator="\n")
        out.writerow(SHEET_COLUMNS)
        for row in chosen:
            out.writerow([key_of(row), row["repo"], row["pr"], row["path"], files_url(row), "", "", ""])
    print(f"wrote {len(chosen)} rows to data/{SHEET}")


def wilson(k, n, z=1.96):
    p = k / n
    denom = 1 + z * z / n
    centre = (p + z * z / (2 * n)) / denom
    half = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / denom
    return centre - half, centre + half


def load_labels(sheet_rows, label_rows):
    expected = [r["id"] for r in sheet_rows]
    got = [r["id"] for r in label_rows]
    if sorted(expected) != sorted(got):
        raise ValueError("labels must cover exactly the sheet's files")
    labels = {}
    for row in label_rows:
        role = row["role"].strip().lower()
        if role not in ROLES:
            raise ValueError(f"{row['id']}: {row['role']!r} is not one of {ROLES}")
        confidence = (row.get("confidence") or "").strip().lower()
        if confidence and confidence not in CONFIDENCE:
            raise ValueError(f"{row['id']}: confidence {row['confidence']!r} is not one of {CONFIDENCE} or empty")
        labels[row["id"]] = role
    return labels


def agreement(a, b, keys):
    k = sum(1 for key in keys if a[key] == b[key])
    lo, hi = wilson(k, len(keys))
    return {"n": len(keys), "agree": k, "wilson95_lower_permille": int(lo * 1000),
            "wilson95_upper_permille": int(hi * 1000)}


def cohen_kappa(a, b, keys):
    """Chance-corrected agreement between two labellers; None when undefined."""
    n = len(keys)
    observed = sum(1 for k in keys if a[k] == b[k]) / n
    expected = sum((sum(1 for k in keys if a[k] == r) / n) * (sum(1 for k in keys if b[k] == r) / n) for r in ROLES)
    if expected >= 1:
        return None
    return (observed - expected) / (1 - expected)


def read_rows(path):
    with open(path, newline="") as handle:
        return list(csv.DictReader(handle))


def notes_of(rows):
    return {r["id"]: (r.get("note") or "").strip() for r in rows}


def confidences_of(rows):
    return {r["id"]: (r.get("confidence") or "").strip().lower() for r in rows}


def write_disagreements(path, keys, human, prisk, model, notes, confidence, second=None):
    """Every row where the human differs from PRisk or from the model, for later adjudication.

    The human label is recorded as given. `resolution` starts empty and is filled
    by whoever adjudicates; nothing here changes a label.
    """
    columns = ["id", "human", "confidence", "note", "prisk", "model"] + (["second_labeller"] if second else []) + ["resolution"]
    with open(path, "w", newline="") as handle:
        out = csv.writer(handle, lineterminator="\n")
        out.writerow(columns)
        for k in keys:
            if human[k] == prisk[k] and human[k] == model[k] and not (second and second[k] != human[k]):
                continue
            row = [k, human[k], confidence.get(k, ""), notes.get(k, ""), prisk[k], model[k]]
            if second:
                row.append(second[k])
            out.writerow(row + [""])


def score(argv):
    options = {"labeller": None, "second": None, "second-labeller": None}
    it = iter(argv)
    for arg in it:
        name = arg.removeprefix("--")
        if name not in options:
            print(f"unknown option {arg}", file=sys.stderr)
            return 2
        options[name] = next(it, None)
    if not options["labeller"]:
        print("--labeller NAME is required: the study record names who labelled", file=sys.stderr)
        return 2
    if bool(options["second"]) != bool(options["second-labeller"]):
        print("--second and --second-labeller go together", file=sys.stderr)
        return 2

    try:
        sheet_rows = read_rows(os.path.join(DATA, SHEET))
        label_rows = read_rows(os.path.join(DATA, LABELS))
        human = load_labels(sheet_rows, label_rows)
        second_labels = load_labels(sheet_rows, read_rows(options["second"])) if options["second"] else None
    except FileNotFoundError as err:
        print(f"{err.filename} not found: the human check has not been done", file=sys.stderr)
        return 2
    except ValueError as err:
        print(f"invalid labels: {err}", file=sys.stderr)
        return 2
    prisk = read("role_audit_holdout_prisk.json")
    model = read("role_audit_holdout_adjudication.json")
    keys = sorted(human)
    result = {
        "labeller": options["labeller"],
        "status": LABEL_STATUS,
        "human_vs_prisk": agreement(human, prisk, keys),
        "human_vs_model": agreement(human, model, keys),
        "model_vs_prisk_same_files": agreement(model, prisk, keys),
        "human_disagreements_with_prisk": {k: {"human": human[k], "prisk": prisk[k], "model": model[k]}
                                           for k in keys if human[k] != prisk[k]},
        "labelled_low_confidence": sorted(k for k, c in confidences_of(label_rows).items() if c == "low"),
    }
    if second_labels:
        result["second_labeller"] = options["second-labeller"]
        result["human_vs_second_labeller"] = agreement(human, second_labels, keys)
        kappa = cohen_kappa(human, second_labels, keys)
        result["human_vs_second_labeller"]["cohen_kappa_permille"] = None if kappa is None else int(kappa * 1000)
    with open(os.path.join(DATA, RESULTS), "w") as handle:
        json.dump(result, handle, indent=1, sort_keys=True)
        handle.write("\n")
    write_disagreements(os.path.join(DATA, DISAGREEMENTS), keys, human, prisk, model,
                        notes_of(label_rows), confidences_of(label_rows), second_labels)
    for name in ("human_vs_prisk", "human_vs_model", "model_vs_prisk_same_files"):
        r = result[name]
        print(f"{name}: {r['agree']}/{r['n']} (Wilson 95% {r['wilson95_lower_permille'] / 10:.1f}-{r['wilson95_upper_permille'] / 10:.1f}%)")
    if second_labels:
        r = result["human_vs_second_labeller"]
        print(f"human_vs_second_labeller: {r['agree']}/{r['n']}, kappa permille {r['cohen_kappa_permille']}")
    print(f"disagreement log: data/{DISAGREEMENTS}")
    return 0


PACKAGE_README = """# Role labelling: 60 files, blind

You are asked to say what role each of 60 files plays in its repository. This
package is self-contained: it holds this page and one spreadsheet. It does not
contain, and you should not look for, any tool's or model's answer. Please do
not run PRisk or ask an AI system to label the files; the point is your own
judgement.

## What to do

1. Open `{sheet}` in a spreadsheet or text editor. Each row is one file changed
   in one pull request. `pull_request_files_url` opens that pull request's
   changed files on GitHub; the file is `path` in `repo`. You may open the file
   to see what it is for.
2. Fill the `role` column of **every** row with exactly one word from the table
   below.
3. Optionally fill `confidence` with `high`, `medium` or `low`, and `note` with a
   few words when you were torn between two roles, the file is unusual, or the
   table does not fit. Use `low` whenever you would not be surprised to be
   told you were wrong.
4. Save as **`{labels}`** in the same format (comma-separated, same header,
   same rows; do not add, remove or reorder columns).
5. Send the file back with your name. Do not edit any other column.

## Roles

| Role | Meaning |
|---|---|
{roles}

If two roles fit, choose the one that tells a reviewer more about the risk of
changing the file. Use `other` only when nothing fits.

## Disagreements and doubts

Your labels are recorded as you give them. After you return the sheet the study
compares them with the tool's classification and a model's, **but only after**
you are done; disagreements are written to a log and adjudicated separately.
You never need to justify a label unless you want to; the `note` column is the
place for doubt. A row you are unsure about is more useful marked `low` than
guessed as `high`.

## Integrity

`SHA256SUMS` lists the checksum of the sheet as issued. A second person may
label the same sheet independently; do not discuss rows with them until both of
you have finished.
"""


def write_package(outdir):
    """A self-contained blind package: instructions, the sheet and its checksum."""
    os.makedirs(outdir, exist_ok=True)
    write_sheet()
    sheet_path = os.path.join(DATA, SHEET)
    roles = {
        "vendored": "third-party code copied into the repository",
        "generated": "produced by a tool and not edited by hand (including minified output and generated docs)",
        "lockfile": "pins resolved dependency versions",
        "ci": "build, release or automation configuration (workflows, Dockerfile, hooks)",
        "test": "tests, test fixtures, test data, snapshots, mocks, benchmarks",
        "manifest": "declares a package, its dependencies or its build (`package.json`, `Cargo.toml`, `pom.xml`, requirements files)",
        "docs": "prose for people: documentation, changelogs, licences, READMEs",
        "binary": "images, fonts, archives and other non-text files",
        "code": "source code of the project",
        "data": "structured data or configuration (JSON, YAML, TOML, XML, CSV) that is none of the above",
        "other": "none of the above",
    }
    assert list(roles) == ROLES
    with open(os.path.join(outdir, "README.md"), "w") as handle:
        handle.write(PACKAGE_README.format(sheet=SHEET, labels=LABELS,
                                           roles="\n".join(f"| `{r}` | {m} |" for r, m in roles.items())))
    with open(sheet_path, "rb") as src, open(os.path.join(outdir, SHEET), "wb") as dst:
        content = src.read()
        dst.write(content)
    with open(os.path.join(outdir, "SHA256SUMS"), "w") as handle:
        handle.write(f"{hashlib.sha256(content).hexdigest()}  {SHEET}\n")
    print(f"wrote the blind package to {outdir} (README.md, {SHEET}, SHA256SUMS)")


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "sheet":
        write_sheet()
    elif cmd == "package" and len(sys.argv) == 3:
        write_package(sys.argv[2])
    elif cmd == "score":
        sys.exit(score(sys.argv[2:]))
    else:
        sys.exit(__doc__)
