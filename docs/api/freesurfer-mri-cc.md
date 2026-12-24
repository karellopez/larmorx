# mri_cc (the corpus callosum in a segmentation)

`lx.freesurfer.mri_cc` (command line `larmorx freesurfer mri_cc`) is FreeSurfer 8.2.0's `mri_cc`: it labels the corpus
callosum between the two hemispheres' white matter, in five parts along its length. The plane between the hemispheres is
found by turning it until each side's voxels lie on their own side; in the volume made upright the callosum is the white
matter of one side that touches the other's, in a slab around its best slice, without the fornix. recon-all runs it once
(`seg2cc`): on `aseg.auto_noCCseg.mgz` and `norm.mgz`, which gives `aseg.auto.mgz` and `cc_up.lta`. With `-a 0` it finds the
callosum in the white matter alone, by its place in Talairach space, and writes it as `cc_org.mgz`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-volumes`, Apache-2.0) in `pip install larmorx`, written from
[`specs/mri_cc.md`](../../specs/mri_cc.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md)). `implementation="clean-room"` runs it. `"replica"` runs
FreeSurfer's exact replica, the program of a package of its own, `larmorx-freesurfer` (built from `crates-freesurfer/`
until its first release), and `"auto"` (the default) takes the replica where that program is found. Without it
`"replica"` raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

With `upstream_defects="reproduce"` it gives FreeSurfer's exit status, output, messages and files on every case compared
([the record](../validation/freesurfer-cc.md)). By default it differs only where a defect below is corrected.

**Speed.** recon-all's call takes one to two seconds on one thread, FreeSurfer's 18 to 40. FreeSurfer asks each voxel of
each hemisphere on which side of the plane it lies, for every angle and column; here a row of voxels gives, for an angle, the
column where the plane passes it, and its counts for all the columns at once. **Formats.** `.mgz`, `.mgh` and NIfTI files,
ANALYZE pairs, COR folders, bshort and bfloat slices.

**Not there yet:** the volumes that FreeSurfer's diagnostic variables make it write (the measurement file is there).

## Python

`lx.freesurfer.mri_cc(segmentation, intensities, output=None, *, transform=None, divisions=5, half_thickness=2, fornix=False, max_rotation=7.0, skip=0, force=False, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

# recon-all's call
labels = lx.freesurfer.mri_cc("mri/aseg.auto_noCCseg.mgz", "mri/norm.mgz", "aseg.auto.mgz", transform="cc_up.lta")
callosum = labels.data >= 251
```

The two volumes are files or images in memory, on one grid. It returns the segmentation as an `Image`. The command finds its
volumes in a subject's `mri` folder; the function takes them from anywhere. The way by the white matter alone (`-a 0`) is the
command's only.

## Options

`mri_cc [options] <subject>`

| `mri_cc` | Python | Meaning |
|---|---|---|
| `-aseg <name>`, `-norm <name>` | `segmentation`, `intensities` | the volumes in the subject's `mri` folder (`aseg.mgz`, `norm.mgz`) |
| `-o <name>` | `output` | the segmentation written there (`aseg_with_cc.mgz`) |
| `-lta <file>` | `transform` | the transform to the upright volume |
| `-d <n>` | `divisions` | how many parts (5; at most 50) |
| `-t <n>` | `half_thickness` | columns on each side of the middle one (2) |
| `-f` | `fornix` | the fornix labelled 250, and written as `fornix.mgz` |
| `-m <degrees>` | `max_rotation` | how far the plane is turned (7) |
| `-s <n>` | `skip` | voxels left out in the plane's search (0) |
| `-force` | `force` | a segmentation that holds a callosum is taken |
| `-lh`, `-rh` | | one hemisphere only: the segmentation is copied |
| `-a 0` | | by the white matter (`mri/wm`, `mri/transforms/talairach.xfm`) alone |
| `-sdir <folder>` | | the subjects' folder, else `SUBJECTS_DIR` |
| `-DEBUG_VOXEL <x> <y> <z>` | | nothing |
| `--help`, `--usage`, `-h`, `-u`, `-?`; `--version`, `--all-info` | | FreeSurfer's texts |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

## Defects of FreeSurfer's `mri_cc`

- **FS-1201**, **FS-1206**, **FS-1209**: more than 500 columns between the hemispheres, and with `-a 0` voxels below 0.5 mm or
  slices of more than 257 columns: tables written past their ends, or no end. An error, in both modes.
- **FS-1202**: a slice without a fornix can lose voxels of the callosum's front. None is lost.
- **FS-1203**, **FS-1211**, **FS-1212**: an option without its value, more than 50 divisions and a name of 1,024 bytes or more
  crash it. An error; the name is kept whole.
- **FS-1204**: a file that cannot be written: exit status 0. Exit status 1.
- **FS-1205**: `-a 0` without a readable `mri/wm` crashes it. An error, exit status 255.
- **FS-1207**, **FS-1208**: `-a 0` with voxels above 1.31 mm, and always at one test, reads memory never written. 0, in both modes.
- **FS-1210**: `-a 0` where no callosum is found takes millimetres for voxels. The point's voxel.
- **FS-1213**: `-d 0` or less counts outside its table. An error, exit status 252.
- **FS-1215**: `-t` past the volume's last column reads other voxels. An error, exit status 252.
