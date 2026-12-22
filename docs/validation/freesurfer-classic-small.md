# Validation: the classic stream's small programs (FreeSurfer, replicas)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `f9c0b314bf6a` with `validation/probes/fs-classic-small/record.py`.

`talairach_afd` (queue item 3.6-11), `mri_matrix_multiply` (3.6-12), `fs_temp_dir` (3.6-13), `avi2talxfm` (3.6-20), `extract_talairach_avi_QA.awk` (3.6-21): crates-freesurfer/larmorx-freesurfer-classic, the larmorx-freesurfer program.

## Against FreeSurfer's programs

`validation/probes/fs-classic-small/check.py` (its README): the exit status, both streams and every file; the recorded heads' Talairach files and small files made by the probe. `fixed`: different, with a notice; `memory`: FreeSurfer's answer depends on memory it does not own (FS-1676).

| program | reproduce: same | memory | different | fix: same | fixed | memory | different |
|---|---|---|---|---|---|---|---|
| `talairach_afd` | 31 | 0 | 0 | 23 | 8 | 0 | 0 |
| `mri_matrix_multiply` | 24 | 2 | 0 | 19 | 5 | 2 | 0 |
| `fs_temp_dir` | 7 | 0 | 0 | 7 | 0 | 0 | 0 |
| `avi2talxfm` | 11 | 0 | 0 | 9 | 2 | 0 | 0 |
| `extract_talairach_avi_QA.awk` | 8 | 0 | 0 | 8 | 0 | 0 | 0 |

## recon-all's recorded steps

`talairach_afd` on the six reference heads (classic stream), both modes: 12 of 12 reproduced. `avi2talxfm` runs inside a recorded step of a program that is not in this package; on that step's inputs it gives the recorded `talairach.auto.xfm` byte for byte on the six heads.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-classic/tests/classic_small_golden.rs`: 14 cases on small files, on every platform: `reproduce` `779901b9c970030536b96a6fefdf0f965dfbb2616dbabd42e1d69dbca3262c4a` (FreeSurfer's programs on the same inputs), `fix` `b94928e745be39b86e5338f630931ae999a9a1bc31d3bcb42e36d78a068822fa`.

## Speed

`talairach_afd` on ds000005's transform, one thread (it has no more), medians of 9 runs: FreeSurfer 0.004 s, larmorx 0.003 s. The others read and write small text files.

## Defects

FS-1672 to FS-1680 (`docs/findings/upstream-defects.md`; `docs/findings/freesurfer-classic-small.md`).
