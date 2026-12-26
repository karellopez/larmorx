# SPDX-License-Identifier: Apache-2.0
"""mri_ca_register's program against FreeSurfer 8.2.0's official ``mri_ca_register``, case by case
(track A's relay 68).

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica and names its paths).

Each case is a command line run in a folder of its own on the small case's inputs
(``careg_probe small``: ``small.mgh``, ``small.gca``, ``small.lta``) or on a recorded head's
(``norm.mgz``, ``brainmask.mgz``, ``talairach.lta`` and the atlas, as ``check.py`` copies them):
the official program (``$FREESURFER_HOME/bin/mri_ca_register``) through the oracle-output cache at
one thread, the port (``larmorx-freesurfer --n-threads <N> --upstream-defects <mode> freesurfer
mri_ca_register``) in both modes. Compared: the exit status, both streams (the times, the peak
memory and the thread count's line masked) and every file the case writes (byte for byte).
``reproduce`` must give FreeSurfer's on every case but those the port ends with "is not ported
yet" (counted); ``fix`` may differ only where a defect it corrects is noted. No case sets a
diagnostic level or ``-diag`` (the licence check prints the licence file above level 0).

    python -P validation/probes/fs-careg/program.py --cases small [--threads N] [--json out.json]
    python -P validation/probes/fs-careg/program.py --cases heads --runs ds000005 [--threads N]

Run it inside ``scripts/orchestration/boxed.sh`` (a head's run holds the atlas and the morph: about
3 GiB per side).
"""

from __future__ import annotations

import argparse
import contextlib
import gzip
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))
sys.path.insert(0, str(HERE))

from check import careg_runs, small_case  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402
from larmorx_validation.parity.freesurfer_words import watching  # noqa: E402

GCA = "average/RB_all_2020-01-02.gca"
PORT = REPO / "crates-freesurfer" / "target" / "release" / "larmorx-freesurfer"
EXAMPLE = REPO / "crates-freesurfer" / "target" / "release" / "examples" / "careg_probe"

#: the lines whose numbers are times, the peak memory or the machine's thread count
TIMES = (
    (re.compile(r"(#GCAMreg# .* tsec )\S+"), r"\1<T>"),
    (re.compile(r"(GCAMregister done in )\S+( min)"), r"\1<T>\2"),
    (re.compile(r"( tmin = )\S+"), r"\1<T>"),
    (re.compile(r"(mri_ca_register took )\d+ hours, \d+ minutes and \d+ seconds\."), r"\1<T>"),
    (re.compile(r"#VMPC# mri_ca_register VmPeak +\d+"), "#VMPC# <M>"),
    (
        re.compile(r"(FSRUNTIME@ mri_ca_register +)\S+ hours \d+ threads"),
        r"\1<T> hours <N> threads",
    ),
    (re.compile(r"(GCAmapRenormalizeWithAlignment\(\) took )\S+"), r"\1<T>"),
    # relay 75: GCAMregisterLevel's step line with Gdiag set (-W): its three times
    (
        re.compile(r"(#GCMRL# .* tFOTS )\S+( tGradient )\S+( tsec )\S+"),
        r"\1<T>\2<T>\3<T>",
    ),
    # relay 75: GCAMcomputeVentricleExpansionGradient's TIMER_INTERVAL_END line (milliseconds)
    (re.compile(r"(gcamorph\.cpp:16792 interval took )\d+( msec)"), r"\1<T>\2"),
    # FS-1359 (relay 74): -twm's count of points out of bounds, a number FreeSurfer never passed
    (re.compile(r"(!!!!! )-?\d+( control points rejected for being out of bounds)"), r"\1<N>\2"),
)

S = ["-T", "small.lta", "small.mgh", "small.gca", "out.m3z"]
#: the small case's command lines (the files are the small case's; ``out.m3z`` is written)
SMALL: dict[str, list[str]] = {
    "noargs": [],
    "help": ["-?"],
    "u": ["-u"],
    "unknown": ["-qqq", *S],
    "few": ["small.mgh", "small.gca"],
    "noinput": ["-T", "small.lta", "nothere.mgh", "small.gca", "out.m3z"],
    "nogca": ["-T", "small.lta", "small.mgh", "nothere.gca", "out.m3z"],
    "notransform": ["-T", "nothere.lta", "small.mgh", "small.gca", "out.m3z"],
    "nomask": ["-mask", "nothere.mgz", *S],
    "default": ["-nobigventricles", *S],
    "identity": ["small.mgh", "small.gca", "out.m3z"],
    "short": ["-levels", "2", "-n", "3", *S],
    "mask": ["-mask", "small.mgh", *S],
    "reset": ["-reset", *S],
    "wm": ["-wm", *S],
    "vf": ["-vf", "vf.txt", *S],
    "label0": ["-label", "0", *S],
    "blur": ["-B", "1", *S],
    # -gsmooth (relay 72: GCAsmooth): the whole small atlas, one node, two nodes
    "gsmooth": ["-gsmooth", "2", "-levels", "1", "-n", "1", *S],
    "gsmooth-tiny": ["-gsmooth", "0.1", "-levels", "1", "-n", "1", *S],
    "gsmooth-wide": ["-gsmooth", "8", "-levels", "1", "-n", "1", *S],
    "regul": ["-regularize", "0.5", "-regularize_mean", "0.5", *S],
    "rh": ["-rh", *S],
    "lh": ["-lh", *S],
    "nocb": ["-nocerebellum", *S],
    "usevar": ["-usevar", *S],
    "parms": [
        "-smooth",
        "4",
        "-ll",
        "0.5",
        "-dt",
        "0.1",
        "-tol",
        "0.1",
        "-momentum",
        "0.5",
        "-A",
        "64",
        "-min_avgs",
        "2",
        "-nsmall",
        "2",
        "-rthresh",
        "0.2",
        "-J",
        "2",
        "-K",
        "10",
        "-S",
        "1.5",
        "-max_grad",
        "0.5",
        *S,
    ],
    "fixed": ["-fixed", "-levels", "2", *S],
    "optimal": ["-optimal", "-levels", "2", *S],
    "noneg0": ["-noneg", "0", "-levels", "2", *S],
    "neg1": ["-neg", "1", "-levels", "2", *S],
    # relay 75: -bigventricles (GCAMregisterVentricles) on an atlas whose ventricle label has no
    # class anywhere and no caudate
    "bigvent": ["-bigventricles", "-levels", "1", "-n", "1", *S],
    # relay 75: -W (DIAG_WRITE: the target, the snapshots, the log; the licence guard scans them)
    "W": ["-W", "1", "-levels", "1", "-n", "2", *S],
    "W-from-atlas": ["-W", "2", "-FROM_ATLAS", "-levels", "1", "-n", "2", *S],
    "write-grad": ["-write_grad", "-levels", "1", "-n", "2", *S],
    # relay 75: -uncompress (gcamRemoveCompressedNodes); -rthresh 0.95 makes most nodes compressed
    "uncompress": ["-uncompress", "-levels", "1", "-n", "3", *S],
    "uncompress-r": ["-uncompress", "-rthresh", "0.95", "-levels", "2", "-n", "3", *S],
    "prints": [
        "-nobright",
        "-uncompress",
        "-secondpassrenorm",
        "-read_lta",
        "-samples",
        "s.txt",
        "-fsamples",
        "f.txt",
        "-nsamples",
        "n.txt",
        "-contrast",
        "-transonly",
        "-write_mean",
        "m.mgz",
        "-prior",
        "0.25",
        "-novar",
        "-center",
        "-noscale",
        "-likelihood",
        "0.5",
        "-map",
        "0.5",
        "-ldist",
        "5",
        "-reduce",
        "2",
        "-norm",
        "n.mgz",
        "-avgs",
        "1",
        "-no-re-init",
        "-area",
        "0",
        "-F",
        "c.txt",
        "-P",
        "0.5",
        "-rusage",
        "r.txt",
        "-isize",
        "64",
        "-relabel",
        "0",
        "-reset_avgs",
        "0",
        "-debug_node",
        "1",
        "2",
        "3",
        "-snapshots",
        "1",
        "2",
        "3",
        "-tr",
        "20",
        "-te",
        "5",
        "-alpha",
        "30",
        "-help",
    ],
    "align": ["-align-after", *S],
    "missing": ["-levels"],
    "missingstr": ["-mask"],
    "threads": ["-threads", "1", *S],
    # relay 71: -renorm (the label intensities' file, read and applied twice; FS-1471 for a line
    # without its two numbers) and -Z 0 (GCAMignoreZero)
    "renorm": ["-renorm", "labels.txt", "-levels", "2", *S],
    "renormbad": ["-renorm", "labels_bad.txt", "-levels", "1", "-n", "1", *S],
    "nozero": ["-Z", "0", "-levels", "2", *S],
    "zero1": ["-Z", "1", "-levels", "1", "-n", "1", *S],
    # -nobright (remove_bright_stuff): the small case's transform takes voxels outside the atlas
    # (FreeSurfer crashes: FS-1347)
    "nobright": ["-nobright", "-levels", "1", "-n", "1", *S],
    # -ri (two files of label scales and offsets, their mean applied; FS-1483: a later line
    # without its offset keeps the line before's)
    "ri": ["-ri", "ri1.txt", "-ri", "ri2.txt", "-levels", "2", *S],
    "ribad": ["-ri", "ri_bad.txt", "-levels", "1", "-n", "1", *S],
    # -X / -L (a previous morph: GCAMinit's, init.m3z; -L with recon-all -long's identity.nofile)
    "prev": ["-X", "init.m3z", "-levels", "1", "-n", "1", *S],
    "long": ["-l", "init.m3z", "identity.nofile", "-levels", "2", *S],
    "prevmissing": ["-X", "nothere.m3z", *S],
    "longreg": ["-l", "init.m3z", "small.lta", "-levels", "1", "-n", "1", *S],
    "longregmissing": ["-l", "init.m3z", "nothere.lta", *S],
    # -L with a morph as the registration (relay 72: GCAMapplyInverseTransform's morph case)
    "longmorph": ["-l", "init.m3z", "init.m3z", "-levels", "1", "-n", "1", *S],
    "longmorph2": ["-l", "init.m3z", "init.m3z", "-levels", "2", *S],
    # relabelling with MAP estimates (relay 72: GCAMcomputeLabels): at GCAMinit and in the levels, -relabel
    # alone, and with a previous morph
    "relabelinit": ["-relabel_avgs", "256", "-levels", "2", "-n", "1", *S],
    "relabel": ["-relabel", "1", "-levels", "3", "-n", "1", *S],
    "prevrelabel": ["-X", "init.m3z", "-relabel_avgs", "256", "-levels", "1", "-n", "1", *S],
    "invert": ["-invert-and-save", "init.m3z", "inv.m3z"],
    "invertmissing": ["-invert-and-save", "nothere.m3z", "inv.m3z"],
    # -twm (relay 74: temporal lobe white matter control points): tkregister and scanner RAS, a
    # label, points outside the volume (FS-1359), a bad useRealRAS, a missing file (FS-1362),
    # without -T (FreeSurfer crashes: FS-1360), points outside the atlas's prior grid (FS-1361)
    "twm": ["-twm", "twm.dat", "-levels", "1", "-n", "1", *S],
    "twmout": ["-twm", "twm_out.dat", "-levels", "1", "-n", "1", *S],
    "twmreal": ["-twm", "twm_real.dat", "-levels", "1", "-n", "1", *S],
    "twmlabel": ["-twm", "twm.label", "-levels", "1", "-n", "1", *S],
    "twmbad": ["-twm", "twm_bad.dat", "-levels", "1", "-n", "1", *S],
    "twmmissing": ["-twm", "nothere.dat", "-levels", "1", "-n", "1", *S],
    "twmnot": ["-twm", "twm.dat", "-levels", "1", "-n", "1", "small.mgh", "small.gca", "out.m3z"],
    "twmcorners": ["-twm", "twm_corners.dat", "-levels", "1", "-n", "1", *S],
}

