# SPDX-License-Identifier: Apache-2.0
"""What the completeness table of FreeSurfer's programs is told by hand: the programs' order, the calls no probe had
made (their inputs, their words), and the few values that cannot work in FreeSurfer at all, each with its line.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it quotes lines of FreeSurfer's source).
"""

from __future__ import annotations

import dataclasses
import re
from pathlib import Path

from freesurfer_inputs import (  # noqa: F401  (make: the calls' inputs)
    SURFACES,
    WRITTEN,
    make,
    sample_names,
)

#: Programs a call of which takes FreeSurfer many minutes on a whole head: no new call is made there.
LONG = frozenset(
    ("mri_ca_register", "mri_ca_label", "mri_em_register", "mris_sphere", "mris_register", "mris_fix_topology",
     "mris_topo_fixer", "mris_place_surface", "mris_expand", "mris_ca_label", "mris_remesh",
     "bbregister", "fslregister", "mni152reg"),
)  # fmt: skip

#: Every replica, in recon-all's order (the scripts' helpers and what fMRIPrep and sMRIPrep call last).
ORDER = [
    "recon-all",
    "rca-config",
    "rca-config2csh",
    "fsr-getxopts",
    "fsr-checkxopts",
    "UpdateNeeded",
    "fs-check-version",
    "fs-check-os",
    "getfullpath",
    "fs_temp_file",
    "fs_temp_dir",
    "csvprint",
    "fscalc",
    "mri_convert",
    "mri_info",
    "mri_concat",
    "mri_robust_template",
    "mri_add_xform_to_header",
    "mri_nu_correct.mni",
    "AntsN4BiasFieldCorrectionFs",
    "AntsDenoiseImageFs",
    "mri_make_uchar",
    "mri_binarize",
    "avi2talxfm",
    "lta_convert",
    "talairach_afd",
    "extract_talairach_avi_QA.awk",
    "mri_normalize",
    "mri_em_register",
    "mri_watershed",
    "mri_ca_normalize",
    "mri_ca_register",
    "mri_ca_label",
    "mri_cc",
    "seg2cc",
    "mri_mask",
    "mri_segment",
    "mri_edit_wm_with_aseg",
    "mri_pretess",
    "mri_fill",
    "mri_tessellate",
    "mris_extract_main_component",
    "mris_smooth",
    "mris_inflate",
    "mris_sphere",
    "mris_fix_topology",
    "mris_topo_fixer",
    "mris_euler_number",
    "mris_remesh",
    "mris_remove_intersection",
    "mris_defects_pointset",
    "defect2seg",
    "mris_autodet_gwstats",
    "mris_place_surface",
    "mris_curvature",
    "mris_curvature_stats",
    "mris_register",
    "mris_jacobian",
    "mrisp_paint",
    "mris_ca_label",
    "mris_volmask",
    "mri_label2label",
    "label-cortex",
    "mri_mergelabels",
    "mris_label2annot",
    "mri_cor2label",
    "mris_anatomical_stats",
    "mri_relabel_hypointensities",
    "mri_surf2volseg",
    "mri_brainvol_stats",
    "mri_segstats",
    "mri_seg_diff",
    "mergeseg",
    "vertexvol",
    "pctsurfcon",
    "mris_calc",
    "mris_convert",
    "rca-surfreg",
    "mri_vol2surf",
    "mri_surf2surf",
    "mri_vol2vol",
    "mri_label2vol",
    "mri_volsynth",
    "mri_matrix_multiply",
    "mri_robust_register",
    "mri_coreg",
    "mri_segreg",
    "bbregister",
    "fslregister",
    "mni152reg",
    "mri_fwhm",
    "mris_expand",
    "rca-base-init",
    "rca-long-tp-init",
    "longmc",
    "mri_add_new_tp",
    "mri_diff",
    "mri_concatenate_lta",
    "mri_map_cpdat",
    "mri_fuse_segmentations",
    "mri_compile_edits",
    "make_upright",
    "fname2stem",
]

#: The file of a program's parser, where its name does not say it.
SOURCES: dict[str, str] = {}

#: How an official program that is no executable of its own is started.
COMMANDS = {"extract_talairach_avi_QA.awk": ("awk", "-f", "@FS@/bin/extract_talairach_avi_QA.awk")}

