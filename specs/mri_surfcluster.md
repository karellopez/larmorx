# `mri_surfcluster` (FreeSurfer 8.2.0): behaviour spec

Status: complete (relay 56 of the spec writer, 2026-12-27; there is no replica yet). Behaviour, conventions and messages, for the clean room (`larmorx-fs-cortex`), which works from
this file, `specs/freesurfer-surfio.md` (**§132: the clusters themselves**; surfaces, annotations, `.w` and curvature files), `freesurfer-volume.md` (`MRIfdr2vwth`'s threshold, `FixMNITal`, `DevolveXFM`),
`freesurfer-io.md` (volumes, labels, colour tables), `freesurfer-maths.md` (§5's histograms), `freesurfer-core.md` (version options, messages) and black-box runs of the official program only.

The program finds the clusters of a map on a surface: connected vertices whose value passes a threshold. It lists them (largest value, area, Talairach place, structure), can give each a probability (from
simulations made by `mri_glmfit --sim`, or from the theory of Gaussian random fields), and writes the map without what lies outside them, their numbers, labels or an annotation. Neither recon-all nor fMRIPrep runs it; the group analysis scripts do (`mri_glmfit-sim`).

Conventions: lines on standard output unless said otherwise; "stops" means status 1; `(null)` is a name never given; `%g`, `%f`, `%lf` are C's formats; numbers are read as `sscanf` reads them (unchanged without a number: `--fdr-log10 x` takes the rate as it stood, -1, and makes 10 of it). The thresholds are `double` as they are read, and so they are printed, adjusted (§3) and compared with a simulation's (`--thmin 1.30000001` is another number than 1.3, though both are shown as `1.300000`); **the clusters' search takes them as `float`** (a value of 1.3f passes `--thmin 1.3`). `--minarea` and `--mask-thresh` are `float` as they are read, and the mask's values are compared in `double` (0.4f does not pass `--mask-thresh .4`).

## 1. The command line

The version options first (`freesurfer-core.md` §13). Without arguments: the usage, status 1; `--help`: the usage, an empty line, the version, an empty line, the help, status 1 (both texts: run the official program); `--version`: the version alone, status 1. Options in order; those marked * in any case of their letters.

| Option | Meaning (default) |
|---|---|
| `--in`, `--src <file> [<format>]` | the values; the format is the next word unless it begins with `--` (`curv`, `paint`, `w`, else a volume's; a name no format has is as none) |
| `--subject`, `--srcsubj <s>`; `--hemi <lh or rh>`; `--surf`, `--srcsurf <name>` (`white`); `--surfpath <file>` | the surface: `<SUBJECTS_DIR>/<s>/surf/<hemi>.<name>`, or this file. `average7` as subject stops with six lines unless `--really-use-average7` came before (then four lines, and `--no-fix-vertex-area`) |
| `--frame`, `--srcframe <n>` | the volume's frame (0; below 0: 0) |
| `--thmin <t>`, `--thmax <t>`; `--sign`, `--thsign <abs, pos or neg>` (`abs`) | the threshold; none above by default; the sign |
| `--no-adjust`* | no change of the thresholds for one sign (§3) |
| `--fdr <q>`, `--fdr-log10 <x>` (`q = 10^-x`) | the threshold by a false discovery rate; it wins over `--thmin` |
| `--minarea <mm2>`; `--nclusters-max <n>` | smaller clusters given back; at most the first `n` |
| `--clabel <label>`, `--cortex` (`<s>/label/<hemi>.cortex.label`), `--mask <volume>`; `--clabelinv`*, `--mask-inv`* | where to look; or everywhere else |
| `--mask-thresh <t>` (0.5), `--mask-sign <abs, pos or neg>` | the mask's vertices: magnitude above `t`; the sign has no effect (FS-2385) |
| `--csd <file>` (more than one: merged), `--csd-out <file>`, `--csdpdf <file>`, `--csdpdf-only` | simulations (§4) |
| `--fwhm <mm>`, `--fwhmdat <file>` (its first number) | probabilities of a random field of this smoothness (§5) |
| `--bonferroni <n>`*; `--cwpvalthresh <p>` | a correction for `n` spaces; clusters with a larger probability removed (only with `--csd` or `--fwhm` and `p` above 0; else nothing is pruned or said, though the table has its line `# CW PValue Threshold: `) |
| `--fwhm-map <volume>` | the areas weighed by a map of the smoothness (surfio §132.3); read at once (not there: stops) |
| `--sum <file>`, `--pointset <file>`, `--maxareafile <file>`, `--maxcwpval <file>` | the table; the clusters' places; the first cluster's area; its probability |
| `--o <file> [<format>]`, `--ocn <file> [<format>]`, `--cwsig`, `--ocp <file> [<format>]`, `--vwsig <file>`, `--vwsigmax <file>` | maps (§6). A format given or, without one, found from the name (none found: `paint`); that of `--cwsig` is read and not used. `--ocp` is another name of `--cwsig` |
| `--olab <base>`, `--oannot <file>` | the clusters as labels, as an annotation |
| `--annot <name>` | the structure of each largest value: `<s>/label/<hemi>.<name>.annot` |
| `--centroid`; `--sig2p-max`, `--bonferroni-max <n>`* | the table's columns (§6) |
| `--xfm <file>` (`talairach.xfm`); `--fixmni`*, `--nofixmni`*, `--no-fixmni`* | the transform in `<s>/mri/transforms`; its MNI305 places turned to Talairach's (on) |
| `--use-avg-vertex-area`, `--no-use-avg-vertex-area` | the variable `FS_CLUSTER_USE_AVG_VERTEX_AREA` set to 1, 0 (surfio §132.3) |
| `--no-fix-vertex-area` | prints `Turning off fixing of vertex area`; a vertex's area is half, not a third, of its faces' |
| `--sd`, `--subjectsdir <folder>` | `SUBJECTS_DIR` |
| `--nth <n>`, `--synth <f>` | nothing (their lines in the settings apart) |
| `--debug`*, `--diag`* `<n>` | each option, the clusters twice more; a diagnostic level (**never given to an official program**) |

Errors while they are read: a missing value: `ERROR: <option> flag needs 1 argument` on standard error, status 255; an unknown option: `ERROR: Option <o> unknown`, after one dash also `       Did you really mean -<o> ?`, standard error, status 255; `ERROR: hemi = <h>, must be lh or rh`; `ERROR: thsign = <x>, must be abs, pos, or neg` (`masksign`); `ERROR: thmin = %g, must be >= 0` and
`       use sign to set sign` (`thmax`; `maskthresh`, `       use masksign to set sign`); `ERROR: opening <file>` (`--fwhmdat`); all of these stop.

Checks after all options, in this order, each a line that stops: `ERROR: need --csd with --csd-out `; (`Merging CSD files`, and the merged file is written); `ERROR: need --csd with --csdpdf` (no line end); (`Creating CDFs from CSD files`, the file written; in a folder that is not there `ERROR: could not open <file>` and it goes on, where `--csd-out` says the same and stops; with `--csdpdf-only` the end here, status 0; without `--csdpdf` that word does nothing); with a simulation: hemisphere and subject are the simulation's unless given
(another one: `ERROR: you have specified hemi=<h> on cmdline, but` or `srcsubjid=<s>`, and `CSD file was created with <x>`), `thmin` too (another number: `thmin=%f`, `%lf`); `ERROR: you cannot specify a minarea with --csd`; `csd->threshsign = %g`, and **the sign is the simulation's** (above 0.5 `pos`, below -0.5 `neg`, else `abs`), whatever `--sign` says; `ERROR: need csd with --vwsig`; then `thsign = <name>, id = <1, 0 or -1>`;
`ERROR: srcid must be supplied`; without `--surfpath`: `ERROR: hemi must be supplied`, `ERROR: srcsubjid must be supplied`; (without a subject no `fixmni`); `ERROR: thmin or fdr must be supplied`; `ERROR: cannot write to <file>` for `--sum`, `--o`, `--ocn` whose folder cannot be written to; `ERROR: SUBJECTS_DIR not defined in environment` (standard error); `ERROR: for source format = paint, frame must be 0`; `ERROR: cannot specify both --clabel and --cortex`;
`ERROR: cannot specify both --clabel and --mask`; `ERROR: must specify a --clabel or --mask with --mask-inv`.

Then the settings: `version <v>`, then `%-14s = ` lines: `hemi`, `srcid` (`<file> <format>`), `srcsubjid`, `srcsurf`, `srcframe`, `thsign`, `thmin`, `thmax`, `fdr`, `minarea` (`%g`), `Bonferroni      = <n>` when not 0, `xfmfile`, `clabelfile` and `clabelinv` with a label, `nth         = <n>`, `outid    = <file> <format>`, `ocnid    = ...`, `sumfile  = <file>`, `subjectsdir`, `FixMNI = <0 or 1>`, `synthfunc = <f>` (see a run).

## 2. What is read

1. The mask: `Found <n> vertices in mask` (none: `No voxels found in mask, so exiting now`, status **0**), the same line again, `Found <n> points in clabel.`: vertex number = the voxel's place, columns fastest. A label: `Loading clabel <file>.` (`ERROR reading <file>` on standard error stops), `Found <n> points in clabel.`. A mask that cannot be read stops with its reader's messages. A vertex the surface does not have: FS-2387.
2. With a subject the transform (`freesurfer-volume.md`'s `DevolveXFM`, its messages when it stops): a line of `-` with `XFM matrix (RAS2RAS)`, `<SUBJECTS_DIR>/<s>/mri/transforms/<file>`, the matrix, a line of `-`.
3. `Reading source surface <file>`; `mri_surfcluster: could not read surface <file>`, status 255 (with `--surfpath` the name comes from memory never written: FS-2386); `Done reading source surface`. `Reading annotation <file>` (`ERROR: reading <file>` stops). `Computing metric properties`.
4. `Loading source values`. `curv`: `Reading curvature file <SUBJECTS_DIR>/<s>/surf/<hemi>.<file>`; `paint`, `w`: a `.w` file (vertices it does not name: 0); each stops after its reader's messages. (Before a curvature file is read, by its format or by its content, the program writes out what it has said.) Else a volume: `ERROR: could not read <file> as type <format>`; more than one row or slice: `Reshaping <rows x slices>`; `ERROR: dimension inconsistency in source data`, `       Number of surface vertices = <n>`, `       Number of value vertices = <m>` on standard error; `ERROR: desired frame (<f>) exceeds number available (<n>)`.
5. **Where it looks**: with a label or mask its vertices (or all others with the inverse); the values elsewhere become 0. `number of voxels in search space = <n>`. `Done loading source values (nvtxs = <n>)`, `overall max = %g at vertex <v>`, `overall min = ...` (the first of equal ones, after the zeros were set), `surface nvertices <n>`, `metric props tot surface area %f`, `group_avg_vtxarea_loaded <0 or 1>`, `masked surface area %f`: the vertices' areas inside, summed in `float` (the group's own areas when `<surface>.avg.area.mgh` is there).

## 3. The threshold and the clusters

1. `--vwsig` (§4.4).
2. `--fdr`: `Setting voxel-wise threshold with FDR = %lf`, `Assuming input map is -log10(p)`. Over the vertices inside whose value does not have the wrong sign (0 has neither): `p = 10^-|v|`; the threshold is `freesurfer-volume.md`'s `fdr2vwth` of them, then `-log10` of it: `MRISfdr2vwth(): np = <count>, nv = <vertices>, fdr = %g, vwth=%g`, `FDR Voxel-wise threshold is %g`. No such vertex: `WARNING: MRISfdr2vwth(): no vertices met threshold`, `ERROR: computing FDR threshold`, stops.
3. For one sign, without `--no-adjust`: `Adjusting threshold for 1-tailed test.`, `If the input is not a -log10(p) volume, re-run with --no-adjust.`: `log10(2)` taken off `thmin`, and off `thmax` when that is above 0 (a two-sided test's `-log10(p)` read as a one-sided one's; the false discovery rate's threshold too). Else `NOT Adjusting threshold for 1-tailed test`. `thminadj = %g`.
4. `Searching for Clusters ...`, `thmin=%f (%f), thmax=%f (%g), thsignid=<n>, minarea=%lf` (each threshold as given, then adjusted), the clusters of surfio §132.1 with the adjusted ones, `minarea` and the transform; `Found <n> clusters`, `Max cluster size %lf` (0 without one; the search for the largest begins with the first cluster's: `-nan` where `--fwhm-map` is 0 everywhere). With `--nclusters-max n` and more: `Only reporting on <n> clusters`: the largest `n` (§132.4's order, all probabilities still 0) stay; the others' vertices belong to none.
5. `INFO: fixing MNI talairach coordinates` and the largest values' places through `FixMNITal` (not the centroids').
6. The probabilities (§4.3, then §5's in their place when both are asked for), then `--bonferroni n`: `1 - (1 - p)^n` of all three numbers. Sorted again (§132.4: the smallest probability first). **This second sort is of the list alone** (FS-2377): the vertices keep the numbers of the first order, that of the areas. From here a vertex's number is taken for a place in the new list by `--cwsig`, `--cwpvalthresh` and `--olab`; `--ocn` and `--oannot` write the old numbers, unless `--cwpvalthresh` has renumbered them by those places. With `--csd` alone the two orders are one (a larger area never has a larger probability); with `--fwhm` they are not (the areas order the first, the counts of vertices the second). `--maxcwpval`: the first cluster's as `%10.5lf`, `1.0` when there is no cluster **or one alone** (FS-2382). `--cwpvalthresh p`: `Pruning by CW P-Value %g`, §132.4's pruning.

**Without a subject** (`--surfpath` alone) there is no transform and every place in the table is `0.0 0.0 0.0` (FS-2392).

## 4. Simulations (`--csd`)

**4.1 The file** (`mri_glmfit --sim`'s). Words apart from blanks and line ends. A word `#` begins a header entry, its name the next word: `simtype <w>`, `anattype <w>` (after `surface` also `<subject> <hemi>`), `thresh`, `threshsign`, `nullfwhm`, `varfwhm`, `searchspace` (`double`), `seed` (whole), `contrast <w>`, `FixGroupSubjectArea <n>`, `nrepetitions <n>` (the count of simulations for a surface; the lists are made here), `nreps <n>` (a volume's count; for a surface anything but -1:
`ERROR: this CSD file (<file>) is an older version and`, `is incompatible with post-Dec08 versions of FreeSurfer`, stops); any other name: the rest of its line passed over. Any other word is the number of a simulation, not used; after it the count of clusters, the **largest cluster's area**, the **largest significance**, and, when the line goes on, the largest statistic. `ERROR: CSDread(): could not open <file>` stops; `ERROR: csd must have anattype of surface` stops. Rows without a count before them, or more rows than it says: FS-2389; fewer: the missing ones count as 0.

**4.2 Several files** are put one after the other, in the order given. They must agree: `ERROR: CSDmerge: CSDs have different <sim types | anat types | FixGroupSubjectArea flags | contrasts | thresholds | threshold signs | search spaces | null fwhm | variance fwhm>` (search spaces to 0.01, with a second line `%g %g   %g` and a comma on a third; subject and hemisphere are not compared), and `ERROR: CSDmerge: CSDs have same seed`, seed by seed against the first file's. `--csd-out` and the head of `--csdpdf`'s file:
`# simtype <w>`, `# anattype surface  <subject> <hemi>`, `# FixGroupSubjectArea <n>`, `# merged      0` (0 also after a merge), `# contrast    <w>`, `# seed        <the first's>`, `# thresh      %lf`, `# threshsign  %lf`, `# searchspace %lf`, `# nullfwhm    %lf`, `# varfwhm     %lf`, `# nrepetitions <n>`, three `# NOTE: ` lines, `# <version>`, `# nreps       -1`, `# FixSurfClusterArea 1`, `# <version>`; then `--csd-out`: `# LoopNo nClusters MaxClustSize        MaxSig    MaxStat` and a row each: `%7d       %3d      %g          %g     %g`
(numbered from 0).

**4.3 A cluster's probability.** With `a` its area and the `N` simulations' largest areas: `k` = the mean, cut to a whole number, of how many are above `a` and how many are at or above it; 0 becomes 1; `p = k / N`. (With the variable `FS_CSDPVALCLUSTSIZE_GTE` set, to anything: `Using GTE ===================================` for each cluster, and `p = (n + 1) / (N + 1)`, `n` those at or above.) **Its 90 % limits**, from the binomial distribution `B(N, p)`, `F` its cumulative probability: the upper one the first `j` with `F(j) >= 0.9`, over N; the lower one the first
`j` below that with `F(j) > 0.1`, over N; none such: **-1 / N** (`p` = 1, every cluster smaller than all simulated ones: FS-2381). A file with `nrepetitions 0`: FS-2376.

**4.4 `--vwsig`: each vertex's own significance**, corrected by the largest significance of each simulation: `Computing voxel-wise significance`; for a value `v` not 0: `p` the share of simulations whose largest significance is beyond `v` (in magnitude for a sign of 0; above it for `pos`, below for `neg`), with `--bonferroni n` `1 - (1 - p)^n`, and the number written is `-log10(p)` with the sign of `v`; a value beyond every simulation gets **infinity** (`p` = 0; the clusters' rule of at least one is not used here: FS-2391, kept in both modes). `CSDpvalMaxSigMap(): found <vertices not 0>/<all> above 0, max=%g`: the largest in the simulations' sense
(magnitude, highest, lowest; from 0). The map has a new volume's geometry, not the values', **and from then on so have the volumes of `--o` and `--ocn`**. A value that is no number has the probability 1 (its sign is taken for negative). `--vwsigmax` (only with `--vwsig`): that largest number, `%10.5f`.

**4.5 `--csdpdf`**: after §4.2's head (a first line `# CSD PDF/CDF`): `# nbins <b>`, `b` the whole part of the root of N (at least 1); `# BinNo  MaxClustBin MaxClustPDF MaxClustCDF GRFCDF    MaxSigBin MaxSigPDF MaxSigCDF`; a row for each bin, `%4d      %f   %f     %f  %f     %f  %f  %f ` (a blank at the end): the histogram of the largest areas between their smallest and largest (`freesurfer-maths.md` §5's `HISTObins` and `HISTOcount`; shares of N), 1 less its running sum, `1.0`, and the same for the significances (their running sum from the last bin down when `threshsign` is below 0). The bins' two ends, the shares (a quotient of two `float`s) and their running sum are `float`s; `1.0 - sum`.

## 5. Random fields (`--fwhm`)

`GRF: fwhm = %g, dist = %g, fwhmvtx = %g, thmin = %g, grfnsearch = %g`: `dist` the mean distance between neighbouring vertices, `f = fwhm / dist`, `S` the count of vertices inside (halved for `abs`), `thmin` as given or by the false discovery rate, **not** the adjusted one. With `P = 10^-thmin`, `u` the standard normal's value that is passed with probability `P`, `W = f / sqrt(4 ln 2)`:

`E = exp(-u² / 2) u (2 π)^(-3/2) S / W²`, `b = E / (S P)`, `p = 1 - exp(-E exp(-b n))`

(Friston et al. 1994; Hayasaka and Nichols 2003, two dimensions; `n` the cluster's count of vertices), doubled for `abs`; its limits are 0. **A threshold below 0.30103** (`P` above a half) makes `u` and `E` negative and `p` a number without meaning, -8.8e36 in one call (0 for a threshold of 0); doubled, `p` can pass 1: FS-2393. (FreeSurfer's normal and binomial functions are good to 1e-14 or so; the table shows five decimals.)

## 6. What is written

1. **`--sum`**: `# Cluster Growing Summary (mri_surfcluster)`, `# <version>` twice, `# CreationTime <time>`, `# cmdline <words>`, `# cwd`, `# sysname  `, `# hostname `, `# machine  `, `# FixVertexAreaFlag <1, or 0>`, `# FixSurfClusterArea 1`, `# `, `# Input      <file>`, `# Frame Number      <n>`, `# srcsubj`, `# hemi`, `# surface <name>`, `# group_avg_surface_area %g`, `# group_avg_vtxarea_loaded <n>`, `# annot <name>` when asked for, `# SUBJECTS_DIR`, `# FDR %lf` when used, `# SearchSpace_mm2 %g`, `# SearchSpace_vtx <n>`, `# Bonferroni <n>`, `# Minimum Threshold %g`,
   `# Maximum Threshold infinity` (without `--thmax`; else `%g`: `--thmax 0` prints `0` and is no upper threshold), `# Threshold Sign    <name>`, `# AdjustThreshWhenOneTail <1 or 0>`, `# CW PValue Threshold: %g ` when used, `# Area Threshold    %g mm^2`, `# Synthesize        <f>`, `# clabelfile` and `# clabelinv  ` with a label (not with a mask), with simulations `# CSD thresh  %lf`, `# CSD nreps    <n>`, `# CSD simtype  <w>`, `# CSD contrast <w>`, `# CSD confint  90.000000`, `# fwhm %lf`, `# Overall max %g at vertex <v>`, `# Overall min ...`, `# NClusters          <n>`, `# FixMNI = <n>`, `# `, then the columns' names:
   `# ClusterNo  Max   VtxMax   Size(mm^2)  TalX   TalY   TalZ ` (`MNIX   MNIY   MNIZ` without `fixmni`), `   CWP    CWPLow    CWPHi` or `  GRFCWP` (with `--csd` and `--fwhm` together the first three, their numbers the random field's and two zeros), `   NVtxs    WghtVtx`, `   Annot`. A row each: `%4d     %9.4f  %6d  %8.2f   %6.1f %6.1f %6.1f`, `  %7.5lf` once or three times, `  %5d  %10.2f`, `  <structure>` (from the library's list of regions, `NOT_FOUND` for a colour it lacks; an annotation without its colour table makes the program read `$FREESURFER_HOME/Simple_surface_labels2009.txt`, whose line of 76 entries stands before the first cluster): the number, the largest value (in magnitude), its vertex, the area, the largest value's place, or with `--centroid` the mean of the vertices' places (never through `FixMNITal`), the vertices, the sum of their values. `--sig2p-max`: `10^-|largest|` in its place, times `--bonferroni-max`'s `n` when above 1 (it may pass 1).
   It cannot be opened: `ERROR: could not open <file> for writing`, stops.
2. `--pointset`: surfio §132.5 (surface places, before the table). `--maxareafile`: the first cluster's area, `%10.4f` (after the sorting by probability not always the largest; without a cluster memory, mostly 0: FS-2383).
3. `--o`: `Saving thresholded output to  <file>` (two blanks): the values, 0 outside the clusters: a `.w` file for `paint` or `w`, else a volume with the values' header, its kind taken from its **name** (the format given is only shown: `--o out mgh` ends in `unknown file type for file (out)`, status 0).
4. `--ocn`: `Saving cluster numbers to <file>`: each vertex's cluster number, 0 for none; a volume has a colour table of `n + 1` entries with random, different colours (`Setting seed for random number genererator to <s>` with `FREESURFER_SEED`; the table of `CTABalloc` drawn once more by `CTABunique(100)`, where `--oannot`'s stays `CTABalloc`'s: `freesurfer-io.md`).
5. `--cwsig`: `Saving cluster pval <file>`: four frames: `-log10` of the cluster's probability with the sign of its largest value (surfio §132.2; 0 outside), the values as they were (0 outside the search), the values of the clusters alone, the cluster numbers. Without simulations or `--fwhm` the first frame is ±50 everywhere in a cluster (FS-2384). A cluster that `--cwpvalthresh` removed is 0 in the second frame too. Its geometry is the default one, not the values'.
6. `--olab <base>`: `<base>-%04d.label` for each cluster (a name without a folder goes into the subject's `label` folder; without a subject the first line's name is the file's own: `#!ascii label ./lab-0001.label , from subject  vox2ras=TkReg`): the vertices in order, their places on the surface, and as statistic the value, **but after `--ocn` the cluster's number and after `--cwsig` its significance** (FS-2388). A label has as many points as the table's cluster of its number: where the numbered vertices are fewer (FS-2377) the rest are `-1  0.000  0.000  0.000 0.0000000000`; where they are more, FreeSurfer writes past the label (FS-2378).
7. `--oannot`: `Constructing output annotation`, `Writing annotation <file>`: surfio §132.5's.

An output of 3 to 7 and of `--vwsig` that cannot be written leaves the writer's message and status 0; `--maxcwpval`, `--maxareafile`, `--vwsigmax` in a folder that is not there crash the program (FS-2390). Status 0.

## 7. The defects

- FS-2376: `--csd` with a file without a simulation (`nrepetitions 0`, or a header alone): a division by 0: `inf`, `-inf`, `inf` in the table and, for each cluster, three times a line end, `***`, `CEPHES ERROR: bdtr (p > 1.0) domain error`, `***`; with `FS_CSDPVALCLUSTSIZE_GTE` `1.00000`, `-inf`, `-nan`; `--csdpdf`: `-nan` everywhere but `1.000000`. Default: an error, status 1.
- **FS-2377**: the two orders of §3 point 6: with `--fwhm` cluster 5 of the table is not cluster 5 of the maps, `--cwsig` gives a cluster another's significance, a label has another's length. Default: one numbering, the table's.
- FS-2378: the label written past its memory after FS-2377: mostly a crash (134) in the C library's words, now and then a label cut short. Default: whole labels (one order); `reproduce`: status 134 at such a label.
- FS-2381: a cluster smaller than every simulated one has the lower limit -1 / N (after `--bonferroni` a number below 0 too). Default: the upper limit's own simulation, 1.
- FS-2382: `--maxcwpval` writes 1.0 when exactly one cluster is found. Default: its probability.
- FS-2383: `--maxareafile` without a cluster reads memory. Both modes: 0.
- FS-2384: `--cwsig` without `--csd` or `--fwhm`: ±50 in every cluster. Default: an error that says what is missing, status 1.
- FS-2385: `--mask-sign pos` or `neg` has no effect: the mask is always taken by magnitude. Default: by its sign.
- FS-2386: the message on an unreadable `--surfpath` names memory. Both modes: the file.
- FS-2387: a label or a mask with a vertex the surface does not have (or -1) writes outside the surface. An error that names it, both modes.
- FS-2388: the statistic of `--olab`'s labels is another output's. Default: always the value.
- FS-2389: a simulations' file whose rows come before their count, or outnumber it: memory FreeSurfer does not own, a crash. Default: an error, status 1; `reproduce`: status 139 where no count came.
- FS-2390: outputs that cannot be written: status 0, or a crash (139). Default: the message and status 1.
- FS-2391: infinite significances of `--vwsig`: kept in both modes, noted.
- FS-2392: without a subject the table's places are 0. Default: the surface's own places, noted.
- FS-2393: random fields' probabilities outside 0 to 1. Default: a threshold below 0.30103 an error, status 1; a doubled probability at most 1.

FS-901, 904 to 906 and surfio §132's others.

## 8. Validation plan

- `validation/investigations/freesurfer-mri-surfcluster-probe/compare.py` (open; its README): 130 calls, every option, message and refusal, on made subjects of 2,562 vertices; calls drawn at random (`--random <n>`); two calls on a recorded head.
- A small program written from this text and surfio §132 alone gives FreeSurfer's table, every number to the digits printed, on all 160 calls drawn at random and the probe's own calls it can take (227; not the ones with values that are no volume or another surface), but for the meaningless probabilities of FS-2393 in three calls, whose last digits differ **(observed)**.
- Speed: everything but the surface's reading is a pass over the vertices; FreeSurfer takes 0.1 s on these surfaces, some 2 s on a head's, nearly all of it the metric properties.
