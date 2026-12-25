# SPDX-License-Identifier: Apache-2.0
"""A wave 3.5 program's validation record from the replica's runs:
``docs/validation/freesurfer-<program>.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads the replays' summary lines (one per mode: recon-all's recorded steps replayed by the port and
compared with the recorded files), the outputs of the program's module beside this one (``--real``,
``--golden --compare``, ``--extra``, ``--time``'s JSON), the memory figures of
``tests/parity/test_memory_peak.py`` (its printed lines) and the golden values, and writes the record
with the commit it was made from (a clean one: a record stamped ``-dirty`` is redone). What only a
person can say of a program (what the replica is made of, its recorded call, its cases) is
``ABOUT`` below.

    python -P validation/probes/fs-cortex/record.py <program> --replays <summary lines file> \\
        --real <real.log> --golden-log <compare.log> --extra <extra.log> --memory <memory.log> \\
        --times <times.json> --golden <sha> --golden-fix <sha> --beside "<what else ran>"
"""

from __future__ import annotations

import argparse
import datetime
import json
import platform
import re
import subprocess
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
REAL = re.compile(
    r"^(\S+) ([\w-]+(?: [\w-]+)*): (SAME|DIFF) \(exit (\d+); the default ([^)]*)\)"
    r"(?:; == the run's file (\w+))?$",
    re.M,
)
CASE = re.compile(r"^case (\d+): exit (\d+), .*?(SAME|DIFF)(?: \(port exit \d+\))?$", re.M)
EXTRA = re.compile(r"^([\w-]+): (SAME|DIFF); the default (differs|is the same)$", re.M)
REPLAY = re.compile(r"^\S+ (\w+) t(\d+) \(\w+\):\s+(.*?)\s+skipped: (\d+)", re.M)

