# SPDX-License-Identifier: Apache-2.0
"""fMRIPrep's own Workbench (2.0.1, in its image) against 2.2.1 on fMRIPrep's calls (README.md): every call of the
chain on the same files, then each version's whole chain."""

import argparse
import subprocess
import tempfile
from pathlib import Path

import numpy as np
from chain import CHAIN, fill
from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import workbench, workbench_real
from larmorx_validation.parity.workbench_content import Gifti, Volume, numbers, unlike

#: More of the command that was rewritten between the two versions.
MORE = (
    "-metric-dilate @.bold.func.gii @.midthickness.surf.gii 10.000000 @.weighted.func.gii",
    "-metric-dilate @.bold.func.gii @.midthickness.surf.gii 4 @.linear.func.gii -linear -column 1",
    "-metric-dilate @.bold.func.gii @.midthickness.surf.gii 10 @.region.func.gii -nearest -bad-vertex-roi @.cortex.shape.gii",
    "-volume-to-surface-mapping bold.nii.gz @.midthickness.surf.gii @.weights.func.gii -ribbon-constrained @.white.surf.gii @.pial.surf.gii -volume-roi weights.nii.gz -weighted -bad-vertices-out @.bad.func.gii",
)


def versions(threads: int) -> dict[str, tuple[list[str], dict[str, str]]]:
    """Each version's command line up to its arguments, and its environment (``@`` stands for the folder)."""
    ws, found = workspace(), workbench.official()
    if ws is None or found is None:
        raise SystemExit(workbench.available())
    image = ws / "oracles/images/fmriprep-25.2.6.sif"
    if not image.exists():
        raise SystemExit(f"no {image}")
    inside = ["apptainer", "exec", "--cleanenv", "--containall", "--env", f"OMP_NUM_THREADS={threads}", "-B", "@", "-B", str(ws), "--pwd", "@", str(image), "wb_command"]  # fmt: skip
    program, env = found
    return {
        "2.2.1": ([str(program)], {**env, "OMP_NUM_THREADS": str(threads)}),
        "2.0.1": (inside, {"PATH": "/usr/bin:/bin", "HOME": "/nonexistent"}),
    }


def run(version: tuple[list[str], dict[str, str]], words: list[str], at: Path) -> dict[str, bytes]:
    """A call in a folder; the files it wrote."""
    before = {p.name for p in at.iterdir()}
    argv, env = version
    p = subprocess.run([*(w.replace("@", str(at)) for w in argv), *words], env=env, cwd=at, capture_output=True, text=True, check=False)  # fmt: skip
    if p.returncode:
        raise SystemExit(f"{' '.join(words)}: {p.returncode}: {p.stderr[-500:]}")
    return {p.name: p.read_bytes() for p in at.iterdir() if p.name not in before}


def arrays(content: bytes) -> list[np.ndarray]:
    """A file's numbers."""
    if (g := Gifti.of(content)) is not None:
        return g.arrays
    if (v := Volume.of(content)) is not None:
        return [v.raw]
    return [np.array(numbers(content.decode()) or [])]


def compared(a: bytes, b: bytes) -> str:
    """How the older version's file differs from the newer one's."""
    x, y = arrays(a), arrays(b)
    if [v.shape for v in x] != [v.shape for v in y]:
        return "OTHER SIZES"
    said = []
    if sum(int((~((p == q) | ((p != p) & (q != q)))).sum()) for p, q in zip(x, y, strict=True)):
        # (a metric's columns side by side, else what the file holds)
        p, q = ([np.stack([v.ravel() for v in z], 1)] if len({v.size for v in z}) == 1 else z for z in (x, y))  # fmt: skip
        for u, v in zip(p, q, strict=True):
            differ = ~((u == v) | ((u != u) & (v != v)))
            if differ.any():
                rows = int(differ.reshape(len(u), -1).any(1).sum())
                far = np.abs(u.astype(float) - v)[differ]
                wide = np.ptp(v[np.isfinite(v)].astype(float))
                said.append(f"{int(differ.sum())} of {u.size} numbers in {rows} of {len(u)} rows; largest {far.max():.3g}, {far.max() / wide:.2g} of the range")  # fmt: skip
    said = said or ["the same numbers"]
    p, q = Gifti.of(a), Gifti.of(b)
    if p is not None and q is not None and (why := unlike(p.root, q.root)):
        said.append(why[:160])
    return "; ".join(said)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("head", choices=workbench_real.SERIES)
    parser.add_argument("--volumes", type=int, default=20, help="the series' first ones (0: all)")
    parser.add_argument("--threads", type=int, default=4)
    args = parser.parse_args()
    if why := workbench_real.series_unavailable(args.head):
        raise SystemExit(why)
    both = versions(args.threads)
    source = workbench_real.series(args.head, args.volumes)
    with tempfile.TemporaryDirectory(prefix="lx-workbench-versions_") as folder:
        old, new = (Path(folder) / k for k in ("old", "new"))
        for d in (old, new):
            fill(d, source)
        print("| Call | 2.0.1 on 2.2.1's files | 2.0.1's own chain |\n|---|---|---|")
        for line in (*CHAIN, *MORE):
            for side in "LR":
                words = [*line.replace("@", side).split(), "-disable-provenance"]
                theirs = run(both["2.2.1"], words, new)
                kept = {k: (new / k).rename(new / f"kept-{k}") for k in theirs}
                on_same = run(both["2.0.1"], words, new)
                for name in theirs:
                    (new / name).unlink()
                    kept[name].rename(new / name)
                own = run(both["2.0.1"], words, old)
                if sorted(on_same) != sorted(theirs) or sorted(own) != sorted(theirs):
                    raise SystemExit(f"{line}: other files")
                for name, b in theirs.items():
                    print(f"| `{words[0]}` {name} | {compared(on_same[name], b)} | {compared(own[name], b)} |", flush=True)  # fmt: skip


if __name__ == "__main__":
    main()
