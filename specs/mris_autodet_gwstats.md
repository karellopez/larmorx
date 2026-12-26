# `mris_autodet_gwstats` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-06: the command line, the statistics, the output file, every message, the exit
statuses, the defects with their switches and the validation plan, §10). Written by the replica's author (track F,
relay 1) as the spec writer: behaviour, maths, conventions and messages, for the clean room, which works from this
file, the library modules' specs and black-box runs of the official program only:

- `specs/freesurfer-io.md`: reading a volume by its name (`MRIread`: the formats, the NaN voxels made 0 with
  `WARNING: <n> NaNs found in volume <name>...`, the messages of a volume that does not read);
- `specs/freesurfer-surfio.md`: the surface read (the formats tried for a name, their messages; the metric
  properties every read computes, §38-46), the vertex normals, the saved coordinate sets, the cached conversion from
  a surface's tkregister RAS to a volume's voxels (§118, FS-604);
- `specs/freesurfer-volume.md`: `MRIclipBrightWM` (the T1's white matter clipped to 110 where the wm volume is at
  least 5, its message), `MRIbinarize` (§ value tests in double), the value range (§8), trilinear sampling (§18);
- `specs/freesurfer-filter.md`: the class statistics (`MRIcomputeClassStatistics`: the border of the labels, the
  `CCS WM` and `CCS GM` lines, FS-560);
- `specs/freesurfer-maths.md`: the histograms (§5: allocation, the zero bin cleared, the highest peak, the full width
  at half maximum);
- `specs/freesurfer-core.md`: the version options (§13), C's `atof` and `sscanf("%d")`, the command-line helpers
  (`ERROR: <option> flag needs <n> argument(s)`, the single-dash hint), the peak virtual memory (`GetVmPeak`), the
  diagnostic settings from the environment (§4).

Conventions: as `specs/freesurfer-surfio.md` §1 (`float` arithmetic single precision with one rounding per operation
in the order written, no fused operations; `double` where said; C's `printf` conversions: `%f` and `%lf` six
decimals, `%g` six significant digits, `%2.1f` one decimal at least two wide). "Prints" is standard output; "reports"
is standard error. **(observed)** marks text taken from runs of the official program.

recon-all runs it twice per subject, after `mris_remesh` and before `mris_place_surface`, in the subject's `mri`
folder: `mris_autodet_gwstats --o ../surf/autodet.gw.stats.lh.dat --i brain.finalsurfs.mgz --wm wm.mgz --surf
../surf/lh.orig.premesh` and the same with `rh` (its text goes into recon-all's log; the file is read by
`mris_place_surface --adgws-in`).

## 1. The command line

The version options first (`--version` or `--all-info` among the arguments: the version report; when they were the
only arguments, status 0: `mris_autodet_gwstats freesurfer 8.2.0` **(observed)**). No argument left: the usage
(§11), status 1.

Then each argument in turn. Compared **without case**: `--help` (the usage and two empty lines, status 1),
`--version` (`8.2.0` and a new line, status 1 **(observed)**), `--debug` (from the next argument on, each argument
is printed before it is looked at: `<n> <argument>` with `n` the number of arguments left counting it),
`--checkopts`, `--nocheckopts`, `--threads <n>` and `--nthreads <n>` (`sscanf("%d")`; a value that does not read
keeps the previous count, 1 at first; the count takes effect at once, a count of 0 or less acting as 1). Compared
**exactly**:

| option | values | effect |
|---|---|---|
| `--o` | file | the output |
| `--i` | volume | the intensity (T1) volume |
| `--wm` | volume | the white-matter volume |
| `--surf` | surface | the one surface; the hemisphere code from its base name (the part after the last `/`): `lh...` 1, `rh...` 2, else -1 |
| `--surfs` | left right | both surfaces |
| `--lh-surf`, `--rh-surf` | surface | the left or right surface |
| `--sd` | folder | prints `using <folder> as SUBJECTS_DIR...` and sets `SUBJECTS_DIR` for the rest of the run |
| `--s` | subject | the subject (§2) |
| `--min_border_white`, `-wlo` | number | `min_border_white` set (`atof`, kept as `float`) |
| `--max_border_white` | number | `max_border_white` set |
| `--min_gray_at_white_border` | number | `min_gray_at_white_border` set |
| `--max_gray`, `-ghi` | number | `max_gray` set |
| `--max_gray_at_csf_border` | number | `max_gray_at_csf_border` set |
| `--min_gray_at_csf_border` | number | `min_gray_at_csf_border` set |
| `--max_csf` | number | `max_csf` set |

