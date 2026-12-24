# SPDX-License-Identifier: Apache-2.0
"""One recorded placement with other options: FreeSurfer's official mris_place_surface and the port on a
copy of the head, with the same thread count; the surfaces' coordinates and the streams compared.

    scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-place-surface/real_head.py \
        <larmorx-freesurfer> <run> <step> <threads> <folder> [--second T2|FLAIR] [--finished aparc+aseg.mgz] -- <options...>

<step>: a recorded white.preaparc, white or pial placement (`freesurfer-replay steps <run>`); its own
options come first, then <options>, then `--o`. <folder>: the copy's (made when missing).

--second: a T2 (`T2syn.mgz`) or FLAIR (`FLsyn.mgz`) made from the head's T1 (ds000005 has neither; ds000256's recorded run has a T2w image of its own): the
T1's contrast turned round in the brain (T2 = 245 - 1.25 T1; FLAIR = 30 + 1.9 T1 - 0.0135 T1^2), fluid 5 mm
around it (225 and 18), seeded noise of 4; the placement then starts from the recorded pial.T1, as
recon-all's -T2pial and -FLAIRpial do: `--mmvol T2syn.mgz T2`.
--finished: a file of the finished subject's mri/ the step comes before (`--mm-refine`'s segmentation with the
cortex's regions), copied into the head.
"""

from __future__ import annotations

import hashlib
import os
import shlex
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import prog  # noqa: E402


def second(mri: Path) -> None:
    import nibabel as nib
    import numpy as np
    from scipy import ndimage

    b = nib.load(mri / "brain.finalsurfs.mgz")
    t1 = ndimage.gaussian_filter(np.asarray(b.dataobj).astype(float), 0.4)
    brain = np.asarray(nib.load(mri / "aseg.presurf.mgz").dataobj) > 0
    noise = np.random.default_rng(3).normal(0, 4, t1.shape)
    near = ndimage.binary_dilation(brain, iterations=5)
    for name, kind, inside, fluid in (
        ("T2syn.mgz", np.uint8, 245 - 1.25 * t1, 225),
        ("FLsyn.mgz", np.float32, 30 + 1.9 * t1 - 0.0135 * t1 * t1, 18),
    ):
        v = np.where(t1 > 25, inside, np.where(near, fluid, 0))
        v = np.clip(np.where(near, v + noise, 0), 0, 255)
        h = b.header.copy()
        h.set_data_dtype(kind)
        v = np.rint(v) if kind is np.uint8 else v
        nib.save(nib.MGHImage(v.astype(kind), b.affine, h), mri / name)


def coordinates(surf: Path) -> str:
    b = surf.read_bytes()
    at = b.index(b"\n\n") + 2
    n = int.from_bytes(b[at : at + 4], "big")
    return hashlib.sha256(b[at + 8 : at + 8 + 12 * n]).hexdigest()[:16]


def main(argv: list[str]) -> int:
    k = argv.index("--")
    port, run, step, threads, folder, *more = argv[:k]
    extra = argv[k + 1 :]
    if "--debug-vertex" in extra:
        raise SystemExit("refused: a diagnostic vertex on the official program")
    ws = prog.workspace()
    folder = Path(folder).resolve()
    call = folder.parent / f"{folder.name}.call"
    if not call.exists():
        done = subprocess.run([sys.executable, "-m", "larmorx_validation", "freesurfer-replay",
                               "rebuild", run, step, str(folder)], check=True, text=True,
                              capture_output=True)  # fmt: skip
        call.write_text(done.stdout.strip().splitlines()[-1])
    args = shlex.split(call.read_text())[1:]
    args[args.index("--threads") + 1] = threads
    del args[args.index("--o") : args.index("--o") + 2]
    mri = next(folder.glob("subjects/sub-*/mri"))
    if "--second" in more:
        if not (mri / "T2syn.mgz").exists():
            second(mri)
        hemi = "lh" if "--lh" in args else "rh"
        subject = mri.parent
        pial = ws / "oracles/freesurfer-8.2.0/runs" / run / "subjects" / subject.name / "surf"
        shutil.copy(pial / f"{hemi}.pial.T1", subject / "surf" / f"{hemi}.pialT1in")
        args += ["--i", f"../surf/{hemi}.pialT1in"]
    if "--finished" in more:
        name = more[more.index("--finished") + 1]
        done = ws / "oracles/freesurfer-8.2.0/runs" / run / "subjects" / mri.parent.name / "mri"
        shutil.copy(done / name, mri / name)
    env = prog.environment(ws)
    env["SUBJECTS_DIR"] = str(mri.parents[1])
    env["OMP_NUM_THREADS"] = threads
    official = str(ws / prog.FS_HOME / "bin" / prog.PROGRAM)
    ours = [port, "--n-threads", threads, "--upstream-defects", "reproduce", "freesurfer"]
    seen = []
    for name, head in (("freesurfer", [official]), ("larmorx", [*ours, prog.PROGRAM])):
        out = folder.parent / f"{folder.name}.{name}"
        t0 = time.time()
        p = subprocess.run([*head, *args, *extra, "--o", str(out)], cwd=mri, env=env,
                           capture_output=True, check=False)  # fmt: skip
        t = time.time() - t0
        for s, b in (("o", p.stdout), ("e", p.stderr)):
            b = b.replace(str(out).encode(), b"<out>").replace(
                official.encode(), b"mris_place_surface"
            )
            Path(f"{out}.{s}").write_bytes(b)
        text = prog.example("mask", f"{out}.o", f"{out}.e")
        digest = coordinates(out) if out.exists() else "none"
        seen.append((prog.status(p.returncode), digest, text))
        print(f"{name}: status {seen[-1][0]}, {digest}, {t:.1f} s", flush=True)
    same = seen[0] == seen[1]
    load = os.getloadavg()[0]
    print(f"{'SAME' if same else 'DIFF'} ({threads} threads, load {load:.0f}): {shlex.join(extra)}")
    return 0 if same else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
