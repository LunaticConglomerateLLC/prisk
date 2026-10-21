<!--
Keep this short. The diff says what changed; this says why, and what you did
to convince yourself it works.
-->

## What and why

<!-- The problem or need behind the change, not a restatement of the diff. -->

## Verification

<!--
What you ran and what it showed. "Tests pass" is weaker than naming the test
that now fails without the change. For behaviour that cannot be unit tested,
say how you exercised it.
-->

## Checklist

- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --all-features` and `cargo test --workspace --all-features` pass
- [ ] `cargo deny --all-features check` passes if dependencies changed
- [ ] Documentation updated, and `mkdocs build --strict` passes if `docs/` changed
- [ ] `CHANGELOG.md` entry added under `## [Unreleased]` if the change is user-visible
- [ ] No registry, proxy or mirror configuration, and no environment-identifying detail, added anywhere
- [ ] Any new third-party GitHub Action is pinned to a verified commit SHA

## Security-relevant changes

<!--
Delete this section if it does not apply. If the change touches path
handling, parsing, configuration trust, external evidence ingestion or the
Action, say which trust boundary in docs/security/threat-model.md it affects
and how the invariants still hold — in particular that failed or skipped
analysis still surfaces as an explicit coverage gap.
-->
