# SPDX-License-Identifier: Apache-2.0
"""The evidence of larmorx's validation, for the documentation site's interactive pages.

``python -m larmorx_validation evidence <tool>|all --site <larmorx_documentation>`` exports, for
each tool, one JSON file (``static/evidence/<tool>.json``) and content-addressed binary blobs
(``static/evidence/blobs/``): the worked examples on real data (the input, the original
program's outputs, larmorx's outputs, each labelled with the exact program, build, thread count
and mode), the metrics of every comparison computed in float64 from those outputs, a verdict
per comparison from the site's one taxonomy with its reason, every parity case of the tool's
records for the case explorer, and the data of the charts. The site's components draw them;
the site never computes a number of its own. The guide: ``docs/figures.md``.
"""

from __future__ import annotations

from larmorx_validation import renamed

#: Evidence pages: tool -> module in this package (each has ``export(ctx) -> dict``).
TOOLS: dict[str, str] = {
    "ants-registration": "ants_registration",
    "ants-n4": "ants_n4",
    "ants-denoise": "ants_denoise",
    "ants-apply-transforms": "ants_apply_transforms",
    "ants-programs": "ants_programs",
    "ants-ai": "ants_ai",
    "ants-atropos": "ants_atropos",
    "itk-hdf5": "itk_hdf5",
    "afni-tshift": "afni_tshift",
    "afni-automask": "afni_automask",
    "afni-unifize": "afni_unifize",
    # the replica's page (afni_volreg) with the clean room's panels, cases and speed
    "afni-volreg": "afni_volreg_clean_room",
    "fsl-bet": "fsl_bet",
    "fsl-flirt": "fsl_flirt",
    "fsl-fast": "fsl_fast",
    "fsl-topup": "fsl_topup",
    "fsl-maths": "fsl_maths",
    "fsl-stats": "fsl_stats",
    # the replica's page (fsl_prelude) with the clean room's panels, cases and speed
    "fsl-prelude": "fsl_prelude_clean_room",
    "mri-hmc": "mri_hmc",
    # LARMORX's own registration of surfaces (no original), beside MSM and FreeSurfer
    "surface-register": "surface_register",
    "resample-series": "resample_series",
    "sdcflows-fieldmap": "sdcflows_fieldmap",
    "tedana-t2smap": "tedana_t2smap",
    "sdcflows-estimation": "sdcflows_estimation",
    "nifti-io": "nifti_io",
    "confounds": "confounds",
    # FreeSurfer's pages: the pilot of 2026-12-24 (mri_normalize, mris_sphere), whose form the user approved
    "freesurfer-recon-all": "freesurfer_recon_all",
    "freesurfer-mri-edit-wm-with-aseg": "freesurfer_edit_wm",
    "freesurfer-mri-fill": "freesurfer_mri_fill",
    "freesurfer-mri-normalize": "freesurfer_mri_normalize",
    "freesurfer-mri-segment": "freesurfer_mri_segment",
    "freesurfer-mri-pretess": "freesurfer_mri_pretess",
    "freesurfer-mri-ca-label": "freesurfer_mri_ca_label",
    "freesurfer-mri-em-register": "freesurfer_mri_em_register",
    "freesurfer-mri-ca-normalize": "freesurfer_mri_ca_normalize",
    "freesurfer-mri-ca-register": "freesurfer_mri_ca_register",
    "freesurfer-mris-autodet-gwstats": "freesurfer_mris_autodet_gwstats",
    "freesurfer-mris-inflate": "freesurfer_mris_inflate",
    "freesurfer-mris-smooth": "freesurfer_mris_smooth",
    "freesurfer-mris-curvature": "freesurfer_mris_curvature",
    "freesurfer-mris-sphere": "freesurfer_mris_sphere",
    "freesurfer-mris-place-surface": "freesurfer_mris_place_surface",
    "freesurfer-mris-expand": "freesurfer_mris_expand",
    "freesurfer-mris-volmask": "freesurfer_mris_volmask",
    "freesurfer-ribbon": "freesurfer_ribbon",
    "freesurfer-surface-labels": "freesurfer_surface_labels",
    "freesurfer-surface-measures": "freesurfer_surface_measures",
    "freesurfer-mris-convert": "freesurfer_mris_convert",
    "freesurfer-volumes-compared": "freesurfer_volumes_compared",
    "freesurfer-transforms": "freesurfer_transforms",
    "freesurfer-longitudinal": "freesurfer_longitudinal",
    "freesurfer-surface-registration": "freesurfer_surface_registration",
    "freesurfer-contrast-volume": "freesurfer_contrast_volume",
    "freesurfer-segmentation-scripts": "freesurfer_segmentation_scripts",
    "freesurfer-longitudinal-scripts": "freesurfer_longitudinal_scripts",
    "freesurfer-fslregister": "freesurfer_fslregister",
    "dcm2niix": "dcm2niix",
    "freesurfer-registration": "freesurfer_registration",
    "freesurfer-image-surface": "freesurfer_image_surface",
    "freesurfer-groups": "freesurfer_groups",
    "freesurfer-smoothness": "freesurfer_smoothness",
}