A later option replaces an earlier one's value. An option with too few values left: `ERROR: <option> flag needs
<n> argument` (`arguments` for 2) reported, status 255. Anything else: `ERROR: Option <argument> unknown`
reported, and for an argument of two or more characters with one dash then not a dash also `       Did you really
mean -<argument> ?` **(observed: `-o` gives `Did you really mean --o ?`)**; status 255. The usage names
`-seg-wlo` and `-seg-ghi`; only `-wlo` and `-ghi` are options (rule C: kept).

## 2. The checks (in this order; each prints `ERROR: <text>` and ends with status 1)

1. no `--o`: `no output set`;
2. with `--s`: each input not given is made from `$SUBJECTS_DIR` (`(null)` when it is not set) as
   `<SUBJECTS_DIR>/<subject>/mri/brain.finalsurfs.mgz`, `.../mri/wm.mgz`, `.../surf/lh.orig`, `.../surf/rh.orig`
   (the left and right surfaces, so `--s` with `--surf` fails at check 6). FS-1602 (§8);
3. no input volume: `no input volume set`; 4. no wm volume: `no wm volume set`;
5. no surface of any kind: `no surface set`;
6. a left surface and `--surf`: `cannot spec lhsurf and insurf`; a right surface and `--surf`: `cannot spec
   rhsurf and insurf`.

`--checkopts`: status 0 here (nothing printed).

## 3. The header

Printed: `8.2.0`, an empty line, `cd <working folder>` (FS-1601), `setenv SUBJECTS_DIR <value or (null)>`, the
command line (the program's name and each argument after the version options, each followed by one space), an empty
line. Standard output is flushed here.

## 4. The inputs

`Reading in intensity volume <name>` then the T1 volume read; `Reading in wm volume <name>` then the wm volume; with
a left surface `Reading in lhsurf <name>` and the read (hemisphere code 1); with a right one `Reading in rhsurf
<name>` (code 2); with `--surf` `Reading in surf <name>` (the code from §1). A volume or surface that does not read
(the readers' messages, reported) ends the program with status 1 after that read.

## 5. The statistics

The lines the library shows only with a diagnostic setting (`show`) are always shown here, and in `mris_place_surface` too, whatever the environment says: `border white: ...` and `border gray ...` on standard error (`specs/freesurfer-filter.md`) **(observed)**.

Printed in order (values: `float` unless said; `%g`, `%f` as named):

1. `Auto detecting stats`.
2. The T1's bright white matter clipped (`MRIclipBrightWM`, its line).
3. `Binarizing thresholding at 5`; the wm volume binarized: 1 below 5 (compared in double), 255 at or above.
4. `computing class statistics... low=30, hi=110.000000`; the class statistics of the T1 against the binarized
   volume between 30 and 110 (their `CCS` lines) give `white_mean`, `white_std`, `gray_mean`, `gray_std`;
   `white_mean = <%g> +/- <%g>, gray_mean = <%g> +/- <%g>`.
5. `using class modes intead of means, discounting robust sigmas....` (sic). The modes (§6): of the one surface; or
   of the left surface (then `lh_white_mode = <%g>, lh_gray_mode = <%g>`), of the right one (`rh_white_mode = ...,
   rh_gray_mode = ...`), the right one's replacing the left's; with both, `white_mode = (lh + rh) / 2.0` (the float
   sum halved in double, stored as float), the same for gray, and the hemisphere code 3.
6. `white_mode = <%g>, gray_mode = <%g>`; `white_mean = white_mode`, `gray_mean = gray_mode`; `std_scale = 1`;
   `white_std` and `gray_std` divided by `std_scale` (1.0) in double, stored as float.
7. The limits not set on the command line: `min_gray_at_white_border = gray_mean - gray_std`; `max_border_white =
   white_mean + white_std`; `max_csf = gray_mean - max(0.5, variablesigma - 1.0) * gray_std` in double (variablesigma
   3, so 2.0), stored as float; `min_border_white = gray_mean`.
8. `Applying sanity checks, max_scale_down = 0.2`. Each of `min_gray_at_white_border`, `max_border_white`,
   `min_border_white` below `0.2 * <its default>` (the product in double; defaults 70, 105, 85) becomes
   `nint(0.2 * <default>)` (14, 21, 17); `max_csf` below `0.2 * 40` becomes `0.2 * 40` in double, stored as float (8).
   Whether set on the command line or not.
9. `setting MIN_GRAY_AT_WHITE_BORDER to <%2.1f> (was 70.000000)`, the same for `MAX_BORDER_WHITE` (was
   105.000000), `MIN_BORDER_WHITE` (85.000000), `MAX_CSF` (40.000000).
10. Unless set: `max_gray = white_mean - white_std`; `max_gray_at_csf_border = gray_mean - 1.0 * gray_std` in
    double, stored as float; `min_gray_at_csf_border = gray_mean - variablesigma * gray_std` (float product, float
    difference). Each below `0.2 * <default>` (95, 75, 40) becomes `nint(0.2 * <default>)` (19, 15, 8).
11. `setting MAX_GRAY to <%2.1f> (was 95.000000)`, `MAX_GRAY_AT_CSF_BORDER` (75.000000), `MIN_GRAY_AT_CSF_BORDER`
    (40.000000).
12. `MID_GRAY = (max_gray + min_gray_at_csf_border) / 2.0` (float sum halved in double, stored as float).
13. `When placing the white surface`; the placement values (double): `white_inside_hi = 120`, `white_border_hi =
    max_border_white`, `white_border_low = min_border_white`, `white_outside_low = min_gray_at_white_border`,
    `white_outside_hi = (max_border_white + 0 * max_gray) / (0 + 1.0)` (in double; so `max_border_white`, NaN when
    `max_gray` is infinite); printed as `  white_border_hi   = <%g>;`, `  white_border_low  = ...;`,
    `  white_outside_low = ...;`, `  white_inside_hi   = ...;`, `  white_outside_hi  = ...;`.
14. `When placing the pial surface`; `pial_inside_hi = max_gray`, `pial_border_hi = max_gray_at_csf_border`,
    `pial_border_low = min_gray_at_csf_border`, `pial_outside_low = 10`, `pial_outside_hi = (max_csf +
    max_gray_at_csf_border) / 2` in **float**; printed `  pial_border_hi   = <%g>;`, `  pial_border_low  = ...;`,
    `  pial_outside_low = ...;`, `  pial_inside_hi   = ...;`, `  pial_outside_hi  = ...;`.

## 6. The class modes of a surface

The surface's current coordinates are first copied into its white set. Then:

1. The T1's range (`MRIvalRange`: from 10000 and -10000, so the minimum is at most 10000 and the maximum at least
   -10000; NaN voxels passed over); `nbins = ceil(max - min) + 1` (float difference, float ceiling, plus 1 in float,
   truncated to an integer); `MRIScomputeClassModes(): min=<%g> max=<%g> nbins=<n>`.
2. Three histograms of `nbins` bins (a negative count fails as the histogram allocation does): bin `b`'s value
   `min + b` (float), width 1.
3. The current coordinates saved, the white ones made current, the metric properties computed (the normals).
4. For each vertex not ripped, in order: the point `p - 1.0 * n` (position and normal widened to double; the product
   by 1.0 is exact) taken to voxels through the cached conversion and sampled (trilinear); its bin `nint(value -
   min)` (in double; `nint` rounds half away from zero) counted in the white histogram; then `p + 1.0 * n` the same
   into the gray histogram. A bin outside the histogram: FS-1600 (§8).
5. (Not on this program's paths: with CSF asked for, the pial set made current, the properties computed, the points
   `p - 0.5 n` into the gray histogram and `p + 0.5 n` into a CSF histogram, each only when inside the volume.)
6. Each histogram's zero bin cleared (the count of the first bin whose value is at least 0, unless bin 0's value
   exceeds the width); the highest peak (the first bin of the largest count above 0; none: -1); the mode the peak's
   bin value (a peak of -1: the value before the first bin, 0 here: FS-22); the deviation `fwhm / 2.3` (the full width
   at half maximum, float, divided in double, stored as float).
7. `intensity peaks found at WM=<nint(mode)>+-<%2.1f>,    GM=<nint(mode)>+-<%2.1f>` (four spaces before `GM`).
8. The saved coordinates made current again and the metric properties computed.

The deviations of the modes are printed only; the limits use the class statistics' deviations (§5).

## 7. The output file and the end

The file (`fopen` for writing; FS-1603) holds, one per line: `hemicode           <%d>`, then `white_border_hi    `,
`white_border_low   `, `white_outside_low  `, `white_inside_hi    `, `white_outside_hi   ` (`%lf`), `pial_border_hi
`, `pial_border_low   `, `pial_outside_low  `, `pial_inside_hi    `, `pial_outside_hi   ` (`%lf`; the names padded as
written: four spaces after `pial_border_hi`), `use_mode 1`, `variablesigma 3.000000`, `std_scale 1.000000`,
`adWHITE_MATTER_MEAN 110.000000`, `MAX_WHITE 120.000000`, `MIN_BORDER_WHITE 85.000000`, `MAX_BORDER_WHITE
105.000000`, `MAX_GRAY 95.000000`, `MID_GRAY <%f>`, `MIN_GRAY_AT_CSF_BORDER 40.000000`, `MAX_GRAY_AT_CSF_BORDER
75.000000`, `MIN_CSF 10.000000`, `adMAX_CSF 40.000000`, `white_mean`, `white_mode`, `white_std`, `gray_mean`,
`gray_mode`, `gray_std`, `min_border_white`, `max_border_white`, `min_gray_at_white_border`, `max_gray`,
`min_gray_at_csf_border`, `max_gray_at_csf_border`, `min_csf` (10), `max_csf` (each `<name> <%f>`),
`max_gray_scale 0.000000`, `max_scale_down 0.200000`. 40 lines **(observed)**.

Then printed `#VMPC# mris_autodet_gwstats VmPeak  <kB>` (two spaces) and `mris_autodet_gwstats done`; status 0.

