# Parity: FreeSurfer recon-all: the clean room of the script itself

**All cases agree.** 110 cases on the `standard` tier: 110 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer recon-all (the clean room, crates/larmorx-fs-recon)
- **Reference:** FreeSurfer 8.2.0's script, with small stand-ins in the place of the programs, in a folder and a /tmp of its own
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-30 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-recon-all-clean-room --tier standard`
- **Original programs:** 0 runs: 0 from the oracle cache, 0 run; cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 1482 chosen calls (every flag alone and after `-all`, the checks and their messages, new and finished subjects, second runs, failures of programs, a base and its time points) and drawn ones: the exit status, both streams, every program's call with its folder and threads, every file, the records in `scripts/`; and the lists of commands of every recorded classic head.
**Refused by larmorx** before anything runs: FreeSurfer 8's own stream and its neural networks (`--implementation replica` runs them), and the few programs that have no clean room yet (FSL's motion correction, `-deface`, `-gcut` ...).

## Thresholds

| Quantity | Requirement |
|---|---|
| exit status, standard output, standard error, the programs' calls, the files | identical with `reproduce` |
| the default | identical, or the defect named |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| calls | 85 | 85 | 0 | 0 | 0 |
| random | 10 | 10 | 0 | 0 | 0 |
| recorded | 15 | 15 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (a1b4abda272d) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/recon-all.md`, its second part and runs of FreeSurfer's script, which was never opened.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `b` | pass | 2/2 | 3 calls of the group b |
| `alone-01` | pass | 2/2 | 20 calls of the group alone |
| `alone-02` | pass | 2/2 | 20 calls of the group alone |
| `alone-03` | pass | 2/2 | 20 calls of the group alone |
| `alone-04` | pass | 2/2 | 20 calls of the group alone |
| `alone-05` | pass | 2/2 | 20 calls of the group alone |
| `alone-06` | pass | 2/2 | 20 calls of the group alone |
| `alone-07` | pass | 2/2 | 20 calls of the group alone |
| `alone-08` | pass | 2/2 | 20 calls of the group alone |
| `alone-09` | pass | 2/2 | 20 calls of the group alone |
| `alone-10` | pass | 2/2 | 20 calls of the group alone |
| `alone-11` | pass | 2/2 | 20 calls of the group alone |
| `alone-12` | pass | 2/2 | 20 calls of the group alone |
| `alone-13` | pass | 2/2 | 20 calls of the group alone |
| `alone-14` | pass | 2/2 | 20 calls of the group alone |
| `alone-15` | pass | 2/2 | 20 calls of the group alone |
| `alone-16` | pass | 2/2 | 18 calls of the group alone |
| `all2-01` | pass | 2/2 | 20 calls of the group all2 |
| `all2-02` | pass | 2/2 | 20 calls of the group all2 |
| `all2-03` | pass | 2/2 | 20 calls of the group all2 |
| `all2-04` | pass | 2/2 | 20 calls of the group all2 |
| `all2-05` | pass | 2/2 | 20 calls of the group all2 |
| `all2-06` | pass | 2/2 | 20 calls of the group all2 |
| `all2-07` | pass | 2/2 | 20 calls of the group all2 |
| `all2-08` | pass | 2/2 | 20 calls of the group all2 |
| `all2-09` | pass | 2/2 | 20 calls of the group all2 |
| `all2-10` | pass | 2/2 | 20 calls of the group all2 |
| `all2-11` | pass | 2/2 | 20 calls of the group all2 |
| `all2-12` | pass | 2/2 | 20 calls of the group all2 |
| `all2-13` | pass | 2/2 | 20 calls of the group all2 |
| `all2-14` | pass | 2/2 | 20 calls of the group all2 |
| `all2-15` | pass | 2/2 | 16 calls of the group all2 |
| `p3-01` | pass | 2/2 | 20 calls of the group p3 |
| `p3-02` | pass | 2/2 | 6 calls of the group p3 |
| `p4` | pass | 2/2 | 7 calls of the group p4 |
| `p5` | pass | 2/2 | 17 calls of the group p5 |
| `p6` | pass | 2/2 | 12 calls of the group p6 |
| `p7-01` | pass | 2/2 | 20 calls of the group p7 |
| `p7-02` | pass | 2/2 | 20 calls of the group p7 |
| `p7-03` | pass | 2/2 | 7 calls of the group p7 |
| `p8-01` | pass | 2/2 | 20 calls of the group p8 |
| `p8-02` | pass | 2/2 | 2 calls of the group p8 |
| `p9` | pass | 2/2 | 13 calls of the group p9 |
| `age-01` | pass | 2/2 | 20 calls of the group age |
| `age-02` | pass | 2/2 | 20 calls of the group age |
| `age-03` | pass | 2/2 | 20 calls of the group age |
| `rec` | pass | 2/2 | 10 calls of the group rec |
| `ref-01` | pass | 2/2 | 20 calls of the group ref |
| `ref-02` | pass | 2/2 | 20 calls of the group ref |
| `ref-03` | pass | 2/2 | 15 calls of the group ref |
| `isr` | pass | 2/2 | 7 calls of the group isr |
| `fov` | pass | 2/2 | 15 calls of the group fov |
| `t2` | pass | 2/2 | 3 calls of the group t2 |
| `rare-01` | pass | 2/2 | 20 calls of the group rare |
| `rare-02` | pass | 2/2 | 10 calls of the group rare |
| `batch-01` | pass | 2/2 | 20 calls of the group batch |
| `batch-02` | pass | 2/2 | 20 calls of the group batch |
| `batch-03` | pass | 2/2 | 20 calls of the group batch |
| `batch-04` | pass | 2/2 | 5 calls of the group batch |
| `edits-01` | pass | 2/2 | 20 calls of the group edits |
| `edits-02` | pass | 2/2 | 15 calls of the group edits |
| `flags-01` | pass | 2/2 | 20 calls of the group flags |
| `flags-02` | pass | 2/2 | 20 calls of the group flags |
| `flags-03` | pass | 2/2 | 20 calls of the group flags |
| `flags-04` | pass | 2/2 | 20 calls of the group flags |
| `flags-05` | pass | 2/2 | 20 calls of the group flags |
| `flags-06` | pass | 2/2 | 20 calls of the group flags |
| `flags-07` | pass | 2/2 | 20 calls of the group flags |
| `flags-08` | pass | 2/2 | 20 calls of the group flags |
| `flags-09` | pass | 2/2 | 20 calls of the group flags |
| `flags-10` | pass | 2/2 | 20 calls of the group flags |
| `flags-11` | pass | 2/2 | 20 calls of the group flags |
| `flags-12` | pass | 2/2 | 20 calls of the group flags |
| `flags-13` | pass | 2/2 | 20 calls of the group flags |
| `flags-14` | pass | 2/2 | 20 calls of the group flags |
| `flags-15` | pass | 2/2 | 20 calls of the group flags |
| `flags-16` | pass | 2/2 | 20 calls of the group flags |
| `flags-17` | pass | 2/2 | 20 calls of the group flags |
| `flags-18` | pass | 2/2 | 20 calls of the group flags |
| `flags-19` | pass | 2/2 | 20 calls of the group flags |
| `flags-20` | pass | 2/2 | 20 calls of the group flags |
| `flags-21` | pass | 2/2 | 7 calls of the group flags |
| `restart-01` | pass | 2/2 | 20 calls of the group restart |
| `restart-02` | pass | 2/2 | 9 calls of the group restart |
| `motion` | pass | 2/2 | 5 calls of the group motion |
| `recorded-ds000005-sub-01-classic` | pass | 2/2 | the list of commands of a recorded head |
| `recorded-ds000005-sub-01-classic-1thread` | pass | 2/2 | the list of commands of a recorded head |
| `recorded-ds000114-sub-01-classic-tp1` | pass | 2/2 | the list of commands of a recorded head |
| `recorded-ds000114-sub-01-classic-tp2` | pass | 2/2 | the list of commands of a recorded head |
| `recorded-ds000228-sub-pixar008-classic` | pass | 2/2 | the list of commands of a recorded head |
| `recorded-ds000228-sub-pixar008-classic-1thread` | pass | 2/2 | the list of commands of a recorded head |
| `recorded-ds000256-sub-CTS203-classic-t2pial` | pass | 2/2 | the list of commands of a recorded head |
| `recorded-ds002422-sub-02-classic` | pass | 2/2 | the list of commands of a recorded head |
| `recorded-ds002422-sub-02-classic-1thread` | pass | 2/2 | the list of commands of a recorded head |
| `recorded-ds004173-sub-603309-classic` | pass | 2/2 | the list of commands of a recorded head |
| `recorded-ds004173-sub-603309-classic-1thread` | pass | 2/2 | the list of commands of a recorded head |
| `recorded-ds005003-sub-RS001-classic` | pass | 2/2 | the list of commands of a recorded head |
| `recorded-ds005003-sub-RS001-classic-1thread` | pass | 2/2 | the list of commands of a recorded head |
| `recorded-ds005454-sub-16-classic` | pass | 2/2 | the list of commands of a recorded head |
| `recorded-ds005454-sub-16-classic-1thread` | pass | 2/2 | the list of commands of a recorded head |
| `random-standard-cross-1` | pass | 2/2 | 25 calls of a subject drawn |
| `random-standard-cross-2` | pass | 2/2 | 25 calls of a subject drawn |
| `random-standard-cross-3` | pass | 2/2 | 25 calls of a subject drawn |
| `random-standard-cross-4` | pass | 2/2 | 25 calls of a subject drawn |
| `random-standard-cross-5` | pass | 2/2 | 25 calls of a subject drawn |
| `random-standard-long-1` | pass | 2/2 | 25 calls of a base or a longitudinal subject drawn |
| `random-standard-long-2` | pass | 2/2 | 25 calls of a base or a longitudinal subject drawn |
| `random-standard-long-3` | pass | 2/2 | 25 calls of a base or a longitudinal subject drawn |
| `random-standard-long-4` | pass | 2/2 | 25 calls of a base or a longitudinal subject drawn |
| `random-standard-long-5` | pass | 2/2 | 25 calls of a base or a longitudinal subject drawn |
