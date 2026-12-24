# AntsN4BiasFieldCorrectionFs (a volume without its slow variation of intensity)

`lx.freesurfer.ants_n4_bias_field_correction_fs` (command line `larmorx freesurfer AntsN4BiasFieldCorrectionFs`) is
FreeSurfer 8.2.0's `AntsN4BiasFieldCorrectionFs`: it takes the slow variation of intensity that an MR coil leaves out of
a head, by the N4 method (Tustison et al., IEEE TMI 29(6), 2010). It is the first and the longest program of
`mri_nu_correct.mni`, recon-all's step that makes `orig_nu.mgz` and `nu.mgz`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-volumes`, Apache-2.0) in `pip install larmorx`, written from
[`specs/AntsN4BiasFieldCorrectionFs.md`](../../specs/AntsN4BiasFieldCorrectionFs.md) and runs of FreeSurfer's program
only ([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md)), around larmorx's own N4 filter, the one of
[`lx.ants.n4_bias_field_correction`](ants-n4.md) (a port of ITK's, Apache-2.0). `implementation="clean-room"` runs it.
`"replica"` runs FreeSurfer's exact replica, the program of a package of its own, `larmorx-freesurfer` (built from
`crates-freesurfer/` until its first release), and `"auto"` (the default) takes the replica where that program is found.
Without it `"replica"` raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

With `upstream_defects="reproduce"` it gives FreeSurfer's exit status, output, messages and files byte for byte on every
case compared ([the record](../validation/freesurfer-ants-n4.md)), recon-all's call on six heads among them. FreeSurfer
has ITK 4.13.2 inside and larmorx's filter follows ITK 5.4.5: on everything compared the two compute the same.
By default the logarithm and the exponential are correctly rounded instead of the C library's, which changes a voxel of a
head here and there by 1 of 255; and the defects below are corrected.

**Speed.** recon-all's call on a head takes some 40 times less of the processor's time than FreeSurfer's, on one thread;
[the record](../validation/freesurfer-ants-n4.md) has the figures. **Formats.** `.mgz`, `.mgh` and NIfTI files, ANALYZE pairs, COR folders, bshort and bfloat slices ([the
comparison](../validation/freesurfer-formats.md)).

## Python

`lx.freesurfer.ants_n4_bias_field_correction_fs(image, output=None, *, mask=None, shrink=4, iterations=(50, 50, 50, 50), dtype="float", replace_zeros=None, rescale=None, rescale_only=False, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

# recon-all's call
nu0 = lx.freesurfer.ants_n4_bias_field_correction_fs("mri/orig.mgz", "nu0.mgz", dtype="uchar", n_threads=4)
# white matter's mean brought to 110 afterwards
wm = lx.freesurfer.ants_n4_bias_field_correction_fs("mri/orig.mgz", rescale=(110, "mri/aseg.mgz", [2, 41]))
```

`image`, `mask` and the segmentation are files or images in memory. It returns the volume as an `Image`.

## Options

`AntsN4BiasFieldCorrectionFs -i <volume> -o <output> [options]`

| `AntsN4BiasFieldCorrectionFs` | Python | Meaning |
|---|---|---|
| `-i`, `--input`; `-o`, `--output` | `image`, `output` | the volume; the file to write |
| `-m`, `--mask` | `mask` | the voxels above 0 of this volume are used to find the variation; it is taken out everywhere |
| `-s`, `--shrink` | `shrink` | the work is done on every n-th voxel of each axis (4) |
| `-t`, `--iters` | `iterations` | the iterations of each fitting level (50 50 50 50) |
| `-d`, `--dtype` | `dtype` | the output's type: `float` (default), `uchar`, `int` |
| `-r`, `--replace-zeros` | `replace_zeros` | offset, scale, remask: voxels of 0 or less become noise first, and 0 again last when remask is not 0 |
| `-c`, `--rescale` | `rescale` | target, segmentation, labels: last, the volume scaled so that these labels have this mean |
| `--rescale-only` | `rescale_only` | only that |
| `-e`, `--threads-nondetermistic` | `n_threads` | threads; without it `OMP_NUM_THREADS`, else 1 |
| `-h`, `--help`; `--version`, `--all-info` | | FreeSurfer's texts |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

The volume must have one frame, and more than one voxel along each axis after the shrink. The orientation in its header
plays no part.

## Defects of FreeSurfer's `AntsN4BiasFieldCorrectionFs`

- **FS-1328**: a volume or mask that cannot be read crashes it after the message, and with `--rescale-only` such a mask is
  not used, without a word. An error, exit status 1.
- **FS-1329**: with `--rescale` and a mask the voxels outside the mask, 0 until then, get the scaled values. They stay 0.
- **FS-1330**: what ITK refuses (a mask on another grid, a first level of 0 iterations, an axis of 1 voxel after the
  shrink, a voxel size of 0) ends it with an abort. ITK's message as an error, exit status 1.
- **FS-1331**: a negative number of iterations is taken as about 4.3 billion. An error, exit status 1.
- **FS-1332**: with more than one thread the output changes with their number. Any number gives the output of one, with
  `reproduce` too.
- **FS-1335**: voxels of 0 or less have no logarithm; ITK takes the 0 as it is, as if it were the logarithm of 1. Kept in
  both modes, until its effect on recon-all's later steps is measured. The background of an ordinary head is 0 (41 to 75 %
  of the voxels used on the six recorded ones), so that this alone gives no notice: one is given when more than one in a
  hundred of a mask's voxels is 0 or less, or, without a mask, when as many voxels are below 0. (`lx.ants.n4_bias_field_correction`
  leaves such voxels out: ANTS-40.)
- **ANTS-38**, **ANTS-39**: the two defects of ITK's histogram ([ants-n4.md](ants-n4.md)), corrected by default.