#: Never given to an official program: diagnostic settings.
REFUSED = (
    "--diag",
    "--diag-debug",
    "-diag",
    "--diag_vertex",
    "--gdiag",
    "--gdiag_no",
    "--gdiagno",
    "-diagno",
    "--diag-show",
    "--diag-verbose",
)


@dataclasses.dataclass(frozen=True)
class Hand:
    """One call: the kind of inputs, its words; ``prints``: it prints and stops, whatever its status; ``memory``: it prints
    what its memory held (only the status is compared)."""

    inputs: str
    words: tuple[str, ...]
    env: tuple[tuple[str, str], ...] = ()
    prints: bool = False
    memory: bool = False
    note: str = ""
    seconds: float = 0


def H(inputs: str, *lines: str, **more) -> tuple[Hand, ...]:
    """Calls written as lines of words."""
    return tuple(Hand(inputs, tuple(ln.split()), **more) for ln in lines)


#: FreeSurfer's atlas.
RB_ALL = "@FS@/average/RB_all_2020-01-02.gca"

#: A short registration.
BBR = "--init-reg reg.dat --s a --mov func.mgh --t2 --reg o.dat --tol 1e-3 --tol1d 1e-2 --nmax 2 --nsub 5"

#: The user's own FSL, which some of FreeSurfer's scripts start (`bet`, the MNI152 brains).
FSL = str(Path.home() / "fsl")
WITH_FSL = (
    ("FSLDIR", FSL),
    ("PATH", f"@FS@/bin:{FSL}/bin:/usr/bin:/bin"),
    ("FSLOUTPUTTYPE", "NIFTI"),
)

CALLS: dict[str, tuple[Hand, ...]] = {
    "mri_map_cpdat": H("points", "--slf list.txt --out o.dat", "--tomni305 s --in s.dat --out o.dat", "--frommni305 s --in s.dat --out o.dat"),
    "fslregister": H("fslregister", "--s a --mov func.mgz --reg out.dat --no-trans --maxangle 0 --betref", env=WITH_FSL),
    "avi2talxfm": H("volumes", "in.mgz like.mgz vox2vox.txt out.xfm"),
    "extract_talairach_avi_QA.awk": H("volumes", "avi.txt"),
    "fs_temp_dir": H("nothing", "--base .", "-b .", "--scratch") + H("nothing", "", env=(("FS_TMPDIR", "."),)),
    "fs_temp_file": H("nothing", "--base . --suffix .mgz", "-b . -s .mgz")
    + H("nothing", "--scratch", env=(("FS_TMPDIR", "."),)),
    "csvprint": H("volumes", "--csv t.csv --field v w", "--csv t.csv --f v --l a", "--csv t.csv --f v --label a"),
    "fscalc": H("volumes", "in.mgz add b.mgz -odt float --o o.mgz", "in.mgz add b.mgz -float --o o.mgz",
                "in.mgz add b.mgz --o o.mgz --no-log", "in.mgz add b.mgz --o o.mgz --tmp tmp",
                "in.mgz add b.mgz --o o.mgz --tmp tmp --cleanup"),
    "fs-check-os": H("nothing", "--get", "--check"),
    "fs-check-version": H("nothing", "--o o.txt"),
    "mergeseg": H("volumes", "--src u8.mgz --merge mask.mgz --o o.mgz --no-log", "--src u8.mgz --merge mask.mgz --o o.mgz --tmp tmp",
                  "--src u8.mgz --merge mask.mgz --o o.mgz --tmp tmp --cleanup"),
    "defect2seg": H("golden:defect2seg", "--sd sd --s subj --no-log", "--sd sd --s subj --cortex"),
    "seg2cc": tuple(
        Hand("head", ("--s", "s", *x.split()), env=(("SUBJECTS_DIR", "@DIR@"),))
        for x in ("--n norm --ctab @FS@/FreeSurferColorLUT.txt --threads 2 --nolog --nocleanup", "--cc a.mgz --nocc aseg.auto_noCCseg "
                  "--no-log --no-force-update --tmp tmp --cleanup", "--log my.log --force-update --tmpdir tmp", "--expert @DIR@/xopts.txt",
                  "--nolog -lh", "--nolog -lh-only", "--nolog --lh-only", "--nolog -rh", "--nolog -rh-only", "--nolog --rh-only")
    ),
    "label-cortex": H("gifti-subject", "--s subj --gii", env=(("FREESURFER", "@FS@"),)),
    "mri_binarize": H("golden:mris_anatomical_stats", "--dilate-vertex 0 subj/surf/lh.white 3 o.mgz",
                      "--dilate-vertex-sum 0 subj/surf/lh.white area 20 o.mgz"),
    "mri_segstats": H("annotations", "--annot subj lh aparc.a2005s --sum out.stats"),
    "mris_place_surface": H("preaparc", "--white --s subj lh white.preaparc out --outvol-only x.mgh"),
    "mri_vol2vol": H("volumes", "--mov in.mgz --targ like.mgz --fsl x.txt --o o.mgz", "--mov in.mgz --targ like.mgz --fslreg x.txt --o o.mgz",
                     env=(("FSLOUTPUTTYPE", "NIFTI"),)),
    "mri_normalize": (
        *H("normalize", *(f"-seed 1234 {x} ./pts.label in.mgz out.mgz" for x in ("-label", "-lonly", "-label_only", "-labelonly"))),
        *H("head", f"-seed 1234 -ATLAS {RB_ALL} s/mri/transforms/talairach.lta 5 s/mri/nu.mgz out.mgz", seconds=1500),
    ),
    "mri_nu_correct.mni": H("volumes", *(f"--i u8.mgz --o o.mgz --n 1 {x}" for x in (
        "--ants-n3 --no-ants-n3 --ants-n4", "--ants-n4 --ants4-threads-nondetermistic 1", "--n 0 --mask mask.mgz --mask-dilate 1",
        "--n 0 --ants-n4 --no-ants-n4"))),
    "pctsurfcon": H("plain-subject", "--mov bold.mgh --reg reg.dat --b out --nolog"),
    "bbregister": (
        *H("golden:bbregister", f"{BBR} --fsvol orig", f"{BBR} --tolf 0.01", f"{BBR} --fsl-dof 9"),
        *H("golden:bbregister", f"{BBR} --fslmat o.mat", env=(("FSLOUTPUTTYPE", "NIFTI"),)),
        *H("golden:bbregister", f"{BBR} --rand-init 1", memory=True, note="drawn from the clock: the status compared"),
        *H("feat", f"{BBR} --feat run.feat".replace("--mov func.mgh ", ""), env=WITH_FSL),
    ),
    "mri_convert": H("volumes", "-i in.mgz -o out.mgz", "--input_volume in.mgz --output_volume out.mgz"),
}  # fmt: skip

