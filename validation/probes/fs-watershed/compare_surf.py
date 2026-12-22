# SPDX-License-Identifier: Apache-2.0
"""compare_surf.py <a> <b>: whether two FreeSurfer triangle files hold the same bytes after their
creation line (`created by <user> on <date>`). Status 0 when they do.
"""

import sys
from pathlib import Path


def body(name: str) -> bytes:
    data = Path(name).read_bytes()
    return data[:3] + data[data.index(b"\n") :]


def main() -> int:
    try:
        a, b = body(sys.argv[1]), body(sys.argv[2])
    except (OSError, ValueError) as e:
        print(f"cannot read: {e}")
        return 1
    if a == b:
        return 0
    n = next((i for i, (x, y) in enumerate(zip(a, b, strict=False)) if x != y), min(len(a), len(b)))
    print(f"{len(a)} and {len(b)} bytes, the first difference at {n}")
    return 1


sys.exit(main())
