# mri_edit_wm_with_aseg (the white matter edited by the subcortical labels)

`lx.freesurfer.mri_edit_wm_with_aseg` (command line `larmorx freesurfer mri_edit_wm_with_aseg`) is FreeSurfer 8.2.0's
`mri_edit_wm_with_aseg`: it edits the white matter's segmentation with the labels of the subcortical one, so that the
surface drawn around it closes where it should. Ventricles and deep grey structures are filled, the cerebellum is taken
out, and the hippocampus and the amygdala are closed towards the cortex. recon-all runs it on `wm.seg.mgz`, which gives
`wm.asegedit.mgz`; FreeSurfer 8's stream runs it four times more, for two of its edits alone.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-volumes`, Apache-2.0) in `pip install larmorx`, written from
[`specs/mri_edit_wm_with_aseg.md`](../../specs/mri_edit_wm_with_aseg.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md)). `implementation="clean-room"` runs it. `"replica"` runs
FreeSurfer's exact replica, the program of a package of its own, `larmorx-freesurfer` (built from `crates-freesurfer/`
until its first release), and `"auto"` (the default) takes the replica where that program is found. Without it
`"replica"` raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

With `upstream_defects="reproduce"` it gives FreeSurfer's exit status, output, messages and files on every case compared
([the record](../validation/freesurfer-edit-wm.md)). By default it differs only where a defect below is corrected: on a
head, at most a few voxels (FS-1237).

**Speed.** FreeSurfer asks its questions about each voxel's surroundings at every voxel, in ten passes. Here each label
is a set with a bit per voxel: what depends on the labels alone is worked out for 64 voxels at a time, and only the
voxels where a pass may act are looked at one by one, in FreeSurfer's order. recon-all's call takes about a fiftieth of the
processor's time, and a quarter of the memory. **Formats.** `.mgz`, `.mgh` and NIfTI files, ANALYZE pairs, COR folders, bshort and bfloat slices ([the
comparison](../validation/freesurfer-formats.md)).

## Python

`lx.freesurfer.mri_edit_wm_with_aseg(white_matter, intensities, segmentation, output=None, *, keep_edits=None, fill_ventricles=True, keep_dysplasia=False, fill_white_matter=False, hemisphere=None, subcortical_dilations=None, entorhinal=None, amygdala_junction=None, medial_structures=None, lesions=None, implementation="auto", rounding="auto", upstream_defects="fix")`

`lx.freesurfer.mri_fix_entorhinal_wm(image, labels, level, left, right, output=None, *, implementation="auto", rounding="auto", upstream_defects="fix")`

`lx.freesurfer.mri_fix_amygdala_junction(image, segmentation, left, right, output=None, *, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

# recon-all's call
wm = lx.freesurfer.mri_edit_wm_with_aseg(
    "mri/wm.seg.mgz", "mri/brain.mgz", "mri/aseg.presurf.mgz", "wm.asegedit.mgz", keep_edits="input"
)
# two of FreeSurfer 8's
brain = lx.freesurfer.mri_fix_entorhinal_wm("mri/brain.finalsurfs.mgz", "mri/entowm.mgz", 2, 255, 255)
brain = lx.freesurfer.mri_fix_amygdala_junction(brain, "mri/aseg.presurf.mgz", 255, 255)
```

The volumes are files or images in memory, on the same grid; the white matter's holds bytes. Each function returns the
edited volume as an `Image`.

## Options

`mri_edit_wm_with_aseg [options] <white matter> <T1> <segmentation> <output>`

| `mri_edit_wm_with_aseg` | Python | Meaning |
|---|---|---|
| `-keep-in`, `-keep` | `keep_edits="input"`, `"output"` | the voxels of 255 and of 1 of the input, or of the output's file as it is before, are kept: a person's edits |
| `-fillven <n>` | `fill_ventricles=False` for 0 | the lateral ventricles are filled only beside white matter |
| `-fcd` | `keep_dysplasia=True` | hypointensities outside the white matter are left as they are |
| `-fill-seg-wm`, `-no-fill-seg-wm` | `fill_white_matter=True` | the labels' white matter away from the cortex is on |
| `-lh`, `-rh` | `hemisphere="left"`, `"right"` | the other hemisphere's labels are taken out |
| `-fix-scm-ha <n>` | `subcortical_dilations=n` | the amygdala, the inferior lateral ventricle and the hippocampus further than `n` voxels from white matter, cortex and unknown are taken out |
| `-fix-ento-wm <labels> <level> <left> <right>` | `entorhinal=(labels, level, left, right)` | the entorhinal white matter's labels set to a value |
| `-fix-acj <segmentation> <left> <right>` | `amygdala_junction=(segmentation, left, right)` | the cortex beside the amygdala set to a value |
| `-keep-hailvcp <left> <right>` | `medial_structures=(left, right)` | the hippocampus, amygdala, inferior lateral ventricle and choroid plexus set to a value |
| `-wmsa <file>` | `lesions=file` | its labels 77, 78, 79 and 99 are turned on |
| `-sa-fix-ento-wm <labels> <level> <left> <right> <in> <out>` | `mri_fix_entorhinal_wm` | that edit alone |
| `-sa-fix-acj <segmentation> <left> <right> <in> <out>` | `mri_fix_amygdala_junction` | that edit alone |
| `-label-acj <segmentation> <out>` | | the junction of the amygdala with the cortex as labels, 7030 and 7031 |
| `-fix-scm-ha-only <segmentation> <volume> <n> <out>` | | `-fix-scm-ha` alone |
| `-debug_voxel <c> <r> <s>` | | a line when some of the fills reach that voxel |
| `-dilate` | | nothing |
| `--help`, `--usage`, `-?`; `--version`, `--all-info` | | FreeSurfer's texts |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

FreeSurfer's diagnostic files (its diagnostic levels) are not written. FreeSurfer draws random colours for `-fix-acj`, which it
keeps nowhere, and says that no seed is set; by default larmorx draws none and does not say it.

## Defects of FreeSurfer's `mri_edit_wm_with_aseg`

- **FS-1237**: under the hippocampus, of four neighbours to turn on, the one at the next column is mistaken for the one at
  the column before. The neighbour itself: 1 to 10 voxels of a recorded head.
- **FS-1238**: `-keep-hailvcp` does not take its two values from the command line, so that it cannot be used. Taken.
- **FS-1239**: an option without all its values crashes it. An error and the help, exit status 1.
- **FS-1240**: an output that cannot be written: exit status 0. Exit status 1.
- **FS-1740**: with labels that are not bytes, the search for paths to the cortex never ends on some volumes of the left
  hemisphere (none of a recorded head). It ends without a path, in both modes.
- **FS-1236**: structures that touch the volume's border: FreeSurfer reads and writes outside the volume, and most often
  crashes. 0 is read there and nothing written.
- Kept: the search for paths from the hippocampus, the amygdala and the inferior lateral ventricle to the cortex finds
  none where the labels are not bytes, as recon-all's are not (FS-1234); on recorded heads it finds none with bytes either.
