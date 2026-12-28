# `mri_volsynth` (FreeSurfer 8.2.0): behaviour spec

Status: complete (no queue item: `fscalc` runs it, `specs/fscalc.md`). Written by the replica's author (track F, relay 5) as the spec writer, for the clean room, which works from this file, the
library modules' specs and black-box runs of the official program only: `specs/freesurfer-io.md` (volumes, colour tables, control points), `specs/freesurfer-surfio.md` (surfaces, curvature files),
`specs/ranlux.md` (RANLUX389 and its distributions), `specs/freesurfer-maths.md` (`drand48`, the normal draw), `specs/freesurfer-filter.md` (Gaussian smoothing).

"Prints" is standard output; "reports" is standard error. It makes a volume from nothing: random numbers of a distribution, a constant, a shape, voxel indices, on the grid of its options or of a template.

## 1. The command line

No argument: the usage printed (`USAGE: mri_volsynth ` and its text), status 1. There are no version options before the others: `--version` prints the version, `--help` the usage and a paragraph, both status 1.
Options in order; those marked (i) in any case. A number that does not scan leaves its setting. An option short of its arguments reports `ERROR: <option> flag needs <n> argument` (`arguments` for
more than one) and ends with status 255; an unknown one reports `ERROR: Option <option> unknown` (with one dash also `       Did you really mean -<option> ?`), status 255.

