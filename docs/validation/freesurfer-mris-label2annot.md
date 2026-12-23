# Validation: FreeSurfer's `mris_label2annot` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `416a3dba00b9` with `validation/probes/fs-cortex/record.py` (queue item 3.5-21; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/mris_label2annot/: the program) on larmorx-freesurfer-surf (look: the surface read; the annotation writer) and larmorx-freesurfer-io's labels and colour tables, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_label2annot ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_label2annot) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded steps, replayed

Every recorded call of recon-all (`mris_label2annot --s <subject> --hemi <hemi> --ctab <table> --l <label> ... --a <atlas> --maxstatwinner --noverbose`, six a run; six classic and six v8 runs and the six classic runs again at one thread; the classic and v8 runs recorded at 4 threads) replayed by the port in the subject folder as it was before the step (`larmorx_validation freesurfer-replay`), the files compared with the recorded ones:

- `reproduce`, the port at 1 thread: **108 reproduced** (skipped for disk space: 0).
- `fix`, the port at 1 thread: **108 reproduced** (skipped for disk space: 0).

## The recorded calls, official against the port

The recorded call on every recorded run (and the exvivo labels with the report and the count of labels, with the unknown value and one area grown, and found through the table on every third) on the files as the step read them, run by the official program (one thread, through the oracle-output cache) and the port in both modes: the exit status, both streams and the files compared, and the official files against the run's own:

- 144 calls on 18 runs (36 BA_exvivo, 36 BA_exvivo-thresh, 12 grown, 36 mpm-vpnl, 12 report, 12 table): **144 of 144 the same** in the official program and `reproduce`; the default the same in 120, the same files with other messages in 12;
- the official files equal the run's own for **108 of 108** recorded calls.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mris_label2annot_golden.rs`: 78 cases on labels with values above and below 0 on the boundary of a ball of unit voxels (482 vertices), overlapping, repeated, out of range; tables whose entry 0 has a colour or none, with holes: every option, the failures; on every platform: `reproduce` `ea736655062900b8794afd67a12027baf02952fa4317a74ce5f923e6fda00793`; the official program's value on the same inputs (one thread): `ea736655062900b8794afd67a12027baf02952fa4317a74ce5f923e6fda00793` (the same); case by case: 78 of 78 the same. The default (with the cases FreeSurfer cannot be compared on) `eddc8b558f424a40c7135d78baf2df78e51c1ddcea891bd366c2e4246e4a5823`.

## Linux-only cases

The official program against the port in both modes:

- every-entry-has-a-label: `reproduce` the same; the default differs.
- labels-1001: `reproduce` the same; the default differs.
- labels-1002: `reproduce` the same; the default differs.
- labels-1005: `reproduce` the same; the default differs.
- labels-1002-then-hemi: `reproduce` the same; the default differs.
- report-of-240-labels: `reproduce` the same; the default differs.
- long-hemisphere: `reproduce` the same; the default differs.
- long-subject: `reproduce` the same; the default differs.
- long-surface: `reproduce` the same; the default differs.
- long-folder-of-labels: `reproduce` the same; the default differs.
- a-vertex-past-the-last: `reproduce` the same; the default differs.

## Memory

`tests/parity/test_memory_peak.py` (recon-all's first call on ds000005 sub-01's and ds004173 sub-603309's classic runs, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mris_label2annot ds000005 (reproduce): 109.2 MiB, FreeSurfer 144.9 MiB.
- mris_label2annot ds000005 (fix): 109.4 MiB, FreeSurfer 144.9 MiB.
- mris_label2annot ds004173 (reproduce): 105.0 MiB, FreeSurfer 140.4 MiB.
- mris_label2annot ds004173 (fix): 105.5 MiB, FreeSurfer 140.4 MiB.

## Speed

The recorded call on some runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read has OpenMP loops; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: other agents' relays and this relay's own gates (a first estimate; the final figures on a quiet machine); machine load 53.97 to 59.31 (3 rounds).

- 1 thread: 12 calls, 3 rounds; FreeSurfer 21.58 s, port **9.56 s** (each call 0.618 to 1.025 s against 1.376 to 2.267 s; the port faster in every call: yes; exit statuses 0: yes).
- 4 threads: 12 calls, 3 rounds; FreeSurfer 19.94 s, port **8.57 s** (each call 0.532 to 0.864 s against 1.327 to 1.898 s; the port faster in every call: yes; exit statuses 0: yes).
- 8 threads: 12 calls, 3 rounds; FreeSurfer 17.50 s, port **8.38 s** (each call 0.579 to 0.883 s against 1.324 to 1.695 s; the port faster in every call: yes; exit statuses 0: yes).
