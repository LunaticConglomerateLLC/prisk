# External trial

Reproducible read-only trial behind
[`docs/research/study-003-external-trial.md`](../../docs/research/study-003-external-trial.md)
(study `study-003`): run the `prisk` CLI over real changesets of two public
repositories that were not part of the v1 pilot, and record outputs, timing,
coverage gaps and classification behaviour.

Requirements: Python 3.12 (standard library only), `git`, a release build of
`prisk` (`cargo build --release`).

```sh
git clone --no-tags https://github.com/pallets/flask.git "$TRIAL/flask"
git clone --no-tags https://github.com/colinhacks/zod.git "$TRIAL/zod"
git -C "$TRIAL/flask" checkout --detach 49943b5a94413a530761350f04e896f76e8d620e
git -C "$TRIAL/zod"   checkout --detach 3202cedf255f9cb1df1b790ae481b8aa04009813
python trial.py --prisk ../../target/release/prisk \
  --repo flask="$TRIAL/flask" --repo zod="$TRIAL/zod" --out results.json
```

For each repository the runner analyses the last 50 first-parent commits (base
`<commit>^1`, which covers both squash and merge landings) and the ranges
`HEAD~N..HEAD` for N in 10, 25, 50, 100, 250, 1000. Every changeset is analysed
twice in JSON (byte comparison), once in text (checks that gaps are listed), and
three more times for timing.

Nothing inside the repositories is built, executed or modified: a marker file
and `find -newer` plus `git status --porcelain` prove it, and the result records
`files_modified_during_trial` and `status_porcelain_empty`. `results.json` is the
record the study cites; it holds paths, commit ids and derived counts only.
Timings were taken on one macOS arm64 machine and are indicative, not a benchmark.
