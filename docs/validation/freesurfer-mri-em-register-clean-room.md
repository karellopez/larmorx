# Parity: FreeSurfer mri_em_register: the clean room

**All cases agree.** 163 cases on the `standard` tier: 149 pass, 0 rejected by both, 14 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_em_register (the clean room, crates/larmorx-fs-atlas)
- **Reference:** FreeSurfer 8.2.0's mri_em_register, on the same input (oracle cache)
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-23 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-mri-em-register-clean-room --tier standard`
- **Original programs:** 78 runs: 71 from the oracle cache, 7 run; cache `<workspace>/oracles/cache`, mode `use`

## Thresholds

| Quantity | Requirement |
|---|---|
| the transform's file | FreeSurfer's, every digit (but the line with the user and the date) |
| the output and the log | FreeSurfer's, line by line, but for times, memory and thread counts |
| the command line | FreeSurfer's exit status and output, bytes (with --upstream-defects reproduce) |
| threads | identical files at 1, 2, 3 and 8 threads |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| command | 25 | 12 | 0 | 13 | 0 |
| head | 84 | 84 | 0 | 0 | 0 |
| options | 53 | 52 | 0 | 1 | 0 |
| threads | 1 | 1 | 0 | 0 | 0 |

## Expected divergences

| Case | Reason |
|---|---|
| `options-rh` | FS-1385: the white matter mean printed before it is reset, a value FreeSurfer never set |
| `mask-missing-value` | FS-1375: an option without its file ends the program with a message; FreeSurfer goes on with (null) |
| `clamp-missing-value` | FS-1375: an option without its value ends the program with a message; FreeSurfer crashes |
| `t-missing-value` | FS-1375: an option without its file ends the program with a message; FreeSurfer crashes |
| `t-unreadable` | FS-01: no NUL byte after an error's text |
| `t-ras2ras` | FS-1381: the refused transform's type; FreeSurfer prints part of a memory address |
| `l-unreadable` | FS-01: no NUL byte after an error's text |
| `l-registration` | FS-01: no NUL byte after an error's text |
| `atlas-missing` | FS-01: no NUL byte after an error's text |
| `input-missing` | FS-01: no NUL byte after an error's text |
| `mask-unreadable` | FS-01: no NUL byte after an error's text |
| `two-inputs` | FS-01: no NUL byte after an error's text |
| `diag-unmade` | FS-01: no NUL byte after an error's text |
| `insert-21` | FS-01: no NUL byte after an error's text |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (8b66fc963cce) |
| larmorx-testdata | 52e371aab0ac |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |
| nibabel | 5.4.2 |

## Notes

A program-level clean room, which the specification's rule (`specs/freesurfer-mri-em-register.md` §6.3) would judge against FreeSurfer's own spread (its transform moves by 1.3 mm on average when the input's voxels change by one unit); it follows FreeSurfer's search and rounding closely enough that every digit can be asked for. In the trial (tag em40, 84 runs: six heads, both calls, seven inputs) every transform file is FreeSurfer's but for its comment lines, so the rule's last item, the labels made from the transforms, is met by identity: the programs after it are FreeSurfer's own and read nothing else (the two chains of hours were not run). How: `validation/investigations/freesurfer-cleanroom-emreg/README.md`. The replica will be in `larmorx-freesurfer`.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `ds000005-sub-01-skull-recorded` | pass | 5/5 | recon-all's call on the whole head, the atlas with a skull, the recorded input |
| `ds000005-sub-01-skull-p1` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p1) |
| `ds000005-sub-01-skull-p2` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p2) |
| `ds000005-sub-01-skull-p3` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p3) |
| `ds000005-sub-01-skull-p4` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p4) |
| `ds000005-sub-01-skull-p5` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p5) |
| `ds000005-sub-01-skull-p6` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p6) |
| `ds000005-sub-01-brain-recorded` | pass | 5/5 | recon-all's call on the brain, the recorded input |
| `ds000005-sub-01-brain-p1` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p1) |
| `ds000005-sub-01-brain-p2` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p2) |
| `ds000005-sub-01-brain-p3` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p3) |
| `ds000005-sub-01-brain-p4` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p4) |
| `ds000005-sub-01-brain-p5` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p5) |
| `ds000005-sub-01-brain-p6` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p6) |
| `ds000228-sub-pixar008-skull-recorded` | pass | 5/5 | recon-all's call on the whole head, the atlas with a skull, the recorded input |
| `ds000228-sub-pixar008-skull-p1` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p1) |
| `ds000228-sub-pixar008-skull-p2` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p2) |
| `ds000228-sub-pixar008-skull-p3` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p3) |
| `ds000228-sub-pixar008-skull-p4` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p4) |
| `ds000228-sub-pixar008-skull-p5` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p5) |
| `ds000228-sub-pixar008-skull-p6` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p6) |
| `ds000228-sub-pixar008-brain-recorded` | pass | 5/5 | recon-all's call on the brain, the recorded input |
| `ds000228-sub-pixar008-brain-p1` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p1) |
| `ds000228-sub-pixar008-brain-p2` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p2) |
| `ds000228-sub-pixar008-brain-p3` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p3) |
| `ds000228-sub-pixar008-brain-p4` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p4) |
| `ds000228-sub-pixar008-brain-p5` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p5) |
| `ds000228-sub-pixar008-brain-p6` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p6) |
| `ds002422-sub-02-skull-recorded` | pass | 5/5 | recon-all's call on the whole head, the atlas with a skull, the recorded input |
| `ds002422-sub-02-skull-p1` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p1) |
| `ds002422-sub-02-skull-p2` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p2) |
| `ds002422-sub-02-skull-p3` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p3) |
| `ds002422-sub-02-skull-p4` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p4) |
| `ds002422-sub-02-skull-p5` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p5) |
| `ds002422-sub-02-skull-p6` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p6) |
| `ds002422-sub-02-brain-recorded` | pass | 5/5 | recon-all's call on the brain, the recorded input |
| `ds002422-sub-02-brain-p1` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p1) |
| `ds002422-sub-02-brain-p2` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p2) |
| `ds002422-sub-02-brain-p3` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p3) |
| `ds002422-sub-02-brain-p4` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p4) |
| `ds002422-sub-02-brain-p5` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p5) |
| `ds002422-sub-02-brain-p6` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p6) |
| `ds004173-sub-603309-skull-recorded` | pass | 5/5 | recon-all's call on the whole head, the atlas with a skull, the recorded input |
| `ds004173-sub-603309-skull-p1` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p1) |
| `ds004173-sub-603309-skull-p2` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p2) |
| `ds004173-sub-603309-skull-p3` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p3) |
| `ds004173-sub-603309-skull-p4` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p4) |
| `ds004173-sub-603309-skull-p5` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p5) |
| `ds004173-sub-603309-skull-p6` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p6) |
| `ds004173-sub-603309-brain-recorded` | pass | 5/5 | recon-all's call on the brain, the recorded input |
| `ds004173-sub-603309-brain-p1` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p1) |
| `ds004173-sub-603309-brain-p2` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p2) |
| `ds004173-sub-603309-brain-p3` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p3) |
| `ds004173-sub-603309-brain-p4` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p4) |
| `ds004173-sub-603309-brain-p5` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p5) |
| `ds004173-sub-603309-brain-p6` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p6) |
| `ds005003-sub-RS001-skull-recorded` | pass | 5/5 | recon-all's call on the whole head, the atlas with a skull, the recorded input |
| `ds005003-sub-RS001-skull-p1` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p1) |
| `ds005003-sub-RS001-skull-p2` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p2) |
| `ds005003-sub-RS001-skull-p3` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p3) |
| `ds005003-sub-RS001-skull-p4` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p4) |
| `ds005003-sub-RS001-skull-p5` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p5) |
| `ds005003-sub-RS001-skull-p6` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p6) |
| `ds005003-sub-RS001-brain-recorded` | pass | 5/5 | recon-all's call on the brain, the recorded input |
| `ds005003-sub-RS001-brain-p1` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p1) |
| `ds005003-sub-RS001-brain-p2` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p2) |
| `ds005003-sub-RS001-brain-p3` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p3) |
| `ds005003-sub-RS001-brain-p4` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p4) |
| `ds005003-sub-RS001-brain-p5` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p5) |
| `ds005003-sub-RS001-brain-p6` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p6) |
| `ds005454-sub-16-skull-recorded` | pass | 5/5 | recon-all's call on the whole head, the atlas with a skull, the recorded input |
| `ds005454-sub-16-skull-p1` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p1) |
| `ds005454-sub-16-skull-p2` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p2) |
| `ds005454-sub-16-skull-p3` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p3) |
| `ds005454-sub-16-skull-p4` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p4) |
| `ds005454-sub-16-skull-p5` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p5) |
| `ds005454-sub-16-skull-p6` | pass | 4/4 | recon-all's call on the whole head, the atlas with a skull, voxels moved by one unit (p6) |
| `ds005454-sub-16-brain-recorded` | pass | 5/5 | recon-all's call on the brain, the recorded input |
| `ds005454-sub-16-brain-p1` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p1) |
| `ds005454-sub-16-brain-p2` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p2) |
| `ds005454-sub-16-brain-p3` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p3) |
| `ds005454-sub-16-brain-p4` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p4) |
| `ds005454-sub-16-brain-p5` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p5) |
| `ds005454-sub-16-brain-p6` | pass | 4/4 | recon-all's call on the brain, voxels moved by one unit (p6) |
| `options-plain` | pass | 10/10 | `h.mgh` |
| `options-other-head` | pass | 10/10 | `g.mgh` |
| `options-mask` | pass | 10/10 | `-mask m.mgh h.mgh` |
| `options-skull` | pass | 10/10 | `-skull h.mgh` |
| `options-uns` | pass | 10/10 | `-uns 2 h.mgh` |
| `options-short` | pass | 10/10 | `s.mgh` |
| `options-float` | pass | 10/10 | `f.mgh` |
| `options-cropped` | pass | 10/10 | `-steps 3 c.mgh` |
| `options-long-voxels` | pass | 10/10 | `-steps 3 x.mgh` |
| `options-small-voxels` | pass | 10/10 | `-steps 3 -skull y.mgh` |
| `options-steps` | pass | 10/10 | `-steps 3 -nscales 2 h.mgh` |
| `options-s` | pass | 10/10 | `-s 2 h.mgh` |
| `options-one-step` | pass | 10/10 | `-steps 1 -nscales 1 h.mgh` |
| `options-even-steps` | pass | 10/10 | `-steps 4 -nscales 4 h.mgh` |
| `options-ranges` | pass | 10/10 | `-steps 3 -max_angle 12 -max_scale 0.08 -trans 9 h.mgh` |
| `options-scales-2` | pass | 10/10 | `-steps 3 -scales 2 h.mgh` |
| `options-scales-3` | pass | 10/10 | `-steps 3 -scales 3 h.mgh` |
| `options-scales-0` | pass | 10/10 | `-scales 0 h.mgh` |
| `options-spacing-16` | pass | 10/10 | `-steps 3 -nscales 3 -spacing 16 h.mgh` |
| `options-spacing-16-default` | pass | 10/10 | `-steps 2 -spacing 16 h.mgh` |
| `options-spacing-4` | pass | 10/10 | `-steps 3 -spacing 4 h.mgh` |
| `options-spacing-2` | pass | 10/10 | `-steps 2 -spacing 2 h.mgh` |
| `options-rigid` | pass | 10/10 | `-steps 3 -rigid h.mgh` |
| `options-novar` | pass | 10/10 | `-steps 3 -novar h.mgh` |
| `options-clamp` | pass | 10/10 | `-steps 3 -clamp 3 h.mgh` |
| `options-clamp-wide` | pass | 10/10 | `-steps 3 -clamp 60 h.mgh` |
| `options-prior` | pass | 10/10 | `-steps 3 -prior 0.3 h.mgh` |
| `options-prior-high` | pass | 10/10 | `-steps 3 -prior 0.8 h.mgh` |
| `options-tol` | pass | 10/10 | `-steps 3 -tol 0.01 h.mgh` |
| `options-tol-small` | pass | 10/10 | `-steps 3 -tol 1e-6 h.mgh` |
| `options-noiscale` | pass | 10/10 | `-steps 3 -noiscale h.mgh` |
| `options-iscale` | pass | 10/10 | `-steps 3 -noiscale -iscale 1.1 h.mgh` |
| `options-iscale-alone` | pass | 10/10 | `-steps 3 -iscale 1.1 h.mgh` |
| `options-t` | pass | 10/10 | `-steps 3 -t t.lta h.mgh` |
| `options-l` | pass | 10/10 | `-steps 3 -l t.lta u.lta h.mgh` |
| `options-t-scales` | pass | 10/10 | `-steps 3 -scales 2 -t t.lta h.mgh` |
| `options-alignment-alone` | pass | 10/10 | `-skull -scales 0 -t t.lta h.mgh` |
| `options-alignment-alone-2` | pass | 10/10 | `-skull -scales 0 -t u.lta h.mgh` |
| `options-alignment-alone-3` | pass | 10/10 | `-skull -scales 0 -t w.lta h.mgh` |
| `options-alignment-alone-4` | pass | 10/10 | `-scales 0 -t w.lta g.mgh` |
| `options-alignment-numbers` | pass | 10/10 | `-steps 3 -n 7 -dt 1e-4 -m 0.5 h.mgh` |
| `options-dist` | pass | 10/10 | `-steps 2 -nscales 2 -dist 2 h.mgh` |
| `options-area` | pass | 10/10 | `-steps 2 -nscales 2 -area 1.5 h.mgh` |
| `options-nlarea` | pass | 10/10 | `-steps 2 -nscales 2 -nlarea 2 h.mgh` |
| `options-intensity` | pass | 10/10 | `-steps 2 -nscales 2 -intensity 3 -skull h.mgh` |
| `options-lh` | pass | 10/10 | `-steps 3 -lh h.mgh` |
| `options-rh` | expected-divergence | 10/10 | `-steps 3 -rh h.mgh` |
| `options-lh-skull` | pass | 10/10 | `-steps 3 -lh -skull g.mgh` |
| `options-nocerebellum` | pass | 10/10 | `-steps 3 -nocerebellum h.mgh` |
| `options-lscale` | pass | 10/10 | `-steps 3 -lscale 2 0.9 -lscale 3 1.3 h.mgh` |
| `options-blur` | pass | 10/10 | `-steps 3 -b 1.5 h.mgh` |
| `options-blur-float` | pass | 10/10 | `-steps 3 -b 0.8 f.mgh` |
| `options-messages-only` | pass | 10/10 | `-steps 3 -dist 2 -center -noscale -transonly -num 2 -area 1 -nlarea 2 -levels 3 -intensity 2 -reduce 2 -debug_label 17… |
| `no-arguments` | pass | 2/2 | specs/freesurfer-mri-em-register.md §6.7: no-arguments |
| `two-arguments` | pass | 2/2 | specs/freesurfer-mri-em-register.md §6.7: two-arguments |
| `help-letter` | pass | 2/2 | specs/freesurfer-mri-em-register.md §6.7: help-letter |
| `usage-letter` | pass | 2/2 | specs/freesurfer-mri-em-register.md §6.7: usage-letter |
| `question` | pass | 2/2 | specs/freesurfer-mri-em-register.md §6.7: question |
| `double-dash-help` | pass | 2/2 | specs/freesurfer-mri-em-register.md §6.7: double-dash-help |
| `double-dash-usage` | pass | 2/2 | specs/freesurfer-mri-em-register.md §6.7: double-dash-usage |
| `version` | pass | 2/2 | specs/freesurfer-mri-em-register.md §6.7: version |
| `unknown` | pass | 2/2 | specs/freesurfer-mri-em-register.md §6.7: unknown |
| `letter-of-unknown` | pass | 2/2 | specs/freesurfer-mri-em-register.md §6.7: letter-of-unknown |
| `letter-any-case` | pass | 2/2 | specs/freesurfer-mri-em-register.md §6.7: letter-any-case |
| `mask-missing-value` | expected-divergence | 2/2 | specs/freesurfer-mri-em-register.md §6.7: mask-missing-value |
| `clamp-missing-value` | expected-divergence | 2/2 | specs/freesurfer-mri-em-register.md §6.7: clamp-missing-value |
| `t-missing-value` | expected-divergence | 2/2 | specs/freesurfer-mri-em-register.md §6.7: t-missing-value |
| `t-unreadable` | expected-divergence | 2/2 | specs/freesurfer-mri-em-register.md §6.7: t-unreadable |
| `t-ras2ras` | expected-divergence | 2/2 | specs/freesurfer-mri-em-register.md §6.7: t-ras2ras |
| `l-unreadable` | expected-divergence | 2/2 | specs/freesurfer-mri-em-register.md §6.7: l-unreadable |
| `l-registration` | expected-divergence | 2/2 | specs/freesurfer-mri-em-register.md §6.7: l-registration |
| `atlas-missing` | expected-divergence | 2/2 | specs/freesurfer-mri-em-register.md §6.7: atlas-missing |
| `input-missing` | expected-divergence | 2/2 | specs/freesurfer-mri-em-register.md §6.7: input-missing |
| `mask-unreadable` | expected-divergence | 2/2 | specs/freesurfer-mri-em-register.md §6.7: mask-unreadable |
| `two-inputs` | expected-divergence | 2/2 | specs/freesurfer-mri-em-register.md §6.7: two-inputs |
| `diag-unmade` | expected-divergence | 2/2 | specs/freesurfer-mri-em-register.md §6.7: diag-unmade |
| `insert-21` | expected-divergence | 2/2 | specs/freesurfer-mri-em-register.md §6.7: insert-21 |
| `options-only` | pass | 2/2 | specs/freesurfer-mri-em-register.md §6.7: options-only |
| `threads` | pass | 5/5 | 1, 2, 3 and 8 threads; the Python function |
