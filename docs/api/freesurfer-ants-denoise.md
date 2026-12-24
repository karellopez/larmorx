# AntsDenoiseImageFs (a volume denoised)

`lx.freesurfer.ants_denoise_image_fs` (command line `larmorx freesurfer AntsDenoiseImageFs`) is FreeSurfer 8.2.0's
`AntsDenoiseImageFs`: every voxel becomes a mean of the patches around it that look like its own, by the adaptive
non-local means filter of Manjón et al. (JMRI 31:192-203, 2010). recon-all runs it on `brain.mgz` and gives
`antsdn.brain.mgz` to the programs that place the surfaces.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-volumes`, Apache-2.0) in `pip install larmorx`, written from
[`specs/AntsDenoiseImageFs.md`](../../specs/AntsDenoiseImageFs.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md)), around larmorx's own filter, the one of
[`lx.ants.denoise_image`](ants-denoise.md) (a port of the ITK module's, Apache-2.0). `implementation="clean-room"` runs it. `"replica"` runs FreeSurfer's exact replica, the program of a package of its own,
`larmorx-freesurfer` (built from `crates-freesurfer/` until its first release), and `"auto"` (the default) takes the
replica where that program is found. Without it `"replica"` raises `larmorx.ReplicaNotFoundError` in Python and ends the
command with exit status 127.

With `upstream_defects="reproduce"` it gives FreeSurfer's exit status, output, messages and files byte for byte on every
case compared ([the record](../validation/freesurfer-ants-denoise.md)), and by default too on recon-all's call on six
heads. By default the exponential is correctly rounded instead of the C library's, which can change the last digits of a
volume of floats; and the defects below are corrected.

**Speed.** recon-all's call takes some three times less of the processor's time than FreeSurfer's, and the filter runs on
as many threads as it is given; [the record](../validation/freesurfer-ants-denoise.md) has the figures. **Formats.** `.mgz`, `.mgh` and NIfTI files, ANALYZE pairs, COR folders, bshort and bfloat slices ([the
comparison](../validation/freesurfer-formats.md)).

## Python

`lx.freesurfer.ants_denoise_image_fs(image, output=None, *, rician=False, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

out = lx.freesurfer.ants_denoise_image_fs("mri/brain.mgz", "antsdn.brain.mgz", n_threads=4)
```

`image` is a file or an image in memory, of one or more frames, each denoised by itself. The result has its type.

## Options

`AntsDenoiseImageFs -i <volume> -o <output> [--rician]`

| `AntsDenoiseImageFs` | Python | Meaning |
|---|---|---|
| `-i`, `--input`; `-o`, `--output` | `image`, `output` | the volume; the file to write |
| `--rician` | `rician` | the noise is Rician (without it: Gaussian) |
| `OMP_NUM_THREADS`, `--n-threads` | `n_threads` | threads (1); the result does not depend on them |
| `-h`, `--help`; `--version`, `--all-info` | | FreeSurfer's texts |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

## Defects of FreeSurfer's `AntsDenoiseImageFs`

- **FS-1333**: a volume that cannot be read crashes it after the message. An error, exit status 1.
- **FS-1334**: an output that cannot be written: exit status 0. The writer's exit status.
- **FS-1330**: a voxel size of 0 ends it with an abort. ITK's message as an error, exit status 1.
- **ANTS-43**, **ANTS-14**: with `--rician`, the correction at a high signal-to-noise ratio, and with voxels of micrometres
  the smoothing of the noise, overflow in ITK ([ants-denoise.md](ants-denoise.md)). Computed without the
  overflow.
