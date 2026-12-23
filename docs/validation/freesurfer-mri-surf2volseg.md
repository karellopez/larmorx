# Validation: FreeSurfer's `mri_surf2volseg` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `416a3dba00b9` with `validation/probes/fs-cortex/record.py` (queue item 3.5-02; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/mri_surf2volseg/: the program) on larmorx-freesurfer-surf (look: the surface read; nearest: the closest vertices by small cells; the table of vertices) and larmorx-freesurfer-io, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_surf2volseg ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_surf2volseg) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded steps, replayed

Every recorded call of recon-all (`mri_surf2volseg --o <output> --i <segmentation> (--fix-presurf-with-ribbon <ribbon> | --label-cortex | --label-wm) ...`, five a run; six classic and six v8 runs and the six classic runs again at one thread; the classic and v8 runs recorded at 4 threads) replayed by the port in the subject folder as it was before the step (`larmorx_validation freesurfer-replay`), the files compared with the recorded ones:

- `reproduce`, the port at 1 thread: **90 reproduced** (skipped for disk space: 0).
- `fix`, the port at 1 thread: **90 reproduced** (skipped for disk space: 0).

## The recorded calls, official against the port

The recorded call on every recorded run (and `--threads 1`, FreeSurfer's columns printed in their order; the three atlases' calls, one to four minutes each, on two runs only; the ribbon's with the hypointensities as white matter and with one hemisphere, the white matter's with 12 mm and 4 mm buckets and with one hemisphere on every third) on the files as the step read them, run by the official program (one thread, through the oracle-output cache) and the port in both modes: the exit status, both streams and the files compared, and the official files against the run's own:

- 66 calls on 18 runs (2 aparc-DKTatlas-aseg, 2 aparc-a2009s-aseg, 2 aparc-aseg, 18 aseg, 6 ribbon-hypo-as-wm, 6 ribbon-rh, 6 wm-far, 6 wm-lh, 18 wmparc): **66 of 66 the same** in the official program and `reproduce`; the default the same in 0, the same files with other messages in 60;
- the official files equal the run's own for **42 of 42** recorded calls.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mri_surf2volseg_golden.rs`: 82 cases on a segmentation of 32 by 20 by 20 voxels with every kind of label, a ribbon, two hemispheres whose corners lie on quarters of a millimetre (ties, voxels along an axis), annotations with vertices without a structure: recon-all's calls, every option, one voxel's lines, the failures; on every platform: `reproduce` `699f394326cc1e1c434159b2b4a68f16652c15e4f95af6568f5dd29dad77553e`; the official program's value on the same inputs (one thread): `699f394326cc1e1c434159b2b4a68f16652c15e4f95af6568f5dd29dad77553e` (the same); case by case: 82 of 82 the same. The default (with the cases FreeSurfer cannot be compared on) `ca7c7048a90756f3eac86a6891ea565f9a53c2c92dc4f40c9ccafce0fdfbe65f`.

## Linux-only cases

The official program against the port in both modes:

- missing-segmentation: `reproduce` the same; the default differs.
- missing-segmentation-with-src: `reproduce` the same; the default differs.
- missing-ribbon: `reproduce` the same; the default differs.
- missing-src: `reproduce` the same; the default differs.
- hashres-0: `reproduce` the same; the default differs.
- hashres-negative: `reproduce` the same; the default differs.

## Memory

`tests/parity/test_memory_peak.py` (recon-all's first call (the ribbon's) on ds000005 sub-01's and ds004173 sub-603309's classic runs, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mri_surf2volseg ds000005 (reproduce): 589.7 MiB, FreeSurfer 822.3 MiB.
- mri_surf2volseg ds000005 (fix): 590.6 MiB, FreeSurfer 822.3 MiB.
- mri_surf2volseg ds004173 (reproduce): 579.8 MiB, FreeSurfer 807.4 MiB.
- mri_surf2volseg ds004173 (fix): 579.8 MiB, FreeSurfer 807.4 MiB.

## Speed

The recorded call on some runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose labelling and surface read have OpenMP loops; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: other agents' relays and this relay's own gates (a first estimate; the final figures on a quiet machine); machine load 58.66 to 50.98 (2 rounds).

- 1 thread: 5 calls, 2 rounds; FreeSurfer 361.75 s, port **16.67 s** (each call 2.768 to 3.857 s against 10.478 to 109.720 s; the port faster in every call: yes; exit statuses 0: yes).
- 4 threads: 5 calls, 2 rounds; FreeSurfer 218.16 s, port **15.06 s** (each call 2.720 to 3.472 s against 7.339 to 64.355 s; the port faster in every call: yes; exit statuses 0: yes).
- 8 threads: 5 calls, 2 rounds; FreeSurfer 112.10 s, port **13.71 s** (each call 2.488 to 3.156 s against 6.849 to 30.912 s; the port faster in every call: yes; exit statuses 0: yes).