| Option | Meaning |
|---|---|
| `--o`, `--vol <name> [<format>]` | the output, its format (else the name's); the word after the name is the format unless it starts with two dashes (none that is known: `ERROR: format string <word> unrecognized`, status 1, at once; of `--template` too) |
| `--template`, `--temp <name> [<format>]` | the grid's volume (its header) |
| `--curv <subject> <h>` | the template is `$SUBJECTS_DIR/<subject>/surf/<h>.thickness`; the output a curvature file on `<h>.orig`. Not with `--template` (`ERROR: cannot use --temp and --curv`, status 1) |
| `--dim <c> <r> <s> <f>`; `--dim-surf <surface>`; `--nframes <f>` | the size; a surface's vertices x 1 x 1 (1 frame when none is known); the frames (set in the size at once: a later `--dim` changes them again) |
| `--res <c> <r> <s> <TR>`; `--vox-size <c> <r> <s>`; `--tr`, `--TR <ms>` | voxel sizes and repetition time (1, 1, 1, 2); voxel sizes that also change a template's size (FS-1998); the repetition time (FS-1997) |
| `--cdircos`, `--rdircos`, `--sdircos <x> <y> <z>`; `--c_ras <x> <y> <z>`; `--p0 <x> <y> <z>` | the directions (1 0 0, 0 1 0, 0 0 1), the centre (0 0 0), or the first voxel's place instead |
| `--seed <n>`; `--seedfile <file>` | the seed (below 0, the default: the clock's seconds plus its microseconds); written to a file, one line |
| `--pdf <name>` | the distribution (section 3; `gaussian`) |
| `--gmean <m>`, `--gstd <s>`; `--dof`, `--dof-den <n>` (20); `--dof-num <n>` (2) | the normal's; the degrees of freedom (`--dof` and `--dof-den` are one value: of `t`, `tr`, `chi2` and the denominators of `F`, `Fr`) |
| `--val-a <a>` (1), `--val-b <b>` (0; its text must start with a digit or a dash: `ERROR: --val-b must be a number`, status 1) | values |
| `--vox-radius`, `--radius <r>`; `--mm-radius <r>`; `--sphere-center <c> <r> <s>` | the sphere |
| `--delta-crsf <c> <r> <s> <f>`, `--delta-val <v>` (1), `--delta-val-off <v>` (0) | the delta |
| `--bb <c> <r> <s> <dc> <dr> <ds>`; `--checker` (i); `--grid <dc> <dr> <ds>` (8 8 2); `--cube <mm>`; `--cp <file>`; `--sum2 <file>` | set `--pdf` to boundingbox, checker, grid, cube, cp, delta (`--sum2` also `--nframes 1`, without changing `--dim`'s; its volume is written, so `--o` is needed); `--cube`'s edge is -1 until it is given |
| `--fwhm <mm>`; `--fft`, `--nogmnnorm`, `--rescale`, `--norescale` (i) | smoothing (section 4) |
| `--hsc <min> <max>`; `--offset`, `--offset-mid` (i); `--spike <f>`; `--abs` (i); `--precision <uchar\|short\|int\|float>`; `--ctab <file>` | section 4 |
| `--no-output` (i); `--debug` (i) | nothing written (a name with a known format is asked for all the same, when one is given); each later option printed as `<arguments left> <option>`, and `--hsc`'s factors |
| `--hsynth <residuals> <mask> <norm> <output>` | section 5; runs at once and ends the program (short of its arguments: `needs 3 arguments`) |

`--cp` prints `Reading control points from <file>` and `nctrpoints = <n>, UseRealRAS=<0|1>`.

Checks, in this order: no output and no `--no-output`: `A volume path must be supplied unless --no-output`, status 1; the seed; the seed file (`ERROR: cannot open seed file <file>`, status 1);
with `--curv`: more than one frame (`ERROR: cannot have more than 1 frame with curv output`, status 1), then `Loading <surface>` and the surface; else the output's format (`ERROR: cannot determine format of
<name>`, status 1); the precision (any case; `ERROR: precision <p> not supported`, status 1).

Then prints `volid    <output>`, `volfmt   <format>` (`(null)` when not given); without a template `dim    %3d %3d %3d %3d`, `res      `, `c_ras    `, `col   dircos  `, `row   dircos  `, `slice dircos  ` with
their numbers as `%6.4f`; with one `Using <name> as template` (and `nframes = <n>` above 0); `fwhm = %g, gstd  = %g`; `seed <n>`; `pdf   <name>`; `SpikeTP <n>`; `DoCurv <0|1>`; `DoAbs  <0|1>`; `Diagnostic Level <n>`.
`gstd` is the width over `sqrt(ln 256)`, a float.

## 2. The grid

With a template, prints `INFO: reading template header`; unreadable: `ERROR: reading <name> header`, status 1. `--vox-size`: each size `round(n x voxel / new voxel)` (float), the template's frames and
repetition time; `--dim` or `--vox-size`: that size on the template's header (its directions and centre kept). `--res` or `--vox-size`: those voxel sizes and repetition time, else the template's. `--nframes` above 0 replaces the
frames. The output takes this header. Without a template it takes the options' (`--p0`: the centre from the first voxel's place).

A spike at or past the template's frames (looked at after the header of `--dim` or `--vox-size` is made): `ERROR: SpikeTP = <n> >= mritemp->nframes = <frames>`, status 1. Control points: `Converting control points to voxel space`: the inverse of the template's voxel-to-tkregister matrix
(voxel-to-scanner with `useRealRAS`) times each point, in float.

## 3. `Synthesizing`: the distributions

All volumes are float. `drand48` is seeded with the seed; the RANLUX389 generator of `chi2`, `z`, `t`, `tr`, `F`, `Fr` too (a seed of 0: the clock's, FS-29).

| Name | Prints | Values |
|---|---|---|
| `gaussian` | | `s n + m`, `n` the normal draws from `drand48`; columns innermost, then rows, slices, frames |
| `uniform` | | `drand48`, the same order |
| `const` | | a |
| `sphere` | `voxradius = %f` | a within the radius of the centre (squared distance not above the squared radius), 0 elsewhere. Radius: `--mm-radius` over the mean voxel size (the radii are `double`, the mean size a `float`, the quotient `double`); else `--vox-radius`; below 0: sqrt((c/2)² + (r/2)² + (s/2)²) / 2 in `double`. Centre: the halves, cut; `--sphere-center` takes whole numbers (`2.9` is 2, `1e1` is 1, a word leaves 0). The squared distance is a 32-bit whole number: FS-2520 |
| `delta` | `delta set to %g at <c> <r> <s> <f>` | the value at one voxel (by default the halves of the size and frames), the other elsewhere |
| `chi2`, `z`, `t`, `F` | `Synthesizing chi2 with dof=<d>`, `Synthesizing z `, `Synthesizing t with dof=<d>`, `Synthesizing F with num=<n> den=<d>` | draws; frames innermost, then slices, rows, columns |
| `tr` | `Synthesizing t with dof=<d> as ratio of z/sqrt(chi2)` | every normal draw first, then every chi2 draw of `d`; their ratio (the root of the second), times `sqrt(d)` as a float |
| `Fr` | `Synthesizing F with num=<n> den=<d> as ratio of two chi2` | chi2 of `n`, then of `d`; the ratio times `d/n` |
| `voxcrs` | `Filling with vox CRS` | 3 frames: the column, the row, the slice |
| `crs`, `sliceno`, `indexno` | `CRS `, `SliceNo `, `IndexNo ` | as `voxcrs`; the slice; `s r_n c_n + r c_n + c` (1 frame). Without a template `ERROR: need --temp with <name>`, status 1 |
| `boundingbox` | `Setting bounding box ` | 1 frame: a from the first voxel to the first plus the extent, that voxel included; b elsewhere. A negative first voxel is 0, a negative extent the grid's whole size (so that a box that does not start at 0 ends outside and is refused). Starting or ending outside: `ERROR: MRIsegBoundingBox: region <x\|x2\|y\|...> >= <width\|height\|depth>`, status 1 (first voxels first) |
| `checker` | `Checker ` | 1 or 2 by the column, 2 more in odd rows, negative in odd slices, ten times in odd frames |
| `grid` | `Grid <dc> <dr> <ds>` | a at every dc-th column, dr-th row, ds-th slice |
| `cube` | `Cube %f (<c0> <r0> <s0>) <c1> <c2> <r1> <r2> <s1> <s2>`, `dim <c> <r> <s>, res = %f %f %f` | a at the middle (`round(n/2)`) and the eight corners (`round((n -+ edge/voxel)/2)`), 0 elsewhere. A corner not strictly inside: status 1, no message |
| `cp` | `Synthesizing control points volume ` | how many points round to each voxel |

Another name: `ERROR: pdf <name> unrecognized, must be gaussian, uniform,` and `const, delta, checker`, status 1.

## 4. After it

In this order:

1. `--fwhm` above 0: prints `Smoothing`, the Gaussian smoothing of every frame in space. With `--fft` prints, in its place, `Smoothing with FFT `; the volume goes into a cube whose edge is the power of two that holds its largest size (zeros
   beside it; prints `The dimension is not a power of 2. Build a new image (size : <n>)` when it is not one already), is transformed, multiplied by the modulus of the kernel's transform and transformed back (so the smoothing wraps
   around the cube); prints `FFT : 1D - 2D - 3D`, `Gaussian FFT : 1D - 2D - 3D`, `inverse FFT : 1D - 2D - 3D`. FreeSurfer's kernel is `exp((2 - d2) / (2 s2)) / (sqrt(2 pi) s)`, `d2` the squared distance in voxels from the cube's middle (FS-2006); its
   bits come from single-precision radix-2 transforms, which the clean room need not follow. A volume of one voxel: `FFT : 1D -`, `FFT Error: length < cMinLength` (standard output), status 1. Then `--rescale`: prints `Rescaling`; for the RANLUX distributions the
   volume shifted and scaled to the distribution's mean and standard deviation (its own taken over every voxel and frame, FS-2005): with mean `m` = sum / n and deviation `s` = sqrt(sum of squares / n - m²), both summed in `double` in the memory's order (columns fastest, then rows, slices, frames), each value becomes `(v - m) (S / s) + M`.
2. `--hsc`: prints `Applying HSC %f %f`; each frame times one uniform draw between the two (`drand48`, after the volume's).
3. `--offset`: prints `Adding offset`, `Offset frame <f>`: frame 0 of the template (`--offset-mid`: frame `n/2`, cut) added to every frame (another size: `ERROR: fMRIaddOffset: input/offset dim mismatch`).
4. `--spike` above 0: prints `Spiking time point <f>`: that frame 1e9.
5. `--abs`: `Computing absolute value`. `--precision`: `Changing precision to <p> (no rescale)` (`<p>` in small letters). `--ctab`: `Embedding ctab from <file>` (unreadable: status 1).
6. Unless `--no-output`: `Saving`; a failure prints `ERROR: MRIwriteAnyFormat: could not write to <name>`, status 1. With `--curv`: `Saving in curv format` (another count of voxels: `ERROR: MRIScopyMRI: Surf/Src dimension mismatch.`, and a file of zeros is written).
7. `--sum2`: the sum of squares of every voxel: `sum2all: %20.10f`, `vrf: %20.10f` (its inverse), and the sum in the file (`ERROR: opening <file>`, status 1).

## 5. `--hsynth`

Gaussian noise with the residuals' relative variance in each frame. Each frame's variance is the mean square over the voxels where the mask is not 0 (with a norm not 0 each value first divided by its standard deviation over time: the sum of squared
deviations from the mean over `frames - 1`, 0 where the mask is below 0.5); each divided by the mean of the frames', printed `%2d %g`. The noise: normal draws of `drand48` in its initial state (no seed), the residuals' header, 0 outside the
mask, each frame times the root of its variance. Status 0. With a norm and a mask that holds values between 0 and 0.5 the deviation of such a voxel is 0 and the volume NaN: FS-2518.

## 6. The defects

- FS-2517: `--pdf tr`, `Fr` with several frames: the first frame alone is a ratio, the others hold its numerator. Default: every frame a ratio.
- FS-2518: `--hsynth` with a norm and a mask with values between 0 and 0.5: NaN everywhere. Default: such a voxel lies outside the mask.
- FS-2519: `--cp` with a point outside the volume: a crash (139), or a count at another voxel. Default: the point is left out.
- FS-2520: `--pdf sphere` with a centre more than 46,340 voxels away: the squared distance passes 32 bits, and voxels far outside lie in the sphere. Default: the distance as it is.

FS-1997 to FS-2012 (`larmorx_core::defects`), each corrected or refused by default. Kept, by rule C: the box of `--bb` holds one more voxel than its extent along each axis, and one that reaches the volume's last voxel through its extent is
refused (its error messages say so too); `--cube`'s silent end; `--val-b .5` refused; the seed from the clock when none is given (documented, printed and written on request).

## 7. Validation plan (for the clean room)

- Every distribution on a small grid and on a template, every option, each option short of its arguments, the failures **(observed: 317 command lines, the same streams, statuses and volumes for the replica)**.
- On real heads (256^3): a constant, smoothed noise, indices, fields rescaled, a curvature file.
- Through `fscalc` with a number as its first input.
- Speed at one thread against the official program (it has no threads of its own but in the smoothing), memory against its peak.
