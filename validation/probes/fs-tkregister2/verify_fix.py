# SPDX-License-Identifier: Apache-2.0
"""The default's registrations against ones composed here in double precision, and how far
FreeSurfer's own are from them where a defect is corrected (FS-1773 to FS-1776).

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's answers).

From ``check.py --dump``'s file: for each case with an exit status of 0 the registration ``R`` (the
target's tkregister coordinates to the movable's) is composed from the volumes' geometry
(``crates-nc/larmorx-nc-tkregister2/tests/tkregister2/cases.rs``) and the matrix the options gave, and every output
file is compared with it: ``--reg``, ``--ltaout`` (its matrix and its target's geometry), ``--xfmout``,
``--freeview``. Then the same registrations as FreeSurfer writes them: the largest movement of a point of a
head (the corners of a cube of 160 mm) between the two.

    python -P validation/probes/fs-tkregister2/verify_fix.py out.jsonl [--json out.json]
"""

from __future__ import annotations

import argparse
import itertools
import json
import re
from pathlib import Path

import numpy as np

COR = [-1, 0, 0, 0, 0, -1, 0, 1, 0]
AX = [-0.96, 0.28, 0, -0.224, -0.768, 0.6, 0.168, 0.576, 0.8]
RAS = [1, 0, 0, 0, 1, 0, 0, 0, 1]
#: the volumes of ``cases.rs``: size, voxels, direction cosines, centre
GRIDS = {
    "cor": ([256] * 3, [1, 1, 1], COR, [1.5, -12.25, 8]),
    "hires": ([320] * 3, [0.8] * 3, COR, [1.5, -12.25, 8]),
    "ax": ([192, 224, 160], [1, 0.9375, 1.2], AX, [-3.5, 10, 22]),
    "mov": ([64, 64, 33], [3, 3, 3.6], AX, [2, -20.5, 14]),
    "pos": ([70, 80, 40], [2.5, 2.4, 3], RAS, [0.5, -18, 11]),
    "int": ([96, 96, 60], [2, 2, 2.5], AX, [1, -19, 12]),
    "mni": ([256] * 3, [1] * 3, COR, [0, 0, 0]),
}
#: ``cases.rs``' matrix
GIVEN = np.array([0.9968, 0.0523, -0.0601, 2.25, -0.0469, 0.9949, 0.0892, -7.5, 0.0645, -0.0861,
                  0.9942, 11.125, 0, 0, 0, 1]).reshape(4, 4)  # fmt: skip
LETTERS = {"L": [-1, 0, 0], "R": [1, 0, 0], "A": [0, 1, 0], "P": [0, -1, 0], "S": [0, 0, 1],
           "I": [0, 0, -1]}  # fmt: skip
HEAD = np.array([[*p, 1] for p in itertools.product((-80, 80), repeat=3)]).T
inv = np.linalg.inv


def scanner(grid) -> np.ndarray:
    n, d, dc, c = grid
    m = np.eye(4)
    for k in range(3):
        m[:3, k] = np.array(dc[3 * k : 3 * k + 3]) * d[k]
    m[:3, 3] = np.array(c) - m[:3, :3] @ (np.array(n) / 2)
    return m


def tkregister(grid) -> np.ndarray:
    return scanner((grid[0], grid[1], COR, [0, 0, 0]))


def lines(text: str) -> list[str]:
    return text.replace("\\x0a", "\n").split("\n")


def numbers(rows: list[str]) -> np.ndarray:
    return np.array([[float(x) for x in r.replace(";", "").split()] for r in rows])


def lta_matrix(text: str) -> np.ndarray:
    rows = lines(text)
    return numbers(rows[rows.index("1 4 4") + 1 :][:4])


def lta_geometry(text: str, which: str) -> list[float]:
    rows = lines(text)
    rows = rows[rows.index(f"{which} volume info") + 1 :][:8]
    held = {r.split("=")[0].strip(): r.split("=")[1].split() for r in rows}
    names = ("volume", "voxelsize", "xras", "yras", "zras", "cras")
    return [float(x) for n in names for x in held[n]]


def files(line: str) -> dict[str, str]:
    last = line.split(" | ")[-1]
    return {m[1]: m[2] for m in re.finditer(r"F /(\S+) (.*?)(?= F /|$)", last)}


