# SPDX-License-Identifier: Apache-2.0
"""A functional run on FreeSurfer's surfaces (``--output-spaces fsnative fsaverage5 fsaverage``), which no recorded run asked for:
fMRIPrep's own workflow in its image, and larmorprepx's stage, on the same recorded volumes in the T1w's space.

    LARMORX_FMRIPREP_RUNS=.../fmriprep-25.2.6-yardstick python -P surface_series_check.py prepare FOLDER ds002422-sub-02-surfaces task_rest
    apptainer exec --cleanenv --contain -B FOLDER:/export -B .:/code -B LICENCE:/opt/license.txt:ro --env FS_LICENSE=/opt/license.txt \\
        --env TEMPLATEFLOW_HOME=/home/fmriprep/.cache/templateflow fmriprep-25.2.6.sif python /code/surface_series_check.py original /export
    ... surface_series_check.py compare FOLDER

``prepare`` copies the run's first ten volumes, the participant's FreeSurfer files and the way between the two. ``original`` runs
``init_bold_surf_wf`` twice, without and with ``--medial-surface-nan``.
"""

import json
import shutil
import sys
from pathlib import Path

SPACES = ("fsnative", "fsaverage5", "fsaverage")
FILES = ("surf/{h}.white", "surf/{h}.thickness", "surf/{h}.sphere.reg", "label/{h}.cortex.label")


def prepare(folder: Path, name: str, b: str) -> None:
    import nibabel as nb
    import numpy as np
    from larmorx_validation.prep import surface_steps
    from larmorx_validation.prep.record import Recorded

    run = Recorded(name)
    source = run.input(run.node(f"bold_{b}_wf/bold_fsLR_resampling_wf/_hemi_L/volume_to_surface"), "volume_file")  # fmt: skip
    image = nb.load(source)
    folder.mkdir(parents=True, exist_ok=True)
    nb.save(image.slicer[..., :10], folder / f"{source.name.partition('.')[0]}.nii.gz")
    shutil.copyfile(surface_steps._to_t1w(run), folder / "to_t1w.txt")
    made = surface_steps._made(run).folder
    for file in (
        "mri/T1.mgz",
        "mri/orig.mgz",
        *(f.format(h=h) for f in FILES for h in ("lh", "rh")),
    ):
        to = folder / "subjects" / made.name / file
        to.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(made / file, to)
    about = {"subject": made.name, "TR": float(np.asarray(image.header.get_zooms())[3])}
    (folder / "about.json").write_text(json.dumps(about), "utf-8")


def original(folder: Path) -> None:
    import os

    from fmriprep import config
    from fmriprep.workflows.bold.resampling import init_bold_surf_wf

    about = json.loads((folder / "about.json").read_text("utf-8"))
    for name in SPACES[1:]:
        if not (folder / "subjects" / name).is_dir():
            shutil.copytree(
                Path(os.environ["FREESURFER_HOME"]) / "subjects" / name,
                folder / "subjects" / name,
                symlinks=False,
                ignore=shutil.ignore_patterns("mri*", "xhemi", "tmp", "scripts"),
            )
    raw = folder / "raw" / about["subject"] / "func" / f"{about['subject']}_task-x_bold.nii.gz"
    raw.parent.mkdir(parents=True, exist_ok=True)
    (bold,) = folder.glob("*bold*.nii.gz")
    shutil.copyfile(bold, raw)
    config.execution.dataset_links = {"raw": folder / "raw"}
    for nan in (False, True):
        out = folder / ("nan" if nan else "plain")
        wf = init_bold_surf_wf(
            mem_gb=1, surface_spaces=list(SPACES), medial_surface_nan=nan, metadata={"RepetitionTime": about["TR"], "TaskName": "x"},
            output_dir=str(out),
        )  # fmt: skip
        wf.base_dir = str(folder / f"work-{out.name}")
        node = wf.inputs.inputnode
        node.source_file, node.bold_t1w = str(raw), str(bold)
        node.sources = [str(raw), str(folder / "to_t1w.txt")]
        node.subjects_dir, node.subject_id = str(folder / "subjects"), about["subject"]
        node.fsnative2t1w_xfm = str(folder / "to_t1w.txt")
        done = wf.run(plugin="Linear")
        for n in done.nodes:
            if "sampler" in n.name:
                print(*(r.cmdline for r in n.result.runtime), sep="\n")
        print(sorted(str(p.relative_to(out)) for p in out.rglob("*") if p.is_file()))