#: relay 84: the energies and terms an option weighs (fs.gca's gcam_option_terms.rs), each alone, with -W (the terms'
#: line of each step), at a node of its own (-debug_node: each term's lines) and all together
OPTION = ["-levels", "2", "-n", "2", *S]
SMALL |= {
    "dist": ["-dist", "0.5", *OPTION],
    "area": ["-area", "0.5", *OPTION],
    "map": ["-map", "0.2", *OPTION],
    "likelihood": ["-likelihood", "0.1", *OPTION],
    "likelihood-only": ["-likelihood", "0.1", "-ll", "0", *OPTION],
    "terms": ["-dist", "0.3", "-area", "0.2", "-map", "0.1", "-likelihood", "0.05", *OPTION],
    "terms-node": ["-dist", "0.3", "-area", "0.2", "-map", "0.1", "-likelihood", "0.05",
                   "-debug_node", "5", "5", "5", "-levels", "1", "-n", "1", *S],
    "terms-W": ["-dist", "0.3", "-area", "0.2", "-map", "0.1", "-W", "1", "-debug_node", "5", "5", "5",
                "-levels", "1", "-n", "1", *S],
    "terms-blur": ["-dist", "2", "-area", "3", "-S", "1.5", "-likelihood", "1", "-levels", "1", "-n", "2", *S],
}  # fmt: skip

#: -twm's control point files (relay 74)
TWM_FILES = {
    "twm.dat": "0 0 0\n5 3 -2\n-4 -2 1\n0 0 0\ninfo\nnumpoints 4\nuseRealRAS 0\n",
    "twm_out.dat": "0 0 0\n100 0 0\n0 -90 0\n5 3 -2\ninfo\nnumpoints 4\nuseRealRAS 0\n",
    "twm_real.dat": "0 0 0\n5 3 -2\ninfo\nnumpoints 2\nuseRealRAS 1\n",
    "twm_bad.dat": "0 0 0\ninfo\nnumpoints 1\nuseRealRAS 2\n",
    "twm.label": "#!ascii label  , from subject  vox2ras=TkReg\n2\n"
    "0  0.000  0.000  0.000 0.0000000000\n1  5.000  3.000  -2.000 0.0000000000\n",
    "twm_corners.dat": "".join(
        f"{sx * a} {sy * b} {sz * c}\n"
        for a, b, c in ((11.5, 9.5, 8.5), (11, 9, 8), (10, 8, 7))
        for sx in (-1, 1)
        for sy in (-1, 1)
        for sz in (-1, 1)
    )
    + "info\nnumpoints 24\nuseRealRAS 0\n",
}

