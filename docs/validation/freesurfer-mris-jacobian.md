# Validation: FreeSurfer's `mris_jacobian` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `d91512eab29e` with `validation/probes/fs-jacobian/record.py` (queue item 3.5-15; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/mris_jacobian/: the program and its area ratios) on larmorx-freesurfer-surf (MRISread, the metric properties, MRISreadVertexPositions, the curvature writer), larmorx_core::math::log10f_glibc, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_jacobian ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_jacobian) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded steps, replayed

Every recorded call of recon-all (`mris_jacobian ../surf/<hemi>.white.preaparc ../surf/<hemi>.sphere.reg ../surf/<hemi>.jacobian_white`, both hemispheres, six classic and six v8 runs and the six classic runs again at one thread; the classic and v8 runs recorded at 4 threads) replayed by the port in the subject folder as it was before the step (`larmorx_validation freesurfer-replay`), the file compared with the recorded one:

- `reproduce`, the port at 1 thread: **36 reproduced** (skipped for disk space: 0).
- `fix`, the port at 1 thread: **36 reproduced** (skipped for disk space: 0).

## The recorded calls, official against the port

The recorded call on every recorded run (and `-log`, `-invert`, `-noscale` on every third), both hemispheres, on the surfaces as the step read them, run by the official program (one thread, through the oracle-output cache) and the port in both modes (`prog.py --real`): the exit status, both streams and the file compared, and the official file against the run's own:

- 72 calls on 18 runs (12 invert, 12 log, 12 noscale, 36 recorded): **72 of 72 the same** in the official program, `reproduce` and the default (no defect is reached);
- the official file equals the run's own for **36 of 36** recorded calls.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mris_jacobian_golden.rs`: 21 cases on surfaces made with exact arithmetic (written by the example `fs_jacobian_golden`: a ball of unit voxels' boundary, a rounder copy, a sphere, a NaN corner, a smaller surface): recon-all's form, `-log`, `-invert`, `-noscale`, a mapped NaN (FS-1613), the help, the version options, the errors; on every platform: `reproduce` `3f97e5731a92916cb46deb29cce3281b4b7ce6bcfd4f707738ef011dacfff513`; the official program's value on the same inputs (`prog.py --golden`, one thread): `3f97e5731a92916cb46deb29cce3281b4b7ce6bcfd4f707738ef011dacfff513` (the same); case by case (`prog.py --compare`): 21 of 21 the same. The default (with `-v` without its value, FS-1612) `9959c8d0ac92d638e3da1fee21efd0bc9717499999314139c7dff47e68755010`.

## Linux-only cases

`prog.py --extra`, the official program against the port in both modes:

- missing-folder: `reproduce` the same; the default differs.

## Memory

`tests/parity/test_memory_peak.py::test_mris_jacobian_replica_needs_no_more_memory_than_freesurfer` (recon-all's call on ds000005 sub-01's and ds004173 sub-603309's classic left hemispheres, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mris_jacobian ds000005 (reproduce): 180.1 MiB, FreeSurfer 183.6 MiB.
- mris_jacobian ds000005 (fix): 180.2 MiB, FreeSurfer 183.6 MiB.
- mris_jacobian ds004173 (reproduce): 173.8 MiB, FreeSurfer 177.0 MiB.
- mris_jacobian ds004173 (fix): 174.1 MiB, FreeSurfer 177.0 MiB.

## Speed

`prog.py --time`: recon-all's call on four runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read and metric properties have OpenMP loops; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: eight other agents' relays (tracks A, C, D, G, the spec writer E, three clean rooms) and this relay's own probes and builds; machine load 47 to 93 (5 rounds, 12:11-12:17).

- 1 thread: 8 calls, 5 rounds; FreeSurfer 11.64 s, port **11.42 s** (each call 1.210 to 1.641 s against 1.338 to 1.722 s; the port faster in every call: no; exit statuses 0: yes).
- 4 threads: 8 calls, 5 rounds; FreeSurfer 14.56 s, port **12.45 s** (each call 1.324 to 1.819 s against 1.474 to 2.234 s; the port faster in every call: no; exit statuses 0: yes).
- 8 threads: 8 calls, 5 rounds; FreeSurfer 13.73 s, port **12.40 s** (each call 1.398 to 1.701 s against 1.433 to 1.927 s; the port faster in every call: no; exit statuses 0: yes).
