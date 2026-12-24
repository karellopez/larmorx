# Parity: FreeSurfer mri_em_register: the clean room

**All cases agree.** 293 cases on the `standard` tier: 236 pass, 0 rejected by both, 57 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_em_register (the clean room, crates/larmorx-fs-atlas)
- **Reference:** FreeSurfer 8.2.0's mri_em_register, on the same input (oracle cache)
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-mri-em-register-clean-room --tier standard`
- **Original programs:** 208 runs: 185 from the oracle cache, 23 run; cache `<workspace>/oracles/cache`, mode `use`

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
| options | 183 | 139 | 0 | 44 | 0 |
| threads | 1 | 1 | 0 | 0 | 0 |

## Expected divergences

| Case | Reason |
|---|---|
| `options-spacing-1` | FS-335: samples nearer to one another than the atlas's points; FreeSurfer crashes |
| `options-rh` | FS-1385: the white matter mean printed before it is reset, a value FreeSurfer never set |
| `options-d-r-float` | FS-301: a volume of reals moved; FreeSurfer writes bytes among them |
| `options-r-short` | FS-301: a volume of 16 bits turned; FreeSurfer writes bytes among them |
| `options-rigid-scales-4` | FS-335: samples nearer to one another than the atlas's points; FreeSurfer crashes |
| `options-samples` | FS-1387: each pass's samples written; FreeSurfer crashes before the first |
| `options-norm-odd` | FS-1388: a normalised volume of odd extent; FreeSurfer reads outside its field and crashes here |
| `options-baby-two` | FS-336: a tissue rescaled in an atlas of several inputs; FreeSurfer writes past an array and is stopped |
| `options-renormalize-bad` | FS-1384: a line without two numbers ends the program; FreeSurfer goes on with the line before |
| `options-example-few` | FS-333: a label of a few voxels left out; FreeSurfer takes the sum of its intensities |
| `options-amask-float` | FS-334: the neighbours in a T2 mask made from reals; FreeSurfer reads their bytes |
| `options-t2mask` | FS-615: a T2 mask without a segmentation; FreeSurfer crashes |
| `options-t2mask-low` | FS-615: a T2 mask without a segmentation; FreeSurfer crashes |
| `options-t2mask-missing` | FS-1380: the T2 volume's name in its message; FreeSurfer prints the mask's |
| `options-two` | FS-1450: the whole covariances of several inputs; FreeSurfer leaves half of each at 0 |
| `options-two-clamp` | FS-1450: the whole covariances of several inputs; FreeSurfer leaves half of each at 0 |
| `options-two-mask` | FS-1450: the whole covariances of several inputs; FreeSurfer leaves half of each at 0 |
| `options-two-files` | FS-1450: the whole covariances of several inputs; FreeSurfer leaves half of each at 0 |
| `options-two-norm` | FS-1450: the whole covariances of several inputs; FreeSurfer leaves half of each at 0 |
| `options-two-noiscale` | FS-1450: the whole covariances of several inputs; FreeSurfer leaves half of each at 0 |
| `options-parameters-two` | FS-1450: the whole covariances of several inputs; FreeSurfer leaves half of each at 0 |
| `options-parameters-no-beside` | FS-1445: an atlas without neighbour statistics brought to the input's sequences; FreeSurfer crashes |
| `options-flash-atlas-two` | FS-1450: the whole covariances of several inputs; FreeSurfer leaves half of each at 0 |
| `options-flash-atlas-nomap` | FS-1450: the whole covariances of several inputs; FreeSurfer leaves half of each at 0 |
| `options-flash-atlas-no-beside` | FS-1445: an atlas without neighbour statistics brought to the input's sequences; FreeSurfer crashes |
| `options-exvivo` | FS-1441, FS-1442: the ex vivo means from the registration's own places; FreeSurfer's from the start's, or a crash |
| `options-exvivo-aligned` | FS-1441, FS-1442: the ex vivo means from the registration's own places; FreeSurfer's from the start's, or a crash |
| `options-exvivo-aligned-t` | FS-1441, FS-1442: the ex vivo means from the registration's own places; FreeSurfer's from the start's, or a crash |
| `options-exvivo-two` | FS-336: a tissue rescaled in an atlas of several inputs; FreeSurfer writes past an array and is stopped |
| `options-exvivo-beside` | FS-1441, FS-1442: the ex vivo means from the registration's own places; FreeSurfer's from the start's, or a crash |
| `options-exvivo-t` | FS-1441, FS-1442: the ex vivo means from the registration's own places; FreeSurfer's from the start's, or a crash |
| `options-w` | FS-874: the TIFF images' sample format |
| `options-w-3` | FS-874: the TIFF images' sample format |
| `options-w-negative` | FS-874: the TIFF images' sample format |
| `options-w-insert` | FS-874: the TIFF images' sample format |
| `options-w-t` | FS-874: the TIFF images' sample format |
| `options-w-debug-voxel` | FS-874: the TIFF images' sample format |
| `options-w-lh` | FS-874: the TIFF images' sample format |
| `options-w-two` | FS-874: the TIFF images' sample format |
| `options-w-cropped` | FS-874: the TIFF images' sample format |
| `options-w-long` | FS-874: the TIFF images' sample format |
| `options-frames-two` | FS-337: every input moved; FreeSurfer empties all but the first |
| `options-name-100` | FS-1374: an output's name of 100 characters; FreeSurfer is stopped at once |
| `options-contrast` | FS-1383: a clear error; FreeSurfer says the same and crashes |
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
| larmorx | 0.1.0rc1 (9b89332f23ff) |
| larmorx-testdata | c9e326c56e38 |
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
| `options-plain` | pass | 2/2 | `h.mgh` |
| `options-other-head` | pass | 2/2 | `g.mgh` |
| `options-mask` | pass | 2/2 | `-mask m.mgh h.mgh` |
| `options-skull` | pass | 2/2 | `-skull h.mgh` |
| `options-uns` | pass | 2/2 | `-uns 2 h.mgh` |
| `options-short` | pass | 2/2 | `s.mgh` |
| `options-float` | pass | 2/2 | `f.mgh` |
| `options-cropped` | pass | 2/2 | `-steps 3 c.mgh` |
| `options-long-voxels` | pass | 2/2 | `-steps 3 x.mgh` |
| `options-small-voxels` | pass | 2/2 | `-steps 3 -skull y.mgh` |
| `options-steps` | pass | 2/2 | `-steps 3 -nscales 2 h.mgh` |
| `options-s` | pass | 2/2 | `-s 2 h.mgh` |
| `options-one-step` | pass | 2/2 | `-steps 1 -nscales 1 h.mgh` |
| `options-even-steps` | pass | 2/2 | `-steps 4 -nscales 4 h.mgh` |
| `options-ranges` | pass | 2/2 | `-steps 3 -max_angle 12 -max_scale 0.08 -trans 9 h.mgh` |
| `options-scales-2` | pass | 2/2 | `-steps 3 -scales 2 h.mgh` |
| `options-scales-3` | pass | 2/2 | `-steps 3 -scales 3 h.mgh` |
| `options-scales-0` | pass | 2/2 | `-scales 0 h.mgh` |
| `options-spacing-16` | pass | 2/2 | `-steps 3 -nscales 3 -spacing 16 h.mgh` |
| `options-spacing-16-default` | pass | 2/2 | `-steps 2 -spacing 16 h.mgh` |
| `options-spacing-4` | pass | 2/2 | `-steps 3 -spacing 4 h.mgh` |
| `options-spacing-2` | pass | 2/2 | `-steps 2 -spacing 2 h.mgh` |
| `options-spacing-1` | expected-divergence | 2/2 | `-steps 2 -spacing 1 h.mgh` |
| `options-spacing-3` | pass | 2/2 | `-steps 2 -spacing 3 h.mgh` |
| `options-spacing-5` | pass | 2/2 | `-steps 2 -spacing 5 -scales 2 g.mgh` |
| `options-rigid` | pass | 2/2 | `-steps 3 -rigid h.mgh` |
| `options-novar` | pass | 2/2 | `-steps 3 -novar h.mgh` |
| `options-clamp` | pass | 2/2 | `-steps 3 -clamp 3 h.mgh` |
| `options-clamp-wide` | pass | 2/2 | `-steps 3 -clamp 60 h.mgh` |
| `options-prior` | pass | 2/2 | `-steps 3 -prior 0.3 h.mgh` |
| `options-prior-high` | pass | 2/2 | `-steps 3 -prior 0.8 h.mgh` |
| `options-tol` | pass | 2/2 | `-steps 3 -tol 0.01 h.mgh` |
| `options-tol-small` | pass | 2/2 | `-steps 3 -tol 1e-6 h.mgh` |
| `options-noiscale` | pass | 2/2 | `-steps 3 -noiscale h.mgh` |
| `options-iscale` | pass | 2/2 | `-steps 3 -noiscale -iscale 1.1 h.mgh` |
| `options-iscale-alone` | pass | 2/2 | `-steps 3 -iscale 1.1 h.mgh` |
| `options-t` | pass | 2/2 | `-steps 3 -t t.lta h.mgh` |
| `options-l` | pass | 2/2 | `-steps 3 -l t.lta u.lta h.mgh` |
| `options-t-scales` | pass | 2/2 | `-steps 3 -scales 2 -t t.lta h.mgh` |
| `options-alignment-alone` | pass | 2/2 | `-skull -scales 0 -t t.lta h.mgh` |
| `options-alignment-alone-2` | pass | 2/2 | `-skull -scales 0 -t u.lta h.mgh` |
| `options-alignment-alone-3` | pass | 2/2 | `-skull -scales 0 -t w.lta h.mgh` |
| `options-alignment-alone-4` | pass | 2/2 | `-scales 0 -t w.lta g.mgh` |
| `options-alignment-numbers` | pass | 2/2 | `-steps 3 -n 7 -dt 1e-4 -m 0.5 h.mgh` |
| `options-dist` | pass | 2/2 | `-steps 2 -nscales 2 -dist 2 h.mgh` |
| `options-area` | pass | 2/2 | `-steps 2 -nscales 2 -area 1.5 h.mgh` |
| `options-nlarea` | pass | 2/2 | `-steps 2 -nscales 2 -nlarea 2 h.mgh` |
| `options-intensity` | pass | 2/2 | `-steps 2 -nscales 2 -intensity 3 -skull h.mgh` |
| `options-lh` | pass | 2/2 | `-steps 3 -lh h.mgh` |
| `options-rh` | expected-divergence | 2/2 | `-steps 3 -rh h.mgh` |
| `options-lh-skull` | pass | 2/2 | `-steps 3 -lh -skull g.mgh` |
| `options-nocerebellum` | pass | 2/2 | `-steps 3 -nocerebellum h.mgh` |
| `options-lscale` | pass | 2/2 | `-steps 3 -lscale 2 0.9 -lscale 3 1.3 h.mgh` |
| `options-blur` | pass | 2/2 | `-steps 3 -b 1.5 h.mgh` |
| `options-blur-float` | pass | 2/2 | `-steps 3 -b 0.8 f.mgh` |
| `options-messages-only` | pass | 2/2 | `-steps 3 -dist 2 -center -noscale -transonly -num 2 -area 1 -nlarea 2 -levels 3 -intensity 2 -reduce 2 -debug_label 17… |
| `options-d` | pass | 2/2 | `-steps 2 -d 3.5 -2 1.25 h.mgh` |
| `options-r` | pass | 2/2 | `-steps 2 -r 5 -7 11 h.mgh` |
| `options-d-r-float` | expected-divergence | 2/2 | `-steps 2 -d 0 2.5 0 -r 0 6 0 f.mgh` |
| `options-r-short` | expected-divergence | 2/2 | `-steps 2 -r 4 0 0 -b 0.7 s.mgh` |
| `options-vent-spacing` | pass | 2/2 | `-steps 2 -vent_spacing 6 h.mgh` |
| `options-bigvent` | pass | 2/2 | `-steps 2 -bigvent h.mgh` |
| `options-vent-spacing-4` | pass | 2/2 | `-steps 2 -spacing 4 -vent_spacing 3 h.mgh` |
| `options-var` | pass | 2/2 | `-steps 3 -var h.mgh` |
| `options-var-skull` | pass | 2/2 | `-steps 3 -var -skull g.mgh` |
| `options-var-wide` | pass | 2/2 | `-steps 2 -nscales 2 -var -skull -spacing 4 h.mgh` |
| `options-robust` | pass | 2/2 | `-steps 3 -robust h.mgh` |
| `options-robust-var` | pass | 2/2 | `-steps 2 -var -robust g.mgh` |
| `options-robust-g` | pass | 2/2 | `-steps 2 -robust g.mgh` |
| `options-robust-s` | pass | 2/2 | `-steps 2 -robust s.mgh` |
| `options-robust-skull` | pass | 2/2 | `-steps 2 -nscales 2 -robust -skull -spacing 4 h.mgh` |
| `options-rigid-g` | pass | 2/2 | `-steps 3 -rigid g.mgh` |
| `options-rigid-g-skull` | pass | 2/2 | `-steps 3 -rigid -skull g.mgh` |
| `options-rigid-scales` | pass | 2/2 | `-steps 2 -scales 2 -rigid -skull g.mgh` |
| `options-rigid-scales-1` | pass | 2/2 | `-steps 2 -rigid -skull g.mgh` |
| `options-rigid-scales-3` | pass | 2/2 | `-steps 2 -scales 3 -rigid -skull g.mgh` |
| `options-rigid-scales-4` | expected-divergence | 2/2 | `-steps 2 -scales 4 -rigid -skull g.mgh` |
| `options-robust-g-3` | pass | 2/2 | `-steps 3 -robust g.mgh` |
| `options-robust-rigid-h` | pass | 2/2 | `-steps 3 -robust -rigid h.mgh` |
| `options-robust-rigid` | pass | 2/2 | `-steps 3 -rigid -robust g.mgh` |
| `options-robust-scales` | pass | 2/2 | `-steps 2 -scales 2 -robust -t t.lta h.mgh` |
| `options-var-scales` | pass | 2/2 | `-steps 2 -scales 2 -var -t t.lta h.mgh` |
| `options-xfm` | pass | 2/2 | `-steps 2 h.mgh >o.xfm` |
| `options-xfm-upper` | pass | 2/2 | `-steps 2 x.mgh >o.XFM` |
| `options-xfm-fsamples` | pass | 2/2 | `-steps 2 -fsamples fs.mgh h.mgh >o.xfm` |
| `options-dat` | pass | 2/2 | `-steps 2 h.mgh >o.dat` |
| `options-samples` | expected-divergence | 2/2 | `-steps 2 -samples cs.mgh h.mgh` |
| `options-fsamples` | pass | 2/2 | `-steps 2 -fsamples fs.mgh h.mgh` |
| `options-isamples-float` | pass | 2/2 | `-steps 2 -isamples fs.mgz f.mgh` |
| `options-fsamples-cropped` | pass | 2/2 | `-steps 2 -skull -fsamples fs.mgh c.mgh` |
| `options-write-mean` | pass | 2/2 | `-steps 2 -write_mean mean.mgh h.mgh` |
| `options-write-mean-long` | pass | 2/2 | `-steps 2 -write_mean mean.mgh x.mgh` |
| `options-write-mean-float` | pass | 2/2 | `-steps 2 -write_mean mean.mgh f.mgh` |
| `options-norm` | pass | 2/2 | `-steps 2 -norm n.mgh h.mgh` |
| `options-norm-nsamples` | pass | 2/2 | `-steps 2 -norm n.mgh -nsamples ns.mgh -fsamples fs.mgh h.mgh` |
| `options-norm-p` | pass | 2/2 | `-steps 2 -norm n.mgh -p 0.6 g.mgh` |
| `options-norm-f` | pass | 2/2 | `-steps 2 -norm n.mgh -f cp.dat h.mgh` |
| `options-norm-f-missing` | pass | 2/2 | `-steps 2 -norm n.mgh -f none.dat h.mgh` |
| `options-norm-short` | pass | 2/2 | `-steps 2 -norm n.mgh s.mgh` |
| `options-norm-float` | pass | 2/2 | `-steps 2 -norm n.mgh f.mgh` |
| `options-norm-odd` | expected-divergence | 2/2 | `-steps 2 -norm n.mgh c.mgh` |
| `options-norm-none` | pass | 2/2 | `-steps 2 -norm n.mgh -p 0 h.mgh` |
| `options-norm-none-alone` | pass | 2/2 | `-scales 0 -t t.lta -norm n.mgh -p 0 h.mgh` |
| `options-norm-nowhere` | pass | 2/2 | `-steps 2 -norm no/n.mgh h.mgh` |
| `options-nsamples-alone` | pass | 2/2 | `-steps 2 -nsamples ns.mgh h.mgh` |
| `options-baby` | pass | 2/2 | `-steps 2 -baby h.mgh` |
| `options-baby-two` | expected-divergence | 2/2 | `-steps 2 -baby h.mgh h2.mgh @v.gca` |
| `options-renorm` | pass | 2/2 | `-steps 2 -renorm r.txt h.mgh` |
| `options-renormalize-bad` | expected-divergence | 2/2 | `-steps 2 -renormalize rbad.txt h.mgh` |
| `options-renorm-missing` | pass | 2/2 | `-steps 2 -renorm none.txt h.mgh` |
| `options-example` | pass | 2/2 | `-steps 2 -example t1.mgh seg.mgh h.mgh` |
| `options-example-few` | expected-divergence | 2/2 | `-steps 2 -example t1.mgh segi.mgh h.mgh` |
| `options-example-missing` | pass | 2/2 | `-steps 2 -example none.mgh seg.mgh h.mgh` |
| `options-example-no-seg` | pass | 2/2 | `-steps 2 -example t1.mgh none.mgh h.mgh` |
| `options-insert` | pass | 2/2 | `-steps 2 -insert 77 140 30 30 30 2 h.mgh` |
| `options-insert-own` | pass | 2/2 | `-steps 2 -insert 17 90 20 40 26 1 -insert 251 150 32 20 40 3 h.mgh` |
| `options-insert-t` | pass | 2/2 | `-steps 2 -t t.lta -insert 77 140 1 62 30 4 h.mgh` |
| `options-insert-beside` | pass | 2/2 | `-steps 2 -insert 77 140 30 30 30 2 h.mgh @n.gca` |
| `options-baby-lscale-renorm` | pass | 2/2 | `-steps 2 -baby -lscale 24 1.2 -renorm r.txt -example t1.mgh seg.mgh h.mgh` |
| `options-amask` | pass | 2/2 | `-steps 2 -amask seg.mgh t2.mgh 100 h.mgh` |
| `options-amask-float` | expected-divergence | 2/2 | `-steps 2 -mask m.mgh -amask seg.mgh t2f.mgh 60.5 f.mgh` |
| `options-t2mask` | expected-divergence | 2/2 | `-steps 2 -t2mask t2.mgh 100 h.mgh` |
| `options-t2mask-low` | expected-divergence | 2/2 | `-steps 2 -t2mask t2.mgh 3 h.mgh` |
| `options-t2mask-missing` | expected-divergence | 2/2 | `-steps 2 -t2mask none.mgh 100 h.mgh` |
| `options-amask-missing` | pass | 2/2 | `-steps 2 -amask none.mgh t2.mgh 100 h.mgh` |
| `options-two` | expected-divergence | 2/2 | `-steps 2 h.mgh h2.mgh @v.gca` |
| `options-two-clamp` | expected-divergence | 2/2 | `-steps 2 -clamp 6 -skull h.mgh h2.mgh @v.gca` |
| `options-two-novar` | pass | 2/2 | `-steps 2 -novar h2.mgh h.mgh @v.gca` |
| `options-two-mask` | expected-divergence | 2/2 | `-steps 2 -mask m.mgh s.mgh h2.mgh @v.gca` |
| `options-two-robust` | pass | 2/2 | `-steps 2 -robust h.mgh h2.mgh @v.gca` |
| `options-two-files` | expected-divergence | 2/2 | `-steps 2 -fsamples fs.mgh -write_mean mean.mgh h.mgh h2.mgh @v.gca` |
| `options-two-norm` | expected-divergence | 2/2 | `-steps 2 -norm n.mgh h.mgh h2.mgh @v.gca` |
| `options-two-for-one` | pass | 2/2 | `-steps 2 h.mgh h2.mgh` |
| `options-one-for-two` | pass | 2/2 | `-steps 2 h.mgh @v.gca` |
| `options-two-noiscale` | expected-divergence | 2/2 | `-steps 2 -noiscale h.mgh h2.mgh @v.gca` |
| `options-parameters` | pass | 2/2 | `-steps 2 e1.mgh @np.gca` |
| `options-parameters-novar` | pass | 2/2 | `-steps 2 -novar e1.mgh @np.gca` |
| `options-parameters-two` | expected-divergence | 2/2 | `-steps 2 e1.mgh e2.mgh @np.gca` |
| `options-parameters-debug` | pass | 2/2 | `-steps 2 -flash -debug_voxel 5 6 7 -debug_label 2 e1.mgh @np.gca` |
| `options-parameters-no-beside` | expected-divergence | 2/2 | `-steps 2 e1.mgh @p.gca` |
| `options-flash` | pass | 2/2 | `-steps 2 -flash h.mgh` |
| `options-flash-atlas` | pass | 2/2 | `-steps 2 e1.mgh @nq.gca` |
| `options-flash-atlas-two` | expected-divergence | 2/2 | `-steps 2 e1.mgh e2.mgh @nk.gca` |
| `options-flash-atlas-two-to-one` | pass | 2/2 | `-steps 2 e1.mgh @nk.gca` |
| `options-flash-atlas-novar` | pass | 2/2 | `-steps 2 -novar e1.mgh e2.mgh @nk.gca` |
| `options-flash-atlas-nomap` | expected-divergence | 2/2 | `-steps 2 -nomap e1.mgh e2.mgh @k.gca` |
| `options-flash-atlas-tr` | pass | 2/2 | `-steps 2 -tr 30 -te 5 -alpha 20 e1.mgh @nq.gca` |
| `options-flash-atlas-no-beside` | expected-divergence | 2/2 | `-steps 2 e1.mgh @q.gca` |
| `options-flash-parms` | pass | 2/2 | `-steps 2 -flash_parms fp.txt e1.mgh` |
| `options-flash-parms-bad` | pass | 2/2 | `-steps 2 -flash_parms fpbad.txt e1.mgh` |
| `options-flash-parms-missing` | pass | 2/2 | `-steps 2 -flash_parms none.txt e1.mgh` |
| `options-exvivo` | expected-divergence | 2/2 | `-steps 2 -exvivo h.mgh` |
| `options-exvivo-alone` | pass | 2/2 | `-exvivo -scales 0 -t i.lta h.mgh @n.gca` |
| `options-exvivo-aligned` | expected-divergence | 2/2 | `-steps 2 -nscales 1 -max_angle 2 -trans 1 -exvivo -t i.lta z.mgh @n.gca` |
| `options-exvivo-aligned-t` | expected-divergence | 2/2 | `-steps 2 -max_scale 0.02 -max_angle 3 -trans 2 -exvivo -t i.lta -skull z.mgh` |
| `options-exvivo-insert` | pass | 2/2 | `-exvivo -scales 0 -t i.lta -insert 77 140 30 30 30 2 h.mgh @n.gca` |
| `options-exvivo-two` | expected-divergence | 2/2 | `-exvivo -scales 0 -t i.lta h.mgh h2.mgh @v.gca` |
| `options-exvivo-beside` | expected-divergence | 2/2 | `-steps 2 -exvivo h.mgh @n.gca` |
| `options-exvivo-t` | expected-divergence | 2/2 | `-steps 2 -exvivo -t t.lta g.mgh` |
| `options-w` | expected-divergence | 2/2 | `IMAGE_SIZE=64 -steps 2 -nscales 2 -w 1 h.mgh` |
| `options-w-3` | expected-divergence | 2/2 | `IMAGE_SIZE=100 -steps 2 -nscales 2 -w 3 -skull g.mgh` |
| `options-w-negative` | expected-divergence | 2/2 | `IMAGE_SIZE=64 -steps 2 -nscales 2 -w -1 h.mgh` |
| `options-w-insert` | expected-divergence | 2/2 | `-steps 2 -nscales 2 -w 2 -noiscale -insert 77 140 30 30 30 2 h.mgh` |
| `options-w-t` | expected-divergence | 2/2 | `IMAGE_SIZE=64 -steps 2 -nscales 2 -w 1 -t t.lta y.mgh` |
| `options-w-debug-voxel` | expected-divergence | 2/2 | `IMAGE_SIZE=64 -scales 0 -w -100 -debug_voxel 10 20 30 -t t.lta h.mgh` |
| `options-w-lh` | expected-divergence | 2/2 | `IMAGE_SIZE=64 -scales 0 -w -100 -lh -t t.lta h.mgh` |
| `options-w-two` | expected-divergence | 2/2 | `IMAGE_SIZE=64 -steps 2 -nscales 2 -w 1 h.mgh h2.mgh @v.gca` |
| `options-w-cropped` | expected-divergence | 2/2 | `IMAGE_SIZE=64 -steps 2 -nscales 2 -w 2 c.mgh` |
| `options-w-long` | expected-divergence | 2/2 | `IMAGE_SIZE=64 -steps 2 -nscales 2 -w 2 x.mgh` |
| `options-debug-voxel-priors` | pass | 2/2 | `-scales 0 -debug_voxel 10 5 7 -lscale 3 2 h.mgh` |
| `options-debug-voxel-priors-2` | pass | 2/2 | `-scales 0 -debug_voxel 11 10 8 -lscale 3 1.18 -lscale 24 0.2 h.mgh` |
| `options-debug-voxel-outside` | pass | 2/2 | `-scales 0 -debug_voxel 30 5 7 -lscale 3 2 h.mgh` |
| `options-atlas-table-1` | pass | 2/2 | `-scales 0 -t t.lta h.mgh @table1.gca` |
| `options-atlas-table-2` | pass | 2/2 | `-exvivo -scales 0 -t i.lta h.mgh @table2.gca` |
| `options-frames` | pass | 2/2 | `-steps 2 fr.mgh` |
| `options-frames-files` | pass | 2/2 | `-steps 2 -b 0.5 -norm n.mgh -fsamples fs.mgh -write_mean mean.mgh fr.mgh` |
| `options-frames-two` | expected-divergence | 1/2 | `-steps 2 -d 1 0 0 h.mgh fr.mgh @v.gca` |
| `options-atlas-gcz` | pass | 2/2 | `-scales 0 -t t.lta h.mgh @z.gcz` |
| `options-name-99` | pass | 2/2 | `-scales 0 -t t.lta h.mgh >nnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnn… |
| `options-name-100` | expected-divergence | 2/2 | `-scales 0 -t t.lta h.mgh >nnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnnn… |
| `options-contrast` | expected-divergence | 2/2 | `-contrast h.mgh` |
| `options-debug-voxel` | pass | 2/2 | `-steps 2 -debug_voxel 5 6 7 h.mgh` |
| `options-debug-voxel-lscale` | pass | 2/2 | `-steps 2 -debug_voxel 5 6 7 -lscale 4 3 -lscale 2 0.7 h.mgh` |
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
