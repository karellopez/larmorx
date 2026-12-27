# `mris_anatomical_stats` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-20: the command line, the measures, the table, every message, the exit statuses, the defects with
their switches and the validation plan, §8). Written by the replica's author (track F, relay 2) as the spec writer: behaviour,
maths, conventions and messages, for the clean room, which works from this file, the library modules' specs and black-box runs of
the official program only:

- `specs/freesurfer-surfio.md`: the surface read, reading positions, the metric properties, the curvature reader, the second
  fundamental form over two rings, annotations and their file's name, a label as a mask or as marks;
- `specs/freesurfer-io.md`: labels, colour tables and their text form, volumes, a file's base name;
- `specs/freesurfer-volume.md`: the estimated intracranial volume, the cached brain volume statistics; `specs/mri_brainvol_stats.md`
  §4: the statistics computed when the cache is missing;
- `specs/freesurfer-core.md`: the version options (§13), the help's rendering, `ErrorExit`, the version string, the time stamps, the
  user's name.

Conventions: as `specs/freesurfer-surfio.md` §1. "Prints" is standard output; "reports" is standard error. **(observed)** marks text
taken from runs of the official program.

recon-all runs it twelve times per subject: `mris_anatomical_stats -no-th3 -mgz [-cortex ../label/lh.cortex.label] -f
../stats/lh.aparc.stats -b -a ../label/lh.aparc.annot -c ../label/aparc.annot.ctab <subject> lh white` (and `pial`, the other atlases and
the exvivo labels, and `rh`).

## 1. The command line

`mris_anatomical_stats [options] <subject> <hemi> [<surface>]`, the surface `white` by default. The version options first. Then the options while
the next argument starts with `-`; by their name without case:

| Option | Value | Effect |
|---|---|---|
| `--help`, `--usage` | | the help, status 1 |
| `--version` | | (after other arguments) the version reported, status 1 |
| `suffix` | any | reports `warning: the --suffix flag has been removed. Brain volume stats will be computed normally` |
| `log` | a file | the log (§5); reports `outputting results to <file>...` |
| `nsmooth` | `<n>` | the thickness smoothed (§3); prints `Smooth thickness by <n> steps before using it ` (with the last space) |
| `noheader` | | no head in the log; prints `suppressing printing of headers to log file` |
| `white`, `pial` | a name | the surfaces of §3's volume; prints `using <name> as white matter surface name`, `using <name> as pial matter surface name` |
| `sdir` | a folder | the subjects folder; prints `using  <folder> as  SUBJECTS_DIR...` |
| `mgz`, `COR` | | `-h`'s volume with `.mgz` (the default) or without; prints `INFO: assuming MGZ format for volumes.`, `INFO: assuming COR format for volumes.` |
| `cortex` | a label file | §4's cortex measures; read at once (not read: the reader's messages, `ErrorExit` with `ERROR_NOFILE` and an empty text, status 255); prints `INFO: using <file> as mask to calc cortex NumVert, SurfArea and MeanThickness.` |
| `crosscheck` | | §6; prints `INFO: will cross-check cortex NumVert and SurfArea with sum of all annotation structures.` |
| `noglobal` | | the table without the brain's measures; prints `INFO: not computing global stats` |
| `th3`, `no-th3` | | the vertices' own volumes (the default) or not; prints `INFO: using TH3 volume calc`, `INFO: NOT using TH3 volume calc (unless you passed it a TH3 volume)` |

Otherwise by the first character, upper-cased (`-help` is `-h`): `T <file>` (the thickness file, `thickness` by default; reports `using thickness file
<file>.`), `L <label>` (`limiting computations to label <label>.`), `M <volume>` (`T1` by default; `computing histograms on intensity values from
<volume>...`), `H <file>` (`writing histograms of intensity distributions to <file>...`), `V <n>` (the diagnostic vertex), `A <annotation>` (`computing
statistics for each annotation in <annotation>.`), `C <file>` (the annotation's colour table written there), `I <low> <high>` (`only considering
thicknesses in the range [%2.1f,%2.1f].`: FS-1638), `B` (one line a structure), `F <file>` (the table), `?` and `U` (reports `usage: <prog> [options]
<subject name> <hemi> [<surface name>]` and **goes on**); anything else reports `unknown option <argument>`, status 1. A text value missing at the end
of the arguments is `(null)` in the option's message; a number, `-sdir`'s or `-cortex`'s value: FS-1635.

Fewer than two arguments left: the help, status 1. More than three: reports an empty line, `Flagged-options must go first in argument list.`, an empty
line; the help, status 1. No `-sdir` and no `SUBJECTS_DIR`: `<prog>: SUBJECTS_DIR not defined in environment.\n`, `ERROR_BADPARM`, status 252. File
names are cut at 1,023 bytes, reporting `main: Truncation on line <n>` (183 for `<subjects>/<subject>/mri/wm`, which is not read; 202 the surface; 229,
235, 241 the three files of `-th3`; 262 pial; 271 white; 377 `-h`'s volume; 421, 428, 464, 471 the label).

## 2. The run

1. Reports `reading input surface <file>...`; `<subjects>/<subject>/surf/<hemi>.<surface>` read (failure: `<prog>: could not read surface file <file>`,
   status 255). A surface **with a file `<surface's file>.avg.area.mgh` beside it** (what the reader takes a group's average area from; the tag of a group's area in the surface's own file does not count): prints an empty line, `ERROR: subject <subject> is an average subject.
   mris_anatomical_stats`, `cannot currently be used with an average subject. `, an empty line; status 1. Prints `Time <%g seconds>`.
