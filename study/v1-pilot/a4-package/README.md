# Role labelling: 60 files, blind

You are asked to say what role each of 60 files plays in its repository. This
package is self-contained: it holds this page and one spreadsheet. It does not
contain, and you should not look for, any tool's or model's answer. Please do
not run PRisk or ask an AI system to label the files; the point is your own
judgement.

## What to do

1. Open `role_audit_human_sheet.csv` in a spreadsheet or text editor. Each row is one file changed
   in one pull request. `pull_request_files_url` opens that pull request's
   changed files on GitHub; the file is `path` in `repo`. You may open the file
   to see what it is for.
2. Fill the `role` column of **every** row with exactly one word from the table
   below.
3. Optionally fill `confidence` with `high`, `medium` or `low`, and `note` with a
   few words when you were torn between two roles, the file is unusual, or the
   table does not fit. Use `low` whenever you would not be surprised to be
   told you were wrong.
4. Save as **`role_audit_human_labels.csv`** in the same format (comma-separated, same header,
   same rows; do not add, remove or reorder columns).
5. Send the file back with your name. Do not edit any other column.

## Roles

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
