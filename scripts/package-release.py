#!/usr/bin/env python3
"""Package a built prisk binary as a reproducible release archive.

Archives are tar.gz (zip for Windows targets) with sorted entries, fixed owner,
fixed modes and a timestamp taken from SOURCE_DATE_EPOCH, so the same inputs
produce the same bytes on any host.

    scripts/package-release.py --version 1.0.0 --target x86_64-unknown-linux-gnu \
        --binary target/release/prisk --out dist LICENSE NOTICE README.md
"""

import argparse
import gzip
import io
import os
import re
import sys
import tarfile
import zipfile

SAFE = re.compile(r"^[0-9A-Za-z][0-9A-Za-z._+-]*$")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--version", required=True)
    ap.add_argument("--target", required=True)
    ap.add_argument("--binary", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("files", nargs="*")
    args = ap.parse_args()

    for label, value in (("version", args.version), ("target", args.target)):
        if not SAFE.match(value):
            print(f"unsafe {label}: {value!r}", file=sys.stderr)
            return 1
    if not os.path.isfile(args.binary):
        print(f"missing binary: {args.binary}", file=sys.stderr)
        return 1

    epoch = int(os.environ.get("SOURCE_DATE_EPOCH", "0"))
    windows = "windows" in args.target
    root = f"prisk-{args.version}-{args.target}"
    binary_name = "prisk.exe" if windows else "prisk"
    entries = {binary_name: (args.binary, 0o755)}
    for path in args.files:
        if not os.path.isfile(path):
            print(f"missing file: {path}", file=sys.stderr)
            return 1
        entries[os.path.basename(path)] = (path, 0o644)

    os.makedirs(args.out, exist_ok=True)
    if windows:
        out = os.path.join(args.out, root + ".zip")
        with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as zf:
            for name in sorted(entries):
                info = zipfile.ZipInfo(f"{root}/{name}", date_time=_zip_time(epoch))
                info.external_attr = (entries[name][1] | 0o100000) << 16
                info.compress_type = zipfile.ZIP_DEFLATED
                with open(entries[name][0], "rb") as fh:
                    zf.writestr(info, fh.read())
    else:
        out = os.path.join(args.out, root + ".tar.gz")
        raw = io.BytesIO()
        with tarfile.open(fileobj=raw, mode="w", format=tarfile.PAX_FORMAT) as tf:
            for name in sorted(entries):
                src, mode = entries[name]
                info = tarfile.TarInfo(f"{root}/{name}")
                info.size = os.path.getsize(src)
                info.mode = mode
                info.mtime = epoch
                info.uid = info.gid = 0
                info.uname = info.gname = ""
                with open(src, "rb") as fh:
                    tf.addfile(info, fh)
        with open(out, "wb") as fh, gzip.GzipFile(fileobj=fh, mode="wb", mtime=0, filename="") as gz:
            gz.write(raw.getvalue())
    print(out)
    return 0


def _zip_time(epoch: int):
    import time

    t = time.gmtime(max(epoch, 315532800))
    return (t.tm_year, t.tm_mon, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec - t.tm_sec % 2)


if __name__ == "__main__":
    sys.exit(main())
