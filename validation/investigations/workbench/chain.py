# SPDX-License-Identifier: Apache-2.0
"""fMRIPrep's chain of ``wb_command`` calls on a functional series, each program reading what it wrote itself
(README.md): sMRIPrep's calls on the surfaces, then ``bold/resampling.py``'s on the series."""

import argparse
import os
import subprocess
import tempfile
import time
from pathlib import Path

import numpy as np
from larmorx_validation.parity import workbench, workbench_real

#: The calls for a hemisphere (``@``), in the order fMRIPrep's workflows make them, with the numbers as its
#: interfaces write them. What another program makes between them (MSM's sphere) is left out.
CHAIN = (
    "-surface-sphere-project-unproject @.sphere.reg.surf.gii @.fsaverage.surf.gii @.fsLR.surf.gii @.sphere.fsLR.surf.gii",
    "-surface-affine-regression @.sphere.surf.gii @.sphere.fsLR.surf.gii @.affine.txt",
    "-surface-apply-affine @.sphere.surf.gii @.affine.txt @.sphere.turned.surf.gii",
    "-surface-modify-sphere @.sphere.turned.surf.gii 100 @.sphere.rot.surf.gii",
    "-metric-fill-holes @.midthickness.surf.gii @.roi.shape.gii @.filled.shape.gii",
    "-metric-remove-islands @.midthickness.surf.gii @.filled.shape.gii @.cortex.shape.gii",
    "-surface-resample @.midthickness.surf.gii @.sphere.fsLR.surf.gii @.32k.surf.gii BARYCENTRIC @.midthickness.32k.surf.gii",
    "-metric-resample @.thickness.shape.gii @.sphere.fsLR.surf.gii @.32k.surf.gii ADAP_BARY_AREA @.thickness.32k.shape.gii -area-surfs @.midthickness.surf.gii @.midthickness.32k.surf.gii -current-roi @.cortex.shape.gii",
    "-metric-mask @.thickness.32k.shape.gii @.atlasroi.shape.gii @.thickness.masked.shape.gii",
    "-create-signed-distance-volume @.white.surf.gii t1w.nii.gz @.white.dist.nii.gz",
    "-create-signed-distance-volume @.pial.surf.gii t1w.nii.gz @.pial.dist.nii.gz",
    "-volume-to-surface-mapping bold.nii.gz @.midthickness.surf.gii @.bold.func.gii -ribbon-constrained @.white.surf.gii @.pial.surf.gii -volume-roi good.nii.gz",
    "-metric-dilate @.bold.func.gii @.midthickness.surf.gii 10.000000 @.dilated.func.gii -nearest",
    "-metric-mask @.dilated.func.gii @.cortex.shape.gii @.masked.func.gii",
    "-metric-resample @.masked.func.gii @.sphere.fsLR.surf.gii @.32k.surf.gii ADAP_BARY_AREA @.fsLR.func.gii -area-surfs @.midthickness.surf.gii @.midthickness.32k.surf.gii -current-roi @.cortex.shape.gii",
    "-metric-mask @.fsLR.func.gii @.atlasroi.shape.gii @.final.func.gii",
)


def fill(where: Path, source: Path) -> None:
    """Links to the series' files and to the atlases'."""
    where.mkdir()
    for f in source.iterdir():
        (where / f.name).symlink_to(f)
    folder = workbench_real.atlases()
    assert folder is not None
    for side, names in workbench_real.SPHERES.items():
        for name, link in zip(names, ("fsaverage", "fsLR"), strict=True):
            (where / f"{side}.{link}.surf.gii").symlink_to(folder / name)
        (where / f"{side}.atlasroi.shape.gii").symlink_to(folder / f"{side}.atlasroi.32k_fs_LR.shape.gii")  # fmt: skip
        (where / f"{side}.32k.surf.gii").symlink_to(workbench_real.fslr_sphere(side))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("head", choices=workbench_real.SERIES)
    parser.add_argument("--volumes", type=int, default=0, help="the series' first ones (0: all)")
    parser.add_argument("--threads", default="4")
    parser.add_argument("--mode", default="reproduce", choices=("reproduce", "fix"))
    parser.add_argument("--folder", type=Path, help="where the files go (default: a temporary one)")
    args = parser.parse_args()
    if why := workbench.available() or workbench_real.series_unavailable(args.head):
        raise SystemExit(why)
    program, env = workbench.official()  # type: ignore[misc]
    larmorx = workbench.candidate() or []
    source = workbench_real.series(args.head, args.volumes)
    temporary = tempfile.TemporaryDirectory(prefix="lx-workbench-chain_", dir=args.folder)
    root = Path(temporary.name)
    folders = [root / "workbench", root / "larmorx"]
    for d in folders:
        fill(d, source)
    print("| Call | Workbench (s) | larmorx (s) | The output |\n|---|---|---|---|")
    sums, wrong = np.zeros(2), 0
    for line in CHAIN:
        for side in "LR":
            words = line.replace("@", side).split()
            calls = (
                ([str(program), *words], {**env, "OMP_NUM_THREADS": args.threads}),
                ([larmorx[0], "--n-threads", args.threads, "--upstream-defects", args.mode, *larmorx[1:], *words], {"PATH": env["PATH"]}),
            )  # fmt: skip
            took, answers = [], []
            for (argv, e), d in zip(calls, folders, strict=True):
                before = {f.name for f in d.iterdir()}
                start = time.perf_counter()
                p = subprocess.run(argv, env=e, cwd=d, capture_output=True, text=True, check=True)
                took.append(time.perf_counter() - start)
                name = str(program) if d == folders[0] else "wb_command"
                new = {f.name: workbench.masked(f.read_bytes(), name, False) for f in d.iterdir() if f.name not in before}  # fmt: skip
                said = [s for s in p.stderr.splitlines(True) if not s.startswith("larmorx: ")]
                answers.append((p.stdout, "".join(said), new))
            sums += took
            name, same = " ".join(answers[0][2]), answers[0] == answers[1]
            wrong += not same
            print(f"| `{words[0]}` {side} | {took[0]:.2f} | {took[1]:.2f} | {name}: {'the same' if same else 'DIFFERS'} |", flush=True)  # fmt: skip
    print(f"\n{2 * len(CHAIN)} calls, {wrong} different; Workbench {sums[0]:.1f} s, larmorx {sums[1]:.1f} s, {args.threads} threads, load {os.getloadavg()[0]:.0f}")  # fmt: skip
    temporary.cleanup()


if __name__ == "__main__":
    main()
