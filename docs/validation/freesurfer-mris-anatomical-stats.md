# Validation: FreeSurfer's `mris_anatomical_stats` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `30d0325dfbfb` with `validation/probes/fs-cortex/record.py` (queue item 3.5-20; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/mris_anatomical_stats/: the program) on larmorx-freesurfer-surf (surfvol, brainvol, MRISread, the metric properties, the second fundamental form, annotations), larmorx-freesurfer-volume (the cached statistics, the intracranial volume) and larmorx-freesurfer-io, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_anatomical_stats ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_anatomical_stats) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded steps, replayed

Every recorded call of recon-all (`mris_anatomical_stats -no-th3 -mgz [-cortex ../label/<hemi>.cortex.label] -f ../stats/<hemi>.<atlas>.stats -b -a ../label/<hemi>.<atlas>.annot -c ../label/<table>.ctab <subject> <hemi> <surface>`, twelve a run; six classic and six v8 runs and the six classic runs again at one thread; the classic and v8 runs recorded at 4 threads) replayed by the port in the subject folder as it was before the step (`larmorx_validation freesurfer-replay`), the files compared with the recorded ones:

- `reproduce`, the port at 1 thread: **216 reproduced** (skipped for disk space: 0).
- `fix`, the port at 1 thread: **216 reproduced** (skipped for disk space: 0).

## The recorded calls, official against the port

The recorded call on every recorded run (and the vertices' own volumes of the whole surface, the cortex's label with a smoothed thickness and the log, and the brain volume statistics counted again on every third) on the files as the step read them, run by the official program (one thread, through the oracle-output cache) and the port in both modes: the exit status, both streams and the files compared, and the official files against the run's own:

- 252 calls on 18 runs (36 BA_exvivo, 36 BA_exvivo-thresh, 36 aparc, 36 aparc-DKTatlas, 36 aparc-a2009s, 36 aparc-pial, 12 counted, 12 label, 12 th3): **252 of 252 the same** in the official program and `reproduce`; the default the same in 240, its largest difference 258 (values up to 1.89e+06);
- the official files equal the run's own for **216 of 216** recorded calls.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mris_anatomical_stats_golden.rs`: 71 cases on subjects whose surfaces are made with exact arithmetic (a ball, 1.25 and 1.5 times larger), with thickness files, annotations, labels and small volumes: every option, the failures of every file; on every platform: `reproduce` `63ce337c0e2320e078f943085fe2585df7ce694dbd7b05cd8d88e5eb944d292e`; the official program's value on the same inputs (one thread): `63ce337c0e2320e078f943085fe2585df7ce694dbd7b05cd8d88e5eb944d292e` (the same); case by case: 71 of 71 the same. The default (with the cases FreeSurfer cannot be compared on) `3e90958c94625f5c9e1e0cad4858d0b4bd8dab2529f9175743a9f70b087b9566`.

## Linux-only cases

The official program against the port in both modes:

- long-subjects-folder: `reproduce` the same; the default differs.
- folder-just-short: `reproduce` the same; the default differs.
- long-subject: `reproduce` the same; the default differs.
- table-in-missing-folder: `reproduce` the same; the default differs.
- surfaces-of-different-sizes: `reproduce` the same; the default differs.

## Memory

`tests/parity/test_memory_peak.py` (recon-all's first call on ds000005 sub-01's and ds004173 sub-603309's classic runs, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mris_anatomical_stats ds000005 (reproduce): 166.9 MiB, FreeSurfer 172.6 MiB.
- mris_anatomical_stats ds000005 (fix): 167.1 MiB, FreeSurfer 172.6 MiB.
- mris_anatomical_stats ds004173 (reproduce): 161.1 MiB, FreeSurfer 167.0 MiB.
- mris_anatomical_stats ds004173 (fix): 160.5 MiB, FreeSurfer 167.0 MiB.

## Speed

The recorded call on some runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read and metric properties have OpenMP loops; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: other agents' relays and this relay's own probes and builds; machine load 60.83 to 32.11 (3 rounds, 17:31 to 17:41).

- 1 thread: 12 calls, 3 rounds; FreeSurfer 42.54 s, port **31.62 s** (each call 1.926 to 3.856 s against 2.770 to 4.326 s; the port faster in every call: yes; exit statuses 0: yes).
- 4 threads: 12 calls, 3 rounds; FreeSurfer 37.11 s, port **27.11 s** (each call 1.662 to 3.324 s against 2.503 to 4.098 s; the port faster in every call: yes; exit statuses 0: yes).
- 8 threads: 12 calls, 3 rounds; FreeSurfer 36.85 s, port **26.12 s** (each call 1.691 to 3.114 s against 2.424 to 3.957 s; the port faster in every call: yes; exit statuses 0: yes).
