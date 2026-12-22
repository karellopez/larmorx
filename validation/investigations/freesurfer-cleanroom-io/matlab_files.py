#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""SciPy's ``.mat`` writer as an independent source of files for the clean room's reader
(``specs/freesurfer-io.md`` §39.5): matrices of every number type, real and complex, written as version 4,
version 5 and compressed version 5, read back by the candidate's ``mlr`` (by default) and compared element by
element with what was written, converted to single precision.

    python -P matlab_files.py --candidate <fs-io-candidate> --scratch <folder> [--count 600] [--seed 1]
"""

from __future__ import annotations

import argparse
import io
import os
import subprocess
from pathlib import Path

import numpy as np
import scipy.io

#: version 4 holds doubles, singles, 32-bit, 16-bit and unsigned 8- and 16-bit integers only
V4 = ("f8", "f4", "i4", "i2", "u2", "u1")
V5 = (*V4, "u4", "i1")


def matrix(r: np.random.Generator, kind: str, cplx: bool) -> np.ndarray:
    shape = (int(r.integers(1, 9)), int(r.integers(1, 9)))

    def part() -> np.ndarray:
        if kind[0] == "f":
            return (r.normal(size=shape) * 10.0 ** r.integers(-3, 6)).astype(kind)
        i = np.iinfo(kind)
        return r.integers(i.min, i.max, size=shape, endpoint=True).astype(kind)

    if cplx:
        return part().astype("c8" if kind == "f4" else "c16") + 1j * part().astype(kind)
    return part()


def expected(m: np.ndarray) -> str:
    f = np.stack([m.real, m.imag], -1) if np.iscomplexobj(m) else m[..., None]
    with np.errstate(over="ignore"):
        bits = f.astype("f8").astype("f4").view("u4").ravel()
    kind = 2 if np.iscomplexobj(m) else 1
    return " ".join([str(kind), str(m.shape[0]), str(m.shape[1]), *(f"{b:08x}" for b in bits), "0"])


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--candidate", type=Path, required=True)
    ap.add_argument("--scratch", type=Path, required=True)
    ap.add_argument("--count", type=int, default=600)
    ap.add_argument("--seed", type=int, default=1)
    a = ap.parse_args()
    r = np.random.default_rng(a.seed)
    work = a.scratch.resolve() / "work"
    work.mkdir(parents=True, exist_ok=True)
    lines, want, forms = [], [], []
    for k in range(a.count):
        form = ("4", "5", "5z")[k % 3]
        m = matrix(r, str(r.choice(V4 if form == "4" else V5)), bool(r.random() < 0.3))
        name = "".join(r.choice(list("abcdefgh_123"), size=int(r.integers(1, 20))))
        out = io.BytesIO()
        scipy.io.savemat(
            out, {"m" + name: m}, format=form[0], do_compression=form == "5z", oned_as="row"
        )
        lines.append(f"mlr 2 x{out.getvalue().hex()}")
        want.append(expected(m))
        forms.append(form)
    batch = a.scratch.resolve() / "batch.txt"
    batch.write_text("\n".join(lines) + "\n", encoding="ascii")
    env = {"PATH": os.environ.get("PATH", ""), "LARMORX_UPSTREAM_DEFECTS": "fix"}
    p = subprocess.run(
        [str(a.candidate.resolve()), "batch", str(batch)],
        cwd=work,
        env=env,
        capture_output=True,
        check=True,
    )
    got = [ln.split(" | ")[0] for ln in p.stdout.decode("latin-1").splitlines()]
    good = {f: 0 for f in ("4", "5", "5z")}
    for f, g, w, ln in zip(forms, got, want, lines, strict=True):
        if g == w:
            good[f] += 1
        elif sum(good.values()) + 5 > len(got):
            print(f"DIFFERS ({f}): {ln[:200]}\n  want {w[:200]}\n  got  {g[:200]}")
    each = {f: forms.count(f) for f in good}
    print("read as written:", ", ".join(f"{f}: {good[f]} of {each[f]}" for f in good))
    return int(good != each)


if __name__ == "__main__":
    raise SystemExit(main())