#: Targets of ``evidence`` that are not a tool.
OTHER = ("summary", "panel", "sizes", "commits", "difftest", "all")

#: Modules renamed by the documentation revision (2026-11-12): ``<name>_original`` named a clean
#: room, ``<name>_clean_room`` now. The old names still import (``from larmorx_validation.evidence import
#: <name>_original``), for the investigations that use them; history stays as written.
_RENAMED = {
    f"{m}_original": f"{m}_clean_room"
    for m in ("afni_volreg", "fsl_bet_options", "fsl_maths", "fsl_prelude", "tedana_t2smap")
}
renamed.alias(__name__, _RENAMED)


def __getattr__(name: str):
    if name in _RENAMED:
        import importlib

        return importlib.import_module(f"{__name__}.{_RENAMED[name]}")
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


def main(args) -> int:
    import importlib
    from pathlib import Path

    from larmorx_validation.evidence import credits, sizes
    from larmorx_validation.evidence.core import Context, prune, write_tool
    from larmorx_validation.figures.core import REPO, default_cache

    if args.tool == "commits":
        from larmorx_validation.evidence import commits

        return commits.main(REPO, Path(args.site))
    if args.tool == "sizes":
        rep = sizes.report(Path(args.site))
        print(sizes.table(rep))
        bad = sizes.problems(rep)
        for p in bad:
            print("OVER BUDGET:", p)
        return 1 if bad else 0
    tools = list(TOOLS) if args.tool == "all" else [] if args.tool in OTHER else [args.tool]
    for tool in tools:
        if tool not in TOOLS:
            raise SystemExit(
                f"unknown tool {tool!r}; choose from {', '.join(TOOLS)}, {', '.join(OTHER)}"
            )
    ctx = Context(
        repo=REPO,
        site=Path(args.site),
        cache=Path(args.cache) if args.cache else default_cache(),
        compute=not args.no_compute,
    )
    status = 0
    for tool in tools:
        module = importlib.import_module(f"larmorx_validation.evidence.{TOOLS[tool]}")
        try:
            doc = module.export(ctx)
        except FileNotFoundError as e:  # a cache entry or an oracle is missing
            print(f"skipped {tool}: {e}")
            status = 1
            continue
        path = write_tool(ctx, tool, credits.attach(tool, doc))
        print(f"{tool}: {path}")
    if args.tool in ("all", "difftest"):
        # Random testing's panels (docs/validation/difftest.md): from the latest night.
        from larmorx_validation.evidence import difftest

        try:
            print(f"difftest: {write_tool(ctx, 'difftest', difftest.export(ctx))}")
        except FileNotFoundError as e:
            print(f"skipped difftest: {e}")
            status = 1
    if args.tool in ("all", "summary"):
        from larmorx_validation.evidence import summary

        print(f"summary: {write_tool(ctx, 'summary', summary.export(ctx))}")
    if args.tool in ("all", "panel"):
        from larmorx_validation.evidence import panel

        print(f"panel: {write_tool(ctx, 'panel', panel.export(ctx))}")
    removed = prune(ctx)
    if removed:
        print(f"removed {removed} blob(s) no evidence file refers to any more")
    print(f"manifest: {sizes.write_manifest(ctx.site)}")
    rep = sizes.report(ctx.site)
    print(sizes.table(rep))
    bad = sizes.problems(rep)
    for p in bad:
        print("OVER BUDGET:", p)
    return 1 if bad else status