#: Defects where FreeSurfer reads past a volume's voxels or a surface's vertices.
OUTSIDE = {"FS-53", "FS-1258"}

#: What FreeSurfer itself says it does not do, which larmorx repeats: no sign that larmorx lacks something.
ITS_OWN = ("hips is not supported",)

#: Defects whose result holds what FreeSurfer's memory held, where larmorx says so: the rest is compared.
MEMORY_DEFECTS = {
    "FS-722": "the image's header, which holds an address and a file number of the program"
}

#: A script's options for tcsh's own trace (`set echo`): FreeSurfer writes every line of the script it reads to standard error. That is no
#: result of the script; larmorx says so and names each program it starts (the orchestrator's decision, 2026-12-24). Standard error is not compared.
TRACE = frozenset(("-echo", "-verbose"))
TRACED = "tcsh's echo of the script's own lines on standard error is no result of it: larmorx names each program it starts there; the rest the same"

#: Why a row is still open, where the last call's own words do not say it.
OPEN: dict[str, dict[str, str]] = {
    "mri_convert": dict.fromkeys(
        ("-createBIDS", "--createBIDS", "-dcm2niix-createBIDS", "--dcm2niix-createBIDS"),
        "it starts dcm2niix on DICOM files (dcm2niix's port is under way)",
    ),
    "mri_robust_template": {"--test": "a test mode of its authors: it writes many files of its own names"},
    "recon-all": {
        "-sbatch": "it submits the run to a cluster with `sbatch`",
        "-grp": "it needs a group of the user's own",
    },
}  # fmt: skip

#: Calls FreeSurfer ends with another status than 0 though it took the option: what both did.
SAME_ANYWAY: dict[str, dict[str, str]] = {
    "recon-all": {
        "-nocurvHK": "it undoes -curvHK: every variable the same, then nothing is left to do, status 1"
    }
}