R = ["-T", "renorm.lta", "renorm.mgh", "renorm.gca", "out.m3z"]
#: relay 77: the same with renorm_out.lta (the atlas on the volume's middle)
RO = ["-T", "renorm_out.lta", *R[2:]]
#: the renormalization case's command lines (relay 69; ``careg_probe renorm``'s inputs), each with
#: the environment it adds
RENORM: dict[str, tuple[list[str], dict[str, str]]] = {
    "default": (["-nobigventricles", *R], {}),
    "align": (["-nobigventricles", "-align-after", *R], {}),
    "align-combos": (["-nobigventricles", "-align-after", *R], {"FS_USE_HISTO_COMBOS": "1"}),
    "align-exit": (["-nobigventricles", "-align-after", *R], {"EXIT_AFTER_INT": "1"}),
    "align-short": (["-align-after", "-levels", "1", "-n", "1", *R], {}),
    # relay 71: -nobright with a transform that keeps every voxel inside the atlas
    "nobright": (["-nobright", "-levels", "1", "-n", "1", "-T", "renorm_in.lta", *R[2:]], {}),
    # relay 73: -renorm_map on an atlas without a label above 100 (FS-1352: FreeSurfer crashes)
    "map": (["-renorm_map", "-levels", "1", "-n", "1", *R], {}),
    # relay 73: -histo-norm (the library of label histograms; FS-1354: the label intensities
    # file's lines of labels FreeSurfer never computed are compared apart, see histo_defined)
    "histo": (["-histo-norm", "-levels", "1", "-n", "1", *R], {}),
    "histo-exit": (["-histo-norm", "-levels", "1", "-n", "1", *R], {"EXIT_AFTER_INT": "1"}),
    # relay 73: -cross-sequence-new (the renormalization by tissue class)
    "crossnew": (["-cross-sequence-new", "-levels", "1", "-n", "1", *R], {}),
    # relay 75: -bigventricles (lateral ventricles 4 and 43, the right caudate only)
    "bigvent": (["-bigventricles", "-levels", "1", "-n", "1", *R], {}),
    # relay 75: -W with a longer schedule, with GCAM_WRITE_MEAN and DONT_COMPRESS
    "W": (["-W", "2", "-levels", "2", "-n", "3", *R], {}),
    "W-mean": (["-W", "3", "-levels", "1", "-n", "3", *R], {"GCAM_WRITE_MEAN": "1"}),
    "W-nocomp": (["-W", "3", "-levels", "1", "-n", "3", *R], {"DONT_COMPRESS": "1"}),
    # relay 78: the snapshots' label samples (GCAM_WRITE_SAMPLES, GCAM_WRITE_LABELS); with the image
    # as float voxels FreeSurfer writes each label as a byte inside the rows' values (FS-1422)
    "W-samples": (
        ["-W", "2", "-levels", "1", "-n", "2", *R],
        {"GCAM_WRITE_SAMPLES": "1", "GCAM_WRITE_LABELS": "1"},
    ),
    "W-samples-float": (
        ["-W", "2", "-levels", "1", "-n", "2", "-T", "renorm.lta", "renormf.mgh", *R[3:]],
        {"GCAM_WRITE_SAMPLES": "1", "GCAM_WRITE_LABELS": "1"},
    ),
    "uncompress": (["-uncompress", "-rthresh", "0.9", "-levels", "2", "-n", "3", *R], {}),
    "uncompress-W": (
        ["-uncompress", "-W", "2", "-rthresh", "0.9", "-levels", "1", "-n", "3", *R],
        {},
    ),
    "W-ygrad": (
        ["-W", "2", "-levels", "1", "-n", "2", *R],
        {"GCAM_YGRAD": "1", "GCAM_YGRAD_AFTER": "1"},
    ),
    # -W with -align-after: the structures' eroded volumes and histograms, the appended log
    "W-align": (["-W", "3", "-align-after", "-levels", "1", "-n", "1", *R], {}),
    "W-align-from-atlas": (
        ["-W", "4", "-FROM_ATLAS", "-align-after", "-levels", "1", "-n", "1", *R],
        {},
    ),
    # relay 77: -align (the linear branch: each structure aligned, Farid's method), without the
    # morph's reinitialisation (GCAMreinitWithLTA, not ported yet: "-align" alone counts as such);
    # on renorm_out.lta (the structures off the volume's faces). "lin-edge" and "lin-in": the
    # structures on the faces, FreeSurfer reads memory past the volume (FS-53): never identical
    "lin": (["-align", "-no-reinit", "-levels", "1", "-n", "1", *RO], {}),
    "lin-reinit": (["-align", "-levels", "1", "-n", "1", *RO], {}),
    "lin-reinit-W": (["-W", "2", "-align", "-levels", "1", "-n", "1", *RO], {}),
    "lin-reinit-second": (["-align", "-secondpassrenorm", "-levels", "1", "-n", "1", *RO], {}),
    "lin-reinit-unc": (["-align", "-uncompress", "-levels", "1", "-n", "1", *RO], {}),
    "lin-reinit-read": (["-align", "-read_lta", "-levels", "1", "-n", "1", *RO], {}),
    "lin-reinit-long": (["-align", "-levels", "2", "-n", "3", *RO], {}),
    "lin-second": (
        ["-align", "-no-reinit", "-secondpassrenorm", "-levels", "1", "-n", "1", *RO],
        {},
    ),
    "lin-after": (["-align-after", "-align", "-no-reinit", "-levels", "1", "-n", "1", *RO], {}),
    "lin-gca": (
        ["-align", "-no-reinit", "-write_gca", "norm.gca", "-levels", "1", "-n", "1", *RO],
        {},
    ),
    "lin-exit": (["-align", "-no-reinit", "-levels", "1", "-n", "1", *RO], {"EXIT_AFTER_INT": "1"}),
    "lin-combos": (
        ["-align", "-no-reinit", "-levels", "1", "-n", "1", *RO],
        {"FS_USE_HISTO_COMBOS": "1"},
    ),
    "lin-W": (["-W", "3", "-align", "-no-reinit", "-levels", "1", "-n", "1", *RO], {}),
    "lin-grad": (["-write_grad", "-align", "-no-reinit", "-levels", "1", "-n", "1", *RO], {}),
    # relay 78: -align -W with -bigventricles: the ventricles' first registration logs into -align's
    # log, then FreeSurfer stops on its histogram (HISTOalloc(-19999))
    "lin-bigvent-W": (["-W", "3", "-align", "-bigventricles", "-levels", "1", "-n", "1", *RO], {}),
    # -read_lta: out_array.lta (a written array: its transforms carry no labels) and none
    "lin-read": (["-align", "-no-reinit", "-read_lta", "-levels", "1", "-n", "1", *RO], {}),
    "lin-read-none": (
        [
            "-align",
            "-no-reinit",
            "-read_lta",
            "-levels",
            "1",
            "-n",
            "1",
            "-T",
            "renorm_out.lta",
            "renorm.mgh",
            "renorm.gca",
            "none.m3z",
        ],
        {},
    ),
    "lin-edge": (["-align", "-no-reinit", "-levels", "1", "-n", "1", *R], {}),
    "lin-in": (
        ["-align", "-no-reinit", "-levels", "1", "-n", "1", "-T", "renorm_in.lta", *R[2:]],
        {},
    ),
}

#: relay 77: the cases whose official run reads memory past the volume (FS-53: -align's structures on
#: the volume's faces; three official runs of renorm-lin-edge gave three determinants, 0.850, 0.849
#: and 0.837): counted as "memory" when the port notes the defect named, never compared; relay 78:
#: the atlases with gradient inputs (FS-1419: FreeSurfer's registration reads past the input's
#: frames)
#: relay 78: the cases whose official run aborts or crashes depending on memory (FS-1420: a log
#: written through a closed file, then closed again): counted as "memory" when the official run
#: aborted or crashed and the port notes the defect, compared otherwise
MEMORY_IF_CRASH = {
    "mapren-align-bigvent-W": "FS-1420",
    "mapren-align-bigvent-grad": "FS-1420",
    "mapren-align-bigvent-noreinit-W": "FS-1420",
}
#: relay 79: the official outcomes counted as "memory" on a ``MEMORY_IF_CRASH`` case: an abort, a
#: crash, or a hang (the orchestrator's check of relay 78: FreeSurfer's run of
#: mapren-align-bigvent-grad at 4 threads ran one thread at 100 % CPU until the 4-hour limit)
MEMORY_OUTCOMES = ("CRASH 6", "CRASH 11", "TIMEOUT")
#: relay 79: the time limit (seconds) of a ``MEMORY_IF_CRASH`` case's official run; FreeSurfer's
#: runs of them that end take seconds, so one hang no longer costs four hours
HANG_LIMIT = 600
MEMORY_CASES = {
    "renorm-lin-edge": "FS-53",
    "renorm-lin-in": "FS-53",
    "grad-x": "FS-1419",
    "grad-y": "FS-1419",
    "grad-z": "FS-1419",
    "grad-float": "FS-1419",
}

M = ["-T", "mapren.lta", "mapren.mgh", "mapren.gca", "out.m3z"]
#: relay 78: the same with mapren_mid.lta (``mapren_case``)
MM = ["-T", "mapren_mid.lta", *M[2:]]
#: the -renorm_map case's command lines (relay 73; ``careg_probe mapren``'s inputs: label 251 ends
#: FreeSurfer's label loop, so its renormalization runs to the end), each with the environment it
#: adds; ``init.m3z`` the port's GCAMinit of the case
MAPREN: dict[str, tuple[list[str], dict[str, str]]] = {
    "map": (["-renorm_map", "-levels", "1", "-n", "1", *M], {}),
    "cross": (["-cross-sequence", "-levels", "1", "-n", "1", *M], {}),
    "map-default": (["-nobigventricles", "-renorm_map", *M], {}),
    "map-prev": (["-renorm_map", "-X", "init.m3z", "-levels", "1", "-n", "1", *M], {}),
    "map-align": (["-renorm_map", "-align-after", "-levels", "1", "-n", "1", *M], {}),
    "crossnew": (["-cross-sequence-new", "-levels", "1", "-n", "1", *M], {}),
    "crossnew-prev": (["-cross-sequence-new", "-X", "init.m3z", "-levels", "1", "-n", "1", *M], {}),
    # relay 78: the previous morph as a warp field named prev.mgh (mapren_warp: read by its contents,
    # but its name's type is REGISTER_DAT; FS-1423): FreeSurfer crashes inverting it as a linear
    # transform (-renorm_map, -align) or refuses it at the first voxel (-cross-sequence-new)
    "map-warp": (["-renorm_map", "-X", "prev.mgh", "-levels", "1", "-n", "1", *M], {}),
    "crossnew-warp": (["-cross-sequence-new", "-X", "prev.mgh", "-levels", "1", "-n", "1", *M], {}),
    "align-warp": (["-align", "-X", "prev.mgh", "-levels", "1", "-n", "1", *M], {}),
    # relay 75: -bigventricles with the inferior lateral ventricles; with a previous morph
    "bigvent": (["-bigventricles", "-levels", "1", "-n", "1", *M], {}),
    "bigvent-prev": (["-bigventricles", "-X", "init.m3z", "-levels", "1", "-n", "1", *M], {}),
    "bigvent-W": (["-bigventricles", "-W", "4", "-levels", "1", "-n", "1", *M], {}),
    "bigvent-write-grad": (["-bigventricles", "-write_grad", "-levels", "1", "-n", "1", *M], {}),
    # relay 78: -align with -bigventricles on mapren_mid.lta (the transform grown by 1.1 about the
    # volume's middle: the structures off the volume's faces, FS-53 never reached; on mapren.lta
    # three official runs gave the left pallidum's determinant as 0.921, 0.924 and 0.920); with -W or
    # -write_grad the ventricles' first registration writes into -align's log and closes it, and
    # FreeSurfer's registration after them writes through the closed log (FS-1420: on this case its
    # lines reach the log and it finishes, two runs of two; with 1.15 or 1.2 it aborts or crashes);
    # -no-reinit: the log at step 0
    # the probe's TZ=UTC0: glibc's first local time (the array's LTA header) leaves errno at ENOENT
    # (no file /usr/share/zoneinfo/UTC0), which the ventricles' first error message prints
    # ("error: No such file or directory"); relay 78 gave this case TZ=UTC, relay 79 ported the
    # zone's first read (fs.core's ctime::read_zone) and dropped it
    "align-bigvent": (
        ["-align", "-bigventricles", "-levels", "1", "-n", "1", *MM],
        {},
    ),
    # the probe's own TZ (the snapshots' writes leave ENOENT on both sides): the cached official
    # run is the outcome where FreeSurfer's registration lines are lost and it finishes (status 0);
    # with TZ=UTC the same call aborted (status 134)
    "align-bigvent-W": (
        ["-W", "3", "-align", "-bigventricles", "-levels", "1", "-n", "1", *MM],
        {},
    ),
    "align-bigvent-grad": (
        ["-write_grad", "-align", "-bigventricles", "-levels", "1", "-n", "1", *MM],
        {"TZ": "UTC"},
    ),
    "align-bigvent-noreinit-W": (
        ["-W", "3", "-align", "-no-reinit", "-bigventricles", "-levels", "1", "-n", "1", *MM],
        {"TZ": "UTC"},
    ),
    # mapren2.mgh: two structures' scales rejected as excessive, one spread over many levels
    "map2": (
        [
            "-renorm_map",
            "-levels",
            "1",
            "-n",
            "1",
            "-T",
            "mapren2.lta",
            "mapren2.mgh",
            "mapren2.gca",
            "out.m3z",
        ],
        {},
    ),
    "map2-node": (
        [
            "-renorm_map",
            "-debug_node",
            "1",
            "1",
            "1",
            "-levels",
            "1",
            "-n",
            "1",
            "-T",
            "mapren2.lta",
            "mapren2.mgh",
            "mapren2.gca",
            "out.m3z",
        ],
        {},
    ),
}

