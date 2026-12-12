#!/usr/bin/env python3
"""Render the local GitHub planning objects from issues-draft.md.

Writes planning/github/out/milestones.json and planning/github/out/issues.json.
Nothing is sent anywhere; publish.sh consumes the output after authorisation.
"""

import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "issues-draft.md")
OUT = os.path.join(HERE, "out")

MILESTONE = re.compile(r"^## (M[0-3]) (.+)$")
GOAL = re.compile(r"^(Goal|Exit gate.*?):\s*(.*)$")
ROW = re.compile(r"^\| ([A-Z]+-\d+) \|")
STANDARD = re.compile(r"^## Standard acceptance block.*?\n\n(.*?)\n\n", re.S | re.M)


def cells(line: str):
    """Split a Markdown table row on `|`, ignoring pipes inside code spans."""
    out, buf, in_code = [], "", False
    for ch in line.strip().strip("|"):
        if ch == "`":
            in_code = not in_code
        if ch == "|" and not in_code:
            out.append(buf.strip())
            buf = ""
        else:
            buf += ch
    out.append(buf.strip())
    return out


def main() -> int:
    text = open(SRC, encoding="utf-8").read()
    standard = STANDARD.search(text)
    standard_block = standard.group(1).strip() if standard else ""

    milestones, issues = {}, []
    current = None
    for line in text.splitlines():
        m = MILESTONE.match(line)
        if m:
            current = m.group(1)
            milestones[current] = {"title": f"{m.group(1)} {m.group(2)}", "description": ""}
            continue
        if line.startswith("## ") and not m:
            current = None
            continue
        if current and not line.startswith("|") and line.strip():
            milestones[current]["description"] += (" " if milestones[current]["description"] else "") + line.strip()
        row = ROW.match(line)
        if row and current:
            c = cells(line)
            if len(c) != 8:
                print(f"{c[0]}: expected 8 columns, found {len(c)}", file=sys.stderr)
                return 1
            ident, purpose, scope, acceptance, tests, docs, depends, semver = c
            sem = semver.strip("` ").lower()
            body = "\n".join(
                [
                    f"**Draft id:** {ident}",
                    f"**Purpose:** {purpose}",
                    f"**Scope:** {scope}",
                    f"**Acceptance:** {acceptance}",
                    f"**Tests:** {tests}",
                    f"**Docs:** {docs}",
                    f"**Depends on:** {depends}",
                    "",
                    "### Standard acceptance block",
                    standard_block,
                ]
            )
            issues.append(
                {
                    "id": ident,
                    "title": f"{ident}: {purpose.split('.')[0].strip()}"[:200],
                    "milestone": milestones[current]["title"],
                    "labels": [f"semver:{sem}"] if sem in ("none", "patch", "minor", "major") else [],
                    "depends_on": [d.strip(" `") for d in re.split(r"[,;]", depends) if re.match(r"^`?[A-Z]+-\d+", d.strip())],
                    "body": body,
                }
            )
    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, "milestones.json"), "w", encoding="utf-8") as fh:
        json.dump(list(milestones.values()), fh, indent=2, ensure_ascii=False)
        fh.write("\n")
    with open(os.path.join(OUT, "issues.json"), "w", encoding="utf-8") as fh:
        json.dump(issues, fh, indent=2, ensure_ascii=False)
        fh.write("\n")
    print(f"{len(milestones)} milestones, {len(issues)} issues")
    return 0


if __name__ == "__main__":
    sys.exit(main())
