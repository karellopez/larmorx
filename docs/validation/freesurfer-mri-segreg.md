# Validation: FreeSurfer's `mri_segreg` (replica)

Status `experimental`. Generated 2026-12-25 on Linux x86_64 from commit `2320f68fb503` with `validation/probes/fs-blackbox-golden/record.py` (queue item 3.5-25 (mri_segreg, the whole program)).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (`src/mri_segreg/`) on larmorx-freesurfer-surf's `vol2surf` and larmorx-freesurfer-core's `numerics`; the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_segreg ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_segreg).

## The whole program against the official one

The open probe `validation/investigations/freesurfer-mri-segreg-probe/compare.py` (its README): every option, message and failure on a made subject (two bumpy balls of 2,562 vertices, functional volumes around them), calls drawn at random, and `bbregister`'s two calls on a recorded head with fMRIPrep's BOLD reference (fMRIPrep's only use; seven cases, whose text holds what the official program's memory held, by their exit status only with `reproduce`); `seeded.py`: the calls with random numbers, from the seed the official program took; the exit status, both streams and every file: `reproduce` 582 the same, 0 different; `fix` 342 the same, 240 different with a notice, 0 without one (COMPARE-PASS).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mri_segreg_golden.rs`: twenty calls on subdivided octahedra of 402 and 4,358 vertices in volumes of 32 x 18 x 18 voxels, made with exact numbers, and two with random numbers (the default's value only: FreeSurfer's seed is the clock's), on every platform: `reproduce` `8ee0e0305e9e8da43f663d32613cccdf017b63302e2934ae26d5a87f910e6858` (FreeSurfer's program on the same inputs: `golden.py`), `fix` `981bb85d60edb1a826adb9e2561d6367c8339d9c946785014aecb3ca6948607c`.

## Memory

`tests/parity/test_memory_peak.py` (`FREESURFER_CORTEX_CASES`, ds000005 sub-01, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- `mri_segreg` (reproduce): larmorx 143.3 MiB, FreeSurfer 617.2 MiB.
- `mri_segreg` (fix): larmorx 143.7 MiB, FreeSurfer 617.2 MiB.

## Speed

Both programs alternating in one memory box at the same thread count, medians in seconds (FreeSurfer / larmorx, `reproduce`); a first estimate (the program as of 2b79174b, the evaluation unchanged since), two rounds beside other jobs (load 33 to 75 on 32 threads; the quiet machine's figures come later). FreeSurfer's program runs on one thread.

| call | 1 thread | 4 threads | 8 threads |
|---|---|---|---|
| bbregister's pass 1 | 7.06 / 1.4 | 4.33 / 0.91 | 5.16 / 1.13 |
| bbregister's pass 2 | 29.21 / 7.84 | 30.66 / 11.41 | 22.23 / 3.75 |
| bbregister's pass 2, 9 parameters | 27.29 / 7.13 | 28.88 / 5.34 | 33.23 / 5.45 |

larmorx's time as a part of FreeSurfer's, all calls together: 1 thread 0.26; 4 threads 0.28; 8 threads 0.17.

## The registrations of real heads

fMRIPrep's call of `bbregister` (from `mri_coreg`'s LTA, 6 parameters) on a BOLD reference of each head: how far apart two registrations put the vertices of the white surfaces, mean / largest, in mm (`validation/probes/fs-segreg/heads.py`). The last two columns are FreeSurfer against itself, the farthest of three draws: one voxel in a thousand moved by a thousandth of the volume's mean; the first registration moved by 0.01 mm and 0.01 degrees.

| head | FreeSurfer's cost | `reproduce` | the default | FreeSurfer, voxels moved | FreeSurfer, start moved |
|---|---|---|---|---|---|
| ds000005-sub-01 | 0.5689 | the same | the same | 0.0524 / 0.1027 | 0.0648 / 0.0991 |
| ds000228-sub-pixar008 | 0.6020 | the same | the same | 0.0034 / 0.0071 | 0.0020 / 0.0035 |
| ds002422-sub-02 | 0.4082 | the same | the same | 0.0199 / 0.0395 | 0.0244 / 0.0535 |
| ds005003-sub-RS001 | 0.6893 | the same | the same | 0.0033 / 0.0052 | 0.0035 / 0.0064 |
| ds005454-sub-16 | 0.3655 | the same | the same | 0.0025 / 0.0037 | 0.0103 / 0.0243 |

## Defects

FS-1925 to FS-1939, FS-2024 and FS-2050 to FS-2053 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mri-segreg.md`).
