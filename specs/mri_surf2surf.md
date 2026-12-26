# `mri_surf2surf` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-23; track G relay 4, 2026-12-22). Written by the replica's author as the
spec writer: behaviour, conventions and messages, for the clean room (`larmorx-fs-cortex`), which works from
this file, the library modules' specs (`specs/freesurfer-surfio.md` for surfaces, curvature and `.w` files,
annotations, patches and icosahedra, `freesurfer-io.md` for volumes, labels, registrations and `selxavg` headers,
`freesurfer-mri.md` for geometry, `freesurfer-core.md` for the version options, messages and random numbers)
and black-box runs of the official program only.

The program takes values that belong to the vertices of one surface to the vertices of another, by the
nearest vertices of the two surfaces' registrations (spheres on which corresponding places lie together). On
the way it can smooth or mask them. The values can also be what a surface itself holds (positions, normals,
areas, an annotation), so it moves surfaces and annotations between subjects too. `bbregister` runs it for one
number: how far two registrations take the white surface apart (§9), the only call fMRIPrep makes.

Conventions: messages on standard output unless said otherwise; "stops" means status 1; a value printed
`(null)` is a setting never given; `%g`, `%f`, `%lf` are C's formats. Values are `float`; sums and quotients of values are
rounded to `float` at each step.

## 1. The command line

Without arguments: the usage, status 1. `SUBJECTS_DIR`, then `FREESURFER_HOME`, must be set: `ERROR: <name> not defined in
environment` on standard error, status 1. (By default larmorx needs `FREESURFER_HOME` only for an icosahedron: FS-2023, `specs/mergeseg.md` §2.) The version options first (`freesurfer-core.md` §13). Then the options, in
any order; those marked * are compared without case. A value is read as C's `sscanf` reads it (unchanged when
there is no number).

