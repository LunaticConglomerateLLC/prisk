# Facts

A *fact* is one observation about the change, tied to the evidence that
produced it. Facts are not findings of defects and carry no severity.

## Fact object

```json
{
  "id": "definitions/1:src/math.js:definition_signature_changed:function:add",
  "detector": "definitions",
  "detector_version": 1,
  "kind": "definition_signature_changed",
  "path": "src/math.js",
  "subject": "function:add",
  "base_span": [1, 1],
  "head_span": [1, 1],
  "values": {"definition_kind": "function", "name": "add"}
}
```

| Field | Meaning |
|---|---|
| `id` | `detector/version:path:kind:subject`, with `#2`, `#3` … appended to disambiguate duplicates. Unique within a document and identical for identical inputs and tool version; it embeds the detector version, so it can change between releases and must not be stored as a cross-version key ([ADR 0009](../adr/0009-compatibility-contract-and-versioning.md)). |
| `detector`, `detector_version` | Which rule set produced the fact. Changing a rule bumps its version. |
| `kind` | What was observed (tables below). |
| `path` | The path in the head revision (the base path for deletions). |
| `subject` | The thing the fact is about, for example `function:add` or `dependencies:left-pad`. |
| `base_span`, `head_span` | `[start_line, end_line]` (1-based, inclusive) in the base and head file, or `null` when the fact has no location on that side. |
| `values` | Kind-specific scalars and arrays of scalars. |

