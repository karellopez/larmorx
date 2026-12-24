# mri_concat (the frames of several volumes in one, and what is made of each voxel's frames)

`lx.freesurfer.mri_concat` (command line `larmorx freesurfer mri_concat`) is FreeSurfer 8.2.0's `mri_concat`: it puts the
frames of volumes one after the other and, when asked, makes one of each voxel's frames: their mean, median, sum,
deviation, extremes, a vote, differences of pairs, a product with a matrix. recon-all's `pctsurfcon` makes the contrast of
grey and white matter with it; group analyses stack their subjects with it.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-volumes`, Apache-2.0) in `pip install larmorx`, written from
[`specs/mri_concat.md`](../../specs/mri_concat.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md)). `implementation="clean-room"` runs it. `"replica"` runs
FreeSurfer's exact replica, the program of a package of its own, `larmorx-freesurfer` (built from `crates-freesurfer/`
until its first release), and `"auto"` (the default) takes the replica where that program is found. Without it
`"replica"` raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

With `upstream_defects="reproduce"` it gives FreeSurfer's exit status, output, messages and files on every case compared
([the record](../validation/freesurfer-concat.md)). By default it differs only where a defect below is corrected, and in the
last bit of `--max-bonfcor`'s logarithm for some counts of frames (GLIBC-07).

**Speed.** In the memory a voxel's frames lie a whole volume apart. FreeSurfer jumps from one to the next for each voxel;
larmorx takes a block of voxels from every frame at once and works on whole rows of them, on as many threads as it is
given: a tenth to a twentieth of FreeSurfer's processor time, reading and writing included. **Formats.** `.mgz`, `.mgh`,
NIfTI, COR folders, ANALYZE, bshort and bfloat, and a surface's files of one number a vertex (`lh.thickness`, `lh.area`, ...).

## Python

`lx.freesurfer.mri_concat(images, output=None, *, reduction=None, pairs=None, matrix=None, weights=None, frame=None, multiply=None, add=None, repeat=None, mask=None, prune=False, keep_datatype=False, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

stack = lx.freesurfer.mri_concat(["sub-01.mgh", "sub-02.mgh", "sub-03.mgh"], "all.mgh")
mean = lx.freesurfer.mri_concat("all.mgh", reduction="mean", n_threads=4)
# recon-all's contrast of white and grey matter, in per cent
contrast = lx.freesurfer.mri_concat(["lh.wm.mgh", "lh.gm.mgh"], pairs="difference-over-mean", multiply=100)
```

It returns an `Image` of `float32` (or of the last image's type with `keep_datatype`).

## Options

`mri_concat [options] <input> ... --o <output>`

| `mri_concat` | Python | Meaning |
|---|---|---|
| `<input>`, `--i <input>`, `--f <list>` | `images` | the inputs; a text file that lists some |
| `--o <file>`; `--keep-datatype` | `output`; `keep_datatype` | the output; its voxels of the last input's type |
| `--mean --median --sum --std --var --max --min` | `reduction` | of each voxel's frames |
| `--max-index`, `--max-index-prune`, `--max-index-add <k>` | `"max-index"` | the frame of the largest value, from 1; 0 where no frame has one; a number added |
| `--conjunct --first-non-zero --combine` | `"conjunction"`, `"first-non-zero"`, `"mean-of-positive"` | the value nearest to 0; the first that is not 0; the mean of those above 0 |
| `--vote`, `--vote-ex0` | `"vote"`, `"vote-without-0"` | the most frequent value and its share |
| `--rms --scm` | `"rms"`, `"correlation"` | the root mean square; the correlation of every voxel with every other |
| `--sort --cumsum --fnorm --norm-mean --norm1` | `reduction` | of every frame |
| `--mean-div-n`, `--mean2`, `--tar1 <dof>`, `--max-bonfcor` | | the sum over the frames' number squared; the correlation of a frame with the next; the largest value less `log10` of the frames' number |
| `--paired-avg --paired-sum --paired-diff --paired-diff-norm --paired-diff-norm1 --paired-diff-norm2` | `pairs` | of frames 1 and 2, 3 and 4, ... |
| `--mtx <file>`, `--gmean <n>`, `--asl` | `matrix` | the frames times a matrix; the mean of `n` groups; label and control frames |
| `--w <file>`, `--wn <file>` | `weights` | a weight for each frame (over their sum) |
| `--in-frame <n>` | `frame` | only this frame of each input |
| `--abs --pos --neg` | | the inputs' signs |
| `--mul <x>`, `--div <x>`; `--add <x>` | `multiply`; `add` | at the end |
| `--rep <n>` | `repeat` | the frames so many times |
| `--mask <file>`; `--prune`, `--no-prune` | `mask`; `prune` | voxels left out; 0 where a frame is 0 |
| `--pca`, `--pca-mask <file>` | | the principal components; their weights and variances in two files beside the output |
| `--ctab <file>` | | the output's colour table |
| `--zconcat <bottom> <top> <n> <output>` | | two slabs of slices one over the other |
| `--no-check`, `--check`; `--debug`, `--rusage <file>`, `--chunk`, `--no-chunk` | | as FreeSurfer's |
| `--help`, `--version`, `--all-info` | | FreeSurfer's texts |
| `OMP_NUM_THREADS`, `--n-threads` | `n_threads` | the threads: the same values for any count |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

## Defects of FreeSurfer's `mri_concat`

- **FS-1742**: `--paired-*` crashes where an earlier step left an odd number of frames. The program's own error, exit status 1.
- **FS-1241**, **FS-1243**: `--no-check` with inputs that do not fit reads and writes past the volumes. An error, exit status 1.
- **FS-1248**: a mask of other dimensions is read at the volume's voxels. An error, exit status 1.
- **FS-480**: `--vote-ex0` counts 0 where it is the largest value too. Zeros are left out.
- **FS-563**: `--tar1` divides by a variance of 0. 0.
- **FS-512**: `--zconcat` copies as many rows as there are columns. Every row.
- **FS-1195** to **FS-1198**, **FS-1194**: `--f` with a name of several words, an empty one, a very long one or lists past 400,000 inputs.
  The whole name; an error where there are too many.
- **FS-1242**: counts of frames past 2,147,483,647 wrap. An error, exit status 1.
- **FS-1244**, **FS-1245**: `--pca`'s two files with a very long name, or `(null)` where the output has no known ending. The output's name.
- **FS-1246**: a message names the matrix's rows instead of its columns. Its columns.
- **FS-1247**: `--zconcat` with a word for the number of slices takes memory contents. An error, exit status 1.
- **FS-1200**: `--rms` of a file cut short crashes. An error, exit status 1.
- **FS-564**, **FS-13**: `--fnorm`, `--tar1` and `--var` of too few frames, `--gmean` below 0: crashes. An error in both modes.
