# Parity: FreeSurfer mri_ca_normalize: the clean room

**All cases agree.** 216 cases on the `standard` tier: 202 pass, 0 rejected by both, 14 expected divergences, 0 failures.

- **Validated:** larmorx freesurfer mri_ca_normalize (the clean room, crates/larmorx-fs-atlas)
- **Reference:** FreeSurfer 8.2.0's mri_ca_normalize, on the same input (oracle cache), and recon-all's recorded step
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity freesurfer-mri-ca-normalize-clean-room --tier standard`
- **Original programs:** 205 runs: 187 from the oracle cache, 18 run; cache `<workspace>/oracles/cache`, mode `use`

## Thresholds

| Quantity | Requirement |
|---|---|
| recon-all's call on six heads: the normalised head and the control points | recon-all's, every voxel |
| recon-all's call: the output | recon-all's, line by line, but for the time |
| every option, failure and type of volume | FreeSurfer's exit status, output, messages and files with --upstream-defects reproduce |
| the default | the same, or a defect named |
| threads | identical files at 1, 2, 3 and 8 threads |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| difftest | 4 | 2 | 0 | 2 | 0 |
| heads | 30 | 30 | 0 | 0 | 0 |
| probe | 112 | 103 | 0 | 9 | 0 |
| recorded | 6 | 6 | 0 | 0 | 0 |
| small | 63 | 60 | 0 | 3 | 0 |
| threads | 1 | 1 | 0 | 0 | 0 |

## Expected divergences

| Case | Reason |
|---|---|
| `probe-050` | FS-1477: FreeSurfer's result is what its memory held |
| `probe-052` | FS-615: FreeSurfer's result is what its memory held |
| `probe-076` | FS-1462: FreeSurfer's result is what its memory held |
| `probe-079` | FS-1462: FreeSurfer's result is what its memory held |
| `probe-083` | FS-1462, FS-1463, FS-22: FreeSurfer's result is what its memory held |
| `probe-084` | FS-1462: FreeSurfer's result is what its memory held |
| `probe-086` | FS-1462: FreeSurfer's result is what its memory held |
| `probe-088` | FS-1462: FreeSurfer's result is what its memory held |
| `probe-104` | FS-1462: FreeSurfer's result is what its memory held |
| `small-int` | FS-22: FreeSurfer's result is what its memory held |
| `small-aseg-int` | FS-22: FreeSurfer's result is what its memory held |
| `small-read-passes` | FS-53: FreeSurfer's result is what its memory held |
| `difftest/aseg-and-seg` | corrected: FS-338, FS-587 |
| `difftest/no-white-peak` | corrected: FS-01, FS-286, GLIBC-07 |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (e86848b031c7) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |
| nibabel | 5.4.2 |

## Notes

A program-level clean room that rounds where FreeSurfer's rounding decides, so every voxel can be asked for. The volumes' headers and voxels are compared, the command line with its date apart. How it was found: `validation/investigations/freesurfer-cleanroom-canorm/README.md`. The replica will be in `larmorx-freesurfer`.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `recorded-ds000005` | pass | 4/4 | recon-all's call on the recorded head |
| `recorded-ds000228` | pass | 4/4 | recon-all's call on the recorded head |
| `recorded-ds002422` | pass | 4/4 | recon-all's call on the recorded head |
| `recorded-ds004173` | pass | 4/4 | recon-all's call on the recorded head |
| `recorded-ds005003` | pass | 4/4 | recon-all's call on the recorded head |
| `recorded-ds005454` | pass | 4/4 | recon-all's call on the recorded head |
| `heads-plain-000005` | pass | 3/3 | `-c ctrl_pts.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds000005, changed by a seed |
| `heads-plain-000228` | pass | 3/3 | `-c ctrl_pts.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds000228, changed by a seed |
| `heads-plain-002422` | pass | 3/3 | `-c ctrl_pts.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds002422, changed by a seed |
| `heads-plain-004173` | pass | 3/3 | `-c ctrl_pts.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds004173, changed by a seed |
| `heads-plain-005003` | pass | 3/3 | `-c ctrl_pts.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds005003, changed by a seed |
| `heads-plain-005454` | pass | 3/3 | `-c ctrl_pts.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds005454, changed by a seed |
| `heads-halves` | pass | 3/3 | `-fsamples fs.mgz -n 2 -c c.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds000005, chan… |
| `heads-halves-morph` | pass | 3/3 | `-fsamples fs.mgz -n 2 -c c.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.m3z norm.mgz` on ds005003, chan… |
| `heads-samples-morph` | pass | 3/3 | `-fsamples fs.mgz -n 2 -c c.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.m3z norm.mgz` on ds004173, chan… |
| `heads-samples-float` | pass | 3/3 | `-fsamples fs.mgz -n 2 -c c.mgz -mask brainmask.mgz float.mgz {atlas} transforms/talairach.m3z norm.mgz` on ds002422, c… |
| `heads-samples` | pass | 3/3 | `-fsamples fs.mgz -nsamples ns.mgz -W -n 2 -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds0… |
| `heads-novar-prior` | pass | 3/3 | `-novar -prior 0.4 -extra_norm 0.15 -n 4 -c c.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz`… |
| `heads-example` | pass | 3/3 | `-example ex.mgz exseg.mgz -c c.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds004173, … |
| `heads-renorm` | pass | 3/3 | `-renorm re.txt -rh -c c.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds002422, changed… |
| `heads-left-out` | pass | 3/3 | `-lh -nocerebellum -c c.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds000005, changed … |
| `heads-aseg` | pass | 3/3 | `-aseg aseg.mgz 0.5 -c c.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds005003, changed… |
| `heads-seg` | pass | 3/3 | `-seg aseg.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds000228, changed by a seed |
| `heads-seg-float` | pass | 3/3 | `-seg aseg.mgz -mask brainmask.mgz float.mgz none none norm.mgz` on ds005454, changed by a seed |
| `heads-long` | pass | 2/2 | `-long aseg.mgz -n 2 -nsamples ns.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds004173… |
| `heads-read-control` | pass | 2/2 | `-r given.mgz -n 2 -c c.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds002422, changed … |
| `heads-file` | pass | 3/3 | `-f control.dat -sigma 3 -n 2 -c c.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds00000… |
| `heads-file-only` | pass | 3/3 | `-fonly control.dat -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds005454, changed by a seed |
| `heads-tissues` | pass | 3/3 | `-flash fp.txt -tr 20 -alpha 30 -te 3 -c c.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on… |
| `heads-edits` | pass | 3/3 | `-noedit 1 -dilate 2 -n 1 -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds005003, changed by… |
| `heads-t2` | pass | 3/3 | `-amask aseg.mgz t2.mgz 120 -c c.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz` on ds004173, changed by a seed |
| `heads-float` | pass | 3/3 | `-c c.mgz -mask brainmask.mgz float.mgz {atlas} transforms/talairach.lta norm.mgz` on ds000005, changed by a seed |
| `heads-short` | pass | 3/3 | `-c c.mgz -mask brainmask.mgz short.mgz {atlas} transforms/talairach.lta norm.mgz` on ds002422, changed by a seed |
| `heads-odd` | pass | 3/3 | `-c c.mgz -mask oddmask.mgz odd.mgz {atlas} transforms/talairach.lta norm.mgz` on ds005454, changed by a seed |
| `heads-odd-seg` | pass | 3/3 | `-seg oddseg.mgz -mask oddmask.mgz odd.mgz none none norm.mgz` on ds000228, changed by a seed |
| `heads-morph` | pass | 3/3 | `-c c.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.m3z norm.mgz` on ds005454, changed by a seed |
| `probe-000` | pass | 3/3 | no arguments |
| `probe-001` | pass | 3/3 | `in.mgz atlas.gca init.lta` |
| `probe-002` | pass | 2/2 | `-u` |
| `probe-003` | pass | 2/2 | `--help` |
| `probe-004` | pass | 2/2 | `--usage` |
| `probe-005` | pass | 2/2 | `-h` |
| `probe-006` | pass | 2/2 | `-?` |
| `probe-007` | pass | 2/2 | `-uns` |
| `probe-008` | pass | 2/2 | `--version` |
| `probe-009` | pass | 2/2 | `--all-info` |
| `probe-010` | pass | 2/2 | `-zzz in.mgz atlas.gca init.lta out.mgz` |
| `probe-011` | pass | 2/2 | `- in.mgz atlas.gca init.lta out.mgz` |
| `probe-012` | pass | 3/3 | `-mask` |
| `probe-013` | pass | 3/3 | `-sigma` |
| `probe-014` | pass | 3/3 | `-t2mask` |
| `probe-015` | pass | 3/3 | `-c` |
| `probe-016` | pass | 3/3 | `-n` |
| `probe-017` | pass | 3/3 | `-fsamples` |
| `probe-018` | pass | 3/3 | `-renorm` |
| `probe-019` | pass | 3/3 | `-example in.mgz` |
| `probe-020` | pass | 3/3 | `nothere.mgz atlas.gca init.lta out.mgz` |
| `probe-021` | pass | 3/3 | `in.mgz nothere.gca init.lta out.mgz` |
| `probe-022` | pass | 3/3 | `in.mgz atlas.gca nothere.lta out.mgz` |
| `probe-023` | pass | 3/3 | `in.mgz atlas.gca ras.lta out.mgz` |
| `probe-024` | pass | 3/3 | `in.mgz in.mgz atlas.gca init.lta o1.mgz o2.mgz` |
| `probe-025` | pass | 3/3 | `in.mgz in.mgz atlas.gca init.lta o1.mgz` |
| `probe-026` | pass | 3/3 | `-mask mask.mgz in.mgz atlas.gca init.lta nodir/out.mgz` |
| `probe-027` | pass | 3/3 | `-mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-028` | pass | 3/3 | `-c ctrl.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-029` | pass | 3/3 | `-noedit 1 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-030` | pass | 3/3 | `-dilate 2 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-031` | pass | 3/3 | `-mask nothere.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-032` | pass | 3/3 | `-fsamples fs.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-033` | pass | 3/3 | `-nsamples ns.mgz -n 1 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-034` | pass | 3/3 | `-n 2 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-035` | pass | 2/2 | `-n 0 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-036` | pass | 2/2 | `-n 0 -c ctrl.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-037` | pass | 3/3 | `-prior 0.3 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-038` | pass | 3/3 | `-p 0.5 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-039` | pass | 3/3 | `-sigma 2 -f control.dat -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-040` | pass | 3/3 | `-fonly control.dat -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-041` | pass | 3/3 | `-f nothere.dat -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-042` | pass | 3/3 | `-extra_norm 0.2 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-043` | pass | 3/3 | `-novar -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-044` | pass | 3/3 | `-lh -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-045` | pass | 3/3 | `-rh -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-046` | pass | 2/2 | `-lh -rh -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-047` | pass | 3/3 | `-nocerebellum -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-048` | pass | 3/3 | `-renorm renorm.txt -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-049` | pass | 3/3 | `-renorm renorm_bad.txt -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-050` | expected-divergence | 2/2 | `-renorm renorm_first.txt -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-051` | pass | 3/3 | `-renorm nothere.txt -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-052` | expected-divergence | 2/2 | `-t2mask t2.mgz 150 in.mgz atlas.gca init.lta out.mgz` |
| `probe-053` | pass | 3/3 | `-amask aseg.mgz t2.mgz 150 in.mgz atlas.gca init.lta out.mgz` |
| `probe-054` | pass | 3/3 | `-t2mask nothere.mgz 150 in.mgz atlas.gca init.lta out.mgz` |
| `probe-055` | pass | 3/3 | `-mask mask.mgz -t2mask nothere.mgz 150 in.mgz atlas.gca init.lta out.mgz` |
| `probe-056` | pass | 3/3 | `-aseg aseg.mgz 0.5 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-057` | pass | 3/3 | `-aseg nothere.mgz 0.5 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-058` | pass | 3/3 | `-seg aseg.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-059` | pass | 3/3 | `-seg aseg_float.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-060` | pass | 3/3 | `-seg nothere.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-061` | pass | 2/2 | `-long aseg.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-062` | pass | 3/3 | `-long aseg.mgz -seg aseg.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-063` | pass | 3/3 | `-long nothere.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-064` | pass | 2/2 | `-r ctrl_in.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-065` | pass | 2/2 | `-r ctrl_in.mgz -c ctrl.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-066` | pass | 3/3 | `-r nothere.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-067` | pass | 3/3 | `-W -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-071` | pass | 3/3 | `-tr 20 -te 3 -alpha 30 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-072` | pass | 3/3 | `-example in.mgz aseg.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-073` | pass | 3/3 | `-example in.mgz nothere.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-074` | pass | 3/3 | `-example nothere.mgz aseg.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-075` | pass | 3/3 | `-PRIOR 0.5 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-076` | expected-divergence | 2/2 | `in.mgz atlas.gca init.lta out.mgz` |
| `probe-077` | pass | 3/3 | `-c ctrl.mgz inf.mgz atlas.gca init.lta out.mgz` |
| `probe-078` | pass | 3/3 | `-mask mask.mgz in.mgz atlas.gca ident.lta out.mgz` |
| `probe-079` | expected-divergence | 2/2 | `flash20.mgz atlas_flash.gca init.lta out.mgz` |
| `probe-080` | pass | 3/3 | `flash25.mgz atlas_flash.gca init.lta out.mgz` |
| `probe-081` | pass | 3/3 | `flash20.mgz flash25.mgz atlas_flash2.gca init.lta o1.mgz o2.mgz` |
| `probe-082` | pass | 2/2 | `flash20.mgz flash25.mgz atlas_param.gca init.lta o1.mgz o2.mgz` |
| `probe-083` | expected-divergence | 2/2 | `-flash tissue.txt in.mgz atlas.gca init.lta out.mgz` |
| `probe-084` | expected-divergence | 2/2 | `-flash tissue_bad.txt in.mgz atlas.gca init.lta out.mgz` |
| `probe-085` | pass | 3/3 | `-nocerebellum -aseg aseg.mgz 0.5 -mask mask.mgz inf.mgz atlas.gca init.lta out.mgz` |
| `probe-086` | expected-divergence | 2/2 | `-n 2 -c ctrl.mgz -extra_norm 0.1 in.mgz atlas.gca init.lta out.mgz` |
| `probe-087` | pass | 3/3 | `-c ctrl.mgz -mask mask.mgz inf.mgz atlas.gca ident.lta out.mgz` |
| `probe-088` | expected-divergence | 2/2 | `-p 0.3 in.mgz atlas.gca init.lta out.mgz` |
| `probe-089` | pass | 3/3 | `-noedit 1 -f control.dat -mask mask.mgz inf.mgz atlas.gca init.lta out.mgz` |
| `probe-090` | pass | 3/3 | `-prior 0.5 -prior 0.7 -f control.dat -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-091` | pass | 3/3 | `-renorm renorm.txt in.mgz atlas.gca ident.lta out.mgz` |
| `probe-092` | pass | 3/3 | `-p 0.3 -p 0.3 -noedit 1 -mask mask.mgz inf.mgz atlas.gca init.lta out.mgz` |
| `probe-093` | pass | 3/3 | `-c ctrl.mgz -f control.dat -c ctrl.mgz -mask mask.mgz in.mgz atlas.gca ident.lta out.mgz` |
| `probe-094` | pass | 3/3 | `-f control.dat -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-095` | pass | 3/3 | `-f control.dat -f control.dat -mask mask.mgz in.mgz atlas.gca ident.lta out.mgz` |
| `probe-096` | pass | 3/3 | `-nocerebellum -mask mask.mgz in.mgz atlas.gca ident.lta out.mgz` |
| `probe-097` | pass | 3/3 | `-c ctrl.mgz -mask mask.mgz -prior 0.7 in.mgz atlas.gca init.lta out.mgz` |
| `probe-098` | pass | 2/2 | `-n 1 -prior 0.5 -nsamples ns.mgz -mask mask.mgz in.mgz atlas.gca ident.lta out.mgz` |
| `probe-099` | pass | 3/3 | `-extra_norm 0.1 -c ctrl.mgz -lh -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-100` | pass | 3/3 | `-p 0.3 -noedit 1 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-101` | pass | 3/3 | `-prior 0.5 -nocerebellum -mask mask.mgz inf.mgz atlas.gca init.lta out.mgz` |
| `probe-102` | pass | 3/3 | `-nocerebellum -n 1 -mask mask.mgz inf.mgz atlas.gca init.lta out.mgz` |
| `probe-103` | pass | 3/3 | `-dilate 1 -renorm renorm.txt -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-104` | expected-divergence | 2/2 | `-rh -dilate 1 -p 0.3 in.mgz atlas.gca ident.lta out.mgz` |
| `probe-105` | pass | 3/3 | `-prior 0.7 -mask mask.mgz in.mgz atlas.gca ident.lta out.mgz` |
| `probe-106` | pass | 3/3 | `-fsamples fs.mgz -rh -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-107` | pass | 3/3 | `-fsamples fs.mgz -renorm renorm.txt -extra_norm 0.1 -mask mask.mgz in.mgz atlas.gca ident.lta out.mgz` |
| `probe-108` | pass | 3/3 | `-rh -fsamples fs.mgz -mask mask.mgz inf.mgz atlas.gca init.lta out.mgz` |
| `probe-109` | pass | 3/3 | `-n 2 -mask mask.mgz in.mgz atlas.gca ident.lta out.mgz` |
| `probe-110` | pass | 3/3 | `-f control.dat -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-111` | pass | 3/3 | `-prior 0.7 -novar -renorm renorm.txt -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `probe-112` | pass | 3/3 | `-renorm renorm.txt -novar in.mgz atlas.gca init.lta out.mgz` |
| `probe-113` | pass | 3/3 | `-nocerebellum -noedit 1 -n 1 -mask mask.mgz inf.mgz atlas.gca init.lta out.mgz` |
| `probe-114` | pass | 3/3 | `-aseg aseg.mgz 0.5 -mask mask.mgz inf.mgz atlas.gca init.lta out.mgz` |
| `small-noise-0` | pass | 3/3 | `-fsamples fs.mgz -n 2 -c c.mgz -mask mask.mgz noise0.mgz atlas.gca init.lta out.mgz` |
| `small-noise-1` | pass | 3/3 | `-fsamples fs.mgz -n 2 -c c.mgz -mask mask.mgz noise1.mgz atlas.gca init.lta out.mgz` |
| `small-noise-2` | pass | 3/3 | `-fsamples fs.mgz -n 2 -c c.mgz -mask mask.mgz noise2.mgz atlas.gca init.lta out.mgz` |
| `small-noise-3` | pass | 3/3 | `-fsamples fs.mgz -n 2 -c c.mgz -mask mask.mgz noise3.mgz atlas.gca init.lta out.mgz` |
| `small-noise-4` | pass | 3/3 | `-fsamples fs.mgz -n 2 -c c.mgz -mask mask.mgz noise4.mgz atlas.gca init.lta out.mgz` |
| `small-noise-5` | pass | 2/2 | `-fsamples fs.mgz -n 2 -c c.mgz -mask mask.mgz noise5.mgz atlas.gca init.lta out.mgz` |
| `small-noise-real-0` | pass | 3/3 | `-fsamples fs.mgz -n 3 -prior 0.3 -c c.mgz -mask mask.mgz real0.mgz atlas.gca init.lta out.mgz` |
| `small-noise-real-1` | pass | 3/3 | `-fsamples fs.mgz -n 3 -prior 0.3 -c c.mgz -mask mask.mgz real1.mgz atlas.gca init.lta out.mgz` |
| `small-noise-real-2` | pass | 3/3 | `-fsamples fs.mgz -n 3 -prior 0.3 -c c.mgz -mask mask.mgz real2.mgz atlas.gca init.lta out.mgz` |
| `small-noise-real-3` | pass | 2/2 | `-fsamples fs.mgz -n 3 -prior 0.3 -c c.mgz -mask mask.mgz real3.mgz atlas.gca init.lta out.mgz` |
| `small-far-0` | pass | 3/3 | `-fsamples fs.mgz -n 1 -c c.mgz -mask mask.mgz far0.mgz atlas.gca init.lta out.mgz` |
| `small-far-1` | pass | 3/3 | `-fsamples fs.mgz -n 1 -c c.mgz -mask mask.mgz far1.mgz atlas.gca init.lta out.mgz` |
| `small-far-2` | pass | 3/3 | `-fsamples fs.mgz -n 1 -c c.mgz -mask mask.mgz far2.mgz atlas.gca init.lta out.mgz` |
| `small-far-3` | pass | 3/3 | `-fsamples fs.mgz -n 2 -c c.mgz -mask mask.mgz far3.mgz atlas.gca init.lta out.mgz` |
| `small-far-4` | pass | 3/3 | `-fsamples fs.mgz -n 2 -c c.mgz -mask mask.mgz far4.mgz atlas.gca init.lta out.mgz` |
| `small-grid-1-2` | pass | 3/3 | `-fsamples fs.mgz -c c.mgz -n 2 -mask mask.mgz noise0.mgz grid12.gca init.lta out.mgz` |
| `small-grid-2-2` | pass | 3/3 | `-fsamples fs.mgz -c c.mgz -n 2 -mask mask.mgz noise0.mgz grid22.gca init.lta out.mgz` |
| `small-grid-4-4` | pass | 3/3 | `-fsamples fs.mgz -c c.mgz -n 1 -mask mask.mgz noise0.mgz grid44.gca init.lta out.mgz` |
| `small-grid-4-8` | pass | 3/3 | `-fsamples fs.mgz -c c.mgz -n 1 -mask mask.mgz noise0.mgz grid48.gca init.lta out.mgz` |
| `small-short` | pass | 3/3 | `-c c.mgz -mask mask.mgz short.mgz atlas.gca init.lta out.mgz` |
| `small-negative` | pass | 3/3 | `-c c.mgz -W negative.mgz atlas.gca init.lta out.mgz` |
| `small-ushort` | pass | 3/3 | `-c c.mgz -mask mask.mgz ushort.mgz atlas.gca init.lta out.mgz` |
| `small-int` | expected-divergence | 2/2 | `-c c.mgz -mask mask.mgz int.mgz atlas.gca init.lta out.mgz` |
| `small-seg-short` | pass | 3/3 | `-seg aseg.mgz -mask mask.mgz short.mgz atlas.gca init.lta out.mgz` |
| `small-seg-ushort` | pass | 3/3 | `-seg asegshort.mgz -mask mask.mgz ushort.mgz atlas.gca init.lta out.mgz` |
| `small-seg-int` | pass | 3/3 | `-seg aseg.mgz -mask mask.mgz int.mgz atlas.gca init.lta out.mgz` |
| `small-aseg-real` | pass | 3/3 | `-aseg asegshort.mgz 0.25 -mask mask.mgz real0.mgz atlas.gca init.lta out.mgz` |
| `small-aseg-int` | expected-divergence | 2/2 | `-aseg aseg.mgz 0.25 -mask mask.mgz int.mgz atlas.gca init.lta out.mgz` |
| `small-odd` | pass | 3/3 | `-c c.mgz -mask oddmask.mgz odd.mgz atlas.gca init.lta out.mgz` |
| `small-odd-real` | pass | 3/3 | `-c c.mgz -mask oddmask.mgz oddreal.mgz atlas.gca init.lta out.mgz` |
| `small-odd-file` | pass | 3/3 | `-f control.dat -mask oddmask.mgz odd.mgz atlas.gca init.lta out.mgz` |
| `small-odd-seg` | pass | 3/3 | `-seg oddseg.mgz -mask oddmask.mgz odd.mgz atlas.gca init.lta out.mgz` |
| `small-mask-real` | pass | 3/3 | `-dilate 1 -mask maskreal.mgz in.mgz atlas.gca init.lta out.mgz` |
| `small-mask-moved` | pass | 3/3 | `-mask maskmoved.mgz in.mgz atlas.gca init.lta out.mgz` |
| `small-mask-moved-w` | pass | 3/3 | `-W -mask maskmoved.mgz in.mgz atlas.gca init.lta out.mgz` |
| `small-frames` | pass | 3/3 | `-mask mask.mgz frames.mgz atlas.gca init.lta out.mgz` |
| `small-t2` | pass | 3/3 | `-amask aseg.mgz t2.mgz 100 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `small-t2-w` | pass | 3/3 | `-W -amask aseg.mgz t2.mgz 100 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `small-several-types` | pass | 3/3 | `-mask mask.mgz -c c.mgz flash20.mgz flashreal.mgz atlas_flash2.gca init.lta a.mgz b.mgz` |
| `small-several-control` | pass | 2/2 | `-n 2 -r c4.mgz flash20.mgz flash25.mgz atlas_flash2.gca init.lta a.mgz b.mgz` |
| `small-several-real` | pass | 3/3 | `-n 2 -fsamples fs.mgz -W -mask mask.mgz flashreal.mgz flash25.mgz atlas_flash2.gca init.lta a.mgz b.mgz` |
| `small-several-seg` | pass | 3/3 | `-seg aseg.mgz -mask mask.mgz flash20.mgz flash25.mgz atlas_flash2.gca init.lta a.mgz b.mgz` |
| `small-several-file` | pass | 3/3 | `-fonly control.dat -mask mask.mgz flash20.mgz flash25.mgz atlas_flash2.gca init.lta a.mgz b.mgz` |
| `small-flash-novar` | pass | 3/3 | `-novar -c c.mgz -mask mask.mgz flash25.mgz atlas_flash.gca init.lta out.mgz` |
| `small-flash-tr` | pass | 3/3 | `-tr 24 -alpha 28 -te 3 -c c.mgz -mask mask.mgz flash20.mgz atlas_flash.gca init.lta out.mgz` |
| `small-flash-example` | pass | 3/3 | `-example in.mgz aseg.mgz -mask mask.mgz flash20.mgz atlas_flash.gca init.lta out.mgz` |
| `small-tissues` | pass | 3/3 | `-flash tissue.txt -c c.mgz -mask mask.mgz flash20.mgz atlas.gca init.lta out.mgz` |
| `small-read-w` | pass | 2/2 | `-r ctrl_in.mgz -W -nsamples ns.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `small-read-passes` | expected-divergence | 2/2 | `-r ctrl_in.mgz -n 4 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `small-long-sides` | pass | 2/2 | `-long aseg.mgz -lh -c c.mgz -nsamples ns.mgz -n 2 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `small-long-aseg` | pass | 3/3 | `-long asegshort.mgz -aseg aseg.mgz 0.5 -novar -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `small-both-files` | pass | 3/3 | `-f control.dat -fonly control.dat -sigma 1.5 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `small-long-w` | pass | 2/2 | `-long aseg.mgz -W -n 1 -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `small-aseg-and-seg` | pass | 3/3 | `-aseg aseg.mgz 0.5 -seg nothere.mgz -mask mask.mgz in.mgz atlas.gca init.lta out.mgz` |
| `small-broad` | pass | 2/2 | `-c c.mgz broad.mgz atlas.gca init.lta out.mgz` |
| `small-dark-bytes` | pass | 3/3 | `-c c.mgz darkbytes.mgz atlas.gca init.lta out.mgz` |
| `small-broad-bytes` | pass | 3/3 | `-c c.mgz broadbytes.mgz atlas.gca init.lta out.mgz` |
| `small-passes-6` | pass | 3/3 | `-n 6 -c c.mgz -mask mask.mgz noise1.mgz atlas.gca init.lta out.mgz` |
| `small-wide` | pass | 3/3 | `-extra_norm -0.2 -prior 0.9 -c c.mgz -mask mask.mgz noise2.mgz atlas.gca init.lta out.mgz` |
| `small-odd-seg-width` | pass | 3/3 | `-seg segw.mgz inw.mgz atlas.gca init.lta out.mgz` |
| `small-odd-seg-height` | pass | 3/3 | `-seg segh.mgz inh.mgz atlas.gca init.lta out.mgz` |
| `small-odd-seg-depth` | pass | 3/3 | `-seg segd.mgz ind.mgz atlas.gca init.lta out.mgz` |
| `small-seg-real` | pass | 3/3 | `-seg aseg_float.mgz -mask mask.mgz real1.mgz atlas.gca init.lta out.mgz` |
| `threads` | pass | 12/12 | 1, 2, 3 and 8 threads |
| `difftest/aseg-and-seg` | expected-divergence | 1/1 | random testing: reproduce: FreeSurfer's |
| `difftest/broad-real` | pass | 1/1 | random testing: reproduce: FreeSurfer's |
| `difftest/long-w` | pass | 1/1 | random testing: reproduce: FreeSurfer's |
| `difftest/no-white-peak` | expected-divergence | 1/1 | random testing: reproduce: FreeSurfer's |