## 8. The defects (`larmorx_core::defects`)

- FS-1600: a sample whose bin falls outside the class histograms (a volume whose voxels are all above 10000 keeps the
  range's minimum at 10000 while its white matter, clipped to 110, samples far below it; a NaN sample gives the bin
  of `INT_MIN`): FreeSurfer counts it in memory outside the histograms (the result depends on that memory; observed:
  a run that ends with status 0 and values unlike its data). larmorx leaves the sample out, in both modes, noted.
- FS-1601: a working folder of 2,000 bytes or more: FreeSurfer prints `cd ` followed by memory contents **(observed:
  8 bytes of binary)**. larmorx prints the whole name by default; `reproduce` prints nothing after `cd `.
- FS-1602: `--s` with a path of 2,000 bytes or more (the folder, subject and file name): FreeSurfer aborts
  (`*** buffer overflow detected ***: terminated`, status 134; standard output not yet flushed is lost). larmorx keeps
  the whole path by default; `reproduce` aborts the same way.
- FS-1603: an output that cannot be opened: FreeSurfer writes nothing, prints its last two lines and ends with status
  0. larmorx reports `ERROR: could not open <file> for writing: <reason>` and ends with status 1 by default;
  `reproduce` ends as FreeSurfer.
- The library's: FS-22 (a histogram without a peak reads the value before its first bin, 0), FS-249 (a volume name of
  1,024 bytes or more), FS-604 (the cached conversion), FS-12 (`nint` of a value beyond `int`).