2. With `-th3`: prints `Using TH3 vertex volume calc`; `<hemi>.white`, `<hemi>.pial` (whatever `-white` and `-pial` say) and
   `label/<hemi>.cortex.label` read (any missing: status 1 with its reader's messages only); §3's vertex volumes inside the label.
3. The pial and white positions read (`reading input pial surface <file>...`, `reading input white surface <file>...`; failure: as 1), the metric
   properties of the surface, the thickness file read as curvatures (FS-1636), smoothed with `-nsmooth` above 0 (prints `Smooth thickness and area map
   with <n> iterations on surface`): each round every vertex takes the mean of its own value and its neighbours' (float sum, own value first, then the
   neighbours in their order; float division). The principal curvatures by the second fundamental form over two rings.
4. With `-a`: the annotation read (failure: `<prog>:  could  not read annotation file <name>`, status 255); with `-c` prints `Saving annotation
   colortable <file>` and writes the table's text form (FS-1642); each vertex's structure is its annotation's place in the colour table (none: the vertex is left
   out). Without a colour table: FS-1641.
5. With `-h`: reports `reading volume <subjects>/<subject>/mri/<volume>[.mgz]...`, read (failure: `<prog>: could not read input volume <file>`, status 255) and
   never used: at the end reports `plotting gray matter histogram to file <file>...` and writes an empty file.
6. The log opened to add to it (failure: `<prog>: could not open log file <file>`, status 255).
7. With `-l`: the label `<subjects>/<subject>/label/<label>` when readable, else the name as it is (failure: `<subject>: could not read label file <file>\n`:
   the **subject's** name leads the message; status 255). A point at or past the number of vertices: prints `ERROR: label point <k> has vertex number = <v>, but
   surface only has <n> vertices`, `Make sure that the label and surface come from the same hemisphere of the same subject.`, `Make sure that the label was created
   after the surface.`, status 1. Its vertices are the structure 1, named by `-l`'s value; the others are left out, and an annotation's structures with them.
   With neither `-l` nor `-a`: every vertex is the structure 0, named by the surface's file.
8. With `-b`: prints an empty line, `table columns are:`, the nine lines `    number of vertices`, `    total surface area (mm^2)`, `    total gray matter volume
   (mm^3)`, `    average cortical thickness +- standard deviation (mm)`, `    integrated rectified mean curvature`, `    integrated rectified Gaussian curvature`,
   `    folding index`, `    intrinsic curvature index`, `    structure name`, an empty line.
9. With `-f`: the table's head (§4). Then each structure's measures (§3), written as §5 says.
10. `-crosscheck` (§6). Prints `exec_time_sec <%g seconds>` and `mris_anatomical_stats done`; status 0.

## 3. A structure's measures

All sums in double over the vertices or faces in order, unless said.

- **Vertices**: their number. **Area**: a third (float) of each face's area, on the surface asked for, to each of its corners' structures.
- **Volume** with `-no-th3`: with the positions of `-white` and then of `-pial`, for each face `mean thickness of its corners x its area`, a third to each corner's
  structure; half the sum of the two surfaces.
- **Volume** with `-th3`: the sum of the vertices' volumes. A face's volume is that of the prism between its white and pial triangles cut into three
  tetrahedra: with the pial corner `Ap` as the origin, in float, `|Aw . (Bw x Cw)|`, `|Bp . (Cp x Bw)|`, `|Cp . (Cw x Bw)|`; their double sum over 6, kept as a float. A
  vertex inside the cortex label takes a third of the **sum** of the faces around it (their floats added up in double, divided by 3 at the end, kept as a float; not a sum of thirds), any other 0. Prints `Total face volume <%g>` (the faces' volumes added up before they are made floats) and
  `Total vertex volume <%g> (mask=0)`. FS-1639.
- **Thickness**: the mean; its deviation the root of the mean of the squared differences.
- **Mean and Gaussian curvature**: the mean of `|H| x area` and `|K| x area` (the product in float, the vertex's own area).
- **Folding index**: the sum of `area |k1| (|k1| - |k2|)` over 4 pi. **Intrinsic curvature index**: the sum of `K area` where K is above 0, over 4 pi.

The structures named `corpuscallosum`, `unknown`, `Medial_wall` and `Unknown` are not reported, nor those without vertices.

## 4. The table's head

Lines starting `# `: `Table of FreeSurfer cortical parcellation anatomical statistics ` (a last space), an empty one (`# `), `CreationTime <now>`, `generating_program
<prog>`, `cvs_version <version>`, `mrisurf.c-cvs_version <version>`, `cmdline <every argument and a space>`, `sysname  <...>`, `hostname <...>`, `machine  <...>`, `user
    <...>`, an empty one, `SUBJECTS_DIR <folder>`, `anatomy_type surface`, `subjectname <subject>`, `hemi <hemi>`, `AnnotationFile <-a's value, else -l's, else the
surface's file>`, `AnnotationFileTimeStamp <the time of the file that name means>` (`regions`: `label/<hemi>.regions.annot`; `-l`'s where it was found); then

