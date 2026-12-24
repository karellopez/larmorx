# Validation: FreeSurfer's `fslregister` (replica)

Status `experimental`. Generated 2026-12-24 on Linux x86_64 from commit `76e3709a2ef5` with `validation/probes/fs-blackbox-golden/record.py` (queue item bbregister's `--init-fsl` (fslregister, the whole script)).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (`src/fslregister/`) on larmorx-freesurfer-volumes' `script`; the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer fslregister ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/fslregister).

## The whole program against the official one

The open probe `validation/investigations/freesurfer-fslregister-probe/compare.py` (its README): every option on the made subject of `bbregister`'s probe, its volumes also stored the other way round, calls drawn at random, and a recorded head with fMRIPrep's BOLD reference, stored both ways; the calls that need the user's own FSL (BET, `fslswapdim`) with FSL 6.0.7 too. FreeSurfer's copy of FLIRT (`flirt.fsl`) and `tkregister2_cmdl`, programs of other licences, are FreeSurfer's own on both sides; the exit status, both streams and every file: `reproduce` 168 the same, 0 different; `fix` 120 the same, 47 different with a notice, 0 without one, 1 by a decision (COMPARE-PASS).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/fslregister_golden.rs`: twenty-three calls that end before FSL's first program, on the inputs of `bbregister`'s golden cases, on every platform: `reproduce` `632cd68463ef9d3fcf334cd80f98baebf117267bb142f87fa93721f4ddf1e2d1` (FreeSurfer's program on the same inputs: `golden.py`), `fix` `5db123ec10c33f1b6b0ec78ff5720bc089cdc8f3e58dcd60c23682cb66b2e63c`.

## Memory

`tests/parity/test_memory_peak.py` (`FREESURFER_CORTEX_CASES`, ds000005 sub-01, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- `fslregister` (reproduce): larmorx 300.4 MiB, FreeSurfer 300.5 MiB.
- `fslregister` (fix): larmorx 300.8 MiB, FreeSurfer 300.5 MiB.

## Defects

FS-2234 to FS-2236, and those of all scripts (FS-1274, FS-1277, FS-1278) (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-bbregister.md`).
