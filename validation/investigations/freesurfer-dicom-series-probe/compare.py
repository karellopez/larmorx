# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's programs on DICOM series as black boxes (open probe): FreeSurfer 8.2.0's official programs
against a candidate.

Open to FreeSurfer clean-room implementers: it holds no FreeSurfer code and runs the official programs,
never reads them. The behaviour it checks is ``specs/freesurfer-dicom-series.md``'s; the driver, its verdicts and its
options are ``larmorx_validation.freesurfer.blackbox``'s.

A case makes its own series from a seed (``validation/investigations/dcm2niix/made_series.py``: one to three small
series of any maker in one folder, in any order, some with contradictions or a few damaged bytes) in ``in/``:

- ``in/this.dcm``: the file the program is given, one of the folder's;
- ``in/list.txt``, ``in/list.lst``: the names of all of them, in an order of their own. ``mri_convert`` is given the
  list (``--dcm2niix-dicom-flist``) or one file, so that the order in which a disk lists a folder plays no part;
- every other program reads the whole folder: there ``in/this.dcm`` is alone in it.

    python -P validation/investigations/freesurfer-dicom-series-probe/compare.py [--program mri_info] \\
        --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mri_convert' \\
        [--modes reproduce,fix] [--only <case,...>] [--random <n>] [--seed <s>]

Masked: the memory a run took, a field that is never set, what memory holds behind GE's protocol text, the converter's own name and version in the
sidecars. The official programs are never given a diagnostic setting (their licence check would print
the licence file). Run it boxed.
"""

from __future__ import annotations

import random
import re
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "validation" / "src"))
sys.path.append(str(HERE.parent / "dcm2niix"))

import made_series  # noqa: E402
from larmorx_validation.freesurfer import blackbox  # noqa: E402
from larmorx_validation.freesurfer.blackbox import Case, Probe  # noqa: E402

THIS, LIST = "in/this.dcm", ["--dcm2niix-dicom-flist", "in/list.txt"]


def nothing(ws: Path, d: Path) -> None:
    """The inputs are the case's own."""


