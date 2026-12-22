# Validation: FreeSurfer's `mris_autodet_gwstats` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `d91512eab29e` with `validation/probes/fs-autodet-gwstats/record.py` (queue item 3.5-06; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/mris_autodet_gwstats/: the program; src/autodet.rs: AutoDetGWStats and MRIScomputeClassModes) on larmorx-freesurfer-volume (MRIclipBrightWM, MRIbinarize, MRIvalRange, MRIsampleVolume), -filter (MRIcomputeClassStatistics), -surf (MRISread, the metric properties, the cached conversion to voxels), -io (MRIread), -core (the histograms), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_autodet_gwstats ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_autodet_gwstats) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded steps, replayed

Every recorded call of recon-all (`mris_autodet_gwstats --o ../surf/autodet.gw.stats.<hemi>.dat --i brain.finalsurfs.mgz --wm wm.mgz --surf ../surf/<hemi>.orig.premesh`, both hemispheres, six classic and six v8 runs and the six classic runs again at one thread; the classic and v8 runs recorded at 4 threads) replayed by the port in the subject folder as it was before the step (`larmorx_validation freesurfer-replay`), the file compared with the recorded one:

- `reproduce`, the port at 1 thread: **36 reproduced** (skipped for disk space: 0).
- `fix`, the port at 1 thread: **36 reproduced** (skipped for disk space: 0).

## The recorded calls, official against the port

The same calls in a copy of their three inputs, run by the official program (one thread, through the oracle-output cache) and the port in both modes (`prog.py --real`): the exit status, both streams (the folder after `cd` and `VmPeak` masked) and the file compared, and the official file against the run's own; on every third run also `--surfs` with both hemispheres and `--lh-surf` with `-wlo 75 --max_csf 50 -ghi 88.5`:

- 48 calls on 18 runs (6 overrides, 36 recorded, 6 surfs): **48 of 48 the same** in the official program, `reproduce` and the default (no defect is reached);
- the official file equals the run's own for **36 of 36** recorded calls.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mris_autodet_gwstats_golden.rs`: 40 cases on 32^3 volumes and surfaces made with exact arithmetic (written by the example `fs_autodet_gwstats_golden`: a white block, a gray shell, dark voxels outside; the block's boundary and a bumpy copy): the recorded call, a name without a hemisphere, both hemispheres, each side alone, every override, a float T1, a T1 of zeros (no peak), NaN voxels, the thread options, `--debug`, `--sd` and `--s`, `--checkopts`, the usage, the version options, every check, every option error, missing inputs and an output in a missing folder (FS-1603); on every platform: `reproduce` `e714151f5788382e505dc59f719589b31cf6d18f9476b4d43ac8b706a605c09b`; the official program's value on the same inputs (`prog.py --golden`, one thread): `e714151f5788382e505dc59f719589b31cf6d18f9476b4d43ac8b706a605c09b` (the same); case by case (`prog.py --compare`): 40 of 40 the same. The default (with a float T1 above 10000, FS-1600) `6f2b9b0474745eaae9ec21a3829fcd0522610df59495452f2015759726715c27`.

## Linux-only cases

`prog.py --extra`, the official program against the port in both modes:

- cwd-1999: `reproduce` the same; the default is the same.
- cwd-2000: `reproduce` the same; the default is the same.
- s-path-1999: `reproduce` DIFF (FS-249, expected); the default not compared.
- s-path-2000: `reproduce` the same; the default differs.

FS-1600's inputs on the official program alone (memory contents, not compared): `high` exits 0, its output written; `nan` exits 0, its output written.

## Memory

`tests/parity/test_memory_peak.py::test_mris_autodet_gwstats_replica_needs_no_more_memory_than_freesurfer` (recon-all's call on ds000005 sub-01's and ds004173 sub-603309's classic left hemispheres, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mris_autodet_gwstats ds000005 (reproduce): 206.4 MiB, FreeSurfer 210.5 MiB.
- mris_autodet_gwstats ds000005 (fix): 207.1 MiB, FreeSurfer 210.5 MiB.
- mris_autodet_gwstats ds004173 (reproduce): 204.1 MiB, FreeSurfer 208.2 MiB.
- mris_autodet_gwstats ds004173 (fix): 204.2 MiB, FreeSurfer 208.2 MiB.

## Speed

`prog.py --time`: recon-all's call on four runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read and metric properties have OpenMP loops; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: eight other agents' relays (tracks A, C, D, G, the spec writer E, three clean rooms) and this relay's own probes and builds; machine load 113 to 122 (5 rounds, 09:34-09:48).

- 1 thread: 8 calls, 5 rounds; FreeSurfer 27.74 s, port **23.15 s** (each call 2.592 to 3.406 s against 3.229 to 3.799 s; the port faster in every call: yes; exit statuses 0: yes).
- 4 threads: 8 calls, 5 rounds; FreeSurfer 27.96 s, port **24.68 s** (each call 2.829 to 3.316 s against 3.096 to 3.972 s; the port faster in every call: no; exit statuses 0: yes).
- 8 threads: 8 calls, 5 rounds; FreeSurfer 24.86 s, port **21.22 s** (each call 2.507 to 2.921 s against 2.800 to 3.654 s; the port faster in every call: yes; exit statuses 0: yes).
