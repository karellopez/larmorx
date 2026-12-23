# SPDX-License-Identifier: Apache-2.0
"""``mri_vol2surf`` (queue item 3.5-04) against the port: the commands are :mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

recon-all runs it inside ``pctsurfcon`` and (v8) ``label-cortex``, fMRIPrep in ``SampleToSurface``:
no step records its call alone. ``--real`` runs those calls on every recorded run's own files, both
hemispheres: the volume 1 mm inside the white surface and 30 % into the cortex, the largest of
eleven points inwards; on the heads fMRIPrep ran too, its reference volume in the T1w's space through
a transform, six points across the cortex averaged, on the subject's own vertices and on fsaverage5's
(with ``--reg``'s transform in the other direction on every third run); on one run a whole series of
volumes.

    python -P validation/probes/fs-cortex/mri_vol2surf.py --golden \\
        --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import sys
from pathlib import Path

import nibabel as nib
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import FS_HOME, Call, Spec, main, steps, workspace
from mris_convert import digest

PROGRAM = "mri_vol2surf"
WS = workspace()
#: The heads' fMRIPrep runs: the beginning of a recorded run's name, the functional files' stem.
FUNC = {
    "ds000005": "ds000005-sub-01-noreconall/out/sub-01/func/sub-01_task-mixedgamblestask_run-01",
    "ds000228": "ds000228-sub-pixar008-noreconall/out/sub-pixar008/func/sub-pixar008_task-pixar",
    "ds002422": "ds002422-sub-02-noreconall/out/sub-02/func/sub-02_task-rest",
    "ds005003": "ds005003-sub-RS001-noreconall/out/sub-RS001/ses-1/func/sub-RS001_ses-1_task-rest",
    "ds005454": "ds005454-sub-16-noreconall/out/sub-16/func/sub-16_task-rest",
}


def geometry(path: Path) -> str:
    """A volume's geometry as a transform's file writes it."""
    im = nib.load(path)
    a, dims = im.affine, im.shape[:3]
    size = np.sqrt((a[:3, :3] ** 2).sum(axis=0))
    axes = a[:3, :3] / size
    centre = a[:3, :3] @ (np.array(dims) / 2.0) + a[:3, 3]

    def row(v):
        return " ".join(f"{x:.15e}" for x in v)

    return (
        f"valid = 1  # volume info valid\nfilename = {path.name}\n"
        f"volume = {dims[0]} {dims[1]} {dims[2]}\nvoxelsize = {row(size)}\n"
        f"xras   = {row(axes[:, 0])}\nyras   = {row(axes[:, 1])}\nzras   = {row(axes[:, 2])}\n"
        f"cras   = {row(centre)}\n"
    )


def transform(name: str, src: Path, dst: Path) -> Path:
    """An identity in scanner coordinates between two volumes (as fMRIPrep's between the T1w and the
    subject), written once."""
    path = WS / "oracles" / "inputs" / "fs-mri-vol2surf" / "lta" / f"{name}.lta"
    text = (
        "type      = 1 # LINEAR_RAS_TO_RAS\nnxforms   = 1\nmean      = 0.0000 0.0000 0.0000\n"
        "sigma     = 1.0000\n1 4 4\n1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 1\n"
        f"src volume info\n{geometry(src)}dst volume info\n{geometry(dst)}"
    )
    if not path.exists() or path.read_text() != text:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
    return path


def calls(record: Path, n: int, series: bool | None = None) -> list[Call]:
    out = []
    # the files as pctsurfcon's steps found them
    before: dict[str, str] = {}
    for step in steps(record, "pctsurfcon"):
        before |= {**step["before"], **step.get("between", {})}
    env = {"SUBJECTS_DIR": "../.."}
    subject = "subj"
    cwd = f"{subject}/scripts"
    mri = {f"{subject}/mri/{x}": before[f"mri/{x}"]
           for x in ("rawavg.mgz", "orig.mgz", "aseg.presurf.mgz")}  # fmt: skip
    head = record.parent.name.split("-")[0]
    func = FUNC.get(head)
    for hemi in ("lh", "rh"):
        surf = {f"{subject}/{x}": before[x]
                for x in (f"surf/{hemi}.white", f"surf/{hemi}.thickness", f"surf/{hemi}.sphere.reg",
                          f"surf/{hemi}.white.preaparc", f"label/{hemi}.cortex.label")}  # fmt: skip
        files = {**mri, **surf}

        def call(form, args, name, more=None, hemi=hemi, files=files):
            out.append(Call(f"{hemi} {form}", [*args, "--hemi", hemi, "--o", name],
                            {**files, **(more or {})}, [f"{cwd}/{name}"], cwd=cwd,
                            env=env))  # fmt: skip

        raw = ["--mov", "../mri/rawavg.mgz", "--noreshape", "--interp", "trilinear"]
        by_header = ["--regheader", subject]
        call("white", [*raw, "--projdist", "-1", *by_header, "--cortex"], "wm.mgh")
        call("grey", [*raw, "--projfrac", "0.3", *by_header, "--cortex"], "gm.mgh")
        call("inwards", [*by_header, "--surf", "white.preaparc", "--mov",
                         "../mri/aseg.presurf.mgz", "--projdist-max", "-1", "0", ".1"],
             "ga.mgz")  # fmt: skip
        if func is None:
            continue
        stem = WS / "oracles" / "fmriprep-25.2.6" / func
        ref = stem.with_name(stem.name + "_space-T1w_boldref.nii.gz")
        orig = record / "blobs" / before["mri/orig.mgz"][:2] / before["mri/orig.mgz"]
        link = WS / "oracles" / "inputs" / "fs-mri-vol2surf" / "lta" / f"{record.parent.name}.mgz"
        if not link.exists():
            link.parent.mkdir(parents=True, exist_ok=True)
            link.symlink_to(orig)
        name = f"{record.parent.name}-{'back' if n % 3 == 2 else 'forth'}"
        pair = (link, ref) if n % 3 == 2 else (ref, link)
        lta = transform(name, *pair)
        average = "fsaverage5"
        sphere = f"{average}/surf/{hemi}.sphere.reg"
        more = {f"{cwd}/bold.nii.gz": ref, f"{cwd}/reg.lta": lta,
                sphere: WS / FS_HOME / "subjects" / sphere}  # fmt: skip
        middle = ["--mov", "bold.nii.gz", "--reg", "reg.lta", "--srcsubject", subject,
                  "--interp", "trilinear", "--projfrac-avg", "0", "1", "0.2", "--out_type",
                  "gii"]  # fmt: skip
        call("fmriprep own", [*middle, "--trgsubject", subject], "own.gii", more)
        call("fmriprep average", [*middle, "--trgsubject", average], "average.gii", more)
        if (series if series is not None else n == 1) and hemi == "lh":
            bold = stem.with_name(stem.name + "_space-T1w_desc-preproc_bold.nii.gz")
            call("series", [*middle, "--trgsubject", average], "series.gii",
                 {**more, f"{cwd}/bold.nii.gz": bold})  # fmt: skip
    return out


LONG = "/".join(["d" * 200] * 10)
REG = ["--mov", "bold.mgh", "--reg", "reg.dat", "--hemi", "lh", "--o", "o.mgh"]
HEADER = ["--mov", "bold.mgh", "--regheader", "subj", "--hemi", "lh", "--o", "o.mgh"]

SPEC = Spec(
    program=PROGRAM,
    digest=digest,
    calls=calls,
    time_calls=lambda record: calls(record, 0, series=True),
    time_runs=["ds000005-sub-01-classic", "ds000228-sub-pixar008-v8"],
    extra=[
        ("missing-volume", ["--mov", "missing.mgh", *REG[2:]]),
        ("missing-registration", ["--mov", "bold.mgh", "--reg", "missing.dat", *REG[4:]]),
        ("missing-reference", HEADER),
        ("missing-thickness", [*REG, "--projfrac", "1", "--thickness", "missing"]),
        ("missing-shift", [*REG, "--vsm", "missing.mgh"]),
        ("mni-registration", ["--mov", "bold.mgh", "--mni152reg", *REG[4:]]),
        ("icosahedron", [*REG, "--trgsubject", "ico", "--icoorder", "3", "--interp", "trilinear"]),
        ("icosahedron-reshaped", [*REG, "--trgsubject", "ico", "--icoorder", "0", "--reshape"]),
        ("icosahedron-unknown", [*REG, "--trgsubject", "ico", "--icoorder", "9"]),
        ("icosahedron-smoothed", [*REG, "--trgsubject", "ico", "--icoorder", "2", "--surf-fwhm",
                                  "3"]),
        ("subjects-folder", [*REG, "--sd", "missing"]),
        ("long-reference", [*HEADER, "--ref", LONG]),
        ("long-surface", [*REG, "--surf", LONG]),
        ("profile-missing", ["--profile", "missing", "orig.mgh", "1", ".5", "-1", "near", "o.mgh"]),
        ("label-missing", ["--v2slabel", "byte.mgh", "subj/surf/lh.white", "1", "1", ".5",
                           "missing.mgh", "o.mgh", "ignore"]),
        ("shift-missing", ["--vsm-reg", "missing.lta"]),
        ("closest-missing", ["--closest-vertex", "1", "2", "3", "1", "missing.lta",
                             "subj/surf/lh.white", "nofile"]),
        ("fractions-missing", [*REG, "--projopt", "missing"]),
    ],
)  # fmt: skip

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