#: Values that cannot work: program -> name (or "name value") -> why (what a user sees, and the defect's number: the pages are open to the clean rooms).
GE = "FreeSurfer crashes on every GE Genesis and GE Signa LX series (FS-680); by default larmorx reads them"
DEAD: dict[str, dict[str, str]] = {
    "mri_convert": {
        **dict.fromkeys(("-it ge", "-it genesis", "-it gelx", "-it lx"), GE),
        **dict.fromkeys(("-roi", "--roi"), "an ROI is read from GE Genesis files only, which FreeSurfer cannot read (FS-680)"),
        **dict.fromkeys(("-it pgm", "-it ppm", "-it pbm"), "FreeSurfer has no reader of it"),
    },
    "seg2cc": {"--expert": "it always stops with `XOptsFiles: Undefined variable.`"},
    **{
        p: {n: "given without `-amask`, always a crash (FS-616)"}
        for p, n in (("mri_ca_normalize", "-t2mask"), ("mri_ca_register", "-T2MASK"))
    },
    "mri_em_register": {
        "-t2mask": "given without `-amask`, always a crash (FS-616)",
        "-samples": "always a crash (FS-1387)",
    },
    "mrisp_paint": {
        "-NFRAMES": "it prints `NOT IMPLEMENTED YET` and ends with status 1",
        "-COORDS pial": "always refused: `unsupported which_vertices`",
    },
    "mris_register": {"-vector": "it prints a list and ends with status 1"},
    "mri_vol2surf": {"--surf inflated": "refused by design: `--inflated` is the option for it"},
    "recon-all": {"-make": "it says that it is no longer supported and ends with status 1",
                  "-xopts-clean": "always refused (FS-1811); by default larmorx removes the file"} | dict.fromkeys(
        ("-hippo-subfields", "-hippocampal-subfields-T1", "-hippocampal-subfields-T1T2", "-hippocampal-subfields-T2"),
        "it says that the subfields are scripts of their own now and ends with status 1",
    ),
}  # fmt: skip

#: An option the calls that get one more option must hold (without it the program does not come to the options' work).
BASES: dict[str, str] = {}

#: Programs that read their options after the other words.
OPTIONS_LAST: frozenset[str] = frozenset()

