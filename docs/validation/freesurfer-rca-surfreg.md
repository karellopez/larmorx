# Validation: FreeSurfer's `rca-surfreg` (replica)

Status `experimental`. Generated 2026-12-23 on Linux x86_64 from commit `568650862c8e` with `validation/probes/fs-cortex/record.py` (queue item 3.5-31; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/scripts/rca_surfreg.rs: the script) on the shell model of larmorx-freesurfer-volumes, `mris_register` and `fsr-getxopts` in the same process, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer rca-surfreg ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/rca-surfreg) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## The recorded steps, replayed

Every recorded call of recon-all (`rca-surfreg --s <subject> --threads <n> --tif-path <atlas folder> --tif-name <atlas>`, both hemispheres; six classic and six v8 runs and the six classic runs again at one thread; the classic and v8 runs recorded at 4 threads) replayed by the port in the subject folder as it was before the step (`larmorx_validation freesurfer-replay`), the files compared with the recorded ones:

- `reproduce`, the port at 4 thread: **18 reproduced** (skipped for disk space: 0).
- `fix`, the port at 4 thread: **0 reproduced**, 18 differing (skipped for disk space: 0).

The default differs through `mris_register` alone: the last bits of its correctly rounded functions of the C library (GLIBC-07) move where its optimization ends (here by at most 0.7 to 5.3 mm at one vertex, on every head). `freesurfer-mris-register.md` measures it against how far FreeSurfer's own result moves when one vertex of its input changes by one last bit.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/rca_surfreg_golden.rs`: 46 cases on a small subject (`mris_register`'s spheres of 482 vertices), one registered already, one whose folder is elsewhere: every option with the registrations not run (`-dontrun`), the failures; the default's cases run them with a quick schedule, which FreeSurfer's script cannot take (FS-2138); on every platform: `reproduce` `0a69f4f664d3cbf4613d24da161812709c5dd88f9f89c27584b5ccb37b252cad`; the official program's value on the same inputs (one thread): `0a69f4f664d3cbf4613d24da161812709c5dd88f9f89c27584b5ccb37b252cad` (the same); case by case: 46 of 46 the same. The default (with the cases FreeSurfer cannot be compared on) `d4aada9330ba040ce687b6d69d0b7194f07cbb36cc95fdcc5a9302c178805208`.

## Linux-only cases

The official program against the port in both modes:

- own-log: `reproduce` the same; the default is the same.
- lone-option: `reproduce` the same; the default differs.
- backslash-option: `reproduce` the same; the default differs.

## Memory

`tests/parity/test_memory_peak.py` (its function called once for recon-all's call on ds000005 sub-01's classic run: too long for the suite, FreeSurfer takes 10 minutes, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- rca-surfreg ds000005 (reproduce): 256.7 MiB, FreeSurfer 233.6 MiB.
- rca-surfreg ds000005 (fix): 257.1 MiB, FreeSurfer 233.6 MiB.

## Speed

The recorded call on some runs (both hemispheres), FreeSurfer's program and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, which `mris_register` uses; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: up to 40 jobs of other work (a first estimate; load 34 to 39 on 32 threads; an earlier build of the same day).

- 4 threads: 1 calls, 1 rounds; FreeSurfer 886.82 s, port **152.39 s** (each call 152.394 to 152.394 s against 886.825 to 886.825 s; the port faster in every call: yes; exit statuses 0: yes).
