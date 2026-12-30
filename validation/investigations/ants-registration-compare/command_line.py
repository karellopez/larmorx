# SPDX-License-Identifier: Apache-2.0
"""antsRegistration's command line on small made images: exit status, messages and files, of ANTs (a black box) and
of any other program beside it (open: ``specs/antsRegistration.md``, sections 2, 5 and 8).

    WORK=<a scratch folder> python -P command_line.py [--candidate 'COMMAND'] [--case NAME ...] [--long] [--verbose]
"""

import argparse
import os
import re
import shlex
import shutil
import subprocess
from pathlib import Path

import numpy as np

WORKSPACE = Path(os.environ.get("LARMORX_WORKSPACE", Path(__file__).resolve().parents[7]))
ANTS = WORKSPACE / "oracles/ants-2.6.5/bin/antsRegistration"
D = "-d 3 -o {o}"
RIGID = "-t Rigid[0.1] -m MeanSquares[{f},{m},1] -c 2 -f 1 -s 0vox"
SYN = "-t SyN[0.1,3,0] -m CC[{f},{m},1,2] -c 2 -f 1 -s 0vox"
CASES = {
    "no arguments": "",
    "no dimension": f"-o {{o}} {RIGID}",
    "dimension 5": f"-d 5 -o {{o}} {RIGID}",
    "no output": f"-d 3 {RIGID}",
    "no transform": f"{D} -m MeanSquares[{{f}},{{m}},1] -c 2 -f 1 -s 0vox",
    "no metric": f"{D} -t Rigid[0.1] -c 2 -f 1 -s 0vox",
    "no convergence": f"{D} -t Rigid[0.1] -m MeanSquares[{{f}},{{m}},1] -f 1 -s 0vox",
    "no shrink factors": f"{D} -t Rigid[0.1] -m MeanSquares[{{f}},{{m}},1] -c 2 -s 0vox",
    "no sigmas": f"{D} -t Rigid[0.1] -m MeanSquares[{{f}},{{m}},1] -c 2 -f 1",
    "plain": f"{D} {RIGID}",
    "long names": "--dimensionality 3 --output {o} --transform Rigid[0.1] --metric MeanSquares[{f},{m},1] --convergence 2 "
    "--shrink-factors 1 --smoothing-sigmas 0vox",
    "an equals sign": f"--dimensionality=3 --output={{o}} {RIGID}",
    "blanks in brackets": "-d 3 -o {o} -t 'Rigid[ 0.1 ]' -m 'MeanSquares[ {f}, {m}, 1 ]' -c '[ 2, 1e-6, 10 ]' -f 1 -s 0vox",
    "brackets as words": "-d 3 -o {o} -t Rigid[ 0.1 ] -m MeanSquares[ {f}, {m}, 1 ] -c [ 2, 1e-6, 10 ] -f 1 -s 0vox",
    "an unknown option": f"{D} --nonsense 3 {RIGID}",
    "an unknown transform": f"{D} -t Bend[0.1] -m MeanSquares[{{f}},{{m}},1] -c 2 -f 1 -s 0vox",
    "an unknown metric": f"{D} -t Rigid[0.1] -m Ssim[{{f}},{{m}},1] -c 2 -f 1 -s 0vox",
    "an unknown sampling": f"{D} -t Rigid[0.1] -m MeanSquares[{{f}},{{m}},1,NA,Dense,0.5] -c 2 -f 1 -s 0vox",
    "a sampling of 0": f"{D} -t Rigid[0.1] -m MeanSquares[{{f}},{{m}},1,NA,Regular,0] -c 2 -f 1 -s 0vox",
    "a sampling of 2": f"{D} -t Rigid[0.1] -m MeanSquares[{{f}},{{m}},1,NA,Regular,2] -c 2 -f 1 -s 0vox",
    "a window of 1": f"{D} -t Rigid[0.1] -m MeanSquares[{{f}},{{m}},1] -c [2,1e-6,1] -f 1 -s 0vox",
    "fewer -c than -t": f"{D} -t Rigid[0.1] -m MeanSquares[{{f}},{{m}},1] {RIGID}",
    "levels that differ": f"{D} -t Rigid[0.1] -m MeanSquares[{{f}},{{m}},1] -c 2x2 -f 1 -s 0vox",
    "one sigma, two levels": f"{D} -t Rigid[0.1] -m MeanSquares[{{f}},{{m}},1] -c 2x2 -f 2x1 -s 1vox",
    "no fixed image": f"{D} -t Rigid[0.1] -m MeanSquares[{{none}},{{m}},1] -c 2 -f 1 -s 0vox",
    "no moving image": f"{D} -t Rigid[0.1] -m MeanSquares[{{f}},{{none}},1] -c 2 -f 1 -s 0vox",
    "no initial transform": f"{D} -r {{none}} {RIGID}",
    "an initial transform of images": f"{D} -r [{{f}},{{m}},1] {RIGID}",
    "an unknown feature": f"{D} -r [{{f}},{{m}},7] {RIGID}",
    "a mask that is not there": f"{D} -x [{{none}},NULL] {RIGID}",
    "one mask, two stages": f"{D} -t Rigid[0.1] -m MeanSquares[{{f}},{{m}},1] -c 2 -f 1 -s 0vox -x [{{k}},{{k}}] {SYN}",
    "two masks, three stages": f"{D} {RIGID} -x [{{k}},{{k}}] {RIGID} -x [{{k}},NULL] {SYN}",
    "linear, then SyN": f"{D} {RIGID} {SYN}",
    "SyN alone": f"{D} {SYN}",
    "SyN then linear": f"{D} {SYN} {RIGID}",
    "not collapsed": f"{D} -z 0 {RIGID} {SYN}",
    "composites": f"{D} -a 1 {RIGID} {SYN}",
    "composites not collapsed": f"{D} -a 1 -z 0 {RIGID} {SYN}",
    "warped": f"-d 3 -o [{{o}},{{o}}w.nii.gz,{{o}}i.nii.gz] {RIGID} {SYN}",
    "single precision": f"{D} --float 1 {RIGID} {SYN}",
    "an unknown interpolation": f"-d 3 -n Best -o [{{o}},{{o}}w.nii.gz] {RIGID}",
    "a composite as a start": f"{D} -r {{c}} {RIGID}",
    "the start's inverse": f"{D} -r [{{a}},1] {RIGID}",
    "the last level not run": f"{D} -t SyN[0.1,3,0] -m CC[{{f}},{{m}},1,2] -c 2x0 -f 2x1 -s 1x0vox",
    "no iterations": f"{D} -t SyN[0.1,3,0] -m CC[{{f}},{{m}},1,2] -c 0 -f 1 -s 0vox",
    "linear, no iterations": f"{D} -t Rigid[0.1] -m MeanSquares[{{f}},{{m}},1] -c 0 -f 1 -s 0vox",
    "Demons in a linear stage": f"{D} -t Rigid[0.1] -m Demons[{{f}},{{m}},1] -c 2 -f 1 -s 0vox",
    "a constant moving image": f"{D} -t Rigid[0.1] -m Mattes[{{f}},{{flat}},1,32] -c 2 -f 1 -s 0vox",
    "weights of the wrong length": f"{D} -g 1x1 {RIGID}",
    "an empty fixed mask": f"{D} -x [{{empty}},NULL] {SYN}",
    "initialized per stage and collapsed": f"{D} -i 1 {RIGID}",
}


