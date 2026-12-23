# Validation: FreeSurfer's `vertexvol` (replica)

Status `experimental`. Generated 2026-12-23 on Linux x86_64 from commit `a067f1cf5bb9` with `validation/probes/fs-cortex/record.py` (queue item 3.5-32; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/scripts/vertexvol.rs: the script) on the shell model of larmorx-freesurfer-volumes, the programs it runs in the same process, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer vertexvol ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/vertexvol) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded steps, replayed

Every recorded call of recon-all (`vertexvol --s <subject> --lh|--rh --th3`; six classic and six v8 runs and the six classic runs again at one thread; the classic and v8 runs recorded at 4 threads) replayed by the port in the subject folder as it was before the step (`larmorx_validation freesurfer-replay`), the files compared with the recorded ones:

- `reproduce`, the port at 1 thread: **36 reproduced** (skipped for disk space: 0).
- `fix`, the port at 1 thread: **36 reproduced** (skipped for disk space: 0).

## The recorded calls, official against the port

The recorded call on every recorded run on the files as the step read them, run by the official program (one thread, through the oracle-output cache) and the port in both modes: the exit status, and the files compared (its streams hold the date and the process: the golden cases show them), and the official files against the run's own:

- 36 calls on 18 runs (36 call): **36 of 36 the same** in the official program and `reproduce`; the default the same in 36;
- the official files equal the run's own for **36 of 36** recorded calls.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/scripts_golden.rs`: 31 cases on a small subject (surfaces of 482 vertices, overlays, a label; one with everything made already, one whose folder holds the subject again, for a relative `SUBJECTS_DIR`): every option, the failures; on every platform: `reproduce` `d96f316dd2cca0e66967ea695846081402b76d821e58c1e68e1d939bd8fbd6b8`; the official program's value on the same inputs (one thread): `d96f316dd2cca0e66967ea695846081402b76d821e58c1e68e1d939bd8fbd6b8` (the same); case by case: 31 of 31 the same. The default (with the cases FreeSurfer cannot be compared on) `8fe69a8874f63ea490c48a1a7a11250a7363f3489e0423684ab363121276c811`.

## Linux-only cases

The official program against the port in both modes:

- missing-overlays: `reproduce` the same; the default is the same.

## Memory

`tests/parity/test_memory_peak.py` (the left hemisphere of ds000005 sub-01's and ds004173 sub-603309's classic runs; for FreeSurfer the largest of the programs the script runs, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- vertexvol ds000005 (reproduce): 213.4 MiB, FreeSurfer 274.9 MiB.
- vertexvol ds000005 (fix): 212.8 MiB, FreeSurfer 274.9 MiB.
- vertexvol ds004173 (reproduce): 204.9 MiB, FreeSurfer 264.3 MiB.
- vertexvol ds004173 (fix): 206.0 MiB, FreeSurfer 264.3 MiB.

## Speed

The recorded call on some runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read has OpenMP loops; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: a first estimate: other agents' builds and tests and this track's own gates (load 25 to 65, 2026-12-23 03:01 to 03:37).

- 1 thread: 4 calls, 3 rounds; FreeSurfer 13.87 s, port **6.71 s** (each call 1.360 to 1.977 s against 3.147 to 3.702 s; the port faster in every call: yes; exit statuses 0: yes).
- 4 threads: 4 calls, 3 rounds; FreeSurfer 15.63 s, port **8.69 s** (each call 2.025 to 2.337 s against 3.567 to 4.334 s; the port faster in every call: yes; exit statuses 0: yes).
- 8 threads: 4 calls, 3 rounds; FreeSurfer 15.67 s, port **7.91 s** (each call 1.612 to 2.425 s against 3.164 to 4.308 s; the port faster in every call: yes; exit statuses 0: yes).
