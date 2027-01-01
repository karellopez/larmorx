# SPDX-License-Identifier: Apache-2.0
"""The Validation page's summary: every program ported so far × its ports × how many of its
record's cases have each verdict (``static/evidence/summary.json``), in the writing guide's
words (``docs/writing-guide.md``: each port named replica or clean room, LARMORX's own by that
name, every page at its /evidence/ address).

Every tool counts its own evidence's verdicts, case by case (``static/evidence/<tool>.json``:
each case's verdict decided from its record's reported and measured values). A tool whose page
still shows part-1 figures (none since part 2b) would count the classification its agreement
figure draws from its record (``larmorx_validation.figures``), mapped onto the verdicts, what a
record calls *within its thresholds* kept apart as not yet classified.
"""

from __future__ import annotations

import importlib
import json

from larmorx_validation.evidence import TOOLS, core

#: Every tool page of the site, in the status table's order: page, title, ecosystem, and its
#: implementations (label, record, status, the part-1 figures module and agreement figure).
PAGES = [
    (
        "/evidence/ants-registration/",
        "antsRegistration",
        "ants",
        [("replica", "ants-registration", "validated", None, None)],
    ),
    (
        "/evidence/ants-n4/",
        "N4BiasFieldCorrection",
        "ants",
        [("replica", "ants-n4", "validated", None, None)],
    ),
    (
        "/evidence/ants-denoise/",
        "DenoiseImage",
        "ants",
        [("replica", "ants-denoise", "validated", None, None)],
    ),
    (
        "/evidence/ants-apply-transforms/",
        "antsApplyTransforms",
        "ants",
        [("replica", "ants-apply-transforms", "validated", None, None)],
    ),
    (
        "/evidence/ants-programs/",
        "ImageMath and the filters",
        "ants",
        [
            (
                "ImageMath, replica",
                "ants-image-math",
                "validated",
                None,
                None,
            ),
            (
                "ThresholdImage, replica",
                "ants-threshold-image",
                "validated",
                None,
                None,
            ),
            (
                "MultiplyImages, replica",
                "ants-multiply-images",
                "validated",
                None,
                None,
            ),
            (
                "SmoothImage, replica",
                "ants-smooth-image",
                "validated",
                None,
                None,
            ),
            (
                "ResampleImage, replica",
                "ants-resample-image",
                "validated",
                None,
                None,
            ),
            (
                "ResampleImageBySpacing, replica",
                "ants-resample-image-by-spacing",
                "validated",
                None,
                None,
            ),
        ],
    ),
    (
        "/evidence/ants-ai/",
        "antsAI, antsAffineInitializer",
        "ants",
        [
            ("antsAI, replica", "ants-ai", "validated", None, None),
            (
                "antsAffineInitializer, replica",
                "ants-affine-initializer",
                "validated",
                None,
                None,
            ),
        ],
    ),
    (
        "/evidence/ants-atropos/",
        "Atropos",
        "ants",
        [("replica", "ants-atropos", "validated", None, None)],
    ),
    (
        "/evidence/itk-hdf5/",
        "ITK transform files",
        "ants",
        [("replica", "itk-hdf5", "validated", None, None)],
    ),
    (
        "/evidence/afni-tshift/",
        "3dTshift",
        "afni",
        [
            ("clean room", "afni-tshift", "validated", None, None),
            ("replica (larmorx)", "afni-tshift-replica", "validated", None, None),
        ],
    ),
    (
        "/evidence/afni-automask/",
        "3dAutomask",
        "afni",
        [
            ("clean room", "afni-automask", "validated", None, None),
            ("replica (larmorx)", "afni-automask-replica", "validated", None, None),
        ],
    ),
    (
        "/evidence/afni-unifize/",
        "3dUnifize",
        "afni",
        [
            ("clean room", "afni-unifize", "validated", None, None),
            ("replica (larmorx)", "afni-unifize-replica", "validated", None, None),
        ],
    ),
    (
        "/evidence/afni-volreg/",
        "3dvolreg",
        "afni",
        [
            ("clean room", "afni-volreg-original", "experimental", None, None),
            ("replica (larmorx)", "afni-volreg-replica", "validated", None, None),
        ],
    ),
    (
        "/evidence/fsl-bet/",
        "BET",
        "fsl",
        [
            ("clean room", "fsl-bet", "experimental", None, None),
            ("replica (larmorx-nc)", "fsl-bet-replica-full", "validated", None, None),
            ("replica (larmorx-nc), FSL 6.0.7.23", "fsl-bet-replica", "validated", None, None),
        ],
    ),
    (
        "/evidence/mri-hmc/",
        "Head-motion correction",
        "fsl",
        [
            ("clean room", "mri-hmc", "experimental", None, None),
            ("replica (larmorx-nc)", "fsl-mcflirt-replica-full", "validated", None, None),
            ("replica (larmorx-nc), FSL 6.0.7.23", "fsl-mcflirt-replica", "validated", None, None),
        ],
    ),
    (
        "/evidence/fsl-flirt/",
        "FLIRT",
        "fsl",
        [
            ("clean room", "fsl-flirt", "experimental", None, None),
            ("replica (larmorx-nc)", "fsl-flirt-replica", "experimental", None, None),
        ],
    ),
    (
        "/evidence/fsl-fast/",
        "FAST",
        "fsl",
        [
            ("clean room", "fsl-fast", "experimental", None, None),
            ("replica (larmorx-nc)", "fsl-fast-replica", "experimental", None, None),
        ],
    ),
    (
        "/evidence/fsl-topup/",
        "topup and applytopup",
        "fsl",
        [
            ("clean room", "fsl-topup", "experimental", None, None),
            ("replica (larmorx-nc)", "fsl-topup-replica", "experimental", None, None),
        ],
    ),
    (
        "/evidence/fsl-maths/",
        "fslmaths",
        "fsl",
        [
            ("clean room", "fsl-maths", "experimental", None, None),
            ("replica (larmorx-nc)", "fsl-maths-replica", "experimental", None, None),
        ],
    ),
    (
        "/evidence/fsl-stats/",
        "fslstats",
        "fsl",
        [
            ("clean room", "fsl-stats", "experimental", None, None),
            ("replica (larmorx-nc)", "fsl-stats-replica", "experimental", None, None),
        ],
    ),
    (
        "/evidence/fsl-prelude/",
        "prelude",
        "fsl",
        [
            ("clean room", "fsl-prelude", "experimental", None, None),
            ("replica (larmorx-nc)", "fsl-prelude-replica", "experimental", None, None),
        ],
    ),
    (
        "/evidence/resample-series/",
        "One-shot BOLD resampler",
        "fmriprep",
        [("replica", "resample-series", "validated", None, None)],
    ),
    (
        "/evidence/sdcflows-fieldmap/",
        "sdcflows' field-map estimation",
        "sdcflows",
        [("replica", "sdcflows-fieldmap", "validated", None, None)],
    ),
    (
        "/evidence/tedana-t2smap/",
        "t2smap",
        "tedana",
        [
            ("clean room", "tedana-t2smap-original", "experimental", None, None),
            ("replica (larmorx-gpl)", "tedana-t2smap-replica", "experimental", None, None),
        ],
    ),
    (
        "/evidence/sdcflows-estimation/",
        "sdcflows' PEPOLAR, direct and fieldmap-less estimation",
        "sdcflows",
        [("replica", "sdcflows-estimation", "validated", None, None)],
    ),
    (
        "/evidence/nifti-io/",
        "NIfTI I/O",
        "larmorx",
        [("LARMORX's own", "nifti-io", "validated", None, None)],
    ),
    # after the pages of 2026-11-13's site (each row's place is its index in summary.json)
    (
        "/evidence/confounds/",
        "fMRIPrep's confound estimation",
        "fmriprep",
        [("replica", "confounds-fmriprep", "experimental", None, None)],
    ),
    (
        "/evidence/freesurfer-mri-normalize/",
        "mri_normalize",
        "freesurfer",
        [
            ("replica", "freesurfer-mri-normalize", "experimental", None, None),
            ("clean room", "freesurfer-normalize", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-mri-ca-normalize/",
        "mri_ca_normalize",
        "freesurfer",
        [
            ("replica", "freesurfer-mri-ca-normalize", "experimental", None, None),
            ("clean room", "freesurfer-mri-ca-normalize-clean-room", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-mri-ca-label/",
        "mri_ca_label",
        "freesurfer",
        [
            ("replica", "freesurfer-mri-ca-label", "experimental", None, None),
            ("clean room", "freesurfer-mri-ca-label-clean-room", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-mri-segment/",
        "mri_segment",
        "freesurfer",
        [
            ("replica", "freesurfer-mri-segment", "experimental", None, None),
            ("clean room", "freesurfer-segment", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-mri-edit-wm-with-aseg/",
        "mri_edit_wm_with_aseg",
        "freesurfer",
        [
            ("replica", "freesurfer-mri-edit-wm-with-aseg", "experimental", None, None),
            ("clean room", "freesurfer-edit-wm", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-mri-pretess/",
        "mri_pretess",
        "freesurfer",
        [
            ("replica", "freesurfer-mri-pretess", "experimental", None, None),
            ("clean room", "freesurfer-pretess", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-mri-fill/",
        "mri_fill",
        "freesurfer",
        [
            ("replica", "freesurfer-mri-fill", "experimental", None, None),
            ("clean room", "freesurfer-fill", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-mris-smooth/",
        "mris_smooth",
        "freesurfer",
        [
            ("replica", "freesurfer-mris-smooth", "experimental", None, None),
            ("clean room", "freesurfer-smooth", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-mris-inflate/",
        "mris_inflate",
        "freesurfer",
        [
            ("replica", "freesurfer-mris-inflate", "experimental", None, None),
            ("clean room", "freesurfer-inflate", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-mris-sphere/",
        "mris_sphere",
        "freesurfer",
        [
            ("replica", "freesurfer-mris-sphere", "experimental", None, None),
            ("clean room", "freesurfer-sphere", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-mris-curvature/",
        "mris_curvature",
        "freesurfer",
        [
            ("replica", "freesurfer-mris-curvature", "experimental", None, None),
            ("clean room", "freesurfer-curvature", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-mris-autodet-gwstats/",
        "mris_autodet_gwstats",
        "freesurfer",
        [
            ("replica", "freesurfer-mris-autodet-gwstats", "experimental", None, None),
            ("clean room", "freesurfer-gwstats", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-registration/",
        "An image brought onto a head",
        "freesurfer",
        [
            ("bbregister, clean room", "freesurfer-bbr", "experimental", None, None),
            ("mri_segreg, clean room", "freesurfer-segreg", "experimental", None, None),
            ("tkregister2_cmdl, clean room", "freesurfer-tkreg", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-image-surface/",
        "Values between images and the cortex",
        "freesurfer",
        [
            ("mri_vol2surf, clean room", "freesurfer-vol2surf", "experimental", None, None),
            ("mri_surf2surf, clean room", "freesurfer-surf2surf", "experimental", None, None),
            ("mri_label2vol, clean room", "freesurfer-label2vol", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-groups/",
        "Many heads on one cortex",
        "freesurfer",
        [
            ("mris_preproc, clean room", "freesurfer-preproc", "experimental", None, None),
            ("mri_surfcluster, clean room", "freesurfer-surfcluster", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-smoothness/",
        "How smooth an image is",
        "freesurfer",
        [
            ("clean room", "freesurfer-fwhm", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-mris-place-surface/",
        "mris_place_surface",
        "freesurfer",
        [
            ("replica", "freesurfer-mris-place-surface", "experimental", None, None),
            ("clean room", "freesurfer-place", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-mris-volmask/",
        "mris_volmask",
        "freesurfer",
        [
            ("replica", "freesurfer-mris-volmask", "experimental", None, None),
            ("clean room", "freesurfer-volmask", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-ribbon/",
        "The cortex and its regions as volumes",
        "freesurfer",
        [
            ("mris_volmask, clean room", "freesurfer-volmask", "experimental", None, None),
            ("mri_surf2volseg, clean room", "freesurfer-surf2volseg", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-surface-labels/",
        "Labels on the cortex's surface",
        "freesurfer",
        [
            ("mri_label2label, clean room", "freesurfer-label2label", "experimental", None, None),
            ("mris_label2annot, clean room", "freesurfer-label2annot", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-surface-measures/",
        "Measures of the finished surfaces",
        "freesurfer",
        [
            ("mris_jacobian, clean room", "freesurfer-jacobian", "experimental", None, None),
            ("mrisp_paint, clean room", "freesurfer-paint", "experimental", None, None),
            (
                "mris_curvature_stats, clean room",
                "freesurfer-curvature-stats",
                "experimental",
                None,
                None,
            ),
            (
                "mri_brainvol_stats, clean room",
                "freesurfer-brainvol-stats",
                "experimental",
                None,
                None,
            ),
        ],
    ),
    (
        "/evidence/freesurfer-mris-convert/",
        "mris_convert",
        "freesurfer",
        [
            ("clean room", "freesurfer-surface-convert", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-volumes-compared/",
        "Volumes compared and edited",
        "freesurfer",
        [
            ("mri_diff, clean room", "freesurfer-small-volumes", "experimental", None, None),
            ("mri_seg_diff, clean room", "freesurfer-small-volumes", "experimental", None, None),
            (
                "mri_compile_edits, clean room",
                "freesurfer-small-volumes",
                "experimental",
                None,
                None,
            ),
        ],
    ),
    (
        "/evidence/freesurfer-transforms/",
        "Transforms put together",
        "freesurfer",
        [
            (
                "mri_concatenate_lta, clean room",
                "freesurfer-small-transforms",
                "experimental",
                None,
                None,
            ),
            (
                "mri_matrix_multiply, clean room",
                "freesurfer-small-transforms",
                "experimental",
                None,
                None,
            ),
            ("avi2talxfm, clean room", "freesurfer-small-transforms", "experimental", None, None),
            (
                "talairach_afd, clean room",
                "freesurfer-small-transforms",
                "experimental",
                None,
                None,
            ),
        ],
    ),
    (
        "/evidence/freesurfer-longitudinal/",
        "The longitudinal steps",
        "freesurfer",
        [
            (
                "mri_fuse_segmentations, clean room",
                "freesurfer-small-volumes",
                "experimental",
                None,
                None,
            ),
            (
                "mri_map_cpdat, clean room",
                "freesurfer-small-transforms",
                "experimental",
                None,
                None,
            ),
            ("mri_add_new_tp, clean room", "freesurfer-small-volumes", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-surface-registration/",
        "The surfaces registered to the average folds",
        "freesurfer",
        [
            (
                "rca-surfreg, clean room",
                "freesurfer-rca-surfreg-clean-room",
                "experimental",
                None,
                None,
            ),
            (
                "label-cortex, clean room",
                "freesurfer-label-cortex-clean-room",
                "experimental",
                None,
                None,
            ),
        ],
    ),
    (
        "/evidence/freesurfer-contrast-volume/",
        "Contrast and volume at every vertex",
        "freesurfer",
        [
            (
                "pctsurfcon, clean room",
                "freesurfer-pctsurfcon-clean-room",
                "experimental",
                None,
                None,
            ),
            (
                "vertexvol, clean room",
                "freesurfer-vertexvol-clean-room",
                "experimental",
                None,
                None,
            ),
        ],
    ),
    (
        "/evidence/freesurfer-segmentation-scripts/",
        "The segmentation completed",
        "freesurfer",
        [
            ("seg2cc, clean room", "freesurfer-seg2cc-clean-room", "experimental", None, None),
            (
                "defect2seg, clean room",
                "freesurfer-defect2seg-clean-room",
                "experimental",
                None,
                None,
            ),
            ("mergeseg, clean room", "freesurfer-mergeseg-clean-room", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-longitudinal-scripts/",
        "A session begun from its template",
        "freesurfer",
        [
            (
                "longitudinal scripts, clean room",
                "freesurfer-longitudinal-clean-room",
                "experimental",
                None,
                None,
            ),
        ],
    ),
    (
        "/evidence/freesurfer-fslregister/",
        "fslregister",
        "freesurfer",
        [
            (
                "fslregister, clean room",
                "freesurfer-fslregister-clean-room",
                "experimental",
                None,
                None,
            ),
        ],
    ),
    (
        "/evidence/freesurfer-mri-em-register/",
        "mri_em_register",
        "freesurfer",
        [
            ("replica", "freesurfer-mri-em-register", "experimental", None, None),
            ("clean room", "freesurfer-mri-em-register-clean-room", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-mri-ca-register/",
        "mri_ca_register",
        "freesurfer",
        [
            ("replica", "freesurfer-mri-ca-register", "experimental", None, None),
            ("clean room", "freesurfer-mri-ca-register-clean-room", "experimental", None, None),
        ],
    ),
    (
        "/evidence/freesurfer-recon-all/",
        "recon-all, a whole head",
        "freesurfer",
        [("clean room", "freesurfer-recon-all-clean-room", "experimental", None, None)],
    ),
]
STATE = {
    "identical": "bit-identical",
    "identical-cm": "identical-cr",
    "agree": "bit-identical",
    "expected": "divergence",
    "fail": "open",
    "both": "both-reject",
}


def _part1_counts(ctx: core.Context, module: str, figure: str) -> dict[str, int]:
    """The headline row a part-1 agreement figure draws, captured from its drawing call."""
    from larmorx_validation.figures import charts, style
    from larmorx_validation.figures.core import Context as FigContext

    mod = importlib.import_module(f"larmorx_validation.figures.{module}")
    fctx = FigContext(repo=ctx.repo, out=ctx.out, cache=ctx.cache, compute=False, log=ctx.log)
    figure, _, row = figure.partition("#")
    figs = {f.name: f for f in mod.figures(fctx)}
    if figure not in figs:
        raise LookupError(f"{module}: no figure {figure!r} (has {sorted(figs)})")
    captured: list = []
    original = charts.agreement

    def capture(theme, width, rows, **kw):
        captured.append(rows)
        raise _Captured

    charts.agreement = capture
    try:
        figs[figure].draw(style.LIGHT, style.WIDE)
    except _Captured:
        pass
    finally:
        charts.agreement = original
    rows = captured[0]
    if row:
        return dict(next(r for r in rows if r.label == row).counts)
    head = next((r for r in rows if r.label.lower().startswith("all")), None)
    if head is None:  # no headline row: the sum of the rows
        total: dict[str, int] = {}
        for r in rows:
            for k, v in r.counts.items():
                total[k] = total.get(k, 0) + v
        return total
    return dict(head.counts)


class _Captured(Exception):
    pass


def export(ctx: core.Context) -> dict:
    tools = []
    for page, title, eco, impls in PAGES:
        entries = []
        for label, record, status, module, figure in impls:
            if module is None:
                tool = page.strip("/").split("/")[-1]
                doc = json.loads((ctx.out / f"{tool}.json").read_text(encoding="utf-8"))
                found = [
                    i
                    for i in doc["implementations"]
                    if record in (i.get("name"), None) or i["record"].endswith(f"/{record}.md")
                ]
                # (a record that holds several programs: the one the label names)
                own = [i for i in found if label.startswith(f"{i.get('program')}, ")]
                im = (own or found)[0]
                counts = dict(im["summary"]["verdicts"])
                source = "evidence"
            else:
                states = _part1_counts(ctx, module, figure)
                counts, source = {}, "part 1"
                for k, v in states.items():
                    key = STATE.get(k, "unclassified")
                    counts[key] = counts.get(key, 0) + v
            entries.append(
                {
                    "label": label,
                    "record": f"docs/validation/{record}.md" if record else "docs/validation/",
                    "status": status,
                    "cases": sum(counts.values()),
                    "verdicts": {
                        k: counts[k] for k in [*core.VERDICTS, "unclassified"] if counts.get(k)
                    },
                    "source": source,
                }
            )
        tools.append({"page": page, "title": title, "eco": eco, "implementations": entries})
    return {
        "schema": 1,
        "tools": tools,
        "note": "Each program's counts are its evidence page's verdicts, case by case: each case's "
        "verdict is decided from what its record reports and measures (bit-identical to the "
        "original as built, identical once it uses correctly rounded maths, within the "
        "original's own variability (for LARMORX's own NIfTI reader, nibabel's), a deliberate "
        "correction, an expected divergence, rejected by both, an open difference).",
        "pilot": sorted(TOOLS),
    }
