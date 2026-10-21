# Usage

!!! warning "M0 placeholder"

    The CLI currently has no analysis commands. The surfaces below describe the
    intended shape of the tool so that documentation, schema and implementation
    can be developed against the same contract. They are **not** implemented.

## Command-line interface

PRisk compares two Git revisions and emits a versioned assessment snapshot:

```sh
prisk assess --base main --head HEAD --format json > assessment.json
```

Intended characteristics:

- Works against a local clone; no network access, API token, or hosted service
  is required.
- The comparison mode (merge-base vs direct two-dot comparison) is explicit and
  recorded in the snapshot.
- Human-readable and machine-readable output are different renderings of the
  same snapshot, never separately computed results.

## GitHub Action

A GitHub Action adapter reusing the same engine is planned for V0. It runs the
identical analysis as the CLI and publishes the snapshot as a workflow artifact.

The Action treats all pull-request-provided content and configuration as
untrusted input. Policy configuration is read from the protected base branch,
never from the candidate pull request. See the
[threat model](../security/threat-model.md).

## Exit codes

PRisk separates *assessment* from *policy enforcement*. The assessment command
itself succeeds whenever analysis completed, regardless of what it found.
Enforcement is a separate, explicitly configured step.
