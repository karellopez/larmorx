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
from larmorx_validation.parity import workbench, workbench_real, workbench_values
from larmorx_validation.parity.workbench_content import Gifti, Volume
from larmorx_validation.parity.workbench_files import array, gifti
from larmorx_validation.parity.workbench_ties import EQUAL, Line, is_tie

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


class ByValue:
    """A clean room's chain judged by value (``specs/wb-command.md`` §10): the files nothing reads after them agree
    within 1e-3 of each column's range, with the same vertices without data and the same voxels of the ribbon between
    the two surfaces, but for vertices that get data from a proven tie."""

    SHARE = 1e-3

    def __init__(self, official: Path, clean: Path) -> None:
        self.folders = (clean, official)
        self.ties: dict[str, set[int]] = {"L": set(), "R": set()}

    def _columns(self, name: str) -> tuple[np.ndarray, np.ndarray]:
        found = [Gifti.of((d / name).read_bytes()) for d in self.folders]
        assert found[0] is not None and found[1] is not None
        return found[0].columns(), found[1].columns()

    def _far(self, name: str) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
        a, b = self._columns(name)
        limits = workbench_values.within(b, self.SHARE)
        return a, b, limits, workbench_values.beyond(a, b, limits)

    def look(self, words: list[str], side: str, name: str) -> str:
        """What is said of a call's output ``name``."""
        if words[0] in ("-metric-dilate", "-volume-to-surface-mapping"):
            a, b, limits, far = self._far(name)
            choices = workbench_values._provers()[words[0][1:]](Line.of(words, self.folders[1]))
            for v in np.flatnonzero(far.any(1)):
                for c in np.flatnonzero(far[v]):
                    x, y = (z[v, c : c + 1].astype(float) for z in (a, b))
                    if not is_tie(choices(int(v), int(c), y), x, y, float(limits[c])):
                        return f"WRONG: vertex {v}, column {c}: {x[0]!r} / {y[0]!r} is no tie"
                self.ties[side].add(int(v))
            return f"{len(self.ties[side])} vertices are ties"
        if name.endswith((".thickness.masked.shape.gii", ".final.func.gii")):
            return self._last(name, side)
        if name.endswith(".pial.dist.nii.gz"):
            both = [[Volume.of((d / f"{side}.{k}.dist.nii.gz").read_bytes()).raw for k in ("white", "pial")] for d in self.folders]  # fmt: skip
            ribbons = [(white > 0) & (pial < 0) for white, pial in both]
            other = ribbons[0] != ribbons[1]
            # (the middle of a voxel may lie on a surface)
            on = np.minimum(*map(np.abs, both[1])) <= EQUAL
            wrong, n = int((other & ~on).sum()), int(ribbons[1].sum())
            if wrong or other.sum() > workbench_values.TIES * n:
                return f"WRONG: {wrong} voxels of the ribbon"
            return f"the same ribbon of {n} voxels, but for {int(other.sum())} on a surface"
        return "read by later calls"

    def _last(self, name: str, side: str) -> str:
        a, b, limits, far = self._far(name)
        empty = int(((a == 0).all(1) != (b == 0).all(1)).sum())
        if empty:
            return f"WRONG: {empty} vertices with data in one of the two"
        vertices = np.flatnonzero(far.any(1))
        if len(vertices):
            data = "masked" if name.endswith("final.func.gii") else "thickness"
            call = next(x for x in CHAIN if x.startswith(f"-metric-resample @.{data}"))
            line = Line.of(call.replace("@", side).split(), self.folders[1])
            choices = workbench_values._provers()["metric-resample"](line)
            n = len(self._columns(f"{side}.cortex.shape.gii")[1])
            asked = gifti(array(np.isin(np.arange(n), list(self.ties[side])).astype(float)))
            line.params[0], line.params[4] = "asked.func.gii", "answer.func.gii"
            answer = Gifti.of(line.ask(line.words(), {"asked.func.gii": asked.encode()})["answer.func.gii"])  # fmt: skip
            assert answer is not None

            def tied(v: int) -> bool:
                pairs = [(int(c), a[v, c : c + 1].astype(float), b[v, c : c + 1].astype(float)) for c in np.flatnonzero(far[v])]  # fmt: skip
                return all(is_tie(choices(v, c, y), x, y, float(limits[c])) for c, x, y in pairs)

            wrong = [int(v) for v in vertices if not (answer.columns()[v, 0] > 0 or tied(int(v)))]  # fmt: skip
            if wrong:
                v = wrong[0]
                return f"WRONG: {len(wrong)} vertices, the first {v}: {a[v][:3]} / {b[v][:3]}"
        largest = float(np.nanmax(np.abs(a.astype(float) - b), initial=0))
        return f"within the threshold, {len(vertices)} vertices by ties; largest difference {largest:.3g}"  # fmt: skip


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("head", choices=workbench_real.SERIES)
    parser.add_argument("--volumes", type=int, default=0, help="the series' first ones (0: all)")
    parser.add_argument("--threads", default="4")
    parser.add_argument("--mode", default="reproduce", choices=("reproduce", "fix"))
    parser.add_argument("--by-value", action="store_true", help="judged as a clean room's chain is")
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
    judge = ByValue(*folders) if args.by_value else None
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
                err = [s for s in p.stderr.splitlines(True) if not s.startswith("larmorx: ")]
                answers.append((p.stdout, "".join(err), new))
            sums += took
            name, same = " ".join(answers[0][2]), answers[0] == answers[1]
            said = "the same" if same else "DIFFERS"
            if judge is not None:
                said = judge.look(words, side, name)
                same = not said.startswith("WRONG")
            wrong += not same
            print(f"| `{words[0]}` {side} | {took[0]:.2f} | {took[1]:.2f} | {name}: {said} |", flush=True)  # fmt: skip
    print(f"\n{2 * len(CHAIN)} calls, {wrong} {'wrong' if judge else 'different'}; Workbench {sums[0]:.1f} s, larmorx {sums[1]:.1f} s, {args.threads} threads, load {os.getloadavg()[0]:.0f}")  # fmt: skip
    temporary.cleanup()


if __name__ == "__main__":
    main()
