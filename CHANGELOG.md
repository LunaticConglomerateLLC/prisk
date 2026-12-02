# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

The assessment snapshot schema is versioned **separately** from the binary.
Schema changes are listed under their own heading so downstream consumers can
track the contract without reading release notes for the tool.

## Unreleased

### Added

- Added a metadata-only, deterministic public-review activity sampler that pins
  Git revisions before recorded independent human feedback and exposes missing
  or ambiguous histories as gaps, not routine-review labels.
- Recorded the fixed 750-PR public-review metadata cohort with 537 pinned
  comparisons and explicit acquisition gaps before assessment; no accuracy
  claim follows from sample counts alone.
- Published the matched descriptive public-review activity results for 537
  pinned comparisons, with explicit project and coverage gaps, per-project
  and pooled risk/load/size strata, denominators, and Wilson intervals; these
  observations do not calibrate risk or establish false-positive rates.
- Added bounded observational assessment shards and paired per-repository review
  activity tables with an explicit same-case size baseline and unknown-case
  coverage; the tables do not estimate false-positive rates.
- Added a historical blind reviewer pilot packet and offline study helper that requires
  independent, consented ratings before freezing development thresholds or
  reporting holdout rates. No measured false-positive rates are claimed without
  those ratings.
- A reproducible, public-PR metadata sample across three licensed projects
  for that uncompleted reviewer pilot; selection is independent of PRisk output and
  carries no reviewer labels or accuracy claims.
- Added a development-only offline evaluation intake tool for pinned Git
  comparisons. It collects full snapshots and explicit gaps in development
  and holdout or observational shards without assigning reviewer labels or claiming measured
  false-positive rates.

### Fixed

- Bind manual release checks, builds, and crate publication to the verified
  tag commit rather than the workflow-dispatch ref; validate version input
  before using it in shell commands.
- Use GitHub's comment-ID endpoint when updating or removing PRisk bot comments,
  and report only bounded API operation and failure categories on publishing errors.
- Resume the fixed public-review sample from private integrity-checked
  checkpoints, and fail visibly on GitHub transport or quota outages rather
  than recording them as case-specific review-history gaps.
- Exclude incomplete native measurements from both observational PRisk and
  matched size-baseline outcome tables, instead of treating a missing Git blob
  as a measured zero-line comparison; count the coverage exclusions.
- Preserve a no-calibration outcome when study development cases cannot justify
  a threshold, and reject frozen thresholds that differ from development data.
- Validate study gap counts against full snapshots and break out paired pilot
  rates by project and explicit coverage status without hiding missing data.
- Stop trusted collection subprocess groups when the parent exits but a child
  still holds stdout open, instead of waiting for that child to finish.
- Exclude repeated base/head Git comparisons from the public PR sample before
  assigning study splits, replacing them by the next PR in the frozen ranking.
- On POSIX systems, stop timed-out or oversized offline evaluation subprocess
  groups so a child holding stdout cannot delay collection beyond its per-case
  timeout.
- Pass the repository explicitly when Release Please dispatches tagged
  documentation from a job without a checkout.

### Changed

- Refocused the published manual on reviewer and CLI workflows, kept maintainer
  procedures out of the site and search, and replaced current-release numbers
  in user entry points with links that follow the published release.
- Trusted in-repository assessments can optionally publish a bounded,
  revision-bound PR comment from a separate write-scoped job when maintainers
  set `PRISK_PR_COMMENT_ENABLED=true`. The default remains the read-only
  Actions summary; failed or stale reruns invalidate prior bot comments.
- Independently opt in to reserved `prisk:risk-medium`, `prisk:risk-high` and
  `prisk:analysis-gap` PR labels with `PRISK_PR_LABELS_ENABLED=true` after
  creating the labels; missing reports count as an analysis gap, not as success.
  Failed, stale and disabled runs remove only these reserved labels.
- Refreshed the PRisk manual with tabbed navigation, improved search and edit
  controls, and a landing page with direct links to the core guides and trust
  model. The repository header now uses the GitHub icon.
- Documentation publishing moves from GitHub Pages to a Cloudflare Worker
  mounted at `https://wearelunatic.com/prisk/`; pull requests still run strict
  documentation builds without deploying. Publication now follows `v*` release
  tags (including Release Please-created tags), with manual redeployment from
  a tag ref after a successful strict build instead of publishing on `main`.
