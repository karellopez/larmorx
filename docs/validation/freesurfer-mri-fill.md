# Validation: FreeSurfer's `mri_fill` (replica)

Status `experimental`. Generated 2026-12-24 on Linux x86_64 from commit `d84e63c88ce0` with `validation/probes/fs-fill/record.py` (queue items 3.2-34 to 3.2-37; the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-volumes (src/mri_fill/) on larmorx-freesurfer-volume (the Talairach resamplings, the planes, masks and labels), larmorx-freesurfer-filter (the distance transform, the Voronoi diagram, the largest connected component, MRIsegment), the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_fill ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_fill) and its recon-all runs' recorded mri_fill steps (oracles/freesurfer-8.2.0/runs/).

## The recorded steps

recon-all's call in both streams (`-a ../scripts/ponscc.cut.log -xform transforms/talairach.lta -segmentation aseg.presurf.mgz -ctab SubCorticalMassLUT.txt wm.mgz filled.mgz`) replayed by the replay tool on each recorded run (`filled.mgz` compared with FreeSurfer's provenance aside, the cutting planes' log byte for byte):

- `reproduce`: 12 steps of 12 runs, **12 reproduced**, 0 not; at one thread 661 s in all (recorded 538 s).
- `fix`: 12 steps of 12 runs, **12 reproduced**, 0 not; at one thread 667 s in all (recorded 538 s).

## The whole program against the official binary (the open probe)

`validation/investigations/freesurfer-mri-fill-probe/compare.py` with the replica as the candidate: every option (with its values, without them), the segmentation's path and the fill without a segmentation on synthetic heads of 2 mm voxels (two hemispheres, a bridge, a brainstem), seeds inside and outside, `-lhonly`, `-rhonly`, `-topofix`, `-auto-man`, `-fillonly`, `-pointset`, `float` white matter (NaNs and infinities by their bits, kept with `FS_LEAVE_NANS`), two frames, 1 mm, 2^3 and one-slice volumes, unreadable inputs and unwritable outputs; `-atlas` (the ventricles filled from an atlas; FreeSurfer ships none: made atlases and morphs, near the identity, coarse, with NaNs and infinities, cut short, volumes that do not fit); exit status, standard output and error and every file written compared:

- seed 1: 148 cases; `reproduce` 145 identical, 0 different, 3 counted (FreeSurfer reads or writes memory it does not own: FS-53, FS-1300); `fix` 71 identical, 74 different with a notice, 0 without.
- seed 2: 148 cases; `reproduce` 145 identical, 0 different, 3 counted (FreeSurfer reads or writes memory it does not own: FS-53, FS-1300); `fix` 65 identical, 80 different with a notice, 0 without.
- With `--heads`, options recon-all does not give (the fill without a segmentation, `-ccmask -T 3`, `-topofix`, `-lhonly`, `-rhonly -rval 120`, `-C`/`-P` seeds with the logs and `-D`, `-CV`, `-fillonly -rhv`, `-auto-man` with `-ctab`, `-atlas` with an atlas made from the head's own segmentation, with and without `-segmentation`) on two recorded heads (22 calls): `reproduce` 22 identical, 0 different; `fix` 10 identical, 12 with a notice, 0 without.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-volumes/tests/mri_fill_golden.rs`: ten cases on 32^3 volumes of 2 mm made with integer arithmetic (recon-all's call with the log and a colour table, the fill without a segmentation with `-L`, `-topofix`, `-fillonly -rhv`, a `float` white matter with NaNs by their bits, `-lhonly` without a segmentation (FS-1301), `-rval` without its value (FS-1292), an output into a missing folder (FS-1299); `-atlas` on 56 x 24 x 24 volumes of 4 mm, with its morph and with one cut short (FS-2070)), on every platform: `reproduce` `859e66091384e4b7e91201962b8d931e6aa4e92512d8ce17e31dd0fc1beef314`, the official program's value on the same inputs (`prog.py --golden`); the default `96981d6944936e231eec1ab2de77abb20b9244863656dee1fc84e6d82ae7d69f`.

## Memory

`tests/parity/test_memory_peak.py` (`MRI_FILL_CASES`: recon-all's call and the fill without a segmentation on ds000005 sub-01's classic files, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- mri_fill aseg (reproduce): 527 MiB, FreeSurfer 945 MiB.
- mri_fill aseg (fix): 527 MiB, FreeSurfer 945 MiB.
- mri_fill noseg (reproduce): 147 MiB, FreeSurfer 155 MiB.
- mri_fill noseg (fix): 146 MiB, FreeSurfer 155 MiB.

## `-atlas` on a head

`validation/probes/fs-fill/time_atlas.py`: the head with an atlas of its own ventricles, recon-all's segmentation, both programs in the same loop (a first estimate: other jobs ran beside it):

- 1 thread(s), 1 round(s), load 26: FreeSurfer 85 s and 945 MiB, larmorx 60 s and 526 MiB.
- 4 thread(s), 1 round(s), load 25: FreeSurfer 84 s and 943 MiB, larmorx 50 s and 526 MiB.
- 8 thread(s), 1 round(s), load 26: FreeSurfer 76 s and 946 MiB, larmorx 56 s and 528 MiB.
