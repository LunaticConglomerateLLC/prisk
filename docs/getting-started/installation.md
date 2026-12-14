# Installation

!!! note "Release status"
    PRisk 1.0.0 has not been published yet. Until the first release, build from
    source. Prebuilt binaries and a `SHA256SUMS` file will be attached to each
    GitHub release once published. Build-provenance attestations are planned
    but not yet produced by the release workflow.

## Supported platforms

| Platform | Build from source | Prebuilt binary (planned) |
|---|---|---|
| Linux x86-64 | supported | planned |
| macOS arm64 | supported | planned |
| Windows x86-64 | supported | planned |

The CI workflow builds, tests and compares canonical output on all three
operating systems. What has actually been executed, and what has not, is listed
in [Platform assumptions](../architecture/determinism.md#platform-assumptions);
treat any platform not listed there as executed in CI only.

## Supported languages

Definition and test-weakening facts are produced for TypeScript (`.ts`, `.mts`,
`.cts`, `.tsx`), JavaScript (`.js`, `.jsx`, `.mjs`, `.cjs`) and Python (`.py`,
`.pyi`). All other files are inventoried and reported as unsupported in the
ledger. See [Limitations](../product/limitations.md).

## Build from source

Requirements: [mise](https://mise.jdx.dev) (installs the pinned tools) or a Rust
toolchain matching `rust-toolchain.toml` (currently 1.94.0), and a C compiler
(libgit2 and the tree-sitter grammars are compiled from vendored sources; no
network access or system libgit2 is needed at run time).

```sh
git clone https://github.com/LunaticConglomerateLLC/prisk
cd prisk
cargo build --release --locked -p prisk-cli
./target/release/prisk --version
```

The binary is `target/release/prisk`. Copy it anywhere on your `PATH`.

## Verify a release download

Each release ships a `SHA256SUMS` file. After downloading an archive and the
checksum file into one directory:

```sh
sha256sum --check --ignore-missing SHA256SUMS      # Linux
shasum -a 256 --check --ignore-missing SHA256SUMS  # macOS
```

Release archives do not yet carry a build-provenance attestation; the release
workflow does not create one. Until it does, the checksum file is the only
integrity check, and it proves only that the archive matches what was
published, not how it was built.

## Troubleshooting

| Symptom | Cause and fix |
|---|---|
| `unknown revision "…"` (exit 3) | The reference does not exist in the repository. Fetch it, or pass a commit id. |
| Many `object_unavailable` gaps | The clone is shallow or partial. Fetch with full history (`git fetch --unshallow`) or enough depth to include the merge base. |
| `build.rs` / C compiler errors during build | Install a C compiler (Xcode command-line tools, `build-essential`, or MSVC build tools). |
