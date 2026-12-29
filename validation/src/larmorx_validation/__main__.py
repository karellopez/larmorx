# SPDX-License-Identifier: Apache-2.0
"""Command line: ``python -m larmorx_validation parity <suite> [--tier smoke] [--out DIR]``.

``python -m larmorx_validation pipeline-stages --oracle <run dir> --out DIR`` compares larmorx
with a real fMRIPrep run, stage by stage (:mod:`larmorx_validation.stages`).

``python -m larmorx_validation figures <tool>|all --out DIR`` draws a tool's figures from the
committed records and the figures cache (:mod:`larmorx_validation.figures`, ``docs/figures.md``).

``--implementation replica`` runs a suite against the bit-exact replica (built into larmorx, which
larmorx runs as a separate process) instead of the clean-room original, where a suite has one.
The FSL replica (``larmorx-nc``) has its own suite, ``fsl-mcflirt-replica``.

``--oracle-cache use|refresh|off`` says how the original programs' runs use the oracle-output
cache (:mod:`larmorx_validation.oracle_cache`); ``python -m larmorx_validation oracle-cache
verify --sample N`` re-runs cached entries to check them.
"""

from __future__ import annotations

import argparse
import sys
from collections.abc import Sequence
from pathlib import Path

from larmorx_validation import environment
from larmorx_validation.report import write_json

