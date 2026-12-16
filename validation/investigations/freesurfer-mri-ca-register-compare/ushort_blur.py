# SPDX-License-Identifier: Apache-2.0
"""What FreeSurfer's ``mri_ca_register`` does with an unsigned 16-bit input: is it blurred?

A black-box check for the spec's §4.5 step 3 and §4.11's ``-B`` (``specs/freesurfer-mri-ca-register.md``;
the clean room's item 216). Five runs of the official program through the oracle-output cache on
one head's recorded inputs, each with ``-levels 1 -N 1`` (one level, one blur per registration, one
step per descent: about two minutes) before recon-all's arguments:

- ``u8-s0``: the recorded byte input with ``-S 0`` (no blur at all: the input itself);
- ``u8``: the recorded byte input with the default blur (sigma 2);
- ``u16-s0``: the same values as unsigned 16-bit voxels (type 10), with ``-S 0``;
- ``u16``: the 16-bit input with the default blur (sigma 2);
- ``u16-b1``: the 16-bit input with ``-B 1`` as well.

It prints each run's exit status, how many times its output holds the convolution's error line,
and whether the morphs (``talairach.m3z``, decompressed) are byte-identical: ``u16`` and ``u16-b1``
equal to ``u16-s0``, while ``u8`` differs from ``u8-s0``, means the 16-bit input is never blurred.

    scripts/orchestration/boxed.sh 12 python -P \\
        validation/investigations/freesurfer-mri-ca-register-compare/ushort_blur.py \\
        [--head ds000005-sub-01] [--threads 8]
"""

from __future__ import annotations

import argparse
import hashlib
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import compare

RUNS = (
    ("u8-s0", ("-levels", "1", "-N", "1", "-S", "0"), False),
    ("u16", ("-levels", "1", "-N", "1"), True),
    ("u16-b1", ("-levels", "1", "-N", "1", "-B", "1"), True),
    ("u8", ("-levels", "1", "-N", "1"), False),
    ("u16-s0", ("-levels", "1", "-N", "1", "-S", "0"), True),
)
ERROR_LINE = "MRIconvolve1d: unsupported dst pixel format 10"
#: The pairs compared: (a, b, what equal morphs would mean).
PAIRS = (
    ("u8", "u8-s0", "the byte input's blur changes the morph"),
    ("u16", "u16-s0", "the 16-bit input's default blur is no blur"),
    ("u16-b1", "u16", "-B does nothing to a 16-bit input"),
    ("u16-s0", "u8-s0", "the 16-bit input, unblurred, gives the byte input's morph"),
)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--head", default="ds000005-sub-01")
    ap.add_argument("--threads", type=int, default=8)
    a = ap.parse_args()
    digest = {}
    for tag, extra, ushort in RUNS:
        variant = f"exp-ushort-{tag}"
        r = compare.register(a.head, variant, a.threads, None, extra, ushort=ushort)
        d = compare.work(a.head, variant)
        (d / "EXTRA.txt").write_text(" ".join(extra) + (" (16-bit input)" if ushort else "") + "\n")
        log = (d / "register.log").read_text(errors="replace")
        morph = d / "mri" / "transforms" / "talairach.m3z"
        digest[tag] = hashlib.sha256(compare.unzip(morph)).hexdigest() if morph.is_file() else None
        print(f"{tag}: {' '.join(extra)}{' (16-bit input)' if ushort else ''}: exit {r['status']} "
              f"({'served' if r['served'] else 'run'}, {r['seconds']} s); error lines "
              f"{log.count(ERROR_LINE)}; morph {str(digest[tag])[:16]}", flush=True)  # fmt: skip
    for x, y, meaning in PAIRS:
        same = digest[x] is not None and digest[x] == digest[y]
        print(f"{x} morph equal to {y}'s: {same} (if equal: {meaning})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
