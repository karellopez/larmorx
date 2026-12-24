# Validation: FreeSurfer's `mris_curvature` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `d91512eab29e` with `validation/probes/fs-curvature/record.py` (queue item 3.5-12; the whole program: `-param` since the golden cases below).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/mris_curvature/: the program and MRIScomputeNeighbors) on larmorx-freesurfer-surf (MRISread, MRISreadPatch, the neighbourhoods, MRISsampleAtEachDistance, the second fundamental forms, the curvature indices, the total variation, the curvature selections, averaging, normalization and writer), -io (MRIwrite), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_curvature ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_curvature) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded steps, replayed

Every recorded call of recon-all (`mris_curvature -w -seed 1234 <hemi>.white.preaparc` and `mris_curvature -seed 1234 -thresh .999 -n -a 5 -w -distances 10 10 <hemi>.inflated`, both hemispheres, six classic and six v8 runs and the six classic runs again at one thread; the classic and v8 runs recorded at 4 threads) replayed by the port in the subject folder as it was before the step (`larmorx_validation freesurfer-replay`), the two files compared with the recorded ones:

- `reproduce`, the port at 1 thread: **72 reproduced** (skipped for disk space: 0).
- `fix`, the port at 1 thread: **72 reproduced** (skipped for disk space: 0).

## The recorded calls, official against the port

The white call on every recorded run and the inflated call on every sixth, both hemispheres, in a copy of the surface as the step read it, run by the official program (one thread, through the oracle-output cache) and the port in both modes (`prog.py --real`): the exit status, both streams and the two files compared, and the official files against the run's own:

- 42 calls on 18 runs (6 inflated, 36 white): **42 of 42 the same** in the official program, `reproduce` and the default (no defect is reached);
- the official files equal the run's own for **42 of 42** calls.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mris_curvature_golden.rs`: 41 cases on surfaces made with exact arithmetic (written by the example `fs_curvature_golden`: a ball of unit voxels' boundary, a rounder copy in quarter steps, a patch of it): recon-all's two calls, every output kind, the averaging and normalizations, `-mgz`, the thresholds, `-nbrs`, `-vnum`, `-distance`, `-p`, the `-curvs` family, `-nparam`, `-param` on small maps, the help, the version options, the errors and the missing values (FS-1608); on every platform: `reproduce` `68e6ca61bc7afa1e7acaa3e9234519c937822029720ff11ed0184cf46edd02cf`; the official program's value on the same inputs (`prog.py --golden`, one thread): `68e6ca61bc7afa1e7acaa3e9234519c937822029720ff11ed0184cf46edd02cf` (the same); case by case (`prog.py --compare`): 41 of 41 the same. The default (with FS-1605, FS-1606, FS-1609 and the unseeded draws, FS-04) `7e5a5531f3cacc41f2b48b9988a4b0bb8c6569cd61b50cc02ebfade9a15768b1`.

## Linux-only cases

`prog.py --extra`, the official program against the port in both modes:

- suffix-through-a-file: `reproduce` the same; the default differs.
- k-through-a-file: `reproduce` the same; the default differs.
- curvs-1023: `reproduce` the same; the default is the same.
- curvs-2000: `reproduce` the same; the default differs.

## Memory

`tests/parity/test_memory_peak.py::test_mris_curvature_replica_needs_no_more_memory_than_freesurfer` (recon-all's two calls on ds000005 sub-01's classic left hemisphere, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mris_curvature white (reproduce): 142.5 MiB, FreeSurfer 136.8 MiB.
- mris_curvature white (fix): 141.4 MiB, FreeSurfer 136.8 MiB.
- mris_curvature inflated (reproduce): 319.9 MiB, FreeSurfer 322.0 MiB.
- mris_curvature inflated (fix): 319.2 MiB, FreeSurfer 322.0 MiB.

## Speed

`prog.py --time`: recon-all's two calls on the runs timed (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read and metric properties have OpenMP loops; the sampled distances are serial in both; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: eight other agents' relays (tracks A, C, D, G, the spec writer E, three clean rooms) and this relay's own probes and builds; machine load 27 to 93 (3 rounds, one run, 12:17-12:41).

- 1 thread: 4 calls, 3 rounds; FreeSurfer 104.53 s, port **81.99 s** (each call 1.538 to 41.035 s against 1.856 to 50.928 s; the port faster in every call: yes; exit statuses 0: yes).
- 4 threads: 4 calls, 3 rounds; FreeSurfer 83.39 s, port **69.42 s** (each call 1.503 to 33.161 s against 1.780 to 40.154 s; the port faster in every call: yes; exit statuses 0: yes).
- 8 threads: 4 calls, 3 rounds; FreeSurfer 75.77 s, port **60.67 s** (each call 1.215 to 29.114 s against 1.497 to 37.814 s; the port faster in every call: yes; exit statuses 0: yes).