#: Parity suites: name -> module (each has ``suite()``). Add new suites here.
PARITY_MODULES = {
    "nifti-io": "nifti_io",
    "itk-geometry": "itk_geometry",
    "ants-apply-transforms": "ants_apply_transforms",
    "itk-hdf5": "itk_hdf5",
    "afni-tshift": "afni_tshift",
    "afni-automask": "afni_automask",
    "afni-unifize": "afni_unifize",
    "afni-volreg": "afni_volreg",
    "afni-volreg-original": "afni_volreg_clean_room",
    "resample-series": "resample_series",
    "numpy-linalg": "numpy_linalg",
    "sdcflows-fieldmap": "sdcflows_fieldmap",
    "sdcflows-estimation": "sdcflows_estimation",
    "niworkflows-helpers": "niworkflows_helpers",
    "ndimage-skimage": "ndimage_skimage",
    "mri-hmc": "mri_hmc",
    "fsl-mcflirt-replica": "fsl_mcflirt_replica",
    "fsl-flirt-replica": "fsl_flirt_replica",
    "fsl-fast-replica": "fsl_fast_replica",
    "fsl-topup-replica": "fsl_topup_replica",
    "fsl-prelude-replica": "fsl_prelude_replica",
    "fsl-maths-replica": "fsl_maths_replica",
    "fsl-stats-replica": "fsl_stats_replica",
    "fsl-flirt": "fsl_flirt",
    "fsl-fast": "fsl_fast",
    "fsl-topup": "fsl_topup",
    "fsl-maths": "fsl_maths",
    "fsl-stats": "fsl_stats",
    "fsl-prelude": "fsl_prelude",
    "ants-image-math": "ants_image_math",
    "ants-threshold-image": "ants_threshold_image",
    "ants-image-formats": "ants_image_formats",
    "ants-multiply-images": "ants_multiply_images",
    "ants-smooth-image": "ants_smooth_image",
    "ants-resample-image-by-spacing": "ants_resample_image_by_spacing",
    "ants-resample-image": "ants_resample_image",
    "ants-n4": "ants_n4",
    "ants-denoise": "ants_denoise",
    "ants-registration": "ants_registration",
    "ants-registration-corrections": "ants_registration_corrections",
    "ants-registration-values": "ants_registration_values",
    "ants-ai": "ants_ai",
    "ants-affine-initializer": "ants_affine_initializer",
    "ants-atropos": "ants_atropos",
    "fsl-bet": "fsl_bet",
    "tedana-t2smap-replica": "tedana_t2smap_replica",
    "tedana-t2smap-original": "tedana_t2smap_clean_room",
    "freesurfer-mri-ca-register-clean-room": "freesurfer_mri_ca_register",
    "freesurfer-mri-em-register-clean-room": "freesurfer_mri_em_register",
    "freesurfer-mri-ca-label-clean-room": "freesurfer_mri_ca_label",
    "freesurfer-mri-ca-normalize-clean-room": "freesurfer_mri_ca_normalize",
    "freesurfer-mris-ca-label-clean-room": "freesurfer_mris_ca_label",
    "freesurfer-talairach": "freesurfer_talairach",
    "freesurfer-file-names": "freesurfer_file_names",
    "freesurfer-binarize": "freesurfer_binarize",
    "freesurfer-lta-convert": "freesurfer_lta_convert",
    "freesurfer-add-xform": "freesurfer_add_xform",
    "freesurfer-ants-n4": "freesurfer_ants_n4",
    "freesurfer-ants-denoise": "freesurfer_ants_denoise",
    "freesurfer-make-uchar": "freesurfer_make_uchar",
    "freesurfer-mri-nu-correct-clean-room": "freesurfer_nu_correct",
    "freesurfer-mask": "freesurfer_mask",
    "freesurfer-mri-info": "freesurfer_mri_info",
    "freesurfer-calc": "freesurfer_calc",
    "freesurfer-concat": "freesurfer_concat",
    "freesurfer-convert": "freesurfer_convert",
    "freesurfer-rare-formats": "freesurfer_rare",
    "freesurfer-vol2vol": "freesurfer_vol2vol",
    "freesurfer-coreg": "freesurfer_coreg",
    "freesurfer-robust-register": "freesurfer_robust_register",
    "freesurfer-robust-template": "freesurfer_robust_template",
    "freesurfer-edit-wm": "freesurfer_edit_wm",
    "freesurfer-cc": "freesurfer_cc",
    "freesurfer-fill": "freesurfer_fill",
    "freesurfer-watershed": "freesurfer_watershed",
    "freesurfer-formats": "freesurfer_formats",
    "freesurfer-normalize": "freesurfer_normalize",
    "freesurfer-pretess": "freesurfer_pretess",
    "freesurfer-probes": "freesurfer_probes",
    "freesurfer-segment": "freesurfer_segment",
    "freesurfer-segreg": "freesurfer_segreg",
    "freesurfer-tkreg": "freesurfer_tkregister2",
    "freesurfer-bbr": "freesurfer_bbregister",
    "freesurfer-vol2surf": "freesurfer_vol2surf",
    "freesurfer-surf2surf": "freesurfer_surf2surf",
    "freesurfer-label2vol": "freesurfer_label2vol",
    "freesurfer-preproc": "freesurfer_mris_preproc",
    "freesurfer-surfcluster": "freesurfer_surfcluster",
    "freesurfer-fwhm": "freesurfer_fwhm",
    "freesurfer-inflate": "freesurfer_inflate",
    "freesurfer-register": "freesurfer_register",
    "freesurfer-remesh": "freesurfer_remesh",
    "freesurfer-sphere": "freesurfer_sphere",
    "freesurfer-anatomical-stats": "freesurfer_anatomical_stats",
    "freesurfer-gwstats": "freesurfer_gwstats",
    "freesurfer-curvature": "freesurfer_curvature",
    "freesurfer-smooth": "freesurfer_smooth",
    "freesurfer-expand": "freesurfer_expand",
    "freesurfer-first-surface": "freesurfer_first_surface",
    "freesurfer-fix-topology": "freesurfer_fix_topology",
    "freesurfer-remove-intersection": "freesurfer_remove_intersection",
    "freesurfer-topo-fixer": "freesurfer_topo_fixer",
    "freesurfer-place": "freesurfer_place",
    "freesurfer-volmask": "freesurfer_volmask",
    "freesurfer-small-transforms": "freesurfer_small_transforms",
    "freesurfer-small-volumes": "freesurfer_small_volumes",
    "freesurfer-label2label": "freesurfer_label2label",
    "freesurfer-surf2volseg": "freesurfer_surf2volseg",
    "freesurfer-label2annot": "freesurfer_label2annot",
    "freesurfer-jacobian": "freesurfer_jacobian",
    "freesurfer-paint": "freesurfer_paint",
    "freesurfer-surface-convert": "freesurfer_surface_convert",
    "freesurfer-curvature-stats": "freesurfer_curvature_stats",
    "freesurfer-brainvol-stats": "freesurfer_brainvol_stats",
    "freesurfer-segstats": "freesurfer_segstats",
    "freesurfer-rca-surfreg-clean-room": "freesurfer_rca_surfreg",
    "freesurfer-label-cortex-clean-room": "freesurfer_label_cortex",
    "freesurfer-mri-mergelabels-clean-room": "freesurfer_mergelabels",
    "freesurfer-fscalc-clean-room": "freesurfer_fscalc",
    "freesurfer-mergeseg-clean-room": "freesurfer_mergeseg",
    "freesurfer-seg2cc-clean-room": "freesurfer_seg2cc",
    "freesurfer-vertexvol-clean-room": "freesurfer_vertexvol",
    "freesurfer-pctsurfcon-clean-room": "freesurfer_pctsurfcon",
    "freesurfer-defect2seg-clean-room": "freesurfer_defect2seg",
    "freesurfer-fslregister-clean-room": "freesurfer_fslregister",
    "freesurfer-classic-scripts-clean-room": "freesurfer_classic_scripts",
    "freesurfer-cor2label-clean-room": "freesurfer_cor2label",
    "freesurfer-relabel-hypointensities-clean-room": "freesurfer_relabel_hypos",
    "freesurfer-volsynth-clean-room": "freesurfer_volsynth",
    "freesurfer-checks-clean-room": "freesurfer_checks",
    "freesurfer-recon-all-clean-room": "freesurfer_recon_all",
    "freesurfer-small-scripts-clean-room": "freesurfer_small_scripts",
    "freesurfer-longitudinal-clean-room": "freesurfer_longitudinal",
    "dcm2niix": "dcm2niix",
    "confounds-linalg": "confounds_linalg",
    "confounds-nipype": "confounds_nipype",
    "confounds-fmriprep": "confounds_fmriprep",
    "workbench-create-signed-distance-volume": "workbench_create_signed_distance_volume",
    "workbench-metric-dilate": "workbench_metric_dilate",
    "workbench-metric-fill-holes": "workbench_metric_fill_holes",
    "workbench-metric-remove-islands": "workbench_metric_remove_islands",
    "workbench-metric-mask": "workbench_metric_mask",
    "workbench-surface-affine-regression": "workbench_surface_affine_regression",
    "workbench-surface-modify-sphere": "workbench_surface_modify_sphere",
    "workbench-surface-apply-affine": "workbench_surface_apply_affine",
    "workbench-surface-apply-warpfield": "workbench_surface_apply_warpfield",
    "workbench-metric-resample": "workbench_metric_resample",
    "workbench-surface-resample": "workbench_surface_resample",
    "workbench-surface-sphere-project-unproject": "workbench_surface_sphere_project_unproject",
    "workbench-volume-to-surface-mapping": "workbench_volume_to_surface_mapping",
    "workbench-create-signed-distance-volume-clean-room": "workbench_create_signed_distance_volume_clean_room",
    "workbench-metric-dilate-clean-room": "workbench_metric_dilate_clean_room",
    "workbench-metric-fill-holes-clean-room": "workbench_metric_fill_holes_clean_room",
    "workbench-metric-remove-islands-clean-room": "workbench_metric_remove_islands_clean_room",
    "workbench-surface-apply-warpfield-clean-room": "workbench_surface_apply_warpfield_clean_room",
    "workbench-volume-to-surface-mapping-clean-room": "workbench_volume_to_surface_mapping_clean_room",
    "workbench-metric-mask-clean-room": "workbench_metric_mask_clean_room",
    "workbench-metric-resample-clean-room": "workbench_metric_resample_clean_room",
    "workbench-surface-affine-regression-clean-room": "workbench_surface_affine_regression_clean_room",
    "workbench-surface-apply-affine-clean-room": "workbench_surface_apply_affine_clean_room",
    "workbench-surface-modify-sphere-clean-room": "workbench_surface_modify_sphere_clean_room",
    "workbench-surface-resample-clean-room": "workbench_surface_resample_clean_room",
    "workbench-surface-sphere-project-unproject-clean-room": "workbench_surface_sphere_project_unproject_clean_room",
}
PARITY_SUITES = tuple(PARITY_MODULES)
#: Benchmark suites: name -> module in ``larmorx_validation.bench`` (each has ``main(args)``).
BENCH_MODULES = {
    "nifti-io": "nifti_io",
    "ants-apply-transforms": "ants_apply_transforms",
    "afni-tshift": "afni_tshift",
    "resample-series": "resample_series",
    "mri-hmc": "mri_hmc",
    "ants-programs": "ants_programs",
    "ants-gaussian": "ants_gaussian",
    "ants-morphology": "ants_morphology",
    "ants-image-math": "ants_image_math",
    "ants-n4": "ants_n4",
    "ants-denoise": "ants_denoise",
    "ants-ai": "ants_ai",
}
BENCH_SUITES = tuple(BENCH_MODULES)


