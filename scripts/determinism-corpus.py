#!/usr/bin/env python3
"""Generated determinism corpus (acceptance criterion A1).

Builds a fixed history of CHANGESETS commits (fixed identity, dates and
content; a private LCG instead of `random`, so the history is identical on every
platform), runs `prisk facts` for every consecutive pair RUNS times, fails when
any pair does not yield identical bytes across runs, and writes the outputs to
<out>/corpus.ndjson. Every supported platform must produce an identical file.

    scripts/determinism-corpus.py --bin target/release/prisk --out corpus/Linux
"""

import argparse
import os
import subprocess
import sys
import tempfile

GIT_ENV = {
    "GIT_CONFIG_GLOBAL": os.devnull,
    "GIT_CONFIG_SYSTEM": os.devnull,
    "GIT_CONFIG_NOSYSTEM": "1",
    "GIT_AUTHOR_NAME": "Corpus",
    "GIT_AUTHOR_EMAIL": "corpus@example.invalid",
    "GIT_COMMITTER_NAME": "Corpus",
    "GIT_COMMITTER_EMAIL": "corpus@example.invalid",
}


class Lcg:
    def __init__(self, seed):
        self.state = seed

    def next(self, bound):
        self.state = (self.state * 6364136223846793005 + 1442695040888963407) % (1 << 64)
        return (self.state >> 33) % bound


def git(repo, *args, date="2026-01-01T00:00:00Z"):
    env = {**os.environ, **GIT_ENV, "GIT_AUTHOR_DATE": date, "GIT_COMMITTER_DATE": date}
    done = subprocess.run(["git", *args], cwd=repo, env=env, capture_output=True)
    if done.returncode != 0:
        raise RuntimeError(f"git {' '.join(args)}: {done.stderr.decode(errors='replace')}")
    return done.stdout.decode().strip()


def write(repo, relative, data):
    path = os.path.join(repo, *relative.split("/"))
    os.makedirs(os.path.dirname(path), exist_ok=True)
    mode = "wb" if isinstance(data, bytes) else "w"
    with open(path, mode, **({} if mode == "wb" else {"newline": "\n", "encoding": "utf-8"})) as handle:
        handle.write(data)


def listing(repo):
    out = git(repo, "ls-files", "-z").split("\0")
    return sorted(p for p in out if p)


def mutate(repo, rng, step):
    """Applies one to four varied operations; returns nothing."""
    for _ in range(1 + rng.next(4)):
        kind = rng.next(12)
        files = listing(repo)
        pick = files[rng.next(len(files))] if files else None
        tag = f"{step}_{rng.next(1000)}"
        if kind == 0:
            write(repo, f"src/mod{tag}.ts", f"export function fn{tag}(a: number): number {{ return a + {step}; }}\nexport class K{tag} {{}}\n")
        elif kind == 1:
            write(repo, f"lib/mod{tag}.py", f"def fn_{tag}(x):\n    return x + {step}\n\nclass K{tag}:\n    pass\n")
        elif kind == 2 and pick and pick.endswith((".ts", ".py")):
            with open(os.path.join(repo, *pick.split("/")), "a", newline="\n", encoding="utf-8") as handle:
                handle.write("export const extra{} = {};\n".format(tag, step) if pick.endswith(".ts") else f"extra_{tag} = {step}\n")
        elif kind == 3 and pick and pick not in ("package.json", "package-lock.json"):
            git(repo, "rm", "--quiet", "-f", pick)
        elif kind == 4 and pick and pick.count("/") <= 3:
            target = f"moved/{tag}_{os.path.basename(pick)}"
            os.makedirs(os.path.join(repo, "moved"), exist_ok=True)
            git(repo, "mv", pick, target)
        elif kind == 5:
            write(repo, "package.json", '{"dependencies":{"dep-a":"1.%d.0","dep-b":"2.0.%d"}%s}\n' % (step, rng.next(9), ',"scripts":{"postinstall":"node x.js"}' if step % 3 == 0 else ""))
        elif kind == 6:
            write(repo, "package-lock.json", '{"lockfileVersion":3,"packages":{"":{},"node_modules/dep-a":{"version":"1.%d.0"}}}\n' % step)
        elif kind == 7:
            write(repo, f"tests/t{tag}.test.ts", "expect(1).toBe(1);\nexpect(2).toBe(2);\n" if step % 2 else "it.skip('x', () => {});\n")
        elif kind == 8:
            write(repo, f"docs/d{tag}.md", f"# Note {tag}\n\nText for step {step}.\n")
        elif kind == 9:
            write(repo, f"assets/b{tag}.bin", bytes([0, 1, 2, step % 256, 0, 7]))
        elif kind == 10:
            write(repo, f"cmd/m{tag}.go", f"package main\nfunc f{tag}() {{}}\n")
        else:
            write(repo, f".github/workflows/w{rng.next(3)}.yml", f"name: w{step}\non: push\n")