R2 = ["-T", "renorm2.lta", "renorm2a.mgh", "renorm2b.mgh", "renorm2.gca", "out.m3z"]
#: the two-input renormalization case's command lines (relay 71; ``careg_probe renorm2``'s inputs:
#: the likelihood energy and term of several inputs, FS-279's renormalisation of each input)
RENORM2: dict[str, tuple[list[str], dict[str, str]]] = {
    "default": (["-nobigventricles", *R2], {}),
    "short": (["-levels", "1", "-n", "1", *R2], {}),
    "align": (["-nobigventricles", "-align-after", *R2], {}),
    "align-short": (["-align-after", "-levels", "1", "-n", "1", *R2], {}),
    "one": (["-T", "renorm2.lta", "renorm2a.mgh", "renorm2.gca", "out.m3z"], {}),
    # -gsmooth with two inputs (relay 72): the covariances' upper triangle, only the first set to 25
    "gsmooth": (["-gsmooth", "3", "-levels", "1", "-n", "1", *R2], {}),
    # -renorm_map with two inputs (relay 73): FreeSurfer crashes in the first (FS-1352)
    "map": (["-renorm_map", "-levels", "1", "-n", "1", *R2], {}),
    "crossnew": (["-cross-sequence-new", "-levels", "1", "-n", "1", *R2], {}),
    # relay 75: -W with two inputs (the target volume has one frame; FreeSurfer writes the second
    # input's means past it)
    "W": (["-W", "2", "-levels", "1", "-n", "1", *R2], {}),
    # relay 84: -map with two inputs; -likelihood, which FreeSurfer has for one input only
    "term-map": (["-map", "0.2", "-dist", "0.5", "-levels", "1", "-n", "2", *R2], {}),
    "term-likelihood": (["-likelihood", "0.1", "-levels", "1", "-n", "1", *R2], {}),
}

#: the small case's atlas flagged GCA_NO_GCS (0x10, beside GCA_NO_MRF) with -gsmooth (relay 72, FS-1350:
#: FreeSurfer's smoothed prior points get no room; a point left without labels is written through a null
#: pointer)
NOGCS: dict[str, list[str]] = {
    "tiny": ["-gsmooth", "0.1", "-levels", "1", "-n", "1", "-T", "small.lta", "small.mgh", "nogcs.gca",
             "out.m3z"],
    "wide": ["-gsmooth", "8", "-levels", "1", "-n", "1", "-T", "small.lta", "small.mgh", "nogcs.gca",
             "out.m3z"],
}  # fmt: skip

#: relay 78: the two-input case's atlas flagged for image gradients (the header's eighth integer, 0x3
#: x, 0x5 y, 0x9 z, 0x7 x and y, each beside GCA_NO_MRF; ``grad_case``), given one input: FreeSurfer's
#: copies of the gradients fail and its registration reads past the input's frames (FS-1419: counted as
#: memory in ``reproduce``); ``float`` the input as float voxels (no type change); ``xy`` asks for
#: three inputs (an error)
G1 = ["-levels", "1", "-n", "1", "-T", "renorm2.lta"]
GRAD: dict[str, list[str]] = {
    "x": [*G1, "renorm2a.mgh", "gradx.gca", "out.m3z"],
    "y": [*G1, "renorm2a.mgh", "grady.gca", "out.m3z"],
    "z": [*G1, "renorm2a.mgh", "gradz.gca", "out.m3z"],
    "float": [*G1, "gradf.mgh", "gradx.gca", "out.m3z"],
    "xy": [*G1, "renorm2a.mgh", "gradxy.gca", "out.m3z"],
}

U16 = ["-T", "small.lta", "small16.mgh", "small.gca", "out.m3z"]
#: the small case with its image as unsigned 16-bit voxels (relay 71, FS-1486: FreeSurfer's blur
#: refuses that type and leaves the input unblurred; the default blurs it)
SMALL16: dict[str, list[str]] = {
    "default": ["-nobigventricles", *U16],
    "short": ["-levels", "1", "-n", "1", *U16],
    "blur": ["-B", "1", "-levels", "1", "-n", "1", *U16],
}


def escape(b: bytes) -> str:
    return b.decode("utf-8", "surrogateescape").encode("unicode_escape").decode("ascii")


def mask(s: str, d: Path | None = None) -> str:
    if d is not None:
        s = s.replace(str(d), "<DIR>")
    lines = []
    for line in s.split("\n"):
        if line.startswith("== Number of threads available to "):
            line = "== Number of threads available to <N> =="
        for t, rep in TIMES:
            line = t.sub(rep, line)
        lines.append(line)
    return "\n".join(lines)


PIN_PREFIXES = ("GCAMregister done in ", "mri_ca_register took ", "#VMPC# ", "FSRUNTIME@ ",
                "== Number of threads available to ",
                "GCAmapRenormalizeWithAlignment() took ")  # fmt: skip


def pin_mask(text: str) -> str:
    """The masking of ``tests/mri_ca_register_official.rs`` (its ``masked``): each line that prints
    a time, the peak memory or the thread count cut where the number starts, then ``<>``."""
    out = []
    for line in text.splitlines(keepends=True):
        cut = None
        if line.startswith("#GCAMreg# "):
            k = line.rfind(" tsec ")
            cut = k + 6 if k >= 0 else None
        elif " tmin = " in line:
            cut = line.find(" tmin = ") + 8
        elif " interval took " in line:
            # relay 75: TIMER_INTERVAL_END's lines (-bigventricles)
            cut = line.find(" interval took ") + 15
        else:
            cut = next((len(p) for p in PIN_PREFIXES if line.startswith(p)), None)
        out.append(line if cut is None else line[:cut] + "<>\n")
    return "".join(out)


