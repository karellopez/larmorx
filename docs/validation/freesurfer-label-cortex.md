# Validation: FreeSurfer's `label-cortex` (replica)

Status `experimental`. Generated 2026-12-23 on Linux x86_64 from commit `a067f1cf5bb9` with `validation/probes/fs-cortex/record.py` (queue item 3.5-28; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/scripts/label_cortex.rs: the script) on the shell model of larmorx-freesurfer-volumes, the programs it runs in the same process, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer label-cortex ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/label-cortex) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded steps, replayed

Every recorded call of recon-all (`label-cortex --s <subject> --lh|--rh`, in the v8 stream with `--fix-ga`; six classic and six v8 runs and the six classic runs again at one thread; the classic and v8 runs recorded at 4 threads) replayed by the port in the subject folder as it was before the step (`larmorx_validation freesurfer-replay`), the files compared with the recorded ones:

- `reproduce`, the port at 1 thread: **36 reproduced** (skipped for disk space: 0).
- `fix`, the port at 1 thread: **36 reproduced** (skipped for disk space: 0).

## The recorded calls, official against the port

The recorded call on every recorded run on the files as the step read them, run by the official program (one thread, through the oracle-output cache) and the port in both modes: the exit status, and the files compared (its streams hold the date and the process: the golden cases show them), and the official files against the run's own:

- 36 calls on 18 runs (36 call): **36 of 36 the same** in the official program and `reproduce`; the default the same in 36;
- the official files equal the run's own for **36 of 36** recorded calls.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/scripts_golden.rs`: 43 cases on the same small subject with a segmentation and the gyrus ambiens' labels: both streams' calls with every intermediate file kept, every option, the failures; on every platform: `reproduce` `ef898092c8011b2399ba333322b97d05e70f21ce729fb4e9079b5c9f5665433d`; the official program's value on the same inputs (one thread): `ef898092c8011b2399ba333322b97d05e70f21ce729fb4e9079b5c9f5665433d` (the same); case by case: 43 of 43 the same. The default (with the cases FreeSurfer cannot be compared on) `d8e2acce6de1e1a2c9151f9562b94d68be1f2ba8f620c35e21b02d76260e3ed0`.

## Linux-only cases

The official program against the port in both modes:

- own-log: `reproduce` the same; the default is the same.
- both: `reproduce` the same; the default differs.

## Memory

`tests/parity/test_memory_peak.py` (the left hemisphere of ds000005 sub-01's v8 and ds004173 sub-603309's classic runs; for FreeSurfer the largest of the programs the script runs, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- label-cortex ds000005 (reproduce): 290.4 MiB, FreeSurfer 337.3 MiB.
- label-cortex ds000005 (fix): 290.0 MiB, FreeSurfer 337.3 MiB.
- label-cortex ds004173 (reproduce): 308.7 MiB, FreeSurfer 308.9 MiB.
- label-cortex ds004173 (fix): 308.8 MiB, FreeSurfer 308.9 MiB.

## Speed

The recorded call on some runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, which `mri_label2label` uses; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: a first estimate: other agents' builds and tests and this track's own gates (load 25 to 65, 2026-12-23 03:01 to 03:37).

- 1 thread: 4 calls, 3 rounds; FreeSurfer 82.95 s, port **21.73 s** (each call 3.369 to 7.522 s against 17.500 to 24.063 s; the port faster in every call: yes; exit statuses 0: yes).
- 4 threads: 4 calls, 3 rounds; FreeSurfer 66.75 s, port **17.47 s** (each call 2.687 to 6.010 s against 13.401 to 19.898 s; the port faster in every call: yes; exit statuses 0: yes).
- 8 threads: 4 calls, 3 rounds; FreeSurfer 62.34 s, port **15.82 s** (each call 3.022 to 5.250 s against 12.632 to 17.965 s; the port faster in every call: yes; exit statuses 0: yes).