- `Measure Cortex, NumVert, Number of Vertices, <n>, unitless`; `Measure Cortex, WhiteSurfArea, White Surface Total Area, <%g>, mm^2` (`PialSurfArea, Pial Surface
  Total Area` for `pial`, `SurfArea, Surface Total Area` for any other surface): the whole surface's, or with `-cortex` those of the label's vertices (with `-a` **or `-l`** only
  those whose annotation, the number in the file and not the region's place in the table, is above 0), around each vertex the thirds of its faces' areas added up in float first, then the vertices in float; with `-cortex` also `Measure Cortex, MeanThickness, Mean
  Thickness, <%g>, mm` (the float mean).
- Without `-noglobal`: prints `Global` and `atlas_icv (eTIV) = <%d> mm^3    (det: <%3f> )`; `BrainVolStatsFixed-NotNeeded because voxelvolume=1mm3`, or when the
  surface's voxels differ from 1 mm^3 by more than 0.01 `BrainVolStatsFixed see surfer.nmr.mgh.harvard.edu/fswiki/BrainVolStatsFixed`; then `Measure <names>, <%f>, mm^3`
  for `BrainSeg, BrainSegVol, Brain Segmentation Volume`, `BrainSegNotVent, BrainSegVolNotVent, Brain Segmentation Volume Without Ventricles`, `BrainSegNotVentSurf,
  BrainSegVolNotVentSurf, Brain Segmentation Volume Without Ventricles from Surf`, `Cortex, CortexVol, Total cortical gray matter volume`, `SupraTentorial,
  SupraTentorialVol, Supratentorial volume`, `SupraTentorialNotVent, SupraTentorialVolNotVent, Supratentorial volume` (the cached statistics; the missing cache computed
  and kept) and `EstimatedTotalIntraCranialVol, eTIV, Estimated Total Intracranial Volume` (the transform `mri/transforms/talairach.xfm`, scale 1948.106).
- `NTableCols 10` and three lines a column, `TableCol <%2d> ColHeader ...`, `... FieldName ...`, `... Units     ...`, and `ColHeaders StructName NumVert SurfArea GrayVol
  ThickAvg ThickStd MeanCurv GausCurv FoldInd CurvInd` **(observed: any `stats/lh.aparc.stats` shows them, with the odd blanks after `ThickAvg`, `GausCurv`,
  `Folding Index`)**.

Not opened: `<prog>: couldn't open file <file>`, status 255.

## 5. A structure's lines

- **Table**: the name's last part left-aligned in 40, two blanks, `%5d  %5.0f  %5.0f  %5.3f %5.3f  %8.3f  %8.3f  %7.0f  %6.1f`: vertices, area, volume, thickness,
  deviation, mean curvature, Gaussian curvature, folding index, intrinsic curvature index.
- **`-b`**: the same numbers, two blanks, the name.
- **Without `-b`** (printed): `structure is "<name>"`; then each text left-aligned with its `=`: `number of vertices                      = %d`, `total surface area
                        = %2.0f mm^2`, `total gray matter volume                = %2.0f mm^3`, `average cortical thickness              = %2.3f mm +- %2.3f mm`, `average integrated
  rectified mean curvature     = %2.3f`, `average integrated rectified Gaussian curvature = %2.3f`, `folding index                           = %2.0f`, `intrinsic
  curvature index               = %2.1f`.
- **Log**: without `-noheader` `% <subject>: <surf area> <gray vol> <thick mean> <thick var> <integ rect. mean curv> <integ rect. Gauss curv> <fold index> <intr curv
  ind>` (words as they stand); then eight numbers separated by tabs: `%2.0f %2.0f %2.3f %2.3f %2.3f %2.3f %2.0f %2.1f`. FS-1637.

## 6. `-crosscheck`

The reported structures' vertices against §4's number (0 without `-f`): `ERROR: cross-check failed! dofs_total=<a> != num_cortex_vertices=<b>`, status 1; their area (a
float sum of the areas), cut to a whole number, against §4's area, 1 more or less allowed: `ERROR: cross-check failed! areas_total=<a> != total_cortex_area=<b>`, status 1;
else `INFO: cross-check passed`. (All printed.)

## 7. The defects (`larmorx_core::defects`)

- FS-1635: `-nsmooth`, `-V`, `-I` (either value), `-sdir`, `-cortex` without their value: FreeSurfer crashes (status 139); larmorx reports `mris_anatomical_stats:
  option <option> needs a value` (`two values`), status 1.
- FS-1636: a thickness file that cannot be read: FreeSurfer goes on with thicknesses (and volumes with `-no-th3`) of 0, status 0; larmorx: `<prog>: could not read
  thickness file <file>`, status 255.
- FS-1637: `-log` with a second structure: FreeSurfer writes to the log it has closed: status 134 or 139 as its memory falls **(observed: both)**, standard output from the last
  flush (`Time`) on lost, the first structure's log lines and the table's first two kept; larmorx writes every structure's; `reproduce` status 134 (FreeSurfer's is 134, 139 or 0 by its memory).
