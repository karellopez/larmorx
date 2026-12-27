# `mris_curvature_stats` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-18: the command line, the maps, their statistics and histograms, the files written, every
message, the exit statuses, the defects with their switches and the validation plan, §9). Written by the replica's author
(track F, relay 2) as the spec writer: behaviour, maths, conventions and messages, for the clean room, which works from this
file, the library modules' specs and black-box runs of the official program only:

- `specs/freesurfer-surfio.md`: the surface read, the metric properties, the curvature reader and writer, averaging, scaling
  and normalizing curvatures, the principal curvatures by the second fundamental form and by the discrete form, the
  neighbourhood of two rings;
- `specs/freesurfer-io.md`: the label reader and writer;
- `specs/freesurfer-core.md`: the version options (§13), C's `atoi` and `atof`, `ErrorExit` (an `error: ` prefix, the `errno`
  text first when it is set), the diagnostic settings.

Conventions: as `specs/freesurfer-surfio.md` §1 (`float` arithmetic, one rounding per operation in the order written).
"Prints" is standard output; "reports" is standard error; "the log" is `-o`'s file, or standard output without `-o`.
**Columns**: `left [ right ]` means `left` right-aligned in 50 bytes, then ` [ <right> ]` and a new line right-aligned in 30, on
standard error; an empty side is left out; a number is `%d` or `%f` (a `float`). **(observed)** marks text taken from runs of the
official program.

