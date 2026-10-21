# Installation

!!! warning "Not released yet"

    PRisk is not yet published to any distribution channel. Supported targets,
    packaging and release channels are decided in the release-infrastructure
    task; until then, building from source is the only option.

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

## Planned distribution

The following are intended but **not yet available**:

- Prebuilt binaries attached to GitHub Releases, with checksums and build
  provenance.
- Publication to crates.io (`cargo install prisk`).
- A GitHub Action wrapping the same engine.

Supported target triples and the minimum supported Rust version policy are
recorded here once decided.