#: Suites that can also validate a replica binary (docs/licensing.md).
REPLICA_SUITES = ("afni-tshift", "afni-automask", "afni-unifize", "afni-volreg", "fsl-bet")


def _parity_suite(name: str, implementation: str = "original"):
    import importlib

    if name not in PARITY_MODULES:
        raise SystemExit(f"unknown parity suite {name!r}; choose from {PARITY_SUITES}")
    if implementation != "original" and name not in REPLICA_SUITES:
        raise SystemExit(f"suite {name!r} has no replica; replicas exist for {REPLICA_SUITES}")
    module = importlib.import_module(f"larmorx_validation.parity.{PARITY_MODULES[name]}")
    return module.suite(implementation) if name in REPLICA_SUITES else module.suite()


def _redacted(result):
    """The result with machine-specific paths removed from its messages."""
    from dataclasses import replace

    from larmorx_validation.report import redact

    checks = [replace(c, detail=redact(c.detail)) for c in result.checks]
    return replace(result, reason=redact(result.reason), checks=checks)


def _summary(result) -> dict:
    """What the JSON record keeps of a case: its status, anything that did not pass, the
    values a suite reports without a threshold (``threshold="reported"`` or ``"reported (...)"``,
    e.g. the number of values that differ from the original's where a case passes within
    tolerances, or a comparison that glibc's maths decided), and the measured value of every
    other check that has one (``measured``, e.g. a run's 95th-percentile deviation). The
    documentation site's case explorer reads them to decide each case's verdict
    (``python -m larmorx_validation evidence``)."""
    out = {
        "case": result.case,
        "category": result.category,
        "status": result.status,
        "reason": result.reason,
        "checks_passed": sum(c.passed for c in result.checks),
        "checks_total": len(result.checks),
        "failed_checks": [c.__dict__ for c in result.failed_checks],
        "seconds": round(result.seconds, 3),
    }

    def is_reported(c) -> bool:
        return isinstance(c.threshold, str) and c.threshold.startswith("reported")

    reported = {c.name: c.value for c in result.checks if is_reported(c)}
    if reported:
        out["reported"] = reported
    measured = {
        c.name: c.value for c in result.checks if c.value is not None and not is_reported(c)
    }
    if measured:
        out["measured"] = measured
    return out