recon-all runs it twice per subject in the subject's `surf` folder: `mris_curvature_stats -m --writeCurvatureFiles -G -o
../stats/lh.curv.stats -F smoothwm <subject> lh curv sulc` and the same with `rh`.

## 1. The command line

`mris_curvature_stats [options] <subject> <hemi> [<curvature file> ...]`. The version options first; then `SUBJECTS_DIR` must be
set (`<prog>: no SUBJECTS_DIR in environment.\n`, `ErrorExit` with `ERROR_BADPARM`, status 252: before any option, the help's
too). Then the options while the next argument starts with `-`. The long ones by their whole name, without case:

| Option | Value | Effect and column |
|---|---|---|
| `--lowPassFilter` | `<f>` | §4; `Setting rectified low pass filter to [ <f> ]` |
| `--highPassFilter` | `<f>` | §4; `Setting rectified high pass filter [ <f> ]` |
| `--lowPassFilterGaussian` | `<f>` | §4; `Setting rectified low pass Gaussian filter [ <f> ]` |
| `--highPassFilterGaussian` | `<f>` | §4; `Setting rectified high pass Gaussian filter [ <f> ]` |
| `--postScale` | `<f>` | §5; `Setting post scale factor [ <f> ]` |
| `--filterLabel` | `<file>` | §5; `Filter hits saved to  [ <file> ]` (two blanks) |
| `--regionalPercentages` | | §5; `Toggling regional percentages [ ok ]` |
| `--shapeIndex` | | `-G` adds SI; `Toggling shape index map on [ ok ]` |
| `--vertexAreaNormalize`, `--vertexAreaWeigh` | | §3; `Toggling vertex area normalize on [ ok ]`, `Toggling vertex area weighing on [ ok ]` |
| `--vertexAreaNormalizeFrac`, `--vertexAreaWeighFrac` | | §3; `Toggling fractional vertex area normalize on [ ok ]`, `... weighing on [ ok ]` |
| `--discrete`, `--continuous` | | `-G`'s method, the last one given; discrete by default; `Using discrete curvature calculations [ ok ]`, `Using continuous curvature calculations [ ok ]` |
| `--writeCurvatureFiles` | | the maps written (§6); `Toggling save flag on curvature files [ ok ]` |
| `--signedPrincipals` | | k1 and k2 by sign, not by magnitude (discrete only); `Toggling 'signedPrincipals' flag ON [ ok ]` |

Any other argument by its second character, upper-cased (so `-help` is `-h`, `-nbrs` is `-n`): `O <stem>` (the log and the output
files; also `--writeCurvatureFiles`; `Outputting results using filestem [ <stem> ]` and `Toggling save flag on curvature files [ ok
]`), `F <surface>` (`smoothwm` by default, and for the name `-x`), `L <label>` (`Using label [ <label> ]`), `A <n>` (`Averaging curvature
times [ <n> ]`), `C <f>` (`Setting raw scale factor [ <f> ]`), `D <f>` (`Setting scale min factor [ <f> ]`), `E <f>` (`Setting scale max
factor [ <f> ]`), `G` (the surface's own maps), `S <n>` (`Setting out summary statistics as condition [ <n> ]`; no other effect),
`H <n>` (a histogram of n bins, and `-m`; `Setting curvature histogram bins [ <n as a float> ]`; below 1: `<prog>: Invalid bin
number.\n`, `ERROR_BADPARM`, status 252; without a value the help), `P <n>` (the same in fractions of the vertices; `Creating
percentage curvature histogram bins [ <n> ]`; FS-1633), `B <f>` (`Setting curvature histogram binSize [ <f> ]`; FS-1624), `I <f>` (`Setting
histogram start point [ <f> ]`), `J <f>` (`Setting histogram end point [ <f> ]`), `Z <n>` (`Setting zero vertex index [ <n> ]`), `Q <n>` (`Setting
maxUlps [ <n> ]`), `N` (`Setting normalisation [ ON ]`), `M` (the extremes reported), `V` (the version reported, status 1), `?` and `U`
(the help printed, status 1), `-` (nothing: **every long option it does not know, `--help` too, is passed over in silence**);
anything else reports `Unknown option '<argument>'. Looking for help? Use '-u' instead.`, status 1. An option without its value:
FS-1623. Fewer than two arguments left: the help, status 1.

The help is the official program's standard output for `-u` (22,701 bytes, SHA-256 `bf1f44032c00889505824fe34ef89e4f8d3a9def738478bfe29b6286147a95e9`).

## 2. The run

1. `Setting surface [ <subject>/<hemi>.<surface> ]`, `Reading surface...` (no right side); the surface
   `$SUBJECTS_DIR/<subject>/surf/<hemi>.<surface>` read; ` [ ok ]` whatever came of it; not read: `<prog>: could not read surface file
   <file>`, `ERROR_NOFILE`, status 255.
2. With `-l`: `Reading label...`, the label read (the subject's, or a path), ` [ ok ]`; not read: `<prog>: could not read label file
   <label>`, status 255. The label is moved to the surface (a point without a vertex takes the closest one within a voxel) and
   every vertex outside it is left out from here on.
3. The files opened (§6), the metric properties computed (vertices left out keep out; the faces and with them the total area and
   the average vertex area stay the whole surface's).
4. Each curvature file in turn: `Setting texture [ <file> ]`, `Reading texture...`, read in the surface's folder as `<hemi>.<file>`; not
   read: the warning below on standard error and **no further file**, the run going on; ` [ ok ]`; `-z` (§3); averaged `-a` times;
   `-c`: scaled about the mean, written as `scaled`; prints `Gb_filter = <0 or 1>`; with a filter or a label §4; with both `-d` and
   `-e`: stretched to that range about the mean, written as `scaled`; `-n`: normalized by the mean, written as `norm`; its
   statistics (§5) as the map `Raw`.
5. With `-G`: the neighbourhood of two rings; `Calculating Discrete Principal Curvatures...` (then the progress bars) or
   `Calculating Continuous Principal Curvatures...` and ` [ ok ]`; with a filter or a label and no curvature file read before, §4;
   then the maps in this order, each analysed (§5) and written (§6): `K`, `H`, `k1`, `k2`, `S`, `C`, `BE`, `FI`, and `SI` with
   `--shapeIndex`. On the log: an empty line, `curv -- calculation type:` left-aligned in 55 and `discrete` or `2nd order form`
   right-aligned in 10, then with `%-55s%10.5f`: `curv -- Folding Index (FI):`, `curv -- Intrinsic Curvature Index - positive (ICIp):`,
   `... - negative (ICIn):`, `... - natural  (ICIt):` (two blanks): FI's natural integral, K's positive, negative and natural ones, each
   divided by 4 in float, by pi in double and stored as float.
6. With two maps or more, on the log: an empty line and `Mean across <n> curvatures: %8.4e +- %8.4e`: the mean of the maps' means
   and `sqrt(sum of squares / n - mean^2)`, in double.
7. Two empty lines on the log; status 0 (FS-1631).

The warning **(observed)**: an empty line, `\t\t***WARNING!***`, `\tSome error has occurred while reading '<hemi>.<file>'.`, `\tThis
might be due a vertex incompatibility`, `\tbetween the surface '<hemi>.<surface>' and curv '<hemi>.<file>'.`, an empty line, `\tYou might be
able to correct this by re-running`, `\t'mris_make_surfaces' on this dataset.`, an empty line, `\tSkipping this (and any remaining)
curvature files.`, `\tAny measurements / calcuations that depend on the`, `\tcurvature file will be skipped.`, `\t\t*************`, an empty line.

## 3. The maps

A map is a value per vertex not left out. A curvature file's is what step 4 made of it. From k1 and k2 (floats): K and H as computed;
`S = (k1 - k2)^2`; `C = sqrt(0.5 (k1^2 + k2^2))` (the sum in float, the rest in double, stored as float); `BE = k1^2 + k2^2`; `FI = |k1|
(|k1| - |k2|)`; `SI = atanf((k1 + k2) / (k2 - k1))`, 0 when they are equal; all else in float. `atanf` is glibc 2.35's in FreeSurfer;
a correctly rounded one changes last bits.

Then, when asked, in this order, in float: divided by the vertex's area; multiplied by it; divided by (area / total area);
multiplied by (area / total area).

`-z <n>`: after each curvature file is read the vertex's curvature, K and H are set to 0 and the surface's extremes of the three
searched again; a number above the number of vertices: `<prog>: target vertex is out of range.`, `ERROR_SIZE`, status 250 (FS-1626,
FS-1627).

## 4. The vertices left out

A filter keeps a vertex when `|value| < |low|`, `|value| >= |high|`, `|K| < |low Gaussian|`, `|K| >= |high Gaussian|`, for those given (a
NaN fails). `Scanning surface for labels and/or filters...` (no right side), the test of every vertex not yet left out, ` [ ok ]`,
`Filtered vertices [ <n> ]`, `Filtered Area (mm^2) [ <float sum of their areas> ]`. Which values, when, and what is counted: FS-1625.
With a filter the metric properties are computed again inside each map's statistics, after its integrals.

## 5. A map's statistics

Computed in this order, then written to the log: the head line, the extremes, the integrals, the histogram.

**The head line**: an empty line, `<map> <mean> +- <std> (using '<hemi>.<file>'):` (the words `<mean>` and `<std>` as they stand; the
curvature file's name, or the surface's for `-G`'s maps), the new line before it and itself left-aligned in 50 bytes; a blank; the
mean `%12.5f`, ` +- `, the standard deviation `%2.4f`, a blank and the unit: `mm^-1` for H, k1, k2; `mm^-2` for the other maps of `-G` (C and
SI too: kept); nothing for a curvature file (the blank stays). Mean and `sqrt(sum of squares / n - mean^2)` in double.

**The extremes** (`-m`, `-h`, `-p`): the smallest and largest value, each at its first vertex, as `<map right-aligned in 10> Min:`
padded to 50, `%12.5f at vertex %-8d`; and ` Max:`. Where the extremes the library keeps with the surface (K's, H's, else the
curvatures') differ, two lines each on standard error: an empty line, `WARN:` and the map right-aligned in 5, ` lookup   min:` left-aligned
in 40, `%f`; `WARN:<map>` with ` explicit min:`, `%f`, a tab, `vertex = <n>`; the same with `max`. FreeSurfer's library starts the extremes
of the functions of k1 and k2 from the first vertex's previous map (FS-375), hence such warnings in every run of recon-all's call.
The searched extremes are the surface's from then on.

**The integrals**: over the vertices counted, the double sum of `value x area` (the product in float), the float sum of the areas, the
number: natural (all, the value), rectified (all, its magnitude), positive (value at least 0), negative (below 0, the magnitude).
The mean is the sum over the number, the area-normalized integral the sum over the area (in double, stored as float), both 0
without vertices (and for one: FS-1629), both multiplied by `--postScale` in float. The first integral of the run with
`--filterLabel` writes the vertices it counted as a label (positions the surface's, values 0) and reports `Label size [ <n> ]`.

The lines, each `<map right-aligned in 10>` and the text left-aligned in 40:

| Text | Value |
|---|---|
| ` Curvature Calculation Type:` | `%12s`: `discrete` or `2nd order form` |
| ` Mean Vertex Separation (Whole Surface):` (`(ROI Surface)` with a label or filter) | `%12.5f +- %2.5f mm` |
| ` Total Surface Area:` | `%12.5f mm^2` |
| ` Total Number of Vertices:` | `%12.5d` |
| ` Average Vertex Area (Whole Surface):` | `%12.5f mm^2` |
| with a label or a filter: ` ROI Surface Area:` | `%12.5f mm^2` (the natural integral's area) |
| ` ROI Number of Vertices:` | `%12.5d` |
| ` ROI Surface Area Percentage:`, ` ROI Surface Vertex Percentage:` | `%12.2f%` of the whole surface's (in float) |
| ` Average Vertex Area (ROI Surface):` | `%12.5f mm^2` (area over number, in float) |
| ` Natural Surface Integral:`, ` Rectified ...`, ` Positive ...`, ` Negative ...` | `%12.5f` |
| ` Mean Natural Surface Integral:`, ... | `%12.5f across <n> (%05.2f%) vertices` |
| ` AreaNorm Natural Surface Integral:`, ... | `%12.5f across %f (%05.2f%) mm^2` |

The percentages of the last two groups are of the whole surface, or with `--regionalPercentages` (and a label or filter) of the
filtered number and area of §4.

**The histogram** (`-h`, `-p`): the range is the map's extremes, or `-i` and `-j` when they lie inside them; the bins' size `(max -
min) / n` in double (FS-1624, FS-1634). Max not above min: `<prog>: f_maxCurv (%f) < f_minCurv (%f)`, `ERROR_SIZE`, status 250. The end `min + n
size` past max once both are multiplied by 1e10 and cut to 64-bit integers: `<prog>: Invalid <binSize> and <bins> combination`, status
250. On the log: an empty line, `<map in 10> bin size = %f`, `<map in 10> surface vertices = <n>`; the sorted values counted: bin i (from
`i size + min` to `(i + 1) size + min`, both inside) starts where the last bin found its first value above its end (from the same
value again when it found none), and the counting stops when as many values as there are have been counted; with `-q` a value
within n steps of a border (as ordered 32-bit integers) counts too and does not end its bin; `<map in 10> sorted vertices = <n>`, `<map
in 10> ratio = %f`. Printed (never on the log): `\tbin start`, `\tbin end` right-aligned in 20, `\tcount` in 20; per bin three `%20.4f` and a
blank. A map's histogram file gets `%f\t%f\t%f` per bin. Which vertices are counted: FS-1628.

**What the clean room saw from outside (observed)** (relay 57; the eighth chain's 47 to 53; where the text above can be read otherwise, this holds):

- The extremes' lines: `WARN:` and the map in 5, then the words left-aligned in 40 of their own, so the number begins at column 50. K's and H's lookup are their own extremes, which a weight does not change; for every other map a weight gives new extremes, begun with the first vertex's number from before (FS-375's way).
- §3: the weights are applied to curvature files too, after `-n`; the files `scaled` and `norm` are written before them.
- A share is `100 a / b`, the product first, in `float`.
- The histogram's table: `\tbin start` and `\tbin end` **left**-aligned in 22, `\tcount`. A range of NaN goes on (status 0): only `max <= min` ends the program.
- §4, after a filter with `-G` (discrete): the faces around each vertex stay in the order that the discrete curvatures put them in, so the vertices' areas added up again have other last bits. `-G` with no vertex left (filters that leave none): `mrisurf_metricProperties.cpp:4260 mris->dist_nsize == 0` and a crash, in both methods: **FS-2436** (an empty label file does not get there).
- §1: `-o` writes the curvature files too.

## 6. The files

- **The log** `<stem>`: added to at its end. Not opened: `<prog>: Could not open file '<stem>' for appending.\n`, `ERROR_NOFILE`,
  status 255.
- **The histograms' files** (`-o` with `-h` or `-p`): `<stem>.<hemi>.<surface>.<suffix>.hist`, created before anything is analysed: `norm`
  with `-n`; with `-G` `K`, `H`, `K1`, `K2`, `S`, `C`, `BE`, `SI`, `FI` (`SI` created empty without `--shapeIndex`); `scaled` with `-c` or `-d`
  and `-e`. Not created: `<prog>: Could not open file '<file>' for writing.\n`, status 255 (SI's only with `--shapeIndex`). FS-1630.
- **The curvature files** (`--writeCurvatureFiles`, `-o`): `<hemi>.<surface>.<suffix>.crv` in the surface's folder, the binary curvature
  format, every vertex's value (those left out keep what they held): `scaled`, `norm`, `K`, `H`, `K1`, `K2`, `S`, `C`, `BE`, `FI`, `SI`.

## 7. Threads

The surface read and the metric properties run on FreeSurfer's OpenMP threads; the rest is serial. The results do not depend on
the count **(observed: the files of recon-all's calls recorded at 4 threads equal the replica's at one)**.

## 8. The defects (`larmorx_core::defects`)

- FS-1623: an option without its value at the end of the arguments: FreeSurfer crashes (status 139; `-o` and `-l` after their left
  column); larmorx reports `mris_curvature_stats: option <option> needs <what>`, status 1.
- FS-1624: `-b`: FreeSurfer computes the size over it; larmorx uses it, and refuses a size not above 0 or whose end passes the range's
  (`Invalid <binSize> and <bins> combination`, status 250).
- FS-1625: the filters: FreeSurfer filters each curvature file once by its value after `-c` and by K while K is still 0, on top of the
  vertices the files before left out, and `-G`'s maps not again; without curvature files it filters once before K by the curvatures, all
  0, and by K. The filtered number and area count every vertex the scan met. larmorx starts each map from the label's vertices and
  filters it by its own values (a file's after `-c`, `-G`'s after the areas' weights) and by K, computed before the first file when a
  Gaussian filter asks for it; the scan's columns are reported per map and count the vertices left.
- FS-1626: `-z` with `-G`: FreeSurfer computes K and H after it; larmorx sets the vertex's K and H (not k1 and k2) to 0 then.
- FS-1627: `-z` with the number of vertices (FreeSurfer writes past them, without a visible effect) or a negative number (a crash,
  status 139 **(observed)**); larmorx: `target vertex is out of range.`, status 250.
- FS-1628: with vertices left out: FreeSurfer's extremes start from the first vertex even when it is left out, and its histograms count
  the vertices left out too; larmorx takes only the vertices counted.
- FS-1629: one vertex counted: FreeSurfer reports its means as 0; larmorx reports them.
- FS-1630: a curvature file's histogram: FreeSurfer creates no `raw.hist` and leaves `norm.hist` and `scaled.hist` empty; larmorx writes
  the curvature files' bins to `norm.hist` with `-n`, else to `scaled.hist` when scaled, else to `raw.hist`.
- FS-1634: that check on the size FreeSurfer computes itself can only fail by rounding, and does by chance for values above about 1e5
  **(observed: a real right hemisphere's folding index, 9 bins, status 250)**; larmorx checks only `-b`'s size, with room for the
  rounding (past the range's end by more than 1e-10 and by more than 1e-9 of the range).
- FS-1631: a curvature or label file that cannot be written: FreeSurfer ends with status 0; larmorx finishes and ends with status 1.
- FS-1632: a surface's or `--filterLabel`'s name of 65,536 bytes or more: FreeSurfer aborts (status 134); larmorx keeps it. More than
  1,000 maps: FreeSurfer writes past an array nothing reads (no visible effect **(observed: 1,002 files)**).
- FS-1633: `-p` below 1: FreeSurfer reports a histogram without bins; larmorx refuses it as `-h` does (status 252).

Kept as FreeSurfer (rule C): the exit status 1 of the help and the version; unknown long options passed over; `-s` without effect; a
curvature file that cannot be read ends the files with status 0; the units of C and SI; `Gb_filter = ` and the histograms' tables on
standard output even with `-o`; the mean across maps of different kinds; the help's text where it differs (`k1.crv` for `K1.crv`).

## 9. Validation plan (for the clean room)

- The 36 recorded calls (six classic and six v8 runs, the six classic runs again at one thread; both hemispheres): the log and the
  eight curvature files each run left, byte for byte; the official program's streams on every run; on every third run `-G
  --continuous --shapeIndex -h 50 -o`, the cortex label with `--regionalPercentages`, and two filters with `-p 9`.
- Black-box cases against the official program (one thread, the oracle-output cache) on a ball's surface made with exact arithmetic
  with curvature files of eighths, one with a NaN, one with an infinity, one too short, and labels (a part without the first vertex,
  one vertex, none, a point without a vertex): every option, the histograms' forms, the filters, the files, the failures.
- Linux-only: a missing folder for the log and the label, names of 65,536 bytes, 1,002 curvature files, `-z` outside the surface.
- Speed at 1, 4 and 8 threads against the official program, alternating, on recorded calls; memory against its peak.
