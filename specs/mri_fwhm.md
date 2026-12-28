# `mri_fwhm` (FreeSurfer 8.2.0): behaviour spec

Status: complete (the whole program: every option, message, output and exit status, the defects with their switches,
the validation plan). Written by the replica's author (track G, relay 8) as the spec writer: behaviour, maths,
conventions and messages, for the clean room, which works from this file, the library modules' specs
(`specs/freesurfer-volume.md`: reading, `MRISeqchangeType`, `MRIsquare`, `MRIerode`, `MRIrandn`; `specs/freesurfer-filter.md`:
`MRIgaussianSmoothNI`, `MRImaskedGaussianSmooth`, `fMRIcovariance`, `MRIframeMean`, `MRIsoapBubble`; `specs/freesurfer-core.md`:
`GaussianMatrix`, `PDFgaussian`) and black-box runs of the official program (never with `--gdiag`: a diagnostic setting).

The program estimates how smooth a series of volumes is, from the correlation of each voxel's time course with its
neighbours', as the full width at half maximum (FWHM) of the Gaussian that would give white noise that correlation;
and smooths a volume by a width, or to one. All sums are in `double`, all volumes `float`, unless said otherwise.

## 1. The command line

`mri_fwhm [options]`; option names in any case (`--sum2` only as written). `--version` alone: `mri_fwhm freesurfer 8.2.0`, status 0
(`handleVersionOption`); among other options: told, and the rest goes on. No argument: the usage, status 1; `--help`: usage and help,
status 1. An unknown option: `ERROR: Option <o> unknown` on standard error (and `       Did you really mean -<o> ?` after a single
dash), status 255. An option without its values: `ERROR: <o> flag needs <n> argument` (`arguments` for more than one), status 255. A number that does not
read leaves the setting as it was.

| Option | Meaning |
|---|---|
| `--i <vol>` | the input |
| `--o <vol>` | the input smoothed and saved (§3) |
| `--smooth-only`, `--so` | smooth, save, end (§3.1) |
| `--save-detrended`, `--save-unmasked` | the saved volume without its trend; smoothed without the mask |
| `--mask <vol>`, `--mask-thresh <t>` | the mask: voxels above `t` (0.5) |
| `--auto-mask <f>` | the mask: the mean image above `f` (0.1) times the global mean |
| `--mask-inv`, `--nerode <n>`, `--out-mask <vol>` | the mask turned round, eroded `n` times, saved |
| `--X <mat>`, `--detrend <0..2>` | the regressors taken out: a MATLAB 4 matrix, or powers of time (the mean at least) |
| `--sqr` | the input squared first |
| `--fwhm <mm>`, `--gstd <mm>` | smooth by a width, or a standard deviation (`FWHM = std sqrt(log 256)`) |
| `--fwhmc`, `--fwhmr`, `--fwhms <mm>` | the same along one axis |
| `--fwhmf <t>`, `--tr <ms>` | smooth the frames (`t` in the units of the repetition time); set that time (told and set whatever the number is, 0 where it does not read) |
| `--g2 <w> <mm>`, `--g2c`, `--g2r`, `--g2s` | every Gaussian of the volume smoothing becomes `w G(std) + (1 - w) G(mm)`, on all axes or one; `w` above 1: `ERROR: g2 w1 = <w> > 1`, status 1 |
| `--median <n>` | a median filter `n` voxels wide |
| `--mb-rad <mm> <s>`, `--mb-tan <mm> <s>` | the motion blurs (§3.3) |
| `--to-fwhm <mm>`, `--to-gstd`, `--to-fwhm-tol <mm>` (0.5), `--to-fwhm-nmax <n>` (20), `--to-fwhm-file <f>` | smooth to a width (§3.4) |
| `--inorm` | subtract the mean and divide by the deviation of the voxels in the mask (only with `--so` and a smoothing: FS-2079) |
| `--sum <f>`, `--dat <f>`, `--fwhmdat <f>`, `--fwhmvolmn <f>` | the report; the width; the three axes' widths; the means of the widths' map |
| `--ar1 <vol>`, `--ar1red <vol>`, `--fwhmvol <vol>`, `--arN <n> <vol>`, `--ar2` | the correlations (6 frames), their axes' means (3), the widths (3), the correlations at 0 to `n` voxels, two voxels apart (printed) |
| `--synth`, `--nosynth`, `--synth-frames <n>`, `--seed <n>` | noise on the input's grid instead of the input (`--seed` alone makes noise too) |
| `--sum2 <f>` | the sum of squares of all voxels, end |
| `--nframesmin <n>` (10), `--ispm`, `--in_nspmzeropad <n>` | the fewest frames; the input in SPM's Analyze files (each of the last two asks for them; with `--synth` they are read whole: `  analyzeRead() roi_scale   1.000000000`) |
| `--soap <in> <mask> <n> <out>` | `MRIsoapBubble` of `in` from the mask's voxels, `n` rounds (0.01), written at once, status 0 (FS-2230) |
| `--threads`, `--nthreads <n>` | threads (0 or below: as without it) |
| `--debug`, `--checkopts`, `--nocheckopts` | show each option and the report of §5; only check the options, status 0 |

