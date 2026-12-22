# SPDX-License-Identifier: Apache-2.0
"""mris_fix_topology's ``-save``/``-movie`` files (and ``-mappings``): the official program against
the port on the golden inputs, every file either side writes compared.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

Each case runs the official program (``$FREESURFER_HOME/bin/mris_fix_topology`` through the
oracle-output cache, one thread) and the port (``--upstream-defects reproduce`` unless the case
says ``fix``) on copies of the golden inputs (``fs_fix_topology_golden inputs``, a sphere with a
handle), with recon-all's options (``-ga -seed 1234`` unless a case drops ``-ga``) and the case's
own; the cases marked ``flipped`` on the same inputs with one face away from the defect turned inside
out (the end's orientation files). Compared: the exit status, both streams masked as the golden test masks them, and every file
that either run added to the copy (digest as the golden test takes it: a surface's creation line
and a volume's provenance tags left out). No case sets a diagnostic level (``prog.safe``).

    python -P validation/probes/fs-fix-topology/save_cases.py --port <larmorx-freesurfer>
    python -P validation/probes/fs-fix-topology/save_cases.py --port <lfs> --only 0,3 --list
"""

from __future__ import annotations

import argparse
import shutil
import struct
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import prog  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

BASE = [
    *("-threads", "1", "-mgz", "-sdir", ".", "-sphere", "qsphere.nofix"),
    *("-inflated", "inflated.nofix", "-orig", "orig.nofix", "-out", "orig.premesh"),
    *("-seed", "1234"),
]
SHORT = "-ga -niters 3 -patches 4"

# The face turned inside out in the inputs of the cases marked "flipped" (the sphere, the inflated
# and the original surface alike; none of its vertices is in the defect or on its border), so that
# the corrected surface has orientation changes and -save writes its orientation files
FLIPPED = "flipped "
FLIPPED_VERTICES_NOT = {8, 14, 79, 86, 84, 83, 87, 80, 74, 69, 6, 7, 9, 13, 19, 78, 73, 81, 85,
                        88, 45, 46, 68, 40}  # fmt: skip

# (mode, the case's own options; "flipped " first: on the inputs with a face turned)
CASES: list[tuple[str, str]] = [
    ("reproduce", f"{SHORT} -save golden/surf -1"),
    ("reproduce", f"{SHORT} -save golden/surf -1 -movie"),
    ("reproduce", f"{SHORT} -save nosuch -1"),
    ("reproduce", f"{SHORT} -save golden/surf 0 -select 0"),
    ("reproduce", f"{SHORT} -save golden/surf 3"),
    ("reproduce", f"{SHORT} -save golden/surf -1 -smooth 3"),
    ("reproduce", f"{SHORT} -save golden/surf -1 -verbose_low -movie"),
    ("reproduce", "-ga -save golden/surf -1 -movie"),
    ("reproduce", "-ga -save golden/surf -1 -eliminate 0 -verbose"),
    ("reproduce", "-noadd -save golden/surf -1"),
    ("reproduce", "-noadd -random 3 -save golden/surf -1"),
    ("reproduce", "-noadd -random 3 -save golden/surf -1 -verbose_low"),
    ("reproduce", f"{SHORT} -save golden/surf -1 -unmri 0"),
    ("reproduce", f"{SHORT} -movie"),
    ("fix", f"{SHORT} -save golden/surf -1 -movie"),
    ("reproduce", f"{SHORT} -save golden/surf -1 -movie -smooth 3"),
    # -mappings (FS-1579): FreeSurfer's first search, then its segmentation fault
    ("reproduce", f"{SHORT} -mappings 1"),
    ("reproduce", f"{SHORT} -mappings 1 -keep 1"),
    ("reproduce", f"{SHORT} -mappings 2 -verbose -save golden/surf -1"),
    ("reproduce", "-ga -mappings 1"),
    ("reproduce", "-noadd -random 3 -mappings 1"),
    ("reproduce", "-noadd -mappings 1"),
    ("fix", "-noadd -mappings 1"),
    # the end's orientation files
    ("reproduce", f"{FLIPPED}{SHORT} -save golden/surf -1"),
    ("reproduce", f"{FLIPPED}-noadd -save golden/surf -1"),
    ("reproduce", f"{FLIPPED}-noadd -random 3 -save nosuch 3"),
    ("fix", f"{FLIPPED}-noadd -random 3 -save golden/surf 3"),
]


