# mri_segstats (the volumes of a segmentation's labels, and an image's statistics within them)

`lx.freesurfer.mri_segstats` (command line `larmorx freesurfer mri_segstats`) is FreeSurfer 8.2.0's `mri_segstats`: how
many voxels each label of a segmentation has, their volume, and the mean, standard deviation, least and largest value of
an image within them. recon-all makes `aseg.stats` and `wmparc.stats` with it: the numbers that most studies of
FreeSurfer's results are about.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-volumes`, Apache-2.0) in `pip install larmorx`, written from
[`specs/mri_segstats.md`](../../specs/mri_segstats.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md)). `implementation="clean-room"` runs it. `"replica"` runs
FreeSurfer's exact replica, the program of a package of its own, `larmorx-freesurfer` (built from `crates-freesurfer/`
until its first release), and `"auto"` (the default) takes the replica where that program is found. Without it
`"replica"` raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

With `upstream_defects="reproduce"` it gives FreeSurfer's exit status, output, messages and files on every case compared
([the record](../validation/freesurfer-segstats.md)); recon-all's tables of 17 recorded runs are the same in every digit,
in both modes. By default it differs only where a defect below is corrected.

The brain's volumes (`--surf-wm-vol`, `--brain-vol-from-seg`, ...) come from the subject's `stats/brainvol.stats`, which recon-all has written by then; a subject without
it, or `--no-cached`, has them worked out from its surfaces and its segmentation, and the file is written for the next call.

**Speed.** FreeSurfer goes through the volume again for every label, and at each voxel on a label's border through the
3,375 voxels around it. larmorx makes one pass for all labels; a border voxel's share is worked out once, and the sums
around it slide from voxel to voxel. recon-all's `wmparc.stats` takes about half a second instead of more than a minute;
[the record](../validation/freesurfer-segstats.md) has the times on 1, 4 and 8 threads. **Formats.** `.mgz`, `.mgh`,
NIfTI, COR folders, ANALYZE, bshort and bfloat, and a surface's files of one number a vertex (`lh.thickness`, `lh.area`, ...).

## Python

`lx.freesurfer.mri_segstats(segmentation, image=None, output=None, *, partial_volume=None, mask=None, labels=(), exclude=(), colour_table=None, empty=False, replace=None, erode=0, robust_percent=None, scale=None, frame=0, waveforms=False, subject=None, etiv=False, brain_volumes=False, surface_volumes=False, holes=False, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

home = "/usr/local/freesurfer/8.2.0"
stats = lx.freesurfer.mri_segstats(
    "sub-01/mri/aseg.mgz", "sub-01/mri/norm.mgz", partial_volume="sub-01/mri/norm.mgz",
    exclude=[0], colour_table=f"{home}/ASegStatsLUT.txt", subject="sub-01", etiv=True, n_threads=4,
)
print(stats["Left-Hippocampus"].volume, stats.measures["eTIV"])

# the mean signal of each label over time
signal = lx.freesurfer.mri_segstats("labels.nii.gz", "bold.nii.gz", waveforms=True).waveforms
```

It returns a `SegmentationStatistics`: `rows` (a `SegmentStatistics` per label: `label`, `name`, `voxels`, `volume`, and with
an image `mean`, `std`, `min`, `max`), a label's row by its number or name (`stats[17]`), `measures` (the subject's measures by
FreeSurfer's names), `waveforms` (a row per volume of the image, a column per label) and `text`, the summary file. The numbers have the
decimals of FreeSurfer's table.

## Options

