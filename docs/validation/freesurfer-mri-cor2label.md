# Validation: FreeSurfer's `mri_cor2label` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `416a3dba00b9` with `validation/probes/fs-cortex/record.py` (queue item 3.5-05; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/mri_cor2label/: the program) on larmorx-freesurfer-surf (look: the surface read; labels on a surface) and larmorx-freesurfer-io, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_cor2label ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_cor2label) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded calls, official against the port

The recorded call on every recorded run (and the thickness with a threshold and as the label's values with a binary overlay, both hemispheres, and a structure of the segmentation on every run; a label cleaned, grown and eroded and a ring on every third) on the files as the step read them, run by the official program (one thread, through the oracle-output cache) and the port in both modes: the exit status, both streams and the files compared, and the official files against the run's own:

- 114 calls on 18 runs (12 ring, 12 shaped, 18 structure, 36 threshold, 36 values): **114 of 114 the same** in the official program and `reproduce`; the default the same in 114;
- no recorded step runs it alone: there is no file of the runs to compare with.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mri_cor2label_golden.rs`: 72 cases on volumes of labels and of quarters (some below 0, one not a number) and overlays of the boundary of a ball of unit voxels (a patch with holes and islands, a probability, an area): label-cortex's call, every option, the failures; on every platform: `reproduce` `fd2daa2ee900a9032039fc0a729f66eec60f5243ce01592c5cd1260d151c9fb6`; the official program's value on the same inputs (one thread): `fd2daa2ee900a9032039fc0a729f66eec60f5243ce01592c5cd1260d151c9fb6` (the same); case by case: 72 of 72 the same. The default (with the cases FreeSurfer cannot be compared on) `6213bbd60d0ad3ea817dd2c97c5f1f212a5886650f249b13c29eebd65123d0f5`.

## Linux-only cases

The official program against the port in both modes:

- missing-input: `reproduce` the same; the default differs.
- missing-map: `reproduce` the same; the default differs.
- long-surface-path: `reproduce` the same; the default differs.
- long-surface-name: `reproduce` the same; the default differs.

## Memory

`tests/parity/test_memory_peak.py` (the thresholded thickness on ds000005 sub-01's and ds004173 sub-603309's classic runs, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mri_cor2label ds000005 (reproduce): 112.6 MiB, FreeSurfer 142.7 MiB.
- mri_cor2label ds000005 (fix): 112.0 MiB, FreeSurfer 142.7 MiB.
- mri_cor2label ds004173 (reproduce): 108.3 MiB, FreeSurfer 137.5 MiB.
- mri_cor2label ds004173 (fix): 108.7 MiB, FreeSurfer 137.5 MiB.

## Speed

The recorded call on some runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read has OpenMP loops; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: other agents' relays and this relay's own gates (a first estimate; the final figures on a quiet machine); machine load 56.13 to 64.86 (3 rounds).

- 1 thread: 18 calls, 3 rounds; FreeSurfer 24.62 s, port **14.32 s** (each call 0.228 to 1.803 s against 1.024 to 2.380 s; the port faster in every call: yes; exit statuses 0: yes).
- 4 threads: 18 calls, 3 rounds; FreeSurfer 23.61 s, port **14.11 s** (each call 0.234 to 1.953 s against 0.996 to 2.339 s; the port faster in every call: yes; exit statuses 0: yes).
- 8 threads: 18 calls, 3 rounds; FreeSurfer 24.55 s, port **14.15 s** (each call 0.266 to 1.778 s against 0.944 to 2.569 s; the port faster in every call: yes; exit statuses 0: yes).