def oracle_summary(results, mode: str) -> dict:
    """The original programs' runs of a parity run, summed over its cases (``CaseResult.oracle``),
    with the cache's mode and location (as a record names it)."""
    from larmorx_validation import oracle_cache
    from larmorx_validation.oracle_cache.store import workspace
    from larmorx_validation.report import redact

    tally = oracle_cache.Tally()
    for r in results:
        tally.add(oracle_cache.Tally.from_dict(r.oracle))
    where = oracle_cache.location()
    ws = workspace()
    if ws is not None and where.is_relative_to(ws):
        shown = "<workspace>/" + where.relative_to(ws).as_posix()
    else:
        shown = redact(str(where))
    return {"mode": mode, "location": shown, **tally.to_dict()}


def _report_differences(summary: dict) -> None:
    """The differences between fresh runs and their stored entries, loudly (findings)."""
    found = summary.get("differences", [])
    if not found:
        return
    print(
        f"\nORACLE CACHE: {len(found)} run(s) of an original program differ from their stored "
        "entries. Each is a finding (the original varies, or the key misses something): the "
        "entries are never served again, both results are kept.",
        file=sys.stderr,
    )
    for d in found:
        print(f"  {d['case']} ({d['program']}): {'; '.join(d['differences'])[:300]}",
              file=sys.stderr)  # fmt: skip
        print(f"    dispute: {d['dispute']}", file=sys.stderr)


