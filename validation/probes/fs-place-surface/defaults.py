# SPDX-License-Identifier: Apache-2.0
"""The corrections that the clean rooms of mris_place_surface and mris_curvature brought to the register (FS-2250 to
FS-2261) in the replicas: FreeSurfer 8.2.0's program, the port in both modes and, with ``--clean-room``, the clean room's
default, on small made surfaces.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

Each call: the exit status and the surface or map written. ``reproduce`` must be FreeSurfer's (a call that never ends in FreeSurfer
is given 20 seconds and only told); the default is told beside it. FreeSurfer's programs are run directly, never cached:
several of these calls crash them.

    cargo build --release -p larmorx-freesurfer-cortex --example fs_place_surface_golden   (writes the inputs)
    scripts/orchestration/boxed.sh 6 python -P validation/probes/fs-place-surface/defaults.py <larmorx-freesurfer> --work <folder> [--clean-room <larmorx>]
"""

from __future__ import annotations

import argparse
import hashlib
import shutil
import subprocess
import sys
import warnings
from pathlib import Path

import nibabel as nib
import numpy as np

REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402
from larmorx_validation.parity.freesurfer_words import refuse  # noqa: E402

EXAMPLE = REPO / "crates-freesurfer/target/release/examples/fs_place_surface_golden"
WHITE = "--adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip"
SUBJECT = "--s subj lh orig out --white --no-rip"
PLACE, CURV = "mris_place_surface", "mris_curvature"
#: defect, what is tried, the program, its arguments, the file it writes
CALLS = (
    ("FS-2250", "a map into a folder that is not there", PLACE, "--area-map lh.cube nodir/lh.area", "nodir/lh.area"),
    ("FS-2251", "an overlay of half the values", PLACE, f"{WHITE} --rip-overlay half.mgh", "lh.out"),
    ("FS-2252", "springs, every vertex but one frozen", PLACE, f"{WHITE} --spring_nzr 1 --rip-label one.label", "lh.out"),
    ("FS-2253", "a label on two balls that lie in each other", PLACE, f"{WHITE.replace('lh.bumpy', 'lh.two')} --rip-label some.label", "lh.out"),
    ("FS-2255", "limits given, statistics detected", PLACE, f"{SUBJECT} --white_border_hi 90 --white_inside_hi 111 --white_outside_low 50", "subj/surf/lh.out"),
    ("FS-2256", "points without a ring", PLACE, f"{WHITE} --tps 1 points.json 0 1 1 60 1 1", "lh.out"),
    ("FS-2257", "faces shrunk to the mean", PLACE, f"{WHITE} --shrink 0", "lh.out"),
    ("FS-2258", "a subject and files of one's own", PLACE, "--s subj lh white out --white --no-rip --invol t1b.mgh --wm wm.mgh --seg aseg.mgh --aparc lh.plain.annot", "subj/surf/lh.out"),
    ("FS-2259", "faces shrunk, every vertex but one frozen", PLACE, f"{WHITE} --shrink 3 --rip-label one.label", "lh.out"),
    ("FS-2260", "the stretch without smoothwm", CURV, "-stretch lh.bumpy", "lh.bumpy.stretch.mgz"),
    ("FS-2261", "neighbours on a sphere that is not there", CURV, "-seed 1 -distance 5 -w lh.bumpy", "lh.bumpy.K"),
)  # fmt: skip


def inputs(folder: Path) -> None:
    subprocess.run([EXAMPLE, "inputs", folder], check=True)
    over = nib.load(folder / "over.mgh")
    x = np.asarray(over.dataobj)
    nib.save(nib.MGHImage(x[: len(x) // 2].copy(), over.affine, over.header), folder / "half.mgh")
    v, f = nib.freesurfer.read_geometry(folder / "lh.bumpy")
    two = np.vstack([v, v + np.array([3, 1, 0])]), np.vstack([f, f + len(v)])
    nib.freesurfer.write_geometry(str(folder / "lh.two"), *two, create_stamp="made")
    for name, vs in (("one", range(1)), ("some", range(0, 600, 2))):
        rows = "".join(f"{v}  0 0 0 0\n" for v in vs)
        (folder / f"{name}.label").write_text(f"#!ascii label  , from subject  vox2ras=TkReg\n{len(vs)}\n{rows}")  # fmt: skip


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    ap.add_argument("program", type=Path, help="larmorx-freesurfer")
    ap.add_argument("--clean-room", type=Path, help="larmorx: its clean rooms' default beside")
    ap.add_argument("--work", type=Path, required=True)
    a = ap.parse_args()
    warnings.filterwarnings("ignore", module="nibabel")
    home = workspace() / FS_HOME
    env = {"PATH": f"{home / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "OMP_NUM_THREADS": "1", "USER": "golden", "FS_DISABLE_LANG": "1",
           **freesurfer_env(), "SUBJECTS_DIR": "."}  # fmt: skip
    shutil.rmtree(a.work, ignore_errors=True)
    a.work.mkdir(parents=True)
    inputs(a.work / "in")

    def ours(mode: str, program: Path = a.program, more: tuple[str, ...] = ()) -> list[str]:
        settings = ["--n-threads", "1", "--upstream-defects", mode]
        return [str(program.resolve()), *settings, *more, "freesurfer"]

    sides = {"FreeSurfer": [], "reproduce": ours("reproduce"), "fix": ours("fix")}
    if a.clean_room:
        sides["clean room, fix"] = ours("fix", a.clean_room, ("--implementation", "clean-room"))
    wrong = 0
    for defect, what, program, line, out in CALLS:
        words = line.split()
        refuse(words, env)
        got = {}
        for side, head in sides.items():
            d = a.work / "run"
            shutil.rmtree(d, ignore_errors=True)
            shutil.copytree(a.work / "in", d)
            try:
                p = subprocess.run([*head, program, *words], cwd=d, env=env, capture_output=True, timeout=20)  # fmt: skip
                status = 128 - p.returncode if p.returncode < 0 else p.returncode
            except subprocess.TimeoutExpired:
                got[side] = ("no end in 20 s", "")
                continue
            b = (d / out).read_bytes() if (d / out).exists() else b""
            got[side] = (status, hashlib.sha256(b[b.find(b"\n") :]).hexdigest()[:12] if b else "nothing written")  # fmt: skip
        fs = got["FreeSurfer"]
        same = got["reproduce"] == fs or fs[0] == "no end in 20 s"
        wrong += not same
        print(f"{defect} {what}: {'' if same else 'DIFFERENT; '}" + "; ".join(f"{k} {s} {h}" for k, (s, h) in got.items()), flush=True)  # fmt: skip
    print("DEFAULTS-PASS" if not wrong else f"DEFAULTS-FAIL {wrong}")
    return int(bool(wrong))


if __name__ == "__main__":
    sys.exit(main())
