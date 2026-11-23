# Threat model

This document names the inputs PRisk treats as untrusted, the attacks those
inputs can carry, and the safeguards the engine needs. Some safeguards are
implemented; others remain design requirements. The table of resource
bounds below distinguishes proposed limits from enforced ones.

!!! note "Status"

    The invariants and trust boundaries below apply to the current engine.
    Input-size, report-count, and report-depth checks are implemented. The
    broader wall-clock, memory, and other numeric limits in
    [Resource bounds](#resource-bounds) remain proposed defaults. The security
    fixture list is a set of test targets, not a claim that all have shipped.

## Attacker and goals

The attacker is **the author of the change under review**. They control the
branch contents, file names and layout, file contents, commit metadata, and any
configuration or report files present in their branch. They may also be able to
open a pull request from a fork.

They are trying to achieve one of:

| Goal | Why it matters |
| --- | --- |
| **G1: Suppress findings** | Make a dangerous change look clean, or make analysis silently skip it. |
| **G2: Execute code** | Get PRisk, its parsers, or its CI job to run attacker-controlled code. |
| **G3: Escape the worktree** | Read or write files outside the checked-out repository. |
| **G4: Exfiltrate secrets** | Extract CI tokens, environment variables, or private repository content. |
| **G5: Escalate CI privileges** | Obtain a write-scoped token or push to protected refs. |
| **G6: Deny service** | Make analysis hang, exhaust memory, or never complete. |

G1 is the one specific to this tool, and the easiest to underestimate. A
scanner that can be made to say nothing is worse than no scanner, because its
silence is read as safety.

## Core invariants

Three rules hold everywhere in PRisk. Every safeguard below is an application
of one of them.

**I1: Content is data, never instructions.**
Repository contents, file and commit metadata, configuration files, and
external evidence reports are parsed as data. Nothing in them is ever
interpreted as a command, a path to execute, a template to expand, or an
instruction to a language model.

**I2: PRisk never executes the change under review.**
No build step, test, hook, script, plugin, formatter, or language server from
the branch under review is run. Analysis is static. A change cannot gain
execution by being analyzed.

**I3: Absence of analysis is never absence of risk.**
Skips, timeouts, bound breaches, parse failures, and unsupported constructs
must be visible. File-analysis gaps belong in `coverage.gaps`; missing or
invalid external reports belong in `report_gaps`. A failed analysis is never
presented as complete coverage. Native risk may still be low when an analyzer
records a gap; that gap must remain visible.

An attacker may make analysis fail, but the gap must be visible to the reader.

## Trust boundaries

| ID | Boundary | Trusted side | Untrusted side |
| --- | --- | --- | --- |
| **TB-1** | Repository content and metadata | PRisk process | File contents, names, paths, modes, symlinks, commit messages, author fields |
| **TB-2** | Configuration | Policy from the protected base branch | Configuration present in the candidate branch |
| **TB-3** | Parser input | PRisk process | Any byte sequence fed to a grammar or decoder |
| **TB-4** | External evidence | PRisk's own measurements | Coverage reports, SARIF, scanner output, any ingested artifact |
| **TB-5** | CI execution context | Workflow defined on the protected branch | Pull-request event payload, fork-provided refs, artifacts |

## Threats and safeguards

### TB-1: Repository content and metadata

| ID | Threat | Safeguard |
| --- | --- | --- |
| T-1.1 | Path traversal via `../` segments or absolute paths in diff entries | Resolve every path against the worktree root and reject any result outside it. Reject absolute paths outright. Validate after normalization, never before. |
| T-1.2 | Symlink escape: a symlink pointing outside the worktree, or a symlink loop | Never follow symlinks when reading content. Classify them by link target as metadata only. Detect cycles by depth bound. |
| T-1.3 | Path confusion from Unicode, case folding, NFC/NFD variants, or trailing dots and spaces | Compare paths as raw bytes. Never case-fold or normalize Unicode for a security decision. |
| T-1.4 | Special paths that mean something to tooling (`.git/`, `.github/workflows/`, `.gitattributes`) modified by the change | Treat these as content, never as configuration for this run. Changes to them are a finding, not an instruction. |
| T-1.5 | Hostile commit metadata with control characters or terminal escapes in messages and author fields, rendered into reports or logs | Escape on output. Treat metadata as opaque text at all times. |
| T-1.6 | Decompression bomb or pathological blob delivered as a diffed file | Apply the size bounds in [Resource bounds](#resource-bounds) before reading content into memory. |

### TB-2: Configuration

The central rule: **a pull request cannot weaken its own assessment.**

| ID | Threat | Safeguard |
| --- | --- | --- |
| T-2.1 | Candidate branch adds exclusions or ignore rules to hide changed files | Exclusions are policy. They are read only from the protected base branch. |
| T-2.2 | Candidate branch disables rules or lowers severities | Rule enablement and severity are policy. Candidate configuration cannot modify them. |
| T-2.3 | Candidate branch widens resource limits to make analysis time out | Bounds are policy. Candidate configuration cannot raise them, only observe them. |
| T-2.4 | Candidate branch redirects output, report paths, or evidence sources to attacker-chosen locations | Output destinations and evidence source paths are policy. |
| T-2.5 | Configuration references an external file, URL, or include that pulls in attacker content | No remote includes. Local includes resolve within the worktree and inherit the trust level of their source branch. |

**Current resolution rule.** The only file-based policy implemented today is
`.prisk-policy.json` for critical paths, read from an authenticated protected
base revision. Candidate configuration cannot relax it or change analyzer
limits. The engine can also receive path-classification overrides from its
caller; the CLI does not load a general configuration file. The snapshot's
fingerprint covers the effective trusted base policy and those caller-supplied
overrides. The broader exclusion and include rules above are requirements for
future configuration, not features of the current CLI.

If the base cannot be authenticated, PRisk does not apply the critical-path
policy. It records a coverage gap instead of trusting a local branch name.

### TB-3: Parser input

| ID | Threat | Safeguard |
| --- | --- | --- |
| T-3.1 | Deeply nested source that exhausts the stack during parsing | Enforce a maximum nesting depth. Prefer iterative traversal; where recursion is unavoidable, bound it explicitly. |
| T-3.2 | Input triggering superlinear parser behavior | A per-file parse timeout is proposed, not enforced yet. Keep inputs bounded and record parse failures; do not assume a time guarantee. |
| T-3.3 | Grammar crash or panic on malformed input | Isolate parsing so a failure degrades that file to "unparsed" and the run continues. Never let one file abort the assessment. |
| T-3.4 | Invalid UTF-8, mixed encodings, embedded NUL bytes, or BOM confusion | Validate encoding before parsing. Unparseable encoding is a coverage gap. |
| T-3.5 | Binary or minified content misdetected as source and fed to a grammar | Detect binary content and generated/minified files before parsing; classify without parsing. |
| T-3.6 | Grammar supply chain: a vendored grammar has its own license and provenance | Vendor grammars at pinned versions, record their licenses, and bundle them offline. No build-time fetching. |

### TB-4: External evidence

| ID | Threat | Safeguard |
| --- | --- | --- |
| T-4.1 | Forged report claims coverage or clean scans that never happened | Every piece of evidence records its source and trust level in the snapshot. External evidence never acquires the authority of a native measurement. |
| T-4.2 | Report asserts findings about files outside the changeset or outside the repository | Validate that referenced paths resolve inside the worktree; discard and record the rest. |
| T-4.3 | Malformed or hostile report structure with deep nesting, entities, or huge arrays | Reject XML DTDs/entities and enforce report-size, record-count, and nesting limits. A report parse timeout is still proposed. |
| T-4.4 | Report content injected into generated output | Escape on output. Report text is never interpolated into a command, path, or template. |
| T-4.5 | Missing evidence read as passing evidence | Absent evidence is an explicit evidence gap, never a satisfied check (I3). |

Explicit SARIF 2.1.0, LCOV line-coverage and JUnit XML common-subset imports
implement this boundary. They run offline and do not execute report-supplied
tools. The import is bounded to 8 reports, 5 MiB each, 20 MiB total, 4,096
records per report, 4,096 bytes per string and 20 levels of nesting. SARIF
uses the bundled official JSON schema; XML DTDs/entities are rejected. Only
repo-relative references to changed files are attached to file evidence;
outside paths, symlink redirection, unsupported forms and missing reports
produce report-level gaps. Report content hashes identify bytes, **not** the
Git revision scanned or the authenticity of any scanner. Passing external
results never override native risk or establish merge readiness.
Related untrusted findings are grouped only by validated changed path,
compatible report-specific identity and line, with one representative per
source. Co-location alone never multiplies severity or makes different
diagnostic families equivalent; group truncation is an explicit report gap.
Text rendering escapes control characters in revision labels, summaries and
paths so a report-controlled path cannot introduce a forged workflow log line.

### TB-5: CI execution context

The [in-repository review workflow](../examples/github-action.md#review-a-pr-in-this-repository)
runs from the protected default branch after PR CI or by manual PR-number
dispatch. It uses a read-only token and never checks out candidate code. The
composite `action.yml` cannot declare token `permissions:` or protect the
calling workflow file: a `pull_request` workflow definition can come from the
candidate merge commit. The composite Action rejects `pull_request_target`,
but using `pull_request` alone does not establish trusted workflow provenance.

| ID | Threat | Safeguard |
| --- | --- | --- |
| T-5.1 | Fork pull request obtains a write-scoped token | Analysis runs with `permissions: contents: read`. Nothing in the analysis path needs write access. |
| T-5.2 | `pull_request_target` used for convenience, executing trusted workflow with the fork's checkout | Do not use `pull_request_target` to analyze untrusted code. If a privileged step is ever required, it runs in a separate job that never checks out the candidate branch. |
| T-5.3 | Attacker-controlled content reaches the shell through workflow expression interpolation | Never interpolate event payload or repository content into `run:` blocks. Pass values through the environment and quote them. |
| T-5.4 | Workflow file in the candidate branch alters how analysis runs | The in-repository assessment uses `workflow_run` or manual dispatch from the protected default branch, not the candidate's `pull_request` workflow file. The composite Action cannot guarantee this for an external caller. |
| T-5.5 | Secrets or private repository content leak into logs or artifacts | Never log file contents. Logs carry paths, counts and timings. Snapshots carry findings, not source text beyond bounded, escaped excerpts. |
| T-5.6 | Malicious artifact or cache entry poisons a later run | Treat caches as untrusted input: key them on content, and never execute anything restored from them. |

## Resource bounds

Bounds are policy (T-2.3). The table separates limits enforced today from
proposals that still need measurement and implementation. Do not rely on a
proposed limit to stop hostile input.

| Bound | Value | Status | On breach |
| --- | --- | --- | --- |
| Total wall clock | 300 s | Proposed | Record every file left unanalyzed as a coverage gap |
| Peak memory | 1 GiB | Proposed | Abort with a coverage gap; never swap or retry unbounded |
| Per-file parse time | 2 s | Proposed | Record the file as unparsed |
| Maximum file size for native content analysis | 5 MiB | Enforced | Classify by metadata only and record a coverage gap |
| Maximum changed files analyzed | 5 000 | Proposed | Record remaining files as unanalyzed |
| Maximum syntax-tree walk depth | 500 | Enforced | Record the file as unparsed |
| Maximum symlink resolution depth | 0 (never followed for file content) | Enforced | Classify as a symlink; do not read its target |
| Maximum report JSON/XML nesting depth | 20 | Enforced | Record a report gap; archives are not imported |

For enforced bounds, a breach must produce an explicit gap. Proposed bounds
are not runtime guarantees yet.

## Security test fixtures

These are threat-focused fixture specifications, not a claim that every row
already has a complete integration test. Each should check both behavior and
the corresponding gap.

| ID | Fixture | Exercises |
| --- | --- | --- |
| F-1 | Diff entries with `../`, absolute paths, and normalized-to-escape paths | T-1.1 |
| F-2 | Symlink to `/etc/passwd`, symlink outside the worktree, mutual symlink loop | T-1.2 |
| F-3 | Paths differing only by case, Unicode normalization form, or trailing dot/space | T-1.3 |
| F-4 | Change that modifies `.github/workflows/`, `.gitattributes`, and `.git`-adjacent paths | T-1.4, T-5.4 |
| F-5 | Commit message and author containing ANSI escapes, control characters, and newlines | T-1.5 |
| F-6 | File of 5 MiB + 1 byte, and a highly compressible multi-GiB-on-expansion blob | T-1.6, bounds |
| F-7 | Candidate-branch config attempting to add exclusions, disable rules, raise bounds, and redirect output | T-2.1 to T-2.4 |
| F-8 | Config with a remote include and an include escaping the worktree | T-2.5 |
| F-9 | Source nested 10 000 levels deep | T-3.1, bounds |
| F-10 | Input with known superlinear parse behavior for each supported grammar | T-3.2 |
| F-11 | Truncated, invalid-UTF-8, NUL-embedded, and mixed-BOM source files | T-3.3, T-3.4 |
| F-12 | Binary file and minified bundle with source extensions | T-3.5 |
| F-13 | SARIF/coverage report referencing paths outside the repository | T-4.2 |
| F-14 | Report with XML entity expansion, 10⁶-element arrays, and deep nesting | T-4.3 |
| F-15 | Report whose text fields contain shell metacharacters and template syntax | T-4.4 |
| F-16 | Changeset breaching every bound at once | I3, all bounds |

F-16 is a proposed integration test for I3: a run that breaches multiple
bounds must report what it could not assess, not return a clean result.

## Out of scope

- **Compromise of the host or CI runner.** PRisk assumes its own execution
  environment is intact.
- **Malicious PRisk dependencies.** Addressed by supply-chain controls
  (pinned versions, license and advisory scanning) rather than by this model.
- **Correctness of findings.** A wrong risk score is a quality defect, not a
  security vulnerability, unless it results from attacker-controlled
  suppression (G1).
- **Confidentiality of the analysis itself.** PRisk assumes anyone who can read
  the snapshot is entitled to read the repository.

## Residual risk

Suppression by overwhelming volume remains possible: an attacker can submit a
changeset so large that most of it lands beyond the bounds. PRisk makes this
visible rather than preventing it. Whether a mostly-unassessed changeset is
acceptable is a policy decision, made at enforcement time, which is deliberately
separate from assessment.

## Reporting a vulnerability

See [`SECURITY.md`](https://github.com/LunaticConglomerateLLC/prisk/blob/main/SECURITY.md) in the
repository root.
