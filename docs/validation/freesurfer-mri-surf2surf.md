# Validation: FreeSurfer's `mri_surf2surf` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `177ec04e4e8e` with `validation/probes/fs-blackbox-golden/record.py` (queue item 3.5-23 (mri_surf2surf, the whole program)).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (`src/mri_surf2surf/`) on larmorx-freesurfer-surf's `resample` and `surfsmooth`; the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_surf2surf ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_surf2surf).

## The whole program against the official one

The open probe `validation/investigations/freesurfer-mri-surf2surf-probe/compare.py` (its README): every option, message and failure on three made subjects (2,562 and 642 vertices), calls drawn at random, and seven calls on a recorded head and fsaverage5: `bbregister`'s RMS check (fMRIPrep's only call), a thickness taken to fsaverage5 and back, smoothed, an area to an icosahedron, an annotation, a surface between the white and the pial (one case, which ends by what the official program's memory held, by its exit status only with `reproduce`); the exit status, both streams and every file: `reproduce` 396 the same, 0 different; `fix` 372 the same, 24 different with a notice, 0 without one (COMPARE-PASS).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mri_surf2surf_golden.rs`: nineteen calls on two subdivided octahedra of 402 and 258 vertices, made with exact coordinates, on every platform: `reproduce` `feeeca6a6623eabac19173d6020e9c4938fda50a0d47157fabfe8da974e39cbb` (FreeSurfer's program on the same inputs: `golden.py`), `fix` `40e51fd8df39f9b11bc31fcb609215b57f18e0db8dd7142c2920a3bf9bf5ee74`.

## Memory

`tests/parity/test_memory_peak.py` (`FREESURFER_CORTEX_CASES`, ds000005 sub-01, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- `mri_surf2surf` (reproduce): larmorx 287.8 MiB, FreeSurfer 480.4 MiB.
- `mri_surf2surf` (fix): larmorx 287.2 MiB, FreeSurfer 480.4 MiB.

## Speed

Both programs alternating in one memory box at the same thread count, medians in seconds (FreeSurfer / larmorx, `reproduce`); a first estimate, load average 56 to 64 from other work on the machine. FreeSurfer's program has no threads of its own (the library's metric properties run on `OMP_NUM_THREADS`).

| call | 1 thread | 4 threads | 8 threads |
|---|---|---|---|
| bbregister's RMS | 3.28 / 1.13 | 2.26 / 0.87 | 2.42 / 1.04 |
| thickness to ico 7 | 4.73 / 2.32 | 3.81 / 1.7 | 3.84 / 1.83 |
| thickness smoothed by 10 mm | 3.55 / 2.22 | 2.63 / 1.86 | 2.94 / 2.23 |
| annotation to fsaverage5 | 2.88 / 1.08 | 3.07 / 1.01 | 3.27 / 1.31 |

larmorx's time as a part of FreeSurfer's, all calls together: 1 thread 0.47; 4 threads 0.46; 8 threads 0.51.

## Defects

FS-1911 to FS-1924 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mri-surf2surf.md`).
