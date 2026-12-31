# SPDX-License-Identifier: Apache-2.0
"""The command lines of N4BiasFieldCorrection, Atropos and antsAI on small made images: exit status, messages and
files, of ANTs (a black box) and of any other program beside it (open: the three specifications' sections on refusals).

    WORK=<a scratch folder> python -P command_line.py PROGRAM [--candidate 'COMMAND'] [--case NAME ...] [--long] [--verbose]
"""

import argparse
import importlib.util
import os
import shlex
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location(
    "registration_command_line", HERE.parent / "ants-registration-compare/command_line.py"
)
reg = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(reg)
N4 = "-d 3 -i {f} -s 2 -c [3x2,0]"
AT = "-d 3 -a {f} -x {k} -i KMeans[3] -m [0.1,1x1x1] -c [2,0] -r 0"
AO = "-o [{o}l.nii.gz,{o}p%02d.nii.gz]"
AI = "-d 3 -m Mattes[{f},{m},16,Regular,0.5] -o {o}a.mat"
CASES = {
    "N4BiasFieldCorrection": {
        "no arguments": "",
        "short help": "-h",
        "version": "--version",
        "no input": "-d 3 -o {o}c.nii.gz",
        "no input, no dimension": "-o {o}c.nii.gz",
        "an input that is not there": "-d 3 -i {none} -o {o}c.nii.gz",
        "no output": N4,
        "no dimension": "-i {f} -s 2 -c [3x2,0] -o {o}c.nii.gz",
        "dimension 5": "-d 5 -i {f} -o {o}c.nii.gz",
        "one output": f"{N4} -o {{o}}c.nii.gz",
        "two outputs": f"{N4} -o [{{o}}c.nii.gz,{{o}}b.nii.gz]",
        "brackets as words": "-d 3 -i {f} -s 2 -c [ 3x2, 0 ] -b [ 200 ] -o [ {o}c.nii.gz, {o}b.nii.gz ]",
        "values without brackets": "-d 3 -i {f} -s 2 -c 3x2 -b 40 -t 0.2 -o {o}c.nii.gz",
        "a mask": f"{N4} -x {{k}} -o {{o}}c.nii.gz",
        "a mask that is not there": f"{N4} -x {{none}} -o {{o}}c.nii.gz",
        "a weight that is not there": f"{N4} -w {{none}} -o {{o}}c.nii.gz",
        "a mask on another grid": f"{N4} -x {{grid}} -o {{o}}c.nii.gz",
        "a weight on another grid": f"{N4} -w {{grid}} -o {{o}}c.nii.gz",
        "a weight of zeros": f"{N4} -w {{empty}} -o {{o}}c.nii.gz",
        "a mask of zeros": f"{N4} -x {{empty}} -o {{o}}c.nii.gz",
        "a constant image": "-d 3 -i {flat} -s 2 -c [3x2,0] -o {o}c.nii.gz",
        "a mesh of two": f"{N4} -b [2x2] -o {{o}}c.nii.gz",
        "a mesh": f"{N4} -b [2x1x1,2] -o {{o}}c.nii.gz",
        "a shrink factor of 0": "-d 3 -i {f} -s 0 -c [2,0] -o {o}c.nii.gz",
        "a shrink factor of 2.5": "-d 3 -i {f} -s 2.5 -c [2,0] -o {o}c.nii.gz",
        "a word for a number": "-d 3 -i {f} -s two -c [2,0] -o {o}c.nii.gz",
        "an unknown option": f"{N4} --nonsense 3 -o {{o}}c.nii.gz",
        "an unknown ending": f"{N4} -o {{o}}c.xyz",
        "a folder that is not there": f"{N4} -o {{o}}no/c.nii.gz",
    },
    "Atropos": {
        "no arguments": "",
        "no image": f"-d 3 -x {{k}} -i KMeans[3] {AO}",
        "no mask": f"-d 3 -a {{f}} -i KMeans[3] {AO}",
        "no initialization": f"-d 3 -a {{f}} -x {{k}} {AO}",
        "no output": AT,
        "plain": f"{AT} {AO}",
        "defaults": f"-d 3 -a {{f}} -x {{k}} -i KMeans[3] -r 0 {AO}",
        "labels only": f"{AT} -o {{o}}l.nii.gz",
        "no dimension": f"-a {{f}} -x {{k}} -i KMeans[3] -c [1,0] -r 0 {AO}",
        "one class": f"-d 3 -a {{f}} -x {{k}} -i KMeans[1] -c [1,0] -r 0 {AO}",
        "no classes": f"-d 3 -a {{f}} -x {{k}} -i KMeans -c [1,0] -r 0 {AO}",
        "an unknown initialization": f"-d 3 -a {{f}} -x {{k}} -i Magic[3] -r 0 {AO}",
        "an unknown model": f"{AT} -k Cauchy {AO}",
        "an unknown formulation": f"{AT} -p Kant[1] {AO}",
        "an image that is not there": f"-d 3 -a {{none}} -x {{k}} -i KMeans[3] -r 0 {AO}",
        "a mask that is not there": f"-d 3 -a {{f}} -x {{none}} -i KMeans[3] -r 0 {AO}",
        "a mask on another grid": f"-d 3 -a {{f}} -x {{grid}} -i KMeans[3] -r 0 {AO}",
        "a mask of zeros": f"-d 3 -a {{f}} -x {{empty}} -i KMeans[3] -r 0 {AO}",
        "a constant image": f"-d 3 -a {{flat}} -x {{k}} -i KMeans[3] -r 0 {AO}",
        "centres given": f"-d 3 -a {{f}} -x {{k}} -i KMeans[3,10x40x90] -m [0.1,1x1x1] -c [2,0] -r 0 {AO}",
        "Otsu": f"-d 3 -a {{f}} -x {{k}} -i Otsu[3] -m [0.1,1x1x1] -c [2,0] -r 0 {AO}",
        "Random": f"-d 3 -a {{f}} -x {{k}} -i Random[2] -m [0.1,1x1x1] -c [2,0] -r 0 {AO}",
        "a label image": f"-d 3 -a {{f}} -x {{k}} -i PriorLabelImage[2,{{k}},0.5] -c [2,0] -r 0 {AO}",
        "ICM in brackets": f"{AT} -g [1,1] {AO}",
        "ICM off": f"{AT} -g 0 {AO}",
        "an unknown option": f"{AT} --nonsense 3 {AO}",
        "a radius of two numbers": f"-d 3 -a {{f}} -x {{k}} -i KMeans[3] -m [0.1,1x1] -c [2,0] -r 0 {AO}",
    },
    "antsAI": {
        "no arguments": "",
        "one argument": "-d",
        "no metric": "-d 3 -o {o}a.mat",
        "no output": "-d 3 -m Mattes[{f},{m},16,Regular,0.5]",
        "no dimension": "-m Mattes[{f},{m},16,Regular,0.5] -o {o}a.mat",
        "dimension 5": "-d 5 -m Mattes[{f},{m},16,Regular,0.5] -o {o}a.mat",
        "no transform": AI,
        "no iterations": f"{AI} -t Affine[0.1]",
        "affine": f"{AI} -t Affine[0.1] -s [90,0.5] -c [2,1e-6,3]",
        "rigid": f"{AI} -t Rigid[0.1] -s [90,0.5] -c [2,1e-6,3]",
        "similarity": f"{AI} -t Similarity[0.1] -s [90,0.5] -c [2,1e-6,3]",
        "centres of mass": f"{AI} -t AlignCentersOfMass",
        "geometric centres": f"{AI} -t AlignGeometricCenters",
        "centres of mass with iterations": f"{AI} -t AlignCentersOfMass -s [90,0.5] -c [2,1e-6,3]",
        "principal axes": f"{AI} -t Rigid[0.1] -p 1",
        "a translation grid": f"{AI} -t Affine[0.1] -s [180,0.5] -g [5,0x5x0] -c [2,1e-6,3]",
        "a grid of two numbers": f"{AI} -t Affine[0.1] -s [180,0.5] -g [5,0x5] -c [2,1e-6,3]",
        "correlation": "-d 3 -m GC[{f},{m},1,Regular,0.5] -o {o}a.mat -t Affine[0.1] -s [90,0.5] -c [2,1e-6,3]",
        "an unknown metric": "-d 3 -m Ssim[{f},{m},16,Regular,0.5] -o {o}a.mat -t Affine[0.1] -c 2",
        "an unknown metric, no iterations": "-d 3 -m Ssim[{f},{m},16,Regular,0.5] -o {o}a.mat -t Affine[0.1]",
        "an unknown transform": f"{AI} -t Bend[0.1] -c 2",
        "an unknown sampling": "-d 3 -m Mattes[{f},{m},16,Dense,0.5] -o {o}a.mat -t Affine[0.1] -c 2",
        "an image that is not there": "-d 3 -m Mattes[{f},{none},16,Regular,0.5] -o {o}a.mat -t Affine[0.1] -c 2",
        "a fixed mask": f"{AI} -t Affine[0.1] -s [180,0.5] -c [2,1e-6,3] -x {{k}}",
        "both masks": f"{AI} -t Affine[0.1] -s [180,0.5] -c [2,1e-6,3] -x [{{k}},{{k}}]",
        "a mask that is not there": f"{AI} -t Affine[0.1] -s [180,0.5] -c [2,1e-6,3] -x {{none}}",
        "an empty mask": f"{AI} -t Affine[0.1] -s [180,0.5] -c [2,1e-6,3] -x {{empty}}",
        "an unknown option": f"{AI} -t Affine[0.1] --nonsense 3",
        "an unknown ending": "-d 3 -m Mattes[{f},{m},16,Regular,0.5] -o {o}a.xyz -t Affine[0.1]",
    },
}


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("program", choices=tuple(CASES))
    p.add_argument("--candidate")
    p.add_argument("--case", action="append")
    p.add_argument("--long", action="store_true", help="whole messages")
    p.add_argument("--verbose", action="store_true", help="-v 1 added to every call")
    a = p.parse_args()
    work = Path(os.environ["WORK"]).absolute()
    work.mkdir(parents=True, exist_ok=True)
    files = reg.images(work)
    import nibabel as nb

    image = nb.load(files["f"])
    other = image.affine.copy()
    other[:3, 3] += 3.0
    files["grid"] = work / "grid.nii.gz"
    nb.save(nb.Nifti1Image(np.asarray(nb.load(files["k"]).dataobj), other), files["grid"])
    ants, same = str(reg.ANTS.with_name(a.program)), 0
    names = a.case or list(CASES[a.program])
    for name in names:
        words = CASES[a.program][name] + (" -v 1" if a.verbose and name != "no arguments" else "")
        got = reg.run([ants], words, files, work / "ants")
        said = got[1] if a.long else " / ".join(got[1].splitlines()[:4])[:300]
        print(f"## {name}\n   {got[0]} | {' '.join(got[2]) or 'no file'} | {said}", flush=True)
        if a.candidate:
            mine = reg.run(shlex.split(a.candidate), words, files, work / "candidate")
            parts = [
                k for k, x, y in zip(("status", "text", "files"), got, mine, strict=True) if x != y
            ]
            same += not parts
            if parts:
                said = f"{mine[0]} | {' '.join(mine[2])} | {mine[1][:400]!r}"
                print(f"   DIFFERS in {', '.join(parts)}: {said}")
    if a.candidate:
        print(f"{same} of {len(names)} alike")


if __name__ == "__main__":
    main()
