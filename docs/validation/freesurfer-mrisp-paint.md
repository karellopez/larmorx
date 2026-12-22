# Validation: FreeSurfer's `mrisp_paint` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `d91512eab29e` with `validation/probes/fs-cortex/record.py` (queue item 3.5-16; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/mrisp_paint/: the program) on larmorx-freesurfer-surf (mrisp: the map and its sampling; field_code; MRISread, the averages, the curvature writer) and larmorx-freesurfer-io's TIFF reader, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mrisp_paint ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mrisp_paint) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded steps, replayed

Every recorded call of recon-all (`mrisp_paint -a 5 <atlas>.tif#6 ../surf/<hemi>.sphere.reg ../surf/<hemi>.avg_curv`; six classic and six v8 runs and the six classic runs again at one thread; the classic and v8 runs recorded at 4 threads) replayed by the port in the subject folder as it was before the step (`larmorx_validation freesurfer-replay`), the files compared with the recorded ones:

- `reproduce`, the port at 1 thread: **36 reproduced** (skipped for disk space: 0).
- `fix`, the port at 1 thread: **0 reproduced**, 36 differing (skipped for disk space: 0).

The default's correctly rounded `atan2f` (FreeSurfer: glibc's, GLIBC-07) changes the last bits: the size below.

## The recorded calls, official against the port

The recorded call on every recorded run (and the frame normalized by the next one's variance, the root of a variance frame and `-variance` with the subject's sulcal depth on every third) on the files as the step read them, run by the official program (one thread, through the oracle-output cache) and the port in both modes: the exit status, both streams and the files compared, and the official files against the run's own:

- 72 calls on 18 runs (12 normalized, 36 recorded, 12 root, 12 variance): **72 of 72 the same** in the official program and `reproduce`; the default the same in 0, its largest difference 0.00016 (values up to 26.3);
- the official files equal the run's own for **36 of 36** recorded calls.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mrisp_paint_golden.rs`: 53 cases on surfaces made with exact arithmetic (a ball of unit voxels' boundary, a rounder copy, that copy 3 to the side, at one point, times 1e20) and 8 by 16 maps of seven frames (TIFF, MGH): every option, every form of the frame, the comparison with a subject's field, the failures; on every platform: `reproduce` `61cb58d1cfad2b4cc566a6e418a0fbce5d5d7e6e3c7d3f344797a36e01887179`; the official program's value on the same inputs (one thread): `61cb58d1cfad2b4cc566a6e418a0fbce5d5d7e6e3c7d3f344797a36e01887179` (the same); case by case: 53 of 53 the same. The default (with the cases FreeSurfer cannot be compared on) `6b6c8eddd79d821b388b0b15e776a75ac9ce2df45c640ac99ca818815eb16f54`.

## Linux-only cases

The official program against the port in both modes:

- missing-volume: `reproduce` the same; the default differs.
- missing-folder: `reproduce` the same; the default differs.
- missing-folder-surface: `reproduce` the same; the default differs.
- long-subjects-folder: `reproduce` the same; the default differs.
- long-name: `reproduce` the same; the default differs.

## Memory

`tests/parity/test_memory_peak.py` (recon-all's call on ds000005 sub-01's and ds004173 sub-603309's classic left hemispheres, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mrisp_paint ds000005 (reproduce): 147.3 MiB, FreeSurfer 142.5 MiB.
- mrisp_paint ds000005 (fix): 147.4 MiB, FreeSurfer 142.5 MiB.
- mrisp_paint ds004173 (reproduce): 142.3 MiB, FreeSurfer 137.5 MiB.
- mrisp_paint ds004173 (fix): 141.6 MiB, FreeSurfer 137.5 MiB.

## Speed

The recorded call on some runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read has OpenMP loops; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: eight other agents' relays (tracks A, C, D, G, the spec writer E, three clean rooms) and this relay's own probes and builds; machine load 25 to 26 (5 rounds, 12:41-12:44).

- 1 thread: 8 calls, 5 rounds; FreeSurfer 6.99 s, port **6.69 s** (each call 0.716 to 0.872 s against 0.741 to 0.951 s; the port faster in every call: no; exit statuses 0: yes).
- 4 threads: 8 calls, 5 rounds; FreeSurfer 5.95 s, port **5.70 s** (each call 0.657 to 0.749 s against 0.707 to 0.782 s; the port faster in every call: no; exit statuses 0: yes).
- 8 threads: 8 calls, 5 rounds; FreeSurfer 5.74 s, port **5.54 s** (each call 0.621 to 0.765 s against 0.648 to 0.809 s; the port faster in every call: no; exit statuses 0: yes).
