# Validation: FreeSurfer's `AntsN4BiasFieldCorrectionFs` (replica)

Status `experimental`. Generated 2026-12-06 on Linux x86_64 from commit `ac1f354bebbc` with `validation/probes/fs-ants/record.py` (queue item 3.2-18: the whole program).

## Random cases against the official program

`validation/probes/fs-ants/prog.py`: small volumes of every type with random options; exit status, both streams and every file, byte for byte (`fix-libm`: the default's correctly rounded C library functions, GLIBC-07):

- seed 1: 219 cases; 103 identical, 114 fix-explained, 2 fix-libm; `fix`'s notices {'FS-01': 17, 'FS-841': 11, 'FS-1330': 95, 'FS-1328': 6, 'FS-1335': 32, 'ANTS-38': 6, 'FS-1329': 4}.
- seed 7: 146 cases; 70 identical, 74 fix-explained, 2 fix-libm; `fix`'s notices {'FS-1330': 57, 'FS-1335': 28, 'FS-01': 14, 'FS-841': 8, 'FS-1329': 7, 'ANTS-38': 2, 'FS-1328': 6}.

## The recorded heads

`validation/probes/fs-ants/real.py direct` (one thread both sides; three runs side by side, FreeSurfer's times from its fresh runs of the same calls the same day, the record's own being served by the oracle-output cache; the quiet timings are under the thread counts below):

- ds000005-sub-01, n4-uchar: `reproduce` identical in every byte; `fix` different in the last bits only (the correctly rounded C library functions, GLIBC-07) (named: FS-1335); 14.0 s against FreeSurfer's 109.8 s; peak 151.3 MiB against 506.8.
- ds000005-sub-01, n4-float: `reproduce` identical in every byte; `fix` different in the last bits only (the correctly rounded C library functions, GLIBC-07) (named: FS-1335); 14.6 s against FreeSurfer's 110.6 s; peak 151.9 MiB against 555.3.
- ds000228-sub-pixar008, n4-uchar: `reproduce` identical in every byte; `fix` different in the last bits only (the correctly rounded C library functions, GLIBC-07) (named: FS-1335); 13.5 s against FreeSurfer's 109.2 s; peak 160.8 MiB against 506.8.
- ds000228-sub-pixar008, n4-float: `reproduce` identical in every byte; `fix` different in the last bits only (the correctly rounded C library functions, GLIBC-07) (named: FS-1335); 14.0 s against FreeSurfer's 110.1 s; peak 152.7 MiB against 554.6.
- ds002422-sub-02, n4-uchar: `reproduce` identical in every byte; `fix` identical (named: FS-1335); 13.8 s against FreeSurfer's 109.5 s; peak 153.3 MiB against 507.4.
- ds002422-sub-02, n4-float: `reproduce` identical in every byte; `fix` identical (named: FS-1335); 14.6 s against FreeSurfer's 110.8 s; peak 152.6 MiB against 554.6.
- ds004173-sub-603309, n4-uchar: `reproduce` identical in every byte; `fix` identical (named: FS-1335); 13.8 s against FreeSurfer's 109.8 s; peak 151.7 MiB against 506.2.
- ds004173-sub-603309, n4-float: `reproduce` identical in every byte; `fix` identical (named: FS-1335); 14.5 s against FreeSurfer's 111.2 s; peak 158.1 MiB against 553.4.
- ds005003-sub-RS001, n4-uchar: `reproduce` identical in every byte; `fix` identical (named: FS-1335); 13.9 s against FreeSurfer's 109.8 s; peak 152.0 MiB against 505.8.
- ds005003-sub-RS001, n4-float: `reproduce` identical in every byte; `fix` identical (named: FS-1335); 14.8 s against FreeSurfer's 112.1 s; peak 157.7 MiB against 553.0.
- ds005454-sub-16, n4-uchar: `reproduce` identical in every byte; `fix` identical (named: FS-1335); 13.5 s against FreeSurfer's 110.6 s; peak 152.8 MiB against 492.9.
- ds005454-sub-16, n4-float: `reproduce` identical in every byte; `fix` identical (named: FS-1335); 14.1 s against FreeSurfer's 113.7 s; peak 153.3 MiB against 540.8.

## The recorded steps

`validation/probes/fs-ants/real.py replay` (the replay tool; FreeSurfer's `mri_nu_correct.mni` with the port standing in for `AntsN4BiasFieldCorrectionFs`):

- `reproduce`: 18 steps; 18 'reproduced; a log differs'.
- `fix`: 18 steps; 6 'differs', 12 'reproduced; a log differs'.

## Thread counts and speed

`validation/probes/fs-ants/threads.py` on ds000005-sub-01 (fresh runs, one at a time; the same thread count on both sides):

- official, 1 thread: 107.29 s, peak 542.2 MiB, output `d3023caa34d1eea7`.
- port, 1 thread: 14.16 s, peak 152.4 MiB, output `d3023caa34d1eea7`.
- official, 4 threads: 35.34 s, peak 538.3 MiB, output `2a1f59f81d8566cf`.
- official, 4 threads (again): 35.4 s, peak 539.1 MiB, output `2a1f59f81d8566cf`.
- port, 4 threads: 5.65 s, peak 158.0 MiB, output `d3023caa34d1eea7`.
- official, 8 threads: 23.29 s, peak 539.5 MiB, output `d3e946ba49521bab`.
- official, 8 threads (again): 23.29 s, peak 539.5 MiB, output `d3e946ba49521bab`.
- port, 8 threads: 4.16 s, peak 157.3 MiB, output `d3023caa34d1eea7`.
- n4-port-1-0.mgz against n4-official-1-0.mgz: 0 of 16777216 voxels differ, largest 0.
- n4-official-4-0.mgz against n4-official-1-0.mgz: 9729078 of 16777216 voxels differ, largest 0.00241089.
- n4-official-4-1.mgz against n4-official-1-0.mgz: 9729078 of 16777216 voxels differ, largest 0.00241089.
- n4-port-4-0.mgz against n4-official-1-0.mgz: 0 of 16777216 voxels differ, largest 0.
- n4-official-8-0.mgz against n4-official-1-0.mgz: 9729078 of 16777216 voxels differ, largest 0.00308228.
- n4-official-8-1.mgz against n4-official-1-0.mgz: 9729078 of 16777216 voxels differ, largest 0.00308228.
- n4-port-8-0.mgz against n4-official-1-0.mgz: 0 of 16777216 voxels differ, largest 0.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-volumes/tests/ants_golden.rs` (19 cases of both programs, 32^3 inputs made with integer arithmetic): `reproduce` `53a40358bf6527e90f40760bfb82f07958caceecd65658ab67c3a1a3f69d7439` (the official programs' value, `prog.py --golden`), `fix` `4b41a11b49a92c739707abefbffdb5d9621a06d060c2e36036f4d1fa3f186653`.

## Memory

`tests/parity/test_memory_peak.py` (one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- AntsN4BiasFieldCorrectionFs nu_correct (reproduce): larmorx 153.5 MiB, FreeSurfer 495.1
- AntsN4BiasFieldCorrectionFs nu_correct (fix): larmorx 154.1 MiB, FreeSurfer 495.1

## Defects

`docs/findings/freesurfer-ants-n4.md`, `freesurfer-ants-denoise.md`; the specs `specs/AntsN4BiasFieldCorrectionFs.md`.