def made(
    seed: int, *, kind: str = "", alone: bool = False, keep: int = 10**6
) -> Callable[[Path], None]:
    """Makes the series of ``seed`` in the case's folder. ``kind``: ``clean``, ``told``, ``damaged``."""

    def prepare(d: Path) -> None:
        r = random.Random(seed)
        with tempfile.TemporaryDirectory(dir=d) as t:
            at, k = Path(t) / "made", seed
            while not at.exists() or not any(at.iterdir()):  # (a series of one slice may miss it)
                at = Path(t) / f"made-{k}"
                made_series.folder(at, k % 1000, k // 1000, kind == "clean", kind == "told")
                k += 1
            if kind == "damaged":
                made_series.damage(at, r)
            files = sorted(at.iterdir())
            this = files.pop(r.randrange(len(files)))
            (d / "in").mkdir()
            this.rename(d / THIS)
            for f in [] if alone else files:
                f.rename(d / "in" / f.name)
        names = sorted(f"in/{f.name}" for f in (d / "in").iterdir())
        r.shuffle(names)
        text = "".join(f"{n}\n" for n in names[:keep])
        for name in [] if alone else ["list.txt", "list.lst"]:
            (d / "in" / name).write_text(text, encoding="utf-8")

    return prepare


# How often a word is drawn, and what follows it.
CONVERT: list[tuple[float, list[str]]] = [
    (0.2, ["--dcm2niix-no-ForceStackSameSeries"]),
    (0.12, ["-createBIDS", "--dcm2niix-outdir", "."]),
    (0.02, ["--dcm2niix-outdir", "a,b"]),
    (0.12, ["--dcm2niix-info-dump", "i.txt"]),
    (0.1, ["-siemens-ascii-dump"]),
    (0.05, ["-siemens-ascii-alt-dump"]),
    (0.08, ["--no-rescale-dicom"]),
    (0.04, ["--rescale-dicom"]),
    (0.08, ["--bvec-scanner"]),
    (0.04, ["--bvec-voxel"]),
    (0.06, ["--first-dicom", "f.txt"]),
    (0.05, ["-dicomread0"]),
    (0.03, ["--auto-slice-res"]),
    (0.08, ["-nth", "0"]),
    (0.05, ["-f", "1"]),
    (0.04, ["--mid-frame"]),
    (0.04, ["-nskip", "1"]),
    (0.03, ["--split"]),
    (0.05, ["-vs", "2", "2", "2"]),
    (0.08, ["--out_orientation", "RAS"]),
    (0.05, ["-sc", "2.5"]),
    (0.04, ["-zgez"]),
    (0.04, ["-oc", "1", "2", "3"]),
    (0.05, ["--in_info"]),
    (0.03, ["--in_stats"]),
    (0.03, ["-ro"]),
    (0.03, ["--left-right-reverse-pix"]),
    (0.03, ["--slice-reverse"]),
    (0.03, ["-tr", "1500"]),
    (0.03, ["-rt", "nearest"]),
]
INFO = ["--vox2ras", "--tr", "--te", "--ti", "--flip_angle", "--dim", "--res", "--orientation", "--type", "--nframes",
        "--cres", "--center", "--cdc", "--det", "--voxvol", "--ras_good", "--format", "--conformed", "--vox2ras-tkr"]  # fmt: skip
NIIX = ["b=y", "b=n", "b=i", "ba=n", "ba=y", "f=%p_%s", "f=%d_%e", "f=%f_%t", "f=a/%s", "i=y", "i=n", "m=n", "m=y", "m=0", "m=1",
        "m=2", "m=o", "v=1", "v=2", "v=n", "v=h", "t=y", "p=n", "x=y", "x=n", "x=i", "zz=1"]  # fmt: skip
VARIABLES = {
    "NII_RESCALE_OFF": "1",
    "FS_RESCALE_DICOM": "0",
    "FS_DESIRED_BVEC_SPACE": "1",
}
# What an official program is never given: with a debug or diagnostic setting it prints the licence file.
REFUSED = ("-debug", "--debug", "--debug-vertex", "--debug-voxel", "-debug_voxel", "-diag", "--diag", "--diag-debug", "--gdiag",
           "--gdiagno", "-gdiagno", "-v")  # fmt: skip


def series_of(g: np.random.Generator) -> tuple[int, str]:
    seed = int(g.integers(0, 10**8))
    kind = str(g.choice(["", "", "clean", "told", "told", "damaged"]))
    return seed, kind


def drawn_convert(g: np.random.Generator) -> Case:
    seed, kind = series_of(g)
    how = str(g.choice(["list"] * 14 + ["list.lst", "single", "single", "alone", "alone", "older"]))
    words: list[str] = []
    if how == "list":
        words += LIST
    elif how == "list.lst":
        words += ["--dcm2niix-dicom-flist", "in/list.lst"]
    elif how == "single":
        words += ["--dcm2niix-singlefile"]
    elif how == "older":
        words += ["--no-dcm2niix"]
    if g.random() < 0.35:
        its = [str(o) for o in g.choice(NIIX, int(g.integers(1, 5)), replace=False)]
        if g.random() < 0.02:
            its.append("v")
        if any(o in ("b=y", "t=y") for o in its):
            its.append("o=.")
        words += ["--dcm2niix-opts", ",".join(its)]
    order = g.permutation(len(CONVERT))
    fewer = float(g.choice([0.3, 1.0, 1.6]))
    for k in order:
        often, more = CONVERT[k]
        if g.random() < often * fewer:
            words += more
    if g.random() < 0.15:
        words += ["-it", str(g.choice(["dicom", "siemens_dicom", "cor"]))]
    if g.random() < 0.2:
        words += ["-odt", str(g.choice(["float", "short", "uchar", "int"]))]
    out = str(g.choice(["o.mgz"] * 4 + ["o.mgh", "o.nii", "o.nii.gz", "o", "o.x.mgz"]))
    if out == "o":
        words += ["-ot", str(g.choice(["mgz", "nii"]))]
    env = {k: v for k, v in VARIABLES.items() if g.random() < 0.06}
    words += [THIS, out]
    return Case("", words, env=dict(env), prepare=made(seed, kind=kind, alone=how == "alone"))


def drawn_info(g: np.random.Generator) -> Case:
    seed, kind = series_of(g)
    words = [] if g.random() < 0.5 else [str(o) for o in g.choice(INFO, int(g.integers(1, 5)), replace=False)]  # fmt: skip
    env = {k: v for k, v in VARIABLES.items() if g.random() < 0.06}
    return Case("", [*words, THIS], env=dict(env), prepare=made(seed, kind=kind, alone=True))


NAMED = [
    ("plain", [*LIST, THIS, "o.mgz"]),
    ("apart", [*LIST, "--dcm2niix-no-ForceStackSameSeries", THIS, "o.mgz"]),
    ("single", ["--dcm2niix-singlefile", THIS, "o.mgz"]),
    ("bids", [*LIST, "-createBIDS", "--dcm2niix-outdir", ".", THIS, "o.mgz"]),
    ("list-of-another-name", ["--dcm2niix-dicom-flist", "in/list.lst", THIS, "o.mgz"]),
    ("list-of-none", ["--dcm2niix-dicom-flist", "in/none.txt", THIS, "o.mgz"]),
    ("list-is-a-file-of-it", ["--dcm2niix-dicom-flist", THIS, THIS, "o.mgz"]),
    ("older-list", ["--sdcmlist", "in/list.lst", "--no-dcm2niix", THIS, "o.mgz"]),
]


def cases_of(program: str) -> Callable[[int, int], list[Case]]:
    def cases(n: int, seed: int) -> list[Case]:
        out = []
        for k in range(4):
            if program == "mri_info":
                out.append(
                    Case(f"plain-{k}", [THIS], prepare=made(7000 + k, kind="told", alone=True))
                )
                continue
            out += [
                Case(f"{name}-{k}", words, prepare=made(7000 + k, kind="told"))
                for name, words in NAMED
            ]
        probe = PROBES[program]
        return out + [blackbox.random_case(probe, seed + k) for k in range(n)]

    return cases


def mask(text: str) -> str:
    text = re.sub(r"^(#VMPC# \S+ VmPeak|valid   :) .*", r"\1 <M>", text, flags=re.M)
    # (GE's protocol, printed with `v=1` and more, has no end of its own: what memory held follows it)
    text = re.sub(r'^(set IOPT "[^"\n]*"\n)[^\n]*$', r"\1<M>", text, flags=re.M)
    return mask_files(text)


def mask_files(text: str) -> str:
    # (a candidate tells its own name and version where the original tells the converter's)
    text = re.sub(r'("ConversionSoftware(?:Version)?": )"[^"]*"', r'\1"<S>"', text)
    text = re.sub(r"(ConvVers:\t)[^\t]*", r"\1<S>", text)
    text = re.sub(r"\(dcm2niix[^)]*\)|dcm2niix\w* v[\w.]+[^\n]*", "<S>", text)
    return re.sub(r"(created by|CreationTime|TimeStamp:?|timestamp|cmdline) .*", r"\1 <T>", text)


PROBES = {
    program: Probe(
        program=program,
        cases=cases_of(program),
        inputs={"small": nothing},
        mask=mask,
        mask_files=mask_files,
        drawn=drawn,
        cut=True,
        refused=REFUSED,
    )
    for program, drawn in {"mri_convert": drawn_convert, "mri_info": drawn_info}.items()
}
MRI_CONVERT, MRI_INFO = PROBES["mri_convert"], PROBES["mri_info"]

if __name__ == "__main__":
    which = "mri_convert"
    if "--program" in sys.argv:
        at = sys.argv.index("--program")
        which = sys.argv[at + 1]
        del sys.argv[at : at + 2]
    sys.exit(blackbox.main(PROBES[which], __doc__))
