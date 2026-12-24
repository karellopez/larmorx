# mri_mask (a volume masked, or cropped to a mask)

`lx.freesurfer.mri_mask` (command line `larmorx freesurfer mri_mask`) is FreeSurfer 8.2.0's `mri_mask`: it sets the voxels
of a volume to a value where a mask is 0, after the mask was thresholded, inverted, grown, shrunk or moved by a transform,
and crops both to the mask. recon-all makes `brain.finalsurfs.mgz` with it; its v8 stream calls it nine times.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-volumes`, Apache-2.0) in `pip install larmorx`, written from
[`specs/mri_mask.md`](../../specs/mri_mask.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md)). `implementation="clean-room"` runs it. `"replica"` runs
FreeSurfer's exact replica, the program of a package of its own, `larmorx-freesurfer` (built from `crates-freesurfer/`
until its first release), and `"auto"` (the default) takes the replica where that program is found. Without it
`"replica"` raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

With `upstream_defects="reproduce"` it gives FreeSurfer's exit status, output, messages and files on every case compared
([the record](../validation/freesurfer-mask.md)). By default it differs only where a defect below is corrected.

**Formats.** `.mgz`, `.mgh` and NIfTI files, ANALYZE pairs, COR folders and bshort or bfloat slices are read and written
([the comparison](../validation/freesurfer-formats.md)); a name of another format ends with a line that says so.
A mask can be moved by any linear transform and by a GCA morph (`.m3z`), the morph inverted where it goes the other way.

## Python

`lx.freesurfer.mri_mask(image, mask, output=None, *, threshold=None, absolute=False, invert=False, value=0.0, transfer=None, dilate=0, erode=0, bounding_box=None, square_box=None, crop_to_fov=None, crop_to_fov_mm=None, transform=None, transform_src=None, transform_dst=None, hemisphere=None, cerebellum=True, samseg=False, keep_mask_deletion_edits=False, background_noise=None, other_geometry=True, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

brain = lx.freesurfer.mri_mask("mri/T1.mgz", "mri/brainmask.mgz", threshold=5)
brain.data            # the masked voxels
lx.freesurfer.mri_mask("mri/orig.mgz", "mri/orig.mgz", "crop.nii.gz", bounding_box=3)
```

`image` and `mask` are files or images in memory (every volume of a series is masked). It returns the result as an
`Image`, and writes it to `output` when one is given.

## Options

`mri_mask [options] <volume> <mask> <output>`, the options in upper or lower case, one dash.

| `mri_mask` | Python | Meaning |
|---|---|---|
| `-T`, `-threshold <t>`; `-abs` | `threshold`; `absolute` | the mask is 1 above t, 0 elsewhere; of its absolute values |
| `-invert`, `-no-invert` | `invert` | the mask is 1 below the threshold (0.5 without one) |
| `-oval <v>` | `value` | the value outside the mask |
| `-transfer <v>` | `transfer` | instead, where the mask is v the volume becomes v |
| `-dilate <n>`, `-erode <n>` | `dilate`, `erode` | the mask grown, then shrunk, n times |
| `-BB`, `-crop`, `-boundingbox <n>`; `-crop-crs`, `-BBM`, `-boundingboxm <c> <r> <s>`; `-BBMM`, `-boundingboxmm <six>` | `bounding_box` | crop to the mask's box with these pads |
| `-BBEQ <n>` | `square_box` | crop to a box with as many columns as rows and an odd number of slices |
| `-crop-to-fov`, `-crop-to-fov-mm <c> <r> <s>` | `crop_to_fov`, `crop_to_fov_mm` | crop to a field of view around the mask's centre |
| `-xform <f>`; `-lta_src`, `-src <f>`; `-lta_dst`, `-dst <f>` | `transform`; `transform_src`; `transform_dst` | the mask moved by a transform, in the direction that fits; the grids of its two ends |
| `-lh`, `-rh`; `-no_cerebellum` | `hemisphere`; `cerebellum` | the mask is a segmentation: one hemisphere's labels |
| `-samseg` | `samseg` | the mask is a segmentation of samseg: the brain's labels |
| `-keep_mask_deletion_edits` | `keep_mask_deletion_edits` | the voxels where the mask is 1 become 1 |
| `-bgnoise <scale> <sign>` | `background_noise` | random numbers where the mask is 0 |
| `-no-allow-diff-geom`, `FS_MRIMASK_ALLOW_DIFF_GEOM` | `other_geometry` | a mask on another grid is not resampled |
| `-DEBUG_VOXEL <x> <y> <z>`, `-help`, `-version`, `--version`, `--all-info` | | FreeSurfer's |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

## Defects of FreeSurfer's `mri_mask`

- **FS-269**: the bounding box is one voxel shorter on each axis than its description says, so with a pad of 0 it leaves
  out the mask's last column, row and slice. recon-all's crops rely on it: both modes give FreeSurfer's box for `-BB` and
  its forms, and say so where it leaves out voxels of the mask. `-BBEQ` starts from the whole box by default.
- **FS-1132**: an option without all its values crashes it. An error and the help, exit status 1.
- **FS-1133**: `-BBEQ` crashes when there is no such box. An error, exit status 1.
- **FS-1134**: a file of several transforms that do not follow one another crashes it. An error, exit status 1.
- **FS-1135**: a transform that has no inverse between the two grids: it goes on without a mask, and crashes. An error,
  exit status 1.
