# Parity: FreeSurfer's mris_topo_fixer: the clean room

**All cases agree.** 10 cases on the `standard` tier: 10 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_topo_fixer (the clean room, crates/larmorx-fs-topology)
- **Reference:** FreeSurfer 8.2.0's mris_topo_fixer, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-28 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-topo-fixer --tier standard`
- **Original programs:** 229 runs: 0 from the oracle cache, 229 run (229 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 98 chosen lines and seeded ones of every option on small made subjects; the whole call on three hemispheres of recorded heads, on one and on four threads.

## Thresholds

| Quantity | Requirement |
|---|---|
| made subjects: exit status, standard output, standard error, every file | identical with `reproduce`; by default identical, or the specification's answer with the defect named |
| recorded heads: every line and file but the corrected surface, whose faces too | identical |
| recorded heads: the corrected surface's vertices | within 1e-05 mm (two last digits) |
| recorded heads: how many of the patches that were tried cut themselves | 2 in 1,000 patches |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 5 | 5 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 3 | 3 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (e41712cad085) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |

## Notes

The clean room was written from `specs/mris_topo_fixer.md`, the library's texts and runs of FreeSurfer's program; what the specification left open was found from outside. The minutes in the line `topology fixing took` are hidden. `-V`, `-verbose` and `-verbose_low` are options of debugging, by which FreeSurfer's programs may print their licence file: they are compared with nothing.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `lines-usage` | pass | 2/2 | no words, versions, what is not there, options that lack a value, that are unknown or end the program |
| `lines-checks` | pass | 2/2 | surfaces that cannot be corrected: holes, pieces, faces that cut each other; those that are whole |
| `lines-search` | pass | 2/2 | how loops are looked for and patches judged: the options one after the other |
| `lines-one` | pass | 2/2 | one defect alone, by its number, or none |
| `lines-written` | pass | 2/2 | what is written, under which name |
| `lines-random-smoke` | pass | 2/2 | 8 lines drawn with volumes made for them |
| `lines-random-standard` | pass | 2/2 | 120 lines drawn with volumes made for them |
| `head-ds005454-sub-16-classic-lh` | pass | 10/10 | recon-all's call with -use-new-fixer on a recorded head's lh surface |
| `head-ds005454-sub-16-classic-rh` | pass | 10/10 | recon-all's call with -use-new-fixer on a recorded head's rh surface |
| `head-ds000005-sub-01-classic-lh` | pass | 10/10 | recon-all's call with -use-new-fixer on a recorded head's lh surface |
