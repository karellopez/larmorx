# SPDX-License-Identifier: Apache-2.0
"""Calls of ``recon-all`` drawn by chance, FreeSurfer's and larmorx's side by side with stand-ins:

    python -P draw.py <stand-in> <candidate> [--seed 1] [--count 200] [--jobs 4] [--keep <differences.txt>] [--long]

A call that differs is kept whole, with its differences, at the end of a file. Flags of neural networks, of texts (``-help``) and of other
programs (``-mail``) are left out: they are refused or not compared (README.md)."""

import argparse
import sys
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
import ask
import compare
import recon

GROUPS = [
    "-all",
    "-autorecon1",
    "-autorecon2",
    "-autorecon3",
    "-autorecon2-volonly",
    "-autorecon2-perhemi",
    "-autorecon2-inflate1",
    "-autorecon2-cp",
    "-autorecon2-wm",
    "-autorecon-pial",
    "-subcortseg",
    "-finalsurfs",
    "-autorecon-hemi=lh",
    "-autorecon-hemi=rh",
    "-surfonly",
    "-autorecon3-T2pial",
]
STEPS = [
    "motioncor",
    "talairach",
    "nuintensitycor",
    "normalization",
    "skullstrip",
    "gcareg",
    "canorm",
    "careg",
    "rmneck",
    "calabel",
    "normalization2",
    "maskbfs",
    "segmentation",
    "fill",
    "tessellate",
    "smooth1",
    "inflate1",
    "qsphere",
    "fix",
    "smooth2",
    "inflate2",
    "curvHK",
    "sphere",
    "surfreg",
    "jacobian_white",
    "jacobian_dist0",
    "avgcurv",
    "cortparc",
    "whitesurfs",
    "pialsurfs",
    "curvstats",
    "cortribbon",
    "cortparc2",
    "cortparc3",
    "parcstats",
    "parcstats2",
    "parcstats3",
    "pctsurfcon",
    "hyporelabel",
    "apas2aseg",
    "aparc2aseg",
    "segstats",
    "wmparc",
    "balabels",
]
OTHER = [
    "-tal-check",
    "-notal-check",
    "-deface",
    "-ccseg",
    "-asegmerge",
    "-autodetgwstats",
    "-no-autodetgwstats",
    "-white-preaparc",
    "-no-white-preaparc",
    "-cortex-label",
    "-no-cortex-label",
    "-aparc+aseg-stats",
    "-lgi",
    "-vno-check",
    "-3T",
    "-schwartzya3t-atlas",
    "-use-mritotal",
    "-talairach-nu",
    "-no-emreg",
    "-no-emreg-strip",
    "-no-emreg-aseg",
    "-no-numakeuchar",
    "-no-mprage",
    "-norandomness",
    "-randomness",
    "-canorm-usecps",
    "-wsless",
    "-wsmore",
    "-wsatlas",
    "-no-wsgcaatlas",
    "-wstalxfm",
    "-gcut",
    "-bigventricles",
    "-secondpassrenorm",
    "-uncompress",
    "-no-ca-align-after",
    "-no-ca-align",
    "-nowmsa",
    "-wmseg-from-aseg",
    "-nothicken",
    "-no-allow-filled-edit",
    "-no-fix-with-ga",
    "-use-new-fixer",
    "-th3",
    "-noaseg",
    "-no-use-aseg",
    "-noaseg-inorm2",
    "-nosubcortseg",
    "-cm",
    "-hires",
    "-cubic",
    "-cw256",
    "-conform-dc",
    "-parallel",
    "-hemi=lh",
    "-rh",
    "-force-update",
    "-ants-n3",
    "-no-ants-denoise",
    "-no-remesh",
    "-decimate",
    "-rip-wmsa",
    "-rip-lesion",
    "-first-peak-d1",
    "-no-defects-cortex",
    "-stopmask-scm",
    "-fix-acj",
    "-clean",
    "-clean-bm",
    "-clean-aseg",
    "-clean-wm",
    "-clean-tal",
    "-clean-lta",
    "-clean-cp",
    "-clean-seed",
    "-clean-filled",
    "-clean-T2",
    "-show-edits",
    "-noappend",
    "-no-isrunning",
    "-noneg",
    "-T2=T2.nii",
    "-FLAIR=FLAIR.nii",
    "-T2pial",
    "-xmask=mask.mgz",
    "-openmp=3",
    "-nuiterations=3",
    "-norm3diters=2",
    "-normmaxgrad=1.5",
    "-norm1-b=5",
    "-norm1-n=3",
    "-norm2-b=6",
    "-norm2-n=4",
    "-wsthresh=20",
    "-seg-wlo=90",
    "-seg-ghi=110",
    "-pons-crs=1=2=3",
    "-cc-crs=4=5=6",
    "-wsseed=7=8=9",
    "-expert=<SD>/e.txt",
    "-emregmask=mask.mgz",
    "-mps_n_averages=5",
    "-rng-seed=77",
    "-wsizemm=11",
    "-gcareg-iters=2",
    "-gcareg-tol=0.1",
    "-watershed=atlas",
    "-decimation-area=0.7",
    "-qcache",
    "-measure=thickness",
    "-fwhm=5",
    "-termscript=lta_convert",
]


