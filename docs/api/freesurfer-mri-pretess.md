# mri_pretess (a segmentation whose voxels are joined by faces)

`lx.freesurfer.mri_pretess` (command line `larmorx freesurfer mri_pretess`) is FreeSurfer 8.2.0's `mri_pretess`: it
prepares a segmentation for the surface that will be drawn around it. Two voxels of white matter that touch only at an
edge or at a corner would give a surface that meets itself; the brighter voxels between them join the white matter.
recon-all runs it three times: on `wm.asegedit.mgz`, which gives `wm.mgz`, and on each half of `filled.mgz`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-volumes`, Apache-2.0) in `pip install larmorx`, written from
[`specs/mri_pretess.md`](../../specs/mri_pretess.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md)). `implementation="clean-room"` runs it. `"replica"` runs
FreeSurfer's exact replica, the program of a package of its own, `larmorx-freesurfer` (built from `crates-freesurfer/`
until its first release), and `"auto"` (the default) takes the replica where that program is found. Without it
`"replica"` raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

With `upstream_defects="reproduce"` it gives FreeSurfer's exit status, output, messages and files on every case compared
([the record](../validation/freesurfer-pretess.md)). By default it differs only where a defect below is corrected.

**Speed.** FreeSurfer visits every voxel at least 28 times. Here the label is a bit per voxel, and 64 voxels are looked at
together: recon-all's calls take some twenty times less of the processor's time. **Formats.** `.mgz`, `.mgh` and NIfTI files, ANALYZE pairs, COR folders, bshort and bfloat slices ([the
comparison](../validation/freesurfer-formats.md)).

## Python

`lx.freesurfer.mri_pretess(segmentation, label, intensities, output=None, *, corners=True, keep_edits=False, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

wm = lx.freesurfer.mri_pretess("mri/wm.asegedit.mgz", "wm", "mri/norm.mgz", "wm.mgz")   # recon-all's call
left = lx.freesurfer.mri_pretess("mri/filled.mgz", 255, "mri/norm.mgz")
```

`segmentation` and `intensities` are files or images in memory, on the same grid. It returns the segmentation as an
`Image` of bytes.

## Options

`mri_pretess [options] <segmentation> <label> <intensities> <output>`

| `mri_pretess` | Python | Meaning |
|---|---|---|
| `<label>` | `label` | `wm`: every voxel of 5 or more, the voxels added are 215; a number from 0 to 255: the voxels of that value |
| `-nocorners` | `corners=False` | voxels that touch at a corner are left (those outside the label that do are still filled) |
| `-keep` | `keep_edits=True` | the voxels of 255 and of 1 of the output's file, as it is before, are kept: a person's edits |
| `-test` | | adds a voxel at an edge first, and writes nothing |
| `-debug_voxel <c> <r> <s>`, `-w` | | nothing |
| `--help`, `--usage`, `-?`; `--version`, `--all-info` | | FreeSurfer's texts |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

## Defects of FreeSurfer's `mri_pretess`

- **FS-1281**: `-debug_voxel` without its three numbers crashes it. An error and the help, exit status 1.
- **FS-1282**: a label that no byte can be (300, -2) is looked for and never found; -1 is taken as `wm`. An error, exit
  status 1.
- **FS-1285**: an output that cannot be written: exit status 0. Exit status 1.
- Kept: the share of modified voxels is `-nan` when the label has no voxel (FS-1283); a segmentation of other numbers
  becomes bytes, so labels above 255 are lost (FS-1284); two voxels outside the label that touch at a corner are filled
  also where a third one beside them is outside (FS-1286).
