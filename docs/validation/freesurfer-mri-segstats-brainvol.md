# Validation: FreeSurfer's `mri_segstats` (replica)

Status `experimental`. Generated 2026-12-23 on Linux x86_64 from commit `f2b7b33b5437` with `validation/probes/fs-cortex/record.py` (queue item 3.5-36; the brain volume statistics without their cache; the program itself: `freesurfer-mri-segstats.md`).

- **Replica:** crates-freesurfer/larmorx-freesurfer-volumes (src/mri_segstats/) on larmorx-freesurfer-surf (brainvol: ComputeBrainVolumeStats; surfvol), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_segstats ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_segstats) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded calls, official against the port

recon-all always leaves `stats/brainvol.stats` before `mri_segstats` runs, so no recorded step computes the statistics. Its recorded `aseg.stats` call on every classic and v8 run, without `--pv` and without that file: the statistics computed and written, the same with `--no-cached`, and `--qa-stats` on every third run, run by the official program (one thread, through the oracle-output cache) and the port in both modes: the exit status, both streams and the files compared, and the official files against the run's own:

- 30 calls on 12 runs (12 computed, 12 no-cached, 6 qa-stats): **30 of 30 the same** in the official program and `reproduce`; the default the same in 0;
- no recorded step runs it alone: there is no file of the runs to compare with.

The default counts the thalamus once in the supratentorial volume computed without the cache (FS-312).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mri_segstats_brainvol_golden.rs`: 32 cases on small subjects (a ball's surfaces, volumes of 16 by 12 by 10 voxels with every kind of label) without `stats/brainvol.stats` and without each file it is computed from: the options that read the statistics, `--no-cached`, the failures; on every platform: `reproduce` `d33250dcde85edf99ccb50735b61be3fa358bbc571b0f3bc010fbae7f1e6a4d4`; the official program's value on the same inputs (one thread): `d33250dcde85edf99ccb50735b61be3fa358bbc571b0f3bc010fbae7f1e6a4d4` (the same); case by case: 32 of 32 the same. The default (with the cases FreeSurfer cannot be compared on) `c6a47bb034c1729883a757fb6eb27d02019bade69279edec0389447f561582ee`.

## Memory

`tests/parity/test_memory_peak.py` (the call without the cache on ds000005 sub-01's and ds004173 sub-603309's classic runs, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mri_segstats ds000005 (reproduce): 305.9 MiB, FreeSurfer 297.4 MiB.
- mri_segstats ds000005 (fix): 306.1 MiB, FreeSurfer 297.4 MiB.
- mri_segstats ds004173 (reproduce): 313.7 MiB, FreeSurfer 310.7 MiB.
- mri_segstats ds004173 (fix): 313.8 MiB, FreeSurfer 310.7 MiB.

## Speed

The calls above on some runs, FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose counting, surface read and metric properties have OpenMP loops; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: up to 40 jobs of other work (a first estimate; load 14 to 28 on 32 threads).

- 1 thread: 4 calls, 3 rounds; FreeSurfer 102.80 s, port **28.89 s** (each call 6.575 to 7.809 s against 23.776 to 27.545 s; the port faster in every call: yes; exit statuses 0: yes).
- 4 threads: 4 calls, 3 rounds; FreeSurfer 72.23 s, port **28.03 s** (each call 6.371 to 7.484 s against 16.915 to 19.281 s; the port faster in every call: yes; exit statuses 0: yes).
- 8 threads: 4 calls, 3 rounds; FreeSurfer 56.84 s, port **23.62 s** (each call 5.509 to 6.640 s against 12.957 to 15.458 s; the port faster in every call: yes; exit statuses 0: yes).