| option | effect |
|---|---|
| `--help`*, `--version`* | the help, the version; status 1 |
| `--srcsubject <s>`, `--trgsubject <s>`, `--s <s>` (both) | the subjects; `ico`: an icosahedron |
| `--srcicoorder <n>`, `--trgicoorder <n>` | its order (source: found from the values' count when not given; target: 0) |
| `--hemi <h>`, `--h`, `--srchemi`, `--trghemi` | the hemispheres |
| `--surfreg <r>`, `--srcsurfreg`, `--trgsurfreg` | the registrations' names (`sphere.reg`) |
| `--dual-hemi` | the source's registration is `<srchemi>.<trghemi>.<name>` |
| `--sval <f>`, `--srcsurfval`; `--sfmt <t>`, `--srcfmt`, `--src_type` | the values' file and type (`curv`, `paint`, `w`, or a volume type) |
| `--sval-xyz <n>`*, `--sval-tal-xyz <n>`*, `--sval-nxyz <n>`*, `--sval-area <n>`*, `--sval-rip <n>`*, `--sval-annot <f>`* | the values from a surface (§3); `--sval-annot` prints `Setting mapmethod to nnf` and does that |
| `--projfrac <n> <x>`, `--projabs <n> <x>` | positions moved along the normals; the output is a surface |
| `--reg <r> [<volume>]`*, `--reg-inv`*, `--reg-inv-lrrev <r>`*, `--reg-diff <r>`* | a registration for the positions (§3) |
| `--rms <f>`*, `--rms-mask <f>`* | §9 |
| `--patch <p> <surface> <n>` | §8 |
| `--mul <x>`, `--div <x>` | a factor |
| `--synth`*, `--seed <n>`, `--ones`*, `--norm-var`* | noise or ones for the values; §7 |
| `--fwhm-src <mm>`, `--fwhm <mm>`, `--fwhm-trg`, `--nsmooth-in <n>`, `--nsmooth-out <n>`, `--nsmooth`, `--conv`* | §5 |
| `--label-src <l>`, `--label-trg <l>`, `--label-invert`, `--cortex`, `--no-cortex`, `--prune`*, `--no-prune`*, `--prune_thr <x>`* | §5's masks |
| `--mapmethod <nnfr or nnf>`, `--jac`*, `--hash`*, `--usehash`*, `--nohash`*, `--dontusehash`*, `--old`*, `--new`* | §4 |
| `--srchits <f>`, `--srcdist`, `--trghits`, `--trgdist`, `--vtxmap <f>` | §4's reports (not with `--new`) |
| `--tval <f>`, `--trgsurfval`, `--trgval`, `--o`; `--tfmt <t>`, `--trgfmt`, `--trg_type`; `--frame <n>` | the output (§7) |
| `--tval-xyz <volume>`* | the output is a surface with this volume's geometry |
| `--reshape`*, `--noreshape`*, `--reshape-factor <n>`, `--reshape3d`*, `--split`* | the output's shape |
| `--srcdump <f>`, `--trgdump <f>`, `--cavtx <n>` | text dumps, a vertex told |
| `--sd <dir>` | `SUBJECTS_DIR` |
| `--no-rev-face-order`* | §8 |
| `--proj-norm <surface> <mm> <out>`, `--proj-surf <surface> <values> <scale> <out>` | §10: done at once, the program ends |
| `--usediff`*, `--nousediff`* | nothing |

A value missing: `ERROR: <option> flag needs <n> argument(s)`, status 255 (`--prune_thr` on standard error; `--proj-norm` says 2;
`--tval-xyz`: its own two lines, status 1). Unknown: `ERROR: Option <o> unknown` on standard error, and for a single dash
`       Did you really mean -<o> ?`, status 255. `--mul` and `--div` with a value that does not start with a digit, `-`, `+` or `.`:
two lines, status 1; `--div 0`: `ERROR: you can't divide by zero`. A smoothing count below 1: a line on standard error, then
as if none. `--mapmethod` of another name: `ERROR: mapmethod must be nnfr or nnf` on standard error.

Checks after all options, each a line and status 1, in this order: `ERROR: no source subject specified`; `A source value path
must be supplied`; `ERROR: could not determine type of <file>` (the values' type is none of the per-vertex ones and the
name tells none); `ERROR: cannot spec both --sval-xyz and --sval`; `ERROR: no target subject specified`; `A target value path must
be supplied` (not with `--rms`); the output's type likewise; `ERROR: must use --sval-xyz or --sval-tal-xyz with --tval-xyz`;
(`Source registration surface changed to <r>`, `Target ...`: information); `ERROR: no hemifield specified` (a missing target
hemisphere: FS-1913); `ERROR: cannot specify --fwhm-out and --nsmooth-out`, `... --fwhm-in and --nsmooth-in`; `WARNING: variance normalization
turned on but not synthesizing` (goes on). `--cortex` sets both labels to `<hemi>.cortex.label`. Then the settings, one per line
(run the official program: the block from `setenv SUBJECTS_DIR` to `UseDualHemi`).

## 2. The registrations

Source: `Reading source surface reg <SUBJECTS_DIR>/<subject>/surf/<hemi>.<registration>`, or for `ico` the icosahedron of radius 100
(`Source Ico Order = <n>`). Without `--srcicoorder` its order comes from the count of values: `GetNVtxs: <file> <type>`, a volume's
voxel count or one more than the last vertex a `.w` file names; not an icosahedron's: a line on standard error and `ERROR: number of
vertices = <n>, does not mach ico`; with `curv`: `ERROR: cannot get nvertices from curv format`. Not read: `<program>: could not read surface
<file>` (the library's fatal message), status 255.

The target's is read only when something differs: the subjects, the hemispheres, the registrations' names, or two icosahedra's orders.
`Reading target surface reg <file>`, `Done`. Else `INFO: trgsubject = srcsubject` and the values stay where they are.

## 3. The values

`Loading source data`, then one of:

- type `curv`: `Reading curvature file <f>`: the name itself when it is a readable file, else `<subject>/surf/<hemi>.<name>`; not read:
  `ERROR: reading curvature file`;
- type `paint` or `w`: a `.w` file (vertices it does not name: 0; not read: FS-1916);
- a surface: `Reading surface file <subject>/surf/<hemi>.<name>`;
  - positions (three frames), after, in this order: `--projabs` or `--projfrac` (`Projecting surface <x> along the normal (<1 or 2>)`: `x` mm, or
    `x` times the vertex's thickness, read after `Loading thickness <file>`); `--sval-tal-xyz`'s Talairach transform (`Applying
    MNI305 talairach transform`, the matrix: tkregister coordinates to MNI305's); a registration (`Applying linear registration
    transform`, the matrix; with `--reg-diff` the difference of the two matrices, `Computing diff in registration matrices`);
  - normals (three frames, `Extracting surface normals`), areas (scaled to the group's average area when the surface carries one),
    rip flags, an annotation's indices in its colour table (it comes from the subject's `label` folder unless the name has a path; the
    output is an annotation; the surface read is `orig`);
- else a volume of any type: one voxel per vertex in any shape (`Reshaping <rows x slices>`), any number of frames, converted to
  `float` (`Converting source to float`); not read: FS-1912; another count than the registration's vertices: four lines, `ERROR: dimension
  inconsistency in source data` on standard error. A `selxavg` volume (a `.dat` beside it) has its frames powered and after everything
  unpowered.

A registration file: an LTA (its first transform as tkregister's matrix from the target's surface coordinates to the source's; the output
surface takes the LTA's source geometry; no volume may follow; not read: FS-1911) or a `register.dat`, with an optional volume whose
geometry the output surface takes. `--reg-inv` inverts it (`Inverting matrix`). `--reg-inv-lrrev` inverts it and multiplies the flip
matrix diag(-1, 1, 1, 1) with +1 in its first row's last place in front of the coordinates (the subject's `brain.mgz` must be
there; its name is printed).

Then: `Multiplying by <%lf>`; `ERROR: dimension mismatch between surface reg` when the counts differ; `INFO: synthesizing, pdf = 1, seed = <n>`
(Gaussian noise of mean 0 and variance 1 from `srand48(seed)`; without a seed from the clock: FS-29); `INFO: filling input with all 1s`;
`Dumping input to <f>`.

## 4. The mapping

For each target vertex the nearest source vertex (Euclidean distance between the registrations' positions, not along the sphere; among
vertices at the same distance the first the library's search meets); the target takes its values. Then, with `nnfr`
(the default), each source vertex no target took gives its values to its own nearest target vertex, and a target's sum is divided
by how many it got. `nnf` leaves that second part out.

`--jac` (areas, volumes: the total stays the same): in the first part a source vertex's values are divided by the number of targets that
took it, and the last division is left out.

`--new` does the same through a function that takes chains of registrations; the values are the same, the messages others. `--nohash` compares
every vertex (slow; the same vertices up to ties), printing every hundredth vertex.

Messages: see the official program's (`Using surf2surf_nnfr()` ... `INFO: nSrcLost = <n>`, `nTrg121 = ...`, `nSrc121 = ...`: how many
vertices were mapped exactly once, how many source vertices never, and the average count of the others). Reports: `--srchits`,
`--srcdist`, `--trghits` as `.w` files, `--trgdist` as a volume (a vertex's average distance to those it was mapped with; -10 for a source vertex
never mapped); `--vtxmap`: per target vertex `<n>  (<x>,<y>,<z>)   <source n>  (<x>,<y>,<z>)    <distance>`, formats `%6d`, `%6.1f`, `%5.4f`.

A vertex no vertex is near at all: FS-1914.

## 5. Smoothing and masks

Once on the source's surface before the mapping, once on the target's after it:

1. The count of averages: `--nsmooth-in` / `--nsmooth-out`, or from a width in mm: `floor(1.14 * 4 pi s^2 / (7 a) + 0.5)`, `s = fwhm / sqrt(ln 256)`, `a` the average
   vertex area of the subject's **white** surface (scaled to the group's area when it carries one). Two lines, `Approximating gaussian
   smoothing of source with fwhm = ...`.
2. The mask: the label's vertices (`Reading source subject label mask <l>`, `Reading target space mask label <l>`; from the
   subject's `label` folder unless the name has a path), inverted by `--label-invert` (source only, `Inverting label`).
3. With `--prune` and averages to do: only vertices that are not 0 in every frame stay (`Pruning input smoothing mask by thr: <%e>`; FS-1921, FS-1922).
4. With averages to do: `NN smoothing input with n = <n>` (`output`): n times, every vertex takes the average of itself and its neighbours of the
   step before; outside the mask everything is 0 and left out of the averages. Without: `masking the input` and the values outside
   the mask 0.

`--conv`: instead a Gaussian on the sphere of the registration, cut at 3.5 standard deviations, its weights `exp(-d^2 / 2 s^2) / (2 pi s^2)` not
divided by their sum (so the values' scale changes with the vertices' density); masks are not used. It needs a width (FS-1923).

## 6. What `float` decides

The replica gives FreeSurfer's bytes. A clean room's values may differ in the last bits of averages; which vertex is nearest may differ
only between vertices at the same distance.

## 7. The output

`Dumping output to <f>` (`--trgdump`: vertices whose first frame is not 0: `%5d  %2d  %8.4f %8.4f %8.4f   %g`, number, neighbour count, registration
position, value). `Saving target data`, then by type:

- `w`, `paint` (`Saving as paint format`), `curv`: the frame `--frame` (0) as a `.w` or curvature file (names without a folder: into the
  subject's `surf` folder; FS-1920 for a frame that is not there);
- a surface (§8), an annotation (`Converting to target annot`, `Saving to target annot <f>`), a patch;
- else a volume with one voxel per vertex: `--reshape`: `Reshaping <r> (nvertices = <n>)` into n/r x 1 x r (r 6 for an icosahedron or 163,842 vertices, else the prime factor of n
  closest to `--reshape-factor`, 6); `--reshape3d`: 42 x 47 x 83 for 163,842 vertices only; `--norm-var`: all values divided by their standard
  deviation, with two lines of numbers; the source volume's colour table kept (`Copying ctab from source`; `NOT Copying ctab from source` is
  printed always); `Saving to <f>`, or `--split`: a file per frame `<stem><%04d>.<ext>`, `Splitting frames, stem = <s>, ext = <e>`. Not
  written: `ERROR: writing <f>`.

Outputs of the other kinds that cannot be written: FS-1917.

## 8. Surfaces and patches

`--tval-xyz`, `--projfrac`, `--projabs`: the target's registration surface with its positions replaced by the three frames, its geometry the
registration's volume or LTA source when there is one, else `--tval-xyz`'s volume. When the registration's determinant is below 0 the
faces are turned round (`Determinant of linear transform is negative, so reversing face order`, `Reversing Face Order`) unless
`--no-rev-face-order`.

`--patch <p> <surface> <n>`: the rip flags of the source's registration surface cut by the patch are mapped; the target subject's
`<surface>` gets those vertices ripped (a mapped value of 0.000001 or more), the rip grown by n neighbours, and is written as a patch.

## 9. `--rms <file>`

With positions and a registration only: after the registration (with `--reg-diff` the difference of two) is applied, the length of every vertex's
position (in `float`): `RMS <mean> <smallest> <largest> <count>` (`%13.10lf` three times), and the same numbers in the file; status 0, nothing else
is done. `--rms-mask`: only vertices whose value is not 0 (its count must be the surface's: `Dimension Mismatch: <a> <b>`; empty: FS-1919). Without a
registration of positions: FS-1924.

## 10. `--proj-norm`, `--proj-surf`

Every vertex moved along its normal by a distance, or by `scale` times its value in a volume (`proj scale <%lf>`; another count:
`ERROR: dimension mismatch <a> <b>`), the surface written; status 0 (`--proj-norm`: the writer's answer). They act where they stand
in the command line.

## 11. Defects

FS-1911 to FS-1924 (`docs/findings/upstream-defects.md`), by default corrected or refused, `reproduce` as FreeSurfer (FS-1914 in both modes).

## 12. Validation plan

- The open probe `validation/investigations/freesurfer-mri-surf2surf-probe/compare.py`: every option, message and failure on three made
  subjects, calls drawn at random (`--random <n>`), and seven calls on a recorded head and `fsaverage5`, `bbregister`'s among them.
- The nearest vertices are the whole cost of a mapping: a search over cells of the positions, one per thread, is enough; smoothing is a
  loop over neighbour lists.