#: What an option takes, where its kind of value does not say enough: program -> name -> the values to try, one string each.
#: ``@vol@``, ``@gca@``, ``@lta@``, ``@surf@``: a file of the call it is put into; ``+name``: a text of :data:`TEXTS`.
VALUES: dict[str, dict[str, tuple[str, ...]]] = {
    "mri_concat": {"--rusage": ("ru.dat",)},
    "mri_normalize": {
        "-ATLAS": ("@gca@ @lta@ 1",), "-label": ("+pts.label",), "-lonly": ("+pts.label",),
        "-label_only": ("+pts.label",), "-labelonly": ("+pts.label",),
    },
    "mri_em_register": {"-t2mask": ("@vol@ 10",), "-rusage": ("ru.dat",), "-samples": ("samples.mgz",)},
    "mri_ca_normalize": {"-t2mask": ("@vol@ 10",), "-flash": ("+parms.txt",)},
    "mri_ca_register": {
        "-level": ("@lta@ @lta@",), "-samples": ("samples.mgz",), "-tl": ("@gca@",), "-rusage": ("ru.dat",), "-t2mask": ("@vol@ 10",),
        "-amask": ("@vol@ @vol@ 10",), "-example": ("@vol@ @vol@",), "-fsamples": ("samples.mgz",),
        "-isamples": ("samples.mgz",), "-nsamples": ("samples.mgz",), "-flash_parms": ("+parms.txt",),
        "-write_mean": ("mean.mgz",), "-norm": ("norm.mgz",), "-f": ("+pts.label",),
    },
    "mri_ca_label": {"-tl": ("@gca@",), "-l": ("@vol@ @lta@",), "-flash_params": ("",)},
    "mri_cc": {"-norm": ("norm.mgz",)},
    "mris_fix_topology": {
        "-wm": ("wm",), "-rusage": ("ru.dat",), "-defect": ("defects",), "-brain": ("brain",), "-surf": ("surf",),
    },
    "mris_expand": {"-wd": ("wd.mgz",)},
    "mri_convert": {
        "--nspmzeropad": ("3",), "--out_nspmzeropad": ("3",), "-it otl": ("base=.otl otl",), "-it outline": ("base=.otl outline",),
    },
    "mri_fill": {"-auto-man nofile": ("@vol@ @vol@ nofile",)},
    "mri_coreg": {"--rms nofile": ("50 nofile @lta@ @lta@",)},
    "mri_robust_template": {"--test": ("30 @vol@", "0 @vol@")},
    "mri_binarize": {"--dilate-vertex-sum": ("0 @surf@ area 20 o.mgz",), "--dilate-vertex": ("0 @surf@ 3 o.mgz",)},
    "mris_place_surface": {"--s white": ("base=--s orig=>white",), "--s white.preaparc": ("base=--s orig=>white.preaparc",), "--outvol": ("outvol.mgz",), "--segvolname": ("aseg.presurf.mgz",), "--involname": ("brain.mgz",)},
    "mris_register": {"-surf0": ("inflated",), "-surf1": ("smoothwm",), "-curv1": ("sulc",)},
    "mris_ca_label": {"-ml-annot": ("lh.curvature.buckner40.filled.desikan_killiany.2010-03-25.gcs 7 ml.annot",)},
    "mri_label2label": {
        "--sd": (".",), "--trgsurface": ("white",), "--trgsurf": ("white",), "--surfreg": ("sphere.reg",),
        "--srcsurfreg": ("sphere.reg",), "--trgsurfreg": ("sphere.reg",), "--srcmasksign": ("abs", "pos"),
        "--srcsurfreg-file": ("sd/src/surf/lh.sphere.reg",), "--trgsurfreg-file": ("sd/trg/surf/lh.sphere.reg",),
    },
    "label-cortex": {"--thresh": ("0.5", "2")},
    "mris_label2annot": {"--sd": (".",)},
    "mri_segstats": {"--sum-in": ("+in.stats",)},
    "mris_anatomical_stats": {"-c": ("base=parts.annot out.ctab",)},
    "pctsurfcon": {
        "--fsvol": ("rawavg", "norm", "orig"), "--b": ("out",), "--gm-proj-frac": ("0.5",), "--wm-proj-abs": ("1",),
    },
    "mri_vol2surf": {
        "--sd": (".",), "--default_type": ("mgh",), "--src_type": ("mgh",), "--srcvol_type": ("mgh",), "--srcfmt": ("mgh",),
        "--trghits": ("hits.mgh",),
    },
    "mri_vol2vol": {"--no-resample-scale": ("1", "0")},
}  # fmt: skip

#: The small text files a value may name.
TEXTS = {
    "in.stats": "# TableCol  1 ColHeader Index\n# NRows 2\n# NTableCols 10\n# ColHeaders  Index SegId NVoxels Volume_mm3 StructName "
    "normMean normStdDev normMin normMax normRange\n  1   2  100  100.0  Left-White 10.0 2.0 5.0 15.0 10.0\n"
    "  2   3  200  210.5  Left-Cortex 20.0 3.0 8.0 35.0 27.0\n",
    "pts.label": "#!ascii label  , from subject \n3\n-1  0.000  0.000  0.000 0.0\n-1  1.000  2.000  0.000 0.0\n-1  -2.000  1.000  3.000 0.0\n",
    "parms.txt": "2 750 0.75\n3 1200 0.9\n4 3000 1.0\n",
}

#: What is tried for a number.
NUMBERS = {"int": ("1", "2"), "float": ("0.5", "2")}


def values(program: str, name: str, takes: tuple[str, ...], word: str) -> list[tuple[str, ...]]:
    """The values tried after an option put into a call."""
    given = VALUES.get(program, {}).get(name)
    if given is None:
        given = next(
            (v for n, v in VALUES.get(program, {}).items() if n.lower() == name.lower()), None
        )
    if name == "-it" and f"{name} {word}" not in VALUES.get(program, {}):
        return []
    if word:
        given = VALUES.get(program, {}).get(f"{name} {word}")
        return [tuple(v.split()) for v in given] if given else [(word,)]
    if given is not None:
        return [tuple(v.split()) for v in given]
    if not takes:
        return [()]
    if "word" in takes:
        return []
    return [tuple(NUMBERS[t][k] for t in takes) for k in (0, 1)]


DEAD["mris_convert"] = dict.fromkeys(
    ("lh.out.mgh", "lh.out.mgz"),
    "FreeSurfer writes a surface as a volume but reads no volume as a surface",
)

DEAD["mris_ca_label"] = {
    "-ml-annot": "always a failed assertion (FS-1681); by default larmorx writes the annotation"
}

