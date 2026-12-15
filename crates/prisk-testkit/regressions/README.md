# Regression inputs for the robustness targets

One directory per target (`source`, `manifest`, `pairing`, `paths`, `assess`).
Each file is an input that broke, or nearly broke, that target, kept byte for
byte as the fuzzer wrote it: the first byte is the selector. `cargo test`
replays every file (`tests/robustness.rs`).

To keep a new finding, copy the file from `fuzz/artifacts/<target>/` into
`regressions/<target>/` under a name that says what it does, and fix the defect
in the same change. See `docs/architecture/fuzzing.md`.

| File | Found | Defect |
|---|---|---|
| `source/python-16384-nested-calls` | smoke test | The Python signal pass walked to the parent of every call node, which is linear in depth, so a file of nested calls took quadratic time. |