def cmd_parity(args: argparse.Namespace) -> int:
    import os

    from larmorx_validation import oracle_cache
    from larmorx_validation.parity import (
        FAIL,
        NOTHING_COMPARED,
        nothing_compared,
        run,
        summarise,
    )
    from larmorx_validation.parity.harness import suite_by_name
    from larmorx_validation.parity.render import render

    if args.oracle_cache:
        os.environ[oracle_cache.ENV_MODE] = args.oracle_cache  # the workers inherit it
    from larmorx_validation.parity import afni_versions, fsl_versions, python_versions

    # --python (or the default for the suites of Python originals): may start the command
    # again under that environment's interpreter.
    python_versions.reexec(args, (args.suite,))
    afni_versions.apply(args)  # --afni-version: the workers inherit it
    fsl_versions.apply(args)  # --fsl-version: the workers inherit it
    _python_step(args)
    cache_mode = oracle_cache.mode()
    suite = _parity_suite(args.suite, args.implementation)

    def progress(r):
        mark = {
            "pass": ".",
            "both-error": "b",
            "expected-divergence": "e",
            "fail": "F",
            "skipped": "s",
        }[r.status]
        print(mark, end="", flush=True, file=sys.stderr)

    import functools
    import re

    pattern = re.compile(args.case) if args.case else None
    results = run(
        suite,
        args.tier,
        select=(lambda c: pattern.search(c.id) is not None) if pattern else None,
        progress=progress,
        jobs=args.jobs,
        factory=functools.partial(suite_by_name, args.suite, args.implementation),
    )
    print(file=sys.stderr)
    counts = summarise(results)
    oracle = oracle_summary(results, cache_mode)
    print(
        f"{suite.name}: {len(results)} cases: "
        + ", ".join(f"{v} {k}" for k, v in counts.items() if v),
        file=sys.stderr,
    )
    print(
        f"original programs: {oracle['served']} runs from the oracle cache "
        f"({oracle['saved_seconds']:.0f} s saved), {oracle['ran']} run; cache "
        f"{oracle_cache.location()} (mode {cache_mode})",
        file=sys.stderr,
    )
    for why, n in sorted(oracle["fresh"].items(), key=lambda kv: -kv[1]):
        print(f"    {n:5d} ran: {why}", file=sys.stderr)
    for r in results:
        if r.status == FAIL:
            print(f"FAIL {r.case}", file=sys.stderr)
            for c in r.failed_checks:
                print(f"    {c.name}: {c.detail}", file=sys.stderr)
            if r.reason:
                print("    " + r.reason.strip().replace("\n", "\n    "), file=sys.stderr)
    nothing = nothing_compared(results)
    if nothing:
        which = f" that --case '{args.case}' matches" if args.case and not results else ""
        kept = " No record is written." if args.out and not args.allow_none else ""
        print(f"NOTHING COMPARED: {nothing}{which} on the {args.tier} tier.{kept}", file=sys.stderr)
        if not args.allow_none:
            return NOTHING_COMPARED
    if args.out:
        results = [_redacted(r) for r in results]
        env = environment.describe(suite.packages)
        command = f"python -m larmorx_validation parity {args.suite} --tier {args.tier}"
        if args.case:
            command += f" --case '{args.case}'"
        if args.implementation != "original":
            command += f" --implementation {args.implementation}"
        if args.afni_version:
            command += f" --afni-version {args.afni_version}"
        if getattr(args, "fsl_version", None):
            command += f" --fsl-version {args.fsl_version}"
        if python_versions.running() is not None and args.suite in python_versions.SUITES:
            command += f" --python {python_versions.running()}"
            env["python_environment"] = python_versions.describe()
        out = Path(args.out)
        out.mkdir(parents=True, exist_ok=True)
        (out / f"{suite.name}.md").write_text(
            render(suite, results, env, args.tier, command, oracle), encoding="utf-8"
        )
        write_json(
            out / f"{suite.name}.json",
            {
                "suite": suite.name,
                "tier": args.tier,
                "reference": suite.reference,
                "environment": env,
                "oracle_cache": {k: v for k, v in oracle.items() if k != "differences"}
                | {"differences": len(oracle["differences"])},
                "summary": counts,
                "results": [_summary(r) for r in results],
            },
        )
        print(f"report: {out / (suite.name + '.md')}", file=sys.stderr)
    _report_differences(oracle)
    if counts[FAIL]:
        return 1
    # A difference ``refresh`` was asked to look for fails the command (a finding).
    return 1 if cache_mode == "refresh" and oracle["differences"] else 0