Kept as FreeSurfer (rule C): `--help` and `--version` end with status 1; the usage's `-seg-wlo`/`-seg-ghi`; an
override below the sanity floor is raised; `--s` with `--surf` fails; `--threads` with a value that does not read
keeps the previous count.

## 9. Threads

FreeSurfer runs the surface read's loops and the metric properties' loops on its OpenMP threads (`--threads`, else
`OMP_NUM_THREADS`); its results do not depend on the count **(observed: the files recon-all's calls wrote at 4 threads equal the
replica's at one)**, and neither may the clean room's. The class modes' samples are serial.

## 10. Validation plan (for the clean room)

- The recorded calls (six classic and six v8 runs, the six classic runs again at one thread; both hemispheres): the
  file each run left, byte for byte **(observed: 36 of 36 reproduced by the replica)**, and the official program's
  two streams (the working folder and `VmPeak` masked). On every third run also `--surfs` with both hemispheres and
  `--lh-surf` with `-wlo 75 --max_csf 50 -ghi 88.5`.
- Black-box cases against the official program (one thread, the oracle-output cache) on 32^3 volumes and surfaces
  made with exact arithmetic: a white block of 12^3 voxels (105 to 120), a gray shell three voxels thick (55 to 75),
  dark voxels outside (15 to 25), the wm volume 110 in the block with some voxels 3; the block's boundary as a
  surface (two triangles per voxel face, outward), and the same with every other vertex a quarter step out. The
  recorded call on each; a name without a hemisphere; `--surfs`, `--lh-surf`, `--rh-surf`; every override (with
  values `80.5`, `1e1`, `90x`, `abc`), `-wlo -3 -ghi 2`; a float T1; a T1 of zeros (no peak); NaN voxels;
  `--threads`, `--debug`, a repeated `--surf`, `--NTHREADS abc`, `--nocheckopts`; `--sd . --s subj` (gzip-stored
  MGZ inputs) and `--s` with `--i` and `--rh-surf`; `--checkopts`; no argument, `--help`, `--HELP`, `--version`
  alone and with others, `--Version`; every check of §2; every option error of §1; a T1, wm volume and surface that
  do not exist, the right surface of `--surfs` missing; an output in a missing folder (FS-1603). Compare the exit
  status, both streams (the folder after `cd`, `VmPeak`, and the folder of a missing volume masked) and each output's
  bytes. **(observed: 40 of 40 identical for the replica with `reproduce`)**.
- Linux-only cases: working folders of 1,999 and 2,000 bytes (FS-1601 at 2,000 only), `--s` paths of 1,999 and 2,000
  bytes (FS-1602 at 2,000; at 1,999 FreeSurfer's volume read itself crashes on the name, FS-249).
- Speed at 1, 4 and 8 threads against the official program (`OMP_NUM_THREADS`), alternating, on recorded calls;
  memory against the official program's peak (`tests/parity/test_memory_peak.py`'s rule; **(observed)** about 210
  MiB for FreeSurfer on a recorded call).

## 11. The usage text **(observed)**

On standard output (no argument; `--help` adds two empty lines):

```

PROGRAM: mris_autodet_gwstats
Manages the computation of the gray/white statistics used to place the 
  white and pial surfaces (currently in MRIScomputeBorderValues()
 --o outputfile : output text file with stats
 --i  T1wvolume (usually brain.finalsurfs.mgz)
 --wm wmvolume  (usually wm.mgz)
 --surf  surf (usually ?h.orig)
 --surfs lhsurf rhsurf 
 --lh-surf lhsurf 
 --rh-surf rhsurf 
 --s subject : reads in brain.finalsurfs.mgz, wm.mgz, lh.orig and rh.orig
 --sd SUBJECTS_DIR 
 --min_border_white MinBW : Min border white  (can also use -seg-wlo for compatibility)
 --max_border_white MaxBW : Max border white
 --min_gray_at_white_border MinGWB
 --max_gray MaxG (can also use -seg-ghi for compatibility)
 --max_gray_at_csf_border MaxGCSFB
 --min_gray_at_csf_border MinGCSFB
 --max_csf MaxCSF

```