- `-a` with an annotation without a colour table: status 139, or 1 after `ERROR: index = ... > MAX_INDICES = 50000`, by its memory. `-h` with a volume's name of 1,024 bytes or more: `main: Truncation on line 377`, then the abort (134).
- The table's file is made before the brain's volumes are looked for: where those end the program (`-no-th3` without them), its first 20 lines stand there.
- FS-1638: `-i`: no effect in FreeSurfer; larmorx takes the mean and deviation from the vertices with `low <= thickness <= high` (the number of vertices stays the
  structure's).
- FS-1639: `-th3` with a pial surface of fewer vertices: FreeSurfer reads past its end; larmorx refuses it, status 1; `reproduce` takes the origin for them.
- FS-1640: a subjects folder of 1,024 bytes or more: FreeSurfer aborts (status 134); larmorx keeps it.
- FS-1641: an annotation without a colour table: FreeSurfer reports `CTABfindAnnotation: ct was NULL` and crashes (status 139 **(observed)**); larmorx: `<prog>: no color table loaded
  - cannot translate annot  file` (FreeSurfer's own message, which it never reaches), `ERROR_BADFILE`, status 251.
- FS-1642: `-c`'s file that cannot be written: status 0; larmorx finishes and ends with status 1.

Kept as FreeSurfer (rule C): the empty histogram; `-u` going on; the subject's name in the label's message; `Units     mm ` and the other odd blanks; the two times
printed; a vertex's smoothed area, which is computed again before it is used.

## 8. Validation plan (for the clean room)

- The 216 recorded calls (twelve a subject and stream: six classic and six v8 runs, the six classic runs again at one thread): the table (its time, machine and folder
  lines left out) and the colour table each run left; the official program's streams on every run; on every third run `-th3` of the whole surface, `-l <hemi>.cortex.label
  -nsmooth 5 -log`, and `-no-th3` without `stats/brainvol.stats`.
- Black-box cases against the official program on a ball's surfaces made with exact arithmetic (white, pial 1.5 times larger, 1.25 for a surface in between), an
  annotation of seven structures (the names left out, one with a `/`, one unused), labels and small volumes: every option, the failures of every file.
- Linux-only: subjects folders and subjects of a thousand bytes, a missing folder for the table, a pial surface one vertex short.
- Speed at 1, 4 and 8 threads against the official program, alternating, on recorded calls; memory against its peak.
