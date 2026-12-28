# SPDX-License-Identifier: Apache-2.0
"""larmorprepx's reconstruction from the T1w reference and the brain of a recorded fMRIPrep run, as the pipeline makes it.

    reconstruct.py WORKSPACE RUN WORK [--threads N] [--implementation replica] [--upstream-defects reproduce]

RUN: ``ds000005-sub-01``, its recorded run with surfaces; or a run of the anatomy alone by its folder's name, ``ds002422-sub-02-anat-omp1``
(how far two reconstructions of fMRIPrep's own lie apart: ``spread.sh``). It goes on where it stopped, in WORK (a short path: FreeSurfer's programs end on long names). It
needs FREESURFER_HOME, LARMORX_FREESURFER_BIN and ``larmorx`` on the PATH.
"""

from __future__ import annotations

import argparse
import logging
import time
from pathlib import Path

from larmorx.pipelines.larmorprepx import reconall
from larmorx.pipelines.larmorprepx.settings import FMRIPREP_25_2_6, Settings, Versions
from larmorx.pipelines.larmorprepx.work import Work


def inputs(workspace: Path, run: str) -> tuple[Path, Path, str]:
    """What fMRIPrep gave its first call of ``recon-all`` and the injection of the mask, and the participant."""
    subject = "sub-" + run.split("sub-")[1].split("-")[0]
    if "-anat-" in run:
        return *_of_anatomy(
            workspace / f"oracles/fmriprep-25.2.6-yardstick/{run}/work", subject
        ), subject
    work = workspace / f"oracles/fmriprep-25.2.6-yardstick/{run}-surfaces/work"
    stage = work / f"fmriprep_25_2_wf/{subject.replace('-', '_')}_wf/anat_fit_wf/surface_recon_wf"
    call = (stage / "autorecon1/command.txt").read_text("utf-8")
    report = (stage / "skull_strip_extern/_report/report.rst").read_text("utf-8")
    said = next(line for line in report.splitlines() if line.startswith("* in_brain"))
    return (
        work / call.split(" -i /work/")[1].split()[0],
        work / said.split(" : /work/")[1].strip(),
        subject,
    )


def _of_anatomy(work: Path, subject: str) -> tuple[Path, Path]:
    """Of a run without surfaces: the T1w reference its brain extraction was given, and the brain that came out."""
    fit = work / f"fmriprep_25_2_wf/{subject.replace('-', '_')}_wf/anat_fit_wf"
    (brain,) = (fit / "brain_extraction_wf/atropos_wf/apply_mask").rglob("*_masked.nii*")
    name = brain.name.replace("_corrected_xform_masked", "")
    places = ("anat_validate", "anat_template_wf/anat_conform", "anat_template_wf/denoise")
    return next(f for p in places for f in (fit / p).rglob(name)), brain


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("workspace", type=Path)
    p.add_argument("run")
    p.add_argument("work", type=Path)
    p.add_argument("--threads", type=int, default=2)
    p.add_argument("--implementation", default="replica")
    p.add_argument("--upstream-defects", default="reproduce")
    a = p.parse_args()
    logging.basicConfig(level=logging.DEBUG, format="%(asctime)s %(message)s", datefmt="%H:%M:%S")
    t1w, brain, subject = inputs(a.workspace, a.run)
    versions = FMRIPREP_25_2_6 if a.upstream_defects == "reproduce" else Versions()
    s = Settings(a.implementation, a.upstream_defects, a.threads, versions=versions)
    start = time.time()
    made = Work(a.work).run(reconall.reconstruct, t1w, brain, subject=subject, settings=s)
    print(f"DONE {a.run} {made.folder} {time.time() - start:.0f} s", flush=True)


if __name__ == "__main__":
    main()
