# Differential random testing

The parity suites test the cases people chose; random testing finds the ones nobody thought of
(decision log 2026-10-23, point 4; 2026-10-24, "random testing's differences"). Every night,
random valid inputs and option combinations run through each original program and larmorx; a
difference is shrunk to the smallest input and fewest options that still show it, and either
fixed at once (a clear larmorx mistake: its shrunk input becomes a permanent parity case) or
written into the defect register by rules A-D. Never in CI (rule 10): it needs the originals.

The code is `validation/src/larmorx_validation/difftest/`; its tests are
`validation/tests/test_difftest.py`.

## Running it

```bash
python -m larmorx_validation difftest --tools all --budget 6 --jobs 4 --seed 20261025
scripts/orchestration/difftest-nightly.sh            # the same, for cron or by hand; dated directory
python -m larmorx_validation difftest --case ants-image-math:20261025:17 --show    # a case's recipe
python -m larmorx_validation difftest --case ants-image-math:20261025:17           # run it again
python -m larmorx_validation difftest --replay <finding or permanent case .json>   # a reproducer
python -m larmorx_validation difftest --report oracles/difftest/2026-10-25         # report again
python -m larmorx_validation difftest --promote <finding .json> --id <name> [--tier smoke] \
    [--expect pass|divergence|error|guard --reason TEXT] [--status fixed|register|open --defect ID --rule A-D]
python -m larmorx_validation difftest --list                                       # the tools here
```

