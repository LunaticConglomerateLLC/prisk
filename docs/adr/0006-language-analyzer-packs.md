# 0006. Language support through tree-sitter analyzer packs

- Date: 2026-12-12
- Status: accepted (2026-12-15)
- Deciders: maintainer agent

## Context

v4's native analysis covered Rust, Python and JavaScript only (`crates/prisk-engine/src/syntax.rs:83-97`); TypeScript, Go and Java files
were treated as unsupported while the headline stayed "low" in some cases, and the language list was hard-wired. The v1 pilot shows
language packs cannot cover most pull requests of a multi-language sample (six languages fully cover 182 of 241 PRs that touch any
programming language), so breadth is not the lever; the language-agnostic layer carries the product and packs are additive.

## Decision

Language analysis is delivered as **analyzer packs**: a pack = tree-sitter grammar (version pinned) + query or walker code + a declared
set of capabilities (definitions, test markers) + fixtures. **1.0 ships TypeScript/TSX, JavaScript and Python.** TypeScript is the
largest language on GitHub by contributors (Octoverse 2025), Python is second, and TypeScript/JavaScript and Python are about 57% and 17.5% of
the source files in agent-authored pull requests (AIDev-based study). Two unrelated grammar families shipping together is the minimum
that tests the abstraction. Rust and Go follow in 1.1; Java and others by demand.

A file whose language has no pack is a coverage gap with reason `unsupported_language`, never a silent skip; role, line counts and
manifest facts remain. Packs are compiled in; there is no runtime plugin loading in v1 (it would violate ADR 0004). Grammar upgrades
are explicit, versioned, and re-run the fixture and audit suites.

## Verified

All six candidate grammar crates (TypeScript, JavaScript, Python, Go, Rust, Java) parse sample sources with tree-sitter core 0.27.2;
TypeScript and Java report ABI 14, the others 15. Grammar crate staleness (`typescript` 0.23.2 and `java` 0.23.5, last published in
2024) is a tracked risk, checked by an ABI test in CI.

## Alternatives considered

- Six packs at 1.0 (previous proposal): more surface to prove for no evidence of demand.
- Per-language native parsers (swc, ruff, go/ast): more precise, but multiple heavy dependencies and heterogeneous determinism.
- LSP servers: executes language tooling on untrusted code; rejected by ADR 0004.

## Consequences

- Adding a language is a data-plus-queries task, bounded in cost.
- The report states the count of unanalysed changed lines by disposition, so a Rust or Go PR is visibly "inventory only".

## Revision notes (accepted 2026-12-15)

- The tracked risk "grammar crate staleness" materialised in the external trial ([study 003](../research/study-003-external-trial.md)):
  `tree-sitter-typescript` 0.23.2, the latest official release, does not parse variance modifiers on type parameters
  (`interface X<out T>`), so every file that uses them is a `parse_error` gap. 22 of the last 50 commits of a large TypeScript
  library were affected. The decision stands (a gap, never a silent skip), but a consumer should expect TypeScript coverage to be
  lower than the pack's name suggests until the grammar is replaced or patched; the replacement path is a reviewer question, not decided here.
