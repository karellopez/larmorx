# Validation: FreeSurfer's `pctsurfcon` (replica)

Status `experimental`. Generated 2026-12-23 on Linux x86_64 from commit `a067f1cf5bb9` with `validation/probes/fs-cortex/record.py` (queue item 3.5-33; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/scripts/pctsurfcon.rs: the script) on the shell model of larmorx-freesurfer-volumes, the programs it runs in the same process, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer pctsurfcon ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/pctsurfcon) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded steps, replayed

Every recorded call of recon-all (`pctsurfcon --s <subject> --lh-only|--rh-only`; six classic and six v8 runs and the six classic runs again at one thread; the classic and v8 runs recorded at 4 threads) replayed by the port in the subject folder as it was before the step (`larmorx_validation freesurfer-replay`), the files compared with the recorded ones:

- `reproduce`, the port at 1 thread: **36 reproduced** (skipped for disk space: 0).
- `fix`, the port at 1 thread: **36 reproduced** (skipped for disk space: 0).

## The recorded calls, official against the port

The recorded call on every recorded run on the files as the step read them, run by the official program (one thread, through the oracle-output cache) and the port in both modes: the exit status, and the files compared (its streams hold the date and the process: the golden cases show them), and the official files against the run's own:

- 36 calls on 18 runs (36 call): **36 of 36 the same** in the official program and `reproduce`; the default the same in 36;
- the official files equal the run's own for **36 of 36** recorded calls.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/scripts_golden.rs`: 44 cases on the same small subject with volumes, thickness and annotations, a volume with a registration of either kind: every option, the failures; on every platform: `reproduce` `c8876a10c84c7619ea5ab14b66cc236e786aa99302adcf364c807bb2c96d32f2`; the official program's value on the same inputs (one thread): `c8876a10c84c7619ea5ab14b66cc236e786aa99302adcf364c807bb2c96d32f2` (the same); case by case: 44 of 44 the same. The default (with the cases FreeSurfer cannot be compared on) `264e95caa58f47dba3ca4411c0afca99196a0227b8d710d2d4d32586a1b159b1`.

## Linux-only cases

The official program against the port in both modes:

- own-folder: `reproduce` the same; the default is the same.

## Memory

`tests/parity/test_memory_peak.py` (the left hemisphere of ds000005 sub-01's and ds004173 sub-603309's classic runs; for FreeSurfer the largest of the programs the script runs, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- pctsurfcon ds000005 (reproduce): 147.1 MiB, FreeSurfer 200.4 MiB.
- pctsurfcon ds000005 (fix): 148.3 MiB, FreeSurfer 200.4 MiB.
- pctsurfcon ds004173 (reproduce): 161.2 MiB, FreeSurfer 235.0 MiB.
- pctsurfcon ds004173 (fix): 161.3 MiB, FreeSurfer 235.0 MiB.

## Speed

The recorded call on some runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read has OpenMP loops; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: a first estimate: other agents' builds and tests and this track's own gates (load 25 to 65, 2026-12-23 03:01 to 03:37).

- 1 thread: 4 calls, 3 rounds; FreeSurfer 20.57 s, port **12.41 s** (each call 3.000 to 3.269 s against 4.591 to 5.972 s; the port faster in every call: yes; exit statuses 0: yes).
- 4 threads: 4 calls, 3 rounds; FreeSurfer 20.02 s, port **12.89 s** (each call 2.612 to 3.465 s against 4.642 to 5.507 s; the port faster in every call: yes; exit statuses 0: yes).
- 8 threads: 4 calls, 3 rounds; FreeSurfer 18.34 s, port **10.06 s** (each call 2.216 to 2.653 s against 4.142 to 5.265 s; the port faster in every call: yes; exit statuses 0: yes).
