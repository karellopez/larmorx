# Validation: FreeSurfer's `mris_curvature_stats` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `30d0325dfbfb` with `validation/probes/fs-cortex/record.py` (queue item 3.5-18; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/mris_curvature_stats/: the program) on larmorx-freesurfer-surf (MRISread, the metric properties, the principal curvatures, the curvature files) and larmorx-freesurfer-io's labels, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_curvature_stats ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_curvature_stats) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded steps, replayed

Every recorded call of recon-all (`mris_curvature_stats -m --writeCurvatureFiles -G -o ../stats/<hemi>.curv.stats -F smoothwm <subject> <hemi> curv sulc`; six classic and six v8 runs and the six classic runs again at one thread; the classic and v8 runs recorded at 4 threads) replayed by the port in the subject folder as it was before the step (`larmorx_validation freesurfer-replay`), the files compared with the recorded ones:

- `reproduce`, the port at 1 thread: **36 reproduced** (skipped for disk space: 0).
- `fix`, the port at 1 thread: **0 reproduced**, 36 differing (skipped for disk space: 0).

The default's correctly rounded functions of the C library in the discrete curvatures (GLIBC-07) change the last digits: the size below.

## The recorded calls, official against the port

The recorded call on every recorded run (and the second fundamental form with histograms, the cortex's label with its shares and two filters on every third) on the files as the step read them, run by the official program (one thread, through the oracle-output cache) and the port in both modes: the exit status, both streams and the files compared, and the official files against the run's own:

- 72 calls on 18 runs (12 continuous, 12 filters, 12 label, 36 recorded): **72 of 72 the same** in the official program and `reproduce`; the default the same in 2, the same files with other messages in 14, its largest difference 1.57e+06 (values up to 4.46e+13; at most 4.2e-06 of a file's largest; the recorded calls);
- the official files equal the run's own for **36 of 36** recorded calls.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mris_curvature_stats_golden.rs`: 90 cases on a subject's folder with surfaces made with exact arithmetic (the boundary of a ball of unit voxels, a rounder copy), curvature files (eighths, one with a NaN, one with an infinity, one too short) and labels (a part, one vertex, none, a point without a vertex): every option, the histograms, the filters, the files written, the failures; on every platform: `reproduce` `de57060cbb923946791f7772bd879fa23d1a48d02f82b084a1ada183f6c13d29`; the official program's value on the same inputs (one thread): `de57060cbb923946791f7772bd879fa23d1a48d02f82b084a1ada183f6c13d29` (the same); case by case: 90 of 90 the same. The default (with the cases FreeSurfer cannot be compared on) `336f609e768f9512122579b015028de6bce573c2ba4aab3eb5c771ea76f1936f`.

## Linux-only cases

The official program against the port in both modes:

- log-not-opened: `reproduce` the same; the default differs.
- long-surface-name: `reproduce` the same; the default differs.
- long-subject: `reproduce` the same; the default differs.
- subject-of-a-buffer: `reproduce` the same; the default differs.
- a-thousand-files: `reproduce` the same; the default is the same.
- label-not-written: `reproduce` the same; the default differs.
- vertex-before-the-first: `reproduce` the same; the default differs.
- vertex-after-the-last: `reproduce` the same; the default differs.

## Memory

`tests/parity/test_memory_peak.py` (recon-all's call on ds000005 sub-01's and ds004173 sub-603309's classic left hemispheres, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mris_curvature_stats ds000005 (reproduce): 160.7 MiB, FreeSurfer 164.6 MiB.
- mris_curvature_stats ds000005 (fix): 160.6 MiB, FreeSurfer 164.6 MiB.
- mris_curvature_stats ds004173 (reproduce): 154.7 MiB, FreeSurfer 158.7 MiB.
- mris_curvature_stats ds004173 (fix): 154.3 MiB, FreeSurfer 158.7 MiB.

## Speed

The recorded call on some runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read and metric properties have OpenMP loops; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: other agents' relays and this relay's own probes and builds; machine load 55.44 to 60.83 (3 rounds, 17:25 to 17:31).

- 1 thread: 8 calls, 3 rounds; FreeSurfer 25.28 s, port **17.90 s** (each call 2.046 to 2.353 s against 2.642 to 4.081 s; the port faster in every call: yes; exit statuses 0: yes).
- 4 threads: 8 calls, 3 rounds; FreeSurfer 21.82 s, port **16.41 s** (each call 1.955 to 2.157 s against 2.618 to 2.796 s; the port faster in every call: yes; exit statuses 0: yes).
- 8 threads: 8 calls, 3 rounds; FreeSurfer 21.92 s, port **13.89 s** (each call 1.571 to 1.926 s against 2.343 to 3.473 s; the port faster in every call: yes; exit statuses 0: yes).
