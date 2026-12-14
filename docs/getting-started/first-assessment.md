# First assessment

This walk-through builds a tiny repository with a base commit and a changed
branch, then asks PRisk what changed. The script is executed by the
documentation checks, so the output below is what the current build produces.

## The repository

```sh
--8<-- "docs/examples/first-assessment.sh"
```

## The text view

```text
--8<-- "docs/examples/first-assessment.txt"
```

Reading it:

- `range` shows the merge base and head (abbreviated). The diff always starts at
  the merge base of `--base` and `--head`, like a pull request.
- `files: 4, gaps: 0` – four paths changed and every one was accounted for with
  no coverage gap. `tool.lua` is inventoried (role `other`) but is not code that
  PRisk analyses; unsupported *code* would be reported as a gap.
- `production code: 33.3%` is the share of changed lines, among lines whose role
  is known, that are in production code (`code` ÷ all known roles).
- Each fact line is `kind path subject`: the dependency bump, the lockfile
  pairing (`package.json` changed while its committed `package-lock.json` did not), the changed function signature and body, and the removed assertion.
- `digest` identifies this exact output. It is the SHA-256 of the canonical JSON
  without the digest field.

## The machine-readable view

```sh
prisk facts --base main --head feature > facts.json
```

`facts.json` is canonical JSON: sorted keys, integers only, UTF-8, one trailing
newline. See [Facts](../reference/facts.md) and the
[JSON schema](../reference/json-schema.md).

## Using the exit code

```sh
prisk facts --base main --head feature --fail-on-gaps > facts.json
echo $?   # 0 = fully analysed, 5 = output written but some paths were not analysed
```

The full list is in the [CLI reference](../reference/cli.md#exit-codes).
