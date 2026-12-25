# `mri_segreg` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-25; track G relay 5, 2026-12-23). Written by the replica's author as the
spec writer: behaviour, conventions and messages, for the clean room (`larmorx-fs-cortex`), which works from
this file, the library modules' specs (`specs/freesurfer-surfio.md` for surfaces, thickness files and
annotations, `freesurfer-io.md` for volumes, labels and registrations, `freesurfer-mri.md` for geometry and
sampling, `freesurfer-maths.md` for Powell's minimiser, `freesurfer-core.md` for the version options, messages
and random numbers) and black-box runs of the official program only.

The program registers a volume (a functional or T2-weighted image, "the volume") to a subject's anatomy by the
subject's white surfaces: at each vertex it reads the volume a little inside the white matter and a little out in the
cortex, and looks for the position in which the contrast between the two is as strong and as uniform as the
modality lets expect (boundary-based registration; Greve and Fischl, NeuroImage 2009). `bbregister` runs it twice
(§9); fMRIPrep reaches it through `bbregister` only.

Conventions: messages on standard output unless said otherwise; "the summary" is the text file `<out-reg>.sum` (or
`--sum`'s); "stops" means status 1; `(null)` stands for a text never given; `%g`, `%lf`, `%8.4lf` are C's formats. Matrices are
4 x 4 `float`s, products added up in `float`; everything about a vertex's cost is `double`; "tkregister's coordinates" are
`freesurfer-mri.md`'s. A registration `R` takes tkregister's anatomical coordinates (the surfaces') to the volume's.

## 1. The command line

Without arguments: the usage (a text about formats and bugs, without the options: run it), status 1. The version options first
(`freesurfer-core.md` §13); given with other options the last word of the command line is read once more at the end (FS-1927). Options are
compared without case but for `--vsm-pedir`, `--vsm-reg` and `--target-volume`. Numbers are read as C's `sscanf` reads them (unchanged when the
text starts with none). **Options that share a setting: the last one given wins**: `--1dpreopt` and `--brute` have one range between them (`--brute_trans` its own); `--T1`, `--T2`, `--bold`, `--wm-gt-gm`, `--gm-gt-wm`, `--penalty-abs` and `--ignore-neg` one form of the cost (the settings show it as a sign: -1 white matter brighter, 1 cortex brighter, 0 `--penalty-abs`, -2 `--ignore-neg`).

| option | effect (default) |
|---|---|
| `--mov <volume>` | the volume; needed |
| `--init-reg <r>`, `--reg <r>` | the registration to begin with (`register.dat` or LTA), read at once; it names the subject |
| `--regheader <subject>` | begin from the scanner's coordinates of both volumes instead (wins over `--init-reg`) |
| `--s <subject>` | the subject, when given after `--init-reg` |
| `--out-reg <r>` | the result: an LTA for a name that says so, else a `register.dat`; needed |
| `--sum <f>` | the summary (`<out-reg>.sum`) |
| `--cur-reg <r>` | the best registration so far, written each time there is a better one (for somebody who watches: larmorx may write it less often, the first one, now and then, and the last one always) |
| `--target-volume <v>` | the anatomical volume instead of `<subject>/mri/orig.mgz` |
| `--o <v>` | the volume resampled into the anatomical one's space (trilinear) |
| `--sd <dir>` | `SUBJECTS_DIR` (`using <dir> as SUBJECTS_DIR`; FS-1928) |
| `--rot <x> <y> <z>`, `--trans`, `--scale`, `--shear` | the registration changed before anything else (degrees, mm) |
| `--rot-rand <max>`, `--trans-rand <max>` | the same, each number uniform between -max and max, drawn where the option stands: a `--rot` (`--trans`) after it replaces the numbers, one before it is replaced; a maximum of 0 or below draws too (`-0.000000`) |
| `--noise <sd>` | Gaussian noise added to the volume |
| `--seed <n>` | the random numbers' seed (FS-1925) |
| `--frame <n>`, `--mid-frame` | the frame of a volume of several (0) |
| `--abs`, `--no-abs` | absolute values |
| `--fwhm <mm>` | the volume smoothed |
| `--surf <name>` | the surface (`white`) |
| `--lh-only`, `--rh-only` | one hemisphere |
| `--gm-proj-frac <x>`, `--gm-proj-abs <mm>` | how far out the cortex is read: a part of the thickness (0.5), or millimetres (2); the last given counts |
| `--wm-proj-frac <x>`, `--wm-proj-abs <mm>` | how far in the white matter is read: a part of the thickness (0.5), or millimetres (2, the default) |
| `--no-cortex-label` | the vertices outside `<h>.cortex.label` count too |
| `--mask`, `--no-mask` | the regions of large distortions left out (§3) |
| `--lh-mask <v>`, `--rh-mask <v>` | a mask of one value per vertex (turns `--mask` on), read at once |
| `--label <l>` | only this label's vertices (of each hemisphere used), read at once |
| `--interp <m> [<width>]` and any option that starts so | `trilinear`, `nearest`, `cubic`, `sinc` (first three letters, `tli` too for the first; the settings show the word as given, `tli (1)`). After `sinc` only, a next word that does not begin with `--` is read as the width, shown as `sinc hw  <width>` after `n1dmin  <n>` and not used |
| `--tril...`, `--neare...` | the same without a value |
| `--exclude-zero-voxels`, `--include-zero-voxels` | whether a value of exactly 0 (outside the volume too) leaves the vertex out (it does) |
| `--vsm <v> [<axis>]`, `--vsm-pedir <n>`, `--vsm-scale <x>`, `--vsm-reg <lta>` | a voxel-shift map (§4) |
| `--T1`; `--T2`, `--bold` | white matter brighter than cortex; darker (the default) |
| `--wm-gt-gm <slope>`, `--gm-gt-wm <slope>` | the same with the slope |
| `--slope <x>`; `--c0 <x>`, `--offset <x>` | the cost's slope (0.5) and centre (0) |
| `--penalty-abs`, `--ignore-neg` | §5's two other costs (they leave out the word after them: FS-1926) |
| `--targ-con <lh> <rh>` | contrasts to aim at, one per vertex, read at once |
| `--dof <n>`, `--9` | the parameters: 6; 9 with scales; 12 with shears; 3 translations alone |
| `--nsub <n>`, `--subsamp`, `--skip` | every n-th vertex (1) |
| `--nmax <n>`, `--tol <x>`, `--tol1d <x>` | the minimiser's limits (36, 1e-8, 1e-8) |
| `--1dpreopt <min> <max> <step>`, `--preopt-dim <0-5>` | a search along one parameter before (2) |
| `--brute <min> <max> <step>`, `--brute_trans <min> <max> <step>`, `--subsamp-brute <n>` | a search over the six parameters before; the translations' own range; every n-th vertex (100) |
| `--preopt-file <f>`, `--preopt-only` | the search's costs; stop after it |
| `--mincost <f>`, `--initcost <f>`, `--param <f>`, `--rms <f>`, `--relcost <f>`, `--cost-eval <f>` | §8's text files |
| `--surf-cost <b>`, `--surf-con <b>`, `--init-surf-cost <b>`, `--init-surf-cost-only`, `--surf-cost-diff <b>` | §8's values per vertex |
| `--cf <f>` | §5's cost for contrasts from -30 to 29, written **at once**, with the slope, centre and form read so far; the program ends there, before the options after it, the checks and the settings |
| `--profile` | 100 evaluations timed, then the program ends |
| `--tx-mmd <min> <max> <step>` ... `--az-mmd`, `--n1dmin <n>`, `--cost <f>` | accepted, never used (a count below 1 of the first six: status 1 after `ntx = <n>  <min> <max> <step>` (`%f`), the other five `nty = <n>`, ... alone) |
| `--debug` | each option printed as it is read |
| `--help`, `--version` | the usage and the version; the version; status 1 |

A value missing: `ERROR: <option> flag needs <n> argument(s)` on standard error, status 255 (`--label` and `--surf`: FS-2053). Unknown: `ERROR: Option <o>
unknown` on standard error, for a single dash `       Did you really mean -<o> ?`, status 255. `--1dmin`, `--no-crop`, `--projabs` and `--proj-frac` of the
program's own list of options do not exist.

Checks after all options, each a line and status 1: `ERROR: SUBJECTS_DIR undefined.`; `ERROR: No mov volume supplied.`; `ERROR: need --reg or --regheader.`; `ERROR:
need --out-reg.`; `ERROR: interpolation method <m> unrecognized` and `       legal values are nearest, trilin, and sinc`; `ERROR: pedir=<n>, must be +/-1, +/-2, +/-3`.
Then the settings (run the official program: from the version's line to `Input reg` and its matrix; `outfile <v>` after `outregfile` with `--o`, `GMProjAbs` and `WMProjFrac` in place of the others by what was given last), on standard output and in the summary. A summary that
cannot be opened: FS-1929.

## 2. Before the search

In this order: the shift map (`Loading vsm`; `Multiplying VSM by scale <%g>`); the volume (`Loading mov`; `Computing abs`; `ExcludeZeroVoxels <0|1>`); the anatomical volume
(`Reading in targ vol <file>`), of which only the geometry is used; `--regheader`'s registration (`Computing registration based on scanner-to-scanner`); the changes
asked for: `Applying Pre Transform to input reg`, then for each `Rot:`, `Trans Mtx:`, `Scale Mtx:`, `Shear Mtx:` (in the summary `Rot:`, `After Trans:`, `After Scale:`, `After Shear:`)
and its matrix, multiplied from the left in this order; `New input reg:` and the matrix. The result is `R0`. A volume of several frames: `Extracting frame <n>`
(FS-1939; one beyond the last: `ERROR: fMRIframe: frame >= nframes` on standard output, the surfaces are still read, then the crash). `Smoothing input by fwhm=<%lf>, gstd=<%lf>` (`gstd = fwhm / sqrt(ln 256)`; `specs/freesurfer-filter.md`'s `MRImaskedGaussianSmooth` without a mask, in place; `--fwhm 0` prints the line and changes nothing). The surfaces (§3). Noise: `Adding noise, Seed = <n>, stddev = <%lf>`, here
and in the summary (`freesurfer-core.md`'s Gaussian numbers, columns first, `sd x + 0`).

## 3. The vertices

For `lh`, then `rh`: `Projecting LH Surfs`, `Loading lh.<surface> surf`, the surface (for `lh` only: one that is not in the subject's folder but is a file by its own
name is taken, `INFO: cannot find <file> but <name> does exist so using that`); with a part of the thickness, `Loading lh.thickness for WM`, `... for GM`; for `lh`, `GM Proj: <0|1> <part> <mm>` and `WM
Proj: ...`; for `rh`, `Projecting RH Surfs` once more. Each vertex `v` with its unit normal `n` (outwards) gives two points, in `float`: `v - d n` (white matter) and
`v + d n` (cortex), `d` the millimetres, or the part times the vertex's thickness (`d` a `float`, `v ⊕ (±d) ⊗ n` per axis; `n` the unit normal the surface has once it is read, `specs/freesurfer-surfio.md` §171: moving the points does not change it). A file that does not read stops the program (a thickness or an annotation that is missing is looked for with `.gii` first: its `[INFO]` line and two lines on standard error).

A vertex counts when all of these hold: `--label`'s (`Setting label mask <points>`); with `--mask`, the given mask's value is not below 0.5, or without one (`Reading
<h>.aparc.annot`'s path) its region is none of middletemporal, inferiortemporal, temporalpole, fusiform, entorhinal, medialorbitofrontal,
caudalanteriorcingulate, rostralanteriorcingulate, unknown, corpuscallosum (FS-1935; read within its hemisphere, after `Setting label mask`; an annotation without a colour table: FS-2351); it is in the hemisphere's cortex label (`Using lh.cortex.label`, once it is read; a label that is not
there: the library's error and `Warning cannot find lh.cortex.label ... continuing`; one that names a vertex the surface does not have: `ERROR: MRISlabel2Mask(): label vertex <v> is >= nvertices <n>` on standard output, status 1). `--label`'s vertices are taken for both hemispheres; one the surface does not have: FS-2350.

## 4. The volume at a point

`inv(T) R` takes the point to voxels (`T` the volume's tkregister matrix; the matrix' inverse and product and the point's `((m_1 x + m_2 y) + m_3 z) + m_4` in `float`). Where the nearest voxel (halves away from 0) is outside the volume, the value
is 0. Else: that voxel; or trilinear (`specs/freesurfer-volume.md`'s `MRIsampleSeqVolume`: the point widened, a point beyond the first or last voxel's centre taken to it, the eight terms in `double` from left to right with z innermost, their sum stored as a `float`; an integer voxel past 2^24 counts as it is, not rounded to a `float` first); or the cubic B-spline (made anew at every reading: `MRItoBSpline degree 3` twice an evaluation and hemisphere); or the sinc of half width 5. Each stored as a `float`.

With a shift map (of the volume's size, its frames not compared, else `ERROR: MRIvol2surfVSM: vsm dimension mismatch <n>`, `n` the first axis that differs (1 to 3), and stop at the first evaluation) the point is first moved: where the four map voxels around it in its
slice are all something other than 0, by the map's trilinear value times the axis' sign along column (1), row (2) or slice (3), then through `--vsm-reg`'s transform from voxels to
voxels; else, or when it leaves the volume, the value is 0.

## 5. The cost

For parameters `p` (translations in mm, rotations in degrees about x, y, z, scales, shears xy, xz, yz): `R = H S T Rot R0`, `Rot = Rz Ry Rx` (`specs/freesurfer-volume.md`'s `MRIangles2RotMat` of `p × (π / 180)`), only the groups that `--dof` reaches
(3, 6, 9, 12); `Rot R0` first, then `T`, `S`, `H` from the left, each group that `--dof` does not reach as the identity, every product and its sums in `float`. For each counting vertex of the subsample (the n-th vertices from 0 of each hemisphere): `w` and `c`, the values in white matter and cortex; left out when either is exactly 0
(unless zeros are included). The contrast in percent `d = 100 (c - w) / ((c + w) / 2 + e)`, `e` 0, or `float`'s epsilon when zeros are included. With `x = slope (d -
centre)`, the vertex's cost is `1 + tanh(a)`:

- cortex brighter (`--T2`): `a = -x`; white matter brighter (`--T1`): `a = x`;
- `--penalty-abs`: `a = -|x|`; `--ignore-neg`: `a = -x` for `d >= 0`, else 0;
- with `--targ-con`, the vertex's cost is `(d - target)^2` instead.

The evaluation gives: the number of vertices; mean and standard deviation (`m = Σ / n`, `sqrt((Σ² - 2 m Σ + n m²) / (n - 1))`) of `w`, of `c`, of `d`; the mean cost, 10 when no vertex is left. The sums run over the left
hemisphere's vertices, then the right's, in `double`: their order decides the last bits, and Powell's path depends on them.

"The relative cost" of a registration is its cost over the mean cost at the eight rotations of (±25, ±25, ±25) degrees around it, with 6 parameters: `Computing relative cost`, a line for each
(`%2d  %5.1f %5.1f %5.1f   %8.6f`; x slowest), `REL: %2d  %8.6f %11.6f  %8.6f rel = %g ` (8, the cost, the sum, the mean, the ratio). It counts every `--nsub`-th vertex and uses 6 parameters whatever `--dof`.

## 6. The search

1. The relative cost at `R0` (`--relcost`: written, `%lf`, and the program ends with 0), then the costs there: `Initial costs ----------------`, `Number of surface hits <n>`, `WM  Intensity %10.4lf +/- %8.4lf`,
   `Ctx Intensity ...`, `Pct Contrast  ...`, `Cost %8.4lf`, `RelCost %8.4lf` (in the summary `Intensity0`, `Contrast0`). A mean contrast of the other sign than expected: a warning of eight
   lines (`WARNING: initial G-W contrast is negative, but expecting positive.`, `If the mov data has a T1 contrast, re-run with --T1`, or the reverse with T2), printed again at the end (`was`, `expected`).
2. `--1dpreopt`: `Performing 1D preopt <min> <max> <step>`; from min, adding the step while not above max: `%8.4lf %8.4lf %8.4lf ` (value, cost, lowest cost so far); the parameter stays at the first of the
   lowest costs. (The lowest cost begins at 10e10 in both searches: an empty range prints it and leaves the parameters. After each search, after Powell's, after the last relative cost and after the optimum's lines the best place is evaluated once more; not after `--1dpreopt` with `--preopt-only`.)
3. `--brute`: `Brute force preopt <min> <max> <step>, n = <the sixth power of (max - min) / step + 1, cut to a whole number at the end>` (a step of 1.5 from -2 to 2: 2430, though 3 places an axis are searched); the six parameters over the grid, tz... in the order tx (slowest), ty, tz, rx, ry, rz, with every
   `--subsamp-brute`-th vertex. A line (the count, the six values, the cost, the lowest, the minutes so far, `%6d` `%8.4lf` ... `%4.1f`) for each lower cost, for the first and for every thousandth. Then the
   best place, the number of evaluations, the time (a first of equals: a place is taken only when its cost is lower). From here on the interpolation is trilinear whatever was asked (FS-1931).
   `--preopt-only` ends the program after either (status 0).
4. `Starting Powell Minimization`, `Init Powel Params dof = <n>`, a line a parameter; the library's Powell minimiser (`freesurfer-maths.md`'s `OpenPowell2`) from there with the unit directions, over the cost as a `float`; the parameters are `float`s there, widened for each evaluation, and every evaluation starts from `R0`. Each evaluation
   that is lower than all before it (the first counts as one but prints nothing) prints its number, the first six parameters (`%6.3lf`; then `sc:` and `sh:` with theirs) and `  %12.10lf`. `Powell done niters = <n>`.

A search that never ends: FS-2050. `--dof -1` ends here with `std::bad_alloc` (status 134), below that with `could not allocate vector(1, <n>)` (254). With 3, 4 or 5 parameters the lines show the turns that are not searched from memory never set (default: their starting values, 0).

## 7. The result

The relative cost at the best registration; the costs there; then the lines of the optimum, the final costs (`Final costs ----------------`: their `RelCost` is still the initial one), `Reg at min cost was ` and the matrix. The
summary gets the same with `RelMinCost`, `RelCostOptimum`, a line of all numbers and the line `#C#` (its two displacements are always 0). `Writing optimal reg to <file>, type = <n> `; for an LTA `saving transform to
LTA file` (tkregister's type; the subject; the intensity of the registration given, 1 without). **Its two volumes (FS-2024)**: FreeSurfer names the anatomical volume as the source and the volume (with its file's name) as the destination, though the matrix is that of a file whose source is the volume, so FreeSurfer's own
`mri_vol2vol` and `lta_convert` put the image in a wrong place (correlation with the anatomy 0.42 in place of 0.999 on a made head); **by default the source is the volume and the destination the anatomical volume** (rule A, noted), `reproduce`: as FreeSurfer. (`bbregister` asks for a `register.dat` and never meets it.) `--o`: `Writing output volume to <file> `.
`Original Reg ` and the matrix before §2's changes, `Original Reg - Optimal Reg` and their difference `D`.

The displacement: `|D v|` for each white-matter point `v` (squares, sum and root each a `float`; the mean and the deviation summed in `double`): `Computing change in lh position`, `LH rmsDiffMean <mean>`, `Computing change in rh position`, `Surface-RMS-Diff-mm <mean> <standard deviation> <largest>` over both
hemispheres (FS-1932 with the left one alone). `mri_segreg done`, status 0.

## 8. The files

- `--mincost`, `--initcost`: `<cost> <white matter> <cortex> <contrast> ` (`%lf`) at the end, before the search.
- `--param`: the six parameters, two blanks, the scales, the shears (1 and 0 where there are none).
- `--rms`: `%12.9lf` mean, standard deviation, largest displacement; three blanks; the cost; the evaluations of the minimiser; the six parameters; the three means.
- `--cost-eval`: a line an evaluation: number, parameters, `  %8.5lf %8.5lf %7d` cost, lowest so far, vertices.
- `--preopt-file`: `<value> <cost> ` or the six values, four blanks and the cost, `%8.8lf`.
- `--surf-cost <b>` and `--surf-con <b>`: `<b>.lh.mgh`, `<b>.rh.mgh`, the final cost and contrast per vertex (0 where a vertex does not count; FS-1934), with the volume's scan parameters and voxels of 1 mm. Written twice, each time with `Writing lh cost to
  <file>`.
- `--init-surf-cost <b>`: the same before the search, every vertex evaluated (`Writing lh init cost to <file>`); with `--init-surf-cost-only` (it leaves out the word after it: FS-1926) the program then ends: `Init surf cost only
  requested, so exiting now`, `mri_segreg done`.
- `--surf-cost-diff <b>`: final less initial (`Writing lh diff to <file>`; FS-1933).

**The order at the end**: the relative cost, `--surf-cost` and `--surf-con`, `--surf-cost-diff`, the optimum's lines, `--surf-cost` and `--surf-con` again, `--mincost`, `--param`, the final costs, the registration, `--o`, the displacement, `--rms`. The volumes of values per vertex have the registered volume's directions and centre.

**What a crash loses**: standard output is flushed after the settings (their matrix and the empty line after it), each `Loading <h>.thickness ...` line (not after `Loading <h>.<surface> surf`), each better evaluation and the difference of the two registrations; the summary after the settings, the first costs, each line of a search and the final costs.

A text file that cannot be opened: FS-1929; a registration or volume that cannot be written: FS-1930.

## 9. The calls that matter

`bbregister` (`specs/bbregister.md`), so fMRIPrep: first `--subsamp-brute 100 --subsamp 100 --tol 1e-4 --tol1d 1e-3 --brute -4 4 4`, then with every vertex `--brute -0.1 0.1 0.1 --tol 1e-8 --tol1d 1e-3 --nmax 36 --dof 6 --wm-proj-abs 2
--gm-proj-frac 0.5`. On a recorded head the second one evaluates the full cost about 500 times (some 200,000 vertices): that is where the time goes.

## 10. The defects

FS-1925 to FS-1939, FS-2024, FS-2050 to FS-2053, FS-2350, FS-2351 (`larmorx_core::defects` says what each does and what larmorx does).

## 11. Validation plan

1. `validation/investigations/freesurfer-mri-segreg-probe/compare.py` (open; its README): every option, message and failure above on a made subject, calls drawn at random (`--random 300`), `bbregister`'s two calls on a recorded head;
   `seeded.py`: the random numbers.
2. The clean room is judged on what decides a registration: the distance between its result and FreeSurfer's over the brain, beside FreeSurfer's own spread (`docs/validation/freesurfer-mri-segreg.md` has the replica's
   figures: five heads, a voxel in a thousand changed by its least step, the first registration moved by a hundredth of a millimetre).
3. Speed: FreeSurfer runs this program on one thread.
4. **The text's own check** (relay 52 of the spec writer): a model written from §2 to §7, plain loops, beside FreeSurfer's program on ds000005-sub-01 with fMRIPrep's BOLD reference: `bbregister`'s first and second call, and calls with 9 and 12 parameters, other depths and a T1-like cost: every line with a number, from the first relative cost to the final matrix, the minimiser's
   lines with ten decimals among them, is the same **(observed)**. So the same bits are within reach for the clean room, and the simplest proof of a right cost; a faster way of its own is judged by point 2.
