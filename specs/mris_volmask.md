# `mris_volmask` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-19; track G relay 4, 2026-12-22). Written by the replica's author as the
spec writer: behaviour, conventions and messages, for the clean room (`larmorx-fs-cortex`), which works from
this file, the library modules' specs (`specs/freesurfer-surfio.md` for surfaces, `freesurfer-io.md` for
volumes and colour tables, `freesurfer-mri.md` for geometry, `freesurfer-core.md` for the version options and
the help) and black-box runs of the official program only.

The program labels every voxel of a volume by where it lies between the surfaces of the two
hemispheres: inside a white surface (white matter), between the white and the pial surface (the cortical
ribbon), or outside. A voxel counts by its centre alone. recon-all writes `ribbon.mgz`, `lh.ribbon.mgz` and
`rh.ribbon.mgz` with it.

Conventions: "standard output" unless said otherwise; it is a pipe's or a file's buffer, flushed after the
lines marked (flushed) and before every message on standard error of §2 (a crash loses what came after the
last flush). `%2.2f` is C's format.

## 1. The command line

`mris_volmask [options] <subject>`.

1. The version options (`freesurfer-core.md` §13); only those: status 0.
2. Without `SUBJECTS_DIR` in the environment: `FSENVgetSUBJECTS_DIR: SUBJECTS_DIR not defined`, and it is empty.
3. No argument: the help, status 0.
4. The options, each compared exactly, while the next argument starts with `--`:

| option | effect | default |
|---|---|---|
| `--surf_white <name>`, `--surf_pial <name>` | the surfaces' names after `lh.` and `rh.` | `white`, `pial` |
| `--aseg_name <name>` | the volume `mri/<name>.mgz` | `aseg` |
| `--out_root <name>` | the outputs' name | `ribbon` |
| `--label_background <n>` | the label outside | 0 |
| `--label_left_white`, `--label_left_ribbon`, `--label_right_white`, `--label_right_ribbon <n>` | the labels | 20, 10, 120, 110 |
| `--cap_distance <x>` | the largest distance measured, in voxels | 3 |
| `--save_distance` | write the four signed distances (§4) | |
| `--save_ribbon` | write each hemisphere's ribbon (§5) | |
| `--edit_aseg` | §6 instead of §4 and §5 | |
| `--lh-only`, `--rh-only` | one hemisphere | both |
| `--parallel` | the surfaces at once | one after the other |
| `--sd <dir>` | the subjects' folder | `SUBJECTS_DIR` |
| `--verbose` | times and more messages (§7) | |
| `--help`, `--usage` | print the help; the rest is still read, then status 0 | |

   Anything else that starts with `--`: ` !!! unknown option <name> ` (the name without its dashes; a blank
   follows it), an empty line, ` currently available command-line arguments are `, the help, ` `, ` ---- `, ` this application
   will now exit`, status 1.
5. The first argument that does not start with `--` is the subject; the arguments after it are not looked
   at (an option there has no effect).

Values: a number is read as C's `atoi` or `atof` reads it. Labels outside 0 to 255: FS-1902. A limit not above
0: FS-1903. A missing value: FS-1904. No subject: FS-1907. Both `--lh-only` and `--rh-only`: FS-1699.

## 2. The inputs

- An empty subjects' folder: `SUBJECTS_DIR not found. Use --sd <dir>, or set SUBJECTS_DIR` on standard error,
  status 1. Else `SUBJECTS_DIR is <dir>` (flushed), `loading input data...`.
