# Parity: FreeSurfer talairach_avi: the clean room

**All cases agree.** 43 cases on the `standard` tier: 25 pass, 10 rejected by both, 8 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer talairach_avi (the clean room, crates/larmorx-fs-classic)
- **Reference:** FreeSurfer 8.2.0's talairach_avi, on the same input (oracle cache)
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-22 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-talairach --tier standard`
- **Original programs:** 224 runs: 205 from the oracle cache, 19 run (7 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**The transform against FreeSurfer's on the same input**, the means over each head's seven runs (limits 0.2 mm, 0.5 mm and 0.5 %; FreeSurfer's own change when the input's voxels move by one unit: 0.007 to 0.012 mm on average):

| Head | Displacement in the brain: mean / 95th percentile (mm) | eTIV | Largest displacement (mm) |
|---|---|---|---|
| ds000005-sub-01 | 0.0085 / 0.0162 | 0.0041 % | 0.0401 |
| ds000228-sub-pixar008 | 0.0068 / 0.0131 | 0.0074 % | 0.0246 |
| ds002422-sub-02 | 0.0055 / 0.0092 | 0.0045 % | 0.0151 |
| ds004173-sub-603309 | 0.0059 / 0.0107 | 0.0032 % | 0.017 |
| ds005003-sub-RS001 | 0.0043 / 0.0081 | 0.0054 % | 0.0168 |
| ds005454-sub-16 | 0.0068 / 0.0132 | 0.0043 % | 0.02 |

**Time** (ds000005-sub-01, medians of five runs in turns with FreeSurfer's, other jobs on the machine): FreeSurfer's step takes 17.8 s by the clock, of which six seconds are waiting (its script sleeps one second before each of its six registration stages), and 11.7 s of processor time; it runs on one thread at any setting. The clean room takes 1.07 s by the clock and 1.04 s of processor time at one thread: 11 times less computing, which is the fair comparison; the waiting it leaves out is not a gain in speed. At 4 and 8 threads it takes 0.51 and 0.29 s by the clock.

## Thresholds

| Quantity | Requirement |
|---|---|
| displacement of the brain's voxels in MNI305 space, mean of a head's seven runs | ≤ 0.2 mm (mean), ≤ 0.5 mm (95th percentile): PLAN.md §11.3 |
| eTIV (recon-all's intracranial volume), the same mean | ≤ 0.5 % |
| each run | 95th percentile ≤ 1.0 mm, eTIV ≤ 1 %, not a mirror, talairach_afd's verdict the same |
| a header moved | the transform moved alike, ≤ 0.01 mm |
| exit status, messages, files, the log's lines recon-all reads | FreeSurfer's (numbers and dates aside) |
| threads | identical files at 1, 2, 3 and 8 threads |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| command | 26 | 12 | 9 | 5 | 0 |
| difftest | 3 | 0 | 0 | 3 | 0 |
| grid | 7 | 6 | 1 | 0 | 0 |
| head | 6 | 6 | 0 | 0 | 0 |
| threads | 1 | 1 | 0 | 0 | 0 |

## Expected divergences

| Case | Reason |
|---|---|
| `not_an_image` | FS-1731: the reason on standard output too |
| `zeros` | FS-1732: no intermediate files in the current folder |
| `ras_order` | FS-1730: the conformed order, not a mirrored transform |
| `small_32` | FS-1733, FS-1730: random bytes in RAS order; every transform is meaningless |
| `atlas_missing` | which file is missing, before FreeSurfer's line; FS-1732: no intermediate files in the current folder |
| `difftest/fs1737-int32` | FS-1737 corrected; FS-1732: no intermediate files in the current folder |
| `difftest/fs1738-current-folder` | FS-1738 corrected |
| `difftest/fs1739-blank` | FS-1739 corrected |

## Rejected by both

| Case | What it tests | Errors |
|---|---|---|
| `missing_input` | specs/freesurfer-talairach.md §2.2: missing_input | ERROR: input volume absent.mgz does not exist |
| `no_xfm` | specs/freesurfer-talairach.md §2.2: no_xfm | ERROR: must specify an output transform file |
| `no_input` | specs/freesurfer-talairach.md §2.2: no_input | ERROR: must specify an input volume |
| `unknown_option` | specs/freesurfer-talairach.md §2.2: unknown_option | ERROR: flag --frobnicate not recognized |
| `i_no_value` | specs/freesurfer-talairach.md §2.2: i_no_value | ERROR: flag --i requires one argument |
| `xfm_no_value` | specs/freesurfer-talairach.md §2.2: xfm_no_value | ERROR: flag --xfm requires one argument |
| `atlas_no_value` | specs/freesurfer-talairach.md §2.2: atlas_no_value | ERROR: flag --atlas requires one argument |
| `log_no_value` | specs/freesurfer-talairach.md §2.2: log_no_value | ERROR: flag --log requires one argument |
| `unknown_before_input` | specs/freesurfer-talairach.md §2.2: unknown_before_input | ERROR: flag --frobnicate not recognized |
| `atlas-32-8mm-standard-mask` | the same atlas, the standard mask | ERROR: mpr2mni305 failed, see fix/talairach_avi.log |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (acec702f888b) |
| larmorx-testdata | 52e371aab0ac |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |
| nibabel | 5.4.2 |

## Notes

The limits were decided before the clean room was written (`specs/freesurfer-talairach.md` §6; FreeSurfer's own spread: §6.2). The clean room was written from black-box runs and public documents only, so its transform is not FreeSurfer's bit for bit; there is no replica (Washington University's 4dfp tools, which FreeSurfer's program runs, forbid reproducing their source). The blurred image and the voxel map against FreeSurfer's: `validation/investigations/freesurfer-cleanroom-talairach/results/candidate.json`.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `head-ds000005-sub-01` | pass | 60/60 | recon-all's call on seven inputs, and on six moved headers |
| `head-ds000228-sub-pixar008` | pass | 60/60 | recon-all's call on seven inputs, and on six moved headers |
| `head-ds002422-sub-02` | pass | 60/60 | recon-all's call on seven inputs, and on six moved headers |
| `head-ds004173-sub-603309` | pass | 60/60 | recon-all's call on seven inputs, and on six moved headers |
| `head-ds005003-sub-RS001` | pass | 60/60 | recon-all's call on seven inputs, and on six moved headers |
| `head-ds005454-sub-16` | pass | 60/60 | recon-all's call on seven inputs, and on six moved headers |
| `missing_input` | both-error | 3/3 | specs/freesurfer-talairach.md §2.2: missing_input |
| `no_xfm` | both-error | 3/3 | specs/freesurfer-talairach.md §2.2: no_xfm |
| `no_input` | both-error | 3/3 | specs/freesurfer-talairach.md §2.2: no_input |
| `unknown_option` | both-error | 3/3 | specs/freesurfer-talairach.md §2.2: unknown_option |
| `version` | pass | 3/3 | specs/freesurfer-talairach.md §2.2: version |
| `not_an_image` | expected-divergence | 3/3 | specs/freesurfer-talairach.md §2.2: not_an_image |
| `log_option` | pass | 4/4 | specs/freesurfer-talairach.md §2.2: log_option |
| `atlas_711_2B` | pass | 4/4 | specs/freesurfer-talairach.md §2.2: atlas_711_2B |
| `xfm_elsewhere` | pass | 4/4 | specs/freesurfer-talairach.md §2.2: xfm_elsewhere |
| `zeros` | expected-divergence | 3/3 | specs/freesurfer-talairach.md §2.2: zeros |
| `float32` | pass | 4/4 | specs/freesurfer-talairach.md §2.2: float32 |
| `float32_scaled` | pass | 4/4 | specs/freesurfer-talairach.md §2.2: float32_scaled |
| `short` | pass | 4/4 | specs/freesurfer-talairach.md §2.2: short |
| `two_frames` | pass | 4/4 | specs/freesurfer-talairach.md §2.2: two_frames |
| `ras_order` | expected-divergence | 7/7 | specs/freesurfer-talairach.md §2.2: ras_order |
| `voxels_2mm` | pass | 4/4 | specs/freesurfer-talairach.md §2.2: voxels_2mm |
| `cropped_256x256x200` | pass | 4/4 | specs/freesurfer-talairach.md §2.2: cropped_256x256x200 |
| `shifted_30mm` | pass | 4/4 | specs/freesurfer-talairach.md §2.2: shifted_30mm |
| `rotated_15deg` | pass | 4/4 | specs/freesurfer-talairach.md §2.2: rotated_15deg |
| `small_32` | expected-divergence | 4/4 | specs/freesurfer-talairach.md §2.2: small_32 |
| `i_no_value` | both-error | 3/3 | specs/freesurfer-talairach.md §2.2: i_no_value |
| `xfm_no_value` | both-error | 3/3 | specs/freesurfer-talairach.md §2.2: xfm_no_value |
| `atlas_no_value` | both-error | 3/3 | specs/freesurfer-talairach.md §2.2: atlas_no_value |
| `log_no_value` | both-error | 3/3 | specs/freesurfer-talairach.md §2.2: log_no_value |
| `unknown_before_input` | both-error | 3/3 | specs/freesurfer-talairach.md §2.2: unknown_before_input |
| `atlas_missing` | expected-divergence | 3/3 | specs/freesurfer-talairach.md §2.2: atlas_missing |
| `crop-248x248x248` | pass | 3/3 | a head cropped to even sizes |
| `crop-247x248x248` | pass | 3/3 | odd along the first axis |
| `crop-248x247x248` | pass | 3/3 | odd along the second axis |
| `crop-248x248x247` | pass | 3/3 | odd along the third axis |
| `crop-247x247x247` | pass | 3/3 | odd along every axis |
| `atlas-32-8mm` | pass | 8/8 | an atlas of 32³ voxels of 8 mm, its mask alike |
| `atlas-32-8mm-standard-mask` | both-error | 4/4 | the same atlas, the standard mask |
| `threads` | pass | 5/5 | 1, 2, 3 and 8 threads |
| `difftest/fs1737-int32` | expected-divergence | 12/12 | a volume of 32-bit integers (FS-1737) |
| `difftest/fs1738-current-folder` | expected-divergence | 13/13 | the transform in the current folder (FS-1738) |
| `difftest/fs1739-blank` | expected-divergence | 12/12 | a blank in the transform's folder (FS-1739) |
