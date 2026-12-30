# Parity: FreeSurfer mri_ca_label: the clean room

**All cases agree.** 312 cases on the `standard` tier: 220 pass, 0 rejected by both, 92 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_ca_label (the clean room, crates/larmorx-fs-atlas)
- **Reference:** FreeSurfer 8.2.0's mri_ca_label, on the same input (oracle cache)
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-29 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-mri-ca-label-clean-room --tier standard`
- **Original programs:** 281 runs: 273 from the oracle cache, 8 run; cache `<workspace>/oracles/cache`, mode `use`

## Thresholds

| Quantity | Requirement |
|---|---|
| the labels, and the labels after every step of the method | FreeSurfer's, every voxel |
| the label intensities, the renormalised atlas | FreeSurfer's, every byte |
| recon-all's call with thirteen other morphs of each head | FreeSurfer's labels, intensities and output |
| the output | FreeSurfer's, line by line, but for times, memory and thread counts |
| the options on the recorded heads, changed by a seed, with FreeSurfer's atlas | FreeSurfer's exit status, output and files, with --upstream-defects reproduce |
| the options and the command line | FreeSurfer's exit status, output, messages and files (the date apart; every defect with --upstream-defects reproduce) |
| threads | identical files at 1, 2, 3 and 8 threads |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| head | 24 | 24 | 0 | 0 | 0 |
| heads | 39 | 39 | 0 | 0 | 0 |
| morphs | 6 | 6 | 0 | 0 | 0 |
| options | 242 | 150 | 0 | 92 | 0 |
| threads | 1 | 1 | 0 | 0 | 0 |

## Expected divergences

| Case | Reason |
|---|---|
| `options-putamen` | FS-332: the output keeps its colour table and command lines; FreeSurfer loses them with an error |
| `options-putamen-3` | FS-332: the output keeps its colour table and command lines; FreeSurfer loses them with an error |
| `options-putamen-lines` | FS-332: the output keeps its colour table and command lines; FreeSurfer loses them with an error |
| `options-affine-align-ventricles` | FS-1804: the distance inside the atlas's own ventricle counts; FreeSurfer multiplies it by a number it never sets |
| `options-affine-ras` | FS-01: no NUL byte after an error's text |
| `options-affine-ras-align` | FS-01: no NUL byte after an error's text |
| `options-renormalize-missing` | FS-01: no NUL byte after an error's text |
| `options-flash-no-tissue` | FS-01: no NUL byte after an error's text |
| `options-iterate-crash` | FS-1352: every label of the atlas is looked at; FreeSurfer crashes without a label above 100 |
| `options-iterate-float` | FS-1352: every label of the atlas is looked at; FreeSurfer crashes without a label above 100 |
| `options-heq-missing` | FS-01: no NUL byte after an error's text |
| `options-wm-integers` | FS-1426: the segmentation's own values are read; FreeSurfer reads any as bytes |
| `options-fwm-integers` | FS-1426: the segmentation's own values are read; FreeSurfer reads any as bytes |
| `options-wm-missing` | FS-01: no NUL byte after an error's text |
| `options-example-missing` | FS-01: no NUL byte after an error's text |
| `options-mri-flash` | FS-01: no NUL byte after an error's text |
| `options-mri-lh-smooth` | FS-2192: 0 where the atlas has no class of the likeliest label; FreeSurfer leaves the input's values |
| `options-temporal-lobe` | FS-1440: the temporal lobe's step is done; FreeSurfer always crashes in it |
| `options-temporal-lobe-missing` | FS-01: no NUL byte after an error's text |
| `options-fcd` | FS-1427, FS-1428: hypointensities keep their side, white matter is compared with its own side's cortex |
| `options-fcd-plain` | FS-1427, FS-1428: hypointensities keep their side, white matter is compared with its own side's cortex |
| `options-alone-aqueduct` | FS-1438: the aqueduct is not continued to a ventricle that is not there; FreeSurfer crashes |
| `options-aqueduct-missing` | FS-01: no NUL byte after an error's text |
| `options-edges` | FS-1431, FS-1432: a voxel is held against its own label's class, white matter that stays is not counted |
| `options-edges-plain` | FS-1431, FS-1432: a voxel is held against its own label's class, white matter that stays is not counted |
| `options-edges-all` | FS-1431, FS-1432: a voxel is held against its own label's class, white matter that stays is not counted |
| `options-edges-steps` | FS-1431, FS-1432: a voxel is held against its own label's class, white matter that stays is not counted |
| `options-gsmooth` | FS-2190: a smoothed atlas keeps the training counts of its prior points |
| `options-gsmooth-tissue` | FS-2190: a smoothed atlas keeps the training counts of its prior points |
| `options-gsmooth-align` | FS-2190: a smoothed atlas keeps the training counts of its prior points |
| `options-wmsa` | FS-1435: the white matter's own covariance, and a missing caudate told by its name; FS-2191: the priors of all the hypointensities of a node |
| `options-wmsa-dark` | FS-1435: the white matter's own covariance, and a missing caudate told by its name; FS-2191: the priors of all the hypointensities of a node |
| `options-wmsa-surf-missing` | FS-01: no NUL byte after an error's text |
| `options-wmsa-surf-off` | FS-608: a surface outside the volume named as the reason; FreeSurfer says that it could not allocate memory |
| `options-wmsa-previous` | FS-1427, FS-1428: hypointensities keep their side, white matter is compared with its own side's cortex |
| `options-histo-norm` | FS-1354, FS-1355: a label the list has not keeps its means, the first subject counts |
| `options-histo-norm-align` | FS-1354, FS-1355: a label the list has not keeps its means, the first subject counts |
| `options-conform` | FS-01: no NUL byte after an error's text |
| `options-likelihood-no-type` | FS-01: no NUL byte after an error's text |
| `options-letter-f-float` | FS-291: an input that is not of bytes is refused; FreeSurfer reads it as bytes |
| `options-letter-f-short` | FS-291: an input that is not of bytes is refused; FreeSurfer reads it as bytes |
| `options-letter-l` | FS-01: no NUL byte after an error's text |
| `options-no-atlas` | FS-01: no NUL byte after an error's text |
| `options-not-an-atlas` | FS-339: a file that is no atlas ends the program with a message; FreeSurfer crashes after lines that depend on its bytes |
| `options-no-input` | FS-01: no NUL byte after an error's text |
| `options-no-transform` | FS-01: no NUL byte after an error's text |
| `options-no-lta` | FS-01: no NUL byte after an error's text |
| `options-two-inputs` | FS-01: no NUL byte after an error's text |
| `options-count-labels-none` | FS-01: no NUL byte after an error's text |
| `options-two-align` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `options-two-float-first` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `options-two-affine-align` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `options-two-affine-align-float` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `options-three-affine-align` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `options-two-lh` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `options-two-nowmsa` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `options-two-novar` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `options-two-lscale` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `options-two-renormalize` | FS-01: no NUL byte after an error's text |
| `options-two-example` | FS-01: no NUL byte after an error's text |
| `options-two-histogram` | FS-1721: the width of the second input's peak, which FreeSurfer sums over the memory beside its histogram |
| `options-two-normpd-align` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `options-one-normpd` | FS-01: no NUL byte after an error's text |
| `options-two-edges` | FS-1431, FS-1432: a voxel is held against its own label's class, white matter that stays is not counted |
| `options-two-fcd` | FS-1427, FS-1428: hypointensities keep their side, white matter is compared with its own side's cortex |
| `options-two-wmsa` | FS-1435: the white matter's own covariance, and a missing caudate told by its name; FS-2191: the priors of all the hypointensities of a node |
| `options-two-iterate` | FS-1352: every label of the atlas is looked at; FreeSurfer crashes without a label above 100 |
| `options-two-cross-sequence` | FS-1352: every label of the atlas is looked at; FreeSurfer crashes without a label above 100 |
| `options-two-lh-bright` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `options-two-gsmooth` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `options-two-histo-norm` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `options-two-histo-norm-plain` | FS-1354, FS-1355: a label the list has not keeps its means, the first subject counts |
| `options-two-conform` | FS-01: no NUL byte after an error's text |
| `options-two-flash` | FS-1721: the width of the second input's peak, which FreeSurfer sums over the memory beside its histogram |
| `options-two-flash-align` | FS-1721: the width of the second input's peak, which FreeSurfer sums over the memory beside its histogram |
| `options-two-flash-raw` | FS-1721: the width of the second input's peak, which FreeSurfer sums over the memory beside its histogram |
| `options-two-tissue` | FS-1721: the width of the second input's peak, which FreeSurfer sums over the memory beside its histogram |
| `options-two-tissue-steps` | FS-1721: the width of the second input's peak, which FreeSurfer sums over the memory beside its histogram |
| `options-two-missing` | FS-01: no NUL byte after an error's text |
| `options-three-align` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `options-three-options` | FS-1431, FS-1432: a voxel is held against its own label's class, white matter that stays is not counted |
| `options-three-fcd` | FS-1427, FS-1428: hypointensities keep their side, white matter is compared with its own side's cortex |
| `options-thin-align` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `options-derivative-z` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `options-derivatives-align` | FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in images of bytes too |
| `options-derivatives-of-two` | FS-342: the derivatives of several images are made; FreeSurfer crashes |
| `options-derivatives-missing` | FS-01: no NUL byte after an error's text |
| `options-no-previous` | FS-01: no NUL byte after an error's text |
| `options-no-mask` | FS-01: no NUL byte after an error's text |
| `options-no-intensities` | FS-01: no NUL byte after an error's text |
| `options-no-insert` | FS-01: no NUL byte after an error's text |
| `options-no-folder` | FS-01: no NUL byte after an error's text |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (3bb95adbaaa8) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |
| nibabel | 5.4.2 |

## Notes

A program-level clean room. The specification's rule (`specs/mri_ca_label.md` §7.3) would judge one with visiting orders of its own against FreeSurfer's labels with other orders (one labelled voxel in a hundred changes); this one visits the voxels in FreeSurfer's orders and rounds where FreeSurfer's rounding decides, so every voxel can be asked for. How: `validation/investigations/freesurfer-cleanroom-calabel/README.md`. The replica will be in `larmorx-freesurfer`.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `ds000005-sub-01-steps` | pass | 6/6 | recon-all's call: the recorded files, the labels after every step |
| `ds000005-sub-01-n1` | pass | 5/5 | recon-all's call: voxels moved by one unit |
| `ds000005-sub-01-n2` | pass | 5/5 | recon-all's call: voxels moved by one unit, other ones |
| `ds000005-sub-01-b1` | pass | 5/5 | recon-all's call: the last bit of some of the morph's positions changed |
| `ds000228-sub-pixar008-steps` | pass | 6/6 | recon-all's call: the recorded files, the labels after every step |
| `ds000228-sub-pixar008-n1` | pass | 5/5 | recon-all's call: voxels moved by one unit |
| `ds000228-sub-pixar008-n2` | pass | 5/5 | recon-all's call: voxels moved by one unit, other ones |
| `ds000228-sub-pixar008-b1` | pass | 5/5 | recon-all's call: the last bit of some of the morph's positions changed |
| `ds002422-sub-02-steps` | pass | 6/6 | recon-all's call: the recorded files, the labels after every step |
| `ds002422-sub-02-n1` | pass | 5/5 | recon-all's call: voxels moved by one unit |
| `ds002422-sub-02-n2` | pass | 5/5 | recon-all's call: voxels moved by one unit, other ones |
| `ds002422-sub-02-b1` | pass | 5/5 | recon-all's call: the last bit of some of the morph's positions changed |
| `ds004173-sub-603309-steps` | pass | 6/6 | recon-all's call: the recorded files, the labels after every step |
| `ds004173-sub-603309-n1` | pass | 5/5 | recon-all's call: voxels moved by one unit |
| `ds004173-sub-603309-n2` | pass | 5/5 | recon-all's call: voxels moved by one unit, other ones |
| `ds004173-sub-603309-b1` | pass | 5/5 | recon-all's call: the last bit of some of the morph's positions changed |
| `ds005003-sub-RS001-steps` | pass | 6/6 | recon-all's call: the recorded files, the labels after every step |
| `ds005003-sub-RS001-n1` | pass | 5/5 | recon-all's call: voxels moved by one unit |
| `ds005003-sub-RS001-n2` | pass | 5/5 | recon-all's call: voxels moved by one unit, other ones |
| `ds005003-sub-RS001-b1` | pass | 5/5 | recon-all's call: the last bit of some of the morph's positions changed |
| `ds005454-sub-16-steps` | pass | 6/6 | recon-all's call: the recorded files, the labels after every step |
| `ds005454-sub-16-n1` | pass | 5/5 | recon-all's call: voxels moved by one unit |
| `ds005454-sub-16-n2` | pass | 5/5 | recon-all's call: voxels moved by one unit, other ones |
| `ds005454-sub-16-b1` | pass | 5/5 | recon-all's call: the last bit of some of the morph's positions changed |
| `ds000005-sub-01-morphs` | pass | 1/1 | recon-all's call with FreeSurfer's morphs of six moved inputs and the clean room's seven of mri_ca_register's trial |
| `ds000228-sub-pixar008-morphs` | pass | 1/1 | recon-all's call with FreeSurfer's morphs of six moved inputs and the clean room's seven of mri_ca_register's trial |
| `ds002422-sub-02-morphs` | pass | 1/1 | recon-all's call with FreeSurfer's morphs of six moved inputs and the clean room's seven of mri_ca_register's trial |
| `ds004173-sub-603309-morphs` | pass | 1/1 | recon-all's call with FreeSurfer's morphs of six moved inputs and the clean room's seven of mri_ca_register's trial |
| `ds005003-sub-RS001-morphs` | pass | 1/1 | recon-all's call with FreeSurfer's morphs of six moved inputs and the clean room's seven of mri_ca_register's trial |
| `ds005454-sub-16-morphs` | pass | 1/1 | recon-all's call with FreeSurfer's morphs of six moved inputs and the clean room's seven of mri_ca_register's trial |
| `heads-plain` | pass | 2/2 | `norm.mgz t.m3z {atlas} o.mgz` on ds000005 |
| `heads-edges` | pass | 2/2 | `-e 1 -w 1 step norm.mgz t.m3z {atlas} o.mgz` on ds000228 |
| `heads-edges-align` | pass | 2/2 | `-e 1 -w 1 step -write_likelihood lk.mgz -relabel_unlikely 9 .3 -prior 0.5 -align norm.mgz t.m3z {atlas} o.mgz` on ds00… |
| `heads-expand` | pass | 2/2 | `-expand -w 1 step norm.mgz t.m3z {atlas} o.mgz` on ds004173 |
| `heads-expand-example` | pass | 2/2 | `-expand -example ex.mgz exseg.mgz norm.mgz t.m3z {atlas} o.mgz` on ds000005 |
| `heads-passes-0` | pass | 2/2 | `-n 0 -fwm wm.mgz norm.mgz t.m3z {atlas} o.mgz` on ds000005 |
| `heads-passes-1` | pass | 2/2 | `-n 1 -write_likelihood lk.mgz -write_probs pb -wmsa_probs wp norm.mgz t.m3z {atlas} o.mgz` on ds002422 |
| `heads-passes-2` | pass | 2/2 | `-n 2 -vent-fix 3 2000 2 norm.mgz t.m3z {atlas} o.mgz` on ds005003 |
| `heads-wm-topology` | pass | 2/2 | `-wm wm.mgz -w 1 step -vent_topo_dist 1 -vent_topo_volume_thresh1 10 -vent_topo_volume_thresh2 1000 -insert-from-seg se… |
| `heads-big-ventricles` | pass | 2/2 | `-bigventricles -vent-fix 3 2000 2 -w 1 step norm.mgz t.m3z {atlas} o.mgz` on ds005003 |
| `heads-big-ventricles-align` | pass | 2/2 | `-bigventricles -align -vent-fix 3 2000 2 norm.mgz t.m3z {atlas} o.mgz` on ds005003 |
| `heads-dysplasias-mask` | pass | 2/2 | `-fcd -m bm.mgz -write_likelihood lk.mgz -a 1 norm.mgz t.m3z {atlas} o.mgz` on ds002422 |
| `heads-statistics` | pass | 2/2 | `-novar -lscale 2 1.1 -lscale 3 .95 -a 1 -n 3 -write_likelihood lk.mgz norm.mgz t.m3z {atlas} o.mgz` on ds005454 |
| `heads-regularize` | pass | 2/2 | `-regularize .3 -regularize_mean .2 -nocerebellum -nowmsa -insert-wm-bet-putctx 2 -write_likelihood lk.mgz norm.mgz t.m… |
| `heads-previous` | pass | 2/2 | `-r seg.mgz -e 1 -expand -bigventricles -m bm.mgz -cblum-from-seg exseg.mgz norm.mgz t.m3z {atlas} o.mgz` on ds000005 |
| `heads-right-histogram` | pass | 2/2 | `-rh -h -relabel_unlikely 5 .1 -w 1 step -write_likelihood lk.mgz norm.mgz t.m3z {atlas} o.mgz` on ds002422 |
| `heads-gaussian` | pass | 2/2 | `-gsmooth 3 -w 1 step -write_likelihood lk.mgz -relabel_unlikely 5 .1 norm.mgz t.m3z {atlas} o.mgz` on ds005454 |
| `heads-subjects` | pass | 2/2 | `-histo-norm -w 1 step -write_likelihood lk.mgz norm.mgz t.m3z {atlas} o.mgz` on ds002422 |
| `heads-iterate` | pass | 2/2 | `-renormalize_iter 9 1 -w 1 step -save_gca q.gca -write_likelihood lk.mgz norm.mgz t.m3z {stem} o.mgz` on ds000228 |
| `heads-cross-sequence` | pass | 2/2 | `-cross-sequence -save_gca q.gca -write_likelihood lk.mgz norm.mgz t.m3z {stem} o.mgz` on ds004173 |
| `heads-tissues` | pass | 2/2 | `-cross-sequence-new -w 1 step -save_gca q.gca -write_likelihood lk.mgz norm.mgz t.m3z {atlas} o.mgz` on ds005454 |
| `heads-aqueduct` | pass | 2/2 | `-sa-aqueduct seg.mgz norm.mgz o.mgz` on ds004173 |
| `heads-aqueduct-other` | pass | 2/2 | `-sa-aqueduct seg.mgz bm.mgz o.mgz` on ds000228 |
| `heads-affine` | pass | 2/2 | `-prior 0.5 -relabel_unlikely 9 .3 -w 1 step norm.mgz t.lta {atlas} o.mgz` on ds004173 |
| `heads-affine-align` | pass | 2/2 | `-relabel_unlikely 9 .3 -prior 0.5 -align -w 1 step norm.mgz t.lta {atlas} o.mgz` on ds000005 |
| `heads-flash-parms` | pass | 2/2 | `-flash_parms fp.txt -save_gca q.gca -w 1 step -relabel_unlikely 9 .3 -prior 0.5 -align norm.mgz t.m3z {atlas} o.mgz` o… |
| `heads-flash` | pass | 2/2 | `-flash -tr 20 -te 3 -alpha 30 -w 1 step -write_likelihood lk.mgz norm.mgz t.m3z {pd} o.mgz` on ds002422 |
| `heads-mri` | pass | 2/2 | `-mri ml.mgz norm.mgz t.m3z {atlas} o.mgz` on ds004173 |
| `heads-mri-lh` | pass | 2/2 | `-lh -mri ml.mgz norm.mgz t.m3z {atlas} o.mgz` on ds004173 |
| `heads-mri-rh` | pass | 2/2 | `-rh -mri ml.mgz norm.mgz t.m3z {atlas} o.mgz` on ds004173 |
| `heads-mri-nocerebellum` | pass | 2/2 | `-nocerebellum -mri ml.mgz norm.mgz t.m3z {atlas} o.mgz` on ds004173 |
| `heads-mri-nowmsa` | pass | 2/2 | `-nowmsa -mri ml.mgz norm.mgz t.m3z {atlas} o.mgz` on ds004173 |
| `heads-mri-a` | pass | 2/2 | `-a 2 -mri ml.mgz norm.mgz t.m3z {atlas} o.mgz` on ds004173 |
| `heads-mri-novar` | pass | 2/2 | `-novar -mri ml.mgz norm.mgz t.m3z {atlas} o.mgz` on ds004173 |
| `heads-mri-lscale` | pass | 2/2 | `-lscale 2 1.1 -mri ml.mgz norm.mgz t.m3z {atlas} o.mgz` on ds004173 |
| `heads-mri-h` | pass | 2/2 | `-h -mri ml.mgz norm.mgz t.m3z {atlas} o.mgz` on ds004173 |
| `heads-mri-example` | pass | 2/2 | `-example ex.mgz exseg.mgz -mri ml.mgz norm.mgz t.m3z {atlas} o.mgz` on ds004173 |
| `heads-mri-renormalize` | pass | 2/2 | `-renormalize re.txt -mri ml.mgz norm.mgz t.m3z {atlas} o.mgz` on ds004173 |
| `heads-mri-conform` | pass | 2/2 | `-conform -mri ml.mgz norm.mgz t.m3z {atlas} o.mgz` on ds004173 |
| `options-recon-all` | pass | 2/2 | `-relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-other-head` | pass | 2/2 | `-relabel_unlikely 9 .3 -prior 0.5 -align g.mgh h.m3z a.gca o.mgh` |
| `options-plain` | pass | 2/2 | `h.mgh h.m3z a.gca o.mgh` |
| `options-short` | pass | 2/2 | `-relabel_unlikely 9 .3 -prior 0.5 -align s.mgh h.m3z a.gca o.mgh` |
| `options-float` | pass | 2/2 | `-relabel_unlikely 9 .3 -prior 0.5 -align f.mgh h.m3z a.gca o.mgh` |
| `options-past-the-faces` | pass | 2/2 | `-relabel_unlikely 9 .3 -prior 0.5 -align h.mgh p.m3z a.gca o.mgh` |
| `options-steps` | pass | 2/2 | `-w 1 step -relabel_unlikely 9 .3 -prior 0.5 -align -write_renorm r.gca -save_gca q.gca h.mgh h.m3z a.gca o.mgh` |
| `options-nogibbs` | pass | 2/2 | `-nogibbs -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-pregibbs` | pass | 2/2 | `-pregibbs p.mgh -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-lh` | pass | 2/2 | `-lh -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-rh` | pass | 2/2 | `-rh -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-nocerebellum` | pass | 2/2 | `-nocerebellum -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-nowmsa` | pass | 2/2 | `-nowmsa -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-lh-atlas` | pass | 2/2 | `-lh -save_gca q.gca -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-rh-atlas` | pass | 2/2 | `-rh -save_gca q.gca -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-lh-steps` | pass | 2/2 | `-w 1 step -lh -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-rh-steps` | pass | 2/2 | `-w 1 step -rh -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-nocerebellum-atlas` | pass | 2/2 | `-nocerebellum -save_gca q.gca h.mgh h.m3z a.gca o.mgh` |
| `options-nowmsa-atlas` | pass | 2/2 | `-nowmsa -save_gca q.gca -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-topology` | pass | 2/2 | `-vent_topo_dist 1 -vent_topo_volume_thresh1 5 -vent_topo_volume_thresh2 40 -relabel_unlikely 9 .3 -prior 0.5 -align h.… |
| `options-prior` | pass | 2/2 | `-prior 2 h.mgh h.m3z a.gca o.mgh` |
| `options-window-5` | pass | 2/2 | `-relabel_unlikely 5 .1 h.mgh h.m3z a.gca o.mgh` |
| `options-insert` | pass | 2/2 | `-insert-from-seg seg.mgh 8 47 -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-cerebellum-from` | pass | 2/2 | `-cblum-from-seg seg.mgh -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-putamen` | expected-divergence | 4/4 | `-insert-wm-bet-putctx 1 -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-putamen-3` | expected-divergence | 4/4 | `-insert-wm-bet-putctx 3 h.mgh h.m3z a.gca o.mgh` |
| `options-putamen-lines` | expected-divergence | 4/4 | `-insert-wm-bet-putctx 1 c.mgh h.m3z a.gca o.mgh` |
| `options-lines` | pass | 2/2 | `c.mgh h.m3z a.gca o.mgh` |
| `options-previous-lines` | pass | 2/2 | `-r k.mgh c.mgh h.m3z a.gca o.mgh` |
| `options-intensities` | pass | 2/2 | `-ri i.txt h.mgh h.m3z a.gca o.mgh` |
| `options-intensities-2` | pass | 2/2 | `-ri i.txt -read_intensities j.txt h.mgh h.m3z a.gca o.mgh` |
| `options-novar` | pass | 2/2 | `-novar h.mgh h.m3z a.gca o.mgh` |
| `options-lscale` | pass | 2/2 | `-lscale 3 1.05 h.mgh h.m3z a.gca o.mgh` |
| `options-lscale-align` | pass | 2/2 | `-lscale 3 1.05 -write_renorm r.gca -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-lscale-2` | pass | 2/2 | `-lscale 3 1.05 -lscale 17 0.9 h.mgh h.m3z a.gca o.mgh` |
| `options-regularize` | pass | 2/2 | `-regularize 0.3 -regularize_mean 0.2 h.mgh h.m3z a.gca o.mgh` |
| `options-smooth` | pass | 2/2 | `-a 3 h.mgh h.m3z a.gca o.mgh` |
| `options-nohippo` | pass | 2/2 | `-nohippo -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-previous` | pass | 2/2 | `-r k.mgh h.mgh h.m3z a.gca o.mgh` |
| `options-previous-align` | pass | 2/2 | `-r k.mgh -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-previous-bytes` | pass | 2/2 | `-r kb.mgh -w 1 step h.mgh h.m3z a.gca o.mgh` |
| `options-mask` | pass | 2/2 | `-m m.mgh -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-passes` | pass | 2/2 | `-n 1 -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-snapshots` | pass | 2/2 | `-w 2 snap h.mgh h.m3z a.gca o.mgh` |
| `options-affine` | pass | 2/2 | `h.mgh h.lta a.gca o.mgh` |
| `options-affine-align` | pass | 2/2 | `-relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.lta a.gca o.mgh` |
| `options-affine-align-lh` | pass | 2/2 | `-lh -relabel_unlikely 9 .3 -prior 0.5 -align -write_renorm r.gca h.mgh h.lta a.gca o.mgh` |
| `options-affine-align-float` | pass | 2/2 | `-relabel_unlikely 9 .3 -prior 0.5 -align f.mgh h.lta a.gca o.mgh` |
| `options-affine-align-short` | pass | 2/2 | `-nocerebellum -relabel_unlikely 9 .3 -prior 0.5 -align s.mgh h.lta a.gca o.mgh` |
| `options-affine-align-ventricles` | expected-divergence | 3/3 | `-bigventricles -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.lta a.gca o.mgh` |
| `options-affine-ras` | expected-divergence | 3/3 | `h.mgh ras.lta a.gca o.mgh` |
| `options-affine-ras-align` | expected-divergence | 3/3 | `-w 1 step -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh ras.lta a.gca o.mgh` |
| `options-identity` | pass | 2/2 | `h.mgh none a.gca o.mgh` |
| `options-threads` | pass | 2/2 | `-threads 3 h.mgh h.m3z a.gca o.mgh` |
| `options-nothing` | pass | 2/2 | `-pthresh 0.5 -niter 3 -no_old_renormalize -nobigventricles -tr 20 -te 3 -alpha 30 h.mgh h.m3z a.gca o.mgh` |
| `options-example` | pass | 2/2 | `-example g.mgh k.mgh -save_gca q.gca h.mgh h.m3z a.gca o.mgh` |
| `options-example-align` | pass | 2/2 | `-example g.mgh k.mgh -write_renorm r.gca -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-renormalize` | pass | 2/2 | `-renormalize r.txt h.mgh h.m3z a.gca o.mgh` |
| `options-renormalize-align` | pass | 2/2 | `-RENORM r.txt -write_renorm r.gca -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-renormalize-missing` | expected-divergence | 3/3 | `-renormalize none.txt h.mgh h.m3z a.gca o.mgh` |
| `options-flash-no-tissue` | expected-divergence | 3/3 | `-flash h.mgh h.m3z a.gca o.mgh` |
| `options-flash` | pass | 2/2 | `-flash -save_gca q.gca t.mgh h.m3z pd.gca o.mgh` |
| `options-flash-align` | pass | 2/2 | `-flash -write_renorm r.gca -relabel_unlikely 9 .3 -prior 0.5 -align t.mgh h.m3z pd.gca o.mgh` |
| `options-tissue-atlas` | pass | 2/2 | `t.mgh h.m3z pd.gca o.mgh` |
| `options-histogram` | pass | 2/2 | `-h h.mgh h.m3z a.gca o.mgh` |
| `options-histogram-align` | pass | 2/2 | `-h -write_renorm r.gca -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-iterate` | pass | 2/2 | `-renormalize_iter 9 1 -save_gca q.gca -w 1 step h.mgh h.m3z pons.gca o.mgh` |
| `options-iterate-crash` | expected-divergence | 3/3 | `-renormalize_iter 9 2 h.mgh h.m3z a.gca o.mgh` |
| `options-iterate-float` | expected-divergence | 3/3 | `-renormalize_iter 0 1 -save_gca q.gca -relabel_unlikely 5 .1 f.mgh h.lta pons.gca o.mgh` |
| `options-cross-sequence` | pass | 2/2 | `-cross-sequence -save_gca q.gca g.mgh h.m3z pons.gca o.mgh` |
| `options-cross-sequence-new` | pass | 2/2 | `-cross-sequence-new -save_gca q.gca -w 1 step h.mgh h.m3z a.gca o.mgh` |
| `options-cross-sequence-new-dark` | pass | 2/2 | `-cross_sequence_new -save_gca q.gca x.mgh h.m3z pons.gca o.mgh` |
| `options-heq-align` | pass | 2/2 | `-heq g.mgh -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-heq-missing` | expected-divergence | 3/3 | `-heq none.mgh h.mgh h.m3z a.gca o.mgh` |
| `options-wm-window` | pass | 2/2 | `-wm wm.mgh -relabel_unlikely 5 .1 -w 1 step h.mgh h.m3z a.gca o.mgh` |
| `options-fwm-steps` | pass | 2/2 | `-fwm wm.mgh -w 1 step -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-wm-integers` | expected-divergence | 3/3 | `-wm wi.mgh h.mgh h.m3z a.gca o.mgh` |
| `options-fwm-integers` | expected-divergence | 3/3 | `-fwm wi.mgh h.mgh h.m3z a.gca o.mgh` |
| `options-wm-missing` | expected-divergence | 3/3 | `-wm none.mgh h.mgh h.m3z a.gca o.mgh` |
| `options-example-missing` | expected-divergence | 3/3 | `-example none.mgh k.mgh h.mgh h.m3z a.gca o.mgh` |
| `options-mri-tissue` | pass | 2/2 | `-flash_parms fp.txt -mri ml.mgh -tr 25 -te 4 -alpha 20 h.mgh h.m3z a.gca o.mgh` |
| `options-mri-flash` | expected-divergence | 3/3 | `-flash -mri ml.mgh t.mgh h.m3z pd.gca o.mgh` |
| `options-mri-lh-smooth` | expected-divergence | 3/3 | `-lh -nowmsa -a 1 -mri ml.mgh -example g.mgh k.mgh h.mgh h.m3z a.gca o.mgh` |
| `options-mri-other` | pass | 2/2 | `-mri ml.mgh k.mgh h.m3z a.gca o.mgh` |
| `options-temporal-lobe` | expected-divergence | 3/3 | `-tl a.gca -w 1 step h.mgh h.m3z a.gca o.mgh` |
| `options-temporal-lobe-missing` | expected-divergence | 3/3 | `-tl none.gca h.mgh h.m3z a.gca o.mgh` |
| `options-fcd` | expected-divergence | 3/3 | `-fcd -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-fcd-plain` | expected-divergence | 3/3 | `-fcd h.mgh h.m3z a.gca o.mgh` |
| `options-big-ventricles` | pass | 2/2 | `-bigventricles -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-big-ventricles-plain` | pass | 2/2 | `-bigventricles h.mgh h.m3z a.gca o.mgh` |
| `options-vent-fix` | pass | 2/2 | `-vent-fix 5 1000 1 -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-vent-fix-plain` | pass | 2/2 | `-vent-fix -1 100000 3 h.mgh h.m3z a.gca o.mgh` |
| `options-vent-fix-few` | pass | 2/2 | `-vent-fix 0 3 2 h.mgh h.m3z a.gca o.mgh` |
| `options-alone-vent-fix` | pass | 2/2 | `-sa-vent-fix 3 1000 1 n.mgh m.mgh o.mgh` |
| `options-alone-vent-fix-all` | pass | 2/2 | `-sa-vent-fix -1 100000 3 n.mgh h.mgh o.mgh` |
| `options-alone-aqueduct` | expected-divergence | 3/3 | `-sa-aqueduct k.mgh h.mgh o.mgh` |
| `options-aqueduct` | pass | 2/2 | `-sa-aqueduct aq.mgh aqv.mgh o.mgh` |
| `options-aqueduct-bytes` | pass | 2/2 | `-sa-aqueduct aqb.mgh aqv.mgh o.mgz` |
| `options-aqueduct-gap` | pass | 2/2 | `-sa-aqueduct aqgap.mgh aqv.mgh o.mgh` |
| `options-aqueduct-open` | pass | 2/2 | `-sa-aqueduct aqopen.mgh aqopenv.mgh o.mgh` |
| `options-aqueduct-uneven` | pass | 2/2 | `-sa-aqueduct aqrow.mgh aqrowv.mgh o.mgh` |
| `options-aqueduct-upright` | pass | 2/2 | `-sa-aqueduct aqup.mgh aqupv.mgh o.mgh` |
| `options-aqueduct-sizes` | pass | 2/2 | `-sa-aqueduct aq.mgh aqrowv.mgh o.mgh` |
| `options-aqueduct-missing` | expected-divergence | 3/3 | `-sa-aqueduct aq.mgh none.mgh o.mgh` |
| `options-edges` | expected-divergence | 3/3 | `-e 1 -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-edges-plain` | expected-divergence | 3/3 | `-e 2 h.mgh h.m3z a.gca o.mgh` |
| `options-edges-all` | expected-divergence | 3/3 | `-e 1 -w 1 step -save_gca q.gca -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-edges-steps` | expected-divergence | 3/3 | `-e 2 -w 1 step h.mgh h.m3z a.gca o.mgh` |
| `options-gsmooth` | expected-divergence | 3/3 | `-gsmooth 1 h.mgh h.m3z a.gca o.mgh` |
| `options-gsmooth-tissue` | expected-divergence | 3/3 | `-gsmooth 5 -w 1 step -write_likelihood lk.mgz -flash t.mgh h.m3z pd.gca o.mgh` |
| `options-gsmooth-align` | expected-divergence | 3/3 | `-gsmooth 2 -w 1 step -write_renorm r.gca -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-wmsa` | expected-divergence | 3/4 | `-wmsa h.mgh h.m3z a.gca o.mgh` |
| `options-wmsa-sides` | pass | 2/2 | `-wmsa -w 1 step h.mgh h.m3z sides.gca o.mgh` |
| `options-wmsa-dark` | expected-divergence | 3/3 | `-wmsa -wmsa_probs wp -w 1 step -relabel_unlikely 9 .3 -prior 0.5 -align dark.mgh h.m3z sides.gca o.mgh` |
| `options-wmsa-surf` | pass | 2/2 | `-wmsa -surf . in dark.mgh h.m3z sides.gca o.mgh` |
| `options-wmsa-surf-moved` | pass | 2/2 | `-wmsa -surf . moved x.mgh h.m3z sides.gca o.mgh` |
| `options-wmsa-surf-missing` | expected-divergence | 1/3 | `-wmsa -surf . none dark.mgh h.m3z sides.gca o.mgh` |
| `options-wmsa-surf-off` | expected-divergence | 3/3 | `-wmsa -surf . off dark.mgh h.m3z sides.gca o.mgh` |
| `options-surf-alone` | pass | 2/2 | `-surf . in dark.mgh h.m3z sides.gca o.mgh` |
| `options-wmsa-previous` | expected-divergence | 3/3 | `-wmsa -fcd -r k.mgh -nogibbs dark.mgh h.lta sides.gca o.mgh` |
| `options-histo-norm` | expected-divergence | 3/3 | `-histo-norm h.mgh h.m3z a.gca o.mgh` |
| `options-histo-norm-align` | expected-divergence | 3/3 | `-histo-norm -write_renorm r.gca -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-far` | pass | 2/2 | `-write_likelihood lk.mgz -write_probs pb x.mgh h.m3z a.gca o.mgh` |
| `options-flash-parms` | pass | 2/2 | `-flash_parms fp.txt -a 1 h.mgh h.m3z a.gca o.mgh` |
| `options-conform` | expected-divergence | 3/3 | `-conform h.mgh h.m3z a.gca o.mgh` |
| `options-likelihood` | pass | 2/2 | `-write_likelihood lk.mgz -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-likelihood-plain` | pass | 2/2 | `-write_likelihood lk.mgz h.mgh h.m3z a.gca o.mgh` |
| `options-likelihood-no-type` | expected-divergence | 1/3 | `-write_likelihood lk h.mgh h.m3z a.gca o.mgh` |
| `options-probs` | pass | 2/2 | `-write_probs pb -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-probs-plain` | pass | 2/2 | `-write_probs pb h.mgh h.m3z a.gca o.mgh` |
| `options-expand` | pass | 2/2 | `-expand -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-expand-plain` | pass | 2/2 | `-expand h.mgh h.m3z a.gca o.mgh` |
| `options-wm` | pass | 2/2 | `-wm wm.mgh -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-wm-plain` | pass | 2/2 | `-wm wm.mgh h.mgh h.m3z a.gca o.mgh` |
| `options-fwm` | pass | 2/2 | `-fwm wm.mgh -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-fwm-plain` | pass | 2/2 | `-fwm wm.mgh h.mgh h.m3z a.gca o.mgh` |
| `options-mri` | pass | 2/2 | `-mri ml.mgh h.mgh h.m3z a.gca o.mgh` |
| `options-heq` | pass | 2/2 | `-heq g.mgh h.mgh h.m3z a.gca o.mgh` |
| `options-letter-f` | pass | 2/2 | `-f h.mgh h.m3z a.gca o.mgh` |
| `options-letter-f-float` | expected-divergence | 3/3 | `-f f.mgh h.m3z a.gca o.mgh` |
| `options-letter-f-short` | expected-divergence | 3/3 | `-f s.mgh h.m3z a.gca o.mgh` |
| `options-wmsa-probs` | pass | 2/2 | `-wmsa_probs wp h.mgh h.m3z a.gca o.mgh` |
| `options-alone-insert` | pass | 2/2 | `-sa-insert-from-seg seg.mgh 8 47 k.mgh o.mgh` |
| `options-alone-cerebellum` | pass | 2/2 | `-sa-cblum-from-seg seg.mgh k.mgh o.mgh` |
| `options-alone-putamen` | pass | 2/2 | `-sa-insert-wm-bet-putctx k.mgh 2 o.mgh` |
| `options-no-arguments` | pass | 2/2 | no arguments |
| `options-three-names` | pass | 2/2 | `h.mgh h.m3z a.gca` |
| `options-help` | pass | 2/2 | `--help` |
| `options-question` | pass | 2/2 | `-?` |
| `options-version` | pass | 2/2 | `--version` |
| `options-unknown` | pass | 2/2 | `-zzz h.mgh h.m3z a.gca o.mgh` |
| `options-letter-l` | expected-divergence | 3/3 | `-l a b h.mgh h.m3z a.gca o.mgh` |
| `options-no-atlas` | expected-divergence | 3/3 | `h.mgh h.m3z none.gca o.mgh` |
| `options-not-an-atlas` | expected-divergence | 3/3 | `h.mgh h.m3z h.mgh o.mgh` |
| `options-no-input` | expected-divergence | 3/3 | `none.mgh h.m3z a.gca o.mgh` |
| `options-no-transform` | expected-divergence | 3/3 | `h.mgh none.m3z a.gca o.mgh` |
| `options-no-lta` | expected-divergence | 3/3 | `h.mgh none.lta a.gca o.mgh` |
| `options-two-inputs` | expected-divergence | 3/3 | `h.mgh h.mgh h.m3z a.gca o.mgh` |
| `options-dim` | pass | 2/2 | `-w 1 step dim.mgh h.m3z a.gca o.mgh` |
| `options-negative` | pass | 2/2 | `-w 1 step neg.mgh h.m3z a.gca o.mgh` |
| `options-dim-align` | pass | 2/2 | `-w 1 step -relabel_unlikely 9 .3 -prior 0.5 -align dim.mgh h.m3z a.gca o.mgh` |
| `options-count-labels` | pass | 2/2 | `BUILD_GCA_HISTO=1 a.gca` |
| `options-count-labels-option` | pass | 2/2 | `BUILD_GCA_HISTO=1 -nogibbs two.gca h.m3z` |
| `options-count-labels-alone` | pass | 2/2 | `BUILD_GCA_HISTO=1 x.gca` |
| `options-count-labels-none` | expected-divergence | 3/3 | `BUILD_GCA_HISTO=1 none.gca` |
| `options-partial` | pass | 2/2 | `USE_PARTIAL_VOLUME_STUFF=1 -w 1 step h.mgh h.m3z a.gca o.mgh` |
| `options-partial-align` | pass | 2/2 | `USE_PARTIAL_VOLUME_STUFF=1 -relabel_unlikely 9 .3 -prior 0.5 -align f.mgh h.m3z a.gca o.mgh` |
| `options-partial-dark` | pass | 2/2 | `USE_PARTIAL_VOLUME_STUFF=1 -w 1 step x.mgh h.lta a.gca o.mgh` |
| `options-two-partial` | pass | 2/2 | `USE_PARTIAL_VOLUME_STUFF=1 -w 1 step h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two` | pass | 2/2 | `h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-align` | expected-divergence | 3/3 | `-relabel_unlikely 9 .3 -prior 0.5 -align -write_renorm r.gca -save_gca q.gca h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-steps` | pass | 2/2 | `-w 1 step -relabel_unlikely 5 .1 h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-pregibbs` | pass | 2/2 | `-pregibbs p.mgh h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-float` | pass | 2/2 | `h.mgh h2f.mgh h.m3z two.gca o.mgh` |
| `options-two-float-first` | expected-divergence | 3/3 | `-relabel_unlikely 9 .3 -prior 0.5 -align f.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-short` | pass | 2/2 | `s.mgh h2f.mgh h.m3z two.gca o.mgh` |
| `options-two-affine` | pass | 2/2 | `h.mgh h2.mgh h.lta two.gca o.mgh` |
| `options-two-affine-align` | expected-divergence | 3/3 | `-relabel_unlikely 9 .3 -prior 0.5 -align -write_renorm r.gca h.mgh h2.mgh h.lta two.gca o.mgh` |
| `options-two-affine-align-float` | expected-divergence | 3/3 | `-relabel_unlikely 9 .3 -prior 0.5 -align f.mgh h2.mgh h.lta two.gca o.mgh` |
| `options-three-affine-align` | expected-divergence | 3/3 | `-relabel_unlikely 9 .3 -prior 0.5 -align f.mgh h2.mgh h3f.mgh h.lta three.gca o.mgh` |
| `options-two-lh` | expected-divergence | 3/3 | `-lh -save_gca q.gca -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-nowmsa` | expected-divergence | 3/3 | `-nowmsa -save_gca q.gca -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-novar` | expected-divergence | 3/3 | `-novar -save_gca q.gca -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-regularize` | pass | 2/2 | `-regularize 0.3 -regularize_mean 0.2 h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-smooth` | pass | 2/2 | `-a 3 h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-lscale` | expected-divergence | 3/3 | `-lscale 3 1.05 -write_renorm r.gca -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-intensities` | pass | 2/2 | `-ri i.txt h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-renormalize` | expected-divergence | 3/3 | `-renormalize r.txt h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-example` | expected-divergence | 3/3 | `-example g.mgh k.mgh -write_renorm r.gca -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-histogram` | expected-divergence | 3/3 | `-h h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-heq` | pass | 2/2 | `-heq g.mgh h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-normpd` | pass | 2/2 | `-normpd h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-normpd-align` | expected-divergence | 3/3 | `-normpd -relabel_unlikely 9 .3 -prior 0.5 -align f.mgh h2f.mgh h.m3z two.gca o.mgh` |
| `options-one-normpd` | expected-divergence | 3/3 | `-normpd h.mgh h.m3z a.gca o.mgh` |
| `options-two-wm` | pass | 2/2 | `-fwm wm.mgh h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-previous` | pass | 2/2 | `-r k.mgh h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-mask` | pass | 2/2 | `-m m.mgh -write_likelihood lk.mgz h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-probs` | pass | 2/2 | `-write_probs pb h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-expand` | pass | 2/2 | `-expand h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-edges` | expected-divergence | 3/3 | `-e 1 h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-big-ventricles` | pass | 2/2 | `-bigventricles h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-fcd` | expected-divergence | 3/3 | `-fcd h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-wmsa` | expected-divergence | 3/3 | `-wmsa -wmsa_probs wp -w 1 step dark.mgh h2.mgh h.m3z twosides.gca o.mgh` |
| `options-two-wmsa-surf` | pass | 2/2 | `-wmsa -surf . in dark.mgh h2f.mgh h.m3z twosides.gca o.mgh` |
| `options-two-iterate` | expected-divergence | 3/3 | `-renormalize_iter 9 1 -save_gca q.gca h.mgh h2.mgh h.m3z twopons.gca o.mgh` |
| `options-two-cross-sequence` | expected-divergence | 3/3 | `-cross-sequence -save_gca q.gca g.mgh h2.mgh h.m3z twopons.gca o.mgh` |
| `options-two-cross-sequence-new` | pass | 2/2 | `-cross-sequence-new -save_gca q.gca h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-cross-sequence-new-steps` | pass | 2/2 | `-cross-sequence-new -w 1 step -save_gca q.gca h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-lh-bright` | pass | 2/2 | `-lh -lscale 12 1.1 -lscale 13 1.1 -relabel_unlikely 9 .3 -prior 0.5 -align x.mgh h.m3z a.gca o.mgh` |
| `options-two-lh-bright` | expected-divergence | 3/3 | `-lh -lscale 12 1.1 -lscale 13 1.1 -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-gsmooth` | expected-divergence | 3/3 | `-gsmooth 2 -save_gca q.gca -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-histo-norm` | expected-divergence | 3/3 | `-histo-norm -write_renorm r.gca -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-histo-norm-plain` | expected-divergence | 3/3 | `-histo-norm -write_likelihood lk.mgz h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-mri` | pass | 2/2 | `-mri ml.mgh h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-conform` | expected-divergence | 3/3 | `-conform h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-two-flash` | expected-divergence | 3/3 | `-flash -save_gca q.gca t.mgh h2.mgh h.m3z pd.gca o.mgh` |
| `options-two-flash-align` | expected-divergence | 3/3 | `-flash -tr 25 -te 4 -alpha 20 -write_renorm r.gca -relabel_unlikely 9 .3 -prior 0.5 -align t.mgh h2.mgh h.m3z pd.gca o… |
| `options-two-flash-raw` | expected-divergence | 3/3 | `-flash -relabel_unlikely 9 .3 -prior 0.5 -align -regularize 0 -a 0 -write_renorm r.gca t.mgh h2.mgh h.m3z pd.gca o.mgh` |
| `options-two-tissue` | expected-divergence | 3/3 | `t.mgh h2.mgh h.m3z pd.gca o.mgh` |
| `options-two-tissue-steps` | expected-divergence | 3/3 | `-w 1 step t.mgh h2.mgh h.m3z pd.gca o.mgh` |
| `options-two-smaller` | pass | 2/2 | `h.mgh small.mgh h.m3z two.gca o.mgh` |
| `options-two-larger` | pass | 2/2 | `small.mgh h.mgh h.lta two.gca o.mgh` |
| `options-two-missing` | expected-divergence | 3/3 | `h.mgh none.mgh h.m3z two.gca o.mgh` |
| `options-two-letter-f` | pass | 2/2 | `-f h.mgh h2.mgh h.m3z two.gca o.mgh` |
| `options-three` | pass | 2/2 | `h.mgh h2.mgh h3.mgh h.m3z three.gca o.mgh` |
| `options-three-align` | expected-divergence | 3/3 | `-relabel_unlikely 9 .3 -prior 0.5 -align -write_renorm r.gca -save_gca q.gca h.mgh h2.mgh h3f.mgh h.m3z three.gca o.mg… |
| `options-three-options` | expected-divergence | 3/3 | `-expand -e 1 -bigventricles -write_likelihood lk.mgz h.mgh h2.mgh h3.mgh h.m3z three.gca o.mgh` |
| `options-three-fcd` | expected-divergence | 3/3 | `-fcd h.mgh h2.mgh h3.mgh h.m3z three.gca o.mgh` |
| `options-thin` | pass | 2/2 | `h.mgh h2.mgh h3.mgh h.m3z thin.gca o.mgh` |
| `options-thin-align` | expected-divergence | 3/3 | `-relabel_unlikely 9 .3 -prior 0.5 -align -write_renorm r.gca f.mgh h2.mgh h3f.mgh h.m3z thin.gca o.mgh` |
| `options-derivative-x` | pass | 2/2 | `h.mgh h.m3z x.gca o.mgh` |
| `options-derivative-y` | pass | 2/2 | `-w 1 step -a 1 s.mgh h.m3z y.gca o.mgh` |
| `options-derivative-z` | expected-divergence | 3/3 | `-relabel_unlikely 9 .3 -prior 0.5 -align -write_renorm r.gca f.mgh h.m3z z.gca o.mgh` |
| `options-derivatives` | pass | 2/2 | `-w 1 step -write_likelihood lk.mgz h.mgh h.m3z xyz.gca o.mgh` |
| `options-derivatives-align` | expected-divergence | 3/3 | `-relabel_unlikely 9 .3 -prior 0.5 -align -write_renorm r.gca h.mgh h.m3z xyz.gca o.mgh` |
| `options-derivatives-of-two` | expected-divergence | 3/3 | `h.mgh h2f.mgh h.m3z pairs.gca o.mgh` |
| `options-derivatives-missing` | expected-divergence | 3/3 | `h.mgh h2.mgh h.m3z xyz.gca o.mgh` |
| `options-no-previous` | expected-divergence | 3/3 | `-r none.mgh h.mgh h.m3z a.gca o.mgh` |
| `options-no-mask` | expected-divergence | 3/3 | `-m none.mgh h.mgh h.m3z a.gca o.mgh` |
| `options-no-intensities` | expected-divergence | 3/3 | `-ri none.txt h.mgh h.m3z a.gca o.mgh` |
| `options-no-insert` | expected-divergence | 3/3 | `-insert-from-seg none.mgh 8 h.mgh h.m3z a.gca o.mgh` |
| `options-no-folder` | expected-divergence | 1/3 | `h.mgh h.m3z a.gca nowhere/o.mgh` |
| `threads` | pass | 5/5 | 1, 2, 3 and 8 threads; the Python function |