def pins(ws: Path) -> None:
    """The official program's SHA-256 pins of the test ``mri_ca_register_official`` (case
    ``default`` on the small inputs, and the renormalization case's ``align-short``, at one thread,
    through the oracle cache)."""
    _, files = small_case(ws, EXAMPLE)
    root = ws / "oracles" / "inputs" / "fs-careg-program"
    d = prepare(root, "pins-official", files)
    exe = ws / FS_HOME / "bin" / "mri_ca_register"
    env = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "OMP_NUM_THREADS": "1", "FS_DISABLE_LANG": "1", "USER": "larmorx", "TZ": "UTC0",
           **freesurfer_env()}  # fmt: skip
    done = oracle_cache.run(
        [exe.name, *SMALL["default"]],
        env=env,
        cwd=d,
        outputs=[d],
        policy=oracle_cache.Policy(
            threads=1,
            family="freesurfer",
            formats="freesurfer",
            volatile=tuple(t.pattern for t, _ in TIMES),
        ),
        timeout=3600,
        runner="fs-careg-program",
        inputs=[d / k for k in files],
    )
    so = done.stdout if isinstance(done.stdout, str) else done.stdout.decode()
    se = done.stderr if isinstance(done.stderr, str) else done.stderr.decode()
    print("status", done.returncode)
    print("stdout", hashlib.sha256(pin_mask(so).encode()).hexdigest())
    print("stderr", hashlib.sha256(se.encode()).hexdigest())
    print("m3z", hashlib.sha256((d / "out.m3z").read_bytes()).hexdigest())
    # the renormalization case (relay 69): -align-after with a short schedule
    _, rfiles = renorm_case(ws)
    d = prepare(root, "pins-renorm-official", rfiles)
    args, extra = RENORM["align-short"]
    done = oracle_cache.run(
        [exe.name, *args],
        env={**env, **extra},
        cwd=d,
        outputs=[d],
        policy=oracle_cache.Policy(
            threads=1,
            family="freesurfer",
            formats="freesurfer",
            volatile=tuple(t.pattern for t, _ in TIMES),
        ),
        timeout=3600,
        runner="fs-careg-program",
        inputs=[d / k for k in rfiles],
    )
    so = done.stdout if isinstance(done.stdout, str) else done.stdout.decode()
    se = done.stderr if isinstance(done.stderr, str) else done.stderr.decode()
    print("renorm status", done.returncode)
    print("renorm stdout", hashlib.sha256(pin_mask(so).encode()).hexdigest())
    print("renorm stderr", hashlib.sha256(se.encode()).hexdigest())
    print("renorm m3z", hashlib.sha256((d / "out.m3z").read_bytes()).hexdigest())
    print("renorm label_intensities",
          hashlib.sha256((d / "out.label_intensities.txt").read_bytes()).hexdigest())  # fmt: skip
    # the two-input renormalization case (relay 71): a short schedule, without and with -align-after;
    # the small case's image as unsigned 16-bit voxels with -B (FS-1486)
    _, r2files = renorm2_case(ws)
    u16 = {k: files[k] for k in ("small.gca", "small.lta")} | {"small16.mgh": small16(files)}
    for name, (args, extra), cfiles in [
        ("short", RENORM2["short"], r2files),
        ("align-short", RENORM2["align-short"], r2files),
        ("small16-blur", (SMALL16["blur"], {}), u16),
        ("small-gsmooth", (SMALL["gsmooth"], {}), files),
        # relay 73: -renorm_map (FreeSurfer's crash without a label above 100; the mapren2 case)
        ("renorm-map", RENORM["map"], rfiles),
        ("mapren-map2", MAPREN["map2"], mapren_case(ws)[1]),
        ("histolib", RENORM["histo"], histolib_case(ws, rfiles)),
        ("renorm-crossnew", RENORM["crossnew"], rfiles),
        # relay 75: -bigventricles (GCAMregisterVentricles; v.mgz written by grow_ventricles)
        ("mapren-bigvent", MAPREN["bigvent"], mapren_case(ws)[1]),
        # relay 77: -align (the linear branch, the morph reinitialised with the array)
        ("renorm-lin-reinit", RENORM["lin-reinit"], rfiles),
        # relay 84: the terms an option weighs, all four, with a node's own lines
        ("small-terms-node", (SMALL["terms-node"], {}), files),
    ]:
        tag = (
            name if name.startswith(("small", "renorm-", "mapren", "histo")) else f"renorm2 {name}"
        )
        d = prepare(root, f"pins-{tag.replace(' ', '-')}-official", cfiles)
        done = oracle_cache.run(
            [exe.name, *args],
            env={**env, **extra},
            cwd=d,
            outputs=[d],
            policy=oracle_cache.Policy(
                threads=1,
                family="freesurfer",
                formats="freesurfer",
                volatile=tuple(t.pattern for t, _ in TIMES),
            ),
            timeout=3600,
            runner="fs-careg-program",
            inputs=[d / k for k in cfiles],
        )
        so = done.stdout if isinstance(done.stdout, str) else done.stdout.decode()
        se = done.stderr if isinstance(done.stderr, str) else done.stderr.decode()
        print(f"{tag} status", done.returncode)
        print(f"{tag} stdout", hashlib.sha256(pin_mask(so).encode()).hexdigest())
        print(f"{tag} stderr", hashlib.sha256(se.encode()).hexdigest())
        m = d / "out.m3z"
        if m.is_file():
            print(f"{tag} m3z", hashlib.sha256(m.read_bytes()).hexdigest())
        v = d / "v.mgz"
        if v.is_file():
            print(f"{tag} v.mgz", hashlib.sha256(v.read_bytes()).hexdigest())
        a = d / "out_array.lta"
        if a.is_file():
            # LTAwrite's second line (the user and the time) masked as the test masks it
            b = re.sub(rb"(?m)^# created by .*$", b"# created by <U>", a.read_bytes())
            print(f"{tag} array", hashlib.sha256(b).hexdigest())
        t = d / "out.label_intensities.txt"
        if t.is_file():
            b = t.read_bytes()
            if "-histo-norm" in args:
                b = histo_defined(ws, b, d / "label_scales.dat")
            print(f"{tag} label_intensities", hashlib.sha256(b).hexdigest())


def renorm_case(ws: Path) -> tuple[str, dict[str, Path]]:
    """The renormalization case's inputs (relay 69), written by the port's ``careg_probe renorm``."""
    case = ws / "oracles" / "inputs" / "fs-careg" / "renorm"
    case.mkdir(parents=True, exist_ok=True)
    subprocess.run([str(EXAMPLE), "renorm", str(case)], check=True)
    # renorm_in.lta (relay 71): the transform shrunk by 0.9 about the volume's middle, so every
    # voxel falls inside the atlas's prior grid
    lta = (case / "renorm.lta").read_text(encoding="utf-8")
    inner = "0.9 0.0 0.0 1.6\n0.0 0.9 0.0 1.6\n0.0 0.0 0.9 1.6\n"
    old = "1.0 0.01 0.0 0.4\n-0.01 1.0 0.02 -0.3\n0.0 -0.02 1.0 0.2\n"
    if old not in lta:
        raise SystemExit("renorm.lta's matrix changed: renorm_in.lta needs a new one")
    (case / "renorm_in.lta").write_text(lta.replace(old, inner), encoding="utf-8")
    # renorm_out.lta (relay 77): the transform grown by 1.3 about the volume's middle, so the
    # voxels within 3 of the volume's faces fall outside the atlas's prior grid: -align's
    # structures stay off the faces (a structure on the last slice makes FreeSurfer's alignment
    # read memory past the volume, FS-53)
    outer = "1.3 0.0 0.0 -4.8\n0.0 1.3 0.0 -4.8\n0.0 0.0 1.3 -4.8\n"
    (case / "renorm_out.lta").write_text(lta.replace(old, outer), encoding="utf-8")
    # out_array.lta (relay 77, for -read_lta): an array of two transforms as LTAwrite writes them
    rows = "1.0 0.0 0.0 0.5\n0.0 1.0 0.0 -0.5\n0.0 0.0 1.0 0.25\n0.0 0.0 0.0 1.0\n"
    (case / "out_array.lta").write_text(
        "# transform file out_array.lta\n# created by probe\n\ntype      = 0 # LINEAR_VOX_TO_VOX\n"
        "nxforms   = 2\n"
        + "mean      = 0.0000 0.0000 0.0000\nsigma     = 10000.000\n1 4 4\n"
        + rows
        + "mean      = 0.0000 0.0000 0.0000\nsigma     = 10000.000\n1 4 4\n"
        + rows,
        encoding="utf-8",
    )
    names = ("renorm.mgh", "renorm.gca", "renorm.lta", "renorm_in.lta", "renorm_out.lta")
    return "renorm", {k: case / k for k in names}


def renorm2_case(ws: Path) -> tuple[str, dict[str, Path]]:
    """The two-input renormalization case's inputs (relay 71), written by ``careg_probe renorm2``."""
    case = ws / "oracles" / "inputs" / "fs-careg" / "renorm2"
    case.mkdir(parents=True, exist_ok=True)
    subprocess.run([str(EXAMPLE), "renorm2", str(case)], check=True)
    names = ("renorm2a.mgh", "renorm2b.mgh", "renorm2.gca", "renorm2.lta")
    return "renorm2", {k: case / k for k in names}


def mapren_case(ws: Path) -> tuple[str, dict[str, Path]]:
    """The -renorm_map case's inputs (relay 73), written by ``careg_probe mapren``, with
    ``init.m3z`` (the port's GCAMinit of the case, for ``-X``)."""
    case = ws / "oracles" / "inputs" / "fs-careg" / "mapren"
    case.mkdir(parents=True, exist_ok=True)
    subprocess.run([str(EXAMPLE), "mapren", str(case)], check=True)
    if not (case / "init.m3z").is_file():
        subprocess.run([str(EXAMPLE), "fix", "1", "mapren.mgh", "-", "mapren.gca", "mapren.lta",
                        "write", "init.m3z"], cwd=case, check=True,
                       capture_output=True)  # fmt: skip
    names = (
        "mapren.mgh",
        "mapren.gca",
        "mapren.lta",
        "init.m3z",
        "mapren2.mgh",
        "mapren2.gca",
        "mapren2.lta",
    )
    return "mapren", {k: case / k for k in names}


def histolib_case(ws: Path, rfiles: dict[str, Path]) -> dict[str, Path]:
    """The renormalization case with a small library of label histograms in its folder
    (``label_scales.dat``, written by ``careg_probe histolib``; relay 73): ``-histo-norm`` reads it
    in place of FreeSurfer's."""
    case = ws / "oracles" / "inputs" / "fs-careg" / "histolib"
    case.mkdir(parents=True, exist_ok=True)
    subprocess.run([str(EXAMPLE), "histolib", str(case)], check=True)
    return {**rfiles, "label_scales.dat": case / "label_scales.dat"}


