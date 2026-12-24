# mri_make_uchar (a volume as bytes, white matter near 110)

`lx.freesurfer.mri_make_uchar` (command line `larmorx freesurfer mri_make_uchar`) is FreeSurfer 8.2.0's
`mri_make_uchar`: it maps a volume to bytes by a straight line that puts white matter near 110. White matter is the
brightest tenth of the voxels within 50 mm of the origin of the Talairach space, which are mostly brain.
`mri_nu_correct.mni`, recon-all's step that makes `nu.mgz`, ends with it.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-volumes`, Apache-2.0) in `pip install larmorx`, written from
[`specs/mri_make_uchar.md`](../../specs/mri_make_uchar.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md)). `implementation="clean-room"` runs it. `"replica"` runs
FreeSurfer's exact replica, the program of a package of its own, `larmorx-freesurfer` (built from `crates-freesurfer/`
until its first release), and `"auto"` (the default) takes the replica where that program is found. Without it
`"replica"` raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

With `upstream_defects="reproduce"` it gives FreeSurfer's exit status, output, messages and files on every case compared
([the record](../validation/freesurfer-make-uchar.md)). By default it differs only where a defect below is corrected.

**Formats.** `.mgz`, `.mgh` and NIfTI files, ANALYZE pairs, COR folders and bshort or bfloat slices are read and written
([the comparison](../validation/freesurfer-formats.md)); a name of another format ends with a line that says so.

## Python

`lx.freesurfer.mri_make_uchar(image, talairach, output=None, *, first_percentile=0.01, wm_percentile=0.9, radius=50.0, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

out = lx.freesurfer.mri_make_uchar("nu_float.mgz", "mri/transforms/talairach.xfm", "nu.mgz")
out.data.dtype        # uint8
```

`image` is a file or an image in memory; `talairach` an `.xfm` or `.lta` file. It returns the volume as an `Image`.

## Options

`mri_make_uchar [options] <volume> <talairach transform> <output>`; only an option's first letter counts, in either case.

| `mri_make_uchar` | Python | Meaning |
|---|---|---|
| `-f <p>` | `first_percentile` | the share of the ball's voxels below the intensity that becomes 255 p (0.01) |
| `-w <p>` | `wm_percentile` | the share below white matter's intensity, which becomes 110 (0.9) |
| `-r <mm>` | `radius` | the ball's radius (50) |
| `-h <file>` | | writes the ball's cumulative histogram as text |
| `-v <volume>` | | writes the ball: the volume's voxels in it, 0 elsewhere |
| `-n`; `-u`, `-?`; `--version`, `--all-info` | | nothing; the usage; FreeSurfer's texts |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

A series is mapped by its first volume; the others are 0, as FreeSurfer's.

## Defects of FreeSurfer's `mri_make_uchar`

- **FS-1127**: without an output's name it computes everything, then crashes. The usage, exit status 1.
- **FS-1128**: `-f`, `-w` or `-r` at the end of the line crashes it. The usage, exit status 1.
- **FS-1129**: a file that cannot be written: exit status 0. Exit status 1.
- **FS-1130**: a volume that is not coronal gets an error message for every voxel, although nothing is computed from what
  the message is about. No message.
- **FS-1131**: a volume that gives no line (all of one value, or an empty ball) becomes 0 everywhere, exit status 0. An
  error, nothing written, exit status 1.
