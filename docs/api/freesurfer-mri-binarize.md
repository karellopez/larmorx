# mri_binarize (a volume as a mask)

`lx.freesurfer.mri_binarize` (command line `larmorx freesurfer mri_binarize`) is FreeSurfer 8.2.0's `mri_binarize`: a
volume becomes a mask, 1 where its intensity is in a range or its label is in a list, and the mask can be merged with
another volume, grown, shrunk, cropped, cleaned of islands and holes; or labels are replaced by others. recon-all's
scripts call it throughout: `mri_nu_correct.mni` for a volume of ones, others for the masks of structures.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-volumes`, Apache-2.0) in `pip install larmorx`, written from
[`specs/mri_binarize.md`](../../specs/mri_binarize.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md)). `implementation="clean-room"` runs it. `"replica"` runs
FreeSurfer's exact replica, the program of a package of its own, `larmorx-freesurfer` (built from `crates-freesurfer/`
until its first release), and `"auto"` (the default) takes the replica where that program is found. Without it
`"replica"` raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

With `upstream_defects="reproduce"` it gives FreeSurfer's exit status, output, messages and files on every case compared
([the record](../validation/freesurfer-binarize.md)). By default it differs only where a defect below is corrected.

Every option is there; `--surf` writes FreeSurfer's own surfaces, `.asc`, `.geo`, `.tri` and `.ico`, `.vtk`, `.stl` and GIFTI (`.gii`); the normals of an `.stl` are those of the triangles written, also after `--surf-smooth` (FS-1748: FreeSurfer writes the ones before the smoothing, and so does `reproduce`). `--fix-vol-topo` counts the surface's parts 64 voxels at
a time where FreeSurfer makes a surface at each of its steps. **Speed.** recon-all's call takes some fifteen times less of the processor's time
than FreeSurfer's, reading and writing included. **Formats.** `.mgz`, `.mgh` and NIfTI files, ANALYZE pairs, COR folders, bshort and bfloat slices ([the
comparison](../validation/freesurfer-formats.md)).

## Python

`lx.freesurfer.mri_binarize(image, output=None, *, minimum=None, maximum=None, min_of_mean=None, max_of_mean=None, top_percent=None, match=(), structures=None, inside=1, outside=0, mask=None, mask_threshold=0.5, merge=None, absolute=False, frame=None, zero_edges=False, dilate=0, erode=0, erode_neighbours="corner", remove_islands=False, fill_holes=False, fix_topology=False, bounding_box=None, replace=None, uint8=False, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

bright = lx.freesurfer.mri_binarize("mri/brain.mgz", minimum=90)
white = lx.freesurfer.mri_binarize("mri/aseg.mgz", "wm-mask.mgz", structures="wm", erode=1)
hippo = lx.freesurfer.mri_binarize("mri/aseg.mgz", match=[17, 53], bounding_box=2)
one_side = lx.freesurfer.mri_binarize("mri/aseg.mgz", replace={41: 2, 42: 3})
```

`image`, `mask` and `merge` are files or images in memory on the same grid. It returns an `Image` of 32-bit integers, or
of bytes with `uint8=True`; with `replace` alone, of the image's type.

## Options

`mri_binarize --i <volume> --o <output> [options]`

| `mri_binarize` | Python | Meaning |
|---|---|---|
| `--i`, `--o` | `image`, `output` | the volume, the file to write |
| `--min`, `--max` | `minimum`, `maximum` | the range, both ends in it |
| `--rmin`, `--rmax`; `--pct` | `min_of_mean`, `max_of_mean`; `top_percent` | its ends as multiples of the mean; the minimum that leaves so many percent |
| `--fdr <q>`, `--fdr-pos`, `--fdr-neg`, `--fdr-abs` | | the threshold of a false discovery rate, for a volume of -log10(p) |
| `--match <v ...>`; `--match-ctab <file> [v ...]` | `match` | labels; those of a colour table but some |
| `--wm`, `--ctx-wm`, `--all-wm`, `--ventricles`, `--wm+vcsf`, `--gm`, `--subcort-gm`, `--scm-lh`, `--scm-rh` | `structures` | the labels of structures |
| `--binval`, `--binvalnot`, `--inv` | `inside`, `outside` | the two values |
| `--mask`, `--mask-thresh`; `--merge` | `mask`, `mask_threshold`; `merge` | where to look; what the voxels out of the range get |
| `--abs`, `--neg`; `--frame`, `--frame-sum`, `--frame-and` | `absolute`; `frame` | the values taken without their sign, or negated; one frame, the frames' sum, all frames |
| `--zero-edges`, `--zero-slice-edges` | `zero_edges` | the outermost voxels, or slices, out |
| `--dilate`; `--erode-face`, `--erode-edge`, `--erode-corner`, `--erode2d`, `--erode-edges` | `dilate`; `erode`, `erode_neighbours` | the mask grown, shrunk |
| `--remove-islands`, `--fill-holes` | `remove_islands`, `fill_holes` | the largest island only; its holes filled |
| `--fix-vol-topo` | `fix_topology` | voxels added until the mask's surface is one sphere |
| `--surf <s>`, `--surf-smooth <n>`, `--reverse` | | the mask's surface, its vertices averaged over their neighbours, its faces turned over |
| `--bb`, `--crop` | `bounding_box` | cropped to the mask with a pad |
| `--replace`, `--replaceonly`, `--no-transitive-replace`; `--replace-nn`, `--replaceonly-nn` | `replace` | labels replaced, one after the other or at once; by the nearest other label |
| `--bincol`; `--uchar` | `uint8` | the columns' numbers in the mask; bytes |
| `--ctab`, `--copy-ctab` | | a colour table kept in the output |
| `--count <file>`, `--no-count`, `--noverbose`, `--debug`, `--checkopts` | | the counts in a file; less or more said |
| `--threads`, `--nthreads` | `n_threads` | threads; without it `OMP_NUM_THREADS`, else 1 |
| `--ohe`, `--crop-around-ras` | | labels as frames of 0 and 1; a box around a point: programs of their own |
| `--dilate-vertex`, `--dilate-vertex-sum` | | the disk around a vertex of a surface, so many edges wide or with so much area (or of another measure): programs of their own |
| `--help`; `--version`, `--all-info` | | FreeSurfer's texts |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

## Defects of FreeSurfer's `mri_binarize`

- **FS-269**: the box of `--bb` ends one voxel early on each axis. With a pad of 0 or less it holds the whole mask.
- **FS-268**, **FS-516**: `--crop-around-ras` gives the axes of some orientations each other's sizes, and applies a
  transform backwards. Each axis gets its own, and the transform its direction.
- **FS-1018**: on more than one thread, voxels can be missed by `--match`. Each is matched as on one thread, in both modes.
- **FS-1019**: `--rmax` prints the minimum as the maximum it sets. The maximum.
- **FS-1020**, **FS-1026**: a false discovery rate that gives no threshold, and a word that is no number, are memory
  contents. An error, exit status 1.
- **FS-1023**: more than 1,000 labels write over other settings. All are kept.
- **FS-1024**: `--dilate-vertex` with too few values prints another option's usage. Its own.
- **FS-982**, **FS-983**: `--dilate-vertex-sum` counts the vertices of all its passes, so that it gives up too early on a small
  surface, and a sum of 0 or below crashes it. The last disk's vertices alone; an error, exit status 1.
- **FS-1025**: a step that gives no volume (`--remove-islands` with `--binval 0`) crashes it. An error, exit status 1.
- **FS-1021**: `--fix-vol-topo` crashes on a mask that is one sphere already. It stays as it is.
- **FS-1022**: `--fix-vol-topo` can lose the mask's first voxel. It is kept as the others.
- **FS-1027**: `--fix-vol-topo` holds on to 1.25 GB of address space at each of its steps, and ends without a file, exit status
  0, or crashes, when there is no more. It holds nothing.
- **FS-495**, **FS-496**: a `--pct` outside 0 to 100 reads other memory. The largest value.