def draw(rng: np.random.Generator, long: bool) -> str:
    if long:
        scene = "long"
        who = (
            ["-long", str(rng.choice(["t1", "t2"])), "b"]
            if rng.random() < 0.7
            else ["-base", "b", "-tp", "t1", "-tp", "t2"]
        )
    else:
        scene, who = str(rng.choice(["new", "done", "done", "two"])), ["-s", "sub"]
    words = (
        [str(rng.choice(GROUPS))]
        if rng.random() < 0.6
        else [f"-{s}" for s in rng.choice(STEPS, rng.integers(1, 6))]
    )
    words += [f"-no{s}" for s in rng.choice(STEPS, rng.integers(0, 3))]
    words += [str(w) for w in rng.choice(OTHER, rng.integers(0, 5), replace=False)]
    if rng.random() < 0.3:
        rng.shuffle(words)
    if rng.random() < 0.55:
        words.append("-dontrun")
    flat = [p for w in words for p in w.split("=")]
    fail = (
        [
            "@fail="
            + str(
                rng.choice(
                    [
                        "mri_convert",
                        "mris_smooth",
                        "mri_ca_label",
                        "mris_place_surface",
                        "seg2cc",
                        "mri_fill",
                    ]
                )
            )
            + "@1=1"
        ]
        if rng.random() < 0.08
        else []
    )
    return " ".join([scene, *who, "-no-v8", *flat, *fail])


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("stand", type=Path)
    p.add_argument("candidate")
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--count", type=int, default=200)
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--keep", type=Path, default=Path("differences.txt"))
    p.add_argument("--long", action="store_true")
    a = p.parse_args()
    rng = np.random.default_rng(a.seed)
    lines = [draw(rng, a.long) for _ in range(a.count)]
    r = recon.Recon(a.stand, [a.candidate])

    def one(line: str) -> list[str]:
        try:
            theirs, ours = (
                ask.ask(r, "freesurfer", "", line),
                ask.ask(r, "larmorx", "reproduce", line),
            )
        except Exception as e:
            return [f"{type(e).__name__}: {e}"[:300]]
        return [d for t, o in zip(theirs, ours, strict=True) for d in compare.difference(t, o, 6)]

    kinds: Counter[str] = Counter()
    same = 0
    with ThreadPoolExecutor(a.jobs) as pool:
        for k, (line, found) in enumerate(zip(lines, pool.map(one, lines), strict=True)):
            if not found:
                same += 1
                continue
            kinds[found[0][:60]] += 1
            with a.keep.open("a") as f:
                f.write(f"## {line}\n" + "".join(f"    {x}\n" for x in found[:14]))
            if (k + 1) % 50 == 0:
                print(f"{same} of {k + 1} the same", flush=True)
    print(
        f"{same} of {len(lines)} the same (seed {a.seed}); {len(kinds)} kinds of first differences",
        flush=True,
    )


if __name__ == "__main__":
    main()