- Updated current-release documentation and crate READMEs for the published
  3.0.0 release and its optional report inputs. Added a PR-head CLI walkthrough,
  a faithful text-output example, and instructions for finding the trusted
  in-repository review or rerunning it manually.
- `coverage.analyzed_files` now excludes changed paths with native file-specific
  gaps instead of counting every changed path as fully analyzed; assessment-wide
  gaps remain visible without reducing unrelated file counts.
- SARIF passing and informational results no longer become review concerns
  based on their level alone; external evidence now preserves both result kind
  and level, including failures with level `none`.
- External report input lists stop at eight entries and emit one explicit
  coverage gap when more are supplied, regardless of the excess count.
- Refreshed published-release and security documentation, clarified which
  safeguards are implemented, and linked the manual from the crate metadata
  and usage guides.
- External report findings now correlate conservatively by changed path,
  diagnostic identity and line without inflating native risk. Text priorities
  show bounded unverified source references; untrusted control characters in
  rendered paths and summaries are escaped.
- Crate publication metadata now identifies LunaticConglomerateLLC as the
  publisher and restricts publication to crates.io.
- Risk summaries now reflect the final severity when contextual, contract,
  reversibility, complexity or test-weakening signals raise it above the path
  baseline.
- The Action writes JSON snapshots outside the analyzed checkout and returns
  an absolute path that can be uploaded from the calling job.
- Public re-exports, decorated Python definitions and `__all__` now surface
  explicit contract coverage gaps; commented Terraform declarations no longer
  produce resource-removal warnings, and malformed SQL content reports a gap.
- The CLI and Action can authenticate a protected GitHub base branch before
  applying critical-path policy; failed verification remains a visible gap.
  Ranked text output no longer claims the snapshot JSON contains its separate
  per-file presentation list.
- Local ref comparisons no longer treat a caller-provided base policy as
  protected; critical-path policy requires an authenticated caller attestation,
  and unverified comparisons surface a coverage gap.
- Destructive and public-contract findings now raise the corresponding file's
  review priority, and added public declarations and JSON schemas produce
  contract evidence.
- Release Please proposes versioned release pull requests from Conventional
  Commits. Once merged, it creates a draft GitHub release; the publishing
  workflow checks CI on the tagged commit before shipping checksummed binaries
  and publishing both crates.
- Updated all third-party GitHub Actions to their verified latest releases,
  pinned by upstream commit SHA.

### Fixed

- Trusted pull request reviews now authenticate Git-object fetches in private
  repositories with the runner's GitHub CLI, without storing a token in the
  repository or checking out candidate content.
- Manual PR reviews now assess the freshly authenticated protected-branch tip
  when the PR API reports an older base SHA. Automatic reviews still require
  their CI base SHA to match that tip and fail visibly if it has moved.

### Schema

- `0.4.0`: added report provenance, report-level gaps and correlation groups
  without changing existing dimensions; older snapshots deserialize with
  empty defaults for these fields.
- Assessment snapshot schema `0.1.0` defined as versioned Rust types in
  `prisk-engine::snapshot`, round-trip tested against JSON.
- `0.2.0`: added `mode: "staged"` for comparing the index against `HEAD`.
  Its `head.resolved_sha` is Git's own all-zero "no object" sentinel, since
  the index is not a commit.
- `0.3.0`: added `assessment.risk_severity` and
  `assessment.review_load_tier` — structured ordinal values alongside the
  existing free-text summaries, so two snapshots can be compared for a
  material change without parsing prose.

### Added

- A read-only in-repository PRisk review workflow runs trusted assessment code
  after pull-request CI or on a reviewer-supplied PR number. It analyzes Git
  objects without checking out or executing the candidate and writes a bounded
  result to the Actions job summary.

- Optional offline imports of SARIF 2.1.0, LCOV line coverage and JUnit XML
  test results through repeatable CLI flags and explicit Action inputs. External
  findings have content-derived report IDs, untrusted provenance and explicit
  report-level gaps on missing, invalid, unsupported or bounded-out data.
- Protected-base critical-path policy and bounded local path-history signals;
  missing policies or incomplete history produce explicit coverage gaps.
- Public-contract shape signals for top-level Rust `pub` items, named
  JavaScript exports, conventionally public Python declarations, and JSON
  Schema files (including event schemas).