#: Per program: the queue item, what the replica is made of, the recorded call, the forms run beside
#: it, the golden cases, the memory test's calls, where FreeSurfer has threads.
ABOUT = {
    "rca-surfreg": {
        "item": "3.5-31",
        "replica": "crates-freesurfer/larmorx-freesurfer-cortex (src/scripts/rca_surfreg.rs: the script) on the "
        "shell model of larmorx-freesurfer-volumes, `mris_register` and `fsr-getxopts` in the same process, "
        "the larmorx-freesurfer program",
        "call": "`rca-surfreg --s <subject> --threads <n> --tif-path <atlas folder> --tif-name <atlas>`, both "
        "hemispheres",
        "forms": "",
        "cases": "a small subject (`mris_register`'s spheres of 482 vertices), one registered already, one whose "
        "folder is elsewhere: every option with the registrations not run (`-dontrun`), the failures; the "
        "default's cases run them with a quick schedule, which FreeSurfer's script cannot take (FS-2138)",
        "default": "The default differs through `mris_register` alone: the last bits of its correctly rounded "
        "functions of the C library (GLIBC-07) move where its optimization ends (here by at most 0.7 to 5.3 mm at one "
        "vertex, on every head). `freesurfer-mris-register.md` measures it against how far FreeSurfer's own result "
        "moves when one vertex of its input changes by one last bit",
        "memory": "its function called once for recon-all's call on ds000005 sub-01's classic run: too long for the "
        "suite, FreeSurfer takes 10 minutes",
        "golden_test": "rca_surfreg_golden",
        "script": True,
        "threads": "which `mris_register` uses",
    },
    "mri_segstats-brainvol": {
        "program": "mri_segstats",
        "item": "3.5-36",
        "extent": "the brain volume statistics without their cache; the program itself: "
        "`freesurfer-mri-segstats.md`",
        "replica": "crates-freesurfer/larmorx-freesurfer-volumes (src/mri_segstats/) on "
        "larmorx-freesurfer-surf (brainvol: ComputeBrainVolumeStats; surfvol), the larmorx-freesurfer program",
        "call": "`mri_segstats ... --subject <subject> ... --sum stats/aseg.stats` without "
        "`stats/brainvol.stats`",
        "real": "recon-all always leaves `stats/brainvol.stats` before `mri_segstats` runs, so no recorded step "
        "computes the statistics. Its recorded `aseg.stats` call on every classic and v8 run, without `--pv` and "
        "without that file: the statistics computed and written, the same with `--no-cached`, and `--qa-stats` on "
        "every third run,",
        "forms": "",
        "cases": "small subjects (a ball's surfaces, volumes of 16 by 12 by 10 voxels with every kind of label) "
        "without `stats/brainvol.stats` and without each file it is computed from: the options that read the "
        "statistics, `--no-cached`, the failures",
        "default": "The default counts the thalamus once in the supratentorial volume computed without the "
        "cache (FS-312)",
        "golden_test": "mri_segstats_brainvol_golden",
        "script": False,
        "memory": "the call without the cache on ds000005 sub-01's and ds004173 sub-603309's classic runs",
        "threads": "whose counting, surface read and metric properties have OpenMP loops",
    },
    "mri_volsynth": {
        "item": "none: `fscalc` runs it",
        "replica": "crates-freesurfer/larmorx-freesurfer-volumes (src/mri_volsynth/: the program) on "
        "larmorx-freesurfer-volume (synth: the random fields, the shapes), larmorx-freesurfer-filter (fft: the "
        "Fourier smoothing; gauss: the smoothing in space) and larmorx_core::ranlux (the clean room of the random "
        "numbers and distributions FreeSurfer takes from GSL), the larmorx-freesurfer program",
        "call": "`mri_volsynth --template <volume> --pdf <distribution> ... --o <volume>`",
        "real": "No recorded step runs it. On every classic and v8 run's `orig.mgz` as the template: a constant "
        "and smoothed Gaussian noise, an overlay of numbers on the left surface, and on every third run the "
        "voxels' numbers, smoothed chi-squared noise rescaled and an F-ratio in shorts,",
        "forms": "",
        "cases": "volumes and a small surface: every distribution with its parameters, every shape, the smoothing "
        "in space and by the Fourier transform, rescaling, masks, precisions, the options together, the usage, "
        "the failures",
        "default": "",
        "memory": "smoothed noise on ds000005 sub-01's and ds004173 sub-603309's `orig.mgz`",
        "threads": "whose smoothing has OpenMP loops",
    },
    "dicomread": {
        "program": "mri_convert",
        "item": "3.7-14 and 3.7-15",
        "extent": "FreeSurfer's own DICOM loaders, `--no-dcm2niix`; FreeSurfer reads DICOM with dcm2niix "
        "otherwise: docs/validation/freesurfer-dicom-series.md",
        "replica": "crates-freesurfer/larmorx-freesurfer-io (src/dicomread/: the elements, the Siemens protocol, "
        "the Siemens loader, the general one, the oldest one) on larmorx_io::dicom, the larmorx-freesurfer "
        "program",
        "call": "`mri_convert --no-dcm2niix <a file of the series> <volume>`",
        "forms": "",
        "cases": "made-up series of a few small images: Siemens slices, frames, mosaics and diffusion weighting, "
        "GE's, Philips' and another maker's, in every byte order, with elements missing, scaled, signed; the "
        "options and variables of the loaders, the failures",
        "default": "",
        "golden_test": "dicomread_golden",
        "script": False,
    },
    "mris_label2annot": {
        "item": "3.5-21",
        "replica": "crates-freesurfer/larmorx-freesurfer-cortex (src/mris_label2annot/: the program) on "
        "larmorx-freesurfer-surf (look: the surface read; the annotation writer) and "
        "larmorx-freesurfer-io's labels and colour tables, the larmorx-freesurfer program",
        "call": "`mris_label2annot --s <subject> --hemi <hemi> --ctab <table> --l <label> ... --a <atlas> "
        "--maxstatwinner --noverbose`, six a run",
        "forms": "the exvivo labels with the report and the count of labels, with the unknown value and one "
        "area grown, and found through the table on every third",
        "cases": "labels with values above and below 0 on the boundary of a ball of unit voxels (482 "
        "vertices), overlapping, repeated, out of range; tables whose entry 0 has a colour or none, with "
        "holes: every option, the failures",
        "default": "",
        "memory": "recon-all's first call on ds000005 sub-01's and ds004173 sub-603309's classic runs",
        "threads": "whose surface read has OpenMP loops",
    },
    "mri_surf2volseg": {
        "item": "3.5-02",
        "replica": "crates-freesurfer/larmorx-freesurfer-cortex (src/mri_surf2volseg/: the program) on "
        "larmorx-freesurfer-surf (look: the surface read; nearest: the closest vertices by small cells; the "
        "table of vertices) and larmorx-freesurfer-io, the larmorx-freesurfer program",
        "call": "`mri_surf2volseg --o <output> --i <segmentation> (--fix-presurf-with-ribbon <ribbon> | "
        "--label-cortex | --label-wm) ...`, five a run",
        "forms": "`--threads 1`, FreeSurfer's columns printed in their order; the three atlases' calls, one to "
        "four minutes each, on two runs only; the ribbon's with the hypointensities as white matter and with "
        "one hemisphere, the white matter's with 12 mm and 4 mm buckets and with one hemisphere on every "
        "third",
        "cases": "a segmentation of 32 by 20 by 20 voxels with every kind of label, a ribbon, two hemispheres "
        "whose corners lie on quarters of a millimetre (ties, voxels along an axis), annotations with "
        "vertices without a structure: recon-all's calls, every option, one voxel's lines, the failures",
        "default": "",
        "memory": "recon-all's first call (the ribbon's) on ds000005 sub-01's and ds004173 sub-603309's "
        "classic runs",
        "threads": "whose labelling and surface read have OpenMP loops",
    },
    "mris_convert": {
        "item": "3.5-22",
        "replica": "crates-freesurfer/larmorx-freesurfer-cortex (src/mris_convert/: the program) on "
        "larmorx-freesurfer-surf (the surface readers and writers, overlay, upsample, surfvol, look), "
        "larmorx-freesurfer-io and larmorx-freesurfer-volume, the larmorx-freesurfer program",
        "call": "`mris_convert --volume <subject> <hemi> ../surf/<hemi>.volume`, run by `vertexvol`",
        "forms": "a surface and an overlay as GIFTI, as sMRIPrep asks for them, on every run; the surface in "
        "scanner coordinates, in text, its areas, an annotation as GIFTI and two overlays in one file on "
        "every third",
        "cases": "a subject whose surfaces are the boundary of a ball of unit voxels moved to a sphere, with "
        "a volume geometry, overlays, an annotation, labels, patches in text and binary, GIFTI files in "
        "text, paint files: every format, every option, the failures",
        "default": "",
        "memory": "`vertexvol`'s call on ds000005 sub-01's and ds004173 sub-603309's classic runs",
        "threads": "whose surface read has OpenMP loops",
    },
    "mri_vol2surf": {
        "item": "3.5-04",
        "replica": "crates-freesurfer/larmorx-freesurfer-cortex (src/mri_vol2surf/: the program) on "
        "larmorx-freesurfer-surf (vol2surf: the sampling; look: the surface read; resample and surfsmooth: "
        "another subject's vertices, the smoothing) and larmorx-freesurfer-volume, the larmorx-freesurfer "
        "program",
        "call": "run by `pctsurfcon`, `label-cortex` and fMRIPrep",
        "forms": "`pctsurfcon`'s two calls and `label-cortex`'s, both hemispheres, on every run; on the "
        "heads fMRIPrep ran too, its reference volume through a transform, six points across the cortex "
        "averaged, on the subject's own vertices and fsaverage5's, and a whole series on one run",
        "cases": "a surface of 482 vertices partly outside a volume of 8 by 7 by 5 voxels and three frames "
        "(one voxel not a number, one infinite), a volume of labels, registrations of every kind, a "
        "voxel-shift map, volume fractions, a second subject: every option, the failures",
        "default": "",
        "memory": "the volume 1 mm inside the white surface on ds000005 sub-01's and ds004173 sub-603309's "
        "classic runs",
        "threads": "whose surface read has OpenMP loops",
    },
    "fsr-getxopts": {
        "item": "3.5-35",
        "replica": "crates-freesurfer/larmorx-freesurfer-cortex (src/scripts/fsr_getxopts.rs: the script) on the "
        "shell model of larmorx-freesurfer-volumes, the programs it runs in the same process, the "
        "larmorx-freesurfer program",
        "call": "run by `label-cortex` and `rca-surfreg` with the v8 options",
        "forms": "",
        "cases": "three expert-options files (comments, a line that starts with blanks, a key twice, words the "
        "shell reads again, a last line without a new line)",
        "default": "",
        "golden_test": "scripts_golden",
    },
    "mri_mergelabels": {
        "item": "3.5-30",
        "replica": "crates-freesurfer/larmorx-freesurfer-cortex (src/scripts/mri_mergelabels.rs: the script) on the "
        "shell model of larmorx-freesurfer-volumes, the programs it runs in the same process, the "
        "larmorx-freesurfer program",
        "call": "run by `label-cortex --fix-ga`",
        "forms": "",
        "cases": "label files with and without a last new line, a count with blanks, files that are no labels, "
        "folders, an output among the inputs: every option, the failures",
        "default": "",
        "golden_test": "scripts_golden",
    },
    "vertexvol": {
        "item": "3.5-32",
        "replica": "crates-freesurfer/larmorx-freesurfer-cortex (src/scripts/vertexvol.rs: the script) on the "
        "shell model of larmorx-freesurfer-volumes, the programs it runs in the same process, the "
        "larmorx-freesurfer program",
        "call": "`vertexvol --s <subject> --lh|--rh --th3`",
        "forms": "",
        "cases": "a small subject (surfaces of 482 vertices, overlays, a label; one with everything made "
        "already, one whose folder holds the subject again, for a relative `SUBJECTS_DIR`): every option, the "
        "failures",
        "default": "",
        "golden_test": "scripts_golden",
        "memory": "the left hemisphere of ds000005 sub-01's and ds004173 sub-603309's classic runs; for "
        "FreeSurfer the largest of the programs the script runs",
        "threads": "whose surface read has OpenMP loops",
    },
    "label-cortex": {
        "item": "3.5-28",
        "replica": "crates-freesurfer/larmorx-freesurfer-cortex (src/scripts/label_cortex.rs: the script) on the "
        "shell model of larmorx-freesurfer-volumes, the programs it runs in the same process, the "
        "larmorx-freesurfer program",
        "call": "`label-cortex --s <subject> --lh|--rh`, in the v8 stream with `--fix-ga`",
        "forms": "",
        "cases": "the same small subject with a segmentation and the gyrus ambiens' labels: both streams' calls "
        "with every intermediate file kept, every option, the failures",
        "default": "",
        "golden_test": "scripts_golden",
        "memory": "the left hemisphere of ds000005 sub-01's v8 and ds004173 sub-603309's classic runs; for "
        "FreeSurfer the largest of the programs the script runs",
        "threads": "which `mri_label2label` uses",
    },
    "pctsurfcon": {
        "item": "3.5-33",
        "replica": "crates-freesurfer/larmorx-freesurfer-cortex (src/scripts/pctsurfcon.rs: the script) on the "
        "shell model of larmorx-freesurfer-volumes, the programs it runs in the same process, the "
        "larmorx-freesurfer program",
        "call": "`pctsurfcon --s <subject> --lh-only|--rh-only`",
        "forms": "",
        "cases": "the same small subject with volumes, thickness and annotations, a volume with a registration "
        "of either kind: every option, the failures",
        "default": "",
        "golden_test": "scripts_golden",
        "memory": "the left hemisphere of ds000005 sub-01's and ds004173 sub-603309's classic runs; for "
        "FreeSurfer the largest of the programs the script runs",
        "threads": "whose surface read has OpenMP loops",
    },
    "mri_cor2label": {
        "item": "3.5-05",
        "replica": "crates-freesurfer/larmorx-freesurfer-cortex (src/mri_cor2label/: the program) on "
        "larmorx-freesurfer-surf (look: the surface read; labels on a surface) and larmorx-freesurfer-io, the "
        "larmorx-freesurfer program",
        "call": "`mri_cor2label --i <mask> --l <label> --surf-path <white surface> --id 1 --thresh 0.5`, run "
        "by `label-cortex`",
        "forms": "the thickness with a threshold and as the label's values with a binary overlay, both "
        "hemispheres, and a structure of the segmentation on every run; a label cleaned, grown and eroded "
        "and a ring on every third",
        "cases": "volumes of labels and of quarters (some below 0, one not a number) and overlays of the "
        "boundary of a ball of unit voxels (a patch with holes and islands, a probability, an area): "
        "label-cortex's call, every option, the failures",
        "default": "",
        "memory": "the thresholded thickness on ds000005 sub-01's and ds004173 sub-603309's classic runs",
        "threads": "whose surface read has OpenMP loops",
    },
    "mrisp_paint": {
        "item": "3.5-16",
        "replica": "crates-freesurfer/larmorx-freesurfer-cortex (src/mrisp_paint/: the program) on "
        "larmorx-freesurfer-surf (mrisp: the map and its sampling; field_code; MRISread, the "
        "averages, the curvature writer) and larmorx-freesurfer-io's TIFF reader, the "
        "larmorx-freesurfer program",
        "call": "`mrisp_paint -a 5 <atlas>.tif#6 ../surf/<hemi>.sphere.reg ../surf/<hemi>.avg_curv`",
        "forms": "the frame normalized by the next one's variance, the root of a variance frame and "
        "`-variance` with the subject's sulcal depth on every third",
        "cases": "surfaces made with exact arithmetic (a ball of unit voxels' boundary, a rounder "
        "copy, that copy 3 to the side, at one point, times 1e20) and 8 by 16 maps of seven frames "
        "(TIFF, MGH): every option, every form of the frame, the comparison with a subject's field, "
        "the failures",
        "default": "The default's correctly rounded `atan2f` (FreeSurfer: glibc's, GLIBC-07) "
        "changes the last bits",
        "memory": "recon-all's call on ds000005 sub-01's and ds004173 sub-603309's classic left "
        "hemispheres",
        "threads": "whose surface read has OpenMP loops",
    },
    "mris_curvature_stats": {
        "item": "3.5-18",
        "replica": "crates-freesurfer/larmorx-freesurfer-cortex (src/mris_curvature_stats/: the "
        "program) on larmorx-freesurfer-surf (MRISread, the metric properties, the principal "
        "curvatures, the curvature files) and larmorx-freesurfer-io's labels, the "
        "larmorx-freesurfer program",
        "call": "`mris_curvature_stats -m --writeCurvatureFiles -G -o ../stats/<hemi>.curv.stats -F "
        "smoothwm <subject> <hemi> curv sulc`",
        "forms": "the second fundamental form with histograms, the cortex's label with its shares and "
        "two filters on every third",
        "cases": "a subject's folder with surfaces made with exact arithmetic (the boundary of a ball "
        "of unit voxels, a rounder copy), curvature files (eighths, one with a NaN, one with an "
        "infinity, one too short) and labels (a part, one vertex, none, a point without a vertex): "
        "every option, the histograms, the filters, the files written, the failures",
        "default": "The default's correctly rounded functions of the C library in the discrete "
        "curvatures (GLIBC-07) change the last digits",
        "memory": "recon-all's call on ds000005 sub-01's and ds004173 sub-603309's classic left "
        "hemispheres",
        "threads": "whose surface read and metric properties have OpenMP loops",
    },
    "mris_anatomical_stats": {
        "item": "3.5-20",
        "replica": "crates-freesurfer/larmorx-freesurfer-cortex (src/mris_anatomical_stats/: the "
        "program) on larmorx-freesurfer-surf (surfvol, brainvol, MRISread, the metric properties, the "
        "second fundamental form, annotations), larmorx-freesurfer-volume (the cached statistics, the "
        "intracranial volume) and larmorx-freesurfer-io, the larmorx-freesurfer program",
        "call": "`mris_anatomical_stats -no-th3 -mgz [-cortex ../label/<hemi>.cortex.label] -f "
        "../stats/<hemi>.<atlas>.stats -b -a ../label/<hemi>.<atlas>.annot -c ../label/<table>.ctab "
        "<subject> <hemi> <surface>`, twelve a run",
        "forms": "the vertices' own volumes of the whole surface, the cortex's label with a smoothed "
        "thickness and the log, and the brain volume statistics counted again on every third",
        "cases": "subjects whose surfaces are made with exact arithmetic (a ball, 1.25 and 1.5 times "
        "larger), with thickness files, annotations, labels and small volumes: every option, the "
        "failures of every file",
        "default": "The default counts the thalamus once in the supratentorial volume computed without the "
        "cache (FS-312): the calls that count the brain volumes again",
        "memory": "recon-all's first call on ds000005 sub-01's and ds004173 sub-603309's classic runs",
        "threads": "whose surface read and metric properties have OpenMP loops",
    },
    "mri_brainvol_stats": {
        "item": "3.5-03",
        "replica": "crates-freesurfer/larmorx-freesurfer-cortex (src/mri_brainvol_stats/: the "
        "program) on larmorx-freesurfer-surf (brainvol: ComputeBrainVolumeStats2; surfvol; MRISread) "
        "and larmorx-freesurfer-volume, the larmorx-freesurfer program",
        "call": "`mri_brainvol_stats --subject <subject>`",
        "forms": "no other",
        "cases": "small subjects (the ball's surfaces, volumes of 16 by 12 by 10 voxels of 1 and of "
        "1.5 mm^3 with every kind of label) and one without each file: the call, the parser's answers, "
        "the failures",
        "default": "",
        "memory": "recon-all's call on ds000005 sub-01's and ds004173 sub-603309's classic runs",
        "threads": "whose counting, surface read and metric properties have OpenMP loops",
    },
    "mri_relabel_hypointensities": {
        "item": "3.5-01",
        "replica": "crates-freesurfer/larmorx-freesurfer-cortex (src/mri_relabel_hypointensities/: "
        "the program) on larmorx-freesurfer-surf (MRISread, the vertices' hash table) and "
        "larmorx-freesurfer-volume, the larmorx-freesurfer program",
        "call": "`mri_relabel_hypointensities aseg.presurf.mgz ../surf aseg.presurf.hypos.mgz`",
        "forms": "the right hemisphere alone on every third",
        "cases": "a segmentation of 28 by 26 by 24 voxels of 2 mm and spheres of 5 to 25 mm made with "
        "exact arithmetic: the call, the hemispheres, the usage, the failures",
        "default": "The default makes hypointensities of cortex voxels deep inside the surface (FS-1647: "
        "450 voxels of the output differ on ds005003 sub-RS001's classic runs, 225 on its v8 run, 5 on ds002422 "
        "sub-02's classic runs; the difference is that of the two labels, 3 and 77)",
        "right": [
            "FreeSurfer leaves as cortex the voxels labelled cortex inside the white surface without a vertex "
            "within 8 mm, though its own comment takes them for hypointensities (FS-1647, corrected by rule A: the "
            "input makes sense and the result is wrong). Whether the corrected labels are the right ones, "
            "measured with `validation/probes/fs-cortex/deep_cortex.py` on every recorded run (the intensity "
            "in `norm.mgz`, white matter about 100):",
            "- ds005003 sub-RS001 (a glioma), classic runs: 240 voxels are changed for this reason and 210 "
            "beside them stay hypointensities (FreeSurfer makes a hypointensity next to cortex cortex again), 450 "
            "in all, 6.1 to 10.6 mm from the closest vertex of the white surface. The ribbon says white "
            "matter for all 450, so none can be cortex. Their median intensity is 80 (quartiles 75 to 83): "
            "the head's white matter has 100 (93 to 104), its hypointensities 82 (75 to 86), its cortex 73.",
            "- The same head's v8 run: 95 changed, 225 in all, median 82 (77 to 86); white matter 99 (94 "
            "to 104), hypointensities 76 (72 to 81).",
            "- ds002422 sub-02, classic runs: 1 changed, 5 in all, median 67 (66 to 79); white matter 99, "
            "hypointensities 75.",
            "- The other recorded runs: none.",
            "So the corrected label, dark white matter, is the right one of the program's labels: the voxels "
            "are inside the white matter and three quarters of them are darker than three quarters of it. In "
            "FreeSurfer's final `aseg.mgz` the next step (`mri_surf2volseg` with the ribbon) has made all of "
            "these voxels plain white matter (2); it keeps a hypointensity the ribbon calls white matter, so with "
            "the correction they would stay hypointensities (77). After this step the glioma's classic run has "
            "8,729 of them instead of 8,279, 5 % more.",
        ],
        "memory": "recon-all's call on ds000005 sub-01's and ds004173 sub-603309's classic runs",
        "threads": "whose surface read and metric properties have OpenMP loops (the relabelling none)",
    },
}


