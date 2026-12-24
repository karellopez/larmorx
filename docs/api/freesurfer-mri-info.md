# mri_info (what a volume's header says)

`lx.freesurfer.mri_info` (command line `larmorx freesurfer mri_info`) is FreeSurfer 8.2.0's `mri_info`:
it prints the header of a volume, or answers one question about it. recon-all prints it for `rawavg.mgz`
and `orig.mgz`, and seg2cc asks it whether a segmentation is conformed.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-volumes`, Apache-2.0) in `pip install larmorx`, written from
[`specs/mri_info.md`](../../specs/mri_info.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md)). `implementation="clean-room"` runs it. `"replica"` runs
FreeSurfer's exact replica, the program of a package of its own, `larmorx-freesurfer` (built from `crates-freesurfer/`
until its first release), and `"auto"` (the default) takes the replica where that program is found. Without it
`"replica"` raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

With `upstream_defects="reproduce"` it gives FreeSurfer's exit status, output, messages and files on every
case compared ([the record](../validation/freesurfer-mri-info.md)). By default it differs only where a
defect below is corrected.

**Formats.** The command reads `.mgz`, `.mgh` and `.mgh.gz` volumes, warp fields included, and NIfTI files
(`.nii`, `.nii.gz`, and a pair by its `.hdr` name), with the header FreeSurfer adds to its own; ANALYZE pairs, and bshort
and bfloat slices ([the comparison](../validation/freesurfer-formats.md)); and GCA morphs (`.m3z`, `.m3d`), whose sizes,
spacing and two geometries it prints. **Not there yet:** the formats larmorx's FreeSurfer reader does not know (GIFTI, MINC,
DICOM, AFNI's, SPM's older ones, ...): exit status 1 and a line that says so.

## Python

`lx.freesurfer.mri_info(image, *, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

info = lx.freesurfer.mri_info("mri/orig.mgz")
info.shape            # (256, 256, 256, 1)
info.orientation      # 'LIA'
info.vox2ras          # voxel to scanner coordinates, 4 x 4
info.vox2ras_tkr      # voxel to the coordinates of FreeSurfer's surfaces, 4 x 4
info.command_lines    # the commands that made the file
print(info.report)    # what the command prints without options
```

It returns an `MriInfo`. A file that the command reads is read as it is. Any other image larmorx reads (another
format's file, an image in memory) is first written as a temporary `.mgh` file, its first volume, which the report
then names. A file that cannot be read raises `RuntimeError` with FreeSurfer's message.

The values are read by larmorx in every case, with all their digits; `report` is the text of the implementation chosen.

## Options

`mri_info <volume> [<volume> ...] [options]`, in any order and in upper or lower case. Without a question it
prints the report of each volume. **Only one question is answered**, the first in the order of this table,
except that `--tr`, `--te`, `--fa`, `--fad` and then `--type` or `--ti` are printed together.

| `mri_info` | Python (`MriInfo`) | Answer |
|---|---|---|
| `--dump` | | flip angle (degrees), TR, TE, TI, sizes, determinant, orientation and type, a line each |
| `--tr`, `--te` | `tr`, `te` | ms |
| `--fa`, `--flip_angle`; `--fad` | `flip_angle` | radians; degrees |
| `--is-1mm-iso` | | `yes` when each voxel size is within 0.001 of 1 mm |
| `--conformed` | `conformed` | `yes` for recon-all's grid: coronal, 256³ voxels of 1 mm |
| `--conformed-to-min` | | `yes` when the three voxel sizes are equal and the three counts too |
| `--type` | `data_type` | the voxels' type |
| `--ti` | `ti` | ms (not after `--type`) |
| `--pedir` | `phase_encoding` | the phase-encoding direction, or `UNKNOWN` |
| `--cres`, `--xsize`; `--rres`, `--ysize`; `--sres`, `--zsize` | `voxel_size` | the voxel size of columns, rows, slices |
| `--voxvol` | | the volume of a voxel, mm³ |
| `--ncols`, `--width`; `--nrows`, `--height`; `--nslices`, `--depth`; `--dim` | `shape` | the counts |
| `--res`; `--min-res` | `voxel_size`, `tr` | the voxel sizes and TR; the smallest size |
| `--dof`; `--nframes`; `--mid-frame` | `dof`, `shape` | |
| `--cdc`, `--rdc`, `--sdc`; `--cras` | `vox2ras` | the direction cosines; the centre |
| `--center`; `--p0`; `--det` | `vox2ras` | the RAS of the middle of the grid; of voxel 0 0 0; the determinant |
| `--vox2ras`, `--ras2vox` | `vox2ras` | voxel to scanner RAS, and back |
| `--ras_good` | `ras_good` | 1 when the file holds the volume's place in the scanner |
| `--vox2ras-tkr`, `--ras2vox-tkr`, `--tkr2scanner`, `--scanner2tkr` | `vox2ras_tkr` | the coordinates of FreeSurfer's surfaces |
| `--vox2ras-fsl` | | FSL's scaled voxels |
| `--orientation`, `--ori`; `--slicedirection` | `orientation`, `slice_direction` | |
| `--autoalign`, `--orig_ras2vox` | | the matrices the header can hold |
| `--ctab` | | the colour table in the header, as text |
| `--voxvolsum`, `--entropy`, `--stats`, `--voxel <c> <r> <s>` | | from the voxels: their sum in mm³, their entropy, each frame's least, greatest and mean value, one voxel in every frame |
| `--cmds` | `command_lines` | the commands that made the file |
| `--format` | | the file's format (before every other question) |

| Other options | Effect |
|---|---|
| `--otags <file>` | saves the header's tags to a file and prints them |
| `--o <file>` | writes the answers to a file |
| `--zero-cras` | sets the centre to 0 first |
| `-it`, `--in_type <type>` | reads every volume as that type |
| `--debug`, `--diag-debug` | prints the arguments; the reader's steps, and ten decimals in the report |
| `--help`, `--version`, `--all-info` | FreeSurfer's texts |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `auto` or `clean-room` |

## Examples

```bash
larmorx freesurfer mri_info mri/orig.mgz
larmorx freesurfer mri_info --vox2ras-tkr mri/orig.mgz
larmorx freesurfer mri_info --stats mri/norm.mgz mri/brain.mgz
```

## Defects of FreeSurfer's `mri_info`

- **FS-1146**: `--ysize` and `--zsize` print the column size. Corrected.
- **FS-1147**: `-it` has no effect. Corrected: the volume is read as the type given, and an unknown type is an
  error.
- **FS-1148**: a morph whose extension mixes cases (`.M3z`) crashes it. Corrected.
- **FS-1149**: more than 100 volumes write over other settings. Every volume is reported.
- **FS-1150**: `-it` or `--otags` at the end of the line crashes it. An error, exit status 1.
- **FS-1151**: `--otags` with a file that cannot be made says nothing. An error, exit status 1.
- **FS-1152**: `--ras2vox` of a matrix without an inverse crashes it. An error, exit status 1.
- **FS-1153**: `--stats` counts the voxels of a frame in 32 bits: a wrong mean past 2³¹ voxels. Corrected.
