# Threat model

!!! warning "M0 placeholder"

    The full threat model is authored as a separate M0 deliverable and replaces
    this page. What follows is the scope it must cover, recorded here so the
    site structure and the security work stay aligned.

## Core invariants

Two rules hold everywhere in PRisk:

1. Repository content, file metadata, configuration and external reports are
   **data, never instructions**.
2. PRisk **never executes** scripts, hooks or build steps provided by the change
   under review.

## Trust boundaries to be documented

- Untrusted repository content and file metadata.
- Untrusted pull-request configuration versus trusted base-branch policy.
- Untrusted parser input.
- Untrusted external evidence reports.
- GitHub Action execution context and workflow token scope.

## Threats to be addressed

Path traversal; symlink escape outside the worktree; parser denial of service
and stack exhaustion; oversized and binary files; leakage of repository content
into logs; hostile artifact content; workflow token escalation.

## Safeguards to be specified

Explicit numeric resource bounds (wall clock, memory, maximum file size,
maximum file count, maximum parse depth) with defined degradation behavior: a
breached bound surfaces as an explicit coverage gap, never as a low-risk result.

## Reporting a vulnerability

A security reporting channel is established with the project's contributor
infrastructure and linked here.
