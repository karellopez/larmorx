# SPDX-License-Identifier: Apache-2.0
# ruff: noqa: E401, E741, I001, SIM115
"""ANTs' antsApplyTransforms against larmorx's on command lines (one a line on stdin, ``{o}`` the
output; README.md)."""

import subprocess, sys, os, gzip, shlex, re
import numpy as np, nibabel as nib
from larmorx_validation.parity import ants_programs

A = str(ants_programs.ants_bin() / "antsApplyTransforms")
LX = os.environ["LARMORX"]
MODE = os.environ.get("MODE", "reproduce")
CR = os.environ.get("CR")
env = {**os.environ, "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": "2", "LARMORX_UPSTREAM_DEFECTS": MODE}
aenv = dict(env)
if CR:
    aenv["LD_PRELOAD"] = str(ants_programs.crmath_preload())


def raw(p):
    b = open(p, "rb").read()
    if b[:2] == b"\x1f\x8b":
        b = gzip.decompress(b)
    return b


tot = bad = 0
for line in sys.stdin:
    line = line.strip()
    if not line or line[0] == "#":
        continue
    tot += 1
    for f in ("a", "l"):
        for e in (".nii.gz", ".nii", ".mat", ".txt", ".h5"):
            if os.path.exists("o_" + f + e):
                os.remove("o_" + f + e)
    m = re.search(r"\{o\}(\.\w+(\.gz)?)?", line)
    ext = m.group(1) or "" if m else ""
    ra = subprocess.run(
        [A, *shlex.split(line.replace("{o}" + ext, "o_a" + (ext or ".nii.gz")))],
        capture_output=True,
        text=True,
        env=aenv,
    )
    rl = subprocess.run(
        [
            LX,
            "ants",
            "antsApplyTransforms",
            *shlex.split(line.replace("{o}" + ext, "o_l" + (ext or ".nii.gz"))),
        ],
        capture_output=True,
        text=True,
        env=env,
    )
    fa, fl = "o_a" + (ext or ".nii.gz"), "o_l" + (ext or ".nii.gz")
    msg = []
    ea, el = os.path.exists(fa), os.path.exists(fl)
    if (ra.returncode == 0) != (rl.returncode == 0) or ea != el:
        msg.append(
            f"exit {ra.returncode}/{rl.returncode} out {ea}/{el}: {ra.stderr[-300:]!r} | {rl.stderr[-400:]!r}"
        )
    elif not ea:
        msg.append(
            f"(both fail {ra.returncode}/{rl.returncode}: {(ra.stderr or ra.stdout)[-160:]!r} | {rl.stderr[-160:]!r})"
        )
    if ra.returncode in (0, 1) and ra.stdout.replace("o_a", "o_l") != rl.stdout:
        msg.append("stdout differs:\n" + ra.stdout + "---\n" + rl.stdout)
    if ea and el:
        a, b = raw(fa), raw(fl)
        if fa.endswith((".nii", ".nii.gz")):
            if a[:352] != b[:352]:
                ha, hb = nib.load(fa).header, nib.load(fl).header
                msg.append(
                    "header "
                    + "; ".join(
                        f"{k} {ha[k]} {hb[k]}" for k in ha if ha[k].tobytes() != hb[k].tobytes()
                    )
                )
            x, y = (
                np.asanyarray(nib.load(fa).dataobj.get_unscaled()),
                np.asanyarray(nib.load(fl).dataobj.get_unscaled()),
            )
            if x.shape != y.shape or x.dtype != y.dtype:
                msg.append(f"shape {x.shape}{x.dtype} {y.shape}{y.dtype}")
            else:
                u = f"u{x.dtype.itemsize}"
                d = (
                    (x.view(u) != y.view(u))
                    if x.flags.c_contiguous or x.flags.f_contiguous
                    else x != y
                )
                if d.any():
                    xf, yf = x.astype(float), y.astype(float)
                    msg.append(
                        f"{d.sum()} of {d.size} differ, max |diff| {np.nanmax(abs(xf - yf)):.3g} of {np.nanmax(abs(xf)):.3g}"
                    )
        elif a != b and ext != ".h5":
            msg.append(
                "bytes differ:\n"
                + a.decode(errors="replace")[:600]
                + "\n---\n"
                + b.decode(errors="replace")[:600]
            )
    ok = not msg or msg[0].startswith("(both")
    bad += not ok
    if not ok or os.environ.get("V"):
        print("##", line)
        print("\n".join(msg)[:3000])
    n = [l for l in rl.stderr.splitlines() if "upstream-defect" in l]
    if os.environ.get("V"):
        print("\n".join(n))
print("cases", tot, "bad", bad)