- Reversibility signals for new destructive SQL statements and removed
  Terraform resource declarations. Findings warn that reverting source does
  not restore persistent data or infrastructure state.
- `prisk assess`: compares two revisions or the staged index against `HEAD`
  and emits a versioned assessment snapshot as compact text or JSON, with no
  network access, API token, or hosted service required.
- Git change acquisition (`git2`): revision resolution, merge-base and
  two-dot comparison, rename detection, submodule boundaries by file mode,
  binary detection, and per-file line-level addition/deletion counts.
- Path-based change classification into nine roles (production, tests,
  docs, config, infra, database, dependencies, generated, unknown), with a
  documented precedence order and a minimal override syntax accepted from
  the candidate branch per `decision-16`.
- Universal risk and review-load indicators: both dimensions aggregate
  per-file signals by maximum, not average, so a single high-severity
  finding is never diluted by surrounding low-risk changes. Every numeric
  fact is recorded as measured evidence; every severity judgment as
  heuristic evidence pending empirical calibration.
- Syntax-aware complexity (`prisk-engine::syntax`): per-function cyclomatic
  and cognitive complexity, before and after, for Rust, Python and
  JavaScript — the same three grammars validated in `decision-19`. Always
  raises review load on a significant increase; raises risk only in
  combination with an already-elevated classified role, merged by maximum
  like every other dimension. Every unsupported extension, binary file,
  oversized blob, symlink and parse failure is an explicit coverage gap,
  never a silent skip, consistent with the threat model's "absence of
  analysis is never absence of risk" invariant.
- Test weakening (`prisk-engine::test_weakening`): detects a removed test, a
  newly disabled test (`#[ignore]`, `@pytest.mark.skip`, `it.skip`, and
  equivalents), or an assertion-count decrease in a still-present test, for
  the same three languages. Not gated by a file's classified role — Rust's
  idiomatic `#[cfg(test)] mod tests { ... }` lives inside the production
  file it tests, which a path-based role would miss. Reports weakening as a
  measured fact, never as a claim that remaining tests are inadequate.
- Review readiness: reports whether verification evidence accompanies the
  sensitive parts of a changeset, distinguishing **missing** (no
  test-related change anywhere in the changeset) from **unavailable** (tests
  were touched, but whether they exercise the changed code or pass cannot be
  determined from Git content alone — CI/coverage evidence is not ingested
  yet). Correlates at the changeset level, not file-to-file, since guessing
  a project's test-naming convention risks a false "missing" finding. Never
  a merge-readiness claim; computed entirely independently of risk.
