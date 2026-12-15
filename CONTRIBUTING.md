# Contributing

The engineering rules for this repository, whether you are a person or a coding
agent, are in [`AGENTS.md`](AGENTS.md). This page only gets you started.

## Setup

```sh
mise install        # pinned tools
mise run setup      # git hooks and the documentation toolchain
mise run check      # everything CI runs
```

Workflows never fetch and run a tool in one step. To raise a pin, edit
`tools/docs-deploy/package.json`, `tools/release-please/package.json` or
`tools/docs-build/requirements.in`, regenerate the lockfile (`npm install
--package-lock-only --ignore-scripts`, then delete the `resolved` fields npm
adds: where a package was fetched from is a machine setting, not a committed
fact; or the `uv pip compile` command at the top of `requirements.in`), and run
`scripts/check-tools.sh`.

## Ground rules

- Work starts from a GitHub issue with acceptance criteria. GitHub Issues and
  Milestones are the only place future work is planned; milestones are named
  for the release they target.
- Tests come first. Production-code line coverage must stay strictly above 85%.
- Commits follow [Conventional Commits](https://www.conventionalcommits.org/);
  `scripts/check-commit-message.sh` validates them locally.
- User-visible changes update the documentation in the same change.
- Report vulnerabilities privately, as described in [`SECURITY.md`](SECURITY.md).

By contributing you agree your contribution is licensed under Apache-2.0.
