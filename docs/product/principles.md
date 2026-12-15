# Principles

These principles are the product contract. Each is backed by an architectural
decision record in the [ADR index](../adr/README.md).

1. **Observations, not scores.** PRisk reports what changed, with evidence. It
   does not combine observations into a number or a verdict.
2. **Absence of analysis is never absence of risk.** Every changed path appears
   in the ledger exactly once. Anything skipped, unsupported, too large, over
   budget or unparsable is a visible *gap*. A clean-looking result never means
   "nothing was found" when the truth is "nothing was examined".
3. **Determinism.** The same repository objects, the same revisions and the same
   PRisk version yield byte-identical output. Limits count work, never time.
   Output contains no timestamps, host names, absolute paths or random values.
4. **The change under review is data.** PRisk never builds, tests, runs hooks or
   executes any content of the analysed revision, never starts a `git`
   subprocess and never touches the network. The only process it starts is a
   copy of itself that enforces the wall-clock limit.
5. **Explainable and traceable.** Every fact names its detector, detector
   version, file, subject and, where applicable, source line spans on each side.
6. **Explicit compatibility.** The CLI, exit codes and the `prisk-facts/1`
   schema are public contracts, versioned under Semantic Versioning 2.0.0.

See [Determinism](../architecture/determinism.md) and
[Security](../architecture/security.md) for how these are enforced.