def images(work: Path) -> dict[str, Path]:
    import nibabel as nb

    n = 24
    i = np.stack(np.meshgrid(*[np.arange(n)] * 3, indexing="ij"), -1).astype(float)

    def blob(c: list[float], r: list[float]) -> np.ndarray:
        d = np.maximum(0, 1 - (((i - c) / r) ** 2).sum(-1))
        return (
            1000 * d * (1 + 0.3 * ((i[..., 0].astype(int) // 3 + i[..., 1].astype(int) // 4) % 2))
        ).round()

    affine = np.diag([2.0, 2, 2, 1])
    made = {
        "f": blob([11.5, 11.5, 11.5], [8, 7, 9]),
        "m": blob([12.5, 11, 12], [7.5, 7.5, 8.5]),
        "k": (blob([11.5, 11.5, 11.5], [10, 10, 10]) > 0) * 1.0,
        "flat": np.full((n, n, n), 7.0),
        "empty": np.zeros((n, n, n)),
    }
    out = {}
    for name, v in made.items():
        out[name] = work / f"{name}.nii.gz"
        nb.save(nb.Nifti1Image(v.astype(np.int16), affine), out[name])
    out["none"] = work / "not-there.nii.gz"
    return out


def run(
    program: list[str], words: str, files: dict[str, Path], folder: Path
) -> tuple[int, str, list[str]]:
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir()
    for k, v in {**files, "o": folder / "o_"}.items():
        words = words.replace(f"{{{k}}}", str(v))
    env = {**os.environ, "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": "1", "ANTS_RANDOM_SEED": "1"}
    p = subprocess.run(
        [*program, *shlex.split(words)],
        env=env,
        capture_output=True,
        text=True,
        check=False,
        timeout=300,
    )
    text = (
        (p.stdout + "\n" + p.stderr)
        .replace(str(folder) + "/", "")
        .replace(str(files["f"].parent), "<work>")
    )
    text = "\n".join(
        re.sub(r"0x[0-9a-f]{6,}", "0x...", t.rstrip()) for t in text.splitlines() if t.strip()
    )
    return p.returncode, text, sorted(q.name for q in folder.iterdir())


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("--candidate")
    p.add_argument("--case", action="append")
    p.add_argument("--long", action="store_true", help="whole messages")
    p.add_argument("--verbose", action="store_true", help="-v 1 added to every call")
    a = p.parse_args()
    extra = " -v 1" if a.verbose else ""
    work = Path(os.environ["WORK"]).absolute()
    work.mkdir(parents=True, exist_ok=True)
    files = images(work)
    run([str(ANTS)], f"-d 3 -a 1 -o {work}/start_ {RIGID} {SYN}", files, work / "one")
    run([str(ANTS)], f"-d 3 -o {work}/start_ {RIGID}", files, work / "one")
    files |= {"c": work / "start_Composite.h5", "a": work / "start_0GenericAffine.mat"}
    same = 0
    for name in a.case or CASES:
        status, text, names = run([str(ANTS)], CASES[name] + extra, files, work / "ants")
        said = text if a.long else " / ".join(text.splitlines()[:4])[:300]
        print(f"## {name}\n   {status} | {' '.join(names) or 'no file'} | {said}")
        if a.candidate:
            other = run(shlex.split(a.candidate), CASES[name] + extra, files, work / "candidate")
            parts = [
                k
                for k, x, y in zip(
                    ("status", "text", "files"), (status, text, names), other, strict=True
                )
                if x != y
            ]
            same += not parts
            if parts:
                print(
                    f"   DIFFERS in {', '.join(parts)}: {other[0]} | {' '.join(other[2])} | {other[1][:400]!r}"
                )
    if a.candidate:
        print(f"{same} of {len(a.case or CASES)} alike")


if __name__ == "__main__":
    main()