def small_nogcs(files: dict[str, Path]) -> Path:
    """``nogcs.gca`` beside the small case's atlas: its flags (the header's eighth integer) 0x11,
    ``GCA_NO_GCS`` beside ``GCA_NO_MRF`` (relay 72)."""
    src = files["small.gca"]
    b = bytearray(src.read_bytes())
    assert int.from_bytes(b[40:44], "big") == 1
    b[40:44] = (0x11).to_bytes(4, "big")
    dst = src.parent / "nogcs.gca"
    dst.write_bytes(bytes(b))
    return dst


def grad_case(ws: Path) -> dict[str, Path]:
    """The gradient atlases' inputs (relay 78): the two-input case's files copied to
    ``oracles/inputs/fs-careg/grad/``, its atlas with the flags 0x3, 0x5, 0x9 and 0x7
    (``gradx.gca``, ``grady.gca``, ``gradz.gca``, ``gradxy.gca``), and ``careg_probe gradin``'s
    ``gradf.mgh`` (the first image as float voxels) and ``gx.mgh``, ``gy.mgh``, ``gz.mgh`` (the
    port's derivatives of the smoothed image, the official program's inputs in
    :func:`grad_reference`)."""
    _, r2 = renorm2_case(ws)
    case = ws / "oracles" / "inputs" / "fs-careg" / "grad"
    case.mkdir(parents=True, exist_ok=True)
    for k in ("renorm2a.mgh", "renorm2.lta", "renorm2.gca"):
        shutil.copyfile(r2[k], case / k)
    b = bytearray((case / "renorm2.gca").read_bytes())
    assert int.from_bytes(b[40:44], "big") == 1
    for name, flags in (("gradx", 0x3), ("grady", 0x5), ("gradz", 0x9), ("gradxy", 0x7)):
        b[40:44] = flags.to_bytes(4, "big")
        (case / f"{name}.gca").write_bytes(bytes(b))
    subprocess.run([str(EXAMPLE), "gradin", str(case)], check=True)
    names = ("renorm2a.mgh", "renorm2.lta", "renorm2.gca", "gradx.gca", "grady.gca", "gradz.gca",
             "gradxy.gca", "gradf.mgh", "gx.mgh", "gy.mgh", "gz.mgh")  # fmt: skip
    return {k: case / k for k in names}


def mapren_warp(files: dict[str, Path]) -> dict[str, Path]:
    """``prev.mgz`` and ``prev.mgh`` beside the -renorm_map case (relay 78): the case's short
    registration (``-levels 1 -n 1``) written as a warp field by the port (its file the official
    program's byte for byte, decompressed: checked in relay 78), and the same decompressed under the
    name ``prev.mgh`` (``GCAMread`` reads it by its contents; ``TransformFileNameType`` gives its
    name the type ``REGISTER_DAT``)."""
    d = files["mapren.mgh"].parent
    if not (d / "prev.mgz").is_file():
        subprocess.run([str(PORT), "--n-threads", "1", "--upstream-defects", "fix", "freesurfer",
                        "mri_ca_register", "-levels", "1", "-n", "1", "-T", "mapren.lta",
                        "mapren.mgh", "mapren.gca", "prev.mgz"], cwd=d, check=True,
                       capture_output=True, env={**os.environ, "FS_DISABLE_LANG": "1"})  # fmt: skip
    (d / "prev.mgh").write_bytes(gzip.decompress((d / "prev.mgz").read_bytes()))
    return {"prev.mgz": d / "prev.mgz", "prev.mgh": d / "prev.mgh"}


def warp_reference(ws: Path, root: Path, mfiles: dict[str, Path], threads: int) -> dict:
    """FS-1423's correction against the official program (relay 78): the port's default with the
    warp named ``prev.mgh`` against the official program with the same warp named ``prev.mgz`` (a
    morph's name), for -renorm_map, -cross-sequence-new and -align; every file written compared
    (the warp's own copies apart)."""
    rows = {}
    files = {**mfiles, **mapren_warp(mfiles)}
    for opt in ("-renorm_map", "-cross-sequence-new", "-align"):
        tail = ["-levels", "1", "-n", "1", *M]
        name = opt.lstrip("-")
        d = prepare(root, f"warpref-{name}-official", files)
        off = run_official(ws, d, [opt, "-X", "prev.mgz", *tail], files)
        d = prepare(root, f"warpref-{name}-fix-t{threads}", files)
        port = run_port(d, [opt, "-X", "prev.mgh", *tail], files, "fix", threads)
        same = off["status"] == port["status"] == 0 and off["files"] == port["files"]
        rows[opt] = (
            "identical"
            if same
            else f"status {off['status']}/{port['status']}, files differ: "
            + ", ".join(
                sorted(
                    k
                    for k in set(off["files"]) | set(port["files"])
                    if off["files"].get(k) != port["files"].get(k)
                )
            )
        )
        print(f"warp reference {opt}: {rows[opt]} (notes {','.join(port['notes'])})")
    return rows


def grad_reference(ws: Path, root: Path, gfiles: dict[str, Path], threads: int) -> dict:
    """FS-1419's correction against the official program (relay 78): the port's default on an atlas
    flagged for one gradient (x, y, z) and one input, against the official program on the unflagged
    two-input atlas given the input as float voxels and the port's derivative as its second input
    (each folder names its files alike: ``in.mgh``, ``grad.gca``); the morphs compared byte for
    byte."""
    rows = {}
    for axis in ("x", "y", "z"):
        args = ["-levels", "1", "-n", "1", "-T", "renorm2.lta"]
        ofiles = {"in.mgh": gfiles["gradf.mgh"], "g.mgh": gfiles[f"g{axis}.mgh"],
                  "grad.gca": gfiles["renorm2.gca"], "renorm2.lta": gfiles["renorm2.lta"]}  # fmt: skip
        d = prepare(root, f"gradref-{axis}-official", ofiles)
        off = run_official(ws, d, [*args, "in.mgh", "g.mgh", "grad.gca", "out.m3z"], ofiles)
        pfiles = {"in.mgh": gfiles["renorm2a.mgh"], "grad.gca": gfiles[f"grad{axis}.gca"],
                  "renorm2.lta": gfiles["renorm2.lta"]}  # fmt: skip
        d = prepare(root, f"gradref-{axis}-fix-t{threads}", pfiles)
        port = run_port(d, [*args, "in.mgh", "grad.gca", "out.m3z"], pfiles, "fix", threads)
        same = (off["status"] == port["status"] == 0 and "out.m3z" in off["files"]
                and off["files"]["out.m3z"] == port["files"].get("out.m3z"))  # fmt: skip
        rows[axis] = (
            "identical"
            if same
            else (
                f"status {off['status']}/{port['status']}, out.m3z "
                f"{off['files'].get('out.m3z')}/{port['files'].get('out.m3z')}"
            )
        )
        print(f"grad reference {axis}: {rows[axis]} (notes {','.join(port['notes'])})")
    return rows


def mapren_mid(files: dict[str, Path]) -> Path:
    """``mapren_mid.lta`` beside the -renorm_map case's transform (relay 78): its matrix replaced by
    1.1 times the identity about the volume's middle (16, 16, 16), so -align's structures stay off
    the volume's faces."""
    src = files["mapren.lta"]
    lta = src.read_text(encoding="utf-8")
    old = "1.0 0.01 0.0 0.4\n-0.01 1.0 0.02 -0.3\n0.0 -0.02 1.0 0.2\n"
    if old not in lta:
        raise SystemExit("mapren.lta's matrix changed: mapren_mid.lta needs a new one")
    mid = "1.1 0.0 0.0 -1.6\n0.0 1.1 0.0 -1.6\n0.0 0.0 1.1 -1.6\n"
    dst = src.parent / "mapren_mid.lta"
    dst.write_text(lta.replace(old, mid), encoding="utf-8")
    return dst


def renorm_float(files: dict[str, Path]) -> Path:
    """``renormf.mgh`` beside the renormalization case's image: the same header with the voxel type
    3 (float) and each byte voxel as a big-endian float (relay 78)."""
    src = files["renorm.mgh"]
    b = src.read_bytes()
    head = bytearray(b[:284])
    assert int.from_bytes(head[20:24], "big") == 0
    n = int.from_bytes(b[4:8], "big") * int.from_bytes(b[8:12], "big")
    n *= int.from_bytes(b[12:16], "big") * int.from_bytes(b[16:20], "big")
    head[20:24] = (3).to_bytes(4, "big")
    body = b"".join(struct.pack(">f", float(v)) for v in b[284 : 284 + n])
    dst = src.parent / "renormf.mgh"
    dst.write_bytes(bytes(head) + body + b[284 + n :])
    return dst


def small16(files: dict[str, Path]) -> Path:
    """``small16.mgh`` beside the small case's image: the same header with the voxel type 10
    (unsigned 16-bit) and each byte voxel as a big-endian 16-bit one (relay 71)."""
    src = files["small.mgh"]
    b = src.read_bytes()
    head = bytearray(b[:284])
    head[20:24] = (10).to_bytes(4, "big")
    body = b"".join(v.to_bytes(2, "big") for v in b[284:])
    dst = src.parent / "small16.mgh"
    dst.write_bytes(bytes(head) + body)
    return dst


