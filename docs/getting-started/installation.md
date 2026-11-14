# Installation

!!! warning "Not released yet"

    PRisk is not yet published to any distribution channel — no tag has been
    cut. Building from source is the only option until then. Supported
    targets, packaging and the release process are already decided; see
    [Releasing](../project/releasing.md).

## From source

PRisk pins its Rust toolchain in `rust-toolchain.toml` (Rust 1.94.0 with
`rustfmt` and `clippy`). With `rustup` installed, the correct toolchain is
fetched automatically on the first `cargo` invocation.

```sh
git clone https://github.com/LunaticConglomerateLLC/prisk.git
cd prisk
cargo build --workspace --release
```

The resulting binary is at `target/release/prisk`.

## Dependency sourcing

PRisk keeps **no** registry, proxy, or mirror configuration in the repository.
Where your crates come from is a machine-level concern, configured in your own
`~/.cargo/config.toml`. The committed `Cargo.lock` records crate versions and
checksums only — never a registry host — so the repository is identical and
portable whether built against a private registry mirror or the open internet.

## Using the GitHub Action today

Use the Action from a reviewed, immutable revision on the protected base,
never from the pull request being assessed. Choose a revision that includes
the inputs you need: older tagged releases do not support all report formats.
See [GitHub Action usage](../examples/github-action.md) for a safe calling
workflow and optional report inputs.

## Planned distribution

The following are intended but **not yet available**, and tracked in
[Releasing](../project/releasing.md):

- Prebuilt binaries attached to GitHub Releases, with checksums.
- Publication to crates.io (`cargo install prisk`).
