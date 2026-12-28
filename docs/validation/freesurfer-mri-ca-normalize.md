# Validation: FreeSurfer's `mri_ca_normalize` (replica)

Status `experimental`. Generated 2026-12-27 on Linux x86_64 from commit `754498a462bc` with `validation/probes/fs-canorm/record.py` (queue item 3.3-14: the whole program, every option, with a voxel-to-voxel transform or a nonlinear morph).

- **Replica:** crates-freesurfer/larmorx-freesurfer-atlas (src/mri_ca_normalize/) on the atlas functions of larmorx-freesurfer-gca (normchan.rs and track C's samples, outliers, ranking, histogram scaling and FLASH mapping), the volume and filter functions of larmorx-freesurfer-volume and -filter, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_ca_normalize ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_ca_normalize) and recon-all's recorded calls on the FreeSurfer reference heads.

## recon-all's recorded steps

The replay tool (`larmorx_validation freesurfer-replay`): recon-all's `mri_ca_normalize` call (`-c ctrl_pts.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz`, both streams), replayed with the port at 4 threads; `norm.mgz`, `ctrl_pts.mgz` (their provenance aside) and the exit status compared:

- `reproduce`: 17 of 17 steps reproduced on 17 runs.
- `fix`: 1 of 17 steps reproduced on 17 runs (the other 16 differ where the defects the default corrects change them: FS-1461, GLIBC-07).

## The whole program against the official one

`validation/probes/fs-canorm/check.py`: the command line, then every option on the fs-emreg probe's 32^3 head (most on the masked head, as recon-all runs it) with its small atlas (and its FLASH and parameter atlases), a control-point file and a precomputed control-point volume, then seeded combinations of options; the official program at one thread through the oracle-output cache. Exit status, both streams and every file written (volumes decompressed, their command lines left out), case by case; counted apart: the cases whose result in FreeSurfer is undefined (`check.py`'s `SKIP`: memory contents, heap corruption; some of them identical anyway):

- the prelude and 20 seeded combinations, seed 1: 93 cases; `reproduce` 81 identical, 0 different, 12 undefined (3 of them identical anyway), 0 not ported; `fix` 73 different with a notice, 0 without.
- the prelude and 40 seeded combinations, seed 2: 113 cases; `reproduce` 90 identical, 0 different, 23 undefined (6 of them identical anyway), 0 not ported; `fix` 82 different with a notice, 0 without.

## A nonlinear morph

The open probe `validation/investigations/freesurfer-mri-ca-normalize-probe/compare.py --heads` (cases 1007 to 1015): recon-all's call with each classic head's `transforms/talairach.m3z` in place of the linear transform on the six reference heads, and on ds000005 `-n 2`, `-fsamples` and `-nsamples` (case 1016, `-debug_voxel`, was the same on 2026-12-15 and is not run again: no official program is started with an option of debugging any more); the official program through the oracle-output cache: 9 cases, `reproduce` 9 identical, 0 different; `fix` 1 identical, 8 different with a notice, 0 without.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-atlas/tests/mri_ca_normalize_golden.rs`: 7 cases on the probe's masked head (recon-all's call with `-c`, a float input with two regions, `-f`'s control points with `-fsamples`, `-aseg`, `-r`'s precomputed control points; then through a nonlinear morph of the atlas's nodes recon-all's call and the float input with `-fsamples`), on every platform and at 1 and 3 threads: `reproduce` `d14150f08e8af10a784c1e8ff7183f1e03f5566706ad2dd6f4a952a5c9fccb58` (the official program's value on the same inputs, `check.py --golden`), `fix` `34ff983d722e5d2a059fd531f227bea40aaac032a6c5d9ecdd6cb76d10efea11`.

## Memory

`tests/parity/test_memory_peak.py` (`MRI_CA_NORMALIZE_CASES`: recon-all's call on ds000005, and the same with its nonlinear morph, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- `recon-all` (reproduce): larmorx 588.0 MiB, FreeSurfer 688.2 MiB.
- `recon-all` (fix): larmorx 587.3 MiB, FreeSurfer 688.2 MiB.
- `morph` (reproduce): larmorx 1388.8 MiB, FreeSurfer 1417.1 MiB.
- `morph` (fix): larmorx 1388.3 MiB, FreeSurfer 1417.1 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py`: recon-all's call, FreeSurfer, the replica and the clean room, the same thread count for all. First estimates (loads of 28 to 40): FreeSurfer, the replica (commit 754498a46) and the clean room (commit ddca90a5c) in turns, five rounds each, beside other work.

- recon-all's call, ds000005-sub-01: 1 thread: FreeSurfer 52.38 s, larmorx 20.54 s, the clean room 5.09 s (5 runs each); 4 threads: FreeSurfer 42.99 s, larmorx 18.42 s, the clean room 1.88 s (5 runs each).

## Defects

FS-1461 to FS-1477 but FS-1464 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mri-ca-normalize.md`), with FS-286, FS-01, FS-615, FS-22, FS-52, FS-435, FS-1378, FS-1385, FS-1450 and GLIBC-07 from the library modules.
