# Spec: `flirt`, `convert_xfm` and FLIRT's other programs (behaviour of FSL FLIRT, FSL 6.0.7.23)

The input for the clean-room **original** of larmorx's FLIRT (Apache-2.0, in the main package,
written later by an implementer who has never read FSL's source). FSL is under the FSL Licence
(non-commercial); the bit-exact replica is `larmorx-nc fsl flirt` (`crates-nc/larmorx-nc-flirt`).

**Whoever works on the original must not open:** FSL's source code (`~/fsl-*/src/`, the copies in
`crates-nc/fsl-source/`), the replica crates (`crates-nc/`), `docs/findings/fsl-flirt.md`,
`docs/findings/fsl-mcflirt.md`, `docs/findings/fsl-bet.md`, `docs/parts/`, and the restricted (†)
sections of the defect register (`docs/porting-guide.md` §1).

This spec describes behaviour: what goes in, what comes out, the maths and the numeric
conventions that decide the results, the command line, the messages and the failure cases.
Statements marked **(observed)** were confirmed by running FSL 6.0.7.23's `flirt` as a black box
(the `fsl-flirt-replica` parity suite's runs, `docs/validation/fsl-flirt-replica.md`). FLIRT shares
its cost functions, interpolation and line search with mcflirt: where this spec says "as
`specs/mcflirt.md` §n", the rule there holds unchanged, with the differences stated here.

**Version.** FSL 6.0.7.23, Linux x86-64 conda build (fsl-flirt 2111.4, fsl-newimage 2601.0,
fsl-miscmaths 2412.6, fsl-newnifti 5.0.0, fsl-armawrap 0.7.0 with Armadillo 14.2.1, OpenBLAS 0.3.33
on its Haswell kernels). `flirt -version` prints `FLIRT version 6.0`.

**Built for speed.** The original must give FLIRT's results within the thresholds of §13 and is
built to be much faster (`docs/porting-guide.md`, "Clean-room originals"): FLIRT spends almost all
its time in cost evaluations (§6), which are independent across grid rows (sums in fixed blocks,
§12) and across the search's grid points (§8.1), and in the pyramid's filters (§5), which are
separable. FSL takes 4 s for a default 12-dof run of a 3 mm BOLD reference to a 0.8 mm T1w and 46 s
for fMRIPrep's boundary-based call on the same pair, on one thread (observed).

---

## 1. Purpose and fMRIPrep's use

FLIRT finds the affine matrix that maps an input volume onto a reference volume by minimising a
cost function over 6 to 12 parameters, through a multi-resolution schedule (8, 4, 2, 1 mm) that
starts with a search over rotations. It writes the matrix (`-omat`) and the input resampled onto
the reference's grid (`-out`), or applies a given matrix (`-applyxfm`).

fMRIPrep 25.2.6 calls it once per BOLD run without FreeSurfer, for the boundary-based registration
of the BOLD reference to the T1w (`bold_reg_wf/fsl_bbr_wf/flt_bbr`):

    flirt -in <boldref> -ref <T1w brain> -out <name>.nii.gz -omat <name>.mat -basescale 1
          -searchcost bbr -dof 6 -init <initial matrix> -schedule $FSLDIR/etc/flirtsch/bbr.sch
          -wmseg <white-matter mask>

The initial matrix comes from FreeSurfer's `mri_coreg` (converted to FLIRT's convention). The
schedule `bbr.sch` (§7.4) switches the cost to `bbr` itself; `-searchcost bbr` is therefore only
what the cost is reset to by that schedule. This call is tier 1; the default schedule and the
other options are tier 2; the schedule language's less used commands tier 3.

## 2. Command line

`flirt [options] -in <inputvol> -ref <refvol> ...` Options are scanned left to right; each word
must start with `-`, except the arguments of the option before it.

**Without arguments** the usage text (§2.4) is printed on standard output, exit status 1.

**No-argument options:** `-help` (usage on standard output, status 0), `-version` (`FLIRT version
6.0`, status 0), `-applyxfm` and its alias `-applynonisoxfm` (apply `-init`, no optimisation, no
isotropic resampling of the reference), `-i` (accepted, no effect), `-nosearch` (every rotation
search range set to `0 0`), `-nosave` (accepted; the default), `-noresample`, `-forcescaling`,
`-2D`, `-noclamp`, `-noresampblur`, `-usesqform`, `-printinit`, `-debugsave` (debug volumes of the
search are saved, §8.1), `-debug`, `-v` (verbose 1).

**One-argument options:** `-o`/`-out`, `-ref`, `-in`, `-init` (a matrix file; also turns
`-usesqform` off), `-schedule`, `-refweight` and `-inweight` (turn weighting on, §6.6), `-wmseg`,
`-fieldmap`, `-fieldmapmask`, `-wmcoords` and `-wmnorms` (turn the coordinate form of BBR on),
`-omat`, `-bins` (integer, C `atoi`), `-dof` (integer), `-sincwidth` (integer read, then used as a
float), `-paddingsize`, `-applyisoxfm <scale>` (as `-applyxfm` with isotropic resampling of the
reference to `scale` mm), `-basescale`, `-minsampling`, `-setbackground`, `-coarsesearch` and
`-finesearch` (degrees, stored as radians in single precision), `-echospacing`, `-pedir`
(integer; 0 is an error), `-bbrtype`, `-bbrslope`, `-verbose` (integer), `-datatype`
(`char|short|int|float|double`), `-cost` and `-searchcost`
(`mutualinfo|corratio|normcorr|normmi|leastsq|labeldiff|bbr`, and `woods`, which the usage text
does not list), `-interp` (`trilinear|nearestneighbour|sinc|spline`), `-sincwindow`
(`rectangular|hanning|blackman`), `-anglerep` (`quaternion|euler`). Numbers are read with C's
`atof`/`atoi` (a word that is not a number reads as 0).

**Two-argument options:** `-searchrx`, `-searchry`, `-searchrz <a> <b>`: the range `[min(a,b),
max(a,b)]` in degrees, stored in radians (double).

**Defaults:** cost and search cost `corratio`, 12 dof, 256 bins, trilinear final interpolation,
sinc width 7 with a Hanning window, rotation ranges `[-90°, 90°]` on each axis, coarse step 60°,
fine step 18°, minimum sampling 1 mm, base scale 1 (unless §4.2 changes it), echo spacing 0.0005
s, BBR type `signed`, BBR slope −0.5, padding 0, verbose 0, Euler angles.

### 2.1 Messages and exit statuses of the scan (observed)

| Condition | Standard error | Status |
|---|---|---|
| a word not starting with `-` | `Unrecognised option <its first character>` | 255 |
| an option needing a value is the last word | `Lacking argument to option <opt>` | 255 |
| an unknown option with one word after it | `Lacking argument to option <opt>` | 255 |
| an unknown option with two or more words after it | `Unrecognised option <opt>` | 255 |
| a two-argument option with one word after it | `Lacking argument to option <opt>` | 255 |
| `-pedir 0` (or a non-number) | `Unrecognised argument to pedir (<word>) - it should be a number between -3 and 3 (not 0)` | 255 |
| `-datatype`, `-cost`/`-searchcost`, `-interp`, `-sincwindow`, `-anglerep` with an unknown value | `Unrecognised data type: <v>`, `Unrecognised cost function type: <v>`, `Unrecognised interpolation method: <v>`, `Unrecognised sinc window: <v>`, `Unrecognised angle representation: <v>` | 255 |
| no `-in` after the scan | `ERROR:: Input volume filename not found` and a blank line; the usage on standard output | 2 |
| no `-ref` | `ERROR:: Reference volume filename not found`, a blank line; the usage | 2 |

An empty word is skipped. The checks for `-in` and `-ref` come after the whole scan.

### 2.2 Errors after the scan

Every later error that FSL raises as an exception (a missing or unreadable image, a malformed
matrix file, a product of matrices of wrong sizes, an unknown BBR type) ends the program with
**status 0**: the message is printed on standard error, preceded by the image library's own line
where it prints one (`Image Exception : #<n> :: <message>`, then the message again). Outputs not
yet written are not written. (observed)

- An image name that cannot be found: the image library's message for it, status 0.
- `-init` naming a file that cannot be opened: `Could not open matrix file <name>`, then the
  matrix is empty and the first product with it fails (`matrix multiplication: incompatible
  matrix dimensions: 4x4 and 0x0`), status 0.
- A matrix file with fewer numbers on a line than its first numeric line: `Could not find enough
  numbers in matrix file`, status 0.
- (spec writer, 2026-11-03; question 8 of part 2, observed with the model: 14 of 14 of FSL's
  `convert_xfm -omat` files) **How every matrix file is read** (FLIRT's `-init`, `convert_xfm`,
  `avscale`, `rmsdiff`, the coordinate programs' `-xfm`, `midtrans`, `pointflirt`, `applyxfm4D`):
  a line is a **numeric line** when its first word (blanks and tabs separate words) is a whole
  number for C's `strtod` ("C" locale: `inf`, `nan`, `0x1p3`, `1e5`, `-.5` are; `.x`, `x1`, `1e5x`,
  `#` are not); other lines are passed over wherever they are. The matrix has one row per numeric
  line, and as many columns as the **first** numeric line has words (any words: `1 0 0 0 junk`
  makes five). Each row's values are read from its line (a blank appended) as libstdc++'s
  `operator>>` reads a double: blanks skipped; the characters a number may hold taken (a sign,
  digits with at most one point, then an `e` or `E` only after a digit, with its sign and digits);
  these converted by `strtod`; when they are not a whole number (`inf`, `nan`, `2.5e`, `.`, the
  `x10` left after the `0` of `0x10`) the value read is 0 and the line's stream **fails**; a value
  beyond the double range reads the largest double (with its sign) and fails; an underflow reads
  as `strtod` gives it (0 or a subnormal) and does not fail. Once the stream has failed, **every
  later value of that row repeats the last value stored** (`1 inf 0 0` reads `1 0 0 0`, `1 0
  1e400 5` reads `1 0 1.797693135e+308 1.797693135e+308`, `0x10 1 0 0` reads `0 0 0 0`); a row
  whose line ends before its values are all read (without a failure) throws `Could not find enough
  numbers in matrix file`; words beyond the columns are ignored (`5 6 7 8 9` gives `5 6 7 8`). A
  file that cannot be opened prints `Could not open matrix file <name>` and gives an empty (0 × 0)
  matrix; an empty name gives one without the message.
- `-schedule` naming a file that cannot be opened: `Could not open file<name>` (no blank), status
  255, nothing written.
- `-wmcoords`/`-wmnorms` empty or of different numbers of rows: `Coordinate and Normal matrices
  <a> and <b> are either zero size or different sizes`, status 1.
- `-bbrtype` other than `signed|global_abs|local_abs`, when BBR is first used: `Image Exception :
  #30 :: Unrecognised BBR type: <v>` and `Valid types are: signed, global_abs, local_abs`, then the
  same two lines again, status 0.
- `FSLOUTPUTTYPE` unset when an image is written: FSL's message about the variable, status 1 (as
  mcflirt, `specs/mcflirt.md` §10.1; larmorx's default writes `.nii.gz`, FSL-11).
- A matrix a cost evaluation must invert that is singular (a scale of 0 reached by an
  optimisation, e.g. through a parameter subset on degenerate images): `inv(): matrix is
  singular`, status 0, nothing written, wherever in the schedule it happens (observed, part 3).
- An image the program cannot allocate (an isotropic reference of voxels of 0.01 mm: hundreds of
  GB): `Image Exception : #99 :: Out of memory`, then `Out of memory`, status 0 (observed under an
  address-space limit, part 3). The original reports it alike where its own allocation fails, and
  never starts a computation it cannot hold.

### 2.3 Verbose output

