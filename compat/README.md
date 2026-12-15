# Compatibility baselines

Frozen snapshots of the public contract for the `v1` line (ADR 0009): the
JSON Schema, golden output documents and the CLI surface. `cargo test -p
prisk-cli --test compat` checks the current build against them and
`scripts/check-compat.sh` verifies they have not been edited.

They are re-frozen only by the release process, by regenerating `SHA256SUMS`
in the same commit that makes a deliberate, versioned contract change. An
ordinary change must not touch them.
