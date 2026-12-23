# Parity: FreeSurfer mri_ca_label: the clean room

**All cases agree.** 100 cases on the `standard` tier: 84 pass, 0 rejected by both, 15 expected divergences, 0 failures, 1 skipped.

- **Validated:** larmorx freesurfer mri_ca_label (the clean room, crates/larmorx-fs-atlas)
- **Reference:** FreeSurfer 8.2.0's mri_ca_label, on the same input (oracle cache)
- **Test data:** larmorx-testdata `52e371aab0ac`, tier `standard`
- **Generated:** 2026-12-23 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-mri-ca-label-clean-room --tier standard`
- **Original programs:** 68 runs: 67 from the oracle cache, 1 run; cache `<workspace>/oracles/cache`, mode `use`

## Thresholds

| Quantity | Requirement |
|---|---|
| the labels, and the labels after every step of the method | FreeSurfer's, every voxel |
| the label intensities, the renormalised atlas | FreeSurfer's, every byte |
| recon-all's call with thirteen other morphs of each head | FreeSurfer's labels, intensities and output |
| the output | FreeSurfer's, line by line, but for times, memory and thread counts |
| the options and the command line | FreeSurfer's exit status, output, messages and files (the date apart; every defect with --upstream-defects reproduce) |
| threads | identical files at 1, 2, 3 and 8 threads |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| head | 24 | 24 | 0 | 0 | 0 |
| morphs | 6 | 6 | 0 | 0 | 0 |
| options | 69 | 53 | 0 | 15 | 0 |
| threads | 1 | 1 | 0 | 0 | 0 |

## Expected divergences

| Case | Reason |
|---|---|
| `options-putamen` | FS-332: the output keeps its colour table and command lines; FreeSurfer loses them with an error |
| `options-putamen-3` | FS-332: the output keeps its colour table and command lines; FreeSurfer loses them with an error |
| `options-putamen-lines` | FS-332: the output keeps its colour table and command lines; FreeSurfer loses them with an error |
| `options-letter-l` | FS-01: no NUL byte after an error's text |
| `options-no-atlas` | FS-01: no NUL byte after an error's text |
| `options-not-an-atlas` | a file that is no atlas ends the program with a message; FreeSurfer crashes |
| `options-no-input` | FS-01: no NUL byte after an error's text |
| `options-no-transform` | FS-01: no NUL byte after an error's text |
| `options-no-lta` | FS-01: no NUL byte after an error's text |
| `options-two-inputs` | FS-01: no NUL byte after an error's text |
| `options-no-previous` | FS-01: no NUL byte after an error's text |
| `options-no-mask` | FS-01: no NUL byte after an error's text |
| `options-no-intensities` | FS-01: no NUL byte after an error's text |
| `options-no-insert` | FS-01: no NUL byte after an error's text |
| `options-no-folder` | FS-01: no NUL byte after an error's text |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (87ead399b9e0) |
| larmorx-testdata | 52e371aab0ac |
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
| `options-putamen` | expected-divergence | 3/3 | `-insert-wm-bet-putctx 1 -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-putamen-3` | expected-divergence | 3/3 | `-insert-wm-bet-putctx 3 h.mgh h.m3z a.gca o.mgh` |
| `options-putamen-lines` | expected-divergence | 3/3 | `-insert-wm-bet-putctx 1 c.mgh h.m3z a.gca o.mgh` |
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
| `options-mask` | pass | 2/2 | `-m m.mgh -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-passes` | pass | 2/2 | `-n 1 -relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3z a.gca o.mgh` |
| `options-snapshots` | pass | 2/2 | `-w 2 snap h.mgh h.m3z a.gca o.mgh` |
| `options-affine` | pass | 2/2 | `h.mgh h.lta a.gca o.mgh` |
| `options-affine-align` | skipped | – | `-relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.lta a.gca o.mgh` |
| `options-identity` | pass | 2/2 | `h.mgh none a.gca o.mgh` |
| `options-threads` | pass | 2/2 | `-threads 3 h.mgh h.m3z a.gca o.mgh` |
| `options-nothing` | pass | 2/2 | `-pthresh 0.5 -niter 3 -no_old_renormalize -nobigventricles -tr 20 -te 3 -alpha 30 -v 0 h.mgh h.m3z a.gca o.mgh` |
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
| `options-not-an-atlas` | expected-divergence | 2/2 | `h.mgh h.m3z h.mgh o.mgh` |
| `options-no-input` | expected-divergence | 3/3 | `none.mgh h.m3z a.gca o.mgh` |
| `options-no-transform` | expected-divergence | 3/3 | `h.mgh none.m3z a.gca o.mgh` |
| `options-no-lta` | expected-divergence | 3/3 | `h.mgh none.lta a.gca o.mgh` |
| `options-two-inputs` | expected-divergence | 3/3 | `h.mgh h.mgh h.m3z a.gca o.mgh` |
| `options-no-previous` | expected-divergence | 3/3 | `-r none.mgh h.mgh h.m3z a.gca o.mgh` |
| `options-no-mask` | expected-divergence | 3/3 | `-m none.mgh h.mgh h.m3z a.gca o.mgh` |
| `options-no-intensities` | expected-divergence | 3/3 | `-ri none.txt h.mgh h.m3z a.gca o.mgh` |
| `options-no-insert` | expected-divergence | 3/3 | `-insert-from-seg none.mgh 8 h.mgh h.m3z a.gca o.mgh` |
| `options-no-folder` | expected-divergence | 1/3 | `h.mgh h.m3z a.gca nowhere/o.mgh` |
| `threads` | pass | 5/5 | 1, 2, 3 and 8 threads; the Python function |