def compare(folder: Path) -> None:
    """larmorprepx's stage on the same copies: as fMRIPrep does it (the replica) and with the defaults."""
    import tempfile
    import warnings

    from larmorx.pipelines.larmorprepx import onsurface, surfaces
    from larmorx.pipelines.larmorprepx.settings import FMRIPREP_25_2_6, Settings
    from larmorx.pipelines.larmorprepx.templates import Templates

    warnings.simplefilter("ignore")
    about = json.loads((folder / "about.json").read_text("utf-8"))
    subject = folder / "subjects" / about["subject"]
    names = ["mri/T1.mgz", "mri/orig.mgz", *(f.format(h=h) for f in FILES for h in ("lh", "rh"))]
    made = surfaces.Reconstruction(subject, {n: subject / n for n in names})
    (bold,) = folder.glob("*bold*.nii.gz")
    exact = Settings("replica", "reproduce", 2, versions=FMRIPREP_25_2_6)
    for words, settings in (("as fMRIPrep does it", exact), ("defaults", Settings(n_threads=2))):
        for nan in (False, True):
            for space in SPACES:
                with tempfile.TemporaryDirectory() as scratch:
                    found = onsurface.on_surface(
                        bold, made, folder / "to_t1w.txt", Templates().surface(space, parcels=nan), wall_nan=nan,
                        out_dir=Path(scratch), settings=settings,
                    )  # fmt: skip
                    said = [
                        _beside(path, folder, "nan" if nan else "plain", h, space, about["subject"])
                        for h, path in zip("LR", found.files, strict=True)
                    ]
                option = " --medial-surface-nan" if nan else ""
                print(f"{words}{option}, {space}: {'; '.join(said)}")


def _beside(path: Path, folder: Path, kind: str, letter: str, space: str, subject: str) -> str:
    import numpy as np

    from larmorx.pipelines.larmorprepx import _gifti

    (theirs,) = (folder / kind).rglob(f"*hemi-{letter}_space-{space}_bold.func.gii")
    ours, a = _gifti.read(path), _gifti.read(theirs)
    x, y = (np.stack([v.data for v in g.arrays]) for g in (ours, a))
    name = subject if space == "fsnative" else space
    label = folder / "subjects" / name / "label" / f"{letter.lower()}h.cortex.label"
    wall = np.ones(x.shape[1], bool)
    wall[np.loadtxt(label, skiprows=2, usecols=0, dtype=int)] = False
    empty, theirs_too = (np.isnan(v).any(axis=0) for v in (x, y))
    where = "the middle wall" if np.array_equal(empty, wall) else "NOT the middle wall"
    words = [
        "the same numbers" if np.array_equal(x[:, ~empty], y[:, ~empty]) else "OTHER NUMBERS",
        f"not a number at {empty.sum()} vertices ({where})" if empty.any() else "",
        f"fMRIPrep's at {theirs_too.sum()}" if empty.any() or theirs_too.any() else "",
        f"not in both: {sorted(set(ours.metadata.items()) ^ set(a.metadata.items()))}",
    ]
    return f"{letter}: {', '.join(w for w in words if w)}"


if __name__ == "__main__":
    step, folder, *more = sys.argv[1:]
    {"prepare": prepare, "original": original, "compare": compare}[step](Path(folder), *more)
