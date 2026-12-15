#!/usr/bin/env bash
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
. scripts/tests/lib.sh

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

mkdir -p "$tmp/src" "$tmp/out1" "$tmp/out2"
cat > "$tmp/src/prisk" <<'FAKE'
#!/bin/sh
echo "prisk 1.2.3 - prisk-facts/1"
FAKE
chmod +x "$tmp/src/prisk"

pack() { # outdir
    SOURCE_DATE_EPOCH=1767225600 scripts/package-release.py \
        --version 1.2.3 --target x86_64-unknown-linux-gnu \
        --binary "$tmp/src/prisk" --out "$1" LICENSE NOTICE README.md
}

pack "$tmp/out1" >/dev/null 2>&1; sleep 1; pack "$tmp/out2" >/dev/null 2>&1
archive="$tmp/out1/prisk-1.2.3-x86_64-unknown-linux-gnu.tar.gz"
if [ -s "$archive" ]; then ok; else bad "no archive produced"; fi
if cmp -s "$archive" "$tmp/out2/prisk-1.2.3-x86_64-unknown-linux-gnu.tar.gz"; then ok; else bad "archives are not reproducible"; fi

listing="$(tar -tzf "$archive" 2>/dev/null | LC_ALL=C sort | tr '\n' ' ')"
expect="prisk-1.2.3-x86_64-unknown-linux-gnu/LICENSE prisk-1.2.3-x86_64-unknown-linux-gnu/NOTICE prisk-1.2.3-x86_64-unknown-linux-gnu/README.md prisk-1.2.3-x86_64-unknown-linux-gnu/prisk "
if [ "$listing" = "$expect" ]; then ok; else bad "unexpected archive contents: $listing"; fi

SOURCE_DATE_EPOCH=1767225600 scripts/package-release.py --version 1.2.3 --target x86_64-pc-windows-msvc \
    --binary "$tmp/src/prisk" --out "$tmp/out1" LICENSE >/dev/null 2>&1
if [ -s "$tmp/out1/prisk-1.2.3-x86_64-pc-windows-msvc.zip" ]; then ok; else bad "no zip for windows"; fi

if scripts/package-release.py --version 1.2.3 --target x86_64-unknown-linux-gnu --binary "$tmp/none" --out "$tmp/out1" >/dev/null 2>&1; then bad "missing binary passes"; else ok; fi
if SOURCE_DATE_EPOCH=1 scripts/package-release.py --version "1.2.3/../x" --target t --binary "$tmp/src/prisk" --out "$tmp/out1" >/dev/null 2>&1; then bad "unsafe version passes"; else ok; fi

# Checksums: generated, then verified; a modified archive must fail.
scripts/make-checksums.sh "$tmp/out1" >/dev/null 2>&1
if [ -s "$tmp/out1/SHA256SUMS" ]; then ok; else bad "no SHA256SUMS"; fi
if scripts/verify-release.sh "$tmp/out1" >/dev/null 2>&1; then ok; else bad "valid release directory fails verification"; fi
printf 'x' >> "$archive"
if scripts/verify-release.sh "$tmp/out1" >/dev/null 2>&1; then bad "tampered archive passes verification"; else ok; fi
rm "$tmp/out1/prisk-1.2.3-x86_64-pc-windows-msvc.zip"
if scripts/verify-release.sh "$tmp/out1" >/dev/null 2>&1; then bad "missing archive passes verification"; else ok; fi

finish
