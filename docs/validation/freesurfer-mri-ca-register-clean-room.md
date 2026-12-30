# Parity: FreeSurfer mri_ca_register: the clean room

**All cases agree.** 195 cases on the `standard` tier: 142 pass, 1 rejected by both, 52 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_ca_register (the clean room, crates/larmorx-fs-atlas)
- **Reference:** FreeSurfer 8.2.0's mri_ca_register, on the same input (oracle cache)
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-30 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-mri-ca-register-clean-room --tier standard`
- **Original programs:** 166 runs: 159 from the oracle cache, 7 run; cache `<workspace>/oracles/cache`, mode `use`

**The trial** (tag r51, the program at commit abd24b5ed): each head's seven runs against FreeSurfer's runs on the same inputs, the means over the seven; in brackets the limit from FreeSurfer's own spread (how far its morphs move when the input's voxels change by one unit, at 95 %). The column before the last counts the structures whose overlap or volume is outside that spread on this head: the rule allows eleven on a head, because so many checks at 95 % miss now and then by chance, and none on four heads or more. The last column: how many of the seven morphs are FreeSurfer's to the last bit of every node when the same call is made with `--upstream-defects reproduce` (trial r51e, commit abd24b5ed):

| Head | Displacement in the brain, mean (mm) | 95th percentile (mm) | Voxels with the same label | Structures outside | With `reproduce`: morphs the same |
|---|---|---|---|---|---|
| ds000005-sub-01 | 0.4252 (0.6338) | 1.2 (1.667) | 99.782 % | 1 of 35 | 7 of 7 |
| ds000228-sub-pixar008 | 0.4109 (0.5806) | 1.534 (2.121) | 99.798 % | 4 of 36 | 7 of 7 |
| ds002422-sub-02 | 0.4745 (0.7455) | 1.612 (2.627) | 99.612 % | 1 of 36 | 7 of 7 |
| ds004173-sub-603309 | 0.4548 (0.8225) | 1.219 (2.313) | 99.629 % | 1 of 36 | 5 of 7 |
| ds005003-sub-RS001 | 0.548 (0.8744) | 1.7 (2.685) | 99.563 % | 1 of 36 | 7 of 7 |
| ds005454-sub-16 | 0.3183 (0.4349) | 0.858 (1.19) | 99.789 % | 1 of 36 | 7 of 7 |

**Time** (ds000005-sub-01, recon-all's call; 2026-12-22, FreeSurfer's program and the clean room in turns with the same number of threads, medians of three runs, one run at one thread, on a machine that other jobs were using; the clean room's build is an earlier one, 63c05b39, not timed against FreeSurfer's program since: the present build took 457 s where the build just before its speed changes, 24b713d5, took 889 s, both run at the same time on four threads): at 1 thread FreeSurfer 158 min, larmorx 22.5 min, 7.0 times as fast; at 4 threads FreeSurfer 64 min, larmorx 5.3 min, 12.0 times as fast; at 8 threads FreeSurfer 54 min, larmorx 3.4 min, 15.6 times as fast.

## Thresholds

| Quantity | Requirement |
|---|---|
| displacement of the morph in the brain, mean of a head's seven runs | within the average of FreeSurfer's own runs on moved voxels plus a 95 % margin on at least four of the six heads, within the wide margin (99.95 %) on every head |
| each structure's overlap (Dice) and volume in mri_ca_label's labels, the same means | within FreeSurfer's own spread, at most 11 structures of a head outside, none on four heads or more |
| each run | the file's fixed fields FreeSurfer's, no folded node, the messages' forms FreeSurfer's |
| the first steps' energies | FreeSurfer's to 3 parts in 10,000 |
| the path (fixed steps, five searched steps, one unsmoothed step) | with --upstream-defects reproduce FreeSurfer's morph, every node to the last bit; by default a node within 0.001 voxel of FreeSurfer's on average where the steps have a fixed size |
| the options recon-all does not use, on small data (--upstream-defects reproduce) | FreeSurfer's exit status, output and files, bytes; in the cases that `small.py`'s `LAST` names the morph's nodes to a last place or two of single precision |
| the inverse of a morph (-invert-and-save) | FreeSurfer's file and output, bytes |
| the command line | FreeSurfer's exit status and output, bytes (with --upstream-defects reproduce) |
| threads | identical files at 1, 2, 3 and 8 threads |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| command | 22 | 10 | 0 | 12 | 0 |
| difftest | 13 | 8 | 1 | 4 | 0 |
| inverse | 3 | 3 | 0 | 0 | 0 |
| path | 11 | 11 | 0 | 0 | 0 |
| program | 1 | 1 | 0 | 0 | 0 |
| small | 130 | 94 | 0 | 36 | 0 |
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
| `insert-21` | FS-01: no NUL byte after an error's text |
| `ri-101` | FS-273: more than 100 -ri files end the program with a message; FreeSurfer writes past its table |
| `small-t2-mask` | FS-615: the exterior's voxels are removed; FreeSurfer crashes where a voxel is left |
| `small-t2-mask-missing` | FS-2320: a missing T2 volume is named; FreeSurfer says (null) |
| `small-temporal-lobe-earlier` | FS-2323: the earlier morph is kept; FreeSurfer starts from the temporal lobe's |
| `small-temporal-lobe-earlier-map` | FS-2323: the earlier morph is kept; FreeSurfer starts from the temporal lobe's |
| `small-temporal-lobe-earlier-two` | FS-2323: the earlier morph is kept; FreeSurfer starts from the temporal lobe's |
| `small-temporal-lobe-barrier` | FS-2323: the earlier morph is kept; FreeSurfer starts from the temporal lobe's |
| `small-subjects-histograms` | FS-1354, FS-1355: a label the list has not keeps its means, the first subject counts |
| `small-subjects-histograms-dark` | FS-1354, FS-1355: a label the list has not keeps its means, the first subject counts |
| `small-sequence` | FS-1352: every label of the atlas is looked at; FreeSurfer crashes without a label above 100 |
| `small-sequence-new-given` | FS-2321: the voxels are sorted by the earlier morph; FreeSurfer finds none and scales by 1 |
| `small-map-means` | FS-1352: every label of the atlas is looked at; FreeSurfer crashes without a label above 100 |
| `small-no-bright` | FS-2324: the option ends the program with a message; FreeSurfer always crashes in it |
| `small-aligned-start` | FS-2460: the nodes are drawn to where their structures were found; FreeSurfer loses those places after one step |
| `small-aligned-start-float` | FS-2460: the nodes are drawn to where their structures were found; FreeSurfer loses those places after one step |
| `small-aligned-start-loose` | FS-2460: the nodes are drawn to where their structures were found; FreeSurfer loses those places after one step |
| `small-aligned-start-terms` | FS-2460: the nodes are drawn to where their structures were found; FreeSurfer loses those places after one step |
| `small-aligned-asked-again` | FS-2460: the nodes are drawn to where their structures were found; FreeSurfer loses those places after one step |
| `small-ventricles` | FS-20: the voxels of whole numbers count, so that the ventricles grow; FreeSurfer's histograms stay empty |
| `small-ventricles-none` | FS-20: the voxels of whole numbers count, so that the ventricles grow; FreeSurfer's histograms stay empty |
| `small-ventricles-placed` | FS-20: the voxels of whole numbers count, so that the ventricles grow; FreeSurfer's histograms stay empty |
| `small-ventricles-given` | FS-20: the voxels of whole numbers count, so that the ventricles grow; FreeSurfer's histograms stay empty |
| `small-terms-together` | FS-2327: near the image's faces the slope at the node itself; FreeSurfer takes another place's, or none |
| `small-likelihood` | FS-2327: near the image's faces the slope at the node itself; FreeSurfer takes another place's, or none |
| `small-likelihood-alone` | FS-2327: near the image's faces the slope at the node itself; FreeSurfer takes another place's, or none |
| `small-folds-given` | FS-2465: the border of an earlier morph's grid stays; FreeSurfer draws it inwards when it undoes folds |
| `small-two-aligned` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `small-two-aligned-before` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `small-derivative` | FS-2328: an atlas of derivatives is refused; FreeSurfer goes on with the first image alone, or crashes |
| `small-derivatives` | FS-2328: an atlas of derivatives is refused; FreeSurfer goes on with the first image alone, or crashes |
| `small-derivative-aligned` | FS-2328: an atlas of derivatives is refused; FreeSurfer goes on with the first image alone, or crashes |
| `small-derivatives-of-two` | FS-2328: an atlas of derivatives is refused; FreeSurfer goes on with the first image alone, or crashes |
| `small-two-inserted` | FS-2325: the structure's inputs vary by themselves; FreeSurfer's covariance has no inverse |
| `small-two-inserted-aligned` | FS-2325: the structure's inputs vary by themselves; FreeSurfer's covariance has no inverse |
| `small-another-ending` | FS-2326: a name that is no morph's is refused at once; FreeSurfer registers, writes nothing and ends with status 0 |
| `small-no-folder-volume` | FS-856: a volume that cannot be written gives its status; FreeSurfer's is 0 |
| `small-inverse-another-ending` | FS-2326: a name that is no morph's is refused at once; FreeSurfer registers, writes nothing and ends with status 0 |
| `difftest/inserted-two-aligned` | corrected: FS-2325, FS-2460, FS-279, FS-341 |
| `difftest/lobe-barrier-earlier-morph` | corrected: FS-2323 |
| `difftest/lobe-map-earlier-morph` | corrected: FS-2323 |
| `difftest/subjects-no-resemblance` | corrected: FS-1354, FS-1355 |

## Rejected by both

| Case | What it tests | Errors |
|---|---|---|
| `difftest/likelihoods-and-points` | -LIKELIHOOD of two images ends the program after -TWM's points are written | exit 253: error: vector-based likelihood not written yet |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (8ac941573e7d) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |
| nibabel | 5.4.2 |

## Notes

A program-level clean room, judged on the whole program's outputs by a rule that the user decided before the first trial (`specs/freesurfer-mri-ca-register.md` §6.3). By default it goes the quick way, whose sums and roundings are its own (`crates/larmorx-fs-atlas/src/quick/`); with `--upstream-defects reproduce` every number is made as FreeSurfer makes it, and its morphs are FreeSurfer's to the last bit where no rounding late in some 500 steps goes the other way: the table says how often. The runs and the earlier trials: `validation/investigations/freesurfer-cleanroom-careg/README.md`. The replica is the program of `larmorx-freesurfer`.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `trial-ds000005-sub-01` | pass | 9/9 | recon-all's call on seven inputs, the labels made from its morphs |
| `trial-ds000228-sub-pixar008` | pass | 9/9 | recon-all's call on seven inputs, the labels made from its morphs |
| `trial-ds002422-sub-02` | pass | 9/9 | recon-all's call on seven inputs, the labels made from its morphs |
| `trial-ds004173-sub-603309` | pass | 9/9 | recon-all's call on seven inputs, the labels made from its morphs |
| `trial-ds005003-sub-RS001` | pass | 9/9 | recon-all's call on seven inputs, the labels made from its morphs |
| `trial-ds005454-sub-16` | pass | 9/9 | recon-all's call on seven inputs, the labels made from its morphs |
| `trial-whole` | pass | 7/7 | the rule over the six heads (specs/freesurfer-mri-ca-register.md §6.3) |
| `trial-labels` | pass | 3/3 | the labels of the trial's runs: which program made them, and the two compared |
| `program-ds000005-sub-01` | pass | 3/3 | recon-all's call through larmorx: the trial's morph |
| `steps-ds000005-sub-01` | pass | 7/7 | one step per registration, recon-all's other settings |
| `steps-ds000228-sub-pixar008` | pass | 7/7 | one step per registration, recon-all's other settings |
| `steps-ds002422-sub-02` | pass | 7/7 | one step per registration, recon-all's other settings |
| `steps-ds004173-sub-603309` | pass | 7/7 | one step per registration, recon-all's other settings |
| `steps-ds005003-sub-RS001` | pass | 7/7 | one step per registration, recon-all's other settings |
| `steps-ds005454-sub-16` | pass | 7/7 | one step per registration, recon-all's other settings |
| `path-schedule` | pass | 11/11 | the whole schedule in fixed steps: four registrations, six levels, two blurs, the renormalised atlas |
| `path-label-momentum` | pass | 11/11 | twelve momentum steps with the label term, twelve without |
| `path-large-steps` | pass | 11/11 | steps twenty times larger on two levels |
| `path-unfolding` | pass | 11/11 | folds allowed, five of them removed |
| `path-searched` | pass | 11/11 | five searched steps in each of the four registrations |
| `path-directions-ds000005-sub-01` | pass | 11/11 | one unsmoothed step: every node's direction, the label term's 731 among them |
| `path-directions-ds000228-sub-pixar008` | pass | 11/11 | one unsmoothed step: every node's direction, the label term's 731 among them |
| `path-directions-ds002422-sub-02` | pass | 11/11 | one unsmoothed step: every node's direction, the label term's 731 among them |
| `path-directions-ds004173-sub-603309` | pass | 11/11 | one unsmoothed step: every node's direction, the label term's 731 among them |
| `path-directions-ds005003-sub-RS001` | pass | 11/11 | one unsmoothed step: every node's direction, the label term's 731 among them |
| `path-directions-ds005454-sub-16` | pass | 11/11 | one unsmoothed step: every node's direction, the label term's 731 among them |
| `no-arguments` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: no-arguments |
| `help-letter` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: help-letter |
| `usage-letter` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: usage-letter |
| `question` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: question |
| `double-dash-help` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: double-dash-help |
| `unknown` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: unknown |
| `version` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: version |
| `letter-of-unknown` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: letter-of-unknown |
| `dt-missing` | expected-divergence | 1/2 | specs/freesurfer-mri-ca-register.md §6.6: dt-missing |
| `mask-missing` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: mask-missing |
| `t-missing` | expected-divergence | 1/2 | specs/freesurfer-mri-ca-register.md §6.6: t-missing |
| `l-one-argument` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: l-one-argument |
| `t-unreadable` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: t-unreadable |
| `t-ras2ras` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: t-ras2ras |
| `input-missing` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: input-missing |
| `mask-unreadable` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: mask-unreadable |
| `atlas-missing` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: atlas-missing |
| `two-inputs` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: two-inputs |
| `insert-21` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: insert-21 |
| `ri-101` | expected-divergence | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: ri-101 |
| `invert-missing` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: invert-missing |
| `options-only` | pass | 2/2 | specs/freesurfer-mri-ca-register.md §6.6: options-only |
| `small-plain` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -T h.lta h.mgh a.gca o.m3z |
| `small-without-transform` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt h.mgh a.gca o.m3z |
| `small-float-input` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -T h.lta f.mgh a.gca o.m3z |
| `small-short-input` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -T h.lta s.mgh a.gca o.m3z |
| `small-small-input` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -T h.lta small.mgh a.gca o.m3z |
| `small-another-head` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -T h.lta g.mgh a.gca o.m3z |
| `small-mask` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -mask m.mgh -T h.lta h.mgh a.gca o.m3z |
| `small-blur` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -B 1 -T h.lta h.mgh a.gca o.m3z |
| `small-t2-mask` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -VF v.txt -T2MASK h2.mgh 100 -T h.lta h.mgh a.gca o.m3z |
| `small-aseg-mask` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -AMASK k.mgh h2.mgh 100 -T h.lta h.mgh a.gca o.m3z |
| `small-t2-mask-missing` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -T2MASK none.mgh 100 -T h.lta h.mgh a.gca o.m3z |
| `small-ras-transform` | pass | 2/2 | -levels 1 -N 2 -FIXED -T ras.lta h.mgh a.gca o.m3z |
| `small-missing-atlas` | pass | 2/2 | -levels 1 -N 2 -FIXED -T h.lta h.mgh none.gca o.m3z |
| `small-earlier-morph` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -X h.m3z h.mgh a.gca o.m3z |
| `small-longitudinal` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -L h.m3z identity.nofile h.mgh a.gca o.m3z |
| `small-longitudinal-moved` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -L h.m3z h.lta h.mgh a.gca o.m3z |
| `small-longitudinal-ras` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -L h.m3z ras.lta h.mgh a.gca o.m3z |
| `small-longitudinal-aligned` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -levels 2 -align-after -L h.m3z h.lta h.mgh a.gca o.m3z |
| `small-longitudinal-missing` | pass | 2/2 | -levels 1 -N 2 -FIXED -L none.m3z h.lta h.mgh a.gca o.m3z |
| `small-longitudinal-missing-transform` | pass | 2/2 | -levels 1 -N 2 -FIXED -L h.m3z none.lta h.mgh a.gca o.m3z |
| `small-white-matter-first` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -WM -T h.lta h.mgh a.gca o.m3z |
| `small-temporal-lobe` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -TL a.gca -T h.lta h.mgh a.gca o.m3z |
| `small-temporal-lobe-earlier` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -VF v.txt -TL a.gca -L h.m3z identity.nofile h.mgh a.gca o.m3z |
| `small-temporal-lobe-map` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -MAP .5 -TL a.gca -T h.lta h.mgh a.gca o.m3z |
| `small-temporal-lobe-earlier-map` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -MAP .5 -TL a.gca -L h.m3z h.lta h.mgh a.gca o.m3z |
| `small-temporal-lobe-earlier-two` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -TL two.gca -X h.m3z h.mgh h2.mgh two.gca o.m3z |
| `small-temporal-lobe-barrier` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -LL 0 -LABEL 0 -TL a.gca -X h.m3z h.mgh a.gca o.m3z |
| `small-smooth-atlas` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -GSMOOTH 4 -T h.lta h.mgh a.gca o.m3z |
| `small-left-smooth` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -LH -NOCEREBELLUM -GSMOOTH 3 -T h.lta h.mgh a.gca o.m3z |
| `small-right` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -RH -T h.lta h.mgh a.gca o.m3z |
| `small-right-given` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -RH -INSERT 17 100 20 30 30 2 -X h.m3z h.mgh a.gca o.m3z |
| `small-own-variances` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -USEVAR -T h.lta h.mgh a.gca o.m3z |
| `small-regular` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -REGULARIZE .3 -REGULARIZE_MEAN .4 -T h.lta h.mgh a.gca o.m3z |
| `small-intensities` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -RENORM r.txt -T h.lta h.mgh a.gca o.m3z |
| `small-example` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -EXAMPLE h.mgh seg.mgh -T h.lta h.mgh a.gca o.m3z |
| `small-flash-parameters` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -FLASH_PARMS fp.txt -TR 20 -TE 3 -ALPHA 30 -T h.lta h.mgh a.gca o.m3z |
| `small-flash` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -FLASH -T h.lta t.mgh pd.gca o.m3z |
| `small-insert` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -INSERT 17 100 20 30 30 2 -T h.lta h.mgh a.gca o.m3z |
| `small-subjects-histograms` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -VF v.txt -histo-norm -T h.lta h.mgh a.gca o.m3z |
| `small-subjects-histograms-dark` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -histo-norm -mask m.mgh -T h.lta h.mgh a.gca o.m3z |
| `small-scales` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -ri i.txt -ri j.txt -T h.lta h.mgh a.gca o.m3z |
| `small-sequence` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -VF v.txt -cross-sequence -T h.lta h.mgh a.gca o.m3z |
| `small-sequence-new` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -cross-sequence-new -T h.lta h.mgh a.gca o.m3z |
| `small-sequence-new-given` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -VF v.txt -cross-sequence-new -L h.m3z identity.nofile h.mgh a.gca o.m3z |
| `small-map-means` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -VF v.txt -RENORM_MAP -T h.lta h.mgh a.gca o.m3z |
| `small-map-means-given` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -RENORM_MAP -align-after -L h.m3z identity.nofile h.mgh a.gca o.m3z |
| `small-no-bright` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -NOBRIGHT -T h.lta h.mgh a.gca o.m3z |
| `small-aligned-after` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -align-after -write_gca q.gca -T h.lta h.mgh a.gca o.m3z |
| `small-aligned` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -align -no-re-init -write_gca q.gca -T h.lta h.mgh a.gca o.m3z |
| `small-aligned-float` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -align -no-re-init -T h.lta f.mgh a.gca o.m3z |
| `small-aligned-twice` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -align -no-re-init -secondpassrenorm -write_gca q.gca -T h.lta h.mgh a.gca o.m3z |
| `small-aligned-given` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -align -secondpassrenorm -L h.m3z identity.nofile h.mgh a.gca o.m3z |
| `small-aligned-missing-array` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -align -no-re-init -read_lta -T h.lta h.mgh a.gca o.m3z |
| `small-aligned-ends` | pass | 2/2 | -levels 1 -N 2 -FIXED -align -secondpassrenorm -no-re-init -T h.lta h.mgh a.gca o.m3z |
| `small-aligned-after-ends` | pass | 2/2 | -levels 1 -N 2 -FIXED -align-after -T h.lta h.mgh a.gca o.m3z |
| `small-aligned-start` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -VF v.txt -align -T h.lta g.mgh a.gca o.m3z |
| `small-aligned-start-float` | expected-divergence | 3/3 | -levels 2 -N 1 -FIXED -A 16 -VF v.txt -align -T h.lta f.mgh a.gca o.m3z |
| `small-aligned-start-loose` | expected-divergence | 3/3 | -levels 2 -N 1 -FIXED -tol 1 -align -write_gca q.gca -T h.lta g.mgh a.gca o.m3z |
| `small-aligned-start-terms` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -VF v.txt -align -DIST 1 -area 1 -T h.lta g.mgh a.gca o.m3z |
| `small-aligned-asked-again` | expected-divergence | 3/3 | -levels 1 -N 1 -FIXED -no-re-init -align -T h.lta g.mgh a.gca o.m3z |
| `small-uncompress` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -uncompress -X q.m3z h.mgh a.gca o.m3z |
| `small-uncompress-searched` | pass | 2/2 | -levels 2 -N 40 -uncompress -VF v.txt -X q.m3z h.mgh a.gca o.m3z |
| `small-uncompress-nothing` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -uncompress -rthresh .7 -T h.lta h.mgh a.gca o.m3z |
| `small-ventricles` | expected-divergence | 3/3 | -levels 1 -N 0 -VF v.txt -bigventricles w.mgh w.gca o.m3z |
| `small-ventricles-first-level` | pass | 2/2 | -levels 1 -N 0 -VF v.txt -bigventricles -MIN_AVGS 16384 wf.mgh w.gca o.m3z |
| `small-ventricles-then-all` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -bigventricles -MIN_AVGS 16384 wf.mgh w.gca o.m3z |
| `small-ventricles-none` | expected-divergence | 3/3 | -levels 1 -N 0 -VF v.txt -bigventricles -T h.lta h.mgh a.gca o.m3z |
| `small-ventricles-placed` | expected-divergence | 3/3 | -levels 1 -N 0 -VF v.txt -bigventricles -MIN_AVGS 4096 -T h.lta w.mgh p.gca o.m3z |
| `small-ventricles-placed-float` | pass | 2/2 | -levels 1 -N 0 -VF v.txt -bigventricles -MIN_AVGS 4096 -T h.lta wf.mgh p.gca o.m3z |
| `small-ventricles-given` | expected-divergence | 3/3 | -levels 1 -N 0 -VF v.txt -bigventricles -MIN_AVGS 4096 -L h.m3z h.lta w.mgh p.gca o.m3z |
| `small-ventricles-likelihood` | pass | 2/2 | -levels 1 -N 0 -VF v.txt -bigventricles -MIN_AVGS 16384 -LIKELIHOOD .5 wf.mgh w.gca o.m3z |
| `small-map` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -MAP .5 -T h.lta h.mgh a.gca o.m3z |
| `small-distance` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -DIST 1 -T h.lta h.mgh a.gca o.m3z |
| `small-area` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -area 1 -T h.lta h.mgh a.gca o.m3z |
| `small-area-given` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -area 1 -L h.m3z identity.nofile h.mgh a.gca o.m3z |
| `small-distance-given` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -DIST 1 -L h.m3z identity.nofile h.mgh a.gca o.m3z |
| `small-terms-together` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -VF v.txt -MAP .5 -DIST 1 -area 1 -LIKELIHOOD .2 -L h.m3z identity.nofile h.mgh a.gca o.m3z |
| `small-three-levels` | pass | 2/2 | -levels 3 -N 5 -FIXED -VF v.txt -T h.lta g.mgh a.gca o.m3z |
| `small-likelihood` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -VF v.txt -LIKELIHOOD .5 -T h.lta h.mgh a.gca o.m3z |
| `small-likelihood-alone` | expected-divergence | 3/3 | -levels 2 -N 2 -FIXED -VF v.txt -LL 0 -LIKELIHOOD .5 -T h.lta h.mgh a.gca o.m3z |
| `small-two-likelihoods` | pass | 2/2 | -levels 1 -N 2 -FIXED -LIKELIHOOD .5 -T h.lta h.mgh h2.mgh two.gca o.m3z |
| `small-two-likelihoods-control-points` | pass | 2/2 | -levels 1 -N 2 -FIXED -LIKELIHOOD .5 -TWM points.dat -T h.lta h.mgh h2.mgh two.gca o.m3z |
| `small-control-points` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -TWM points.dat -T h.lta h.mgh a.gca o.m3z |
| `small-control-points-blurred` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -B 1 -TWM points.dat -T h.lta dim.mgh a.gca o.m3z |
| `small-control-points-tissue` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -FLASH_PARMS fp.txt -TR 20 -TE 3 -ALPHA 30 -TWM points.dat -T h.lta h.mgh a.gca o.m3z |
| `small-relabelled` | pass | 2/2 | -levels 2 -N 2 -FIXED -RELABEL 1 -VF v.txt -T h.lta h.mgh a.gca o.m3z |
| `small-relabelled-later` | pass | 2/2 | -levels 2 -N 2 -FIXED -RELABEL_AVGS 64 -VF v.txt -T h.lta h.mgh a.gca o.m3z |
| `small-reset` | pass | 2/2 | -levels 2 -N 1 -FIXED -RESET -RESET_AVGS 64 -VF v.txt -T h.lta h.mgh a.gca o.m3z |
| `small-two-passes` | pass | 2/2 | -levels 2 -N 1 -FIXED -scale_smoothness 1 -VF v.txt -T h.lta h.mgh a.gca o.m3z |
| `small-two-passes-ended` | pass | 2/2 | -levels 2 -N 1 -FIXED -scale_smoothness 1 -MIN_AVGS 100 -VF v.txt -T h.lta h.mgh a.gca o.m3z |
| `small-levels-ended` | pass | 2/2 | -levels 4 -N 1 -FIXED -MIN_AVGS 16 -VF v.txt -T h.lta h.mgh a.gca o.m3z |
| `small-unscaled` | pass | 2/2 | -levels 2 -N 1 -FIXED -scale_smoothness 0 -VF v.txt -T h.lta h.mgh a.gca o.m3z |
| `small-folds-allowed` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -NEG 1 -T h.lta h.mgh a.gca o.m3z |
| `small-folds-given` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -VF v.txt -NEG 1 -X turned.m3z h.mgh a.gca o.m3z |
| `small-zero-nodes` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -Z 0 -T h.lta h.mgh a.gca o.m3z |
| `small-no-blur` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -S 0 -T h.lta h.mgh a.gca o.m3z |
| `small-two` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -T h.lta h.mgh h2.mgh two.gca o.m3z |
| `small-three` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -T h.lta h.mgh h2.mgh h3.mgh three.gca o.m3z |
| `small-two-own-variances` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -USEVAR -T h.lta h.mgh h2.mgh two.gca o.m3z |
| `small-two-float` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -T h.lta h.mgh h2f.mgh two.gca o.m3z |
| `small-two-map` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -MAP .5 -T h.lta h.mgh h2.mgh two.gca o.m3z |
| `small-two-relabelled` | pass | 2/2 | -levels 2 -N 2 -FIXED -RELABEL 1 -VF v.txt -T h.lta h.mgh h2.mgh two.gca o.m3z |
| `small-two-aligned` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -VF v.txt -align-after -write_gca q.gca -T h.lta h.mgh h2.mgh two.gca o.m3z |
| `small-two-aligned-before` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -VF v.txt -align -secondpassrenorm -T h.lta h.mgh h2.mgh two.gca o.m3z |
| `small-two-sequence-new` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -cross-sequence-new -T h.lta h.mgh h2.mgh two.gca o.m3z |
| `small-derivative` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -VF v.txt -T h.lta h.mgh x.gca o.m3z |
| `small-derivatives` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -VF v.txt -T h.lta h.mgh xyz.gca o.m3z |
| `small-derivative-aligned` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -align-after -T h.lta h.mgh x.gca o.m3z |
| `small-derivatives-of-two` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -T h.lta h.mgh h2.mgh pairs.gca o.m3z |
| `small-two-flash` | pass | 2/2 | -levels 1 -N 2 -FIXED -VF v.txt -FLASH -T h.lta t.mgh t.mgh pd.gca o.m3z |
| `small-two-for-one` | pass | 2/2 | -levels 1 -N 2 -FIXED -T h.lta h.mgh h2.mgh a.gca o.m3z |
| `small-two-inserted` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -INSERT 17 100 20 30 30 2 -T h.lta h.mgh h2.mgh two.gca o.m3z |
| `small-two-inserted-aligned` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -align -INSERT 17 100 20 30 30 2 -write_gca q.gca -T h.lta h.mgh h2.mgh two.gca o.m3z |
| `small-two-intensities` | pass | 2/2 | -levels 1 -N 2 -FIXED -RENORM r.txt -T h.lta h.mgh h2.mgh two.gca o.m3z |
| `small-one-of-two` | pass | 2/2 | -levels 1 -N 2 -FIXED -T h.lta h.mgh two.gca o.m3z |
| `small-plain-file` | pass | 2/2 | -levels 1 -N 2 -FIXED -T h.lta h.mgh a.gca o.m3d |
| `small-volume-mgz` | pass | 2/2 | -levels 1 -N 2 -FIXED -T h.lta h.mgh a.gca o.mgz |
| `small-volume-nifti` | pass | 2/2 | -levels 1 -N 2 -FIXED -T h.lta h.mgh a.gca o.nii.gz |
| `small-volume-given` | pass | 2/2 | -levels 1 -N 2 -FIXED -L h.m3z identity.nofile h.mgh a.gca o.mgz |
| `small-another-ending` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -T h.lta h.mgh a.gca o.xyz |
| `small-no-folder` | pass | 2/2 | -levels 1 -N 2 -FIXED -T h.lta h.mgh a.gca none/o.m3z |
| `small-no-folder-volume` | expected-divergence | 3/3 | -levels 1 -N 2 -FIXED -T h.lta h.mgh a.gca none/o.mgz |
| `small-inverse` | pass | 2/2 | -invert-and-save h.m3z o.m3z |
| `small-inverse-volume` | pass | 2/2 | -invert-and-save h.m3z o.mgz |
| `small-inverse-nifti` | pass | 2/2 | -invert-and-save h.m3z o.nii.gz |
| `small-inverse-another-ending` | expected-divergence | 3/3 | -invert-and-save h.m3z o.xyz |
| `small-inverse-of-a-volume` | pass | 2/2 | -invert-and-save h.mgh o.m3z |
| `small-inverse-of-a-transform` | pass | 2/2 | -invert-and-save h.lta o.m3z |
| `small-inverse-missing` | pass | 2/2 | -invert-and-save none.m3z o.m3z |
| `small-inverse-no-folder` | pass | 2/2 | -invert-and-save h.m3z none/o.m3z |
| `inverse` | pass | 4/4 | a morph of 32³ nodes on 64³ voxels |
| `inverse-past-the-faces` | pass | 4/4 | the same spread out: a third of its nodes past the volume's faces |
| `inverse-compressed` | pass | 4/4 | the same, written compressed |
| `threads` | pass | 6/6 | 1, 2, 3 and 8 threads; the Python function |
| `difftest/inserted-two-aligned` | expected-divergence | 1/1 | -INSERT with two images: the first image's mean and variance alone; -align's context judged on the first image |
| `difftest/likelihoods-and-points` | both-error | 1/1 | -LIKELIHOOD of two images ends the program after -TWM's points are written |
| `difftest/lobe-barrier-earlier-morph` | expected-divergence | 1/1 | -TL with an earlier morph: the grid's border has no volumes in either registration |
| `difftest/lobe-map-earlier-morph` | expected-divergence | 1/1 | -TL with an earlier morph: the whole brain keeps -MAP's densities |
| `difftest/map-at-label-nodes` | pass | 1/1 | -MAP's energy leaves the label nodes out, so the steps end where FreeSurfer's do |
| `difftest/points-before-the-tissue-file` | pass | 1/1 | -TWM's voxels are set from the atlas before -FLASH_PARMS |
| `difftest/points-blurred` | pass | 1/1 | -B blurs the voxels that -TWM sets |
| `difftest/relief-taken-back` | pass | 1/1 | -uncompress: a step whose relief took its last round back is tried again |
| `difftest/right-every-size` | pass | 1/1 | -RH: the energy along a step has two minima, every size is tried |
| `difftest/right-with-a-morph` | pass | 1/1 | -RH's line with an earlier morph: after the morph is read, through its inverse |
| `difftest/subjects-no-resemblance` | expected-divergence | 1/1 | -histo-norm on an image whose values no subject has: a likeness of 0, not a NaN |
| `difftest/tissue-means` | pass | 1/1 | -cross-sequence-new: the scale between two tissues in double precision |
| `difftest/ventricles-likelihood` | pass | 1/1 | -LIKELIHOOD counts in the ventricles' registration too, and its search tries every size |