def histo_defined(ws: Path, text: bytes, local: Path | None = None) -> bytes:
    """A ``-histo-norm`` run's label intensities file without the lines of the labels FreeSurfer
    never gives a scale (FS-1354: memory contents): only labels below the library's label count
    and the library's labels (``local``, the case's own ``label_scales.dat``, else
    ``$FREESURFER_HOME/average/label_scales.dat``) are kept."""
    src = (
        local
        if local is not None and local.is_file()
        else ws / FS_HOME / "average" / "label_scales.dat"
    )
    lib = src.read_text(encoding="utf-8").splitlines()
    rows = [x.split("#")[0].strip() for x in lib[:12]]
    rows = [x for x in rows if x]
    nlabels = int(rows[2].split("=")[1])
    keep = set(range(nlabels)) | {int(t) for t in rows[3].split()}
    lines = text.decode("utf-8", "surrogateescape").splitlines(keepends=True)
    return "".join(x for x in lines if int(x.split()[0]) in keep).encode("utf-8", "surrogateescape")


def written(d: Path, inputs: set[str], histo: bool = False) -> dict[str, str]:
    out = {}
    for p in sorted(d.rglob("*")):
        n = str(p.relative_to(d))
        if n in inputs or p.is_dir():
            continue
        b = p.read_bytes()
        if n.endswith(".lta"):
            # relay 77: LTAwrite's second line names the user and the time
            b = re.sub(rb"(?m)^# created by .*$", b"# created by <U>", b)
        if histo and n.endswith(".label_intensities.txt"):
            ws = workspace()
            b = histo_defined(ws, b, d / "label_scales.dat") if ws else b
        out[n] = hashlib.sha256(b).hexdigest()[:16]
    return out


def prepare(root: Path, name: str, files: dict[str, Path]) -> Path:
    d = root / name
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    for k, src in files.items():
        shutil.copyfile(src, d / k)
    return d


def sets_diag_write(args: list[str]) -> bool:
    """Whether the command line sets FreeSurfer's ``DIAG_WRITE`` flag: ``-W <n>`` (the options'
    first letter compared without case) or ``-write_grad`` (relay 75)."""
    return any(a.lower() in ("-w", "-write_grad") for a in args)


def licence_guard(d: Path, blobs: list[bytes]) -> None:
    """Relay 75, for the runs that set ``DIAG_WRITE`` (``-W``, ``-write_grad``): FreeSurfer's
    licence check prints the licence file's contents only with a diagnostic level above 0
    (``Gdiag_no``, set by ``-V`` or ``DIAG_NO``, never here); ``-W`` sets only the flag
    ``DIAG_WRITE``, which the check never reads (``utils/chklc.cpp``). Every output of such a run is
    scanned anyway before anything keeps or prints it: the SHA-256 of each line against those of the
    licence file's lines, and each licence line of 8 bytes or more as a substring (``.gz`` and
    ``.mgz`` files read decompressed). Any match: the case folder deleted and the probe stopped with
    the counts only. The licence file is read in place; no line of it is printed, copied or kept
    beyond this function."""
    lic = freesurfer_env().get("FS_LICENSE")
    if not lic or not Path(lic).is_file():
        raise SystemExit("licence guard: no licence file to scan for (the run is not kept)")
    lines = [x.strip() for x in Path(lic).read_bytes().splitlines()]
    lines = [x for x in lines if x]
    hashes = {hashlib.sha256(x).digest() for x in lines}
    long_lines = [x for x in lines if len(x) >= 8]

    def hits(b: bytes, hashes: set[bytes], long_lines: list[bytes]) -> int:
        n = sum(1 for x in b.splitlines() if hashlib.sha256(x.strip()).digest() in hashes)
        return n + sum(1 for x in long_lines if x in b)

    found, scanned = 0, 0
    for b in blobs:
        scanned += 1
        found += hits(b, hashes, long_lines)
    for p in sorted(d.rglob("*")):
        if not p.is_file():
            continue
        b = p.read_bytes()
        if p.suffix in (".gz", ".mgz"):
            with contextlib.suppress(OSError, EOFError):
                b = gzip.decompress(b)
        scanned += 1
        found += hits(b, hashes, long_lines)
    del lines, long_lines, hashes
    if found:
        shutil.rmtree(d, ignore_errors=True)
        raise SystemExit(
            f"licence guard: {found} match(es) in {scanned} outputs; the case folder deleted"
        )
    print(f"licence guard: {scanned} outputs scanned, 0 matches")


def run_official(ws: Path, d: Path, args: list[str], files: dict[str, Path],
                 extra: dict[str, str] | None = None, timeout: float = 4 * 3600) -> dict:  # fmt: skip
    exe = ws / FS_HOME / "bin" / "mri_ca_register"
    env = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "OMP_NUM_THREADS": "1", "FS_DISABLE_LANG": "1", "USER": "larmorx", "TZ": "UTC0",
           **freesurfer_env(), **(extra or {})}  # fmt: skip
    if any("DIAG" in k for k in env):
        raise SystemExit("a diagnostic variable would print the licence file")
    if any("diag" in a.lower() for a in args) or watching(args):
        raise SystemExit("a diagnostic option would print the licence file")
    done = oracle_cache.run(
        [exe.name, *args],
        env=env,
        cwd=d,
        outputs=[d],
        policy=oracle_cache.Policy(
            threads=1,
            # FS-1354: -histo-norm writes the scales of labels without a library histogram from
            # memory it never wrote; those lines of the label intensities file differ from run to
            # run (relay 74: three runs of ds000005's call, three files; 106 of 5,308 lines)
            never=(
                "FS-1354: -histo-norm's label intensities hold memory never written"
                if "-histo-norm" in args
                # relay 75: a run with DIAG_WRITE is scanned for the licence file's lines before
                # anything keeps it (licence_guard)
                else "DIAG_WRITE: scanned by the licence guard, never kept"
                if sets_diag_write(args)
                else ""
            ),
            family="freesurfer",
            formats="freesurfer",
            volatile=tuple(t.pattern for t, _ in TIMES),
        ),
        timeout=timeout,
        runner="fs-careg-program",
        inputs=[d / k for k in files],
    )
    rc = done.returncode
    if sets_diag_write(args):
        outs = [x if isinstance(x, bytes) else (x or "").encode("utf-8", "surrogateescape")
                for x in (done.stdout, done.stderr)]  # fmt: skip
        licence_guard(d, outs)
    return {
        "status": "TIMEOUT" if rc is None else rc & 0xFF if rc >= 0 else f"CRASH {-rc}",
        "stdout": mask(done.stdout if isinstance(done.stdout, str) else done.stdout.decode(), d),
        "stderr": mask(done.stderr if isinstance(done.stderr, str) else done.stderr.decode(), d),
        "files": written(d, set(files), "-histo-norm" in args),
    }


def run_port(d: Path, args: list[str], files: dict[str, Path], mode: str, threads: int,
             extra: dict[str, str] | None = None) -> dict:  # fmt: skip
    env = {k: v for k, v in os.environ.items() if k not in ("FSLDIR", "OMP_NUM_THREADS")}
    env.update(freesurfer_env())
    # relay 79: the official run's zone (the port's first local time sets errno as glibc's does:
    # ENOENT for UTC0, which names no zone file), unless the case sets its own
    env["TZ"] = "UTC0"
    env.update(extra or {})
    env["FS_DISABLE_LANG"] = "1"
    cmd = [str(PORT), "--n-threads", str(threads), "--upstream-defects", mode, "freesurfer",
           "mri_ca_register", *args]  # fmt: skip
    p = subprocess.run(cmd, env=env, cwd=d, capture_output=True, timeout=4 * 3600, check=False)
    # the port gives a crash of the original as 128 + its signal
    crash = {139: "CRASH 11", 134: "CRASH 6", 136: "CRASH 8"}
    rc = p.returncode
    # the run's notices (the defects the port noted) after the program's own standard error
    err, notes = [], []
    for line in p.stderr.decode("utf-8", "surrogateescape").split("\n"):
        (notes if line.startswith("larmorx: upstream defect ") else err).append(line)
    return {
        "status": crash.get(rc, rc & 0xFF) if rc >= 0 else f"CRASH {-rc}",
        "stdout": mask(p.stdout.decode("utf-8", "surrogateescape"), d),
        "stderr": mask("\n".join(err), d),
        "files": written(d, set(files), "-histo-norm" in args),
        "notes": sorted({n.split()[3] for n in notes if len(n.split()) > 3}),
    }