def commit() -> str:
    head = subprocess.run(
        ["git", "-C", str(REPO), "rev-parse", "--short=12", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    dirty = subprocess.run(
        ["git", "-C", str(REPO), "status", "--porcelain", "--untracked-files=no"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    return head + ("-dirty" if dirty else "")


def speed(result: dict) -> list:
    """Per thread count: the calls, the rounds, the sums of each call's median, and whether the
    port was faster in every call."""
    out = []
    for n, r in sorted(result.items(), key=lambda kv: int(kv[0])):
        fs, po = r["medians"]["freesurfer"], r["medians"]["port"]
        out.append(
            {
                "threads": int(n),
                "calls": r["calls"],
                "rounds": r["rounds"],
                "freesurfer_s": round(r["total"]["freesurfer"], 2),
                "port_s": round(r["total"]["port"], 2),
                "port_faster_in_every_call": r["port_faster_every_call"],
                "call_medians_s": {
                    "freesurfer": [round(min(fs.values()), 3), round(max(fs.values()), 3)],
                    "port": [round(min(po.values()), 3), round(max(po.values()), 3)],
                },
                "exit_ok": r["exits_ok"],
            }
        )
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("program", choices=sorted(ABOUT))
    ap.add_argument("--replays", type=Path, help="none for a program only a script runs")
    # (none of the three for a script no recorded step runs)
    ap.add_argument("--real", type=Path)
    ap.add_argument("--golden-log", type=Path, required=True)
    ap.add_argument("--extra", type=Path, required=True)
    ap.add_argument("--memory", type=Path)
    ap.add_argument("--times", type=Path)
    ap.add_argument("--golden", required=True)
    ap.add_argument("--golden-fix", required=True)
    ap.add_argument("--beside", default="", help="what else ran on the machine during the timings")
    ap.add_argument("--out", type=Path, default=REPO / "docs" / "validation")
    a = ap.parse_args(argv)
    about, stamp = ABOUT[a.program], commit()
    # (a part of a program has a record of its own name)
    program = about.get("program", a.program)
    name = "freesurfer-" + a.program.replace("_", "-")
    replays = []
    replay_text = a.replays.read_text(encoding="utf-8") if a.replays else ""
    for mode, threads, counts, skipped in REPLAY.findall(replay_text):
        n = {v: int(k) for k, v in re.findall(r"(\d+) \): (\w+);", counts)}
        replays.append({"mode": mode, "threads": int(threads), **{k.lower(): v for k, v in n.items()},
                        "skipped": int(skipped)})  # fmt: skip
    real_text = a.real.read_text(encoding="utf-8") if a.real else ""
    rows = REAL.findall(real_text)
    largest = re.search(r"^the default's largest difference (.*)$", real_text, re.M)
    real = {
        "runs": sorted({r[0] for r in rows}),
        "calls": len(rows),
        "same": sum(r[2] == "SAME" for r in rows),
        "default_same": sum(r[4] == "the same" for r in rows),
        "default_same_files": sum(r[4] == "the same files, other messages" for r in rows),
        "default_largest_difference": largest[1] if largest else "",
        "forms": dict(Counter(re.sub("^(lh|rh) ", "", r[1]) for r in rows)),
        "recorded_same_as_run": sum(r[5] == "True" for r in rows),
        "recorded_with_file": sum(r[5] != "" for r in rows),
        "pass": "REAL-PASS" in real_text,
    }
    golden_text = a.golden_log.read_text(encoding="utf-8")
    m = re.search(r"golden OFFICIAL_SHA256 ([0-9a-f]{64})", golden_text)
    official = m[1] if m else ""
    cases = [{"case": int(c[0]), "official_exit": int(c[1]), "verdict": c[2]}
             for c in CASE.findall(golden_text)]  # fmt: skip
    extra = [{"case": e[0], "verdict": e[1], "default": e[2]}
             for e in EXTRA.findall(a.extra.read_text(encoding="utf-8"))]  # fmt: skip
    pat = re.compile(rf"({program} \S+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)")
    memory = [{"case": x[1], "mode": x[2], "larmorx_mib": float(x[3]), "freesurfer_mib": float(x[4])}
              for x in pat.finditer(a.memory.read_text(encoding="utf-8") if a.memory else "")]  # fmt: skip
    times = speed(json.loads(a.times.read_text(encoding="utf-8"))) if a.times else []
    payload = {
        "name": name,
        "tool": f"{program} (FreeSurfer 8.2.0)",
        "status": "experimental",
        "larmorx_commit": stamp,
        "generated": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "replica": about["replica"],
        "reference": f"FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/{program}) and "
        "the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/)",
        "replays": replays,
        "real": real,
        "golden_sha256": {"reproduce": a.golden, "fix": a.golden_fix, "official": official},
        "golden_cases": cases,
        "golden_compare_pass": "COMPARE-PASS" in golden_text,
        "extra": extra,
        "memory": memory,
        "speed": {"rows": times, "beside": a.beside},
    }
    script = about.get("script", "golden_test" in about)
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / f"{name}.json").write_text(json.dumps(payload, indent=1) + "\n", encoding="utf-8")
    lines = [
        f"# Validation: FreeSurfer's `{program}` (replica)",
        "",
        f"Status `experimental`. Generated {payload['generated']} on {payload['platform']} from "
        f"commit `{stamp}` with `validation/probes/fs-cortex/record.py` (queue item "
        f"{about['item']}; {about.get('extent', 'the whole program')}).",
        "",
        f"- **Replica:** {payload['replica']} (`larmorx-freesurfer [--upstream-defects "
        f"reproduce|fix] freesurfer {program} ...`).",
        f"- **Reference:** {payload['reference']}.",
        "",
        "## The recorded steps, replayed",
        "",
        f"Every recorded call of recon-all ({about['call']}; six classic and six v8 runs and the six "
        "classic runs again at one thread; the classic and v8 runs recorded at 4 threads) replayed by "
        "the port in the subject folder as it was before the step (`larmorx_validation "
        "freesurfer-replay`), the files compared with the recorded ones:",
        "",
    ]
    if not replays:
        # (recon-all runs it inside a script: no step of its own)
        lines[lines.index("## The recorded steps, replayed") :] = []
    for r in replays:
        differ = f", {r['differs']} differing" if r.get("differs") else ""
        lines.append(
            f"- `{r['mode']}`, the port at {r['threads']} thread: **{r.get('reproduced', 0)} "
            f"reproduced**{differ} (skipped for disk space: {r['skipped']})."
        )
    if any(r.get("differs") for r in replays):
        lines += ["", about["default"] + ("." if a.real is None else ": the size below.")]
    if about.get("right"):
        lines += ["", "## Whether the correction is right", ""]
        for x in about["right"]:
            if not x.startswith("- ") and lines[-1]:
                lines.append("")
            lines += [x, ""] if not x.startswith("- ") else [x]
        lines.pop() if not lines[-1] else None
    if a.real:
        lines += [
            *([""] if lines[-1] else []),
            "## The recorded calls, official against the port",
            "",
            (
                about["real"]
                if "real" in about
                else "The recorded call on every recorded run"
                + (f" (and {about['forms']})" if about["forms"] else "")
                + " on the files as the step read them,"
            )
            + " run by the official program (one thread, through the oracle-output cache) and the port "
            + "in both modes: the exit status, "
            + ("" if script else "both streams ")
            + "and the files compared"
            + (
                " (its streams hold the date and the process: the golden cases show them)"
                if script
                else ""
            )
            + ", and the official "
            "files against the run's own:",
            "",
            f"- {real['calls']} calls on {len(real['runs'])} runs ("
            + ", ".join(f"{v} {k}" for k, v in sorted(real["forms"].items()))
            + f"): **{real['same']} of {real['calls']} the same** in the official program and "
            f"`reproduce`; the default the same in {real['default_same']}"
            + (
                f", the same files with other messages in {real['default_same_files']}"
                if real["default_same_files"]
                else ""
            )
            + (f", its largest difference {real['default_largest_difference']}" if largest else "")
            + ";",
            f"- the official files equal the run's own for **{real['recorded_same_as_run']} of "
            f"{real['recorded_with_file']}** recorded calls."
            if real["recorded_with_file"]
            else "- no recorded step runs it alone: there is no file of the runs to compare with.",
        ]
        if about["default"] and not replays and real["default_same"] < real["calls"]:
            lines += ["", f"{about['default']}."]
    lines += [
        *([""] if lines[-1] else []),
        "## Golden cases",
        "",
        f"`crates-freesurfer/larmorx-freesurfer-cortex/tests/{about.get('golden_test', program + '_golden')}.rs`: {len(cases)} cases "
        f"on {about['cases']}; on every platform: `reproduce` `{a.golden}`; the official program's "
        f"value on the same inputs (one thread): `{official}` "
        f"({'the same' if official == a.golden else 'DIFFERENT'}); case by case: "
        f"{sum(c['verdict'] == 'SAME' for c in cases)} of {len(cases)} the same. The default (with the "
        f"cases FreeSurfer cannot be compared on) `{a.golden_fix}`.",
    ]
    if extra:
        lines += [
            "",
            "## Linux-only cases",
            "",
            "The official program against the port in both modes:",
            "",
        ]
    for e in extra:
        verdict = "the same" if e["verdict"] == "SAME" else e["verdict"]
        lines.append(f"- {e['case']}: `reproduce` {verdict}; the default {e['default']}.")
    if memory:
        lines += [
            "",
            "## Memory",
            "",
            f"`tests/parity/test_memory_peak.py` ({about['memory']}, one thread; the rule: at most 10 % "
            "above FreeSurfer's peak plus 8 MiB):",
            "",
        ]
        for mm in memory:
            lines.append(
                f"- {mm['case']} ({mm['mode']}): {mm['larmorx_mib']:.1f} MiB, FreeSurfer "
                f"{mm['freesurfer_mib']:.1f} MiB."
            )
    if times:
        lines += [
            "",
            "## Speed",
            "",
            f"{'The calls above' if 'real' in about else 'The recorded call'} on some runs"
            f"{'' if 'real' in about else ' (both hemispheres)'}, FreeSurfer's program and the port "
            "alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, "
            f"{about['threads']}; `--n-threads` for the port), each call's median over the rounds, "
            f"summed. Beside the timings: {a.beside or 'not stated'}.",
            "",
        ]
    for t in times:
        lines.append(
            f"- {t['threads']} thread{'s' if t['threads'] > 1 else ''}: {t['calls']} calls, "
            f"{t['rounds']} rounds; FreeSurfer {t['freesurfer_s']:.2f} s, port "
            f"**{t['port_s']:.2f} s** (each call {t['call_medians_s']['port'][0]:.3f} to "
            f"{t['call_medians_s']['port'][1]:.3f} s against "
            f"{t['call_medians_s']['freesurfer'][0]:.3f} to "
            f"{t['call_medians_s']['freesurfer'][1]:.3f} s; the port faster in every call: "
            f"{'yes' if t['port_faster_in_every_call'] else 'no'}; exit statuses 0: "
            f"{'yes' if t['exit_ok'] else 'NO'})."
        )
    (a.out / f"{name}.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {a.out / name}.json and .md from {stamp}")
    ok = (real["pass"] or not a.real) and payload["golden_compare_pass"] and official == a.golden
    return 1 if stamp.endswith("-dirty") or not ok else 0


if __name__ == "__main__":
    raise SystemExit(main())
