<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_diff.toml: edit that. -->
# mri_diff (whether two volumes, or two morphs, differ)

`lx.freesurfer.mri_diff` (command line `larmorx freesurfer mri_diff`) is FreeSurfer 8.2.0's `mri_diff`. Compares two volumes, their headers and every voxel, or two morphs, and says in what they differ.

The checks are made in turn: the size, the voxels' sides, the scan's parameters, the place in the scanner, the type of the voxels, their values, the orientation. The first difference
ends the comparison unless `no_exit_on_diff` is given. Two volumes that differ are an answer and no failure: `status` says it. recon-all's scripts use it to see
whether a step changed anything.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-longitudinal.md).

It has **a clean room** too (`crates/larmorx-fs-volumes`, Apache-2.0), in `pip install larmorx`, written from
[`specs/freesurfer-longitudinal.md`](../../specs/freesurfer-longitudinal.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md); [the record](../validation/freesurfer-small-volumes.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its answers, its files and its status are FreeSurfer's; by default it differs only where a defect below is corrected (the largest difference is the largest without its sign).
A sum of squares is added in FreeSurfer's order, whatever the threads.

## Python

`lx.freesurfer.mri_diff(first, second, *, notallow_res=False, notallow_acq=False, notallow_geo=False, notallow_prec=False, notallow_pix=False, notallow_ori=False, qa=False, pix_only=False, count=False, no_exit_on_diff=False, thresh=None, count_thresh=None, res_thresh=None, geo_thresh=None, absdiff=None, diffabs=False, diffpct=False, rss=False, ssd=False, rms=False, diff_imag=False, log_file=False, diff=False, avg_diff=False, suspicious=False, segdiff=None, diff_ctab=False, verbose=False, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_diff("norm.mgz", "norm.new.mgz")
r.status                                                                # 0: the same volume
r = lx.freesurfer.mri_diff("a.mgz", "b.mgz", pix_only=True, ssd=True, diff=True)
r.diff                                                                  # the difference, in memory
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriDiffResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `log_file` | `str` or `Path` or `None` | What was compared, where and when, and the last difference; not written where nothing differs. |
| `diff` | `Image` or `Path` or `None` | The difference at every voxel. |
| `avg_diff` | `str` or `Path` or `None` | Its mean, a number. |
| `suspicious` | `Image` or `Path` or `None` | The first volume, with 999 where the two differ. |
| `segdiff` | `Image` or `Path` or `None` | A label, and where each volume has it: 3 in both, 1 in the first, 2 in the second. The label -1: the first one's value where the two differ. |
| `status` | `int` | 0 where nothing differs, else the last difference met: 101 the size, 102 the voxels' sides, 103 the scan's parameters, 104 the place, 105 the type, 106 the values, 107 the orientation, 201 two morphs, 202 the colour tables. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_diff [options] <first> <second>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_diff` | Python | Meaning |
|---|---|---|
| `--notallow-res` | `notallow_res=True` | The voxels' sides may differ. |
| `--notallow-acq` | `notallow_acq=True` | The scan's parameters may. |
| `--notallow-geo` | `notallow_geo=True` | The place in the scanner may. |
| `--notallow-prec` | `notallow_prec=True` | The type of the voxels may. |
| `--notallow-pix` | `notallow_pix=True` | The values may. |
| `--notallow-ori` | `notallow_ori=True` | The orientation may. |
| `--qa` | `qa=True` | Neither the values nor the place are compared. |
| `--pix-only`, `--pixonly`, `--po` | `pix_only=True` | Only the values are compared. |
| `--count` | `count=True` | The values are compared (after `qa`). |
| `--no-exit-on-diff`, `--no-exit-on-error` | `no_exit_on_diff=True` | Every check is made, whatever the ones before found. |
| `--thresh` | `thresh` | Values nearer than this do not differ (0). |
| `--count-thresh` | `count_thresh` | As many values may differ (0). |
| `--res-thresh` | `res_thresh` | The voxels' sides may differ by this, in mm (0). |
| `--geo-thresh` | `geo_thresh` | Each number of the matrix to the scanner's coordinates may, or of a morph's affine matrix (0). |
| `--absdiff`; `--no-absdiff` | `absdiff=True`; `False` | The differences without their sign (they are). |
| `--diffabs` | `diffabs=True` | The difference between the values without their signs. |
| `--diffpct` | `diffpct=True` | The difference in percent of the two values' mean. |
| `--rss` | `rss=True` | `diff` holds the root of the squares' sum over the frames. |
| `--ssd` | `ssd=True` | Says the sum of the squared differences. |
| `--rms` | `rms=True` | Says the root of their mean, over the values that are 0 in neither. |
| `--diff-imag` | `diff_imag=True` | Of complex volumes the imaginary parts. |
| `--log`, `--diff-file` | `log_file` | What was compared, where and when, and the last difference; not written where nothing differs. `True`: in memory. |
| `--diff` | `diff` | The difference at every voxel. `True`: in memory. |
| `--avg-diff` | `avg_diff` | Its mean, a number. `True`: in memory. |
| `--diff_label_suspicious` | `suspicious` | The first volume, with 999 where the two differ. `True`: in memory. |
| `--segdiff` | `segdiff` | A label, and where each volume has it: 3 in both, 1 in the first, 2 in the second. The label -1: the first one's value where the two differ. With a file's name as one value more it is written there, else it comes back in memory. |
| `--diff-ctab` | `diff_ctab=True` | The colour tables the two carry are compared too. |
| `--verbose` | `verbose=True` | Says every value that differs, or every node of a morph. |
| `<first>` | `first` | A volume, or a morph (`.m3z`). |
| `<second>` | `second` | The one it is compared with. |
| `--v1`, `--v2` | | The two arguments. |
| `--merge-edits` | | A volume written from three others and no comparison: on the command line. |
| `--notallow-type`, `--rgb-thresh` | | FreeSurfer's program does nothing with them. |
| `--checkopts`, `--nocheckopts`, `--debug`, `--help`, `--version` | | For the command line. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_diff`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-2088**: mri_concatenate_lta (a .xfm output), mri_map_cpdat, mri_fuse_segmentations, mri_compile_edits and mri_diff end as if an output had been written that could not be (status 0, or a crash for some of their text files); larmorx ends with status 1 (reproduce: FreeSurfer's end), noted.
- **FS-2098**: mri_diff decides by the largest signed difference with --no-absdiff and --diffpct, and always starts from the first voxel's plain one: a volume that is smaller everywhere counts as the same (status 0); larmorx decides by the largest without the sign by default (reproduce: FreeSurfer's), noted.
- **FS-2100**: mri_diff --avg-diff counts the values in 32 bits: a wrong mean (even of the wrong sign) for more than 2,147,483,647 values; larmorx counts them whole by default (reproduce: FreeSurfer's), noted.
- **FS-2101**: mri_diff of two morphs (.m3z) of which one cannot be read crashes (status 139) after the reader's message; larmorx ends with status 1 (reproduce: status 139), noted.
- **FS-2102**: mri_diff --merge-edits of volumes of different sizes takes other voxels, or memory outside the smaller one; larmorx ends with a clear error, status 1 (reproduce: FreeSurfer's voxels where they are inside the volume), noted.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