SAME_ANYWAY["mri_segstats"] = {"--sum-in": "it prints the table it read and ends with status 1"}
DEAD["fslregister"] = {
    "--betfunc": "it starts `betfunc`, a program FSL 6 does not have: both stop with `ERROR: bet mov`"
}
OPEN["mri_convert"] |= dict.fromkeys(
    ("-ot gelx", "-ot lx"), "FreeSurfer refuses it, and larmorx does with another message"
)

INTRO = [
    "Every program of FreeSurfer 8.2.0 that larmorx replicates, and what is still missing of it. Made by",
    "`validation/investigations/completeness/freesurfer.py` from the programs' own parsers and from runs of both programs; not",
    "edited by hand. A row is an option, an alias, a value or a file format; it counts as shown only when FreeSurfer accepted",
    "a call with it and larmorx gave the same exit status, the same files and the same text (`--upstream-defects reproduce`).",
    "A program's name leads to its rows. What is not looked at here: pairs of options, and what a program does with damaged",
    "inputs (the programs' own validation records and the random testing hold those).",
]
INTRO_OPTIONS = [
    "The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is",
    "the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not",
    "edited by hand.",
]
#: What a program's rows show, where it is something else than a whole run.
PROGRAM_NOTES = {
    "recon-all": "A row here says that both scripts read the option alike: after it, every variable and the environment are the "
    "same, and so are the messages. What recon-all then runs is compared whole in its own probe (`validation/probes/fs-recon-all/`: "
    "its runs, steps and calls) and on the recorded heads.",
}


def more_items(program: str, source: Path) -> list[tuple]:
    """Rows beyond the parser's options: (section, item, where, names, value, aliases, fold)."""
    if program == "mri_convert":
        return list(_volume_formats(source.parents[1] / "utils/mri_identify.cpp"))
    if program == "mris_convert":
        return [
            (section, f"`{name}`", "utils/mrisurf_io.cpp:2542", (name,))
            for section, at in (("surfaces written", "./"), ("surfaces read", ""))
            for name in (f"{at}{n}" for n in SURFACES.values())
        ]
    if program == "mris_calc":
        text = source.read_text(encoding="utf-8", errors="replace")
        return [
            (
                "operations",
                f"`{m[1]}`",
                f"mris_calc.cpp:{text.count(chr(10), 0, m.start()) + 1}",
                (m[1],),
            )
            for m in re.finditer(r'!strcmp\(apch_operation,\s*"(\w+)"\)', text)
        ]
    return []


#: A file of each kind in the inputs ``formats``, for the reading rows.
READ = {
    **{k: v for k, v in WRITTEN.items()},
    "analyze4d": "a4.img", "nrrd": "in.nrrd", "brik": "in+orig.BRIK", "afni": "in+orig.BRIK", "tif": "in.tif",
    "tiff": "in.tiff", "curv": "lh.curv", "pgm": "in.pgm", "ppm": "in.ppm", "sdt": "in.sdt", "varian": "in.sdt",
    # (a JPEG is a colour image to FreeSurfer, a type its .mgz writer refuses)
    "mat": "in.mat", "svs": "in.svs", "jpg": "-odt float in.jpg", "jpeg": "-odt float in.jpeg",
}  # fmt: skip


#: The readers' cases a format's file is taken from: (reader, the end of the name).
SAMPLES = {
    "ge": (("grd", ""), ("gfd", "")), "genesis": (("grd", ""), ("gfd", "")), "gelx": (("grd", ""), ("gfd", "")),
    "lx": (("grd", ""), ("gfd", "")), "signa": (("srd", ""),), "ximg": (("srd", ""),), "siemens": (("imd", ""),),
    "ima": (("imd", ""),), "sdt": (("xrd", ".sdt"),), "varian": (("xrd", ".sdt"),), "gdf": (("xrd", ".gdf"),),
    "rgb": (("ixd", "rgb"), ("ixd", "RGB")), "tif": (("ixd", "tif"),),
    "tiff": (("ixd", "tiff"),), "pbm": (("ixd", "pbm"),),
    "pgm": (("ixd", "PGM"),), "annot": (("and", ""),), "gca": (("gcd", ""),), "m3z": (("m3d", ""),), "m3d": (("m3d", ""),),
    "ae": (("aed", ""),), "sae": (("aed", ""),), "csae": (("aed", ""),), "curv": (("cud", ""),), "nrrd": (("nnd", ""),),
    "afni": (("afd", ""),), "brik": (("afd", ""),), "analyze": (("ard", ""),), "analyze4d": (("ard", ""),),
    "npy": (("npy", ""),), "bruker": (("bkr", ""), ("bmr", "")),
    "cor": (("vrd", ""),), "bshort": (("vrd", "bshort"),), "bfloat": (("vrd", "bfloat"),),
}  # fmt: skip