Checked after the options, each `ERROR: <text>` on standard output and status 1: `need to specify --in or --synth`; `cannot use --X
and --detrend`; `cannot use --mask and --auto-mask`; `cannot use --outmask without --mask or --auto-mask`; at once: `reading <mat>`,
`cannot have detrending order > 2`.

## 2. The input and the mask

The input is read (none: the reader's message, status 1; `--synth` without `--i`: `mri_read(): null fname!`, status 1). `Setting TR to <g> ms`.
Fewer frames than `--nframesmin`, without `--so` or `--sum2`: `ERROR: nframes = <n>, need at least <m>`, status 1. Made `float`. With
`--synth`: `Synthesizing <n> frames, Seed = <s>` (without `--seed` the clock's: FS-29) and standard normal numbers in the order frames, slices, rows, columns (columns
innermost) of `drand48`'s generator (FS-2074). `voxelvolume <g> mm3`. `Computing square of input`.

The mask, 0 or 1 in every frame (the first is used; 0.5 or more is in; **FS-2490**: of a mask of several frames the voxels of ALL are counted, in the search region, the resels and `nsearch2`): read (`Loading mask <f>`; another extent: `ERROR: dimension mismatch between
mask and input`), or `Computing mask, relative threshold = <g>, gmean = <g>, absthresh = <g>`: the frames' mean above
`f gmean`, `gmean` the mean of all values (one `double` sum, columns outermost, then rows, slices, frames; `--sum2`'s and `--inorm`'s sums in the same order). `Inverting mask`; none left: `ERROR: no voxels found in mask`, status 1; `Eroding mask <n> times`, `<n> voxels in mask
after eroding` (none: `ERROR: no voxels found in mask after eroding`). `Search region is <n> voxels = <f> mm3`.
The erosion repeats the faces' voxels outside; a byte mask keeps voxels in its first frame alone after it, a `float` one in every frame. `--out-mask` is written in the mask file's own type and frames; the automatic mask is a `float` volume of one frame.

## 3. Smoothing

The Gaussian mixture's second width is a `float` as it is read; a width becomes a deviation in voxels as `(float)(width / sqrt(log 256)) / size` in `float`. In a mask the mask itself is smoothed too, and the result divided by it; **FS-2492**: the mask is smoothed with the voxel size **of its own file**, so a mask saved with another voxel size spoils every value.

Before all else `--fwhmf`: each voxel's frames in the mask times the matrix of Gaussian weights of deviation `std / tr` frames, each row
summing to 1 (`GaussianMatrix`, kind 2), in `float`; prints `tstd = <g>, tr=<g>, nstd <g>, normtype 2`.

### 3.1 `--smooth-only`, and the median

With a volume smoothing asked for (`--fwhm`, an axis, a motion blur) and no `--median`: `Smoothing input by fwhm=<f>, gstd=<f>` (in the mask, unless
`--save-unmasked`); then the axes, `Smoothing input by fwhm=(<f>,<f>,<f>) gstd=(<f>,<f>,<f>)` (never masked); the blurs; `--inorm` (`gmean = <f>, gstddev =
<f>`: `sqrt(sum2 / n - mean^2)`, `n` the count of values; outside the mask 0). `--median <n>` instead: `Running median filter <n>`, `wsize <n> wcubed <n^3>  whalf <n/2>` (one slice: `performing 2D median
filter...` and an `n x n` window): the middle one (`n^3 / 2`) of the sorted values around each voxel (gathered slices outermost, columns innermost, sorted by the C library's `qsort`: zeros of both signs and values that are no numbers keep its order), the faces' voxels repeated outside (FS-2076,
FS-2231); of a single slice the middle one of `n^2`, without the `wsize` line. `--median 0` (a word that is no number too) runs: `Running median filter 0`, `wsize 0 wcubed 0  whalf 0`, the volume as it was; below 0: a crash; an even width: the first `n^3` values in that order (2: exactly; 4: the heap's check aborts, 134). Then `Saving to <f>`, the volume, `SmoothOnly requested, so exiting now`, status 0 (FS-2077, FS-2078). Without a smoothing
`--smooth-only` changes nothing but §2's count of frames (FS-2079). A median without `--so` goes on with the filtered volume.

### 3.2 Before the measurement

`--sum2`: the file with the first number, then `sum2all: %20.10f`, `vrf: %20.10f` (its inverse), status 0. Then, on the volume to be measured: the regressors out
(`Polynomial detrending, order = <n>`: columns 1, `(t - n/2) / (n/2)` (`n / 2` in floating point), its square; `X'X` and `inv(X'X) X'` accumulated in `double`, the weights and the fit in `float`, frames and regressors in order, the residual in `float`; `Detrending`; rows that are not the frames: `ERROR: dimension
mismatch between X and input`; no inverse: `ERROR: could not compute psuedo inverse of X`; status 1), the volume in the mask by `--fwhm`, the axes, the blurs (`Applying
radial motion blur`), `--to-fwhm`.

`--o`: `Saving to <f>`, then a copy of the input taken before that, with the same smoothings (the blurs' line once more after it), **`--to-fwhm`'s, with the width found, before the blurs** (in the measured volume after them; a width of 0 so found still sets the voxels outside the mask to 0); its trend out first
with `--save-detrended`; without the mask with `--save-unmasked`, `--to-fwhm`'s smoothing too.

### 3.3 The motion blurs

In each slice, a Gaussian along the line through the voxel and the centre (column `w / 2`, row `h / 2`, whole numbers) for `--mb-rad`, or along the
circle around the centre for `--mb-tan`; its width `(float)(mm + d s / 100)` at `d` mm (`double`) from the centre. **FS-2379**: the voxel's angle is `atan2(row - h/2, column - w/2)` in VOXELS, while a sample `r` mm out lies at column `w/2 + r cos(angle) / xsize`, row `h/2 + r sin(angle) / ysize` (rounded): where a slice's voxels are not square the samples miss the voxel itself; and `--mb-tan`'s samples begin at `angle - (count / 2.0) step / d`, half a sample too early for their weights. Samples half a voxel (`xsize / 2`) apart, `2 ceil(4 std / step) + 1` of
them; the weights sum to 1; each sample the nearest voxel, those outside the volume left out (the sum is not made up for them); a width of 0 leaves
the voxel, below 0 gives 0 (**FS-2491**). The distance, angle, width, first distance and count of samples pass through `float`, and the sum is kept in
`float` between samples (the new product first); the first sample at `(float)(d - n step)`, a weight by `r - (float)d` for both blurs. FS-2075: without `--so` the centre is voxel (0, 0) and the step 0: each voxel takes the value at `d cos(angle) / xsize`, `d sin(angle) / ysize`: itself where the voxels are square, another where not; `--mb-tan` loses the first voxel of each slice, but with a width of 0.

### 3.4 `--to-fwhm`

`Attempting to smooth to <g> +/- <g> mm fwhm (nitersmax=<n>)`. The measured width (§4) of the volume, `own`: above the target: four lines, `ERROR:
MRImaskedGaussianSmoothTo(): the inherent smoothness` ..., status 1. `Unsmoothed actual fwhm is <g>`; within the tolerance: done. Else trials,
`Trying smoothing by fwhm <g>  results in actual fwhm of <g>` (the correlation's line of §4 in between): `b = sqrt(target^2 - own^2)`, then `c = 2 b`;
a trial within the tolerance ends the search; `c` below the target: `ERROR: did not step far enough out`, status 1. `Beginning golden section search.`,
`Expecting roughly <n> iterations will be needed.` (`ceil(log(tol / c) / log(R))`, `R = 1 - C`, `C = (3 - sqrt 5) / 2`). While the nearest of the three points
(a, b, c) is farther than the tolerance: more than `nmax` rounds: `ERROR: searched timed out at niters=<n>`, status 1; `n=<n> by=(..) to=(..) err=<g>`; a trial
at `a + R (b - a)` when `b - a > c - b`, else at `b + C (c - b)`; nearer to the target than b it becomes b (and b the end on the other side), else the end on its own
side. `niters=<n>  by=<f>  to=<f> targ=<f>  err=<g>`; `Smoothed by <g> to <g> in <n> iterations`; the file: six lines, written as soon as the search ends. (The nearest of the three: the first where it is strictly nearer than both others, else the second where strictly nearer than the third, else the third: so with widths that are no numbers the third.)

In the trials a voxel whose sum of squares is below 1e-6 keeps the correlations of the trial before.

## 4. The smoothness

`Computing spatial ARN <n> in volume.` and the volume (`--arN`): frame 0 is 1, frame `l` the mean over the up to six voxels `l` away on an axis (not on the
volume's faces, in the mask, with a sum of squares of 1e-6 or more; the voxel itself must be so too) of the correlations (each in `double`, the mean a `float`). A sum of squares is `s = s + v v` in `float`, the products `double` (the neighbour's value first), each correlation a `float`.

`Computing spatial AR1 in volume.`: for every voxel not on a face, with a sum of squares over the frames (in `float`) of 1e-6 or more and all 27
voxels around it in the mask: for the voxel before and after it on x, y, z (frames 0 to 5) `sum(v0 v) / sqrt(S0 S)`, 0 when the neighbour's `S` is not
above 1e-6. `fMRIspatialAR1(): hit <n> voxels` (none: `WARNING: no voxels in AR1 computation`). The means over the voxels in the mask whose
first frame is not 0: each axis's two frames together: `ar1mn = (<f>,<f>,<f>)`. The width of a mean `a` between voxels `s` mm apart: `s / sqrt(-4 log a) sqrt(log
256)`, 0 for `a <= 0`: `colfwhm`, `rowfwhm`, `slicefwhm`; `outfwhm` their root mean square; `reselvolume` their product, `nresels` (the search region's
volume over it), `nvoxperresel`. No voxel: `-nan`.

`--ar1red`: the two frames of an axis averaged (0 where §4's means skip the voxel). `--fwhmvol`: their widths (in the mask); `vcolfwhm`, `vrowfwhm`, `vslicefwhm`: the means
where the first is not 0. `--ar2`: `Computing spatial AR2 in volume.`, `ar2mn = (..)`: the same two voxels apart (the 27 voxels two apart in the mask, two or more
from the faces), with the variances (`fMRIcovariance`; `float`s compared with 1e-6 as they are, then times the frames less one in `double`) in place of the sums (FS-2232; one frame of a volume without a voxel two from every face: the error `MRIfree: null
pointer` and `-nan`, status 0).

## 5. The report (`--sum`, `--debug`)

A blank line, the version, `mri_fwhm`, `FREESURFER_HOME`, `cwd`, `cmdline`, `timestamp`, `sysname`, `hostname`, `machine`, `user`, then, each where it was asked for: `input`; `synth`; `xfile` or `detrend`; `infwhm`, `ingstd`; `tofwhm`, with it `byfwhm-tofwhm`, `tofwhm-tol`, `tofwhm-niters`, `tofwhm-niters-max`; `mask` or `automaskthresh`, `maskthresh`, `maskinv`, `nerode`; with `--out-mask` `outmask`, `SaveDetrended`, `SaveUnmasked`; with noise `synth-frames`, `seed`; `out`; then `nsearch2`, `searchspace_vox`, `searchspace_mm3`, `voxelvolume_mm3`, `voxelsize_mm`, `ar1mn`, `colfwhm_mm`, `rowfwhm_mm`, `slicefwhm_mm`, `outfwhm_mm`, `reselvolume_mm3`, `nresels`, `nvox_per_resel`.
The files' order: `--out-mask`, `--o`, `--arN`, `--fwhmdat`, `--ar1red`, `--fwhmvol`, `--fwhmvolmn`, (`--ar2`'s lines), `--ar1`, `--sum`, `--dat`. In a crash the words told since the last writing out are lost; it writes out at every Gaussian smoothing (after `Smoothing input by ...`, `Trying smoothing by fwhm <g>  `, and `Saving to` where the copy is smoothed) and nowhere else. Text files are `%lf`; `--fwhmdat` and `--fwhmvolmn` `%8.4lf %8.4lf %8.4lf`. A text file that does not open: `ERROR: opening <f>`, status 1
(`--fwhmdat`, `--fwhmvolmn`: FS-2078). Last, `mri_fwhm done`, status 0.

## 6. Defects and switches

| ID | What FreeSurfer does | `reproduce` | default |
|---|---|---|---|
| FS-2074 | `--seed` is printed and never used: the same noise every time | the same | drawn from the seed; without one, FreeSurfer's |
| FS-2075 | the motion blurs do nothing without `--so` (the first column of the first row lost with `--mb-tan`) | the same | blurred |
| FS-2076 | `--median` with an even width: values past its list | the median of the list's | `ERROR: the median filter's width must be an odd number: <n>`, status 1 |
| FS-2077 | `--so` without `--o`: a crash after the smoothing | 139 | `ERROR: need to specify --o with --smooth-only`, status 1 |
| FS-2078 | a volume not written: status 0; `--fwhmdat`, `--fwhmvolmn` not opened: a crash | the same | status 1 |
| FS-2079 | `--inorm`, `--so` that do nothing | the same | the same, noted |
| FS-2230 | `--soap` with an unreadable volume: a crash | 139 | status 1 |
| FS-2231 | `--median` of a series that was not `float`: the next frame's slices in the window | the same (after the last frame: memory; the last slice) | the last slice |
| FS-2232 | `--ar2` of one frame: a crash after the covariance's message | 139 | status 1 |
| FS-2379 | the motion blurs' angles in voxels, and `--mb-tan`'s samples half a step beside their weights | the same | both in mm, around the voxel |
| FS-2490 | a mask of several frames counted over all of them: the search region and the resels several times too large | the same | the first frame's voxels |
| FS-2491 | a blur's width below 0 makes the voxel 0 | the same | the voxel as it is |
| FS-2492 | the mask smoothed by its own file's voxel size | the same | the input's (sizes that differ below 1e-4 of the size: FreeSurfer's numbers, no notice) |

## 7. Validation plan

- `validation/investigations/freesurfer-mri-fwhm-probe/compare.py`: 149 calls, calls drawn at random, three on a head's functional series.
- The golden cases (`tests/mri_fwhm_golden/`: closed): 22 calls.
- FreeSurfer's smoothing runs on its OpenMP threads: its values do not depend on the count, and neither may the clean room's.