def expected(args: list[str]):
    """(the kind, the registration, the two grids) of a case, or None."""

    def val(option: str, default: str = "") -> str:
        return args[args.index(option) + 1] if option in args else default

    targ, mov = (val(o, d).split(".")[0] for o, d in (("--targ", "cor"), ("--mov", "mov")))
    talairach = "--fstal" in args or "--fstal-targ" in args
    if talairach:
        mov = "ax" if "--fstal-targ" in args else "mni"
    skip = {"--rot", "--xfm", "--ixfm", "--conf-targ", "--fsl-targ", "--fsl-targ-lr", "--fsl"}
    if targ not in GRIDS or mov not in GRIDS or skip & set(args):
        return None
    t, m = GRIDS[targ], GRIDS[mov]
    for option, which in (("--targ-orientation", 0), ("--mov-orientation", 1)):
        if option in args:
            dc = [x for letter in val(option) for x in LETTERS[letter]]
            if which:
                m = (m[0], m[1], dc, m[3])
            else:
                t = (t[0], t[1], dc, t[3])
    from_header = tkregister(m) @ inv(scanner(m))
    to_target = scanner(t) @ inv(tkregister(t))
    if "--int" in args:
        i = GRIDS["int"]
        return "int", from_header @ scanner(i) @ inv(tkregister(i)) @ GIVEN, t, m
    if "--vox2vox" in args:
        return "vox2vox", tkregister(m) @ GIVEN @ inv(tkregister(t)), t, m
    if talairach:
        return "fstal", from_header @ GIVEN @ to_target, t, m
    if "--lta" in args and val("--lta") == "ras.lta":
        return "lta", from_header @ inv(GIVEN) @ to_target, t, m
    if "--regheader" in args:
        kind = "regheader, --targ-orientation" if "--targ-orientation" in args else "regheader"
        return kind, from_header @ to_target, t, m
    return None


def outputs(line: str, args: list[str], t, m) -> dict[str, np.ndarray]:
    """The registration each output holds, brought back to ``R``; the arrays' target geometry."""
    out = {}
    held = files(line)
    for option in ("--reg", "--ltaout", "--xfmout", "--freeview"):
        name = args[args.index(option) + 1] if option in args else ""
        text = held.get(name)
        if not text:
            continue
        if name.endswith(".dat") or option == "--freeview":
            out[option] = numbers(lines(text)[4:8])
            if option == "--freeview":
                to_mov = scanner(m) @ inv(tkregister(m))
                out[option] = inv(tkregister(t) @ inv(scanner(t)) @ to_mov) @ out[option]
        elif name.endswith(".lta") and option == "--ltaout":
            turned = "--ltaout-inv" in args
            v = lta_matrix(text)
            v = v if turned else inv(v)
            out[option] = tkregister(m) @ v @ inv(tkregister(t))
            out["geometry"] = np.array(lta_geometry(text, "src" if turned else "dst"))
        elif option == "--xfmout":
            rows = lines(text)
            d = np.vstack([numbers(rows[rows.index("Linear_Transform =") + 1 :][:3]), [0, 0, 0, 1]])
            out[option] = (tkregister(m) @ inv(scanner(m)) @ inv(d) @ scanner(t)
                           @ inv(tkregister(t)))  # fmt: skip
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("dump", type=Path)
    ap.add_argument("--json", type=Path)
    a = ap.parse_args(argv)
    ours: dict[str, float] = {}
    theirs: dict[str, float] = {}
    n = 0
    for text in a.dump.read_text(encoding="utf-8").splitlines():
        row = json.loads(text)
        if not row["fix"].startswith("EXIT 0"):
            continue
        case = expected(row["args"])
        if case is None:
            continue
        kind, r, t, m = case
        good = outputs(row["fix"], row["args"], t, m)
        was = outputs(row["official"], row["args"], t, m)
        for what, x in good.items():
            n += 1
            if what == "geometry":
                e = float(np.abs(x - np.array([v for part in t for v in part])).max())
                key = f"{kind}: the target's geometry in the array (largest number, mm)"
                f = float(np.abs(was[what] - x).max()) if what in was else 0.0
            else:
                e = float(np.linalg.norm(((x - r) @ HEAD)[:3], axis=0).max())
                key = f"{kind}: {what} (largest movement, mm)"
                # (no file of FreeSurfer's: a case it ended with an error)
                f = float(np.linalg.norm(((was.get(what, r) - r) @ HEAD)[:3], axis=0).max())
            ours[key] = max(ours.get(key, 0.0), e)
            theirs[key] = max(theirs.get(key, 0.0), f)
    for k in sorted(ours):
        print(f"{k}: the default {ours[k]:.1e}, FreeSurfer {theirs[k]:.3g}")
    print(f"VERIFY {n} outputs, the default's largest {max(ours.values()):.1e}")
    if a.json:
        doc = {"outputs": n, "default": ours, "freesurfer": theirs}
        a.json.write_text(json.dumps(doc, indent=1) + "\n", encoding="utf-8")
    return 0 if max(ours.values()) < 1e-3 else 1


if __name__ == "__main__":
    raise SystemExit(main())
