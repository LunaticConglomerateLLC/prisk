# Human spot-check instructions (A4)

You are asked to label 60 file paths with the role each file plays in its
repository. Do not look at PRisk's output or at any model's labels; the sheet
does not contain them and `data/role_audit_human_labels.csv` must be produced
without them.

Open `data/role_audit_human_sheet.csv`, fill the `role` column of every row with
exactly one of the words below and save the result as
`data/role_audit_human_labels.csv`. Judge by what the file is *for* in that
project; you may open the file on GitHub (the `id` column is
`repo:pull-request-number:path`). If two roles fit, choose the one that tells a
reviewer more about the risk of changing it, and use `other` only when nothing fits.

| Role | Meaning |
|---|---|
| `vendored` | third-party code copied into the repository |
| `generated` | produced by a tool and not edited by hand (including minified output and generated docs) |
| `lockfile` | pins resolved dependency versions |
| `ci` | build, release or automation configuration (workflows, Dockerfile, hooks) |
| `test` | tests, test fixtures, test data, snapshots, mocks, benchmarks |
| `manifest` | declares a package, its dependencies or its build (`package.json`, `Cargo.toml`, `pom.xml`, requirements files) |
| `docs` | prose for people: documentation, changelogs, licences, READMEs |
| `binary` | images, fonts, archives and other non-text files |
| `code` | source code of the project |
| `data` | structured data or configuration (JSON, YAML, TOML, XML, CSV) that is none of the above |
| `other` | none of the above |

Then run, from this directory:

```sh
python3 human_spotcheck.py score
```

The scorer refuses incomplete or invalid labels. Report the three agreement
figures it prints next to the holdout result; do not replace the holdout result
with them. A different person than the one who ran the audit should do this,
and the labeller should be named in the study record.
