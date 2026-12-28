# mri_fill (the white matter as two hemispheres)

`lx.freesurfer.mri_fill` (command line `larmorx freesurfer mri_fill`) is FreeSurfer 8.2.0's `mri_fill`: the white matter's
two halves, each filled with a value of its own, from which the surfaces are made. With a segmentation (recon-all's way)
each voxel of white matter goes to the side of the nearest structure of one, the brainstem and the cerebellum go, and of
each side the largest connected part stays, without holes. Without a segmentation the white matter is cut by two planes,
through the corpus callosum and the pons, and each half is filled from a point in it. recon-all runs it once: on `wm.mgz`,
which gives `filled.mgz`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-volumes`, Apache-2.0) in `pip install larmorx`, written from
[`specs/mri_fill.md`](../../specs/mri_fill.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md)). `implementation="clean-room"` runs it. `"replica"` runs
FreeSurfer's exact replica, the program of a package of its own, `larmorx-freesurfer` (built from `crates-freesurfer/`
until its first release), and `"auto"` (the default) takes the replica where that program is found. Without it
`"replica"` raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

With `upstream_defects="reproduce"` it gives FreeSurfer's exit status, output, messages and files on every case compared ([the record](../validation/freesurfer-fill.md)). By default it differs only where a defect below is
corrected.

Every option is there. **With an atlas** (`-atlas`, no call of recon-all) a head took 4.8 seconds instead of FreeSurfer's 69, with a quarter of its
memory (238 against 916 MB; one thread, a first measurement on a busy machine). **Without a
segmentation** (no call of recon-all or fMRIPrep) a head takes 1.3 seconds of the processor's time instead of FreeSurfer's 27, and one seeded volume in about two thousand is cut through the pons elsewhere
than FreeSurfer cuts it; with one, a voxel of the corpus callosum that lies as far from both sides, but for the last bit, went
to the other side once in two thousand volumes.

**A `wm.mgz` that other software wrote** (nibabel, for example, after an edit by hand) no longer names the transform to
Talairach space, as `aseg.presurf.mgz` does. FreeSurfer's program then ends with `free(): double free detected`, exit status
134, in recon-all's own call. Here the fill goes on, and a notice names FS-60.

**Speed.** recon-all's call takes some 2 seconds on one thread, FreeSurfer's 35 to 50. FreeSurfer makes the whole volume in
Talairach space, two distances and a diagram over the whole head; here only what the steps ask for is made: the voxels between
the two sides, one plane, the distances as far as the corpus callosum, the diagram as far as white matter reaches. It uses
several threads (`n_threads`, `OMP_NUM_THREADS`), with one answer for any number of them. **Formats.** `.mgz`, `.mgh` and
NIfTI files, ANALYZE pairs, COR folders, bshort and bfloat slices.

## Python

`lx.freesurfer.mri_fill(white_matter, output=None, *, segmentation=None, transform=None, right_value=127, left_value=255, hemisphere=None, corpus_callosum=None, pons=None, colour_table=None, planes_file=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

# recon-all's call
filled = lx.freesurfer.mri_fill(
    "mri/wm.mgz", "filled.mgz", segmentation="mri/aseg.presurf.mgz", transform="mri/transforms/talairach.lta"
)
left = filled.data == 255
```

`white_matter` and `segmentation` are files or images in memory, on one grid. It returns the fill as an `Image` of bytes.

## Options

`mri_fill [options] <input volume> <output volume>`

| `mri_fill` | Python | Meaning |
|---|---|---|
| `-segmentation <v>` | `segmentation` | the structures' labels |
| `-xform <t>` | `transform` | the transform to Talairach space |
| `-rval <n>`, `-lval <n>` | `right_value`, `left_value` | the sides' values (127, 255) |
| `-lhonly`, `-rhonly` | `hemisphere` | the only side to fill |
| `-C <x> <y> <z>`, `-P <x> <y> <z>` | `corpus_callosum`, `pons` | points for the planes, Talairach mm |
| `-CV <c> <r> <s>`, `-PV <c> <r> <s>` | | the same as voxels |
| `-ctab <file>` | `colour_table` | the colour table that the output holds |
| `-A <file>`, `-L <file>` | `planes_file` (`-A`) | the planes' places |
| `-lh`, `-rh <x> <y> <z>`; `-lhv`, `-rhv <c> <r> <s>` | | where a side's fill starts |
| `-findlhv`, `-findrhv`; `-fillonly` | | a start with white matter all around; one side's fill alone |
| `-T <n>` | | the most zeros around a hole that is filled (1) |
| `-ccmask` | | the pons searched everywhere, not only below the corpus callosum |
| `-F <n>` | | the volume with the planes at this value, as `planes.mgz` |
| `-D` | | the planes' numbers added to `cc.log` and `pons.log` |
| `-auto-man <v> <v> <file>`, `-no-auto-man` | | the edits between two volumes made again on the fill |
| `-pointset <in> <out> <points> ...` | | lines between points set to 0: a program of its own |
| `-topofix <v>` | | voxels taken out of the white matter so that the sides' surfaces have fewer holes, by the intensities of `<v>` |
| `-atlas <atlas> <subject>` | | the ventricles found with an atlas that FreeSurfer does not ship and the subject's own transform, and filled |
| `-fillven <n>`, `-debug_voxel <x> <y> <z>` | | nothing |
| `--help`, `--usage`, `-?`; `--version`, `--all-info` | | FreeSurfer's texts |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

## Defects of FreeSurfer's `mri_fill`

- **FS-1291, FS-1300**: voxels past the ends of rows, rows and slices that a volume does not have: other voxels of the
  memory, or a crash. The volume's own voxels alone.
- **FS-1292**: an option without its values crashes it, or it goes on without them. An error, exit status 1.
- **FS-1293**: voxels below 0.5 mm, or of 15 mm and more: memory that is not its own. An error, in both modes.
- **FS-1295**: `-D` whose file cannot be opened crashes it. An error, exit status 1.
- **FS-1296**: fillings that count voxels and change none, so that it never ends (one value, or two that differ by 1, for
  sides that overlap): an error, in both modes. `-T` of 27 or more ends, with the matter's whole box filled.
- **FS-1298**: a step that gives no volume crashes it. An error, exit status 1.
- **FS-1299**: an output that cannot be written: exit status 0. Exit status 1.
- **FS-1850**: `-topofix` with intensities of another extent than the fill's: other voxels' values, or a crash. An error, in
  both modes.
- **FS-1301**: `-lhonly` and `-rhonly` without a segmentation always crash. The other side is filled.
- **FS-1302**: a fill from a seed outside the volume: another voxel's, or a crash. An error, exit status 1.
- **FS-53**: a volume of several frames crashes it. The first frame.
- **FS-60**: a segmentation that names a transform crashes it when the white matter names none. The fill goes on.
- **FS-1297**: without a segmentation, a side that touches itself by an edge or a corner is mended along the columns and the
  rows alone: such places along the slices stay in the fill, and the surface made from it touches itself there. They are
  looked for along the slices too (after the columns and the rows).
- Kept: the pons searched again in the input's own space (FS-1294).
