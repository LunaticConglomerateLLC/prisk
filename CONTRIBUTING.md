# Contributing

The engineering rules for this repository, whether you are a person or a coding
agent, are in [`AGENTS.md`](AGENTS.md). This page only gets you started.

## Setup

```sh
mise install        # pinned tools
mise run setup      # git hooks and the documentation toolchain
mise run check      # everything CI runs
```

## Ground rules

- Work starts from a GitHub issue with acceptance criteria.
- Tests come first. Production-code line coverage must stay strictly above 85%.
- Commits follow [Conventional Commits](https://www.conventionalcommits.org/);
  `scripts/check-commit-message.sh` validates them locally.
- User-visible changes update the documentation in the same change.
- Report vulnerabilities privately, as described in [`SECURITY.md`](SECURITY.md).

By contributing you agree your contribution is licensed under Apache-2.0.
