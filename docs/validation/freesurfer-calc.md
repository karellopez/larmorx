# Parity: FreeSurfer mris_calc: the clean room

**All cases agree.** 28 cases on the `standard` tier: 28 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_calc (the clean room, crates/larmorx-fs-volumes)
- **Reference:** FreeSurfer 8.2.0's mris_calc, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-29 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-calc --tier standard`
- **Original programs:** 3508 runs: 0 from the oracle cache, 3508 run (3508 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 745 chosen lines (every action on volumes, curvature files and numbers, with values that are no numbers, infinite and tiny; the statistics, labels, output names and failures), seeded inputs with seeded actions, and the scripts' calls on 12 recordings: exit status, both streams and every file written.

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the files written | identical with `reproduce` |
| the default | identical but for FS-01's byte 0, or the spec's answer with the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 9 | 9 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 17 | 17 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (67764474e085) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mris_calc.md` and runs of FreeSurfer's program.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `messages` | pass | 2/2 | the command line: the help, versions, unknown options and missing names |
| `two` | pass | 2/2 | every action of two values, on volumes, curvature files and numbers |
| `one` | pass | 2/2 | every action of one value |
| `statistics` | pass | 2/2 | the statistics and the values as text |
| `numbers` | pass | 2/2 | numbers and names that look like them |
| `label` | pass | 2/2 | inside a label |
| `output` | pass | 2/2 | the output's name and type |
| `inputs` | pass | 2/2 | every kind of input, sizes and types that do not go together |
| `gifti` | pass | 2/2 | GIFTI's files, read and written |
| `random-smoke` | pass | 2/2 | 80 lines drawn with volumes made for them |
| `random-standard` | pass | 2/2 | 2500 lines drawn with volumes made for them |
| `calls-ds000005-sub-01-classic` | pass | 12/12 | the scripts' calls on a recorded head |
| `calls-ds000005-sub-01-v8` | pass | 12/12 | the scripts' calls on a recorded head |
| `calls-ds000114-sub-01-classic-base` | pass | 12/12 | the scripts' calls on a recorded head |
| `calls-ds000114-sub-01-classic-long` | pass | 12/12 | the scripts' calls on a recorded head |
| `calls-ds000114-sub-01-classic-tp1` | pass | 12/12 | the scripts' calls on a recorded head |
| `calls-ds000114-sub-01-classic-tp2` | pass | 12/12 | the scripts' calls on a recorded head |
| `calls-ds000228-sub-pixar008-classic` | pass | 12/12 | the scripts' calls on a recorded head |
| `calls-ds000228-sub-pixar008-v8` | pass | 12/12 | the scripts' calls on a recorded head |
| `calls-ds000256-sub-CTS203-classic-t2pial` | pass | 12/12 | the scripts' calls on a recorded head |
| `calls-ds002422-sub-02-classic` | pass | 12/12 | the scripts' calls on a recorded head |
| `calls-ds002422-sub-02-v8` | pass | 12/12 | the scripts' calls on a recorded head |
| `calls-ds004173-sub-603309-classic` | pass | 12/12 | the scripts' calls on a recorded head |
| `calls-ds004173-sub-603309-v8` | pass | 12/12 | the scripts' calls on a recorded head |
| `calls-ds005003-sub-RS001-classic` | pass | 12/12 | the scripts' calls on a recorded head |
| `calls-ds005003-sub-RS001-v8` | pass | 12/12 | the scripts' calls on a recorded head |
| `calls-ds005454-sub-16-classic` | pass | 12/12 | the scripts' calls on a recorded head |
| `calls-ds005454-sub-16-v8` | pass | 12/12 | the scripts' calls on a recorded head |
