# Validation: FreeSurfer's `mris_curvature` (replica)

Status `experimental`. Generated 2026-12-25 on Linux x86_64 from commit `f1e7542e6` with `validation/probes/fs-curvature/record.py` (queue item 3.5-12; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/mris_curvature/: the program and MRIScomputeNeighbors) on larmorx-freesurfer-surf (MRISread, MRISreadPatch, the neighbourhoods, MRISsampleAtEachDistance, the second fundamental forms, the curvature indices, the total variation, the curvature selections, averaging, normalization and writer), -io (MRIwrite), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_curvature ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_curvature) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded steps, replayed

Every recorded call of recon-all (`mris_curvature -w -seed 1234 <hemi>.white.preaparc` and `mris_curvature -seed 1234 -thresh .999 -n -a 5 -w -distances 10 10 <hemi>.inflated`, both hemispheres, 19 runs: the classic and FreeSurfer 8's stream, recorded at 4 threads, and the classic one again at one) replayed by the port in the subject folder as it was before the step (`larmorx_validation freesurfer-replay`), the two files compared with the recorded ones:

- `reproduce`, the port at 4 threads: **76 reproduced** (skipped for disk space: 0).
- `fix`, the port at 4 threads: **76 reproduced** (skipped for disk space: 0).

## The recorded calls, official against the port

The white call on every recorded run and the inflated call on every sixth, both hemispheres, in a copy of the surface as the step read it, run by the official program (one thread, through the oracle-output cache) and the port in both modes (`prog.py --real`): the exit status, both streams and the two files compared, and the official files against the run's own:

- 46 calls on 19 runs (8 inflated, 38 white): **46 of 46 the same** in the official program, `reproduce` and the default (no defect is reached);
- the official files equal the run's own for **46 of 46** calls.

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

- mris_curvature white (reproduce): 155.9 MiB, FreeSurfer 136.8 MiB.
- mris_curvature white (fix): 155.1 MiB, FreeSurfer 136.8 MiB.
- mris_curvature inflated (reproduce): 343.9 MiB, FreeSurfer 322.0 MiB.
- mris_curvature inflated (fix): 344.1 MiB, FreeSurfer 322.0 MiB.

## Speed

`prog.py --time`: recon-all's two calls on the runs timed (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read and metric properties have OpenMP loops; the sampled distances are serial in both; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: other work (load 55 to 63).

- 1 thread: 4 calls, 1 rounds; FreeSurfer 95.20 s, port **29.17 s** (each call 0.933 to 13.650 s against 2.127 to 47.236 s; the port faster in every call: yes; exit statuses 0: yes).
- 4 threads: 4 calls, 1 rounds; FreeSurfer 114.30 s, port **21.88 s** (each call 0.911 to 10.735 s against 2.778 to 58.157 s; the port faster in every call: yes; exit statuses 0: yes).

Beside the clean room (`validation/probes/fs-speed/time_steps.py`: the programs in turns in one memory box, the same thread count on every side, the medians in seconds a call). FreeSurfer, the replica and the clean room in turns, beside other work (load 40 to 80): a first estimate.

- the white surface, left, ds000005-sub-01: 1 thread: FreeSurfer 2.98 s, larmorx 0.97 s, the clean room 0.6 s (2 runs each); 4 threads: FreeSurfer 5.47 s, larmorx 6.09 s, the clean room 2.01 s (2 runs each).
- the inflated surface, left, ds000005-sub-01: 1 thread: FreeSurfer 39.04 s, larmorx 10.08 s, the clean room 4.55 s (2 runs each); 4 threads: FreeSurfer 41.69 s, larmorx 7.55 s, the clean room 2.63 s (2 runs each).
- the white surface, left, ds000228-sub-pixar008: 1 thread: FreeSurfer 1.54 s, larmorx 0.69 s, the clean room 0.43 s (2 runs each); 4 threads: FreeSurfer 1.56 s, larmorx 0.68 s, the clean room 0.25 s (2 runs each).
- the inflated surface, left, ds000228-sub-pixar008: 1 thread: FreeSurfer 36.48 s, larmorx 9.87 s, the clean room 4.81 s (2 runs each); 4 threads: FreeSurfer 43.17 s, larmorx 8.98 s, the clean room 3.41 s (2 runs each).
