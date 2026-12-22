# SPDX-License-Identifier: Apache-2.0
"""The searched step's parabola (the spec's §4.7, "The searched step", item 3; relay 38, the clean room's item 236).

Given the five pairs of a step search's refinement (sizes and RMS values), this tool runs FreeSurfer 8.2.0's own
float matrix functions, through the maths probe (``fs_maths_probe``, a black box: ``MatrixTranspose``,
``MatrixMultiply``, ``MatrixInverse``), in the order the spec states, and prints the fitted ``alpha``, ``beta`` and
the vertex ``-beta / alpha``; beside them the same fit in the pseudo-inverse's order (``(M^-1 X^T) y``), which rounds
differently. A clean room compares its own vertex for the same pairs with the first line.

    python -P parabola.py --dt <d*> --rms <r*> <r2> <r3> <r4> <r5>
    python -P parabola.py --sizes <t1> ... <t5> --rms <r1> ... <r5>
    python -P parabola.py --demo

``--dt`` makes the five sizes as the spec's item 3 does (``d``, ``d - d*0.2``, ``d - d*0.4``, ``d + d*0.2``,
``d + d*0.4`` in double); numbers are decimal or C99 hex floats (``0x1.8p-3``). ``--demo`` runs an exact parabola
(vertex 5) sampled at sizes 1.2 to 2.8 around ``d* = 2``. Run it in a memory box (``scripts/orchestration/boxed.sh 2 python -P ...``).
"""

from __future__ import annotations

import argparse
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

FLT_EPSILON = 2.0**-23


def probe_path(given: str | None) -> Path:
    if given:
        return Path(given)
    w = workspace()
    if w is None:
        raise SystemExit("no workspace with oracles/: give --probe")
    return w / "oracles" / "freesurfer-8.2.0-unit" / "probes" / "fs_maths_probe"


def f32_hex(x: float) -> str:
    """The float nearest to ``x`` (round to nearest, ties to even) as the probe's 8 hex digits."""
    return struct.pack(">f", x).hex()


def hex_f32(h: str) -> float:
    return struct.unpack(">f", bytes.fromhex(h))[0]


def matrix_arg(rows: int, cols: int, values: list[str]) -> str:
    return f"1 {rows} {cols} " + " ".join(values)


def run(probe: Path, lines: list[str]) -> list[list[str]]:
    """One probe batch; per call the printed result's tokens (``null`` when nothing was returned)."""
    with tempfile.TemporaryDirectory() as tmp:
        batch = Path(tmp) / "batch.txt"
        batch.write_text("".join(line + "\n" for line in lines), encoding="utf-8")
        done = subprocess.run(
            [str(probe), "batch", str(batch)], cwd=tmp, capture_output=True, text=True, check=False
        )
    out = done.stdout.splitlines()
    if done.returncode != 0 or len(out) != len(lines):
        raise SystemExit(
            f"the probe failed (status {done.returncode}): {done.stderr.strip()[:200]}"
        )
    results = []
    for line, call in zip(out, lines, strict=True):
        result = line.split(" | ")[0].split()
        if not result or result[0] in ("EXIT", "CRASH", "TIMEOUT"):
            raise SystemExit(f"the probe's call `{call.split()[0]}` gave: {line[:200]}")
        results.append(result)
    return results


def first_matrix(tokens: list[str]) -> tuple[int, int, list[str]] | None:
    """The first printed float matrix: rows, columns and its numbers (the two unused floats skipped)."""
    if tokens[0] == "null":
        return None
    rows, cols = int(tokens[1]), int(tokens[2])
    return rows, cols, tokens[5 : 5 + rows * cols]


