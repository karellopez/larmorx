# SPDX-License-Identifier: Apache-2.0
"""larmorx needs no more memory than the original program for the same call (user,
2026-10-25: "we should fix the memory problem"): each ANTs image program and larmorx's command
(``python -m larmorx ants <program>``, what the ``larmorx`` console script runs) on the same
mid-size case, each process's peak resident memory from ``/usr/bin/time -v``, larmorx in both
D13 modes; its output bit-identical to ANTs' in ``reproduce`` (N4BiasFieldCorrection's and
DenoiseImage's to ANTs with correctly rounded maths preloaded, the build their records compare
with; ``validation/investigations/difftest/memory_pair.py`` measures any call by hand). FSL's
BET programs likewise, against the ``larmorx-nc`` replica (``BET_CASES``), and FLIRT's, FAST's,
topup's and applytopup's, fslmaths' and fslstats' (``FLIRT_CASES``, ``FAST_CASES``,
``TOPUP_CASES``, ``AVW_CASES``), and their clean-room originals (``ORIGINAL_*_CASES``:
fslmaths' and fslstats' since 2026-11-03); prelude's replica (``PRELUDE_CASES``, 2026-11-06) and clean-room original
(``ORIGINAL_PRELUDE_CASES``, 2026-11-06); tedana's t2smap against the ``larmorx-gpl`` replica
(``T2SMAP_CASES``, 2026-11-08) and its clean-room original (``T2SMAP_ORIGINAL_CALLS``,
2026-11-11); FreeSurfer's ``talairach_avi`` and ``mri_ca_register`` against their clean rooms
(2026-12-22); FreeSurfer's ``mri_normalize`` against the ``larmorx-freesurfer`` replica
(``MRI_NORMALIZE_CASES``, 2026-11-19), ``mri_binarize`` (``MRI_BINARIZE_CASES``, 2026-11-21),
``mri_convert`` (``MRI_CONVERT_CASES``, 2026-11-21), ``mri_segstats`` (``MRI_SEGSTATS_CASES``,
2026-11-22), ``mri_info`` (``MRI_INFO_CASES``, 2026-11-22), ``mris_calc`` (``MRIS_CALC_CASES``,
2026-11-22), ``mri_add_xform_to_header`` (``MRI_ADD_XFORM_CASES``, 2026-11-22), ``mri_make_uchar``
(``MRI_MAKE_UCHAR_CASES``, 2026-11-22), ``lta_convert`` (``LTA_CONVERT_CASES``, 2026-11-22),
``mri_robust_register`` (``MRI_ROBUST_REGISTER_CASES``, 2026-11-22), ``mri_robust_template``
(``MRI_ROBUST_TEMPLATE_CASES``, 2026-11-24), ``mri_mask``
(``MRI_MASK_CASES``, 2026-11-22), ``mri_cc`` (``MRI_CC_CASES``, ``MRI_CC_WM_CASES``, 2026-11-23), ``fs_temp_file``
(``FS_TEMP_FILE_CASES``, 2026-11-22), ``getfullpath`` (``GETFULLPATH_CASES``, 2026-11-22) and
``mri_vol2vol`` (``MRI_VOL2VOL_CASES``, 2026-11-23; its morph and ``--gcam`` on the classic
recording, relay 54), ``mri_concat`` (``MRI_CONCAT_CASES``, 2026-11-23), ``mri_label2vol``
(``MRI_LABEL2VOL_CASES``, 2026-11-24: ``defect2seg``'s two calls, the first that read a surface;
``--new-aseg2vol`` and ``--fill-ribbon`` from relay 57 of track A),
``mri_segment`` (``MRI_SEGMENT_CASES``, 2026-11-24), ``mri_edit_wm_with_aseg``
(``MRI_EDIT_WM_WITH_ASEG_CASES``, 2026-11-24), the tcsh scripts ``seg2cc`` and ``mergeseg``
(``SCRIPT_CASES``, 2026-11-24), ``mri_pretess`` (``MRI_PRETESS_CASES``, 2026-11-24) and
``mri_fill`` (``MRI_FILL_CASES``, 2026-11-25), ``mri_coreg`` (``MRI_COREG_CASES``, 2026-11-25),
``AntsN4BiasFieldCorrectionFs`` (``ANTS_N4_CASES``, 2026-11-30), ``AntsDenoiseImageFs``
(``ANTS_DENOISE_CASES``, 2026-12-06: the denoiser's padded images held in slabs), the tcsh script
``mri_nu_correct.mni`` (``NU_CORRECT_CASES``, 2026-12-10), ``mri_em_register``
(``MRI_EM_REGISTER_CASES``, 2026-12-10: recon-all's two calls on 8 threads), ``mri_ca_normalize``
(``MRI_CA_NORMALIZE_CASES``, 2026-12-13: recon-all's call, one thread; 2026-12-15 the same with a morph), ``mri_ca_register``
(``MRI_CA_REGISTER_CASES``, 2026-12-14: recon-all's call with a short schedule on 8 threads; 2026-12-21, the same
with ``-align``),
``mri_tessellate`` (``MRI_TESSELLATE_CASES``, 2026-12-15: recon-all's two calls on the filled
volume, one thread), ``mris_extract_main_component`` (``MRIS_EXTRACT_MAIN_COMPONENT_CASES``,
2026-12-16: recon-all's two calls on the surfaces ``mri_tessellate`` wrote, one thread), ``mris_smooth``
(``MRIS_SMOOTH_CASES``, track D's relay 66, 2026-12-16: recon-all's two calls on ds000005's surfaces,
one thread), ``mris_defects_pointset`` (``MRIS_DEFECTS_POINTSET_CASES``,
2026-12-16: ``defect2seg``'s two calls on ds000005's files, one thread), ``mri_label2label``
(``MRI_LABEL2LABEL_CASES``, 2026-12-20: recon-all's ``fsaverage`` mapping and ``--label-cortex`` on
the recorded heads' files, one thread; a source mask and ``--baryfill``, relay 67), ``defect2seg``
(``DEFECT2SEG_CASES``, 2026-12-20: recon-all's call on ds000005's classic files, one thread),
``mris_remove_intersection`` (``MRIS_REMOVE_INTERSECTION_CASES``, 2026-12-20: recon-all's call on
two classic recordings, one with intersections no smoothing removes, one thread), ``mris_euler_number``
(``MRIS_EULER_NUMBER_CASES``, 2026-12-20: recon-all's call on two classic recordings and ``-p`` on
one, one thread), ``mris_remesh`` (``MRIS_REMESH_CASES``, 2026-12-20: recon-all's call on two
classic recordings, one thread), ``mris_fix_topology`` (``MRIS_FIX_TOPOLOGY_CASES``, 2026-12-21:
recon-all's call on ds000005's right hemisphere, one thread), ``mri_ca_label`` (``MRI_CA_LABEL_CASES``,
2026-12-22: recon-all's call with small windows and one Gibbs pass, 4 threads), ``mris_register``
(2026-12-22: recon-all's call on ds000005's left hemisphere with one step a round, one thread),
``mri_seg_diff`` (``MRI_SEG_DIFF_CASES``, 2026-12-23: recon-all's two calls after an edit, one thread),
``mri_diff``, ``mri_fuse_segmentations`` and ``mri_compile_edits`` (``LONGITUDINAL_CASES``, 2026-12-23: on
ds000005's own volumes, one thread).

The allowance is the user's rule of 2026-10-27, "similar" memory: at most ``RATIO`` times the
original's peak plus a fixed cost (a 16-voxel call needs 20 MiB in larmorx, 18 in ANTs;
``docs/findings/ants-image-programs.md``, ``ants-n4.md`` and ``ants-denoise.md``, "Memory"; the
decision log, 2026-10-27). Since 2026-10-30 (the user: "python has it on memory initialization, so
we should count this separately") a call through the Python entry point (``python -m larmorx``,
every call of this file) has as its fixed cost the peak of ``python -m larmorx --version``
measured the same way, in the same environment (:func:`entry_peak`: the interpreter's start-up
and larmorx's Rust core, about 14 MiB here); a call of the standalone binary keeps
``OVERHEAD_MIB`` (:func:`allowance`).

The originals' peaks come from the oracle-output cache (since 2026-11-02, the user: "Didnt we
agreed on running oracles once and then larmorx program everytime?"): the first time each call
of an original runs three times (the cache's confirmation runs, its output places emptied before
each), its peak kept in its entry for this machine and its outputs stored; afterwards the call is
served, its outputs replayed and its peak the median of the three, and only larmorx runs
(:func:`_original_peak`; ``--oracle-cache refresh`` measures again, ``off`` measures every time).

A call measured within ``RECHECK_MIB`` (1 MiB) of its allowance, or above it, runs five times
with the entry point beside it, and the pair of the median difference decides (:func:`larmorx_peak`,
2026-11-16): a peak through the entry point varies by about 1 MiB from run to run, more than the
10 % of a small original's peak, so a single pair failed now and then without any change of
larmorx; the rule's allowance is the same.
"""

from __future__ import annotations

import os
import re
import shutil
import statistics
import subprocess
import sys
from pathlib import Path

import pytest

nib = pytest.importorskip("nibabel")
np = pytest.importorskip("numpy")
programs = pytest.importorskip("larmorx_validation.parity.ants_programs")
oracle_cache = pytest.importorskip("larmorx_validation.oracle_cache")

#: The constant the standalone ``larmorx`` binary may need beyond the original (MiB): the gzip
#: writer's two blocks per worker and the runtime's own.
OVERHEAD_MIB = 8.0
#: larmorx's peak may be this many times the original's, plus the fixed cost (:func:`allowance`).
RATIO = 1.10

CASES = [
    ("ResampleImageBySpacing", "128x128x64", "2,2,2", "3 {in} {out} 0.5 0.5 0.5"),
    ("ResampleImage", "128x128x64", "2,2,2", "3 {in} {out} 0.8x0.8x0.8 0 0"),
    ("ThresholdImage", "256x256x128", "1,1,1", "3 {in} {out} 20 60"),
    ("SmoothImage", "256x256x128", "1,1,1", "3 {in} 1.5 {out}"),
    ("MultiplyImages", "256x256x128", "1,1,1", "3 {in} 2.5 {out}"),
    ("ImageMath", "256x256x128", "1,1,1", "3 {out} m {in} {in}"),
    ("ImageMath", "256x256x128", "1,1,1", "3 {out} ME {in} 1"),
    ("ImageMath", "256x256x128", "1,1,1", "3 {out} GD {in} 1"),
    ("ImageMath", "256x256x128", "1,1,1", "3 {out} GE {in} 1"),
    ("ImageMath", "256x256x128", "1,1,1", "3 {out} TruncateImageIntensity {in} 0.01 0.999 256"),
    ("ImageMath", "256x256x128", "1,1,1", "3 {out} HistogramMatch {in} {in} 128 10"),
    ("ImageMath", "256x256x128", "1,1,1", "3 {out} NeighborhoodStats {in} 0 1"),
    ("ImageMath", "256x256x128", "1,1,1", "3 {out} MostLikely 0.2 {in} {in} {in}"),
    ("ImageMath", "256x256x128", "1,1,1", "3 {out} stack {in} {in} {in}"),
    ("ImageMath", "256x256x128", "1,1,1", "4 {out} TimeSeriesAssemble 2 0 {in} {in} {in}"),
    (
        "N4BiasFieldCorrection",
        "128x128x96",
        "1.5,1.5,1.5",
        "-d 3 -i {in} -o {out} -s 2 -c [20x20,0]",
    ),
    (
        "N4BiasFieldCorrection",
        "128x128x96",
        "1.5,1.5,1.5",
        "-d 3 -i {in} -o {out} -s 4 -c [20x20,0]",
    ),
    ("DenoiseImage", "96x96x64", "2,2,2", "-d 3 -i {in} -o {out}"),
    # The data panel's re-validation (2026-10-26): B-spline coefficients of a large input (their
    # z columns were all held at once), and strided axes of short rows (their task list was
    # 16 bytes per row piece for the whole image: a 588-volume series' SmoothImage).
    ("ResampleImage", "192x224x160", "1,1,1", "3 {in} {out} 2x2x2 0 4"),
    ("SmoothImage", "16x1024x1024", "1,1,1", "3 {in} 1.5 {out}"),
]

#: The programs whose records compare with ANTs built with correctly rounded maths (their
#: ``expf``, ``logf`` and ``exp``): ANTs runs with CORE-MATH preloaded for them.
CORRECTLY_ROUNDED = {"N4BiasFieldCorrection", "DenoiseImage"}


def _peak(cmd: list[str], env: dict[str, str], cwd: Path | None = None) -> tuple[int, float]:
    code, mib, _ = _peak_run(cmd, env, cwd)
    return code, mib


def _peak_run(
    cmd: list[str], env: dict[str, str], cwd: Path | None = None
) -> tuple[int, float, str]:
    """``cmd``'s exit status, peak (MiB) and standard output."""
    return _peak_streams(cmd, env, cwd)[:3]


def _peak_streams(
    cmd: list[str], env: dict[str, str], cwd: Path | None = None
) -> tuple[int, float, str, str]:
    """:func:`_peak_run` and the standard error (``/usr/bin/time``'s report at its end)."""
    p = subprocess.run(
        ["/usr/bin/time", "-v", *cmd], capture_output=True, text=True, env=env, cwd=cwd, check=False
    )
    m = re.search(r"Maximum resident set size \(kbytes\): (\d+)", p.stderr)
    assert m, p.stderr[-400:]
    return p.returncode, int(m.group(1)) / 1024, p.stdout, p.stderr


def _emptier(d: Path):
    """Empties ``d`` (an original's output place) before a repeated measuring run."""

    def empty() -> None:
        shutil.rmtree(d)
        d.mkdir()

    return empty


def _original_peak(
    cmd: list[str],
    env: dict[str, str],
    family: str,
    reset,
    cwd: Path | None = None,
    volatile: tuple[str, ...] = (),
    formats: str = "",
) -> tuple[int, float]:
    """An original program's exit status and peak (MiB), through the oracle-output cache: served
    (the median of the peaks its entry keeps for this machine; its outputs replayed), or run
    under ``/usr/bin/time``, the first time three times (``reset`` empties its output place before
    each repeat, so each run starts alike), a run the cache never stores once; ``volatile``: what
    its messages hold that changes from run to run (tedana's progress bars); ``formats``: how its
    files are compared with its entry (``"freesurfer"``: FreeSurfer's provenance left out)."""
    code, mib, _ = _original_run(cmd, env, family, reset, cwd, volatile, formats)
    return code, mib


def _original_run(
    cmd: list[str],
    env: dict[str, str],
    family: str,
    reset,
    cwd: Path | None = None,
    volatile: tuple[str, ...] = (),
    formats: str = "",
) -> tuple[int, float, str]:
    """:func:`_original_peak` with the original's standard output."""
    policy = oracle_cache.Policy(threads=1, family=family, volatile=volatile, formats=formats)
    peaks = []
    for n in range(3):
        if n:
            reset()
        done = oracle_cache.run(
            cmd, env=env, cwd=cwd, policy=policy, runner="memory-peak", peak=True
        )
        if done.cached:
            return done.returncode, done.peak_mib, done.stdout
        peaks.append(done.peak_mib)
        if done.returncode != 0 or done.peaks_kept in (0, 3):
            break
    return done.returncode, statistics.median(peaks), done.stdout


def entry_peak(env: dict[str, str], cwd: Path | None = None) -> float:
    """The peak (MiB) of ``python -m larmorx --version`` in ``env``, measured as the calls are:
    the Python entry point's fixed cost (the interpreter's start-up and larmorx's Rust core),
    which every call through it pays whatever its work (user, 2026-10-30)."""
    code, mib = _peak([sys.executable, "-m", "larmorx", "--version"], env, cwd)
    assert code == 0
    return mib


def allowance(original_mib: float, entry_mib: float | None = None) -> float:
    """The most larmorx's call may need (MiB): ``RATIO`` times the original's peak, plus the
    Python entry point's fixed cost for a call through it (``entry_mib``, :func:`entry_peak`),
    or ``OVERHEAD_MIB`` for the standalone binary (``entry_mib`` ``None``)."""
    return RATIO * original_mib + (OVERHEAD_MIB if entry_mib is None else entry_mib)


#: A call whose first measurement is within this many MiB of the allowance, or above it, is
#: measured again (:func:`larmorx_peak`). A peak through the Python entry point varies from run to
#: run by about 1 MiB in steps of 0.25 MiB (2026-11-16, the main machine, FLIRT's ``extracttxt`` in
#: the environment of its test, 150 pairs: ``python -m larmorx --version`` 14.50 to 15.50 MiB, the
#: call 15.50 to 16.75, their difference 0.50 to 2.00 MiB, each at most 0.75 from the typical 1.25),
#: so a call whose typical peak is this close to the allowance passes or fails it by chance: FSL's
#: 1.75 MiB allows ``extracttxt`` 1.925 MiB beyond the entry point, and 2 pairs in 150 failed it
#: (``validation/investigations/memory-small-calls/``).
RECHECK_MIB = 1.0
#: The pairs of runs of a call measured again (:data:`RECHECK_MIB`).
REPEATS = 5


def larmorx_peak(
    cmd: list[str],
    env: dict[str, str],
    cwd: Path | None,
    original_mib: float,
    reset=None,
) -> tuple[int, float, float, str]:
    """larmorx's call ``cmd`` through the Python entry point: its exit status, its peak (MiB),
    the entry point's peak (:func:`entry_peak`, in the same environment and folder) and its
    standard output. The entry point and the call run once, in a pair; when the call's peak is
    within :data:`RECHECK_MIB` of the allowance (:func:`allowance` of ``original_mib`` and the
    entry point's peak) or above it, the pair runs again until there are :data:`REPEATS`, ``reset``
    emptying the call's output place before each repeat so each run starts alike, and the peaks
    are those of the pair whose difference (the call's less the entry point's) is the median of
    the pairs': no pair in 30 blocks of five failed ``extracttxt``, against 2 in 150 single pairs;
    the least peak of each side, tried first, still failed 1 block of three in 50 (the entry
    point's low peaks are more frequent than the call's). The allowance is the rule's as it was: a
    call whose typical peak is above it is above it in the median too. The exit status and the
    outputs are those of the last run (every run must give the same exit status)."""
    pairs: list[tuple[float, float]] = []
    codes: list[int] = []
    out = ""
    while True:
        if pairs and reset is not None:
            reset()
        entry = entry_peak(env, cwd)
        code, mib, out = _peak_run(cmd, env, cwd)
        codes.append(code)
        pairs.append((mib, entry))
        if len(pairs) == 1 and mib <= allowance(original_mib, entry) - RECHECK_MIB:
            break
        if len(pairs) == REPEATS:
            break
    assert len(set(codes)) == 1, f"{cmd[3:5]}: exit statuses {codes} from run to run"
    mib, entry = sorted(pairs, key=lambda p: p[0] - p[1])[len(pairs) // 2]
    return codes[-1], mib, entry, out


@pytest.mark.parametrize(("program", "size", "spacing", "args"), CASES)
def test_larmorx_needs_no_more_memory_than_ants(tmp_path, program, size, spacing, args):
    if programs.ants_bin() is None or not (programs.ants_bin() / program).is_file():
        pytest.skip("the ANTs 2.6.5 oracle was not found")
    if not Path("/usr/bin/time").is_file() or shutil.which("python") is None:
        pytest.skip("/usr/bin/time was not found")
    shape = [int(x) for x in size.split("x")]
    n = int(np.prod(shape))
    data = ((np.arange(n, dtype=np.int64) * 7919) % 1000).astype(np.float32) / 10.0
    inp = tmp_path / "in.nii.gz"
    nib.save(
        nib.Nifti1Image(
            data.reshape(shape, order="F"),
            np.diag([*(float(s) for s in spacing.split(",")), 1.0]),
        ),
        str(inp),
    )
    env = {**os.environ, "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": "1", "OMP_NUM_THREADS": "1"}
    words = args.split()

    def argv(out: Path) -> list[str]:
        return [w.format(**{"in": inp, "out": out}) for w in words]

    a_out = tmp_path / "ants.nii.gz"
    ants_env = dict(env)
    if program in CORRECTLY_ROUNDED:
        lib = programs.crmath_preload()
        if lib is None:
            pytest.skip("libcrmath.so (scripts/build_crmath_preload.sh) was not found")
        ants_env["LD_PRELOAD"] = str(lib)
    code, ants_mib = _original_peak(
        [str(programs.ants_bin() / program), *argv(a_out)],
        ants_env,
        "itk",
        lambda: a_out.unlink(missing_ok=True),
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        out = tmp_path / f"larmorx-{mode}.nii.gz"
        l_env = {**env, "LARMORX_UPSTREAM_DEFECTS": mode}
        code, mib, entry, _ = larmorx_peak(
            [sys.executable, "-m", "larmorx", "ants", program, *argv(out)],
            l_env,
            None,
            ants_mib,
            lambda p=out: p.unlink(missing_ok=True),
        )
        assert code == 0
        print(f"{program} ({mode}): larmorx {mib:.1f} MiB, ANTs {ants_mib:.1f}, entry {entry:.1f}")
        assert mib <= allowance(ants_mib, entry), (
            f"{program} ({mode}): larmorx {mib:.0f} MiB, ANTs {ants_mib:.0f} MiB, "
            f"the entry point {entry:.1f} MiB"
        )
        if mode == "reproduce":
            a = np.asarray(nib.load(a_out).dataobj)
            b = np.asarray(nib.load(out).dataobj)
            assert a.tobytes() == b.tobytes(), program


#: FSL's BET programs (FSL 6.0.7.23, ``~/fsl-6.0.7.23``) against larmorx's command (``python -m larmorx
#: fsl <tool>``, which runs the ``larmorx-nc`` replica as a separate process; ``/usr/bin/time``
#: reports the larger of the two processes): bet2 with each output, bet's ``-R`` (bet2 run
#: repeatedly, fslstats) and ``-F`` (a 4D series: fslroi, bet2, fslmaths ``-mas``), betsurf on
#: bet2's surface. ``{in}``: a head of 160 x 192 x 160 voxels; ``{in4d}``: 30 volumes of a smaller
#: one, stored as int16; ``{mesh}``: FSL's bet2 surface of ``{in}``; ``{mat}``: an identity.
#: bet's ``-S``, ``-B`` and ``-A2`` and standard_space_roi ``-b`` (2026-11-04: FLIRT to FSL's
#: MNI152_T1_2mm, standard_space_roi, FAST, fslmaths, fslstats, betsurf, every program in the
#: replica's process, one after the other) on the suite's 96 x 112 x 84 head ``{head}`` and its
#: T2-like contrast ``{head2}`` (FSL's standard images from ``$FSLDIR/data``, as FSL reads them).
#: Every output (images decompressed) is FSL's byte for byte in ``reproduce``.
BET_CASES = [
    ("bet2", "{in} out -m"),
    ("bet2", "{in} out -m -s -o -e"),
    ("bet", "{in} out -R -m"),
    ("bet", "{in4d} out -F"),
    ("betsurf", "--t1only -m -s {in} {mesh} {mat} out"),
    # standard_space_roi (its original since 2026-11-05, every program in its process, one
    # after the other) and fslroi (a box and volumes of the int16 series)
    ("standard_space_roi", "{head} out -b"),
    ("fslroi", "{in4d} out 10 30 12 30 5 30 2 20"),
    # bet -S, -B, -A2 (the original's since 2026-11-05, its programs in its process, one after
    # the other as the script runs them)
    ("bet", "{head} out -S -m"),
    ("bet", "{head} out -B"),
    ("bet", "{head} out -A2 {head2}"),
]
#: Calls measured for the replica alone: none since 2026-11-05 (the clean-room catch-up wrote
#: bet -S, -B, -A, -A2's original).
REPLICA_ONLY_BET_CASES: list[tuple[str, str]] = []


def _bet_inputs(tmp: Path, fb) -> dict[str, Path]:
    head, _ = fb._head(fb.T1_LEVELS, 1, shape=(160, 192, 160))
    paths = {"in": fb._save(head.astype(np.float32), tmp / "head.nii.gz")}
    small, _ = fb._head(fb.T1_LEVELS, 2)
    series = np.stack([small * (1.0 + 0.01 * t) for t in range(30)], axis=-1)
    paths["in4d"] = fb._save(np.round(series).astype(np.int16), tmp / "series.nii.gz")
    t1, _ = fb._head(fb.T1_LEVELS, 1)
    t2, _ = fb._head(fb.T2_LEVELS, 2)
    paths["head"] = fb._save(t1, tmp / "head1.nii.gz")
    paths["head2"] = fb._save(t2, tmp / "head2.nii.gz")
    prep = tmp / "prep"
    prep.mkdir()
    p = oracle_cache.run(
        [str(fb.fsl_dir() / "bin" / "bet2"), str(paths["in"]), "t1", "-e", "-n"],
        cwd=prep,
        env=fb.environment(),
        policy=oracle_cache.Policy(threads=1, family="fsl"),
        runner="memory-peak",
    )
    assert p.returncode == 0, p.stderr
    paths["mesh"] = prep / "t1_mesh.vtk"
    paths["mat"] = tmp / "identity.mat"
    paths["mat"].write_text("1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 1\n", encoding="utf-8")
    return paths


def _contents(d: Path) -> dict[str, bytes]:
    import gzip

    out = {}
    for f in sorted(d.iterdir()):
        raw = f.read_bytes()
        out[f.name] = gzip.decompress(raw) if raw[:2] == b"\x1f\x8b" else raw
    return out


@pytest.mark.parametrize(("tool", "args"), BET_CASES + REPLICA_ONLY_BET_CASES)
def test_larmorx_needs_no_more_memory_than_fsl(tmp_path, tool, args):
    fb = pytest.importorskip("larmorx_validation.parity.fsl_bet")
    if fb.fsl_dir() is None:
        pytest.skip("FSL (~/fsl-6.0.7.23, LARMORX_FSLDIR) was not found")
    if fb.replica_binary() is None:
        pytest.skip("the larmorx-nc program is not built (crates-nc)")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    paths = _bet_inputs(tmp_path, fb)
    words = [w.format(**{k: str(v) for k, v in paths.items()}) for w in args.split()]
    env = {**fb.environment(), "OMP_NUM_THREADS": "1"}
    f_dir = tmp_path / "fsl"
    f_dir.mkdir()
    code, fsl_mib = _original_peak(
        [str(fb.fsl_dir() / "bin" / tool), *words], env, "fsl", _emptier(f_dir), f_dir
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {
            **env,
            "LARMORX_NC_BIN": str(fb.replica_binary()),
            "LARMORX_UPSTREAM_DEFECTS": mode,
            "PYTHONPATH": os.environ.get("PYTHONPATH", ""),
        }
        code, mib, entry, _ = larmorx_peak(
            [sys.executable, "-m", "larmorx", "fsl", tool, *words],
            l_env,
            r_dir,
            fsl_mib,
            _emptier(r_dir),
        )
        assert code == 0
        print(f"{tool} ({mode}): larmorx {mib:.1f} MiB, FSL {fsl_mib:.1f}, entry {entry:.1f}")
        assert mib <= allowance(fsl_mib, entry), (
            f"{tool} {args} ({mode}): larmorx {mib:.0f} MiB, FSL {fsl_mib:.0f} MiB, "
            f"the entry point {entry:.1f} MiB"
        )
        if mode == "reproduce":
            assert _contents(f_dir) == _contents(r_dir), f"{tool} {args}"


#: FSL's FLIRT (FSL 6.0.7.23) against ``python -m larmorx fsl flirt`` (the ``larmorx-nc``
#: replica, 2026-11-01) on ds005040's fMRIPrep pair (a 3 mm BOLD reference and the 0.8 mm T1w
#: brain): fMRIPrep's boundary-based call (``bbr.sch``, its white-matter mask) and a default
#: 12-dof call, both with ``-out``. The outputs bit-identical in ``reproduce``. FLIRT's other
#: programs that read images (part 2): avscale with the T1w's centre, rmsdiff over its mask;
#: part 3: applyxfm4D of fMRIPrep's 63-volume preprocessed BOLD series onto its reference
#: (trilinear, and spline with its coefficients per volume; the series held in its type and
#: each volume converted alone, as FSL holds it).
FLIRT_CASES = [
    (
        "bbr",
        "flirt",
        "-in {epi} -ref {t1} -out out -omat out.mat -basescale 1 -searchcost bbr -dof 6 "
        "-init {init} -schedule {bbr} -wmseg {wm}",
    ),
    ("dof12", "flirt", "-in {epi} -ref {t1} -out out -omat out.mat"),
    # no output volume: the peak is the reference's blur (each pass's input released)
    ("omat-only", "flirt", "-in {epi} -ref {t1} -omat out.mat"),
    # weights: the weighted filter's temporaries released once used
    ("inweight", "flirt", "-in {epi} -ref {t1} -inweight {epi} -nosearch -omat out.mat"),
    ("avscale-volume", "avscale", "--allparams {init} {t1}"),
    ("rmsdiff-mask", "rmsdiff", "{init} {init} {t1} {wm}"),
    (
        "applyxfm4D-trilinear",
        "applyxfm4D",
        "{bold} {epi} out {init} -singlematrix -interp trilinear",
    ),
    ("applyxfm4D-spline", "applyxfm4D", "{bold} {epi} out {init} -singlematrix -interp spline"),
]


@pytest.mark.parametrize(("name", "program", "args"), FLIRT_CASES)
def test_flirt_replica_needs_no_more_memory_than_fsl(tmp_path, name, program, args):
    fr = pytest.importorskip("larmorx_validation.parity.fsl_flirt_replica")
    if fr.replica_binary() is None:
        pytest.skip("the larmorx-nc program is not built (crates-nc)")
    if not (fr.fsldir() / "bin" / "flirt").is_file() or not Path("/usr/bin/time").is_file():
        pytest.skip("FSL 6.0.7.23 or /usr/bin/time was not found")
    src = fr._source_dir()
    node = fr._bbr_node(src) if src.is_dir() else None
    if node is None:
        pytest.skip("the ds005040 fMRIPrep oracle run was not found")
    bbr = node.parent
    paths = {
        "epi": src / "out/sub-002/func/sub-002_task-clip_run-1_desc-coreg_boldref.nii.gz",
        "t1": next((bbr / "mask_t1w_brain").glob("*_masked.nii.gz")),
        "wm": next((bbr / "wm_mask").glob("*.nii.gz")),
        "init": bbr / "lta_to_fsl" / "out.mat",
        "bbr": fr.fsldir() / "etc" / "flirtsch" / "bbr.sch",
        "bold": src / "out/sub-002/func/sub-002_task-clip_run-1_desc-preproc_bold.nii.gz",
    }
    words = [w.format(**{k: str(v) for k, v in paths.items()}) for w in args.split()]
    env = {**fr._environment({}), "OMP_NUM_THREADS": "1"}
    f_dir = tmp_path / "fsl"
    f_dir.mkdir()
    code, fsl_mib = _original_peak(
        [str(fr.fsldir() / "bin" / program), *words], env, "fsl", _emptier(f_dir), f_dir
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {
            **env,
            "LARMORX_NC_BIN": str(fr.replica_binary()),
            "LARMORX_UPSTREAM_DEFECTS": mode,
            "PYTHONPATH": os.environ.get("PYTHONPATH", ""),
        }
        code, mib, entry, _ = larmorx_peak(
            [sys.executable, "-m", "larmorx", "fsl", program, *words],
            l_env,
            r_dir,
            fsl_mib,
            _emptier(r_dir),
        )
        assert code == 0
        print(
            f"{program} {name} ({mode}): larmorx {mib:.1f} MiB, FSL {fsl_mib:.1f}, entry {entry:.1f}"
        )
        assert mib <= allowance(fsl_mib, entry), (
            f"{program} {name} ({mode}): larmorx {mib:.0f} MiB, FSL {fsl_mib:.0f} MiB, "
            f"the entry point {entry:.1f} MiB"
        )
        if mode == "reproduce":
            assert _blanked(f_dir) == _blanked(r_dir), f"{program} {name}"


#: FSL's FAST (FSL 6.0.7.23) against ``python -m larmorx fsl fast`` (the ``larmorx-nc`` replica,
#: 2026-11-02): fMRIPrep's call on ds000005's T1w brain (``{t1}``, its fMRIPrep input), the bias
#: field with both its outputs on the 2 mm MNI152NLin2009cAsym T1w (``{mni_t1}``, the suite's
#: derived input), and two channels (its T1w and T2w) with their bias fields. The outputs
#: bit-identical in ``reproduce``, but ``-p``'s probability maps: FSL never writes them outside
#: the mask (FSL-96; the replica writes 0 there in both modes).
FAST_CASES = [
    ("fmriprep", "-o out -I 0 -N -p -g -S 1 {t1}"),
    ("bias", "-o out -b -B {mni_t1}"),
    ("two-channels", "-o out -S 2 -b -B {mni_t2} {mni_t1}"),
]


@pytest.mark.parametrize(("name", "args"), FAST_CASES)
def test_fast_replica_needs_no_more_memory_than_fsl(tmp_path, name, args):
    ff = pytest.importorskip("larmorx_validation.parity.fsl_fast_replica")
    if ff.replica_binary() is None:
        pytest.skip("the larmorx-nc program is not built (crates-nc)")
    if not (ff.fsldir() / "bin" / "fast").is_file() or not Path("/usr/bin/time").is_file():
        pytest.skip("FSL 6.0.7.23 or /usr/bin/time was not found")
    calls = [(run, node) for run, node in ff.fmriprep_calls() if run == ff.SOURCE_RUN]
    t1 = ff.fmriprep_input(calls[0][0], str(calls[0][1])) if calls else None
    if t1 is None:
        pytest.skip("the ds000005 fMRIPrep oracle run was not found")
    derived = ff.inputs()
    paths = {"t1": t1, "mni_t1": derived / "mni_t1.nii.gz", "mni_t2": derived / "mni_t2.nii.gz"}
    words = [w.format(**{k: str(v) for k, v in paths.items()}) for w in args.split()]
    env = {**ff._environment({}), "OMP_NUM_THREADS": "1"}
    f_dir = tmp_path / "fsl"
    f_dir.mkdir()
    code, fsl_mib = _original_peak(
        [str(ff.fsldir() / "bin" / "fast"), *words], env, "fsl", _emptier(f_dir), f_dir
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {
            **env,
            "LARMORX_NC_BIN": str(ff.replica_binary()),
            "LARMORX_UPSTREAM_DEFECTS": mode,
            "PYTHONPATH": os.environ.get("PYTHONPATH", ""),
        }
        code, mib, entry, _ = larmorx_peak(
            [sys.executable, "-m", "larmorx", "fsl", "fast", *words],
            l_env,
            r_dir,
            fsl_mib,
            _emptier(r_dir),
        )
        assert code == 0
        print(f"fast {name} ({mode}): larmorx {mib:.1f} MiB, FSL {fsl_mib:.1f}, entry {entry:.1f}")
        assert mib <= allowance(fsl_mib, entry), (
            f"fast {name} ({mode}): larmorx {mib:.0f} MiB, FSL {fsl_mib:.0f} MiB, "
            f"the entry point {entry:.1f} MiB"
        )
        if mode == "reproduce":
            fsl, ours = _blanked(f_dir), _blanked(r_dir)
            for files in (fsl, ours):
                for key in [k for k in files if "_prob_" in k]:
                    del files[key]
            assert fsl == ours, f"fast {name}"


#: FSL's topup and applytopup (FSL 6.0.7.23) against ``python -m larmorx fsl topup`` and
#: ``applytopup`` (the ``larmorx-nc`` replicas, 2026-11-03): fMRIPrep's topup call on ds005040's
#: pair (``{pair}``, sdcflows' ``b02b0.cnf``, every output), and applytopup's least-squares
#: restoration, Jacobian modulation and variational-Bayes restoration across slices of the
#: half-resolution pair (``{half_up}``, ``{half_dn}``) with the suite's topup outputs (``{tu}``).
#: The outputs bit-identical in ``reproduce``.
TOPUP_CASES = [
    (
        "fmriprep",
        "topup",
        "--config={cnf} --datain={acq} --imain={pair} --out=base --iout=corrected --fout=field "
        "--jacout=jac --logout=topup.log --rbmout=xfm --dfout=warpfield",
    ),
    (
        "lsr",
        "applytopup",
        "--imain={half_up},{half_dn} --inindex=1,2 --datain={acq} --topup={tu} --out=hifi",
    ),
    (
        "jac",
        "applytopup",
        "--imain={half_up} --inindex=1 --datain={acq} --topup={tu} --out=hifi --method=jac",
    ),
    (
        "vb3d",
        "applytopup",
        "--imain={half_up},{half_dn} --inindex=1,2 --datain={acq} --topup={tu} --out=hifi "
        "--method=vb3D",
    ),
]


@pytest.mark.parametrize(("name", "program", "args"), TOPUP_CASES)
def test_topup_replica_needs_no_more_memory_than_fsl(tmp_path, name, program, args):
    ft = pytest.importorskip("larmorx_validation.parity.fsl_topup_replica")
    if ft.replica_binary() is None:
        pytest.skip("the larmorx-nc program is not built (crates-nc)")
    if not (ft.fsldir() / "bin" / program).is_file() or not Path("/usr/bin/time").is_file():
        pytest.skip("FSL 6.0.7.23 or /usr/bin/time was not found")
    if ft._source_node() is None:
        pytest.skip("the ds005040 fMRIPrep oracle run was not found")
    derived = ft.inputs()
    ft.applytopup_inputs()
    paths = {
        "cnf": ft.workspace() / ft.SDCFLOWS_CONFIG,
        "acq": derived / "acq.txt",
        "pair": derived / "pair.nii.gz",
        "half_up": derived / "half_up.nii.gz",
        "half_dn": derived / "half_dn.nii.gz",
        "tu": ft.topup_outputs("y") / "tu",
    }
    words = [w.format(**{k: str(v) for k, v in paths.items()}) for w in args.split()]
    env = {**ft._environment({}), "OMP_NUM_THREADS": "1"}
    f_dir = tmp_path / "fsl"
    f_dir.mkdir()
    code, fsl_mib = _original_peak(
        [str(ft.fsldir() / "bin" / program), *words], env, "fsl", _emptier(f_dir), f_dir
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {
            **env,
            "LARMORX_NC_BIN": str(ft.replica_binary()),
            "LARMORX_UPSTREAM_DEFECTS": mode,
            "PYTHONPATH": os.environ.get("PYTHONPATH", ""),
        }
        code, mib, entry, _ = larmorx_peak(
            [sys.executable, "-m", "larmorx", "fsl", program, *words],
            l_env,
            r_dir,
            fsl_mib,
            _emptier(r_dir),
        )
        assert code == 0
        print(
            f"{program} {name} ({mode}): larmorx {mib:.1f} MiB, FSL {fsl_mib:.1f}, entry {entry:.1f}"
        )
        assert mib <= allowance(fsl_mib, entry), (
            f"{program} {name} ({mode}): larmorx {mib:.0f} MiB, FSL {fsl_mib:.0f} MiB, "
            f"the entry point {entry:.1f} MiB"
        )
        if mode == "reproduce":
            assert _blanked(f_dir) == _blanked(r_dir), f"{program} {name}"


#: FSL's fslmaths and fslstats (FSL 6.0.7.23) against ``python -m larmorx fsl fslmaths`` and
#: ``fslstats`` (the ``larmorx-nc`` replicas, 2026-11-03): niworkflows' combination of two masks on
#: ds005040 (``{mask_a}``, ``{mask_b}``: its first combine_masks call), fMRIPrep's goodvoxels
#: steps on ds005040's 63-volume BOLD series in T1w space (``{bold}``: -Tstd; ``{norm}``,
#: ``{smooth}``: the smoothing, division and modal dilation; ``{cov_ribbon}``: the ribbon's
#: nonzero mean; the series' per-volume statistics), and filters on a head of 160 x 192 x 160
#: voxels (``{head}``). The outputs (and fslstats' printed numbers) bit-identical in
#: ``reproduce``.
AVW_CASES = [
    ("combine-masks", "fslmaths", "{mask_a} -mul {mask_b} out"),
    ("tstd", "fslmaths", "{bold} -Tstd out"),
    ("smooth-dild", "fslmaths", "{norm} -s 5 -div {smooth} -dilD out"),
    ("filters", "fslmaths", "{head} -s 2 -kernel boxv 3 -dilM -thrp 10 -bin out -odt char"),
    ("ribbon-mean", "fslstats", "{cov_ribbon} -M"),
    ("series", "fslstats", "-t {bold} -M -S -r"),
]


def _avw_inputs(tmp: Path, fm, fb) -> dict[str, Path] | None:
    calls = [node for run, node in fm.fmriprep_calls() if run == fm.GOODVOXELS_RUN]
    chain = fm._goodvoxels_chain(fm.GOODVOXELS_RUN)
    if not calls or chain is None:
        return None
    words = fm.fmriprep_args(fm.GOODVOXELS_RUN, calls[0])
    head, _ = fb._head(fb.T1_LEVELS, 1, shape=(160, 192, 160))
    return {
        "mask_a": Path(words[0]),
        "mask_b": Path(words[2]),
        "bold": chain / "stdev_volume" / "bold.nii.gz",
        "norm": chain / "cov_ribbon_norm_smooth" / "cov_ribbon_norm.nii.gz",
        "smooth": chain / "cov_ribbon_norm_smooth" / "smooth_norm.nii.gz",
        "cov_ribbon": chain / "cov_ribbon" / "cov_ribbon.nii.gz",
        "head": fb._save(head.astype(np.float32), tmp / "head.nii.gz"),
    }


@pytest.mark.parametrize(("name", "program", "args"), AVW_CASES)
def test_avwutils_replica_needs_no_more_memory_than_fsl(tmp_path, name, program, args):
    fm = pytest.importorskip("larmorx_validation.parity.fsl_maths_replica")
    fb = pytest.importorskip("larmorx_validation.parity.fsl_bet")
    if fm.replica_binary() is None:
        pytest.skip("the larmorx-nc program is not built (crates-nc)")
    if not (fm.fsldir() / "bin" / program).is_file() or not Path("/usr/bin/time").is_file():
        pytest.skip("FSL 6.0.7.23 or /usr/bin/time was not found")
    paths = _avw_inputs(tmp_path, fm, fb)
    if paths is None:
        pytest.skip("the ds005040 fMRIPrep oracle run was not found")
    words = [w.format(**{k: str(v) for k, v in paths.items()}) for w in args.split()]
    env = {**fm._environment({}), "OMP_NUM_THREADS": "1"}
    f_dir = tmp_path / "fsl"
    f_dir.mkdir()
    code, fsl_mib, fsl_out = _original_run(
        [str(fm.fsldir() / "bin" / program), *words], env, "fsl", _emptier(f_dir), f_dir
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {
            **env,
            "LARMORX_NC_BIN": str(fm.replica_binary()),
            "LARMORX_UPSTREAM_DEFECTS": mode,
            "PYTHONPATH": os.environ.get("PYTHONPATH", ""),
        }
        code, mib, entry, out = larmorx_peak(
            [sys.executable, "-m", "larmorx", "fsl", program, *words],
            l_env,
            r_dir,
            fsl_mib,
            _emptier(r_dir),
        )
        assert code == 0
        print(
            f"{program} {name} ({mode}): larmorx {mib:.1f} MiB, FSL {fsl_mib:.1f}, entry {entry:.1f}"
        )
        assert mib <= allowance(fsl_mib, entry), (
            f"{program} {name} ({mode}): larmorx {mib:.0f} MiB, FSL {fsl_mib:.0f} MiB, "
            f"the entry point {entry:.1f} MiB"
        )
        if mode == "reproduce":
            assert _blanked(f_dir) == _blanked(r_dir), f"{program} {name}"
            assert out == fsl_out, f"{program} {name}"


#: FSL's prelude (FSL 6.0.7.23) against ``python -m larmorx fsl prelude`` (the ``larmorx-nc``
#: replica, 2026-11-06): fMRIPrep's call on ds005454-sub-16 (sdcflows' phase-difference workflow:
#: 14,678 regions, the largest of the oracle runs), as it ran and with the slice-by-slice
#: unwrapping, the ramps and every output added. The outputs bit-identical in ``reproduce``.
PRELUDE_CASES = [
    ("fmriprep", ""),
    ("slices-ramps-outputs", "-s --removeramps --savemask=mask -l labels -r raw"),
]


@pytest.mark.parametrize(("name", "extra"), PRELUDE_CASES)
def test_prelude_replica_needs_no_more_memory_than_fsl(tmp_path, name, extra):
    fp = pytest.importorskip("larmorx_validation.parity.fsl_prelude_replica")
    if fp.replica_binary() is None:
        pytest.skip("the larmorx-nc program is not built (crates-nc)")
    if not (fp.fsldir() / "bin" / "prelude").is_file() or not Path("/usr/bin/time").is_file():
        pytest.skip("FSL 6.0.7.23 or /usr/bin/time was not found")
    calls = [node for run, node in fp.fmriprep_calls() if run == "ds005454-sub-16-noreconall"]
    if not calls:
        pytest.skip("the ds005454 fMRIPrep oracle run was not found")
    args, files = fp.fmriprep_args("ds005454-sub-16-noreconall", calls[0])
    words = []
    for a in args:
        key, sep, value = a.partition("=")
        words.append(f"{key}={files[value]}" if sep and value in files else a)
    words += extra.split()
    env = {**fp._environment({}), "OMP_NUM_THREADS": "1"}
    f_dir = tmp_path / "fsl"
    f_dir.mkdir()
    code, fsl_mib = _original_peak(
        [str(fp.fsldir() / "bin" / "prelude"), *words], env, "fsl", _emptier(f_dir), f_dir
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {
            **env,
            "LARMORX_NC_BIN": str(fp.replica_binary()),
            "LARMORX_UPSTREAM_DEFECTS": mode,
            "PYTHONPATH": os.environ.get("PYTHONPATH", ""),
        }
        code, mib, entry, _ = larmorx_peak(
            [sys.executable, "-m", "larmorx", "fsl", "prelude", *words],
            l_env,
            r_dir,
            fsl_mib,
            _emptier(r_dir),
        )
        assert code == 0
        print(
            f"prelude {name} ({mode}): larmorx {mib:.1f} MiB, FSL {fsl_mib:.1f}, entry {entry:.1f}"
        )
        assert mib <= allowance(fsl_mib, entry), (
            f"prelude {name} ({mode}): larmorx {mib:.0f} MiB, FSL {fsl_mib:.0f} MiB, "
            f"the entry point {entry:.1f} MiB"
        )
        if mode == "reproduce":
            assert _blanked(f_dir) == _blanked(r_dir), f"prelude {name}"


#: tedana 26.0.3's t2smap (the newest environment, through the suite's launcher) against
#: ``python -m larmorx tedana t2smap`` (the ``larmorx-gpl`` replica, 2026-11-08): fMRIPrep's call on
#: ds003592-sub-280 (curve fit; and the log-linear fit), at one thread, both D13 modes (the
#: default runs the maths' comparison passes, ``crates-gpl/larmorx-gpl-tedana/src/maths.rs``); the
#: files bit-identical to tedana's in ``reproduce``.
T2SMAP_CASES = [("fmriprep-curvefit", "curvefit"), ("fmriprep-loglin", "loglin")]


@pytest.mark.parametrize(("name", "fit"), T2SMAP_CASES)
def test_t2smap_replica_needs_no_more_memory_than_tedana(tmp_path, name, fit):
    tt = pytest.importorskip("larmorx_validation.parity.tedana_t2smap_replica")
    if tt.replica_binary() is None:
        pytest.skip("the larmorx-gpl program is not built (crates-gpl)")
    prog = tt.launcher("newest")
    if prog is None or not Path("/usr/bin/time").is_file():
        pytest.skip("tedana's newest environment or /usr/bin/time was not found")
    calls = [
        a
        for n, a in tt._investigation("check_stages").real_cases()
        if n == "ds003592-sub-280-rest-curvefit"
    ]
    if not calls:
        pytest.skip("the ds003592 fMRIPrep oracle run was not found")
    words = [fit if a == "curvefit" else a for a in calls[0]] + ["--out-dir", "out"]
    env = tt._base_env()
    t_dir = tmp_path / "tedana"
    t_dir.mkdir()
    code, t_mib = _original_peak(
        [str(prog), *words], env, "python", _emptier(t_dir), t_dir, tt.VOLATILE
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {
            **env,
            "LARMORX_GPL_BIN": str(tt.replica_binary()),
            "LARMORX_UPSTREAM_DEFECTS": mode,
            "PYTHONPATH": os.environ.get("PYTHONPATH", ""),
            # one thread, as tedana's default: without t2smap's own --n-threads larmorx-gpl
            # takes the run's thread count (2026-11-11)
            "OMP_NUM_THREADS": "1",
        }
        code, mib, entry, _ = larmorx_peak(
            [sys.executable, "-m", "larmorx", "tedana", "t2smap", *words],
            l_env,
            r_dir,
            t_mib,
            _emptier(r_dir),
        )
        assert code == 0
        print(
            f"t2smap {name} ({mode}): larmorx {mib:.1f} MiB, tedana {t_mib:.1f}, entry {entry:.1f}"
        )
        assert mib <= allowance(t_mib, entry), (
            f"t2smap {name} ({mode}): larmorx {mib:.0f} MiB, tedana {t_mib:.0f} MiB, "
            f"the entry point {entry:.1f} MiB"
        )
        if mode == "reproduce":
            assert tt.compare_files(t_dir / "out", r_dir / "out") == {}, f"t2smap {name}"


#: PRELUDE's clean-room original (``crates/larmorx-fsl``, 2026-11-06) on the same calls, at one
#: thread: fMRIPrep's call on ds005454-sub-16 as it ran, and with the slice-by-slice unwrapping,
#: the ramps and every output added; the outputs bit-identical to FSL's in ``reproduce``
#: (``docs/validation/fsl-prelude.md``), its memory similar to FSL's (``specs/prelude.md`` §10).
ORIGINAL_PRELUDE_CASES = list(PRELUDE_CASES)


@pytest.mark.parametrize(("name", "extra"), ORIGINAL_PRELUDE_CASES)
def test_prelude_original_needs_no_more_memory_than_fsl(tmp_path, name, extra):
    fo = pytest.importorskip("larmorx_validation.parity.fsl_prelude")
    fv = pytest.importorskip("larmorx_validation.parity.fsl_versions")
    prelude = fv.program("prelude")
    if not prelude.is_file() or not Path("/usr/bin/time").is_file():
        pytest.skip("FSL 6.0.7.23 or /usr/bin/time was not found")
    calls = [
        w for run, _node, w in fo.fmriprep_calls() if run.startswith("ds005454-sub-16-noreconall/")
    ]
    if not calls:
        pytest.skip("the ds005454 fMRIPrep oracle run was not found")
    words = [*calls[0], *extra.split()]
    home = tmp_path / "home"
    home.mkdir()
    env = {**fo._base_env(home, {}), "OMP_NUM_THREADS": "1"}
    f_dir = tmp_path / "fsl"
    f_dir.mkdir()
    code, fsl_mib = _original_peak([str(prelude), *words], env, "fsl", _emptier(f_dir), f_dir)
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {
            **env,
            "LARMORX_IMPLEMENTATION": "original",
            "LARMORX_UPSTREAM_DEFECTS": mode,
            "PYTHONPATH": os.environ.get("PYTHONPATH", ""),
        }
        code, mib, entry, _ = larmorx_peak(
            [sys.executable, "-m", "larmorx", "fsl", "prelude", *words],
            l_env,
            r_dir,
            fsl_mib,
            _emptier(r_dir),
        )
        assert code == 0
        print(
            f"prelude original {name} ({mode}): larmorx {mib:.1f} MiB, FSL {fsl_mib:.1f}, entry {entry:.1f}"
        )
        assert mib <= allowance(fsl_mib, entry), (
            f"prelude original {name} ({mode}): larmorx {mib:.0f} MiB, FSL {fsl_mib:.0f} MiB, "
            f"the entry point {entry:.1f} MiB"
        )
        if mode == "reproduce":
            assert _blanked(f_dir) == _blanked(r_dir), f"prelude original {name}"


def _large_phase_map(d: Path, shape: tuple[int, int, int] = (128, 128, 128), noise: float = 0.15):
    """The benchmark's large map (``validation/investigations/fsl-prelude-original/bench_large.py``,
    ``make``): a wrapped smooth phase with noise over an ellipsoid and its magnitude, seed 7; at
    128³ and noise 0.15 its mask holds 66,020 regions and 295,535 constraints."""
    rng = np.random.default_rng(7)
    x, y, z = np.meshgrid(*(np.linspace(-1, 1, n, dtype=np.float32) for n in shape), indexing="ij")
    inside = x**2 + y**2 + z**2 < 0.9
    truth = 30 * x**2 + 20 * y**2 + 12 * x * z + 8 * z
    phase = np.mod(truth + rng.normal(0, noise, shape) + np.pi, 2 * np.pi) - np.pi
    mag = np.where(inside, 1000.0, 20.0) + rng.normal(0, 10, shape)
    aff = np.diag([-2.0, 2.0, 2.0, 1.0])
    nib.save(nib.Nifti1Image(phase.astype(np.float32), aff), str(d / "ph.nii.gz"))
    nib.save(nib.Nifti1Image(mag.astype(np.float32), aff), str(d / "mag.nii.gz"))


#: PRELUDE's clean-room original on a large map (``_large_phase_map``: 128³, 66,020 regions, the
#: benchmark's, ``docs/benchmarks/fsl-prelude.md``), at one thread, as it is and with the
#: slice-by-slice unwrapping: the merging's structures at their largest (FSL needs about 3 minutes
#: for its first call, the oracle cache serves it afterwards).
ORIGINAL_PRELUDE_LARGE_CASES = [("large-128", ""), ("large-128-slices", "-s")]


@pytest.mark.parametrize(("name", "extra"), ORIGINAL_PRELUDE_LARGE_CASES)
def test_prelude_original_large_map_needs_no_more_memory_than_fsl(tmp_path, name, extra):
    fo = pytest.importorskip("larmorx_validation.parity.fsl_prelude")
    fv = pytest.importorskip("larmorx_validation.parity.fsl_versions")
    prelude = fv.program("prelude")
    if not prelude.is_file() or not Path("/usr/bin/time").is_file():
        pytest.skip("FSL 6.0.7.23 or /usr/bin/time was not found")
    home = tmp_path / "home"
    home.mkdir()
    env = {**fo._base_env(home, {}), "OMP_NUM_THREADS": "1"}
    inputs = tmp_path / "inputs"
    inputs.mkdir()
    _large_phase_map(inputs)
    # the inputs named whole (the oracle cache keys them by their content), the outputs in each
    # run's own folder
    words = [
        "-p",
        str(inputs / "ph.nii.gz"),
        "-a",
        str(inputs / "mag.nii.gz"),
        "-o",
        "out",
        *extra.split(),
    ]
    f_dir = tmp_path / "fsl"
    f_dir.mkdir()
    code, fsl_mib = _original_peak([str(prelude), *words], env, "fsl", _emptier(f_dir), f_dir)
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {
            **env,
            "LARMORX_IMPLEMENTATION": "original",
            "LARMORX_UPSTREAM_DEFECTS": mode,
            "PYTHONPATH": os.environ.get("PYTHONPATH", ""),
        }
        code, mib, entry, _ = larmorx_peak(
            [sys.executable, "-m", "larmorx", "fsl", "prelude", *words],
            l_env,
            r_dir,
            fsl_mib,
            _emptier(r_dir),
        )
        assert code == 0
        print(
            f"prelude original {name} ({mode}): larmorx {mib:.1f} MiB, FSL {fsl_mib:.1f}, entry {entry:.1f}"
        )
        assert mib <= allowance(fsl_mib, entry), (
            f"prelude original {name} ({mode}): larmorx {mib:.0f} MiB, FSL {fsl_mib:.0f} MiB, "
            f"the entry point {entry:.1f} MiB"
        )
        if mode == "reproduce":
            assert _blanked(f_dir) == _blanked(r_dir), f"prelude original {name}"


#: FAST's clean-room original (``crates/larmorx-fsl``, 2026-11-03) on the same calls, at one
#: thread: its outputs are FSL's within the thresholds of its record
#: (``docs/validation/fsl-fast.md``), its memory similar to FSL's.
ORIGINAL_FAST_CASES = list(FAST_CASES)


@pytest.mark.parametrize(("name", "args"), ORIGINAL_FAST_CASES)
def test_fast_original_needs_no_more_memory_than_fsl(tmp_path, name, args):
    ff = pytest.importorskip("larmorx_validation.parity.fsl_fast_replica")
    if not (ff.fsldir() / "bin" / "fast").is_file() or not Path("/usr/bin/time").is_file():
        pytest.skip("FSL 6.0.7.23 or /usr/bin/time was not found")
    calls = [(run, node) for run, node in ff.fmriprep_calls() if run == ff.SOURCE_RUN]
    t1 = ff.fmriprep_input(calls[0][0], str(calls[0][1])) if calls else None
    if t1 is None:
        pytest.skip("the ds000005 fMRIPrep oracle run was not found")
    derived = ff.inputs()
    paths = {"t1": t1, "mni_t1": derived / "mni_t1.nii.gz", "mni_t2": derived / "mni_t2.nii.gz"}
    words = [w.format(**{k: str(v) for k, v in paths.items()}) for w in args.split()]
    env = {**ff._environment({}), "OMP_NUM_THREADS": "1"}
    f_dir = tmp_path / "fsl"
    f_dir.mkdir()
    code, fsl_mib = _original_peak(
        [str(ff.fsldir() / "bin" / "fast"), *words], env, "fsl", _emptier(f_dir), f_dir
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {
            **env,
            "LARMORX_IMPLEMENTATION": "original",
            "LARMORX_UPSTREAM_DEFECTS": mode,
            "PYTHONPATH": os.environ.get("PYTHONPATH", ""),
        }
        code, mib, entry, _ = larmorx_peak(
            [sys.executable, "-m", "larmorx", "fsl", "fast", *words],
            l_env,
            r_dir,
            fsl_mib,
            _emptier(r_dir),
        )
        assert code == 0
        print(
            f"fast {name} original ({mode}): larmorx {mib:.1f} MiB, FSL {fsl_mib:.1f}, "
            f"entry {entry:.1f}"
        )
        assert mib <= allowance(fsl_mib, entry), (
            f"fast {name} original ({mode}): larmorx {mib:.0f} MiB, FSL {fsl_mib:.0f} MiB, "
            f"the entry point {entry:.1f} MiB"
        )
        assert sorted(p.name for p in f_dir.iterdir()) == sorted(p.name for p in r_dir.iterdir())


#: topup's and applytopup's clean-room original (``crates/larmorx-fsl``, 2026-11-03) on the same
#: calls, at one thread: its outputs are FSL's within the thresholds of its record
#: (``docs/validation/fsl-topup.md``), its memory similar to FSL's.
ORIGINAL_TOPUP_CASES = list(TOPUP_CASES)


@pytest.mark.parametrize(("name", "program", "args"), ORIGINAL_TOPUP_CASES)
def test_topup_original_needs_no_more_memory_than_fsl(tmp_path, name, program, args):
    ft = pytest.importorskip("larmorx_validation.parity.fsl_topup_replica")
    if not (ft.fsldir() / "bin" / program).is_file() or not Path("/usr/bin/time").is_file():
        pytest.skip("FSL 6.0.7.23 or /usr/bin/time was not found")
    if ft._source_node() is None:
        pytest.skip("the ds005040 fMRIPrep oracle run was not found")
    derived = ft.inputs()
    ft.applytopup_inputs()
    paths = {
        "cnf": ft.workspace() / ft.SDCFLOWS_CONFIG,
        "acq": derived / "acq.txt",
        "pair": derived / "pair.nii.gz",
        "half_up": derived / "half_up.nii.gz",
        "half_dn": derived / "half_dn.nii.gz",
        "tu": ft.topup_outputs("y") / "tu",
    }
    words = [w.format(**{k: str(v) for k, v in paths.items()}) for w in args.split()]
    env = {**ft._environment({}), "OMP_NUM_THREADS": "1"}
    f_dir = tmp_path / "fsl"
    f_dir.mkdir()
    code, fsl_mib = _original_peak(
        [str(ft.fsldir() / "bin" / program), *words], env, "fsl", _emptier(f_dir), f_dir
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {
            **env,
            "LARMORX_IMPLEMENTATION": "original",
            "LARMORX_UPSTREAM_DEFECTS": mode,
            "PYTHONPATH": os.environ.get("PYTHONPATH", ""),
        }
        code, mib, entry, _ = larmorx_peak(
            [sys.executable, "-m", "larmorx", "fsl", program, *words],
            l_env,
            r_dir,
            fsl_mib,
            _emptier(r_dir),
        )
        assert code == 0
        print(
            f"{program} {name} original ({mode}): larmorx {mib:.1f} MiB, FSL {fsl_mib:.1f}, "
            f"entry {entry:.1f}"
        )
        assert mib <= allowance(fsl_mib, entry), (
            f"{program} {name} original ({mode}): larmorx {mib:.0f} MiB, FSL {fsl_mib:.0f} MiB, "
            f"the entry point {entry:.1f} MiB"
        )
        assert sorted(p.name for p in f_dir.iterdir()) == sorted(p.name for p in r_dir.iterdir())


#: fslmaths' and fslstats' clean-room originals (``crates/larmorx-fsl``, 2026-11-03) on the same
#: calls, at one thread (a ``.nii.gz`` output's parallel writer adds about 3 MiB per worker:
#: ``docs/benchmarks/fsl-maths.md``): their outputs are FSL's within the thresholds of their
#: records (``docs/validation/fsl-maths.md``, ``fsl-stats.md``), their memory similar to FSL's.
ORIGINAL_AVW_CASES = list(AVW_CASES)


@pytest.mark.parametrize(("name", "program", "args"), ORIGINAL_AVW_CASES)
def test_avwutils_original_needs_no_more_memory_than_fsl(tmp_path, name, program, args):
    fm = pytest.importorskip("larmorx_validation.parity.fsl_maths_replica")
    fb = pytest.importorskip("larmorx_validation.parity.fsl_bet")
    if not (fm.fsldir() / "bin" / program).is_file() or not Path("/usr/bin/time").is_file():
        pytest.skip("FSL 6.0.7.23 or /usr/bin/time was not found")
    paths = _avw_inputs(tmp_path, fm, fb)
    if paths is None:
        pytest.skip("the ds005040 fMRIPrep oracle run was not found")
    words = [w.format(**{k: str(v) for k, v in paths.items()}) for w in args.split()]
    env = {**fm._environment({}), "OMP_NUM_THREADS": "1"}
    f_dir = tmp_path / "fsl"
    f_dir.mkdir()
    code, fsl_mib = _original_peak(
        [str(fm.fsldir() / "bin" / program), *words], env, "fsl", _emptier(f_dir), f_dir
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {
            **env,
            "LARMORX_IMPLEMENTATION": "original",
            "LARMORX_UPSTREAM_DEFECTS": mode,
            "PYTHONPATH": os.environ.get("PYTHONPATH", ""),
        }
        code, mib, entry, _ = larmorx_peak(
            [sys.executable, "-m", "larmorx", "fsl", program, *words],
            l_env,
            r_dir,
            fsl_mib,
            _emptier(r_dir),
        )
        assert code == 0
        print(
            f"{program} {name} original ({mode}): larmorx {mib:.1f} MiB, FSL {fsl_mib:.1f}, "
            f"entry {entry:.1f}"
        )
        assert mib <= allowance(fsl_mib, entry), (
            f"{program} {name} original ({mode}): larmorx {mib:.0f} MiB, FSL {fsl_mib:.0f} MiB, "
            f"the entry point {entry:.1f} MiB"
        )
        assert sorted(p.name for p in f_dir.iterdir()) == sorted(p.name for p in r_dir.iterdir())


#: FLIRT's clean-room original (``crates/larmorx-fsl``, 2026-11-02) on the same calls (FLIRT's
#: other programs since part 2): its matrices and images are FSL's within the thresholds of its
#: record (``docs/validation/fsl-flirt.md``), its memory similar to FSL's.
ORIGINAL_FLIRT_CASES = [
    *FLIRT_CASES,
    # part 2: each of FLIRT's other programs and scripts once, on the same pair and fMRIPrep's
    # matrix; {coords}, {pin}, {pref}, {mat2} and {text} are small text inputs the test writes
    ("img2imgcoord", "img2imgcoord", "-src {epi} -dest {t1} -xfm {init} -mm {coords}"),
    ("std2imgcoord", "std2imgcoord", "-img {epi} -std {t1} -xfm {init} -vox {coords}"),
    ("img2stdcoord", "img2stdcoord", "-img {epi} -std {t1} -xfm {init} {coords}"),
    ("makerot", "makerot", "-t 30 -a 1,0.5,0.2 -c 10,20,30 -o rot.mat"),
    ("midtrans-template", "midtrans", "--template={t1} -o mid.mat {init} {mat2}"),
    (
        "pointflirt-vox",
        "pointflirt",
        "-i {pin} -r {pref} -o aff.mat --vox --invol={epi} --refvol={t1}",
    ),
    ("extracttxt", "extracttxt", "value {text} 3"),
    # FSL's script stops at its NameError (FSL-81): exit 1 there and in the original's
    # reproduce; the original's default computes the matrix
    ("aff2rigid", "aff2rigid", "{init} rigid.mat"),
    # three registrations of the BOLD reference to itself with FSL's pairreg schedules
    ("pairreg", "pairreg", "{epi} {epi} {epi} {epi} pair.mat -dof 6"),
]

#: FSL's exit status and the original's in each mode, where a call does not succeed (FSL-81).
ORIGINAL_FLIRT_EXITS = {"aff2rigid": (1, {"reproduce": 1, "fix": 0})}

#: The small text inputs of :data:`ORIGINAL_FLIRT_CASES`.
_FLIRT_TEXTS = {
    "coords": "10 20 30\n-12.5 4 0\n0 0 0\n",
    "pin": "10 12 8\n40 15 9\n12 50 10\n15 18 30\n35 40 25\n",
    "pref": "60 70 50\n150 75 52\n64 180 55\n70 78 120\n140 150 100\n",
    "mat2": "0.99 0.01 0 1.5\n-0.01 0.99 0.02 -2\n0 -0.02 1.01 0.5\n0 0 0 1\n",
    "text": "".join(f"line {k} value {k * 3}\n" for k in range(1, 13)),
}


@pytest.mark.parametrize(("name", "program", "args"), ORIGINAL_FLIRT_CASES)
def test_flirt_original_needs_no_more_memory_than_fsl(tmp_path, name, program, args):
    fr = pytest.importorskip("larmorx_validation.parity.fsl_flirt_replica")
    if not (fr.fsldir() / "bin" / "flirt").is_file() or not Path("/usr/bin/time").is_file():
        pytest.skip("FSL 6.0.7.23 or /usr/bin/time was not found")
    src = fr._source_dir()
    node = fr._bbr_node(src) if src.is_dir() else None
    if node is None:
        pytest.skip("the ds005040 fMRIPrep oracle run was not found")
    bbr = node.parent
    paths = {
        "epi": src / "out/sub-002/func/sub-002_task-clip_run-1_desc-coreg_boldref.nii.gz",
        "t1": next((bbr / "mask_t1w_brain").glob("*_masked.nii.gz")),
        "wm": next((bbr / "wm_mask").glob("*.nii.gz")),
        "init": bbr / "lta_to_fsl" / "out.mat",
        "bbr": fr.fsldir() / "etc" / "flirtsch" / "bbr.sch",
        "bold": src / "out/sub-002/func/sub-002_task-clip_run-1_desc-preproc_bold.nii.gz",
    }
    texts = tmp_path / "texts"
    texts.mkdir()
    for key, text in _FLIRT_TEXTS.items():
        (texts / f"{key}.txt").write_text(text, encoding="utf-8")
        paths[key] = texts / f"{key}.txt"
    words = [w.format(**{k: str(v) for k, v in paths.items()}) for w in args.split()]
    env = {**fr._environment({}), "OMP_NUM_THREADS": "1"}
    if program == "aff2rigid":
        env["PATH"] = f"{fr.fsldir()}/bin:/usr/bin:/bin"  # the script runs `env fslpython`
    want, codes = ORIGINAL_FLIRT_EXITS.get(program, (0, {"reproduce": 0, "fix": 0}))
    f_dir = tmp_path / "fsl"
    f_dir.mkdir()
    code, fsl_mib = _original_peak(
        [str(fr.fsldir() / "bin" / program), *words], env, "fsl", _emptier(f_dir), f_dir
    )
    assert code == want
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {
            **env,
            "LARMORX_IMPLEMENTATION": "original",
            "LARMORX_UPSTREAM_DEFECTS": mode,
            "PYTHONPATH": os.environ.get("PYTHONPATH", ""),
        }
        code, mib, entry, _ = larmorx_peak(
            [sys.executable, "-m", "larmorx", "fsl", program, *words],
            l_env,
            r_dir,
            fsl_mib,
            _emptier(r_dir),
        )
        assert code == codes[mode], f"{program} {name} original ({mode}): exit {code}"
        print(
            f"{program} {name} original ({mode}): larmorx {mib:.1f} MiB, FSL {fsl_mib:.1f}, "
            f"entry {entry:.1f}"
        )
        assert mib <= allowance(fsl_mib, entry), (
            f"{program} {name} original ({mode}): larmorx {mib:.0f} MiB, FSL {fsl_mib:.0f} MiB, "
            f"the entry point {entry:.1f} MiB"
        )
        if codes[mode] == want:
            names = sorted(p.name for p in r_dir.iterdir())
            assert sorted(p.name for p in f_dir.iterdir()) == names


def _blanked(d: Path) -> dict[str, bytes]:
    """The files' contents with the NIfTI-1 headers' ``descrip`` blanked (FLIRT writes FSL's build
    string there, the replica its own name)."""
    out = {}
    for name, raw in _contents(d).items():
        if len(raw) >= 348 and int.from_bytes(raw[:4], "little") == 348:
            raw = raw[:148] + b"\0" * 80 + raw[228:]
        out[name] = raw
    return out


#: BET's clean-room original (``crates/larmorx-fsl``, 2026-10-30; betsurf's since 2026-10-31;
#: standard_space_roi's, fslroi's and bet -S, -B, -A2's since 2026-11-05) on the same calls: the
#: original's outputs
#: are FSL's within the thresholds of its record (``docs/validation/fsl-bet.md``), its memory
#: similar to FSL's.
ORIGINAL_BET_CASES = list(BET_CASES)


@pytest.mark.parametrize(("tool", "args"), ORIGINAL_BET_CASES)
def test_bet_original_needs_no_more_memory_than_fsl(tmp_path, tool, args):
    fb = pytest.importorskip("larmorx_validation.parity.fsl_bet")
    if fb.fsl_dir() is None:
        pytest.skip("FSL (~/fsl-6.0.7.23, LARMORX_FSLDIR) was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    paths = _bet_inputs(tmp_path, fb)
    words = [w.format(**{k: str(v) for k, v in paths.items()}) for w in args.split()]
    env = {**fb.environment(), "OMP_NUM_THREADS": "1"}
    f_dir = tmp_path / "fsl"
    f_dir.mkdir()
    code, fsl_mib = _original_peak(
        [str(fb.fsl_dir() / "bin" / tool), *words], env, "fsl", _emptier(f_dir), f_dir
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {
            **env,
            "LARMORX_IMPLEMENTATION": "original",
            "LARMORX_UPSTREAM_DEFECTS": mode,
            "PYTHONPATH": os.environ.get("PYTHONPATH", ""),
        }
        code, mib, entry, _ = larmorx_peak(
            [sys.executable, "-m", "larmorx", "fsl", tool, *words],
            l_env,
            r_dir,
            fsl_mib,
            _emptier(r_dir),
        )
        assert code == 0
        print(
            f"{tool} original ({mode}): larmorx {mib:.1f} MiB, FSL {fsl_mib:.1f}, entry {entry:.1f}"
        )
        assert mib <= allowance(fsl_mib, entry), (
            f"{tool} {args} original ({mode}): larmorx {mib:.0f} MiB, FSL {fsl_mib:.0f} MiB, "
            f"the entry point {entry:.1f} MiB"
        )
        assert sorted(p.name for p in f_dir.iterdir()) == sorted(p.name for p in r_dir.iterdir())


#: The kinds of call the data panel's re-validation brought (2026-10-26, part a): Atropos,
#: antsAI, antsAffineInitializer, antsApplyTransforms on a 4D series through a displacement
#: field and antsRegistration's linear and SyN stages, each ANTs program with correctly rounded
#: maths preloaded (the build their records compare with) and larmorx at one thread, on a head of
#: 128 x 128 x 96 voxels (``{fixed}``, ``{moving}`` two voxels apart, ``{mask}``), a 20-volume
#: series (``{series}``) and a smooth displacement field (``{warp}``); ``{out}`` is the run's own
#: output directory. Every output is ANTs' byte for byte in ``reproduce`` (images: header and
#: values as stored). antsAI and antsAffineInitializer keep their images in float, as ANTs does
#: (2026-10-28: 96 and 91 MiB against ANTs' 92 and 90 on these inputs; they needed 127 and 110
#: while the metric held them in double: ``docs/findings/ants-ai.md``, "Memory and speed").
MORE_CASES = [
    (
        "Atropos",
        "-d 3 -a {fixed} -x {mask} -i KMeans[3] -c [5,0] -m [0.1,1x1x1] "
        "-o [{out}/seg.nii.gz,{out}/post%02d.nii.gz]",
    ),
    (
        "antsAI",
        "-d 3 -m Mattes[{fixed},{moving},32,Regular,0.25] -t Rigid[0.1] -s [30,0.12] -c 10 "
        "-o {out}/ai.mat",
    ),
    ("antsAffineInitializer", "3 {fixed} {moving} {out}/init.mat 15 0.1 0 10"),
    (
        "antsApplyTransforms",
        "-d 3 -e 3 -i {series} -r {fixed} -t {warp} -n LanczosWindowedSinc --float 1 "
        "-o {out}/o.nii.gz",
    ),
    (
        "antsRegistration",
        "-d 3 -o [{out}/r] -t Rigid[0.1] -m MI[{fixed},{moving},1,32,Regular,0.25] "
        "-c [20x10,1e-6,10] -f 2x1 -s 1x0vox -t SyN[0.1,3,0] -m CC[{fixed},{moving},1,2] "
        "-c [4x2,1e-6,10] -f 2x1 -s 1x0vox",
    ),
    (
        "antsRegistration",
        "-d 3 -o [{out}/b] -t BSpline[0.1,4x4x4] -m MeanSquares[{fixed},{moving},1] "
        "-c [3x2,1e-6,10] -f 2x1 -s 1x0vox",
    ),
    # Vectors and tensors, and ImageMath's tables, perfusion and labels (2026-12-24).
    ("antsApplyTransforms", "-d 3 -e 6 -i {warp} -r {fixed} -t {warp} -o {out}/o.nii.gz"),
    ("antsApplyTransforms", "-d 3 -e 2 -i {tensors} -r {fixed} -t {warp} -o {out}/o.nii.gz"),
    ("ImageMath", "3 {out}/o.txt LabelStats {mask} {fixed}"),
    ("ImageMath", "3 {out}/o.nii.gz LabelThickness {mask}"),
    ("ImageMath", "3 {out}/o.nii.gz STAPLE 0.5 {mask} {mask} {mask}"),
    ("ImageMath", "4 {out}/o.nii.gz PASL {series} 1"),
    ("ImageMath", "4 {out}/o.nii.gz TimeSeriesInterpolationSubtraction {series} linear"),
    ("ImageMath", "4 {out}/o.nii.gz CompCorrAuto {series} {mask} 3"),
    # ITK's other formats, written (2026-12-24); read, they need what NIfTI needs, but for the two at the end.
    ("ImageMath", "3 {out}/o.nrrd m {fixed} 2"),
    ("ImageMath", "3 {out}/o.mgz m {fixed} 2"),
    ("ImageMath", "3 {out}/o.h5 m {fixed} 2"),
    ("ImageMath", "3 {out}/o.tif m {fixed} 2"),
    ("ImageMath", "3 {out}/o.mnc m {fixed} 2"),
    ("ImageMath", "2 {out}/o.jp2 Byte {wavelets}"),
    ("ImageMath", "2 {out}/o.nii.gz m {wavelets} 2"),
    ("ImageMath", "3 {out}/o.nii.gz m {minc} 2"),
    # ImageMath's fronts, filters, vectors and tensors (2026-12-25).
    ("ImageMath", "3 {out}/o.nii.gz PropagateLabelsThroughMask {mask} {mask} 20"),
    ("ImageMath", "3 {out}/o.nii.gz Canny {fixed} 1.5 1 5"),
    ("ImageMath", "3 {out}/o.nii.gz PeronaMalik {fixed} 3"),
    ("ImageMath", "3 {out}/o.nii.gz PoissonDiffusion {fixed} {mask} 1 1 5"),
    ("ImageMath", "3 {out}/o.nii.gz vm {warp} {warp}"),
    ("ImageMath", "3 {out}/o.nii.gz KinematicTensor {warp} l"),
    ("ImageMath", "3 {out}/o.nii.gz TensorToPhysicalSpace {tensors}"),
    ("ImageMath", "3 {out}/o.nii.gz SmoothTensorImage {tensors} 2"),
]


def _more_inputs(d: Path) -> dict[str, str]:
    rng = np.random.default_rng(11)
    shape = (128, 128, 96)
    i, j, k = np.indices(shape, dtype=np.float64)
    r = np.sqrt((i - 64) ** 2 + (j - 64) ** 2 + ((k - 48) * 1.3) ** 2)
    head = np.where(r < 50, 400 + i, 20) + np.where(r < 25, 300, 0) + np.where(r < 12, 150, 0)
    img = (head + rng.normal(0, 10, shape)).astype(np.float32)
    a = np.diag([1.5, 1.5, 1.5, 1.0])
    out = {}

    def save(name: str, data, zooms=None, intent=None) -> None:
        im = nib.Nifti1Image(data, a)
        if zooms is not None:
            im.header.set_zooms(zooms)
        if intent is not None:
            im.header.set_intent(intent)
        nib.save(im, d / name)
        out[name.split(".")[0]] = str(d / name)

    save("fixed.nii.gz", img)
    save("moving.nii.gz", np.roll(img, 2, axis=0))
    save("mask.nii.gz", (r < 50).astype(np.uint8))
    series = np.stack([np.roll(img, t % 2, axis=1) * (1 + 0.01 * t) for t in range(20)], -1)
    save("series.nii.gz", series.astype(np.float32), zooms=(1.5, 1.5, 1.5, 2.0))
    field = np.zeros((*shape, 1, 3), np.float32)
    field[..., 0, 0] = 1.5 * (i / shape[0]) - 0.75
    field[..., 0, 1] = 0.75 * (k / shape[2])
    save("warp.nii.gz", field, intent="vector")
    tensors = np.zeros((64, 64, 48, 1, 6), np.float32)
    tensors[..., (0, 2, 5)] = (1.2e-3, 7e-4, 5e-4)
    tensors[..., 1] = 1e-4 * (np.indices((64, 64, 48, 1))[0] / 64)
    save("tensors.nii.gz", tensors, intent="symmetric matrix")
    from larmorx_validation.parity import ants_jpeg2000_files, ants_minc_files

    out["wavelets"] = str(d / "wavelets.jp2")
    picture = ants_jpeg2000_files.picture((2000, 1500))
    Path(out["wavelets"]).write_bytes(ants_jpeg2000_files.saved(picture, num_resolutions=6))
    out["minc"] = str(d / "volume.mnc")
    minc = ants_minc_files._Minc(Path(out["minc"]))
    data = img.astype(np.int16).T
    for axis, n in zip(ants_minc_files.ZYX, data.shape, strict=True):
        minc.axis(axis, length=np.int32(n))
    minc.voxels(data, ants_minc_files.ZYX, chunks=(32, 32, 32), compression="gzip")
    minc.range(float(data.min()), float(data.max()))
    minc.f.close()
    return out


def _stored(d: Path) -> dict[str, bytes]:
    """Each output file's contents (decompressed; a NIfTI file's four extension bytes after its
    header aside, as ``validation/investigations/panel-ants/memory_real.py`` compares; an HDF5
    file's datasets, not its times)."""
    from larmorx_validation.parity.ants_format_files import opened

    out = {}
    for name, raw in _contents(d).items():
        nifti = name.endswith((".nii", ".nii.gz"))
        out[name] = raw[:348] + raw[352:] if nifti else opened(name, raw)
    return out


@pytest.mark.parametrize(("program", "args"), MORE_CASES)
def test_larmorx_needs_no_more_memory_than_ants_more(tmp_path, program, args):
    if programs.ants_bin() is None or not (programs.ants_bin() / program).is_file():
        pytest.skip("the ANTs 2.6.5 oracle was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    lib = programs.crmath_preload()
    if lib is None:
        pytest.skip("libcrmath.so (scripts/build_crmath_preload.sh) was not found")
    inputs = tmp_path / "in"
    inputs.mkdir()
    paths = _more_inputs(inputs)
    env = {
        **{k: v for k, v in os.environ.items() if k not in ("RAYON_NUM_THREADS", "NSLOTS")},
        "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": "1",
        "OMP_NUM_THREADS": "1",
        "ANTS_RANDOM_SEED": "42",
    }

    def argv(out: Path) -> list[str]:
        return [w.format(**paths, out=out) for w in args.split()]

    a_dir = tmp_path / "ants"
    a_dir.mkdir()
    code, ants_mib = _original_peak(
        [str(programs.ants_bin() / program), *argv(a_dir)],
        {**env, "LD_PRELOAD": str(lib)},
        "itk",
        _emptier(a_dir),
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {**env, "LARMORX_UPSTREAM_DEFECTS": mode}
        code, mib, entry, _ = larmorx_peak(
            [sys.executable, "-m", "larmorx", "ants", program, *argv(r_dir)],
            l_env,
            None,
            ants_mib,
            _emptier(r_dir),
        )
        assert code == 0
        print(f"{program} ({mode}): larmorx {mib:.1f} MiB, ANTs {ants_mib:.1f}, entry {entry:.1f}")
        assert mib <= allowance(ants_mib, entry), (
            f"{program} ({mode}): larmorx {mib:.0f} MiB, ANTs {ants_mib:.0f} MiB, "
            f"the entry point {entry:.1f} MiB"
        )
        if mode == "reproduce":
            assert _stored(a_dir) == _stored(r_dir), program


#: AFNI's programs (26.3.05, the replicas' build) against larmorx's command with the replica
#: (built into larmorx since 2026-10-29: ``python -m larmorx afni <program>`` with
#: ``LARMORX_IMPLEMENTATION=replica``, in the same process), at one thread, on fMRIPrep's calls:
#: 3dTshift on a BOLD series of 64 x 64 x 40 voxels and 160 volumes (``{bold}``), 3dAutomask on
#: its mean (``{mean}``), 3dUnifize ``-T2`` on a head of 160 x 192 x 160 voxels (``{t1}``) and
#: ``-EPI`` on the series, 3dvolreg's RobustAverage call on its first 20 volumes (``{bold20}``;
#: since 2026-11-06). Every output is AFNI's byte for byte in ``reproduce`` (the header's
#: four extension bytes aside: larmorx writes no AFNI history extension).
#:
#: Measured on 2026-10-29 (``validation/investigations/afni-move/memory.py``: AFNI, the Python entry
#: point, the standalone ``larmorx`` binary and the earlier ``larmorx-gpl`` program): the move into
#: larmorx added nothing (the binary within 1.2 MiB of ``larmorx-gpl``). Since 2026-10-30 the
#: replica's 3dUnifize holds what AFNI holds (it held 1.5 times AFNI's peak with ``-T2`` and 2.8
#: times with ``-EPI``: the input kept after its float copy, a copy for each contrast inversion, the
#: masked image after its half-size copy, and with ``-EPI`` the series in and out side by side;
#: ``validation/investigations/specs-memory/README.md``), and the command line no longer imports
#: ``larmorx._replica`` (2.3 MiB). 3dAutomask's image (64 x 64 x 40) is so small that the Python
#: entry point's fixed cost, the interpreter (9.0 MiB) and the Rust core it loads (4.0 MiB),
#: exceeded the earlier fixed 8 MiB beyond AFNI's whole run (7.7 MiB; the entry point 19.6 MiB,
#: ``_core.cli_main`` called alone 18.5, the standalone binary 8.4:
#: ``validation/investigations/specs-memory/entry_memory.py``), a strict expected failure until
#: the user's decision of 2026-10-30 counted that fixed cost apart (:func:`allowance`): measured
#: that day in two runs, 18.7 to 19.3 MiB against AFNI's 7.4 to 7.9 and the entry point's 13.0 to
#: 14.0, within the allowance (21.6 to 22.7 MiB).
AFNI_CASES = [
    ("3dTshift", "-ignore 0 -tzero 1.0 -TR 2s -tpattern alt+z -prefix {out}/ts.nii.gz {bold}"),
    (
        "3dAutomask",
        "-apply_prefix {out}/masked.nii.gz -dilate 1 -prefix {out}/mask.nii.gz {mean}",
    ),
    ("3dUnifize", "-T2 -clfrac 0.2 -prefix {out}/uni.nii.gz -input {t1}"),
    ("3dUnifize", "-EPI -prefix {out}/epi.nii.gz -input {bold}"),
    # 3dvolreg (2026-11-06): RobustAverage's call (fMRIPrep's BOLD reference) on 20 volumes of
    # the series (-maxdisp1D left out: its file holds the command line, whose output paths
    # differ between the two directories).
    (
        "3dvolreg",
        "-Fourier -twopass -zpad 4 -1Dfile {out}/o.1D -1Dmatrix_save {out}/o.aff12.1D "
        "-prefix {out}/o.nii.gz {bold20}",
    ),
]


def _afni_inputs(d: Path) -> dict[str, str]:
    rng = np.random.default_rng(7)
    out = {}

    def save(name: str, data, zooms) -> None:
        im = nib.Nifti1Image(data, np.diag([*zooms[:3], 1.0]))
        im.header.set_zooms(zooms)
        im.header.set_xyzt_units("mm", "sec")
        nib.save(im, d / name)
        out[name.split(".")[0]] = str(d / name)

    shape = (64, 64, 40)
    i, j, k = np.indices(shape, dtype=np.float64)
    r = np.sqrt((i - 32) ** 2 + (j - 32) ** 2 + ((k - 20) * 1.2) ** 2)
    brain = np.where(r < 26, 900.0 + 3 * i, 30.0) + np.where(r < 12, 250.0, 0.0)
    t = np.arange(160)
    bold = brain[..., None] * (1 + 0.01 * np.sin(t / 7.0)) + rng.normal(0, 8, (*shape, 160))
    save("bold.nii.gz", bold.astype(np.float32), (3.0, 3.0, 3.5, 2.0))
    save("mean.nii.gz", bold.mean(axis=-1).astype(np.float32), (3.0, 3.0, 3.5))
    save("bold20.nii.gz", bold[..., :20].astype(np.float32), (3.0, 3.0, 3.5, 2.0))
    shape = (160, 192, 160)
    i, j, k = np.indices(shape, dtype=np.float32)
    r = np.sqrt((i - 80) ** 2 + (j - 96) ** 2 + ((k - 80) * 1.1) ** 2)
    head = np.where(r < 70, 600.0 + i, 15.0) + np.where(r < 40, 400.0, 0.0)
    head = head + np.where(r < 18, -300.0, 0.0)
    save("t1.nii.gz", (head + rng.normal(0, 12, shape)).astype(np.float32), (1.0, 1.0, 1.0))
    return out


@pytest.mark.parametrize(("program", "args"), AFNI_CASES)
def test_larmorx_needs_no_more_memory_than_afni(tmp_path, program, args):
    ar = pytest.importorskip("larmorx_validation.parity.afni_replica")
    afni = ar.afni_binary(program, "26.3.05")
    if afni is None:
        pytest.skip(f"the AFNI 26.3.05 {program} oracle was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    inputs = tmp_path / "in"
    inputs.mkdir()
    paths = _afni_inputs(inputs)
    home = tmp_path / "home"
    home.mkdir()
    env = {
        **{k: v for k, v in os.environ.items() if not k.upper().startswith(("AFNI_", "NIML_"))},
        "OMP_NUM_THREADS": "1",
        "HOME": str(home),
        "AFNI_DONT_LOGFILE": "YES",
        "AFNI_NIFTI_NOEXT": "YES",
    }

    def argv(out: Path) -> list[str]:
        return [w.format(**paths, out=out) for w in args.split()]

    a_dir = tmp_path / "afni"
    a_dir.mkdir()
    code, afni_mib = _original_peak([str(afni), *argv(a_dir)], env, "afni", _emptier(a_dir), a_dir)
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {**env, "LARMORX_UPSTREAM_DEFECTS": mode, "LARMORX_IMPLEMENTATION": "replica"}
        code, mib, entry, _ = larmorx_peak(
            [sys.executable, "-m", "larmorx", "afni", program, *argv(r_dir)],
            l_env,
            r_dir,
            afni_mib,
            _emptier(r_dir),
        )
        assert code == 0
        print(f"{program} ({mode}): larmorx {mib:.1f} MiB, AFNI {afni_mib:.1f}, entry {entry:.1f}")
        assert mib <= allowance(afni_mib, entry), (
            f"{program} {args} ({mode}): larmorx {mib:.0f} MiB, AFNI {afni_mib:.0f} MiB, "
            f"the entry point {entry:.1f} MiB"
        )
        if mode == "reproduce":
            assert _stored(a_dir) == _stored(r_dir), f"{program} {args}"


#: 3dvolreg's clean-room original (``crates/larmorx-afni``, 2026-11-08; ``specs/3dvolreg.md``
#: §14.4) at one thread, in both modes, against AFNI's peak: RobustAverage's call on the 20
#: volumes above (``bold20``), and on fMRIPrep's largest input of the validation, ds005454's
#: sliced series (160 x 160 x 96 x 20; ``validation/src/larmorx_validation/parity/
#: afni_volreg_clean_room.py`` makes it from the oracle run: skipped until it exists). The outputs are
#: not AFNI's bits (the record holds them to the spec's thresholds), so each run is only checked to
#: write them.
ORIGINAL_VOLREG_CASES = [
    ("bold20", AFNI_CASES[4][1]),
    (
        "ds005454",
        "-Fourier -twopass -zpad 4 -1Dfile {out}/o.1D -1Dmatrix_save {out}/o.aff12.1D "
        "-prefix {out}/o.nii.gz {ds005454}",
    ),
]


@pytest.mark.parametrize(("name", "args"), ORIGINAL_VOLREG_CASES)
def test_volreg_original_needs_no_more_memory_than_afni(tmp_path, name, args):
    ar = pytest.importorskip("larmorx_validation.parity.afni_replica")
    vo = pytest.importorskip("larmorx_validation.parity.afni_volreg_clean_room")
    afni = ar.afni_binary("3dvolreg", "26.3.05")
    if afni is None or not Path("/usr/bin/time").is_file():
        pytest.skip("the AFNI 26.3.05 3dvolreg oracle or /usr/bin/time was not found")
    inputs = tmp_path / "in"
    inputs.mkdir()
    paths = _afni_inputs(inputs) if name == "bold20" else {}
    if name == "ds005454":
        src = vo.fmriprep_dir() / "ds005454_sliced.nii.gz"
        if not src.is_file():
            pytest.skip("ds005454's sliced input was not made yet (the afni-volreg-original suite)")
        paths["ds005454"] = str(src)
    home = tmp_path / "home"
    home.mkdir()
    env = {
        **{k: v for k, v in os.environ.items() if not k.upper().startswith(("AFNI_", "NIML_"))},
        "OMP_NUM_THREADS": "1",
        "HOME": str(home),
        "AFNI_DONT_LOGFILE": "YES",
        "AFNI_NIFTI_NOEXT": "YES",
    }

    def argv(out: Path) -> list[str]:
        return [w.format(**paths, out=out) for w in args.split()]

    a_dir = tmp_path / "afni"
    a_dir.mkdir()
    code, afni_mib = _original_peak([str(afni), *argv(a_dir)], env, "afni", _emptier(a_dir), a_dir)
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {**env, "LARMORX_UPSTREAM_DEFECTS": mode, "LARMORX_IMPLEMENTATION": "original"}
        code, mib, entry, _ = larmorx_peak(
            [sys.executable, "-m", "larmorx", "afni", "3dvolreg", *argv(r_dir)],
            l_env,
            r_dir,
            afni_mib,
            _emptier(r_dir),
        )
        assert code == 0
        print(f"3dvolreg original {name} ({mode}): larmorx {mib:.1f} MiB, AFNI {afni_mib:.1f}, entry {entry:.1f}")  # fmt: skip
        assert mib <= allowance(afni_mib, entry), (
            f"3dvolreg original {name} ({mode}): larmorx {mib:.0f} MiB, AFNI {afni_mib:.0f} MiB, "
            f"the entry point {entry:.1f} MiB"
        )
        assert sorted(p.name for p in r_dir.iterdir()) == sorted(p.name for p in a_dir.iterdir())


#: sdcflows' field-map estimation (field maps part A, 2026-11-08): fMRIPrep's calls of
#: ``BSplineApprox`` (its ``bs_filter`` nodes of ds002422's first estimator, 64 x 64 x 24, and of
#: ds005454's, 112 x 112 x 70) and ``ApplyCoeffsField`` on ds005454's coefficients, registration
#: and first 20 BOLD volumes (160 x 160 x 96, int16), sdcflows 2.17.1 in the newest Python
#: environment (``python_versions``) against ``lx.sdcflows``, each in a process of its own
#: (``validation/investigations/sdcflows-fieldmap/memory_call.py``), one thread; larmorx in both
#: D13 modes, its files sdcflows' byte for byte in ``reproduce`` (decompressed). The original's
#: run goes through the oracle cache as every original's does: the interpreter is keyed, its
#: packages are not, so the releases (and numpy's BLAS kernels) are an argument of the call, which
#: refuses to run with others. The allowance is the memory rule's: 1.1 times sdcflows' peak plus
#: ``OVERHEAD_MIB`` (both sides pay the interpreter).
SDCFLOWS_RUNS = "fmriprep-25.2.6"
SDCFLOWS_CASES = [
    ("fit-ds002422", "fit", "ds002422-sub-02", "sub_02_wf/fmap_preproc_wf/wf_auto_00000"),
    ("fit-ds005454", "fit", "ds005454-sub-16", "sub_16_wf/fmap_preproc_wf/wf_gre16"),
    ("apply-ds005454", "apply", "ds005454-sub-16", "sub_16_wf"),
]


def _sdcflows_inputs(tmp: Path, ws: Path, call: str, run: str, node: str) -> list[str] | None:
    base = ws / "oracles" / SDCFLOWS_RUNS / f"{run}-noreconall" / "work" / "fmriprep_25_2_wf"
    if call == "fit":
        wf = base / node
        fmaps = sorted((wf / "phdiff_wf" / "compfmap").glob("*_fmap.nii.gz"))
        mask = wf / "magnitude_wf" / "brainextraction_wf" / "masker" / "clipped_mask.nii.gz"
        return [str(fmaps[0]), str(mask)] if fmaps and mask.is_file() else None
    coeffs = sorted((base / node).glob("fmap_preproc_wf/wf_gre16/bs_filter/*_coeff000.nii.gz"))
    xfm = (
        base / node / "bold_task_rest_wf/bold_fit_wf/fmapreg_wf/coregister/"
        "transform0GenericAffine.mat"
    )
    bold = (
        Path.home() / ".cache" / "larmorx-testdata" / "data" / "openneuro" / "ds005454"
        / "sub-16" / "func" / "sub-16_task-rest_bold.nii.gz"
    )  # fmt: skip
    if not coeffs or not xfm.is_file() or not bold.is_file():
        return None
    img = nib.load(bold)
    head = tmp / "sub-16_task-rest_bold.nii.gz"
    sub = img.slicer[..., :20]
    nib.Nifti1Image(np.asanyarray(sub.dataobj), img.affine, img.header).to_filename(head)
    return [str(head), str(coeffs[0]), str(xfm), "0.0429303", "j-"]


@pytest.mark.parametrize(("name", "call", "run", "node"), SDCFLOWS_CASES)
def test_sdcflows_port_needs_no_more_memory_than_sdcflows(tmp_path, name, call, run, node):
    pv = pytest.importorskip("larmorx_validation.parity.python_versions")
    newest = pv.prefix(pv.NEWEST)
    if newest is None:
        pytest.skip("the newest Python environment (oracles/python-newest) was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    inputs = _sdcflows_inputs(tmp_path, pv.workspace(), call, run, node)
    if inputs is None:
        pytest.skip(f"{run}'s oracle run or BOLD series was not found")
    script = (
        Path(__file__).resolve().parents[2]
        / "validation" / "investigations" / "sdcflows-fieldmap" / "memory_call.py"
    )  # fmt: skip
    py = str(newest / "bin" / "python")
    env = {
        **{k: v for k, v in os.environ.items() if k != "PYTHONPATH"},
        "OMP_NUM_THREADS": "1",
        "OPENBLAS_NUM_THREADS": "1",
        "MKL_NUM_THREADS": "1",
        "OPENBLAS_CORETYPE": os.environ.get("OPENBLAS_CORETYPE", "Haswell"),
    }
    done = subprocess.run(
        [py, "-P", "-c", f"import runpy; print(runpy.run_path({str(script)!r})['releases']())"],
        capture_output=True, text=True, env=env, check=True,
    )  # fmt: skip
    releases = done.stdout.strip()
    s_dir = tmp_path / "sdcflows"
    s_dir.mkdir()
    code, sdc_mib = _original_peak(
        [py, "-P", str(script), "sdcflows", call, *inputs, "--env", releases],
        env,
        None,
        _emptier(s_dir),
        s_dir,
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {**env, "PYTHONPATH": os.environ.get("PYTHONPATH", "")}
        code, mib = _peak(
            [sys.executable, "-P", str(script), "larmorx", call, *inputs, "--defects", mode],
            l_env,
            r_dir,
        )
        assert code == 0
        print(f"{name} ({mode}): larmorx {mib:.1f} MiB, sdcflows {sdc_mib:.1f} MiB")
        assert mib <= allowance(sdc_mib), (
            f"{name} ({mode}): larmorx {mib:.0f} MiB, sdcflows {sdc_mib:.0f} MiB"
        )
        if mode == "reproduce":
            assert _stored(s_dir) == _stored(r_dir), name


#: The field maps' part B (2026-11-09): sdcflows' ``brain_masker`` on fMRIPrep's ds002603 magnitude
#: (``masker``'s input, 128 x 128 x 128 once padded: sdcflows' largest Python step, its Laplacian
#: held several times), niworkflows' ``IntensityClip`` on the merged magnitude before it
#: (``clipper_pre``), niworkflows' ``RobustAverage``'s own steps on ds004958's PEPOLAR series
#: (``mc_method=None``: the 3dvolreg it runs otherwise is a program of its own, measured by the
#: 3dvolreg calls) and fMRIPrep's ``ReconstructFieldmap`` onto ds005454's T1w grid through two
#: transforms (``bold_anat_wf.fmap_recon``), the originals in the newest Python environment, each
#: in a process of its own (``validation/investigations/sdcflows-fieldmap-b/memory_call.py``),
#: one thread; larmorx in both D13 modes, its files the originals' byte for byte in
#: ``reproduce`` (decompressed). The originals' runs go through the oracle cache, the releases an
#: argument of the call (as the calls above). The allowance is the memory rule's.
FIELDMAP_B_CASES = [
    ("masker-ds002603", "masker"),
    ("clip-ds002603", "clip"),
    ("ravg-ds004958", "ravg"),
    ("recon-ds005454", "recon"),
]


def _fieldmap_b_inputs(ws: Path, call: str) -> list[str] | None:
    runs = ws / "oracles" / SDCFLOWS_RUNS
    mag = (
        runs / "ds002603-sub-01-noreconall" / "work" / "fmriprep_25_2_wf" / "sub_01_wf"
        / "fmap_preproc_wf" / "wf_auto_00000" / "magnitude_wf"
    )  # fmt: skip
    r54 = runs / "ds005454-sub-16-noreconall"
    data = Path.home() / ".cache" / "larmorx-testdata" / "data" / "openneuro"
    if call == "masker":
        paths = [mag / "brainextraction_wf" / "clipper_post" / "clipped.nii.gz"]
        extra: list[str] = []
    elif call == "clip":
        paths = [mag / "magmrg" / "sub-01_acq-Mm2_magnitude1_merged.nii.gz"]
        extra = ["35.0", "99.98"]
    elif call == "ravg":
        paths = [
            data / "ds004958" / "sub-fsm64ps" / "fmap" / "sub-fsm64ps_acq-se_dir-AP_epi.nii.gz"
        ]
        extra = []
    else:
        fmap, func = r54 / "out" / "sub-16" / "fmap", r54 / "out" / "sub-16" / "func"
        paths = [
            fmap / "sub-16_fmapid-gre16_desc-coeff_fieldmap.nii.gz",
            fmap / "sub-16_fmapid-gre16_desc-magnitude_fieldmap.nii.gz",
            r54 / "work" / "fmriprep_25_2_wf" / "sub_16_wf" / "bold_task_rest_wf" / "bold_anat_wf"
            / "gen_ref" / "sub-16_desc-preproc_T1w_reference.nii.gz",
            func / "sub-16_task-rest_from-boldref_to-gre16_mode-image_desc-fmap_xfm.txt",
            func / "sub-16_task-rest_from-boldref_to-T1w_mode-image_desc-coreg_xfm.txt",
        ]  # fmt: skip
        extra = ["--inverse", "true,false"]
    if not all(p.is_file() for p in paths):
        return None
    return [str(p) for p in paths] + extra


@pytest.mark.parametrize(("name", "call"), FIELDMAP_B_CASES)
def test_fieldmap_steps_need_no_more_memory_than_the_originals(tmp_path, name, call):
    pv = pytest.importorskip("larmorx_validation.parity.python_versions")
    newest = pv.prefix(pv.NEWEST)
    if newest is None:
        pytest.skip("the newest Python environment (oracles/python-newest) was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    inputs = _fieldmap_b_inputs(pv.workspace(), call)
    if inputs is None:
        pytest.skip(f"{name}'s oracle run or input series was not found")
    script = (
        Path(__file__).resolve().parents[2]
        / "validation" / "investigations" / "sdcflows-fieldmap-b" / "memory_call.py"
    )  # fmt: skip
    py = str(newest / "bin" / "python")
    env = {
        **{k: v for k, v in os.environ.items() if k != "PYTHONPATH"},
        "OMP_NUM_THREADS": "1",
        "OPENBLAS_NUM_THREADS": "1",
        "MKL_NUM_THREADS": "1",
        "OPENBLAS_CORETYPE": os.environ.get("OPENBLAS_CORETYPE", "Haswell"),
    }
    done = subprocess.run(
        [py, "-P", "-c", f"import runpy; print(runpy.run_path({str(script)!r})['releases']())"],
        capture_output=True, text=True, env=env, check=True,
    )  # fmt: skip
    releases = done.stdout.strip()
    o_dir = tmp_path / "original"
    o_dir.mkdir()
    code, orig_mib = _original_peak(
        [py, "-P", str(script), "original", call, *inputs, "--env", releases],
        env,
        None,
        _emptier(o_dir),
        o_dir,
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        l_env = {**env, "PYTHONPATH": os.environ.get("PYTHONPATH", "")}
        code, mib = _peak(
            [py, "-P", str(script), "larmorx", call, *inputs, "--defects", mode], l_env, r_dir
        )
        assert code == 0
        print(f"{name} ({mode}): larmorx {mib:.1f} MiB, the original {orig_mib:.1f} MiB")
        assert mib <= allowance(orig_mib), (
            f"{name} ({mode}): larmorx {mib:.0f} MiB, the original {orig_mib:.0f} MiB"
        )
        if mode == "reproduce":
            assert _stored(o_dir) == _stored(r_dir), name


# --- tedana's t2smap: the clean-room original -----------------------------------------------------

#: fMRIPrep's multi-echo call the clean-room ``t2smap`` (``crates/larmorx-tedana``) is measured on
#: against tedana 26.0.3 at one thread (2026-11-11): ds003592's with the curve fit (64 × 64 × 43,
#: 200 volumes, three echoes, the inputs fMRIPrep gave tedana; ``specs/t2smap.md`` §16: tedana
#: about 1,243 MiB). The original runs through its own binding until it is wired into
#: ``lx.tedana.t2smap``: ``python -c`` with ``larmorx._core.tedana_t2smap_cleanroom``, so its
#: allowance has the Python entry point's fixed cost.
T2SMAP_ORIGINAL_CALLS = [("ds003592", ["--fittype", "curvefit"])]

#: The clean-room t2smap as a program: tedana's arguments, this environment, this directory.
_T2SMAP_ORIGINAL = (
    "import os, sys\n"
    "from larmorx import _core\n"
    "code, out, err = _core.tedana_t2smap_cleanroom(sys.argv[1:], list(os.environ.items()), os.getcwd())\n"
    "sys.stdout.write(out)\n"
    "sys.stderr.write(err)\n"
    "sys.exit(code)\n"
)


def _t2smap_files(d: Path) -> list[str]:
    return sorted(p.name for p in d.glob("*") if p.is_file()) if d.is_dir() else []


@pytest.mark.parametrize(("call", "extra"), T2SMAP_ORIGINAL_CALLS)
def test_t2smap_original_needs_no_more_memory_than_tedana(tmp_path, call, extra):
    """The clean-room t2smap's peak on fMRIPrep's call, at one thread in both D13 modes and at
    eight threads by default, against tedana's at one thread (through the oracle-output cache):
    each at most ``RATIO`` times tedana's plus the entry point's cost; the same files written."""
    from larmorx import _core

    if not hasattr(_core, "tedana_t2smap_cleanroom"):
        pytest.skip("this build of larmorx has no clean-room t2smap")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    try:
        from larmorx_validation.parity import tedana_t2smap_clean_room as suite

        blackbox, _, _, fmriprep = suite.tools()
    except (ImportError, StopIteration):
        pytest.skip("the t2smap original's suite or the oracle runs are not on this machine")
    if not suite.LAUNCHER.exists():
        pytest.skip("tedana 26.0.3's launcher was not found")
    run, task, tes = fmriprep.CALLS[call]
    if not (fmriprep.RUNS / run).is_dir():
        pytest.skip(f"the oracle run {run} was not found")
    echoes, mask = fmriprep.inputs(run, task)
    args = ["-d", *map(str, echoes), "-e", *tes, "--mask", str(mask), *extra]
    env = blackbox.environment()
    t_dir = tmp_path / "tedana"
    t_dir.mkdir()
    code, tedana_mib = _original_peak(
        [str(suite.LAUNCHER), *args, "--out-dir", "out"], env, "python", _emptier(t_dir), t_dir
    )
    assert code == 0
    l_env = {**env, "PYTHONPATH": os.environ.get("PYTHONPATH", "")}
    limit = allowance(tedana_mib, entry_peak(l_env))
    written = _t2smap_files(t_dir / "out")
    for mode, threads in (("reproduce", 1), ("fix", 1), ("fix", 8)):
        d = tmp_path / f"original-{mode}-{threads}"
        d.mkdir()
        cmd = [sys.executable, "-P", "-c", _T2SMAP_ORIGINAL, *args]
        cmd += ["--n-threads", str(threads), "--out-dir", "out"]
        code, mib = _peak(cmd, {**l_env, "LARMORX_UPSTREAM_DEFECTS": mode}, d)
        assert code == 0
        print(
            f"t2smap {call} ({mode}, {threads} thread(s)): the original {mib:.1f} MiB, tedana "
            f"{tedana_mib:.1f} MiB, allowed {limit:.1f} MiB"
        )
        assert mib <= limit, f"{call} ({mode}, {threads}): {mib:.0f} MiB > {limit:.0f} MiB"
        if written:
            assert _t2smap_files(d / "out") == written, (mode, threads)


@pytest.mark.parametrize("head", ["ds000005-sub-01"])
def test_talairach_avi_clean_room_needs_no_more_memory_than_freesurfer(tmp_path, head):
    """FreeSurfer's ``talairach_avi`` as recon-all calls it (a head of 256³ voxels, 1 mm), against its
    clean room through the Python entry point, one thread and eight (2026-12-22)."""
    talairach = pytest.importorskip("larmorx_validation.parity.freesurfer_talairach")
    if why := talairach.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    probe = talairach._tool("candidate").probe
    call = ["talairach_avi", "--i", "orig_nu.mgz", "--xfm", "transforms/talairach.auto.xfm"]

    def fresh(d: Path):
        def reset() -> None:
            shutil.rmtree(d, ignore_errors=True)
            d.mkdir()
            shutil.copyfile(probe.subject_mri(head) / "orig_nu.mgz", d / "orig_nu.mgz")

        reset()
        return reset

    o_dir, l_dir = tmp_path / "freesurfer", tmp_path / "larmorx"
    official = str(probe.fs_home() / "bin" / call[0])
    code, fs_mib = _original_peak([official, *call[1:]], probe.official_env(1, o_dir), "freesurfer",
                                  fresh(o_dir), o_dir, probe.VOLATILE, "freesurfer")  # fmt: skip
    assert code == 0
    for threads in ("1", "8"):
        reset = fresh(l_dir)
        env = {**os.environ, "FREESURFER_HOME": str(probe.fs_home())}
        cmd = [sys.executable, "-m", "larmorx", "--n-threads", threads, "freesurfer", *call]
        code, mib, entry, _ = larmorx_peak(cmd, env, l_dir, fs_mib, reset)
        assert code == 0
        print(f"talairach_avi ({threads}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib, entry), (
            f"talairach_avi ({threads} threads): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} "
            f"MiB, the entry point {entry:.1f} MiB"
        )


@pytest.mark.parametrize("head", ["ds000005-sub-01"])
def test_mri_ca_register_clean_room_needs_no_more_memory_than_freesurfer(tmp_path, head):
    """FreeSurfer's ``mri_ca_register`` as recon-all calls it but for the schedule (one level of one step per
    registration: the memory is the whole call's), against its clean room through the Python entry point, eight
    threads (2026-12-22)."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_mri_ca_register")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    tool = suite._compare()
    call = [suite.TOOL, *tool.first_extra(1), *tool.fill(tool.ARGS)]

    def fresh(d: Path):
        def reset() -> None:
            suite._head(d, head)

        reset()
        return reset

    o_dir, l_dir = tmp_path / "freesurfer", tmp_path / "larmorx"
    official = str(tool.fs_home() / "bin" / call[0])
    code, fs_mib = _original_peak([official, *call[1:]], tool.official_env(8, o_dir), "freesurfer",
                                  fresh(o_dir), o_dir, tool.VOLATILE, "freesurfer")  # fmt: skip
    assert code == 0
    cmd = [sys.executable, "-m", "larmorx", "--n-threads", "8", "freesurfer", *call]
    code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), l_dir, fs_mib, fresh(l_dir))
    assert code == 0
    print(f"mri_ca_register: larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
    assert mib <= allowance(fs_mib, entry), (
        f"mri_ca_register: larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB, the entry point {entry:.1f} MiB"
    )


@pytest.mark.parametrize("call", ["skull", "brain"])
def test_mri_em_register_clean_room_needs_no_more_memory_than_freesurfer(tmp_path, call):
    """FreeSurfer's ``mri_em_register`` as recon-all calls it but for the search's grid (``-s 1``: one step
    per angle and scale; the memory is the whole call's) on one thread, against its clean room through the
    Python entry point on eight (2026-12-23)."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_mri_em_register")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    tool = suite._tool()
    argv = ["-s", "1", *tool.fill(tool.CALLS[call]["args"], call)]

    def fresh(d: Path):
        def reset() -> None:
            shutil.rmtree(d, ignore_errors=True)
            (d / "transforms").mkdir(parents=True)
            for name in tool.CALLS[call]["files"]:
                shutil.copyfile(tool.subject_mri(suite.SMOKE_HEAD) / name, d / name)

        reset()
        return reset

    o_dir, l_dir = tmp_path / "freesurfer", tmp_path / "larmorx"
    official = str(tool.fs_home() / "bin" / suite.TOOL)
    code, fs_mib = _original_peak([official, *argv], tool.official_env(1, o_dir), "freesurfer",
                                  fresh(o_dir), o_dir, tool.VOLATILE, "freesurfer")  # fmt: skip
    assert code == 0
    cmd = [sys.executable, "-m", "larmorx", "--n-threads", "8", "freesurfer", suite.TOOL, *argv]
    code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), l_dir, fs_mib, fresh(l_dir))
    assert code == 0
    print(f"mri_em_register {call}: larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
    assert mib <= allowance(fs_mib, entry), (
        f"mri_em_register {call}: larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB, the entry point {entry:.1f} MiB"
    )


def test_mri_ca_label_clean_room_needs_no_more_memory_than_freesurfer(tmp_path):
    """FreeSurfer's ``mri_ca_label`` on a recorded head as recon-all calls it, without the passes that make
    it slow (``-nogibbs`` in place of ``-align`` and the relabelling; the memory is the call's: the atlas,
    the morph and its inverse) on one thread, against its clean room with recon-all's whole call through
    the Python entry point on eight (2026-12-23)."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_mri_ca_label")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    tool = suite._tool()
    whole = tool.careg.fill(tool.careg.LABEL_ARGS)
    short = ["-nogibbs", *whole[whole.index("norm.mgz") :]]
    # the lines of its resources (`mri_ca_label utimesec 88.49`, `mri_ca_label ru_maxrss ...`)
    resources = r"mri_ca_label (?:[us]timesec|ru_\w+) +[0-9.]+"

    def fresh(d: Path):
        def reset() -> None:
            shutil.rmtree(d, ignore_errors=True)
            (d / "transforms").mkdir(parents=True)
            for name in ("norm.mgz", "transforms/talairach.m3z"):
                shutil.copyfile(tool.subject_mri(suite.SMOKE_HEAD) / name, d / name)

        reset()
        return reset

    o_dir, l_dir = tmp_path / "freesurfer", tmp_path / "larmorx"
    official = str(tool.fs_home() / "bin" / suite.TOOL)
    code, fs_mib = _original_peak([official, *short], tool.official_env(1, o_dir), "freesurfer",
                                  fresh(o_dir), o_dir, (*tool.careg.VOLATILE, resources), "freesurfer")  # fmt: skip
    assert code == 0
    cmd = [sys.executable, "-m", "larmorx", "--n-threads", "8", "freesurfer", suite.TOOL, *whole]
    code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), l_dir, fs_mib, fresh(l_dir))
    assert code == 0
    print(f"mri_ca_label: larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
    assert mib <= allowance(fs_mib, entry), (
        f"mri_ca_label: larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB, the entry point {entry:.1f} MiB"
    )


def test_mri_ca_normalize_clean_room_needs_no_more_memory_than_freesurfer(tmp_path):
    """FreeSurfer's ``mri_ca_normalize`` on a recorded head as recon-all calls it, on one thread, against its
    clean room through the Python entry point on eight (2026-12-24)."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_mri_ca_normalize")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    heads = suite._heads()
    mri = heads.subject("ds000005") / "mri"
    argv = heads.CALL.replace("{atlas}", heads.atlas()).split()

    def fresh(d: Path):
        def reset() -> None:
            shutil.rmtree(d, ignore_errors=True)
            (d / "transforms").mkdir(parents=True)
            for name in ("nu.mgz", "brainmask.mgz", "transforms/talairach.lta"):
                shutil.copyfile(mri / name, d / name)

        reset()
        return reset

    o_dir, l_dir = tmp_path / "freesurfer", tmp_path / "larmorx"
    code, fs_mib = _original_peak([str(heads.probe.official()), *argv], heads.probe.base_env(o_dir), "freesurfer",
                                  fresh(o_dir), o_dir, heads.probe.POLICY.volatile, "freesurfer")  # fmt: skip
    assert code == 0
    cmd = [sys.executable, "-m", "larmorx", "--n-threads", "8", "freesurfer", suite.TOOL, *argv]
    code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), l_dir, fs_mib, fresh(l_dir))
    assert code == 0
    print(f"mri_ca_normalize: larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
    assert mib <= allowance(fs_mib, entry), (
        f"mri_ca_normalize: larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB, the entry point {entry:.1f} MiB"
    )


def test_mri_nu_correct_clean_room_needs_no_more_memory_than_freesurfer(tmp_path):
    """FreeSurfer's ``mri_nu_correct.mni`` on a recorded head as recon-all calls it for ``nu.mgz``, on one thread, against
    its clean room through the Python entry point on eight (2026-12-25)."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_nu_correct")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    head = next(h for h in suite.recorded() if "ds000005-sub-01-classic/" in str(h))
    argv = [
        "--i",
        "orig.mgz",
        "--o",
        "nu.mgz",
        "--uchar",
        "transforms/talairach.xfm",
        "--n",
        "2",
        "--ants-n4",
    ]

    def fresh(d: Path):
        def reset() -> None:
            shutil.rmtree(d, ignore_errors=True)
            (d / "transforms").mkdir(parents=True)
            for name in ("orig.mgz", "transforms/talairach.xfm"):
                shutil.copyfile(head / "mri" / name, d / name)

        reset()
        return reset

    o_dir, l_dir = tmp_path / "freesurfer", tmp_path / "larmorx"
    fresh(o_dir)
    code, fs_mib, _ = _original_peak_of([suite.PROGRAM, *argv], o_dir)
    assert code == 0
    cmd = [
        sys.executable,
        "-m",
        "larmorx",
        "--implementation",
        "clean-room",
        "--n-threads",
        "8",
        "freesurfer",
        suite.PROGRAM,
        *argv,
    ]
    code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), l_dir, fs_mib, fresh(l_dir))
    assert code == 0
    print(f"mri_nu_correct.mni: larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
    assert mib <= allowance(fs_mib, entry), (
        f"mri_nu_correct.mni: larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB, the entry point {entry:.1f} MiB"
    )


@pytest.mark.parametrize("atlas", ["aparc", "aparc.a2009s"])
def test_mris_ca_label_clean_room_needs_no_more_memory_than_freesurfer(tmp_path, atlas):
    """FreeSurfer's ``mris_ca_label`` on a recorded head as recon-all calls it, on one thread, against its clean room
    through the Python entry point on eight (2026-12-25)."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_mris_ca_label")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    heads = suite.heads()
    argv = heads.words(heads.CALL, "lh", heads.ATLASES[atlas])
    official = heads.probe.workspace() / heads.probe.FS_HOME / "bin" / suite.TOOL
    env = heads.environment()

    def fresh(d: Path):
        def reset() -> None:
            heads.inputs(d, "ds000005", "lh", None)

        reset()
        return reset

    o_dir, l_dir = tmp_path / "freesurfer", tmp_path / "larmorx"
    code, fs_mib = _original_peak([str(official), *argv], env, "freesurfer", fresh(o_dir), o_dir / "sub/scripts",
                                  heads.probe.POLICY.volatile, "freesurfer")  # fmt: skip
    assert code == 0
    cmd = [sys.executable, "-m", "larmorx", "--n-threads", "8", "freesurfer", suite.TOOL, *argv]
    ours = dict(os.environ) | {k: env[k] for k in ("SUBJECTS_DIR", "FREESURFER_HOME")}
    code, mib, entry, _ = larmorx_peak(cmd, ours, l_dir / "sub/scripts", fs_mib, fresh(l_dir))
    assert code == 0
    print(f"mris_ca_label {atlas}: larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
    assert mib <= allowance(fs_mib, entry), (
        f"mris_ca_label {atlas}: larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB, the entry point {entry:.1f} MiB"
    )


# --- fMRIPrep's confound estimation ----------------------------------------------------------------

#: The confounds' part (2026-11-12): fMRIPrep's ``acompcor``, ``tcompcor``, ``dvars`` and
#: ``signals`` nodes with the inputs fMRIPrep gave them (their ``_report/report.rst``) on two
#: oracle runs (ds000005: 64 x 64 x 34 x 240 float32, the first run's 32,069 brain voxels;
#: ds000228: a child's 64 x 64 x 32 x 168), nipype's ``ACompCor``, ``TCompCor`` and
#: ``ComputeDVARS`` and niworkflows' ``SignalExtraction`` in the newest Python environment
#: against ``lx.confounds`` and ``signal_extraction``, each in a process of its own
#: (``validation/investigations/confounds/memory_call.py``), numpy's OpenBLAS at one thread with
#: the part's ``OPENBLAS_L2_SIZE=512``; larmorx in both D13 modes at one thread and by default at
#: eight, its files the originals' byte for byte in ``reproduce`` (decompressed). The originals'
#: runs go through the oracle cache, the releases an argument of the call. The allowance is the
#: memory rule's.
CONFOUNDS_CASES = [
    ("acompcor-ds000005", "acompcor", "ds000005-sub-01-noreconall"),
    ("tcompcor-ds000005", "tcompcor", "ds000005-sub-01-noreconall"),
    ("dvars-ds000005", "dvars", "ds000005-sub-01-noreconall"),
    ("signals-ds000005", "signals", "ds000005-sub-01-noreconall"),
    ("acompcor-ds000228", "acompcor", "ds000228-sub-pixar008-noreconall"),
    ("tcompcor-ds000228", "tcompcor", "ds000228-sub-pixar008-noreconall"),
]


@pytest.mark.parametrize(("name", "call", "run"), CONFOUNDS_CASES)
def test_confounds_need_no_more_memory_than_the_originals(tmp_path, name, call, run):
    pv = pytest.importorskip("larmorx_validation.parity.python_versions")
    newest = pv.prefix(pv.NEWEST)
    if newest is None:
        pytest.skip("the newest Python environment (oracles/python-newest) was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    ws = pv.workspace()
    if ws is None or not (ws / "oracles" / SDCFLOWS_RUNS / run / "work").is_dir():
        pytest.skip(f"the oracle run {run} was not found")
    script = (
        Path(__file__).resolve().parents[2]
        / "validation" / "investigations" / "confounds" / "memory_call.py"
    )  # fmt: skip
    py = str(newest / "bin" / "python")
    env = {
        **{k: v for k, v in os.environ.items() if k not in ("PYTHONPATH", "OPENBLAS_L2_SIZE")},
        "OMP_NUM_THREADS": "1",
        "OPENBLAS_NUM_THREADS": "1",
        "MKL_NUM_THREADS": "1",
        "OPENBLAS_CORETYPE": os.environ.get("OPENBLAS_CORETYPE", "Haswell"),
        "OPENBLAS_L2_SIZE": "512",
        "LARMORX_WORKSPACE": str(ws),
    }
    done = subprocess.run(
        [py, "-P", "-c", f"import runpy; print(runpy.run_path({str(script)!r})['releases']())"],
        capture_output=True, text=True, env=env, check=True,
    )  # fmt: skip
    releases = done.stdout.strip()
    o_dir = tmp_path / "original"
    o_dir.mkdir()
    code, orig_mib = _original_peak(
        [py, "-P", str(script), "original", call, run, "--env", releases],
        env,
        None,
        _emptier(o_dir),
        o_dir,
    )
    assert code == 0
    for mode, threads in (("reproduce", 1), ("fix", 1), ("fix", 8)):
        r_dir = tmp_path / f"larmorx-{mode}-{threads}"
        r_dir.mkdir()
        l_env = {**env, "PYTHONPATH": os.environ.get("PYTHONPATH", "")}
        cmd = [py, "-P", str(script), "larmorx", call, run, "--defects", mode]
        code, mib = _peak([*cmd, "--threads", str(threads)], l_env, r_dir)
        assert code == 0
        print(f"{name} ({mode}, {threads}): larmorx {mib:.1f} MiB, the original {orig_mib:.1f} MiB")
        assert mib <= allowance(orig_mib), (
            f"{name} ({mode}, {threads}): larmorx {mib:.0f} MiB, the original {orig_mib:.0f} MiB"
        )
        if mode == "reproduce":
            assert _stored(o_dir) == _stored(r_dir), name


#: FreeSurfer 8.2.0's ``mri_normalize`` (the unit oracle's ``bin/mri_normalize``, byte-identical
#: to the official program, run by name as recon-all runs it) against the ``larmorx-freesurfer``
#: replica's standalone program (queue item 3.2-25, 2026-11-19; the allowance's
#: ``OVERHEAD_MIB``): recon-all's two calls on a recorded head (ds000005 sub-01's classic run: the
#: ``T1.mgz`` from ``nu.mgz``, the ``brain.mgz`` from ``norm.mgz`` with the segmentation and the
#: mask), one thread, both D13 modes; the output identical to FreeSurfer's (provenance aside).
MRI_NORMALIZE_CASES = [
    ("T1", ["-g", "1", "-seed", "1234", "-mprage", "{mri}/nu.mgz", "T1.mgz"]),
    (
        "brain",
        [
            "-seed",
            "1234",
            "-mprage",
            "-aseg",
            "{mri}/aseg.presurf.mgz",
            "-mask",
            "{mri}/brainmask.mgz",
            "{mri}/norm.mgz",
            "brain.mgz",
        ],
    ),
]


def _freesurfer_replica() -> Path | None:
    """``LARMORX_FREESURFER_BIN``, else the repository's ``crates-freesurfer/target/{release,
    debug}``, else ``larmorx-freesurfer`` on the ``PATH``."""
    if env := os.environ.get("LARMORX_FREESURFER_BIN"):
        return Path(env) if Path(env).is_file() else None
    exe = "larmorx-freesurfer.exe" if os.name == "nt" else "larmorx-freesurfer"
    root = Path(__file__).resolve().parents[2]
    for profile in ("release", "debug"):
        p = root / "crates-freesurfer" / "target" / profile / exe
        if p.is_file():
            return p
    found = shutil.which("larmorx-freesurfer")
    return Path(found) if found else None


@pytest.mark.parametrize(("name", "args"), MRI_NORMALIZE_CASES)
def test_mri_normalize_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / "oracles" / "freesurfer-8.2.0-unit" / "bin" / "mri_normalize" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000005-sub-01-classic" / "subjects"
        / "sub-01" / "mri"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or not (mri / "nu.mgz").is_file():
        pytest.skip("the FreeSurfer unit oracle or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=mri) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        **freesurfer_env(),
    }
    o_dir = tmp_path / "freesurfer"
    o_dir.mkdir()
    code, fs_mib = _original_peak(
        ["mri_normalize", *words],
        env,
        "freesurfer",
        _emptier(o_dir),
        o_dir,
        (r"3D bias adjustment took \d+ minutes and \d+ seconds\.",),
        "freesurfer",
    )
    assert code == 0
    out = words[-1]
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_normalize", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mri_normalize {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_normalize {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        c = fsfiles.compare(o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out)
        assert c.same, f"mri_normalize {name} ({mode}): {c.verdict} {c.detail}"


#: FreeSurfer 8.2.0's ``mri_binarize`` (the official ``$FREESURFER_HOME/bin/mri_binarize``, run by
#: name as the scripts run it) against the ``larmorx-freesurfer`` replica's standalone program
#: (queue item 3.2-19, 2026-11-21): the calls of recon-all (the white matter's mask of the
#: segmentation, the counts of the edited ``wm.mgz``), ``mri_nu_correct.mni`` (the volume of ones)
#: and a tessellation (``--surf``) on a recorded head (ds000005 sub-01's classic run), one thread,
#: both D13 modes; every file written identical to FreeSurfer's (provenance aside).
MRI_BINARIZE_CASES = [
    ("wm-mask", ["--i", "{mri}/aseg.presurf.mgz", "--match", "2", "41", "--o", "wm.mask.mgz"]),
    ("ones", ["--i", "{mri}/nu.mgz", "--min", "-1", "--o", "ones.mgz"]),
    (
        "wm255",
        [
            "--i",
            "{mri}/wm.mgz",
            "--min",
            "255",
            "--max",
            "255",
            "--o",
            "wm255.mgz",
            "--count",
            "wm255.txt",
        ],
    ),
    ("surf", ["--i", "{mri}/aseg.mgz", "--match", "17", "--surf", "lh.hippo"]),
]


@pytest.mark.parametrize(("name", "args"), MRI_BINARIZE_CASES)
def test_mri_binarize_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_binarize" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000005-sub-01-classic" / "subjects"
        / "sub-01" / "mri"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or not (mri / "aseg.presurf.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=mri) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        **freesurfer_env(),
    }
    o_dir = tmp_path / "freesurfer"
    o_dir.mkdir()
    code, fs_mib = _original_peak(
        ["mri_binarize", *words], env, "freesurfer", _emptier(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    outs = sorted(p.name for p in o_dir.iterdir() if p.is_file())
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_binarize", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mri_binarize {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_binarize {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        assert sorted(p.name for p in r_dir.iterdir() if p.is_file()) == outs, name
        for out in outs:
            c = fsfiles.compare(
                o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out
            )
            assert c.same, f"mri_binarize {name} ({mode}): {out}: {c.verdict} {c.detail}"


#: FreeSurfer 8.2.0's ``mri_convert`` (the official ``$FREESURFER_HOME/bin/mri_convert``, run by
#: name as recon-all runs it) against the ``larmorx-freesurfer`` replica's standalone program
#: (queue item 3.2-07, 2026-11-21): recon-all's conformed conversion (``rawavg.mgz`` to
#: ``orig.mgz --conform``) and a conversion to NIfTI of the conformed volume, on a recorded head
#: (ds000005 sub-01's classic run), one thread, both D13 modes; the output identical to
#: FreeSurfer's (provenance aside).
MRI_CONVERT_CASES = [
    ("conform", ["{mri}/rawavg.mgz", "orig.mgz", "--conform"]),
    ("nifti", ["{mri}/orig.mgz", "orig.nii.gz"]),
]
#: A smoothing (``--fwhm``) of the conformed volume, at one thread and at 32: the threads share one small room for
#: the lines they are smoothing, so the peak is the same on any number of them (relay 88: 70 MiB on 32 threads and
#: 32 on one before, FreeSurfer 23).
MRI_CONVERT_SMOOTH_THREADS = (1, 32)


@pytest.mark.parametrize(("name", "args"), MRI_CONVERT_CASES)
def test_mri_convert_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_convert" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000005-sub-01-classic" / "subjects"
        / "sub-01" / "mri"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or not (mri / "rawavg.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=mri) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        **freesurfer_env(),
    }
    o_dir = tmp_path / "freesurfer"
    o_dir.mkdir()
    # FS-1053: the conformed volume's printed validity flag is memory contents
    code, fs_mib = _original_peak(
        ["mri_convert", *words],
        env,
        "freesurfer",
        _emptier(o_dir),
        o_dir,
        (r"valid   : -?[0-9]+",),
        "freesurfer",
    )
    assert code == 0
    out = words[1]
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_convert", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mri_convert {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_convert {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        c = fsfiles.compare(o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out)
        assert c.same, f"mri_convert {name} ({mode}): {c.verdict} {c.detail}"


@pytest.mark.parametrize("threads", MRI_CONVERT_SMOOTH_THREADS)
def test_mri_convert_fwhm_needs_no_more_memory_on_many_threads(tmp_path, threads):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_convert" if ws else None
    runs = ws / "oracles" / "freesurfer-8.2.0" / "runs" if ws else None
    head = (
        runs / "ds000005-sub-01-classic" / "subjects" / "sub-01" / "mri" / "orig.mgz"
        if ws
        else None
    )
    if exe is None or not exe.is_file() or not head.is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = ["--fwhm", "2", str(head), "smooth.mgz"]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": str(threads),
        "USER": "memory",
        **freesurfer_env(),
    }
    o_dir, r_dir = tmp_path / "freesurfer", tmp_path / "larmorx"
    o_dir.mkdir()
    r_dir.mkdir()
    code, fs_mib = _original_peak(
        ["mri_convert", *words], env, "freesurfer", _emptier(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    code, mib = _peak([str(lx), "freesurfer", "mri_convert", *words], env, r_dir)
    assert code == 0
    print(f"mri_convert --fwhm ({threads} threads): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
    assert mib <= allowance(fs_mib), f"larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
    c = fsfiles.compare(
        o_dir / "smooth.mgz",
        r_dir / "smooth.mgz",
        fsfiles.Context(any_directory=True),
        name="smooth.mgz",
    )
    assert c.same, f"{c.verdict} {c.detail}"


#: FreeSurfer 8.2.0's ``mri_segstats`` (the official ``$FREESURFER_HOME/bin/mri_segstats``, run by
#: name as the scripts run it) against the ``larmorx-freesurfer`` replica's standalone program
#: (queue item 3.2-20, 2026-11-22), on a recorded head (ds000005 sub-01's classic run), one
#: thread, both D13 modes: ``mri_nu_correct.mni``'s mean of a volume (a segmentation of 1s and its
#: waveform), the partial-volume corrected volumes of four of the segmentation's labels with the
#: intensities (the border volume of every label: the program's largest allocation), and the
#: counts and intensities of every label of the white-matter parcellation; every file written
#: identical to FreeSurfer's (provenance aside).
# fmt: off
MRI_SEGSTATS_CASES = [
    (
        "nu-mean",
        ["--seg-from-input", "--in", "{mri}/orig.mgz", "--sum", "sum.junk", "--avgwf",
         "input.mean.dat"],
    ),
    (
        "aseg-pv",
        ["--seg", "{mri}/aseg.mgz", "--sum", "aseg.stats", "--pv", "{mri}/norm.mgz", "--in",
         "{mri}/norm.mgz", "--ctab", "{home}/ASegStatsLUT.txt", "--id", "2", "41", "17", "53",
         "--excludeid", "0"],
    ),
    (
        "wmparc",
        ["--seg", "{mri}/wmparc.mgz", "--sum", "wmparc.stats", "--in", "{mri}/norm.mgz",
         "--ctab", "{home}/WMParcStatsLUT.txt", "--excludeid", "0"],
    ),
]
# fmt: on


@pytest.mark.parametrize(("name", "args"), MRI_SEGSTATS_CASES)
def test_mri_segstats_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_segstats" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000005-sub-01-classic" / "subjects"
        / "sub-01" / "mri"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or not (mri / "wmparc.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=mri, home=exe.parent.parent) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        **freesurfer_env(),
    }
    o_dir = tmp_path / "freesurfer"
    o_dir.mkdir()
    code, fs_mib = _original_peak(
        ["mri_segstats", *words], env, "freesurfer", _emptier(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    outs = sorted(p.name for p in o_dir.iterdir() if p.is_file())
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_segstats", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mri_segstats {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_segstats {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        assert sorted(p.name for p in r_dir.iterdir() if p.is_file()) == outs, name
        for out in outs:
            c = fsfiles.compare(
                o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out
            )
            assert c.same, f"mri_segstats {name} ({mode}): {out}: {c.verdict} {c.detail}"


#: ``mri_info``'s calls (track A relay 49): the report recon-all prints (the header only), and the
#: three options that read every voxel of the conformed volume (their answer in ``--o``'s file).
MRI_INFO_CASES = [
    ("report", ["{mri}/orig.mgz"]),
    ("stats", ["--o", "out.txt", "--stats", "{mri}/orig.mgz"]),
    ("voxvolsum", ["--o", "out.txt", "--voxvolsum", "{mri}/rawavg.mgz"]),
    ("entropy", ["--o", "out.txt", "--entropy", "{mri}/orig.mgz"]),
]


@pytest.mark.parametrize(("name", "args"), MRI_INFO_CASES)
def test_mri_info_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_info" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000005-sub-01-classic" / "subjects"
        / "sub-01" / "mri"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or not (mri / "orig.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=mri) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        **freesurfer_env(),
    }
    o_dir = tmp_path / "freesurfer"
    o_dir.mkdir()
    code, fs_mib = _original_peak(
        ["mri_info", *words], env, "freesurfer", _emptier(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_info", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mri_info {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_info {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        if "out.txt" in words:
            assert (r_dir / "out.txt").read_bytes() == (o_dir / "out.txt").read_bytes(), name


#: FreeSurfer's ``mris_calc`` against the ``larmorx-freesurfer`` replica (queue item 3.2-21,
#: 2026-11-22), on a recorded head (ds000005 sub-01's classic run), one thread, both D13 modes:
#: ``mri_nu_correct.mni``'s rescale of a 256^3 volume, the sum of two volumes (both packed, the
#: program's largest), recon-all's vertex areas (two curvature files); every file written
#: identical to FreeSurfer's (provenance aside).
# fmt: off
MRIS_CALC_CASES = [
    ("nu-rescale", ["-o", "nu0.mgz", "{mri}/orig.mgz", "mul", "1.50205015575164325309"]),
    ("volume-pair", ["-o", "sum.mgz", "{mri}/norm.mgz", "add", "{mri}/brain.mgz"]),
    ("vertex-areas", ["-o", "lh.area.mid", "{surf}/lh.area", "add", "{surf}/lh.area.pial"]),
]
# fmt: on


@pytest.mark.parametrize(("name", "args"), MRIS_CALC_CASES)
def test_mris_calc_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mris_calc" if ws else None
    subj = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000005-sub-01-classic" / "subjects"
        / "sub-01"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or not (subj / "surf" / "lh.area.pial").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=subj / "mri", surf=subj / "surf") for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }
    o_dir = tmp_path / "freesurfer"
    o_dir.mkdir()
    # its last line, the process's peak memory, changes from run to run
    code, fs_mib = _original_peak(
        ["mris_calc", *words],
        env,
        "freesurfer",
        _emptier(o_dir),
        o_dir,
        (r"VmPeak +-?\d+",),
        "freesurfer",
    )
    assert code == 0
    outs = sorted(p.name for p in o_dir.iterdir() if p.is_file())
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        r_dir.mkdir()
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mris_calc", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mris_calc {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mris_calc {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        assert sorted(p.name for p in r_dir.iterdir() if p.is_file()) == outs, name
        for out in outs:
            c = fsfiles.compare(
                o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out
            )
            assert c.same, f"mris_calc {name} ({mode}): {out}: {c.verdict} {c.detail}"


#: ``mri_add_xform_to_header``'s calls (track A relay 50): recon-all's (the conformed volume's
#: header gets the transform's name in place, the transform not read) and the same with the
#: transform read, into another file; the volume a copy of ds000005 sub-01's ``orig.mgz`` in the
#: run's folder.
MRI_ADD_XFORM_CASES = [
    ("recon-all", ["-c", "{mri}/transforms/talairach.xfm", "orig.mgz", "orig.mgz"]),
    ("read", ["{mri}/transforms/talairach.xfm", "orig.mgz", "out.mgz"]),
]


@pytest.mark.parametrize(("name", "args"), MRI_ADD_XFORM_CASES)
def test_mri_add_xform_to_header_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_add_xform_to_header" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000005-sub-01-classic" / "subjects"
        / "sub-01" / "mri"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or not (mri / "orig.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=mri) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()
            shutil.copyfile(mri / "orig.mgz", d / "orig.mgz")

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_add_xform_to_header", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (),
        "freesurfer",
    )
    assert code == 0
    out = words[-1]
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_add_xform_to_header", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(
            f"mri_add_xform_to_header {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}"
        )
        assert mib <= allowance(fs_mib), (
            f"mri_add_xform_to_header {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        assert (r_dir / out).read_bytes() == (o_dir / out).read_bytes(), f"{name} ({mode})"
        c = fsfiles.compare(o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out)
        assert c.same, f"mri_add_xform_to_header {name} ({mode}): {c.verdict} {c.detail}"


#: FreeSurfer's ``mri_make_uchar`` against the ``larmorx-freesurfer`` replica (queue item 3.2-22,
#: 2026-11-22), on a recorded head (ds000005 sub-01's classic run), one thread, both D13 modes:
#: ``mri_nu_correct.mni``'s call in place on a ``float`` stand-in of its rescaled N3 output (the
#: run's ``orig.mgz`` times the run's recorded ratio; the runs do not keep that file) and the call
#: on the run's ``orig.mgz`` into another file; the output identical to FreeSurfer's.
MRI_MAKE_UCHAR_CASES = [
    ("nu-in-place", ["nu.mgz", "{mri}/transforms/talairach.xfm", "nu.mgz"]),
    ("orig", ["{mri}/orig.mgz", "{mri}/transforms/talairach.xfm", "out.mgz"]),
]


@pytest.mark.parametrize(("name", "args"), MRI_MAKE_UCHAR_CASES)
def test_mri_make_uchar_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    import nibabel as nib
    import numpy as np
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_make_uchar" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000005-sub-01-classic" / "subjects"
        / "sub-01" / "mri"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or not (mri / "orig.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=mri) for a in args]
    # the stand-in: the run's orig.mgz times its recorded rescale ratio, as float
    standin = tmp_path / "standin.mgz"
    im = nib.load(str(mri / "orig.mgz"))
    data = np.asarray(im.dataobj).astype(np.float32) * np.float32(1.50205015575164325309)
    hdr = im.header.copy()
    hdr.set_data_dtype(np.float32)
    nib.save(nib.MGHImage(data, im.affine, hdr), str(standin))
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()
            if "nu.mgz" in words:
                shutil.copyfile(standin, d / "nu.mgz")

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_make_uchar", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (r"took \d+ minutes and \d+ seconds",),
        "freesurfer",
    )
    assert code == 0
    out = words[-1]
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_make_uchar", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mri_make_uchar {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_make_uchar {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        c = fsfiles.compare(o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out)
        assert c.same, f"mri_make_uchar {name} ({mode}): {c.verdict} {c.detail}"


#: FreeSurfer's ``mri_mask`` against the ``larmorx-freesurfer`` replica (queue item 3.2-26,
#: 2026-11-22), on recorded heads, one thread, both D13 modes: recon-all's ``-T 5`` call
#: (ds000005 sub-01's classic run: ``brain.mgz`` masked by ``brainmask.mgz``) and the v8 stream's
#: ``-oval 1 -invert`` call with its venous-sinus mask (on the v8 run's ``brain.mgz``, into another
#: file); the output identical to FreeSurfer's.
MRI_MASK_CASES = [
    (
        "T5",
        "ds000005-sub-01-classic",
        ["-T", "5", "{mri}/brain.mgz", "{mri}/brainmask.mgz", "out.mgz"],
    ),
    (
        "invert",
        "ds000005-sub-01-v8",
        ["-oval", "1", "-invert", "{mri}/brain.mgz", "{mri}/vsinus.mgz", "out.mgz"],
    ),
]


@pytest.mark.parametrize(("name", "run", "args"), MRI_MASK_CASES)
def test_mri_mask_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, run, args):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_mask" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects" / "sub-01" / "mri"
        if ws
        else None
    )
    if exe is None or not exe.is_file() or not (mri / "brain.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=mri) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_mask", *words], env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_mask", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mri_mask {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_mask {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        c = fsfiles.compare(
            o_dir / "out.mgz",
            r_dir / "out.mgz",
            fsfiles.Context(any_directory=True),
            name="out.mgz",
        )
        assert c.same, f"mri_mask {name} ({mode}): {c.verdict} {c.detail}"


#: FreeSurfer's ``mri_cc`` against the ``larmorx-freesurfer`` replica (queue item 3.2-27,
#: 2026-11-23), seg2cc's call on a recorded head (ds000005 sub-01's v8 run: ``-aseg
#: aseg.auto_noCCseg.mgz -o <out> -lta <lta>``, its ``aseg.auto_noCCseg.mgz`` and ``norm.mgz`` copied
#: into a subjects folder of the case's own), one thread, both D13 modes; the outputs identical to
#: FreeSurfer's.
MRI_CC_CASES = [("seg2cc", "ds000005-sub-01-v8")]


@pytest.mark.parametrize(("name", "run"), MRI_CC_CASES)
def test_mri_cc_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, run):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_cc" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects" / "sub-01" / "mri"
        if ws
        else None
    )
    inputs = ("aseg.auto_noCCseg.mgz", "norm.mgz")
    if exe is None or not exe.is_file() or not all((mri / f).is_file() for f in inputs):
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            (d / "subj" / "sub-01" / "mri").mkdir(parents=True)
            for f in inputs:
                shutil.copyfile(mri / f, d / "subj" / "sub-01" / "mri" / f)

        reset()
        return reset

    def words(d: Path) -> list[str]:
        return ["-sdir", str(d / "subj"), "-aseg", "aseg.auto_noCCseg.mgz", "-o", "out.mgz",
                "-lta", "cc_up.lta", "sub-01"]  # fmt: skip

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_cc", *words(o_dir)], env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_cc", *words(r_dir)]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mri_cc {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_cc {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        for out in ("subj/sub-01/mri/out.mgz", "cc_up.lta"):
            c = fsfiles.compare(
                o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=Path(out).name
            )
            assert c.same, f"mri_cc {name} ({mode}) {out}: {c.verdict} {c.detail}"


#: mri_cc's white-matter path (``-a 0``; recon-all never runs it): ds000005's v8 head's ``wm.mgz`` as a
#: single-file NIfTI named ``wm`` (the name the program reads, found by its content) and the run's
#: ``talairach.xfm``.
MRI_CC_WM_CASES = [("wm", "ds000005-sub-01-v8")]


@pytest.mark.parametrize(("name", "run"), MRI_CC_WM_CASES)
def test_mri_cc_wm_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, run):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_cc" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects" / "sub-01" / "mri"
        if ws
        else None
    )
    xfm = mri / "transforms" / "talairach.xfm" if mri else None
    if exe is None or not exe.is_file() or not (mri / "wm.mgz").is_file() or not xfm.is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }
    wm = tmp_path / "wm.nii"
    img = nib.load(mri / "wm.mgz")
    nib.save(nib.Nifti1Image(np.asanyarray(img.dataobj), img.affine), wm)

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            (d / "subj" / "sub-01" / "mri" / "transforms").mkdir(parents=True)
            shutil.copyfile(wm, d / "subj" / "sub-01" / "mri" / "wm")
            shutil.copyfile(xfm, d / "subj" / "sub-01" / "mri" / "transforms" / "talairach.xfm")

        reset()
        return reset

    def words(d: Path) -> list[str]:
        return ["-sdir", str(d / "subj"), "-a", "0", "sub-01"]

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_cc", *words(o_dir)], env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_cc", *words(r_dir)]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mri_cc -a 0 {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_cc -a 0 {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        out = "subj/sub-01/mri/cc_org.mgz"
        c = fsfiles.compare(
            o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name="cc_org.mgz"
        )
        assert c.same, f"mri_cc -a 0 {name} ({mode}) {out}: {c.verdict} {c.detail}"


#: lta_convert's calls: recon-all's step 4 and talairach_avi's (the volumes read in place, so
#: that both sides' outputs name the same files).
LTA_CONVERT_CASES = [
    (
        "recon-all",
        [
            "--inlta",
            "identity.nofile",
            "--src",
            "{mri}/rawavg.mgz",
            "--trg",
            "{mri}/orig.mgz",
            "--outlta",
            "out.lta",
            "--subject",
            "sub-01",
        ],
    ),
    (
        "talairach",
        [
            "--src",
            "{mri}/orig.mgz",
            "--trg",
            "{home}/average/mni305.cor.mgz",
            "--inxfm",
            "{mri}/transforms/talairach.xfm",
            "--outlta",
            "out.lta",
            "--subject",
            "fsaverage",
            "--ltavox2vox",
        ],
    ),
]


@pytest.mark.parametrize(("name", "args"), LTA_CONVERT_CASES)
def test_lta_convert_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    home = ws / FS_HOME if ws else None
    exe = home / "bin" / "lta_convert" if home else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000005-sub-01-classic" / "subjects"
        / "sub-01" / "mri"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or not (mri / "orig.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=mri, home=home) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["lta_convert", *words], env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "lta_convert", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"lta_convert {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"lta_convert {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        assert (r_dir / "out.lta").read_bytes() == (o_dir / "out.lta").read_bytes(), name


#: ``mri_robust_register``'s calls (track C relay 44): fMRIPrep's (sMRIPrep's ``RobustRegister``:
#: ``--satit --iscale``), the subject's ``T1.mgz`` onto its T1w (``rawavg.mgz``) of ds000228
#: pixar008 (the quickest of the six recorded heads: about 20 s in FreeSurfer); and (relay 48) the
#: Powell registration on the same images (``--cost LS``, Powell's tolerance 0.1: 17 s in
#: FreeSurfer, 86 s in the port; the default tolerance takes 2 min in FreeSurfer, peak the same:
#: 459 MiB, the port 464 MiB).
MRI_ROBUST_REGISTER_CASES = [
    (
        "fmriprep",
        [
            "--satit",
            "--iscale",
            "--mov",
            "{mri}/T1.mgz",
            "--dst",
            "{mri}/rawavg.mgz",
            "--lta",
            "reg.lta",
        ],
    ),
    (
        "powell",
        [
            "--cost",
            "LS",
            "--powelltol",
            "0.1",
            "--mov",
            "{mri}/T1.mgz",
            "--dst",
            "{mri}/rawavg.mgz",
            "--lta",
            "reg.lta",
        ],
    ),
]


@pytest.mark.parametrize(("name", "args"), MRI_ROBUST_REGISTER_CASES)
def test_mri_robust_register_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_robust_register" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000228-sub-pixar008-classic"
        / "subjects" / "sub-pixar008" / "mri"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or not (mri / "T1.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000228 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=mri) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        "FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING": "Thu Jan  1 00:00:00 1970",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_robust_register", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (r"Registration took \d+ minutes and \d+ seconds\.",),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_robust_register", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(
            f"mri_robust_register {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}"
        )
        assert mib <= allowance(fs_mib), (
            f"mri_robust_register {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        assert (r_dir / "reg.lta").read_bytes() == (o_dir / "reg.lta").read_bytes(), (
            f"{name} ({mode})"
        )


#: ``mri_robust_template``'s call (track C relay 50): fMRIPrep's (sMRIPrep's
#: ``StructuralReference``: ``--satit --fixtp --inittp 1 --iscale --noit --subsample 200``) on the
#: two N4-corrected T1w images of the ds005454 fMRIPrep oracle run (``acq-denoised``,
#: ``acq-mp2rage``), its template as NIfTI.
MRI_ROBUST_TEMPLATE_CASES = [
    (
        "fmriprep",
        [
            "--satit",
            "--fixtp",
            "--mov",
            "{n4}/_n4_correct0/sub-16_acq-denoised_T1w_noise_corrected_corrected.nii.gz",
            "{n4}/_n4_correct1/sub-16_acq-mp2rage_T1w_noise_corrected_corrected.nii.gz",
            "--inittp",
            "1",
            "--iscale",
            "--noit",
            "--template",
            "template.nii.gz",
            "--subsample",
            "200",
            "--lta",
            "tp1.lta",
            "tp2.lta",
        ],
    ),
]


@pytest.mark.parametrize(("name", "args"), MRI_ROBUST_TEMPLATE_CASES)
def test_mri_robust_template_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_robust_template" if ws else None
    n4 = (
        ws / "oracles" / "fmriprep-25.2.6" / "ds005454-sub-16-noreconall" / "work"
        / "fmriprep_25_2_wf" / "sub_16_wf" / "anat_fit_wf" / "anat_template_wf" / "n4_correct"
        / "mapflow"
        if ws
        else None
    )  # fmt: skip
    words = [a.format(n4=n4) for a in args]
    if exe is None or not exe.is_file() or not Path(words[3]).is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds005454 fMRIPrep recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        "FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING": "Thu Jan  1 00:00:00 1970",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_robust_template", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (r"registration took \d+ minutes and \d+ seconds\.",),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_robust_template", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(
            f"mri_robust_template {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}"
        )
        assert mib <= allowance(fs_mib), (
            f"mri_robust_template {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        for f in ("tp1.lta", "tp2.lta", "template.nii.gz"):
            assert (r_dir / f).read_bytes() == (o_dir / f).read_bytes(), f"{name} ({mode}) {f}"


#: ``fs_temp_file``'s calls (track A relay 52): recon-all's (no option, before its version check)
#: and the scripts' (``--suffix .txt``), each making its file in a folder of the test's own
#: (``TMPDIR``). The official program's runs are never stored by the oracle-output cache: its
#: output holds six random letters.
FS_TEMP_FILE_CASES = [("recon-all", []), ("suffix", ["--suffix", ".txt"])]


@pytest.mark.parametrize(("name", "args"), FS_TEMP_FILE_CASES)
def test_fs_temp_file_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "fs_temp_file" if ws else None
    if exe is None or not exe.is_file():
        pytest.skip("FreeSurfer 8.2.0 was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")

    def env_in(d: Path) -> dict[str, str]:
        d.mkdir()
        return {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
                "OMP_NUM_THREADS": "1", "USER": "memory", "FS_DISABLE_LANG": "1",
                "TMPDIR": str(d), **freesurfer_env()}  # fmt: skip

    o_dir = tmp_path / "freesurfer"
    env = env_in(o_dir)
    policy = oracle_cache.Policy(
        threads=1, family="freesurfer", never="fs_temp_file's name holds six random letters"
    )
    peaks = []
    for _ in range(3):
        done = oracle_cache.run(
            ["fs_temp_file", *args], env=env, policy=policy, runner="memory-peak", peak=True
        )
        assert done.returncode == 0
        peaks.append(done.peak_mib)
    fs_mib = statistics.median(peaks)
    made = sorted(p.name[10:] for p in o_dir.iterdir())
    assert made == [args[-1] if args else ""] * 3, made
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "fs_temp_file", *args]
        code, mib = _peak(cmd, env_in(r_dir), r_dir)
        assert code == 0
        print(f"fs_temp_file {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"fs_temp_file {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        files = list(r_dir.iterdir())
        assert [f.name[10:] for f in files] == [args[-1] if args else ""], files
        assert [f.stat().st_mode & 0o777 for f in files] == [0o600], files


#: ``getfullpath``'s calls (track A relay 52): seg2cc's (an absolute name in the subject's ``mri``
#: folder) and a relative one, on ds000005 sub-01's recording, read in place. The official script
#: is tcsh with ``dirname``, ``pwd`` and ``basename``: its peak is the largest of them.
GETFULLPATH_CASES = [("seg2cc", "{mri}/aseg.auto_noCCseg.mgz"), ("relative", "norm.mgz")]


@pytest.mark.parametrize(("name", "arg"), GETFULLPATH_CASES)
def test_getfullpath_replica_needs_no_more_memory_than_freesurfer(name, arg):
    from larmorx_validation.freesurfer_unit import FS_HOME
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "getfullpath" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000005-sub-01-classic" / "subjects"
        / "sub-01" / "mri"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or not (mri / "norm.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    env = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C"}
    word = arg.format(mri=mri)
    policy = oracle_cache.Policy(
        threads=1, family="freesurfer", never="tcsh's patterns read the folder's listing"
    )
    peaks, out = [], b""
    for _ in range(3):
        done = oracle_cache.run(
            ["getfullpath", word], env=env, cwd=mri, policy=policy, runner="memory-peak", peak=True
        )
        assert done.returncode == 0
        peaks.append(done.peak_mib)
        out = done.stdout_bytes
    fs_mib = statistics.median(peaks)
    for mode in ("reproduce", "fix"):
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "getfullpath", word]
        p = subprocess.run(cmd, env=env, cwd=mri, capture_output=True, check=False)
        assert (p.returncode, p.stdout) == (0, out), name
        code, mib = _peak(cmd, env, mri)
        assert code == 0
        print(f"getfullpath {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"getfullpath {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )


#: ``mri_vol2vol``'s calls (track A relay 53), on ds000005 sub-01's v8 recording: the v8 sinus
#: script's (its prior in MNI152 space through ``--lta`` onto ``nu.mgz``, trilinear), fMRIPrep's
#: kind (``aseg.mgz`` onto the T1w by nearest neighbour; ``--regheader``: the same grids as its
#: ``--lta``) and the cubic B-spline resampling of ``nu.mgz`` (its coefficients' volume).
MRI_VOL2VOL_CASES = [
    (
        "vsinus-prior",
        [
            "--mov",
            "{home}/average/vsinus.no-sp.prior.mni152.1.0mm.mgz",
            "--lta",
            "{mri}/transforms/synthmorph.1.0mm.1.0mm/reg.targ_to_invol.lta",
            "--targ",
            "{mri}/nu.mgz",
            "--o",
            "out.mgz",
        ],
    ),
    (
        "aseg-nearest",
        [
            "--mov",
            "{mri}/aseg.mgz",
            "--targ",
            "{mri}/rawavg.mgz",
            "--regheader",
            "--interp",
            "nearest",
            "--o",
            "out.mgz",
        ],
    ),
    (
        "cubic",
        ["--mov", "{mri}/nu.mgz", "--targ", "{mri}/rawavg.mgz", "--regheader", "--cubic",
         "--o", "out.mgz"],
    ),
    # part 2 (relay 54), on the classic recording (mri_ca_register's talairach.m3z)
    (
        "morph",
        ["--mov", "{mri}/norm.mgz", "--s", "sub-01", "--morph", "--o", "out.mgz"],
    ),
    (
        "gcam",
        ["--gcam", "{mri}/norm.mgz", "0", "{mri}/transforms/talairach.m3z", "0", "0", "1",
         "out.mgz"],
    ),
]  # fmt: skip

#: The recording each case runs on (the v8 stream's unless named here).
MRI_VOL2VOL_RUNS = {"morph": "ds000005-sub-01-classic", "gcam": "ds000005-sub-01-classic"}


@pytest.mark.parametrize(("name", "args"), MRI_VOL2VOL_CASES)
def test_mri_vol2vol_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    home = ws / FS_HOME if ws else None
    exe = home / "bin" / "mri_vol2vol" if home else None
    subj = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs"
        / MRI_VOL2VOL_RUNS.get(name, "ds000005-sub-01-v8") / "subjects" / "sub-01"
        if ws
        else None
    )  # fmt: skip
    mri = subj / "mri" if subj else None
    if exe is None or not exe.is_file() or not (mri / "norm.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=mri, home=home) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        "SUBJECTS_DIR": str(subj.parent),
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    # the noise seed mri_vol2vol prints comes from the clock; --gcam prints its time
    code, fs_mib = _original_peak(
        ["mri_vol2vol", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (r"SynthSeed  -?\d+", r"MRIvol2volGCAM: t=[ 0-9.]+"),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_vol2vol", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mri_vol2vol {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_vol2vol {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        assert (r_dir / "out.mgz").read_bytes() == (o_dir / "out.mgz").read_bytes(), name


#: ``mri_concat``'s calls (track A relay 55), on ds000005 sub-01's v8 recording: four of the
#: head's 256^3 volumes concatenated (a float output of four frames), their frame mean and
#: standard deviation (the covariance, then its square root in place), ``--mul`` in place, the
#: dura script's kind (two segmentations summed with ``mca-dura.ctab``) and ``pctsurfcon``'s
#: (the percent contrast of two surface overlays: the head's own, twice).
MRI_CONCAT_CASES = [
    ("frames", ["{mri}/nu.mgz", "{mri}/norm.mgz", "{mri}/brain.mgz", "{mri}/T1.mgz",
                "--o", "out.mgz"]),
    ("mean", ["{mri}/nu.mgz", "{mri}/norm.mgz", "{mri}/brain.mgz", "--mean", "--o", "out.mgz"]),
    ("std", ["{mri}/nu.mgz", "{mri}/norm.mgz", "{mri}/brain.mgz", "--std", "--o", "out.mgz"]),
    ("mul", ["{mri}/nu.mgz", "--mul", "100", "--o", "out.mgz"]),
    ("mcadura", ["{mri}/aseg.mgz", "{mri}/aseg.mgz", "--sum", "--ctab",
                 "{home}/models/mca-dura.ctab", "--o", "out.mgz"]),
    ("pctsurfcon", ["{surf}/lh.w-g.pct.mgh", "{surf}/lh.w-g.pct.mgh", "--paired-diff-norm",
                    "--mul", "100", "--o", "out.mgh"]),
]  # fmt: skip


@pytest.mark.parametrize(("name", "args"), MRI_CONCAT_CASES)
def test_mri_concat_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    home = ws / FS_HOME if ws else None
    exe = home / "bin" / "mri_concat" if home else None
    subj = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000005-sub-01-v8" / "subjects" / "sub-01"
        if ws
        else None
    )
    mri = subj / "mri" if subj else None
    if exe is None or not exe.is_file() or not (mri / "nu.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=mri, home=home, surf=subj / "surf") for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    out = words[-1]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_concat", *words], env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_concat", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mri_concat {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_concat {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        assert (r_dir / out).read_bytes() == (o_dir / out).read_bytes(), name


#: ``mri_label2vol``'s calls on the ds000005 v8 recording (relay 56 of track A): ``defect2seg``'s
#: two (the left hemisphere's defects into ``orig.mgz``, the right's merged into the recorded
#: ``surface.defects.mgz``; each reads a surface of 125,094 vertices), ``seg2cc``'s form (the
#: ``aseg`` onto the native grid), a label and the same label projected along the normals.
MRI_LABEL2VOL_CASES = [
    ("defects", ["--defects", "{surf}/lh.orig.nofix", "{surf}/lh.defect_labels", "{mri}/orig.mgz",
                 "1000", "0", "out.mgz", "{label}/lh.nofix.cortex.label"]),
    ("defects-merge", ["--defects", "{surf}/rh.orig.nofix", "{surf}/rh.defect_labels",
                       "{mri}/surface.defects.mgz", "2000", "1", "out.mgz",
                       "{label}/rh.nofix.cortex.label"]),
    ("seg", ["--seg", "{mri}/aseg.mgz", "--temp", "{mri}/rawavg.mgz", "--regheader", "--o",
             "out.mgz"]),
    ("label", ["--label", "{label}/lh.cortex.label", "--temp", "{mri}/orig.mgz", "--identity",
               "--o", "out.mgz"]),
    ("proj", ["--label", "{label}/lh.cortex.label", "--temp", "{mri}/orig.mgz", "--identity",
              "--proj", "frac", "0", "1", "0.1", "--subject", "sub-01", "--hemi", "lh", "--o",
              "out.mgz"]),
    # part 2 (relay 57): the tissue types' vote over 8 samples a voxel, the ribbon filled
    ("new-aseg2vol", ["--seg", "{mri}/aseg.mgz", "--temp", "{mri}/rawavg.mgz", "--regheader",
                      "--new-aseg2vol", "--ttype", "--resmm", "0.5", "--o", "out.mgz"]),
    ("fill-ribbon", ["--label", "{label}/lh.cortex.label", "--fill-ribbon", "--subject",
                     "sub-01", "--hemi", "lh", "--identity", "--o", "out.mgz"]),
]  # fmt: skip


def _mgz_without_command_lines(b: bytes) -> bytes:
    """A written volume decompressed, each command line it records (the 8-byte length before
    ``ProgramName: `` to the NUL after it: the time, the user, the machine) as ``<CMD>``."""
    import gzip

    if b[:2] == b"\x1f\x8b":
        b = gzip.decompress(b)
    out, i = bytearray(), 0
    while i < len(b):
        if b.startswith(b"ProgramName: ", i) and len(out) >= 8:
            del out[-8:]
            out += b"<CMD>"
            k = b.find(b"\0", i)
            i = len(b) if k < 0 else k
            continue
        out.append(b[i])
        i += 1
    return bytes(out)


@pytest.mark.parametrize(("name", "args"), MRI_LABEL2VOL_CASES)
def test_mri_label2vol_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    home = ws / FS_HOME if ws else None
    exe = home / "bin" / "mri_label2vol" if home else None
    subj = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000005-sub-01-v8" / "subjects" / "sub-01"
        if ws
        else None
    )
    if exe is None or not exe.is_file() or not (subj / "surf" / "lh.orig.nofix").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=subj / "mri", surf=subj / "surf", label=subj / "label") for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        "FREESURFER_SEED": "1234",
        "SUBJECTS_DIR": str(subj.parent),
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    out = "out.mgz"
    o_dir = tmp_path / "freesurfer"
    # --new-aseg2vol prints its time (``MRIseg2SegPVF(): done t = <seconds>, ...``)
    volatile = (r"(?<=MRIseg2SegPVF\(\): done t = )[^,]*(?=,)",)
    code, fs_mib = _original_peak(
        ["mri_label2vol", *words], env, "freesurfer", fresh(o_dir), o_dir, volatile, "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_label2vol", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mri_label2vol {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_label2vol {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        assert _mgz_without_command_lines((r_dir / out).read_bytes()) == _mgz_without_command_lines(
            (o_dir / out).read_bytes()
        ), name


#: FreeSurfer's ``mri_segment`` against the ``larmorx-freesurfer`` replica (queue item 3.2-31,
#: 2026-11-24), on a recorded head (ds000005 sub-01's classic run), one thread, both D13 modes:
#: recon-all's call (``-wsizemm 13 -mprage antsdn.brain.mgz wm.seg.mgz``) and ``-seg``'s path on
#: the run's ``aseg.presurf.mgz``; the output identical to FreeSurfer's.
MRI_SEGMENT_CASES = [
    ("recon-all", ["-wsizemm", "13", "-mprage", "{mri}/antsdn.brain.mgz", "wm.seg.mgz"]),
    (
        "seg",
        ["-seg", "aseg.presurf.mgz", "3", "3", "2", "2", "{mri}/antsdn.brain.mgz", "wm.seg.mgz"],
    ),
]


@pytest.mark.parametrize(("name", "args"), MRI_SEGMENT_CASES)
def test_mri_segment_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_segment" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000005-sub-01-classic" / "subjects"
        / "sub-01" / "mri"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or not (mri / "antsdn.brain.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=mri) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()
            # -seg reads aseg.presurf.mgz of the working folder (FS-1221)
            shutil.copyfile(mri / "aseg.presurf.mgz", d / "aseg.presurf.mgz")

        reset()
        return reset

    out = words[-1]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_segment", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (r"segmentation took \S+ minutes",),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_segment", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mri_segment {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_segment {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        c = fsfiles.compare(o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out)
        assert c.same, f"mri_segment {name} ({mode}): {c.verdict} {c.detail}"


#: ``mri_edit_wm_with_aseg``: recon-all's classic call on ds000005 sub-01's classic files and its v8
#: call on the v8 files (``mri`` the recording's folder of each), one thread.
MRI_EDIT_WM_WITH_ASEG_CASES = [
    (
        "classic",
        "ds000005-sub-01-classic",
        ["-keep-in", "{mri}/wm.seg.mgz", "{mri}/brain.mgz", "{mri}/aseg.presurf.mgz", "wm.asegedit.mgz"],
    ),
    (
        "v8",
        "ds000005-sub-01-v8",
        ["-keep-in", "-fix-ento-wm", "{mri}/entowm.mgz", "3", "255", "255", "-fix-acj",
         "{mri}/aseg.presurf.mgz", "255", "255", "-fill-seg-wm", "-fix-scm-ha", "1",
         "{mri}/wm.seg.mgz", "{mri}/brain.mgz", "{mri}/aseg.presurf.mgz", "wm.asegedit.mgz"],
    ),
]  # fmt: skip


@pytest.mark.parametrize(("name", "run", "args"), MRI_EDIT_WM_WITH_ASEG_CASES)
def test_mri_edit_wm_with_aseg_replica_needs_no_more_memory_than_freesurfer(
    tmp_path, name, run, args
):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_edit_wm_with_aseg" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects" / "sub-01" / "mri"
        if ws
        else None
    )
    if exe is None or not exe.is_file() or not (mri / "wm.seg.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=mri) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    out = words[-1]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_edit_wm_with_aseg", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (r"auto filling took \S+ minutes", r"seed not set"),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_edit_wm_with_aseg", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(
            f"mri_edit_wm_with_aseg {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}"
        )
        assert mib <= allowance(fs_mib), (
            f"mri_edit_wm_with_aseg {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        if mode == "reproduce":
            # the default may differ (FS-1237's neighbour)
            c = fsfiles.compare(
                o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out
            )
            assert c.same, f"mri_edit_wm_with_aseg {name}: {c.verdict} {c.detail}"


#: The tcsh scripts seg2cc (recon-all's call on ds000005's v8 head: mri_info, then mri_cc) and
#: mergeseg (the head's callosum label 253 merged into its segmentation: mri_binarize twice,
#: mri_mask, fscalc's mri_convert, mris_calc, mri_convert, and mri_convert --ctab), against
#: FreeSurfer's script, whose process tree's peak is its largest program's (relay 58 of track A).
SCRIPT_CASES = [
    ("seg2cc", "ds000005-sub-01-v8", ["--s", "sub-01"]),
    ("mergeseg", "ds000005-sub-01-v8",
     ["--src", "{mri}/aseg.auto_noCCseg.mgz", "--merge", "{mri}/aseg.auto.mgz", "--segid-only",
      "253", "--o", "out/merged.mgz", "--ctab", "{fsh}/FreeSurferColorLUT.txt"]),
]  # fmt: skip


@pytest.mark.parametrize(("name", "run", "words"), SCRIPT_CASES)
def test_scripts_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, run, words):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / name if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects" / "sub-01" / "mri"
        if ws
        else None
    )
    inputs = ("aseg.auto_noCCseg.mgz", "norm.mgz", "aseg.auto.mgz")
    if exe is None or not exe.is_file() or not all((mri / f).is_file() for f in inputs):
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")

    def env_of(d: Path) -> dict[str, str]:
        return {
            "PATH": f"{exe.parent}:/usr/bin:/bin",
            "LC_ALL": "C",
            "LANG": "C",
            "TZ": "UTC",
            "OMP_NUM_THREADS": "1",
            "USER": "memory",
            "HOME": str(d),
            "FS_DISABLE_LANG": "1",
            **freesurfer_env(),
            "SUBJECTS_DIR": str(d / "subj"),
        }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            (d / "subj" / "sub-01" / "mri").mkdir(parents=True)
            for f in inputs[:2] if name == "seg2cc" else inputs:
                shutil.copyfile(mri / f, d / "subj" / "sub-01" / "mri" / f)

        reset()
        return reset

    def args(d: Path) -> list[str]:
        fill = {"mri": str(d / "subj" / "sub-01" / "mri"), "fsh": str(ws / FS_HOME)}
        return [w.format(**fill) for w in words]

    # the varying lines: dates, run times, fs_time's figures, peaks, the process number's folder
    volatile = (
        r"(?m)^(?:[A-Z][a-z]{2} ){2}[ \d]\d \d\d:\d\d:\d\d \w+ \d{4}$",
        r"(?<=Started at ).*",
        r"(?<=Ended   at ).*",
        r"(?<=-Run-Time-Sec )\d+",
        r"(?<=-Run-Time-Hours )[\d.]+",
        r"(?m)(?<=^@#@FSTIME  ).*",
        r"(?m)(?<=^@#@FSLOADPOST ).*",
        r"(?<=VmPeak  )\d+",
        r"(?<=segmentation took )[\d.]+",
        r"(?<=tmpdir\.seg2cc\.)\d+",
        r"tmp\.[A-Za-z0-9]{6}\b",
        r"(?<=valid   : )\d+",
    )
    o_dir = tmp_path / "freesurfer"
    o_env = env_of(o_dir)
    code, fs_mib = _original_peak(
        [name, *args(o_dir)], o_env, "freesurfer", fresh(o_dir), o_dir, volatile, "freesurfer"
    )
    assert code == 0
    outs = (
        ("subj/sub-01/mri/aseg.auto.mgz", "subj/sub-01/mri/transforms/cc_up.lta")
        if name == "seg2cc"
        else ("out/merged.mgz",)
    )
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", name, *args(r_dir)]
        code, mib = _peak(cmd, env_of(r_dir), r_dir)
        assert code == 0
        print(f"{name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"{name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        for out in outs:
            c = fsfiles.compare(
                o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=Path(out).name
            )
            assert c.same, f"{name} ({mode}) {out}: {c.verdict} {c.detail}"


#: ``mri_nu_correct.mni``: recon-all's v8 call on ds000005 sub-01 (``--i orig.mgz --o nu.mgz --uchar
#: transforms/talairach.xfm --n 2 --ants-n4``: AntsN4BiasFieldCorrectionFs, the rescale's
#: mri_binarize, mri_segstats twice, bc and mris_calc, mri_convert --like, mri_make_uchar), against
#: FreeSurfer's script, whose process tree's peak is its largest program's (relay 62 of track A).
NU_CORRECT_CASES = [
    ("v8", "ds000005-sub-01-v8",
     ["--i", "orig.mgz", "--o", "nu.mgz", "--uchar", "transforms/talairach.xfm", "--n", "2",
      "--ants-n4"]),
]  # fmt: skip


@pytest.mark.parametrize(("name", "run", "words"), NU_CORRECT_CASES)
def test_nu_correct_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, run, words):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_nu_correct.mni" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects" / "sub-01" / "mri"
        if ws
        else None
    )
    inputs = ("orig.mgz", "transforms/talairach.xfm")
    if exe is None or not exe.is_file() or not all((mri / f).is_file() for f in inputs):
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")

    def env_of(d: Path) -> dict[str, str]:
        return {
            "PATH": f"{exe.parent}:/usr/bin:/bin",
            "LC_ALL": "C",
            "LANG": "C",
            "TZ": "UTC",
            "OMP_NUM_THREADS": "1",
            "USER": "memory",
            "HOME": str(d),
            "FS_DISABLE_LANG": "1",
            **freesurfer_env(),
        }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            (d / "transforms").mkdir(parents=True)
            for f in inputs:
                shutil.copyfile(mri / f, d / f)

        reset()
        return reset

    # the varying lines: dates, the kernel, the process number's folder, peaks, run times
    volatile = (
        r"(?m)^(?:[A-Z][a-z]{2} ){2}[ \d]\d \d\d:\d\d:\d\d \w+ \d{4}$",
        r"(?m)^Linux .*$",
        r"(?<=tmp\.mri_nu_correct\.mni\.)\d+",
        r"(?<=VmPeak  )\d+",
        r"(?<=type change took )\d+ minutes and \d+ seconds",
        r"(?m)(?<=^cwd ).*",
        r"(?m)(?<=^hostname ).*",
        r"(?m)(?<=^user     ).*",
    )
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_nu_correct.mni", *words], env_of(o_dir), "freesurfer", fresh(o_dir), o_dir,
        volatile, "freesurfer",
    )  # fmt: skip
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_nu_correct.mni", *words]
        code, mib = _peak(cmd, env_of(r_dir), r_dir)
        assert code == 0
        print(f"mri_nu_correct.mni {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_nu_correct.mni {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        if mode == "reproduce":
            c = fsfiles.compare(
                o_dir / "nu.mgz", r_dir / "nu.mgz", fsfiles.Context(any_directory=True),
                name="nu.mgz",
            )  # fmt: skip
            assert c.same, f"mri_nu_correct.mni {name} ({mode}): {c.verdict} {c.detail}"


#: ``mri_pretess``: recon-all's calls on ds000005 sub-01's classic files (``mri`` the recording's
#: folder): the white matter (``wm``) and the filled volume's right hemisphere (255), one thread.
MRI_PRETESS_CASES = [
    ("wm", "ds000005-sub-01-classic", ["{mri}/wm.asegedit.mgz", "wm", "{mri}/norm.mgz", "wm.mgz"]),
    (
        "filled255",
        "ds000005-sub-01-classic",
        ["{mri}/filled.mgz", "255", "{mri}/norm.mgz", "filled-pretess255.mgz"],
    ),
]


@pytest.mark.parametrize(("name", "run", "args"), MRI_PRETESS_CASES)
def test_mri_pretess_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, run, args):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_pretess" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects" / "sub-01" / "mri"
        if ws
        else None
    )
    if exe is None or not exe.is_file() or not (mri / "wm.asegedit.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=mri) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    out = words[-1]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_pretess", *words], env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_pretess", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mri_pretess {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_pretess {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        c = fsfiles.compare(o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out)
        assert c.same, f"mri_pretess {name} ({mode}): {c.verdict} {c.detail}"


#: ``mri_fill``: recon-all's call on ds000005 sub-01's classic files (``mri`` the recording's
#: folder; the cutting planes' log into the case's folder) and the fill without a segmentation
#: (the cutting planes found, two flood fills combined), one thread.
MRI_FILL_CASES = [
    (
        "aseg",
        "ds000005-sub-01-classic",
        [
            "-a",
            "cut.log",
            "-xform",
            "{mri}/transforms/talairach.lta",
            "-segmentation",
            "{mri}/aseg.presurf.mgz",
            "-ctab",
            "{lut}",
            "{mri}/wm.mgz",
            "filled.mgz",
        ],
    ),
    (
        "noseg",
        "ds000005-sub-01-classic",
        ["-xform", "{mri}/transforms/talairach.lta", "{mri}/wm.mgz", "filled.mgz"],
    ),
]


@pytest.mark.parametrize(("name", "run", "args"), MRI_FILL_CASES)
def test_mri_fill_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, run, args):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_fill" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects" / "sub-01" / "mri"
        if ws
        else None
    )
    if exe is None or not exe.is_file() or not (mri / "wm.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    lut = ws / FS_HOME / "SubCorticalMassLUT.txt"
    words = [a.format(mri=mri, lut=lut) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    out = words[-1]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_fill", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (r"filling took \S+ minutes",),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_fill", *words]
        code, mib, _, said = _peak_streams(cmd, env, r_dir)
        assert code == 0
        print(f"mri_fill {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_fill {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        c = fsfiles.compare(o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out)
        # FS-1297 is corrected by default (the diagonals along z count too): the file may differ
        # where the program says so, and only there
        named = mode == "fix" and "FS-1297 (FreeSurfer) corrected" in said
        assert c.same or named, f"mri_fill {name} ({mode}): {c.verdict} {c.detail}"


#: ``mri_coreg``'s calls (track C relay 52): fMRIPrep's ``MRICoreg`` on ds000228's BOLD reference
#: onto the FreeSurfer reference run's subject (its brain mask the reference, its ``aparc+aseg``
#: the reference's mask).
MRI_COREG_CASES = [
    (
        "fmriprep",
        [
            "--s",
            "sub-pixar008",
            "--sd",
            "{sd}",
            "--mov",
            "{bold}",
            "--lta",
            "registration.lta",
            "--dof",
            "6",
            "--sep",
            "4",
            "--ftol",
            "1.000000e-04",
            "--linmintol",
            "1.000000e-02",
        ],
    ),
]


@pytest.mark.parametrize(("name", "args"), MRI_COREG_CASES)
def test_mri_coreg_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_coreg" if ws else None
    sd = ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000228-sub-pixar008-v8" / "subjects"
    bold = (
        ws / "oracles" / "fmriprep-25.2.6" / "ds000228-sub-pixar008-noreconall" / "out"
        / "sub-pixar008" / "func" / "sub-pixar008_task-pixar_desc-coreg_boldref.nii.gz"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or bold is None or not bold.is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000228 recordings were not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(sd=sd, bold=bold) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        "FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING": "Thu Jan  1 00:00:00 1970",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_coreg", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (
            r"OptTimeSec +[0-9.]+ sec",
            r"OptTimeMin +[0-9.]+ min",
            r"mri_coreg RunTimeSec +[0-9.]+ sec",
        ),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_coreg", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mri_coreg {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_coreg {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        f = "registration.lta"
        assert (r_dir / f).read_bytes() == (o_dir / f).read_bytes(), f"{name} ({mode}) {f}"


#: ``AntsN4BiasFieldCorrectionFs``'s call (track C relay 53): ``mri_nu_correct.mni``'s N4 on
#: ds000228's ``orig.mgz`` (the FreeSurfer reference run's subject), ``uchar`` output.
ANTS_N4_CASES = [("nu_correct", ["-i", "{orig}", "-o", "nu0.mgz", "--dtype", "uchar"])]


@pytest.mark.parametrize(("name", "args"), ANTS_N4_CASES)
def test_ants_n4_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "AntsN4BiasFieldCorrectionFs" if ws else None
    orig = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000228-sub-pixar008-v8" / "subjects"
        / "sub-pixar008" / "mri" / "orig.mgz"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or orig is None or not orig.is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000228 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(orig=orig) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["AntsN4BiasFieldCorrectionFs", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--n-threads", "1", "--upstream-defects", mode, "freesurfer",
               "AntsN4BiasFieldCorrectionFs", *words]  # fmt: skip
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"AntsN4BiasFieldCorrectionFs {name} ({mode}): larmorx {mib:.1f} MiB, "
              f"FreeSurfer {fs_mib:.1f}")  # fmt: skip
        assert mib <= allowance(fs_mib), (
            f"AntsN4BiasFieldCorrectionFs {name} ({mode}): larmorx {mib:.0f} MiB, "
            f"FreeSurfer {fs_mib:.0f} MiB"
        )
        if mode == "reproduce":
            f = "nu0.mgz"
            assert (r_dir / f).read_bytes() == (o_dir / f).read_bytes(), f"{name} ({mode}) {f}"


#: ``AntsDenoiseImageFs``'s call (track C relay 54): recon-all's denoiser on ds000228's
#: ``brain.mgz`` (the FreeSurfer reference run's subject; Gaussian noise, ``uchar``).
ANTS_DENOISE_CASES = [("recon_all", ["-i", "{brain}", "-o", "antsdn.brain.mgz"])]


@pytest.mark.parametrize(("name", "args"), ANTS_DENOISE_CASES)
def test_ants_denoise_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "AntsDenoiseImageFs" if ws else None
    brain = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000228-sub-pixar008-v8" / "subjects"
        / "sub-pixar008" / "mri" / "brain.mgz"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or brain is None or not brain.is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000228 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(brain=brain) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["AntsDenoiseImageFs", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--n-threads", "1", "--upstream-defects", mode, "freesurfer",
               "AntsDenoiseImageFs", *words]  # fmt: skip
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"AntsDenoiseImageFs {name} ({mode}): larmorx {mib:.1f} MiB, "
              f"FreeSurfer {fs_mib:.1f}")  # fmt: skip
        assert mib <= allowance(fs_mib), (
            f"AntsDenoiseImageFs {name} ({mode}): larmorx {mib:.0f} MiB, "
            f"FreeSurfer {fs_mib:.0f} MiB"
        )
        # recon-all's call: both modes give FreeSurfer's output.
        f = "antsdn.brain.mgz"
        assert (r_dir / f).read_bytes() == (o_dir / f).read_bytes(), f"{name} ({mode}) {f}"


#: ``mri_em_register``'s calls (track C relay 58): recon-all's two on ds000005's classic recording
#: (``-skull`` on ``nu.mgz`` with the atlas with skull, ``-uns 3 -mask brainmask.mgz`` with the
#: atlas without), on 8 threads (the search's cost; the memory is the atlas's and the volumes').
MRI_EM_REGISTER_CASES = [
    (
        "skull",
        ["-skull", "nu.mgz", "{fsh}/average/RB_all_withskull_2020_01_02.gca", "transforms/t.lta"],
    ),
    (
        "uns",
        [
            "-uns",
            "3",
            "-mask",
            "brainmask.mgz",
            "nu.mgz",
            "{fsh}/average/RB_all_2020-01-02.gca",
            "transforms/t.lta",
        ],
    ),
]


@pytest.mark.parametrize(("name", "args"), MRI_EM_REGISTER_CASES)
def test_mri_em_register_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_em_register" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000005-sub-01-classic" / "subjects"
        / "sub-01" / "mri"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or mri is None or not (mri / "nu.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 classic recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(fsh=exe.parent.parent) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "8",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        "FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING": "Thu Jan  1 00:00:00 1970",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            (d / "transforms").mkdir(parents=True)
            for f in ("nu.mgz", "brainmask.mgz"):
                shutil.copyfile(mri / f, d / f)

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_em_register", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (
            r"took \d+ minutes and \d+ seconds",
            r"#VMPC#[^\n]*",
            r"FSRUNTIME@[^\n]*",
        ),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)()
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_em_register", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mri_em_register {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_em_register {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        f = "transforms/t.lta"
        keep = [x for x in (o_dir / f).read_bytes().splitlines() if b"created by" not in x]
        mine = [x for x in (r_dir / f).read_bytes().splitlines() if b"created by" not in x]
        assert mine == keep, f"{name} ({mode}) {f}"


#: ``mri_ca_normalize`` (queue item 3.3-14, track D's relay 62): recon-all's call on ds000005's
#: classic recording (``-c ctrl_pts.mgz -mask brainmask.mgz nu.mgz`` with the atlas and the
#: recording's ``talairach.lta``), one thread, both D13 modes; ``reproduce``'s outputs identical
#: to FreeSurfer's (``fix`` differs where FS-1461 and GLIBC-07 change it).
MRI_CA_NORMALIZE_CASES = [
    (
        "recon-all",
        [
            "-c",
            "ctrl_pts.mgz",
            "-mask",
            "brainmask.mgz",
            "nu.mgz",
            "{fsh}/average/RB_all_2020-01-02.gca",
            "transforms/talairach.lta",
            "norm.mgz",
        ],
    ),
    # track D's relay 64: the same call with the head's nonlinear morph
    (
        "morph",
        [
            "-c",
            "ctrl_pts.mgz",
            "-mask",
            "brainmask.mgz",
            "nu.mgz",
            "{fsh}/average/RB_all_2020-01-02.gca",
            "transforms/talairach.m3z",
            "norm.mgz",
        ],
    ),
]


@pytest.mark.parametrize(("name", "args"), MRI_CA_NORMALIZE_CASES)
def test_mri_ca_normalize_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_ca_normalize" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000005-sub-01-classic" / "subjects"
        / "sub-01" / "mri"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or mri is None or not (mri / "nu.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 classic recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(fsh=exe.parent.parent) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            (d / "transforms").mkdir(parents=True)
            for f in ("nu.mgz", "brainmask.mgz", *(a for a in args if a.startswith("transforms/"))):
                shutil.copyfile(mri / f, d / f)

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_ca_normalize", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (r"took \d+ minutes and \d+ seconds",),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)()
        cmd = [str(lx), "--n-threads", "1", "--upstream-defects", mode, "freesurfer"]
        code, mib = _peak([*cmd, "mri_ca_normalize", *words], env, r_dir)
        assert code == 0
        print(f"mri_ca_normalize {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_ca_normalize {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        if mode == "reproduce":
            for out in ("norm.mgz", "ctrl_pts.mgz"):
                c = fsfiles.compare(
                    o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out
                )
                assert c.same, f"mri_ca_normalize {name} ({mode}) {out}: {c.verdict} {c.detail}"


#: ``mri_ca_register`` (track A's relay 69): recon-all's call on ds000005's classic recording
#: (``-nobigventricles -T transforms/talairach.lta -align-after -mask brainmask.mgz norm.mgz`` with
#: the atlas) with a short schedule (``-levels 1 -n 1``: the same volumes, atlas and morph are held,
#: the registration's descents are cut short; the whole call takes 1.9 hours at one thread), on
#: 8 threads, both D13 modes; ``reproduce``'s morph and label intensities FreeSurfer's.
MRI_CA_REGISTER_CASES = [
    (
        "recon-all-short",
        [
            "-nobigventricles",
            "-levels",
            "1",
            "-n",
            "1",
            "-T",
            "transforms/talairach.lta",
            "-align-after",
            "-mask",
            "brainmask.mgz",
            "norm.mgz",
            "{fsh}/average/RB_all_2020-01-02.gca",
            "transforms/talairach.m3z",
        ],
    ),
    # track A's relay 78: -align (the renormalization by structure alignment through the linear
    # transform, then the reinitialisation from its transforms) in place of -align-after
    (
        "align-short",
        [
            "-nobigventricles",
            "-levels",
            "1",
            "-n",
            "1",
            "-T",
            "transforms/talairach.lta",
            "-align",
            "-mask",
            "brainmask.mgz",
            "norm.mgz",
            "{fsh}/average/RB_all_2020-01-02.gca",
            "transforms/talairach.m3z",
        ],
    ),
]


@pytest.mark.parametrize(("name", "args"), MRI_CA_REGISTER_CASES)
def test_mri_ca_register_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_ca_register" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000005-sub-01-classic" / "subjects"
        / "sub-01" / "mri"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or mri is None or not (mri / "norm.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 classic recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(fsh=exe.parent.parent) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "8",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            (d / "transforms").mkdir(parents=True)
            for f in ("norm.mgz", "brainmask.mgz", "transforms/talairach.lta"):
                shutil.copyfile(mri / f, d / f)

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_ca_register", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (
            r"(#GCAMreg# .* tsec )\S+",
            r"GCAMregister done in \S+ min",
            r" tmin = \S+",
            r"took \d+ hours, \d+ minutes and \d+ seconds",
            r"GCAmapRenormalizeWithAlignment\(\) took \S+ min",
            r"#VMPC#[^\n]*",
            r"FSRUNTIME@[^\n]*",
        ),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)()
        cmd = [str(lx), "--n-threads", "8", "--upstream-defects", mode, "freesurfer"]
        code, mib = _peak([*cmd, "mri_ca_register", *words], env, r_dir)
        assert code == 0
        print(f"mri_ca_register {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_ca_register {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        if mode == "reproduce":
            for out in ("transforms/talairach.m3z", "talairach.label_intensities.txt"):
                c = fsfiles.compare(
                    o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out
                )
                assert c.same, f"mri_ca_register {name} ({mode}) {out}: {c.verdict} {c.detail}"


#: ``mri_ca_label`` (track A's relay 80): recon-all's call on ds000005's classic recording with windows of
#: one voxel and one Gibbs pass (``-relabel_unlikely 1 .3 -n 1``: the same volumes, atlas, morph and
#: tables are held; the whole call takes FreeSurfer 26 minutes, its peaks there 2,045 to 2,078 MiB
#: against 1,738 to 1,757), on 4 threads, both D13 modes; ``reproduce``'s labels and label intensities
#: FreeSurfer's.
MRI_CA_LABEL_CASES = [
    (
        "recon-all-short",
        [
            "-relabel_unlikely",
            "1",
            ".3",
            "-n",
            "1",
            "-prior",
            "0.5",
            "-align",
            "norm.mgz",
            "transforms/talairach.m3z",
            "{fsh}/average/RB_all_2020-01-02.gca",
            "aseg.auto_noCCseg.mgz",
        ],
    ),
]


@pytest.mark.parametrize(("name", "args"), MRI_CA_LABEL_CASES)
def test_mri_ca_label_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_ca_label" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / "ds000005-sub-01-classic" / "subjects"
        / "sub-01" / "mri"
        if ws
        else None
    )  # fmt: skip
    if exe is None or not exe.is_file() or mri is None or not (mri / "norm.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 classic recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(fsh=exe.parent.parent) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "4",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            (d / "transforms").mkdir(parents=True)
            for f in ("norm.mgz", "transforms/talairach.m3z"):
                shutil.copyfile(mri / f, d / f)

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_ca_label", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (
            r"mri_ca_label (utimesec|stimesec|ru_\w+)\s+\S+",
            r"mri_ca_label took \d+ minutes and \d+ seconds",
            r"GCAmapRenormalizeWithAlignment\(\) took \S+ min",
        ),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)()
        cmd = [str(lx), "--n-threads", "4", "--upstream-defects", mode, "freesurfer"]
        code, mib = _peak([*cmd, "mri_ca_label", *words], env, r_dir)
        assert code == 0
        print(f"mri_ca_label {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_ca_label {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        if mode == "reproduce":
            for out in ("aseg.auto_noCCseg.mgz", "aseg.auto_noCCseg.label_intensities.txt"):
                c = fsfiles.compare(
                    o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out
                )
                assert c.same, f"mri_ca_label {name} ({mode}) {out}: {c.verdict} {c.detail}"


#: ``mri_tessellate``: recon-all's two calls (the left hemisphere 255, the right 127) on ds000005
#: sub-01's classic filled volume (``filled.mgz``: recon-all's ``filled-pretess255.mgz`` and
#: ``127`` are removed after the step; the filled volume has the same size and labels), one thread.
MRI_TESSELLATE_CASES = [
    ("lh", "ds000005-sub-01-classic", ["{mri}/filled.mgz", "255", "lh.orig.nofix"]),
    ("rh", "ds000005-sub-01-classic", ["{mri}/filled.mgz", "127", "rh.orig.nofix"]),
]


@pytest.mark.parametrize(("name", "run", "args"), MRI_TESSELLATE_CASES)
def test_mri_tessellate_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, run, args):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_tessellate" if ws else None
    mri = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects" / "sub-01" / "mri"
        if ws
        else None
    )
    if exe is None or not exe.is_file() or not (mri / "filled.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=mri) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    out = words[-1]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_tessellate", *words], env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_tessellate", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mri_tessellate {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_tessellate {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        c = fsfiles.compare(o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out)
        assert c.same, f"mri_tessellate {name} ({mode}): {c.verdict} {c.detail}"


#: ``mris_extract_main_component``: recon-all's two calls (``../surf/lh.orig.nofix`` written in
#: place, and ``rh.``) on ds000005 sub-01's classic recording, the surfaces as ``mri_tessellate``
#: left them (the recording's files before the step), one thread.
MRIS_EXTRACT_MAIN_COMPONENT_CASES = [
    ("lh", "ds000005-sub-01-classic", "0027-mris_extract_main_component", "lh.orig.nofix"),
    ("rh", "ds000005-sub-01-classic", "0030-mris_extract_main_component", "rh.orig.nofix"),
]


@pytest.mark.parametrize(("name", "run", "step", "surf"), MRIS_EXTRACT_MAIN_COMPONENT_CASES)
def test_mris_extract_main_component_replica_needs_no_more_memory_than_freesurfer(
    tmp_path, name, run, step, surf
):
    import json

    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mris_extract_main_component" if ws else None
    record = ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "record" if ws else None
    if exe is None or not exe.is_file() or not (record / "steps" / f"{step}.json").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    sha = json.loads((record / "steps" / f"{step}.json").read_text(encoding="utf-8"))["before"][
        f"surf/{surf}"
    ]
    src = tmp_path / "in" / surf
    src.parent.mkdir()
    shutil.copyfile(record / "blobs" / sha[:2] / sha, src)
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    words = [str(src), surf]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mris_extract_main_component", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mris_extract_main_component"]
        code, mib = _peak([*cmd, *words], env, r_dir)
        assert code == 0
        print(
            f"mris_extract_main_component {name} ({mode}): larmorx {mib:.1f} MiB, "
            f"FreeSurfer {fs_mib:.1f}"
        )
        assert mib <= allowance(fs_mib), (
            f"mris_extract_main_component {name} ({mode}): larmorx {mib:.0f} MiB, "
            f"FreeSurfer {fs_mib:.0f} MiB"
        )
        c = fsfiles.compare(
            o_dir / surf, r_dir / surf, fsfiles.Context(any_directory=True), name=surf
        )
        assert c.same, f"mris_extract_main_component {name} ({mode}): {c.verdict} {c.detail}"


#: ``mris_defects_pointset`` (queue item 3.4-30): the call ``defect2seg`` makes for each hemisphere
#: (``-s <hemi>.orig.nofix -d <hemi>.defect_labels -o <hemi>.defects.pointset --label
#: <hemi>.nofix.cortex.label``) on ds000005 sub-01's classic recording (the subject's files, which
#: no later step changes), one thread.
MRIS_DEFECTS_POINTSET_CASES = [("lh",), ("rh",)]


@pytest.mark.parametrize(("hemi",), MRIS_DEFECTS_POINTSET_CASES)
def test_mris_defects_pointset_replica_needs_no_more_memory_than_freesurfer(tmp_path, hemi):
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mris_defects_pointset" if ws else None
    subj = (
        ws
        / "oracles"
        / "freesurfer-8.2.0"
        / "runs"
        / "ds000005-sub-01-classic"
        / "subjects"
        / "sub-01"
        if ws
        else None
    )
    if exe is None or not exe.is_file() or not (subj / "surf" / f"{hemi}.defect_labels").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    src = tmp_path / "in"
    src.mkdir()
    for rel in (f"surf/{hemi}.orig.nofix", f"surf/{hemi}.defect_labels",
                f"label/{hemi}.nofix.cortex.label"):  # fmt: skip
        shutil.copyfile(subj / rel, src / Path(rel).name)
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    out = f"{hemi}.defects.pointset"
    words = ["-s", str(src / f"{hemi}.orig.nofix"), "-d", str(src / f"{hemi}.defect_labels"),
             "-o", out, "--label", str(src / f"{hemi}.nofix.cortex.label")]  # fmt: skip
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mris_defects_pointset", *words], env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mris_defects_pointset"]
        code, mib = _peak([*cmd, *words], env, r_dir)
        assert code == 0
        print(
            f"mris_defects_pointset {hemi} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}"
        )
        assert mib <= allowance(fs_mib), (
            f"mris_defects_pointset {hemi} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        assert (r_dir / out).read_bytes() == (o_dir / out).read_bytes(), (
            f"mris_defects_pointset {hemi} ({mode}): the point sets differ"
        )


#: ``mris_smooth`` (queue item 3.4-15, track D's relay 66): recon-all's two calls on ds000005's
#: left surfaces (the recording's ``lh.orig.nofix`` and ``lh.white.preaparc``), one thread.
MRIS_SMOOTH_CASES = [
    ("nofix", ["-nw", "-seed", "1234", "{surf}/lh.orig.nofix", "lh.smoothwm.nofix"]),
    ("preaparc", ["-n", "3", "-nw", "-seed", "1234", "{surf}/lh.white.preaparc", "lh.smoothwm"]),
]


@pytest.mark.parametrize(("name", "args"), MRIS_SMOOTH_CASES)
def test_mris_smooth_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mris_smooth" if ws else None
    run = "ds000005-sub-01-classic"
    surf = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects" / "sub-01" / "surf"
        if ws
        else None
    )
    if exe is None or not exe.is_file() or not (surf / "lh.orig.nofix").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(surf=surf) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    out = words[-1]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mris_smooth", *words], env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mris_smooth", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mris_smooth {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mris_smooth {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        c = fsfiles.compare(o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out)
        assert c.same, f"mris_smooth {name} ({mode}): {c.verdict} {c.detail}"


#: ``mri_label2label``: recon-all's two kinds of call on the recorded heads' files (the files they
#: read are never written again after the step): an ``fsaverage`` label mapped to the subject
#: (``--srcsubject fsaverage ... --regmethod surface``) and ``--label-cortex`` (an ``int``
#: segmentation in the classic stream, a ``float`` one in v8), one thread.
MRI_LABEL2LABEL_CASES = [
    ("map", "ds000005-sub-01-classic"),
    ("cortex", "ds000005-sub-01-classic"),
    ("cortex", "ds005454-sub-16-v8"),
    # relay 67: a source mask (the thickness as a paint file) and the barycentric fill
    ("mask", "ds000005-sub-01-classic"),
    ("bary", "ds000005-sub-01-classic"),
]


@pytest.mark.parametrize(("kind", "run"), MRI_LABEL2LABEL_CASES)
def test_mri_label2label_replica_needs_no_more_memory_than_freesurfer(tmp_path, kind, run):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_label2label" if ws else None
    subjects = ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects" if ws else None
    if exe is None or not exe.is_file() or not subjects.is_dir():
        pytest.skip("FreeSurfer 8.2.0 or the recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    subj = next(p.name for p in subjects.iterdir() if p.name != "fsaverage")
    sd = tmp_path / "in" / "sd"
    if kind == "map":
        files = [
            "fsaverage/surf/lh.sphere.reg",
            "fsaverage/surf/lh.white",
            "fsaverage/label/lh.BA1_exvivo.label",
            f"{subj}/surf/lh.white",
            f"{subj}/surf/lh.sphere.reg",
        ]
        words = ["--srcsubject", "fsaverage", "--srclabel",
                 str(sd / "fsaverage/label/lh.BA1_exvivo.label"), "--trgsubject", subj,
                 "--trglabel", "./lh.BA1_exvivo.label", "--hemi", "lh", "--regmethod", "surface"]  # fmt: skip
        out = "lh.BA1_exvivo.label"
    elif kind == "mask":
        files = [
            "fsaverage/surf/lh.sphere.reg",
            "fsaverage/surf/lh.white",
            f"{subj}/label/lh.BA1_exvivo.label",
            f"{subj}/surf/lh.white",
            f"{subj}/surf/lh.sphere.reg",
            f"{subj}/surf/lh.thickness",
        ]
        words = ["--srcsubject", subj, "--srclabel", str(sd / f"{subj}/label/lh.BA1_exvivo.label"),
                 "--trgsubject", "fsaverage", "--trglabel", "./lh.BA1.masked.label", "--hemi", "lh",
                 "--regmethod", "surface", "--srcmask", str(sd / f"{subj}/surf/lh.thickness"), "2.5",
                 "paint"]  # fmt: skip
        out = "lh.BA1.masked.label"
    elif kind == "bary":
        files = [f"{subj}/surf/lh.white", f"{subj}/label/lh.BA1_exvivo.label"]
        words = ["--baryfill", str(sd / f"{subj}/surf/lh.white"),
                 str(sd / f"{subj}/label/lh.BA1_exvivo.label"), "0.1", "./lh.BA1.filled.label"]  # fmt: skip
        out = "lh.BA1.filled.label"
    else:
        files = [f"{subj}/surf/lh.white.preaparc", f"{subj}/mri/aseg.presurf.mgz"]
        words = ["--label-cortex", str(sd / f"{subj}/surf/lh.white.preaparc"),
                 str(sd / f"{subj}/mri/aseg.presurf.mgz"), "1", "lh.cortex+hipamyg.label"]  # fmt: skip
        out = "lh.cortex+hipamyg.label"
    for rel in files:
        (sd / rel).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(subjects / rel, sd / rel)
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        "SUBJECTS_DIR": str(sd),
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_label2label", *words], env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_label2label"]
        code, mib = _peak([*cmd, *words], env, r_dir)
        assert code == 0
        print(
            f"mri_label2label {kind} {run} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}"
        )
        assert mib <= allowance(fs_mib), (
            f"mri_label2label {kind} {run} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        if kind == "mask" and mode == "fix":
            continue  # FS-1498: the default keeps each masked point's own position
        c = fsfiles.compare(o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out)
        assert c.same, f"mri_label2label {kind} {run} ({mode}): {c.verdict} {c.detail}"


#: ``defect2seg`` (queue item 3.4-31, track C's relay 68): recon-all's call ``--s sub-01 --cortex``
#: (for each hemisphere mri_label2label --label-cortex, mri_label2vol --defects and
#: mris_defects_pointset) on a recorded head's files, one thread, ``FREESURFER_SEED`` set (the
#: defect segmentation's colour table), against FreeSurfer's script, whose process tree's peak is
#: its largest program's; the port runs the three programs in its own process.
DEFECT2SEG_CASES = [("ds000005-sub-01-classic",)]


@pytest.mark.parametrize(("run",), DEFECT2SEG_CASES)
def test_defect2seg_replica_needs_no_more_memory_than_freesurfer(tmp_path, run):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "defect2seg" if ws else None
    subj = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects" / "sub-01" if ws else None
    )
    files = ("surf/lh.orig.nofix", "surf/rh.orig.nofix", "surf/lh.defect_labels",
             "surf/rh.defect_labels", "mri/orig.mgz", "mri/aseg.presurf.mgz")  # fmt: skip
    if exe is None or not exe.is_file() or not all((subj / f).is_file() for f in files):
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")

    def env_of(d: Path) -> dict[str, str]:
        return {
            "PATH": f"{exe.parent}:/usr/bin:/bin",
            "LC_ALL": "C",
            "LANG": "C",
            "TZ": "UTC",
            "OMP_NUM_THREADS": "1",
            "USER": "memory",
            "HOME": str(d),
            "FS_DISABLE_LANG": "1",
            "FREESURFER_SEED": "1234",
            **freesurfer_env(),
            "SUBJECTS_DIR": str(d / "subj"),
        }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            for f in ("surf", "mri", "label", "scripts"):
                (d / "subj" / "sub-01" / f).mkdir(parents=True)
            for f in files:
                shutil.copyfile(subj / f, d / "subj" / "sub-01" / f)

        reset()
        return reset

    # the varying lines: dates, run times, the process number, peaks
    volatile = (
        r"(?m)^(?:[A-Z][a-z]{2} ){2}[ \d]\d \d\d:\d\d:\d\d \w+ \d{4}$",
        r"(?<=Started at ).*",
        r"(?<=Ended   at ).*",
        r"(?<=-Run-Time-Sec )\d+",
        r"(?<=-Run-Time-Min )[\d.]+",
        r"(?<=-Run-Time-Hours )[\d.]+",
        r"(?m)(?<=^pid )\d+",
        r"(?<=#VMPC# mris_defects_pointset )\d+",
    )
    words = ["--s", "sub-01", "--cortex"]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["defect2seg", *words], env_of(o_dir), "freesurfer", fresh(o_dir), o_dir, volatile,
        "freesurfer",
    )  # fmt: skip
    assert code == 0
    outs = ("mri/surface.defects.mgz", "surf/lh.defects.pointset", "surf/rh.defects.pointset",
            "label/lh.nofix.cortex.label", "label/rh.nofix.cortex.label")  # fmt: skip
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "defect2seg", *words]
        code, mib = _peak(cmd, env_of(r_dir), r_dir)
        assert code == 0
        print(f"defect2seg {run} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"defect2seg {run} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        for out in outs:
            a = o_dir / "subj" / "sub-01" / out
            b = r_dir / "subj" / "sub-01" / out
            c = fsfiles.compare(a, b, fsfiles.Context(any_directory=True), name=Path(out).name)
            assert c.same, f"defect2seg {run} ({mode}) {out}: {c.verdict} {c.detail}"


#: ``mris_inflate`` (queue item 3.4-16, track D's relay 69): recon-all's two calls on ds000005's
#: left surfaces (the recording's ``lh.smoothwm.nofix`` and ``lh.smoothwm``), one thread.
MRIS_INFLATE_CASES = [
    ("nofix", ["-no-save-sulc", "{surf}/lh.smoothwm.nofix", "lh.inflated.nofix"]),
    ("final", ["{surf}/lh.smoothwm", "lh.inflated"]),
]


@pytest.mark.parametrize(("name", "args"), MRIS_INFLATE_CASES)
def test_mris_inflate_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mris_inflate" if ws else None
    run = "ds000005-sub-01-classic"
    surf = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects" / "sub-01" / "surf"
        if ws
        else None
    )
    if exe is None or not exe.is_file() or not (surf / "lh.smoothwm.nofix").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(surf=surf) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    out = words[-1]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mris_inflate", *words], env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mris_inflate", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mris_inflate {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mris_inflate {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        c = fsfiles.compare(o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out)
        assert c.same, f"mris_inflate {name} ({mode}): {c.verdict} {c.detail}"


#: ``mris_remove_intersection`` (queue item 3.4-33): recon-all's call (``../surf/lh.orig`` corrected
#: in place) on two classic recordings: ds000005 sub-01 (no intersection) and ds004173 sub-603309
#: (156 intersecting faces, 16 steps without progress, the best positions restored), one thread.
MRIS_REMOVE_INTERSECTION_CASES = [
    ("ds000005", "ds000005-sub-01-classic", "0042-mris_remove_intersection"),
    ("ds004173", "ds004173-sub-603309-classic", "0042-mris_remove_intersection"),
]


@pytest.mark.parametrize(("name", "run", "step"), MRIS_REMOVE_INTERSECTION_CASES)
def test_mris_remove_intersection_replica_needs_no_more_memory_than_freesurfer(
    tmp_path, name, run, step
):
    import json

    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mris_remove_intersection" if ws else None
    record = ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "record" if ws else None
    if exe is None or not exe.is_file() or not (record / "steps" / f"{step}.json").is_file():
        pytest.skip(f"FreeSurfer 8.2.0 or the {name} recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    surf = "lh.orig"
    sha = json.loads((record / "steps" / f"{step}.json").read_text(encoding="utf-8"))["before"][
        f"surf/{surf}"
    ]
    src = tmp_path / "in" / surf
    src.parent.mkdir()
    shutil.copyfile(record / "blobs" / sha[:2] / sha, src)
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    words = [str(src), surf]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mris_remove_intersection", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mris_remove_intersection"]
        code, mib = _peak([*cmd, *words], env, r_dir)
        assert code == 0
        print(
            f"mris_remove_intersection {name} ({mode}): larmorx {mib:.1f} MiB, "
            f"FreeSurfer {fs_mib:.1f}"
        )
        assert mib <= allowance(fs_mib), (
            f"mris_remove_intersection {name} ({mode}): larmorx {mib:.0f} MiB, "
            f"FreeSurfer {fs_mib:.0f} MiB"
        )
        c = fsfiles.compare(
            o_dir / surf, r_dir / surf, fsfiles.Context(any_directory=True), name=surf
        )
        assert c.same, f"mris_remove_intersection {name} ({mode}): {c.verdict} {c.detail}"


#: ``mris_euler_number`` (queue item 3.4-25): recon-all's call (``../surf/lh.orig.premesh``) on two
#: classic recordings (ds000005 sub-01, ds004173 sub-603309), and ``-p`` (the steep links removed,
#: the patch written) on ds004173's surface, one thread.
MRIS_EULER_NUMBER_CASES = [
    ("ds000005", "ds000005-sub-01-classic", False),
    ("ds004173", "ds004173-sub-603309-classic", False),
    ("ds004173-p", "ds004173-sub-603309-classic", True),
]


@pytest.mark.parametrize(("name", "run", "patch"), MRIS_EULER_NUMBER_CASES)
def test_mris_euler_number_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, run, patch):
    import json

    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mris_euler_number" if ws else None
    record = ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "record" if ws else None
    step = "0040-mris_remesh"
    if exe is None or not exe.is_file() or not (record / "steps" / f"{step}.json").is_file():
        pytest.skip(f"FreeSurfer 8.2.0 or the {name} recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    surf = "lh.orig.premesh"
    # the surface as recon-all's call read it: the remesher's input, which nothing changes between
    sha = json.loads((record / "steps" / f"{step}.json").read_text(encoding="utf-8"))["before"][
        f"surf/{surf}"
    ]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()
            shutil.copyfile(record / "blobs" / sha[:2] / sha, d / surf)

        reset()
        return reset

    words = ["-p", surf] if patch else [surf]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mris_euler_number", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mris_euler_number"]
        code, mib = _peak([*cmd, *words], env, r_dir)
        assert code == 0
        print(f"mris_euler_number {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mris_euler_number {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        if patch:
            edit = f"{surf}.edit"
            assert (r_dir / edit).read_bytes() == (o_dir / edit).read_bytes(), (
                f"mris_euler_number {name} ({mode}): the patch differs"
            )


#: ``mris_sphere`` (queue item 3.4-17, track D's relay 72): recon-all's quick call on ds000005's left
#: surface (the recording's ``lh.inflated.nofix``), one thread (the second call, about a quarter of an
#: hour at one thread on each side, is measured in the program's validation record).
MRIS_SPHERE_CASES = [
    (
        "qsphere",
        [
            "-q",
            "-p",
            "6",
            "-a",
            "128",
            "-seed",
            "1234",
            "{surf}/lh.inflated.nofix",
            "lh.qsphere.nofix",
        ],
    ),
]


@pytest.mark.parametrize(("name", "args"), MRIS_SPHERE_CASES)
def test_mris_sphere_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mris_sphere" if ws else None
    run = "ds000005-sub-01-classic"
    surf = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects" / "sub-01" / "surf"
        if ws
        else None
    )
    if exe is None or not exe.is_file() or not (surf / "lh.inflated.nofix").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(surf=surf) for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    out = words[-1]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mris_sphere", *words], env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mris_sphere", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"mris_sphere {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mris_sphere {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        c = fsfiles.compare(o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out)
        assert c.same, f"mris_sphere {name} ({mode}): {c.verdict} {c.detail}"


#: ``mris_remesh`` (queue item 3.4-32): recon-all's call (``--remesh --iters 3 --input
#: lh.orig.premesh --output lh.orig``) on two classic recordings (ds000005 sub-01, ds004173
#: sub-603309), one thread.
MRIS_REMESH_CASES = [
    ("ds000005", "ds000005-sub-01-classic", "0040-mris_remesh"),
    ("ds004173", "ds004173-sub-603309-classic", "0040-mris_remesh"),
]


@pytest.mark.parametrize(("name", "run", "step"), MRIS_REMESH_CASES)
def test_mris_remesh_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, run, step):
    import json

    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mris_remesh" if ws else None
    record = ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "record" if ws else None
    if exe is None or not exe.is_file() or not (record / "steps" / f"{step}.json").is_file():
        pytest.skip(f"FreeSurfer 8.2.0 or the {name} recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    surf = "lh.orig.premesh"
    sha = json.loads((record / "steps" / f"{step}.json").read_text(encoding="utf-8"))["before"][
        f"surf/{surf}"
    ]
    src = tmp_path / "in" / surf
    src.parent.mkdir()
    shutil.copyfile(record / "blobs" / sha[:2] / sha, src)
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    words = ["--remesh", "--iters", "3", "--input", str(src), "--output", "lh.orig"]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mris_remesh", *words], env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mris_remesh"]
        code, mib = _peak([*cmd, *words], env, r_dir)
        assert code == 0
        print(f"mris_remesh {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mris_remesh {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        c = fsfiles.compare(
            o_dir / "lh.orig",
            r_dir / "lh.orig",
            fsfiles.Context(any_directory=True),
            name="lh.orig",
        )
        assert c.same, f"mris_remesh {name} ({mode}): {c.verdict} {c.detail}"


#: ``mris_topo_fixer`` (queue items 3.4-26 to 3.4-28, relay 76 of track D): recon-all's call on ds000005
#: sub-01's left hemisphere (classic, the recorded ``lh.orig.nofix`` with its ``lh.qsphere.nofix`` as
#: ``lh.qsphere``, ``brain.mgz``, ``wm.mgz``; 19 defects), one thread, ``SUBJECTS_DIR`` the run's folder;
#: the corrected surface compared with FreeSurfer's (``reproduce``).
MRIS_TOPO_FIXER_CASES = [("ds000005-lh", "ds000005-sub-01-classic", "sub-01", "lh")]


@pytest.mark.parametrize(("name", "run", "sub", "hemi"), MRIS_TOPO_FIXER_CASES)
def test_mris_topo_fixer_replica_needs_no_more_memory_than_freesurfer(
    tmp_path, name, run, sub, hemi
):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mris_topo_fixer" if ws else None
    subj = ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects" / sub if ws else None
    if exe is None or not exe.is_file() or not (subj / "surf" / f"{hemi}.orig.nofix").is_file():
        pytest.skip(f"FreeSurfer 8.2.0 or the {name} run was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    copies = {
        f"surf/{hemi}.orig.nofix": f"surf/{hemi}.orig.nofix",
        f"surf/{hemi}.qsphere.nofix": f"surf/{hemi}.qsphere",
        "mri/brain.mgz": "mri/brain.mgz",
        "mri/wm.mgz": "mri/wm.mgz",
    }
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        "SUBJECTS_DIR": ".",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            for src, rel in copies.items():
                dst = d / "sub" / rel
                dst.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(subj / src, dst)

        reset()
        return reset

    words = [
        "-orig_name", "orig.nofix", "-out_name", "orig.premesh", "-mgz", "-warnings", "-seed",
        "1234", "sub", hemi,
    ]  # fmt: skip
    out = f"sub/surf/{hemi}.orig.premesh"
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mris_topo_fixer", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (r"topology fixing took [0-9.]+ minutes",),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mris_topo_fixer"]
        code, mib = _peak([*cmd, *words], env, r_dir)
        assert code == 0
        print(f"mris_topo_fixer {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mris_topo_fixer {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        if mode == "reproduce":
            c = fsfiles.compare(
                o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out
            )
            assert c.same, f"mris_topo_fixer {name} ({mode}): {c.verdict} {c.detail}"


#: ``mris_fix_topology`` (queue items 3.4-18 to 3.4-24, relay 75 of track C): recon-all's call (the genetic
#: search, seed 1234) on ds000005 sub-01's right hemisphere (classic, 79 defects), one thread; the
#: corrected surface compared with FreeSurfer's (``reproduce``).
MRIS_FIX_TOPOLOGY_CASES = [
    ("ds000005-rh", "ds000005-sub-01-classic", "0038-mris_fix_topology", "rh"),
]


@pytest.mark.parametrize(("name", "run", "step", "hemi"), MRIS_FIX_TOPOLOGY_CASES)
def test_mris_fix_topology_replica_needs_no_more_memory_than_freesurfer(
    tmp_path, name, run, step, hemi
):
    import json

    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mris_fix_topology" if ws else None
    record = ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "record" if ws else None
    if exe is None or not exe.is_file() or not (record / "steps" / f"{step}.json").is_file():
        pytest.skip(f"FreeSurfer 8.2.0 or the {name} recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    before = json.loads((record / "steps" / f"{step}.json").read_text(encoding="utf-8"))["before"]
    inputs = [
        f"surf/{hemi}.qsphere.nofix",
        f"surf/{hemi}.orig.nofix",
        f"surf/{hemi}.inflated.nofix",
        "mri/brain.mgz",
        "mri/wm.mgz",
    ]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            for rel in inputs:
                dst = d / "sub" / rel
                dst.parent.mkdir(parents=True, exist_ok=True)
                sha = before[rel]
                shutil.copyfile(record / "blobs" / sha[:2] / sha, dst)

        reset()
        return reset

    words = [
        "-threads", "1", "-mgz", "-sdir", ".", "-sphere", "qsphere.nofix", "-inflated",
        "inflated.nofix", "-orig", "orig.nofix", "-out", "orig.premesh", "-ga", "-seed", "1234",
        "sub", hemi,
    ]  # fmt: skip
    out = f"sub/surf/{hemi}.orig.premesh"
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mris_fix_topology", *words], env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mris_fix_topology"]
        code, mib = _peak([*cmd, *words], env, r_dir)
        assert code == 0
        print(f"mris_fix_topology {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mris_fix_topology {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        if mode == "reproduce":
            c = fsfiles.compare(
                o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out
            )
            assert c.same, f"mris_fix_topology {name} ({mode}): {c.verdict} {c.detail}"


#: ``mris_autodet_gwstats`` (queue item 3.5-06, track F's relay 1): recon-all's call (``--o
#: ../surf/autodet.gw.stats.lh.dat --i brain.finalsurfs.mgz --wm wm.mgz --surf
#: ../surf/lh.orig.premesh``) on two classic recordings, one thread.
MRIS_AUTODET_GWSTATS_CASES = [
    ("ds000005", "ds000005-sub-01-classic"),
    ("ds004173", "ds004173-sub-603309-classic"),
]


@pytest.mark.parametrize(("name", "run"), MRIS_AUTODET_GWSTATS_CASES)
def test_mris_autodet_gwstats_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, run):
    import hashlib
    import json

    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mris_autodet_gwstats" if ws else None
    record = ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "record" if ws else None
    step = "0044-mris_autodet_gwstats"
    if exe is None or not exe.is_file() or not (record / "steps" / f"{step}.json").is_file():
        pytest.skip(f"FreeSurfer 8.2.0 or the {name} recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    rec = json.loads((record / "steps" / f"{step}.json").read_text(encoding="utf-8"))
    before, recorded = rec["before"], rec["outputs"]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }
    inputs = ["mri/brain.finalsurfs.mgz", "mri/wm.mgz", "surf/lh.orig.premesh"]

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            for rel in inputs:
                dst = d / rel
                dst.parent.mkdir(parents=True, exist_ok=True)
                sha = before[rel]
                shutil.copyfile(record / "blobs" / sha[:2] / sha, dst)

        reset()
        return reset

    out = "surf/autodet.gw.stats.lh.dat"
    words = [
        "--o", f"../{out}", "--i", "brain.finalsurfs.mgz", "--wm", "wm.mgz", "--surf",
        "../surf/lh.orig.premesh",
    ]  # fmt: skip
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mris_autodet_gwstats", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir / "mri",
        (),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mris_autodet_gwstats"]
        code, mib = _peak([*cmd, *words], env, r_dir / "mri")
        assert code == 0
        print(
            f"mris_autodet_gwstats {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}"
        )
        assert mib <= allowance(fs_mib), (
            f"mris_autodet_gwstats {name} ({mode}): larmorx {mib:.0f} MiB, "
            f"FreeSurfer {fs_mib:.0f} MiB"
        )
        got = hashlib.sha256((r_dir / out).read_bytes()).hexdigest()
        assert got == recorded[out], f"mris_autodet_gwstats {name} ({mode}): the statistics differ"


#: ``mris_curvature`` (queue item 3.5-12, track F's relay 1): recon-all's two calls (``-w -seed 1234
#: lh.white.preaparc`` and ``-seed 1234 -thresh .999 -n -a 5 -w -distances 10 10 lh.inflated``) on
#: ds000005 sub-01's classic recording, one thread; and the second on the default count, every logical
#: processor (2026-12-27: 4 MB a thread before, 458 MiB on 32 against FreeSurfer's 323 on any count).
MRIS_CURVATURE_CASES = [
    ("white", "ds000005-sub-01-classic", "0056-mris_curvature", "1"),
    ("inflated", "ds000005-sub-01-classic", "0057-mris_curvature", "1"),
    ("inflated, every processor", "ds000005-sub-01-classic", "0057-mris_curvature", None),
]


@pytest.mark.parametrize(("name", "run", "step", "threads"), MRIS_CURVATURE_CASES)
def test_mris_curvature_replica_needs_no_more_memory_than_freesurfer(
    tmp_path, name, run, step, threads
):
    import hashlib
    import json

    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mris_curvature" if ws else None
    record = ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "record" if ws else None
    if exe is None or not exe.is_file() or not (record / "steps" / f"{step}.json").is_file():
        pytest.skip(f"FreeSurfer 8.2.0 or the {run} recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    rec = json.loads((record / "steps" / f"{step}.json").read_text(encoding="utf-8"))
    words = rec["argv"][1:]
    surf = words[-1]
    sha = rec["before"][f"surf/{surf}"]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()
            shutil.copyfile(record / "blobs" / sha[:2] / sha, d / surf)

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mris_curvature", *words], env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mris_curvature"]
        mine = {k: v for k, v in env.items() if threads or k != "OMP_NUM_THREADS"}
        code, mib = _peak([*cmd, *words], mine, r_dir)
        assert code == 0
        print(f"mris_curvature {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mris_curvature {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        for kind in ("H", "K"):
            got = hashlib.sha256((r_dir / f"{surf}.{kind}").read_bytes()).hexdigest()
            assert got == rec["outputs"][f"surf/{surf}.{kind}"], (
                f"mris_curvature {name} ({mode}): {surf}.{kind} differs"
            )


#: ``mris_jacobian`` (queue item 3.5-15, track F's relay 1): recon-all's call (``../surf/lh.white.preaparc
#: ../surf/lh.sphere.reg ../surf/lh.jacobian_white`` in the subject's ``scripts`` folder) on two classic
#: recordings, one thread.
MRIS_JACOBIAN_CASES = [
    ("ds000005", "ds000005-sub-01-classic"),
    ("ds004173", "ds004173-sub-603309-classic"),
]


@pytest.mark.parametrize(("name", "run"), MRIS_JACOBIAN_CASES)
def test_mris_jacobian_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, run):
    import hashlib
    import json

    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mris_jacobian" if ws else None
    record = ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "record" if ws else None
    steps = sorted(record.glob("steps/*-mris_jacobian.json")) if record else []
    if exe is None or not exe.is_file() or not steps:
        pytest.skip(f"FreeSurfer 8.2.0 or the {name} recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    rec = json.loads(steps[0].read_text(encoding="utf-8"))
    words = rec["argv"][1:]
    inputs = [w[len("../") :] for w in words[:2]]
    out = words[2][len("../") :]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            (d / "scripts").mkdir(parents=True)
            for rel in inputs:
                dst = d / rel
                dst.parent.mkdir(parents=True, exist_ok=True)
                sha = rec["before"][rel]
                shutil.copyfile(record / "blobs" / sha[:2] / sha, dst)

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mris_jacobian", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir / "scripts",
        (),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mris_jacobian"]
        code, mib = _peak([*cmd, *words], env, r_dir / "scripts")
        assert code == 0
        print(f"mris_jacobian {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mris_jacobian {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        got = hashlib.sha256((r_dir / out).read_bytes()).hexdigest()
        assert got == rec["outputs"][out], f"mris_jacobian {name} ({mode}): the curvature differs"


#: Wave 3.5's programs through one test (track F): the program, the case's name and its run; the
#: first recorded call of the run as the program's probe (``validation/probes/fs-cortex``) lays it
#: out, one thread.
CORTEX_CASES = [
    ("mrisp_paint", "ds000005", "ds000005-sub-01-classic"),
    ("mrisp_paint", "ds004173", "ds004173-sub-603309-classic"),
    ("mris_curvature_stats", "ds000005", "ds000005-sub-01-classic"),
    ("mris_curvature_stats", "ds004173", "ds004173-sub-603309-classic"),
    ("mris_anatomical_stats", "ds000005", "ds000005-sub-01-classic"),
    ("mris_anatomical_stats", "ds004173", "ds004173-sub-603309-classic"),
    ("mri_brainvol_stats", "ds000005", "ds000005-sub-01-classic"),
    ("mri_brainvol_stats", "ds004173", "ds004173-sub-603309-classic"),
    ("mri_relabel_hypointensities", "ds000005", "ds000005-sub-01-classic"),
    ("mri_relabel_hypointensities", "ds004173", "ds004173-sub-603309-classic"),
    ("mris_label2annot", "ds000005", "ds000005-sub-01-classic"),
    ("mris_label2annot", "ds004173", "ds004173-sub-603309-classic"),
    ("mri_surf2volseg", "ds000005", "ds000005-sub-01-classic"),
    ("mri_surf2volseg", "ds004173", "ds004173-sub-603309-classic"),
    ("mri_cor2label", "ds000005", "ds000005-sub-01-classic"),
    ("mri_cor2label", "ds004173", "ds004173-sub-603309-classic"),
    ("mris_convert", "ds000005", "ds000005-sub-01-classic"),
    ("mris_convert", "ds004173", "ds004173-sub-603309-classic"),
    ("mri_vol2surf", "ds000005", "ds000005-sub-01-classic"),
    ("mri_vol2surf", "ds004173", "ds004173-sub-603309-classic"),
    ("vertexvol", "ds000005", "ds000005-sub-01-classic"),
    ("vertexvol", "ds004173", "ds004173-sub-603309-classic"),
    ("label-cortex", "ds000005", "ds000005-sub-01-v8"),
    ("label-cortex", "ds004173", "ds004173-sub-603309-classic"),
    ("pctsurfcon", "ds000005", "ds000005-sub-01-classic"),
    ("pctsurfcon", "ds004173", "ds004173-sub-603309-classic"),
    ("mri_segstats", "ds000005", "ds000005-sub-01-classic"),
    ("mri_segstats", "ds004173", "ds004173-sub-603309-classic"),
    ("mri_volsynth", "ds000005", "ds000005-sub-01-classic"),
    ("mri_volsynth", "ds004173", "ds004173-sub-603309-classic"),
]


@pytest.mark.parametrize(("program", "name", "run"), CORTEX_CASES)
def test_cortex_replica_needs_no_more_memory_than_freesurfer(tmp_path, program, name, run):
    import importlib.util

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    probes = Path(__file__).resolve().parents[2] / "validation" / "probes" / "fs-cortex"
    file = program.replace("-", "_")
    spec = importlib.util.spec_from_file_location(f"fs_cortex_{file}", probes / f"{file}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    import harness as cortex

    try:
        h = cortex.Harness(module.SPEC, 1)
    except SystemExit as e:
        pytest.skip(str(e))
    record = h.runs / run / "record"
    if not h.exe.is_file() or not (record / "steps").is_dir():
        pytest.skip(f"FreeSurfer 8.2.0 or the {name} recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    call = module.SPEC.calls(record, 1)[0]
    given = {**h.env, **call.env, "USER": "memory"}

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            h.lay_out(record, call, d)

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    env = cortex.resolved(given, o_dir)
    code, fs_mib = _original_peak(
        [program, *call.args], env, "freesurfer", fresh(o_dir), o_dir / call.cwd, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", program]
        code, mib = _peak([*cmd, *call.args], cortex.resolved(given, r_dir), r_dir / call.cwd)
        assert code == 0
        print(f"{program} {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"{program} {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        if mode == "reproduce":
            for out, sha in call.recorded.items():
                assert h.as_recorded(record, r_dir / out, sha), (
                    f"{program} {name} ({mode}): {out} differs"
                )


#: ``mri_watershed`` (queue items 3.6-02 to 3.6-06, track G's relay 2): recon-all's call (the atlas and
#: its transform) on ds000005 sub-01 (classic) and the watershed alone, one thread; the skull-stripped
#: volume compared with FreeSurfer's (``reproduce``).
MRI_WATERSHED_CASES = [("recon-all", ()), ("wat", ("-wat",))]


@pytest.mark.parametrize(("name", "options"), MRI_WATERSHED_CASES)
def test_mri_watershed_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, options):
    import json

    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_watershed" if ws else None
    run, step = "ds000005-sub-01-classic", "0012-mri_watershed"
    record = ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "record" if ws else None
    if exe is None or not exe.is_file() or not (record / "steps" / f"{step}.json").is_file():
        pytest.skip(f"FreeSurfer 8.2.0 or the {run} recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    before = json.loads((record / "steps" / f"{step}.json").read_text(encoding="utf-8"))["before"]
    lta = "transforms/talairach_with_skull.lta"
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            for rel in ("T1.mgz", lta):
                dst = d / rel
                dst.parent.mkdir(parents=True, exist_ok=True)
                sha = before[f"mri/{rel}"]
                shutil.copyfile(record / "blobs" / sha[:2] / sha, dst)

        reset()
        return reset

    gca = str(ws / FS_HOME / "average" / "RB_all_withskull_2020_01_02.gca")
    words = ["-T1", *options, *(() if options else ("-brain_atlas", gca, lta)), "T1.mgz", "out.mgz"]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_watershed", *words], env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mri_watershed"]
        code, mib = _peak([*cmd, *words], env, r_dir)
        assert code == 0
        print(f"mri_watershed {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_watershed {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        if mode == "reproduce":
            c = fsfiles.compare(
                o_dir / "out.mgz",
                r_dir / "out.mgz",
                fsfiles.Context(any_directory=True),
                name="out.mgz",
            )
            assert c.same, f"mri_watershed {name} ({mode}): {c.verdict} {c.detail}"


#: What ``mris_register`` prints of the clock and of its own memory.
MRIS_REGISTER_VOLATILE = (
    r"(?<=registration took )[0-9.]+(?= hours)",
    r"(?m)(?<=^FSRUNTIME@ )(.*?)[0-9.]+(?= hours)",
    r"(?m)(?<=^#VMPC# mris_register VmPeak ) *[0-9]+",
    r"(?<=negative triangles  VmPeak )[0-9]+",
    r"(?<=elapsed since starting=)[0-9.]+(?= min)",
    r"(?<=MRISrigidBodyAlignGlobal\(\) done ) *[0-9.]+(?= min)",
)


def test_mris_register_replica_needs_no_more_memory_than_freesurfer(tmp_path):
    """``mris_register`` (queue items 3.5-13 and 3.5-14, track C's relay 78): recon-all's call on
    ds000005's left hemisphere with 16 averages and one step a round (every map, both surfaces, the
    rigid search and the first 16,384 averages; the whole call takes some ten minutes), one thread."""
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mris_register" if ws else None
    run = "ds000005-sub-01-classic"
    surf = (
        ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects" / "sub-01" / "surf"
        if ws
        else None
    )
    if exe is None or not exe.is_file() or not (surf / "lh.sphere").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    atlas = exe.parent.parent / "average" / "lh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif"
    words = ["-curv", "-a", "16", "-n", "1", f"{surf}/lh.sphere", str(atlas), "lh.sphere.reg"]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()

        reset()
        return reset

    out = words[-1]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mris_register", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        MRIS_REGISTER_VOLATILE,
        "freesurfer",
    )
    assert code == 0
    # (the default mode took 208.7 MiB beside these 207.8 and FreeSurfer's 232.7, 2026-12-22: the
    # same work, not repeated here for its minutes)
    r_dir = tmp_path / "larmorx-reproduce"
    fresh(r_dir)
    cmd = [str(lx), "--upstream-defects", "reproduce", "freesurfer", "mris_register", *words]
    code, mib = _peak(cmd, env, r_dir)
    assert code == 0
    print(f"mris_register (reproduce): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
    assert mib <= allowance(fs_mib), (
        f"mris_register: larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
    )
    c = fsfiles.compare(o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out)
    assert c.same, f"mris_register: {c.verdict} {c.detail}"


#: ``mris_place_surface`` (queue items 3.5-07 to 3.5-10, relay 79 of track D): recon-all's pial call on
#: ds000005 sub-01's left hemisphere (classic), one thread; the surface compared with FreeSurfer's.
MRIS_PLACE_SURFACE_CASES = [("ds000005-lh-pial", "ds000005-sub-01-classic", "sub-01", "lh")]


@pytest.mark.parametrize(("name", "run", "sub", "hemi"), MRIS_PLACE_SURFACE_CASES)
def test_mris_place_surface_replica_needs_no_more_memory_than_freesurfer(
    tmp_path, name, run, sub, hemi
):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mris_place_surface" if ws else None
    subj = ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects" / sub if ws else None
    if exe is None or not exe.is_file() or not (subj / "surf" / f"{hemi}.white").is_file():
        pytest.skip(f"FreeSurfer 8.2.0 or the {name} run was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    copies = [
        f"surf/{hemi}.white", f"surf/autodet.gw.stats.{hemi}.dat",
        f"label/{hemi}.cortex.label", f"label/{hemi}.cortex+hipamyg.label",
        f"label/{hemi}.aparc.annot",
        "mri/aseg.presurf.mgz", "mri/wm.mgz", "mri/brain.finalsurfs.mgz",
    ]  # fmt: skip
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        "SUBJECTS_DIR": ".",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            for rel in copies:
                dst = d / rel
                dst.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(subj / rel, dst)

        reset()
        return reset

    white = f"surf/{hemi}.white"
    out = f"surf/{hemi}.pial.T1"
    words = [
        "--adgws-in", f"surf/autodet.gw.stats.{hemi}.dat", "--seg", "mri/aseg.presurf.mgz",
        "--threads", "1", "--wm", "mri/wm.mgz", "--invol", "mri/brain.finalsurfs.mgz", f"--{hemi}",
        "--i", white, "--o", out, "--pial", "--nsmooth", "0",
        "--rip-label", f"label/{hemi}.cortex+hipamyg.label",
        "--pin-medial-wall", f"label/{hemi}.cortex.label", "--aparc", f"label/{hemi}.aparc.annot",
        "--repulse-surf", white, "--white-surf", white,
    ]  # fmt: skip
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mris_place_surface", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (r"[0-9.]+ minutes", r"finished in [0-9.]+ min", r"V[Mm]Pe?ak[ =]+[0-9]+"),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mris_place_surface"]
        code, mib = _peak([*cmd, *words], env, r_dir)
        assert code == 0
        print(f"mris_place_surface {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mris_place_surface {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        if mode == "reproduce":
            c = fsfiles.compare(
                o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out
            )
            assert c.same, f"mris_place_surface {name} ({mode}): {c.verdict} {c.detail}"


def _original_peak_of(call: list[str], where: Path, **more: str) -> tuple[int, float, str]:
    """A FreeSurfer program run in a folder (``more``: variables): its exit status, peak memory (MiB)
    and output. Never stored: the cache's key does not hold the folder's files."""
    from larmorx_validation.freesurfer_unit import freesurfer_env

    home = freesurfer_env()
    folder = f"{home['FREESURFER_HOME']}/bin"
    env = {"PATH": f"{folder}:/usr/bin:/bin", "LC_ALL": "C", "FS_DISABLE_LANG": "1", **home, **more}
    policy = oracle_cache.Policy(
        threads=1, family="freesurfer", never="its folder is not in the key"
    )
    done = oracle_cache.run(
        [f"{folder}/{call[0]}", *call[1:]], env=env, cwd=where, policy=policy, runner="memory-peak",
        peak=True,
    )  # fmt: skip
    return done.returncode, done.peak_mib, done.stdout


@pytest.mark.parametrize(
    "call", [["getfullpath", "x.mgz"], ["fs_temp_file", "--base", "."]], ids=lambda c: c[0]
)
def test_file_name_clean_rooms_need_no_more_memory_than_freesurfer(tmp_path, call):
    """FreeSurfer's ``getfullpath`` (a tcsh script) and ``fs_temp_file`` against their clean rooms
    through the Python entry point (2026-12-22)."""
    names = pytest.importorskip("larmorx_validation.parity.freesurfer_file_names")
    if why := names.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    code, theirs, _ = _original_peak_of(call, tmp_path)
    assert code == 0
    cmd = [sys.executable, "-m", "larmorx", "freesurfer", *call]
    code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), tmp_path, theirs, lambda: None)
    assert code == 0
    print(f"{call[0]}: larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


@pytest.mark.parametrize("options", [[], ["--stats"]], ids=["header", "voxels"])
def test_mri_info_clean_room_needs_no_more_memory_than_freesurfer(tmp_path, options):
    """FreeSurfer's ``mri_info`` against its clean room through the Python entry point, on a volume
    of 256³ bytes: the header alone, and the whole volume (2026-12-22)."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_mri_info")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    data = np.random.default_rng(1).integers(0, 200, (256, 256, 256), dtype=np.uint8)
    suite.mgh.write(tmp_path / "v.mgz", suite.mgh.mgh(data, kind=suite.mgh.UCHAR))
    call = ["mri_info", "v.mgz", *options]
    code, theirs, out = _original_peak_of(call, tmp_path)
    cmd = [sys.executable, "-m", "larmorx", "freesurfer", *call]
    mine_code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), tmp_path, theirs, lambda: None)
    assert code == mine_code == 0 and "frame" in out
    print(f"mri_info {options}: larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


#: The clean rooms of FreeSurfer's programs that write (2026-12-22), on volumes of 256³ voxels: their
#: calls in recon-all.
FS_WRITERS_CASES = [
    ("lta_convert", "--inlta identity.nofile --src bytes.mgz --trg bytes.mgz --outlta out.lta"),
    ("mri_add_xform_to_header", "-c t.xfm bytes.mgz out.mgz"),
    ("mri_make_uchar", "float.mgh t.xfm out.mgh"),
    ("mri_mask", "-T 5 bytes.mgz bytes.mgz out.mgh"),
    ("mri_mask", "-bb 3 bytes.mgz bytes.mgz out.mgh"),
    ("mri_mask", "-oval 1 -invert float.mgh bytes.mgz out.mgh"),
    ("AntsN4BiasFieldCorrectionFs", "-i bytes.mgz -o out.mgz -d uchar -t 2 1 1 1"),
    ("AntsN4BiasFieldCorrectionFs", "-i float.mgh -m bytes.mgz -o out.mgh -t 1 1"),
    ("AntsDenoiseImageFs", "-i few.mgz -o out.mgz"),
    ("mri_pretess", "bytes.mgz wm bytes.mgz out.mgz"),
    ("mri_normalize", "-seed 1 -no1d -mprage bytes.mgz out.mgz"),
    ("mri_segment", "-noauto -thicken 0 few.mgz out.mgz"),
    ("mri_edit_wm_with_aseg", "-keep-in bytes.mgz bytes.mgz bytes.mgz out.mgz"),
    ("mri_fill", "-segmentation sides.mgz bytes.mgz out.mgz"),
    (
        "mri_cc",
        "-m 1 -aseg ../../meets.mgz -norm ../../bytes.mgz -o ../../out.mgz -sdir . s",
    ),
    ("mris_calc", "-o out.mgz bytes.mgz mul float.mgh"),
    ("mris_calc", "float.mgh stats"),
    ("mri_concat", "bytes.mgz bytes.mgz --std --o out.mgh"),
    ("mri_concat", "bytes.mgz float.mgh --paired-diff-norm --mul 100 --o out.mgh"),
    ("mri_segstats", "--seg bytes.mgz --sum out.txt --in bytes.mgz --pv bytes.mgz --id 50 60"),
    ("mri_segstats", "--seg-from-input --in float.mgh --sum out.txt --avgwf out.dat"),
    ("mri_segstats", "--seg bytes.mgz --in float.mgh --sum out.txt --regheader --id 50"),
    ("mri_binarize", "--i bytes.mgz --min -1 --o out.mgz"),
    ("mri_binarize", "--i float.mgh --match 50 60 --mask bytes.mgz --o out.mgz --uchar"),
    ("mri_convert", "bytes.mgz --conform out.mgz"),
    ("mri_convert", "float.mgh --conform_min -rt nearest out.mgz"),
    ("mri_convert", "bytes.mgz -odt float out.nii.gz"),
    ("mri_convert", "bytes.mgz -rl float.mgh -rt cubic out.mgh"),
    ("mri_convert", "float.mgh -at t.xfm out.mgh"),
    ("mri_convert", "bytes.mgz --fwhm 2 out.mgh"),
    ("mri_convert", "bytes.mgz out.mnc"),
    ("mri_vol2vol", "--mov bytes.mgz --targ float.mgh --regheader --nearest --o out.mgh"),
    ("mri_vol2vol", "--mov float.mgh --targ bytes.mgz --regheader --rot 3 4 5 --o out.mgh"),
    ("mri_vol2vol", "--mov bytes.mgz --downsample 2 2 2 --o out.mgh"),
    (
        "mri_coreg",
        "--mov few.mgz --ref float.mgh --lta out.lta --sep 4 --no-bf --nitersmax 1 --linmintol 1",
    ),
    (
        "mri_robust_register",
        "--mov float.mgh --dst bytes.mgz --lta out.lta --sat 6 --iscale --nomulti --maxit 1",
    ),
    ("mri_robust_register", "--mov few.mgz --dst bytes.mgz --lta out.lta --sat 6 --maxit 1"),
    (
        "mri_robust_template",
        "--mov few.mgz bytes.mgz --template out.mgz --ixforms identity.nofile identity.nofile --noit",
    ),
    ("mri_watershed", "-wat -r 60 bytes.mgz out.mgz"),
    ("mri_watershed", "-r 80 -LABEL -surf ./s bytes.mgz out.mgz"),
]


def _made_heads(mgh, folder: Path) -> np.ndarray:
    """Heads of 256³ voxels made of planes: ``bytes.mgz``, ``few.mgz`` (nearly empty) and ``sides.mgz``
    (two hemispheres and the corpus callosum between them, ``int``); the intensities returned."""
    far = np.abs(np.arange(256) - 128)
    data = np.minimum.outer(np.minimum.outer(220 - far, 220 - far), 220 - far) // 2
    mgh.write(folder / "bytes.mgz", mgh.mgh(np.where(data > 60, data, 0), kind=mgh.UCHAR))
    mgh.write(folder / "few.mgz", mgh.mgh(np.where(data > 98, data, 0), kind=mgh.UCHAR))
    sides = np.where(np.arange(256)[:, None, None] < 128, 41, 2)
    sides = np.where(abs(np.arange(256) - 128)[:, None, None] < 3, 251, sides)
    mgh.write(folder / "sides.mgz", mgh.mgh(np.where(data > 60, sides, 0), kind=mgh.INT))
    return data


#: Replicas on made heads that keep most of FreeSurfer's stages small: what a replica holds at full size and FreeSurfer
#: does not shows here, not on a real head (2026-12-25).
FS_REPLICAS_ON_MADE_HEADS = [
    ("mri_segment", "-noauto -thicken 0 few.mgz out.mgz"),
    ("mri_fill", "-segmentation sides.mgz bytes.mgz out.mgz"),
]


@pytest.mark.parametrize(("program", "line"), FS_REPLICAS_ON_MADE_HEADS)
def test_replicas_on_made_heads_need_no_more_memory_than_freesurfer(tmp_path, program, line):
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_make_uchar")
    if why := suite.available():
        pytest.skip(why)
    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    from larmorx_validation.freesurfer_unit import freesurfer_env

    _made_heads(suite.mgh, tmp_path)
    call = [program, *line.split()]
    code, theirs, _ = _original_peak_of(call, tmp_path)
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "OMP_NUM_THREADS": "1", **freesurfer_env()}
    cmd = [str(lx), "--n-threads", "1", "--upstream-defects", "reproduce", "freesurfer", *call]
    mine_code, mib = _peak(cmd, env, tmp_path)
    assert code == mine_code == 0
    print(f"{program} (replica) {line}: larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


@pytest.mark.parametrize(("program", "line"), FS_WRITERS_CASES)
def test_freesurfer_writers_clean_rooms_need_no_more_memory_than_freesurfer(
    tmp_path, program, line
):
    """FreeSurfer's programs that write volumes and transforms against their clean rooms through the
    Python entry point, on a coronal head-sized volume of bytes and of floats."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_make_uchar")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    data = _made_heads(suite.mgh, tmp_path)
    mgh = suite.mgh
    mgh.write(tmp_path / "float.mgh", mgh.mgh(data * 0.75))
    columns = np.arange(256)[:, None, None] + np.arange(256)[None, :, None] % 3
    meets = np.where(columns > 128, 2, 41)
    mgh.write(tmp_path / "meets.mgz", mgh.mgh(np.where(data > 60, meets, 0), kind=mgh.INT))
    (tmp_path / "s" / "mri").mkdir(parents=True)
    (tmp_path / "t.xfm").write_text(suite.transforms()["tal.xfm"])
    call = [program, *line.split()]
    needs = ("mri_vol2vol", "mri_robust_register", "mri_robust_template")
    more = {"SUBJECTS_DIR": str(tmp_path)} if program in needs else {}
    code, theirs, _ = _original_peak_of(call, tmp_path, **more)
    # the clean room by name: with LARMORX_FREESURFER_BIN set, "auto" runs the replica program
    clean = ["--implementation", "clean-room"]
    cmd = [sys.executable, "-m", "larmorx", *clean, "freesurfer", *call]
    env = dict(os.environ) | more | ({"FREESURFER_HOME": str(tmp_path)} if more else {})
    if program == "mri_watershed":
        # (its spheres and its template are FreeSurfer's files)
        from larmorx_validation.freesurfer_unit import freesurfer_env

        env["FREESURFER_HOME"] = freesurfer_env()["FREESURFER_HOME"]
    mine_code, mib, entry, _ = larmorx_peak(cmd, env, tmp_path, theirs, lambda: None)
    assert code == mine_code == 0
    print(f"{program} {line}: larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


def _ring(n: int = 400, m: int = 300) -> tuple[np.ndarray, np.ndarray]:
    """A closed surface of ``n`` times ``m`` vertices, by default 120,000, about a hemisphere's: a ring."""
    i, j = (a.ravel() for a in np.meshgrid(np.arange(n), np.arange(m), indexing="ij"))
    a, b = 2 * np.pi * i / n, 2 * np.pi * j / m
    r = 45 + (18 + np.sin(9 * a)) * np.cos(b)
    at = np.stack([r * np.cos(a), r * np.sin(a), 18 * np.sin(b)], 1)
    p, q, s, t = (((i + x) % n) * m + (j + y) % m for x, y in ((0, 0), (1, 0), (1, 1), (0, 1)))
    faces = np.concatenate([np.stack([p, q, s], 1), np.stack([p, s, t], 1)])
    return at, faces


#: ``mris_inflate``'s clean room (2026-12-23), the calls of recon-all with a step a pass: the numbers it keeps are the same for sixty.
MRIS_INFLATE_CASES = [
    ("-n 1 lh.big lh.out", 1),
    ("-n 1 lh.big lh.out", 8),
    ("-n 1 -no-save-sulc -spring 0.1 lh.big lh.out", 1),
]


@pytest.mark.parametrize(("line", "threads"), MRIS_INFLATE_CASES)
def test_mris_inflate_clean_room_needs_no_more_memory_than_freesurfer(tmp_path, line, threads):
    """FreeSurfer's ``mris_inflate`` against its clean room through the Python entry point, on a closed
    surface of 120,000 vertices (a ring), about a hemisphere's."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_inflate")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    at, faces = _ring()
    (tmp_path / "lh.big").write_bytes(suite.surface(at, faces, 1.0))
    call = ["mris_inflate", "-threads", str(threads), *line.split()]
    code, theirs, _ = _original_peak_of(call, tmp_path)
    cmd = [sys.executable, "-m", "larmorx", "freesurfer", *call]
    mine_code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), tmp_path, theirs, lambda: None)
    assert code == mine_code == 0
    print(f"mris_inflate {line} ({threads}): larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


@pytest.mark.parametrize("threads", [1, 8])
def test_mris_volmask_clean_room_needs_no_more_memory_than_freesurfer(tmp_path, threads):
    """FreeSurfer's ``mris_volmask`` against its clean room through the Python entry point (2026-12-25): recon-all's call on two closed
    surfaces a hemisphere of 40,000 vertices (rings) in a volume of 256³ bytes."""
    inflate = pytest.importorskip("larmorx_validation.parity.freesurfer_inflate")
    info = pytest.importorskip("larmorx_validation.parity.freesurfer_mri_info")
    if why := inflate.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    n, m = 200, 200
    i, j = (a.ravel() for a in np.meshgrid(np.arange(n), np.arange(m), indexing="ij"))
    a, b = 2 * np.pi * i / n, 2 * np.pi * j / m
    p, q, s, t = (((i + x) % n) * m + (j + y) % m for x, y in ((0, 0), (1, 0), (1, 1), (0, 1)))
    faces = np.concatenate([np.stack([p, q, s], 1), np.stack([p, s, t], 1)])
    for d in ("surf", "mri"):
        (tmp_path / "sub" / d).mkdir(parents=True)
    for hemi, side in (("lh", -60), ("rh", 60)):
        for name, thick in (("white", 15), ("pial", 18)):
            r = 35 + thick * np.cos(b)
            at = np.stack([side + r * np.cos(a), r * np.sin(a), thick * np.sin(b)], 1)
            (tmp_path / f"sub/surf/{hemi}.{name}").write_bytes(inflate.surface(at, faces, 1.0))
    data = np.random.default_rng(1).integers(0, 200, (256, 256, 256), dtype=np.uint8)
    info.mgh.write(tmp_path / "sub/mri/aseg.mgz", info.mgh.mgh(data, kind=info.mgh.UCHAR))
    call = ["mris_volmask", "--sd", ".", "--save_ribbon", "--parallel", "sub"]
    code, theirs, _ = _original_peak_of(call, tmp_path)
    cmd = [sys.executable, "-m", "larmorx", "--n-threads", str(threads), "freesurfer", *call]
    mine_code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), tmp_path, theirs, lambda: None)
    assert code == mine_code == 0
    print(f"mris_volmask ({threads}): larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


@pytest.mark.parametrize(("way", "threads"), [("surface", 1), ("surface", 8), ("cortex", 1), ("cortex", 8)])  # fmt: skip
def test_mri_label2label_clean_room_needs_no_more_memory_than_freesurfer(tmp_path, way, threads):
    """FreeSurfer's ``mri_label2label`` against its clean room through the Python entry point (2026-12-26): a label of 3,000 vertices taken from
    one surface of 120,000 vertices to another, and the cortex's label from a segmentation of 256³ bytes."""
    inflate = pytest.importorskip("larmorx_validation.parity.freesurfer_inflate")
    info = pytest.importorskip("larmorx_validation.parity.freesurfer_mri_info")
    if why := inflate.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    at, faces = _ring()
    for name, size in (("src", 1.0), ("trg", 1.01)):
        (tmp_path / name / "surf").mkdir(parents=True)
        (tmp_path / name / "label").mkdir()
        for which in ("white", "sphere.reg"):
            (tmp_path / name / f"surf/lh.{which}").write_bytes(inflate.surface(at * size, faces, 1.0))  # fmt: skip
    rows = "".join(f"{v} {at[v, 0]:.3f} {at[v, 1]:.3f} {at[v, 2]:.3f} 0.5\n" for v in range(3000))
    (tmp_path / "a.label").write_text(f"#!ascii label  , from subject src vox2ras=TkReg\n3000\n{rows}")  # fmt: skip
    if way == "surface":
        words = "--srclabel a.label --srcsubject src --trgsubject trg --trglabel ./out.label --hemi lh --regmethod surface"
    else:
        x = np.arange(256) - 128
        far = np.sqrt(x[:, None, None] ** 2 + x[:, None] ** 2 + x**2)
        seg = np.where(far < 40, 2, np.where(far < 90, 3, 0)).astype(np.uint8)
        info.mgh.write(tmp_path / "seg.mgz", info.mgh.mgh(seg, kind=info.mgh.UCHAR))
        words = "--label-cortex src/surf/lh.white seg.mgz 1 ./out.label"
    env = {**os.environ, "SUBJECTS_DIR": str(tmp_path)}
    call = ["mri_label2label", *words.split()]
    code, theirs, _ = _original_peak_of(call, tmp_path, SUBJECTS_DIR=str(tmp_path))
    cmd = [sys.executable, "-m", "larmorx", "--n-threads", str(threads), "--implementation", "clean-room", "freesurfer", *call]  # fmt: skip
    mine_code, mib, entry, _ = larmorx_peak(cmd, env, tmp_path, theirs, lambda: None)
    assert code == mine_code == 0
    print(f"mri_label2label {way} ({threads}): larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


#: The clean rooms of the last programs of recon-all (``crates/larmorx-fs-measures``, 2026-12-27), on a made head of two rings of 120,000 vertices
#: in a volume of 256³ voxels: their calls as recon-all has them.
MEASURES_CASES = {
    "ribbon": "mri_surf2volseg --i s/mri/aseg.mgz --o out.mgz --fix-presurf-with-ribbon s/mri/ribbon.mgz {sides}",
    "regions": "mri_surf2volseg --i s/mri/aseg.mgz --o out.mgz --label-cortex {sides} --lh-annot ./lh.p.annot 1000 --rh-annot ./rh.p.annot 2000",
    "white": "mri_surf2volseg --i s/mri/aseg.mgz --o out.mgz --label-wm {sides} --lh-annot ./lh.p.annot 3000 --rh-annot ./rh.p.annot 4000",
    "annotation": "mris_label2annot --s s --h lh --ctab t.ctab --surf white --annot-path ./o.annot --maxstatwinner --noverbose --l lh.a.label --l lh.b.label",
    "jacobian": "mris_jacobian s/surf/lh.white s/surf/lh.pial ./lh.out",
    "volumes": "mri_brainvol_stats --subject s",
    "map": "mrisp_paint -a 5 ./map.tif#6 s/surf/lh.white ./lh.out",
    "converted": "mris_convert s/surf/lh.white ./lh.out.gii",
    "merged": "mris_convert --mergegifti -c ./lh.v s/surf/lh.white ./lh.out.gii",
    "finer": "mris_convert --upsample 1 1 s/surf/lh.white ./lh.out",
    "bending": "mris_curvature_stats -m --writeCurvatureFiles -G -o ./t.txt -F white s lh",
}


@pytest.mark.parametrize("threads", [1, 8])
@pytest.mark.parametrize("name", MEASURES_CASES)
def test_measures_clean_rooms_need_no_more_memory_than_freesurfer(tmp_path, name, threads):
    import struct

    from larmorx_validation.freesurfer_unit import freesurfer_env

    inflate = pytest.importorskip("larmorx_validation.parity.freesurfer_inflate")
    info = pytest.importorskip("larmorx_validation.parity.freesurfer_mri_info")
    if why := inflate.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    for d in ("surf", "mri/transforms", "stats", "label"):
        (tmp_path / "s" / d).mkdir(parents=True)
    at, faces = _ring()
    at = at * 0.45
    n = len(at)
    for hemi, side in (("lh", -32), ("rh", 32)):
        for which, size in (("white", 1.0), ("pial", 1.06)):
            (tmp_path / f"s/surf/{hemi}.{which}").write_bytes(inflate.surface(at * size + [side, 0, 0], faces, 1.0))  # fmt: skip
        inner = np.flatnonzero(np.arange(n) % 50 > 2)
        rows = "".join(f"{v} 0 0 0 0.5\n" for v in inner)
        (tmp_path / f"{hemi}.cortex.label").write_text(f"#!ascii label  , from subject s vox2ras=TkReg\n{len(inner)}\n{rows}")  # fmt: skip
        code = np.where(np.arange(n) // 3000 % 2 == 0, 5, 1000)
        table = info.mgh.colour_table([(0, "unknown", 1, 1, 1, 0), (1, "a", 5, 0, 0, 0), (2, "b", 232, 3, 0, 0)])  # fmt: skip
        rows = np.stack([np.arange(n), code], 1).astype(">i4").tobytes()
        (tmp_path / f"{hemi}.p.annot").write_bytes(struct.pack(">i", n) + rows + table)
    for name_of, first in (("a", 0), ("b", 1000)):
        rows = "".join(f"{v} 0 0 0 {v % 7 / 7:.3f}\n" for v in range(first, first + 5000))
        (tmp_path / f"lh.{name_of}.label").write_text(f"#!ascii label  , from subject s vox2ras=TkReg\n5000\n{rows}")  # fmt: skip
    (tmp_path / "lh.v").write_bytes(b"\xff\xff\xff" + np.array([n, len(faces), 1], ">i4").tobytes() + (np.arange(n) % 9).astype(">f4").tobytes())  # fmt: skip
    (tmp_path / "t.ctab").write_text("0 unknown 25 5 25 0\n1 a 200 10 30 0\n2 b 10 60 250 0\n")
    x = 128 - np.arange(256)
    ring = np.sqrt((np.sqrt((np.abs(x)[:, None, None] - 32) ** 2 + (np.arange(256) - 128) ** 2) - 20) ** 2 + (128 - np.arange(256))[:, None] ** 2)  # fmt: skip
    left = np.where(x > 0, 1, 0)[:, None, None]
    seg = np.where(ring < 8, np.where(left, 41, 2), np.where(ring < 10, np.where(left, 42, 3), 0)).astype(np.uint8)  # fmt: skip
    for file in ("aseg", "ribbon", "brainmask"):
        info.mgh.write(tmp_path / f"s/mri/{file}.mgz", info.mgh.mgh(np.roll(seg, file == "ribbon", 1), kind=info.mgh.UCHAR))  # fmt: skip
    (tmp_path / "s/mri/transforms/talairach.xfm").write_text("MNI Transform File\n% made\n\nTransform_Type = Linear;\nLinear_Transform =\n1 0 0 0\n0 1 0 0\n0 0 1 0;\n")  # fmt: skip
    if name == "map":
        # (an atlas of the folding pattern: nine pages of 256 columns and 512 rows)
        paint = pytest.importorskip("larmorx_validation.parity.freesurfer_paint")
        k, r, c = np.meshgrid(np.arange(9), np.arange(512), np.arange(256), indexing="ij")
        (tmp_path / "map.tif").write_bytes(paint.tiff(list(((r + 3 * c + k) % 11).astype(np.float32))))  # fmt: skip
    sides = " ".join(f"--{h}-white s/surf/{h}.white --{h}-pial s/surf/{h}.pial --{h}-cortex-mask {h}.cortex.label" for h in ("lh", "rh"))  # fmt: skip
    call = MEASURES_CASES[name].format(sides=sides).split()
    code, theirs, _ = _original_peak_of(call, tmp_path, SUBJECTS_DIR=str(tmp_path))
    env = {
        **os.environ,
        "SUBJECTS_DIR": str(tmp_path),
        "FREESURFER_HOME": freesurfer_env()["FREESURFER_HOME"],
    }
    cmd = [sys.executable, "-m", "larmorx", "--n-threads", str(threads), "--implementation", "clean-room", "freesurfer", *call]  # fmt: skip
    mine_code, mib, entry, _ = larmorx_peak(cmd, env, tmp_path, theirs, lambda: None)
    assert code == mine_code == 0
    print(f"{name} ({threads}): larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


#: The clean rooms of FreeSurfer's small programs of volumes (``crates/larmorx-fs-volumes``, 2026-12-27), on volumes of 256³ voxels as recon-all's.
SMALL_CASES = {
    "the same": "mri_diff a.mgz a.mgz",
    "values": "mri_diff a.mgz b.mgz --ssd --rms --diff out.mgz",
    "floats": "mri_diff f.mgz g.mgz --ssd --avg-diff m.txt",
    "morphs": "mri_diff m.m3z m.m3z",
    "changes": "mri_seg_diff --seg1 a.mgz --seg2 b.mgz --diff out.mgz",
    "edits": "mri_compile_edits s out.mgz",
    "fused": "mri_fuse_segmentations -a s1.mgz s2.mgz s1.mgz -c s1.mgz s2.mgz s1.mgz -n a.mgz b.mgz a.mgz a.mgz out.mgz",
}


@pytest.mark.parametrize("threads", [1, 8])
@pytest.mark.parametrize("name", SMALL_CASES)
def test_small_programs_clean_rooms_need_no_more_memory_than_freesurfer(tmp_path, name, threads):
    small = pytest.importorskip("larmorx_validation.parity.freesurfer_small_volumes")
    if why := small.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    mgh, rng = small.mgh, np.random.default_rng(3)
    size = (256, 256, 256)
    a = np.repeat(rng.integers(2, 250, (256, 256, 32), np.uint8), 8, axis=2)
    b = np.where(rng.random((256, 256, 1)) < 0.1, 255, a).astype(np.uint8)
    (tmp_path / "s/mri").mkdir(parents=True)
    for file, v in {"a": a, "b": b, "s1": a % 50, "s2": b % 50}.items():
        mgh.write(tmp_path / f"{file}.mgz", mgh.mgh(v, kind=mgh.UCHAR))
    if name == "floats":
        for file, v in {"f": a / 7, "g": b / 7}.items():
            mgh.write(tmp_path / f"{file}.mgz", mgh.mgh(v))
    for file in ("brain", "wm", "brainmask", "brainmask.auto", "brain.finalsurfs", "aseg", "aseg.auto"):  # fmt: skip
        (tmp_path / f"s/mri/{file}.mgz").symlink_to(tmp_path / ("a.mgz" if "auto" in file else "b.mgz"))  # fmt: skip
    if name == "morphs":
        geometry = (size, (1, 1, 1), mgh.CORONAL, (0, 0, 0))
        made = small.freesurfer_morph.morph(geometry, geometry, spacing=2, size=(128, 128, 128))
        (tmp_path / "m.m3z").write_bytes(made)
    call = SMALL_CASES[name].split()
    code, theirs, _ = _original_peak_of(call, tmp_path, SUBJECTS_DIR=str(tmp_path))
    env = {**os.environ, "SUBJECTS_DIR": str(tmp_path)}
    cmd = [sys.executable, "-m", "larmorx", "--n-threads", str(threads), "--implementation", "clean-room", "freesurfer", *call]  # fmt: skip
    mine_code, mib, entry, _ = larmorx_peak(cmd, env, tmp_path, theirs, lambda: None)
    assert code == mine_code
    print(f"{name} ({threads}): larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


#: ``mris_place_surface``'s clean room (2026-12-24): the placements and the thickness on a made head of 128 voxels a side.
MRIS_PLACE_SURFACE_CASES = [("first", 1, ""), ("pial", 4, ""), ("pial", 1, "--mmvol h/mri/T2.mgz T2"), ("pial", 1, "--mm-refine 2 T1 h/mri/brain.finalsurfs.mgz T2 h/mri/T2.mgz"), ("thickness", 1, "")]  # fmt: skip


@pytest.mark.parametrize(("way", "threads", "more"), MRIS_PLACE_SURFACE_CASES)
def test_mris_place_surface_clean_room_needs_no_more_memory_than_freesurfer(
    tmp_path, way, threads, more
):
    """FreeSurfer's ``mris_place_surface`` against its clean room through the Python entry point, on a made
    head whose surfaces have 16,386 vertices (1,026 with a T2 volume)."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_place")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    # (FreeSurfer's search on a second volume takes minutes on a head of that size)
    size, steps = (64, 4) if more else (128, 6)
    suite.make(tmp_path / "h", seed=3, size=size, steps=steps, second=True, folds=0.1)
    words = "--thickness h/surf/lh.orig h/surf/lh.white0 20 5 lh.map"
    if way != "thickness":
        words = suite.less(suite.bare(suite.on("h", way, more)), "--rip-label", "--pin-medial-wall")
        words = f"{words} --no-rip-midline".replace("--threads 1", f"--threads {threads}")
    call = ["mris_place_surface", *words.split()]
    code, theirs, _ = _original_peak_of(call, tmp_path)
    cmd = [sys.executable, "-m", "larmorx", "freesurfer", *call]
    mine_code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), tmp_path, theirs, lambda: None)
    assert code == mine_code == 0
    print(f"mris_place_surface {way} {more} ({threads}): larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")  # fmt: skip
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


def test_mris_autodet_gwstats_clean_room_needs_no_more_memory_than_freesurfer(tmp_path):
    """FreeSurfer's ``mris_autodet_gwstats`` against its clean room (2026-12-25) through the Python entry point, on a
    made head of 128 voxels a side whose surface has 16,386 vertices."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_gwstats")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    suite.make(tmp_path / "h", seed=3, size=128, steps=6)
    call = ["mris_autodet_gwstats", *suite.on("h").split()]
    code, theirs, _ = _original_peak_of(call, tmp_path)
    cmd = [sys.executable, "-m", "larmorx", "freesurfer", *call]
    mine_code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), tmp_path, theirs, lambda: None)
    assert code == mine_code == 0
    print(f"mris_autodet_gwstats: larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


@pytest.mark.parametrize("words", ["-w", "-seed 1 -thresh .999 -n -a 5 -w -distances 10 10"])
def test_mris_curvature_clean_room_needs_no_more_memory_than_freesurfer(tmp_path, words):
    """FreeSurfer's ``mris_curvature`` against its clean room (2026-12-25) through the Python entry point, recon-all's two calls
    on a made surface of 65,538 vertices."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_curvature")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    suite.make(tmp_path / "h", seed=3, steps=7, size=80.0)
    call = ["mris_curvature", *words.split(), "h/lh.in"]
    code, theirs, _ = _original_peak_of(call, tmp_path)
    cmd = [sys.executable, "-m", "larmorx", "freesurfer", *call]
    mine_code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), tmp_path, theirs, lambda: None)
    assert code == mine_code == 0
    print(f"mris_curvature {words}: larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


@pytest.mark.parametrize("call", ["mri_tessellate filled.mgz 127 rh.new", "mris_extract_main_component rh.orig.nofix rh.new", "mris_euler_number rh.orig.nofix", "mris_defects_pointset -s rh.orig.nofix -d rh.defect_labels -o new"])  # fmt: skip
def test_first_surface_clean_rooms_need_no_more_memory_than_freesurfer(tmp_path, call):
    """FreeSurfer's small programs around the cortex's first surface against their clean rooms (2026-12-27) through the Python entry point: on a
    recorded head's filled white matter and on its first surface of 80,036 vertices, one thread."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_first_surface")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    heads = [h for h in suite.recorded() if h.parent.parent.name == "ds005003-sub-RS001-classic"]
    if not heads:
        pytest.skip("the recorded head was not found")
    for name in ("mri/filled.mgz", "surf/rh.orig.nofix", "surf/rh.defect_labels"):
        shutil.copyfile(heads[0] / name, tmp_path / Path(name).name)
    words = call.split()
    code, theirs, _ = _original_peak_of(words, tmp_path)
    cmd = [sys.executable, "-m", "larmorx", "--implementation", "clean-room", "freesurfer", *words]
    mine_code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), tmp_path, theirs, lambda: None)
    assert code == mine_code == 0
    print(f"{call}: larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


@pytest.mark.parametrize("words", ["--remesh --iters 3", "--nvert 20000 --iters 2"])
def test_mris_remesh_clean_room_needs_no_more_memory_than_freesurfer(tmp_path, words):
    """FreeSurfer's ``mris_remesh`` against its clean room (2026-12-27) through the Python entry point: recon-all's call and one to a count
    of vertices, on a rough cube of 60,002 vertices."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_remesh")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    suite.rough(tmp_path / "lh.in", seed=3, side=100, step=0.001, noise=0.1, missing=0)
    call = ["mris_remesh", *words.split(), "-i", "lh.in", "-o", "lh.o"]
    code, theirs, _ = _original_peak_of(call, tmp_path)
    cmd = [sys.executable, "-m", "larmorx", "freesurfer", *call]
    mine_code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), tmp_path, theirs, lambda: None)
    assert code == mine_code == 0
    print(f"mris_remesh {words}: larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


@pytest.mark.parametrize("words", ["-no-th3 -f t.txt", "-f t.txt"])
def test_mris_anatomical_stats_clean_room_needs_no_more_memory_than_freesurfer(tmp_path, words):
    """FreeSurfer's ``mris_anatomical_stats`` against its clean room (2026-12-27) through the Python entry point, recon-all's call and the
    vertices' own volumes on a made subject of 40,962 vertices a hemisphere."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_anatomical_stats")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    suite.head(tmp_path / "s", 3, times=6)
    regions = "-b -a s/label/lh.regions.annot -cortex s/label/lh.cortex.label -sdir . s lh"
    call = ["mris_anatomical_stats", *words.split(), *regions.split()]
    code, theirs, _ = _original_peak_of(call, tmp_path)
    cmd = [sys.executable, "-m", "larmorx", "freesurfer", *call]
    mine_code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), tmp_path, theirs, lambda: None)
    assert code == mine_code == 0
    print(f"mris_anatomical_stats {words}: larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


@pytest.mark.parametrize("call", ["lh.orig.nofix new", "-fill-holes lh.orig.nofix new", "-map lh.white new.mgh 1", "-notches lh.white 1 .05 lh.cortex.label 3 -1 .2 p o.mgz lh.pial", "-remove-hah lh.white 100 3 5 new m.mgz"])  # fmt: skip
def test_mris_remove_intersection_clean_room_needs_no_more_memory_than_freesurfer(tmp_path, call):
    """FreeSurfer's ``mris_remove_intersection`` against its clean room (2026-12-28) through the Python entry point: on a recorded head's
    first surface, which cuts itself, and on its white surface, one thread."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_remove_intersection")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    heads = [h for h in suite.recorded() if h.parent.parent.name == suite.QUICK]
    if not heads:
        pytest.skip("the recorded head was not found")
    for name in ("surf/lh.orig.nofix", "surf/lh.white", "surf/lh.pial", "label/lh.cortex.label"):
        shutil.copyfile(heads[0] / name, tmp_path / Path(name).name)
    words = ["mris_remove_intersection", *call.split()]
    code, theirs, _ = _original_peak_of(words, tmp_path)
    cmd = [sys.executable, "-m", "larmorx", "--implementation", "clean-room", "freesurfer", *words]
    mine_code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), tmp_path, theirs, lambda: None)
    assert code == mine_code == 0
    print(f"{call}: larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


@pytest.mark.parametrize("words", ["-seed 1234 s lh 14", "-seed 1234 -match 0 s lh 6"])
def test_mris_topo_fixer_clean_room_needs_no_more_memory_than_freesurfer(tmp_path, words):
    """FreeSurfer's ``mris_topo_fixer`` against its clean room (2026-12-28) through the Python entry point: two defects of a recorded
    hemisphere of 93,364 vertices, one thread."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_topo_fixer")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    name, side = suite.HEADS[0]
    heads = [h for h in suite.recorded() if h.parent.parent.name == name]
    if not heads:
        pytest.skip("the recorded head was not found")
    suite.copy_head(heads[0], side, tmp_path / "s")
    call = ["mris_topo_fixer", "-orig_name", "orig.nofix", "-out_name", "new", *words.split()]
    env = {"SUBJECTS_DIR": "."}
    code, theirs, _ = _original_peak_of(call, tmp_path, **env)
    cmd = [sys.executable, "-m", "larmorx", "--implementation", "clean-room", "freesurfer", *call]
    mine_code, mib, entry, _ = larmorx_peak(cmd, {**os.environ, **env}, tmp_path, theirs, lambda: None)  # fmt: skip
    assert code == mine_code == 0
    print(f"mris_topo_fixer {words}: larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


@pytest.mark.parametrize("words", ["-ga -seed 1234 -niters 2", "-seed 1234"])
def test_mris_fix_topology_clean_room_needs_no_more_memory_than_freesurfer(tmp_path, words):
    """FreeSurfer's ``mris_fix_topology`` against its clean room (2026-12-27) through the Python entry point: recon-all's search, short, and
    the greedy one with its long edges divided, on a recorded hemisphere of 80,036 vertices, one thread."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_fix_topology")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    heads = [h for h in suite.recorded() if h.parent.parent.name == "ds005003-sub-RS001-classic"]
    if not heads:
        pytest.skip("the recorded head was not found")
    for kind, names in suite.READ.items():
        (tmp_path / "s" / kind).mkdir(parents=True)
        for name in names:
            name = name if kind == "mri" else f"rh.{name}"
            shutil.copyfile(heads[0] / kind / name, tmp_path / "s" / kind / name)
    names = "-sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out new"
    call = ["mris_fix_topology", "-threads", "1", *names.split(), *words.split(), "s", "rh"]
    code, theirs, _ = _original_peak_of(call, tmp_path)
    cmd = [sys.executable, "-m", "larmorx", "--implementation", "clean-room", "freesurfer", *call]
    mine_code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), tmp_path, theirs, lambda: None)
    assert code == mine_code == 0
    print(f"mris_fix_topology {words}: larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


@pytest.mark.parametrize("words", ["-n 3 -nw", "-a 5"])
def test_mris_smooth_clean_room_needs_no_more_memory_than_freesurfer(tmp_path, words):
    """FreeSurfer's ``mris_smooth`` against its clean room (2026-12-25) through the Python entry point, recon-all's call and
    the maps on a made surface of 65,538 vertices."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_curvature")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    suite.make(tmp_path / "h", seed=3, steps=7, size=80.0)
    call = ["mris_smooth", *words.split(), "h/lh.in", "h/lh.out"]
    code, theirs, _ = _original_peak_of(call, tmp_path)
    cmd = [sys.executable, "-m", "larmorx", "freesurfer", *call]
    mine_code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), tmp_path, theirs, lambda: None)
    assert code == mine_code == 0
    print(f"mris_smooth {words}: larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


@pytest.mark.parametrize("words", ["-thickness -navgs 1 0", "-navgs 1 0 -s 0.2"])
def test_mris_expand_clean_room_needs_no_more_memory_than_freesurfer(tmp_path, words):
    """FreeSurfer's ``mris_expand`` against its clean room (2026-12-27) through the Python entry point: a share of the thickness and a
    distance on a made surface of 16,386 vertices, two rounds each."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_expand")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    suite.make(tmp_path / "h", "lh", 3, steps=6)
    call = ["mris_expand", *words.split(), "h/lh.white", "0.2", "h/lh.out"]
    code, theirs, _ = _original_peak_of(call, tmp_path)
    cmd = [sys.executable, "-m", "larmorx", "freesurfer", *call]
    mine_code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ), tmp_path, theirs, lambda: None)
    assert code == mine_code == 0
    print(f"mris_expand {words}: larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


#: ``mris_sphere``'s clean room (2026-12-24): recon-all's two calls on a closed surface a third as large as a hemisphere, one step at each number
#: of averages (the lists it keeps are the same for twenty-five).
MRIS_SPHERE_CLEAN_CASES = [
    "-seed 1234 -n 1 -a 1 -remove_negative 0",
    "-q -p 6 -n 1 -a 1 -seed 1234",
]


@pytest.mark.parametrize("options", MRIS_SPHERE_CLEAN_CASES)
def test_mris_sphere_clean_room_needs_no_more_memory_than_freesurfer(tmp_path, options):
    """FreeSurfer's ``mris_sphere`` on one thread against its clean room through the Python entry point, on a closed
    surface of 40,000 vertices, a third of a hemisphere's: on eight threads, and operation by operation on one."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_inflate")
    if why := suite.available():
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    at, faces = _ring(200, 200)
    for name in ("lh.big", "lh.smoothwm"):
        (tmp_path / name).write_bytes(suite.surface(at, faces, 1.0))
    words = [*options.split(), "lh.big", "lh.out"]
    code, theirs, _ = _original_peak_of(["mris_sphere", "-threads", "1", *words], tmp_path)
    assert code == 0
    for threads, variables in ((8, {}), (1, {"FREESURFER_logSSE": "1"})):
        cmd = [sys.executable, "-m", "larmorx", "freesurfer", "mris_sphere", "-threads", str(threads), *words]  # fmt: skip
        env = {**os.environ, **variables}
        mine_code, mib, entry, _ = larmorx_peak(cmd, env, tmp_path, theirs, lambda: None)
        assert mine_code == 0
        print(f"mris_sphere {options} ({threads}): larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
        assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


#: The cortex's clean rooms (crate larmorx-fs-cortex, 2026-12-25): bbregister's second call of mri_segreg and a whole bbregister
#: begun with mri_coreg on a real head with fMRIPrep's functional reference image, and the smallest of its steps.
FS_CORTEX_CLEAN_ROOMS = [
    ("mri_segreg", "--mov {mov} --regheader sub-01 --out-reg out.dat --brute -0.1 0.1 0.1 --nmax 1 --tol1d 1e-2", 1),
    ("mri_segreg", "--mov {mov} --regheader sub-01 --out-reg out.dat --brute -0.1 0.1 0.1 --nmax 1 --tol1d 1e-2", 4),
    ("bbregister", "--s sub-01 --mov {mov} --bold --reg out.dat --lta out.lta --nmax 1 --tol 1e-2 --tol1d 1e-1", 1),
    ("bbregister", "--s sub-01 --mov {mov} --bold --reg out.dat --lta out.lta --nmax 1 --tol 1e-2 --tol1d 1e-1", 4),
    ("tkregister2_cmdl", "--s sub-01 --mov {mov} --regheader --reg out.dat --ltaout out.lta", 1),
    ("mri_vol2surf", "--mov {mov} --regheader sub-01 --hemi lh --interp trilinear --projfrac-avg 0 1 0.2 --o out.gii --out_type gii", 1),
    ("mri_vol2surf", "--mov {mov} --regheader sub-01 --hemi lh --interp trilinear --projfrac-avg 0 1 0.2 --o out.gii --out_type gii", 4),
    ("mri_vol2surf", "--mov {series} --regheader sub-01 --hemi rh --interp trilinear --projfrac-avg 0 1 0.2 --trgsubject fsaverage5 --o out.gii --out_type gii", 1),
    ("mri_vol2surf", "--mov {series} --regheader sub-01 --hemi rh --interp trilinear --projfrac-avg 0 1 0.2 --trgsubject fsaverage5 --o out.gii --out_type gii", 4),
    ("mri_surf2surf", "--srcsubject sub-01 --trgsubject fsaverage --hemi lh --sval thickness --sfmt curv --tval out.mgh", 1),
    ("mri_surf2surf", "--srcsubject sub-01 --trgsubject fsaverage --hemi lh --sval thickness --sfmt curv --tval out.mgh", 4),
    ("mri_surf2surf", "--srcsubject sub-01 --trgsubject fsaverage5 --hemi lh --sval {mapped} --tval out.mgh --fwhm-src 5 --cortex", 1),
    ("mri_surf2surf", "--srcsubject sub-01 --trgsubject fsaverage5 --hemi lh --sval {mapped} --tval out.mgh --fwhm-src 5 --cortex", 4),
    ("mri_label2vol", "--seg {head}/mri/aparc+aseg.mgz --temp {mov} --regheader --o out.mgz --hits h.mgz", 1),
    ("mri_label2vol", "--seg {head}/mri/aparc+aseg.mgz --temp {mov} --regheader --o out.mgz --hits h.mgz", 4),
    ("mri_label2vol", "--new-aseg2vol --seg {head}/mri/aparc+aseg.mgz --temp {head}/mri/orig.mgz --regheader --o out.mgz --resmm 0.5 --ttype", 1),
    ("mri_label2vol", "--new-aseg2vol --seg {head}/mri/aparc+aseg.mgz --temp {head}/mri/orig.mgz --regheader --o out.mgz --resmm 0.5 --ttype", 4),
    ("mri_label2vol", "--annot {head}/label/lh.aparc.annot --temp {head}/mri/orig.mgz --identity --o out.mgz --proj frac 0 1 0.1 --subject sub-01 --hemi lh", 1),
    ("mri_label2vol", "--annot {head}/label/lh.aparc.annot --temp {head}/mri/orig.mgz --identity --o out.mgz --proj frac 0 1 0.1 --subject sub-01 --hemi lh", 4),
    ("mri_label2vol", "--label {head}/label/lh.cortex.label --fill-ribbon --identity --o out.mgz --subject sub-01 --hemi lh", 1),
    ("mri_label2vol", "--label {head}/label/lh.cortex.label --fill-ribbon --identity --o out.mgz --subject sub-01 --hemi lh", 4),
    ("mris_preproc", "--s sub-01 --s sub-02 --s sub-16 --hemi lh --meas thickness --target fsaverage --out out.mgh", 1),
    ("mris_preproc", "--s sub-01 --s sub-02 --s sub-16 --hemi lh --meas thickness --target fsaverage --out out.mgh", 4),
    ("mris_preproc", "--s sub-01 --s sub-02 --s sub-16 --s sub-01 --s sub-02 --s sub-16 --s sub-01 --s sub-02 --hemi lh --meas thickness --target fsaverage --fwhm 5 --mean --out out.mgh", 8),
    ("mri_surfcluster", "--in thickness curv --subject fsaverage --hemi lh --thmin 2.5 --fwhm 8 --sum out.sum --cwsig out.mgh --annot aparc", 1),
    ("mri_surfcluster", "--in thickness curv --subject fsaverage --hemi lh --thmin 2.5 --fwhm 8 --sum out.sum --cwsig out.mgh --annot aparc", 4),
    ("mri_fwhm", "--i {series} --auto-mask 0.2 --detrend 2 --fwhm 4 --sum out.sum --ar1 out.mgh", 1),
    ("mri_fwhm", "--i {series} --auto-mask 0.2 --detrend 2 --fwhm 4 --sum out.sum --ar1 out.mgh", 4),
    ("mri_fwhm", "--i {head}/mri/brainmask.mgz --so --median 5 --o out.mgh", 1),
    ("mri_fwhm", "--i {head}/mri/orig.mgz --so --fwhm 6 --o out.mgh", 1),
]  # fmt: skip


@pytest.mark.parametrize(("program", "line", "threads"), FS_CORTEX_CLEAN_ROOMS)
def test_freesurfer_cortex_clean_rooms_need_no_more_memory_than_freesurfer(
    tmp_path, program, line, threads
):
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_segreg")
    heads = suite.ROOT / "heads"
    if why := suite.available():
        pytest.skip(why)
    if not (heads / "sub-01").is_dir():
        pytest.skip("the heads of freesurfer-cleanroom-cortex/heads.py were not made")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    from larmorx_validation.parity import freesurfer_vol2surf

    series = suite.workspace() / freesurfer_vol2surf.SERIES
    if "{series}" in line and not (series.is_file() and (heads / "fsaverage5").is_dir()):
        pytest.skip("freesurfer-cleanroom-cortex/samples.py make was not run")
    mapped = suite.ROOT / "series" / "sub-01.lh.mgh"
    if "fsaverage" in line and not (mapped.is_file() and (heads / "fsaverage").is_dir()):
        pytest.skip("freesurfer-cleanroom-cortex/samples.py make was not run")
    head = heads / "sub-01"
    if "{head}" in line and not (head / "mri/ribbon.mgz").is_file():
        pytest.skip("freesurfer-cleanroom-cortex/samples.py make was not run")
    call = [program, *line.format(mov=head / "mov.nii.gz", head=head, series=series, mapped=mapped).split()]  # fmt: skip
    more = {"SUBJECTS_DIR": str(heads), "FS_OMP_NUM_THREADS": str(threads)}
    more["OMP_NUM_THREADS"] = str(threads)
    code, theirs, _ = _original_peak_of(call, tmp_path, **more)
    cmd = [sys.executable, "-m", "larmorx", "--implementation", "clean-room", "freesurfer", *call]
    mine_code, mib, entry, _ = larmorx_peak(cmd, dict(os.environ) | more, tmp_path, theirs, lambda: None)  # fmt: skip
    assert code == mine_code == 0
    print(f"{program} ({threads}): larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


#: The scripts' clean rooms (crate larmorx-fs-scripts, 2026-12-27) on the smallest recorded head; `mris_register` is cut short by a file of
#: options, which FreeSurfer's `rca-surfreg` cannot take (FS-2138): its peak is then that of the program with the same options.
FS_SCRIPTS_CLEAN_ROOMS = [("label-cortex", 1), ("label-cortex", 4), ("rca-surfreg", 1), ("rca-surfreg", 4)]  # fmt: skip


@pytest.mark.parametrize(("script", "threads"), FS_SCRIPTS_CLEAN_ROOMS)
def test_freesurfer_scripts_clean_rooms_need_no_more_memory_than_freesurfer(
    tmp_path, script, threads
):
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_rca_surfreg")
    if why := suite.available():
        pytest.skip(why)
    heads = [h for h in suite.recorded() if (h / "surf" / "rh.sphere").is_file()]
    if not heads or not Path("/usr/bin/time").is_file():
        pytest.skip("a recorded head or /usr/bin/time was not found")
    head = min(heads, key=lambda h: (h / "surf" / "rh.sphere").stat().st_size)
    mine = suite.copied(head, tmp_path)
    (mine / "mri").mkdir()
    for name in ("mri/aseg.presurf.mgz", "surf/lh.white.preaparc", "surf/rh.white.preaparc"):
        shutil.copyfile(head / name, mine / name)
    home = suite.freesurfer_env()["FREESURFER_HOME"]
    more = {"SUBJECTS_DIR": str(tmp_path), "FREESURFER": home, "FREESURFER_HOME": home}
    more["OMP_NUM_THREADS"] = str(threads)
    call = [script, "--s", head.name]
    if script == "rca-surfreg":
        short = "-n 1 -a 4 -norot"
        (tmp_path / "short.txt").write_text(f"mris_register {short}\n")
        call += ["-expert", str(tmp_path / "short.txt")]
        sphere, atlas = mine / "surf/rh.sphere", suite.register.folding_atlas("rh")
        words = ["mris_register", "-curv", "-threads", "1", *short.split(), str(sphere), str(atlas), str(tmp_path / "rh.out")]  # fmt: skip
        code, theirs, _ = _original_peak_of(words, tmp_path, **more)
    else:
        code, theirs, _ = _original_peak_of(call, tmp_path, **more)
    cmd = [sys.executable, "-m", "larmorx", "--implementation", "clean-room", "freesurfer", *call]
    env = dict(os.environ) | more
    mine_code, mib, entry, _ = larmorx_peak(cmd, env, tmp_path, theirs, lambda: None)
    assert code == mine_code == 0
    print(f"{script} ({threads}): larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


#: The clean rooms of FreeSurfer's small scripts and programs (crate larmorx-fs-scripts, 2026-12-27) on the smallest recorded head: volumes of
#: 256 voxels cubed, a hemisphere. ``{mri}`` and ``{surf}``: the head's folders, which are only read.
FS_SMALL_CLEAN_ROOMS = [
    ("seg2cc", "--s head"),
    ("fscalc", "{mri}/norm.mgz mul {mri}/brainmask.mgz -o out.mgz"),
    ("mergeseg", "--src {mri}/aseg.mgz --merge {mri}/ribbon.mgz --o out.mgz --segid 7"),
    ("mri_cor2label", "--i {surf}/lh.thickness --surf-path {surf}/lh.white --thresh 2 --l ./out.label"),
    ("mri_relabel_hypointensities", "{mri}/aseg.presurf.mgz {surf} out.mgz"),
    ("mri_volsynth", "--template {mri}/norm.mgz --seed 1 --fwhm 4 --o out.mgz"),
    ("make_upright", "{mri}/norm.mgz up.mgz up.lta"),
    ("vertexvol", "--s head --lh"),
    ("pctsurfcon", "--s head --lh-only"),
    ("defect2seg", "--s head --cortex"),
]  # fmt: skip
#: What the scripts that take a subject read of it.
FS_SMALL_FILES = (
    "norm.mgz", "orig.mgz", "rawavg.mgz", "aseg.presurf.mgz", "lh.white", "lh.pial", "lh.area", "lh.area.pial", "lh.thickness", "lh.orig.nofix", "lh.defect_labels", "rh.orig.nofix", "rh.defect_labels",
    "lh.cortex.label", "lh.aparc.annot",
)  # fmt: skip


@pytest.mark.parametrize("threads", [1, 4])
@pytest.mark.parametrize(("program", "line"), FS_SMALL_CLEAN_ROOMS)
def test_freesurfer_small_clean_rooms_need_no_more_memory_than_freesurfer(
    tmp_path, program, line, threads
):
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_seg2cc")
    if why := suite.available():
        pytest.skip(why)
    heads = [h for h in suite.recorded() if (h / "mri" / "ribbon.mgz").is_file()]
    if not heads or not Path("/usr/bin/time").is_file():
        pytest.skip("a recorded head or /usr/bin/time was not found")
    head = min(heads, key=lambda h: (h / "surf" / "lh.white").stat().st_size)
    kinds = {".mgz": "mri", ".label": "label", ".annot": "label"}
    given = [f"{kinds.get(Path(n).suffix, 'surf')}/{n}" for n in (suite.GIVEN, *FS_SMALL_FILES)]

    def lay() -> None:
        shutil.rmtree(tmp_path / "head", ignore_errors=True)
        for folder in ("mri", "surf", "label", "stats", "scripts"):
            (tmp_path / "head" / folder).mkdir(parents=True)
        for name in given:
            shutil.copyfile(head / name, tmp_path / "head" / name)

    lay()
    home = suite.freesurfer_env()["FREESURFER_HOME"]
    more = {"SUBJECTS_DIR": str(tmp_path), "FREESURFER_HOME": home}
    more["OMP_NUM_THREADS"] = str(threads)
    call = [program, *line.format(mri=head / "mri", surf=head / "surf").split()]
    code, theirs, _ = _original_peak_of(call, tmp_path, **more)
    lay()
    cmd = [sys.executable, "-m", "larmorx", "--implementation", "clean-room", "freesurfer", *call]
    env = dict(os.environ) | more
    mine_code, mib, entry, _ = larmorx_peak(cmd, env, tmp_path, theirs, lambda: None)
    assert code == mine_code == 0
    print(f"{program} ({threads}): larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


#: ``mris_register``'s clean room (2026-12-25): one step for each number of averages, one feature (the lists it keeps are the same for
#: recon-all's call; FreeSurfer's program needs two minutes for it).
MRIS_REGISTER_CLEAN_CASES = ["-nocurv -n 1 -a 4 -norot"]


@pytest.mark.parametrize("options", MRIS_REGISTER_CLEAN_CASES)
def test_mris_register_clean_room_needs_no_more_memory_than_freesurfer(tmp_path, options):
    """FreeSurfer's ``mris_register`` on one thread against its clean room through the Python entry point, on a recorded
    hemisphere (the smallest) and FreeSurfer's atlas: on eight threads, and operation by operation on one."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_register")
    if why := suite.available():
        pytest.skip(why)
    heads = [h for h in suite.recorded() if (h / "surf" / "rh.sphere").is_file()]
    if not heads or not Path("/usr/bin/time").is_file():
        pytest.skip("a recorded head or /usr/bin/time was not found")
    head = min(heads, key=lambda h: (h / "surf" / "rh.sphere").stat().st_size)
    for name in ("sphere", "smoothwm", "sulc"):
        shutil.copyfile(head / "surf" / f"rh.{name}", tmp_path / f"rh.{name}")
    words = [*options.split(), "rh.sphere", str(suite.folding_atlas("rh")), "rh.out"]
    code, theirs, _ = _original_peak_of(["mris_register", "-threads", "1", *words], tmp_path)
    assert code == 0
    for threads, variables in ((8, {}), (1, {"FREESURFER_logSSE": "1"})):
        cmd = [sys.executable, "-m", "larmorx", "freesurfer", "mris_register", "-threads", str(threads), *words]  # fmt: skip
        env = {**os.environ, **variables}
        mine_code, mib, entry, _ = larmorx_peak(cmd, env, tmp_path, theirs, lambda: None)
        assert mine_code == 0
        print(
            f"mris_register {options} ({threads}): larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}"
        )
        assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


#: ``mris_ca_label`` (queue item 3.5-17, track G's relay 3): recon-all's cortical parcellation (Desikan-Killiany,
#: left hemisphere) on ds000005 sub-01 (classic), one thread; the annotation compared with FreeSurfer's
#: (``reproduce``).
MRIS_CA_LABEL_CASES = ["DKaparc"]


@pytest.mark.parametrize("atlas", MRIS_CA_LABEL_CASES)
def test_mris_ca_label_replica_needs_no_more_memory_than_freesurfer(tmp_path, atlas):
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mris_ca_label" if ws else None
    run = "ds000005-sub-01-classic"
    sub = ws / "oracles/freesurfer-8.2.0/runs" / run / "subjects/sub-01" if ws else None
    if exe is None or not exe.is_file() or not (sub / "surf/lh.sphere.reg").is_file():
        pytest.skip(f"FreeSurfer 8.2.0 or the {run} recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        "SUBJECTS_DIR": ".",
        **freesurfer_env(),
    }
    inputs = (
        "surf/lh.smoothwm",
        "surf/lh.sphere.reg",
        "mri/aseg.presurf.mgz",
        "label/lh.cortex.label",
    )

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            for rel in inputs:
                (d / "s" / rel).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(sub / rel, d / "s" / rel)

        reset()
        return reset

    gcs = str(ws / FS_HOME / "average" / f"lh.{atlas}.atlas.acfb40.noaparc.i12.2016-08-02.gcs")
    words = [
        "-l",
        "s/label/lh.cortex.label",
        "-aseg",
        "s/mri/aseg.presurf.mgz",
        "-seed",
        "1234",
        "s",
        "lh",
    ]
    words += ["lh.sphere.reg", gcs, "./out.annot"]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mris_ca_label", *words],
        env,
        "freesurfer",
        fresh(o_dir),
        o_dir,
        (r"classification took \d+ minutes and \d+ seconds",),
        "freesurfer",
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "mris_ca_label"]
        code, mib = _peak([*cmd, *words], env, r_dir)
        assert code == 0
        print(f"mris_ca_label {atlas} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mris_ca_label {atlas} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        if mode == "reproduce":
            assert (o_dir / "out.annot").read_bytes() == (r_dir / "out.annot").read_bytes()


#: What mri_segreg and bbregister read of the subject, and what their messages say of the run itself.
_BBR_FILES = (
    "surf/lh.white", "surf/rh.white", "surf/lh.thickness", "surf/rh.thickness", "label/lh.cortex.label",
    "label/rh.cortex.label", "mri/orig.mgz", "mri/brainmask.mgz", "mri/transforms/cc_up.lta",
)  # fmt: skip
_BBR_TIMES = (
    r"OptimizationTime \S+ sec", r"Search time \S+ sec", r"SynthSeed \d+", r"(?m) +[\d.]+$", r"OptTime\w+ +[^\n]*",
    r"tmp\.bbregister\.\d+", r"BBR-Run-Time-Sec \d+", r"(?m)^(?:Started at|Ended   at) .*$",
    r"(?m)^\w{3} \w{3} [ \d]\d \d\d:\d\d:\d\d \w+ \d{4}$",
)  # fmt: skip

#: What mris_expand's messages say of the run itself.
_EXPAND_TIMES = (r"VmPeak \d+", r"surface expansion took \d+ minutes and \d+ seconds")

#: Wave 3.5's programs from track G's relay 4 on (queue items 3.5-19, ...), on ds000005 sub-01 (classic), one thread: the
#: program, its words, the subject's files it needs (in ``s/``) and the files it writes, compared with FreeSurfer's
#: (``reproduce``); ``{fs}`` is FreeSurfer's home.
FREESURFER_CORTEX_CASES = {
    "mris_volmask": (
        "mris_volmask",
        "--aseg_name aseg.presurf --label_left_white 2 --label_left_ribbon 3 --label_right_white 41 "
        "--label_right_ribbon 42 --save_ribbon --parallel s",
        ("surf/lh.white", "surf/lh.pial", "surf/rh.white", "surf/rh.pial", "mri/aseg.presurf.mgz"),
        ("s/mri/ribbon.mgz", "s/mri/lh.ribbon.mgz", "s/mri/rh.ribbon.mgz"),
        (r"mris_volmask took [0-9.]+ seconds", r"\[thread \d\] [^\n]*"),
    ),
    "mri_surf2surf": (
        "mri_surf2surf",
        "--srcsubject s --trgsubject ico --trgicoorder 7 --hemi lh --sval thickness --sfmt curv --fwhm-src 5 "
        "--label-src lh.cortex.label --tval out.mgh",
        ("surf/lh.sphere.reg", "surf/lh.white", "surf/lh.thickness", "label/lh.cortex.label"),
        ("out.mgh",),
        (),
    ),
    "mri_segreg": (
        "mri_segreg",
        "--mov s/mri/brainmask.mgz --regheader s --out-reg out.dat --T1 --brute -1 1 1 --nsub 4 --nmax 1 --tol1d 1e-2",
        _BBR_FILES,
        ("out.dat",),
        _BBR_TIMES,
    ),
    "bbregister": (
        "bbregister",
        "--init-reg s/mri/transforms/cc_up.lta --s s --mov s/mri/brainmask.mgz --T1 --reg out.dat --tol 1e-3 --tol1d 1e-2 "
        "--nmax 1 --nsub 4",
        _BBR_FILES,
        ("out.dat",),
        _BBR_TIMES,
    ),
    "fslregister": (
        "fslregister",
        "--s s --mov s/mri/brainmask.mgz --reg out.dat --no-trans --maxangle 0 --lta out.lta",
        _BBR_FILES,
        ("out.dat",),
        (*_BBR_TIMES, r"tmp\.fslregister\.\d+", r"reg0\.\d+"),
    ),
    "mris_expand": (
        "mris_expand",
        "-thickness -navgs 1 0 -t 2 s/surf/lh.white 0.5 s/surf/lh.midthickness",
        ("surf/lh.white", "surf/lh.pial", "surf/lh.sphere", "surf/lh.thickness"),
        ("s/surf/lh.midthickness",),
        _EXPAND_TIMES,
    ),
    "mri_fwhm": (
        "mri_fwhm",
        "--so --fwhm 5 --i s/mri/brainmask.mgz --o out.mgz",
        ("mri/brainmask.mgz",),
        ("out.mgz",),
        (),
    ),
    "mri_fwhm-measured": (
        "mri_fwhm",
        "--i s/mri/brainmask.mgz --nframesmin 1 --auto-mask .1 --fwhm 3 --o out.mgz --ar1red r.mgz --dat d.txt",
        ("mri/brainmask.mgz",),
        ("out.mgz", "r.mgz", "d.txt"),
        (),
    ),
    "mris_expand-distance": (
        "mris_expand",
        "-navgs 1 0 -t 1 s/surf/lh.white 0.5 s/surf/lh.out",
        ("surf/lh.white",),
        ("s/surf/lh.out",),
        _EXPAND_TIMES,
    ),
}


@pytest.mark.parametrize("name", FREESURFER_CORTEX_CASES)
def test_freesurfer_cortex_replica_needs_no_more_memory_than_freesurfer(tmp_path, name):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    program, words, inputs, outputs, volatile = FREESURFER_CORTEX_CASES[name]
    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / program if ws else None
    run = "ds000005-sub-01-classic"
    sub = ws / "oracles/freesurfer-8.2.0/runs" / run / "subjects/sub-01" if ws else None
    if exe is None or not exe.is_file() or not (sub / inputs[0]).is_file():
        pytest.skip(f"FreeSurfer 8.2.0 or the {run} recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        "SUBJECTS_DIR": ".",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            for rel in inputs:
                (d / "s" / rel).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(sub / rel, d / "s" / rel)

        reset()
        return reset

    args = [w.replace("{fs}", str(ws / FS_HOME)) for w in words.split()]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        [program, *args], env, "freesurfer", fresh(o_dir), o_dir, volatile, "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", program]
        code, mib = _peak([*cmd, *args], env, r_dir)
        assert code == 0
        print(f"{name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"{name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        if mode == "reproduce":
            for out in outputs:
                c = fsfiles.compare(
                    o_dir / out, r_dir / out, fsfiles.Context(any_directory=True), name=out
                )
                assert c.same, f"{name} ({mode}) {out}: {c.verdict} {c.detail}"


#: ``mri_seg_diff`` (track A's relay 81): recon-all's two calls of a second run after an edit, on ds000005's
#: classic segmentation and its own relabelling of the hypointensities in the place of a person's edits.
MRI_SEG_DIFF_CASES = [
    ("diff", "--seg1 aseg.auto.mgz --seg2 aseg.presurf.hypos.mgz --diff out.mgz"),
    ("merge", "--seg aseg.auto.mgz --diff-in aseg.presurf.hypos.mgz --merged out.mgz"),
]


@pytest.mark.parametrize(("name", "words"), MRI_SEG_DIFF_CASES)
def test_mri_seg_diff_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, words):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_seg_diff" if ws else None
    runs = ws / "oracles" / "freesurfer-8.2.0" / "runs" if ws else None
    mri = runs / "ds000005-sub-01-classic" / "subjects" / "sub-01" / "mri" if runs else None
    if exe is None or not exe.is_file() or mri is None or not (mri / "aseg.auto.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 classic recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "SUBJECTS_DIR": "/tmp",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            shutil.rmtree(d, ignore_errors=True)
            d.mkdir(parents=True)
            for f in ("aseg.auto.mgz", "aseg.presurf.hypos.mgz"):
                shutil.copyfile(mri / f, d / f)

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["mri_seg_diff", *words.split()], env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)()
        cmd = [str(lx), "--n-threads", "1", "--upstream-defects", mode, "freesurfer"]
        code, mib = _peak([*cmd, "mri_seg_diff", *words.split()], env, r_dir)
        assert code == 0
        print(f"mri_seg_diff {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"mri_seg_diff {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f} MiB"
        )
        c = fsfiles.compare(
            o_dir / "out.mgz",
            r_dir / "out.mgz",
            fsfiles.Context(any_directory=True),
            name="out.mgz",
        )
        assert c.same, f"mri_seg_diff {name} ({mode}): {c.verdict} {c.detail}"


#: ``tkregister2_cmdl``'s calls (track C relay 80), as fMRIPrep's ``bbregister`` makes them, on
#: ds000005 sub-01's classic recording with the anatomical volume as the movable: the registration
#: of the headers, then its conversion to an array.
TKREGISTER2_CASES = [
    ("header", ["--s", "sub-01", "--mov", "{mri}/rawavg.mgz", "--regheader", "--reg", "out.dat",
                "--noedit"]),
    ("ltaout", ["--mov", "{mri}/rawavg.mgz", "--reg", "reg.dat", "--noedit", "--ltaout",
                "out.lta"]),
]  # fmt: skip


@pytest.mark.parametrize(("name", "args"), TKREGISTER2_CASES)
def test_tkregister2_replica_needs_no_more_memory_than_freesurfer(tmp_path, name, args):
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    given = os.environ.get("LARMORX_NC_TKREGISTER2_BIN")
    repo = Path(__file__).resolve().parents[2]
    lx = Path(given or repo / "crates-nc" / "target" / "release" / "larmorx-nc-tkregister2")
    if not lx.is_file():
        pytest.skip("the program larmorx-nc-tkregister2 is not built (crates-nc)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "tkregister2_cmdl" if ws else None
    runs = ws / "oracles" / "freesurfer-8.2.0" / "runs" if ws else None
    subjects = runs / "ds000005-sub-01-classic" / "subjects" if runs else None
    if exe is None or not exe.is_file() or not (subjects / "sub-01/mri/rawavg.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    words = [a.format(mri=subjects / "sub-01" / "mri") for a in args]
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        "FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING": "Thu Jan  1 00:00:00 1970",
        "SUBJECTS_DIR": str(subjects),
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            if d.exists():
                shutil.rmtree(d)
            d.mkdir()
            (d / "reg.dat").write_text(
                "sub-01\n1.0\n1.0\n0.15\n1 0 0 2.5\n0 1 0 -1.25\n0 0 1 3\n0 0 0 1\nround\n",
                encoding="utf-8",
            )

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(
        ["tkregister2_cmdl", *words], env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer"
    )
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--upstream-defects", mode, "freesurfer", "tkregister2_cmdl", *words]
        code, mib = _peak(cmd, env, r_dir)
        assert code == 0
        print(f"tkregister2_cmdl {name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"tkregister2_cmdl {name} ({mode}): larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f} MiB"
        )
        files = {p.name: p.read_bytes() for p in r_dir.iterdir()}
        assert files == {p.name: p.read_bytes() for p in o_dir.iterdir()}, name


#: The real calls of ``wb_command`` on the left hemisphere of a recorded head (2026-12-23, 1 thread:
#: Workbench 33, 55 and 180 MiB, larmorx-gpl 6, 20 and 45); those on ``bold.nii.gz`` on six volumes of a
#: functional series (all 240: 502 and 232 MiB, and the dilation 569 and 264).
WORKBENCH_CALLS = [
    "-volume-to-surface-mapping bold.nii.gz L.midthickness.surf.gii -ribbon-constrained L.white.surf.gii L.pial.surf.gii -volume-roi good.nii.gz out.func.gii",
    "-volume-to-surface-mapping bold.nii.gz L.midthickness.surf.gii -cubic out.func.gii",
    "-metric-dilate L.maps.shape.gii L.white.surf.gii 10 -nearest out.shape.gii",
    "-surface-apply-warpfield L.white.surf.gii warp.nii.gz out.surf.gii",
    "-create-signed-distance-volume L.white.surf.gii t1w.nii.gz out.nii.gz",
    "-metric-fill-holes L.white.surf.gii L.roi.shape.gii out.shape.gii",
    "-metric-mask L.maps.shape.gii L.roi.shape.gii out.shape.gii",
    "-metric-remove-islands L.white.surf.gii L.roi.shape.gii out.shape.gii",
    "-metric-resample L.maps.shape.gii L.sphere.reg.surf.gii L.fsLR.surf.gii ADAP_BARY_AREA -area-surfs L.white.surf.gii L.fsaverage.surf.gii -current-roi L.roi.shape.gii out.shape.gii",
    "-surface-affine-regression L.white.surf.gii L.sphere.reg.surf.gii out.txt",
    "-surface-apply-affine L.white.surf.gii affine.txt out.surf.gii",
    "-surface-modify-sphere L.sphere.reg.surf.gii 100 out.surf.gii",
    "-surface-resample L.white.surf.gii L.sphere.reg.surf.gii L.fsLR.surf.gii BARYCENTRIC out.surf.gii",
    "-surface-sphere-project-unproject L.sphere.reg.surf.gii L.fsaverage.surf.gii L.fsLR.surf.gii out.surf.gii",
]


def _workbench_files(line, where):
    """The files of a call: the head's, or a functional series and its surfaces."""
    from larmorx_validation.parity import workbench_real

    if "bold.nii.gz" in line:
        shutil.copytree(workbench_real.series("adult", 6), where)
        return
    workbench_real.fill("adult", where)
    if "warp.nii.gz" in line:
        import numpy as np

        import larmorx as lx

        affine = np.diag([2.0, 2, 2, 1])
        affine[:3, 3] = -110
        lx.Image(np.ones((110, 110, 110, 3), np.float32), affine).save(where / "warp.nii.gz")


@pytest.mark.parametrize("line", WORKBENCH_CALLS, ids=[" ".join(c.split()[0:1] + [w for w in c.split() if w in ("-cubic",)])[1:] for c in WORKBENCH_CALLS])  # fmt: skip
def test_wb_command_needs_no_more_memory_than_workbench(tmp_path, line):
    """``wb_command``'s replica through the Python entry point, on one thread and eight."""
    workbench = pytest.importorskip("larmorx_validation.parity.workbench")
    from larmorx_validation.parity import workbench_real

    if why := workbench.available() or workbench_real.unavailable("adult") or workbench_real.series_unavailable("adult"):  # fmt: skip
        pytest.skip(why)
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    folders = [tmp_path / "workbench", tmp_path / "larmorx"]
    for d in folders:
        _workbench_files(line, d)
    program, env = workbench.official()
    out = line.split()[-1]
    code, wb_mib = _original_peak([str(program), *line.split()], env, "workbench", (folders[0] / out).unlink, folders[0])  # fmt: skip
    assert code == 0
    gpl = workbench.candidate()[0]
    l_env = {"PATH": env["PATH"], "PYTHONPATH": os.environ.get("PYTHONPATH", ""), "LARMORX_GPL_BIN": gpl}  # fmt: skip
    for threads in ("1", "8"):
        cmd = [sys.executable, "-m", "larmorx", "--n-threads", threads, "workbench", "wb_command", *line.split()]  # fmt: skip
        code, mib, entry, _ = larmorx_peak(cmd, l_env, folders[1], wb_mib)
        assert code == 0
        print(
            f"{line.split()[0]} ({threads} threads): larmorx {mib:.1f} MiB, Workbench {wb_mib:.1f}"
        )
        assert mib <= allowance(wb_mib, entry), line


#: the longitudinal stream's last programs that read whole volumes (track A's relay 84), on ds000005's own:
#: each file's name in the call's folder and in the recorded subject's ``mri``, and the exit status
_LONG_SUBJECT = (
    "brain",
    "wm",
    "brainmask",
    "brainmask.auto",
    "brain.finalsurfs",
    "aseg",
    "aseg.auto",
)


LONGITUDINAL_CASES = [
    (
        "diff-ssd",
        "mri_diff --pix-only --ssd norm.mgz nu.mgz",
        {"norm.mgz": "norm", "nu.mgz": "nu"},
        106,
    ),
    (
        "diff-volume",
        "mri_diff norm.mgz nu.mgz --diff out.mgz",
        {"norm.mgz": "norm", "nu.mgz": "nu"},
        106,
    ),
    (
        "fuse",
        "mri_fuse_segmentations -a a.mgz b.mgz -c c.mgz c.mgz -n norm.mgz nu.mgz norm.mgz out.mgz",
        {
            "a.mgz": "aseg",
            "b.mgz": "aseg.auto",
            "c.mgz": "aseg.auto_noCCseg",
            "norm.mgz": "norm",
            "nu.mgz": "nu",
        },
        0,
    ),
    (
        "edits",
        "mri_compile_edits -sdir . sub out.mgz",
        {f"sub/mri/{n}.mgz": n for n in _LONG_SUBJECT},
        0,
    ),
]


@pytest.mark.parametrize(("name", "call", "files", "status"), LONGITUDINAL_CASES)
def test_longitudinal_replicas_need_no_more_memory_than_freesurfer(
    tmp_path, name, call, files, status
):
    from larmorx_validation.freesurfer import files as fsfiles
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / call.split()[0] if ws else None
    runs = ws / "oracles" / "freesurfer-8.2.0" / "runs" if ws else None
    mri = runs / "ds000005-sub-01-classic" / "subjects" / "sub-01" / "mri" if runs else None
    if exe is None or not exe.is_file() or mri is None or not (mri / "norm.mgz").is_file():
        pytest.skip("FreeSurfer 8.2.0 or the ds000005 classic recording was not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            shutil.rmtree(d, ignore_errors=True)
            for to, name in files.items():
                (d / to).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(mri / f"{name}.mgz", d / to)

        reset()
        return reset

    o_dir = tmp_path / "freesurfer"
    # (the time and the memory that the fusion prints)
    own = (r"Fusing took .*", r"#VMPC# .*")
    code, fs_mib = _original_peak(
        call.split(), env, "freesurfer", fresh(o_dir), o_dir, own, "freesurfer"
    )
    assert code == status
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)()
        cmd = [str(lx), "--n-threads", "1", "--upstream-defects", mode, "freesurfer"]
        code, mib = _peak([*cmd, *call.split()], env, r_dir)
        assert code == status
        print(f"{name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"{name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f} MiB"
        )
        if (o_dir / "out.mgz").exists():
            c = fsfiles.compare(o_dir / "out.mgz", r_dir / "out.mgz")
            assert c.same, f"{name} ({mode}): {c.verdict} {c.detail}"


#: dcm2niix (2026-12-24), on whole public sets of its authors: plain images with sidecars, compressed ones,
#: mosaics, a file of many frames, a tilted gantry set straight, FreeSurfer's format; the threads larmorx
#: compresses on.
DCM2NIIX_CASES = [
    ("dcm_qa_dti", "-b y -z n", 1),
    ("dcm_qa_dti", "-b y -z y", 1),
    ("dcm_qa_dti", "-b y -z y", 4),
    ("dcm_qa_mosaic", "-z y -l y", 1),
    ("dcm_qa_philips_asl_enh", "-z n", 1),  # (unpacked)
    ("dcm_qa_ct", "-z n -x y", 1),
    ("dcm_qa_stc", "-e o -z y", 4),
    ("made par", "-z n", 1),  # (Philips PAR/REC and ECAT 7: made_large.py; 2026-12-25)
    ("made par", "-z y", 4),
    ("made ecat", "-z n", 1),
]


@pytest.mark.parametrize(("data", "options", "threads"), DCM2NIIX_CASES)
def test_dcm2niix_needs_no_more_memory_than_the_program(tmp_path, data, options, threads):
    """``larmorx dcm2niix`` through the Python entry point against dcm2niix v1.0.20241211, both D13 modes."""
    suite = pytest.importorskip("larmorx_validation.parity.dcm2niix")
    if why := suite.available():
        pytest.skip(why)
    at = suite.UNPACKED if data == "dcm_qa_philips_asl_enh" else suite.PUBLIC
    folder = suite.workspace() / at / data
    if data.startswith("made "):
        folder = tmp_path / "made"
        getattr(suite.tool("made_large"), data.removeprefix("made "))(folder)
    if not folder.is_dir():
        pytest.skip(f"{data} is not here (validation/investigations/dcm2niix/fetch_dcm_qa.py)")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    env = dict(os.environ) | {"HOME": str(tmp_path)}
    places = [tmp_path / name for name in ("program", "larmorx")]
    for place in places:
        place.mkdir()
    program = suite.workspace() / suite.PROGRAM / "bin/dcm2niix"
    call = [*options.split(), "-f", "%s_%r", "-o"]
    done = oracle_cache.run(
        [str(program), *call, str(places[0]), str(folder)], env=env, runner="memory-peak", peak=True,
        policy=oracle_cache.Policy(threads=1, never=suite.WHY),
    )  # fmt: skip
    assert done.returncode in (0, 8)
    theirs = done.peak_mib
    for mode in ("fix", "reproduce"):
        own = env | {"LARMORX_UPSTREAM_DEFECTS": mode}
        cmd = [sys.executable, "-m", "larmorx", "--n-threads", str(threads), "dcm2niix", *call]
        cmd += [str(places[1]), str(folder)]

        def reset():
            for p in places[1].iterdir():
                p.unlink()

        code, mib, entry, _ = larmorx_peak(cmd, own, None, theirs, reset)
        assert code in (0, 8)
        reset()
        print(f"{data} {options} ({threads} threads, {mode}): larmorx {mib:.1f} MiB, dcm2niix {theirs:.1f}")  # fmt: skip
        assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, dcm2niix {theirs:.1f}, {options}"


#: DICOM series of dcm2niix's authors' public validation sets, by one of their files (track A's relay 85;
#: 2026-12-24, 1 thread: FreeSurfer 56 to 256 MiB on whole heads, larmorx 36 to 145)
DICOM_CASES = [
    ("epi", "dcm_qa_trt/In/08_EPI_mph_acc1_interp/i82548.MRDC.1"),
    ("dwi", "dcm_qa_xa30/In/10_DWI_dir80_PA"),
    ("enhanced", "dcm_qa_enh/In/Philips/IM_0035_fMRI.dcm"),
]


@pytest.mark.parametrize(("name", "file"), DICOM_CASES)
def test_dicom_series_need_no_more_memory_than_freesurfer(tmp_path, name, file):
    from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
    from larmorx_validation.oracle_cache.store import workspace

    lx = _freesurfer_replica()
    if lx is None:
        pytest.skip("the larmorx-freesurfer program is not built (crates-freesurfer)")
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_convert" if ws else None
    dicom = ws / "oracles" / "inputs" / "dcm2niix" / "qa" / file if ws else None
    if exe is None or not exe.is_file() or dicom is None or not dicom.exists():
        pytest.skip("FreeSurfer 8.2.0 or dcm2niix's public validation sets were not found")
    if not Path("/usr/bin/time").is_file():
        pytest.skip("/usr/bin/time was not found")
    if dicom.is_dir():
        dicom = min(p for p in dicom.iterdir() if p.is_file())
    env = {
        "PATH": f"{exe.parent}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "memory",
        "FS_DISABLE_LANG": "1",
        **freesurfer_env(),
    }

    def fresh(d: Path):
        def reset() -> None:
            shutil.rmtree(d, ignore_errors=True)
            d.mkdir()

        reset()
        return reset

    call = ["mri_convert", str(dicom), "out.mgz"]
    o_dir = tmp_path / "freesurfer"
    code, fs_mib = _original_peak(call, env, "freesurfer", fresh(o_dir), o_dir, (), "freesurfer")
    assert code == 0
    for mode in ("reproduce", "fix"):
        r_dir = tmp_path / f"larmorx-{mode}"
        fresh(r_dir)
        cmd = [str(lx), "--n-threads", "1", "--upstream-defects", mode, "freesurfer"]
        code, mib = _peak([*cmd, *call], env, r_dir)
        assert code == 0
        print(f"{name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f}")
        assert mib <= allowance(fs_mib), (
            f"{name} ({mode}): larmorx {mib:.1f} MiB, FreeSurfer {fs_mib:.1f} MiB"
        )


@pytest.mark.parametrize("threads", [1, 4])
def test_freesurfer_longitudinal_start_needs_no_more_memory_than_freesurfer(tmp_path, threads):
    """A recorded time point begun again from its base (`rca-long-tp-init`, `longmc` in it): volumes of 256 voxels cubed."""
    suite = pytest.importorskip("larmorx_validation.parity.freesurfer_longitudinal")
    if why := suite.available():
        pytest.skip(why)
    heads = [h for h in suite.recorded() if ".long." in h.name]
    if not heads or not Path("/usr/bin/time").is_file():
        pytest.skip("a recorded time point or /usr/bin/time was not found")
    suite.begun_from(heads[0], tmp_path)
    more = {"SUBJECTS_DIR": str(tmp_path), "OMP_NUM_THREADS": str(threads)}
    more["FREESURFER_HOME"] = suite.freesurfer_env()["FREESURFER_HOME"]
    point, base = heads[0].name.split(".long.")
    call = ["rca-long-tp-init", "-long", point, base]
    code, theirs, _ = _original_peak_of([*call, "-s", "theirs"], tmp_path, **more)
    cmd = [sys.executable, "-m", "larmorx", "--implementation", "clean-room", "freesurfer", *call, "-s", "mine"]  # fmt: skip
    env = dict(os.environ) | more
    mine_code, mib, entry, _ = larmorx_peak(cmd, env, tmp_path, theirs, lambda: None)
    assert code == mine_code == 0
    print(f"rca-long-tp-init ({threads}): larmorx {mib:.1f} MiB, FreeSurfer {theirs:.1f}")
    assert mib <= allowance(theirs, entry), f"{mib:.1f} MiB, FreeSurfer {theirs:.1f}"


def test_recon_all_replica_gives_its_programs_memory_back(tmp_path):
    """recon-all's last steps in one process: no more than FreeSurfer's largest one of them, each a process of its
    own there. Until 2026-12-30 each step kept its surfaces and volumes: 5.5 GiB at the end of these, 6.7 of a whole head."""
    from larmorx_validation.freesurfer import replay
    from larmorx_validation.freesurfer_unit import FS_HOME
    from larmorx_validation.oracle_cache.store import workspace

    lx, ws = _freesurfer_replica(), workspace()
    run = ws / "oracles/freesurfer-8.2.0/runs/ds000005-sub-01-classic" if ws else None
    if lx is None or run is None or not run.is_dir() or not Path("/usr/bin/time").is_file():
        pytest.skip("larmorx-freesurfer, the ds000005 recording or /usr/bin/time was not found")
    rec = replay.Recording(run)
    first = next(s for s in rec.steps if s.program == "mri_relabel_hypointensities")
    subjects = replay.rebuild(rec, first, tmp_path / "head").subjects_dir
    flags = ["-hyporelabel", "-apas2aseg", "-aparc2aseg", "-wmparc", "-segstats"]
    flags += ["-parcstats", "-parcstats2", "-parcstats3", "-openmp", "4"]
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "USER": "memory", "HOME": str(tmp_path)}
    env |= {"FREESURFER_HOME": str(ws / FS_HOME), "SUBJECTS_DIR": str(subjects)}
    call = [str(lx), "freesurfer", "recon-all", "-no-v8", "-s", rec.subject, *flags]
    code, mib = _peak(call, env, tmp_path)
    assert code == 0
    ended = re.compile(r"@#@FSTIME +\S+ (\S+) N .* M (\d+) ")
    logs = [subjects / rec.subject, run / "subjects" / rec.subject]
    ours, theirs = (ended.findall((d / "scripts/recon-all.log").read_text("utf-8")) for d in logs)
    programs = {p for p, _ in ours}
    late = [p for p, _ in theirs].index("mri_relabel_hypointensities")
    fs_mib = max(int(m) / 1024 for p, m in theirs[late:] if p in programs)
    print(f"recon-all's last {len(ours)} programs: larmorx {mib:.0f} MiB, FreeSurfer {fs_mib:.0f}")
    assert len(ours) >= 17, sorted(programs)
    assert mib <= allowance(fs_mib), f"larmorx {mib:.0f} MiB, FreeSurfer's largest {fs_mib:.0f}"