def flip_a_face(root: Path) -> None:
    """Swaps the second and third vertex of the first face away from the defect, in the three
    surfaces of ``root``'s ``golden/surf`` (triangle files: a text line and an empty one, the
    counts, the positions, the faces)."""
    for name in ("lh.qsphere.nofix", "lh.inflated.nofix", "lh.orig.nofix"):
        p = root / "golden" / "surf" / name
        b = bytearray(p.read_bytes())
        at = b.index(b"\n\n") + 2
        nv, nf = struct.unpack_from(">2i", b, at)
        at += 8 + 12 * nv
        for k in range(nf):
            v = struct.unpack_from(">3i", b, at + 12 * k)
            if not FLIPPED_VERTICES_NOT & set(v):
                struct.pack_into(">3i", b, at + 12 * k, v[0], v[2], v[1])
                break
        p.write_bytes(bytes(b))


def files(d: Path, before: set[Path]) -> set[str]:
    return {
        str(p.relative_to(d))
        for p in d.rglob("*")
        if p.is_file() and p.relative_to(d) not in before
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--port", type=Path, required=True, help="the port's larmorx-freesurfer")
    ap.add_argument("--only", help="the cases to run (comma-separated numbers)")
    ap.add_argument("--list", action="store_true", help="print each case's files")
    a = ap.parse_args(argv)
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    exe = ws / FS_HOME / "bin" / prog.PROGRAM
    env = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(freesurfer_env())
    for row in prog.example("env").splitlines():
        k, _, v = row.partition("=")
        env[k] = v
    root = ws / "oracles" / "inputs" / "fs-fix-topology-save"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    prog.example("inputs", root / "in")
    shutil.copytree(root / "in", root / "in-flipped")
    flip_a_face(root / "in-flipped")
    before = {p.relative_to(root / "in") for p in (root / "in").rglob("*")}
    only = {int(x) for x in a.only.split(",")} if a.only else None
    bad = 0
    for k, (mode, extra) in enumerate(CASES):
        if only is not None and k not in only:
            continue
        given = root / ("in-flipped" if extra.startswith(FLIPPED) else "in")
        args = BASE + extra.removeprefix(FLIPPED).split() + ["golden", "lh"]
        d = root / f"case-{k}"
        shutil.copytree(given, d)
        done = prog.official(args, dict(env), d, "fs-fix-topology-save")
        text = prog.masked(root, f"case-{k}", done.stdout, done.stderr).rstrip("\n")
        p = root / f"port-{k}"
        shutil.copytree(given, p)
        r = subprocess.run(
            [str(a.port.resolve()), "--n-threads", "1", "--upstream-defects", mode, "freesurfer",
             prog.PROGRAM, *args],
            env=dict(env), cwd=p, capture_output=True, text=True, timeout=3600,
        )  # fmt: skip
        ptext = prog.masked(root, f"port-{k}", r.stdout, r.stderr).rstrip("\n")
        names = sorted(files(d, before) | files(p, before))
        od = [f"{n} {prog.example('digest', d / n).strip()}" for n in names]
        pd = [f"{n} {prog.example('digest', p / n).strip()}" for n in names]
        st = (prog.status(done.returncode), prog.status(r.returncode))
        same = st[0] == st[1] and ptext == text and od == pd
        bad += not same
        line = f"case {k} [{mode}] {extra}: exit {st[0]}, {len(names)} files"
        if same:
            line += " SAME"
        else:
            why = []
            if st[0] != st[1]:
                why.append(f"port exit {st[1]}")
            if ptext != text:
                why.append("streams")
            why += [o.split()[0] for o, q in zip(od, pd, strict=True) if o != q]
            line += f" DIFF ({', '.join(why[:8])}{' ...' if len(why) > 8 else ''})"
            (root / f"diff-{k}.official").write_text(text + "\n" + "\n".join(od) + "\n")
            (root / f"diff-{k}.port").write_text(ptext + "\n" + "\n".join(pd) + "\n")
        print(line, flush=True)
        if a.list:
            print("   ", " ".join(n.removeprefix("golden/surf/") for n in names))
    print("SAVE-PASS" if bad == 0 else f"SAVE-FAIL {bad}")
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