| `mri_segstats` | Python | Meaning |
|---|---|---|
| `--seg <file>` | `segmentation` | the labels |
| `--annot <subject> <hemisphere> <name>`; `--slabel <subject> <hemisphere> <label>` | | a surface's areas (an annotation), or one label on it, as the segmentation: the statistics count vertices and their areas |
| `--in <file>`, `--i`; `--frame <n>` | `image`; `frame` | the image, and which of its volumes |
| `--sum <file>`, `--o` | `output` | the summary table |
| `--pv <file>`; `--segborder`, `--no-segborder` | `partial_volume` | volumes corrected for the partial volumes at the labels' borders |
| `--mask <file>`; `--maskthresh`, `--masksign`, `--maskframe`, `--maskinvert`, `--maskerode` | `mask` | only within a mask |
| `--id <label> ...` | `labels` | the labels to report |
| `--excludeid <label> ...`, `--exclude`; `--excl-ctxgmwm` | `exclude` | labels left out (2, 3, 41 and 42) |
| `--ctab <file>`, `--ctab-default` | `colour_table` | the labels' names |
| `--ctab-gca <atlas>` | | the labels of an atlas (`.gca`), with their names in `FreeSurferColorLUT.txt` (FS-1117: a label it lacks is an error) |
| `--empty`, `--nonempty` | `empty` | labels without a voxel too |
| `--replace <a> <b>`, `--replace-file <file>`, `--gtm-default-seg-merge`, `--gtm-default-seg-merge-choroid` | `replace` | labels replaced first |
| `--seg-erode <n>` | `erode` | labels shrunk first |
| `--vox <c> <r> <s>`, `--seg-from-input` | | one voxel as the segmentation; the whole image |
| `--reg <file>`, `--regheader` | | the image put on the segmentation's grid (nearest voxel) |
| `--mul <x>`, `--div <x>`; `--abs`, `--sqr`, `--sqrt` | `scale` | the image's values changed first |
| `--robust <percent>`; `--snr`; `--acc` | `robust_percent` | statistics without the extremes; mean / deviation; the mean times the count |
| `--avgwf <file>`, `--sumwf`, `--avgwfvol`, `--sfavg`; `--avgwf-remove-mean`, `--avgwf-norm-mean <x>` | `waveforms` | each label's mean (or sum) in every volume of the image |
| `--subject <name>`, `--sd <folder>` | `subject` | a subject of recon-all |
| `--etiv`, `--talxfm <file>`, `--etiv-only`, `--old-etiv-only`, `--stiv <x>` | `etiv` | the intracranial volume |
| `--brain-vol-from-seg`, `--subcortgray` | `brain_volumes` | the brain's volumes |
| `--surf-wm-vol`, `--surf-ctx-vol`, `--totalgray`, `--supratent`; `--no-global-stats` | `surface_volumes` | the volumes by the surfaces |
| `--euler` | `holes` | the holes of the surfaces before their topology was fixed |
| `--in-intensity-name`, `--in-intensity-units`, `--brainmask`, `--ctab-out`, `--no-newprint`, `--debug`, `--dontrun`, `--seed`, `--synth`, `--surf`, `--segbase`, `--label-thresh` | | as FreeSurfer's |
| `--xfm2etiv`, `--rescale-by-seg`, `--sum-in`, `--qa-stats` | | programs of their own |
| `--help`, `--version`, `--all-info` | | FreeSurfer's texts |
| `OMP_NUM_THREADS`, `--n-threads` | `n_threads` | the threads: the same numbers for any count |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

## Defects of FreeSurfer's `mri_segstats`

- **FS-1741**: `--reg` and `--regheader` put the image into a volume of the segmentation's type: its values are rounded,
  with a segmentation of bytes also cut at 0 and 255. They stay as they are.
- **FS-1106**: the summary's `MaskInvert` line holds the mask's frame. It says whether the mask was inverted.
- **FS-1107**: `--gtm-default-seg-merge-choroid` leaves labels 62 and 80 unmerged. They are merged.
- **FS-1108**: `--replace-file` counts the replacements before it twice. Once.
- **FS-1116**, **FS-1118**: `--id` with a colour table takes or refuses a label outside the table by memory contents or by the
  answer for the one before. It is refused.
- **FS-1103**: `--mul`, `--div` and `--rescale-by-seg` with a word that is no number use memory contents. An error, exit status 1.
- **FS-1104**, **FS-1111**, **FS-1113**, **FS-1115**: crashes of `--vox` with too few numbers, of files that cannot be written, without a
  subject, without the input. An error, exit status 1 (`--vox`: 255).
- **FS-1105**: messages that name a wrong count of arguments. The right one.
- **FS-1101**, **FS-1102**, **FS-1109**: long names and lists past 1,000 entries are cut or written over other memory. Used whole.
- **FS-469**: at the border of a label below 0, the mean of that label comes from memory contents. Its mean in the window, in both modes.
- **FS-1849**: `--annot` with a `--segbase` below 0 writes a colour table with negative numbers that it cannot read: a crash or a
  message about a badly formed file. An error, exit status 1.
- Kept: label 0's corrected volume also takes from voxels that touch 0 at an edge or corner only.