- Declared AI agent provenance (`prisk-engine::provenance`): reads commit
  trailers, author/committer identity, and an optionally supplied actor
  (e.g. GitHub Actions' `GITHUB_ACTOR`) for an explicitly declared
  AI-assistant marker, distinguishing it from a conventional automation bot
  (GitHub's `[bot]` suffix convention). Evidence only — never a dimension
  and never a risk penalty, since this project does not infer AI authorship
  from code style and detecting one does not rank a changeset.
- Change coherence (`prisk-engine::coherence`): reports how scattered or
  clustered a changeset is, from two independent structural signals over
  changed paths alone — common directory-prefix depth and filename-stem
  relatedness (catching a feature and its test living in different
  top-level directories, which a directory-only proxy would miss) —
  combined by maximum like every other dimension. A structural heuristic,
  never a judgment about whether a change should have been scoped
  differently.
- `prisk compare` (`prisk-engine::compare`): compares two assessment
  snapshots across PR revisions — e.g. a prior CI run on the same pull
  request against the current one — for a material risk or review-load
  change, by their structured severity/tier rather than by diffing
  free-text summaries. Only a changed dimension is shown; an unchanged one
  is omitted rather than reported as "unchanged". Refuses to compare across
  an incompatible schema major version rather than guessing.
- GitHub Action (`action.yml`): a composite action wrapping the same
  `prisk` binary, so the Action and the CLI share one code path. Writes
  the assessment to the workflow summary and exposes the JSON snapshot
  path as an output. Needs nothing beyond `contents: read`, and does not
  bundle an `actions/upload-artifact` step — every third-party action in
  this repository is pinned to a personally verified commit SHA, and there
  is no `gh`-CLI equivalent for workflow-run artifact upload. Documented
  usage requires `pull_request`, never `pull_request_target`.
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

### Fixed

- Review load no longer treats an arbitrarily large batch of pure,
  zero-diff renames as perpetually trivial. The file-count tier previously
  excluded such renames entirely, with no floor, so a 100-file rename and a
  100,000-file rename scored identically — found by the indicator benchmark
  and recorded as an open question in `decision-18` before this fix.
  `tier_by_pure_renames` now applies a floor instead of a full exclusion
  (small beyond 50 renames, medium beyond 500), merged by the same maximum
  rule every other aggregation in this engine uses.

### Security

- Upgraded `libz-sys` to `1.1.31`, fixing
  [RUSTSEC-2026-0418](https://rustsec.org/advisories/RUSTSEC-2026-0418): the
  build script of `libz-sys <= 1.1.30` could print the full build
  environment, including any secrets present, to its stdout when compiled
  with `cc >= 1.6.0`. No build with the vulnerable version ran against
  secret-bearing environments in this project's CI; caught by `cargo-deny`
  on the first pull request it ran against.

### Notes

Coherence is not implemented yet; the assessment snapshot reports it as
explicitly unimplemented rather than a fabricated value. The GitHub Action
is implemented but cannot yet be referenced with `uses: owner/repo@<tag>` —
no release has been cut.

## [4.0.0](https://github.com/LunaticConglomerateLLC/prisk/compare/v3.2.0...v4.0.0) (2026-12-02)


### Features

* **eval:** document public review activity and refresh manual ([#25](https://github.com/LunaticConglomerateLLC/prisk/issues/25)) ([babf238](https://github.com/LunaticConglomerateLLC/prisk/commit/babf2381bb8a10da10a38225d7cac2cc41da96e9))


### Bug Fixes

* **ci:** harden v4 release and PR publishing ([#27](https://github.com/LunaticConglomerateLLC/prisk/issues/27)) ([1743070](https://github.com/LunaticConglomerateLLC/prisk/commit/17430706d00f46b1821ad84993d375411e62bc13))

## [3.2.0](https://github.com/LunaticConglomerateLLC/prisk/compare/v3.1.0...v3.2.0) (2026-11-30)


### Features

* add opt-in PR comments and assessment labels ([#23](https://github.com/LunaticConglomerateLLC/prisk/issues/23)) ([c56830a](https://github.com/LunaticConglomerateLLC/prisk/commit/c56830a5b72857dd9976fc5085606cbbf46fb106))

## [3.1.0](https://github.com/LunaticConglomerateLLC/prisk/compare/v3.0.0...v3.1.0) (2026-11-29)


### Features

* **ci:** assess pull requests from trusted workflow ([#18](https://github.com/LunaticConglomerateLLC/prisk/issues/18)) ([1e9d61c](https://github.com/LunaticConglomerateLLC/prisk/commit/1e9d61cd7045985f291ccaa76ea06fe046513ce4))


### Bug Fixes

* **ci:** accept release-please changelog heading format ([4f5a1df](https://github.com/LunaticConglomerateLLC/prisk/commit/4f5a1df6785b346479d1c57e8b852773565f7b77))
* **ci:** use verified protected base for manual review ([#19](https://github.com/LunaticConglomerateLLC/prisk/issues/19)) ([9d89833](https://github.com/LunaticConglomerateLLC/prisk/commit/9d8983387541f1df42392f4866db7f5641dd9801))
* publish on tags ([#21](https://github.com/LunaticConglomerateLLC/prisk/issues/21)) ([87f8d42](https://github.com/LunaticConglomerateLLC/prisk/commit/87f8d424cddd7f19f7b070e6677fb774fa1ab23a))

## [3.0.0](https://github.com/LunaticConglomerateLLC/prisk/compare/v2.0.0...v3.0.0) (2026-11-15)


### ⚠ BREAKING CHANGES

* add interoperable report evidence ([#13](https://github.com/LunaticConglomerateLLC/prisk/issues/13))

### Features

* add interoperable report evidence ([#13](https://github.com/LunaticConglomerateLLC/prisk/issues/13)) ([da248c4](https://github.com/LunaticConglomerateLLC/prisk/commit/da248c4dcdf170dc4098d62d6580aecac52d1dc1))


### Bug Fixes

* releases are not drafts ([836ad58](https://github.com/LunaticConglomerateLLC/prisk/commit/836ad580c73bef239eeea81fb5e7ead637fa997c))

## [2.0.0](https://github.com/LunaticConglomerateLLC/prisk/compare/v2.0.0...v2.0.0) (2026-11-15)


### ⚠ BREAKING CHANGES

* risk analysis ([#7](https://github.com/LunaticConglomerateLLC/prisk/issues/7))
* **ci:** automate releases with release please ([#5](https://github.com/LunaticConglomerateLLC/prisk/issues/5))

### Features

* **ci:** automate releases with release please ([#5](https://github.com/LunaticConglomerateLLC/prisk/issues/5)) ([fa8d350](https://github.com/LunaticConglomerateLLC/prisk/commit/fa8d350e7c5fb0ae0995084ae6fa80ceb70529a9))
* risk analysis ([#7](https://github.com/LunaticConglomerateLLC/prisk/issues/7)) ([3b0071a](https://github.com/LunaticConglomerateLLC/prisk/commit/3b0071abb47b20d3a0ad85799ee6f4ea9452fbdc))


### Bug Fixes

* crates publish configuration ([9336907](https://github.com/LunaticConglomerateLLC/prisk/commit/933690742ab9f9c2bc8b8007f50339fdfc6d66a1))
* release please ([7858a83](https://github.com/LunaticConglomerateLLC/prisk/commit/7858a83e779d3d8d533e9d991d577851d87c5613))
* releases are not drafts ([5fdb17d](https://github.com/LunaticConglomerateLLC/prisk/commit/5fdb17d438fd10ea7d658741dde0c96c3bb6e910))
* **risk:** align summary with final severity ([#9](https://github.com/LunaticConglomerateLLC/prisk/issues/9)) ([cd3037a](https://github.com/LunaticConglomerateLLC/prisk/commit/cd3037ad17b42aaacc52c92a7a5082a554ad1f89))


### Miscellaneous Chores

* release 2.0.0 ([8b7b2b9](https://github.com/LunaticConglomerateLLC/prisk/commit/8b7b2b9aac1212cf55c35f0901b1aba3e76877f7))

## [2.0.0](https://github.com/LunaticConglomerateLLC/prisk/compare/v2.0.0...v2.0.0) (2026-11-14)


### Bug Fixes

* release please ([7858a83](https://github.com/LunaticConglomerateLLC/prisk/commit/7858a83e779d3d8d533e9d991d577851d87c5613))


### Miscellaneous Chores

* release 2.0.0 ([8b7b2b9](https://github.com/LunaticConglomerateLLC/prisk/commit/8b7b2b9aac1212cf55c35f0901b1aba3e76877f7))

## [2.0.0](https://github.com/LunaticConglomerateLLC/prisk/compare/v1.0.0...v2.0.0) (2026-11-14)


### ⚠ BREAKING CHANGES

* risk analysis ([#7](https://github.com/LunaticConglomerateLLC/prisk/issues/7))

### Features

* risk analysis ([#7](https://github.com/LunaticConglomerateLLC/prisk/issues/7)) ([3b0071a](https://github.com/LunaticConglomerateLLC/prisk/commit/3b0071abb47b20d3a0ad85799ee6f4ea9452fbdc))


### Bug Fixes

* **risk:** align summary with final severity ([#9](https://github.com/LunaticConglomerateLLC/prisk/issues/9)) ([cd3037a](https://github.com/LunaticConglomerateLLC/prisk/commit/cd3037ad17b42aaacc52c92a7a5082a554ad1f89))

## 1.0.0 (2026-11-03)


### ⚠ BREAKING CHANGES

* **ci:** automate releases with release please ([#5](https://github.com/LunaticConglomerateLLC/prisk/issues/5))

### Features

* **ci:** automate releases with release please ([#5](https://github.com/LunaticConglomerateLLC/prisk/issues/5)) ([fa8d350](https://github.com/LunaticConglomerateLLC/prisk/commit/fa8d350e7c5fb0ae0995084ae6fa80ceb70529a9))

## [0.0.0] - development baseline

This is the unreleased starting version used by Release Please, not a
published release. Review and move the curated Unreleased notes into the
first generated release entry when reviewing the first release pull request.

[Unreleased]: https://github.com/LunaticConglomerateLLC/prisk/commits/main
