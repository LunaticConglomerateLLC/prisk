#!/usr/bin/env python3
"""Human spot-check for the role audit (acceptance criterion A4).

The A4 protocol is agent adjudication plus a human spot-check of at least 20 %
of the audited files. This script prepares that check and scores it; it does
not perform it.

    human_spotcheck.py sheet   # data/role_audit_human_sheet.csv (blind: repo and path only)
    human_spotcheck.py score   # reads data/role_audit_human_labels.csv, writes data/role_audit_human_results.json

`sheet` takes SPOT_SIZE (60 = 20 % of 300) files of the frozen holdout sample,
ranked by sha256("prisk-v1-role-audit-human/<id>"), and shuffles them. The sheet
carries no PRisk classification and no model verdict. A human fills the `role`
column with one of ROLES and saves the file as role_audit_human_labels.csv.

`score` refuses incomplete or invalid labels. It reports human-vs-PRisk
agreement, human-vs-model agreement and model-vs-PRisk agreement on the same
files, each with a Wilson interval. It does not change the A4 result: the
holdout score stays the one recorded by role_audit.py, and a human check is
reported next to it.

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
SHEET = "role_audit_human_sheet.csv"
LABELS = "role_audit_human_labels.csv"
RESULTS = "role_audit_human_results.json"


def read(name):
    with open(os.path.join(DATA, name)) as handle:
        return json.load(handle)


def key_of(row):
    return f"{row['repo']}:{row['pr']}:{row['path']}"


def select(files, size=SPOT_SIZE):
    ranked = sorted(files, key=lambda r: hashlib.sha256(f"{SEED}/{key_of(r)}".encode()).hexdigest())
    chosen = ranked[:size]
    return sorted(chosen, key=lambda r: hashlib.sha256(f"shuffle/{SEED}/{key_of(r)}".encode()).hexdigest())


def write_sheet():
    chosen = select(read("role_audit_holdout_sample.json")["files"])
    with open(os.path.join(DATA, SHEET), "w", newline="") as handle:
        out = csv.writer(handle, lineterminator="\n")
        out.writerow(["id", "repo", "path", "role"])
        for row in chosen:
            out.writerow([key_of(row), row["repo"], row["path"], ""])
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
        labels[row["id"]] = role
    return labels


def agreement(a, b, keys):
    k = sum(1 for key in keys if a[key] == b[key])
    lo, hi = wilson(k, len(keys))
    return {"n": len(keys), "agree": k, "wilson95_lower_permille": int(lo * 1000),
            "wilson95_upper_permille": int(hi * 1000)}


def score():
    def rows(name):
        with open(os.path.join(DATA, name), newline="") as handle:
            return list(csv.DictReader(handle))

    try:
        human = load_labels(rows(SHEET), rows(LABELS))
    except FileNotFoundError:
        print(f"data/{LABELS} not found: the human check has not been done", file=sys.stderr)
        return 2
    except ValueError as err:
        print(f"invalid labels: {err}", file=sys.stderr)
        return 2
    prisk = read("role_audit_holdout_prisk.json")
    model = read("role_audit_holdout_adjudication.json")
    keys = sorted(human)
    result = {
        "human_vs_prisk": agreement(human, prisk, keys),
        "human_vs_model": agreement(human, model, keys),
        "model_vs_prisk_same_files": agreement(model, prisk, keys),
        "human_disagreements_with_prisk": {k: {"human": human[k], "prisk": prisk[k], "model": model[k]}
                                           for k in keys if human[k] != prisk[k]},
    }
    with open(os.path.join(DATA, RESULTS), "w") as handle:
        json.dump(result, handle, indent=1, sort_keys=True)
        handle.write("\n")
    for name in ("human_vs_prisk", "human_vs_model", "model_vs_prisk_same_files"):
        r = result[name]
        print(f"{name}: {r['agree']}/{r['n']} (Wilson 95% {r['wilson95_lower_permille'] / 10:.1f}-{r['wilson95_upper_permille'] / 10:.1f}%)")
    return 0


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "sheet":
        write_sheet()
    elif cmd == "score":
        sys.exit(score())
    else:
        sys.exit(__doc__)
