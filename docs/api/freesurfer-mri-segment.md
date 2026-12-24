# mri_segment (the white matter of a normalised head)

`lx.freesurfer.mri_segment` (command line `larmorx freesurfer mri_segment`) is FreeSurfer 8.2.0's `mri_segment`: it finds
the white matter of a brain that `mri_normalize` has made even. Voxels are white, or not, by their intensity; those
between are decided by the histogram around them, then by the plane through them along which the intensities change
least, and at the border by the two tissues around it. Strands of single voxels are taken out and thin sheets of white
matter thickened. recon-all runs it once: on `antsdn.brain.mgz`, which gives `wm.seg.mgz`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-volumes`, Apache-2.0) in `pip install larmorx`, written from
[`specs/mri_segment.md`](../../specs/mri_segment.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md)). `implementation="clean-room"` runs it. `"replica"` runs
FreeSurfer's exact replica, the program of a package of its own, `larmorx-freesurfer` (built from `crates-freesurfer/`
until its first release), and `"auto"` (the default) takes the replica where that program is found. Without it
`"replica"` raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

With `upstream_defects="reproduce"` it gives FreeSurfer's exit status, output, messages and files on every case compared
([the record](../validation/freesurfer-segment.md)). By default it differs only where a defect below is corrected.

**Not complete yet:** `-wlo nan` (a limit that is no number) gives other voxels than FreeSurfer's.

**Speed.** recon-all's call takes some 4 seconds on one thread, FreeSurfer's some 40. Most of FreeSurfer's time goes into a
histogram made anew around each of 390,000 undecided voxels; here the window slides from one to the next. It uses several
threads (`n_threads`, `OMP_NUM_THREADS`), with one answer for any number of them. **Formats.** `.mgz`, `.mgh` and NIfTI
files, ANALYZE pairs, COR folders, bshort and bfloat slices.

## Python

`lx.freesurfer.mri_segment(image, output=None, *, scan=None, window_mm=None, wm_low=None, wm_high=None, gray_low=None, gray_high=None, automatic=True, border_passes=1, thicken=True, strand_thickness=4, strands=20, remove_strands=True, fill_basal_ganglia=False, fill_ventricles=False, keep_edits=False, statistics_file=None, implementation="auto", rounding="auto", upstream_defects="fix", n_threads=1)`

```python
import larmorx as lx

# recon-all's call
wm = lx.freesurfer.mri_segment(
    "mri/antsdn.brain.mgz", "wm.seg.mgz", scan="mprage", window_mm=13, statistics_file="segment.dat"
)
```

`image` is a file or an image in memory; one that is not of bytes becomes bytes first. It returns the segmentation as an
`Image` of bytes: the white matter's intensities, 0 elsewhere, 230 and 255 in voxels that were added.

## Options

`mri_segment [options] <input volume> <output volume>`

| `mri_segment` | Python | Meaning |
|---|---|---|
| `-mprage`, `-mgh_mprage`; `-washu_mprage` | `scan="mprage"`, `"washu-mprage"` | limits for these scans |
| `-wsizemm <mm>`; `-w <n>` | `window_mm` | the windows' width in mm, or in voxels (11) |
| `-wm_low`, `-wlo`; `-wm_hi`, `-whi`; `-gray_low`, `-glo`; `-gray_hi`, `-ghi` | `wm_low`, `wm_high`, `gray_low`, `gray_high` | the tissues' limits |
| `-auto`, `-noauto` | `automatic=False` | whether the head's own statistics set the limits |
| `-wm_low_factor <f>` | | the least white matter between the two tissues' means |
| `-n <n>` | `border_passes` | how often the border's voxels are decided again (1) |
| `-thicken <n>`; `-thickenonly` | `thicken=False` (`-thicken 0`) | whether thin sheets are thickened; the strands' removal alone |
| `-t <mm>`, `-nseg <n>` | `strand_thickness`, `strands` | how thin, and how many of the largest (4, 20) |
| `-no1d_remove` | `remove_strands=False` | strands of single voxels stay |
| `-fillbg`, `-fill_bg`; `-fillv`, `-fill_ventricles` | `fill_basal_ganglia`, `fill_ventricles` | join these structures |
| `-keep` | `keep_edits=True` | the voxels of 255 and 1 of the output's file, as it is before, are kept |
| `-dat <file>` | `statistics_file` | the statistics' file (the command: `segment.dat` in the working folder) |
| `-seg <v> <Qwm> <Qctx> <n> <n>` | | the undecided voxels from a segmentation; writes `wm.pdf.dat` and `ctx.pdf.dat` |
| `-polvwsize <n>`, `-polvlen <mm>` | | the plane's window (5) and the length of the line across it (3) |
| `-b <sigma>` | | the smoothing before the direction of the brightness is looked at (0.25) |
| `-min-wm-mask <v>` | | nothing (FS-1224) |
| `-slope`, `-pslope`, `-nslope`, `-v`, `-p`, `-x`, `-log`, `-debug_voxel`, `-diag_no` | | nothing |
| `--help`, `--usage`, `-u`, `-?`; `--version`, `--all-info` | | FreeSurfer's texts |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

## Defects of FreeSurfer's `mri_segment`

- **FS-1216, FS-1217, FS-1218**: `-polvlen` above 24.75, `-polvwsize` even, negative or above 15: memory that is not its
  own. An error, exit status 252.
- **FS-1219**: an option without its values crashes it. An error and the help, exit status 1.
- **FS-1220**: `-b <sigma>` reads its number from the option's own name: 0. The number given.
- **FS-1221**: `-seg` reads `aseg.presurf.mgz` of the working folder whatever it names. The file named.
- **FS-1222, FS-1223**: a segmentation or mask of other dimensions: an error, exit status 252, in both modes.
- **FS-1226**: an output that cannot be written: exit status 0. Exit status 1.
- **FS-1227**: `-fillv` where there is no ventricle crashes it. Nothing is added.
- **FS-1228**: `-fillbg` and `-fillv` on a volume whose slices are not coronal: points it never computed. An error.
- **FS-1231**: `-seg` whose segmentation keeps no white matter: memory contents. An error, exit status 252.
- **FS-575**: `-seg` with a dilation below 1 crashes it. An error, exit status 252.
- **GLIBC-07**: the C library's `expf` is not always the nearest number: at most a few voxels of a head.
- Kept: `-min-wm-mask` changes nothing (FS-1224); `--VERSION` has no version in its text (FS-1229); `-thickenonly` only
  takes strands out (FS-1230); `-wm_low_factor` means one thing with `-seg` and the opposite without (FS-1232).