def _python_step(args: argparse.Namespace) -> None:
    """In the ``newest`` Python environment, the originals' own step: the same cases run first
    in the ``shared`` one, which records its originals' outputs by digest
    (``python_versions``), and every case then reports whether they changed."""
    import os
    import subprocess
    import tempfile

    from larmorx_validation.parity import python_versions as pv

    shared = pv.prefix(pv.SHARED)
    if (
        args.suite not in pv.STEP_SUITES
        or pv.running() != pv.NEWEST
        or shared is None
        or os.environ.get(pv.STEP_FROM)
        or os.environ.get(pv.STEP_RECORD)
    ):
        return
    step_dir = tempfile.mkdtemp(prefix="lx-python-step-")
    cmd = [str(shared / "bin" / "python"), "-m", "larmorx_validation", "parity", args.suite]
    cmd += ["--tier", args.tier, "--jobs", str(args.jobs), "--python", pv.SHARED]
    if args.case:
        cmd += ["--case", args.case]
    env = {k: v for k, v in os.environ.items() if k != pv.STEP_FROM}
    env |= {pv.ENV: pv.SHARED, pv.STEP_RECORD: step_dir}
    # The shared releases' cases run STEP_PASSES times: an original that varies between runs on
    # the same inputs (SCI-05's kind) is then told apart from one the step changed.
    for k in range(pv.STEP_PASSES):
        print(
            f"the originals' own step: the cases in {pv.ENVS[pv.SHARED]} first "
            f"(pass {k + 1} of {pv.STEP_PASSES})",
            file=sys.stderr,
        )
        done = subprocess.run(cmd, env=env, check=False)
        if done.returncode not in (0, 1):  # (4: the step's environment compared nothing)
            print(f"the step run ended with status {done.returncode}", file=sys.stderr)
    os.environ[pv.STEP_FROM] = step_dir  # the workers inherit it


def cmd_oracle_cache(args: argparse.Namespace) -> int:
    from larmorx_validation.oracle_cache import cli

    return cli.main(args)


def cmd_freesurfer_replay(args: argparse.Namespace) -> int:
    from larmorx_validation.freesurfer import cli

    return cli.main(args)


def cmd_difftest(args: argparse.Namespace) -> int:
    from larmorx_validation.difftest import cli

    return cli.main(args)


def cmd_wrappers(args: argparse.Namespace) -> int:
    from larmorx_validation.wrappers import main as wrappers_main

    return wrappers_main(args)


def cmd_tables(args: argparse.Namespace) -> int:
    from larmorx_validation import tables

    return tables.main(args)


def cmd_reference(args: argparse.Namespace) -> int:
    from larmorx_validation import reference

    return reference.main(args)


def cmd_cleanroom_audit(args: argparse.Namespace) -> int:
    from larmorx_validation.cleanroom_audit import cli

    return cli.main(args)


def cmd_pipeline_stages(args: argparse.Namespace) -> int:
    from larmorx_validation import stages

    return stages.cmd(args)


def cmd_bench(args: argparse.Namespace) -> int:
    import importlib

    if args.suite not in BENCH_MODULES:
        raise SystemExit(f"unknown benchmark suite {args.suite!r}; choose from {BENCH_SUITES}")
    bench = importlib.import_module(f"larmorx_validation.bench.{BENCH_MODULES[args.suite]}")
    return bench.main(args)


def cmd_figures(args: argparse.Namespace) -> int:
    from larmorx_validation import figures

    return figures.main(args)


