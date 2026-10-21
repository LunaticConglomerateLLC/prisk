# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

The assessment snapshot schema is versioned **separately** from the binary.
Schema changes are listed under their own heading so downstream consumers can
track the contract without reading release notes for the tool.

## [Unreleased]

### Schema

- Assessment snapshot schema `0.1.0` defined as versioned Rust types in
  `prisk-engine::snapshot`, round-trip tested against JSON. Nothing in the
  engine populates one from a real comparison yet.

### Added

- Rust workspace, pinned toolchain, deny-by-default lint posture and CI.
- Threat model covering five trust boundaries, numeric resource bounds, and
  sixteen named security fixtures for the engine to be tested against.
- MkDocs documentation site, built with `--strict` on every pull request and
  published from `main`.
- Backend evaluation: git2 selected as the Git backend, Tree-sitter confirmed
  as the syntax foundation.
- Supply-chain policy enforced in CI via `cargo-deny` (licences, advisories,
  bans, sources).
- Release workflow producing checksummed binaries for Linux, macOS and
  Windows, and publishing both crates to crates.io.
- Contributor documentation: contributing guide, code of conduct, security
  policy, agent guidance, and issue and pull request templates.
- Conventional Commits enforced by a dependency-free shell validator, wired
  into an opt-in `commit-msg` hook and a CI job that checks every commit in a
  pull request.

### Notes

No change-intelligence features exist yet. The engine and CLI are
placeholders.

[Unreleased]: https://github.com/LunaticConglomerateLLC/prisk/commits/main