def fit(
    probe: Path, sizes: list[float], values: list[float]
) -> dict[str, tuple[float, float] | None]:
    x_rows = []
    for t in sizes:
        x_rows += [f32_hex(t * t), f32_hex(2.0 * t), f32_hex(1.0)]
    y = [f32_hex(r) for r in values]
    x_arg = matrix_arg(5, 3, x_rows)
    y_arg = matrix_arg(5, 1, y)
    (xt,) = run(probe, [f"mtranspose {x_arg} new"])
    xt_m = first_matrix(xt)
    assert xt_m is not None
    xt_arg = matrix_arg(3, 5, xt_m[2])
    m, v = run(probe, [f"mmul {xt_arg} {x_arg} new", f"mmul {xt_arg} {y_arg} new"])
    m_m, v_m = first_matrix(m), first_matrix(v)
    assert m_m is not None and v_m is not None
    (inv,) = run(probe, [f"minverse {matrix_arg(3, 3, m_m[2])} new"])
    inv_m = first_matrix(inv)
    if inv_m is None:
        return {"FreeSurfer's order": None, "pseudo-inverse's order": None}
    inv_arg = matrix_arg(3, 3, inv_m[2])
    p, pinv = run(
        probe, [f"mmul {inv_arg} {matrix_arg(3, 1, v_m[2])} new", f"mmul {inv_arg} {xt_arg} new"]
    )
    p_m, pinv_m = first_matrix(p), first_matrix(pinv)
    assert p_m is not None and pinv_m is not None
    (q,) = run(probe, [f"mmul {matrix_arg(3, 5, pinv_m[2])} {y_arg} new"])
    q_m = first_matrix(q)
    assert q_m is not None
    return {
        "FreeSurfer's order": (hex_f32(p_m[2][0]), hex_f32(p_m[2][1])),
        "pseudo-inverse's order": (hex_f32(q_m[2][0]), hex_f32(q_m[2][1])),
    }


def number(text: str) -> float:
    return float.fromhex(text) if "0x" in text.lower() else float(text)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--dt", type=number, help="the best size before the refinement (d*)")
    ap.add_argument("--sizes", type=number, nargs=5, help="the five sizes, in the pairs' order")
    ap.add_argument("--rms", type=number, nargs=5, help="the five RMS values, in the pairs' order")
    ap.add_argument(
        "--demo", action="store_true", help="an exact parabola with its vertex (5) beyond the sizes"
    )
    ap.add_argument(
        "--probe", help="the maths probe (default: <workspace>/oracles/.../probes/fs_maths_probe)"
    )
    args = ap.parse_args()
    if args.demo:
        # the exact parabola 0.82 - 0.004 t + 0.0004 t^2 (vertex 5) sampled around d* = 2, as in double
        d = 2.0
        sizes = [d, d - d * 0.2, d - d * 0.4, d + d * 0.2, d + d * 0.4]
        values = [0.82 - 0.004 * t + 0.0004 * t * t for t in sizes]
    else:
        if args.rms is None or (args.dt is None) == (args.sizes is None):
            ap.error("give --rms and one of --dt or --sizes (or --demo)")
        if args.dt is not None:
            d = args.dt
            sizes = [d, d - d * 0.2, d - d * 0.4, d + d * 0.2, d + d * 0.4]
        else:
            sizes = args.sizes
        values = args.rms
    probe = probe_path(args.probe)
    print("pairs: " + "; ".join(f"({t.hex()}, {r!r})" for t, r in zip(sizes, values, strict=True)))
    for name, ab in fit(probe, sizes, values).items():
        if ab is None:
            print(f"{name}: no fit (the 3 x 3 inverse was not returned)")
            continue
        a, b = ab
        tried = a == a and abs(a) != float("inf") and abs(a) >= FLT_EPSILON
        vertex = -b / a if a != 0 else float("nan")
        print(
            f"{name}: alpha {a!r} ({struct.pack('>f', a).hex()}), beta {b!r} ({struct.pack('>f', b).hex()}), "
            f"vertex -beta/alpha {vertex!r} ({vertex.hex()}){'' if tried else ' (not tried: |alpha| < FLT_EPSILON or not finite)'}"
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