Facts are totally ordered by path, detector, kind, subject, spans and values, so
input order never affects output. Consumers **must ignore fact kinds they do not
recognise**: new kinds are added in minor releases (see
[compatibility](#compatibility)).

## Detectors and kinds

### `manifest`

| Kind | Meaning | `values` |
|---|---|---|
| `manifest_touched` | A manifest file changed. | `ecosystem` |
| `lockfile_touched` | A lockfile changed. | `ecosystem` |
| `manifest_changed_lockfile_unchanged` | A manifest's dependencies changed, a lockfile that governs it exists in the head tree, and no lockfile of that ecosystem changed in the same directory or above. Not raised when the repository commits no governing lockfile, nor for a manifest that a workspace-aware lockfile above it does not list (for example a template or fixture). | `ecosystem`, `governance` |
| `lockfile_changed_manifest_unchanged` | A lockfile changed but its sibling manifest did not. | `ecosystem` |
| `dependency_added`, `dependency_removed`, `dependency_version_changed` | A declared dependency changed. Subject `section:name`. | `name`, `section`, `version_before`, `version_after` (null when absent) |
| `install_script_added`, `install_script_changed`, `install_script_removed` | A `preinstall`, `install`, `postinstall` or `prepare` script in `package.json` changed. | `name` |

Dependencies are parsed from `package.json`, `pyproject.toml` and pip
requirements files: `requirements*.txt` and `requirements*.in`, and any `.txt` or
`.in` file in a directory whose name starts with `requirements` (the pip-tools
layout, `requirements/dev.txt`; manifest rules version 2). Ecosystems for pairing: node, python, rust, ruby, php, go
(manifest/lockfile names are listed in the source of the
`lockpair` detector). A manifest that cannot be parsed yields a
`parse_error` gap with reason `manifest_invalid`, not an empty result.

**Moves and copies** (manifest rules version 4). `dependency_removed` states that
the manifest no longer declares the name in any section. A name dropped from one
section but still declared in another section of the head file, such as a
dependency moved from `devDependencies` to `dependencies`, is a move: only the
`dependency_added` in the destination section is reported. When Git pairs a
manifest as a copy, the copy source is untouched, so what only the source
declared was not removed: `dependency_removed` and `install_script_removed` are
not reported for a copied manifest. Additions and version differences against the
copy source are still reported, and the copy source stays in the ledger entry's `old_path`.

**Which lockfile governs a manifest** (manifest rules version 3). The pairing
reads the head tree, not only the changed files. A lockfile governs a manifest
when it is in the manifest's own directory (`governance: same_directory`), or in
an ancestor directory and:

- for Node, the ancestor's `pnpm-workspace.yaml` or `package.json` `workspaces`
  lists the manifest's directory (`workspace_member`). Patterns may use `*`, `?`,
  `**` and a leading `!`; a manifest the workspace does not list, such as a
  template nested under a workspace package, is not governed by that lockfile.
- for Python and Rust, an ancestor lockfile is assumed to cover the manifest, but
  workspace membership is not evaluated (`unverified`).
- for Node, when the workspace declaration cannot be read or uses syntax that is
  not evaluated (brace sets, character classes, flow-style lists), the result is
  also `unverified`.
- for Ruby, PHP and Go, only a lockfile in the same directory governs.

When no governing lockfile exists, no pairing fact is raised: a project that does
not commit a lockfile is not made to look like one that forgot to update it.
`lockfile_changed_manifest_unchanged` is unchanged.

### `execution_surface`

`execution_surface_touched` with `subject` one of `ci_workflow`, `container`,
`build_script`, `hook`, `ownership`, `shell_script`: the changed path is a file
whose content runs with privileges or controls what runs (CI workflows and
actions, Dockerfiles/Compose/devcontainers, Makefiles and build scripts, Git hook
directories and hook managers, `CODEOWNERS`, `.sh`/`.bash` files). One path can
produce several facts. These facts say a file *is* such a surface; they do not
analyse what the change does to it.

### `definitions` (TypeScript, JavaScript, Python)

| Kind | Meaning |
|---|---|
| `definition_added`, `definition_removed` | A function, method or class appeared or disappeared. |
| `definition_signature_changed` | Same definition, different signature. |
| `definition_body_changed` | Same definition, different body. |
| `export_added`, `export_removed` | A name was added to or removed from the module's export list, and no wildcard re-export on the other side could account for it. |
| `export_declaration_added`, `export_declaration_removed` | An export statement for the name appeared or disappeared, but a wildcard re-export (`export * from`, or a non-literal `__all__`) is present on the other side, so whether the public surface changed cannot be told from this file. |
| `export_wildcard_added`, `export_wildcard_removed` | A wildcard re-export appeared or disappeared. `subject` is its module specifier (`__all__` for a non-literal Python `__all__`). Which names it supplies is not resolved. |

`values`: `definition_kind` (`function`, `method`, `class`) and `name`. Spans
point at the definition on the side(s) where it exists. A definition is
identified by kind and name; a moved or renamed definition therefore appears as a
removal plus an addition.

Export facts have no spans and are per file. `export_added` and `export_removed`
say only what the file's own text establishes: that a name entered or left its
explicit export list while no wildcard could have supplied it. Resolving a
wildcard needs another file, which this analysis does not read, so a name change
next to a wildcard is reported as a declaration change instead. An `export *` and
the equivalent explicit names are therefore never reported as new public API.

### `test_weakening` (TypeScript, JavaScript, Python test files)

Counts are per file and syntactic. Assertion and expectation facts are emitted
only when the file exists on both sides and the count moved in the weakening
direction. A skip or expected-failure marker (`skip`, `xfail`, `xit`, …) in a
file that is new in the head is a new test, not a weakened one, and is reported
as `skip_marker_in_new_file` with `before: 0`. Focus markers (`.only`) suppress
the rest of the suite wherever they appear and keep one kind, `focus_marker_added`,
for new and existing files alike. `test_file_deleted` is the only fact about a
deleted file.

The distinction is made per file, not per test: in a file that exists on both
sides, a skip marker on a newly added test and a skip marker added to an
existing test both report `skip_marker_added`. Compare `before` and `after`
with the assertion counts to tell them apart; the tool does not guess.

| Kind | Subject | Meaning | `values` |
|---|---|---|---|
| `assertions_removed` | `assertions` | Fewer assertions in the head than in the base. | `before`, `after` |
| `expectation_loosened` | `weak_expectations` | More weak expectations than before. | `before`, `after` |
| `skip_marker_added` | marker name | A skip marker appears more often than before in a file that existed before. | `before`, `after` |
| `skip_marker_in_new_file` | marker name | A skip marker appears in a test file that is new in the head. | `before` (always 0), `after` |
| `focus_marker_added` | marker name | A focus marker appears more often than before. | `before`, `after` |
| `test_file_deleted` | `file` | A test-role file was deleted (any language). | none |

Assertions are `expect(…).matcher(…)`, `expect.poll(…).matcher(…)`,
`expect.soft(…).matcher(…)` and `assert…` calls in JavaScript and
TypeScript, and `assert` statements, `assert*` calls, `pytest.raises` and
`pytest.warns` in Python. Weak expectations are `toBeTruthy`, `toBeDefined`,
`expect.anything` and `expect.any` in JavaScript and TypeScript, and `assert True`
or `assertTrue(True)` in Python. Skip markers include `it.skip`, `test.todo`,
`xit`, `xdescribe`, `pytest.mark.skip`, `pytest.mark.skipif`,
`pytest.mark.xfail`, `pytest.skip`, `pytest.xfail`, `unittest.skip`,
`unittest.skipIf`, `unittest.skipUnless`, `unittest.expectedFailure` and
`self.skipTest` (an expected failure is treated as a skip: the test no longer
asserts a pass); focus markers are `it.only`, `describe.only`,
`fit` and `fdescribe`. `head_span` is set for a marker only when the file had none
of that marker before.

## Roles

Each changed path gets exactly one role, assigned by the first matching rule in
this order: `vendored`, `generated`, `lockfile`, `ci`, `test`, `manifest`,
`binary`, `docs`, `code`, `data`, `other`.

| Role | Examples |
|---|---|
| `vendored` | any directory named `vendor`, `node_modules`, `third_party`, `third-party`, `bower_components` |
| `generated` | directories `dist`, `generated`, `__generated__`; names containing `.min.` or `.generated.`; `*.pb.go`, `*_pb2.py` |
| `lockfile` | `package-lock.json`, `yarn.lock`, `pnpm-lock.yaml`, `Cargo.lock`, `poetry.lock`, `go.sum`, `uv.lock`, any `*.lock`, … |
| `ci` | files under a directory named `.github`, `.circleci` or `.buildkite` at any depth; `Dockerfile`, `.gitlab-ci.yml`, `azure-pipelines.yml` |
| `test` | directories `test`, `tests`, `__tests__`, `spec`, `specs`, `testing`, `__snapshots__`, `testdata`, `fixtures`, `__fixtures__`, `__mocks__`, `benches`, and camel-case source sets ending in `Test` or `Tests` (`integrationTest`); `test_*.py`, `*_test.go`, `*.test.*`, `*.spec.*`, `*Test.java`, `*.snap` |
| `manifest` | `package.json`, `Cargo.toml`, `pyproject.toml`, `go.mod`, `pom.xml`, pip requirements files (`requirements*.txt`, `requirements*.in`, or `.txt`/`.in` under a `requirements*/` directory), … |
| `binary` | images, fonts, archives, `.wasm`, `.class`, … (also under `docs`) |
| `docs` | `.md`, `.rst`, `.adoc`, `.txt`, `.mdx`, extensionless `AUTHORS`, `LICENSE`, `NOTICE`, `CHANGELOG` and similar, or any other non-binary file under `docs`, `doc`, `documentation` or `docs_src`. A documentation directory that encloses a test directory wins (`documentation/pages/testing/`); a test directory that encloses `docs` does not (`tests/docs/`). |
| `code` | a known source-language extension that is none of the above |
| `data` | `.json`, `.yaml`, `.toml`, `.xml`, `.csv`, `.svg`, … |
| `other` | everything else |

The rule set is versioned (`tool.rules.roles`); changing a rule changes the
version because it changes the facts. Classification is by path only, so it is a
heuristic: see [Limitations](../product/limitations.md).

### Production-code share

`summary.production_code_permille` is
`floor(1000 × lines(role = code) ÷ lines(all roles with known line counts))`, or
`null` when no line counts are known. Lines are the sum of added and deleted
lines. Files whose line counts are unknown (for example, binary files or files
dropped under a budget) are excluded from the denominator and counted separately
in `summary.lines_unknown_files`. The text view prints this value as a percentage
with one decimal.

## Compatibility

The `prisk-facts/1` schema is additive within major version 1:

- new optional fields, new fact kinds and new enum values for `role`,
  `disposition` and `reason` may appear in minor releases;
- consumers must ignore unknown fields and fact kinds;
- removing or renaming a field, changing a type or changing the meaning of an
  existing kind or value requires `prisk-facts/2` and a major release;
- fixing a detector so it reports different facts for the same input changes the
  detector version, is documented in the changelog and is a patch release; it
  does not change the schema version. Read `tool.rules` and `detector_version`
  to know which rules produced a document;
- fact ids embed the detector version and are not stable across releases.

See the [full policy](../architecture/overview.md#compatibility-policy).
