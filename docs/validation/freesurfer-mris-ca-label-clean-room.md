# Parity: FreeSurfer mris_ca_label: the clean room

**All cases agree.** 171 cases on the `standard` tier: 55 pass, 0 rejected by both, 116 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mris_ca_label (the clean room, crates/larmorx-fs-atlas)
- **Reference:** FreeSurfer 8.2.0's mris_ca_label, on the same input (oracle cache), and recon-all's recorded steps
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-25 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-mris-ca-label-clean-room --tier standard`
- **Original programs:** 162 runs: 144 from the oracle cache, 18 run (3 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

## Thresholds

| Quantity | Requirement |
|---|---|
| recon-all's six calls on six heads: the annotations | recon-all's, every vertex |
| recon-all's calls: the output | recon-all's, line by line, but for the time |
| every option, atlas and failure | FreeSurfer's exit status, output, messages and files with --upstream-defects reproduce |
| the default | the same, or a defect named |
| threads | identical files at 1, 2, 3 and 8 threads |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| difftest | 2 | 0 | 0 | 2 | 0 |
| heads | 12 | 4 | 0 | 8 | 0 |
| probe | 90 | 37 | 0 | 53 | 0 |
| random | 60 | 7 | 0 | 53 | 0 |
| recorded | 6 | 6 | 0 | 0 | 0 |
| threads | 1 | 1 | 0 | 0 | 0 |

## Expected divergences

| Case | Reason |
|---|---|
| `heads-recon-aparc` | corrected by default: FS-1685 |
| `heads-recon-a2009s` | corrected by default: FS-1685 |
| `heads-two-inputs` | corrected by default: FS-1685 |
| `heads-two-inputs-2005` | corrected by default: FS-1685 |
| `heads-normalized` | corrected by default: FS-1685 |
| `heads-dkt2020` | corrected by default: FS-1685 |
| `heads-refine` | corrected by default: FS-978 |
| `heads-read` | corrected by default: FS-978 |
| `probe-small-one` | corrected by default: FS-01, FS-1685 |
| `probe-small-all` | corrected by default: FS-01, FS-1685 |
| `probe-small-three` | corrected by default: FS-01, FS-1685 |
| `probe-small-four` | corrected by default: FS-1684 |
| `probe-small-averages2` | corrected by default: FS-1687 |
| `probe-small-averages3` | corrected by default: FS-1687 |
| `probe-small-few-examples` | corrected by default: FS-01, FS-1684, FS-1685, FS-978 |
| `probe-small-medial-wall` | corrected by default: FS-01, FS-1685 |
| `probe-small-seed2` | corrected by default: FS-01, FS-1685 |
| `probe-small-probabilities-nii` | corrected by default: FS-01, FS-1685 |
| `probe-small-probabilities-nodir` | corrected by default: FS-01, FS-1685, FS-1694 |
| `probe-small-filter0` | corrected by default: FS-01, FS-1685 |
| `probe-small-filter3` | corrected by default: FS-01, FS-1685 |
| `probe-small-filter-negative` | corrected by default: FS-01, FS-1685 |
| `probe-small-minarea1` | corrected by default: FS-01, FS-1685 |
| `probe-small-minarea-half` | corrected by default: FS-01, FS-1685 |
| `probe-small-novar` | corrected by default: FS-01, FS-1685 |
| `probe-small-nbrs1` | corrected by default: FS-01, FS-1685 |
| `probe-small-nbrs3` | corrected by default: FS-01, FS-1685 |
| `probe-small-nbrs0` | corrected by default: FS-03 |
| `probe-small-orig` | corrected by default: FS-01, FS-1685 |
| `probe-small-surf-dir` | corrected by default: FS-01, FS-1685 |
| `probe-small-sdir` | corrected by default: FS-01, FS-1685 |
| `probe-small-table` | corrected by default: FS-01, FS-1685 |
| `probe-small-read-missing` | corrected by default: FS-01, FS-1692 |
| `probe-small-read-probabilities` | corrected by default: FS-01, FS-1693 |
| `probe-small-out-gii` | corrected by default: FS-01, FS-1685 |
| `probe-small-out-mgz` | corrected by default: FS-01, FS-1685 |
| `probe-small-out-relative` | corrected by default: FS-01, FS-1685 |
| `probe-small-out-nodir` | corrected by default: FS-01, FS-1685 |
| `probe-small-no-sphere` | corrected by default: FS-01, FS-1696 |
| `probe-small-ml-annot` | corrected by default: FS-1681 |
| `probe-small-ml-annot-text` | corrected by default: FS-01, FS-1695 |
| `probe-small-version-and-more` | corrected by default: FS-01, FS-1685 |
| `probe-small-last-sdir` | corrected by default: FS-01, FS-1689 |
| `probe-small-last-aseg` | corrected by default: FS-01, FS-1689 |
| `probe-small-last-surf_dir` | corrected by default: FS-01, FS-1689 |
| `probe-small-last-minarea` | corrected by default: FS-01, FS-1689 |
| `probe-small-last-orig` | corrected by default: FS-01, FS-1689 |
| `probe-small-last-nbrs` | corrected by default: FS-01, FS-1689 |
| `probe-small-last-seed` | corrected by default: FS-01, FS-1689 |
| `probe-small-last-f` | corrected by default: FS-01, FS-1689 |
| `probe-small-last-l` | corrected by default: FS-01, FS-1689 |
| `probe-small-last-t` | corrected by default: FS-01, FS-1689 |
| `probe-small-last-r` | corrected by default: FS-01, FS-1689 |
| `probe-small-last-p` | corrected by default: FS-01, FS-1689 |
| `probe-big-recon` | corrected by default: FS-1685 |
| `probe-big-two-inputs` | corrected by default: FS-1685 |
| `probe-big-two-inputs-normalized` | corrected by default: FS-01, FS-1685, FS-1686 |
| `probe-big-no-table-aseg` | corrected by default: FS-01, FS-1686 |
| `probe-big-no-table-cortex` | corrected by default: FS-01, FS-1686 |
| `probe-big-cut-classes` | corrected by default: FS-01, FS-1682 |
| `probe-big-cut-table` | corrected by default: FS-01, FS-1686, FS-192 |
| `random-100` | corrected by default: FS-01, FS-1685 |
| `random-103` | corrected by default: FS-1685 |
| `random-105` | corrected by default: FS-01, FS-1685 |
| `random-106` | corrected by default: FS-01, FS-1685 |
| `random-107` | corrected by default: FS-01, FS-1685 |
| `random-109` | corrected by default: FS-1685 |
| `random-110` | corrected by default: FS-01, FS-1685 |
| `random-111` | corrected by default: FS-01, FS-1685 |
| `random-112` | corrected by default: FS-01, FS-1685 |
| `random-113` | corrected by default: FS-01, FS-1685 |
| `random-115` | corrected by default: FS-01, FS-1685 |
| `random-116` | corrected by default: FS-01, FS-1685 |
| `random-117` | corrected by default: FS-01, FS-1685 |
| `random-118` | corrected by default: FS-01, FS-1684, FS-1685 |
| `random-119` | corrected by default: FS-01, FS-1684, FS-1685, FS-978 |
| `random-120` | corrected by default: FS-01, FS-1685 |
| `random-121` | corrected by default: FS-01, FS-1685 |
| `random-122` | corrected by default: FS-01, FS-1685 |
| `random-123` | corrected by default: FS-01, FS-1685 |
| `random-124` | corrected by default: FS-01, FS-1685 |
| `random-125` | corrected by default: FS-01, FS-1685 |
| `random-126` | corrected by default: FS-01, FS-1685 |
| `random-127` | corrected by default: FS-01, FS-1685 |
| `random-128` | corrected by default: FS-01, FS-1684, FS-978 |
| `random-129` | corrected by default: FS-01, FS-1685 |
| `random-130` | corrected by default: FS-01, FS-1684, FS-1685 |
| `random-131` | corrected by default: FS-01, FS-1685 |
| `random-132` | corrected by default: FS-01, FS-1685 |
| `random-133` | corrected by default: FS-01, FS-1684, FS-1685, FS-978 |
| `random-134` | corrected by default: FS-01, FS-1684, FS-1685 |
| `random-135` | corrected by default: FS-01, FS-1685 |
| `random-136` | corrected by default: FS-01, FS-1685 |
| `random-137` | corrected by default: FS-01, FS-1684, FS-1685 |
| `random-138` | corrected by default: FS-01, FS-1685 |
| `random-141` | corrected by default: FS-01, FS-1685 |
| `random-142` | corrected by default: FS-01, FS-1684, FS-1685 |
| `random-143` | corrected by default: FS-01, FS-1684, FS-1685, FS-978 |
| `random-144` | corrected by default: FS-01, FS-1685 |
| `random-145` | corrected by default: FS-01, FS-1684, FS-1685 |
| `random-146` | corrected by default: FS-01, FS-1685 |
| `random-147` | corrected by default: FS-01, FS-1685 |
| `random-148` | corrected by default: FS-01, FS-1685 |
| `random-149` | corrected by default: FS-01, FS-1685 |
| `random-150` | corrected by default: FS-01, FS-1685 |
| `random-151` | corrected by default: FS-01, FS-1685 |
| `random-152` | corrected by default: FS-01, FS-1685 |
| `random-153` | corrected by default: FS-01, FS-1685 |
| `random-154` | corrected by default: FS-01, FS-1685 |
| `random-155` | corrected by default: FS-01, FS-1685 |
| `random-156` | corrected by default: FS-01, FS-1685 |
| `random-157` | corrected by default: FS-01, FS-1685 |
| `random-158` | corrected by default: FS-01, FS-1685 |
| `random-159` | corrected by default: FS-01, FS-1684, FS-1685, FS-978 |
| `difftest/covariances-as-they-change` | corrected: FS-01, FS-1684, FS-1685 |
| `difftest/no-trained-class` | corrected: FS-1684 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (3aeba1af27a3) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |
| nibabel | 5.4.2 |

## Notes

A program-level clean room that rounds where FreeSurfer's rounding decides, so every vertex can be asked for. How it was found: `validation/investigations/freesurfer-cleanroom-mris-ca-label/README.md`. `-v` and `-w` are written from the specification alone: no official program is given a watched vertex.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `recorded-ds000005` | pass | 12/12 | recon-all's six calls on the recorded head |
| `recorded-ds000228` | pass | 12/12 | recon-all's six calls on the recorded head |
| `recorded-ds002422` | pass | 12/12 | recon-all's six calls on the recorded head |
| `recorded-ds004173` | pass | 12/12 | recon-all's six calls on the recorded head |
| `recorded-ds005003` | pass | 12/12 | recon-all's six calls on the recorded head |
| `recorded-ds005454` | pass | 12/12 | recon-all's six calls on the recorded head |
| `heads-recon-aparc` | expected-divergence | 2/2 | `-l ../label/lh.cortex.label -aseg ../mri/aseg.presurf.mgz -seed 1234 sub lh ../surf/lh.sphere.reg DKaparc.atlas.acfb40… |
| `heads-recon-a2009s` | expected-divergence | 2/2 | `-l ../label/rh.cortex.label -aseg ../mri/aseg.presurf.mgz -seed 1234 sub rh ../surf/rh.sphere.reg CDaparc.atlas.acfb40… |
| `heads-recon-dkt` | pass | 2/2 | `-l ../label/lh.cortex.label -aseg ../mri/aseg.presurf.mgz -seed 1234 sub lh ../surf/lh.sphere.reg DKTaparc.atlas.acfb4… |
| `heads-two-inputs` | expected-divergence | 2/2 | `-l ../label/rh.cortex.label -aseg ../mri/aseg.presurf.mgz -seed 1234 sub rh ../surf/rh.sphere.reg destrieux.simple.200… |
| `heads-two-inputs-2005` | expected-divergence | 2/2 | `-seed 7 -minarea 0.3 -p p.mgz sub lh ../surf/lh.sphere.reg atlas2005_simple ../label/lh.out.annot` on ds002422, change… |
| `heads-normalized` | expected-divergence | 2/2 | `-seed 99 -p p.mgz sub lh ../surf/lh.sphere.reg _trans_toSulc ../label/lh.out.annot` on ds005454, changed by a seed |
| `heads-dkt40` | pass | 2/2 | `-seed 21 -nbrs 1 -p p.mgz sub rh ../surf/rh.sphere.reg DKTatlas40 ../label/rh.out.annot` on ds005454, changed by a seed |
| `heads-dkt2020` | expected-divergence | 2/2 | `-seed 5 -nbrs 3 -f 3 -aseg ../mri/aseg.presurf.mgz sub rh ../surf/rh.sphere.reg DKTaparc.atlas.acfb40.noaparc.i12.2020… |
| `heads-novar` | pass | 2/2 | `-seed 3 -novar -f 0 -l ../label/rh.cortex.label sub rh ../surf/rh.sphere.reg DKaparc.atlas.acfb40.noaparc.i12.2016-08-… |
| `heads-refine` | expected-divergence | 2/2 | `-seed 12 -r aparc.a2009s.annot -long -aseg ../mri/aseg.presurf.mgz sub rh ../surf/rh.sphere.reg DKaparc.atlas.acfb40.n… |
| `heads-read` | expected-divergence | 2/2 | `-seed 12 -r ../label/lh.aparc.annot -l ../label/lh.cortex.label sub lh ../surf/lh.sphere.reg CDaparc.atlas.acfb40.noap… |
| `heads-white` | pass | 2/2 | `-seed 8 -orig white -minarea 0 sub lh ../surf/lh.sphere.reg curvature.buckner40.filled.desikan_killiany.2010-03-25 ../… |
| `probe-small-one` | expected-divergence | 2/2 | `-seed 1234 subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-all` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -seed 1234 subj lh lh.sphere.reg a1.gcs subj/label/out.a… |
| `probe-small-two` | pass | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -seed 1234 subj lh lh.sphere.reg a2.gcs subj/label/out.a… |
| `probe-small-three` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -seed 1234 subj lh lh.sphere.reg a3.gcs subj/label/out.a… |
| `probe-small-four` | expected-divergence | 2/2 | `-seed 1234 subj lh lh.sphere.reg a4.gcs subj/label/out.annot` |
| `probe-small-averages2` | expected-divergence | 2/2 | `-seed 1234 subj lh lh.sphere.reg avg2.gcs subj/label/out.annot` |
| `probe-small-averages3` | expected-divergence | 2/2 | `-seed 1234 subj lh lh.sphere.reg avg3.gcs subj/label/out.annot` |
| `probe-small-no-curvature-file` | pass | 2/2 | `-seed 1234 subj lh lh.sphere.reg nofile.gcs subj/label/out.annot` |
| `probe-small-few-examples` | expected-divergence | 2/2 | `-seed 1234 subj lh lh.sphere.reg few.gcs subj/label/out.annot` |
| `probe-small-medial-wall` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -seed 1234 subj lh lh.sphere.reg wall.gcs subj/label/out… |
| `probe-small-sphere-of-another-size` | pass | 2/2 | `-seed 1234 subj lh lh.other a1.gcs subj/label/out.annot` |
| `probe-small-seed2` | expected-divergence | 2/2 | `-seed 7 subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-probabilities` | pass | 2/2 | `-seed 1234 -p p.mgz subj lh lh.sphere.reg a2.gcs subj/label/out.annot` |
| `probe-small-probabilities-nii` | expected-divergence | 2/2 | `-seed 1234 -p p.nii.gz subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-probabilities-nodir` | expected-divergence | 2/2 | `-seed 1234 -p nodir/p.mgz subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-filter0` | expected-divergence | 2/2 | `-seed 1234 -f 0 subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-filter3` | expected-divergence | 2/2 | `-seed 1234 -F 3 subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-filter-negative` | expected-divergence | 2/2 | `-seed 1234 -f -2 subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-minarea0` | pass | 2/2 | `-seed 1234 -minarea 0 subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-minarea1` | expected-divergence | 2/2 | `-seed 1234 -MINAREA 1 subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-minarea-half` | expected-divergence | 2/2 | `-seed 1234 -minarea 0.5 -l subj/label/lh.cortex.label subj lh lh.sphere.reg a2.gcs subj/label/out.annot` |
| `probe-small-minarea-bad` | pass | 2/2 | `-seed 1234 -minarea 1.5 subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-minarea-text` | pass | 2/2 | `-seed 1234 -minarea x subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-novar` | expected-divergence | 2/2 | `-seed 1234 -novar -l subj/label/lh.cortex.label subj lh lh.sphere.reg a2.gcs subj/label/out.annot` |
| `probe-small-nbrs1` | expected-divergence | 2/2 | `-seed 1234 -nbrs 1 subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-nbrs3` | expected-divergence | 2/2 | `-seed 1234 -nbrs 3 subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-nbrs0` | expected-divergence | 2/2 | `-seed 1234 -nbrs 0 subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-orig` | expected-divergence | 2/2 | `-seed 1234 -orig sphere.reg subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-orig-missing` | pass | 2/2 | `-seed 1234 -orig nosuch subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-surf-dir` | expected-divergence | 2/2 | `-seed 1234 -surf_dir label/../surf subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-sdir` | expected-divergence | 2/2 | `-seed 1234 -sdir @DIR@ subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-sdir-missing` | pass | 2/2 | `-seed 1234 -sdir nosuch subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-table` | expected-divergence | 2/2 | `-seed 1234 -t @DIR@/names.txt subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-table-missing` | pass | 2/2 | `-seed 1234 -t nosuch.txt subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-read` | pass | 2/2 | `-seed 1234 -r given.annot subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-read-path` | pass | 2/2 | `-seed 1234 -r subj/label/lh.given.annot -l subj/label/lh.cortex.label subj lh lh.sphere.reg a1.gcs subj/label/out.anno… |
| `probe-small-read-missing` | expected-divergence | 2/2 | `-seed 1234 -r subj/label/nosuch.annot subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-read-probabilities` | expected-divergence | 2/2 | `-seed 1234 -r given.annot -p p.mgz subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-out-gii` | expected-divergence | 2/2 | `-seed 1234 subj lh lh.sphere.reg a1.gcs subj/label/out.annot.gii` |
| `probe-small-out-mgz` | expected-divergence | 2/2 | `-seed 1234 subj lh lh.sphere.reg a1.gcs subj/label/out.mgz` |
| `probe-small-out-relative` | expected-divergence | 2/2 | `-seed 1234 subj lh lh.sphere.reg a1.gcs out.annot` |
| `probe-small-out-nodir` | expected-divergence | 2/2 | `-seed 1234 subj lh lh.sphere.reg a1.gcs nodir/out.annot` |
| `probe-small-no-atlas` | pass | 2/2 | `-seed 1234 subj lh lh.sphere.reg nosuch.gcs subj/label/out.annot` |
| `probe-small-bad-magic` | pass | 2/2 | `-seed 1234 subj lh lh.sphere.reg badmagic.gcs subj/label/out.annot` |
| `probe-small-no-sphere` | expected-divergence | 2/2 | `-seed 1234 subj lh lh.nosuch a1.gcs subj/label/out.annot` |
| `probe-small-no-hemisphere` | pass | 2/2 | `-seed 1234 subj rh rh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-no-aseg` | pass | 2/2 | `-aseg nosuch.mgz subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-no-label` | pass | 2/2 | `-l nosuch.label subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-ml-annot` | expected-divergence | 2/2 | `-ml-annot lh.DKaparc.atlas.acfb40.noaparc.i12.2016-08-02.gcs 4 ./ml.annot` |
| `probe-small-ml-annot-few` | pass | 2/2 | `-ml-annot lh.DKaparc.atlas.acfb40.noaparc.i12.2016-08-02.gcs 4` |
| `probe-small-ml-annot-order` | pass | 2/2 | `-ml-annot nosuch.gcs 9 ml.annot` |
| `probe-small-ml-annot-atlas` | pass | 2/2 | `-ml-annot nosuch.gcs 3 ml.annot` |
| `probe-small-ml-annot-text` | expected-divergence | 2/2 | `-ml-annot nosuch.gcs x ml.annot` |
| `probe-small-noargs` | pass | 2/2 | no arguments |
| `probe-small-four-args` | pass | 2/2 | `subj lh lh.sphere.reg a1.gcs` |
| `probe-small-help` | pass | 2/2 | `--help` |
| `probe-small-help1` | pass | 2/2 | `-help` |
| `probe-small-usage` | pass | 2/2 | `--usage` |
| `probe-small-u` | pass | 2/2 | `-u` |
| `probe-small-version` | pass | 2/2 | `--version` |
| `probe-small-version-dash` | pass | 2/2 | `-version` |
| `probe-small-all-info` | pass | 2/2 | `--all-info` |
| `probe-small-version-and-more` | expected-divergence | 2/2 | `--version -seed 1234 subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-unknown` | pass | 2/2 | `-zz subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-question` | pass | 2/2 | `-? subj lh lh.sphere.reg` |
| `probe-small-dash` | pass | 2/2 | `- subj lh lh.sphere.reg` |
| `probe-small-norm` | pass | 2/2 | `-norm subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-sulc` | pass | 2/2 | `-sulc subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-a` | pass | 2/2 | `-a 3 subj lh lh.sphere.reg a1.gcs subj/label/out.annot` |
| `probe-small-last-sdir` | expected-divergence | 2/2 | `-sdir` |
| `probe-small-last-aseg` | expected-divergence | 2/2 | `-aseg` |
| `probe-small-last-surf_dir` | expected-divergence | 2/2 | `-surf_dir` |
| `probe-small-last-minarea` | expected-divergence | 2/2 | `-minarea` |
| `probe-small-last-orig` | expected-divergence | 2/2 | `-orig` |
| `probe-small-last-nbrs` | expected-divergence | 2/2 | `-nbrs` |
| `probe-small-last-seed` | expected-divergence | 2/2 | `-seed` |
| `probe-small-last-f` | expected-divergence | 2/2 | `-f` |
| `probe-small-last-l` | expected-divergence | 2/2 | `-l` |
| `probe-small-last-t` | expected-divergence | 2/2 | `-t` |
| `probe-small-last-r` | expected-divergence | 2/2 | `-r` |
| `probe-small-last-p` | expected-divergence | 2/2 | `-p` |
| `probe-big-recon` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -seed 1234 subj lh lh.sphere.reg @FS@/average/lh.DKaparc… |
| `probe-big-plain` | pass | 2/2 | `-seed 1234 subj lh lh.sphere.reg @FS@/average/lh.DKaparc.atlas.acfb40.noaparc.i12.2016-08-02.gcs subj/label/out.annot` |
| `probe-big-two-inputs` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -seed 1234 subj lh lh.sphere.reg @FS@/average/lh.destrieux.simple.2009-07-29.gcs subj/… |
| `probe-big-two-inputs-normalized` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -seed 1234 subj lh lh.sphere.reg @FS@/average/lh_trans_toSulc.gcs subj/label/out.annot` |
| `probe-big-no-table` | pass | 2/2 | `-seed 1234 subj lh lh.sphere.reg noct.gcs subj/label/out.annot` |
| `probe-big-no-table-aseg` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -seed 1234 subj lh lh.sphere.reg noct.gcs subj/label/out.annot` |
| `probe-big-no-table-cortex` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -seed 1234 subj lh lh.sphere.reg noct.gcs subj/label/out.annot` |
| `probe-big-cut-classes` | expected-divergence | 2/2 | `-seed 1234 subj lh lh.sphere.reg cutclass.gcs subj/label/out.annot` |
| `probe-big-cut-table` | expected-divergence | 2/2 | `-seed 1234 subj lh lh.sphere.reg cutct.gcs subj/label/out.annot` |
| `random-100` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.1 -seed 4296 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-101` | pass | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.1 -seed 59127 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.anno… |
| `random-102` | pass | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -minarea 0.1 -seed 29726 -p p.mgz subj lh lh.sphere.reg … |
| `random-103` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -minarea 0.3 -seed 86017 -p p.mgz subj lh lh.sphere.reg … |
| `random-104` | pass | 2/2 | `-minarea 0.02 -seed 12541 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-105` | expected-divergence | 2/2 | `-novar -minarea 0.3 -seed 50670 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-106` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.7 -seed 46426 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.anno… |
| `random-107` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.1 -seed 73477 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.anno… |
| `random-108` | pass | 2/2 | `-minarea 0.02 -seed 35063 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-109` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -minarea 0.02 -seed 33163 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-110` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.3 -seed 50222 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.anno… |
| `random-111` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -minarea 0.1 -seed 65811 -p p.mgz subj lh lh.sphere.reg … |
| `random-112` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -minarea 0.7 -seed 1740 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-113` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -minarea 0.1 -seed 61049 -p p.mgz subj lh lh.sphere.reg … |
| `random-114` | pass | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.1 -seed 70410 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.anno… |
| `random-115` | expected-divergence | 2/2 | `-minarea 0.1 -seed 82114 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-116` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -minarea 0.7 -seed 95084 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-117` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.7 -seed 36046 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.anno… |
| `random-118` | expected-divergence | 2/2 | `-minarea 0.7 -seed 21547 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-119` | expected-divergence | 2/2 | `-minarea 0.3 -seed 14356 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-120` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.02 -seed 65402 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.ann… |
| `random-121` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.7 -seed 58072 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.anno… |
| `random-122` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.02 -seed 20931 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.ann… |
| `random-123` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.1 -seed 18437 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.anno… |
| `random-124` | expected-divergence | 2/2 | `-minarea 0.02 -seed 74805 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-125` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.3 -seed 17961 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.anno… |
| `random-126` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -novar -minarea 0.7 -seed 97903 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out… |
| `random-127` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -minarea 0.7 -seed 91004 -p p.mgz subj lh lh.sphere.reg … |
| `random-128` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.02 -seed 40393 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.ann… |
| `random-129` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -minarea 0.7 -seed 89255 -p p.mgz subj lh lh.sphere.reg … |
| `random-130` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -minarea 0.3 -seed 40705 -p p.mgz subj lh lh.sphere.reg … |
| `random-131` | expected-divergence | 2/2 | `-minarea 0.7 -seed 14904 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-132` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -minarea 0.3 -seed 88236 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-133` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.7 -seed 57622 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.anno… |
| `random-134` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.1 -seed 78011 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.anno… |
| `random-135` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -minarea 0.1 -seed 98710 -p p.mgz subj lh lh.sphere.reg … |
| `random-136` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -minarea 0.1 -seed 37168 -p p.mgz subj lh lh.sphere.reg … |
| `random-137` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.02 -seed 62531 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.ann… |
| `random-138` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -minarea 0.3 -seed 93840 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-139` | pass | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -minarea 0.1 -seed 7410 -p p.mgz subj lh lh.sphere.reg r… |
| `random-140` | pass | 2/2 | `-minarea 0.02 -seed 22319 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-141` | expected-divergence | 2/2 | `-novar -minarea 0.3 -seed 18116 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-142` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -minarea 0.3 -seed 96068 -p p.mgz subj lh lh.sphere.reg … |
| `random-143` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -minarea 0.3 -seed 65429 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-144` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.1 -seed 9212 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-145` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.7 -seed 20939 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.anno… |
| `random-146` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.1 -seed 33940 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.anno… |
| `random-147` | expected-divergence | 2/2 | `-minarea 0.7 -seed 55010 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-148` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.02 -seed 67047 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.ann… |
| `random-149` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -minarea 0.7 -seed 73844 -p p.mgz subj lh lh.sphere.reg … |
| `random-150` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -minarea 0.1 -seed 33432 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-151` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -minarea 0.1 -seed 68950 -p p.mgz subj lh lh.sphere.reg … |
| `random-152` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -novar -minarea 0.02 -seed 53859 -p p.mgz subj lh lh.sph… |
| `random-153` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.1 -seed 85658 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.anno… |
| `random-154` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -minarea 0.3 -seed 19928 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-155` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -minarea 0.1 -seed 64353 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-156` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -aseg subj/mri/aseg.presurf.mgz -novar -minarea 0.02 -seed 7331 -p p.mgz subj lh lh.sphe… |
| `random-157` | expected-divergence | 2/2 | `-l subj/label/lh.cortex.label -minarea 0.02 -seed 19571 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-158` | expected-divergence | 2/2 | `-minarea 0.02 -seed 59461 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.annot` |
| `random-159` | expected-divergence | 2/2 | `-aseg subj/mri/aseg.presurf.mgz -minarea 0.7 -seed 28974 -p p.mgz subj lh lh.sphere.reg random.gcs subj/label/out.anno… |
| `threads` | pass | 8/8 | 1, 2, 3 and 8 threads |
| `difftest/covariances-as-they-change` | expected-divergence | 1/1 | random testing: reproduce: FreeSurfer's |
| `difftest/no-trained-class` | expected-divergence | 1/1 | random testing: fix, without a notice |