- Per hemisphere asked for, left first: `Loading <dir>/<subject>/surf/<hemi>.<white name>`, the surface read;
  the same for the pial one. When the determinant of the **white** surface's own voxel-to-RAS matrix (its volume
  geometry; the default geometry's when it has none) is above 0: `INFO: <hemi> surf vg vox2ras determinant is > 0
  so reversing face order`, and both surfaces' faces are turned round: the first and the last corner of each face change
  places, the middle one stays (it shows in `--edit_aseg`, whose fillings begin at a face's first corner).
- `Loading <dir>/<subject>/mri/<aseg name>.mgz`, the volume read: it gives the voxel grid and the outputs'
  header; its values matter for §6 only.
- What cannot be read: after the reader's own messages, on standard error ` Exception caught while processing
  input files ` and a line that says what (`failed to read left white surface <path>`, `... left pial ...`, `... right
  ...`, `failed to read template mri <path>`; FreeSurfer prints `std::exception`: FS-1905), status 1.
- The library's own messages name the program `(null)`.

## 3. A voxel's distance and side

Each surface's vertices are taken to the volume's voxels: the tkregister RAS of the file to scanner RAS with the
surface's own volume geometry when it is valid, else with the volume's; then to the volume's voxels: one `float` matrix (the volume's
RAS-to-voxel matrix times the other) times `(x, y, z, 1)` (`specs/freesurfer-io.md` §87's `float` product), each coordinate kept as a
`float`. A voxel's place is its index (its centre). All that follows is in `double` on these `float`s.

**Distance.** The distance in voxel units from the voxel's centre to the nearest point of any face, stored as a
`float`; a voxel farther than the limit from every face has the limit itself. The squared distance is Eberly's (*Distance between point
and triangle in 3D*: the quadratic in the two edge parameters from the face's first corner, its seven regions), 0 when it comes out below 0, then
the square root; a face counts when its distance is below the `float` stored so far. **(observed)**: a program written from this gives FreeSurfer's
`float` on every one of 134 million voxels of two heads.
A limit of 2^31 or more, or `inf`: no voxel is ever compared with a face, every one stays at the limit and is outside, the masks are empty,
status 0 (FS-2430). A limit of some hundred voxels takes FreeSurfer hours (every face visits every voxel).

**Side.** Inside is positive, outside negative. The side is that of the first face met on a segment that
starts at the voxel's centre and goes through the centre of the surface's **first face** (in the file's order), as
far again beyond it: met from inside (against the face's outward side), the voxel is inside. "First face" stands
for the first one whose plane the segment is not parallel to (the unit normal times the segment, not divided by its length, at least
1e-6 in absolute value); a face within 1e-6 of parallel is not crossed either. A crossing is at `t = (n . (p1 - voxel)) / (n . segment)`, `n` the
unit normal and `p1` the face's first corner, for `t` from 0 to 1; the first is that of the smallest `t` above 0; the place in the face is judged
in the two axes left when the one along which the normal is largest is dropped, by the signs of the three part areas. A voxel outside the box of all vertices is outside. Only crossings strictly inside a face count, and one
at the voxel's centre itself does not.

**Which voxels are tested.** The answer of a tested voxel is given to all voxels it can reach by steps
through voxel sides from voxels whose distance is above 1 (a surface cannot lie between them): so a connected
group of voxels farther than 1, with the voxels that touch it, takes one test's answer. In full: the voxels
are taken with x slowest and z fastest; a voxel without a side is tested, and its side spreads to its six
neighbours without one when its own distance is above 1, from those on in the same way. For a closed surface
that does not cross itself the order changes nothing. Where a surface crosses itself or two parts touch, the
first test decides for its group; the replica keeps this order.

FreeSurfer finds the crossings with a tree of oriented boxes (12 levels). The tree only saves time; it decides
no side. When a node's faces have together no area (< 1.19e-7), which only happens on small surfaces with
faces without area: `error: triangle face defined by vertices <a>, <b>, and <c> has no area!` (the node's
last face; FS-1910), status 1. **(observed)**, of surfaces with two such faces: 13 of 14 with 80 to 1,280 faces ended so, 1 of 6 with 5,120, none of 7
with 20,480; which of the two is named depends on the tree. A clean room without that tree need not have this end: it labels the voxels
(FS-2431).

Messages: `Computing surface distance serially`, or with `--parallel` `Computing surface distance in parallel (<n>
threads)`, n the count of surfaces (4, or 2 with one hemisphere); then per surface, in the order lh white, lh
pial, rh white, rh pial, `[thread <t>] computing distance to <hemi> <white|pial> surface`, t 0, or with `--parallel` the
surface's place in that order (FreeSurfer's threads print these lines in any order).

## 4. The labels

A hemisphere's mask: the white label where the white surface's distance is above 0, else the ribbon label where the
pial surface's is, else the background. The two are put together: the left hemisphere's label where it is not
the background, else the right one's; ` hemi masks overlap voxels = <n>` (flushed) counts the voxels where both
have a label (not printed with one hemisphere). `writing cortical ribbon mask <dir>/<subject>/mri/<out
root>.mgz` (flushed): the mask as bytes, one frame, with the volume's header and FreeSurfer's default colour table
(`$FREESURFER_HOME/FreeSurferColorLUT.txt`). Then `mris_volmask took <%2.2f> seconds` on standard error, status 0.

When the first voxel (0, 0, 0) is not 0: `ERROR: ribbon has non-zero value at location 0,0,0` on standard error after
the file is written, status 1 (with a background label above 0 always: FS-1900).

`--save_distance`: after each surface, its signed distances as `float`: `<hemi>.d<white|pial>.<out root>.mgz`, `[thread
<t>] saved <hemi> <white|pial> signed distance field (<path>)`.

## 5. `--save_ribbon`

Before the masks are put together, per hemisphere: `<hemi>.<out root>.mgz`, 1 where its mask holds the ribbon label, else
0, with the same header and colour table; `[thread <t>] saved <hemi> cortical ribbon mask (<path>)`, t 0, or 0 and 1
with `--parallel`. A first voxel that is not 0: `[ERROR] [thread <t>] <hemi> ribbon has non-zero value at location 0,0,0` on
standard error, status 1. A voxel of the ribbon that the other hemisphere has too stays 1 in both files.

## 6. `--edit_aseg`

`inserting LH into aseg...`, then `inserting RH into aseg...` (one of them with one hemisphere): the segmentation's cortex set
from the surfaces, in place, the left hemisphere first. The ribbon and the inside of the white surface are here
the library's own fillings (`freesurfer-filter.md`: the ribbon volume and the filled interior), not §3's. Per voxel, x
slowest and z fastest:

- in the ribbon: a voxel labelled as either hemisphere's cortex (3, 42) or white matter (2, 41) becomes this
  hemisphere's cortex, unless one of the 27 voxels around it (as changed so far; at the volume's faces the edge
  voxel stands for those outside) is a hippocampus, an amygdala, a ventral diencephalon, the brain stem, a
  lateral or inferior lateral ventricle, a thalamus, a choroid plexus or a part of the corpus callosum (17, 53, 18, 54,
  28, 60, 16, 4, 43, 5, 44, 10, 49, 31, 63, 251 to 255). In a volume with fractions the voxel's own label is rounded (`nint`: 2.5 is cortex), its
  neighbours' lose their fraction (3.5 is none of these); the voxel is written even when it is this hemisphere's cortex already (41.75
  becomes 42);
- elsewhere: this hemisphere's cortex becomes its white matter inside the white surface, else 0.

`writing output to <dir>/<subject>/mri/aseg.ribbon.mgz` (always this name), the volume in its own type with the
default colour table, `mris_volmask took ...`, status 0.

## 7. `--verbose`

More lines, with times: `[DEBUG]` on standard output, `[TIMER]` on standard error, and each surface's distances before their signs
as `<hemi>.<white|pial>.distfield.mgz`. Not compared with the official program (it is a diagnostic setting, which
the probes never give an official program).

## 8. Defects

By default corrected or refused, `reproduce` as FreeSurfer (`docs/findings/upstream-defects.md`): FS-1698 (`--rh-only`
crashes after the distances: the mask is made by default), FS-1699, FS-1900 to FS-1908, FS-1910; FS-1909 in both modes.

## 9. Validation plan

- The open probe `validation/investigations/freesurfer-mris-volmask-probe/compare.py`: the official program against the
  candidate on every option, message and failure, on surfaces near, across and outside the volume's faces, crossing
  each other, turned inside out, with other geometries; `--random <n>` more at random.
- recon-all's recorded steps on the six heads (`larmorx_validation freesurfer-replay run <run> <step>`): the three
  masks. The replica gives FreeSurfer's bytes. A clean room's voxels may differ where a voxel's centre is on a
  surface within rounding, or where a surface crosses itself: (observed) 39,000 to 52,000 voxels a surface are
  tested, all others follow from their neighbours.
- Time: FreeSurfer takes most of its time in the tests (its tree's boxes are visited along the whole segment, and
  every crossing is kept). A row of voxels needs one pass over the faces that cross it; the distances matter only
  within 1 voxel of the surface when `--save_distance` is not given.