def classify(
    name: str, off: dict, port: dict, mode: str, diff: str | None
) -> tuple[str, str | None]:
    """A case's verdict in ``mode`` and the count it adds (``None``: none): "not ported" where the
    port says so; "memory" where the official run depends on memory contents (``MEMORY_CASES``
    always, ``MEMORY_IF_CRASH`` when FreeSurfer aborted, crashed or hung) and the port notes that
    defect; otherwise identical, noted (``fix`` with a defect noted) or the first difference."""
    if diff and "is not ported yet" in port["stderr"]:
        return "not ported", "not_ported" if mode == "reproduce" else None
    count = "memory" if mode == "reproduce" else None
    if (
        diff
        and off["status"] in MEMORY_OUTCOMES
        and MEMORY_IF_CRASH.get(name, "-") in port["notes"]
    ):
        return f"memory ({MEMORY_IF_CRASH[name]}: FreeSurfer {off['status']})", count
    if diff and MEMORY_CASES.get(name, "-") in port["notes"]:
        return f"memory ({MEMORY_CASES[name]})", count
    if diff is None:
        notes = f" (notes {','.join(port['notes'])})" if port["notes"] else ""
        return "identical" + notes, f"{mode}_identical"
    if mode == "fix" and port["notes"]:
        return f"noted: {diff}", "fix_noted"
    return diff, None


def first_difference(a: dict, b: dict) -> str | None:
    if a["status"] != b["status"]:
        return f"status {a['status']} != {b['status']}"
    for k in ("stdout", "stderr"):
        la, lb = a[k].split("\n"), b[k].split("\n")
        for i, (x, y) in enumerate(zip(la, lb, strict=False)):
            if x != y:
                return f"{k} line {i + 1}: {x!r} != {y!r}"
        if len(la) != len(lb):
            return f"{k} lines {len(la)} != {len(lb)}"
    if a["files"] != b["files"]:
        return f"files {a['files']} != {b['files']}"
    return None


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--cases", choices=("small", "heads"), default="small")
    ap.add_argument("--only", help="comma-separated case names (small cases)")
    ap.add_argument("--runs", help="comma-separated run name prefixes (heads)")
    ap.add_argument("--args", default="-nobigventricles -levels 1 -n 1",
                    help="the heads' options before -T/-mask (default: a short registration)")  # fmt: skip
    ap.add_argument("--threads", type=int, default=1)
    ap.add_argument("--json", type=Path)
    ap.add_argument("--pins", action="store_true", help="print the official test's pins and stop")
    a = ap.parse_args(argv)
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace")
    if a.pins:
        pins(ws)
        return 0
    root = ws / "oracles" / "inputs" / "fs-careg-program"
    cases: list[tuple[str, list[str], dict[str, Path], dict[str, str]]] = []
    if a.cases == "small":
        _, files = small_case(ws, EXAMPLE)
        # a morph to invert (-invert-and-save): GCAMinit's, written by the port's probe (bit for bit
        # the official one: tests/careg_official.rs)
        init = files["small.mgh"].parent / "init.m3z"
        if not init.is_file():
            subprocess.run([str(EXAMPLE), "fix", "1", "small.mgh", "-", "small.gca", "small.lta",
                            "write", "init.m3z"], cwd=init.parent, check=True,
                           capture_output=True)  # fmt: skip
        files = {**files, "init.m3z": init}
        # -renorm's files (relay 71): label and intensity per line; the second with a bad line
        for name, text in (("labels.txt", "2 110\n3 70\n4 25\n41 104\n0 3\n"),
                           ("labels_bad.txt", "2 110\nthree 70\n41 104\n"),
                           ("ri1.txt", "2 Left_Cerebral_White_Matter 1.04 0.0 107\n"
                                       "# a comment\n3 Left_Cerebral_Cortex 0.95 2.5 70\n"
                                       "41 Right_Cerebral_White_Matter 1.02 -1.0 105\n"),
                           ("ri2.txt", "2 X 0.98 1.0 100\n4 Left-Lateral-Ventricle 1.1 0 20\n"),
                           ("ri_bad.txt", "2 X 1.04 0.5 107\n3 X 0.95\n41 X 1.1 2 9\n"),
                           *TWM_FILES.items()):  # fmt: skip
            f = init.parent / name
            f.write_text(text, encoding="utf-8")
            files[name] = f
        only = set(a.only.split(",")) if a.only else None
        for name, args in SMALL.items():
            if only is None or name in only:
                cases.append((f"small-{name}", args, files, {}))
        _, rfiles = renorm_case(ws)
        for name, (args, extra) in RENORM.items():
            if only is None or f"renorm-{name}" in only:
                # -read_lta reads the array out_array.lta (relay 77)
                rf = rfiles
                if "-read_lta" in args:
                    rf = {**rfiles, "out_array.lta": rfiles["renorm.mgh"].parent / "out_array.lta"}
                if "renormf.mgh" in args:
                    rf = {**rfiles, "renormf.mgh": renorm_float(rfiles)}
                cases.append((f"renorm-{name}", args, rf, extra))
        u16 = {k: files[k] for k in ("small.gca", "small.lta")} | {"small16.mgh": small16(files)}
        for name, args in SMALL16.items():
            if only is None or f"small16-{name}" in only:
                cases.append((f"small16-{name}", args, u16, {}))
        nogcs = {k: files[k] for k in ("small.mgh", "small.lta")} | {
            "nogcs.gca": small_nogcs(files)
        }
        for name, args in NOGCS.items():
            if only is None or f"nogcs-{name}" in only:
                cases.append((f"nogcs-{name}", args, nogcs, {}))
        _, r2files = renorm2_case(ws)
        for name, (args, extra) in RENORM2.items():
            if only is None or f"renorm2-{name}" in only:
                cases.append((f"renorm2-{name}", args, r2files, extra))
        hfiles = histolib_case(ws, rfiles)
        for name in ("histo", "histo-exit"):
            if only is None or f"histolib-{name}" in only:
                args, extra = RENORM[name]
                cases.append((f"histolib-{name}", args, hfiles, extra))
        _, mfiles = mapren_case(ws)
        for name, (args, extra) in MAPREN.items():
            if only is None or f"mapren-{name}" in only:
                # mapren_mid.lta (relay 78) only where a case reads it: the others' keys unchanged
                mf = mfiles
                if "mapren_mid.lta" in args:
                    mf = {**mfiles, "mapren_mid.lta": mapren_mid(mfiles)}
                if "prev.mgh" in args:
                    mf = {**mfiles, **mapren_warp(mfiles)}
                cases.append((f"mapren-{name}", args, mf, extra))
        gfiles = grad_case(ws)
        for name, args in GRAD.items():
            if only is None or f"grad-{name}" in only:
                cases.append((f"grad-{name}", args, gfiles, {}))
    else:
        for run, files in careg_runs(ws, a.runs.split(",") if a.runs else None):
            f = {k: v for k, v in files.items() if k != "talairach.m3z"}
            args = [*a.args.split(), "-T", "talairach.lta", "-mask", "brainmask.mgz", "norm.mgz",
                    str(ws / FS_HOME / GCA), "out.m3z"]  # fmt: skip
            cases.append((run, args, f, {}))
    results = []
    counts = {"cases": 0, "official_ok": 0, "reproduce_identical": 0, "fix_identical": 0,
              "not_ported": 0, "fix_noted": 0, "memory": 0}  # fmt: skip
    for name, args, files, extra in cases:
        if watching(args) or sets_diag_write(args):
            # (compared by relays 68 to 84; no official program is started with a debugging or diagnostic
            # option since 2026-12-24, the licence file might be printed: tests/careg_program*.rs keep
            # what larmorx gave then)
            counts["not_run_again"] = counts.get("not_run_again", 0) + 1
            continue
        counts["cases"] += 1
        d = prepare(root, f"{name}-official", files)
        off = run_official(ws, d, args, files, extra,
                           HANG_LIMIT if name in MEMORY_IF_CRASH else 4 * 3600)  # fmt: skip
        counts["official_ok"] += 1
        row = {"case": name, "args": args, "official": off["status"]}
        for mode in ("reproduce", "fix"):
            d = prepare(root, f"{name}-{mode}-t{a.threads}", files)
            port = run_port(d, args, files, mode, a.threads, extra)
            diff = first_difference(off, port)
            row[mode], count = classify(name, off, port, mode, diff)
            if count is not None:
                counts[count] += 1
            if row[mode] == diff:
                print(f"DIFF {name} {mode}: {diff}")
        results.append(row)
        print(f"case {name}: official {off['status']}, reproduce {row['reproduce']}, "
              f"fix {row['fix']}")  # fmt: skip
    summary = {"cases": a.cases, "threads": a.threads, **counts}
    if a.cases == "small" and (a.only is None or "grad-reference" in a.only.split(",")):
        # relay 78: FS-1419's correction against the official program on equivalent inputs
        refs = grad_reference(ws, root, grad_case(ws), a.threads)
        summary["grad_reference"] = len(refs)
        summary["grad_reference_identical"] = sum(v == "identical" for v in refs.values())
    if a.cases == "small" and (a.only is None or "warp-reference" in a.only.split(",")):
        # relay 78: FS-1423's correction against the official program on the same warp
        _, mfiles = mapren_case(ws)
        refs = warp_reference(ws, root, mfiles, a.threads)
        summary["warp_reference"] = len(refs)
        summary["warp_reference_identical"] = sum(v == "identical" for v in refs.values())
    if a.json:
        a.json.write_text(json.dumps({"summary": summary, "cases": results}, indent=1) + "\n")
    print(json.dumps(summary))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
