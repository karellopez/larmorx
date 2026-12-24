# Parity: FreeSurfer mri_ca_register: the clean room

**All cases agree.** 53 cases on the `standard` tier: 40 pass, 0 rejected by both, 13 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_ca_register (the clean room, crates/larmorx-fs-atlas)
- **Reference:** FreeSurfer 8.2.0's mri_ca_register, on the same input (oracle cache)
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-mri-ca-register-clean-room --tier standard`
- **Original programs:** 37 runs: 35 from the oracle cache, 2 run; cache `<workspace>/oracles/cache`, mode `use`

**The trial** (tag r45, the program at commit 506ad8317): each head's seven runs against FreeSurfer's runs on the same inputs, the means over the seven; in brackets the limit from FreeSurfer's own spread (how far its morphs move when the input's voxels change by one unit, at 95 %). The last column counts the structures whose overlap or volume is outside that spread on this head: the rule allows eleven on a head, because so many checks at 95 % miss now and then by chance, and none on four heads or more:

| Head | Displacement in the brain, mean (mm) | 95th percentile (mm) | Voxels with the same label | Structures outside |
|---|---|---|---|---|
| ds000005-sub-01 | 0.4216 (0.6338) | 1.207 (1.667) | 99.783 % | 3 of 35 |
| ds000228-sub-pixar008 | 0.3994 (0.5806) | 1.359 (2.121) | 99.794 % | 5 of 36 |
| ds002422-sub-02 | 0.4522 (0.7455) | 1.465 (2.627) | 99.614 % | 1 of 36 |
| ds004173-sub-603309 | 0.4123 (0.8225) | 1.109 (2.313) | 99.664 % | 1 of 36 |
| ds005003-sub-RS001 | 0.6564 (0.8744) | 1.949 (2.685) | 99.507 % | 3 of 36 |
| ds005454-sub-16 | 0.4055 (0.4349) | 1.071 (1.19) | 99.759 % | 3 of 36 |

**Time** (ds000005-sub-01, recon-all's call; 2026-12-22, FreeSurfer's program and the clean room in turns with the same number of threads, medians of three runs, one run at one thread, on a machine that other jobs were using; the clean room's build is an earlier one, 63c05b39, not timed against FreeSurfer's program since: the present build took 457 s where the build just before its speed changes, 24b713d5, took 889 s, both run at the same time on four threads): at 1 thread FreeSurfer 158 min, larmorx 22.5 min, 7.0 times as fast; at 4 threads FreeSurfer 64 min, larmorx 5.3 min, 12.0 times as fast; at 8 threads FreeSurfer 54 min, larmorx 3.4 min, 15.6 times as fast.

## Thresholds

| Quantity | Requirement |
|---|---|
| displacement of the morph in the brain, mean of a head's seven runs | within the average of FreeSurfer's own runs on moved voxels plus a 95 % margin on at least four of the six heads, within the wide margin (99.95 %) on every head |
| each structure's overlap (Dice) and volume in mri_ca_label's labels, the same means | within FreeSurfer's own spread, at most 11 structures of a head outside, none on four heads or more |
| each run | the file's fixed fields FreeSurfer's, no folded node, the messages' forms FreeSurfer's |
| the first steps' energies | FreeSurfer's to 3 parts in 10,000 |
| the path (fixed steps, five searched steps, one unsmoothed step) | FreeSurfer's morph, node by node: 1e-4 voxel on average (its file keeps 1e-5 to 5e-5), 1e-3 for 99.99 % of the nodes, 0.05 at most |
| the inverse of a morph (-invert-and-save) | FreeSurfer's file and output, bytes |
| the command line | FreeSurfer's exit status and output, bytes (with --upstream-defects reproduce) |
| threads | identical files at 1, 2, 3 and 8 threads |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| command | 23 | 10 | 0 | 13 | 0 |
| inverse | 3 | 3 | 0 | 0 | 0 |
| path | 11 | 11 | 0 | 0 | 0 |
| program | 1 | 1 | 0 | 0 | 0 |
| steps | 6 | 6 | 0 | 0 | 0 |
| threads | 1 | 1 | 0 | 0 | 0 |
| trial | 8 | 8 | 0 | 0 | 0 |

## Expected divergences

| Case | Reason |
|---|---|
| `dt-missing` | FS-271: an option without its number ends the program with a message; FreeSurfer crashes |
| `mask-missing` | FS-271: an option without its file ends the program with a message; FreeSurfer goes on with (null) |
| `t-missing` | FS-271: an option without its file ends the program with a message; FreeSurfer crashes |
| `l-one-argument` | FS-271: an option without its second file ends the program with a message; FreeSurfer goes on with (null) |
| `t-unreadable` | FS-01: no NUL byte after an error's text |
| `t-ras2ras` | FS-01: no NUL byte after an error's text |
| `input-missing` | FS-01: no NUL byte after an error's text |
| `mask-unreadable` | FS-01: no NUL byte after an error's text |
| `atlas-missing` | FS-01: no NUL byte after an error's text |
| `two-inputs` | FS-01: no NUL byte after an error's text |
| `diag-unmade` | FS-01: no NUL byte after an error's text |
| `insert-21` | FS-01: no NUL byte after an error's text |
| `ri-101` | FS-273: more than 100 -ri files end the program with a message; FreeSurfer writes past its table |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (1317f8ec2c4b) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |
| nibabel | 5.4.2 |

## Notes

A program-level clean room: it is judged on the whole program's outputs, not bit for bit. The rule (`specs/freesurfer-mri-ca-register.md` §6.3) was decided by the user before the trial; the runs and the earlier trials: `validation/investigations/freesurfer-cleanroom-careg/README.md`. The replica will be in `larmorx-freesurfer`.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `trial-ds000005-sub-01` | pass | 8/8 | recon-all's call on seven inputs, the labels made from its morphs |
| `trial-ds000228-sub-pixar008` | pass | 8/8 | recon-all's call on seven inputs, the labels made from its morphs |
| `trial-ds002422-sub-02` | pass | 8/8 | recon-all's call on seven inputs, the labels made from its morphs |
| `trial-ds004173-sub-603309` | pass | 8/8 | recon-all's call on seven inputs, the labels made from its morphs |
| `trial-ds005003-sub-RS001` | pass | 8/8 | recon-all's call on seven inputs, the labels made from its morphs |
| `trial-ds005454-sub-16` | pass | 8/8 | recon-all's call on seven inputs, the labels made from its morphs |
| `trial-whole` | pass | 7/7 | the rule over the six heads (specs/freesurfer-mri-ca-register.md §6.3) |
| `trial-labels` | pass | 3/3 | the labels of the trial's runs: which program made them, and the two compared |
| `program-ds000005-sub-01` | pass | 3/3 | recon-all's call through larmorx: the trial's morph |
| `steps-ds000005-sub-01` | pass | 7/7 | one step per registration, recon-all's other settings |
| `steps-ds000228-sub-pixar008` | pass | 7/7 | one step per registration, recon-all's other settings |
| `steps-ds002422-sub-02` | pass | 7/7 | one step per registration, recon-all's other settings |
| `steps-ds004173-sub-603309` | pass | 7/7 | one step per registration, recon-all's other settings |
| `steps-ds005003-sub-RS001` | pass | 7/7 | one step per registration, recon-all's other settings |
| `steps-ds005454-sub-16` | pass | 7/7 | one step per registration, recon-all's other settings |
| `path-schedule` | pass | 9/9 | the whole schedule in fixed steps: four registrations, six levels, two blurs, the renormalised atlas |
| `path-label-momentum` | pass | 9/9 | twelve momentum steps with the label term, twelve without |
| `path-large-steps` | pass | 9/9 | steps twenty times larger on two levels |
| `path-unfolding` | pass | 9/9 | folds allowed, five of them removed |
| `path-searched` | pass | 9/9 | five searched steps in each of the four registrations |
| `path-directions-ds000005-sub-01` | pass | 9/9 | one unsmoothed step: every node's direction, the label term's 731 among them |
| `path-directions-ds000228-sub-pixar008` | pass | 9/9 | one unsmoothed step: every node's direction, the label term's 731 among them |
| `path-directions-ds002422-sub-02` | pass | 9/9 | one unsmoothed step: every node's direction, the label term's 731 among them |
| `path-directions-ds004173-sub-603309` | pass | 9/9 | one unsmoothed step: every node's direction, the label term's 731 among them |
| `path-directions-ds005003-sub-RS001` | pass | 9/9 | one unsmoothed step: every node's direction, the label term's 731 among them |
| `path-directions-ds005454-sub-16` | pass | 9/9 | one unsmoothed step: every node's direction, the label term's 731 among them |
| `no-arguments` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: no-arguments |
| `help-letter` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: help-letter |
| `usage-letter` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: usage-letter |
| `question` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: question |
| `double-dash-help` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: double-dash-help |
| `unknown` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: unknown |
| `version` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: version |
| `letter-of-unknown` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: letter-of-unknown |
| `dt-missing` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: dt-missing |
| `mask-missing` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: mask-missing |
| `t-missing` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: t-missing |
| `l-one-argument` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: l-one-argument |
| `t-unreadable` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: t-unreadable |
| `t-ras2ras` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: t-ras2ras |
| `input-missing` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: input-missing |
| `mask-unreadable` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: mask-unreadable |
| `atlas-missing` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: atlas-missing |
| `two-inputs` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: two-inputs |
| `diag-unmade` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: diag-unmade |
| `insert-21` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: insert-21 |
| `ri-101` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: ri-101 |
| `invert-missing` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: invert-missing |
| `options-only` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: options-only |
| `inverse` | pass | 4/4 | a morph of 32³ nodes on 64³ voxels |
| `inverse-past-the-faces` | pass | 4/4 | the same spread out: a third of its nodes past the volume's faces |
| `inverse-compressed` | pass | 4/4 | the same, written compressed |
| `threads` | pass | 6/6 | 1, 2, 3 and 8 threads; the Python function |
