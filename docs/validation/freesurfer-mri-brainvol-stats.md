# Validation: FreeSurfer's `mri_brainvol_stats` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `30d0325dfbfb` with `validation/probes/fs-cortex/record.py` (queue item 3.5-03; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/mri_brainvol_stats/: the program) on larmorx-freesurfer-surf (brainvol: ComputeBrainVolumeStats2; surfvol; MRISread) and larmorx-freesurfer-volume, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_brainvol_stats ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_brainvol_stats) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded steps, replayed

Every recorded call of recon-all (`mri_brainvol_stats --subject <subject>`; six classic and six v8 runs and the six classic runs again at one thread; the classic and v8 runs recorded at 4 threads) replayed by the port in the subject folder as it was before the step (`larmorx_validation freesurfer-replay`), the files compared with the recorded ones:

- `reproduce`, the port at 1 thread: **18 reproduced** (skipped for disk space: 0).
- `fix`, the port at 1 thread: **18 reproduced** (skipped for disk space: 0).

## The recorded calls, official against the port

The recorded call on every recorded run (and no other) on the files as the step read them, run by the official program (one thread, through the oracle-output cache) and the port in both modes: the exit status, both streams and the files compared, and the official files against the run's own:

- 18 calls on 18 runs (18 recorded): **18 of 18 the same** in the official program and `reproduce`; the default the same in 18;
- the official files equal the run's own for **18 of 18** recorded calls.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mri_brainvol_stats_golden.rs`: 20 cases on small subjects (the ball's surfaces, volumes of 16 by 12 by 10 voxels of 1 and of 1.5 mm^3 with every kind of label) and one without each file: the call, the parser's answers, the failures; on every platform: `reproduce` `dbf43ead18a336a3e425722f68dbc261c090944130d26da048272d98499dde35`; the official program's value on the same inputs (one thread): `dbf43ead18a336a3e425722f68dbc261c090944130d26da048272d98499dde35` (the same); case by case: 20 of 20 the same. The default (with the cases FreeSurfer cannot be compared on) `341473981796ed9eb5ae9df402ad12000af3df75d5f681d866016acc2651c162`.

## Linux-only cases

The official program against the port in both modes:

- a-subject-by-path: `reproduce` the same; the default is the same.

## Memory

`tests/parity/test_memory_peak.py` (recon-all's call on ds000005 sub-01's and ds004173 sub-603309's classic runs, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mri_brainvol_stats ds000005 (reproduce): 209.1 MiB, FreeSurfer 203.7 MiB.
- mri_brainvol_stats ds000005 (fix): 208.3 MiB, FreeSurfer 203.7 MiB.
- mri_brainvol_stats ds004173 (reproduce): 205.3 MiB, FreeSurfer 200.3 MiB.
- mri_brainvol_stats ds004173 (fix): 204.6 MiB, FreeSurfer 200.3 MiB.

## Speed

The recorded call on some runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose counting, surface read and metric properties have OpenMP loops; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: other agents' relays and this relay's own probes and builds; machine load 32.11 to 52.93 (3 rounds, 17:41 to 17:46).

- 1 thread: 4 calls, 3 rounds; FreeSurfer 20.70 s, port **17.26 s** (each call 4.052 to 4.544 s against 4.912 to 5.508 s; the port faster in every call: yes; exit statuses 0: yes).
- 4 threads: 4 calls, 3 rounds; FreeSurfer 14.78 s, port **14.01 s** (each call 3.267 to 3.686 s against 3.598 to 3.881 s; the port faster in every call: no; exit statuses 0: yes).
- 8 threads: 4 calls, 3 rounds; FreeSurfer 15.87 s, port **14.37 s** (each call 3.284 to 3.806 s against 3.720 to 4.171 s; the port faster in every call: yes; exit statuses 0: yes).
