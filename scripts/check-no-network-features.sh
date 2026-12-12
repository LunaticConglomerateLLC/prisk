#!/usr/bin/env bash
#
# Native assessment is offline: the Git backend must not be built with any
# network transport. Fails when libgit2 is built with https, ssh or the
# openssl and libssh2 stacks anywhere in the dependency graph.

set -euo pipefail
cd "$(git rev-parse --show-toplevel)" || exit 1

tree="$(cargo tree --locked --workspace --all-features --edges normal --prefix none 2>&1)"
if grep -E '^(openssl-sys|openssl|libssh2-sys|native-tls|security-framework|schannel|reqwest|hyper|curl|curl-sys) ' <<<"$tree"; then
    echo "✖ network-capable crate in the dependency graph" >&2
    exit 1
fi
echo "✔ no network transport in the dependency graph"