def _volume_formats(names: Path):
    """The formats ``string_to_type`` knows, written and read."""
    text = names.read_text(encoding="utf-8", errors="replace")
    body = text[text.index("int string_to_type(") : text.index("/* end string_to_type() */")]
    first = text.count("\n", 0, text.index("int string_to_type(")) + 1
    found = [
        (m[1], first + body.count("\n", 0, m.start()))
        for m in re.finditer(r'strcmp\(ls, "(\w+)"\)', body)
    ]
    for section, option in (("formats written", "-ot"), ("formats read", "-it")):
        for name, line in found:
            yield (
                section,
                f"`{option} {name}`",
                f"mri_identify.cpp:{line}",
                (option,),
                name,
                (),
                False,
            )


def of_item(section: str, value: str) -> tuple[Hand, ...]:
    """The calls a row of :func:`more_items` needs."""
    if section == "surfaces written":
        return tuple(Hand("surfaces", ("subj/surf/lh.white", f"./{n}")) for n in SURFACES.values())
    if section == "surfaces read":
        return tuple(Hand("surfaces", (n, "./lh.back.asc")) for n in SURFACES.values())
    if section == "formats written":
        source, out = WRITE.get(value, ("in.mgz", f"out.{value}"))
        return H("volumes", f"-ot {value} {source} {out}")
    if section == "formats read":
        got = H("formats", f"-it {value} {READ[value]} back.mgz") if value in READ else ()
        for tag, end in SAMPLES.get(value, ()):
            for k, name in enumerate(sample_names(tag)):
                if name.endswith(end):
                    got += H(f"sample:{tag}:{k}", f"-it {value} {name} back.mgz")
        # no reader of that name: any file shows it
        return got or H("volumes", f"-it {value} in.mgz back.mgz")
    return ()


#: What a format is written from, and its name, where the plain volume is not a thing it can hold.
WRITE = {
    **{k: ("slice.mgz", f"out.{k}") for k in ("mat", "svs", "tif", "tiff", "jpg", "jpeg", "pgm", "ppm", "pbm", "rgb")},
    "m3z": ("three.mgz", "out.m3z"), "m3d": ("three.mgz", "out.m3d"), "analyze4d": ("two.mgz", "out.img"),
    "gdf": ("-gis stem in.mgz", "out.gdf"),
}  # fmt: skip


#: Why a program of recon-all has no replica, or where it is.
ELSEWHERE = {
    "a clean room only (Washington University's 4dfp tools: their source forbids a replica)": (
        "analyzeto4dfp compute_vox2vox gauss_4dfp ifh2hdr imgreg_4dfp mpr2mni305 talairach_avi tal_QC_AZS"
    ),
    "in the package `larmorx-nc` (CorTechs' licence)": "tkregister2_cmdl",
    "MNI's own Perl program (N3): its caller, `mri_nu_correct.mni`, uses N4 in recon-all": "nu_correct",
}


def untouched(ws: Path) -> list[str]:
    """The programs of the preparation's inventory (``docs/freesurfer/programs.toml``) without a replica, and why."""
    import tomllib

    rows = []
    inventory = tomllib.loads(Path("docs/freesurfer/programs.toml").read_text(encoding="utf-8"))[
        "program"
    ]
    for p in inventory:
        if p["name"] in ORDER or not p["streams"]:
            continue
        why = next((w for w, names in ELSEWHERE.items() if p["name"] in names.split()), None)
        if why is None:
            why = (
                "FreeSurfer 8's networks: planned (docs/next-steps.md)"
                if "python" in p["kind"]
                else "not ported yet"
            )
        rows.append(f"| {p['name']} | {', '.join(p['streams'])} | {why} |")
    return [
        "What recon-all (classic and version 8), fMRIPrep and sMRIPrep start, by the preparation's inventory:", "",
        "| Program | Started by | State |", "|---|---|---|", *rows,
    ]  # fmt: skip
