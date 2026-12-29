# Parity: FreeSurfer's mris_topo_fixer: the clean room

**All cases agree.** 19 cases on the `standard` tier: 19 pass, 0 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_topo_fixer (the clean room, crates/larmorx-fs-topology)
- **Reference:** FreeSurfer 8.2.0's mris_topo_fixer, run beside larmorx in a folder made for the case
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-29 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-topo-fixer --tier standard`
- **Original programs:** 257 runs: 0 from the oracle cache, 257 run (257 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Compared:** 118 chosen lines and seeded ones of every option on small made subjects; on recorded heads recon-all's call (three hemispheres), one loop from one seed at every hole of every defect (five hemispheres), and two hemispheres made uneven with other options, on one and on four threads.

## Thresholds

| Quantity | Requirement |
|---|---|
| made subjects: exit status, standard output, standard error, every file | identical with `reproduce`; by default identical, or the specification's answer with the defect named |
| recorded heads, as they are and made uneven: exit status, every line, every file, the corrected surface | identical, on one thread with `reproduce` and on four by default |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| lines | 6 | 6 | 0 | 0 | 0 |
| random | 2 | 2 | 0 | 0 | 0 |
| recorded | 11 | 11 | 0 | 0 | 0 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (c0b652bd9ffb) |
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
| `lines-knots` | pass | 2/2 | one defect with many handles and holes, others in it; a face of the sphere in more than 10,000 voxels |
| `lines-written` | pass | 2/2 | what is written, under which name |
| `lines-random-smoke` | pass | 2/2 | 8 lines drawn with volumes made for them |
| `lines-random-standard` | pass | 2/2 | 120 lines drawn with volumes made for them |
| `head-ds005454-sub-16-classic-lh` | pass | 8/8 | recon-all's call with -use-new-fixer on a recorded head's lh surface |
| `head-ds005454-sub-16-classic-rh` | pass | 8/8 | recon-all's call with -use-new-fixer on a recorded head's rh surface |
| `head-ds000005-sub-01-classic-lh` | pass | 8/8 | recon-all's call with -use-new-fixer on a recorded head's lh surface |
| `loops-ds000256-sub-CTS203-classic-t2pial-lh` | pass | 8/8 | one loop from one seed at every hole of every defect of a recorded head's lh surface |
| `loops-ds000256-sub-CTS203-classic-t2pial-rh` | pass | 8/8 | one loop from one seed at every hole of every defect of a recorded head's rh surface |
| `loops-ds005003-sub-RS001-classic-lh` | pass | 8/8 | one loop from one seed at every hole of every defect of a recorded head's lh surface |
| `loops-ds004173-sub-603309-classic-lh` | pass | 8/8 | one loop from one seed at every hole of every defect of a recorded head's lh surface |
| `loops-ds004173-sub-603309-classic-rh` | pass | 8/8 | one loop from one seed at every hole of every defect of a recorded head's rh surface |
| `uncut-ds000256-sub-CTS203-classic-t2pial-rh-7` | pass | 8/8 | a hole where the loop from the seed cannot be cut: the defect stays |
| `uneven-ds004173-sub-603309-classic-lh` | pass | 8/8 | a recorded head's lh surface moved by 0.02 mm, its brain image uneven: -minimal -seed 35 |
| `uneven-ds002422-sub-02-classic-rh` | pass | 8/8 | a recorded head's rh surface moved by 0.02 mm, its brain image uneven: -pct .05 -nmin 5 -seed 33 |