def cmd_evidence(args: argparse.Namespace) -> int:
    from larmorx_validation import evidence
    from larmorx_validation.parity import afni_versions, fsl_versions, python_versions

    # The resample-series evidence runs its originals in the newest Python environment (the
    # step's panels run the shared one's interpreter themselves).
    python_versions.reexec(args, (args.tool,))
    afni_versions.apply(args)
    fsl_versions.apply(args)

    return evidence.main(args)


def main(argv: Sequence[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="python -m larmorx_validation")
    sub = parser.add_subparsers(dest="command", required=True)
    p = sub.add_parser("parity", help="compare larmorx with a reference implementation")
    p.add_argument("suite", choices=PARITY_SUITES)
    p.add_argument(
        "--tier",
        default="smoke",
        choices=("smoke", "standard", "full", "panel"),
        help="smoke, standard and full each include the tiers before them; panel runs the data "
        "panel's cases alone (fMRIPrep's calls on every oracle run, the panel's images)",
    )
    p.add_argument(
        "--case",
        help="only cases whose id this regular expression matches (a plain text: the ids that "
        "contain it)",
    )
    p.add_argument("--out", help="write <suite>.md and <suite>.json to this directory")
    p.add_argument(
        "--allow-none",
        action="store_true",
        help="a run that has no case, or whose every case is skipped, ends with status 0 and "
        "writes its record (without this: status 4 and no record)",
    )
    p.add_argument(
        "--jobs",
        type=int,
        default=1,
        help="run the cases in this many worker processes (each case's own thread counts are "
        "unchanged; use on a machine with the cores to spare, never for benchmarks)",
    )
    p.add_argument(
        "--implementation",
        default="original",
        choices=("original", "replica"),
        help="the clean-room original or the bit-exact replica (the AFNI replicas are part of "
        "larmorx since 2026-10-29 and run in-process; the FSL replicas are the larmorx-nc "
        "program, which larmorx runs as a separate process)",
    )
    p.add_argument(
        "--oracle-cache",
        choices=("use", "refresh", "off"),
        default=None,
        help="the original programs' runs: 'use' the oracle cache (the default; a run missing "
        "from it runs and is stored), 'refresh' (run every cacheable run again and compare it "
        "with its entry: a difference is a finding and fails the command), or 'off' "
        "(LARMORX_ORACLE_CACHE_MODE; the cache is LARMORX_ORACLE_CACHE, else "
        "<workspace>/oracles/cache; docs/validation/oracle-cache.md)",
    )
    from larmorx_validation.parity import afni_versions, fsl_versions, python_versions

    afni_versions.add_argument(p)
    fsl_versions.add_argument(p)
    python_versions.add_argument(p)
    p.set_defaults(func=cmd_parity)
    oc = sub.add_parser(
        "oracle-cache",
        help="the oracle-output cache: verify entries by running them again, confirm runs "
        "above one thread, statistics, disputes",
    )
    from larmorx_validation.oracle_cache.cli import add_arguments as oracle_arguments

    oracle_arguments(oc)
    oc.set_defaults(func=cmd_oracle_cache)
    fr = sub.add_parser(
        "freesurfer-replay",
        help="FreeSurfer's recorded reference runs: rebuild the subject directory before a step, "
        "replay the step (FreeSurfer's program through the oracle cache, or another), compare "
        "FreeSurfer's files provenance aside",
    )
    from larmorx_validation.freesurfer.cli import add_arguments as freesurfer_arguments

    freesurfer_arguments(fr)
    fr.set_defaults(func=cmd_freesurfer_replay)
    dtp = sub.add_parser(
        "difftest",
        help="differential random testing: random valid inputs and options through each original "
        "program and larmorx, differences shrunk (docs/validation/difftest.md)",
    )
    from larmorx_validation.difftest.cli import add_arguments as difftest_arguments

    difftest_arguments(dtp)
    dtp.set_defaults(func=cmd_difftest)
    tb = sub.add_parser(
        "tables",
        help="write the tables that repeat the records' facts (README, the validation index, the "
        "site's status) from validation/tools.toml and the records; --check fails on a difference",
    )
    from larmorx_validation.tables import add_arguments as tables_arguments

    tables_arguments(tb)
    tb.set_defaults(func=cmd_tables)
    wr = sub.add_parser(
        "wrappers",
        help="write the Python functions of FreeSurfer's programs and their pages from "
        "validation/wrappers/; --check fails on a difference (larmorx_validation.wrappers)",
    )
    wr.add_argument("--check", action="store_true", help="write nothing; fail on a difference")
    wr.add_argument("--draft", metavar="PROGRAM", help="begin a program's description from its specification")  # fmt: skip
    wr.set_defaults(func=cmd_wrappers)
    rf = sub.add_parser(
        "reference",
        help="write the programs' reference pages of the documentation site from docs/api/ and "
        "the code, checking each API page against the code (larmorx_validation.reference)",
    )
    from larmorx_validation.reference import add_arguments as reference_arguments

    reference_arguments(rf)
    rf.set_defaults(func=cmd_reference)
    ca = sub.add_parser(
        "cleanroom-audit",
        help="the clean-room audit: every agent's access log from the session transcripts "
        "(private outputs; docs/validation/clean-room-audit.md)",
    )
    from larmorx_validation.cleanroom_audit.cli import add_arguments as audit_arguments

    audit_arguments(ca)
    ca.set_defaults(func=cmd_cleanroom_audit)
    b = sub.add_parser("bench", help="benchmark larmorx against reference implementations")
    b.add_argument("suite", choices=BENCH_SUITES)
    b.add_argument("--tier", default="full", choices=("smoke", "standard", "full"))
    b.add_argument("--repeats", type=int, default=5)
    b.add_argument(
        "--threads",
        type=int,
        nargs="+",
        default=[1, 4, 0],
        help="thread counts for larmorx (0 = all)",
    )
    b.add_argument("--out", help="write <suite>.md and <suite>.json to this directory")
    b.add_argument(
        "--quick", action="store_true", help="fewer files and repeats (for CI smoke runs)"
    )
    b.set_defaults(func=cmd_bench)
    st = sub.add_parser(
        "pipeline-stages",
        help="compare larmorx with an fMRIPrep oracle run, stage by stage, on fMRIPrep's own "
        "inputs and parameters",
    )
    from larmorx_validation.stages import add_arguments

    add_arguments(st)
    st.set_defaults(func=cmd_pipeline_stages)
    pr = sub.add_parser(
        "prep",
        help="compare larmorprepx with the recorded fMRIPrep runs, step by step, each step on "
        "fMRIPrep's own input",
    )
    from larmorx_validation import prep

    prep.add_arguments(pr)
    pr.set_defaults(func=prep.cmd)
    fg = sub.add_parser(
        "figures",
        help="draw a tool's figures (records, benchmarks, real outputs) for the documentation site",
    )
    fg.add_argument("tool", help="a tool (larmorx_validation.figures.TOOLS) or 'all'")
    fg.add_argument("--out", required=True, help="write <tool>/<figure>-<theme>.svg and .json here")
    fg.add_argument(
        "--cache",
        help="the figures cache (default: LARMORX_FIGURES_CACHE, else the workspace's "
        "oracles/figures-cache)",
    )
    fg.add_argument("--only", nargs="+", help="only these figures (their names)")
    fg.add_argument(
        "--no-compute",
        action="store_true",
        help="never compute a missing cache entry: skip the figures that need one",
    )
    fg.set_defaults(func=cmd_figures)
    ev = sub.add_parser(
        "evidence",
        help="export a tool's validation evidence (worked examples, metrics, verdicts, cases) "
        "for the documentation site's interactive pages",
    )
    ev.add_argument(
        "tool",
        help="a tool (larmorx_validation.evidence.TOOLS), 'summary', 'panel' (the Data panel "
        "page), 'all', 'sizes' (the published site's size per page, against the budgets) or "
        "'commits' (the commits the site and the records name that nobody else can look up)",
    )
    ev.add_argument("--site", required=True, help="the documentation site's checkout")
    ev.add_argument(
        "--cache",
        help="the figures cache (default: LARMORX_FIGURES_CACHE, else the workspace's "
        "oracles/figures-cache)",
    )
    ev.add_argument(
        "--no-compute",
        action="store_true",
        help="never compute a missing cache entry: skip the tools that need one",
    )
    afni_versions.add_argument(ev)
    fsl_versions.add_argument(ev)
    python_versions.add_argument(ev)
    ev.set_defaults(func=cmd_evidence)
    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
