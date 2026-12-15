#!/usr/bin/env python3
"""Performance gate (acceptance criterion A7).

Builds a repository whose head changes FILES source files by LINES lines in
total, runs `prisk facts` over it RUNS times and fails when the 95th percentile
wall time or the peak resident set exceeds the budget, or when any run does not
exit 0.

    scripts/bench-perf.py --bin target/release/prisk
"""

import argparse
import math
import os
import resource
import subprocess
import sys
import tempfile
import time

GIT_ENV = {
    "GIT_CONFIG_GLOBAL": os.devnull,
    "GIT_CONFIG_SYSTEM": os.devnull,
    "GIT_CONFIG_NOSYSTEM": "1",
    "GIT_AUTHOR_NAME": "Bench",
    "GIT_AUTHOR_EMAIL": "bench@example.invalid",
    "GIT_COMMITTER_NAME": "Bench",
    "GIT_COMMITTER_EMAIL": "bench@example.invalid",
}


def git(repo, *args):
    env = {**os.environ, **GIT_ENV}
    subprocess.run(["git", *args], cwd=repo, env=env, check=True, capture_output=True)


def build_repo(repo, files, lines):
    per_file = max(1, lines // files)
    git(repo, "init", "--quiet", "--initial-branch=main")
    os.makedirs(os.path.join(repo, "src"))

    def body(index, generation):
        out = []
        for n in range(per_file):
            out.append(f"export function f{index}_{n}_{generation}(a: number): number {{ return a + {n}; }}")
        return "\n".join(out) + "\n"

    for i in range(files):
        with open(os.path.join(repo, "src", f"m{i}.ts"), "w") as handle:
            handle.write(body(i, 0))
    git(repo, "add", ".")
    git(repo, "commit", "--quiet", "-m", "base")
    git(repo, "branch", "base")
    for i in range(files):
        with open(os.path.join(repo, "src", f"m{i}.ts"), "w") as handle:
            handle.write(body(i, 1))
    git(repo, "commit", "--quiet", "-am", "head")


def rss_mib(ru_maxrss):
    # Linux reports kibibytes, macOS bytes.
    return ru_maxrss / (1024 * 1024) if sys.platform == "darwin" else ru_maxrss / 1024


def run_once(binary, repo):
    start = time.perf_counter()
    with open(os.devnull, "wb") as sink:
        child = subprocess.Popen(
            [binary, "facts", "--base", "base", "--head", "HEAD", "--repo", repo],
            stdout=sink,
            stderr=sink,
        )
        _, status, usage = os.wait4(child.pid, 0)
    elapsed = time.perf_counter() - start
    code = os.waitstatus_to_exitcode(status)
    return elapsed, rss_mib(usage.ru_maxrss), code


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", required=True)
    parser.add_argument("--files", type=int, default=500)
    parser.add_argument("--lines", type=int, default=20000)
    parser.add_argument("--runs", type=int, default=20)
    parser.add_argument("--max-p95", type=float, default=2.0, help="seconds")
    parser.add_argument("--max-rss-mib", type=float, default=512.0)
    args = parser.parse_args()

    if not os.access(args.bin, os.X_OK):
        print(f"✖ not an executable: {args.bin}", file=sys.stderr)
        return 2
    binary = os.path.abspath(args.bin)

    with tempfile.TemporaryDirectory() as tmp:
        repo = os.path.join(tmp, "repo")
        os.makedirs(repo)
        build_repo(repo, args.files, args.lines)
        results = [run_once(binary, repo) for _ in range(args.runs)]

    failures = [code for _, _, code in results if code != 0]
    if failures:
        print(f"✖ prisk exited with {failures[0]} on {len(failures)} of {args.runs} runs", file=sys.stderr)
        return 1

    times = sorted(t for t, _, _ in results)
    p95 = times[min(len(times) - 1, math.ceil(0.95 * len(times)) - 1)]
    peak = max(r for _, r, _ in results)
    print(f"{args.files} files, {args.lines} lines, {args.runs} runs: p95 {p95:.3f}s (max {args.max_p95}s), peak RSS {peak:.1f} MiB (max {args.max_rss_mib})")
    if p95 > args.max_p95 or peak > args.max_rss_mib:
        print("✖ performance budget exceeded", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