`-v` (verbose 1) prints, on standard output: ` >> <line>` for every line of the schedule before it
runs (comments and blank lines included); `The output image will use the sform from the reference
image` when the reference has an sform, `The output image will use the transformed sform from the
input image` when the input has one (both can appear; with `-applyxfm` only the first that
applies); `Init Matrix = ` and the initial matrix (§2.5's matrix printing) followed by an empty
line (also with `-printinit`); on standard error `WARNING: Both reference and input images have
an sform matrix set` when both have one. Higher levels add (each level includes the lower):
- 2: the input's sampling matrix, `Testvol Data Type = <code>` (0 after the first reading), the
  intensity range after clamping, each isotropic resampling of the reference (`Resampling refvol
  isotropically: <mm>` and four lines of image information), `Subsampling the volumes`, a `*` per
  row of the search grids and a newline, `Median scale = <v>`, the final matrix (`Final transform
  matrix is:`);
- 3: centres of mass, the search's minima and chosen parameters, cost evaluation counts per
  scale (`Previous scale used <n> cost function evaluations`);
- 4 and more: the rotation samplings, the search's starting points and tolerances, and with
  `-debugsave` the search's volumes `tx`, `ty`, `tz`, `sc`, `costs` written in the input's data
  type (from the levels "The levels exactly" below gives: 5 for `costs`, 6 for all);
- 5: every cost evaluation (`<count> : <cost> :: <parameters>`), 7: every subset evaluation.
Inside the search the verbose level is lowered by 2, so the levels above apply there with that
offset. (spec writer, 2026-11-03; question 16 of part 2: the implementer's observation is right)
The free optimisations of the search's minima (§8.1 step 9) run at the **same** lowered level (the
run's minus 2, not minus 4): their `Starting with :` matrices and evaluations show from the run's
level 7. The exact text of each line, in FSL's order, is in the parity record's verbose cases
(observed).

**The levels exactly** (spec writer, 2026-11-03; questions 16, 17 and 19 of part 2: the
implementer's lists in its findings are right; confirmed). `L` is the level in force where the line
is printed (the run's, or the run's minus 2 inside the search):
- *Reading* (`L ≥ 2`): `Init Matrix =` and the initial matrix a first time; `Testvol sampling
  matrix =` and the input's sampling matrix, `Testvol Data Type = <code>`, `Testvol intensity
  clamped between <lo> and <hi>` (with `-noclamp`: `Testvol intensity between <min> and <max>`, the
  raw range); `Refvol intensity clamped between ...` (or `between`) likewise; then level 1's lines
  (the sform lines and the warning depend only on the images **as prepared by §4.1**: an image of
  one slice has neither form after step 1, so with one-slice images, as `-2D` usually has, neither
  line nor the warning is printed); at `L ≥ 3` `CoG for refvol is:  x y z ` and `CoG for testvol
  is:  x y z ` of the prepared images.
- *Preparation* (`L ≥ 2`): `Subsampling the volumes`, `Resampling refvol isotropically: <s>` and
  the four lines of image information (`Refvol:: ...`), then `TESTVOL::` and its four lines (the
  input as prepared); with `-noresample` neither the subsampling lines nor the reference's.
- *`setscale`*: at `L ≥ 2` the input's `Testvol sampling matrix =`, `Testvol Data Type = 0`
  and its intensity line again (the input taken again, §7.2); at `L ≥ 3` `Previous scale used <n>
  cost function evaluations` **only when the scale makes a new image pair** (the evaluations
  counted on the pair it replaces since that pair was made; an input-only reset neither prints nor
  resets the count).
- *`setoption`* (`L ≥ 3`): `setoptions: <name> <values>` (each value as §7.1's scalars read it,
  a word reading 0, each followed by a blank) and an empty line, for every option, known or not.
- *`measurecost`, `optimise`, `gridmeasurecost`, the search*: the rotation samplings (`Coarse
  rotation samplings are:`, the three axes' coarse angles, ` and fine rotation samplings are:`, the
  fine ones, an empty line) at `L ≥ 4` once per command; `Using subset cost function` at `L ≥ 4`
  for an optimisation in a parameter subset; at `L ≥ 7` an optimisation's `Starting with <its
  parameters>` and `  and tolerance <its tolerances>`; at `L ≥ 5` `Starting with : ` and the
  matrix it starts from, and each evaluation of an optimisation (at `L ≥ 7` a subset evaluation
  also prints its twelve parameters again). `measurecost` and `gridmeasurecost` evaluate without
  printing evaluation lines (they count).
- *The search* (its `L`, the run's minus 2): `*` per row of each grid and a newline, and `Median
  scale = <s>`, at `L ≥ 2`; each coarse point's `Starting with`, `  and tolerance` and `
  dearranged: <12 parameters>`, and `Cost threshold = <t> and minimum is <c>`, at `L ≥ 4`; the
  threshold points' `(a,b,c) => <cost> with <parameters>`, `Costs (1st column) are:`, the minima's
  lines (§8.1 step 8) and `Chosen parameters:` at `L ≥ 3`; after it, at the run's level 3, `After
  free optimisation, parameters are:`, each minimum's `<cost> ::: <parameters>` and `Parameters
  (1st column costs) are:` with the list.
- *`-debugsave`*: the search's grids are written at its `L ≥ 4` (the run's 6): `tx`, `ty`, `tz`
  and `sc` after the median, and `costs` after the fine grid; at its `L ≥ 3` (the run's 5)
  `costs` is written (again) after the threshold points' optimisations, so at level 5 only
  `costs` is written, holding the threshold step's costs.
- *The end* (`L ≥ 2`): `testvol::`, `refvol::` (as read) when a matrix was found, `Final
  transform matrix is:` and the matrix; with `-out` `Transformed testvol::` before `Final
  result:`; `-applyxfm` prints `refvol::`, `inputvol::` and `Resampled volume::` instead.

### 2.4 Usage text (observed)

The usage prints `FLIRT version 6.0`, a blank line, three `Usage:` lines naming the program as it
was invoked, and the option list; the defaults of `-bins` and `-dof` it shows are the current
values (so `flirt -bins 64 -help` shows 64). The parity record holds the exact text.

### 2.5 Printing numbers

- **Matrix files** (`-omat`, schedule `save`): each element in C++ stream default notation with
  10 significant digits (`printf("%.10g")`), followed by two blanks, a newline after each row.
  `-omat` with an empty name writes nothing.
- **Matrices on standard output** (`Init Matrix`, `Final result`, `print`): each element in fixed
  notation with 6 decimals, followed by one blank, a newline per row. **The stream stays in fixed
  notation afterwards**: every later number printed on standard output (verbose lines, Powell's
  lines, `printparams`' costs) uses `%.6f`; before the first matrix, numbers print as `%g` with 6
  significant digits. (observed)
- Without `-omat`, after a registration: an empty line, `Final result: `, the matrix and an empty
  line.

## 3. Coordinates

FLIRT's matrices map **FLIRT millimetres of the input** to FLIRT millimetres of the reference:
voxel index times voxel size, after each image is put in radiological order, exactly as mcflirt's
`.mat` files (`specs/mcflirt.md` §4.2, §4.3). Images are read as `specs/mcflirt.md` §4.1 (a 4D
input to a 3D reading keeps its first volume with FSL's warning).

**The base scale.** Internally the voxel sizes of every image read are divided by the base scale
`b` (§4.2) when `|b − 1| > 1e-5`; the matrices of the schedule are in these scaled millimetres.
The initial matrix is converted in (`S M S⁻¹` with `S = diag(1/b, 1/b, 1/b, 1)`, `1/b` a single-precision quotient (exactly 100 for b = 0.01), the product of
three as §12 says), and the final matrix out: its translation column (rows 1-3 of column 4)
multiplied by `b`. The output image is computed from unscaled images.

**Parameters.** As `specs/mcflirt.md` §4.4: three Euler rotations (radians), three translations,
three scales, three skews, composed about a centre (`R = Rx·Ry·Rz`, then skew and scale, about
the centre). The centre is the input volume's intensity-weighted centre of mass (`specs/mcflirt.md`
§6.1) **of the volume the current image pair was built with** (§5.4), in scaled mm. Decomposition
(matrix → parameters) is the inverse, about the same centre.

**The composition exactly** (spec writer, 2026-11-02; every composition of FLIRT and `convert_xfm`,
the search's included; observed: the model of `validation/investigations/flirt-spec-answers/`
gives FSL's ten significant digits). With `n` parameters only the first `n` are used (7: one scale
for the three axes). The rotations are three elementary rotations, about x by `r_x`, then y by
`r_y`, then z by `r_z`, each a 4 × 4 matrix about the centre `c`, multiplied in that order
(`((I·R_x)·R_y)·R_z`, §12's small products). An elementary rotation, with `a` the angle vector (the
angle in its axis' place, zeros elsewhere): `θ = √(a·a)` (in double: the squares summed as §12's
dot products, the square root) rounded to single precision; the identity if `θ < 1e-8`. Otherwise
`u = a/θ` (double quotients: `u` is exactly ±1 on its axis only when the angle is a
single-precision number), `v = (−u_y, u_x, 0)` (or `(1, 0, 0)` if `√(v·v)` is not positive) divided
by `√(v·v)`, `w = u × v` (each component `p₂q₃ − p₃q₂` and its cyclic forms, the products rounded
first) divided by `√(w·w)`; `B` the 3 × 3 matrix whose columns are `v`, `w`, `u`; `C = [c s 0; −s c 0;
0 0 1]` with `c` and `s` the single-precision cosine and sine of `θ` (glibc's); the rotation is `(B·C)·Bᵀ`
(§12's small products) and its translation `(I − R)·c` (the difference first, then the
matrix-vector product). So the x rotation's (1, 1) entry is `u_x²`, not 1: for angles that are not
single-precision numbers (the optimiser's, `setrowparams`') FLIRT's matrices differ from the
textbook rotation of single-precision sines and cosines in their 8th significant digit (observed:
`1.018201124` against `1.018201155`). The translations are then added to the fourth column (`t_x`,
`t_y`, `t_z` in turn), and with more than 6 parameters the matrix is multiplied by the skew and then
by the scale, both about the centre: `(M·K)·S` with `K = [1 k₁ k₂; 0 1 k₃; 0 0 1]`, `S = diag(s_x,
s_y, s_z)` and their translations `c − K·c`, `c − S·c` (the products first).

**The decomposition exactly** (spec writer, 2026-11-02). Of a matrix `M` about `c`, with `x`, `y`,
`z` its first three columns and every dot product summed as §12's (two interleaved accumulators,
each started at `+0`: `((+0 + p₁) + p₃) + (+0 + p₂)` for three terms, which matters only for the
sign of a zero result: never `−0`, §3's signs below): `s_x = √(x·x)` in double, rounded to single; then in single
precision, each dot product rounded to single first: `d = x·y`, `s_y = √(y·y − d²/s_x²)`, `k₁ =
d/(s_x·s_y)`; in double `x₀ = x/s_x` and `y₀ = y/s_y − k₁·x₀`; in single `s_z = √((z·z − (x₀·z)²) −
(y₀·z)²)`, `k₂ = (x₀·z)/s_z`, `k₃ = (y₀·z)/s_z`. The rotation is `R = A·(S⁻¹·K⁻¹)` with `A` the 3 × 3
part, `K⁻¹` §12's triangular inverse of the unit upper triangle (its (1, 3) entry `−(k₂ − k₁k₃)`, the
product rounded first) and `S⁻¹·K⁻¹` each row of `K⁻¹` times the reciprocal `1/s` of its scale (the
reciprocal rounded first); the angles from `R` as `specs/mcflirt.md` §4.4 (`cy` the double square
root of `R₁₁² + R₁₂²` rounded to single; `R₁₁/cy` and the other quotients double quotients rounded
to single; glibc's `atan2f`), and the translations `A·c + m − c` (double, the product first, `m`
the fourth column).

**The signs of zero parameters** (spec writer, 2026-11-06; the clean-room catch-up's question on a
zero third skew under gimbal lock). Every dot product of the decomposition is a sum started at
`+0` (two accumulators, each from `+0`), and `s_z` (like `s_x`, `s_y`) is positive for an
invertible matrix, so a skew is **never an exact `−0`**: a skew printed `-0.000000` is a negative
value of magnitude below 5e-7, the rounding residue of `x₀·z` or `y₀·z` for a 3 × 3 part that is
orthonormal only to single precision (the rotations' single-precision cosines and sines: `cos(−π/2)`
is `−4.37e-8` in single precision, so under gimbal lock, `|r_y| = π/2`, the composed columns are
not exactly orthogonal). Its sign follows from the matrix's last bits through the arithmetic
above, nothing else; a sign that differs from FSL's means the matrix decomposed differs from
FSL's in its last bits (an earlier step), not a rule about zeros. Rotation parameters can be an
exact `−0` (glibc's `atan2f` of a `−0` entry), translations only as the differences above give
them.

**Quaternion parameters** (`-anglerep quaternion`; observed, the replica identical to FSL on the
record's cases). The three rotation parameters are the vector part `(x, y, z)` of a unit
quaternion; the search (§8) always uses Euler angles, every other composition and decomposition
uses the quaternion:
- *Composition.* `w² = 1 − x² − y² − z²` in double (left to right), stored in single precision; if
  it is negative, `Parameters do not form a valid axis - greater than unity` on standard error and
  the rotation is the identity (scales and skews are still applied). Otherwise `w = √w²` in single
  precision and, with `x, y, z` rounded to single precision, the rotation's entries in single
  precision, each product left to right (`2·y·y` is `(2y)·y`): `R11 = 1 − 2y² − 2z²`, `R22 = 1 −
  2x² − 2z²`, `R33 = 1 − 2x² − 2y²`, `R12 = 2xy − 2wz`, `R21 = 2xy + 2wz`, `R13 = 2xz + 2wy`, `R31 =
  2xz − 2wy`, `R23 = 2yz − 2wx`, `R32 = 2yz + 2wx`. The centre's translation `c − R·c` (double, a
  3 × 3 times 3-vector product), then the translations added; with exactly 3 parameters the
  translations are added too (with 4, 5 or 6, as many as there are). With 1 or 2 parameters FLIRT
  prints `Can only do 3 or more, not <n>` on standard error at each composition and still uses the
  three components. Messages printed during the optimisation appear on standard error as they
  arise, every time.
- *Decomposition.* The rotation part of §3's decomposition, its 3 × 3 entries stored in single
  precision, converted to a quaternion as the NIfTI-1 reference library converts a matrix
  (its polar decomposition when the columns are not orthonormal, the sign chosen so that the scalar
  part is non-negative), computed as FSL's x86-64 build computes it: the library's `long double`
  constants make some of its operations x87 extended-precision operations, rounded once to 64
  significant bits and again when stored; the parameters are its `(b, c, d)`.

## 4. Reading and preparing the images

### 4.1 The input and the reference

The input is read once (later readings reuse the first). Its data-type code (from the file; a
scaled file counts as float, `specs/mcflirt.md` §4.1) becomes the output data type unless
`-datatype` is given. (spec writer, 2026-11-03; FAST's clean-room question of relay 2) An
ANALYZE 7.5 image is read without a scale field (stored values as they are) and mirrored along x
only when the product of its stored voxel sizes is positive (`specs/fast.md` §3.1); a TR is read
as `|pixdim[4]|`, 1 when the image has a time axis (`dim[0]` 4 or more) and a TR of 0 (as every
voxel size `pixdim[1..dim[0]]`: absolute, a 0 read as 1). Then:
1. **Single slices**: an image of one slice becomes three slices of the same values (the slice
   repeated above and below), with the slice thickness set to 8 mm and **every other property
   dropped** (no sform or qform, default interpolation); this applies to the input, the reference
   (unless `-applyxfm`), the weight volumes and the white-matter segmentation.
2. **Clamping** (unless `-noclamp`): every value is clamped to the image's robust range (the
   2%-98% thresholds of `specs/mcflirt.md`'s robust limits: FSL's `robustmin`/`robustmax`
   definition, the same as BET's, `specs/bet.md`), values above the upper limit set to it, else
   values below the lower set to it; NaN stays NaN.
3. **Weights**: with `-inweight` (`-refweight`) the weight image is read (scaled voxels, single
   slices tripled); with weighting on and no weight file, a volume of ones on the image's grid.
   (spec writer, 2026-11-02) A weight with no voxel of at least 0.01 is refused by default before
   a registration (FSL-91, §6.4).
4. With `-fieldmap`: the field map (rad/s, on the reference's grid) and `-fieldmapmask` (default:
   `0·fmap + 1`, so ones except where the map is NaN). With `-wmseg`: the white-matter
   segmentation; with `-wmcoords`: the two text matrices (§9.2).

**An image of one voxel** (spec writer, 2026-11-02; FSL-92; observed). FLIRT registers an input or
reference of one voxel (1 × 1 × 1 as read, tripled by step 1 to 1 × 1 × 3): one value cannot
measure an alignment, and the matrix written is the one the search happens to end at (FSL 6.0.7.23
on the suite's T1w and BOLD reference: rotations of 95 to 143 degrees, scales 1, for a 2-mm
constant input, reference, or both, deterministically). The original refuses such a registration
by default (exit status 1, a message naming FSL-92, nothing written), once both images are read and
before the weights are checked and the initial matrix formed; with `reproduce` it registers as FLIRT
does (§11). `-applyxfm`
of a one-voxel input is §10a's single voxel, refused in both modes.

**Neurological files** (spec writer, 2026-11-02; questions 9 and 15, observed with the model). Every
image read is put in radiological order, and back when it is written: a file whose sform (if set,
else its qform) has a positive 3 × 3 determinant (a sform and a qform of opposite signs, or a zero
determinant: left as stored) has its data reversed along x, and its sform and qform (both, whatever
their codes) replaced by `W·D⁻¹·F⁻¹·D` (the four products in §12's order; `D = diag(d_x, d_y, d_z,
1)`; `D⁻¹` by reciprocals; `F = [−1 0 0 f; 0 1 0 0; 0 0 1 0; 0 0 0 1]`, whose §12 triangular inverse
is `F` itself), with the field of view **`f = (n_x − 1)·d_x` computed in single precision** (95 ×
1.7 gives 161.5, not 161.500004530). Writing does the same with the written grid's `n_x` and `d_x`.
The forms are read as single-precision matrices: the sform's rows as stored, the qform from its
quaternion by the NIfTI-1 reference library's conversion (its long double constants as x87
operations, each element stored in single precision).

### 4.2 The base scale

Unless `-basescale` is given, it is decided from the two images' headers: with `M` the largest and
`m` the smallest absolute voxel size over both images (single precision), `b = M/8` if `M > 12`;
then `b = m` if `m < 0.75` (the second wins). With `-applyxfm` the base scale is 1. (spec writer,
2026-11-02) The voxel sizes are the headers' as stored, read before anything else and before a
single slice is tripled (§4.1): a single slice counts with its own thickness (observed by the
implementer: an 8 × 1 × 1 reference of 1 × 1.5 × 0.5 mm voxels gives `b = 0.5`, FSL-75's case).

(spec writer, 2026-11-02; FSL-93; observed) Reading an image (§4.1) takes each voxel size's
magnitude and counts a size of 0 as 1 (the sizes along the header's number of dimensions); the base
scale reads the headers' sizes without that repair. A header size of 0 along x, y or z (of either
image) therefore makes `m = 0` and `b = 0`: every voxel size divided by `b` is infinite, the initial
matrix NaN, and the pyramid's grid sizes an undefined conversion of infinity (−2147483648 on
x86-64): FLIRT never finishes (FSL 6.0.7.23 on the BOLD reference with its z size 0: still running
after 60 minutes at one core's full use, its memory constant). The original counts a size of 0 as 1
here too by default (then `b` as above; FSL-93, §11, named); with `reproduce` it refuses (FLIRT
never finishes). `-basescale 0` gives the same base scale and is refused in both modes; a negative
`-basescale` is FLIRT's (it finishes).

### 4.3 The minimum sampling

`s_min = ceil(max(min voxel size of the reference, min voxel size of the input))` (scaled sizes,
after the single-slice tripling, so a single slice counts 8 mm); unless `-forcescaling`, the
working minimum sampling is `max(-minsampling, s_min)`.

## 5. The pyramid

All filters below keep the image's properties except where said.

**Blur to a resolution `r`** (`blur(I, r)`): a separable convolution along x, y, z with, per axis,
`ratio = r / d` (`d` that axis' voxel size, single precision): no blur (a kernel `[1]`) if `|d| <
1e-8`, `ratio < 1.1`, or `σ = 0.85·ratio/2 < 0.5` (single precision); otherwise `n = 2·trunc(σ −
0.001) + 3` taps `exp(−(k − c)² / (4σ²))`, `k = 1..n`, `c = n/2 + 1` (integer), the square in
integers converted to single, `4σ²` as `(σ·σ)·4.0` with `σ·σ` single, the quotient and `exp` in
double (glibc's `exp`), normalised by their sum (two interleaved accumulators, even and odd taps,
then added). The convolution is the same as mcflirt's smoothing passes (each output value the
single-precision running sum, in kernel order, of the double products of value and tap; values
outside the image count 0; the kernel centred at `(n − 1)/2`). Note the Gaussian's `4σ²`: this is
a Gaussian of standard deviation `√2·σ`.

**Isotropic resampling to `s` mm**: `specs/mcflirt.md` §5.3's resampling (trilinear, the volume's
extrapolation; grid `max(1, trunc(n·d/s))` points per axis, positions accumulated in single-
precision steps `s/d`), the voxel size set to `s`, the sform and qform composed with the scaling.

**Halving** (`subsample by 2`): a grid of `⌈n/2⌉` points per axis at the even voxels; each value
`0.125·v(c) + 0.0625·Σ6 faces + 0.0312·Σ12 edges + 0.0156·Σ8 corners` of the 3×3×3 neighbourhood,
each group summed in single precision (in the order +x, −x, +y, −y, +z, −z for the faces; for the
edges xy±±, then xz±±, then yz±± with the first offset's + before −; the corners +++, ++−, +−+,
+−−, −++, −+−, −−+, −−−), the four weighted groups added in double left to right, stored as single;
neighbours outside the image by the image's extrapolation (zero by default); voxel sizes doubled;
the sform/qform composed with `diag(2, 2, 2, 1)`; the other voxels' initial value (overwritten) is
the background value.

**With weights** (§6.6), an image `I` with weight `W` is filtered as `f(I·B) / f(B)` with `B = [W
≥ 0.01]` (1 where the weight is at least 0.01 and at most the weight's maximum, else 0), the
division only where `f(B) ≠ 0` (0 elsewhere); a weight is filtered as `f(W)·[f(B) ≥ 0.9]`.

**The reference pyramid.** Unless `-noresample`: the reference (weighted when weighting is on) is
blurred to `s_min` and resampled isotropically to `s_min` mm ("1 mm" level); the "2 mm" level is
its halving if `s_min < 1.9`, else the same image; "4 mm" the halving of the 2 mm level if `s_min
< 3.9`, else the 2 mm image; "8 mm" likewise with 7.9. So with 3 mm data (`s_min = 3`) the four
levels have grid spacings 3, 3, 6 and 12 mm. With `-noresample` all four levels are the reference
as read.

**The input** is blurred to 8 mm before the first scale (unless `-noresample`), and at every
`setscale s` it is taken again from its reading (clamped, unblurred) and blurred to `s` (§7.2).

## 6. The costs

### 6.1 The image pair

A cost compares a **reference** (one of the pyramid's levels) with the **input** (the current
blurred input at its own grid), mapping each reference grid point into the input through the
inverse of the trial matrix, exactly as `specs/mcflirt.md` §6.1 (voxel-to-voxel map in double
rounded to single, row ranges, the bounds test `0 ≤ p ≤ n − 1.0001`), interpolating the input
trilinearly (`specs/mcflirt.md` §6.2), with the edge weight of `specs/mcflirt.md` §6.3 (`smooth`
the schedule's current smoothing in mm, §7.3). The matrix the cost sees is the trial matrix times
the initial matrix (`T·M_init`, 4 × 4 product, §12).

The pair's **reference bins** (histogram costs) are computed when the pair is built, from the
reference level's minimum and maximum (`specs/mcflirt.md` appendix B, "Reference bins"), with `B =
trunc(bins / s)` bins at scale `s` (the quotient in single precision).

### 6.2 The cost functions without weights

As `specs/mcflirt.md`: `normcorr` (§6.4, the count `N` quirk included; cost `1 − |r|`; with
smoothing 0 the centred correlation with the true count), `corratio` (cost `Σ n_b var_b / (n
var)`, exactly below; with smoothing 0 the unweighted counts), `woods` (exactly below), `mutualinfo`
and `normmi` (appendix B), `leastsq` (appendix A; with smoothing 0 the unweighted mean). FLIRT's histogram costs use the schedule's fuzzy fraction (default 0.5, §7.3); **with
smoothing 0 and fuzzy fraction 0** the mutual-information costs use plain histograms: each sample
adds 1 to the cell of its reference bin and test bin (`trunc(y·b1 + b0)` clamped to `0..B−1`), and
the entropies are `Σ −p ln p` with `p = n/N` in single precision, the terms for counts `n` up to
`min(10000, trunc(10N/(B+1)))` taken from a table computed once per pair (`−p ln p` in single
precision, stored in double, then added to the single-precision sum in double and rounded), the
rest computed directly; the overlap correction and the empty case as appendix B.

**`corratio` exactly** (spec writer, 2026-11-02; reproduced from this text by
`validation/investigations/flirt-spec-answers/corratio_model.py`, below). For every contributing
grid point (§6.1), in the sampling order (z outer, then y, then x along each row), with its
reference bin `b`, the interpolated input value `y` and its weight `w` (the edge weight of
`specs/mcflirt.md` §6.3; 1 with smoothing 0; with weighting, §6.4's `wt·wr` times the edge
factors):
- **three single-precision running sums per bin, over the whole grid in that order** (one level:
  no row or slice partial sums, unlike `normcorr`): `n_b += w`, `S_b += w·y`, `Q_b += (w·y)·y`,
  each product rounded to single precision before the next operation (`w·y` once, then times `y`);
  no fused multiply-add. With smoothing 0 and no weights the counts are integers and the sums
  `S_b += y`, `Q_b += y·y`: the same values as with `w = 1`;
- the bins are clamped to `0 … B−1` (§6.1), so the extra bin `B` never fills (FLIRT folds it into
  bin `B − 1`, which changes nothing);
- then over the bins in index order, **only the bins with `n_b > 2`** (a weighted count above 2;
  more than two points with smoothing 0) take part, each in this order, all single precision:
  `n += n_b`, `S += S_b`, `Q += Q_b`, `v_b = (Q_b − (S_b·S_b)/n_b) / (n_b − 1)` (`S_b·S_b` rounded,
  then divided, then subtracted; `n_b − 1` in single), `A += v_b·n_b`. **The points of a bin with at
  most two points are left out of everything**: of `n`, `S`, `Q` and so of the total variance, not
  only of `A` (the clean-room observation of 2026-11-02, right; `specs/mcflirt.md` appendix A's
  reading, sparse bins out of `A` only, gives 0.982248 where FSL prints 0.984415 on `real/dof6`'s
  8 mm pair at the identity, observed);
- `A ← A/n` if `n > 0`; `V = (Q − (S·S)/n) / (n − 1)` if `n > 1` (single precision; `n − 1` in
  single); `A ← A/V` if `V > 0`;
- if `n ≤ 1` or `V ≤ 0` (no bin with more than two points, or no variance), `η = 0`; otherwise
  `η = 1 − A`, **computed in double and rounded to single**;
- the cost is `1 − η`, **again computed in double and rounded to single**. The two roundings are
  not an identity: for `A < 0.5` the cost is `1 − η` with `η` the single-precision rounding of
  `1 − A` (to nearest, ties to even), so a multiple of 2⁻²⁴, up to 3·10⁻⁸ from `A`; for `A ≥ 0.5`
  both steps are exact and the cost is `A`; this is what decides the last bits of the
  costs a parabolic step sees (spec question 3: the 9th and 10th evaluations of `real/dof6`'s
  `-verbose 7` trace). (Model, observed: with this text all 23 evaluations of the search's first
  sweep at 8 mm on `real/dof6` print FSL's costs and parameters; returning `A` itself parts from
  FSL's trace at the 5th evaluation, double-precision bin sums at the 2nd.)

**`leastsq` exactly** (spec writer, 2026-11-03; question 23 of part 2). Over the contributing grid
points (§6.1) in the sampling order, with the reference value `r`, the interpolated input value
`y` and `δ = r − y` (single precision): without smoothing (smoothing 0, no weights) each point adds
`δ·δ` (rounded) to a single-precision running sum, and the count is the number of points (an
integer); with smoothing (and no weights) each point adds `(w·δ)·δ` (each product rounded) and its
edge weight `w` (`specs/mcflirt.md` §6.3, the same edge weights as `corratio`) to two
single-precision running sums; with `-refweight` or `-inweight`, at any smoothing, the weight is
§6.4's `w_t·w_r` times the edge factors (a negative weight set to 0), likewise. **The sums have
three levels, as `normcorr`'s** (not `corratio`'s one): each row (along x) has its own sums, started
at 0, added at the row's end to the slice's sums, which are added at the slice's end to the totals
(all single precision). The cost is the total of the squares over the total weight (over the
count without smoothing), a single-precision quotient, when that weight is above 1 (the count
above 1); otherwise `(max − min)²` with `max` the larger of the two images' maxima and `min` the
smaller of their minima (single precision). The cost is returned as it is (no further rounding).
**(Observed** with the model: FSL's six printed costs at 8 mm (`real/cost-leastsq`'s pair, the
identity and two translations, smoothing 8 and 0: 1613224576, 1518097792, 1435371904, 1289947904,
1435549184, 1335922688) all from this text; one-level single sums give none of the six, double
sums three.**)**

**`woods` exactly** (spec writer, 2026-11-02; the same model). Always the unsmoothed, unweighted
form, whatever the smoothing (with weights FLIRT prints its warning and uses it, §6.4): per bin, in
the sampling order, the integer count `n_b` and the single-precision running sums `S_b += y`,
`Q_b += y·y` (`y·y` rounded). Then over the bins `b = 0 … B` in index order (bin `B` is always
empty), only the bins with `n_b > 2`, all single precision (`n_b` converted to single): `n += n_b`
(integer); `v_b = (Q_b − (S_b·S_b)/n_b) / (n_b − 1)`; `σ_b = √v_b` if `v_b > 0`, else 0 (correctly
rounded); the term `t_b = ((n_b·n_b)·σ_b) / S_b` if `S_b > 0`, else `(n_b·n_b)·σ_b`; `W += t_b`.
The cost is `W/n` (single) if `n > 0`, else `1e10`. For a bin with a positive sum `t_b = n_b·σ_b/μ_b`
(`μ_b = S_b/n_b`): Woods' criterion weighted by the bins' counts (FSL-18: not a defect), so the
clean-room observation `Σ n_b·σ_b/μ_b / n` with `σ_b` from `n_b − 1` is right for those bins and
`specs/mcflirt.md` appendix A's `n_b²·σ_b/μ_b` was not; **a bin whose sum is not positive adds
`n_b²·σ_b`**, not `n_b·σ_b` (observed: on the suite's BOLD reference minus 30000, FSL's `woods` at
the identity is 37174512, which `n_b·σ_b` would make 20844; the model gives FSL's six printed
`corratio` and `woods` values on both images).

### 6.3 `labeldiff`

For label images. Each contributing grid point (as §6.1) with reference value `x` and the input's
eight cell values `v` around the sample (or the pad value eight times outside `[0, n−1)` on any
axis): the mismatch is the sum, over the cell corners in the order 000, 001, 011, 010, 110, 100,
101, 111 (xyz offsets), of the corner's trilinear weight (`(1−dx)(1−dy)(1−dz)` and so on, in
double, `dx = x − trunc(x)` in single) where `|v − x| > 0.5`, each weight added in double to the
single-precision running sum and rounded. The cost is the mean mismatch over the points (the count
exact) without smoothing; with smoothing the edge-weighted mean (`Σ w·mismatch / Σ w`, sums per
row, per slice, then over slices, each reset after it is added: no `N` quirk). With at most one
point (or a weight sum ≤ 1), `(max − min)²` over both images.

### 6.4 Weighted costs (`-refweight`, `-inweight`)

With weighting on, every cost uses the **fully weighted** form: each point's weight starts from
`wt·wr` (the input weight interpolated trilinearly at the sample with the cost's interpolation
rule, times the reference weight at the grid point, single precision), then the edge factors of
`specs/mcflirt.md` §6.3 multiply it, whatever the smoothing (smoothing 0 gives no edge factors).
(spec writer, 2026-11-03; question 21 of part 2: right, confirmed) Exactly, in single precision:
`w = w_t·w_r`, then `w = w·f_x`, `w = w·f_y`, `w = w·f_z` in that order (`(((w_t·w_r)·f_x)·f_y)·f_z`),
each factor present only when the sample lies within the smoothing distance of that axis' low
edge (`f = o/s`) or else of its high edge (`f = (b − o)/s`), the quotient formed first; a
negative result is set to 0.
The sums are those of the smoothed forms. Differences from §6.2:
- `normcorr`: the cost is `1 − r`, **not** `1 − |r|` (an anticorrelation is not rewarded). Its count
  `N` is `specs/mcflirt.md` §6.4's exactly, and the order of its first running total decides the
  last bits (spec writer, 2026-11-06; the record's `real/weights-normcorr`): `C` is one
  single-precision running total to which **each contributing point's weight is added as the point
  is visited**, over the whole grid, never restarted (not each row's total added at the row's
  end); at the end of every row (a row without a contributing point included) `C` is added to the
  running total `A`, and at the end of every slice `A` to `N` (neither restarted). With fractional
  weights (a reference weight filtered from a mask, the edge factors) a row's total added at once
  rounds differently, `N`'s last bits move and, through the single-precision `cov`, `varx` and
  `vary`, so do `r`'s: one or two units in the last place of a cost near 0.05, enough to move a
  parabolic step in its 5th significant digit **(observed**: FSL's `-verbose 7` trace of
  `real/weights-normcorr` and the original's agree through the 4 mm stage's 46th evaluation and
  part at the 47th, `0.050021` against `0.050056`; FSL's arithmetic with only this change, each
  row's total added at once, gives the original's evaluations, its 9,001 evaluations against
  FSL's 8,980 and its final matrix to every printed digit, 0.5083 mm from FSL's at the 95th
  percentile; every other weighted cost, the weighted `corratio` of the search included, and the
  pyramid's weights and images, `-debug`'s files, are FSL's bit for bit);
- `woods`: prints `WARNING: Woods is not implemented with cost function weighting` on standard
  error at every evaluation and uses the unweighted `woods` (§6.2: unsmoothed, no weight, no edge
  factor, on the pair's input blurred with the weights, §5). (spec writer, 2026-11-06; the
  record's `real/weights-woods`, not closed by this text) **(Observed**: on 40 matrices around the
  parting point of the record's trace, measured on the 4 mm pair by a schedule (`setscale 4`,
  `measurecost 6`), FSL's and the original's `woods` agree to every printed digit, `0.948010` at
  the parting point's printed parameters included; the trace parts at the 4 mm stage's 356th
  evaluation, a step of 0.8 mm in `t_x`, where `woods` jumps by 1e-4 (a sample crossing the
  input's bounds test, §6.1: `woods` counts every sample with weight 1) at parameters that agree
  to their printed digits. So the pair and `woods` are as specified; the matrices along the path
  differ in their last bits before the jump: a question of §8.2's composition and line search,
  open);
- the mutual-information costs always take the weighted fuzzy form.
The weight volumes follow the pyramid (§5): the reference weight's level matches the reference
level; the input weight is blurred with the input (§7.2).

**An empty weighting mask** (spec writer, 2026-11-02; FSL-91; observed). A weight with no voxel of at
least 0.01 (an image of zeros: a mask that misses the image, or an empty lesion mask) has an empty
`B` (§5): the weighted images are filtered to zeros and every weight is 0, so every cost is constant
(each cost's value for no weighted point: `corratio` and `normcorr` 1, the mutual-information costs
their values for no overlap) and BBR's `Σ w12` is 0 (its cost NaN: `WARNING:: Found NaN in BBR cost
(2)` at every evaluation). An image filtered to zeros has a centre of mass of total 0:
`WARNING::in calculating COG, total = 0.0` on standard error each time it is measured, the centre
then the voxel origin (§8.1 step 3). FLIRT finishes with status 0 and writes the matrix its search
happens to end at (FSL 6.0.7.23 with an all-zero `-refweight` on the suite's T1w: a rotation of 95
degrees, the same at 6 and 12 dof; an all-zero `-inweight`: 143 degrees; with `bbr` 2339 NaN
warnings), deterministically. The original refuses a registration with such a weight by default
(exit status 1, a message naming FSL-91, nothing written; the reference weight is checked first),
once both images and their weights are read (§4.1) and before the initial matrix is formed; with
`reproduce` it registers as FLIRT does (§11). With `-applyxfm` or `-applyisoxfm` the weights are not used and nothing is
refused.

### 6.5 The boundary-based cost (`bbr`)

(spec writer, 2026-11-03; question 28 of part 2: right, confirmed) **Without boundary voxels**:
FLIRT sets the current pair's cost before every cost evaluation and whenever a pair is made or
`setoption costfunction` names a cost; each time the cost is `bbr` and the pair's boundary is not
set, it builds the boundary, and finding no boundary point prints `ERROR::set_bbr_seg: could not
find any boundary points!` and leaves it unset. So the error is printed at each pair's set-up
with the cost (a `setscale` that makes a new pair), at `setoption costfunction bbr`, and before
each evaluation, which then prints `WARNING:: Found NaN in BBR cost (2)` (its `Σ w12 = 0`); the
counts follow from the schedule (the implementer's counts on five schedules are FSL's).

**The boundary points**, computed the first time the cost is BBR for a pair (and again for later
pairs):
- *From `-wmseg`*: a voxel `(x, y, z)` of the segmentation is a boundary voxel when its value is
  above 0.5 and the 3×3×3 box sum of the segmentation there (the separable convolution of §5 with
  taps `[1, 1, 1]`) is below 26.5. Boundary voxels are taken in z, y, x order. Its point is the
  voxel's position in the segmentation's scaled mm (index times voxel size, 4 × 4 times 4-vector
  product); its normal `n` is minus the 3×3×3 gradient of the segmentation smoothed by a Gaussian of
  σ = 2 mm (both exactly below; (spec writer, 2026-11-02) not `specs/bet.md`'s, which has none),
  **each component divided by the voxel size of the current reference level** (not the
  segmentation's; FSL-67), normalised by `√(nx² + ny² + nz²)` in single
  precision. The pair's two points are `p + 2n` (the grey-matter side) and `p − 2n` (white
  matter), each coordinate `p_k ± n_k·2` with `n_k·2` in single and the sum in double, stored as
  single. No boundary voxel: `ERROR::set_bbr_seg: could not find any boundary points!` on standard
  error (at each evaluation, which then is NaN, §6.5 below).

  **The smoothing, the gradient and the normals exactly** (spec writer, 2026-11-02; with this text
  `validation/investigations/flirt-spec-answers/bbr_model.py` reproduces FSL's printed cost of the
  initial matrix of `bbr/default`, 0.537036, 0.540203, 0.566266, 0.554291 with `bbrstep` 1, 2, 200
  and 201, and the same four costs with `-noclamp`, `-bbrtype local_abs` and `global_abs`: 16 of 16
  values, observed):
  - *The Gaussian.* Per axis `σ_k = 2/d_k` voxels (a single-precision quotient, `d_k` the
    segmentation's voxel size as read, after the base scale), a kernel of **radius**
    `r_k = 2·trunc(σ_k − 0.001) + 3` (the difference in double), so `2r_k + 1` taps
    `g_j = exp(−j²/(2σ_k²))`, `j = −r_k … r_k` (`j²` an integer; the denominator `(2·σ_k)·σ_k` in
    double; glibc's `exp`), each rounded to single and summed in single precision in `j` order; the
    taps applied are `g_j·(1/Σ)` in double (`1/Σ` a double quotient). This is a Gaussian of standard
    deviation `σ_k` voxels (§5's blur, with its `4σ²`, is √2 wider): the suite's 1.7 × 1.67 × 1.67 mm
    segmentation has `σ` = 1.18, 1.2, 1.2 voxels, radius 5, 11 taps per axis.
  - *Its convolution:* separable, along x, then y, then z, each pass as §5's (each output value the
    single-precision running sum, in tap order from `−r_k` to `+r_k`, of the double products of value
    and tap; values outside the image count 0). The box sum of the boundary test is the same
    convolution with the taps `[1, 1, 1]`.
  - *The gradient:* at every voxel, three components, each a single-precision running sum over the
    27 neighbours (offsets `(dx, dy, dz)`, `dz` outer, then `dy`, then `dx`, each from −1 to +1) of
    `v·m`, the smoothed value times the mask weight rounded to single (no fused multiply-add);
    neighbours outside the image count 0. The x component's weight is `dx·3^(1 − |dy| − |dz|)`
    (computed in double, stored in single): ±3 for the two neighbours along x, ±1 for the eight that
    also move along one other axis, ±1/3 (0.33333334) for the eight corners, 0 when `dx = 0`; the y
    and z components the same with the axes exchanged (`dy·3^(1 − |dx| − |dz|)`,
    `dz·3^(1 − |dx| − |dy|)`). Not a `[1, 2, 1]` smoothing across a central difference.
  - *The normal:* `n_k = −G_k/d^ref_k` (single), `|n| = √((n_x·n_x + n_y·n_y) + n_z·n_z)` in single
    precision, then `n_k/|n|` (single). A zero gradient (a perfectly symmetric neighbourhood) makes
    the pair's points NaN, and the cost NaN with the warnings below. `d^ref` is the voxel size of the
    pair's reference level when its cost first becomes BBR: with `bbr.sch`'s `setscale 1 force` the
    "1 mm" level, isotropic at `s_min` (3 mm on the suite's images), where the division changes no
    direction; it matters only with an anisotropic level (`-noresample`).
  - *The order:* boundary voxels with z outer, then y, then x (the stored order of the points, and
    so the order of the cost's terms and of `bbrstep`'s subsampling).
- *From `-wmcoords`/`-wmnorms`*: rows of `x y z` (mm) and normals; the points `c ± n·2` in double,
  stored as single.

**The cost of a matrix `A`** (reference mm → input mm through `A⁻¹`): with `T = S_in⁻¹ A⁻¹` (input
voxel sizes `S_in`; computed as the solution of `S_in·T = A⁻¹`, LU with partial pivoting, after
`A⁻¹` by LU), for every pair `k = 0, step, 2·step, …` (`step` from `setoption bbrstep`, default 1):
`g = I(T·p_gm)`, `w = I(T·p_wm)` (4 × 4 times 4-vector products in double, the input interpolated
at the single-precision coordinates by its own interpolation: trilinear with zero outside;
(spec writer, 2026-11-02) each of the eight neighbours outside the grid counts 0 on its own, so a
point less than one voxel outside still takes the neighbours inside),
`q = 200(g − w)/(g + w)` in double (0 when `|g + w| ≤ 1e-6`), `u = 1 + tanh(slope·(q − offset))`
(the slope, default −0.5, and the offset 0 single, converted to double; glibc's `tanh`). With
`-bbrtype local_abs` each term is `min(u, 2 − u)` (in double, before the weight multiplies it).
(spec writer, 2026-11-02) This is FLIRT's rule (spec question 5: the clean-room observation was
right): the model reproduces FSL's `local_abs` costs of `bbr/default`'s initial matrix, 0.080241,
0.080231, 0.090327 and 0.084639 with `bbrstep` 1, 2, 200 and 201, with the normals above; the
clean-room original's 1.4 mm on `bbr/type-local_abs` come from its normals, amplified by this cost,
which rewards a contrast of either sign and is flat where the default is not (FSL's own band there is
0.90 mm against 0.015 mm for the default). The cost is `Σ u / Σ 1` (double sums in pair order; with weights,
each term times `w12 = (wt(T p_gm)·wr(V p_gm))·(wt(T p_wm)·wr(V p_wm))`, the products of single
interpolated weights, in double, `V = S_ref⁻¹`, and the denominator `Σ w12`), then with
`global_abs` `min(c, 2 − c)`; returned as single. A NaN sum prints `WARNING:: Found NaN in BBR
cost` once per remaining pair and `WARNING:: Found NaN in BBR cost (2)` at the end.

**With a field map** (`-pedir d`, `|d| ∈ {1, 2, 3}`, and `-fieldmap`): the reference point is also
converted to reference voxels `r = S_ref⁻¹ p`; if the mask at `r` (trilinear) is below 0.95, the map
value is taken from the nearest point along the phase-encoding direction where the mask exceeds
0.95 (stepping 0, 1, 2, … voxels, at each distance first backwards then forwards, up to the map's
largest extent in mm; 0 if none), else the map at `r`; the input coordinate along axis `|d|` is
shifted by `σ·fmap`, with `σ = echo spacing × N_d / (2π)` (single precision; `N_d` the input's size
along that axis; negative for negative `d`). The phase-encoding direction in reference voxels is
`S_ref⁻¹ A (0, 1, 0, 1)ᵀ` divided by its 4-vector norm. The final image (§10.2) is then resampled
through the same mapping. (FLIRT reads the field map only in registration runs: `-pedir` with
`-applyxfm`, or without `-fieldmap`, is undefined in FSL; larmorx refuses it with a message.)

## 7. The schedule

### 7.1 The language

A schedule is a list of lines (a file read line by line, the empty piece after the last newline
included; or the default, §7.4). Each line is split into words at blanks and tabs, as follows:
leading blanks and tabs removed; trailing ones removed **unless the last non-blank character is the
line's first** (so `"U  "` keeps its blanks); the first word up to the next blank or tab; repeat on
the rest. Consequences (observed): a line of blanks gives one empty word (an unrecognised command);
`clear U  ` gives `clear`, `U` and an empty word. A line whose first word starts with `#` is a
comment; a line with no words does nothing.

**Matrix variables**: 27 user lists `U` (also `U` followed by a digit) and `UA` … `UZ`, and `S`, `P`
(the search's results and starting points). Each holds rows of 17 numbers: a cost, then a 4 × 4
matrix column by column. A name may carry rows: `NAME:r1-r2`, `NAME:r` (`r1 = r2 = r`), default
`1-999999` (rows clipped to the list's length; `r1` at least 1, `r2` at least `r1`; row numbers
read as scalars, below). Any other name (`Cannot interpret <x> as a Matrix name`, or `Can only
accept UA to UZ, not <x>` for `U` followed by anything but a capital or a digit) is undefined in
FSL (it uses an uninitialised list); larmorx prints FSL's message and refuses (status 1). `U[` names
a 28th list (undefined); refused.

**Scalars**: `MAXDOF` (the `-dof` value), `MINSAMPLING` (the working minimum sampling), a word
starting with a letter is 0 (with `Cannot interpret <x> as a scalar variable name` at verbose above
20), anything else `atof`. Integer scalars are the value rounded half away from zero (`(int)(x ±
0.5)` in double).

**Commands** (the first word; anything else prints `Unrecognised command <w>` and ` ... ignoring`
and continues). "Wrong number" below prints `Wrong number of args to <COMMAND>` and ends with
status 255.

| Command | Arguments | Effect |
|---|---|---|
| `clear` | a list | empties it (≥ 2 words) |
| `copy` | src[:rows] dest | appends the rows of src to dest; when src is dest, the length is re-read after each row, so the list keeps appending its own rows until row r2 (≥ 3 words) |
| `print` | list[:rows] | prints the rows (fixed notation, §2.5) |
| `save` | list[:rows] file | writes the rows (fixed, one blank after each number) and an empty line |
| `read` | list file | the list replaced by the file's rows of 17 numbers (C++ stream input; a row is kept only if the end of file was not reached while reading it) |
| `printparams` | list[:rows] | each row's cost, a blank, its 12 parameters (§3, centre §5.4) as a fixed row, an empty line |
| `saveparams` | list[:rows] file | the same into a file (its first cost in `%g`, later ones fixed), an empty line at the end |
| `readparams` | list file | rows of a cost (single precision) and 12 parameters, composed into matrices |
| `sort` | list | sorted by cost, ascending (an unstable introsort: rows of equal cost keep the order libstdc++'s `std::sort` gives them) |
| `dualsort` | list1 list2 | both sorted by list1's costs, rows kept in pairs; different lengths print `Cannot dual sort matrices of unequal size` (no newline) and do nothing |
| `search` | [dof] | the search (§8.1) with the given dof (default 12); appends its results to `S` and their starting points to `P`, sorted by cost (> 2 words: wrong number) |
| `optimise` | dof list[:rows] p1 … [rel\|abs] [maxit] | for each row: perturb, optimise (§8.2), append the result to `U` (≥ 5 words) |
| `measurecost` | dof list[:rows] p1 … [rel\|abs] | for each row: perturb, append the cost of the matrix to `U` (≥ 5 words) |
| `gridmeasurecost` | dof list[:rows] (lo step hi)… [abs\|rel] | for each row, the costs on a grid of perturbations (§8.4) appended to `U` (≥ 7 words) |
| `aligncog` | list[:rows] | each row's matrix with its translation replaced so that the input's centre of mass maps onto the reference's (`t = c_ref − L·c_in`, `L` the linear part); appended to `U` |
| `alignpaxes` | list[:rows] | for each row, the principal-axes alignment of the two images (§8.7; the row's matrix is not used), appended to `U` with the row's cost (< 2 words: wrong number) |
| `setscale` | s [force] | §7.2 |
| `setrow` | list p1 … p16 | appends the matrix whose **columns** are p1-p4, p5-p8, ... (the order in which rows store a matrix), cost 0 (≥ 18 words) |
| `setrowqsform` | list | appends the sform/qform initialisation (§8.5) relative to the initial matrix, cost 0 |
| `setrowparams` | list p1 … p12 | appends the matrix of 12 parameters (§3), cost 0 (≥ 14 words) |
| `setoption` | name values | §7.3 (≥ 3 words) |
| `if` | a op b | skips the next line unless `a op b` (`> < == != <= >=`, single precision); another operator prints `Cannot recognise operator <op> in IF statement` (no extra newline beyond its own) and ends with status 255 (≥ 4 words) |
| `exit` | | ends the program immediately, status 0, nothing written |

**Perturbations** (`optimise`, `measurecost`): up to 12 numbers before `rel`/`abs` (more is an
error of FSL: an index out of bounds, status 0 with its message); default `rel`. The row's matrix is
decomposed (§3), each parameter `i` increased by `p_i·δ_i` (`rel`) or `p_i` (`abs`), and composed
again. The sizes `δ`: rotations half the fine search step of each axis if that axis has more than
one fine angle (§8.1), else 3 times the rotation tolerance; translations 0.05; scales 0.1 when
`-dof ≥ 7`, else 0; skews 0.05. The dof used is `min(-dof, the command's dof)`.

### 7.2 `setscale s [force]`

If `s > 0` it becomes the requested scale (tolerances scale with it, §8.2). The input is taken
again as first read (clamped, its weight as first read). Then, if `force`, or `-forcescaling`, or
the working minimum sampling is at most `1.25·s`:
- the input is blurred to `s` (weighted when weighting is on), and its weight filtered likewise;
- the reference level is the pyramid's 8, 4, 2 or 1 mm level when `|s − 8|`, `|s − 4|`, `|s − 2|`
  or `|s − 1|` is below 0.01 (1 mm only while no other scale has replaced it); for any other
  scale the reference (and its weight, its field map, its segmentation, as in §4.1) is read
  again, blurred and resampled isotropically to `s` mm, and **this replaces the 1 mm level** for
  the rest of the run;
- a new image pair (§6.1, built with the new input, so its centre of mass is the new input's) with
  `trunc(bins/s)` bins, the current cost, smoothing and fuzzy fraction.

Otherwise (the scale is too fine for the data) **only the input is reset**: the existing pair now
compares its previous reference level with the clamped, unblurred input (observed: with 3 mm data
the default schedule's `setscale 2` leaves the 4 mm pair in place with the unblurred input).
(spec writer, 2026-11-02; observed by the implementer, confirmed) The pair keeps everything else:
its reference level, bins, cost, smoothing, fuzzy fraction and **its centre** (the centre of mass of
the input it was built with: the rotations stay about it); the requested scale, and so the
tolerances, is the new one. A later `search` (§8.1 step 3) or `aligncog` measures the centre of
mass of the input the pair now holds (the unblurred input) afresh.

### 7.3 `setoption name values`

The values are scalars (§7.1). `smoothing s` (the edge-weight width in mm, also the current pair's),
`fuzzyfraction f` (also the current pair's), `optimisationtype t` (`powell` for Powell's method,
anything else line searches only, §8.2), `costfunction c` (the current, main and search cost;
unknown: `Unrecognised cost function: <c>`, status 255), `tolerance t1 … t12` (the tolerances
divided by the requested scale, so that they hold at this scale; fewer than 12 values leave a short
list: an index error when used; (spec writer, 2026-11-03; question 19 of part 2, confirmed) every
command that reads the twelve tolerances stops there with `Mat::operator(): index out of bounds`,
status 0: the next `measurecost` or `optimise` (their perturbation sizes read the tolerances
whether `rel` or `abs`), `search`, and every optimisation), `rescaletolerance k` (one value: all tolerances times `k`; more
values: a size error, status 0), `boundguess b1 …` (the line search's first steps per iteration,
§8.2), `nosubset`, `paramsubset n m1 … m12n` (the parameter subset of §8.3: `n` columns of 12;
fewer values print `Must specify at least <12n> for a <n> parameter subset mask`), `minsampling s`,
`bbrstep k` (the BBR pair step, truncated to an integer; larmorx refuses a step below 1, which never
ends in FSL). Too few words: `Must specify an option and a value`. Anything else: `Option <name>
is unrecognised - ignoring`.

### 7.4 The default schedules and `bbr.sch`

**The first pair** (spec writer, 2026-11-02; observed by the implementer, confirmed). Before the
first line of any schedule FLIRT builds an image pair from the 8 mm reference level (§5; with
`-noresample` the reference as read) and the input blurred to 8 mm (with `-noresample` as read;
the weights filtered likewise), with `trunc(bins/8)` bins, the main cost (`-cost`), the command
line's smoothing and fuzzy fraction, its centre the centre of mass of that input. The requested
scale is 1 until a `setscale`, so the tolerances (§8.2) are the unscaled ones. A schedule with no
`setscale` (FSL's `measurecost1.sch`, `pairreg2.sch`, `pairreg3.sch`) runs on this pair.

The 3D default (no `-schedule`, no `-2D`):
1. **8 mm**: smoothing 8; the search (§8.1) with dof 12 into `S` and `P`.
2. **4 mm**: smoothing 4; the costs of `S` and of `P` (dof 7) into `US` and `UP`, sorted together
   by `US`'s costs; optimise (dof 7, 4 iterations) the first 3 of `US` and of `UP` and the identity;
   sort; the best 4 (`UA`) optimised again from 10 perturbations each (rx ±1, ry ±1, rz ±1
   relative; the common scale ±0.1 and ±0.2 absolute), sorted into `UB`.
3. **2 mm**: smoothing 2; `UB`'s costs, sorted (`UC`); the best optimised at dof 7 (4 iterations)
   → `UD`; bound guess 1; if `-dof > 7` the best of `UD` optimised at dof 9 (1 iteration) → `UE`; if
   `-dof > 9`, at dof 12 (2 iterations); sorted → `UF`.
4. **1 mm**: smoothing 1, bound guess 1; the sform/qform initialisation appended to `UF`; its first
   two rows optimised at dof 12 (1 iteration); the sform/qform matrix itself measured as a final
   candidate; sorted.
The result is the first row of `U` (§9.1). With `-dof 6`, `MAXDOF` is 6, so step 3's dof-9 and
dof-12 optimisations are skipped, and the dof of every `optimise 7/9/12` is capped at 6 (§7.1).

The 2D default (`-2D`), every scale with the parameter subset `rz, tx, ty` (three unit columns on
parameters 3, 4, 5) and no search:
1. **8 mm**, smoothing 8: the identity optimised (dof 12 in the subset, 4 iterations) → `UA`.
2. **4 mm**, smoothing 4: `UA`'s cost (dof 12), sorted → `UL`; its best 3 optimised (4 iterations),
   and the identity at dof 7 (4); sorted → `UM`; its best 4 again from rz ±1 (relative, 4
   iterations each); sorted → `UB`.
3. **2 mm**, smoothing 2: `UB`'s costs, sorted → `UC`; the best optimised (4) → `UD`; bound guess 1;
   if `MAXDOF > 7`, `UD`'s best at dof 9 (1) → `UE`; if `MAXDOF > 9`, at dof 12 (2); sorted → `UF`.
4. **1 mm**, smoothing 1, bound guess 1: the sform/qform initialisation appended to `UF`; its first
   two rows optimised (dof 12, 1 iteration); sorted.
Since the subset is active throughout, every `optimise` takes the subset form (§8.3), whatever its
dof. The final padding is at least 1 voxel (§9.2).

`bbr.sch` (fMRIPrep's): `setscale 1 force`; cost `bbr`; Brent; tolerances 0.0005 rad and 0.02 mm (and
0.002, 0.001 for scales and skews); bound guess 1; `bbrstep 200`; the sform/qform matrix and the
identity (relative to `-init`, §8.5) measured, and a grid of perturbations of both (±0.07 rad in
three steps per rotation, ±4 mm per translation: 3⁶ = 729 matrices each); the best optimised (dof
6, 8 iterations), then Powell from it (8), then Brent (4) from the second row of `U` (Powell's result: not the grid's second
best; larmorprepx's track, 2026-12-25, by trying the readings on six made-up heads); sorted; tolerance 0.0002
rad (the other tolerances as before); `bbrstep 2`; a fine grid (±0.0017 rad, ±0.1 mm) around the best; the best optimised (Brent, 8),
then dof 12 Powell (8) from the first row of `U` and dof 12 Brent (4) from its second (capped at `-dof`); sorted; printed (`print U:1`, which
fMRIPrep's log shows as one row of 17 numbers). FSL's other shipped schedules (`simple3D.sch`,
`xyztrans.sch`, `ytransonly.sch`, `ztransonly.sch`, `sch3Dtrans_3dof`, `sch2D_3dof` to `6dof`,
`measurecost1.sch`, `pairreg1-3.sch`) use only the commands above; the parity suite runs each.

## 8. Searching and optimising

### 8.1 The search

1. The rotation samples per axis: `m = round((max − min)/δ) + 1` points (double quotient, half away
   from zero), at `min + (k − 1)·(max − min)/(m − 1)` computed in single precision from the single
   ends (`(max + min)/2` when `m = 1`), for the coarse step (60°) and the fine step (18°): with the
   defaults 4 coarse angles (−90°, −30°, 30°, 90°) and 11 fine angles per axis.
2. The search's parameter subset: with dof > 6, a common scale and three translations (the scale
   column has three ones, on `sx, sy, sz`); else the three translations. (spec writer, 2026-11-02;
   observed by the implementer, confirmed) The dof of steps 2 to 8 is the `search` command's own
   (12 when it has none), not `-dof`: with `-dof 6` the coarse grid still optimises the common
   scale and the fine grid keeps the median scale; `-dof` enters step 9 only. The grids'
   tolerances are §8.3's for this subset with `x₀` the reference parameters in force when the
   search starts (the identity's `(0, 0, 0, 0, 0, 0, 1, 1, 1, 0, 0, 0)`, unless an earlier search or
   a subset `optimise` left others), computed once before step 3; all the search's optimisations
   use them.
3. The reference parameters start at the translation that aligns the centres of mass (`c_ref −
   M_init·c_in`, both in scaled mm, `M_init` applied as a 4 × 4 times 4-vector product), unit scales.
   (spec writer, 2026-11-02) `c_ref` is the centre of the pair's reference level and `c_in` of the
   pair's input (blurred to the scale), the same as the rotations' centre; every centre of mass of
   FLIRT (and `specs/mcflirt.md` §6.1's) is computed with `v − v_min` **in single precision**, then
   converted to double, and double running sums `Σ(v − v_min)·i` (per axis) and `Σ(v − v_min)` over
   the voxels in z, y, x order, flushed into the totals after every `max(1000, trunc(√N)) + 1`
   voxels (`N` the number of voxels; each block's sums restart at 0 and are added to the totals,
   which are added to the last block's at the end); each coordinate is its total over the total
   (a total below 1e-5 in magnitude counts 1, with `WARNING::in calculating COG, total = 0.0` on
   standard error), times the voxel size. (With
   it the model gives the search's printed reference translations on `real/dof6`, -15.257971
   13.083505 76.451790; with the subtraction in double, 13.083506.) (spec writer, 2026-11-02) Both
   centres are measured afresh at every search (their warnings printed again, observed by the
   implementer); after a `setscale` that only reset the input (§7.2) `c_in` is the unblurred
   input's, no longer the rotations' centre.
4. **Coarse grid**: for every coarse `(rx, ry, rz)` (x outer, z inner), the subset optimised (§8.3,
   4 iterations) from the reference parameters with those rotations; the resulting translations
   and scale stored on a small grid. (spec writer, 2026-11-02) The reference parameters `x₀` are
   these parameters (the sampled angles exactly) and the subset starts from `y = 0`, so the first
   evaluation is at them; the grid holds the results in single precision.
5. The scale grid is replaced everywhere by its median (the element at `trunc(0.5·n)` of the sorted
   values).
6. **Fine grid**: for every fine `(rx, ry, rz)`, the translations and scale interpolated
   trilinearly on the coarse grid at `(i·f_x, j·f_y, k·f_z)`, `f = (n_coarse − 1)/max(1, n_fine −
   1)` in single precision (zero outside the grid); a scale outside `[0.5, 2]`, or any scale when
   dof ≤ 6, becomes 1; the cost there (no optimisation; skews 0 only for the first point: later
   points keep the reference parameters' skews, which are 0).
7. The threshold `t = min(c_min + 0.2(c_max − c_min), 20th percentile)`; if `t ≤ c_min`, `t =
   max(1.0001 c_min, 0.9999 c_min)`. The points with cost strictly below `t` are optimised
   (subset, 4 iterations) from their interpolated parameters (skews 0); their costs replace the
   grid's. (spec writer, 2026-11-02) The percentile is the element at `trunc(n·p)` (`n` the number
   of fine points converted to single, `p = 0.2` in single precision, the product in single) of the
   sorted costs, as the median of step 5 with `p = 0.5`; each point's interpolated parameters (the
   sampled angles) become the subset's reference parameters `x₀` and it starts from `y = 0`; the
   points are visited x outer, z inner.
8. **Minima**: the grid points (excluding the last index on each axis) none of whose 26
   neighbours (inside the grid) has a strictly smaller cost; if none, the overall minimum (the
   grid scanned z outer, then y, then x, starting from point (0, 0, 0) and replaced on a strictly
   smaller cost). Their interpolated parameters (skews 0) are the search's starting points.
   (spec writer, 2026-11-02; observed by the implementer, confirmed) The minima are listed z outer,
   then y, then x (`COST minima at : a,b,c`, then `Cost minima at : a,b,c` in the same order).
9. Each starting point, as a matrix of `min(dof, 7)` parameters, is optimised freely (§8.2, dof
   `min(dof, 7)`, 4 iterations, with the search cost); the optimised and starting matrices, with
   their costs, enter a list sorted by the optimised cost, from which a new entry is dropped if its
   RMS deviation (§8.6) from an existing one is below the reference level's smallest voxel size,
   unless it is better, which replaces that one. (spec writer, 2026-11-02) Here `dof` is `-dof`.
   Exactly: the starting point's first `min(dof, 7)` parameters are composed (§3, about the pair's
   centre; with `-dof 6` the median scale is dropped) and **that matrix** is optimised: its
   decomposition (§3) is the start, which gives back the sampled angles to single precision
   (other angles under gimbal lock, `|r_y| = 90°`). With `-anglerep quaternion` this composition
   reads the three Euler angles as a quaternion's vector part (§3): a starting point whose angles'
   squares sum above 1 prints `Parameters do not form a valid axis - greater than unity` on
   standard error and (spec writer, 2026-11-03; question 20 of part 2: "keeps only its
   translations and scale" was wrong) **keeps only its scale**: the rotation's composition gives
   the identity *without* the translations (they are added after the rotation, which this
   composition never reaches), then the scale about the centre (with `-dof 6` none: the start is
   the identity; observed: the four such starts of `real/anglerep-quaternion-dof6` print `Starting
   with :` and the identity, translations 0). (observed: FSL's four lines on
   `real/anglerep-quaternion`, one per such minimum of its five; nothing else in the search
   prints it.) The message is printed at **every** composition of a vector part whose squares sum
   above 1 (`w²` of §3 negative), not only the starts': the free optimisations' evaluations
   compose their trial parameters too, and a line search can step outside the unit ball (observed
   with the model, `flirt_models.py quat-messages`: with `-dof 6` FSL prints 8 lines on the suite's
   pair, 4 for the invalid starts and 4 for evaluations whose printed vector part lies outside;
   with 12 dof 4, for the starts, no evaluation outside). (spec writer, 2026-11-03; question 20)
   The optimisation from a start (§8.2) begins from the **decomposition** of the composed start:
   its first evaluation, and its `Starting with :` matrix, are that decomposition composed again,
   while the starting matrix kept in `P` is the composed start itself (composed once); the two
   differ only where the decomposition does not give back the start's parameters (gimbal lock,
   `|r_y| = 90°`: other angles, and the recomposed translations differ in their 6th significant
   digit, observed by the implementer: 84.266231 against 84.266223 on `real/weights-normcorr`). (spec writer, 2026-11-02; FSL-90) By default the original composes the starting
   points as the Euler angles they are, whatever `-anglerep` (no message then; the optimisations
   from them use `-anglerep`'s representation as before); FLIRT's quaternion reading with
   `reproduce` (§11). The cost stored with the starting matrix (in `P`) is the search cost of that matrix,
   evaluated after its optimisation (counted, not printed: observed by the implementer). The
   list: a new entry is compared with the entries in their (sorted) order and the first one within
   the distance decides: a strictly better new entry replaces it (removed, the new one inserted
   after every entry of lower or equal cost), otherwise the new one is dropped.

### 8.2 One optimisation

From a matrix: its 12 parameters (§3, about the pair's centre), the tolerances `t_i·s_req` (default
0.005, 0.005, 0.005 rad, 0.2, 0.2, 0.2 mm, 0.002 × 3, 0.001 × 3, times the requested scale),
optimising the first `dof` parameters (dof clamped to 6..12 with `Erroneous dof <d> : using 6
instead` or `12`). (spec writer, 2026-11-03; question 33 of part 2: right, confirmed) The message
is printed (standard error) once for each row an `optimise` optimises outside a parameter subset
and once for each row a `measurecost` measures (its dof clamped likewise, no optimisation), and
once for each of the search's free optimisations (§8.1 step 9), after that start's own
composition and its messages (FSL-90's, composed once, with the dof below 6 as given); an
optimisation in a parameter subset (§8.3) and the search's grids never print it. The method is mcflirt's line search (`specs/mcflirt.md` §7.2, §7.3), with these
differences:
- **Iterations.** Up to `maxit` sweeps (the command's last number; default 4). Each sweep performs
  the line searches along the current directions in order, each with the bound guess `b_k` of
  sweep `k` (the last value for later sweeps; default 10 then 1) as its first step multiple
  (`a1 = b_k·u`). A sweep's starting value is the previous line search's best cost (0 means: not
  known, evaluated).
- **Convergence.** After a sweep, `Σ_i |(x_i^start − x_i^end) / t_i| / n_t` (terms with `|t_i| ≤
  1e-15` count 0; `n_t` the number of tolerances, 12; the sum with two interleaved accumulators,
  even and odd indices, then added) below 1 ends the optimisation. (spec writer, 2026-11-02;
  observed by the implementer, confirmed) Exactly: `n_t` is the length of the tolerance list, 12
  for every optimisation of the 12 parameters whatever its dof, and the subset's number of columns
  in the subset form (§8.3: 4, or 3, in the search); the weights `w_i = |1/t_i| / n_t` are computed
  first (double), each term is `|(x_i^start − x_i^end)·w_i|`, and the sum is rounded to single
  precision before the comparison.
- **The tolerance unit of a line search** (spec writer, 2026-11-02). Along a direction `d` (a
  coordinate axis, or Powell's `x_end − x_start`): `û = d/√(d·d)` (double: §12's sum of squares,
  its square root, each component divided), `τ = Σ_i |û_i / t_i|` accumulated in single precision
  over the tolerances with `|t_i| > 1e-15` (each double quotient's magnitude added to the single
  running sum in double, rounded back to single), and the unit `u = |1/τ|` (a single-precision
  quotient); mcflirt's line search (`specs/mcflirt.md` §7.2) runs with this `u`, its trial points
  `p + a·û` (`a` single, the product and the sum double). Along a coordinate axis `u =
  fl(1/fl(1/t_k))`, which differs from `fl(t_k)` for some tolerances (for 29 % of random ones;
  never for the defaults at the scales 8, 4, 2 and 1); along Powell's direction it is one tolerance
  unit in this L1 sense (question 19: the implementer's `1/‖d ⊘ t‖` holds with the L1 norm of the
  unit direction). **The first evaluation of a line search is a trial point too** (spec writer, 2026-11-06; the
  clean-room catch-up's question on FSL's first evaluated vector): when the line search's starting
  cost is not known (0), it is measured at `p + 0·û` (`a = 0`), not at `p` itself, so the zeros of
  the evaluated vector take IEEE's signs: `0·û_i` is `−0` where `û_i` is negative (or `−0`), `+0`
  otherwise, and `(+0) + (−0)` is `+0`: an exact `−0` in `p` is evaluated (and printed) as `0`
  except along a negative component of `û`, while a negative value too small for six decimals
  keeps its sign (FSL's `Starting with 0.000000 -0.000000 -0.000000 ...` followed by a first
  evaluation `0.000000 0.000000 -0.000000`: the second parameter an exact `−0`, the third a
  negative residue, below).
- **Powell** (`optimisationtype powell`): after a sweep that did not converge, let `Δ_m` be each
  line search's cost change (new minus start, single), `m*` the most negative, `f0` the sweep's
  first starting cost, `f1` its final cost, `fe` the cost at `x_start + 2(x_end − x_start)`; if
  `2(f0 − 2f1 + fe)(f0 − f1 − |Δ_m*|)² < (f0 − fe)²|Δ_m*|` (single precision, left to right) and
  `fe < f0`, it prints `Applying POWELL correction` and `finit, fend, fextrap = <f0> , <f1> ,
  <fe>`, searches along `x_end − x_start`, prints `fval = <f>`, and replaces direction `m*` by that
  difference.
- **Equal and NaN costs** (spec writer, 2026-11-03; question 24 of part 2: the tie rules are
  `specs/mcflirt.md` §7.2's own comparisons, every one strict). When the costs a line search sees
  are all equal (FSL-91's and FSL-92's runs with `reproduce`) or all NaN (BBR without boundary
  voxels, §6.5: every comparison with NaN is false, and `|P| > 1e-15` is false for a NaN `P`, so
  the parabola has no vertex), the line search behaves the same way: no swap after `a1`, no
  bracketing step after `a2 = −1.6·b·u`, then golden points toward the farther end (equal distances:
  `a1`) under the refinement's `dmin` and `0.4·u` rules until `|a2 − a1| ≤ u`, and `a_m` stays 0:
  no parameter moves, the convergence test's sum is 0 after the first sweep, and the optimisation
  ends there, at its start (the schedule's `setoption boundguess b` giving `b`; the sweep's later
  line searches start from the previous one's cost, so they evaluate one point fewer). The search's
  ties are §8.1's (the grids' minima, the threshold, the list; §7.1's sorts keep libstdc++'s order
  of equal costs). With every cost equal FLIRT's matrix is therefore decided only by the starts
  each step composes and decomposes (§3, §8.1 step 9) to their last bits: the decomposition's
  arctangent is glibc's single-precision `atan2f` (fdlibm's algorithm, not correctly rounded) and
  the compositions' sine and cosine glibc's `sinf` and `cosf` (§3). **(Observed** with the model:
  this text gives the parameters of all 3,256 evaluations of the 52 optimisations of the 8 mm stage
  in each of FSL's three traces (`real/weights-empty-refweight`, `-inweight`, `edge/one-voxel-input`
  at `-verbose 7`), to their printed digits; the clean-room original, whose arctangent is correctly
  rounded, follows FSL's trace through 53,205 evaluations and leaves it at the next start, a matrix
  under gimbal lock (`r_y = −π/2`) whose rotation entry it prints 0.951056 where FSL prints
  0.951057.**)** The same two functions' last bits are where ordinary registrations' traces part
  (§12).
The result is the matrix composed from the final parameters (first `dof`), and the last cost.

### 8.3 Parameter subsets

With a subset mask `P` (12 × n) and reference parameters `x₀`, the optimised variable is `y` with
`x = P·y + x₀`; the start is `y = pinv(P)·(x_start − x₀)` and the tolerances `pinv(P)·((t + x₀) −
x₀) − pinv(P)·(x₀ − x₀)`. For masks of zeros and ones with at most one non-zero per row (the
search's, and every shipped schedule's), `pinv(P)` has, for a column of `k` ones, the value
`(1/√k)²` (square root and reciprocal correctly rounded, then the product rounded: `0x1.5555555555557p-2`
for `k = 3`, `0x1.ffffffffffffep-2` for `k = 2`) at its rows, zero elsewhere (observed, FSL's
LAPACK); the products `P·y` and `pinv(P)·d` are plain sums of rounded products.

**Every other mask** (several non-zeros in a row, values other than 0 and 1, dependent columns:
any finite 12 × n mask; observed bit for bit, part 3) has Armadillo 14.2.1's pseudo-inverse:
- a **diagonal** mask (non-zeros only at `(i, i)`): `1/p_ii` at `(i, i)` for each
  `|p_ii| ≥ tol`, `tol = 12·max_i |p_ii|·ε` (ε = 2⁻⁵²), zeros elsewhere;
- otherwise the thin SVD `P = U·diag(s)·Vᵀ` (`s` descending) by LAPACK's divide-and-conquer
  driver `dgesdd` with `jobz = 'S'` (reference LAPACK as bundled in OpenBLAS 0.3.33, unblocked
  below 13 columns, on OpenBLAS's Haswell kernels: the transposed matrix-vector product and the
  plane rotation contract into fused multiply-adds, the matrix product accumulates each element
  by fused multiply-adds over the inner index in order, the Euclidean norm sums its squares in
  x87 extended precision); the singular values `s_k ≥ tol = max(12, n)·s₁·ε` are kept (none:
  `pinv(P)` is zero), and `pinv(P) = W·Uᵀ` over them, `W(i, k) = V(i, k)·(1/s_k)` (the reciprocal
  rounded first), the product `W·Uᵀ` as the matrix product above.

LAPACK (modified BSD) and OpenBLAS (BSD-3-Clause) are permissive: the original may port those
routines to reproduce FSL's last bits; any accurate SVD is within §13's thresholds. A mask with a
NaN or infinite value is refused by the original in both modes (rule B: FSL's SVD fails and its
run stops on the empty result). The products `P·y` and `pinv(P)·d` are Armadillo's
matrix-vector products (§12). With `setoption paramsubset` active, `optimise` uses the subset
form with the row's own parameters as `x₀`.

### 8.4 `gridmeasurecost`

For each component given (lo, step, hi, up to 12), `n_c = ceil(max((hi − lo)/step, 1e-6) +
0.000001)` (a NaN quotient counts 1e-6); the grid has `Π round(n_c)` points, visited as an odometer
whose first component runs fastest, **advanced before each point** (so the first point already has
the first component at `lo + step`, and the counter wraps to 0 when it reaches `n_c`); each point
`lo + count·step` per component is a perturbation, relative (times `δ`, §7.1) unless a word `abs`
appears anywhere after the triples. The triples are read while at least three words remain and the
next is neither `rel` nor `abs`.

### 8.5 The sform/qform initialisation

When both images have a sform or qform (codes summed positive), `M_q = S_ref · W_ref⁻¹ · W_in ·
S_in⁻¹` (the four 4 × 4 products in Armadillo's order, §12; `W` the sform if set, else the qform,
else the voxel-size diagonal; `S` the voxel-size matrices), converted to scaled mm (§3); otherwise
the identity. `setrowqsform` appends `M_q · M_init⁻¹` (or the identity with `-usesqform`).
`-usesqform` makes `M_q` the initial matrix. Note that single-slice images lose their sform/qform
(§4.1) and that the input used is the current (blurred) one, whose sform is kept. (spec writer,
2026-11-02; question 15, observed with the model: FSL's `-13.74984741`) `W` is the form as FLIRT
holds it after reading: for a neurological file the swapped one of §4.1, whose single-precision
field of view is the 4.5e-6 mm the implementer found (the double product gives `-13.74984288`);
`W_ref⁻¹` by §12's inverse, `S_in⁻¹` by reciprocals, and the products `((S_ref·W_ref⁻¹)·W_in)·S_in⁻¹`.

### 8.6 The RMS deviation

`√(tᵀt + (80²/5)·tr(AᵀA))` with `D = M1·M2⁻¹ − I`, `A` its 3 × 3 part, `t` its translation (about the
origin), as `specs/mcflirt.md` §10.4.

### 8.7 The principal-axes alignment (`alignpaxes`)

The schedule command `alignpaxes list[:rows]` appends, for each row of the list, the matrix that
carries the input level's principal axes onto the current reference level's, with the row's cost;
the row's own matrix is not used.

**The principal axes of an image** (volume 0, every voxel, x fastest): with `m` the image's
minimum and `w = v − m` per voxel, the double-precision sums `Σw`, `Σw·x`, `Σw·y`, `Σw·z`,
`Σw·x·x`, `Σw·x·y`, `Σw·x·z`, `Σw·y·y`, `Σw·y·z`, `Σw·z·z` (voxel coordinates; each term
`(w·a)·b` from the left), accumulated in partial sums that are added to running totals after every
`max(1000, ⌊√N⌋) + 1` voxels (N the voxel count) and once at the end (the same blocking as the
centre of mass, §6.1). A total below 1e-5 in magnitude prints `WARNING::in calculating Principle
Axes, total = 0.0` on standard error and counts as 1. With `M` the second moments divided by the
total, `μ` the first moments divided by it and `S` the 3 × 3 diagonal of the voxel sizes, the
covariance in millimetres is `C = (S·M)·S − (S·μ)(S·μ)ᵀ`, each of the two steps made symmetric from
its lower triangle. Its eigenvectors (LAPACK `dsyevd`, `jobz = 'V'`, `uplo = 'U'`, eigenvalues
ascending, as §8.3's library) are the columns of `R`, then reordered: the column of the smallest
eigenvalue (the first strictly smaller one, scanning the second and the third) exchanged with the
first, then the second and the third exchanged when the third's eigenvalue is below the second's;
each exchange stores the eigenvalue it moves into the other place rounded to single precision
(which the second comparison reads). A non-finite moment (a NaN or infinite voxel): the
decomposition fails and FSL stops with `Mat::operator(): index out of bounds` (status 0, nothing
written: FSL-68; the original exits 1 by default as §11). (spec writer, 2026-11-02; observed by
the implementer, confirmed) Both images' axes are computed (the reference level's first) before
either is used, and for each image whose covariance is not finite (a NaN or infinite voxel makes
every entry NaN) standard error gets an empty line and `warning: eig_sym(): given matrix is not
symmetric` (the symmetry check before the decomposition compares entries within a tolerance, which
NaN fails); then FLIRT's message.

**The alignment** of the reference level's axes `R_r` and the input level's `R_i` (each computed
as above, the reference's first): for the first and the second column `n`, when the dot product
`R_r(:, n)·R_i(:, n)` (summed in order) is negative, `R_r(:, n)` is negated; then each of the two
matrices whose determinant (§12's closed form) is negative has its third column negated. The
linear part is `L = R_r·R_iᵀ`, the translation `aligncog`'s (§7.1: `t = c_r − L·c_i`, the centres
of mass in scaled millimetres, computed after the axes).

## 9. Outputs

### 9.1 The matrix

The first row of `U` after the schedule, its matrix times the initial matrix, the translation scaled
by the base scale (§3), written to `-omat` (§2.5). If `U` is empty: `Failed to calculate any
transformation matrix` on standard error, nothing written, status 0.

### 9.2 The image (`-out`)

The input and the reference are read again (unscaled, unclamped, single slices **not** tripled); if
the interpolation is not nearest neighbour and `-noresampblur` is not given, the input is blurred to
the reference's smallest voxel size (§5). The interpolation (`-interp`; sinc with a kernel of full
width `round(-sincwidth)` voxels, the window `-sincwindow`, 1201 stored samples, as mcflirt's
`-sinc_final` kernel construction, `specs/mcflirt.md` §9.3) and the edge rule: with
`-setbackground v`, outside values are `v`; otherwise the input's background value (the 10th
percentile of its 2-voxel border, `specs/mcflirt.md` §9.2) and the extraslice rule, **taken from the
blurred input**. The output grid is the reference's (its header kept: sform, qform, dims, datatype
replaced); each voxel is the input interpolated at `M⁻¹` of its position (`specs/mcflirt.md` §9.1's
voxel-to-voxel mapping), then voxels whose pre-image lies more than `-paddingsize` voxels (at least
1 with `-2D`) outside the input are set to the background/pad value. With a field map (§6.5) the
values are resampled through the BBR mapping instead. (spec writer, 2026-11-02; observed by the
implementer, confirmed) Exactly: the pre-image tested is the interpolation's own, in single
precision (`x·a₁₁ + z·a₁₃ + a₁₄` at the start of each line along y, then `a₁₂` added at each step;
the same for the other two coordinates; `a` the voxel-to-voxel matrix rounded to single), and a
voxel keeps its interpolated value when every coordinate lies in `[−p, n − 1 + p]`; within `p`
voxels outside the input the value is therefore interpolated with the neighbours outside read by
the edge rule: the extraslice rule by default (one voxel beyond an edge reads the edge voxel,
further ones the background value), the constant `v` with `-setbackground v`. With a field map
there is no padding test: every voxel is interpolated (the edge rule outside the input).
(spec writer, 2026-11-03; question 35 of part 2: right, confirmed) **Nearest neighbour** rounds
each coordinate first (half away from zero: `(int)(x + 0.5)` for `x > 0`, else `(int)(x − 0.5)`),
then reads that index through the edge rule: an index of −1 or `n` reads the edge voxel under the
extraslice rule, any other index outside the background value (`-setbackground`'s `v`); so
positions 1 to 1.5 voxels outside an edge take the edge's value.

**The windowed sinc exactly** (spec writer, 2026-11-02; question 13, observed with the model: 40000
of 40000 sampled voxels of `-applyxfm -interp sinc` bit for bit; the two sums in double, the weight
as `w_x·(w_y·w_z)` or the table's position in double each part from FSL in 38 to 91 % of them).
The table (full width `w`, half-width `h = (w − 1)/2`): 1201 samples, `m = 600` in single
precision; sample `k = 1 … 1201` at `x = ((k − m − 1)/m)·h` (single precision, left to right); the
sinc `1 − |x|` when `|x| < 1e-7`, else `sin(y)/y` with `y = π·x` rounded to single and the
single-precision sine (glibc's) and quotient; the window in double, rounded to single (Hanning
`0.5 + 0.5·cos(π·x/h)`, Blackman `0.42 + 0.5·cos(π·x/h) + 0.08·cos(2π·x/h)`, rectangular 1; 0 for
`|x| > h`; glibc's `cos`); the sample is the single product of the sinc and the window. The table
read at `t` (single): 0 if `|t| > h`; `q = (t/h)·m + m` in single, plus 1 in double, rounded to
single; `n = ⌊q⌋`, `f = q − n` (single); 0 if `n < 1` or `n > 1200`; otherwise `k_n·(1 − f) +
k_{n+1}·f` in double, rounded to single. At a position `p` (single), with `i₀ = ⌊p⌋` per axis: each
axis' `2h + 1` weights, the neighbour `i₀ + e` weighted by the table at `(p − i₀) − e` (the
difference in single precision, then `−e` added in single); over the neighbours inside the grid,
z outer from `i₀ − h`, then y, then x, the weight `(w_x·w_y)·w_z` in single, and the single
running sums `S += v·w` and `W += w`; the value `S/W` (single) when `|W| > 1e-9`, otherwise the
edge rule's value at `i₀`.

(spec writer, 2026-11-03; question 22 of part 2: the weights and the blend are as stated; the last
bits that remained are the sine's) **The table's sine is glibc's**, not the correctly rounded
sine: FSL's Linux build calls glibc 2.35's single-precision sine (on x86-64 the build with fused
multiply-adds; its code is Arm's Optimized Routines v19.11 `sinf`, MIT-licensed, at most 0.56 ulp
from the exact value). For the default table (full width 7, any window) 20 of the 1201 samples
differ from those of a correctly rounded sine, `k` = 8, 22, 24, 184, 211, 363, 378, 412, 424, 437,
765, 778, 790, 824, 839, 991, 1018, 1178, 1180, 1194 (the table is symmetric about `k = 601`); for
full width 9 six (`k` = 267, 478, 578, 624, 724, 935), for full width 5 fourteen. **(Observed** with
the model: with glibc's sine this section gives every voxel of `real/interp-sinc` bit for bit
(840,862 interpolated, the rest the background value), with a correctly rounded sine 32,052 of them
differ in their last bit, the clean-room count exactly; likewise applyxfm4D's sinc of float images
(§15.7: Blackman, full width 7) on four trial findings, 11,806 interpolated voxels: glibc's sine
gives FSL's values, a correctly rounded one the clean-room original's.**)** A correctly rounded sine
is larmorx's rule for its own default (the difference is the last bit of some voxels); FSL's values
exactly (`reproduce`) need glibc's sine.

**Data type**: the input's (§4.1), except that
a non-float type becomes float when the output's values span less than 1.5 (unless `-datatype`);
conversion to integers as mcflirt's FSL-09 rule (`specs/mcflirt.md` §9.4: truncation; larmorx's
default rounds and clamps). `descrip` is the writer's; units mm and s.

### 9.3 `-applyxfm` and `-applyisoxfm`

No optimisation: base scale 1; the reference read (a 4D reference cut to its first volume with the
warning); the input read as 4D; the initial matrix (`-init`, or the sform/qform with `-usesqform`,
else identity) is the result. With `-applyisoxfm s` the reference is first blurred and resampled
isotropically to `s` mm (§5). For each volume `t` of the input, in order: blurred to the reference's
smallest voxel size (unless nearest neighbour or `-noresampblur`), resampled as §9.2 — with the
**pad value taken from the unblurred first volume**, once — into volume `t` of the output; the output
has the input's TR. `-omat` writes the initial matrix. The program ends with status 0 after this.
(spec writer, 2026-11-03; FAST's clean-room questions of relays 2 and 3: the implementer's
observations were right) **The TR written** is the input's as read (§4.1): `|pixdim[4]|`, and 1
for an input with a time axis (`dim[0]` 4 or more, one volume or several) whose TR is 0; a 3D
input's `pixdim[4]` as stored, absolute (0 stays 0); the format does not matter; `pixdim[5..7]`
are the reference's **(observed:** NIfTI `dim[0] = 3` with TR 0, 2.5, -2 gives 0, 2.5, 2; `dim[0]
= 4` with TR 0 gives 1, one volume or two; ANALYZE likewise**)**. With `-v` at level 2 or more,
after each volume's `refvol` and `inputvol` image information, the output's own (`Resampled
volume:: Size = (nx,ny,nz,nt)`, `:: Dims = (dx,dy,dz,TR)` with that TR, `:: ROI Size`, `::
Minimum and maximum intensities are: <min> and <max>`) follows once, after the image is written
(not observed for a 3D input; from the order of the outputs).

(spec writer, 2026-11-03; questions 26, 31 and 32 of part 2: the implementer's observations are
right; confirmed) **The forms written.** The output volume starts as a copy of the reference (its
forms as FLIRT holds them, §4.1) and the resampling then completes its forms: an unset sform
becomes the qform's matrix with the qform's code; an unset qform becomes the sform's matrix with
the sform's code (its quaternion and offsets computed from that matrix by §3's matrix-to-quaternion
conversion and **written as computed**, not converted to a matrix and back); when both are unset,
both become `W_in·(D_in⁻¹·A⁻¹·D_ref)` (`W_in` the input's sform, else its qform, as FLIRT holds it;
`D` the voxel-size diagonals, `D⁻¹` by reciprocals; `A` the matrix in mm; the voxel-to-voxel
matrix's products `(D_in⁻¹·A⁻¹)·D_ref` first, then `W_in` times it, §12's products; stored in
single precision), with the code of the input's form used, the quaternion again from that matrix;
a reflection's positive determinant is written as it is. This holds for a registration's `-out`
image and for applyxfm4D's output (its first volume's matrix; §15.7). `-applyxfm` and
`-applyisoxfm` write the series as the reference copy it was made from, so their **unset forms
stay unset** (the completion reaches only the resampled volume, not the series' header; observed: 0
of 443 `-applyxfm` runs completed, 130 of 135 applyxfm4D runs and every `-nosearch` registration
whose matrix is FSL's). A quaternion FSL computes from a matrix (a completed qform, `-applyisoxfm`'s,
§9.3 above) is written once, as computed.

(spec writer, 2026-11-02; question 10, observed by the implementer, confirmed) The image is
written before the matrix: an image FSL cannot write (an output type it does not know) ends the
run before `-omat` is written. (After a registration it is the other way round: `-omat`, §9.1,
then the image.)

(spec writer, 2026-11-02; question 14, observed with the model: FSL's 172800 values of
`real/applyisoxfm-4d-blur-setbackground` bit for bit; a blur reading zeros parts in 43441 of them,
edge coefficients repeated in 5654) **The edge rule comes before the blur here**: the input's edge rule (the constant `v` with `-setbackground v`,
else the extraslice rule with the first volume's background value) is set before each volume is
blurred, so the blur reads the neighbours beyond the image by that rule (`v`, or the edge voxel one
voxel out and the background value further), not zeros as after a registration (§9.2, where the
blur comes first and reads zeros). With `-interp spline` and `-setbackground v` the spline's
coefficients are computed as for the extraslice rule (`specs/mcflirt.md` §9.3's prefilter, its
mirror-symmetric initialisation), but at evaluation the coefficients outside the grid count 0 (the
extraslice rule repeats the edge coefficient instead), and a position outside `[0, n − 1]` on any
axis gives `v`. The spline exactly: the coefficients along x, then y, then z (axes of one voxel
skipped), each column in double and the results stored in single precision after each axis; pole
`z = √3 − 2`; the causal start `c₀ + Σ_{i=1}^{N−1} zⁱ·cᵢ` with `N = trunc(ln(1e-8)/ln|z| + 1.5)`
(15) capped at the column's length, the powers by repeated products; the causal sweep `cᵢ += z·cᵢ₋₁`;
the anti-causal start `c_last = (−z/(1 − z²))·(2·c_last − l)` with `l` the column's last value
before the causal sweep; the anti-causal sweep `cᵢ = z·(cᵢ₊₁ − cᵢ)` downwards; every coefficient times
6. At a position `p`, the start index `⌈p⌉ − 2` per axis and the four cubic weights of the distances
`p − (s + i)` (`2/3 + ((0.5·a)·a)·(a − 2)` for `a < 1`, `(1/6)·((b·b)·b)` with `b = 2 − a` for `a < 2`,
in double); the value `Σ (c·w_x)·(w_z·w_y)` in double, z outer, then y, then x, rounded to single.
The input's values are those read (a scaled integer file: `raw·slope` then `+ intercept`, in
single precision).

(spec writer, 2026-11-02; question 9, observed with the model: FSL's `quatern_b`, `quatern_c`,
`quatern_d`, offsets and sform rows on a neurological reference with an oblique qform and no
sform) **`-applyisoxfm`'s header.** The resampling (§5) composes a set sform or qform (code ≠ 0)
with `diag(st_x, st_y, st_z, 1)` (`st = s/d`, single precision) and keeps an unset one as read
(for a neurological file: swapped by the read grid, §4.1); writing swaps both back with the new
grid's `n_x` and `s` (§4.1). So an unset sform keeps its rows but for its x translation, which
moves by the two fields of view (observed by the implementer: 57.75 became 64.75 for 16 voxels of
0.5 mm resampled to 3.5 mm). The written qform: every element of the matrix rounded to single
precision first, then the quaternion of §3's conversion (the NIfTI-1 reference library's, x87
operations included), its fields stored in single precision.

### 9.4 `-debug`

With `-debug`, once the images are prepared (the reference pyramid, its weights, the input at
8 mm), FLIRT saves in single precision, in the output type of `FSLOUTPUTTYPE`, in the working
directory: `refvol_8`, `refvol_4`, `refvol_2`, `refvol` (the reference's levels), `global_refweight1`,
`global_refweight2`, `global_refweight4`, `global_refweight8` (the reference weight's levels:
without `-refweight` the first is a 1 × 1 × 1 volume holding 0 with the base scale's voxel size,
the filtering of an empty weight, and the others are FSL's empty volumes), `testvol` and
`testweight` (observed). After the schedule, on standard error, `Final DEBUG call in FLIRT`,
`Pointer to impair is <the cost object's address>` (a run-dependent address; the original prints
any non-null value), `Final DEBUG call in FLIRT 2`, `Scale is:<the requested scale>`, then one cost
evaluation of the matrix (as the schedule's `measurecost 12 U:1 0 0 0 0 0 0 0 rel 8`, its result
appended to `U`), `Final DEBUG call in FLIRT 3` and `Final DEBUG call in FLIRT 4`. With the
boundary-based cost (§6.5) that evaluation also writes `debug`: two volumes on the reference
level's grid (its header), zero, where each pair of points of the boundary (the two sides' points
in reference voxels) writes, at the rounded midpoint of the two points, `w·u + (1 − w)` in volume 0
and `w` in volume 1 (`w` the pair's weight, `u` its cost term, both in single precision; later
pairs over earlier ones); a midpoint outside the grid is written where the reference's
extrapolation would read it: nowhere for zero and constant padding, the nearest edge voxel when it
is one voxel outside with extraslice (nowhere beyond), the mirrored or periodic voxel otherwise.

(spec writer, 2026-11-03; question 18 of part 2: the implementer's observations are right;
confirmed) The volumes' headers: each reference level is the reference resampled isotropically
by the same step as `-applyisoxfm`'s (§9.3), so its sform and qform follow its grid as
`-applyisoxfm`'s output header does (for the coarse levels, the subsampling by 2 of the level
before it, likewise); `testvol` is the input as read and blurred, so its header is the input's as
FLIRT holds it (its sform's negative zeros kept); `global_refweight1` without weights is the 1-D
one-voxel image above, at the minimum sampling's voxel size, with neither form. **At each
`setscale`**, before anything else: on standard error `MJ DEBUG OUTPUT: scale = <s>` and `MJ DEBUG
OUTPUT: min_sampling = <m>`, and on standard output `testvol DEBUG::` with its four lines of image
information, describing the pair's input **before** the scale takes the input again (§7.2).
**Whenever a pair's cost becomes `bbr`** (a pair made with that cost, or `setoption costfunction
bbr` on a pair without it), five lines on standard error around the boundary's set-up: `Setting
bbr seg 1`, `Cost is set to <the cost's number>`, `Cost == BBR is 1`, `Result (pre) of is_bbr_set
is 0`, then, after the set-up (§6.5), `Result (post) of is_bbr_set is 1`, or `... is 0` after
§6.5's error line when no boundary point was found: the boundary then counts as not set, and
FLIRT sets the pair's cost again before **every** cost evaluation, so the set-up, its error line
and these five lines come again at each evaluation (before its NaN warning, §6.5). **The final call** measures the first row of `U` (when `U` is empty it
measures nothing and appends nothing); then, with an empty `U`, FLIRT prints `Failed to calculate
any transformation matrix` (§9.1) as without `-debug`.

(spec writer, 2026-11-03; question 38 of part 2: the observations are right; the headers stated
exactly) **The levels' headers exactly.** `refvol` is the reference resampled isotropically to the
minimum sampling `m` (§4.3) by §9.3's step: the steps `st = m/d` per axis (single precision), the
sizes `max(1, trunc(n/st))` (single-precision quotient), and **only a set form** (code ≠ 0)
composed with `diag(st_x, st_y, st_z, 1)`; an unset form is kept as FLIRT holds it. `refvol_2` is
`refvol` subsampled by 2 when `m < 1.9`, otherwise `refvol` itself; `refvol_4` is `refvol_2`
subsampled by 2 when `m < 3.9`, otherwise `refvol_2` itself; `refvol_8` likewise from `refvol_4`
when `m < 7.9`. A subsampling by 2 gives the sizes `trunc((n + 1)/2)`, the voxel sizes doubled, and
again only a set form composed, with `diag(2, 2, 2, 1)` (no offset). Every level is written as §4.1
writes an image: for a neurological reference, each form (set or unset) swapped back with the
level's own `n_x` and voxel size, the field of view in single precision (§9.3), so **an unset form
of a neurological reference also moves**: its x offset changes by the read grid's field of view and
back by the level's (observed: a qform of code 0 with offset 58 is written with 65.5, 78 and 85.5 at
3, 6 and 12 mm, while the set sform's x translation is 60.5, 60.5 and 66.5); every element is
stored in single precision, the quaternion computed from the stored matrix (§9.3).
`global_refweight1` without weights is the empty weight's filtering: `dim[0]` 1, sizes 1 × 1 × 1,
the voxel sizes the minimum sampling, **`pixdim[4]` to `pixdim[7]` 1** (not 0), neither form, the
value 0. **(Observed** with the model: the sform rows and the quaternion fields of the four levels of
trial finding 170, a neurological reference of 0.8 × 0.8 × 3 mm, and of finding 2424, a
neurological reference with an unset qform, 16 of 16 levels bit for bit; `global_refweight1`'s
`pixdim` as stated in both.**)**

(spec writer, 2026-11-03; question 38 of part 2, the boundary-based cost without boundary points)
**What FLIRT writes after §6.5's error with `-debug`.** Without boundary voxels every BBR cost is
NaN (§6.5: the error line and the NaN warning at each evaluation), so no line search moves (§8.2,
equal and NaN costs) and every optimisation ends at its start: `U`'s rows are the starts (with
`bbr.sch`, relative to the `-init` matrix: the identity), the result is the `-init` matrix, and FSL
goes on as without the error: `-omat` written with that matrix, the final debug call measuring
`U`'s first row (NaN, printed as `-nan` followed by the row's 16 values), the `debug` volume
written (two volumes on the reference level's grid, all 0: there are no pairs), then the `-out`
image, the input resampled by the `-init` matrix (§9.2). **(Observed:** trial finding 2424, an
all-zero white-matter segmentation: FSL writes `debug` (11 × 12 × 10 × 2, zeros), `out` and the
`-init` matrix, status 0; the matrix is never NaN, so no inverse fails.**)**

## 10. `convert_xfm`

`convert_xfm [options] <input-matrix>`: `-omat <file>`, `-concat <second>` (result `second · input`),
`-fixscaleskew <second>` (the input's rotations and translations with the second's scales and skews:
both decomposed about the origin, combined, composed with 12 parameters), `-inverse` (applied last),
`-v` (verbose 5: prints `Initial matrix:`, the matrix, an empty line, `Second matrix:` or `Fix
Scale-Skew matrix:`, the matrix, an empty line, before each operation), `-verbose n`, `-help`. The
result is written as §2.5 (`-omat`) and printed (fixed, then an empty line) when verbose is above 0.
Errors: no arguments (usage on standard output, status 1); `Unknown option <w>` and a blank line for
a second non-option word (status 2); `Lacking argument to option <o>` and a blank line (2);
`Unrecognised option <o>` and a blank line (255); `Input matrix filename not found` and a blank
line (2); a matrix that cannot be opened prints `Could not open matrix file <f>`; fewer than 4 rows:
`Cannot read input-matrix` (status 254), `Cannot read fixscaleskew-matrix` or `Cannot read
concat-matrix` (253); the inverse of a singular matrix aborts (`inv(): matrix is singular`, signal 6).
The usage text names the program as invoked: `convert_xfm (Version 2.1)`, the copyright line, the
usage lines and options (exact text in the parity record).

## 10a. The background value and FSL-75

FLIRT computes an image's **background value** (the 10th percentile of a border shell, as
`specs/mcflirt.md` §9.2) in three places: each subsampling of the reference pyramid fills the
half-size level with the background value of the level it halves (§5); the final resampling
(`-out`, `-applyxfm`) pads the input with its background value unless `-setbackground` is given
(§9.2); the windowed-sinc cost's interpolation falls back to it where its kernel sums to about 0.
The shell is `e = min(2, n − 1)` voxels deep along each axis of size `n`; FSL sizes its buffer as
`2(x − 2eₓ)(y − 2e_y)e_z + 2(x − 2eₓ)·z·e_y + 2·y·z·eₓ` values, which is smaller than the shell it
fills (the terms with a negative factor count against it while their loops write nothing) exactly
when **the size along x is 3 and the size along y or z is at least 2, or the size along y is 3,
the size along z at least 2 and the size along x neither 2 nor 4**; and is empty for a **1 × 1 × 1**
image, whose first value FSL then reads. FSL fills the buffer in loop order (the two xy faces
for each depth `e < e_z`, x from `eₓ` to `x − eₓ − 1`, y from `e_y` to `y − e_y − 1`, the voxel at
depth `e` then its mirror at `z − 1 − e`; then the xz faces, x as before, z over the whole size;
then the yz faces, y and z over the whole size), keeps the values that fit, and takes the value at
position `⌊numbins / 10⌋` of those sorted; the rest are written past the buffer (the heap is
corrupted: FSL may abort or crash later, or finish, with the same result where the corruption
touched nothing it reads again; all observed on small random images, and one ordinary 25 × 30 × 27
image at 0.5 × 1.2 × 1 mm whose pyramid reaches 3 × 3 × 3, where FSL finished). The levels' sizes
follow from the images' sizes (§5), so images with 5 or 6 voxels along x or y meet it in the
pyramid. The original, by default (rule A), takes the 10th percentile (`⌊n / 10⌋` of the `n`
values sorted) of **every** value the loops write; with `reproduce`, the values FSL's buffer holds
and its position; in both modes it names FSL-75 wherever the buffer is too small (a notice: FSL
corrupts its heap there). A **1 × 1 × 1** image has no border (FSL reads an empty buffer): refused
in both modes (rule B), before writing anything, with a message naming the size and FSL-75, exit
status 1. NaN values in the border have no defined order in FSL's sort (FSL-22, as for mcflirt,
`specs/mcflirt.md` §9.2): the original sorts them last by default and names FSL-22; with
`reproduce` it gives them the order FSL's build gives them (libstdc++'s introsort, insertion sort
below 16 values), except where that sort would read outside the vector (sorted last there).

## 11. Defects (D13) and larmorx's defaults

The register (`docs/findings/upstream-defects.md`) holds the entries; what the original must do by
default and with `reproduce`:
- **FSL-09** (output types: truncation, int8 as uint8; §9.2): rounded and clamped by default.
- **FSL-11** (`FSLOUTPUTTYPE` unset): `.nii.gz` by default.
- **FSL-14** (a NaN voxel makes the cost NaN): non-finite values left out of the cost sums by default.
- **FSL-21**, **FSL-66** (no or negative bins: `-bins` below 8 gives 0 bins at the 8 mm scale; FSL
  aborts or crashes): refused with a message in both modes.
- **FSL-56** (NIfTI extensions' offset): corrected by default.
- **FSL-67** (BBR normals scaled by the reference level's voxel sizes, §6.5): **kept in both
  modes** (rule C, measured 2026-11-01): computing the normals in millimetres (the segmentation's
  own voxel sizes) moves fMRIPrep's BBR results by 0.016 mm (ds005040, 0.85 × 0.83 × 0.83 mm) and
  0.025 mm (ds000228, voxel sizes 1 mm up to a float's last bit) on average over the brain, and on a
  strongly anisotropic synthetic case with a known motion (0.85 × 0.83 × 2.5 mm, three starts) it
  brings the result 0.003 mm closer to the truth on average (0.060 against 0.063 mm) and not closer
  at the 95th percentile: below the size of BBR's own sensitivity to its last bits
  (`validation/investigations/fsl-flirt/fsl67_measure.py`).
- **FSL-68** (every error after the command line ends with exit status 0, nothing written; §2):
  exit status 1 with the same message by default; `reproduce` exits 0.
- **FSL-78** (`midtrans`: an exception of its computation, a singular or non-square matrix, is
  printed and the program exits with status 0, nothing written; §15.5): exit status 1 by default
  (rule B), FSL's 0 with `reproduce`, named in both modes.
- **FSL-79** (`applyxfm4D`'s spline interpolation of an integer image keeps its spline
  coefficients and each interpolated value in the image's type; §15.7): the float image's
  coefficients and values by default (rule A: the coefficients are a filter's output, not image
  values), FSL's with `reproduce`; named where the result differs.
- **FSL-80** (`applyxfm4D -3D` with sinc: the program asks for a rectangular window of full width
  9 but gets the blackman window of width 7 it defined first; §15.7): the rectangular width-9
  kernel by default (rule A), the blackman width-7 one with `reproduce`; named where the result
  differs.
- **FSL-81** (`aff2rigid` of FSL 6.0.7.23 stops with a Python `NameError` before writing; §15.8):
  the matrix computed and written by default (rule A), FSL's traceback and exit status 1 with
  `reproduce`, named in both modes.
- **FSL-90** (`-anglerep quaternion`: the search's starting points, Euler angles, composed as a
  quaternion's vector part; §8.1 step 9) (spec writer, 2026-11-02): composed as Euler angles by
  default (rule A: a documented option, the search's minima misread: four of
  `real/anglerep-quaternion`'s five starting points lose their rotation); FLIRT's composition, with
  its messages, with `reproduce`; named in both modes when a starting point has a rotation. Measured
  on `real/anglerep-quaternion`: FLIRT's matrix lies 0.37 mm (RMS deviation, §8.6) from the same
  registration with Euler angles (`-anglerep euler`), the corrected one 0.23 mm (the rest is the
  optimisations' own parametrisation); the corrected result is 0.19 mm from FLIRT's.
- **FSL-91** (a `-refweight` or `-inweight` with no voxel of at least 0.01; §6.4) (spec writer,
  2026-11-02): a registration with it refused by default (rule B: an empty weighting mask, every
  cost constant, FLIRT's matrix an artefact of its search); FLIRT's run with `reproduce`; named in
  both modes.
- **FSL-92** (an input or reference of one voxel, 1 × 1 × 1; §4.1) (spec writer, 2026-11-02): a
  registration of it refused by default (rule B: one value, FLIRT's matrix an artefact of its
  search); FLIRT's run with `reproduce`; named in both modes.
- **FSL-93** (a header voxel size of 0 makes the base scale 0; §4.2) (spec writer, 2026-11-02): the
  size counted as 1 by default, as reading the image counts it (rule A: FLIRT never finishes on an
  image its own reading accepts), named; refused with `reproduce` (FLIRT never finishes);
  `-basescale 0` refused in both modes.
- Kept (rule C): `pointflirt` reads a file of exactly three points as three coordinates per
  column (a 3 × 3 file is taken as given, not transposed; §15.6); documented.
- **FSL-204** (`pointflirt` with no points: both coordinate files empty or missing; §15.6) (spec
  writer, 2026-11-03): FSL crashes (a segmentation fault) after its `Could not open matrix file`
  lines; refused in both modes with a message naming FSL-204, exit 1 (rule B: no points to fit; a
  crash is never reproduced), FSL's lines printed first.
- Undefined behaviour, refused in both modes with a message: `-basescale 0` (FSL-93, §4.2; spec
  writer, 2026-11-02), an uninitialised matrix name (§7.1),
  `bbrstep` below 1 (FSL-71: FSL never finishes), `-pedir` without a field map read (§6.5), a `read`
  of an unparsable file (FSL-72: FSL reads for ever, its memory growing until an allocation fails:
  `std::bad_alloc`, exit status 0 under an address-space limit), the background value of a single
  voxel (§10a, FSL-75; the buffer too small for the border: corrected by default, FSL's values with
  `reproduce`).

## 12. Numerics and operation order

- Matrix arithmetic is Armadillo 14.2.1's (`specs/mcflirt.md` §13): 4 × 4 products in its small-
  matrix order (row by column, left to right); `inv(A)·B` as an LU solve with partial pivoting
  (`dgesv`, OpenBLAS's Haswell kernels); `A·B·C` as `(A·B)·C` for equal square sizes; `A·inv(B)·C·
  inv(D)` evaluates each inverse (LU) and then the products of four; `inv(A)` alone by LU (`dgetrf`
  + `dgetri`), with the 2×2 and 3×3 closed forms and the diagonal shortcut of Armadillo.
- (spec writer, 2026-11-02; question 11, observed with the model: FSL's text of `convert_xfm
  -inverse`, its `-0`s included) **The 4 × 4 inverse exactly.** A diagonal matrix: reciprocals.
  An upper triangle (the left-right flip of §4.1, the skew of §3): the triangle's inverse below.
  Otherwise the LU factorisation with partial pivoting, column by column (left-looking): for
  column `j`, the earlier row interchanges; the entries above the diagonal `a_ij − Σ_{k<i} l_ik
  a_kj` (the sum from 0 in order, then `+ 0`); the entries on and below it `y − A·x` (below); the
  pivot the first entry of largest magnitude, the rows interchanged, the entries below it
  multiplied by the pivot's reciprocal. Then the inverse of `U`, column by column: `d = 1/u_jj`;
  the column above the diagonal multiplied by the part already inverted (for each earlier column
  `i` in order: `x_k = x_i·u_ki + x_k` for `k < i`, then `x_i = x_i·u_ii`), then each entry
  multiplied by `−d` (so a zero becomes `−0`). Then from the last column to the first: the
  column's entries below the diagonal set aside and zeroed, and the column replaced by `y − A·x`
  with the columns to its right and the entries set aside; then the column interchanges in
  reverse order. Every `y − A·x` (OpenBLAS's matrix-vector kernel with `α = −1`): with four rows,
  the columns in pairs, `y − (a_{r,k+1}·x_{k+1} + a_{r,k}·x_k)` (the second product first, then one
  subtraction), a last single column as `y + a_{r,k}·(x_k·(−1))`; with fewer rows, `t` summed from
  0 in order, then `(−1)·t + y`. The kernels' fused multiply-adds occur only with `α = −1`, where
  they give the rounded subtraction above: no FMA changes these inverses.
- (spec writer, 2026-11-03; questions 36 and 37 of part 2) **The vector solves** (`A⁻¹·v`: the
  coordinate programs, avscale's translation, midtrans' `x_n`, `pointflirt`'s none) are LAPACK's
  `dgesv` on OpenBLAS: the **same factorisation** as the inverse (the left-looking LU above, its
  pivots and its pivot reciprocals), then the row interchanges applied to `v`, the forward
  substitution with the unit lower triangle and the backward substitution with `U`, each column by
  column (the entry solved, divided by the diagonal for `U`, then times its column subtracted from
  the entries still to solve). Whether that subtraction is fused is not visible in any printed
  output (the coordinate programs print 6 significant digits; no case of the record or the trial
  differs), so the original may form it either way (right: the original's choice holds).
  **When an inverse fails** (question 37: the implementer's reading was wrong): FSL's 4 × 4 inverse
  fails (`inv(): matrix is singular`) **only on an exact zero**: a zero pivot of the LU, a zero on
  the diagonal of a diagonal or triangular matrix (a 2 × 2 or 3 × 3 whose closed form declines falls
  through to these). A matrix with NaN or infinite entries factorises without a zero pivot (a NaN
  is not 0) and its inverse is computed, NaN in the affected entries: FLIRT goes on with NaN
  matrices and costs. In the trial's cases with −inf or NaN voxels (FSL-14 lets them in with
  `reproduce`), the centres of mass, and so every composed matrix and every voxel-to-voxel
  mapping a cost evaluation inverts, are NaN, and FSL ends at the matrix its NaN costs leave (it
  writes it, status 0); the original, in `reproduce`, inverts such matrices as FSL does (NaN, no
  stop), and stops only where an exact zero pivot arises.
- Every cost evaluation's sums are single precision in the visiting order (§6); the line search is
  single precision (`specs/mcflirt.md` §7). BBR's sums are double. (spec writer, 2026-11-02) No
  fused multiply-add in FLIRT's own arithmetic (the costs, the filters, the boundary points, the
  line search: FSL's x86-64 build has none there): every product is rounded before it is added;
  glibc's functions and OpenBLAS's kernels compute as their own builds do.
- glibc's `exp`, `tanh`, `logf` give the last bits (CORE-MATH agrees in more than 99.8% of calls).
- (spec writer, 2026-11-03; questions 22 and 24 of part 2) **The single-precision functions that
  decide FLIRT's paths**: glibc 2.35's `sinf` and `cosf` (on x86-64 the build with fused
  multiply-adds, Arm's Optimized Routines v19.11 code: at most 0.56 ulp) in §3's elementary
  rotations, makerot and the sinc table (§9.2), and glibc's `atan2f` (fdlibm's single-precision
  arctangent, `__ieee754_atan2f`'s algorithm) in §3's decomposition and avscale. None is correctly
  rounded; a correctly rounded one changes the last bit of some angles' sines, cosines and
  arctangents, so of some composed matrices, and a registration's line searches then part from
  FSL's within a few evaluations. **(Observed:** `real/dof6`'s `-verbose 7` trace, which the
  clean-room original follows for 3,982 evaluations, parts at the 3,983rd (a translation's 5th
  decimal) when the sine and cosine are correctly rounded, at the line search after it (line 4,814
  of the trace) when only the arctangent is; with all three as glibc computes them
  `real/weights-empty-refweight`'s trace is FSL's to its end, 140,494 lines. With every cost
  equal (§8.2) the arctangent alone decides where the path leaves FSL's.**)** larmorx's default may use correctly rounded functions (rule: the last bits of
  matrices and so a registration's path within FSL's own variability); FSL's traces and matrices
  exactly (`reproduce`, the records' trace comparisons) need these three functions as glibc
  computes them.
- Speed (built-for-speed original): the cost sums may be computed in blocks of rows in parallel only
  if the block sums are combined in the visiting order with FSL's three-level summation (row, slice,
  volume) preserved — the row sums are independent, so rows can run in parallel and be folded per
  slice in order; (spec writer, 2026-11-02) this holds for the costs summed in three levels
  (`normcorr`, `specs/mcflirt.md` §6.4; `labeldiff`, §6.3), **not** for `corratio`, `woods` and the
  mutual-information histograms, whose per-bin sums are single running sums over the whole grid in
  the visiting order (§6.2, appendix B): their rows can be interpolated in parallel, but the values
  must be added to the bins in the visiting order to keep FSL's bits; the search's coarse grid points are independent (each is optimised from the
  reference parameters) and can run in parallel; the fine grid's costs too; the threshold step's
  optimisations too. The pyramid's convolutions are separable and parallel over slices.

## 13. Validation plan for the original

Cases (the replica's `fsl-flirt-replica` cases are the model; their inputs are made by the suite
from ds005040's fMRIPrep run): fMRIPrep's 22 BBR calls (3 in the standard tier); the default schedule
on a BOLD reference to T1w at 6, 7, 9, 12 dof; every cost function; every search option; weights;
`-applyxfm` 3D and 4D with every interpolation and data type; the boundary-based options; every
shipped schedule; the 2D mode; the verbose levels; every failure of §2 and §10. (spec writer,
2026-11-02) The refusals and corrections of §11's FSL-90 to FSL-93: the replica's cases
`real/anglerep-quaternion` (FSL-90), `real/weights-empty-refweight` and `-inweight` (FSL-91),
`edge/one-voxel-input` (FSL-92), `edge/zero-voxel-size` and `edge/basescale-0` (FSL-93; FSL does
not finish, so the case checks that FSL is still running after 20 s).

Metrics and thresholds (PLAN.md §11.3):
- **Matrices**: the RMS deviation from FSL's matrix (§8.6, radius 80 mm about the origin) and the
  95th-percentile displacement over a brain mask of the reference: at most 0.1 mm for fMRIPrep's BBR
  calls and 6-dof runs, 0.5 mm for 12-dof runs; exact for `-applyxfm` and `convert_xfm` (identical
  text).
- **Images** (`-out`): with the same matrix (fed by `-applyxfm`), bit-identical; from the original's
  own matrix, NCC with FSL's image ≥ 0.999 inside the reference's mask.
- **Messages, statuses, files**: identical.
- **Band**: FLIRT is deterministic; its band comes from perturbed inputs (±0.5 of the last stored
  unit of the input; one slice cropped, reported) and from FSL 6.0.7.17 against 6.0.7.23; the
  record reports the original's distances as ratios to that band.

FLIRT's other programs (§15): every case of the record's `programs/` category (every option, the
usages, the files that cannot be read, the singular matrices, the aborts) identical in text and
exit status; avscale also on random matrices (rotations, scales, skews, reflections, any matrix:
identical text). `midtrans` and `pointflirt` (SVD-based: §15.5, §15.6) and `aff2rigid`: matrices
within 1e-9 of FSL's in every element (bit-identical if the original ports §8.3's library
routines), messages and statuses identical; `applyxfm4D`: bit-identical images for nearest
neighbour and trilinear in every data type, sinc and spline as §9.2's images (NCC ≥ 0.9999 with
FSL's, identical where both are exact); `extracttxt` and `pairreg`: identical text and matrices
(`pairreg` as FLIRT's). The parameter subsets and `alignpaxes` (§8.3, §8.7): the matrices'
thresholds above.

## 14. Open questions

Closed in part 3: the principal-axes alignment (§8.7), every parameter-subset mask (§8.3),
`midtrans`, `pointflirt`, `applyxfm4D` (§15.5 to §15.7), the scripts (§15.8), `-debug` (§9.4) and
`makerot`'s NaN signs (§15.4). Open:
1. The coordinate programs' `-warp` (FNIRT's warp fields): refused by the original (and by the
   replica) until FSL's warp-field libraries are ported (`docs/next-steps.md`).
2. The sign of NaN results from non-finite inputs in `reproduce` mode (FSL-14 lets them in): an
   all-NaN `-omat` matrix when a schedule optimises relative to a row (`optimise ... rel`, with or
   without a parameter subset), and the NaN voxels of `applyxfm4D`'s spline interpolation of an
   image with NaN and infinite voxels: FSL writes `nan` or `-nan` by an operand order not specified
   here (the values are NaN either way; six findings of the part-3 trial's 209,657 cases and one
   of its pre-check's).
3. Not ported, by decision: `standard_space_roi`, `flirt_average`, `epi_reg` (they need FSL's other
   programs: `fslmaths`, `fslroi`, FAST, `fugue`).

### The clean-room questions of 2026-11-02 (spec writer)

The questions of FLIRT's clean-room original, part 1 (its black-box observations:
`docs/findings/fsl-flirt-original.md`), answered in the sections named. "Right", "incomplete" or
"wrong" is the observation as the implementer stated it. The models that reproduce FSL's numbers
from this spec's text alone are in `validation/investigations/flirt-spec-answers/` (its README).

| # | Question | Answered in | The observation | Confidence and check |
|---|---|---|---|---|
| 1 | `corratio` and `woods`: the points of a bin with at most two (weighted) points | §6.2 (`specs/mcflirt.md` appendix A for mcflirt) | right: left out of the count, the sums and the total variance (`corratio`), of the count (`woods`) | high: the model gives FSL's six printed `corratio` (smoothing 8 and 0) and `woods` values on two images; the sparse bins out of `A` only give 0.982248 for FSL's 0.984415 |
| 2 | `woods`' formula | §6.2 | incomplete: `Σ n_b σ_b/μ_b / n` with `σ_b` from `n_b − 1` holds for bins with a positive sum; a bin whose sum is not positive adds `n_b²·σ_b`; appendix A's `n_b²·σ_b/μ_b` corrected | high: FSL's 37174512 on the BOLD reference minus 30000, where `n_b·σ_b` gives 20844 |
| 3 | The correlation ratio's sums and precisions | §6.2, §12 | incomplete: the per-bin single-precision running sums in the sampling order are right (one level, products rounded, no fused multiply-add); missing were the two double-to-single roundings of the result (`η = 1 − A`, then the cost `1 − η`) | high: the model prints FSL's costs and parameters at all 23 evaluations of the search's first sweep on `real/dof6` (the 9th and 10th included); without the two roundings it parts at the 5th, with double sums at the 2nd. Also stated: the centres of mass' single-precision `v − v_min` and block sums (§8.1), needed for the printed translations |
| 4 | BBR's normals: the Gaussian, the gradient's weights, the voxels' order | §6.5 | wrong reference (`specs/bet.md` has no such masks): a Gaussian of σ = 2 mm (radius `2·trunc(σ − 0.001) + 3` voxels, not that many taps) and weights 3, 1, 1/3 (not `[1, 2, 1]`); the order z, y, x was right | high: the model gives FSL's 0.537036 (and the other 15 printed costs of the initial matrix: `bbrstep` 1, 2, 200, 201; default, `-noclamp`, `local_abs`, `global_abs`) |
| 5 | `-bbrtype local_abs` | §6.5 | right: `min(u, 2 − u)` per term; the 1.4 mm come from the normals (question 4), which this cost amplifies | high for the formula (the model's four `local_abs` costs are FSL's); medium that the record's case then passes (FSL's own band 0.90 mm) |
| 6 | The search: (a) the grids follow the `search` command's dof; (b) the starts are the sampled parameters; (c) the minima z outer; (d) `P` holds each start with its own cost; (e) both centres measured again | §8.1 steps 2, 3, 4, 7, 8, 9 | (a), (c), (d), (e) right; (b) right for the grids and the threshold step, incomplete for the minima: their first `min(-dof, 7)` parameters are composed and that matrix's decomposition is the start (the same angles to single precision; with `-dof 6` the median scale dropped); also stated: the grids' tolerances (`x₀` the parameters in force when the search starts), the percentile's element, the list's replacement rule, and `-anglerep quaternion`'s minima read as quaternions (`real/anglerep-quaternion`'s four messages) | high (source; FSL's four messages counted on the five minima of the `-verbose 7` trace) |
| 7 | The convergence test's `n_t` in the subset form | §8.2 | right: the tolerance list's length (the subset's columns; 12 for every free optimisation); also the weights `|1/t|/n_t` first and the sum rounded to single | high (source) |
| 8 | A `setscale` that only resets the input keeps the pair's centre | §7.2 | right; a later `search` or `aligncog` measures the current (unblurred) input's centre afresh | high (source) |
| 9 | `-applyisoxfm`'s unset sform and the qform's last float bit | §4.1, §9.3 | right about the unset sform (both forms swapped by the two grids' single-precision fields of view); incomplete for the qform: its matrix is rounded to single precision before §3's conversion | high: the model gives FSL's six quaternion and offset fields and twelve sform values on an oblique neurological reference (a double field of view moves the sform's x translation, 1.803835 for 1.803831) |
| 10 | `-applyxfm` writes the image before `-omat` | §9.3 | right (a registration writes `-omat` first) | high (source) |
| 11 | `inv(A)`'s `-0` and OpenBLAS's fused multiply-adds | §12 | right about the order; the fused multiply-adds occur only with `α = −1`, where they equal the rounded subtraction: none changes the inverse | high: the model prints FSL's `convert_xfm -inverse` text, its two `-0`s included |
| 12 | `alignpaxes` with a non-finite moment | §8.7 | right: an empty line and the warning for each non-finite image (the reference level's first), then the error | high (source; the implementer's observation) |
| 13 | The windowed sinc's last bits | §9.2 | incomplete: the table's single-precision samples and lookup (the position's last addition in double), the per-axis weights at `(p − i₀) − e`, the weight `(w_x·w_y)·w_z` and both sums in single precision, z outer | high: the model gives 40000 of 40000 sampled voxels of `-applyxfm -interp sinc` bit for bit; double sums, `w_x·(w_y·w_z)` and a double lookup position part in 38 to 91 % |
| 14 | The spline with `-setbackground` | §9.3 | incomplete: with `-applyxfm` the edge rule is set before the blur, which reads `-setbackground`'s constant beyond the image; the spline's coefficients are the extraslice rule's but count 0 outside the grid; the prefilter and the evaluation stated exactly | high: the model gives FSL's 172800 values of `real/applyisoxfm-4d-blur-setbackground` bit for bit (a blur reading zeros parts in 43441, edge coefficients in 5654) |
| 15 | `-usesqform`'s 4.5e-6 mm | §4.1, §8.5 | the single precision found: the left-right swap of a neurological file, whose field of view `(n_x − 1)·d_x` is a single-precision product | high: the model gives FSL's `-13.74984741` (a double field of view gives `-13.74984288`) |
| 16 | `convert_xfm -fixscaleskew`'s 8th digit | §3 | incomplete: the decomposition's single-precision steps, the skew's triangular inverse and the scales' reciprocals, and the composition's elementary rotations `(B·C)·Bᵀ` (whose (1, 1) entry is `u_x²`) are FLIRT's | high: the model gives FSL's ten digits on the suite's `-fixscaleskew` and on a composition of double angles, where the textbook rotation parts in the 8th digit (1.018201155 for 1.018201124) |
| 17 | A schedule without `setscale` runs on a first pair | §7.4 | right: the 8 mm level, the input blurred to 8 mm, `trunc(bins/8)` bins, the main cost; the requested scale 1 | high (source) |
| 18 | The base scale before the single slices' tripling | §4.2 | right (the headers as stored) | high (source) |
| 19 | Powell's direction's tolerance | §8.2 | right in the L1 sense: `u = |1/Σ|û_i/t_i||`, summed in single precision; also along the axes `u = fl(1/fl(1/t))`, not `fl(t)` | high (source) |
| 20 | The paddings | §9.2 | right: the mask's single-precision pre-image is the interpolation's; within `p` voxels the edge rule (extraslice, or `-setbackground`'s constant); no test with a field map | high (source; the implementer's observation) |
| 21 | Candidate refusal: an all-zero `-refweight` or `-inweight` (every weighted cost 0 / 0) | §4.1 step 3, §6.4, §11 (FSL-91) | incomplete: FLIRT's weighted costs are not 0 / 0 but constant (each has a value for no weight), BBR's NaN; the condition is FLIRT's own empty mask (no voxel of at least 0.01), which also blanks the images. Rule B: refused by default, FLIRT's run with `reproduce` | high: FSL 6.0.7.23's runs (an all-zero reference weight at 6 and 12 dof and with `bbr`, an all-zero input weight: rotations of 95 and 143 degrees, 2339 NaN warnings), the replica identical in `reproduce` |
| 22 | Candidate refusal: images of one voxel along every axis | §4.1, §11 (FSL-92) | right (a 1 × 1 × 1 input, reference or both: a rotation of the search's grid, deterministically). Rule B: refused by default, FLIRT's run with `reproduce` | high: FSL's three runs, the replica identical in `reproduce` |
| 23 | (spec writer's lead) `-anglerep quaternion`'s search minima | §8.1 step 9, §11 (FSL-90) | — | high: rule A; measured (FLIRT's matrix 0.37 mm from the Euler registration, the corrected 0.23 mm) |
| 24 | (spec writer's lead) a header voxel size of 0 | §4.2, §11 (FSL-93) | — | high: FSL still running after 60 minutes; the replica's trace (infinite voxel sizes, a NaN initial matrix, a pyramid level of −2147483648 voxels per axis) |
| 25 | (spec writer's lead) a zero BBR normal | §6.5 | — | unchanged: stated in §6.5 (NaN points and cost, FSL's warnings); unrealistic on a segmentation, not registered |

### The clean-room questions of 2026-11-03 (spec writer)

The 38 numbered questions of FLIRT's clean-room original, part 2 (its findings:
`docs/findings/fsl-flirt-original.md`, part 2's sections), answered in the sections named; 3 was
superseded by 27, 15 settled before (the oracle cache), 29 answered by 30. The models that
reproduce FSL's outputs from this spec's text alone are in
`validation/investigations/spec-answers-3/` (`flirt_models.py`, its README's FLIRT section); FSL
6.0.7.23's runs went through the oracle cache (`flirt_probes.txt`, `flirt_probes_trace.txt`).

| # | Question | Answered in | The observation | Confidence and check |
|---|---|---|---|---|
| 1 | makerot's construction (the stale "§8.5's rotation") | §15.4 | right: it is §3's elementary rotation of the whole angle vector (`u` not normalised again, `(1, 0, 0)` for an exactly zero `v`, single-precision `θ`, its cosine and sine, the identity below 1e-8), the axis, centre and angle single-precision values | high: the model gives FSL's ten digits of 11 of 11 `-o` matrices (the default axis, FSL-76's `0,0,4`, oblique axes, `1e-30,0,1`, the 1e-8 limit on both sides, `--cov`) |
| 2 | avscale's precisions; the check `M⁻¹·R·K·S`'s residual sign | §15.1 | incomplete: the scales and skews single-precision numbers and the translations double are right; the angles are `atan2f`'s single-precision values; `R` is §3's composition about the origin, the check `((M⁻¹·R)·K)·S` with §12's inverse (whose exact steps decide the residuals' signs) and small products | high: the model gives every printed block (the matrices, scales, skews, mean, check, inverted eddy matrix) of 3 probes and of the 47 avscale findings without a volume of the part-2 trial, 250 of 250, the check's `-0.000000`s included (FSL from the cache); with LAPACK's inverse instead of §12's, 11 of the 250 blocks part (the check's signs of zero): the residuals' signs are §12's inverse's |
| 4 | the coordinate programs' scan: `-`, an unknown last word, `-flirt` | §15.2 | right (any word starting with `-` that is not a no-value option is taken as needing a value) | high (source; the implementer's black-box runs) |
| 5 | standard input: the prompt, the refusal, std2imgcoord's repeated triple | §15.2 | right: heading and prompt before the terminal test, the message names the program by its bare name, std2imgcoord reads a terminal, the repeated-triple test exact, never on the first triple | high (source; the implementer's direct runs) |
| 6 | numbers read as libstdc++ reads doubles | §2.2, §15.2 | right: `nan`, `inf`, out of range end the input (the triple being read not used); also an underflow reads 0 without ending it, `0x10` ends at its `x` | high: the model gives FSL's coordinate lists of 5 of 5 `img2imgcoord` probes |
| 7 | `-warp` of a readable image that is not a warp field | §15.2 | incomplete: FSL accepts exactly three volumes (by intent code, or as a displacement field of guessed convention); other images: its message, exit 1, after the verbose lines | high (source; observed on a 4-volume image) |
| 8 | the matrix files' reading | §2.2 | right, now stated exactly: numeric lines by their first word (`strtod`), columns from the first numeric line's words, a failed read repeating the last value along its line, the largest double for an overflow, an underflow not failing, a short line's error | high: the model gives FSL's file or error for 14 of 14 `convert_xfm -omat` probes |
| 9 | midtrans: `Pxx_av`, the centre's four values, the order, the template's error, a non-finite determinant | §15.5 | right but for the last: a non-finite determinant is not below 1e-6, so FSL uses the transform (NaN rows, exit 0); the "unreadable" cases were `nan`/`inf` words read as 0 by §2.2's reader | high: FSL's runs of a `1e200`-scale matrix (determinant overflow: NaN rows, exit 0) and of a singular one (`Could not read matrix`) |
| 10 | pointflirt: the transposition, a missing file, a NaN coordinate | §15.6, §11 | transposition and missing file right; the NaN reading wrong: a `nan` word reads 0 (§2.2), and the result is the exact fit of the points as read; both files missing crash FSL (FSL-204, refused) | high: `1 2 nan` and `1 2 0` give the same bytes; two missing files: signal 11 (observed) |
| 11 | applyxfm4D: no blur, the reference's sform, the read errors, the matrices inverted first, `-v` | §15.7 | right | high (source; the implementer's black-box runs) |
| 12 | extracttxt's negative relative start | §15.8 | right: the script feeds a negative start to dc as `0 0 k − num +`, so dc never runs short of operands | high (source; the implementer's runs) |
| 13 | aff2rigid with one argument and with bad matrices | §15.8 | right | high (source) |
| 14 | pairreg's three schedules | §15.8 | — (asked): stated as behaviour; `pairreg1.sch` is the default schedule's first three steps exactly; the exact lines are FSL's `-v` echo | high (source) |
| 16 | the verbose levels of the search, `-debugsave`, the subset line, measurecost's silence, `Previous scale used` | §2.3 | right; and §2.3's "2 more during the free optimisation" was the spec's error (the same lowered level); `-debugsave`'s `costs` is written from level 5 (after the threshold step), the other grids from 6 | high (source; the implementer's traces) |
| 17 | level 2's exact lines, `-noclamp`, `-noresample`, `-2D` | §2.3 | right; `-2D`'s missing sform lines come from its one-slice images (§4.1 step 1 drops their forms), not from `-2D` itself | high (source; the suite's `-2D` images have one slice) |
| 18 | `-debug`'s volumes and lines | §9.4 | right; with no boundary voxel the post line reads `is_bbr_set is 0` | high (source; the implementer's runs) |
| 19 | `setoption`'s echo; a short tolerance list | §2.3, §7.3 | right: the next `measurecost`, `optimise`, `search` or optimisation stops with the index error | high (source) |
| 20 | the free optimisations' start under gimbal lock; FSL-90's messages with `-dof 6` | §8.1 step 9 | the start right (the decomposition composed again; `P` keeps the start composed once); the "composed twice at dof 6" model wrong: the message prints at every invalid composition, the evaluations' included; an invalid start keeps only its scale (no translations: the spec's "translations and scale" was wrong) | high: on the suite's pair FSL's 8 messages with `-dof 6` are 4 invalid starts + 4 evaluations outside the unit ball, its 4 with 12 dof the 4 starts (the model counting the trace, `quat-messages`); the 4 invalid starts' `Starting with :` matrices are the identity |
| 21 | the weighted costs' edge factors' order | §6.4 | right: `(((w_t·w_r)·f_x)·f_y)·f_z`, each factor's quotient first; a negative weight set to 0 | high (source; the implementer's trace of `real/weights-normcorr`) |
| 22 | the sinc's and applyxfm4D's float spline's last bits | §9.2, §15.7, §12 | the sinc: the weights and the blend were right; the remaining last bits are the table's sine, glibc's single-precision `sinf` (not correctly rounded: 20 of the default table's 1201 samples differ from the correctly rounded sine). The spline: right as §9.3 states it; §15.7's pointer to mcflirt's spline replaced by §9.3's, double images read and filtered in double, the value still rounded to single | high: with glibc's sine the model gives every voxel of `real/interp-sinc` (840,862 interpolated), with a correctly rounded sine exactly the 32,052 the implementer counted; applyxfm4D's sinc of float images on 4 trial findings: glibc's sine gives FSL's 11,806 interpolated voxels, the correctly rounded one the original's; the spline model gives FSL's values at every interpolated voxel of the 5 spline findings (3 float, 2 double: 13,315 voxels), where the original still differs in 5,177 (not from this text: none of twenty other readings tried gives its values: each pass's storage precision, the weights' order and precision, a single-precision sum, the edge coefficients, the positions computed directly) |
| 23 | `leastsq`'s exact sums and order | §6.2 | — (asked): three-level single-precision sums (row, slice, total) of `δ·δ` or `(w·δ)·δ` and of the weights, the quotient single, `(max − min)²` when the weight (count) is not above 1 | high: the model gives FSL's six printed costs at 8 mm (identity and two translations, smoothing 8 and 0) bit for bit; one-level sums give none, double sums three |
| 24 | FSL-91/FSL-92 with `reproduce`: the ties of the line searches, sorts and list | §8.2, §12 | the ties are §7.2's strict comparisons (NaN costs alike): no line search moves, each optimisation ends after one sweep at its start; the implementer's trace was right through 53,205 evaluations; where it leaves FSL's is the decomposition's arctangent under gimbal lock: FSL's is glibc's `atan2f`, not correctly rounded | high: the model gives all 3,256 evaluations of the 52 optimisations at 8 mm in each of FSL's three traces; the original leaves FSL's trace at the start whose matrix it prints 0.951056 for 0.951057 (a print-only sign of a near-zero skew three lines earlier is its own arithmetic: not from the trigonometric functions) |
| 25 | mcflirt's centres of mass blocked too? | §8.1 step 3; `specs/mcflirt.md` §6.1 | right: every centre of mass of FSL's image library is the blocked sum of §8.1 step 3, mcflirt's (both its centres) included; `specs/mcflirt.md` §6.1's "one double sum" is to be corrected (the handoff) | high (source) |
| 26 | the forms a registration's `-out` and applyxfm4D write when one is unset; `-applyxfm` keeps it | §9.3 | right: the resampling completes the copy of the reference's forms; `-applyxfm`'s series header is not completed | high (source; the implementer's 130 of 135 and 0 of 443 runs) |
| 27 | an image with neither form: `V = S`, x not reversed | §15.2 | right (the spec's "else its voxel sizes" held; part 2's first reading `F·S` was the wrong one); the standard programs warn for such a `-std` image | high (source; 20 of the trial's 37 coordinate findings then agreed) |
| 28 | BBR without boundary voxels: where the error and the NaN warning print | §6.5, §9.4 | right: the cost is set (and the boundary tried) at each pair's set-up, at `setoption costfunction bbr` and before each evaluation | high (source; FSL's lines on five schedules) |
| 30 | applyxfm4D's char group signed; FSL-79's conversions | §15.7 | right: plain `char` (signed on x86-64) for uint8 and int8 (FSL-111); conversions through a 32-bit integer, wrapped | high (source; the 29 uint8 trial findings) |
| 31 | a reference with neither form: the input's form through `W·D_in⁻¹·A⁻¹·D_ref` as both forms | §9.3 | right | high (source; the implementer's 25 probes) |
| 32 | a quaternion computed from a matrix written as computed | §9.3 | right | high (source) |
| 33 | `Erroneous dof`: once per row and per free start | §8.2 | right; also never for an optimisation in a parameter subset | high (source; 15 of 16 sampled trial cases) |
| 34 | the qform as FSL holds it in the coordinate programs | §15.2 | right (§4.1's conversion) | high (source; 18 of 18 sampled findings) |
| 35 | nearest neighbour outside: the nearest index first, then the extraslice rule | §9.2 | right: rounding half away from zero, then the edge rule on that index | high (source; trial #8481) |
| 36 | the vector solves' LU | §12 | right: `dgesv`, the same factorisation as the inverse, then the two triangular solves; the solves' last bits are invisible in every printed output | medium for the solves' fused subtraction (not observable), high for the factorisation (source) |
| 37 | a singular inverse during a registration with non-finite voxels | §12 | wrong reading: FSL's inverse fails only on an exact zero pivot; NaN or infinite matrices are inverted (NaN) and FLIRT goes on; the original must not stop on them in `reproduce` | high (source) |
| 38 | `-debug`'s volumes on oblique and anisotropic images; `-debug` with BBR and no boundary point | §9.4 | right: the levels compose only their set forms, and every form of a neurological reference, an unset one included, is swapped back with the level's grid (its x offset moves); `global_refweight1`'s `pixdim[4..7]` are 1; without boundary points every cost is NaN, nothing moves, FSL writes `-omat` (the `-init` matrix), `debug` (zeros) and `-out` | high: the model gives the sform and quaternion fields of the 8 levels of findings 170 and 2424 bit for bit; FSL's files on 2424 (observed) |

## 15. FLIRT's other programs

All print with C++'s stream formatting: numbers with 6 significant digits (`%g`) until a matrix
is printed, which switches the stream to fixed notation with 6 decimals for good; a matrix is its
rows, each value in fixed notation with 6 decimals followed by a blank (`-0.000000` for small
negatives). An **Armadillo expression** printed (`std2imgcoord`'s inverse matrix) uses Armadillo's
own layout and restores the stream's state: 4 decimals, right-aligned in 9 columns (13 in
scientific notation `d.dddde±XX` when a finite value is at least 100 in magnitude, or non-zero and
at most 1e-4; 10 in fixed notation when one is at least 10 in magnitude), zeros as `0`, `nan`,
`inf`, `-inf`. An uncaught exception ends with the C++ runtime's two lines (`terminate called after
throwing an instance of '<type>'` and `  what():  <message>`) and signal 6; the original prints
them and exits 1 (`docs/porting-guide.md`, failure cases). Matrix files are read as FLIRT reads
them (§2): a missing file prints `Could not open matrix file <name>` and
gives an empty matrix; fewer numbers than the first numeric line announces throw `Could not find
enough numbers in matrix file`. Images that cannot be read throw newimage's exception
(`Image Exception : #63 :: No image files match: <stem>`, then `#22 :: Failed to read volume
<name>` with `Error : ...`). Matrices other than 4 × 4 where FSL would compute with them beyond
4 × 4 (a determinant, an inverse) are refused by the original with a message (FSL computes part
of the output first).

### 15.1 `avscale [--allparams/--inverteddies] matrixfile [non-reference-volume]`

- Fewer than one argument: `Usage: avscale [--allparams/--inverteddies] matrixfile
  [non-reference-volume]` on standard error, exit 255. A first argument starting with `-` is the
  option (any such word; only `--allparams` and `--inverteddies` change anything), the next the
  matrix; a missing matrix argument throws a `std::logic_error` (`basic_string: construction from
  null is not valid`): `Image error`, then the runtime's lines, signal 6.
- With a volume argument: the volume is read first (an empty name is not read: the centre of an
  empty volume, `WARNING::in calculating COG, total = 0.0` on standard error after the matrix is
  read, centre 0), then the matrix; the centre is the volume's centre of gravity in scaled mm
  (`specs/mcflirt.md` §6.1). A matrix of fewer than 4 rows: exit 254 (no message besides the
  reader's).
- The decomposition of §3 (Euler) about the centre; any exception is caught, its message printed
  on standard error (`std::runtime_error`s; `Image error` for others), and thrown again (signal 6):
  a zero scale makes the solve singular (`matrix multiplication: problem with matrix inverse;
  suggest to use solve() instead`), as does a NaN entry.
- Prints `Rotation & Translation Matrix:` and the rotation-and-translation matrix (the first six
  parameters composed about the origin) and a blank line; with `--allparams` `Rotation Angles
  (x,y,z) [rads] = ` and `Translations (x,y,z) [mm] = ` each followed by the three values as a row
  and a blank line; `Scales (x,y,z) = `, `Skews (xy,xz,yz) = ` likewise; `Average scaling = ` the
  mean of the scales (double sum over 3, stored in single precision) and two newlines;
  `Determinant = ` the determinant (Armadillo's), `Left-Right orientation: preserved` (determinant
  above 0) or `swapped`, a blank line.
- The half transforms: with `M' = M` times `diag(−1, 1, 1, 1)` when the determinant is negative,
  the **square root** of `M'`: its quaternion decomposition (§3) with the rotation halved (the
  vector part times `1/(2 cos(t/2))`, `t = asin(|v|)`, both in double), the square roots of the
  scales and half the skews; its rotation `R` (3 parameters, translations 0), `K` the half skews,
  `S` the root scales; its translation solves `((M'·S⁻¹·K⁻¹·R⁻¹ + I)'s 3 × 3 part)·t = M's
  translation` (an LU solve; the four-term product with each inverse evaluated); the forward half
  is `R·K·S` with `t` (the products left to right), the backward half the forward times `M⁻¹`.
  Printed after `Forward half transform =` and `Backward half transform =`, each with a blank line.
  A singular `M` throws `inv(): matrix is singular` (signal 6, after the printed lines).
- `--inverteddies`: after a blank line, `Matrix check: mat^-1 * rotmat * skew * scale =` and
  `M⁻¹·R·K·S` (left to right), a blank line, then `Inverted eddy matrix:` and `R·K'·S'` with `S'`
  the scales with `1/s_y`, `K'` the skews with the xy and yz skews negated.
- (spec writer, 2026-11-03; question 2 of part 2, observed with the model: every printed block of
  the matrices, the scales, skews and their mean, the check and the inverted eddy matrix, FSL's
  to the sign of each zero on 3 probes and on the 47 avscale findings without a volume of the
  part-2 trial, 250 of 250 blocks) **The numbers exactly.** The parameters are §3's decomposition
  of `M` about the centre: the scales and skews single-precision numbers, the angles `atan2f`'s
  single-precision values, the translations double. `R` is §3's composition of the three angles
  about the **origin** (three elementary rotations, each through §3's `(B·C)·Bᵀ` with the
  single-precision cosine and sine, `((I·R_x)·R_y)·R_z` by §12's small products), then the three
  translations added to its fourth column. `K` is the identity with the three skews at (1, 2),
  (1, 3), (2, 3), `S` the identity with the three scales on the diagonal (their single-precision
  values). The check is `((M⁻¹·R)·K)·S`, each product §12's small 4 × 4 product (each element the
  sum, in order, of the rounded products, the first product first) and `M⁻¹` §12's 4 × 4 inverse;
  the inverted eddy matrix `(R·K')·S'` with `1/s_y` a double quotient. The check's residuals (of
  about 1e-10 to 1e-17, printed `0.000000` or `-0.000000`) follow from these operations alone.

### 15.2 `img2imgcoord`, `std2imgcoord`, `img2stdcoord`

Command lines (options anywhere; a word not starting with `-` is the coordinate file; an empty
word skipped; `-help` prints the usage on standard output and exits 0; no argument prints it and
exits 1): `-src`/`-dest` (img2imgcoord) or `-img`/`-std` (the others), `-xfm` or `-premat` (the
matrix), `-warp` (a FNIRT warp field), `-vox`, `-mm`, `-v` (img2imgcoord: verbose level 5; the
others: 1), `-verbose` (the others: 5), `-flirt` (accepted; the others print `WARNING::Using
outdated options, please update to new usage`), `-` (the others: read standard input). An option
that needs a value and is last: `Lacking argument to option <o>` and the scan ends (the run goes
on); an unknown option: `Unrecognised option <o>`, exit 255. A missing source (input) name:
`ERROR:: Source volume filename not found` (img2imgcoord), `ERROR:: image filename not found`
(std2imgcoord), `ERROR:: input image filename not found` (img2stdcoord), followed by a blank line;
likewise for the destination (`ERROR:: Destination volume filename not found`) and, with `-std`
given empty, `ERROR:: standard image filename not found`; the run goes on (the image read then
throws). Usage texts are FSL's, verbatim (the record compares them).

(spec writer, 2026-11-03; question 4 of part 2: the implementer's observations are right;
confirmed) The scan exactly: a word starting with `-` that is not one of the program's options
without a value (`-help`, `-vox`, `-mm`, `-flirt`, `-v`; the others also `-verbose` and `-`) is
taken as an option with a value: when it is the **last** word, `Lacking argument to option <w>`
and the scan ends (the run goes on with what was read; this holds for an unknown word too, and
for `-` in img2imgcoord, where `-` is not an option: its coordinates then come from standard
input, as with no file); otherwise a known option takes the next word and an unknown one prints
`Unrecognised option <w>`, exit 255. `img2imgcoord -verbose` is unknown. img2imgcoord accepts
`-flirt` silently; the others print its warning on standard error.

Images are read **header only**: sizes below 1 count 1; voxel sizes as stored (magnitudes, no
repair of zero sizes, no ANALYZE origin); swapped to radiological order when stored neurologically
(the sform and qform follow). Defaults: img2imgcoord in voxels, std2imgcoord output in mm,
img2stdcoord input in voxels.

Per program: img2imgcoord reads `-src`, then `-dest`; the others `-img`, then `-std` when given
(without it an empty standard volume: no sform or qform, 1 mm voxels). With verbose level above
3: `<name>:: SIZE = x x y x z` and `<name>:: DIMS = dx x dy x dz mm` (a blank line after), for the
destination then the source (`Destination Volume`, `Source Volume`; the others `standard image`
when given, then `input image`). The matrix (`-xfm`; the identity without one) must have 4 rows
(`Cannot read transform file`, exit 254); verbose above 3 prints ` affmat =`, the matrix and two
newlines (std2imgcoord also ` Inverse affmat =` and the inverse as an Armadillo expression).
`-warp`: the file is read as an image; when it cannot be, its exception's lines and `An error
occured while reading file: <name>`, exit 1 (with a readable warp field the original's behaviour is
open, §14). (spec writer, 2026-11-03; question 7 of part 2: incomplete; observed: a 4-volume image)
FSL reads the file as a 4D image and accepts it only with **exactly three volumes** (a FNIRT
coefficient file or displacement field by its NIfTI intent code; any other three-volume image as a
displacement field whose absolute or relative convention FSL guesses, printing `Automatically
determining absolute/relative warp convention` and its guess with verbose above 3); any image with
another number of volumes (a 3D image, a 4D series) prints `An error occured while reading file:
<name>` on standard error, exit 1, after the verbose lines printed so far and before the
coordinates' heading. The original prints that message and exit status for images of other than
three volumes, and refuses three-volume images with its own message until FNIRT's warp fields are
ported (§14). The others then warn `WARNING:: standard coordinates not set in standard image`
(std2imgcoord) or `WARNING:: mm coordinate space not set in standard volume` (img2stdcoord) when
the standard volume has neither sform nor qform; with verbose above 3, ` stdvox2world =` and its
millimetre matrix. Then img2imgcoord always prints `Coordinates in Destination volume (in mm)` or
`(in voxels)`; std2imgcoord with verbose prints `Coordinates in input image (in mm):` or `(in
voxels):`; img2stdcoord with verbose `Coordinates in standard image (in mm):`. Coordinates come
from the file (`Could not open matrix file <name>`, exit 255, when it cannot be opened) or from
standard input when the name is `-` or empty (verbose: a prompt line, `Please type in input image
coordinates (in voxels) :`, `(in mm) :`, std2imgcoord `Please type in standard coordinates :`;
img2imgcoord and img2stdcoord refuse a terminal with `Interactive mode has been removed. Please
pipe input such as: cat coordinate_file.txt | <program>, OR supply a coordinate file`, exit 1).
Triples are read as C++ streams read doubles (`std::istream >> double`, "C" locale); the first triple that
does not read ends the input; std2imgcoord on standard input also ends at a triple equal to the
previous one. Each output line is the three coordinates separated by two blanks.
(spec writer, 2026-11-03; questions 5 and 6 of part 2: the implementer's observations are right;
observed with the model: 5 of 5 of FSL's coordinate lists) Exactly: the values are read one after
the other across lines (a triple may span lines) with §2.2's number extraction; a failed read
(`nan`, `inf`, a value beyond the double range, which reads the largest double but fails, the
`x10` after the `0` of `0x10`) or the end of the input ends it, and the triple being read is not
used (`1 2 3 / 4 5 nan` prints one line, `0x10 2 3` none); an underflow (`1e-400`) reads 0 and does
not end it. Standard input: the heading line (img2imgcoord's `Coordinates in Destination volume
...`, the others' with verbose) and, with verbose, the prompt are printed first; then
img2imgcoord and img2stdcoord refuse a terminal (the message on standard error names the program
by its bare name, whatever the command line called it: `... | img2imgcoord, OR ...`, `... |
img2stdcoord, OR ...`), while std2imgcoord reads a terminal. std2imgcoord's test of a triple equal
to the previous one compares the three values exactly (`1 2 3` then `1 2 3.0000001` both print)
and only on standard input; it never applies to the first triple (the previous one starts as a
value no triple can equal), and a triple that ends the input so is not printed.

The mapping ((spec writer, 2026-11-03; questions 27 and 34 of part 2: right, confirmed) `V` an
image's millimetre matrix: its sform if set, else its qform, both as FSL holds them after §4.1's
reading (the qform from its quaternion by §4.1's conversion, single-precision elements; swapped
for a neurological file), else its voxel sizes as a diagonal, **x not reversed**, for every image
alike, the source, the destination and a `-std` image (such a `-std` image also gets the warning
below; part 2's first reading `F·S` was wrong); `S` its voxel-size diagonal; `N` its NIfTI-to-newimage voxel matrix: the identity, or for an
image stored neurologically `S⁻¹·F·S` with `F` the reversal of x about the field of view (`x' =
(nx − 1)·dx − x`, the field of view in single precision), evaluated as a solve; every `A⁻¹·v` is an
LU solve of `A` against `v`, every `A·v` a 4 × 4 times 4-vector product): through the matrix `M`
from source to target, `n(u) = S_t⁻¹·(M·(S_s·u))` (the fourth element of `u` kept):
- img2imgcoord: in voxels `N_d⁻¹·n(N_s·c)`, in mm `V_d·n(V_s⁻¹·c)`;
- std2imgcoord: `n` from the standard to the input through `M⁻¹` (the inverse evaluated at each
  coordinate: a singular `M` throws `inv(): matrix is singular`, signal 6) of `V_std⁻¹·c`, then
  `V_img·…` (mm) or `N_img⁻¹·…` (voxels);
- img2stdcoord: `V_std·n(V_img⁻¹·c)` (input in mm) or `V_std·n(N_img·c)` (voxels).
A matrix that is not 4 × 4 at the mapping throws `NewimageCoord2NewimageCoord: M must be a 4x4
matrix` (newimage's exception #11; signal 6, after the lines printed so far).

### 15.3 `rmsdiff matrixfile1 matrixfile2 refvol [mask]`

Fewer than 3 arguments: `Usage: rmsdiff matrixfile1 matrixfile2 refvol [mask]` and `        Outputs
rms deviation between matrices (in mm)` on standard error, exit 255. Each matrix must have 4 rows
(`Could not read matrix <name>`, exit 254). A matrix whose determinant's magnitude is below 0.1:
`WARNING:: matrix <1|2> has low determinant`, the matrix (standard error), a blank line. The
reference is read in full (a 4D image: its first volume, with FSL's warning). Without a mask: the
RMS deviation (§8.6) over 80 mm **about the reference's centre of gravity** (scaled mm), printed in
single precision; a singular second matrix: `RMS_DEVIATION ERROR:: Could not invert matrix`, exit
251. With a mask: over the mask's voxels above 0.5 (its own indices, x fastest; the coordinates
`(i·dx, j·dy, k·dz)` with the reference's voxel sizes, each product in single precision), the
distance `|(M1 − M2)·(x, y, z, 1)|` (double, the norm as `√` of the sum of squares); printed are
the largest distance (a NaN distance never replaces it) and `√(Σ d² / n)` (an empty mask: NaN,
printed `-nan`).

### 15.4 `makerot --theta=angle [options]`

FSL's general option parser (as `bet2`'s, `specs/bet.md`): `-t,--theta` (compulsory, a float
read whole: `Couldn't set_value! valstr="<word>"`), `-a,--axis` and `-c,--centre` (one word each,
split at `,`, or at `:` when the word holds one, each piece read as `atof` reads it: `x` is 0, an
empty piece 0), `--cov` (an image name), `-o,--out` (a file name), `-v,--verbose` (no effect),
`-h,--help`; long options take their value after `=` only (`--theta 30`: `--theta: Missing
non-optional argument!`); one-letter options group (`-vt 30`); a word that is not an option:
`<word>:  is an unrecognised token!`. A parse error prints the usage, a blank line and the message
to standard error, exit 1. `-h` prints the usage, exit 1 (help is checked first: no compulsory
message). Without `-t`: the block `***************************************************`, `The
following COMPULSORY options have not been set:`, each missing option's usage line, the rule again,
then the usage, exit 1. The usage: `Part of FSL (ID: 2412.6-dirty)`, the title `makerot `,
`Copyright(c) 2003, University of Oxford (Mark Jenkinson)`, a blank line, `Usage: `, `makerot
[options] --theta=angle`, then the compulsory and optional options in the order `-t`, `-a`,
`--cov`, `-c`, `-o`, `-v`, `-h` (a help text beginning `~` prints after one blank: `-a,--axis
<ax,ay,az>	unnormalised axis vector (comma separated)`).

The axis is (0, 0, 1) unless given; a zero axis (its length exactly 0): `ERROR:: Axis cannot be
zero`, exit 1. FSL then divides the axis by **the square root of its length** (FSL-76), so the
rotation is by `θ·√|a|`: 30 degrees about (0, 0, 4) give 60. The original divides by the length
(rule A: the help calls the axis "unnormalised") and names FSL-76 wherever the length is not
exactly 1; `reproduce` gives FSL's matrix. An axis or centre of **other than three values**
(FSL-77): FSL reads past the values it was given (the vector's buffer: the default's zeros, or the
values an earlier occurrence of the same option left there: `-a 1,2,3 -a 7` is (7, 2, 3)) and
ignores values beyond the third; the original refuses it by default (rule B, a message naming
FSL-77, exit 1) and reads as FSL does with `reproduce` (named). The centre is (0, 0, 0) unless
given; `--cov` replaces it by `((n − 1)·d·0.5)` along each axis of the image (size `n`, voxel size
`d`, in double), whatever `-c` says; an image that cannot be read throws newimage's exception
(signal 6; the original exits 1 after the same text). (spec writer, 2026-11-03; question 1 of
part 2: "§8.5's rotation" was a stale reference) The axis and centre values are kept in **single
precision** (each piece's `atof` value rounded to single, then used in double: an axis of `1e-30,
0, 1` is `1.0000000032e-30, 0, 1`); FSL-76's division divides each component by `√‖a‖` with `‖a‖ =
√(a·a)` (§12's sum of squares, in double). The matrix is **§3's elementary rotation** built from
the whole angle vector `w = a·θ·π/180` (all three components, in double, element by element:
`((a_i·θ)·π)/180`) about the centre: `θ' = √(w·w)` rounded to single precision; the identity
(translation 0) when `θ' < 1e-8` (so 5.7e-7 degrees about z give the identity, 5.75e-7 a
rotation); otherwise `u = w/θ'` (not normalised again: 30 degrees about z give `R₃₃ = u_z² =
0.9999999443`), `v = (−u_y, u_x, 0)`, or `(1, 0, 0)` when `√(v·v)` is not positive (an axis of `1e-30,
0, 1` uses the first), divided by `√(v·v)`, `w' = u × v` divided by its length, `B = [v, w', u]`, `C`
with the single-precision cosine and sine of `θ'`, the rotation `(B·C)·Bᵀ` and its translation `(I −
R)·c` (the difference first). With `-o` it is written as FLIRT writes matrices (§9.1; a file that cannot be opened:
`Could not open file <name> for writing`, exit 0); otherwise printed (§15's matrix layout) and
followed by a blank line. Exit 0.

**NaN signs** (a NaN or infinite angle, axis or centre; observed, part 3, every bit of FSL's
output: `validation/probes/fsl-flirt-programs/makerot_nan.py`). FSL's arithmetic follows x86-64's
SSE rules: an invalid operation (`∞ − ∞`, `0·∞`, `∞/∞`) gives the default NaN, whose sign bit is
set (printed `-nan`); an operation with one NaN operand returns that NaN (its sign kept); with two,
the first operand's. The order of the operands is therefore part of the result: in each 3 × 3
matrix-vector product of the rotation (each column of `(B·R)·Bᵀ`, and `(I − R)·c` for the
translation), the **first row** is formed as `x₀·a₀₀`, then `(x_k·a₀ₖ) + s` for `k = 1, 2` (the
vector's element first, the new product before the running sum `s`); the **other rows** as
`a_r0·x₀`, then `s + a_rk·x_k` (the matrix element first, the running sum first). Every other step
(the norms, the divisions, the cross product) passes NaNs on by the same rules; the angle's single-
precision sine and cosine of a non-finite angle are `θ − θ` (glibc's: the default NaN for an
infinite angle, the NaN itself for a NaN).

### 15.5 `midtrans [options] transform1 transform2 ... transformN`

The transform from the space the inputs map into (a template) to their "middle". FSL's general
option parser (§15.4's rules: long options take `=value`, one-letter options group): `-o,--out`
(a file name), `--template` (an image), `--separate` (a name prefix), `--debug`, `-v,--verbose`,
`-h,--help`; the first word that is not an option and every word after it are the transforms
(matrix files). Usage: `Part of FSL (ID: 2412.6-dirty)`, the title `midtrans ` and `Copyright(c)
2010, University of Oxford (Mark Jenkinson)`, a blank line, `Usage: `, then `midtrans [options]
transform1 transform2 ... transformN`, `  e.g. midtrans -o temp2mid.mat A2temp.mat B2temp.mat
C2temp.mat`, `       midtrans -o C2mid.mat A2C.mat B2C.mat ident.mat`, then the options (help texts:
`output filename for matrix`, `input filename for template image (needed for fix origin)`,
`basename for output of separate matrices (final name includes a number; e.g. img2mid0001.mat)`,
`switch on debugging output`, `switch on diagnostic messages`, `display this message`). A parse
error: the usage, a blank line, the message, exit 1; `-h`: the usage, exit 1. Fewer than two
transforms: `Must specify at least 2 transforms to find the mid-transform`, then the usage, exit 1.

Each transform is read as §15's matrix files (a missing file: its message and an empty matrix,
which has determinant 1); a matrix that is not square: `det(): given matrix must be square sized`
(FSL-78); a determinant below 1e-6 in magnitude: `Could not read matrix <name>`, exit 1. With `-v`:
`Number of matrices = <N>`. The centre `o`: the template's centre of mass in scaled millimetres
(§6.1) with `--template`, else `Assuming MNI origin as no template image specified` on standard
output and `o = (90, 110, 90)`, `(0, 0, 0)` with `--debug`; with `-v`, `Centre of template = ` and
`o` as a row. With `-v` the stages print `Initialising averages`, `Stage 1`, `A = `/`s = `,
`Stage 2`, `Subject number <n>` with `R = `/`u = `, `Stage 3`, `M = `/`w = `, `Final calculations`
(each matrix in §15's layout); `--debug` prints `P_<n> = ` and `Pxx_av = `.
(spec writer, 2026-11-03; question 9 of part 2: right, but for the non-finite determinant;
confirmed, observed) The order: every transform is read and its determinant tested before
anything is printed (`Number of matrices` comes after); `Centre of template = ` prints the centre
as a row of **four** values without a template (`90 110 90 0`, or `0 0 0 0` with `--debug`: the
fourth element 0) and of three with one; `Initialising averages`, then every `x_n` (a transform of
the wrong size fails here: `matrix multiplication: incompatible matrix dimensions: 3x3 and 4x1`),
then `Stage 1`; `--debug`'s `P_<n> = ` (`n` from 1) are printed inside stage 1's sum and `Pxx_av =
` right after it, before `A`: **`Pxx_av` is stage 1's `avg(P_n·(r·I + x_n·x_nᵀ))`**, not stage 3's
`Pxx`; `Subject number` counts from 0. An unreadable template: the image layer's lines, then the
exception's message is caught (FSL-78), exit 0. The determinant test is `|det| < 1e-6`: a
determinant of 0 (e.g. a `nan` or `inf` word, which §2.2's reader turns into 0 and repeats along its
line) is refused (`Could not read matrix <name>`, exit 1), but a determinant that is **not finite
is not below the threshold** and the transform is used (observed: a matrix of `1e200` scales, whose
determinant overflows, gives FSL's result of NaN rows and exit 0; the implementer's "a non-finite
determinant counts as unreadable" was the reader's 0); the original refuses such a transform
(rule B, its SVD's failure as below).

The computation, for `N` transforms `T_n = [P_n t_n; 0 1]`, with `x_n` the first three components
of `T_n⁻¹·(o, 1)` (an LU solve), `r = (80·80)/5` (single precision) and every average a sum in
order divided by `N` as a single-precision number:
1. `M₁ = avg(P_n·(r·I + x_n·x_nᵀ)) + avg(t_n·x_nᵀ) − avg(P_n·x_n)·avg(x_n)ᵀ − avg(t_n)·avg(x_n)ᵀ`;
   its SVD `U·D·Vᵀ` (§8.3's driver) gives the rotation `A = V·Uᵀ` and `s = avg(x_n) −
   A·(avg(P_n·x_n) + avg(t_n))`.
2. For each `n`: `P'_n = A·P_n`, `t'_n = A·t_n + s`, `R_n = V·Uᵀ` from the SVD of `P'_nᵀ`, and
   `u_n = (P'_n − R_n)·x_n + t'_n`.
3. With the averages over `n` of `x`, `u`, `t'`, `t'·t'ᵀ`, `u·t'ᵀ`, `P'·x`, `R·x`, `(P'·x)·t'ᵀ`,
   `(R·x)·t'ᵀ`, `(u·xᵀ)·P'ᵀ`, `P'·P'ᵀ`, `R·P'ᵀ`, and the sums `Σ((P'x)·xᵀ)·P'ᵀ`, `Σ((Rx)·xᵀ)·P'ᵀ`
   divided by `N` (in double): `Pxx = r·avg(P'P'ᵀ) + Σ(...)/N`, `Rxx = r·avg(RP'ᵀ) + Σ(...)/N`;
   `AAᵀ = Pxx − avg(P'x)avg(P'x)ᵀ + avg((P'x)t'ᵀ) + avg((P'x)t'ᵀ)ᵀ − avg(t')avg(P'x)ᵀ −
   avg(P'x)avg(t')ᵀ + avg(t't'ᵀ) − avg(t')avg(t')ᵀ` and `BAᵀ = −(Rxx − avg(Rx)avg(P'x)ᵀ +
   avg((Rx)t'ᵀ) − avg(Rx)avg(t')ᵀ − avg((ux)P'ᵀ) + avg(u)avg(P'x)ᵀ − avg(ut'ᵀ) + avg(u)avg(t')ᵀ)`,
   summed left to right; `M = −(BAᵀ·inv(AAᵀ))` (the inverse by LU, then the product) and
   `w = −(M·avg(P'x)) − M·avg(t') + avg(Rx) + avg(u)`.
The result is `[M·A, w + M·s; 0 0 0 1]`. Products of a matrix with its own transpose are formed
as symmetric rank-k updates (each element `Σ a_ik·a_jk` in order, both triangles alike). With
`-o` it is written (§9.1's matrix file: a file that cannot be opened prints `Could not open file
<name> for writing`); printed (§15's layout, then a blank line) with `-v` or without `-o`. With
`--separate p`, each `result·T_n` is written to `p0001.mat`, `p0002.mat`, ... Exit 0. A singular
`AAᵀ` (`inv(): matrix is singular`) or a singular input (`matrix multiplication: problem with matrix
inverse; suggest to use solve() instead`) prints the message (FSL-78); a non-finite matrix makes the
SVD fail: refused by the original with a message (rule B).

### 15.6 `pointflirt -i <file> -r <file> [options]`

The affine matrix that maps the input points onto the reference points in the least-squares
sense. FSL's general option parser: `-i` and `-r` (compulsory, text files of coordinates),
`-o,--out` (a matrix file), `--vox`, `--invol`, `--refvol` (images), `-v,--verbose`, `-h,--help`
(the usage: the title `pointflirt `, `Copyright(c) 2001, University of Oxford (Mark Jenkinson)`,
the examples `pointflirt -i <invol coords>  -r <refvol coords> -o <output matrix>` and `pointflirt
-i <invol coords>  -r <refvol coords> -o <output matrix> --vox --invol=<input vol> --refvol=<ref
vol>`; parse errors, `-h` and missing compulsory options as §15.4). The files are read as matrix
files (§15); a matrix with more rows than columns is transposed (both files are then transposed),
so points are columns: a file of exactly three points (3 × 3) is taken as three points **per
column** (rule C, §11). Different numbers of points: `ERROR: Different number of coordinates in
the two files`, exit 255. With `--vox`, both `--invol` and `--refvol` are needed (`ERROR: need to
specify --invol and --refvol to use --vox`, exit 2); their headers' voxel sizes multiply each
coordinate (x, y, z). With `-v`: `Input volume coordinates are (in mm)`, the matrix, a blank line,
`Reference volume coordinates are (in mm)`, the matrix, a blank line. Coordinates other than three
per point stop the run (`copy into submatrix: incompatible matrix dimensions: 3x1 and <k>x1`,
signal 6; the original exits 1 after the text).

With `X` (3 × n) and `Y` the points, `S = X·Xᵀ` (a symmetric rank-k update), `x̄`, `ȳ` the means
of the rows (each value divided by `n`, then summed in order), `Q = X·Yᵀ`: the 12 × 12 system `B` has `S` in its
three diagonal 3 × 3 blocks, the column block `W·n` at rows 1-9 and columns 10-12 (`W` 9 × 3 with
`x̄` in rows `3k+1..3k+3` of column `k`), `Wᵀ` at rows 10-12 and columns 1-9, and the identity at
rows and columns 10-12; the right-hand side `q = (Q(:,1), Q(:,2), Q(:,3), ȳ)`. Its SVD
`B = U·diag(d)·Vᵀ` (§8.3's driver): each `d_k > 1e-8` replaced by `1/d_k`, the others by 0; any
zero printed as `WARNING: nullspace of dimension <k>`, `  ... lacks sufficient independent
coordinates`, `Finding non-unique solution` (standard output); `p = V·(D·(Uᵀ·q))`. The matrix rows
are `(p1 p2 p3 p10)`, `(p4 p5 p6 p11)`, `(p7 p8 p9 p12)`, `(0 0 0 1)`; written with `-o`, else
printed (§15's layout, then a blank line). Exit 0. A non-finite coordinate makes the SVD fail
(`Mat::operator(): index out of bounds`, signal 6; the original exits 1).
(spec writer, 2026-11-03; question 10 of part 2) **Right:** the transposition is decided by the
**input** file alone (when the input's matrix has more rows than columns both are transposed,
whatever the reference's shape); a missing file reads as an empty matrix after `Could not open
matrix file <name>` (§2.2), so with the other file's points it is the count error (exit 255).
**Wrong reading:** a `nan` (or `inf`) word in a coordinate file is not a non-finite coordinate:
§2.2's reader reads it as 0 and repeats that 0 for the rest of its line, so FSL's result is the
exact fit of the points as read (observed: `1 2 nan` gives the same matrix as `1 2 0`, bit for bit;
the "arbitrary matrix" of the implementer's probe is that fit). A non-finite coordinate arises only
from an overflow (a value of the largest double, `1e400` read so, times a voxel size above 1 with
`--vox`, or products in `X·Xᵀ` that overflow), and then the SVD fails as stated. **Both files
empty or missing** (no points at all): FSL prints its `Could not open matrix file` lines and then
crashes (observed: signal 11, a segmentation fault). FSL-204 (rule B): the original prints the
same lines and refuses (`pointflirt: no points in the coordinate files (FSL-204)`, exit 1), in both
modes (a crash is never reproduced).

### 15.7 `applyxfm4D <input> <ref> <output> <transform file or directory> [options]`

Every volume of the input resampled onto the reference's grid. Fewer than four arguments: the usage
(`Usage: applyxfm4D <input volume> <ref volume> <output volume> <transformation matrix file/dir>`, a
blank line, `\t--interp, -interp <nearestneighbour (or nn), trilinear, spline, sinc (default)>`,
`\t--singlematrix, -singlematrix (flag option, do not provide an argument)`, `\t--fourdigit,
-fourdigit (flag option, do not provide an argument)`, `\t--userprefix, -userprefix <prefix>`, two
blank lines) on standard error, exit 255. The words after the fourth, in order: `-singlematrix`
(one matrix file for every volume), `-fourdigit` (the matrices `MAT_nnnn`), `-userprefix p` (the
matrices `p` followed by the four digits), `-interp m` (`nearestneighbour` or `nn`, `trilinear`,
`sinc`, `spline`; another word: `interpolation method: <m> is not a valid choice. Please choose
from nearestneighbour, trilinear, sinc, or spline.`, exit 1), `-3D`/`--3D`/`-3d`/`--3d` (one 3D
volume), `-v`/`-verbose`/`--verbose`; every option has its `--` form; other words are ignored; an
option needing a value as the last word stops the run (`basic_string: construction from null is
not valid`, signal 6; the original exits 1). Without `-singlematrix` the matrix of volume `m` is
`<dir>/MAT_0` followed by the four digits of `m` (each `'0' + digit`). The type: the input's,
grouped as FSL's programs group types (char, short, int, float, double; int8 as char): the values
are interpolated in single precision from the type's values, each converted to single precision
where it is read, except as below; the background value is the type's; each result is converted
to the type (FSL-09: toward zero, int8 written as uint8; rounded and clamped by default).

**4D** (the default): the input read whole, the reference as one volume; `-v` prints `using
interpolation method (enum, string): <0|1|2|4>, <m>`; with more than 10000 volumes `WARNING:: More
than 10000 volumes - only doing first 10000` (volumes up to 10000 done); for each volume, its
matrix file's name printed (standard output) unless `-singlematrix`, then the volume resampled as
§9.2 onto a copy of the reference: its background value (§10a, FSL-75: also named on every
overflow, the whole border by default; NaN voxels in the border ordered as §10a, FSL-22) as the
padding, the extraslice rule, padding size 0, the
sinc kernel blackman with full width 7. The output: the volumes in order, the input's TR, display
range 0, 0. (spec writer, 2026-11-03; question 11 of part 2: the implementer's observations are
right; confirmed) "Resampled as §9.2" means §9.2's interpolation, padding and edge rules **without
its blur**: applyxfm4D never blurs the input before resampling (neither in 4D nor with `-3D`).
The output is a copy of the reference as FLIRT holds it, written back: its sform and qform are the
reference's as stored (a negative zero stays) unless the reference is stored neurologically, when
§4.1's swap there and back computes them (and its products make such zeros positive); an unset
form is completed as §9.3 says. The input's type is taken from its header before anything is read,
so an input that cannot be found prints only the image layer's `Image Exception : #63 :: No image
files match: <stem>` before the abort (4D and `-3D` alike), while a reference that cannot be read
also prints the volume's `#22 :: Failed to read volume <name>` and `Error : ...` lines. Each
volume's matrix is **inverted first**: a matrix that is not square aborts with `inv(): given
matrix must be square sized`, a square one of another size with `matrix multiplication:
incompatible matrix dimensions: RxR and 4x4`. `-v` prints the method's number and the word as
given (`0, nn`). **-3D**: the input and the reference read as volumes; the input padded with its
background value; sinc with the rectangular window of full width 9 (FSL-80: FSL uses blackman of
width 7, `reproduce`); the output on the reference's grid with the input's TR.

**Spline**: cubic B-spline coefficients computed by recursive filtering along x, then y, then z
(as `specs/mcflirt.md`'s spline, the constant rule at the edges for extraslice); (spec writer,
2026-11-03; question 22 of part 2) exactly §9.3's spline (its prefilter with the truncated causal
start and the closed-form anti-causal start, every coefficient times 6, the start index `⌈p⌉ − 2`,
the four cubic weights per axis, the double sum `Σ (c·w_x)·(w_z·w_y)` z outer, rounded to single
precision), with the extraslice rule's coefficients (outside the grid the edge coefficient is
repeated); **for float images** each pass's coefficients stored in single precision; **for double
images** the values are read in double (not through single precision), each pass's coefficients
kept in double, and the interpolated value is still rounded to single precision (the output holds
single-precision values in its double voxels). **(Observed** with the model: FSL's value at every
interpolated voxel of five trial findings, three float images and two double ones, 191, 1,368,
827, 9,396 and 1,533 voxels; with single-precision coefficients for the double images 4,400 of
the 9,396 and 1,043 of the 1,533.**)** For
**integer** images (FSL-79, `reproduce`) each pass's results stored as `(T)(c + 0.5)` (the type's
conversion toward zero) and each interpolated value converted to the type before the output's
conversion; by default as float images. **Double** images: the sinc kernel's sum adds each product
`value·kernel` (the value in double, the kernel factor in single precision) in double precision to
the single-precision running sum, rounding it back to single precision at each step; the voxels
the padding mask sets (pre-images outside the input) hold the background value **in double
precision**, while every interpolated voxel (extrapolated ones included) passes through single
precision. (spec writer, 2026-11-03; question 30 of part 2: right, confirmed) **The char group is
signed** (FSL's x86-64 build: the group of uint8 and int8 images is C's plain `char`, signed):
FSL reads a uint8 value of 128 to 255 as `v − 256` everywhere applyxfm4D uses the values (the
interpolation, the background value's border percentile, nearest neighbour's copy) and writes
the result back as a uint8 byte (the signed char's bits: nearest neighbour gives the stored bytes
back, but the padding voxels get the background value of the signed values). FSL-111: by default
the original reads uint8 as stored (0 to 255) and names FSL-111 where a written value changes;
`reproduce` reads it as FSL does. `flirt -applyxfm` reads uint8 as stored (not affected). **FSL-79's
conversions** (`reproduce`) are x86-64's: a float converted to the type through a 32-bit integer
(truncation toward zero; a value beyond the 32-bit range gives −2³¹), then its low 8 or 16 bits
for char and short (wrapped: a char coefficient of 160 reads −96, int16 values near 32767 wrap),
not kept in the type's range. Matrix files that cannot be read: their message and an empty matrix, which stops the
run (`matrix multiplication: incompatible matrix dimensions: 0x0 and 4x4`, signal 6; the original
exits 1 after the text); a missing input: newimage's exception (signal 6). Exit 0.

### 15.8 The scripts: `pairreg`, `extracttxt`, `aff2rigid`

`pairreg brain1 brain2 skull1 skull2 outputmatrix [extra flirt args]` (FSL's shell script, run with
`LC_ALL=C`): fewer than five arguments print `Usage: pairreg brain1 brain2 skull1 skull2
outputmatrix [extra flirt args]`, a blank line and `  NB: brain1 and skull1 are used as -ref
arguments internally` (standard output), exit 1. Then, the extra arguments split at blanks and
appended to each FLIRT run: `flirt -in brain2 -ref brain1 -schedule pairreg1.sch -omat
<out>.1.<pid>`; `flirt -in skull2 -ref skull1 -init <out>.1.<pid> -schedule pairreg2.sch -omat
<out>.2.<pid>`; `convert_xfm -fixscaleskew <out>.2.<pid> <out>.1.<pid> -omat <out>.3.<pid>` (the
second matrix with the first's scales and skews, §10); `flirt -in brain2 -ref brain1 -init
<out>.3.<pid> -schedule pairreg3.sch -omat <out>` (FSL's three shipped schedules, in
`$FSLDIR/etc/flirtsch`); the three temporary matrices removed; exit 0 whatever the runs did (each
run's messages as its own). A glob character in an argument is refused by the original (the shell
would expand it).

(spec writer, 2026-11-03; question 14 of part 2) **The three schedules**, as behaviour (§7's
language; the original may carry them itself and need not read `$FSLDIR`):
- `pairreg1.sch` is **exactly the 3D default schedule's steps 1 to 3** (§7.4: the 8 mm search, the
  4 mm stage, the 2 mm stage, every command and number as there, ending with the 2 mm stage's
  `sort U`): no 1 mm step and no final copy into `UF`, so the result is the first row of `U` after
  the 2 mm stage.
- `pairreg2.sch` is the 3D default's **step 3 alone, started from the identity**: scale 2,
  smoothing 2, `U`, `UC`, `UD`, `UE` cleared; the identity appended to `UC` (no costs measured);
  `UC`'s first row optimised at dof 7 (relative, all perturbations 0, 4 iterations) → copied to
  `UD`; bound guess 1; if `MAXDOF > 7` `U` cleared and `UD`'s first row optimised at dof 9 (1
  iteration); copied to `UE`; if `MAXDOF > 9` `U` cleared and `UE`'s first row optimised at dof 12
  (2 iterations); `U` sorted.
- `pairreg3.sch`: scale 2, smoothing 2, the **parameter subset of the six rigid parameters** (six
  unit columns on parameters 1 to 6: `paramsubset 6` and the 72 values); `U`, `UC`, `UD`, `UE`, `UF`
  cleared; the identity appended to `UC`; `UC`'s first row optimised at dof 12 (relative, all
  perturbations 0, 4 iterations) → copied to `UD`; bound guess 1; `UD`'s first row optimised (dof
  12, 2 iterations) → copied to `UE`; `UE`'s first row optimised (dof 12, 1 iteration); `U` sorted
  and copied to `UF`; then scale 1, smoothing 1, bound guess 1, `U` cleared, `UG` cleared, `UF`'s
  first row copied to `UG` and the identity appended to it, `UG`'s rows 1 and 2 optimised (dof 12,
  1 iteration), `U` sorted. Every optimisation of this schedule takes the subset form (§8.3; the
  subset is never switched off), so `-dof` does not limit it. (The relative perturbations are all
  0 in the three schedules: each `optimise` starts from its row's matrix.) Each file ends with a
  newline, `pairreg3.sch` with an empty line after it (an empty command, §7.1). The files also hold
  comment lines (`pairreg1.sch` the default schedule's own, line for line; `pairreg2.sch` and
  `pairreg3.sch` one before each scale and before each identity row) and the spacing of FSL's
  default schedule (several blanks between the numbers; a trailing blank after the subset's
  values), which matter only to `-v`'s ` >> <line>` echo: the exact lines are those FSL's `flirt`
  prints so when `pairreg` is given `-v` among its extra arguments (one black-box run), which the
  original may carry as its texts.

(spec writer, 2026-11-03; questions 12 and 13 of part 2: the implementer's observations are right;
confirmed) **extracttxt**'s relative start: the script tests the start as a number first; a
non-negative one (`2`, `+2`, `-0`, `+0`) is added as `num k +` (so a signed word prints dc's `stack
empty` once and counts as its digits), a negative one is subtracted as `0 0 k − num +` (dc's
leading `−` then subtracts the two zeros, so **no message**, and `num1 = num + k`: `end$ t.txt 4
-3` prints lines 10 to 13 when `end$` first matches line 13). **aff2rigid** prints its usage only
without arguments: with one argument it reads the matrix and stops as the full call does (FSL-81's
`NameError` and traceback, exit 1); a missing, unreadable, non-square or singular matrix stops it
before that with NumPy's own traceback (`FileNotFoundError`, `ValueError`, `LinAlgError`), exit 1.
The original prints its own one-line message, exit 1, in each of these cases (the tracebacks are
not reproduced); with one argument it has no output name and refuses alike.

`extracttxt search_word file [num_trailing_lines [relative_start]]` (a `/bin/sh` script run with
`LC_ALL=C` on GNU grep, dc and sed): one argument or none: `Usage: extracttxt search_word file
[num_trailing_lines [relative_start]]` on standard output and dash's `extracttxt: 68: exit: Illegal
number: -1` on standard error, exit 2. `num` is the line number of the first line matching the
basic regular expression `search_word` (none: nothing printed, exit 0; a missing file: `grep:
<file>: No such file or directory`, exit 0). With a relative start `k`: `num1 = num + k` (dc's
arithmetic on the words as given); with a count `c`: `num2 = num1 + c − 1` and `num1 = num2` when
`num2 < num1`; the lines `num1` to `num2` (to the end without a count) printed by sed. dc reads a
`+` or `-` sign as a command: with fewer than two numbers on its stack it prints `dc: stack empty`
on standard error and does nothing, so a signed argument (`+2`, `-0`, a negative count) and a
negative `num1` read back (`num2`'s computation) each print it and count as their digits. A range
starting with `-` (a negative `num1`) is read by sed as options: `sed: invalid option -- '<its first
digit>'` and GNU sed 4.8's usage on standard error, exit 1; a range starting at 0: `sed: -e
expression #1, char <length of the range>: invalid usage of line address 0`, exit 1. A word or file
with blanks, a word starting with `-`, an empty word, a file with a NUL byte, a non-integer count or
start: refused by the original (the shell passes them unquoted; grep would read them otherwise).

`aff2rigid <input2standard mat> <output mat>` (FSL's Python script, on its NumPy 2.4.6): without
arguments, `Usage: aff2rigid <input2standard mat> <output mat>`, a line holding one blank, `
First argument is the FLIRT transform (12 DOF) from the input image to standard`, `       Second
argument is the output matrix which will go from the input image to standard space (6 DOF)` and
`          aligning the AC, the AC-PC line and the mid-sagittal plane (in order of decreasing
accuracy)` (standard output), exit 1. FSL 6.0.7.23's script then stops with `NameError: name 'mat'
is not defined` (FSL-81: NumPy 2 has no `mat`; its traceback `Traceback (most recent call last):`,
`  File "aff2rigid", line 105, in <module>`, `    v41=mat(zeros((4,1)))`, `        ^^^`, exit 1).
The original computes the matrix the script defines (rule A): with `A` the input (4 × 4, an
input-to-standard matrix) and the standard-space points `x1 = (91, 129, 67)`, `x2 = (91, 100,
70)`, `x3 = (91, 129, 117)` (homogeneous, last component 1): `v2 = (x2 − x1)/‖x2 − x1‖`, `v3 = x3 −
x1 − (v3ᵀv2)·v2` normalised, `v4 = v2 × v3` (as 4-vectors with last component 0); `w2 = A⁻¹·v2`
normalised, `w3 = A⁻¹·v3` made orthogonal to `w2` the same way and normalised, `w4 = w2 × w3`; `R1`
the identity with columns 1-3 replaced by `w2`, `w3`, `w4` (4 components each), `R2` the identity
with rows 1-3 replaced by `v2ᵀ`, `v3ᵀ`, `v4ᵀ`; `R = R2ᵀ·R1ᵀ`, its translation `x1 − R·(A⁻¹·x1)`
(rows 1-3 of column 4). The numbers as NumPy forms them on OpenBLAS's Haswell kernels: `A⁻¹` by LU
(`dgesv` on the identity), norms as the square root of a dot product, products of a matrix and a
vector or of two matrices by the library's kernels (§8.3), cross products in the textbook order.
The output is written with each number in `%14.10f`, four per row, separated by a blank.
