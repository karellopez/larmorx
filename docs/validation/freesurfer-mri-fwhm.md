# Validation: FreeSurfer's `mri_fwhm` (replica)

Status `experimental`. Generated 2026-12-24 on Linux x86_64 from commit `ff8c5da630f2` with `validation/probes/fs-blackbox-golden/record.py` (queue item bbregister's `--fwhm` (mri_fwhm, the whole program)).

- **Replica:** crates-freesurfer/larmorx-freesurfer-volumes (`src/mri_fwhm/`) on larmorx-freesurfer-filter's `spatial_ar`, `blur` and `gaussmat`; the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_fwhm ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_fwhm).

## The whole program against the official one

The open probe `validation/investigations/freesurfer-mri-fwhm-probe/compare.py` (its README): every option, message and failure on made series of 16 x 14 x 12 voxels and 12 frames, calls drawn at random, and three calls on a head's functional series (`--gdiag`, a diagnostic setting, is written from the source and not compared; three cases, whose results hold what the official program's memory held, by their exit status only with `reproduce`); the exit status, both streams and every file: `reproduce` 352 the same, 0 different; `fix` 300 the same, 52 different with a notice, 0 without one (COMPARE-PASS).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-volumes/tests/mri_fwhm_golden.rs`: twenty-two calls on series of 12 x 11 x 10 voxels and 10 frames, made with whole numbers, on every platform: `reproduce` `63f9a99df17e81809b470a63e2d8983ef2b025bbfdb097b5e7aa2fb8a20f7e45` (FreeSurfer's program on the same inputs: `golden.py`), `fix` `f387228f2ccf8887b02a1d089b35cccba178a04db9e8a411d5f677f4e6d093ce`.

## Memory

`tests/parity/test_memory_peak.py` (`FREESURFER_CORTEX_CASES`, ds000005 sub-01, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- `mri_fwhm` (reproduce): larmorx 87.8 MiB, FreeSurfer 86.5 MiB.
- `mri_fwhm` (fix): larmorx 88.0 MiB, FreeSurfer 86.5 MiB.
- `mri_fwhm-measured` (reproduce): larmorx 619.3 MiB, FreeSurfer 585.5 MiB.
- `mri_fwhm-measured` (fix): larmorx 620.6 MiB, FreeSurfer 585.5 MiB.

## Speed

Both programs alternating in one memory box at the same thread count, medians in seconds (FreeSurfer / larmorx, `reproduce`); the machine's load 42 to 48: a first estimate. FreeSurfer's Gaussian smoothing runs on `OMP_NUM_THREADS`; the rest of the program on one thread.

| call | 1 thread | 4 threads | 8 threads |
|---|---|---|---|
| bbregister's --fwhm | 2.16 / 0.88 | 1.15 / 0.7 | 0.99 / 0.81 |
| the smoothness in a mask | 0.68 / 0.57 | 0.59 / 0.45 | 0.63 / 0.56 |
| to 9 mm | 21.81 / 1.78 | 9.2 / 0.9 | 6.65 / 0.82 |
| a median filter | 0.1 / 0.04 | 0.09 / 0.02 | 0.08 / 0.02 |

larmorx's time as a part of FreeSurfer's, all calls together: 1 thread 0.13; 4 threads 0.19; 8 threads 0.26.

## Defects

FS-2074 to FS-2079 and FS-2230 to FS-2232 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mri-fwhm.md`).