| Option | Effect |
|---|---|
| `--tools` | `all`, or a comma-separated list (`--list` names them, and says why one cannot run here) |
| `--budget` | hours of random cases; tools take turns by their weight until it is spent |
| `--jobs`, `--threads` | cases at a time, and the threads of each original and larmorx run (default 1: the comparison at one thread; the thread bands stay the parity suites' job) |
| `--seed` | the night's seed (default: the date); every case is drawn from (tool, seed, case number) |
| `--shrink-budget` | seconds to shrink one difference (default 600) |
| `--out` | the night's directory (default `<workspace>/oracles/difftest/<date>/`) |
| `--memory-gib`, `--box-gib` | the hard memory limit of each worker (3 GiB, no swap) and the box the command makes for itself when it runs in none (8 GiB); `--memory-gib 0` runs without limits (only where cgroup v2 is not writable) |
| `--heavy <night>`, `--heavy-hours`, `--heavy-only` | run a night's heavy cases to their end (below), the quickest first by their prediction; `--heavy-only` names the cases to run (`tool:seed:n`, comma-separated or a file) |

A night writes `oracles/difftest/<date>/` (outside git, like every oracle output):

| File | Contents |
|---|---|
| `run.json` | the command, seed, budget, jobs, threads, larmorx commit, the tools run and those that could not run |
| `results.jsonl` | one line per case as it ends: tool, case number, verdict per implementation, the options and input features it covered, seconds, its findings' files |
| `findings/<tool>/<seed>-<n>-<implementation>.json` | each difference: the drawn recipe, the shrunk recipe, the moves that shrank it, the checks that failed (both), how to replay it |
| `report.md`, `summary.json` | the morning report and its numbers (the site's exporter reads the newest night's `summary.json`: a folder named by its date alone; a part's short trial, `--out <date>-<topic>`, never replaces it) |
| `heavy.jsonl`, `heavy-results.jsonl`, `heavy-prediction.json` | the cases over the memory limit, their results once `--heavy` ran them, their predicted memory and time |

## What a case is

**A descriptor per tool** (`difftest/tools/<module>.py`, registered in `difftest/tools/__init__.py`)
says how to draw a case: the program's option grammar with valid ranges and combinations (the
forms its parity cases use, and more), the input generators, which implementations run, which
of the suite's reported checks must be exact. It turns the drawn recipe into a case of the tool's
own parity suite, so **the same runners and comparators** decide it as decide the records
(header, values bit for bit, messages, exit status, files, the D13 fix pass). Adding a tool is one
short module; FSL's BET is one (`tools/fsl_bet.py`, 2026-10-26).

**Inputs** (`difftest/gen.py`) come from seeded random numbers and plain arithmetic only (the golden
tests' rule: no transcendental function, so a recipe gives the same bytes on every machine),
written field by field: shapes up to 32³ voxels (odd, one voxel thick, 2D to 7D for the NIfTI
tests, 4 to 8 volumes in a series), geometry (rational-quaternion qforms, so flips, axis
permutations and obliques; anisotropic spacing; the qform and sform codes; an sform equal to the
qform, absent, or sheared; the spatial units), data types and scale factors (a negative slope
included), value ranges (constant, zeros, negative, huge, tiny, integer steps, NaN, infinities,
signed zeros, outliers), masks, 4D timing (TR, its unit, slice timing), displacement fields, ITK
transforms (text in many spellings, MATLAB, HDF5), and small crops of real templates from
`larmorx-testdata` where a tool needs anatomy. Phantoms are functions of world coordinates, so a
moved copy of one (registration, head motion) is exact and its answer known.

**Realistic cases; an extreme share only on request** (user, 2026-10-25: "reasonable size
tests"; 2026-11-02: realistic cases only while the tools are ported; `gen.EXTREME_SHARE`,
`REALISTIC_SPACINGS`, `EXTREME_SPACINGS`). Every case is realistic, with headers in millimetres
(or without units) and voxels of 0.5 to 4 mm (within the 0.2 to 10 mm of real scanners), matrices
of at most 32 voxels per axis and the tools' typical options, unless a share of *extreme* cases is
asked for (`difftest --extreme-share 0.1`, or `LARMORX_DIFFTEST_EXTREME_SHARE`; the case's feature
`extreme`), which may also have metres or micrometres and voxels of 0.01 to 50 units. From
2026-10-25 to 2026-11-02 every night drew one case in ten as extreme; the extreme cases alone made
every memory finding (FLIRT's three trials of 2026-11-01: 60 of 60, none among some 200 000
realistic cases), and re-running them without the memory box took the machine down
(2026-11-02, CLAUDE.md). The draw is consumed either way, so a realistic case is the same case at
any share; a night's `run.json` records its share (`extreme_share`; a night without it drew 0.1),
and `--heavy` draws its queue again with it. A realistic header does not make every case small:
odd option combinations can still be heavy (an N4 call in 4D with order-5 splines on a 1.5 mm
image needs 22 GiB in ANTs), and the sizing laws below catch those before they run. Robustness to
nonsense headers is checked instead by a few fixed cases per tool in its standard tier, kept only
where the original and larmorx finish within a small box; the extreme share returns, if at all,
in the final validation phase. The report gives each tool's count of extreme cases (column
*Extreme*), and the site's panels too.

**Predicted before run** (`difftest/sizing.py`). For the tools whose memory grows with what their
options and header ask for (N4BiasFieldCorrection's lattice and padding, the resamplers' output
grids, 3dUnifize `-EPI`'s ball of neighbours), each case's need is predicted from the original's
sizing law and the unit costs measured on smaller variants of real cases (the original's and
larmorx's GiB and hours). A case predicted over the case's memory limit is not compared: larmorx's
default runs alone, with the limit as `LARMORX_MEMORY_LIMIT`, and must stop at once with its
guard's clear error (ANTS-162, AFNI-75), the verdict *guard* (a finding, `guard missing`, if it
does not); where larmorx's own need fits, or the implementation has no guard, nothing runs
(*memory*). Either way the prediction is kept in the case's line (`predicted`) and the case is
queued in the night's `heavy.jsonl`, for the heavy box (`difftest --heavy`), and on a larger
machine when it is beyond this one ("pending: larger machine",
`validation/investigations/difftest/heavy_pending.py`, with the command line that runs it there).
The tests: `validation/tests/test_difftest.py::test_cases_are_realistic_and_an_extreme_share_is_labelled`, `::test_a_nights_extreme_share`
and `::test_the_sizing_laws_and_a_case_predicted_over_the_limit`.

| Tool | Parity runner | Implementations | Drawn |
|---|---|---|---|
| `nifti-io` | `parity.nifti_io` | larmorx vs nibabel | every NIfTI form, type, scaling, geometry, extension, NIfTI-2, byte order |
| `itk-transforms` | `parity.itk_hdf5` (`read`) | larmorx vs ITK, h5py, nitransforms | transform lists in text, MATLAB and HDF5 files (every linear type, 2D, float, composites, displacement fields) |
| `ants-apply-transforms` | `parity.ants_apply_transforms` | port | images, reference grids, chains of linear transforms and fields, inversions, every interpolator, `--float`, `-u`, `-f`, `-e 3` |
| `ants-image-math` | `parity.ants_programs` | port | every operation larmorx ports with its operand forms, dimensions 2 to 4 |
| `ants-threshold-image`, `-multiply-images`, `-smooth-image`, `-resample-image`, `-resample-image-by-spacing` | `parity.ants_programs` | port | their argument forms |
| `ants-n4`, `ants-denoise` | `parity.ants_threaded` (no thread band) | port | masks, weights, shrink factors, convergence, B-spline meshes and orders, histograms, noise models, patches, searches |
| `ants-registration` | `parity.ants_registration` | port | one to three stages of every family with every image metric, sampling, levels, masks, initial transforms, global options (never a linear stage after a deformable one, ANTS-72's clock) |
| `ants-ai`, `ants-affine-initializer` | `parity.ants_ai` | port | metrics, transforms, principal axes, searches, grids, masks, the blob alignment, outputs |
| `ants-atropos` | `parity.ants_atropos` | port | initializations, likelihoods, posteriors, MRF, ICM, outliers, partial volumes (seed fixed) |
| `afni-tshift` | `parity.afni_tshift` | clean-room original, replica | series, slice timing in the header and as `-tpattern` (names, files, `@1D:`), every method and option |
| `afni-automask`, `afni-unifize` | `parity.afni_replica` | clean-room original, replica | every option of each |
| `afni-volreg` | `parity.afni_volreg` (on `parity.afni_replica`: text outputs, `-savedisp`'s datasets, AFNI's crash banner recognised; AFNI-99, and AFNI-97 after another start, allowed in one mode; the permanent cases in `validation/difftest/cases/afni-volreg/` (7)) | replica vs 3dvolreg | moving head phantoms (2 to 6 volumes, 12 to 40 voxels across, 3 to 24 slices; float32, int16, uint16, bytes; plumb or oblique; slice times) or blobs, noise, a constant; every option (the methods and `-final`, the clipping, the padding, the base, `-twopass` and its controls, the weights, the edging, the iteration controls, `-tshift`, `-float`, `-nomaxdisp`, every output); its trial `oracles/difftest/2026-11-06-volreg-replica` (seed `volreg-trial`, 30 minutes, 12 jobs at one thread, 1.5 GiB a case, AFNI 26.3.05 through the oracle cache: 39,751 cases, every one agreeing once AFNI-97 and the replica's fixes were in) and two 15-minute checks of the final build on the same seed (2026-11-07, `2026-11-07-volreg-final-check` and `-check2`, AFNI's runs from the cache: 22,539 cases without a difference, whose 660 AFNI-99 notices with nothing visible changed made the notice exact, permanent case `afni99-notice-unchanged`; then 20,824 cases, every one agreeing, no notice) |
| `mri-hmc` | `parity.mri_hmc` (a run recorded live) | clean-room original vs mcflirt | moved phantoms, mcflirt's options |
| `fsl-mcflirt` | `parity.fsl_mcflirt_replica` | replica vs mcflirt | the same |
| `fsl-bet` | `parity.fsl_bet` (`expect="random"`: a case where FSL crashes and `reproduce` fills is judged as the record's crash-filled cases) | replica vs bet2, bet, betsurf, fslroi, standard_space_roi | bet2's options, bet's variations (`-R`, `-F` on a series, `-Z` on a slab; `-S`, `-B`, `-A`, `-A2` with a T2 on the same grid since 2026-11-04, FSL's standard images from `$FSLDIR/data`) with them, betsurf with and without a T2 on a closed surface made by the descriptor; fslroi's three argument forms with regions outside the image, sizes of -1 and 0, int8 inputs (FSL-217); standard_space_roi's options with drawn masks, `-ssref` mostly, FLIRT options after them (since 2026-11-04); every stored type, FSL's output types |
| `fsl-flirt` | `parity.fsl_flirt_replica` (a whole `Run` as the case's payload: inputs as `@dt:` names, FSL's schedules as `@fslsch:`) | replica vs flirt, convert_xfm | registrations with every cost and search cost, degrees of freedom, bins, the search options, `-init`, weights, `-usesqform`, the resampling options; BBR with FSL's `bbr.sch`, a one-label segmentation, its types and slope; `-applyxfm` and `-applyisoxfm` on 3D and 4D inputs with every interpolation, `-paddingsize`, `-setbackground`, `-datatype`; `convert_xfm` `-inverse`, `-concat`, `-fixscaleskew`; every stored type, FSL's output types (not drawn: what the replica refuses as not yet replicated, and what makes FSL loop for ever or abort, FSL-21, FSL-66, FSL-71, FSL-72) |
| `fsl-flirt-programs` | `parity.fsl_flirt_replica` (the same payload; registered for part 2's short trials of the new paths) | replica vs flirt, avscale, img2imgcoord, std2imgcoord, img2stdcoord, rmsdiff, makerot | `-anglerep quaternion` registrations; avscale's matrices (`--allparams`, `--inverteddies`, a volume's centre of gravity); the coordinate programs' voxel and mm coordinates from files and standard input; rmsdiff with and without a mask; makerot's axes, centres and angles (since 2026-11-01) |
| `fsl-flirt-part3` | `parity.fsl_flirt_replica` (the same payload; registered for part 3's trial of the new paths) | replica vs flirt, midtrans, pointflirt, applyxfm4D, extracttxt | midtrans of 2 to 4 drawn transforms (`-o`, `-v`, `--debug`, `--separate`, `--template`); pointflirt of 1 to 20 points and their drawn affine images (`-o`, `-v`, `--vox`); applyxfm4D on 3D and 4D images of every stored type with every interpolation (`-3D`, `-singlematrix`); flirt schedules with `alignpaxes` or a drawn parameter-subset mask; extracttxt with drawn words, counts and relative starts, negative ones included (since 2026-11-01) |
| `fsl-fast` | `parity.fsl_fast_replica` (a whole `Run` as the case's payload: inputs as `@dt:` names; `-p` and multi-channel `-N` cases never cached, FSL's never-written voxels set to the defined values as in the suite) | replica vs fast | fMRIPrep's call; one to four channels of one brain-extracted phantom (T1-, T2- and PD-like contrasts, 2D slices, whole heads, crops of a real T1w), every option (short and long names), FSL's tissue priors with a drawn standard-to-input matrix (`-a`, `-P`), `-s`, every stored type, FSL's output types (since 2026-11-02) |
| `fsl-fast-original` | `parity.fsl_fast` (the replica's draws, `difftest/tools/fsl_fast_clean_room.py`; its `Run` payloads and treatment of FSL's never-written voxels; the permanent cases in `validation/difftest/cases/fsl-fast-original/`) | clean-room original vs fast | the same as `fsl-fast` (since 2026-11-03; its trial with `LARMORX_DIFFTEST_CACHE_MODE=use`) |
| `fsl-topup` | `parity.fsl_topup_replica` (`difftest_case`: a topup `Run`, or FSL's topup run of the case's own pair through the oracle cache and then an applytopup `Run` on its coefficients and movements; inputs as `@dt:` names) | replica vs topup and applytopup | EPI-like phantom heads distorted along their phase encodings by one off-resonance field (gen.py's `distortion`: the intensity times the displacement's Jacobian), small movements; y or x pairs, three or four volumes; topup's per-level options (one to three levels), its global options, `--datain` or `--acqp`, configuration files (the case's own, FSL's shipped ones), every output, `-v`, `--debug`, `--trace`; fMRIPrep's call (sdcflows' b02b0.cnf); applytopup's five methods, `--interp`, `--datatype`, short and long names; FSL's output types (not drawn: phase encodings along z, sizes the subsamplings do not divide, the record's refusals and failures, `--profile`, more than one thread: FSL-116; since 2026-11-03) |
| `fsl-maths` | `parity.fsl_maths_replica` (a `Run` of fslmaths' arguments; inputs as `@dt:` names) | replica vs fslmaths | six kinds of images (scan-like heads, series, masks, z and p maps, tensors) on grids of 6 to 32 voxels per axis; chains of one to four operations drawn for the current image from every family (arithmetic with numbers and images, thresholds, functions, kernels and filters, morphology, subsampling, edges, reductions along each dimension, statistical transforms, `-roi`, `-bptf`, TFCE, ROC, the tensor's decomposition), `-dt`, `-odt`, the output's name and `FSLOUTPUTTYPE` (not drawn: the record's refusals and crashes, `-rand`, `-randn` without `-seed`; since 2026-11-03) |
| `fsl-stats` | `parity.fsl_stats_replica` (a `Run` of fslstats' arguments, the `direct` kind) | replica vs fslstats | the same kinds of images and masks; one to five options in order, or fMRIPrep's (goodvoxels' `-M`, `-S`) and BET's (`-l <t> -C`) forms, with `-t`, `-K` and `-json` (since 2026-11-03) |
| `fsl-topup-original` | `parity.fsl_topup` (`difftest_case`; the replica's draws, `difftest/tools/fsl_topup_clean_room.py`, from the `fsl-topup` stream, so the replica trial's seed serves every FSL run from the oracle cache; a random case's band: FSL with its read-out times changed in their last float bit, through the cache; the permanent cases in `validation/difftest/cases/fsl-topup-original/` (7)) | clean-room original vs topup and applytopup | the same as `fsl-topup` (since 2026-11-03; its trial with `LARMORX_DIFFTEST_CACHE_MODE=use`: 14,400 cases in 11 minutes, 7,401 agree, the 6,999 others triaged by category in `triage.toml`) |
| `fsl-maths-original` | `parity.fsl_maths` (`difftest/tools/fsl_avwutils_clean_room.py`: the replica's draws from the `fsl-maths` stream, so the replica trial's seed serves its FSL runs from the oracle cache; the suite's `direct` payloads; the permanent cases in `validation/difftest/cases/fsl-maths-original/` (17)) | clean-room original vs fslmaths | the same as `fsl-maths` (since 2026-11-03; its trial with `LARMORX_DIFFTEST_CACHE_MODE=use`: 150,000 cases, 143,191 agree, 804 differ only by a named correction, the 6,005 others re-run with the final build and triaged by category in `triage.toml`) |
| `fsl-stats-original` | `parity.fsl_stats` (the same module, the `fsl-stats` stream; the permanent cases in `validation/difftest/cases/fsl-stats-original/` (4)) | clean-room original vs fslstats | the same as `fsl-stats` (since 2026-11-03; the same trial: 150,000 cases, 149,214 agree, 7 differ only by a named correction, the 779 others triaged in `triage.toml`) |
| `fsl-prelude` | `parity.fsl_prelude_replica` (a `Run` of prelude's arguments, the `direct` kind; inputs as `@dt:` names; a replica's refusal in `reproduce` where FSL's NaN sort would read memory it does not own, FSL-268 or FSL-269, named to the runner: *undefined*; the permanent cases in `validation/difftest/cases/fsl-prelude/`) | replica vs prelude | fMRIPrep's call (sdcflows' `--abs --mask --phase --unwrap`, the phase difference from 0 to 2 pi); a phase and a magnitude, or a complex64 image (big-endian ones included, FSL-264), over a head phantom with a random background: phases wrapped into [-pi, pi), [0, 2 pi) or not (FSL's range error), flat to many cycles with a bump, stored as floats, scaled int16 or uint16 and a scanner's unscaled values; every option (`-n`, `-t`, `-m`, `--labelslices`, `-s`, `-f`, `--removeramps`, `-v`, `--savemask`, `-l`, `-r`, the output's four names, short and long names, grouped flags), series with `--start` and `--end` (FSL-262, FSL-270), images of another size (FSL-271), NaN phases and magnitudes (FSL-268, FSL-269), one-slice and thin images, FSL's output types (not drawn: `-c` with other types, FSL-263 and FSL-265; images wider than 64 voxels; volume indices outside the series; since 2026-11-06; its trial `oracles/difftest/2026-11-06-prelude-replica`, seed `prelude-trial`, 30 minutes, 12 jobs at one thread, 1.5 GiB a case, FSL through the oracle cache: 50,711 cases, 50,702 bit-identical, the 9 others the descriptor's own draw, fixed and bit-identical drawn again; a two-minute check run before it found two imprecise D13 notices of the replica, fixed) |
| `resample-series` | `parity.resample_series` | port vs fMRIPrep's `ResampleSeries` | series, head motion, coregistration, targets, field maps, orders, modes |
| `sdcflows-fieldmap` | `parity.sdcflows_fieldmap` (one call per case through the investigation's comparators, larmorx in `reproduce`; the originals' step; the D13 fix pass, SCI-02's padding notice accepted without a change in `apply`'s; the permanent cases in `validation/difftest/cases/sdcflows-fieldmap/` (28)) | port vs sdcflows 2.17.1 (in-process) | `BSplineApprox` (field maps 3D or 4D of one volume, float32, float64 and scaled int16, masks, spacings, ridge alpha, recentring, extrapolation, `zooms_min`), `B0FieldTransform.fit` and `apply` (own, aligned and rotated targets; no, identity and rigid transforms; the approximation; every stored type, phase-encoding direction, readout time, the Jacobian, spline order, mode, `cval`, prefilter, negative values, output type), `TOPUPCoeffReorient`, the displacement fields, the phase preparation |
| `tedana-t2smap` | `parity.tedana_t2smap_replica` (`_main_case` on files the descriptor writes from the recipe: multi-echo series that share one S0 and T2* map; both environments, tedana's step, the D13 fix pass; inputs under TMPDIR, so no random run is cached; the permanent cases in `validation/difftest/cases/tedana-t2smap/` (18)) | replica vs tedana 26.0.3's t2smap | two to six echoes (s or ms; unsorted, mixed, one too few now and then), one file per echo or z-concatenated, 1 to 12 volumes on 6 to 24 voxels across and 1 to 10 slices, drawn geometries, float32/float64/int16 (scaled)/uint16/uint8, little- or big-endian, .nii.gz/.nii/pairs/NIfTI-2, ANALYZE 7.5 pairs with or without a `.mat` and MGH/MGZ (since 2026-11-12), a head phantom's S0 and per-voxel T2*, rising and dropout voxels, temporal noise (none: PAID), NaN/inf/0/negative/-0 samples; masks (ones, a thresholded head of four types and values, a box, 4D of one volume, empty, another grid, another shape) or none; every option, abbreviations and `=` forms, runs twice with and without `--overwrite`; its trial `oracles/difftest/2026-11-08-t2smap-replica` (seed `t2smap-trial`, 30 minutes, 12 jobs at one thread, 1.5 GiB a case: 3,886 cases, 59 differences and 11 notices, all fixed or registered, TED-16 to TED-18; every one agrees with the final build) and a 10-minute check of the final build (`oracles/difftest/2026-11-08-t2smap-replica-check`, seed `t2smap-check`: 1,268 cases, 1,267 agree, 1 notice: TED-15 in a run twice, whose fix pass now compares the first of the two runs, permanent case `ted15-first-of-two-runs`) |
| `tedana-t2smap-original` | `parity.tedana_t2smap_clean_room` (`difftest/tools/tedana_t2smap_clean_room.py`, the clean-room implementer's own descriptor; inputs under TMPDIR, so no random run is cached; the permanent cases are the crate's `tests/run.rs` and the suite's cases) | clean-room original vs tedana 26.0.3's t2smap (`reproduce`), its default vs the replica's default (`LARMORX_GPL_BIN`, a replica of the same tree) | two to six echoes (s or ms), 1 to 12 volumes on 6 to 20 voxels in-plane and 1 to 8 slices, plumb or oblique, float32/float64/int16 (scaled or not)/uint16/uint8 in either byte order, one file per echo (.nii.gz, .nii, pairs, NIfTI-2) or z-concatenated, ANALYZE 7.5 and MGH now and then; a head phantom's S0 and T2*, noise or none, dropout and rising voxels, NaN/±inf/0/−0/negative samples; masks (ones, the head, a box, 4D of one volume, empty, another grid) or none; every option of `specs/t2smap.md` §2.2; trial 1 `oracles/difftest/2026-11-11-t2smap-original` (seed `t2smap-original-trial`, 30 minutes, 4 jobs at one thread, 2 GiB a case: 1,761 cases, 362 differ, triaged: the harness's 237, the original's fixed, TED-31 and TED-46 registered), trial 2 on the same seed `oracles/difftest/2026-11-11-t2smap-original-2` (1,742 cases, 1,692 agree, 50 differ, every one agreeing on replay after the fixes), and a check of the final descriptor against the replica of the same branch (2026-11-12: 129 cases, 129 agree) |
| `dcm2niix` | `parity.dcm2niix` (`difftest/tools/dcm2niix.py`; the program runs beside larmorx on the same folder, no run is cached; the permanent cases in `validation/difftest/cases/dcm2niix/`, smoke tier) | replica vs dcm2niix v1.0.20241211, the command as it is installed: with `reproduce` the exit status, every line and every file; by default the same, or a defect named | a folder of small series made from a seed (`made_series.py`: every maker, order and contradiction; plain, with what scanners tell, or that with damaged bytes; since 2026-12-25 also PAR/REC and ECAT 7 files, `made_foreign.py`, and JPEG 2000 and JPEG-LS, `made_codecs.py`), and a call with random arguments, right and wrong ones, with a settings file or none, or a conversion with one to six options in both modes. About 20 cases a second on three jobs. The trial of 2026-12-24 (seed `20261224`, 30 minutes, 2 jobs): 14,860 cases, 14,857 agree, 3 mended after it; the trials before it found the rest of the 13 permanent cases. 2026-12-25 (seed `20261225`, 30 minutes, 2 jobs): 19,227 cases, 19,220 agree; in the 7 others the program's answer hangs on memory it never set (a PAR file's version from the file before it, DCM-113; the range of an image whose other frames are such memory, DCM-26), or on the sign of a NaN: the comparison was mended, larmorx not |
| `surface-register` | none: larmorx's own method, no original (`difftest/tools/surface_register.py` checks what must hold whatever is drawn) | larmorx alone (`own`) | *right*: a map of drawn hills seen through a drawn bend and turn, so the answer is known, on regular and irregular spheres of 1,000 to 16,000 vertices, with noise, folds that arrive, weights, a second map, both distortions and other prices: nothing turned over, the numbers reported against numpy's, nearer to the truth than the best turn, the same bits at another number of threads, the same place with another gain and offset, another order of the vertices, another position; *files*: GIFTI in each encoding and FreeSurfer's own, the command line against the function, damaged files; *mask*: a lesion's weight against numpy's own; *wrong*: thirty-eight mistakes, each refused in words or warned of. Trials of 2026-12-25: 12,059 cases, 44 findings, all triaged ([the record](surface-register.md)) |
| `freesurfer-talairach` | `parity.freesurfer_talairach` (`difftest/tools/freesurfer_talairach.py`, the clean-room implementers' own descriptor; inputs under TMPDIR, so no random run is cached; the permanent cases in `validation/difftest/cases/freesurfer-talairach/` (3), standard tier) | clean room vs FreeSurfer 8.2.0's `talairach_avi`: with `reproduce` the exit status, the output's text but for its numbers, the files left and the transform (the suite's limits for one run); by default the same transform, or FreeSurfer's on the same head stored as it can read it where a defect is corrected | one of the six recorded heads with its field of view cut by up to 24 voxels at each face, every second voxel along some axes, seven voxel orders, a turn below 45 degrees and a shift in the scanner's space, noise of whole units, five voxel types and four scales, one or two frames, `.mgz` or `.mgh`; both atlases, `--log`, the transform's folder (the current one, a blank in its name), the options' order; failing calls (a missing, unreadable or empty input, a missing option or value, an unknown option or atlas). FreeSurfer needs about 18 s a run. Two tries of 16 and 75 cases (2026-12-22) found FS-1737 to FS-1739 and four mistakes of the descriptor; the trial `oracles/difftest/2026-12-22-fs-talairach-cleanroom` (seed `fs-talairach-trial-3`, 30 minutes, 3 jobs at one thread, 2.5 GiB a case): 156 cases, 156 agree |
| `freesurfer-gwstats` | `parity.freesurfer_gwstats` (the same made heads) | clean room vs `mris_autodet_gwstats` | one surface of a small made head or two, volumes of bytes, short integers or real numbers, oblique grids, the seven limits given; with `reproduce` every line and the file FreeSurfer's |
| `freesurfer-curvature` | `parity.freesurfer_curvature` (the same made surfaces) | clean room vs `mris_curvature` | a folded, rough ball of 18 to 4,098 vertices, some on top of each other, 6 to 70 mm; the maps, the neighbourhoods by edges, by draws from far rings and by the distance on the sphere, the cuts, averages and normalizations; with `reproduce` every line and every byte of the files FreeSurfer's |
| `freesurfer-anatomical-stats` | `parity.freesurfer_anatomical_stats` (its made subjects) | clean room vs `mris_anatomical_stats` | a subject of 42 to 642 vertices a hemisphere, voxels of 0.8 to 1.3 mm, with or without the cache of the brain's volumes; the regions of an annotation, a label or all; both volumes, the table, the colours, the smoothing, a range, other surfaces; with `reproduce` every line and file FreeSurfer's but the times |
| `freesurfer-first-surface` | `parity.freesurfer_first_surface` (the same made volumes and surfaces) | clean rooms vs `mri_tessellate`, `mris_extract_main_component`, `mris_euler_number`, `mris_defects_pointset` | one of the four programs: a volume of up to 14 voxels a side with five labels, bytes, short integers or real numbers, voxels of 0.5 to 2 mm, sometimes without a place; a surface of random voxels (joined by faces, edges or corners alone), with places moved, faces left out, or as text with parts taken out; each program's options and output formats; with `reproduce` every line and every byte of the files FreeSurfer's but their dates |
| `freesurfer-fix-topology` | `parity.freesurfer_fix_topology` (the same made subjects) | clean room vs `mris_fix_topology` | a ball of 198 to 1,026 vertices, 5 to 10 mm, with up to three handles, up to 44 folds, sometimes a hole, a dented first surface; the three searches with their options, patches, weights, smoothing, the table of crossing edges, the soap bubble, divided edges, the saved files; with `reproduce` every line and every byte of the files FreeSurfer's but the surfaces' dates |
| `freesurfer-remove-intersection` | `parity.freesurfer_remove_intersection` (the same made surfaces) | clean room vs `mris_remove_intersection` | a surface of random voxels or a box bent into waves, its vertices shaken or moved until faces cut each other, sometimes with faces left out or as text; the plain call with and without the holes filled into every kind of file, a map after a move along the normals, the notches with a label, limits and a pial surface, the sharp folds with their three numbers; with `reproduce` every line and every byte of the files FreeSurfer's but the surfaces' dates |
| `freesurfer-topo-fixer` | `parity.freesurfer_topo_fixer` (the same made subjects) | clean room vs `mris_topo_fixer` | a ball of 258 to 1,158 vertices with one to four handles, rising out of it or sunk into it, its surface dented, some neighbours in each other's place on the sphere, its brain with noise; a seed and options drawn: how many loops are tried, how many from the shortest, the two weights, the matching and the smoothing, crossing faces allowed or not, one loop alone, the contrast, what is printed and written, one or three threads; with `reproduce` every line and every byte of the files FreeSurfer's but the minutes and the surfaces' dates |
| `freesurfer-remesh` | `parity.freesurfer_remesh` (its rough cubes) | clean room vs `mris_remesh` | the skin of a cube of 2 to 13 squares a side, longer one way than another, its vertices moved by up to half a square (in quarter steps, where equal lengths stay, in small ones, or not at all), closed or with one or three triangles missing; one of the four targets with a value, 0 to 7 rounds; with `reproduce` the status, both streams and the surface FreeSurfer's |
| `freesurfer-smooth` | `parity.freesurfer_smooth` (the same made surfaces) | clean room vs `mris_smooth` | a folded, rough ball of 18 to 4,098 vertices, some on top of each other, 6 to 70 mm; the averages, the maps and their names, the rescaling, the two ways for the vertices that bend most; with `reproduce` every line and every byte of the files FreeSurfer's but the surfaces' dates |
| `freesurfer-expand` | `parity.freesurfer_expand` (its made heads) | clean room vs `mris_expand` | a folded ball of 66 or 258 vertices with its outer surface, sphere and thickness, 6 to 70 mm, with and without a cap that has none; a share of the thickness, a map of shares or a distance in mm, inwards too; the averages, every weight, a label, several surfaces, the intensity a vertex stops at; with `reproduce` every line and every byte of the files FreeSurfer's but the surfaces' dates |
| `freesurfer-place` | `parity.freesurfer_place` (its lines on made heads, `parity.freesurfer_place_heads`) | clean room vs `mris_place_surface` | one of recon-all's three placements on a small made head: its size, voxels of 0.7 to 1.6 mm, an oblique grid, bytes, short integers or real numbers, folds, roughness, vertices on top of each other; weights, averages, smoothing, the farthest target, which vertices stay, the four files more, large triangles, points to pass through, a segmentation to lie around, a T2 or FLAIR volume and several at once, a subject's files with the statistics detected; with `reproduce` every line, coordinate and file FreeSurfer's |
| `workbench-<command>` (the thirteen commands of `wb_command`) | `difftest/tools/workbench.py` (`line_tool`, one line a command: `Command.draw` of the command's suite makes the files and gives the line, `parity.workbench.compare` runs both programs and judges; no random run is cached) | replica vs Connectome Workbench 2.2.1 | what the suite draws: surfaces of 6 to 1,500 vertices (balls with noise, with vertices brought together, open, at whole numbers), metrics, regions and volumes (types, byte orders, scales, oblique and sheared matrices, several maps), every option of the command, together |
| `freesurfer-mri-ca-normalize` | `parity.freesurfer_mri_ca_normalize` (`difftest/tools/freesurfer_canorm_clean_room.py`, the clean-room implementers' own descriptor; inputs under TMPDIR, so no random run is cached; the permanent cases in `validation/difftest/cases/freesurfer-mri-ca-normalize/` (4)) | clean room vs FreeSurfer 8.2.0's `mri_ca_normalize` | a head of 32 voxels a side on the open probe's small atlas (noise, brightness and its fall from side to side, darker parts, vessels, bytes, 16-bit and real numbers, an axis of odd extent now and then) and up to five of twenty options; first trials 2026-12-24 (seeds 20261224 and 20261225, 15 minutes: some 6,700 calls, 28 of which differed: four mistakes of larmorx, `triage.toml`; then seed 20261226, 7 minutes: 2,062 calls, none differs) |
| `freesurfer-mri-ca-register` | `parity.freesurfer_mri_ca_register` (`difftest/tools/freesurfer_careg_clean_room.py`, the clean-room implementers' own descriptor; inputs under TMPDIR, so no random run is cached; the permanent cases in `validation/difftest/cases/freesurfer-mri-ca-register/` (13)) | clean room vs FreeSurfer 8.2.0's `mri_ca_register` | a head of 64 voxels a side on the program's small atlas (noise, brightness and its fall from side to side, spots in the white matter, four types), now and then two images or a head with large ventricles, and up to seven of thirty-six options; steps of a fixed size are asked for node by node (0.001 voxel), searched ones by their lines' forms and a distance; six trials 2026-12-28 (about 3,000 calls in all; larmorx's mistakes corrected, the open points named: `triage.toml`; the last trial, after the corrections: 793 of 800 calls agree, 4 meet FreeSurfer's memory, 3 differed) |
| `freesurfer-mri-nu-correct` | `parity.freesurfer_nu_correct` (`difftest/tools/freesurfer_nu_correct_clean_room.py`, the clean-room implementers' own descriptor; inputs under TMPDIR, so no random run is cached) | clean room vs FreeSurfer 8.2.0's `mri_nu_correct.mni` with `--ants-n4` | a head of three tissues with a slow variation of intensity: 9 to 33 voxels a side of 4 to 9 mm, four voxel types and ranges, noise, empty slices, now and then a value that is no number; a mask or none and up to twelve options, four output formats, one case in sixteen conformed to 256³ voxels; with `reproduce` every line, the script's log and every byte of the files FreeSurfer's; first trial 2026-12-27 (seed 20261227, 12 minutes: 2,564 calls, none differs) |
| `freesurfer-mris-ca-label-clean-room` | `parity.freesurfer_mris_ca_label` (`difftest/tools/freesurfer_cortex_clean_room.py`, the clean-room implementers' own descriptor; inputs under TMPDIR, so no random run is cached; the replica's is `freesurfer-mris-ca-label`): the open probe's small subject with its vertices moved, a surface atlas drawn for it, up to eleven options |
| `workbench-<command>-clean-room` (the same thirteen) | `difftest/tools/workbench_clean_room.py` (the clean room's implementers' own; the same lines, judged by value; `LARMORX_BIN` names the program) | clean room vs Connectome Workbench 2.2.1 | the same |
| `freesurfer-<program>` (a FreeSurfer program with a black-box probe; `difftest --list` names them) | `difftest/probes.py` (`probe_tool`; the probe's own driver, `freesurfer/blackbox.py`, runs and compares; each descriptor one line in `difftest/tools/freesurfer_probes.py`) | replica vs FreeSurfer 8.2.0's official program | what the program's probe draws (`validation/investigations/freesurfer-<program>-probe/compare.py`, `drawn`): see "FreeSurfer's programs" below |
| `ndimage-skimage` | `parity.fieldmaps_b_random` (through `parity.sdcflows_scripts`' suite of that name: one call per case, the arrays built from the recipe with `check_ndimage`'s generator, every output and the array arguments afterwards bit for bit, larmorx in `reproduce`; the D13 fix pass; the Gaussian kernels and `random_walker` in float64 only where numpy's float64 `exp` is the C library's: `NPY_DISABLE_CPU_FEATURES`) | port vs SciPy, scikit-image and numpy (in-process) | the Gaussian filters (sigmas, orders, modes per axis, `truncate`, `radius`, `axes`, output types, complex inputs), `correlate1d`, the minimum, maximum, rank, median and percentile filters (`size` or footprints, origins, `axes`, output types; SCI-09), grey morphology (sizes, footprints, non-flat structures), binary morphology (structures, iterations, masks of every type: SCI-10, SCI-31; border values, origins (none for a dilation's propagation strategy: SCI-32), both strategies, output types: SCI-25), `label` (structures, output types and arrays: SCI-27, SCI-29), `sum_labels`, `sum`, `center_of_mass` (index forms: SCI-30), `watershed_ift` (marker types: SCI-13 to SCI-15), `ball`, `threshold_otsu`, `random_walker` (labels, modes, spacings: SKI-01, SKI-03, SKI-04), `match_histograms` (SKI-02), numpy's `percentile`, `median`, `clip` and float32 `exp`, SciPy's `inv` of 4 x 4 matrices (SCI-18) |
| `niworkflows-helpers` | `parity.fieldmaps_b_random` (the suite `niworkflows-helpers`: the written files by name and decompressed bytes, the outputs, nipype's command lines and listed outputs) | port vs niworkflows 1.15 and nipype 1.12 (in-process) | `IntensityClip` (PIPE-33), `RobustAverage` without head-motion correction (`t_mask`, `two_pass`, `num_threads`; PIPE-34), `MergeSeries` (`allow_4D`, `affine_tolerance`), `IntraModalMerge` without head-motion correction (`to_ras`, `zero_based_avg`, `grand_mean_scaling`: PIPE-18; a mask: PIPE-40), `RegridToZooms` (zooms, orders, `clip`, `smooth`), nipype's command lines and outputs of `N4BiasFieldCorrection`, `DenoiseImage` (PIPE-38), `ImageMath`, `antsApplyTransforms`, `bet`, `fslmaths`, `3dAutomask`, `3dvolreg` |
| `sdcflows-estimation` | `parity.fieldmaps_b_random` (the suite `sdcflows-estimation`; the estimators through `check_estimators`' serializer, `relay11/estimators_dump.py`; SDC-45's notice accepted without a change; a 900 s time limit: a random walker that does not converge takes minutes) | port vs sdcflows 2.17.1 and pybids 0.22 (in-process) | `get_trt` and `GetReadoutTime` on drawn metadata (every readout form, strings, zeros, negatives, invalid directions: PIPE-39's order taken as declared), `SelectPEVolumes`, `SortPEBlips`, `UniformGrid` (3-D and 4-D, other grids), `ReorientImageAndMetadata` (SDC-12), `brain_masker` (paddings: SDC-37, SDC-38, SDC-46), `epi_mask` (SDC-28), `match_histogram` (masks, types: SDC-27, SKI-02), the estimators of drawn BIDS trees (participants, sessions, echoes, single-band references, every field-map kind, `IntendedFor`, `B0FieldIdentifier`/`B0FieldSource`, the tree below a folder named like pybids' entities: SDC-45, PIPE-37), pybids' index and sdcflows' search |
| `confounds-linalg` | `parity.confounds_random` (through `parity.confounds_scripts`' suite of that name: one call per case, the original in-process, larmorx with its release arguments, every output bit for bit, a NaN's payload apart) | port vs numpy, SciPy and nitime (in-process) | numpy's `svd`, `lstsq`, `pinv` and `@` (1 × 1 to 1,500 × 40 and 220 × 220; uniform, integer, low-rank, repeated-column, zero-row, tiny-pivot and scaled values, a NaN now and then, never an infinity: NP-10; C and Fortran layouts), SciPy's `svd(lapack_driver="gesvd")`, nipype's `fallback_svd` and `_full_rank` (`cmax`), numpy's `sum`/`mean`/`var`/`std` (axes, `ddof`), `percentile` (`lower`, `higher`) and `median`, SciPy's single-precision `fftpack.fft`/`ifft` (power-of-two lengths, `n`), nitime's `crosscov` (`all_lags`) and `AR_est_YW` |
| `confounds-nipype` | `parity.confounds_random` (the suite `confounds-nipype`; CompCor's result basis compared in the fix pass only) | port vs nipype 1.12.0 (in-process) | `compute_dvars` and `ComputeDVARS` (masks of every type, `remove_zerovariance`, `variance_tol`, `intensity_normalization`, every `save_*`), `CompCor`, `ACompCor` and `TCompCor` (mask files and their merging, `mask_index`, names, components or variance, the pre-filters and degrees, cut-offs, repetition times from the header or given, saved filters and metadata, skipped volumes up to none left, failure modes, prefixes, `percentile_threshold`, one refused input now and then), `regress_poly` and `cosine_filter` on arrays (types, layouts), `TSNR` (one file or several, `regress_poly`), `NonSteadyStateDetector` (bright first volumes), `FramewiseDisplacement` (`FSL`, `AFNI`, `SPM`, `FSFAST`; radius, `normalize`, four text formats) and `normalize_mc_params` |
| `confounds-fmriprep` | `parity.confounds_random` (the suite `confounds-fmriprep`; ExpandModel's tables by name, PIPE-43; FSLMotionParams' `rot_*` cells glibc's `atan2`/`hypot` change compared with `check_motion`'s model, D4; powers above 2 compared only where numpy's `pow` is the C library's) | port vs fMRIPrep 25.2.7's and 25.2.6's interfaces (from the tags), niworkflows and pandas (in-process) | pandas' `read_csv` of number texts in every format the chain writes (PD-01), `to_csv`, `to_json`'s numbers (PD-02); fMRIPrep's `FramewiseDisplacement`, `FilterDropped`, `RenameACompCor` and `GatherConfounds`, niworkflows' `AddTSVHeader` and `TSV2JSON`; `ExpandModel` with fMRIPrep's formula and others, `SpikeRegressors` (thresholds, lags, `minimum_contiguous`, both outputs), `NormalizeMotionParams`; `FSLMotionParams` and `FSLRMSDeviation` on drawn head-motion transforms (float and double, three number texts, gimbal lock) and references of every type; `aCompCorMasks`, `_binary_union`, `SignalExtraction` (maps, a label image, a 4-D file; class names), `BinaryDilation`, `BinarySubtraction`; its trial `oracles/difftest/2026-11-12-confounds-trial` (seed `confounds-trial`, 30 minutes, 5 jobs on 8 CPUs, 3 GiB a case, the three tools: 334,124 cases, 332,076 agree, 528 notices, 28 differ, 1,492 skipped; the larmorx mistakes fixed with nine permanent cases in `validation/difftest/cases/confounds-*/`; the tenth, finding 54131 (a cosine basis wider than the series: `DBDSQR`'s tolerance constant, 2^6.625 correctly rounded), fixed by relay 3a-iv; `triage.toml`); two checks of the final build: `oracles/difftest/2026-11-12-confounds-check` (seed `confounds-check`, 10 minutes: 140,003 cases, every one agrees, 645 skipped) and `-check-noavx512` (5 minutes of `confounds-fmriprep` with numpy's AVX-512 kernels off, powers above 2 compared: 40,567 cases, every one agrees) |

**Verdicts** (`difftest/core.py`): *agree* (the parity runner passed, or both programs rejected the
input alike; for a replica or port every reported bit-identity check is identical); *explained*
(the values differ from the original as built only through glibc's maths: identical with
CORE-MATH preloaded, by the suite's own second run or by a re-run of the case with the preload);
*notice* (the only failed check is the fix pass naming a correction that changed nothing this
input shows: D13 notices are meant to fire exactly where the result changes, so these are kept
and counted per defect, not shrunk); *undefined* (the original's result depends on memory it
never wrote or on its clock, and larmorx names the defect while reproducing it, refuses with
the defect's ID, or the descriptor knows the drawn case meets it, `extra["undefined"]`: e.g.
ANTS-82's clock-seeded sampling of the velocity-field stages; not comparable, never cached);
*differ* (a finding); *memory* (a run exceeded the case's memory limit: queued as a heavy case,
below); *timeout*, *crash* (unclear, for the orchestrator). Replicas and ports must
be bit-identical (compared in `reproduce` mode; the fix pass checks that a D13 notice is named
exactly where the default changes the result); clean-room originals are held to their records'
thresholds.

**Crashes:** a case that kills its worker (larmorx aborting, a Rust allocation failure) is run
again in a child process of its own, and shrunk there, each candidate in a child.

## FreeSurfer's programs

A FreeSurfer program's **black-box probe** (`validation/investigations/freesurfer-<program>-probe/compare.py`)
already makes the inputs, draws calls at random, masks what changes from run to run and knows what the
official program must never be given. `larmorx_validation.difftest.probes` turns such a probe into a tool of
random testing, so a program needs a few lines:

1. **A `drawn` function in the probe** (`Probe(..., drawn=drawn)`): from a numpy generator alone, the words of one
   call, or a whole `Case` (with `prepare`, which changes the copy of the inputs for this call: a file
   drawn with it, `freesurfer-classic-small-probe`; a subject drawn with it, `freesurfer-mris-volmask-probe`).
   The same generator must give the same call on any machine and without FreeSurfer, because the tests draw
   every tool's calls in CI: what needs the workspace goes into `prepare` or the inputs. Draw calls people
   make, options together, few that fail. A probe with a driver of its own adds a `PROBE` beside it
   (`freesurfer-mri-watershed-probe`: `make_inputs`, `mask` and `drawn`, twelve lines).
2. **A line in `difftest/tools/freesurfer_probes.py`**: `MRIS_EXPAND = probe_tool("mris_expand",
   "freesurfer-mris-expand-probe", timeout=1200)`. A clean room's implementers write the same line in a module of
   their own, with `implementation="clean-room"` and `command=` (the candidate's command line for a mode).
3. **A line in `difftest/tools/__init__.py`**: `"freesurfer-mris-expand": ("freesurfer_probes", "MRIS_EXPAND")`.
4. **What FreeSurfer's memory held**: a defect whose original output is memory's (class a) is a line of
   `runner.UNDEFINED_DEFECTS`, so its cases are *undefined*, not differences.

Then a short trial, boxed, with the build to test:

```bash
LARMORX_FREESURFER_BIN=<larmorx-freesurfer> scripts/orchestration/boxed.sh 8 python -m larmorx_validation difftest \
    --tools freesurfer-mris-expand --budget 0.5 --jobs 2 --seed 20261223 --out <workspace>/oracles/difftest/<date>-<topic>
```

How a case is judged: FreeSurfer's program, then the candidate with each mode, each on its own copy of the
inputs. With `reproduce` nothing may differ (*agree*; a call both refuse with the same words agrees too). By default a
difference with a notice is a correction (*agree*, with the defects in its reason), a difference without one is a
finding (`fix, without a notice: stdout`), a notice where nothing differs is *notice*. The failed checks name what
differs (`reproduce: file lh.out`), so the report groups like differences. Shrinking takes away one option at a time,
with fewer and fewer of the words after it. A finding is triaged as any other (below); a mistake of larmorx's is
also added to the probe's own list of cases, which the program's record runs, and kept as a permanent case, which the
suite `freesurfer-probes` runs.

The first trials (2026-12-23, seeds 20261223 and 20261224, one or two cases at a time, an hour and a quarter in all): 18,225 calls of ten programs. No
difference: 17,114 agree, 632 name a correction that changed nothing on that call (*notice*), 479 are undefined (FS-1676: the message of
`mri_matrix_multiply` about a matrix that cannot be inverted prints what memory held).

| Program | Calls | agree | notice | undefined |
|---|---|---|---|---|
| `talairach_afd` | 4,673 | 4,673 | | |
| `mri_matrix_multiply` | 5,131 | 4,260 | 392 | 479 |
| `extract_talairach_avi_QA.awk` | 2,889 | 2,889 | | |
| `mri_surf2surf` | 3,021 | 3,021 | | |
| `mris_ca_label` | 1,008 | 876 | 132 | |
| `mri_segreg` | 494 | 489 | 5 | |
| `mris_volmask` | 481 | 481 | | |
| `bbregister` | 404 | 313 | 91 | |
| `mris_expand` | 64 | 52 | 12 | |
| `mri_watershed` (`reproduce` only) | 60 | 60 | | |

`mri_fwhm` since 2026-12-24 (seed 20261224, 18 minutes, two cases at a time): 17,547 calls, 15,187 agree, 2,357 name a correction that changed
nothing, and three found one mistake of larmorx's (`--ar2` of one frame in a volume of one slice), corrected and kept as a permanent case.

## Workbench's commands

The suites of `wb_command` already draw lines with files made for them, so a command's descriptor is one line
(`METRIC_MASK = line_tool("metric-mask")`) and its recipe the drawn line and its seed. With `reproduce` nothing may
differ; by default a difference without a notice is a finding. Shrinking takes options away; the files stay the
seed's, so a permanent case holds as long as its command's `draw` function stays as it is. A clean room's descriptor
is `line_tool("metric-mask", implementation="clean-room")`: it is judged by value (`specs/wb-command.md` §10).

The first trials (2026-12-24, seeds 20261224 and 20261224b, two cases at a time, half an hour each): 74,783 calls. The
first one (41,688) found 14 differences of two kinds: the sign of a NaN that `-gaussian` gives a vertex without a
thickness (11 calls; the compiler's order of two factors), and, in 3, a triangle whose corners lie on one line and
that rounding gives an inside (WB-25): the replica's index left it out when it was far away, with `reproduce`, and did
not name it by default. All corrected (`validation/difftest/cases/workbench-*`, `triage.toml`); the second one
(33,095) has no difference. *Notice*: 12 calls where WB-11 changes weights but no digit of the file. *Undefined*: 3
(WB-15).

The clean room's first trial (2026-12-25, seed 20261225, two cases at a time, half an hour: 31,787 calls) found 27
differences, all but the last kind corrected: the qform of a grid whose axes lean, a damaged file that Workbench refuses
and one that it reads, the side of a voxel nearest to a vertex whose triangles have no area, the distance of a single good
neighbour with corrected areas, the last places of a sum over a voxel's points, and `-linear` where two ways along the
surface cost exactly the same. 174 calls named a defect that changed no number of the output (WB-40, WB-11): a defect is
now named only where an answer changes.
The second one (seed 20261225b, with the corrected program: 47,353 calls) found seven more, one or two of a kind: a vertex
exactly as far as the limit allows, the corner of a triangle that counts as a half-line, a warning of the splines in a
volume of one slice, a text that begins with `]]>`, a triangle so thin that its own distance is off, and one exact tie of
`-linear`. With the program as it stands two cases are left, one of each trial, both such ties: two ways along the surface
whose costs are the same number.

After WB-27 and WB-40 (2026-12-24, seed 20261224c, 12 minutes): 14,413 calls of `-create-signed-distance-volume`,
`-metric-dilate` and `-volume-to-surface-mapping`, none different.

**DICOM series** (`freesurfer-mri-convert-dicom`, `freesurfer-mri-info-dicom`; since 2026-12-24): each call makes its own small series, one in six with damaged bytes (`freesurfer-dicom-series-probe`).
The half-hour trial `oracles/difftest/2026-12-24-fs-dicom` (seed 20261226, two cases at a time): 21,595 calls, 17,724 agree, 3,494 name a correction that changed nothing, 348 are undefined (the original's memory or a crash), two ended
at their time limit (FreeSurfer hangs on an image it has freed, FS-2103) and 27 differ. With two shorter ones before it (5,539 calls) and three after its corrections (25,405 calls, 10 differences; the last, `2026-12-24-fs-dicom-e`, 6,867 calls, one difference) it found FS-2125 and FS-2126 (FreeSurfer's older loaders), five mistakes of larmorx's, corrected (the sign of a quaternion
that is no number, a line of FreeSurfer's older loaders, a b-value stored as text, the width of an infinite voxel size, a notice lost where a series gives no image), and six of the converter's port, all but one on damaged files, open for it (`validation/difftest/triage.toml`). Most of the
27 are the memory behind GE's protocol text, masked since.

## ImageMath on images of several sizes and thin images (2026-12-25)

A trial of 15,954 calls of ImageMath (seed 50505) had 189 differences and 213 notices of a correction that changed nothing. The harness
had lost the notices of every run whose standard error it streams (since 2026-11-11), and so took reads beyond an image's memory (ANTS-07) for
differences: mended. `validation/investigations/difftest/again.py` runs a finding's own call three times with ANTs, twice with its memory filled
beforehand: 113 answers were defined, and `reproduce` gives them now (images one voxel wide: ITK-95, ITK-170; a second image of another
size read inside its memory). Each notice now stands on a comparison of the two results. The same seed again: 19,060 calls of ImageMath and
9,749 of the image formats, no difference, no empty notice, 134 undefined (memory, named with the number of reads beyond it), 11 explained (the C
library's last digit). A new seed (60606): 37,747 and 18,962 calls, no difference, 48 empty notices of three kinds, mended after it.

## Memory and time limits; heavy cases

On 2026-10-25 one random N4BiasFieldCorrection case of the first night (a 4D image whose header
gives its voxels in metres, with a spline distance of 20 mm: ANTS-162) grew to 28 GB resident;
the machine swapped until the editor and every agent running in it went down. Since then
(`validation/src/larmorx_validation/difftest/limits.py`):

- **the night runs in a memory box**: `scripts/orchestration/difftest-nightly.sh` runs inside
  `scripts/orchestration/boxed.sh 8 ...` or boxes itself (a systemd user scope of 8 GiB,
  `LARMORX_DIFFTEST_BOX_GIB`, and no swap); `python -m larmorx_validation difftest` (a night,
  `--case`, `--replay`) re-runs itself in such a box when it runs in none (`--box-gib`);
- **each worker has a hard limit**: a cgroup v2 leaf of the box with `memory.max` of
  `--memory-gib` (3 GiB by default, `LARMORX_DIFFTEST_CASE_GIB` for the nightly script, many
  times what an input of at most 32^3 voxels needs; a worker's peak is about 0.3 to 1.5 GiB) and
  `memory.swap.max` 0. The worker enters its leaf before it runs anything, so every original
  program and larmorx run of its cases is held there;
- **a run over the limit is an outcome, not a crash of the harness**: the kernel stops the
  largest process of the leaf; the verdict is *memory*, "the original <program> exceeds 3 GiB"
  (a child process stopped, the worker alive: read from the leaf's `memory.events` and the
  exits the worker saw) or "larmorx exceeds 3 GiB" (the worker, which runs larmorx in-process,
  stopped: each implementation then runs again in a child process of its own, as a crash
  does; that process also compares the outputs, whose arrays count toward the limit, so a large
  output can stop it where larmorx itself fits); a fresh worker takes the leaf and the night goes on (the self-test tool
  `selftest-memory` and the test `test_a_case_over_the_memory_limit_is_recorded_and_the_night_goes_on`
  prove it on a real boxed night);
- **time**: each run has its alarm (the tool's timeout) and each case its deadline, past which
  its worker's process group is killed (*timeout*); then every other process of the worker's
  leaf is stopped as well (`Leaf.stop_others`, 2026-10-29: killing a program kills that process
  only, and a script's own children, FSL's `bet` running `bet2`, had lived on for hours);
- **address space** (2026-10-28): every original program runs under `RLIMIT_AS` = 64 GiB
  (`larmorx_validation.address_space`, `LARMORX_ADDRESS_SPACE_LIMIT`), inherited by what it
  starts, and larmorx's in-process runs of the ANTs image programs with the worker's soft limit
  lowered to it: an allocation beyond it is refused at once on every machine, whatever its RAM
  and swap (Linux refuses one only above about RAM plus swap: the old laptop refused the 96 to
  111 GiB the permanent cases `allocation-refused` and ImageMath's `MD -1` ask for, the new
  machine granted them, machine-move-proof.md). Random testing derives the limit from the
  case's own memory budget, keeping the measured margin of address space over resident memory
  (threads' and OpenMP's stacks): twice the budget, never below 64 GiB. A night (3 GiB a case)
  runs under 64 GiB, so a case asking for more address space is refused by both programs alike
  (*agree*, as the permanent cases record); `--heavy` runs under twice its box (memory and swap:
  144 GiB for 24 + 48 GiB, about 2.2 TiB for the largest pending prediction, 1140 GiB, on the
  1 TB server), so the limit never refuses what a heavy case's box allows and its cases run to
  their end. An explicit `LARMORX_ADDRESS_SPACE_LIMIT` is kept.

**Heavy cases are run, not avoided** (user, 2026-10-25). Every case with a *memory* verdict is
queued in the night's `heavy.jsonl`. `python -m larmorx_validation difftest --heavy
oracles/difftest/<date>` runs the queue later, one case at a time, each implementation in a
child process in a leaf of 24 GiB with 48 GiB of swap (`--heavy-hours`, 2 per run), only when the
machine is quiet (the user says when); the results, with each run's peak memory, go to
`heavy-results.jsonl`, and the report's "Heavy cases" section lists every queued case with its
result (or "waiting"). Each case runs with the recipe its night drew: a seed and case number
name a case only for the generator of the night's commit (`run.json`), and the generator
changes (the realistic share, 2026-10-25, draws every case of the first night's queue
differently), so the queue line keeps the recipe itself, and for a night queued before that the
night's finding of the case does (`runner.night_recipe`; a case with neither is skipped with
the reason). Before a queue is run, `validation/investigations/difftest/heavy_predict.py`
predicts each case's memory and time from the original's sizing law and the unit costs measured
on smaller variants of the same case (`n4_memory.py`, `scaled_memory.py`; 3dUnifize's ball of
neighbours from AFNI's own formula). A case predicted beyond the heavy box (24 GiB and 48 GiB of
swap) is not run: `heavy_predict.py --record-beyond` writes its result, *beyond this machine* or,
above 1 TiB, *beyond any machine*, with the prediction, and `--heavy` skips it. Where such a size
grows from a header's units (ANTS-162, AFNI-75), larmorx's default checks the memory before it
allocates and stops at once with the GiB needed and the likely cause (`LARMORX_MEMORY_LIMIT` sets
another limit than the machine's memory; `reproduce` attempts the computation); a permanent case
per kind (`--expect guard`) runs only that check.

## Shrinking

`difftest/shrink.py`, greedy and deterministic: from the case that differs, try each move in turn
and keep the first that still shows the difference (it differs, and one of the checks that failed
still fails), then start again, until no move keeps it or the time budget is spent. The moves, the
tool's own first: drop an optional option group (and the inputs only it named); halve the longest
axis, keep fewer volumes; a plumb orientation, unit spacing, the origin at 0, an sform equal to the
qform, codes 1, millimetres; float32, no scale factor, plain values, no slice timing; a simpler
content (a constant, a ramp, a blob). The finding keeps both recipes and the moves.

## Permanent cases

A difference worth keeping becomes `validation/difftest/cases/<tool>/<id>.json`
(`difftest --promote`): the shrunk recipe, where it was found, what was done (`fixed` in larmorx,
`register` with its defect ID and rule, `open` for a clean-room original's agent), its tier and
expectation. The tool's parity suite loads it as a regular case, `difftest/<id>`
(`difftest.permanent.cases`), in the tiers it names: its inputs are rebuilt from the recipe, the
original's runs replay from the oracle cache.

## Triage

Every difference is decided by the user's rule (2026-10-24): a clear larmorx mistake in a port
or replica is fixed at once (bit-identical again, with a unit test, a permanent case and the
gates); a clean-room original's difference is reported for its agent with the black-box
reproducer (an agent that has read the upstream source never edits a clean-room crate); a defect
of the original goes into the register, decided by rules A-D with the D13 switch where one is
required; anything else is listed for the orchestrator. What was done about each is written in
`validation/difftest/triage.toml` (tool, implementation, the failed checks, `status` fixed |
register | open | harness | explained (an expected difference, measured and explained: no mistake
and no defect) | unclear, the explanation, the permanent case or finding it links to);
the site's "Random testing" panels show it beside each night's differences.

The tools behind the findings are in `validation/investigations/difftest/` (its README): replaying
a finding by hand against ANTs, AFNI or mcflirt, bisecting a registration's options, probing an
original's behaviour on edge cases.

## The oracle cache

Random inputs must not make the cache grow without bound, and every finding must replay exactly
(`docs/validation/oracle-cache.md`):

- **random cases run the originals with the cache off** (`LARMORX_ORACLE_CACHE_MODE=off` in the
  workers): nothing is read or stored; random inputs are new keys every night, and storing them
  would only grow the cache;
- **a finding's shrunk reproducer is run once more with the cache on** (`use`): its original
  runs are stored (one entry per run, a few kilobytes of tiny inputs and outputs), so its replay
  and the permanent case built from it are served from the cache;
- so the cache grows only by the findings, a few per night at most; nothing is ever deleted.
- **a part's short trial** may run the originals through the cache in `use` mode instead
  (`LARMORX_DIFFTEST_CACHE_MODE=use`, `runner.explore_mode`; `off` stays the default for nights):
  its original runs are stored, so its replays, re-checks and permanent cases are served and no
  original result is computed twice (every FSL run of a part through the cache, the briefs since
  2026-11-02; FAST's clean-room trial of 2026-11-03 was the first: 9,005 cases, a few hundred MB;
  topup's replica trial of the same day the second: `oracles/difftest/2026-11-03-topup-replica`, seed
  `topup-trial`, 27 minutes, 12 jobs at one thread, 1.5 GiB per case: 14,460 cases, every one
  bit-identical, nothing to triage; fslmaths' and fslstats' replica trial of the same day the third:
  `oracles/difftest/2026-11-03-fsl-maths-replica`, seed `fsl-maths-trial`, 24 minutes, 13 jobs at
  one thread, 1.5 GiB per case: 183,983 cases, fslmaths 114,906 (one difference: GLIBC-07, the FFT's
  twiddle factors) and fslstats 69,077 (nine: the replica's, fixed), after a one-minute check run
  of 5,186 cases (three of the replica's, fixed); their clean-room originals' trial of the same
  day the fourth: `oracles/difftest/2026-11-03-fsl-maths-original`, seed `fsl-maths-trial` (the
  replica trial's cases drawn again, then more), 20 minutes, 13 jobs at one thread, 1.5 GiB per
  case: 300,000 cases; fslmaths 150,000 (143,191 agree, 804 a named correction only, 6,005
  differ) and fslstats 150,000 (149,214, 7 and 779); every finding re-run with the final build
  and put in one category (`validation/investigations/cleanroom-maths/trial_triage.json`): 5,168
  the original's mistakes, fixed with 21 permanent cases, and 58 chains those fixes reach, 170
  the suite's, 1,338 explained, 33
  expected (`-subsamp2offc`'s means), 7 FSL-75 (registered), 10 open (8 display ranges after
  `-range` in their last bits, 2 `-roc` curve numbers 2.4e-7 and 5e-7 from FSL's)).
- a run whose original varies on its own machine is never cached, whatever the case's texts say:
  the cache applies ANTs' program-level rules to every ITK run (`policy.ants_never`: the
  velocity-field stages' clock-seeded sampling, ANTS-82; a smaller second image read past its
  end, ANTS-07; a thin axis smoothed, ANTS-28). The trial runs of 2026-10-25 had stored 22 such
  runs (18 of them differed when the move's verify ran them again, machine-move-proof.md); they
  are never served again.
- the inputs' folder is `lx-difftest-inputs_<random>`: its prefix ends in `_`, so its random
  part never makes option-like text (`-h`) that a program reading its argument's text sees
  (bet2 with one argument; `policy.path_text`).

## Before the first night: three trial runs

Three short runs (half an hour each at two jobs, 2026-10-25, seeds `trial1` to `trial3`; 642,
1563 and 1678 cases) tested the harness and found, before the first night, what the
triage file lists as fixed: in the ports, ITK's sform/qform choice made in vnl's float SVD
(larmorx decided in double), allocations ITK refuses (larmorx aborted), singular directions ITK
refuses, composite transform names ITK cannot create, a float transform's point indexed in
float, vnl's SVD warning on a NaN Mattes histogram, ImageFileWriter's origin (the sign of a
zero) and its refusal of an empty image, Atropos' k-means on an empty mask, the CC metric's
Jacobian (ITK-35 thrown where ITK does not); in the GPL replicas, AFNI-03's notice in 3dAutomask
and 3dUnifize; and in the harness its own mistakes (an infinite value compared with itself, the
fix pass of options the program never reaches, ANTS-82's clock). Three defects of the originals
went into the register: ANTS-160, ANTS-161 and ITK-95.

## The first night

The first night began on the morning of 2026-10-25 and took the machine down after 670 cases:
by 08:35 one N4 case (ANTS-162) had grown to 28 GB (its results are kept in
`oracles/difftest/2026-10-25-oom/`). The
memory box and the per-case limits above were built that morning, and the night ran again at
11:03, boxed (6.2 h, 3 jobs at one thread, seed `20261025`, the same
seed, so its first cases are the crashed night's): 34 880 cases of 21 tools; 31790 agree, 3 explained, 1350 notice, 394 undefined, 1227 differ, 76 memory, 38 timeout; 58 groups of differences: 34 fixed in larmorx, 6 defects of the originals in the register, 17 open for the clean-room originals' agents, 1 the harness's own; 76 heavy cases queued
(`oracles/difftest/2026-10-25/report.md`). Its harness was commit `fa9dfcf`, its larmorx build and
replica programs those of `1d971f1` (the same Rust).

What it found, by kind (each difference's triage in `validation/difftest/triage.toml`):

- **larmorx mistakes, fixed the same day** (each with a unit test and, where the original's
  result is defined, a permanent case): ITK's shortest numbers at a tie (a float B-spline
  parameter written one digit off); four transform classes antsApplyTransforms could not apply
  (QuaternionRigid, ScaleVersor3D, ScaleSkewVersor3D, Scale); a float versor's cosine squared in
  double; the empty sample set's exception (line and class); antsAI's warnings in ITK's order;
  the median's zero of a box holding both zeros (libstdc++'s introselect); DenoiseImage's and
  N4's dimension without `-d` (ANTS-99) and the Rician bias's smoothing kernel (ANTS-14); the NIfTI
  writer's warning for direction cosines orthogonal in double but not in float; a field written
  under a linear stage's `.mat` name keeping its class; and in `reproduce`, ITK's aliased
  derivatives of sample points outside a shrunk region (ITK-97, displacement-field, SyN and
  B-spline SyN stages) and a later level's zero Mattes bin size (ITK-100). The 2D B-spline fit
  of N4 (three times ANTs' memory per control point and twelve times its time, found by a heavy
  case) now splits its work by lattice rows; ResampleImage's B-spline on a 2-voxel axis no
  longer panics (ITK-98).
- **defects of the originals, in the register by rules A-D:** ANTS-162 (rule C for the method,
  with a guard by default: lattices, paddings and grids sized from the physical extent), ANTS-163
  (a mask of another size read outside its buffer), ITK-97 (rule A), ITK-98, ITK-99, ITK-100
  (rule B), AFNI-75 (3dUnifize `-EPI`'s ball of neighbours on micrometre voxels: rule C with a
  guard by default, as ANTS-162); ANTS-161, ITK-95 and ITK-96 met again (their `reproduce`
  switches are follow-ups).
- **the replicas of other parts:** the mcflirt replica differed in 107 cases; its own part's
  fixes (an atanf constant, and FSL-08's notice of the `-meanvol` name) make every one of them
  bit-identical.
- **the clean-room originals, reported for their agents** (black-box reproducers): 3dTshift's
  header under AFNI-07's correction and `toffset`'s last bits; 3dAutomask's "[from ?]" and its
  fix pass's messages; 3dUnifize's header and AFNI-08 notice; the head-motion correction beyond
  its record's thresholds on small phantoms (782 cases), whose alignment is as good as
  mcflirt's (`hmc_residuals.py`: the corrected series' temporal deviation within 1 % of mcflirt's
  in 22 of 40 sampled cases, lower in 8, higher in 10).
- **heavy cases:** 76 cases exceeded the 3 GiB limit of a case. Their predictions
  (`heavy_predict.py`) put 11 beyond any machine (the N4 lattices of ANTS-162, the 3dUnifize
  balls of AFNI-75: never run; permanent cases expect the guards' errors). The heavy box ran 40
  on the evening of 2026-10-25 (batch 1, 2.67 h): 26 agree, 14 notices that changed no value, no
  difference. 25 wait for a larger machine, each with its prediction and command line: 13 N4
  cases too long here (51.5 h in all), 8 beyond the heavy box, and 4 of batch 1 to run again
  with the harness's fixes (two comparisons that held both outputs of billions of voxels, one
  that started before a fix of that comparison, one original past the suites' 30-minute run
  limit).
- **open:** ITK-01's notice in antsRegistration's field lookups (the default's exact floor
  changes a value in its last bit with no notice); one voxel of `resample_series` one float ulp
  from fMRIPrep's; the timeouts (38: afni-unifize 1, ants-ai 1, ants-n4 14, ants-registration 10, ants-resample-image 8, ants-resample-image-by-spacing 3, ants-smooth-image 1).