def build(repo, count, rng):
    git(repo, "init", "--quiet", "--initial-branch=main")
    git(repo, "config", "core.autocrlf", "false")
    git(repo, "config", "core.filemode", "false")
    write(repo, "package.json", '{"dependencies":{"dep-a":"1.0.0"}}\n')
    write(repo, "src/seed.ts", "export function seed() { return 1; }\n")
    write(repo, "lib/seed.py", "def seed():\n    return 1\n")
    write(repo, "docs/seed.md", "# Seed\n")
    git(repo, "add", "-A")
    git(repo, "commit", "--quiet", "-m", "seed")
    commits = [git(repo, "rev-parse", "HEAD")]
    for step in range(1, count + 1):
        mutate(repo, rng, step)
        git(repo, "add", "-A")
        stamp = f"2026-01-{1 + step % 28:02d}T{step % 24:02d}:00:00Z"
        git(repo, "commit", "--quiet", "--allow-empty", "-m", f"step {step}", date=stamp)
        commits.append(git(repo, "rev-parse", "HEAD"))
    return commits


def facts(binary, repo, base, head):
    done = subprocess.run(
        [binary, "facts", "--repo", repo, "--base", base, "--head", head, "--format", "json"],
        capture_output=True,
    )
    if done.returncode != 0:
        raise RuntimeError(f"exit {done.returncode} for {base[:8]}..{head[:8]}: {done.stderr.decode(errors='replace')[:300]}")
    return done.stdout


def main():
    # Windows consoles default to a legacy code page that cannot print the status marks.
    sys.stdout.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--changesets", type=int, default=120)
    parser.add_argument("--runs", type=int, default=3)
    args = parser.parse_args()

    if not os.access(args.bin, os.X_OK):
        print(f"✖ not an executable: {args.bin}", file=sys.stderr)
        return 2
    binary = os.path.abspath(args.bin)
    os.makedirs(args.out, exist_ok=True)

    with tempfile.TemporaryDirectory() as tmp:
        repo = os.path.join(tmp, "repo")
        os.makedirs(repo)
        commits = build(repo, args.changesets, Lcg(20260101))
        lines = []
        try:
            for base, head in zip(commits, commits[1:]):
                outputs = [facts(binary, repo, base, head) for _ in range(args.runs)]
                if any(o != outputs[0] for o in outputs):
                    print(f"✖ nondeterministic output for {base[:12]}..{head[:12]}", file=sys.stderr)
                    return 1
                lines.append(outputs[0].rstrip(b"\n"))
        except RuntimeError as error:
            print(f"✖ {error}", file=sys.stderr)
            return 1

    with open(os.path.join(args.out, "corpus.ndjson"), "wb") as handle:
        handle.write(b"\n".join(lines) + b"\n")
    print(f"✔ {len(lines)} changesets x {args.runs} runs byte-identical")
    return 0


if __name__ == "__main__":
    sys.exit(main())
