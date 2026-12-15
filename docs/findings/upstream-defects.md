# Upstream defects: the register

Every defect or questionable behaviour found so far in the tools and pipelines larmorx
reproduces: ANTs and ITK, AFNI, FSL, fMRIPrep and its libraries (nipype, niworkflows,
sMRIPrep, sdcflows, nitransforms, pybids; sdcflows' field-map estimation, ported bit for bit in
the field maps' parts A and B, has its own family, SDC-; tedana's `t2smap`, translated bit for bit in the
`larmorx-gpl` replica, has the family TED-), SciPy, scikit-image (SKI-, since the field maps' part B),
pandas (PD-, since the confounds' part), numpy and OpenBLAS, nibabel, glibc and ANTsPy. For
each: the evidence, what it does to fMRIPrep users, what larmorx does today, and what decision
D13 ("correct by default, faithful on request", CLAUDE.md) requires. Collected 2026-10-11 from
the other files in `docs/findings/`, the specs, the validation records and `docs/analysis/`.
Add an entry whenever you find a defect ([porting guide](../porting-guide.md) §8); entries are
corrected, never deleted.

> **Restricted entries (†).** The sections "Restricted: AFNI 3dTshift" and "Restricted: FSL
> mcflirt" were written from AFNI's MCW (GPL) and FSL's (non-commercial) source, through
> [afni-tshift.md](afni-tshift.md) and [fsl-mcflirt.md](fsl-mcflirt.md); the section "Restricted: AFNI 3dAutomask and
> 3dUnifize" through [afni-automask.md](afni-automask.md) and [afni-unifize.md](afni-unifize.md); the section
> "Restricted: AFNI 3dvolreg" through [afni-volreg.md](afni-volreg.md) (AFNI 26.3.05's source); the section
> "Restricted: FSL BET, FLIRT, FAST, topup, fslmaths, fslstats and prelude" through [fsl-bet.md](fsl-bet.md), [fsl-flirt.md](fsl-flirt.md),
> [fsl-fast.md](fsl-fast.md), [fsl-topup.md](fsl-topup.md), [fsl-maths.md](fsl-maths.md) and [fsl-prelude.md](fsl-prelude.md); the section "Restricted: tedana t2smap" through
> [tedana-t2smap.md](tedana-t2smap.md) (tedana 26.0.3's source, LGPL-2.1). **Clean-room implementers must not read those sections.** The
> section "FSL: black-box findings" was found by running FSL's programs: anyone may read it. The summary table and the gap lists below
> describe every entry, † included, by its observable behaviour only, as a spec would (the
> spec writer may read the source, the implementer reads the spec; [licensing.md](../licensing.md)),
> so anyone may read them.

**Classes:**

| Class | Meaning | D13 |
|---|---|---|
| (a) | crash, undefined behaviour, read out of bounds | never reproduced |
| (b) | race or nondeterminism | never reproduced |
| (c) | deterministic bug that changes results | fixed by default, warning when it would have changed the result, compatibility switch that reproduces it |
| (d) | imprecision (e.g. not correctly rounded) | not D13: rule 5 and D11 |
| (e) | command-line or parsing quirk | as (c) |
| (f) | documentation or message only | not D13 |

**c?** marks a *questionable* behaviour: possibly intended, possibly a bug. The user decides
before anything changes.

**Fields of each entry:** the tool and version; what is wrong; the evidence (*read* from the
source, *verified* by running the tool, *validated* in a parity suite; file:line at the pinned
tags of `UPSTREAM.md`); the effect on fMRIPrep users; what larmorx does today; D13 and the gap.

## Summary

Gap: **yes** = a class (c) or (e) defect larmorx reproduces by default today (or, for (a),
reproduces at all); **decide** = needs a user decision first; **rule 8** = to follow the
source (decided); **replica** = corrected in the clean-room original, the replica's switch
still to do; **original** = corrected by default in the replica, the clean-room original's correction still
to do (since 2026-11-03; until 2026-10-12 it meant a clean-room original of 3dTshift whose
`reproduce` did not give AFNI's result yet: none left since completing 3dTshift, part 2b, then
AFNI-26's switch the same day); **switch**, **notice**,
**reproduce** = the default is already correct, the compatibility switch or the notice is still
to add (since 2026-10-25: "Random testing's gaps", below); – = nothing to do. How the switch works: [api/upstream-defects.md](../api/upstream-defects.md).

| ID | Tool | Defect | Class | fMRIPrep users | larmorx today | Gap |
|---|---|---|---|---|---|---|
| ANTS-01 | ANTs parser | some bracket forms and non-integer values rejected | e | none | same rejections | – |
| ANTS-02 | ANTs programs | crash or abort on missing files, missing arguments, text for numbers | a | none | refuses (exit 1) | – |
| ANTS-03 | ANTs I/O | names of 3 characters or fewer not read or written, exit 0 | e | none | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-04 | ImageMath | exit 0 after a failed operation | e | hides failures | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-05 | ImageMath | operand parsing: `7 ` is a file, `1e` is 0, no operand is 1 | e | none | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-06 | ANTs programs | out-of-range float-to-integer conversions answered as x86-64 does (undefined) | a | none seen | clamps and warns by default; `reproduce` wraps as x86-64 does (2026-10-12) | – |
| ANTS-07 | ImageMath | a smaller second image read out of bounds | a | none | refuses; `reproduce` reads inside the buffer, 0 beyond, and warns (2026-10-12) | – |
| ANTS-08 | ImageMath `/` | divisor ≤ 0: the previous voxel's result | c | none | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-09 | ImageMath `total`, `mean` | the image holds running sums | c | none | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-10 | ImageMath `vtotal` | all-zero output | c | none | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-11 | ImageMath `Neg` | range missed on increasing images | c | none | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-12 | ImageMath `TruncateImageIntensity` | brightest voxel can fall outside the histogram; 64 bins, usage says 65 | c, f | possible | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-13 | ImageMath `Normalize` | range starts at 0 and 1e9 | c | none | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-14 | ImageMath `G`, DenoiseImage's Rician bias (ITK) | variance above ≈709 voxels² gives NaN | c | none | corrected by default (`upstream_defects`, 2026-10-12); in DenoiseImage named in both modes, `reproduce` keeps ITK's NaN kernel (2026-10-25) | – |
| ANTS-15 | ImageMath `G`, SmoothImage | wrong number of sigmas: unchanged image or 1 mm, exit 0 | e | none | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-16 | ImageMath `Laplacian` | normalize flag read from the sigma argument | e | none (same result) | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-17 | ImageMath `MO`, `ME` | `MO r 0` is a dilation of zeros; `ME` keeps other labels as 1 | c (c? until 2026-10-23) | none | corrected by default: `ME r v` gives the eroded mask of `v`, `MO r 0` opens the zeros (2026-10-23) | – |
| ANTS-18 | ImageMath `GD`, `GC` (ITK) | sign of a zero extreme depends on threads | b | none | defined signs | – |
| ANTS-19 | ImageMath `FillHoles` | `holeparam ≤ 1` reads outside the image | a | none | outside neighbours not counted by default; `reproduce` reads inside the buffer as ANTs, background beyond (2026-10-12) | – |
| ANTS-20 | ImageMath `GetLargestComponent` | nothing kept: every voxel becomes 1 | c | possible | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-21 | ImageMath `ClusterThresholdVariate` | reads outside the image | a | none | not ported | – |
| ANTS-22 | ImageMath `PadImage` | fractional pad grows by ⌊2p⌋, shifts by ⌊p⌋; a negative one also shifts the data one voxel against the origin and leaves the last row the pad value | c (c? until 2026-10-23) | none | corrected by default: `trunc(p)` voxels on each side (2026-10-23) | – |
| ANTS-23 | ImageMath `ExtractContours` | labels are truncated values | c (c? until 2026-10-23) | none | corrected by default: every value its own label (2026-10-23) | – |
| ANTS-24 | ThresholdImage | unknown mode names become thresholds at 0; sixth argument read as a file | e, f | none | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-25 | ThresholdImage Otsu with a mask | range from the smallest positive float, `else if` | c | none | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-26 | ThresholdImage `Otsu 0` | never returns | a | none | refuses | – |
| ANTS-27 | MultiplyImages | unreadable second file multiplies by 0, silently | e | possible | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-28 | ResampleImageBySpacing, ResampleImage, SmoothImage | uninitialised values reach the output | a | none | refuses; `reproduce` fills the unwritten buffer with zeros and warns (2026-10-12) | – |
| ANTS-29 | ResampleImage | size 1: infinite spacing, a zero image, exit 0 | c | none | refuses; `reproduce` writes ANTs' image byte for byte (2026-10-12) | – |
| ANTS-30 | ResampleImage | seventh argument read twice | e | none | corrected by default (`upstream_defects`, 2026-10-12); the command-line design approved by the user (2026-10-22) | – |
| ANTS-31 | ResampleImageBySpacing | `nn` read from the wrong argument; dimension 5 does nothing | e | none | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-32 | ResampleImageBySpacing | sigma `out/in − 1` taken in mm; outside points get the value at index 1 | c (c? until 2026-10-23) | none | corrected by default: the sigma in input voxels, outside points 0 (2026-10-23) | – |
| ANTS-33 | antsApplyTransforms | unknown `-u` ignored; interpolator parameters ignored | e | none | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-34 | antsApplyTransforms `GenericLabel` (ITK) | never finishes on intensity images | a | none | neighbour labels only, same result | – |
| ANTS-35 | N4BiasFieldCorrection | `-c`, `-b`, `-t` without brackets set nothing | e | none | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-36 | N4BiasFieldCorrection | unreadable mask becomes ones; `-r` without a mask does nothing | e | `-r` has no effect | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-37 | N4 (ITK) | result depends on the thread count | b | anatomical N4s | single-thread result | – |
| ANTS-38 | N4 (ITK) | histogram range `else if`: a first-voxel minimum is dropped | c | possible, every N4 | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-39 | N4 (ITK) | 256 bins give a 1024-point FFT | c | none | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-40 | N4 (ITK) | zero and negative values stay in the log image | c (c? until 2026-10-23) | 16 of the 25 N4 calls of the five oracle runs use such voxels (every final anatomical N4); on ds005454 sub-16 ANTs' final N4 corrects nothing; FreeSurfer's `AntsN4BiasFieldCorrectionFs` (every recon-all call) | corrected by default in larmorx's N4: left out of the histogram and the fit (measured, then rule A; 2026-10-23); kept in both modes in FreeSurfer's `AntsN4BiasFieldCorrectionFs` (FS-1335, rule C until measured on recon-all's stream; 2026-11-30) | – |
| ANTS-41 | ANTs built by GCC 11.4 / 12.3 (compiler bug, not ANTs) | two float roundings of N4's fit dropped (GCC bug 110182) | d | none (fMRIPrep's build follows the source) | follows the source | – (rule 8) |
| ANTS-42 | DenoiseImage (ITK) | large thread dependence, races | b | every run | single-thread result | – |
| ANTS-43 | DenoiseImage (ITK) | Rician correction NaN at high SNR becomes a bias of 0 | c | sMRIPrep's T1w (7-8 % of voxels) | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-44 | DenoiseImage (ITK) | bias outside the mask keeps an unsmoothed value | c (c? until 2026-10-23) | none (no mask) | corrected by default: the smoothed and corrected bias wherever a patch of a centre in the mask reaches (2026-10-23) | – |
| ANTS-45 | N4, DenoiseImage, antsRegistration | errors explained only with `-v` | f | none | always explained | – |
| ANTS-46 | antsRegistration | BOLD reference's affine stops at 25 of 200 iterations | – | every run | explained (A4 part 2): ITK's window convergence test passes when the metric stops improving; not a defect | – |
| ANTS-47 | DenoiseImage | an unreadable mask is no mask, exit 0 | e | none | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ANTS-48 | antsApplyTransforms | transform outputs: crashes and aborts (an unknown extension, `-i` without `-r`, a Gaussian interpolator without `-i`, a collapsed `IdentityTransform`) | a | none | refuses (exit 1) | – |
| ANTS-49 | antsRegistration | a linear stage that throws is dropped and the run goes on, exit 0 | e | none seen | corrected by default: an error (A4 part 2) | – |
| ANTS-50 | antsRegistration | `--save-state` after linear stages only: exit 1 without a message, no transform written | e | none | corrected by default: the state is written (A4 part 2) | – |
| ANTS-51 | antsRegistration | transform files without collapsing: initial transforms skipped by counting `-r` options, each file named after the next stage; a composite `-r` file or a restored state gives a misnamed file, then a read past the end of the names (crash) | a | none (fMRIPrep collapses) | corrected by default; `reproduce` writes ANTs' files up to the crash and stops (A4 part 2); a Gaussian or B-spline smoothing field that ANTs misnames `.mat` or `.txt` written with its own class (2026-10-25) | reproduce (a velocity field under such a name) |
| ANTS-52 | antsAI | the translation grid does not move `Rigid`/`Similarity` start points in 2D nor `Similarity` ones in 3D | c | none (fMRIPrep's grids are for `Affine`) | corrected by default (A4 part 3) | – |
| ANTS-53 | antsAI | `AlignGeometricCenters`/`AlignCentersOfMass` with iterations write an empty `.mat`, exit 0 (`.txt`, `.h5`: a crash) | e | none | corrected by default: the alignment is written (A4 part 3) | – |
| ANTS-54 | antsAffineInitializer | the local-search argument is never read: 20 iterations whatever it says | c (c? until 2026-10-17) | niworkflows passes 10, ANTs runs 20 | corrected by default: the argument is honoured (0: no local search), a notice where it is not 20 (2026-10-17) | – |
| ANTS-55 | antsAI | a translation grid with fewer extents than dimensions is read past the end of its vector | a | none | refuses; `reproduce` reads the missing extents as 0 and warns (A4 part 3) | – |
| ANTS-56 | antsAffineInitializer | a dimension other than 2, 3 or 4 runs as 2D | e | none | corrected by default: an error (A4 part 3) | – |
| ANTS-57 | antsAffineInitializer | two or three arguments abort (`std::string` of a null pointer) instead of printing the usage | a | none | prints ANTs' message, exit 1 | – |
| ANTS-58 | antsAI | `Random` sampling (always) and `--random-seed 0` draw from the clock: no two runs agree | b | none (fMRIPrep uses `Regular` with a seed) | seeded from the seed: repeatable | – |
| ANTS-59 | antsAI | `--convergence`'s window defaults to 5; the help says 10 | f | none | follows the code; documented | – |
| ANTS-60 | antsAI `-b` (ANTs' blob detector) | with more than one thread, per-thread heaps sized by the thread count are indexed by work units, four times as many: `antsAI -b` crashes (signal 11) at 2, 4 and 6 threads, every run | a | none | the one-work-unit result at any thread count (2026-10-23) | – |
| ANTS-61 | antsRegistration IGDM | a stage that combines IGDM with ICP, PSE or JHCT, or lists it after an image metric, hands only one kind of point set to ITK: "Mismatch between number of image pairs and the number of metrics" (the stage dropped, ANTS-49) or a crash | c | none (fMRIPrep uses no point-set metric) | corrected by default: every metric gets its inputs, a notice; `reproduce` throws ITK's exception, or stops where ANTs crashes (A4 part 4) | – |
| ANTS-62 | antsRegistration point-set text reader | a file that ends with a newline gets one more record, from variables the failed read leaves (in the oracle's build a copy of the last point) | a | none | corrected by default: no extra record, a notice; `reproduce` adds the copy of the last record, as the oracle's build, with a notice (A4 part 4) | – |
| ANTS-63 | antsRegistration VTK reader | a binary file's labels are read only as far as one point's components: the other labels are uninitialised memory | a | none | corrected by default: every label read; `reproduce` reads ANTs' bytes and takes the unread labels as 0, with a notice (A4 part 4) | – |
| ANTS-64 | antsRegistration point sets | a sampling percentage below 1 keeps a random fraction drawn with a generator seeded from the clock: no two runs agree | b | none | seeded from the registration's seed (121212 without one): repeatable | – |
| ANTS-65 | antsRegistration IGDM | the estimated intensity sigma ignores both point sets' minima (never updated: `else if`) and subtracts the moving maximum (`std::min(minMoving, maxMoving)`): the difference of the maxima, or the larger maximum | c | none | corrected by default: the range of both sets' intensities, a notice with both values; `reproduce` as ANTs (A4 part 4) | – |
| ANTS-66 | antsRegistration IGDM | the value (the line search's) computes the neighbourhood's centre from `-0.5` times its voxel count: for a radius of 1 or more, a negative index and a read before the intensity arrays | a | none | corrected by default: the centre as the derivative reads it; `reproduce` takes the two intensities as equal, with a notice (A4 part 4) | – |
| ANTS-67 | antsRegistration IGDM | the `kNeighborhood` and `gradientSigma` arguments are parsed and never used (central differences, one neighbour) | c (c? until 2026-10-21) | none | corrected by default: the mean over the k nearest moving points, Gaussian gradients of `gradientSigma` mm, a notice; `reproduce` as ANTs (A5 part 3) | – |
| ANTS-68 | antsRegistration IGDM | the derivative lacks the Gaussians' `1/σ²` factors, so it is not the value's gradient and its two terms are weighed by `σ²` | c (c? until 2026-10-21) | none | corrected by default: the value's gradient, a notice; `reproduce` as ANTs (A5 part 3) | – |
| ANTS-69 | antsRegistration point sets | crashes and a hang: no fixed mask, warped outputs, `--print-similarity-measure-interval` or `--write-interval-volumes` with a point-set metric first, an unreadable point set, image sampling in a stage with a point-set metric, NaN parameters; a text file with a word among its numbers loops forever | a | none | refuses with a message where ANTs crashes (its output up to there); refuses a hanging read | – |
| ANTS-70 | antsRegistration IGDM | the estimated distance sigma is the standard deviation of the nearest distances: 0 when they are all equal (identical point sets), and the registration's parameters become NaN | c (c? until 2026-10-21) | none | corrected by default: at least one voxel of the virtual domain, a notice where the floor applies; `reproduce` as ANTs (the NaN parameters throw, the stage is dropped) (A5 part 3) | – |
| ANTS-71 | antsRegistration SyN | `--print-similarity-measure-interval` crashes without an initial fixed transform (`-q`), without a moving transform before the stage, or with several metrics (null pointers in the observer) | a | none | stops with a message where ANTs crashes; corrected, the missing transforms are the identity and the first metric's images are used (A5 part 1) | – |
| ANTS-72 | antsRegistration | a linear stage after a displacement field (a SyN stage, `-r field`) estimates its parameter scales and learning rate from 1000 voxels drawn with a generator ITK seeds from the clock: not repeatable, whatever the seed | b | none (fMRIPrep's linear stages come first) | draws them with the stage's seed | – |
| ANTS-73 | antsRegistration | an initial transform image that is not a field of the registration's dimension (a scalar image, a 2D field in 3D) is read as one: ITK converts the pixels as gray, complex, RGB or RGBA values | e | none | corrected by default: refused; `reproduce` converts as ITK (A5 part 1) | – |
| ANTS-74 | antsRegistration | `--save-state` after linear stages that follow a SyN stage (or a restored state) saves that SyN state, without the later stages | c | none (fMRIPrep does not save states) | corrected by default: every transform, as after linear stages (ANTS-50); `reproduce` as ANTs (A5 part 1) | – |
| ANTS-75 | antsRegistration | `--print-similarity-measure-interval` and `--write-interval-volumes` copy the stage's transforms by setting each copy's parameters before its fixed parameters: a displacement field, or a B-spline transform of another mesh than 1, refuses, and the stage fails at its first iteration | c | none (fMRIPrep sets neither option) | corrected by default: the transforms are used as they are, a notice; `reproduce` fails as ANTs (A5 part 2) | – |
| ANTS-76 | antsRegistration | collapsing the output transforms (`-z 1`, the default) around B-spline transforms loses transforms: one that follows only B-spline transforms, a B-spline transform after another at the end of the queue; before more linear transforms or fields that B-spline transform joins their run and ANTs crashes | c | none (fMRIPrep uses no B-spline transform) | corrected by default: every transform kept, linear and field runs collapsed around them, a notice; `reproduce` collapses as ANTs, stops where it crashes (A5 part 2) | – |
| ANTS-77 | antsRegistration `BSpline` | a mesh size of 0, or fewer mesh sizes than dimensions (read past the end of the list), divides by zero: a grid of NaN and infinite geometry, vnl's SVD warnings, an exception on garbage indices | a | none | refused with a message (A5 part 2) | – |
| ANTS-78 | antsRegistration `BSplineDisplacementField`, `BSplineExponential` | the meshes "at the base level" are doubled already at the base level (`mesh << (level + 1)`; B-spline SyN uses `mesh << level`) | c (c? until 2026-10-21) | none | corrected by default: `mesh << level` (twice the mesh gives ANTs' result byte for byte), a notice; `reproduce` as ANTs (A5 part 3) | – |
| ANTS-79 | antsRegistration time-varying stages | `TimeVaryingVelocityField`'s number of time indices and `TimeVaryingBSplineVelocityField`'s mesh are read from the last `-t` option on the command line, not the stage's own | e | none | corrected by default: the stage's own, a notice where they differ; `reproduce` as ANTs (A5 part 3) | – |
| ANTS-80 | antsRegistration `Exponential`, `BSplineExponential` | the smoothing sigmas are taken as millimetres even when given in voxels (the stage never passes their units to its method) | c | none | corrected by default: the units as given, a notice; `reproduce` as ANTs (A5 part 3) | – |
| ANTS-81 | antsRegistration `Exp` | without collapsing, a stage given the short name `Exp` writes no `InverseWarp` (the list of transforms with an inverse has only the long names) | e | none | corrected by default: written, a notice; `reproduce` as ANTs (A5 part 3) | – |
| ANTS-82 | antsRegistration `Exponential`, `BSplineExponential`, `TimeVaryingVelocityField` | the stages never set their metric's sampling seed: a sampled metric is seeded from the clock, whatever `--random-seed` or `ANTS_RANDOM_SEED` say | b | none | the registration's seed: repeatable (A5 part 3) | – |
| ANTS-90 | Atropos | `KMeans` with several images: the second k-means starts from the mask's statistics and its labels are never read, so only the first image decides the initial labelling | c | none (sMRIPrep segments one image) | corrected by default (A6) | – |
| ANTS-91 | Atropos | `Otsu`'s range starts at `FLT_MIN` and uses `else if`: a decreasing or negative image gets a wrong range | c | none | corrected by default (A6) | – |
| ANTS-92 | Atropos | `Random` labels voxels outside the mask too, and they enter the first estimates | c | none | corrected by default (A6) | – |
| ANTS-93 | Atropos | the adaptive smoothing weights of several `-a` apply in reverse order | c | none | corrected by default (A6) | – |
| ANTS-94 | Atropos | the outlier filters keep their previous output: box-plot bounds from earlier values too, Grubbs-Rosner's later images get the first image's values and its sample grows | c | none (sMRIPrep uses no outlier handling) | corrected by default (A6) | – |
| ANTS-95 | Atropos | `ManifoldParzenWindows` ignores the posterior weights: every class has the same density | c | none | corrected by default (A6) | – |
| ANTS-96 | Atropos | partial-volume classes are never re-estimated | c | none | corrected by default (A6) | – |
| ANTS-97 | Atropos | `-u 1` stores the priors' voxel numbers in `float` (rounded above 2^24 voxels) | c | none | corrected by default (A6) | – |
| ANTS-98 | Atropos | `KMeans` takes the first image's range from the mask's label 1 only: a mask of 255s gives infinite centres and an error | c | none (fMRIPrep's masks are 0 and 1) | corrected by default (A6) | – |
| ANTS-99 | Atropos, N4BiasFieldCorrection, DenoiseImage | without `-d` every image is read as 3D (Atropos segments it in 3D) | e | none (nipype passes `-d`) | corrected by default (A6; N4BiasFieldCorrection and DenoiseImage since 2026-10-25, named in both modes) | – |
| ANTS-100 | Atropos | priors given as one vector image: every class gets the last component | c | none | corrected by default (A6) | – |
| ANTS-101 | Atropos | an unknown `-p` formulation silently runs Socrates | e | none | corrected by default: an error (A6) | – |
| ANTS-102 | Atropos | `--icm [async,iterations]`, the documented form (and what nipype's `icm_use_synchronous_update` writes), aborts | a | none (sMRIPrep does not set it) | read as documented; `reproduce` stops with ANTs' message (A6) | – |
| ANTS-103 | Atropos | `JointShapeAndOrientationProbability` evaluates its histograms at the raw components and an unset coordinate | a | none | corrected by default: at the tensor's eigenvalues and direction; `reproduce` takes the unset coordinate as 0, with a notice (A6) | – |
| ANTS-104 | Atropos | `ManifoldParzenWindows`' local covariances double their running sums | c | none | corrected by default (A6) | – |
| ANTS-105 | Atropos | `-u 1` with prior probability images and a mask crashes | a | none | runs; `reproduce` stops where ANTs crashes (A6) | – |
| ANTS-106 | Atropos | partial-volume classes with their likelihoods and an MRF hardly win a voxel (a partial-volume label is +1 against every neighbour): Atropos stops when one wins none | c (c? until 2026-10-22) | none | corrected by default: a partial-volume label is a member of its own set (2026-10-23) | – |
| ANTS-107 | Atropos | with Grubbs-Rosner (ANTS-94) the grown sample is weighed with uninitialized memory: the result depends on the heap | a | none | not met by default (ANTS-94 corrected); `reproduce` weighs those samples 0, with a notice (A6) | – |
| ANTS-110 | antsAI `-b` | the blob alignment keeps the pairs whose displacements have about the same length as three others', not those whose distances to three others are preserved (as its comment and ImageMath's `MatchBlobs` say): any rotation leaves no landmark | c | none (fMRIPrep does not align blobs) | corrected by default (2026-10-23) | – |
| ANTS-111 | antsAI `-b` | once no positive patch correlation is left, the pairing takes the first fixed and moving blob again at every step | c | none | corrected by default: the pairing stops (2026-10-23) | – |
| ANTS-112 | antsAI `-b` (the blob detector) | not the N strongest maxima: the threshold of later scales is set while fewer than N are kept, and a heap that has just filled lets a weaker maximum push out its weakest | c | none | corrected by default (2026-10-23) | – |
| ANTS-114 | antsAI `-b` | a rigid or similarity alignment with no landmark writes a transform of NaNs (exit 0) | c | none | corrected by default: an error (2026-10-23) | – |
| ANTS-115 | antsAI `-b` | an empty blob list (a constant image) prints its message, then dereferences a null transform (crash) | a | none | refuses with ANTs' message (exit 1) | – |
| ANTS-116 | antsAI `-b` | the patch rotation `V·Uᵀ` is not checked for a reflection, and the gradients' axes have arbitrary signs: identical patches can be compared reflected or turned (4 of the 13 identical blob pairs whose patches fit, on a T1w and its shifted copy, correlate at 1) | c (c? until 2026-10-23) | none | corrected by default: proper rotations, every sign combination of the axes, the best correlation (2026-10-23) | – |
| ANTS-160 | ResampleImage | Gaussian interpolation given fewer sigmas than dimensions reads the missing ones past the end of its list: exit 0, a result that depends on the heap (usually NaN: zeros in an integer type, with vnl's convergence messages) | a | none | refused in both modes, the message naming ANTS-160 (2026-10-25) | – |
| ANTS-161 | ResampleImage | Gaussian interpolation with a sigma or alpha of 0 or less (`2 0x0x0`): NaN weights, vnl's "Failed to converge" messages, an image of zeros or NaN, exit 0 | c (rule B, 2026-10-25) | none | refused in both modes (the interpolator rejects them) | switch (`reproduce`: ANTs' NaN image) |
| ANTS-162 | N4BiasFieldCorrection, ResampleImage, ResampleImageBySpacing | memory and time are sized from the image's physical extent with no check: N4's lattice has `ceil(extent / distance) + order` control points per axis, doubled at each fitting level, and its image is padded to a whole span; the resamplers' output grid is `extent / spacing` voxels per axis. A header in metres or micrometres, or a 4D image's time axis in seconds, makes a tiny input need gigabytes to terabytes, and the program fills the machine until it is stopped | c (rule C for the method, 2026-10-25) | none (fMRIPrep's calls: millimetres, 3D, lattices of a few thousand points) | the method kept (the same lattice, padding and grid; larmorx's N4 needs 12 bytes per control point against ANTs' 17); by default a guard computes the bytes before allocating and stops at once, with the GiB needed and the likely cause, when they exceed the machine's physical memory (or `LARMORX_MEMORY_LIMIT`); `reproduce` attempts it as ANTs does (2026-10-25) | – (a D11 option: a sparse lattice with virtual padding, the same result in memory proportional to the data) |
| ANTS-163 | ImageMath `Normalize`, `TruncateImageIntensity` | a mask whose size differs from the image's is read at the image's indices, outside the mask's buffer when it is smaller (memory it never wrote) | a | none | refused in both modes, the message naming ANTS-163 (2026-10-25) | – |
| ITK-01 | ITK `Math::Floor` | 0 instead of −1 for tiny negative values | c | none seen | corrected by default (`upstream_defects`, 2026-10-12); the notice is missing in antsRegistration's displacement-field lookups (random testing, 2026-10-25) | notice (registration) |
| ITK-02 | ITK reader | a file with more dimensions than `D` loses its direction | c | none seen | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ITK-03 | ITK relabelling | float labels stop at 2^24 | c | latent | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ITK-04 | ITK Danielsson map | approximate, order-dependent distances | d | none | reproduces | – (D11) |
| ITK-05 | ITK `vnl_erf` | relative error 3e-7 in Gaussian weights | d | Gaussian interpolation | reproduces | – (D11) |
| ITK-06 | nifti_clib | NaN and ±inf read as 0 | c? | none (no non-finite value in the 509 images the five oracle runs pass to ANTs programs) | nifti_clib's behaviour in both modes (measured 2026-10-23) | – (decided 2026-10-23, rule D then C: kept, documented) |
| ITK-07 | ITK NIfTI reader | integer data scaled in float32 | d | scaled inputs | reproduces | – |
| ITK-08 | nifti_clib | asked for `x.nii.gz`, opens `x.nii` | e | none | opens the named file; `reproduce` reads nifti_clib's (2026-10-12) | – |
| ITK-09 | ITK HDF5 writer | the same transform gives different bytes | b | none | byte-identical (object time 0) | – |
| ITK-10 | ITK `Versor<float>` | a versor axis of norm ≥ 1 can fail to load in float (`--float 1`) | c | none seen | corrected by default (`upstream_defects`, 2026-10-12) | – |
| ITK-11 | ITK `GaussianOperator` | Bessel coefficients inaccurate for variances above about 50 voxels² | d | none | reproduces (finite kernels) | – (D11) |
| ITK-12 | ITK HDF5 transform reader | `TransformType` read only as a variable-length string: a fixed-length one (h5py's `numpy.bytes_`) is refused | c | none (ITK writes variable-length strings) | corrected by default (`upstream_defects`, 2026-10-16) | – |
| ITK-13 | ITK HDF5 transform reader | a parameter dataset of the wrong class or rank: the message names `TransformType` and runs the path into "in HDF5 File" | f | none | names the dataset; `reproduce` gives ITK's text (2026-10-16) | – |
| ITK-14 | ITK HDF5 transform reader | parameters wider than 8 bytes (long double, quadruple) read through float | c | none | corrected by default (`upstream_defects`, 2026-10-16) | – |
| ITK-15 | ITK HDF5 transform writer | a transform without parameters cannot be written with compression, which ANTs always asks for ("H5Pset_chunk failed"); a file ITK cannot read is left | c | none | corrected by default (`upstream_defects`, 2026-10-16) | – |
| ITK-16 | ITK HDF5 transform reader | a null variable-length `TransformType` builds a `std::string` from a null pointer | a | none | refuses | – |
| ITK-17 | ITK `CompositeTransformIOHelper` | a component of another dimension is `static_cast` to the composite's: ANTs runs on, exit 0 | a | none | refuses | – |
| ITK-18 | ITK joint-histogram mutual information (ANTs' `MI2`) | each image's marginal density is the other's | c | none (fMRIPrep uses Mattes and CC) | corrected by default (A4 part 2) | – |
| ITK-19 | ITK `MultiStartOptimizerv4` | a start point that throws keeps the previous start point's value (0 for the first), which competes for the minimum | c | possible (two of fMRIPrep's BOLD `init_aff` start points throw) | corrected by default: start points that throw take no part (A4 part 3) | – |
| ITK-20 | ITK Mattes metric | a zero or negative joint-histogram spacing (one intensity, or none, in the analysis region) is refused and leaves the histogram without a buffer: the next evaluation crashes | a | none | refuses at the crash (A4 part 3) | – |
| ITK-21 | ITK `ConjugateGradientLineSearchOptimizerv4` in `antsAffineInitializer` | without a scales estimator the learning rate the line search leaves in one start point starts the next | c (c? until 2026-10-17) | every niworkflows initialization | corrected by default: each start point at the configured rate (0.1), a notice where the result changes (2026-10-17) | – |
| ITK-22 | ITK `LabeledPointSetToPointSetMetricv4` | label sets that differ: a warning, then "Label not found in common label set" for the first fixed point whose label the moving set lacks (the stage dropped, ANTS-49) | c | none | corrected by default: those points take no part (an error when no label is common), a notice; `reproduce` throws ITK's exception (A4 part 4) | – |
| ITK-23 | ITK `GaussianMembershipFunction` | a covariance equal to the identity (JHCT with a point-set sigma of 1, isotropic) keeps the univariate prefactor `1/√(2π)` in any dimension | c | none | corrected by default: the `D`-dimensional prefactor, a notice; `reproduce` as ITK (A4 part 4) | – |
| ITK-24 | ITK JHCT metric | the total number of points leaves out the fixed ones (`m_NumberOfValidPoints` is still 0 in `Initialize`) | c (c? until 2026-10-21) | none | corrected by default: each label's fixed and moving points, a notice; `reproduce` as ITK (A5 part 3) | – |
| ITK-25 | ITK `ManifoldParzenWindowsPointSetFunction` | fewer points than the covariance neighbourhood (5): the loop reads past the end of the list of neighbours | a | none | uses the neighbours there are, in both modes, with a notice (A4 part 4) | – |
| ITK-26 | ITK `ManifoldParzenWindowsPointSetFunction` | anisotropic covariances add each diagonal product twice (`Cout(m, n)` and `Cout(n, m)` with `n = m`) | c | none | corrected by default: once, a notice; `reproduce` as ITK (A4 part 4) | – |
| ITK-27 | ITK `CompensatedSummation` | adding one compensated sum to another adds its compensation first, then its sum | d | none | reproduces (one work unit) | – (D11) |
| ITK-28 | ITK JHCT metric | `alpha` is tested with `!= 1` for the prefactor and with `AlmostEquals` for the value: an alpha within 4 ulps of 1 takes the logarithm and divides by `alpha − 1` | c | none | corrected by default: both test `AlmostEquals`, a notice; `reproduce` as ITK (A4 part 4) | – |
| ITK-29 | ITK `ManifoldParzenWindowsPointSetFunction` | the kernel sigma multiplies the covariance unsquared (a variance of 10), where the regularisation sigma is squared | c (c? until 2026-10-21) | none | corrected by default: `σ²·I`, a notice; `reproduce` as ITK (A5 part 3) | – |
| ITK-30 | ITK `CorrelationImageToImageMetricv4` (ANTs' `GC`) | with a displacement field (SyN) every point's derivative is added to the first voxel's entries: only that voxel moves | c | none (fMRIPrep's SyN uses CC) | corrected by default: each voxel its own derivative; `reproduce` as ITK (A5 part 1) | – |
| ITK-31 | ITK `SyNImageRegistrationMethod` | a stage with only one of its two masks: the role without one keeps the previous evaluation's resampled mask | c | every run: sMRIPrep's brain extraction's SyN stage has a fixed mask only (corrected: the field moves by at most 0.18 mm, median 0.0004 mm, on ds000005) | corrected by default; `reproduce` as ITK (A5 part 1) | – |
| ITK-32 | ITK `LabeledPointSetToPointSetMetricv4` | appends per-label metrics at every `Initialize` and uses the first: in SyN every evaluation compares with the moving points as the first one mapped them | c | none | corrected by default; `reproduce` as ITK (A5 part 1) | – |
| ITK-33 | ITK `SyNImageRegistrationMethod` | with several metrics, the point-set metrics get identity transforms: they never see the initial transforms or the deformation | c | none | corrected by default (the composites); `reproduce` as ITK (A5 part 1) | – |
| ITK-34 | ITK `PointSetToPointSetMetricWithIndexv4` | with a displacement field the points' derivatives are added into the shared field from several threads without synchronisation: SyN with a point-set metric changes from run to run at more than one thread | b | none | the one-thread order at any thread count | – |
| ITK-35 | ITK `BSplineBaseTransform` | no Jacobian with respect to position (`ComputeJacobianWithRespectToPosition` throws "not yet implemented"): a stage after a B-spline transform whose metric needs the composite's Jacobian (linear, displacement-field and `BSpline` stages) fails at its first derivative | c (c? until 2026-10-21) | none | corrected by default: the derivative of the cubic B-spline sum, validated against finite differences, a notice; `reproduce` fails as ITK (the linear stage dropped, ANTS-49) (A5 part 3) | – |
| ITK-36 | ITK `TimeVaryingBSplineVelocityFieldImageRegistrationMethod` | each metric's transforms are set on the whole multi-metric, so every metric sees the transforms the last one set: point-set metrics listed before an image metric see identity fields, image metrics after a point-set metric are warped twice | c | none | corrected by default: each metric its own transforms, a notice; `reproduce` as ITK (A5 part 3) | – |
| ITK-37 | ITK `TimeVaryingBSplineVelocityFieldImageRegistrationMethod` | at the first (and last) time sample the flow's field is zeroed but the previous integration's inverse field is kept, which the point-set metrics use | c | none | corrected by default: zeroed too, a notice; `reproduce` as ITK (A5 part 3) | – |
| ITK-38 | ITK `TimeVaryingBSplineVelocityFieldImageRegistrationMethod` | a single point-set metric's points (and the boundary points) are fitted at their physical positions in the B-spline's parametric domain, which leaves out the direction: with any direction but the identity (an image stored in RAS order) the points fall outside and the fit throws | c | none | corrected by default: the points mapped into the parametric domain, a notice; `reproduce` throws as ITK (A5 part 3) | – |
| ITK-39 | ITK `TimeVaryingVelocityFieldImageRegistrationMethodv4` | the fixed images are resampled through the flow alone: the fixed initial transforms (`-q`) are ignored | c | none | corrected by default: applied, a notice; `reproduce` as ITK (A5 part 3) | – |
| ITK-40 | ITK time-varying registration methods | the images are resampled through the flows but the metric gets the stage's masks unchanged, with identity transforms: the masks no longer cover their images | c | none | corrected by default: the masks resampled with their images, a notice where that changes them; `reproduce` as ITK (A5 part 3) | – |
| ITK-41 | ITK velocity-field transforms | a transform that never integrated its velocity field (no iteration, no resampling) is incomplete: a time-varying one crashes at the next point it maps, an exponential one has no inverse field ("No displacement field is specified.") | a | none | corrected by default: integrated (zero fields where nothing was optimised), a notice; `reproduce` refuses where ANTs crashes and throws ITK's exception (A5 part 3) | – |
| ITK-42 | ITK scales estimator and optimizer | scales all below epsilon (a B-spline-smoothed update whose control points all touch its pinned boundary: the probe vanishes, the scales equal but for rounding) are refused ("m_Scales values must be > epsilon"), although equal scales cancel in the estimated learning rate | c | none | corrected by default: ones, a notice; `reproduce` throws as ITK (A5 part 3) | – |
| ITK-50 | ITK `KdTreeBasedKmeansEstimator` | the point a k-d tree node is split at is left out of the new centres when the node is divided between candidates | c | every run: sMRIPrep's Atropos call (corrected: 1 to 25 of 0.8 to 2.5 million voxels change label on the five oracle runs) | corrected by default (A6) | – |
| ITK-51 | ITK `TDistribution` | density and `InverseCDF` NaN above about 340 degrees of freedom (Gamma overflows): Grubbs-Rosner never finds an outlier in an image | c | none | corrected by default (A6) | – |
| ITK-60 | ITK `LandmarkBasedTransformInitializer` (antsAI `-b`, 2D) | the 2D rigid fit takes −90° whenever the landmarks' summed dot product is within 5e-5 of 0, whatever the sign of the cross product | c | none | corrected by default: `atan2` there too (2026-10-23) | – |
| ITK-95 | ITK `MovingHistogramMorphologyImageFilter` (ImageMath `GO`, `GC`, `GD`, `GE`) | an image whose first axis has one voxel: at a radius of 0 the moving histogram empties and voxels become ±FLT_MAX instead of their own value; at a larger radius some voxels take values from outside the structuring element | c (rule A, 2026-10-25) | none (fMRIPrep's images have no axis of one voxel) | the true result in both modes (the identity at radius 0) | switch and notice (`reproduce`: ITK's values) |
| ITK-96 | ITK HDF5 transform writer | a transform without parameters (an IdentityTransform, or the inverse a displacement field without an inverse field gives) makes a chunk of 0 values: HDF5's error (`H5Pset_chunk failed`), the file part-written (ITK-15's writer behaviour, met in antsRegistration's inverse composite) | a | none | antsRegistration writes no inverse composite there and names ITK-96, in both modes; larmorx's HDF5 writer itself stores such a transform uncompressed (ITK-15) | reproduce (the part-written file and HDF5's messages) |
| ITK-97 | ITK `ImageToImageMetricv4` (antsRegistration's displacement-field stages) | a sampled metric (Random, Regular) with a shrink factor: a sample point (drawn on the fixed image) outside the shrunk virtual region has its derivative added at the region's linear offset of its index, another voxel's parameters (`StorePointDerivativeResult` checks nothing) | c (rule A, 2026-10-25) | none (fMRIPrep's displacement-field stages sample densely) | dropped by default (the point's value still counts); `reproduce` adds it where ITK does; named in both modes with the count | notice in the time-varying stages |
| ITK-98 | ITK `BSplineInterpolateImageFunction` | the mirror boundary is applied once: on an axis too short for the spline's support (2 voxels for orders 3 and 4, 2 or 3 for order 5) a support index stays outside the axis and the coefficient image is read outside its buffer (memory it never wrote) | a | none (fMRIPrep's images have no such axis) | the mirror repeated by default (the decomposition's whole-sample mirror, the exact continuation); `reproduce` keeps ITK's single mirror with those reads as 0; named in both modes in ResampleImage and antsApplyTransforms (2026-10-25) | notice in antsRegistration's warped outputs and the N-D resampler |
| ITK-99 | the same as ITK-97 | the same with a linear offset before or past the derivative array: written outside it (memory it does not own) | a | none | dropped in both modes, named | – |
| ITK-100 | ITK `MattesMutualInformationImageToImageMetricv4` (antsRegistration, antsAI) | the threader's joint histogram images are created at a stage's first evaluation and kept: a later level whose analysis region has one intensity (a bin size of 0) never reaches `ImageBase::SetSpacing`'s exception, which the first level gives; the bin size is used silently, the bin indices NaN or infinite and clamped, the metric 0 | e (rule B, 2026-10-25) | none (fMRIPrep's masks hold more than one intensity) | an error by default, as the first level gives, named; `reproduce` uses it as ITK does (the metric 0), named | – |
| ITK-103 | VXL's L-BFGS (`lbfgs.c`) | the line search's first stage steps from the unmodified function values where Nocedal's Fortran passes the modified ones (`FXM`, `FYM`), then rebuilds them from stale ones | c (rule D then C, 2026-11-12) | none | VXL's kept in both modes (no run of 200,000 changed); Nocedal's on request (`LbfgsGlobal::nocedal_first_stage`), named | – |
| ITK-104 | VXL's L-BFGS | `ys` reset to 0 on every call (saved in the Fortran): a caller's diagonal (`DIAGCO`) gets an infinite `1/ys` | c (rule A, 2026-11-12) | none | kept between calls; `reproduce` resets it, named | – |
| ITK-105 | VXL's L-BFGS (`write50`) | printed vectors scaled from a signed value that last exceeded the running maximum; a zero vector divided by 0 | f | none | scaled by the largest magnitude, a zero vector unscaled; `reproduce` VXL's text, named | – |
| ITK-106 | VXL's L-BFGS (`lb1_`) | the printed vectors start at the double before each array (memory it does not own) and drop the last element | a | none | the vectors; `reproduce` VXL's window with that value as 0, named | – |
| ITK-107 | VXL `vnl_inverse` (2 × 2 to 4 × 4) | a zero determinant returns an uninitialised `vnl_matrix_fixed`: memory | a | none | the zero matrix | – |
| ITK-108 | VXL `vnl_cholesky` | `rcond_` uninitialised and unset for a matrix that is not positive definite: `rcond()` and its message give memory | a | none | `None`, the message prints 0, named | – |
| ITK-109 | VXL `vnl_cholesky::determinant` (LINPACK `dpodi`) | the mantissa's loops never end when it is not finite (a non-finite factor, or a square that overflows) | a | none | the non-finite mantissa, or the square in two steps; both modes, named | – |
| ITK-110 | VXL `vnl_real_eigensystem` | `Vreal`'s columns of a complex pair are never written: memory | a | none | 0, flagged and named | – |
| ITK-111 | VXL `vnl_real_eigensystem` | after a failed `hqr2`, `D` and `V` are built from eigenvalues never found: memory | a | none | 0, named | – |
| ITK-112 | EISPACK `balanc` (`vnl_real_eigensystem`) | never returns on an infinite or NaN off-diagonal entry, or an overflowing row or column sum, in the part it balances | a | none | an error (rule B); both modes | – |
| ITK-113 | VXL `vnl_qr::solve` (LINPACK `xqrsl`) | one row whose entry is 0: the solution is never written (memory) | a | none | 0, `info` 1 | – |
| ITK-114 | VXL `vnl_brent_minimizer` (and `vnl_brent`, `vnl_powell`) | the loop can come back to a state it had been in and repeat for ever: a bracket with an infinite end where the cost is NaN or not lower, or ends whose sum overflows (an infinite midpoint, two points taking turns) | a | none | stopped at the best point (cycle detection on the loop's state), named; both modes | – |
| ITK-115 | EISPACK `pythag` (`vnl_symmetric_eigensystem`'s `tql2`) | never returns on a NaN second argument or two infinities, which a matrix with an infinite or NaN entry usually gives it (once after `tql2` reads and writes one element past its arrays) | a | none | stopped, `ierr` the eigenvalue being worked on, named; both modes | – |
| ITK-116 | LINPACK `ssvdc` and `dsvdc` (`vnl_svd<float>`, `vnl_svd<double>`) | the deflation and splitting steps do not count towards the iteration limit and can repeat for ever on a matrix with an infinite entry | a | none | stopped with `info` = m, as at the limit, named; both modes (the double SVD since 2026-11-18, track C relay 40: the official robust-registration code hangs there) | – |
| ITK-117 | VXL `vnl_real_eigensystem` | when the last eigenvalue's imaginary part is NaN (it is then taken for the first of a complex pair), V's imaginary parts are read one row past the eigenvector matrix and the conjugate is written one element past the eigenvalues | a (memory: it can crash) | none | V's imaginary parts in that column 0, `Vreal`'s column unwritten (as VNL leaves it), named; both modes | – |
| FS-71 | MINC volume_io `open_file` | a compressed input is decompressed by `system("gunzip -c <name> > <tmp>")` (then `bunzip2`) with the name unquoted: a blank or shell syntax fails, reads other files or runs commands | a | none | gzip and bzip2 in memory, a notice for a name the shell would split; never reproduced | – |
| FS-72 | MINC volume_io `mni_input_reals` | a thin-plate spline's list that reaches the end of the file after white space without its `;` is read forever | a | none | `Expected ';', found end of file.`, named | – |
| FS-73 | MINC volume_io `input_one_transform` | `Number_Dimensions = 0` divides by zero; a negative one sizes arrays negatively | a | none | an error message (rule B), named | – |
| FS-74 | MINC volume_io `input_one_transform`, `output_one_transform` | an empty `Points` list frees a pointer never set; the writer writes such a list without its `;` | a | none | a spline with no points; the writer writes the `;`, named | – |
| FS-75 | MINC volume_io `expand_filename` | a name that starts with a `$VAR` (or `~`) whose value is empty writes through a null pointer | a | none | expands to nothing, named | – |
| FS-76 | nifticlib `znzread`, `znzwrite` | a member size of 0 on a compressed file computes `0/0` | a | none | 0, named | – |
| FS-77 | nifticlib `znzread` | a compressed read that ends inside a member counts that member as read (`nmemb - remain/size`) | c (rule A, 2026-11-13) | none | the complete members; `reproduce` nifticlib's count, named | – |
| FS-78 | zlib 1.2.11 `gz_zero` (`gzseek` then `gzputc`, `gzflush`, `gzclose`) | a forward seek before the first write fills the gap with memory zlib never set instead of zeros | a | none | zeros, named; never reproduced (memory) | – |
| FS-79 | MINC volume_io `expand_filename` (and `remove_directories_from_filename`, `extract_directory`, the default suffix's extension test, grid volume names) | a backslash is an escape that is dropped and only `/` separates directories: a Windows path (`C:\Users\RUNNER~1\...`) loses its separators, so its directory, base name and extension are misread and the file beside it is not found | c (rule A, 2026-11-13) | none (FreeSurfer runs on Linux and macOS) | on Windows a backslash separates directories (`\` and a drive letter start an absolute name); elsewhere volume_io's rules; `reproduce` keeps the escape, named | – |
| FS-80 | gifticlib 1.12 label tables | colours given for some `Label`s only leave holes in the colour array (or make it short); a `Label` without a valid `Key` gets no key: the writer, the validity check and the display read memory never written | a | none | 0, named (both modes) | – |
| FS-81 | gifticlib 1.12 Base64 decoding | after skipped characters outside the alphabet, the bytes carried to the next piece of character data are taken from the wrong place | c (rule A, 2026-11-13) | none (FreeSurfer writes clean Base64) | the real remainder; `reproduce` the wrong bytes (never-written ones as 0), named | – |
| FS-82 | gifticlib 1.12 type table | `NIFTI_TYPE_FLOAT128` is 6 bytes (a `long double` takes 16): arrays are sized and decoded with 6 bytes a value | c (rule A, 2026-11-13) | none | 16; `reproduce` 6, named | – |
| FS-83 | gifticlib 1.12 ASCII decoding | the counters of a value's pieces (COMPLEX64, COMPLEX128, RGB24) persist from one array, or file, to the next: an incomplete last value shifts the next array | c (rule A, 2026-11-13) | none | reset for each `Data`; `reproduce` kept, named | – |
| FS-84 | gifticlib 1.12 metadata | an `MD` without a `Name` text is compared through a null pointer (`gifti_get_meta_value`, `gifti_add_to_meta`): a crash | a | none | no match, named (both modes) | – |
| FS-85 | gifticlib 1.12 element stack and writer | an element outside its parent (`Data`, `MatrixData`, a coordinate system outside a `DataArray`, `Name` or `Value` outside an `MD`), the end of a `Data` of an array a `DataArray` list leaves out before any array is stored, a dimension past `Dim7` or values past the data when writing: a null or out-of-range pointer (a crash or memory never written) | a | none | skipped or zeros, named (both modes) | – |
| FS-86 | gifticlib 1.12 text elements | character data (white space included) after a CDATA section or a child element inside `Name`, `Value`, `Label`, `DataSpace` or `TransformedSpace`, or inside one of them outside its parent, is written through a null pointer: `<Name> <![CDATA[x]]> </Name>` crashes | a | none | appended to the element's text (dropped where it has none), named (both modes) | – |
| FS-87 | gifticlib 1.12 messages | at verbosity 6 and 7 the `MatrixData` reader's buffer messages show the `Data` element's buffer and length, partly memory never written | f | none | the matrix buffer's; `reproduce` the `Data` buffer's (never-written bytes from zeros), named | – |
| FS-88 | expat 2.0.1 | a UTF-16 document of an odd length whose last token is cut by its odd byte (white space, a name, a literal or `]` at the end of the prolog or the content) is converted past its end: a crash or a hang | a | none | the odd byte dropped, named (both modes) | – |
| FS-89 | expat 2.0.1 `XML_GetCurrentLineNumber` | an error reported inside a multibyte character (a non-ASCII character in an XML declaration's pseudo-attribute) makes the line count step over the error position and read past the document: a crash | a | none | the lines before it, named (both modes) | – |
| FS-90 | CTN 3.0.6 conditions and objects | a condition message of 1,024 bytes or more (a long file name in it) overflows the buffer it is formatted in; a file name of 1,024 bytes or more overflows the object's copy: a crash or memory corrupted | a | none | the message kept to 256 bytes, the name to 1,023, named (both modes) | – |
| FS-91 | CTN 3.0.6 `readData` | an element of undefined length that is neither a sequence nor pixel data is read with a count of -1, which fails and is taken for complete: the element keeps a value never written, the remaining length grows by one, the value's bytes are read as the next elements (an item delimiter there ends the data set early) | c (rule A, 2026-11-13) | none on its default paths (no default path reads DICOM) | read as a sequence (delimiter tags excepted); `reproduce` CTN's reading, the value marked unread, named | – |
| FS-92 | CTN 3.0.6 `updateSpecialElements` | Bits Allocated, Pixel Representation, the file meta group's length, the transfer syntax and the Waveform Data Representation are read from their values whatever their length and representation: a shorter value, a sequence, a UID without its zero byte is read past its end, from memory never written | a | none | the bytes past the value read as zero, named (both modes) | – |
| FS-93 | CTN 3.0.6 `readFile1`, `updateSpecialElements` | a group length element shorter than 4 bytes is given the group's 4-byte length; a Waveform Data Representation longer than 16 bytes is copied into a 17-byte field: both write past their memory (a crash at the next free, often) | a | none | the value's own bytes only; 16 bytes kept; named (both modes) | – |
| FS-94 | FreeSurfer 8.2.0's copy of CTN, `swapInPlace` | the 4-byte integers (UL, SL) of big-endian data are swapped in 2-byte pairs instead of reversed: every such value read from a big-endian file is wrong | c (rule A, 2026-11-13) | none (big-endian DICOM is retired; no default path reads DICOM) | reversed; `reproduce` the pairs (`dicom::Dialect`'s switch, FreeSurfer's replica), named | – |
| FS-95 | CTN 3.0.6 `swapInPlace` | a UL or SL value of big-endian data whose length is not a multiple of 4 is swapped 4 bytes at a time past its end, its 32-bit count wrapping: a crash | a | none (FreeSurfer's copy swaps in pairs: FS-94) | whole 4-byte units reversed, the last 2 bytes swapped as a pair, named | – |
| FS-96 | CTN 3.0.6 `swapInPlace` | FD and FL values of big-endian data are left in the file's byte order: every such value read from a big-endian file is wrong | c (rule A, 2026-11-13) | none | reversed; `reproduce` left, named | – |
| FS-97 | CTN 3.0.6 `readFile1`, `readSequence` | sequences are read by recursion, one level per nesting: nesting deep enough exhausts the stack (CTN reads 2,000 levels within 8 MiB) | a | none | an error past 128 levels ("DCM Failed to read stream in readSequence"), named | – |
| FS-98 | CTN 3.0.6 `scanCompressedPixels`, `readData` | a fragment of encapsulated pixel data with an odd length (or one past the count) closes the object, and the reader then writes through the closed object: a crash | a | none | the open fails with the fragment's condition, named | – |
| FS-99 | nlohmann/json 3.2.0 `serializer::dump`, `basic_json`'s destructor | the pretty printer's 512-character indent string is doubled with spaces whenever an indent passes it (a tab indent past 512 characters becomes spaces; an indent step larger than the doubled string reads past its memory); the writer and the destructor recurse once per nesting level (a value nested deeply enough exhausts the stack) | c (rule A, 2026-11-13) for the padding; a for the rest | none (FreeSurfer writes its JSON with an indent of 4 and nests 3 levels) | the indent character kept (`reproduce`: spaces); no read past, no recursion; named | – |
| FS-271 | FreeSurfer 8.2.0 `mri_ca_register` (its command line) | an option given fewer arguments than it takes (necessarily the last argument) reads past the arguments: a crash (signal 11) where the missing argument is a number or a file read at once (`-dt`, `-T`); a missing name it only keeps prints as `(null)` | a (crash) | none (recon-all passes them all) | `mri_ca_register: option <argument> needs more arguments`, status 1 (rule B); both modes | – |
| FS-272 | FreeSurfer 8.2.0 `mri_ca_register` (its Jacobian energy) | a node's first parallelepiped inverted beyond −10 times its original volume adds 0 to the energy while the second adds 200 (the barrier's value there is larger) | c | none observed: no accepted state of FreeSurfer's runs comes near it; the step search's trial states may | kept in both modes (rule D: the replica counts the trial states) | – |
| FS-273 | FreeSurfer 8.2.0 `mri_ca_register -ri` | a 101st `-ri` writes its name past the table of 100 names, and the count's check then does not fire in the official build (the program goes on) | a (memory: written past a table) | none | `mri_ca_register: too many intensity files specified (max 100)`, status 253 (rule B); both modes | – |
| FS-274 | FreeSurfer 8.2.0 `mri_ca_register` (its renormalisation by structure alignment) | the MR intensity histogram's bins stand one unit above the values they count: the structure windows keep the values from one below their lower bound to one below their upper bound (and the top value), and the peak value checked against them and printed is one above | c | the intensity scales of every recon-all run (size: to be measured) | kept in both modes (rule D) | – |
| FS-275 | FreeSurfer 8.2.0 `mri_ca_register` (its label term) | for every white-matter-like node label other than the left cerebral white matter (2), the right cerebral white matter's class is used, left labels included; those left nodes are then skipped | c | the hippocampus/white-matter boundary of recon-all's registrations 1 to 3 (to be measured) | kept in both modes (rule D) | – |
| FS-276 | FreeSurfer 8.2.0 `mri_ca_register` (its label term) | its local classifier gives a label whose prior weights sum to 0 undefined (NaN) numbers: that class never wins, or wins every comparison when it is the first; the weights sum to 0 only with negative stored priors (a label absent at a point weighs `0.1 / t` or `1e-10`, never 0), which no trained atlas holds | c | none (recon-all's atlas never reaches it) | kept in both modes (rule D) | – |
| FS-277 | FreeSurfer 8.2.0 `mri_ca_register` (its label term) | the term's final displacement has no limit (up to the label distance, 10 voxels), although an earlier step limits it to 1 voxel | c | as FS-275 (to be measured) | kept in both modes (rule D) | – |
| FS-278 | FreeSurfer 8.2.0 `mri_ca_register` (its label term) | a node its anterior/posterior consistency check removes keeps the displacement already added to it; the manual-point exemption (`-TWM`) never applies there | c | as FS-275 (to be measured) | kept in both modes (rule D) | – |
| FS-279 | FreeSurfer 8.2.0 `mri_ca_register` (its renormalisation by structure alignment) | with several input frames, every frame's intensities are fitted against the atlas's first-frame means | c | none (recon-all passes one frame) | each frame's own means (rule A); `reproduce`: the first frame's | – |
| FS-281 | miniz 1.15 `tinfl_decompress` (`TINFL_GET_BYTE`) | with no more input to come (`MZ_FINISH`, `mz_uncompress`) a deflate stream that ends early is padded with zero bytes, decoded as the stream's: a truncated stream can be accepted with bytes it never held | b (rule B, 2026-11-13) | none (FreeSurfer inflates only through `MZ_SYNC_FLUSH`, on one DICOM path) | the stream fails where the first missing byte is needed; `reproduce` the zeros, named | – |
| FS-282 | miniz 1.15 `tinfl_decompress` | the length symbols 286, 287 and distance symbols 30, 31 (undefined by deflate) are accepted: a length of 0 copies 3 bytes and moves the output by 3 (past the buffer when fewer than 3 remain), a distance of 0 copies the byte under the cursor | b (rule B, 2026-11-13) | none | the stream fails; `reproduce` the copies within the buffer (past it: fails, named) | – |
| FS-283 | miniz 1.15 `tinfl_decompress` | a Huffman code with no codes or one code of any length is accepted, and a bit pattern without a code decodes as symbol 0, taking no bits | b (rule B, 2026-11-13) | none | decoding such a pattern fails (a single code's own pattern decodes); `reproduce` symbol 0, named | – |
| FS-284 | miniz 1.15 `mz_inflate` (its dictionary) | through the 32 KiB dictionary, a distance farther back than the output so far reads dictionary memory never written | a | none | the stream fails; `reproduce` zeros, named | – |
| FS-285 | FreeSurfer 8.2.0 `readVolGeom` (the volume-geometry block of linear transforms and surfaces) | a line whose first word has 64 bytes or more is written past FreeSurfer's buffer for it | a (memory: no effect observed in the official build) | none known (FreeSurfer writes the block with the eight usual keys) | the word read whole, named | – |
| FS-286 | FreeSurfer 8.2.0 `readVolGeom` | a line whose second word (normally `=`) has 2 bytes or more is written past its 2-byte buffer: the official build then compares the second word's bytes from its third on with the keys (`valid == 1` is not recognised) | a (memory, deterministic in the official build) | none known | the first word compared (rule A); `reproduce` the official build's comparison, named | – |
| FS-287 | FreeSurfer 8.2.0 `readVolGeom` | a blank line inside the block counts as a repeat of the line before it and takes one of the block's eight places: the block's last line (the centre, `cras`) is not read and the line after the block is | c (rule A, 2026-11-13) | none known (only hand-edited blocks have blank lines) | a blank line neither counts nor is read; `reproduce` counts it, named | – |
| FS-288 | FreeSurfer 8.2.0 `readVolGeom` | a blank first line compares memory never written with the block's keys | a (memory) | none known | no key in both modes, named | – |
| FS-289 | FreeSurfer 8.2.0 `mri.cpp`'s voxel operations (`MRIsubtract`, `MRIadd`, `MRIscalarMulFrame`, `MRIvalRangeFrame`, `MRIextractInto`, ...) | a second volume or destination smaller than the first (or a frame the volume does not have) is read and written at other voxels of its buffer | c (rule A, 2026-11-13) | none known | reads 0 and writes nothing outside the volume; `reproduce` FreeSurfer's other voxels, named | – |
| FS-290 | FreeSurfer 8.2.0 `mri.cpp`'s voxel operations | the same operations read and write memory outside such a volume (a crash or memory corruption) | a (memory, crash) | none known | reads 0 and writes nothing in both modes, named | – |
| FS-291 | FreeSurfer 8.2.0 `MRIinvertContrast`, `MRIscaleAndMultiply` | written for byte volumes, they take the first bytes of each row of a volume of another type as byte voxels | c (rule B, 2026-11-13) | none known | an error for another type; `reproduce` the bytes, named | – |
| FS-292 | FreeSurfer 8.2.0 `MRIdivide` (three byte volumes) | after a voxel whose divisor is 0, the first volume and the destination do not move on: the rest of the row is divided with the wrong voxels and written one place early | c (rule A, 2026-11-13) | none known | every voxel divided in place; `reproduce` the shifted row, named | – |
| FS-293 | FreeSurfer 8.2.0 `MRIextractInto` | a destination of another type than the source is freed, while the caller still holds it | a (memory: use after free) | none known | the error and `NULL`, the destination kept, in both modes, named | – |
| FS-294 | FreeSurfer 8.2.0 `MRIextractInto` | a start at or past the source's extent gives rows of a negative length, copied as a size near 2^64: a crash, or nothing copied, depending on the C library | a (crash) | none known | the program ends with an error in both modes, named | – |
| FS-295 | FreeSurfer 8.2.0 `MRIextractInto` | a new volume's start and end positions (`xstart`, `xend` and the others) use the voxel sizes truncated to integers: 0 for sub-millimetre voxels, 1 for 1.5 mm | c (rule A, 2026-11-13) | none known (these legacy fields) | the voxel sizes as they are (a whole-number size: FreeSurfer's integer product, its signed zeros too); `reproduce` truncated, named | – |
| FS-296 | FreeSurfer 8.2.0 `MRIscalarMulFrame` | a NaN product stored into a byte volume by C's conversion, undefined for NaN | a (D13's undefined conversion) | none known | 0 in both modes (the official build's value too), named | – |
| FS-297 | FreeSurfer 8.2.0 `MRIextractInto` (64-bit integer volumes) | each row of the box is copied from half its first column in the source to half its first column in the destination: voxels from the wrong place, half voxels included | c (rule A, 2026-11-13) | none known (no reached program extracts long volumes) | rows copied from their columns; `reproduce` the half-column copy, named | – |
| FS-298 | FreeSurfer 8.2.0 the trilinear, cubic and sinc samplers (`MRIsampleVolume` and the others; 64-bit integer volumes) | a volume of 64-bit integers is sampled as 32-bit integers at the voxel's index: halves of other voxels | c (rule A, 2026-11-13) | none known (no reached program samples long volumes) | the voxels sampled; `reproduce` the halves, named where they differ | – |
| FS-299 | FreeSurfer 8.2.0 `MRIcubicSampleVolume` (`SAMPLE_CUBIC`) | the weighted sum is divided by the number of points added (64 inside the volume) where the weights sum to 8: a constant volume samples to an eighth of its value | c (rule A, 2026-11-13) | none known (no default path samples cubically) | divided by 8, as `MRIcubicSampleVolumeFrame` and FreeSurfer 7 do; `reproduce` by the count, named | – |
| FS-300 | FreeSurfer 8.2.0 `MRIcubicSampleVolumeFrame` | near the volume's edge the window's points outside the volume are added without having been read (memory contents) | a (memory) | none known | those points 0 in both modes (the source's comment: "accept zeroes for the border expansion"), named | – |
| FS-301 | FreeSurfer 8.2.0 `MRItranslate`, `MRIrotate_I`, `MRIrotateX_I`, `MRIrotateY_I`, `MRIrotateZ_I` | each sample is written as a byte at the voxel's byte place whatever the volume's type: another type gets bytes inside its voxels | c (rule A, 2026-11-13) | none known (`mri_em_register`'s, `mri_linear_register`'s and `mri_average`'s optional starting moves on byte volumes are not affected) | the sample stored with the volume's own conversion; `reproduce` the bytes, named | – |
| FS-302 | FreeSurfer 8.2.0 `MRIsincSampleVolume`, `MRIsincSampleVolumeFrame` | a half-width whose window holds more than 128 voxels on an axis writes past the weight arrays | a (crash: memory corruption) | none known (FreeSurfer's callers use 5) | an error in both modes, named | – |
| FS-303 | FreeSurfer 8.2.0 `MRItranslate`, `MRIrotate_I` | on a volume type the trilinear sampler refuses, each stored sample is a value never set (memory contents) or the sample before | a (memory) | none known | 0 for the value never set in both modes, named | – |
| FS-304 | FreeSurfer 8.2.0 `MRIrotateX_I`, `MRIrotateY_I`, `MRIrotateZ_I` | an angle whose rotation cannot be inverted (NaN, infinite) crashes after `MRIrotate_I`'s error | a (crash) | none known | an error in both modes, named | – |
| FS-305 | FreeSurfer 8.2.0 `MRIfindApproximateSkullBoundingBox` | a volume whose centre of mass is not a number (infinite voxels) walks about two billion voxels outside the volume and, when its first box is narrow, never returns | a (crash: a hang) | none known (brain volumes have finite voxels) | an error in both modes, named | – |
| FS-306 | FreeSurfer 8.2.0 `TransformFileNameType` (`LTAreadEx`) | a transform file name of 500 bytes or more overflows the buffer it is classified in | a (memory) | none known | the whole name classified in both modes, named | – |
| FS-307 | FreeSurfer 8.2.0 `ltaMNIreadEx` (`.xfm`) | a file whose last line starts with % after a second % comment line is read forever | a (crash: a hang) | none known | an error in both modes, named | – |
| FS-308 | FreeSurfer 8.2.0 `ltaReadFileEx` (`.lta`) | first two lines that are not `type = <n>` and `nxforms = <n>` leave the type or the number of transforms as memory contents | a (memory) | none known (FreeSurfer writes both lines) | 0 in both modes, named | – |
| FS-309 | FreeSurfer 8.2.0 `ltaReadFileEx` (`.lta`) | a file of one line crashes (its missing second line is scanned) | a (crash) | none known | an error in both modes, named | – |
| FS-310 | FreeSurfer 8.2.0 `mincFindVolume` (`.xfm`) | a `%Generated by` comment whose last word contains `src` or `dst` crashes (the word after it is taken) | a (crash) | none known (FreeSurfer writes `src <volume> dst <volume>`) | an error in both modes, named | – |
| FS-311 | FreeSurfer 8.2.0 the segmentation functions (`MRIlrswapAseg`, `MRIlrswapSeg`, `MRIfixAsegWithRibbon`, `MRIoneHotEncode`, `SupraTentorialVolCorrection`, `CorticalGMVolCorrection`) | a voxel value or label-list entry that is NaN or beyond the 32-bit integer range becomes the label -2147483648 | a (undefined conversion; rule A, 2026-11-13) | none known (segmentations hold whole labels) | NaN 0, the rest saturated, named; `reproduce` -2147483648 | – |
| FS-312 | FreeSurfer 8.2.0 `SupraTentorialVolCorrection`, `CorticalGMVolCorrection` | each thalamus voxel (outside the pial surface, resp. in the ribbon) is counted twice: the thalamus labels are tested twice | c (rule A, 2026-11-13) | `ReadCachedBrainVolumeStats` without a cache (`mri_segstats`, `mris_anatomical_stats`) computes the supratentorial volume this way; recon-all's `mri_brainvol_stats` writes the cache with another function first | counted once, named; `reproduce` twice | – |
| FS-313 | FreeSurfer 8.2.0 `CorticalGMVolCorrection` | the left vessel label's voxels in the ribbon are subtracted from the cortical volume, the right vessel label's are not | c (rule A, 2026-11-13) | as FS-312 | both subtracted, named; `reproduce` the left only | – |
| FS-314 | FreeSurfer 8.2.0 `ReadCachedBrainVolumeStats` (`stats/brainvol.stats`) | a line that names a measure, holds no number and ends in white space aborts the program (`std::length_error`) | a (crash) | none known (FreeSurfer writes a number on each line) | no number from that line (the stat then missing: the program's own error), named; an error under `reproduce` | – |
| FS-315 | FreeSurfer 8.2.0 `MRIlrswapSeg` | label lists with fewer numbers than rows are read past their end | a (memory) | none known (`mri_convert`'s lists are one column) | an error in both modes, named | – |
| FS-316 | FreeSurfer 8.2.0 `MRIfillFG` (the flood fill of a byte volume) | a seed row or slice at or past the volume's height or depth is clamped to the volume's width minus one | c | none known (recon-all's callers seed inside the volume) | clamped to the height or depth minus one (rule A, 2026-11-13), named; `reproduce` FreeSurfer's clamp | – |
| FS-317 | FreeSurfer 8.2.0 `MRIdownsampleN`, `MRIchangeType` | a number beyond the 32-bit integer range, or NaN, converted to an integer (the extent, the windows, the histogram's bins and counts) gives -2147483648 (undefined in C) | a (undefined behaviour) | none known (finite factors; rescaled volumes' bins in range) | clamped, NaN 0 (D13, 2026-11-13), named; `reproduce` -2147483648; a downsampling factor of 0, -0 or NaN, or one that puts an extent beyond the range, refused with a clear error by default (rule B, 2026-11-18), `reproduce` FreeSurfer's allocation errors | – |
| FS-318 | FreeSurfer 8.2.0 `MRImeanFrameThresh` | the mean of a frame's voxels above a threshold is frame 0's whatever the frame asked for | c | none known (the reached callers ask for frame 0) | the frame asked for (rule A, 2026-11-13), named; `reproduce` frame 0 | – |
| FS-319 | FreeSurfer 8.2.0 `MRIupsampleNConserve` | upsampling with the sum conserved goes on with no volume when its change to floats fails, and would crash; no input makes that change fail (its clipping fractions are 0) | a (latent crash: no input reaches it) | none known | a guard in both modes (the program ends with an error); unreachable (spec §25) | – |
| FS-320 | FreeSurfer 8.2.0 `MRIinterpolateIntoVolume(Frame)` (trilinear splatting) | each corner's rounded share is added to an integer voxel in its own type: a sum beyond the type's range wraps around (bytes, shorts, unsigned shorts, 32-bit integers) | c | none known | the sum clamped to the type's range (rule A, 2026-11-13), named; `reproduce` wraps | – |
| FS-321 | FreeSurfer 8.2.0 `MRIinterpolateIntoVolume(Frame)` | a volume of 64-bit integers is added into as 32-bit integers at the voxel's index: halves of other voxels change | c | none known (recon-all's volumes are bytes, shorts, ints and floats) | added into the voxel (rule A, 2026-11-13), named; `reproduce` FreeSurfer's halves | – |
| FS-322 | FreeSurfer 8.2.0 `MRIsampleVolumeDerivative(Scale)`, `MRIsampleVolumeGradient(Frame)` | a sample the trilinear sampler refuses (an RGB or complex volume, a point that is not whole) leaves a value never written | a (memory: never written) | none known | 0 in both modes, named | – |
| FS-323 | FreeSurfer 8.2.0 `MRIneighbors*` | a voxel more than 500 voxels outside the volume reads the boundary index tables past their ends | a (out of bounds) | none known | an error in both modes, named | – |
| FS-324 | FreeSurfer 8.2.0 `MRIsampleVolumeDerivativeScale` | a sigma at least 2^1023 (twice it is +infinity) or +infinity: never returns | a (hang) | none known | an error in both modes, named | – |
| FS-325 | FreeSurfer 8.2.0 `MRIlinearTransformInterp` | where a sample fails (sinc sampling at a point that is not whole, a type the trilinear sampler refuses) the voxel gets the last sample that succeeded; before the first, a value never written | a (memory: never written) | none known (recon-all's calls use nearest or trilinear on supported types) | 0 before the first sample in both modes, named; the repeated value kept (FreeSurfer prints an error for each failure) | – |
| FS-326 | FreeSurfer 8.2.0 `MRIresampleFill`/`MRIresample` with `SAMPLE_VOTE` | each label's votes for a voxel are counted in a byte, which stops at 255: a label with more votes ties with one of 255 and the lower label wins | c | none known (recon-all does not vote) | every vote counted (rule A, 2026-11-13), named; `reproduce` stops at 255 | – |
| FS-327 | FreeSurfer 8.2.0 `MRIresampleFill`/`MRIresample` with `SAMPLE_VOTE` | a template whose orientation is unknown (no good RAS, no principal slice direction) or whose matrix does not invert: FreeSurfer writes through the NULL matrix and crashes | a (crash) | none known | both modes: after the template's own matrix error, `MRIresampleFill: no matrix from the template to the source for the vote`, no volume | – |
| FS-328 | FreeSurfer 8.2.0 `MRIresampleFill`/`MRIresample` | a volume of 64-bit integers (long) is written as 32-bit integers at the voxel's index: halves of other voxels change | c | none known (recon-all's volumes are bytes, shorts, ints and floats) | the voxel written (rule A, 2026-11-13), named; `reproduce` FreeSurfer's halves | – |
| FS-329 | FreeSurfer 8.2.0 `MRIstats`, `MRIprintStats` | the statistics of a volume of 64-bit integers (long) read 32-bit integers at the voxels' indices: halves of the first voxels instead of the voxels | c | none known (recon-all's volumes are bytes, shorts, ints and floats) | the voxels read (rule A, 2026-11-13), named; `reproduce` FreeSurfer's halves | – |
| FS-330 | FreeSurfer 8.2.0 `MRIprintStats` | the printed statistics of a volume without voxels, or of a type the statistics do not read (bitmap, tensor, RGB, complex), are values never written | a (memory: never written) | none known | 0 in both modes, named | – |
| FS-461 | FreeSurfer 8.2.0 `MRIreplaceValues`, `MRIreplaceValuesUchar` | in a byte volume the value is replaced in frame 0 only; the other frames of a new or other destination are not written | c | none known (single-frame byte volumes on recon-all's paths) | every frame (rule A, 2026-11-13), named; `reproduce` frame 0 only | – |
| FS-462 | FreeSurfer 8.2.0 `MRIcalcCRASforSampledVolume` | the centre of a volume sampled by a whole factor divides by the sampled volume's extent: an extent of 0 ends the program | a (crash) | none known | an error in both modes, named | – |
| FS-463 | FreeSurfer 8.2.0 `MRIcheckOrientationString`, `MRIorientationStringToDircos` | three characters are read from an orientation string of fewer than two, past its end | a (memory) | none known (the strings come from command lines and headers of three letters) | the places past the end taken as the string's end in both modes, named | – |
| FS-464 | FreeSurfer 8.2.0 `MRIsetVoxelToRasXform` | a voxel-to-RAS matrix smaller than 3 x 4 is read past its elements | a (memory) | none known (callers pass 4 x 4 matrices) | an error in both modes, named | – |
| FS-465 | FreeSurfer 8.2.0 `MRItoImage`, `MRItoImageView`, `ImageToMRI` | a given image smaller than the slice (or of a narrower pixel format), or an image holding fewer frames or pixels than its header counts, is written or read past its pixels | a (memory) | none known (the 2-D image helpers serve mri_em_register's diagnostic views) | only the pixels written and read (0 outside) in both modes, named | – |
| FS-466 | FreeSurfer 8.2.0 `ImageToMRI` | an RGB image's frames after the first are read one byte per pixel from the start instead of three: they overlap the first frame | c | none known (multi-frame RGB images are not on recon-all's paths) | each frame's own pixels (rule A, 2026-11-13), named; `reproduce` FreeSurfer's | – |
| FS-467 | FreeSurfer 8.2.0 `MRIsmoothParcellation` | the neighbours' labels are counted in an array indexed by the label: a negative label is counted outside the array | a (memory) | none known (parcellation labels are not negative) | a negative label counted in a bin of its own in both modes, named | – |
| FS-468 | FreeSurfer 8.2.0 `MRIclipBrightWM` | every voxel is stored through a byte: a value below 0 or above 255, or NaN, becomes the low byte of its 32-bit truncation (0 for NaN and beyond the 32-bit range) | a (undefined conversion) | none known (recon-all's T1 volume is bytes) | clamped to [0, 255], NaN 0 (the D13 rule for undefined conversions), named; `reproduce` x86-64's byte | – |
| FS-469 | FreeSurfer 8.2.0 `MRIvoxelsInLabelWithPartialVolumeEffects` | a voxel on the label's border whose own label is negative or not below the label limit is weighed with a mean taken from memory contents | a (memory) | none known (mri_segstats passes the largest label plus one; labels are not negative) | that label's mean over the voxel's 15 x 15 x 15 window in both modes, named | – |
| FS-470 | FreeSurfer 8.2.0 `MRIvoxelsInLabelWithPartialVolumeEffects` | without an intensity volume, the first border voxel weighed is read from no volume: the program crashes | a (crash) | none known (callers pass the partial-volume intensities) | an error in both modes, named | – |
| FS-471 | FreeSurfer 8.2.0 `MRIvoxelsInLabelWithPartialVolumeEffects` | a negative label limit, or a very large one (from about 699,000 labels with Linux's default 8 MiB stack), crashes the program | a (crash) | none known (segmentations with label values that large are rare) | a negative limit an error in both modes; a large one counted (no tables of its size), named | – |
| FS-472 | FreeSurfer 8.2.0 `MRIconst`, `MRInormalizeSequence` | a value stored into a byte, short or unsigned short volume through an integer keeps the integer's low bits: past the type's range it wraps | c | none known | clamped to the type's range (rule A, 2026-11-14), named; `reproduce` the low bits | – |
| FS-473 | FreeSurfer 8.2.0 `MRIreverseSliceOrder` | b-value or b-vector tables of fewer rows than frames are copied past their rows | a (memory; a crash) | none known (the tables hold a row per frame) | those entries left 0 in both modes, named | – |
| FS-474 | FreeSurfer 8.2.0 `MRIorderIndices` | the order of voxels by value keeps each voxel's coordinates and value in bytes: a coordinate past 255 wraps, a value outside 0 to 255 or NaN becomes the low byte of its 32-bit truncation | c | none known (its callers order byte volumes of up to 256 voxels a side) | whole coordinates and values clamped to 0 to 255, NaN 0 (rule A, 2026-11-14), named; `reproduce` the bytes | – |
| FS-475 | FreeSurfer 8.2.0 `MRIcomputeVolumeFractions` | a voxel of label 0 is counted into the frame before the first (labels are frame plus 1): reads and writes outside the volume | a (memory; a crash) | none known (its callers' segmentations hold label 0 outside the brain: their runs would crash or write memory) | label 0 left out in both modes, named | – |
| FS-476 | FreeSurfer 8.2.0 `MRIcomputeVolumeFractions` | the second pass (target voxels no segmentation voxel reached) never marks the last label | c | none known | the last label marked too (rule A, 2026-11-14), named; `reproduce` FreeSurfer's | – |
| FS-477 | FreeSurfer 8.2.0 `MRIapplyDiffVect` | a column, row or slice equal to the volume's extent passes the bounds check and is written past the volume | c | none known (the lists come from MRIdiff2Vect of the same volumes) | out of bounds (the message and NULL) (rule A, 2026-11-14), named; `reproduce` the write | – |
| FS-478 | FreeSurfer 8.2.0 `MRIapplyDiffVect` | applied in place, the volume loses its colour table, with the error 'CTABdeepCopy: ct was NULL' | c | none known | the colour table kept (rule A, 2026-11-14), named; `reproduce` FreeSurfer's | – |
| FS-479 | FreeSurfer 8.2.0 `MRIestimateTIV` | a transform file without a linear transform is read for its first one: the program crashes | a (crash) | none known (the Talairach transforms hold one) | an error in both modes, named | – |
| FS-480 | FreeSurfer 8.2.0 `MRIvote` | told to exclude zeros, the vote still takes a last run of zeros when it is the longest | c | none known | zeros excluded from the last run too (rule A, 2026-11-14), named; `reproduce` FreeSurfer's | – |
| FS-481 | FreeSurfer 8.2.0 `mri_reshape` | a volume of 64-bit integers is reshaped as 32-bit integers at the voxels' indices: halves of the first voxels, the rest left 0 | c | none known (recon-all's volumes are bytes, shorts, ints and floats) | the whole voxels (rule A, 2026-11-14), named; `reproduce` FreeSurfer's halves | – |
| FS-482 | FreeSurfer 8.2.0 `MRIvol2VolVSM` | with a voxel-shift map of a type the trilinear sampler refuses (RGB, complex), the shift is the last value written, at the first such voxel a value never written | a (memory: never written) | none known (shift maps are float volumes) | 0 there in both modes, named | – |
| FS-483 | FreeSurfer 8.2.0 `MRIcovarianceMatrix`, `MRIpca` | with a mask, the voxels whose mask value is above 0.5 are counted but those not below 0.5 are summed: a mask voxel of exactly 0.5 (or NaN) enters the sums and not the count | c | none known (mri_glmfit's masks are binary) | the count takes the voxels the sums use (rule A, 2026-11-14), named; `reproduce` FreeSurfer's count | – |
| FS-484 | FreeSurfer 8.2.0 `MRIpca` | the PCA of a volume without frames crashes in the singular value decomposition of its empty covariance | a (crash) | none known | an error in both modes, named | – |
| FS-485 | FreeSurfer 8.2.0 `MRIvoxelDirection` | within half a window of the volume's last column, row or slice, the window stops at the face but is read back as a full cube: gradients pair with the wrong offsets and the last entries were never written | a (memory: never written) | possible (mri_segment's direction test at voxels near the volume's far faces, which are background in recon-all's volumes) | the window not cut (the index tables clamp it, as on the near faces) (rule A, 2026-11-14), named; `reproduce` FreeSurfer's pairing with 0 for the entries never written | – |
| FS-486 | FreeSurfer 8.2.0 `MRIvoxelGradientDir2ndDerivative` | a volume whose type the trilinear sampler refuses: thought to subtract a sample never written | – (a until 2026-11-23) | none | withdrawn 2026-11-23: the first sample, the nearest one, always sets the value (0 for such a type), so every sample is written; not a defect | – |
| FS-487 | FreeSurfer 8.2.0 `MRIvoxelToTalairachEx`, `MRIvoxelToTalairachVoxelEx`, `MRItalairachToVoxelEx`, `MRItalairachVoxelToVoxelEx`, `MvoxelFromTalairach` | a point through a matrix that could not be made without ending the program (a transform matrix that is not 4 x 4: the product's size error returns none; a singular matrix ends the program in the products instead) dereferences `NULL`; the Talairach-to-voxel matrix of a transform array that holds no transform reads the first transform past the array | a (crash; memory contents) | none known (recon-all's Talairach transforms hold one invertible transform) | the point: an error in both modes; the empty array: no matrix in both modes (what FreeSurfer's read gave on the probe's runs), named | – |
| FS-488 | FreeSurfer 8.2.0 `MRIfromTalairachEx` | without a target volume it uses the target before its own check | a (crash) | none known | that check's error in both modes, named | – |
| FS-489 | FreeSurfer 8.2.0 `MRImatchSegs` | made in the segmentation itself (documented as possible), each voxel is cleared before its label is read: every voxel is matched as label 0 | c | none known (FreeSurfer's callers pass another mask) | the label read first (rule A, 2026-11-14), named; `reproduce` FreeSurfer's order | – |
| FS-490 | FreeSurfer 8.2.0 `HISTOseg` | with a bin count of 0 (`bmax = bmin - bdelta`) each matching voxel is counted in the bin before the first | a (memory) | none known | counted nowhere in both modes, named | – |
| FS-491 | FreeSurfer 8.2.0 `MRIconformedTemplate` (mri_convert's `--conform-dc`) | keeping the direction cosines of a volume whose orientation has no left-right, inferior-superior or anterior-posterior axis (cosines not good, or two axes along one direction) reads a voxel size and a field of view past their arrays | a (memory) | none known (scanner volumes have the three axes) | an error by default, named; `reproduce` takes the two values as 0, which gives FreeSurfer's end (the template's matrix has a zero column whatever was read, so the program always ends in the product: `MatrixMultiplyD(): m2 is null`) | – |
| FS-492 | FreeSurfer 8.2.0 `MRIconformedTemplate` | the fields of view (voxels times size) are 32-bit integers: beyond the range or NaN they become -2147483648 and their difference wraps around | c | none known | clamped and exact (rule A, 2026-11-14), named; `reproduce` FreeSurfer's | – |
| FS-493 | FreeSurfer 8.2.0 `MRIerodeSegmentation`, `MRIdilateSegmentation` | an erosion count below 1, or a dilation count of 0 or below -1, never ends (the count is lowered until it reaches 1) | a (hang) | none known (callers pass 1 or more, or -1) | an error in both modes, named | – |
| FS-494 | FreeSurfer 8.2.0 `MRIthresholdMask` | on byte volumes a replacement value beyond 0 to 255, or NaN, is stored as the low byte of its truncation to a 32-bit integer (300 as 44, -1 as 255) | c | none known | clamped to 0..255, NaN to 0 (rule A, 2026-11-14), named; `reproduce` FreeSurfer's | – |
| FS-495 | FreeSurfer 8.2.0 `MRIpercentThresh` | a percentage that rounds to the end of the sorted values or past it (0 %, or a mask that leaves room in the list) returns 0 from the list's unused part, not the largest value | c | none known (callers use percentages below 100) | the largest value (rule A, 2026-11-14), named; `reproduce` 0 | – |
| FS-496 | FreeSurfer 8.2.0 `MRIpercentThresh` | a percentage that rounds past the list's allocation, below 0, or NaN reads memory it does not own | a (memory) | none known | the largest value (0 for no values) by default, named; `reproduce` 0 | – |
| FS-497 | FreeSurfer 8.2.0 `MRIdilateSegmentation` | dilating until nothing changes (`-1`) never ends when a step's new labels do not reach the next step's copy (a complex volume, of whose rows the copy holds only the first `width` bytes, an eighth of a float complex row, FS-161) | a (hang) | none known (segmentations are not complex) | an error in both modes, named | – |
| FS-498 | FreeSurfer 8.2.0 `MRIhistogram`, `MRIhistogramLabelRegion`, the region histogram of bytes (`MRIhistogramRegion`, `MRIhistoSegment`) | a voxel whose bin falls outside the histogram (a NaN voxel, a NaN bin size of a constant volume or region, a rounding past the last bin) is counted in memory the histogram does not own, or crashes | a (memory, crash) | none known (recon-all's histograms are of finite byte volumes) | the bin kept inside the histogram, as the other branches keep it (rule A, 2026-11-14), named; `reproduce` counts it where FreeSurfer does inside the allocation, nowhere otherwise | – |
| FS-499 | FreeSurfer 8.2.0 `MRIgetEqualizeHisto`, `MRIhistoEqualize` | the equalisation indexes the volume's histogram by intensity: a negative low limit, a volume whose minimum is not 0 or a high limit beyond the bins reads and writes past the histograms (heap corruption: `free(): corrupted unsorted chunks`) | a (memory) | none known (byte volumes from 0 to 255) | reads 0 and writes dropped in both modes, named | – |
| FS-500 | FreeSurfer 8.2.0 `MRIgetEqualizeHisto` | the bin values from the low to the high limit are set in the volume's histogram, freed right after, not in the result (left 0 or the given histogram's) | c | none (callers read the counts) | set in the result (rule A, 2026-11-14), named; `reproduce` FreeSurfer's | – |
| FS-501 | FreeSurfer 8.2.0 `MRIhistoSegment` | a volume of integers or longs has no region histogram and the smoothing of none crashes; a window whose range needs 2^31 bins or more crashes in the histogram's clearing | a (crash) | none known (byte volumes) | an error in both modes, named | – |
| FS-502 | FreeSurfer 8.2.0 `MRIhistoSegment` | a gray-matter limit below -1 never ends once both peaks are found (the white-matter peak takes the gray-matter one, and the search comes back to the same peak, or finds none: -1, still above the limit) | a (hang) | none known (callers pass positive limits) | an error in both modes, named | – |
| FS-503 | FreeSurfer 8.2.0 `MRIhistogramRegionWithThreshold` (`MRIhistogramVoxel`) | with several OpenMP threads the per-thread histograms of fractional sample weights are summed: the counts depend on the thread count | b | none known | one thread's order in both modes | – |
| FS-504 | FreeSurfer 8.2.0 `LTAconcat`, `LTAreduce`, `LTAmriIsSource`, `LTAmriIsTarget`, `LTAprint`, `LTAchangeType` (its diagnostic print), `MRIaseg2volMU`; since relay 34 also `LTAwriteEx`'s writers, `LTAtransformAtPoint`, `LTAvoxelTransformToCoronalRasTransform`, `DevolveXFMWithSubjectsDir`, `LTAmat2RotMat`, `RMSregDiffMJ` | no transform array, an array without transforms, or a transform without a 4 x 4 matrix, where one is read: memory not owned is read, or the program crashes | a (memory, crash) | none known (recon-all's arrays hold one transform) | an error in both modes, named | – |
| FS-505 | FreeSurfer 8.2.0 `LTAfillInverse` (and every function that calls it) | an inverse transform without a matrix: its inverse is computed and lost, the inverse stays without a matrix | c | none known (arrays are allocated with matrices) | the inverse kept (rule A, 2026-11-14), named; `reproduce` FreeSurfer's | – |
| FS-506 | FreeSurfer 8.2.0 `LTAchangeType` (physical voxels to RAS, and to tkregister and FSL through it) | the physical-voxel matrix is converted as if it were RAS to RAS and scaled afterwards: the result is not the RAS-to-RAS transform | c | none known (no recon-all or fMRIPrep step converts physical-voxel arrays) | the physical-voxel matrix scaled to voxels, then made RAS to RAS (rule A, 2026-11-14), named; `reproduce` FreeSurfer's | – |
| FS-507 | FreeSurfer 8.2.0 `LTAchangeType` (tkregister to RAS, and to voxels through it) | an array of several transforms: the first is converted once per transform, the others not at all | c | none known (tkregister arrays hold one transform) | each transform converted once (rule A, 2026-11-14), named; `reproduce` FreeSurfer's | – |
| FS-508 | FreeSurfer 8.2.0 `LTAchangeType` (to or from FSL's type) | FSL's conversion gives no matrix (a product that cannot be inverted): the transform's matrix is freed and used afterwards | a (memory) | none known | an error in both modes, named | – |
| FS-509 | FreeSurfer 8.2.0 `MRIaseg2vol` with a colour table (`MRIaseg2volMU`) | the tissue-type vote reads the table at a label it does not hold (crash), and tissue types of 100 or more, more than 100 tissue types or more than 1,000 labels in one voxel go past its arrays | a (memory, crash) | none known (FreeSurfer's colour tables hold every label with tissue types 0 to 6) | an error in both modes, named | – |
| FS-510 | FreeSurfer 8.2.0 `MRIaseg2vol` with a colour table | the "no clear winner" test reads the share of the voxel's highest label instead of the label with the most hits: a label with half or more of a voxel can lose to the tissue-type vote | c | none known (the colour-table vote is optional; not measured on recon-all's paths) | the most-hit label's share tested (rule A, 2026-11-14), named; `reproduce` FreeSurfer's | – |
| FS-511 | FreeSurfer 8.2.0 `MRIapplySpmWarp` | a sample that fails (a trilinear sample of a volume type it cannot read) before any succeeded stores a value never written | a (memory) | none known | 0 in both modes, named | – |
| FS-512 | FreeSurfer 8.2.0 `MRIzconcat` | copies as many rows as the volumes have columns: rows past the width stay 0; where the width is larger it reads and writes rows the volumes do not have | c | none known (square slices) | every row copied (rule A, 2026-11-14), named; `reproduce` FreeSurfer's rows | – |
| FS-513 | FreeSurfer 8.2.0 `MRIshiftDim` | shifts along rows or slices wrap and drop by the number of columns instead of the axis's own extent | c | none known | the axis's extent (rule A, 2026-11-14), named; `reproduce` FreeSurfer's | – |
| FS-514 | FreeSurfer 8.2.0 `LabelAmygalaCortalJunction` | with several threads, a cortex voxel next to a left and a right amygdala voxel takes whichever label is written last | b | none known (the two amygdalae are far apart) | voxel order (one thread's) in both modes, named | – |
| FS-515 | FreeSurfer 8.2.0 `MRIcropAroundRAS` | a volume whose orientation names an axis twice, or is unknown, crops to a field of view never set | a (memory) | none known | an error by default; `reproduce` FreeSurfer's fields of view with the unset one 0, named | – |
| FS-516 | FreeSurfer 8.2.0 `MRIcropAroundRAS` (with an LTA) | the LTA's direction is decided backwards: inverted when the volume is its destination, used as it is when the volume is neither end, refused only when it is both; the comparison reads the volume's validity flag, which no volume sets | c | none known (`mri_vol2vol`-like crops around a point) | inverted when the volume is the source only, refused when it is neither end, the volume compared as valid (rule A, 2026-11-14), named; `reproduce` FreeSurfer's decision | – |
| FS-517 | FreeSurfer 8.2.0 `MRIcropAroundCRS` (`MRIcropAroundRAS`) | a centre that is not a number or too far away, with a field of view whose last voxel lies beyond the int range or at its maximum: the crop's limits or its loop counter overflow `int`; as the official build compiles it, the crop crashes or returns a volume holding none of the volume's voxels, by axis | a (crash) | none known | an error in both modes after the lines FreeSurfer prints first, named | – |
| FS-518 | NrrdIO r3991 (Teem 1.9.0) `enumsNrrd.c` (`nrrdSpace`'s spellings) | a missing comma joins two space names: `3D-left-handed` and `3Drighthanded` are not recognised (the read fails), `3D-right-handed-time` reads as `3D-left-handed`, `3D-left-handed-time` as `3D-right-handed-time` | c | none (fMRIPrep and recon-all read no NRRD) | the names as intended (rule A, 2026-11-14), named; `reproduce` NrrdIO's table | – |
| FS-519 | NrrdIO r3991 `_nrrdReadNrrdParse_kinds` | `kinds: none` resets the axis's centering instead of its kind | c | none | the kind reset (rule A, 2026-11-14), named; `reproduce` NrrdIO's | – |
| FS-520 | NrrdIO r3991 `nrrdKindSize` (the check after reading) | an axis of kind `3-gradient` ends the program after its data are read: `nrrdKindSize: PANIC: nrrdKind 20 not implemented!`, exit status 1 | a (exit) | none | 3 samples, as the other 3-component kinds (rule A, 2026-11-14), named; `reproduce` the exit (`LoadError::Exit`) | – |
| FS-761 | NrrdIO r3991 `airOneLinify` (every comment) | a comment holding a character that is neither printable nor white space (a control character, any byte of 0x80 or above: UTF-8 text) never returns | a (hang) | none | the characters removed (the routine's intent), named; `reproduce` an error | – |
| FS-762 | NrrdIO r3991 (its messages: `sprintf` into 257-byte buffers) | a message longer than 256 bytes (a long file name, header line or value) overflows its buffer: FreeSurfer's build aborts | a (crash) | none | the message whole in both modes, named | – |
| FS-763 | NrrdIO r3991 `airOneLine` | a last line that ends at the end of the file without a newline is dropped: a detached header ending in its data file line reads as having none | c | none | the line read (rule A, 2026-11-14), named; `reproduce` dropped | – |
| FS-764 | NrrdIO r3991 `_nrrdFieldCheckSpaceInfo` | the message for a space dimension beyond 8 shows the array's dimension | f | none | the space dimension (rule A, 2026-11-14), named; `reproduce` NrrdIO's | – |
| FS-765 | NrrdIO r3991 `_nrrdReadNrrdParse_sizes`, `_spacings`, `_thicknesses`, `_axis_mins`, `_axis_maxs` | with dimension 16, a 17th value is parsed into memory past the reader's array before the read fails | a (memory) | none | the same message, no write, named | – |
| FS-766 | NrrdIO r3991 `nrrdIoStateDataFileIterNext` | a data file template is a `printf` format given one argument: a second conversion reads none, a width beyond ten digits writes past the name's buffer | a (memory) | none | an error for a second conversion, a wide name made whole, in both modes, named | – |
| FS-767 | NrrdIO r3991 `_nrrdEncodingAscii_read` | an ASCII value longer than 1,024 bytes overflows its token buffer (the program aborts) | a (crash) | none | the value read whole in both modes, named | – |
| FS-768 | NrrdIO r3991 `_nrrdCalloc` | samples times sample size past 2^64 bytes: the wrapped size is allocated and the data read past it (the program aborts) | a (crash) | none | `couldn't allocate` in both modes, named | – |
| FS-769 | NrrdIO r3991 `_nrrdEncodingHex_read` | a byte of 0x80 or above in hex data is read as the character of its low 7 bits (0xb1 as 1, 0xa0 as a space) | e | none | the byte ends the read as an invalid character (rule B, 2026-11-14), named; `reproduce` NrrdIO's | – |
| FS-770 | NrrdIO r3991 `nrrdIoStateDataFileIterNext` | a detached header in the root directory with a relative data file name fails (`need nio->path for header-relative datafiles`) | c | none | the data file read from `/` (rule A, 2026-11-14), named; `reproduce` the error | – |
| FS-771 | NrrdIO r3991 `_nrrdDataFNCheck` | a data file given before the dimension reads an axis far outside the array (the program crashes) | a (crash) | none | the axis size taken as 0 (the count check's message) in both modes, named | – |
| FS-772 | NrrdIO r3991 `_nrrdFormatNRRD_read` (after `data file: LIST`) | a list that fails its check prints the line buffer at the field's offset: bytes of an earlier line, or memory never written when the buffer grew | a (memory) | none | the buffer's bytes as NrrdIO leaves them (emulated); never-written memory left out, named | – |
| FS-773 | NrrdIO r3991 `_nrrdSplitName`, `_NEED_PATH` (Windows) | directories are separated by `/` only: on Windows a header named with backslashes, or a data file named with a drive or a leading backslash, is looked for in the wrong directory | c | none | backslashes and drives understood on Windows (rule A, 2026-11-14), named; `reproduce` `/` only | – |
| FS-774 | MINC 1.5.1 `miexpand_file` (`execute_decompress_command`) | a compressed file (`.gz`, `.bz`, `.bz2`, `.Z`, `.z`, `.zip`, or a missing name whose compressed file exists) is decompressed with `gunzip -c` (`bunzip2 -c`, `zcat`, `pcat`) through the shell, the name unquoted: a name with a blank or shell syntax fails, reads other files or runs commands | c | none (fMRIPrep and recon-all read no MINC volume) | decompressed in the process in both modes (no shell command is ever run), named | – |
| FS-775 | FreeSurfer 8.2.0's MINC (`packages/minc`; its `miget_valid_range`) | a MINC image of type double (or a type netCDF does not know) cannot be read: the program ends with `bad data type` (exit status 1) | c | none | read as MINC 1.5.1 reads it (rule A, 2026-11-15), named; `reproduce` the exit (FreeSurfer's dialect, track A) | – |
| FS-776 | netCDF 3.6.0-p1 `ncx_get_off_t`, `px_get` | a version 1 variable whose begin is 2 GiB or more is read at a negative offset: memory beside the reader's buffer, or Invalid argument | a (memory) | none | Invalid argument in both modes, named | – |
| FS-777 | netCDF 3.6.0-p1 `NC_var_shape` | a variable whose dimension sizes multiply to a multiple of 2^64 divides by zero (a crash) | a (crash) | none | its length the format's largest in both modes, named | – |
| FS-778 | netCDF 3.6.0-p1 `v1h_get_NC_*array`, `new_x_NC_attr` | a header list (or an attribute's values) announcing more entries than the file holds is read on through the zeros past its end until memory runs out | a (memory) | none | refused as an allocation that failed (more than 2^24 entries, or an attribute of more than 256 MiB past the end) in both modes, named | – |
| FS-779 | MINC 1.5.1 `get_minc_file_n_dimensions`, `initialize_minc_input_from_minc_id`, `start_volume_input` | a file without an image variable gives a dimension count never written (and more than five dimensions no volume): an error or a crash by memory | a (memory) | none | an error in both modes, named | – |
| FS-780 | MINC 1.5.1 `initialize_minc_input_from_minc_id` (`spacing_type`) | a time dimension whose variable has no `spacing` is read as regular or irregular by memory | a (memory) | none | regular in both modes, named | – |
| FS-781 | MINC 1.5.1 `set_volume_type` | an image of type char (or a type netCDF does not know) leaves the volume's data type never written: the read fails or goes on by memory (allocation messages, then `ICV is not attached to an image variable` ends the program) | a (memory) | none | an error (rule B, 2026-11-15), named; `reproduce` no type (the allocation messages and the exit, as measured) | – |
| FS-782 | MINC 1.5.1 `initialize_minc_input_from_minc_id` (`dim_name[65]`) | a dimension name longer than 64 bytes overflows volume_io's name buffer | a (memory) | none | the name read whole in both modes, named | – |
| FS-783 | MINC 1.5.1 `get_minc_file_n_dimensions`, `initialize_minc_input_from_minc_id`, `MI_icv_get_type` | an image of more than 512 dimensions overflows the dimension arrays | a (memory) | none | an error in both modes, named | – |
| FS-784 | MINC 1.5.1 `miattgetstr` | an empty string attribute (`signtype`, `spacetype`, `spacing`) is checked one byte before the caller's buffer: an empty string or the buffer's earlier content | a (memory) | none | an empty string in both modes, named | – |
| FS-785 | MINC 1.5.1 `MI_icv_calc_scale` (`mitranslate_coords`) | `image-max` or `image-min` over a dimension the image does not have is read at an index never set | a (memory) | none | index 0 in both modes, named | – |
| FS-786 | MINC 1.5.1 `MI_FROM_DOUBLE` | a value that is not a number (a slice range of NaN) converted to an integer voxel gives x86's undefined conversion (0, or `INT_MIN` for an int image) | a (undefined conversion) | none | 0 (D13's clamp), named; `reproduce` x86's value | – |
| FS-787 | MINC 1.5.1 `miget_valid_range` | a valid-range bound outside its integer type (or not a number) is converted with C's undefined conversion (x86's value: -1000 as an unsigned bound is 4,294,966,296) | a (undefined conversion) | none | clamped to the type's range (D13), named; `reproduce` x86's value | – |
| FS-788 | FreeSurfer 8.2.0's MINC (`packages/minc`; its `miexpand_file`) | a compressed MINC file (`.mnc.gz` and the other compressed endings) cannot be read: the program ends with `Cannot uncompress the file` (exit status 1) | c | none | decompressed (rule A, 2026-11-15), named; `reproduce` the exit (FreeSurfer's dialect, track A) | – |
| FS-789 | MINC 1.5.1 `get_volume_total_n_voxels` | a volume of 2^32 voxels or more counts them in 32 bits: its data are allocated too small and read past their end | a (memory) | none | allocated whole in both modes, named | – |
| FS-790 | MINC 1.5.1 `alloc_volume_data`, `input_slab` | a volume with a dimension of size 0 (a time dimension without records) is read through pointers never allocated (a crash) | a (crash) | none | an empty volume in both modes, named | – |
| FS-791 | MINC 1.5.1 `initialize_minc_input_from_minc_id` (`tmp_cosines`) | a `direction_cosines` attribute of fewer than three values takes its missing values from the dimension read before it | c | none | read as none: the axis's unit cosine, as volume_io does for every other malformed geometry attribute (rule B, 2026-11-15), named; `reproduce` the earlier dimension's | – |
| FS-792 | MINC 1.5.1 `initialize_minc_input_from_minc_id` (`tmp_cosines`) | ... on the first dimension read with cosines, memory never written | a (memory) | none | read as none, named; `reproduce` 0 | – |
| FS-793 | netCDF 3.6.0-p1 `px_get` | a file shorter than its header reads past its end, where netCDF means zeros, bytes of an earlier block of its two-block buffer (when it moves forward one block while its count of valid bytes ends in the first) | c | none | zeros (rule A, 2026-11-15), named; `reproduce` the buffer's bytes (its state emulated) | – |
| FS-794 | MINC 1.5.1 `input_minc_hyperslab` (`direct_to_array`) | with a dimension of size 1 hiding the volume's order (one x slice of a `zspace, yspace, xspace` file read as x, y, z), each slab is read straight into the volume as one run from its first voxel: slabs overwrite each other and the rest is never written | c | none | each value in its place (rule A, 2026-11-15), named; `reproduce` the runs | – |
| FS-795 | MINC 1.5.1 `input_minc_hyperslab` | ... such a run that passes the end of the volume's array writes memory beside it | a (memory) | none | (as FS-794); `reproduce` stopped at the array's end, named | – |
| FS-796 | MINC 1.5.1 `input_minc_hyperslab` | ... the voxels no slab wrote keep the memory the volume's array was given | a (memory) | none | (as FS-794); `reproduce` 0, named | – |
| FS-797 | FreeSurfer 8.2.0's MINC (`packages/minc`; its `output_volume`'s dimension names) | a volume with a time dimension (more than one frame: `mincWrite` of a 4D MRI) cannot be written: the program ends with `convert_spatial_axis_to_dim_name, bad axis` (exit status 1) before the file is created | c | none (fMRIPrep and recon-all write no MINC volume) | written as MINC 1.5.1 writes it (rule A, 2026-11-15), named; `reproduce` the message and the exit (FreeSurfer's dialect, track A) | – |
| FS-798 | MINC 1.5.1 `alloc_volume_data` (`alloc_multidim_array`); FreeSurfer's copy's output | a volume with a dimension of size 0 has its pointers set up into an allocation of no bytes: allocating it (MINC 1.5.1) or writing it as MINC (FreeSurfer's copy) crashes or reads memory | a (crash, memory) | none | no voxels, the file written with the dimension of size 0, in both modes, named | – |
| FS-799 | MINC 1.5.1 `output_slab`, `output_minc_hyperslab`, `MI_convert_type` | a volume whose voxels were never allocated, written: volume_io follows the array's pointer table (two or more dimensions) or reads the values from a null or unset pointer (a crash) unless the conversion fails first | a (crash) | none | not written: `output_volume` returns an error, in both modes, named | – |
| FS-800 | MINC 1.5.1 `compute_world_transform`, `check_recompute_world_transform` | a volume without spatial axes whose geometry was changed takes its voxel-to-world transform from memory never written (written as MINC: `Cannot output null or non-linear transforms.  Using identity.`; deleted: `Internal error:  delete_general_transform`) | a (memory) | none | the earlier transform (the identity) kept, in both modes, named | – |
| FS-801 | MINC 1.5.1 `create_volume`, `set_volume_type` | a volume created without a type (`MI_ORIGINAL_TYPE`) keeps a voxel range and sign never written: written as MINC, its file type, valid range and conversion come from memory contents | a (memory) | none | 0, 0 and unsigned (nothing allocated), in both modes, named | – |
| FS-802 | FreeSurfer 8.2.0 `MRIfindBrightNonWM` | each T1 value is taken as the low byte of its truncation to an integer: a value above 255, below 0 or NaN wraps (300 is not bright, 400 is) | c | none known (recon-all's `brain.finalsurfs` is bytes) | clamped to 0..255, NaN 0 (rule A, 2026-11-15), named; `reproduce` the low byte | – |
| FS-803 | FreeSurfer 8.2.0 `BinarizeMRI::binarize` | from a first frame above 0, a voxel outside the mask or on a zeroed edge has its off value written into the input's frame number of the output: the output's first frames keep 0 there, and frames past its end are written outside it | c (memory past the output) | none (no caller sets a first frame) | the output's frame (rule A, 2026-11-15), named; `reproduce` FreeSurfer's frame | – |
| FS-804 | FreeSurfer 8.2.0 `DEMorphBinVol::morph` | with a frame other than 0, each voxel's own value is read from that frame of its one-frame working copy (memory it does not own); its neighbours from frame 0 | a (memory) | none known (`mris_place_surface`'s ventricle fill uses frame 0) | frame 0 (rule A, 2026-11-15), named; `reproduce` FreeSurfer's read | – |
| FS-805 | FreeSurfer 8.2.0 `DEMorphBinVol::morph` (thresholds, match lists) | with a frame other than 0, the one-frame binarized volume has that frame selected again: frame 1 reads past it, a later frame gives no output | c | none known | its frame 0 (rule A, 2026-11-15), named; `reproduce` FreeSurfer's selection | – |
| FS-806 | FreeSurfer 8.2.0 `DEMorphBinVol::check`, `copyFrame` | a frame equal to the number of frames is accepted and read past the volume | a (memory) | none known | out of range, their error (rule B, 2026-11-15), named; `reproduce` reads it | – |
| FS-807 | FreeSurfer 8.2.0 `DEMorphBinVol::morph` | a neighbourhood other than 1 to 3, a morphology type other than 1 or 2 or a frame out of range prints its error and goes on to make a result | e | none known | no result after the error (rule B, 2026-11-15), as the other `morph`s do, named; `reproduce` goes on | – |
| FS-808 | FreeSurfer 8.2.0 `DEMorphBinVol::morph` (thresholds, match lists) | a volume of several frames has its chosen frame copied into bytes (rounded and clamped to 0..255) before its thresholds or labels are compared, when no working type is chosen (the default); a one-frame volume is compared as it is, a chosen working type is the copy's | c | none known | the copy keeps the input's type (rule A, 2026-11-15; the class's own documentation), named; `reproduce` bytes | – |
| FS-809 | zlib 1.2.11 `deflatePrime` (Ubuntu 22.04's build) | called while compressed bytes wait behind some already handed out (a `deflate` that ran out of output space), it puts its bits at the position the waiting count gives, not after the waiting bytes: it overwrites bytes handed out, and the next `deflate` hands out bytes it never wrote | a (memory: never written) | none known (zlib.h places the call before the first `deflate`) | after the waiting bytes (rule A, 2026-11-15), named; `reproduce` zlib's placement, the unset bytes the buffer's (zeros or older bytes) | – |
| FS-810 | zlib 1.2.11 `deflatePrime` | does not check that its bits fit behind the waiting bytes: repeated calls write past the pending buffer, and the next `deflate` reads past it | a (out of bounds) | none known | refused (`Z_BUF_ERROR`) in both modes (rule B, 2026-11-15), named | – |
| FS-811 | zlib 1.2.11 `deflate_stored`, `fill_window` | storing (level 0) can slide its window while more bytes wait to be hashed than lie before the position; after a switch to compressing (`deflateParams`) the next fill reads about 4 GiB before the window: a crash (zlib 1.2.12 limits the count) | a (crash) | none known | the count limited to the position where zlib would read, in both modes (a crash is never reproduced), named | – |
| FS-812 | zlib 1.2.11 `deflateGetDictionary` | after `deflateResetKeep` (internal, undocumented) and a switch to level 0, which then does not flush, the bytes read ahead stay counted while storing fills the window: the dictionary is copied from past the window's end | a (memory) | none known | zeros past the window, in both modes, named | – |
| FS-813 | IJG libjpeg 6b `get_sos` (no check that a scan's components differ) | a scan that names one component twice (equal identifiers in the frame, or one identifier twice in the scan's list) decodes without a complaint: in a file of one scan the component left out is never written and its rows are the decoder's buffer memory; in a file of several scans the second copy's coefficients win (libjpeg 9 refuses such a scan) | a (memory: never written) | none (fMRIPrep reads no JPEG; FreeSurfer reads JPEG only through its image readers, on no default path) | refused with libjpeg 9's message `Invalid component ID <id> in SOS` (rule B, 2026-11-15), noted; `reproduce` IJG 6b's decoding, the never-written rows zeros, noted | – |
| FS-814 | libtiff 3.6.1 `TIFFNumberOfDirectories` | counting the directories of a file whose chain of directories loops back never returns | a (hang) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | counts up to the first directory seen again (rule A), noted; a hang is never reproduced | – |
| FS-815 | libtiff 3.6.1 `CheckMalloc` and its callers (32-bit `tsize_t`) | a size in bytes that does not fit 32 bits is allocated cut to 32 bits and then written past | a (crash) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | refused as an allocation failure with libtiff's `No space ...` (rule B), noted in both modes | – |
| FS-816 | libtiff 3.6.1 `_TIFFVSetField` (Compression) and the codecs' cleanups | a second Compression field naming another codec with private tags keeps the first codec's tag methods after freeing it: the next `TIFFSetField`/`TIFFGetField` runs them on freed or mismatched state | a (crash, endless recursion) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | the current codec's methods, noted in both modes | – |
| FS-817 | libtiff 3.6.1 `PackBitsDecode`, `LZWPreDecode` | a PackBits run or literal at the end of a strip's data takes bytes an earlier strip left in the raw buffer; the old-style LZW test reads two bytes of a one-byte strip | a (out of bounds: past the strip's data) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | stops at the end of the data as libtiff 4 does (rule A), noted; `reproduce` the bytes the buffer holds | – |
| FS-818 | libtiff 3.6.1 `LZWDecode`, `LZWDecodeCompat` | damaged LZW data uses table entries never written (codes 256 and 257 after a Clear); the old-style decoder follows null links and writes before its row; an entry linked to itself is followed for ever | a (memory: never written; crash; hang) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | zeros, decoding stopped, nothing written there; noted in both modes | – |
| FS-819 | libtiff 3.6.1 the decoders on the raw buffer | a decoder reads raw-buffer bytes no read has written (memory contents), as after a failed `TIFFReadDirectory` | a (memory: never written) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | read as 0, noted in both modes | – |
| FS-820 | libtiff 3.6.1 `TIFFReadDirectory` (the type check's `fip++`) | an entry whose type matches no entry of its field, that field the last of its table: the check reads past the table and stops checking the directory; later entries are read unchecked and an unknown one crashes | a (out of bounds; crash) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | every entry checked (rule A), noted; `reproduce` the unchecked reading, the crash refused | – |
| FS-821 | libtiff 3.6.1 `EstimateStripByteCounts` | a directory of no strips without StripByteCounts divides by zero or trims index 65535 of empty arrays | a (crash; out of bounds) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | nothing estimated, noted in both modes | – |
| FS-822 | libtiff 3.6.1 `TIFFFetchPerSampleShorts` | per-sample fields given as LONG values for several samples are read as 16-bit halves (`Cannot handle different per-sample values`); past five samples the reader writes past its buffer | c (wrong values); a past five samples | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | read as LONG values (rule A), noted; `reproduce` the halves | – |
| FS-823 | libtiff 3.6.1 `TIFFFetchAnyArray` | `cannot read TIFF_ANY type %d for field "%s"` is printed with one argument for two | a (memory: argument never given) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | printed with the type and the name, noted in both modes | – |
| FS-824 | libtiff 3.6.1 `TIFFFetchByteArray` | ExtraSamples of more than four BYTE values are read as half as many 16-bit values, the rest memory never written | a (memory: never written) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | the bytes are the values (rule A), noted; `reproduce` the pairs, the rest zeros | – |
| FS-825 | libtiff 3.6.1 `TIFFFetchNormalTag` (one ASCII value of a field passing its count) | the string is passed where the count goes: the count is an address, the copy reads a pointer never given | a (nondeterministic; crash) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | set as one value, noted in both modes | – |
| FS-826 | libtiff 3.6.1 `TIFFFillStrip`, `TIFFStartStrip` | reading a strip or tile of a directory whose arrays a failed `TIFFReadDirectory` never read reads a null pointer | a (crash) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | refused, noted in both modes | – |
| FS-827 | libtiff 3.6.1 `TIFFWriteRationalArray` | a rational written from NaN, an infinity or a value above 4294967295 is converted out of range | a (undefined conversion) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | clamped to 0 or 4294967295, noted; `reproduce` x86-64's result | – |
| FS-828 | libtiff 3.6.1 `_TIFFWriteDirectory` | a directory counting more entries than it fills writes the rest as memory never written | a (memory: never written) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | zeros, noted in both modes | – |
| FS-829 | libtiff 3.6.1 `PixarLogSetupDecode` | the row buffer is sized by the rows per strip in 32 bits and its allocation never checked: where it fails (the default of 2^32 - 1 rows per strip asks for about 8 GiB), zlib gets a null output and every row fails with `zlib error: (null)` | c (an allocation never checked: a valid image fails) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | the buffer a row needs (rule A), noted; `reproduce` fails where the allocation would | – |
| FS-830 | libtiff 3.6.1 `TIFFReadDirectory`, `TIFFReadScanline`, `TIFFReadTile` | after a failed `TIFFReadDirectory` the previous directory's scanline and tile sizes stay: a read writes that many bytes into a buffer sized for the new directory | a (out of bounds write) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | only the caller's buffer is written, noted in both modes | – |
| FS-831 | libtiff 3.6.1 `TIFFStartStrip` with `LZWDecode`/`ZIPDecode` | when a strip's start fails in the codec's setup, the next row is decoded without a start: the decoder's input was never set | a (crash) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | nothing decoded, noted in both modes | – |
| FS-832 | libtiff 3.6.1 `horAcc8`, `horAcc16`, `horDiff8`, `horDiff16` | the predictor works by whole pixels while bytes are left, past a row whose length is not a multiple of the pixel's | a (out of bounds) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | past the caller's buffer nothing is touched (within it as libtiff), noted | – |
| FS-833 | libtiff 3.6.1 `DumpModeDecode`, `ZIPDecode` | a negative strip or tile size (a stripped image's `TIFFTileSize` overflowing; kept after a failed directory read) copies or inflates about 2^64 bytes | a (out of bounds) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | nothing written, noted in both modes | – |
| FS-834 | libtiff 3.6.1 `TIFFFetchNormalTag` (SamplesPerPixel of several values) | several values, a floating-point or a string type are passed as an address or a floating-point argument where one integer goes: SamplesPerPixel becomes an address's bits or a register never set | a (nondeterministic) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | ignored with libtiff's incorrect-count warning (rule B), noted in both modes | – |
| FS-835 | libtiff 3.6.1 `NeXTDecode`, `ThunderDecode`, `_TIFFFax3fillruns`, the PixarLog and SGILog decoders | data asking for more pixels than a row holds (a span or run past the row, a row size larger than the buffer) makes the decoder write past the buffer it is given | a (out of bounds write) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | only the buffer is written, noted in both modes | – |
| FS-836 | libtiff 3.6.1 `NeXTDecode` | a row's code byte and a literal span's header are read without checking the strip has them, spans are not checked against their row, runs go past the image width, a tile's runs are counted by the image's width | a (out of bounds read and write); c (tiles) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | libtiff 4.0.10's decoder (rule A): the reads and spans checked, runs stopped at the row's end, a tile's width used; noted | – |
| FS-837 | libtiff 3.6.1 `ThunderDecode` | a run of pixels, and a byte's deltas, are written in full past the row's pixel count, into the next row or past the buffer | a (out of bounds write) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | nothing written past the row (rule A), the pixel count and its message unchanged; noted | – |
| FS-838 | libtiff 3.6.1 the CCITT decoders (`tif_fax3.h`'s macros, `Fax3SetupState`) | the runs of the current and reference lines sit in one block that damaged data makes the decoder read or write outside, or read where nothing was written; a row size of 0 bytes never returns | a (out of bounds; memory: never written; hang) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | as libtiff 4: the block cleared, the row stopped at the first access outside it with a `Buffer overflow` error, nothing decoded for a row size of 0; noted in both modes | – |
| FS-839 | libtiff 3.6.1 `Fax3DecodeRLE` (RLE/W) | each row is aligned to a 16-bit word by the bits the decoder holds, not by the row's position: a row ending with bits of the next word in the decoder loses them and the next row starts a word late, so valid RLE/W images decode wrong or as premature ends | c (valid images decode wrong) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | each row starts at the next 16-bit boundary of the strip (rule A), noted; `reproduce` libtiff's alignment | – |
| FS-840 | libtiff 3.6.1 `PixarLogDecode`, its `horizontalAccumulate*` | inflates past the row buffer when a call needs more, looks the first codes of a row up through its tables unmasked (memory past them), and for 11- and 12-bit samples reads codes never inflated and writes past the caller's buffer | a (out of bounds; memory: never written) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | libtiff 4.0.10's decoder (rule A): the buffer a row needs, the first codes masked, the codes cut to whole rows with its warning; noted in both modes | – |
| FS-881 | libtiff 3.6.1 `horizontalAccumulate12` | for 12-bit samples with one, two or more than four samples a pixel each pixel gets the next pixel's value: the second is lost, the last read past the row | c (wrong values) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | each pixel its own value, as the other sample sizes (rule A), noted; `reproduce` the shift | – |
| FS-882 | libtiff 3.6.1 `LogL16InitState`, `LogLuvInitState` | the translation buffer is the image width times the rows per strip in an int: the default rows per strip makes it negative, so every LogL or LogLuv image without RowsPerStrip (and every tiled one) fails with `No space for SGILog translation buffer`, and products past 2^31 give buffers smaller than a row | c (valid images fail) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | a strip's or a tile's pixels, as libtiff 4.0.10 (rule A), noted; `reproduce` the failure | – |
| FS-883 | libtiff 3.6.1 `LogL16Decode`, `LogLuvDecode24`, `LogLuvDecode32`, `LogLuvDecodeTile` | runs and literals are not stopped at the row's pixel count, a run's two bytes and a 24-bit pixel's three are read when fewer are left, rows of 0 bytes never end | a (out of bounds; hang) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | the loops stop at the row's end and the data's, as libtiff 4.0.10 (rule A), noted | – |
| FS-884 | libtiff 3.6.1 the SGILog decoders | pixels are written past the translation buffer when it is smaller than a row | a (out of bounds write) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | not written, noted in both modes | – |
| FS-885 | libtiff 3.6.1 `TIFFReadDirectory` with `Fax3VSetField` | a FaxSubAddress entry before the Compression entry is registered as an unknown tag that passes its count before the codec registers its own; the codec's tag method then takes the count for the string's address | a (crash) | none (fMRIPrep reads no TIFF; FreeSurfer reads TIFF only through its image readers, on no default path) | set from the string, noted in both modes | – |
| FS-886 | FreeSurfer 8.2.0 `LTAtransformAtPoint` (and `LTAtransformInterp` of several transforms) | an array of more than 4,096 transforms writes its weights past their array | a (memory) | none (recon-all's arrays hold one transform; fMRIPrep moves no volume through it) | an error in both modes (rule B, 2026-11-16), named | – |
| FS-887 | FreeSurfer 8.2.0 `DevolveXFM`, `DevolveXFMWithSubjectsDir` | a subjects folder, subject or transform name that makes a path of 2,000 bytes or more is written past its buffer | a (memory) | none known | an error in both modes (rule B, 2026-11-16), named | – |
| FS-888 | FreeSurfer 8.2.0 `VLSTcreate` | a list of a range's border voxels takes the count of the interior voxels and stores the border ones: its last entries zeros, or its arrays too short (written past) | c (a wrong count; memory past the arrays) | none (every caller makes whole lists) | the border voxels counted (rule A, 2026-11-16), named; `reproduce` FreeSurfer's count (an error where it writes past) | – |
| FS-889 | FreeSurfer 8.2.0 `VLSTcreate` | a negative skip never ends (-1) or reads frames before the first | a (hang, memory) | none (every caller skips 0) | an error in both modes (rule B, 2026-11-16), named | – |
| FS-890 | FreeSurfer 8.2.0 the voxel-list functions (`VLSTcreate`, `VLSTsort`, `VLSTcopy`, `VLSTcopyInto`, `VLSTadd`, `VLSTinList`, `VLSTcomputeStats`, `VLSTaddWithValue`) | a count or an index past what a list's arrays hold, and a sort of a destination of more voxels than its source, read or write past the arrays | a (memory) | none known | an error in both modes (rule B, 2026-11-16), named | – |
| FS-891 | FreeSurfer 8.2.0 `VLSTsort` | each voxel's indices, coordinates and values move in the sort, its frame index does not: a list of several frames carries other voxels' frames afterwards | c | none (FreeSurfer sorts one-frame lists) | the frames move with their voxels (rule A, 2026-11-16), named; `reproduce` in place | – |
| FS-892 | FreeSurfer 8.2.0 `VLSTcreate` | the list's maximum count is never set (0 for a new list), so `VLSTadd` refuses to add to it | c | none (no program adds to such a list) | kept (rule C, 2026-11-16) | – |
| FS-893 | FreeSurfer 8.2.0 `VLSTcopy`, `VLSTcopyInto` | a copy of a list with spline slopes gets slope arrays of zeros, not the source's; a source with its first slope array whose copy then lacks one of the slope or parameterisation arrays ends the program | c | none (no program copies a spline list) | kept (rule C, 2026-11-16) | – |
| FS-894 | CTN 3.0.6 `DCM_GetElement`, `DCM_GetElementValue` | the messages of a missing element name the routine `DCM_GetElementVM` for `DCM_GetElement`; `DCM_GetElementValue`'s message for a group that holds no element (its only element was its group length, read with `DCM_NOGROUPLENGTH`) shows the group's number where the element's goes | f | none (FreeSurfer prints CTN's stack as it is) | kept (rule C, 2026-11-16: messages only) | – |
| FS-951 | CTN 3.0.6 `DCM_GetElementValue` | a sequence's value asked for with a request whose representation is not SQ (only the request's own representation is checked) is copied from the memory holding the sequence's list of items: memory contents, or a crash past it | a (memory contents) | none (FreeSurfer asks with the element `DCM_GetElement` gave: SQ, refused) | refused as for a sequence ("Cannot retrieve value of element with SQ representation", rule B, 2026-11-16), named; `reproduce` CTN's copy with those bytes not given (`ValueRead::unknown`) | – |
| FS-952 | CTN 3.0.6 `DCM_GetElementValue` | a request of 4,294,967,295 bytes of pixel data left in the file (an encapsulated value, of undefined length, asked for whole) reads nothing (the count is refused) and the failed read's -1, taken as unsigned, equals the request: success, with nothing written into the caller's buffer | a (memory never written) | none (FreeSurfer refuses an undefined pixel length before asking) | "DCM failed to access file" (rule B, 2026-11-16), named; `reproduce` CTN's success with nothing written | – |
| FS-953 | CTN 3.0.6 `DCM_GetElementValue`, `swapInPlace` | an odd number of bytes of 16-bit pixel data in the reverse byte order (big endian) asked for is swapped two bytes at a time past its end until the 32-bit count wraps: a crash | a | none (FreeSurfer asks for whole values, of even length) | the whole pairs swapped, the last byte kept, named (both modes) | – |
| FS-954 | FreeSurfer 8.2.0 `LTArasToVoxelXform` | each transform's converted matrix is stored in the first transform: an array of several ends with the first holding the last one's conversion and the others unconverted | c | none (recon-all's arrays hold one transform; no default step converts) | each converted in place (rule A, 2026-11-16), named; `reproduce` FreeSurfer's | – |
| FS-955 | FreeSurfer 8.2.0 `LTAvoxelToRasXform` | without volumes, from the transforms' own geometries, the conversion runs in the other direction (RAS to voxel: the destination's RAS-to-voxel matrix times the matrix times the source's voxel-to-RAS matrix); kept by FreeSurfer on purpose since its 2018 change | c | none on default paths (`mri_nl_align`'s `-T` and `-I` with voxel transforms) | kept (rule C, 2026-11-16: the original keeps this output deliberately) | – |
| FS-956 | FreeSurfer 8.2.0 `LTAcompose` | with a left and a right matrix into another array, the right product overwrites the left one (the result is `L * right`); in place both apply | c | none (no caller passes both) | `(left * L) * right` (rule A, 2026-11-16), named; `reproduce` FreeSurfer's | – |
| FS-957 | FreeSurfer 8.2.0 `LTArasToVoxelXform`, `LTAsetVolGeom` | with no destination volume and at least one transform, the geometry of the missing volume is copied: a crash (the matrices already converted with the source as the destination) | a | none (`mri_nl_align` passes no volume only for morphs) | the source's geometry for both (rule A, 2026-11-16), named; `reproduce` an error | – |
| FS-958 | libtiff 3.6.1 `TIFFReadScanline`, `TIFFReadTile` with the None, PackBits, LZW, CCITT, NeXT, ThunderScan, PixarLog and SGILog decoders; `_TIFFSwab16BitData`, `_TIFFSwab32BitData`, `_TIFFSwab64BitData` | a scanline or tile of more than 0 bytes read into no buffer (a null pointer) is written through the null pointer once the codec decodes a byte, and byte-swapped there for 16-, 32- and 64-bit samples of a file of the other byte order (also after a codec that is not implemented, whose -1 counts as success); Deflate's zlib refuses the null buffer first (`zlib error`, -1) | a (crash) | none (fMRIPrep reads no TIFF; FreeSurfer passes no buffer only for an image 0 pixels wide, whose scanlines have 0 bytes) | decoded and dropped, nothing swapped, noted in both modes | – |
| FS-959 | libtiff 3.6.1 `TIFFStartStrip`, `TIFFStartTile` | starting a strip or tile divides by a count of 0: the strips per image (a strip count that overflows 32 bits), the tiles across or down (a tile width or length near 2^32 whose rounding up overflows 32 bits; 2^32 - 1 stands elsewhere for the whole image): the program ends with SIGFPE | a (crash) | none (fMRIPrep reads no TIFF; FreeSurfer's tiled reader refuses tile sizes above 2^31 - 1 first) | row, column and sample 0, noted in both modes | – |
| FS-960 | FreeSurfer 8.2.0 `mri.cpp`'s direct walks of a volume's rows (`MRIinvertContrast`, `MRIscaleAndMultiply`, `MRItranslate` and `MRIrotate_I` into another type, `mri_framepower`, the byte walks of the set and label operations) | every row of a tensor volume, of every slice and frame, is found at the volume's first voxel: each row reads the same first values, each row written replaces them, the rest of the volume unchanged (the full copy's FS-166 seen by the voxel operations) | c (rule A, 2026-11-17) | none known (no reached caller makes a tensor volume) | each row at its own place; `reproduce` FreeSurfer's rows, named | – |
| FS-961 | FreeSurfer 8.2.0 `MRIdownsampleN` (downsampling by factors) | a negative or infinite factor is taken: the extents come out 0 or below, so a new volume's allocation fails with memory errors (`MRI::Shape::Shape(): volume size must be greater than 0 in every dimension`, then `could not allocate memory for ...`, status 1), an infinite factor makes a volume 0 voxels wide, and a given destination is refused as a dimension mismatch | e (rule B, 2026-11-18) | none known (recon-all's and fMRIPrep's factors are positive) | refused before anything is made (`MRIdownsampleN: the downsampling factors must be positive and leave every extent within the int range ...`, status 252), named; `reproduce` FreeSurfer's results | – |
| FS-962 | FreeSurfer 8.2.0 `MRIupsample2BSpline` (doubling a volume's resolution with cubic B-splines) | on a volume one row high or one slice deep, the pass along that axis copies the source's own voxels over the lines the earlier passes expanded: the output's rows (slices) hold the source's voxels at the doubled columns, read past the source's extent (other voxels of the source or memory it does not own) | c (rule A, 2026-11-18) | none (no FreeSurfer program calls it) | the expanded lines kept, named; `reproduce` FreeSurfer's copy | – |
| FS-963 | FreeSurfer 8.2.0 `MRIdownsample2BSpline`, `MRIupsample2BSpline` | an axis of one voxel, which neither function resamples, gets its voxel size changed: doubled (with `thick`, `ps` and the voxel's centre moved by half a source voxel) by the downsampling, halved by the upsampling | c (rule D, pending: 2026-11-18) | none (3-D inputs); `mri_robust_register`'s pyramid on 2-D images | FreeSurfer's geometry in both modes, named, until measured with `mri_robust_register` (3.2-13) | measure |
| FS-964 | FreeSurfer 8.2.0 `MRIsampleBSpline`, `MRIsampleSeqBSpline` | a B-spline whose degree is not 2 to 9 (allocated and never computed) sampled on a volume of one voxel with a degree below 0, or with a degree above 9: interpolation indices read before they are set or written past their arrays | a (memory, 2026-11-18) | none (`MRItoBSpline` refuses other degrees) | an error in both modes, named; under `reproduce` a degree above 9 on coefficients with an axis longer than one voxel ends as FreeSurfer does after its stray writes (`Invalid spline degree`, status 1; a crash where they reach past the stack's top, at degree 100,000 in the probe) | – |
| FS-965 | FreeSurfer 8.2.0 `mrihisto.cpp`'s histograms with 0 bins or fewer asked for (`MRIhistogram`, `MRIhistogramRegion`, `MRIhistogramLabel`, `MRIhistogramLabelRegion`, `MRIhistogramVoxel`, `MRIhistogramRegionWithThreshold`, the region histogram) | the bin count is the values' range plus one: a range of 1.1e9 asks for two arrays of that many bins (9 GB), allocated and filled | a (memory, rule B, 2026-11-18) | none known (recon-all's histograms are of bytes or given counts) | a count above 2^26 refused with a clear error in both modes (`HISTOalloc(<n>): a histogram of <n> bins (the values' range, ...) is refused ...`), named | – |
| FS-966 | FreeSurfer 8.2.0 `CostFunctions::orientation` (the principal axes of an image, the robust registration's initial orientation) | the eigenvalues are sorted by finding the largest and the smallest from the first; when none is above another (all equal, or NaN) the middle axis is read from a fourth column of the 3 x 3 eigenvector matrix: two numbers of the first column and one past the matrix | a (memory, 2026-11-18) | none (`mri_robust_register --initorient`, `mri_robust_template --initorient` on a symmetric image) | the eigensystem's own order, named; `reproduce` the two numbers and 0 past the matrix | – |
| FS-967 | FreeSurfer 8.2.0 `CostFunctions::orientation` | an image with an infinite or NaN voxel has no covariance: VNL's eigensystem never returns (the program hangs) or stops without eigenvectors, which are read all the same (memory never written) | a (rule B, 2026-11-18) | none (the centroids, computed first, end both programs on such an image) | an error and status 1 by default, named; `reproduce` FreeSurfer's result where VNL returns with eigenvectors | – |
| FS-968 | FreeSurfer 8.2.0 `MyMatrix::RigidTransDistSq` (the robust registration's convergence distance) | the first transform is inverted with VNL's SVD; on a matrix with an infinite or NaN entry the SVD can stop without converging (its warning on standard error) and the distance is computed from the decomposition reached: an arbitrary number | c (rule B, 2026-11-18) | none (finite transforms) | an error and status 1 by default, named; `reproduce` FreeSurfer's number (its NaNs' bits not yet the official build's) | NaN bits |
| FS-969 | FreeSurfer 8.2.0 `MyMatrix::SchurComplex`, `MatrixSqrt` (the robust registration's matrix square root, at every step of its symmetric registration) | a matrix with an infinite or NaN element: LAPACK's `zlahqr` never converges (`zhseqr` retries with `zlaqr0`; `info = 2, something went wrong` and `the QR iteration failed` on standard error) or the NaNs pass through; the assertion on `info` is compiled out and the result's two checks never fail on NaNs: a NaN matrix is returned | c (rule B, 2026-11-20) | none (the registration's transforms are finite) | an error and status 1 by default, named; `reproduce` FreeSurfer's result where `zlahqr` converges (`zlaqr0` not ported: an error) | `zlaqr0` |
| FS-970 | FreeSurfer 8.2.0 `MyMatrix::SchurComplex`, `MatrixSqrt` | an empty (0 x 0) matrix: `zgees_` refuses `LDA = 0`, LAPACK's `XERBLA` prints ` ** On entry to ZGEES parameter number  6 had an illegal value` on standard output and Fortran's `STOP` ends the program with status 0 | c (rule B, 2026-11-20) | none (the matrices are 3 x 3 and 4 x 4) | an error and status 1 by default, named; `reproduce` the line and status 0 | – |
| FS-1061 | FreeSurfer 8.2.0 `RegistrationStep::constructAb` (the robust registration's step) | an image pair of more than 2,147,483,647 voxels and frames: the system's rows are numbered in 32-bit integers, which wrap, so some voxels would get other voxels' weights | a (overflow; unreachable: the system alone needs more than 60 GB) | none | computed as FreeSurfer, noted | – |
| FS-1062 | FreeSurfer 8.2.0 `RegistrationStep::constructAb` (`--subsample`) | a subsampled step forms its rows with the subsampled grid's positions (half the image's): the rotation, scale and shear columns are halved relative to the image's positions | c | `mri_robust_template --subsample 200` in recon-all's and sMRIPrep's averaging of several T1w images (to measure) | kept in both modes, noted (rule D pending, 2026-11-22) | to measure (with FS-963, at `mri_robust_register`'s and `mri_robust_template`'s replays) |
| FS-1063 | FreeSurfer 8.2.0 `Transformation::setParameters(vnl_vector<double>)` | a parameter vector of another length than the model's (every step of `--doubleprec --iscale` passes one more, and every evaluation of the Powell registration with `--iscale`): the model is left with memory contents (the first parameter a pointer's bits, observed) | a (memory: never written) | none (`--doubleprec` and the Powell costs are not the defaults) | the vector's first parameters in both modes, noted | – |
| FS-1064 | FreeSurfer 8.2.0 `RobustGaussian<T>::median`, `medianI`, `mad` | an empty list: memory contents | a (out of bounds) | none | NaN in both modes, noted | – |
| FS-1065 | FreeSurfer 8.2.0 `Regression<T>::getRobustEstWB` (the robust location; `mri_robust_template --average 2`) | the weights are written through an empty vector: a crash unless the first robust sigma is below `2e-6` | a (crash) | none (`--average 1`, the median, is the default) | the weights sized to the values in both modes, noted | – |
| FS-1066 | FreeSurfer 8.2.0 `Regression<T>::getLSEst` without a design matrix | returns memory contents instead of the mean | a (out of bounds) | none (no program reaches it) | the mean in both modes, noted | – |
| FS-1067 | FreeSurfer 8.2.0 `Regression<T>` (the robust registration's solvers) | fewer rows (usable voxels) than parameters: the robust solve gives memory contents; the least squares VNL's minimum-norm solution | a (out of bounds) and c | none | an error and status 1 by default (rule B, 2026-11-22), named; `reproduce` ends too (memory contents), the least squares "not ported yet" | the least squares of `rows < cols` under `reproduce` (LINPACK's `dsvdc` of a wide matrix) |
| FS-1068 | FreeSurfer 8.2.0 `Registration::getHalfWayMaps` (`mri_robust_register`'s half-way outputs) | a registration that ran no iteration (`--highit 0` with images too small for a coarser level) reads its half-way maps from empty matrices | a (crash) | none | an error and status 1 in both modes, noted | – |
| FS-1069 | FreeSurfer 8.2.0 `RegistrationStep::constructAb` (`--iscaleonly --nosym`) | a step of two images of different extents (intensity scaling only, without symmetry, of images of different sizes) reads past the smaller one (its size checks are compiled out) | a (out of bounds) | none | an error and status 1 in both modes, noted | – |
| FS-1070 | FreeSurfer 8.2.0 `mri_robust_register` (its command line) | an option that takes an argument given as the last argument: the program aborts (an uncaught `std::logic_error`, status 134) for a name, and dies of a segmentation fault for a number | a (crash) | none | an error naming the option and status 1 by default; `reproduce` aborts as FreeSurfer does where it aborts (the same error where it crashes), noted | – |
| FS-1071 | FreeSurfer 8.2.0 `mri_robust_register` (`--lta`) | an `--lta` name of 1,024 bytes or more: the program aborts (`*** buffer overflow detected ***`, status 134) after printing its results, without writing the transform | a (crash) | none | the name used by default; `reproduce` aborts the same way, noted | – |
| FS-1072 | FreeSurfer 8.2.0 `mri_robust_register` (`--ixform`) | a non-linear initial transform (a morph) is read as a linear transform array: memory it does not own | a (memory) | none | an error in both modes, noted | – |
| FS-1073 | FreeSurfer 8.2.0 `Transformation::setParameters(vnl_vector<double>)` (`--doubleprec --iscale`; the Powell registration's `--iscale`) | FS-1063's case where glibc's allocator hands the freed block straight back (rigid 3-D, affine 2-D and 3-D, isotropic scale 2-D, translation 2-D): each step's (each Powell evaluation's) transformation has its first two parameters replaced by the allocator's words (a tiny positive number and 0: the x and y translations lost) | a (memory: the allocator's words) | none (`--doubleprec` and the Powell costs are not the defaults) | the step's solution (the evaluation's parameters) by default; `reproduce` FreeSurfer's values (any tiny positive number: it vanishes in every sum), noted | – |
| FS-1074 | FreeSurfer 8.2.0 `MyMRI::entropyImage` (`mri_robust_register --cost ROBENT --entradius`) | an entropy radius below 0: the program aborts for a 3-D image (an uncaught `std::bad_array_new_length`, status 134) and registers images of zeros for a 2-D one; a radius whose cube of weights holds 2^31 or more entries aborts or writes past its weights | a (crash; rule B) | none (`--cost ROBENT` is not fMRIPrep's or recon-all's) | an error by default, status 1; `reproduce` the abort or the zeros, named | – |
| FS-1075 | FreeSurfer 8.2.0 `mri_robust_register` (the half-way outputs after a registration with a cost other than ROB and ROBENT) | the half-way space's geometry is read from memory the program has already released: the half-way transforms' target geometry and the half-way images' grids are memory contents (garbage sizes and directions, runs that differ, an allocation failure with status 1 or 252, or a size that exhausts the memory; where the memory still held it, the registration's target) | a (memory: released; rule A) | none (no Powell registration in fMRIPrep or recon-all) | the registration's target at the last resolution it registered, in both modes, named | – |
| FS-1076 | FreeSurfer 8.2.0 `mri_robust_register --test` | on an image of 16 to 31 voxels along its smallest axis the test reads past the end of its one-level image pyramid and registers the level the pyramid dropped (below 16 voxels), which then fails on its size | a (out of bounds; rule B) | none | an error by default, status 1; `reproduce` the dropped level, named | – |
| FS-1077 | FreeSurfer 8.2.0 `mri_robust_register --test` | an image that does not read is reported as read successfully, then the program dies of a segmentation fault | a (crash) | none | an error in both modes, status 1, named | – |
| FS-1078 | FreeSurfer 8.2.0 `mri_robust_register --test 5`, `--test 6` | the tests' integer pattern is written byte by byte into an image of shorts or floats: the first bytes of each row change instead of the pattern's voxels | c (rule A) | none | the pattern's values as voxel values by default; `reproduce` the bytes, named | – |
| FS-1079 | FreeSurfer 8.2.0 `mri_robust_register --debug` with `--halfmov` or `--halfdst` (after a registration with a cost other than ROB and ROBENT) | after writing the half-way image the program takes its means over the registration's weights, which that registration does not have: it dies of a segmentation fault | a (crash; rule A) | none (no Powell registration or debug output in fMRIPrep or recon-all) | the means not printed by default, the program goes on; `reproduce` ends with status 139 there, named | – |
| FS-1080 | FreeSurfer 8.2.0 `mri_robust_template`, an option that takes an argument or a list given last | the program reads past its arguments: a segmentation fault (`--template`: an abort) | a (crash; rule B) | none | an error naming the option by default; `reproduce` ends with status 139 (134 for `--template`), named | – |
| FS-1081 | FreeSurfer 8.2.0 `mri_robust_template` on more than one thread (`--threads`, `OMP_NUM_THREADS`) with more than two inputs | the inputs' registrations run on several threads: the printed lines interleave and the inputs' centres are summed in the order the threads finish, so the output and the template depend on the run | b (nondeterminism) | fMRIPrep and recon-all run it at one thread | the one-thread order in both modes, named when the thread count is not 1 | – |
| FS-1082 | FreeSurfer 8.2.0 `mri_robust_template` without `--seed` and `--inittp` | the seed taken from the images' centres is converted to an unsigned 32-bit integer without a range check: a sum of 2^32 or more gives an arbitrary seed | a (undefined conversion; rule A) | none (fMRIPrep and recon-all pass `--inittp 1`) | the largest unsigned integer by default; `reproduce` x86-64's bits, named | – |
| FS-1083 | FreeSurfer 8.2.0 `mri_robust_template` without `--seed` and `--inittp`, images empty at their centres | the random initial target's seed is the clock's: the target and the printed seed change from run to run | b (nondeterminism) | none | the seed stays 0 by default (the C library's seed 1 stream); `reproduce` takes the clock, named | – |
| FS-1084 | FreeSurfer 8.2.0 `mri_robust_template --masks` with fewer names than inputs | the missing masks' names are read from memory past the list | a (memory contents; rule B) | none | an error at the first input without a mask in both modes, named | the memory contents not reproduced |
| FS-1085 | FreeSurfer 8.2.0 `mri_robust_template` with one 4-D input and a `--masks` file that does not read | the program checks the input again instead of the mask and then dies of a segmentation fault | a (crash; rule A) | none | the error of a volume that does not read, naming the mask, by default; `reproduce` ends with status 139, named | – |
| FS-1086 | FreeSurfer 8.2.0 `mri_robust_template` with one 4-D input and more than one `--masks` name | no mask is read; the first frame's masking dies of a segmentation fault | a (crash; rule B) | none | an error by default; `reproduce` ends with status 139 after the first frame's line, named | – |
| FS-1087 | FreeSurfer 8.2.0 `mri_robust_template --ixforms` of a file that does not read | the missing transform is used: a segmentation fault | a (crash; rule A) | none | FreeSurfer's own error 'could not read transform file' by default; `reproduce` ends with status 139, named | – |
| FS-1088 | FreeSurfer 8.2.0 `mri_robust_template --ixforms` of a morph (`.m3z`) | the morph is read as a linear transform (memory contents) | a (memory contents; rule B) | none | an error in both modes, named | the memory contents not reproduced |
| FS-1089 | FreeSurfer 8.2.0 `mri_robust_template` with one 4-D input and fewer `--ixforms` than frames | the frames without a transform are mapped through none: a segmentation fault | a (crash; rule B) | none | an error by default; `reproduce` maps on and ends with status 139, named | – |
| FS-1090 | FreeSurfer 8.2.0 `mri_robust_template --mapmov` with one name (one 4-D input) | the mapped inputs are written as one 4-D image with a default header (1 mm voxels, a default orientation and centre), not the template's | c (results; rule A) | none | the template's header by default; `reproduce` the default header, named | – |
| FS-1091 | FreeSurfer 8.2.0 `mri_robust_template --conform` | prints 'not implemented, yet' for each input and writes the template resampled trilinearly in its own space, not a conformed one (256^3, 1 mm) as its help says | c (results; rule C: FreeSurfer's documented unfinished feature, kept) | none | kept in both modes, named | – |
| FS-1092 | FreeSurfer 8.2.0 `mri_robust_template --inittp` larger than the number of inputs | the program reads past its list of images (memory contents) | a (memory contents; rule B) | none | an error in both modes, named | the memory contents not reproduced |
| FS-1093 | FreeSurfer 8.2.0 `mri_robust_template --inittp 0` without `--ixforms`, with `--noit` or two inputs | the inputs are mapped with no transform: a segmentation fault | a (crash; rule B) | none | an error by default; `reproduce` ends with status 139, named | – |
| FS-1094 | FreeSurfer 8.2.0 `mri_robust_template --weights --leastsquares` with the global iterations | each input's weights are stored past the end of a list never sized (heap memory) | a (memory; rule B) | none | no weights kept in both modes (FreeSurfer writes none with `--leastsquares` either), named | the heap corruption not reproduced |
| FS-1095 | FreeSurfer 8.2.0 `mri_robust_template --average 3` | builds a dense matrix of (inputs x voxels) rows and voxels columns: no image of a useful size fits in memory (two 16^3 images: 128 MiB, a 256^3 head: petabytes) | a (memory exhaustion; rule B) | none | an error above 2,048 voxels in both modes, computed below, named | – |
| FS-1096 | FreeSurfer 8.2.0 `mri_robust_template`, an output that cannot be written (the template, a transform, an intensity file, a mapped input, weights) | the program prints the writer's message and ends with status 0 | c (exit status; rule A) | a pipeline sees success without the file | status 1 after the program's messages by default; `reproduce` 0, named | – |
| FS-1097 | FreeSurfer 8.2.0 `mri_robust_template` with one 4-D input and no `--inittp` | the random initial target is drawn among the command line's one name: always frame 1 | c (results; rule C: the initial target is arbitrary by design, frame 1 as good as any) | none | kept in both modes, named | – |
| FS-1098 | FreeSurfer 8.2.0 `mri_robust_template --debug` with a `--template` in a folder | the debug files go to the template's folder name cut two bytes short (`out/t.mgz`: into the working folder with the prefix `ou`) | c (results; rule A) | none (no debug output in fMRIPrep or recon-all) | the template's folder by default; `reproduce` FreeSurfer's, named | – |
| FS-1099 | FreeSurfer 8.2.0 `mri_robust_template --affine` without `--fixtp`, a transform with an eigenvalue on the nonpositive real axis (a reflection, a zero eigenvalue) | prints that the principal matrix logarithm is not defined, then goes on to a logarithm that is not the principal one, which nearly always ends in 'Result too imaginary to ignore!' (status 1) | c (results; rule B) | none (fMRIPrep and recon-all pass `--fixtp`) | the message and status 1 by default; `reproduce` goes on, named | – |
| FS-1100 | FreeSurfer 8.2.0 `mri_robust_template --affine` without `--fixtp`, a transform whose eigenvalues fall into separate groups (more than 0.1 apart), one of them holding two or more | a term is left out of the equations that connect the groups: the matrix logarithm, and the mean space, are wrong (FreeSurfer then usually ends with 'Result too imaginary to ignore!') | c (results; rule A) | none | computed correctly by default; `reproduce` FreeSurfer's, named | – |
| FS-1311 | FreeSurfer 8.2.0 `mri_robust_template --affine` without `--fixtp` | the matrix exponential of the mean space computes with numbers read from memory it does not own (uninitialized memory in the official build): the mean space is NaN or arbitrary on every such call | a (memory contents) | none | the numbers the method defines (Higham's Pade coefficients) in both modes, named | the memory contents not reproduced |
| FS-1312 | FreeSurfer 8.2.0 `mri_robust_template --affine` without `--fixtp` | the matrix logarithm ends the program ('Result too imaginary to ignore!', status 1) when the imaginary part of its intermediate result passes 10 n 2^-52 times the result's one-norm, a bound below the rounding of its own complex arithmetic: about one ordinary near-identity transform in twenty is refused | c (exit status; rule A) | none | refused only above sqrt(2^-52) times the norm by default; `reproduce` FreeSurfer's bound, named | – |
| FS-1313 | FreeSurfer 8.2.0 `mri_coreg` with more than 10 `--sep` | the spatial scales past the 10 it keeps are written past its list: with 11 the program runs as many scales as the 11th's value says (memory contents) | a (memory) | none (fMRIPrep and bbregister pass one) | a clear error in both modes, named | the memory layout not reproduced |
| FS-1314 | FreeSurfer 8.2.0 `mri_coreg --threads`/`--nthreads` with an argument that is no number | sets the thread count from a value never written | a (memory contents) | none | the count left as it was, named | – |
| FS-1315 | FreeSurfer 8.2.0 `mri_coreg --s` without FreeSurfer's environment (FREESURFER_HOME or its colour table missing), or a subject file name of 3,000 bytes or more | crashes (segmentation fault; its buffered standard output lost) | a (crash) | none (fMRIPrep's environment has both) | a clear error by default; `reproduce` status 139 after the output FreeSurfer's buffer had written out | – |
| FS-1316 | FreeSurfer 8.2.0 `mri_coreg --par2mat` and `--rms` with a number that does not read | go on with values never written (memory contents) | a (memory contents) | none | taken as 0 in both modes, named | – |
| FS-1317 | FreeSurfer 8.2.0 `mri_coreg --rms` with two or three arguments, an output file that does not open, a registration without a matrix | reads its missing names past the command line, writes through no file: crashes | a (crash) | none | a clear error by default; `reproduce` status 139 | – |
| FS-1318 | FreeSurfer 8.2.0 `mri_coreg --lrrev` of a transform whose source volume has no left-right axis | writes outside its vector | a (memory) | none | a clear error in both modes, named | the memory corruption not reproduced |
| FS-1319 | FreeSurfer 8.2.0 `mri_coreg`'s brute-force search with a step that does not advance the parameter (`--bf-lim 0`, a negative `--bf-nsamp`, a step below the parameter's precision) | never ends | a (hang) | none (fMRIPrep and bbregister keep the defaults) | a clear error in both modes, named | the hang not reproduced |
| FS-1320 | FreeSurfer 8.2.0 `mri_coreg`'s saturation percentile when its place rounds to the last value or beyond (`--sat 100`; the default 99.99 on a volume of fewer than 5,000 voxels) | reads one value past its sorted values (memory contents: 0 in every case measured) | a (memory contents; rule A) | none (fMRIPrep's BOLD references have more voxels) | the last value by default; `reproduce` 0, named | the other memory contents not reproduced |
| FS-1321 | FreeSurfer 8.2.0 `mri_coreg` with parameters or matrices that are not numbers (`--rot nan ...`) | samples outside its volumes | a (out of bounds) | none | a clear error in both modes, named | the reads not reproduced |
| FS-1322 | FreeSurfer 8.2.0 `mri_coreg --dof` above 12 with the default schema | reads and writes past its 12 parameters (memory corruption: the run ends normally with a result that depends on memory) | a (memory) | none | a clear error in both modes, named | the memory contents not reproduced |
| FS-1323 | FreeSurfer 8.2.0 `mri_coreg --sep 0` or a negative `--sep` | `--sep 0` divides by zero at that separation's first histogram (SIGFPE); a negative one samples nothing on a small reference and never ends on a larger one | a (crash, hang) | none | a clear error by default; `reproduce` `--sep 0`'s SIGFPE (status 136) after the output FreeSurfer's buffer had written out, a negative separation FreeSurfer's way where it ends and an error where it never ends | the hang not reproduced |
| FS-1324 | FreeSurfer 8.2.0 `mri_coreg --init-cost-only`, `--params`, `--final-cost` whose file does not open | writes through no file and crashes (standard output after the last matrix print lost) | a (crash) | none | a clear error by default; `reproduce` status 139 after the output FreeSurfer's buffer had written out | – |
| FS-1325 | FreeSurfer 8.2.0 `mri_coreg` with a singular final voxel-to-voxel matrix, or `--conf-ref` with a reference that does not conform | writes a registration without a matrix (or goes on with no volume) | a (null pointer) | none | a clear error in both modes, named | – |
| FS-1326 | FreeSurfer 8.2.0 `mri_coreg --landmarks` with a pair file whose first line does not hold every number | uses values never written (memory contents; a later line's missing numbers keep the previous line's) | a (memory contents) | none | taken as 0, named | the memory contents not reproduced |
| FS-1327 | FreeSurfer 8.2.0 `mri_coreg --landmarks` with points whose least-squares system is singular (fewer than four points in general position, three in 2-D) | goes on with no matrix: with RAS coordinates it crashes (the output LTA left empty), with VOX and TKR ones a matrix error ends it (status 252) | a (null pointer) | none | a clear error by default; `reproduce` FreeSurfer's end, named | – |
| FS-1328 | FreeSurfer 8.2.0 `AntsN4BiasFieldCorrectionFs` with an input or mask volume that cannot be read | goes on without it and crashes after the reader's message (status 139, standard output's buffer lost); with `--rescale-only` an unreadable mask is not used, without a message | a (crash) | none (`mri_nu_correct.mni` passes its own input) | a clear error by default (status 1 after the reader's message); `reproduce` status 139 | – |
| FS-1329 | FreeSurfer 8.2.0 `AntsN4BiasFieldCorrectionFs --rescale` with `--mask` | the voxels outside the mask are set to 0 and then given the rescaled value like the others: the mask changes only the mean | c | none (no script passes `--rescale`) | corrected by default (they stay 0), named (rule A); `reproduce` FreeSurfer's | – |
| FS-1330 | FreeSurfer 8.2.0 `AntsN4BiasFieldCorrectionFs` and `AntsDenoiseImageFs` on inputs ITK refuses: a mask whose shrunk grid lies elsewhere or is smaller, a first fitting level of 0 iterations, an axis the shrink leaves 1 voxel long (a single slice, a shrink factor larger than an axis or negative), a voxel size of 0 | an uncaught ITK exception: the program aborts (status 134) with libstdc++'s message naming the official build's source files and an object's address | a (abort) | none | a clear error by default (`error: ITK's <class>: <description>`, status 1); `reproduce` the abort's message (the address as `0x0`) and status 134, named | the address not reproduced |
| FS-1331 | FreeSurfer 8.2.0 `AntsN4BiasFieldCorrectionFs --iters` with a negative count | takes it as about 4.3 billion iterations, which with its convergence threshold of 0 end only if the bias field stops changing exactly | a (hang) | none | a clear error by default, named; `reproduce` runs them | – |
| FS-1332 | FreeSurfer 8.2.0 `AntsN4BiasFieldCorrectionFs --threads-nondetermistic` above 1 | the output depends on the thread count (measured on a head: every voxel of the head differs from the one-thread output, by up to 0.0024 at 4 threads and 0.0031 at 8; the same bytes again at the same count) | b | none (recon-all runs it at one thread; `mri_nu_correct.mni --threads` passes it) | the one-thread output for any thread count in both modes, named | the thread-count dependence not reproduced |
| FS-1333 | FreeSurfer 8.2.0 `AntsDenoiseImageFs` with an input that cannot be read | goes on without it and crashes after the reader's message (status 139) | a (crash) | none | a clear error by default (status 1); `reproduce` status 139 | – |
| FS-1334 | FreeSurfer 8.2.0 `AntsDenoiseImageFs` whose output cannot be written | ends with status 0 (only the writer's message tells) | c | none | corrected by default (the writer's status), named (rule A); `reproduce` status 0 | – |
| FS-1335 | FreeSurfer 8.2.0 `AntsN4BiasFieldCorrectionFs` (ITK 4.13.2's N4: ANTS-40) | the zero and negative voxels N4 uses stay in its log image as they are: without a mask, the conformed head's zero voxels take part in the bias field's histogram and fit as an intensity of 1 | c | every recon-all call (`mri_nu_correct.mni --ants-n4`, no mask): with the correction `nu0.mgz` differs in 29-59 % of the head's voxels on the six recorded heads | kept in both modes, named (rule C until measured on recon-all's stream once the surfaces are ported, beside FS-1286, FS-1294 and FS-1297; the orchestrator, 2026-11-30); larmorx's own N4 corrects ANTS-40 by default; the program's Rust interface can ask for the correction (`N4Settings::correct_zeros`), never its command line | the rule D measurement |
| FS-1336 | FreeSurfer 8.2.0 `mri_robust_register`'s Powell registration (every `--cost` but `ROB` and `ROBENT`) on more than one thread | the cost's partial sums from OpenMP's threads meet in the order the threads finish, so the printed costs and at times the transform change from run to run (measured on fMRIPrep's call with `--cost LS --powelltol 0.1` on ds000228-sub-pixar008: at 4 and 8 threads every run's printed costs differ from the one-thread run's and from each other; one of two runs at 8 threads wrote another transform) | b | none (fMRIPrep's and recon-all's calls use the robust cost, whose output is the same at 1, 4 and 8 threads) | the one-thread result for any thread count in both modes, named when the count is above 1 | the run-to-run dependence not reproduced |
| FS-1343 | FreeSurfer 8.2.0 `mri_nu_correct.mni` | without `bc` on the `PATH` the script stops (`ERROR: OS is missing bc (binary calculator) utility`, status 1) before it corrects anything; it needs bc only for the rescale's ratio of two means | e | none (Linux systems have bc; a container without it fails) | corrected by default (rule A): larmorx computes the ratio as GNU bc 1.07.1 prints it and goes on (`which bc`'s line printed as found, or `bc: Command not found.`); `reproduce` stops | none |
| FS-1344 | FreeSurfer 8.2.0 `mri_nu_correct.mni` | an argument holding the text `--version` anywhere (a file `sub-01--version.mgz`) prints the version and stops with status 1, nothing done | e | none | corrected by default (rule A): only the argument `--version`; `reproduce` as FreeSurfer | none |
| FS-1345 | FreeSurfer 8.2.0 `mri_nu_correct.mni` | the help says `--n`'s default is 4 (it is 1); MNI N3's options (`--n`, `--proto-iters`, `--distance`, `--stop`, `--fwhm`, `--shrink`, `--lambda`) are accepted and ignored with `--ants-n4` (recon-all's classic call passes three); `--version` ends with status 1; `--log /dev/null` prints `mv: cannot move '/dev/null' to '/dev/null.bak': Permission denied` | f | none | kept in both modes (rule C), register only | none |
| FS-1371 | FreeSurfer 8.2.0 `mri_em_register`'s EM alignment after each search | runs with a likelihood clamp of 0 (the final alignment alone gets the program's clamp), so its criterion is nearly flat (its printed `-log(p)` is `-0.0`, L-BFGS's line search fails at once), and its result is then replaced by the search's transform | c | every recon-all call: standard output, the log's lines and the printed step numbers only (the transform does not depend on it) | kept in both modes (rule C) | – |
| FS-1372 | FreeSurfer 8.2.0 `mri_em_register`'s stable atlas samples at a grid point without a label | reads a count before its array of label counts (memory it does not own) after the random draw | a (memory) | none (the point is skipped whatever the read gives) | the point skipped without the read, in both modes | – |
| FS-1373 | FreeSurfer 8.2.0 `mri_em_register`'s stable atlas samples of the unknown label | the intended test of the region's mean intensity against the atlas's intensity bounds compares two arrays' addresses; the official build always passes it | a (unspecified) | every call (the recorded heads' unknown samples, e.g. 1,403 of 3,292 on ds000005's first call) | kept in both modes (rule C) | – |
| FS-1374 | FreeSurfer 8.2.0 `mri_em_register` with an output whose name without folder and extension has 100 characters or more | copies it into a fixed 100-byte buffer, which the official build checks: it aborts at once (`*** buffer overflow detected ***: terminated`, status 134) | a (checked overflow) | none | the whole name by default, named; `reproduce` aborts as FreeSurfer does (measured by relay 58's probe: 99 characters run, 100, 104, 105 and 110 abort) | – |
| FS-1375 | FreeSurfer 8.2.0 `mri_em_register` with an option missing its value(s), or `-lscale` with a label outside the label table | reads past its arguments (a crash), writes past the label scales | a (crash) | none | a clear error by default (status 1), named; `reproduce` status 139 | – |
| FS-1376 | FreeSurfer 8.2.0 `mri_em_register -skull` | only widens the neighbourhood that admits unknown-label samples (to 5); the behaviour meant for an atlas with skull (brain labels left out of the samples, the neck removed before the translation search, the stronger intensity threshold) never runs | c | recon-all's classic stream (its first call) | kept in both modes (rule C: the recorded transforms depend on it) | – |
| FS-1377 | FreeSurfer 8.2.0 `mri_em_register -baby`, `-renorm`, `-example` (a label's or tissue class's mode) | counts each atlas class mean into 256 bins of whole intensities without checking the bin: a mean outside 0 to 255 is counted outside them (memory it does not own) | a (memory) | none (recon-all's atlases stay within 0 to 255) | the mean left out, in both modes, named | – |
| FS-1378 | FreeSurfer 8.2.0 `mri_em_register -baby`, `-renorm`, `-example` with a label or class no atlas class counts | takes as its mode the value before the bins (memory it does not own; 0 with glibc's allocator, so `-renorm` falls back to the left lateral ventricle's mean) | a (memory) | none | 0, in both modes, named | – |
| FS-1379 | FreeSurfer 8.2.0 `mri_em_register -lh` / `-rh` with an atlas node that holds no class where the removed hemisphere is the most likely label | writes the unknown label through an empty class: a crash | a (crash) | none (recon-all's atlases have classes at every node) | the node left without classes by default, named; `reproduce` status 139 | – |
| FS-1380 | FreeSurfer 8.2.0 `mri_em_register -t2mask` / `-amask` with a T2 volume that cannot be read | names the `-mask` volume in its message (`(null)` without `-mask`) | f | none | the T2 volume named by default; `reproduce` FreeSurfer's message | – |
| FS-1381 | FreeSurfer 8.2.0 `mri_em_register -t` with a transform that is not voxel to voxel | prints, as the transform's type, a number taken from the memory address of the file's name | a (format) | none | the type printed, in both modes, named | the address (not reproducible) |
| FS-1382 | FreeSurfer 8.2.0 `mri_em_register -t` / `-l` with a nonlinear morph | reads the morph as a linear transform array (memory contents, or a crash) | a (memory) | none | a clear error, in both modes, named | memory contents |
| FS-1383 | FreeSurfer 8.2.0 `mri_em_register -contrast` | says its contrast samples are no longer supported, then crashes on the missing samples | a (crash) | none | a clear error by default (status 1); `reproduce` status 139 | – |
| FS-1384 | FreeSurfer 8.2.0 `mri_em_register -renorm` with a line after the first that does not hold a label and an intensity | keeps the values of the line before | c | none | a clear error by default; `reproduce` FreeSurfer's | – |
| FS-1385 | FreeSurfer 8.2.0 `mri_em_register -rh` (an atlas without the left hemisphere) | prints, as the white matter mean it then resets, a value it never set (memory contents) | a (memory: never written) | none (standard output only) | the right hemisphere's mean by default; `reproduce` 0, named | memory contents |
| FS-1386 | FreeSurfer 8.2.0 `mri_em_register -renorm` with a first line that does not hold a label and an intensity | uses values never set (memory contents) | a (memory: never written) | none | a clear error by default; `reproduce` 0, named | memory contents |
| FS-1387 | FreeSurfer 8.2.0 `mri_em_register -samples` | writes its samples once before it has chosen any, and crashes | a (crash) | none | each scale's samples written by default, named; `reproduce` status 139 | – |
| FS-1388 | FreeSurfer 8.2.0 `mri_em_register -norm` with an input of odd extent | reads its smoothed bias field one voxel past each row's end (the next row's first voxel; past the field's end, memory it does not own) | a (memory) | none (recon-all's volumes are 256 voxels wide) | the nearest voxel by default; `reproduce` the next row's voxel (1 past the field's end), named | past the field's end |
| FS-1389 | FreeSurfer 8.2.0 `mri_em_register -norm` with an input of type `int` or `long` | says it cannot normalize that type, then crashes writing no volume | a (crash) | none | a clear error by default; `reproduce` status 139 | – |
| FS-1390 | FreeSurfer 8.2.0 `mri_em_register -example` | walks its example segmentation's slices up to its number of rows, not its number of slices (fewer slices, or slices it does not have) | c | none (cubic volumes) | every slice by default; `reproduce` the rows' number where it is the smaller, named | more rows than slices (memory) |
| FS-1391 | FreeSurfer 8.2.0 `mri_em_register -example` with a negative label in its segmentation | counts it before its tables (memory it does not own) | a (memory) | none | a bad label (FreeSurfer's message for labels above the table), in both modes, named | memory contents |
| FS-1392 | FreeSurfer 8.2.0 `mri_em_register -insert` with a cube more than 500 voxels past the volume | reads past the volume's index tables (memory it does not own) | a (memory) | none | clamped to the volume, in both modes, named | memory contents |
| FS-1394 | FreeSurfer 8.2.0 `mri_em_register`'s nine-parameter search with a criterion that is not a number (seen with `-var` at a second scale) | takes every iteration as a good step and never ends (printing the same lines forever) | a (hang) | none | such an iteration counts as no improvement by default, so the search ends, named; `reproduce` a clear error (status 1) | the endless loop |
| FS-1401 | FreeSurfer 8.2.0 `mri_ca_register` (`gcamJacobianTerm`) | the Jacobian gradient term is meant to be limited to `jac_scale` (10) times the largest gradient norm where a node's norm passes 1, but the largest norm is always read as 0 in the OpenMP build (the per-thread maxima are filled into private copies), so the limit never applies | c | every recon-all aseg run (classic stream): the registration's Jacobian term is unlimited; the recorded talairach.m3z are FreeSurfer's as built | kept in both modes (rule D: whether the intended limit helps is to be measured once the registration runs) | none |
| FS-1402 | FreeSurfer 8.2.0 `mri_ca_register` (`gcamSmoothnessEnergy`) | the smoothness energy is summed as a reproducible ROMP loop over groups of x whose width is the morph's width over the thread count, so its last bits depend on the number of threads (ds000005's recorded final positions: 0x411575e023c0e60f at one thread, 0x411575e023c0e666 at four) | b | the energy decides line searches and convergence: an output can in principle change with the thread count (the six recorded heads' talairach.m3z are identical at 1 and 4 threads: track E's black-box fact) | the one-thread value for any thread count, in both modes | reproduce does not give FreeSurfer's other thread counts' bits |
| FS-1403 | FreeSurfer 8.2.0 `mri_ca_register` (`remove_label_outliers`) | when an outlying label distance is removed at a node of the morph grid's first or last row, its neighbours above and below are read past the grid's node arrays (memory contents) | a (out of bounds) | none on the recorded runs (label nodes lie next to white matter under the hippocampus, never on the grid's faces) | the missing neighbour taken as absent, with a notice, in both modes | the memory contents are not reproduced |
| FS-1404 | FreeSurfer 8.2.0 `mri_ca_register` (`gcamLabelTermPostAntConsistency`) | the consistency check means to spare label nodes placed by hand (`-twm`) but tests the morph's own status instead of the node's, so they are cleared too | c | none without `-twm` (not ported yet); every recorded run is FreeSurfer's as built | kept in both modes (to be decided by rule D when `-twm` is ported) | none |
| FS-1405 | FreeSurfer 8.2.0 `mri_ca_register` (`gcamFindOptimalTimeStep`) | the step search's diagnostic line (`#FOTS# QuadFit found better minimum ...`) can never print: the diagnostics are switched off for the search and the line is tested before they are restored | f | none | the same in both modes (nothing printed) | none |
| FS-1406 | FreeSurfer 8.2.0 `mri_ca_register` (`GCAMregister`) | with two passes (`-scale_smoothness 0`) the coefficients are relaxed between passes: the smoothness and elastic ones divided by 4, the distance one (`-distance`) by 16 (divided twice) | c | none (recon-all's call: one pass, no distance term) | kept in both modes (the distance term is not ported yet; rule D when it is) | none |
| FS-1407 | FreeSurfer 8.2.0 `mri_ca_register` (`GCAMremoveNegativeNodes`) | when smoothing the deformation leaves folds, the Jacobian-only descent that removes the rest sets the time step back to `parms->orig_dt` after each step; `mri_ca_register` leaves that at 0 until its last registration, so every later step's search starts from 0 (taken as 1e-6 with `orig dt = 0 in gcamFindOptimalTimeStep`) instead of the first step's 0.1 | c | none on the recorded heads (the descent is never reached: every unfolding ends without folds) | kept in both modes, with a notice (rule D when a call reaches it) | none |
| FS-1408 | FreeSurfer 8.2.0 `mri_ca_register` (`get_option`) | an option last on the command line without its value(s) reads past the arguments (the null pointer `argv[argc]`, then the environment's strings): a value converted (`atof`, `atoi`, `sscanf`) or opened (`-T`'s `TransformRead`) there crashes the program (SIGSEGV); a name only kept is printed as `(null)` and the program then shows its help (status 1) | e | none (recon-all gives every value) | corrected: a clear error, status 1; `reproduce`: the crash or the `(null)` line and the help | none |
| FS-1409 | FreeSurfer 8.2.0 `mri_ca_register` (`main`) | a T2 volume (`-t2mask`, `-amask`) that cannot be read is named in the error message by the `-mask` file's name (`(null)` without `-mask`) | f | none | corrected: the T2 volume's name | none |
| FS-1410 | FreeSurfer 8.2.0 `mri_ca_register` (`write_vector_field`) | `-vf` with a file that cannot be opened (a missing folder, no permission) writes the vector field through a null stream: a crash | a | none | corrected: a clear error, status 1; `reproduce`: the crash (status 139) | none |
| FS-1411 | FreeSurfer 8.2.0 `mri_ca_register` (`main`) | each input's TR, flip angle and TE are kept for the FLASH model of a parameter or FLASH atlas before `-TR`, `-TE` and `-alpha` override them, so the options change only the inputs' header and the model uses the files' values (`mri_ca_normalize` keeps them after its override) | c | none (recon-all's atlas is neither a parameter nor a FLASH atlas; no option given) | corrected (rule A): the given values, with a notice | none |
| FS-1412 | FreeSurfer 8.2.0 `mri_ca_register` / `mri_ca_label` (`GCAcomputeRenormalizationWithAlignment`) | an image of a type `MRIvalRangeFrame` does not read (64-bit integers, for one): the range is reported unsupported and `fmin`, `fmax` stay unset, so the structures' histograms are built from memory contents | a (memory: never written) | none (recon-all's `norm.mgz` is bytes) | corrected: the frame's range through `MRIgetVoxVal`; `reproduce`: 0 and 0 (memory contents cannot be reproduced), with the notice | the memory contents |
| FS-1413 | FreeSurfer 8.2.0 `mri_ca_register` / `mri_ca_label` (`GCAcomputeRenormalizationWithAlignment`, `FS_USE_HISTO_COMBOS`) | a combined histogram (caudate, medial temporal lobe) or a label's atlas histogram without a peak is read at bin -1, before the histogram's first value | a (out of bounds) | none (the variable is not set by recon-all) | 0 read there in both modes (the label's fit is then rejected), with the notice; the official program's result on the renormalization case is the same | the memory contents |
| FS-1414 | FreeSurfer 8.2.0 `mri_ca_register` / `mri_ca_label` (`GCAcomputeRenormalizationWithAlignment`, `DIAG_VERBOSE`) | `norm_offset.plt` naming a label outside the label table: written outside the label arrays | a (out of bounds) | none (diagnostic setting) | a clear error, status 1, in both modes | the write outside the arrays |
| FS-1415 | FreeSurfer 8.2.0 `mri_ca_register` / `mri_ca_label` (`GCAcomputeRenormalizationWithAlignment`, `DIAG_VERBOSE`) | `norm_offset.plt` (which the same step writes) is read until `fscanf` fails, which ends the program (`... Did not fscanf 3 items`, status 1) unless its last line is the last label: a second run with the setting in the same folder always stops | c | none (diagnostic setting) | corrected (rule A): the reading stops at the end of the file; `reproduce`: the stop | none |
| FS-1416 | FreeSurfer 8.2.0 `mri_ca_register` / `mri_ca_label` (`GCAcomputeRenormalizationWithAlignment`, `DIAG_VERBOSE`) | `norm_offset.plt` that cannot be opened for writing is written through a null stream: a crash | a | none (diagnostic setting) | corrected: a clear message, status 1; `reproduce`: the crash (status 139) | none |
| FS-1417 | FreeSurfer 8.2.0 `mri_ca_register` / `mri_ca_label` (`GCAcomputeRenormalizationWithAlignment`) | with an atlas of several inputs, each input's image histogram is fitted against the atlas's histogram of the first input's means; for an image of bytes the inputs after the first never reach a fit (the erosion of bytes keeps only the first frame) | c | none (recon-all's and fMRIPrep's atlas has one input) | kept in both modes (rule D: no multi-input atlas to measure against), with a notice when an input after the first is renormalized | none |
| FS-1441 | FreeSurfer 8.2.0 `mri_em_register -exvivo` | takes each atlas label's new mean from the image at the atlas nodes mapped into it through a transform inverse that was never computed (the identity, or that of a transform read with `-t`), so the medians come from the wrong voxels | c | none (recon-all never uses `-exvivo`) | the registration's own inverse by default, named when it differs; `reproduce` the stale one | – |
| FS-1442 | FreeSurfer 8.2.0 `mri_em_register -exvivo` when an atlas node maps to an image voxel whose own place in the atlas lies outside the prior grid (at once on a moved head, with FS-1441) | crashes | a (crash) | none | that node left out of the new means by default, named; `reproduce` status 139 | – |
| FS-1443 | FreeSurfer 8.2.0 `mri_em_register -exvivo` | writes the edited atlas to `exvivo.gca` in the working folder whatever the output's folder, and uses its tissue-contrast criterion for every search | c | none | kept in both modes (rule C) | – |
| FS-1444 | FreeSurfer 8.2.0 `mri_em_register -w` (snapshots) | writing a snapshot makes the program's transform share the search's working matrix, so each pass keeps the EM alignment's result it otherwise discards (FS-1371; that alignment runs with a clamp of 0 and did not move on the probe's heads) | c | none | the snapshots leave the transform as without `-w` by default, named when it changes it; `reproduce` FreeSurfer's | – |
| FS-1445 | FreeSurfer 8.2.0 `mri_em_register` with a parameter or FLASH atlas without neighbour statistics | crashes mapping it to the input's sequences (it copies neighbour lists the atlas does not have) | a (crash) | none | mapped without them by default, named; `reproduce` status 139 | – |
| FS-1446 | FreeSurfer 8.2.0 `mri_em_register` mapping a FLASH atlas to other sequences, at a class whose source sequences' Jacobian has no pseudo-inverse | crashes | a (crash) | none | that class's covariance the identity by default, named; `reproduce` status 139 | – |
| FS-1447 | FreeSurfer 8.2.0 `mri_em_register -flash_parms` with more than 1000 lines | writes past its tables (memory it does not own) | a (memory) | none | every line kept, in both modes, named | memory contents |
| FS-1448 | FreeSurfer 8.2.0 `mri_em_register -debug_label` with a FLASH mapping | prints the label's mean intensities from sums that start from memory never written | a (memory: never written) | none (standard output only) | from 0, in both modes, named | memory contents |
| FS-1449 | FreeSurfer 8.2.0 `mri_em_register` mapping a FLASH atlas whose sequences give a signal of 0 (a flip angle of 0) | prints a message and stops with status 0, as if it had succeeded | c | none | status 1 by default (the same message); `reproduce` 0 | – |
| FS-1450 | FreeSurfer 8.2.0 with several inputs (multispectral atlases: `mri_em_register`'s log probability, well-fitting count and sample posteriors) | loads the atlas samples' covariance matrices with their lower triangle left 0, so the samples' determinants and Mahalanobis distances ignore half the covariances | c | none (recon-all's calls have one input) | the symmetric matrix by default, named; `reproduce` FreeSurfer's | – |
| FS-1461 | FreeSurfer 8.2.0 `mri_ca_normalize`'s control points (recon-all's call) | moves a control point whose neighbourhood is not uniform to the first uniform neighbour it finds, but gives it the neighbour's row offset as its slice offset, so the point lands on another voxel than the one found uniform (the region's intensity peak is taken there) | c | recon-all's `norm.mgz` on every recorded head (ds000005: 60,803 of 1.48 M brain voxels differ by 1, 7 by 2, together with GLIBC-07) | the neighbour found by default (rule A), noted when they differ; `reproduce` FreeSurfer's voxel | – |
| FS-1462 | FreeSurfer 8.2.0 `mri_ca_normalize` on a volume whose smallest value is above 0 (no mask) | counts the control points' intensities in a histogram sized by the volume's range, not its largest value: past it (the official program then aborts in glibc's heap check) | a (memory) | none (recon-all masks the input: its smallest value 0) | the histogram grows to hold the value by default, noted; `reproduce` the count dropped | memory contents |
| FS-1463 | FreeSurfer 8.2.0 `mri_ca_normalize` with a histogram of control points without a peak | reads the bin before the first, and with several inputs leaves later inputs' region means as an earlier region set them (never set at first) | a (memory) | none | 0 in both modes, noted | memory contents |
| FS-1465 | FreeSurfer 8.2.0 `mri_ca_normalize` with an option missing its value at the end of the arguments | reads the end of its arguments: a name prints as `(null)` before the usage message, a number crashes | a (crash) | none | a clear error by default (status 1); `reproduce` FreeSurfer's | – |
| FS-1466 | FreeSurfer 8.2.0 `mri_ca_normalize`'s atlas normalization of a volume of odd extent | pads its smoothed bias field (a voxel short) with 0 before the last smoothing: the last plane made 0, its neighbours darkened | c | none (recon-all's volumes are 256 wide) | the field's last plane repeated by default (rule A), noted; `reproduce` 0 | – |
| FS-1467 | FreeSurfer 8.2.0 `mri_ca_normalize -long` with an atlas label of 1000 or more | writes past its tables of label means | a (memory) | none | tables that hold every label, both modes, noted | memory contents |
| FS-1468 | FreeSurfer 8.2.0 `mri_ca_normalize -long` with `-seg` | regularizes an atlas it has not read: a crash | a (crash) | none | the regularization skipped by default; `reproduce` status 139 | – |
| FS-1469 | FreeSurfer 8.2.0 `mri_ca_normalize -fsamples` | marks a control point rejected as an outlier at the voxel of another point of its region | c | none (a diagnostic file) | the outlier's own voxel by default (rule A), noted; `reproduce` FreeSurfer's | – |
| FS-1470 | FreeSurfer 8.2.0 `mri_ca_normalize -t2mask` / `-amask` with a T2 volume that cannot be read | names the `-mask` volume in its message (`(null)` without one) | f | none | the T2 volume named by default; `reproduce` FreeSurfer's message | – |
| FS-1471 | FreeSurfer 8.2.0 `mri_ca_normalize -renorm` with a line after the first that does not hold a label and an intensity | keeps the numbers of the line before | c | none | a clear error by default (rule B); `reproduce` FreeSurfer's | – |
| FS-1472 | FreeSurfer 8.2.0 `mri_ca_normalize` with an atlas of several inputs | copies as many class means into each control point as the class has covariances, past the point's and the class's means | a (memory) | none (recon-all's calls have one input) | the means copied, both modes, noted | memory contents |
| FS-1473 | FreeSurfer 8.2.0 `mri_ca_normalize` with an odd number of arguments after its options | reads one input more than it has outputs for: runs, writes the first outputs and crashes writing the last (a name past its arguments) | a (crash) | none | a clear error at once by default (rule B); `reproduce` the run and status 139 | – |
| FS-1474 | FreeSurfer 8.2.0 `mri_ca_normalize` with an option missing two or more values at the end of the arguments | reads the environment's strings past its arguments as the later values | a (memory: the environment) | none | a clear error by default; `reproduce` empty strings, noted | the environment's strings |
| FS-1475 | FreeSurfer 8.2.0 `mri_ca_normalize -seg` / `-aseg` on a volume of odd extent | reads its smoothed bias field past its end | a (memory) | none (recon-all does not use these options) | the field's nearest voxel by default, noted; `reproduce` the value at the flat position (1000 past the field) | past the field's end |
| FS-1476 | FreeSurfer 8.2.0 `mri_ca_normalize -seg` / `-aseg` on a volume of another type than bytes, shorts, unsigned shorts or floats | prints `unsupported input type` and crashes | a (crash) | none | a clear error by default; `reproduce` status 139 | – |
| FS-1477 | FreeSurfer 8.2.0 `mri_ca_normalize -renorm` with a first line that does not hold a label and an intensity | uses numbers never set | a (memory: never written) | none | a clear error by default (rule B); `reproduce` 0 and 0, noted | memory contents |
| FS-1481 | FreeSurfer 8.2.0 `mri_ca_register` (its step search) | when the search's first (smallest) candidate step leaves negative nodes, the search lowers its lower bound tenfold but tries the same step again; under the no-folds rule it then returns no step, so the descent's step moves nothing although a smaller step might not fold | c | recon-all's registrations 1 and 2 (the no-folds rule) when it happens (to be measured) | kept in both modes (rule D) | – |
| FS-1482 | FreeSurfer 8.2.0 `mri_ca_register` (its renormalisation by structure alignment, `-align-after`) | the renormalisation is meant to use the morph the first registration made, but uses the affine's placement (the map from input voxels to the atlas made with the initial morph is never replaced): the structures, intensity histograms and label scales come from the affine registration alone | c | recon-all's every run (its `-align-after` call): the atlas means of the later registrations and so the morph and the labels (to be measured) | kept in both modes (rule D) | – |
| FS-1393 | FreeSurfer 8.2.0 `mri_em_register -insert` at an atlas node whose label list is full (every node read from a file) or a prior point without a list | writes the new label past the list's end (memory it does not own; harmless in the probe) | a (memory) | none | the list grows, in both modes, named | – |
| HDF-01 | HDF5 1.12 `H5T__conv_f_f` | non-native floats converted with state carried from one element to the next | c | none (fMRIPrep's are native floats) | corrected by default (`upstream_defects`, 2026-10-16) | – |
| PIPE-01 | nipype, niworkflows | `shrink_factor=2` dropped: the BOLD reference's N4 shrinks by 4 | c | every run | not a tool defect | later (decided 2026-10-23: when larmorprepx is built) |
| PIPE-02 | fMRIPrep `ResampleSeries`, OpenBLAS | volumes corrupted when OpenBLAS runs threads | b | outside fMRIPrep's image | thread-independent | – |
| PIPE-03 | fMRIPrep `ResampleSeries` | Jacobian along the wrong target axis | c | PEPOLAR, non-native spaces | corrected by default (`upstream_defects`, 2026-10-11) | – |
| PIPE-04 | nitransforms | `.h5` composites read in name order | c | latent | corrected by default (`upstream_defects`, 2026-10-11) | – |
| PIPE-05 | nitransforms | no displacement beyond a field's last nodes | c? | 2.9 % of MNI points | reproduces | later (decided 2026-10-23: when larmorprepx is built) |
| PIPE-06 | nitransforms, fMRIPrep | float32 roundings at every step | d | every run | reproduces | – (D11) |
| PIPE-07 | nitransforms | a one-transform head-motion file applied in world space | c? | one-volume runs | reproduces | later (decided 2026-10-23: when larmorprepx is built) |
| PIPE-08 | fMRIPrep confounds | motion parameters about another centre than mcflirt's | c? | every run | ported (`lx.confounds.fsl_motion_params`, both fMRIPrep releases' forms; the confounds' part, 2026-11-12): fMRIPrep's centre in both modes | later (decided 2026-10-23: when larmorprepx is built) |
| PIPE-09 | fMRIPrep, niworkflows | wrong dtype log lines; a deprecated argument; float64 masks | f | every run | – | – |
| PIPE-10 | fMRIPrep, nipype | options that do nothing | e | their users | – | – |
| PIPE-11 | sMRIPrep | a registration fallback leaves the composite undefined | a | after a failed attempt | – | – |
| PIPE-12 | sMRIPrep | a default that is not an allowed choice | e | none | – | – |
| PIPE-13 | sMRIPrep | the report text prints a module | f | every report | – | – |
| PIPE-14 | sdcflows | `B0FieldTransform.apply` ignores head motion | c | none | ignored with sdcflows' own warning (`lx.sdcflows`, 2026-11-08: a feature sdcflows says it has not enabled; rule C) | – |
| PIPE-15 | nipype `MCFLIRT` | emits `-edge`; expects names mcflirt does not write | e | none | – | – |
| PIPE-16 | nipype `N4BiasFieldCorrection` | `copy_header` writes the corrected image in the input's (integer) type | c? | field-map references (int16) | not a tool defect; decided 2026-10-21: larmorprepx keeps N4's float32 result, `reproduce` fMRIPrep's int16 | – (larmorprepx) |
| PIPE-17 | nitransforms | the first group of an `.h5` file skipped as if it were the composite: one transform fails, a list without a composite loses its first, an empty composite fails | c | none (fMRIPrep's composites) | corrected by default (`upstream_defects`, 2026-10-16) | – |
| PIPE-18 | niworkflows `IntraModalMerge` | `grand_mean_scaling` indexes the series with a mask of the wrong shape: numpy's `IndexError` for every series of two or more volumes | c | none (fMRIPrep leaves it off) | rule A: each volume scaled by the largest median over its own in the mask, with a warning; `reproduce` the `IndexError` (2026-11-09) | – |
| PIPE-19 | niworkflows `IntraModalMerge` | a 6- or 7-dimensional image passes the check for more than four dimensions and is averaged over its fourth axis | c | none | rule B: niworkflows' own error; `reproduce` numpy's mean (2026-11-09) | – |
| PIPE-20 | fMRIPrep `DistortionParameters` | a missing readout time or phase-encoding direction becomes undefined outputs: the run is resampled without its field map, the report still names the correction | c | BOLD runs without readout metadata whose estimator has it | the interface: rule C (its documented design) with a warning; larmorprepx's pipeline: rule B, fMRIPrep's own "Missing readout time information" error; `reproduce` the silent skip with a warning (2026-11-09) | – |
| PIPE-21 | fMRIPrep `ReconstructFieldmap` | the field on the target projected into the field map's space and made positive (a LAS target's voxels reversed), while the resampler reads it on the target's grid: up to 159 Hz on a synthetic LAS target | c | direct field maps on LAS targets (the SyN runs' path) | rule A: the values on the target's grid; `reproduce` fMRIPrep's image (2026-11-09) | – |
| PIPE-22 | nitransforms (fMRIPrep's `itk_mat2txt`) | the `desc-fmap_xfm` parameters written with `"%g"`, read back by every later `ReconstructFieldmap` | c? | every run with a field map (corners within 7.9e-05 mm) | rule C: kept (a correction measured to bring no gain) (2026-11-09) | – |
| PIPE-23 | nipype `is_outlier` (`NonsteadyStatesDetector`) | a median absolute deviation of 0 makes the values at the median 0/0, NaN outliers: every leading volume non-steady | c | none in the oracle runs (a constant or padded series) | rule A: a z-score of 0 at the median; `reproduce` nipype's (2026-11-09); nipype's own `NonSteadyStateDetector` the same (`lx.confounds.nonsteady_state_detector`, the confounds' part, 2026-11-12) | – |
| PIPE-24 | niworkflows `ValidateImage` | nibabel's `get_xyzt_units` raises `KeyError` for a spatial unit code 4 to 7 | c | none | rule A: the translation reported in mm; `reproduce` the `KeyError` (2026-11-09) | – |
| PIPE-25 | fMRIPrep `get_estimator` | with several `B0FieldIdentifier` values on the sources, the estimator is named after one in a set's order; a run whose `B0FieldSource` is another gets none | c | datasets with aliases (sdcflows' own test data) | rule A: the alias reaches its estimator, with a warning; `reproduce` fMRIPrep's (2026-11-09) | – |
| PIPE-26 | niworkflows `DerivativesDataSink` | with two or more list-valued entity inputs the files are matched to the names in a Python `set`'s order | b | none (fMRIPrep's field-map sinks have one) | the entities' sorted order, with a warning (nondeterminism is never reproduced) (2026-11-09) | – |
| PIPE-27 | niworkflows `DerivativesDataSink` | "from float32 to float32": the original type named twice | f | every coerced derivative's log line | rule A (a message): the new type; `reproduce` niworkflows' text (2026-11-09) | – |
| PIPE-28 | niworkflows `DerivativesDataSink` | fewer `compress` values than files (but more than one): Python's `IndexError` | e | none | rule B: a `ValueError`; `reproduce` the `IndexError` (2026-11-09) | – |
| PIPE-29 | niworkflows `DerivativesDataSink` | values out of the integer type's range and NaN cast with numpy's cast (undefined in C) | a | none in the oracle runs | D13's rule: clamped (NaN to 0) with a warning; `reproduce` x86-64's casts (2026-11-09) | – |
| PIPE-30 | niworkflows `DerivativesDataSink` | the header fix sets four voxel sizes on an image that is not 4-D: nibabel's `HeaderDataError` | c | none | rule A: the fourth size only on a 4-D image, the sidecar with the value; `reproduce` the error (2026-11-09) | – |
| PIPE-31 | fMRIPrep `init_single_subject_wf` | derivatives lacking the field map, reference or coefficients file stop the graph's construction with a bare `KeyError` | e | `--derivatives` users with incomplete field-map derivatives | rule B: a `ValueError` naming the identifier and the files; `reproduce` the `KeyError` (2026-11-09) | – |
| PIPE-32 | fMRIPrep `map_fieldmap_estimation` | every participant of a run goes into sdcflows' one registry: a second participant with a `B0FieldIdentifier` an earlier one used stops it with `KeyError: "'<id>' is already  in mapping"` | c | multi-participant runs whose participants share field-map identifiers (allowed by BIDS) | rule A: each participant searched in its own registry (automatic names kept), entries added to the shared one where free, with a warning; `reproduce` the `KeyError` (2026-11-09) | – |
| PIPE-33 | niworkflows `IntensityClip` | an image constant between its percentiles divided by its maximum, 0: NaN, cast to `int16`/`uint8` by an undefined conversion (0 on x86-64) | c | none | rule B: a `ValueError`; `reproduce` niworkflows' result with x86-64's NaN and casts on every platform (2026-11-09) | – |
| PIPE-34 | niworkflows `RobustAverage` | a gathered volume whose mean is 0 after the clipping is divided by it: NaN or infinite voxels, registered and averaged | c | none | rule B: a `ValueError` naming the volumes; `reproduce` niworkflows' (2026-11-09) | – |
| PIPE-35 | niworkflows `resample_by_spacing`, `RegridToZooms` | `smooth=True` sets the Gaussian's sigma to `max(0, (old / new - 1) / 2)` voxels, positive only for a finer grid: the coarser grid (the anti-aliasing case) is never smoothed (scikit-image's `rescale`: `(new / old - 1) / 2`) | c? | every run's brain extraction regrids the 1 mm T1w and the OASIS template to 4 mm with `smooth=True`, so unsmoothed, before antsAI's initialisation (`res_tmpl`, `res_target`) | rule D (agreed 2026-11-09): niworkflows' sigma in both modes until the measurement, with the anatomical brain extraction's port, of whether smoothing the 4 mm grids changes antsAI's initialisation and the brain mask; then rule A (a switch and a `larmorx_core::defects` entry) or C (2026-11-09) | measure (anatomical brain extraction) |
| PIPE-36 | fMRIPrep `extract_entities`, `get_sbrefs`, `collect_derivatives`' entities | `extract_entities` parses the absolute BOLD paths (pybids' `parse_file_entities`, whose derivatives patterns `den-`, `res-`, `desc-`, ... have no separator before them) and `get_sbrefs` queries the raw layout with them: below a folder such as `golden-x` or `andres-lab` every BOLD run stops `init_bold_fit_wf` with `ValueError: 'den' is not a recognized entity` | a | every BOLD run of a dataset stored below such a folder (outside the container wrappers, which mount it at `/data`) | not ported yet (larmorprepx's BOLD stages): rule A when ported, the entities of the BIDS part, `reproduce` fMRIPrep's (2026-11-09) | switch (larmorprepx's BOLD stages) |
| PIPE-37 | pybids `BIDSLayout` (`BIDSLayoutIndexer`) | the index matches the entity patterns against each file's absolute path (`Entity.match_file`): below a folder named `func`, `sub-pilot` or `run-2` every file gets `datatype` `func`, `subject` `pilot` (its own label lost) or `run` 2; with the derivatives configuration (unanchored `den-`, `res-`, `desc-`, ...) below `golden-x` or `andres-lab` every file gets `den` or `res` | a | a dataset (or a derivatives dataset) stored below such a folder: participants not found, derivatives not matched (outside the container wrappers) | rule A: the patterns matched against the path below the root (`/`-rooted, as the ignore patterns), with a warning when that changed an entity; `reproduce` pybids' index; `parse_file_entities` parses the path it is given, as pybids' (2026-11-09) | – |
| PIPE-38 | nipype `DenoiseImage` (`CommandLine._list_outputs`) | nipype lists every `name_source` input's file name, so `noise_image` (`<in>_noise`) is among the outputs without `save_noise` or `noise_image`, a file the program never writes | c | none (fMRIPrep and sdcflows use `output_image` only) | rule C: nipype's listing kept (`larmorx._nipype.denoise_image`; nothing larmorx runs reads it) (2026-11-09) | – |
| PIPE-39 | nipype `BaseInterface.aggregate_outputs` | the outputs are set (and checked by traits) in the order of `set(predicted_outputs)`, which follows the process's string hashes (`PYTHONHASHSEED`): with several invalid outputs the `TraitError` names any of them, from process to process (`GetReadoutTime` of `PhaseEncodingDirection` `'j+'`: `pe_direction` or `pe_dir_fsl`; with a string readout time also `readout_time`) | b | none (a message of a failing run) | the outputs checked in their declared order, traits' `TraitError` and message (`GetReadoutTime`, `DistortionParameters`); not reproduced (nondeterministic) (2026-11-09) | – |
| PIPE-40 | niworkflows `IntraModalMerge` | with `to_ras` the inputs are reoriented to RAS but `in_mask` is not, so `grand_mean_scaling` indexes the RAS series with the mask on the input's grid: numpy's `IndexError` when the shapes differ, a mirrored or permuted mask when they agree (its indexing fails anyway for two or more volumes: PIPE-18) | a | none (fMRIPrep's `IntraModalMerge` calls have no grand-mean scaling) | rule A: the mask reoriented with the series, with a notice; `reproduce` niworkflows' (2026-11-09) | – |
| PIPE-41 | fMRIPrep `init_bold_confs_wf` | `merge_confound_metadata`'s third input is set to the tissue signals' metadata (`{"Method": "Mean"}` for `global_signal`, `csf`, `white_matter`, `csf_wm` and `tcompcor`) and then connected to the crown's metadata, which replaces it: the confounds' JSON never describes those five columns | c | every run (all 36 oracle files lack the five entries) | rule A: the five entries kept (`[tcc, acc, signals, crown, motion]` into `DictMerge`), named with every run; `reproduce` fMRIPrep's four inputs (the confounds' part, 2026-11-12) | – |
| PIPE-42 | fMRIPrep `init_bold_confs_wf` | `merge_compcor_metadata` is a `Merge(2)` with the crown's metadata wired to `in3`, an input it does not have: the CompCor variance reportlet never shows crownCompCor | c | every run's report (the CompCor variance plot) | rule A, with larmorprepx's reports: the workflow returns the three CompCor metadata files; nothing is drawn yet (the confounds' part, 2026-11-12) | later (with larmorprepx's reports) |
| PIPE-43 | niworkflows `parse_formula` (`ExpandModel`) | the variables of each group of a model formula, and the columns `others` stands for, are ordered as a Python `set` of strings, whose order follows the process's hash seed: `ExpandModel` writes a variable's expansion columns in another order from one run to the next (`x_power2` before `x_derivative1_power2` in 169 groups of the 36 oracle files, after it in 155); the values do not depend on it | b | every run's `desc-confounds_timeseries.tsv` (the column order only) | one order in both modes, the first occurrence's (decision D5), never the hash-seeded one (nondeterminism is never reproduced); a notice where another set order would change the result; comparisons by column name (the confounds' part, 2026-11-12) | – |
| PIPE-44 | nipype `compute_noise_components` | a mask that gives no component (an empty mask with `components_criterion='all'`) ends the loop over the masks (`break`): the masks after it are skipped, their components and metadata lost, and when no component was found `failure_mode='NaN'` stops with `ValueError: need at least one array to concatenate` instead of returning | c | none in the 36 runs (fMRIPrep asks for `'all'` only with `--return-all-components`; an empty CSF mask would then skip the WM and combined masks) | rule A: the loop goes on with the next mask; no component and empty metadata when none is found, named where a later mask adds components or changes the basis; `reproduce` nipype's (the confounds' part, 2026-11-12) | – |
| PIPE-45 | nipype `compute_noise_components` | only the voxels whose float sum over time is NaN are zeroed: a voxel holding an infinity (and no NaN) reaches the pre-filter and the SVD, which then fails (every component of the mask NaN with `failure_mode='NaN'`, or `ValueError: array must not contain infs or NaNs`), while a finite voxel whose float32 sum overflows both ways is zeroed | c | none (fMRIPrep's series are finite) | rule A: exactly the voxels holding a non-finite value are zeroed; `reproduce` nipype's (the confounds' part, 2026-11-12) | – |
| PIPE-46 | nipype `compute_dvars` | the voxel-wise standardisation, which runs whatever DVARS the caller asked for, turns numpy's floating-point warnings into errors: a voxel whose predicted difference SD is 0 (every series of two volumes; a robust SD of 0 kept by `remove_zerovariance=False`; an AR(1) estimate of exactly 1) stops the whole computation with `RuntimeWarning: divide by zero encountered in divide` (or `invalid value`), and every DVARS series is lost | c | none in the 36 real calls (fMRIPrep's `remove_zerovariance=True` reaches it only through an AR(1) estimate of exactly 1; the largest of the real calls 0.98958) | rule A, after measuring how it is reached: the voxels whose predicted SD is 0 left out of the voxel-wise mean (NaN when none is left), named where the series change; `reproduce` nipype's `RuntimeWarning` in numpy's order of the checks (the confounds' part, 2026-11-11) | – |
| PIPE-47 | nipype `compute_dvars` | an AR(1) estimate above 1, which the float32 FFT's rounding gives for a series whose lag-1 autocorrelation is just below 1 (the exact Yule-Walker estimate of the biased autocorrelation is below 1), makes the predicted difference SD the square root of a negative number: every standardised and voxel-wise DVARS value is NaN, without an error | c | none (BOLD-like series: at most 0.99986 of 4,000 structured series; the 36 real calls at most 0.98958) | rule D measured, then A: the estimate clamped at 1 (a predicted SD of 0: PIPE-46's exclusion); `reproduce` NaN (the confounds' part, 2026-11-11) | – |
| PIPE-48 | niworkflows `RobustACompCor`, `RobustTCompCor` | fMRIPrep's three CompCor nodes retry a failed decomposition (a workaround for a random MKL failure): the loop catches `LinAlgError` only and sleeps `randint(10 f - 6, 10 f)` seconds before each of 10 retries, then raises the same error (measured: 11 attempts, 520 s of sleeps) | c? | none on the results (up to about 9 minutes before the same error; with fMRIPrep's `failure_mode='NaN'` the SVD's errors never reach the loop) | rule C: kept and documented, no switch: larmorx's computation is deterministic, so a retry would give the same error, and it raises at once (the confounds' part, 2026-11-12) | – |
| PIPE-49 | fMRIPrep `init_bold_confs_wf` | the crown's metadata are not filtered (`FilterDropped` runs on the tCompCor and aCompCor metadata only), so the confounds' JSON lists the crown's components not retained as `dropped_<k>` | c? | every run's JSON (ds005454: 256 `dropped_` entries of the crown) | rule C: kept, as fMRIPrep's documentation describes the `dropped` entries (`docs/outputs.rst`), so users may rely on them; no switch (the confounds' part, 2026-11-12) | – |
| PIPE-50 | nipype `compute_dvars` | a voxel whose demeaned series is all zeros (an all-zero voxel, or a constant one whose `regress_poly(0)` residual rounds to exactly 0, kept by `remove_zerovariance=False`, nipype's function default) has the Yule-Walker equation `0 · a = 0`: with SciPy 1.15 nitime's solve returns NaN, which makes every standardised and voxel-wise DVARS value NaN without an error; with SciPy 1.18 it stops with `LinAlgError: A singular matrix detected.` | c | none (fMRIPrep's `remove_zerovariance=True` drops such voxels) | rule A: the minimum-norm solution 0 (the predicted SD 0, as its robust SD), then PIPE-46's exclusion; `reproduce` the SciPy release's NaN or error (the confounds' part, 2026-11-11) | – |
| PIPE-51 | nipype `TSNR` | the maps of a series stored as integers (tSNR, mean, standard deviation, the detrended series) are written in that integer type, quantized by nibabel's scaling (256 levels for uint8, 65,536 for int16): the check meant to switch the header to float32 for integer data never fires, as the data are float32 by then | c | none in the oracle runs (fMRIPrep's report runs `TSNR` on its float32 preprocessed series) | rule A: written as float32 (the check's intent); `reproduce` nipype's quantized integer maps (the confounds' part, 2026-11-12) | – |
| PIPE-52 | nipype `regress_poly` | the non-constant regressors it returns (CompCor's Legendre pre-filter file) are `X[:, :-1]`, the constant and every polynomial but the highest, not the polynomials of degree 1 to `d` | c | none (fMRIPrep's pre-filter is the cosine basis) | rule A: the polynomials of degree 1 to `d`; `reproduce` nipype's columns (the confounds' part, 2026-11-12) | – |
| PIPE-53 | nipype `regress_poly`, `cosine_filter` | an `axis` other than the last takes that axis' length as the series' length but reshapes the data in memory order to rows of that length, so the series regressed are runs of consecutive values across voxels and volumes, without an error | c | none (fMRIPrep's calls use the last axis) | rule B: `ValueError`; `reproduce` nipype's regression of the reshaped values (the confounds' part, 2026-11-12) | – |
| PIPE-54 | nipype `compute_noise_components` | a `components_criterion` of 0 ends the loop over the masks at the first one, and a negative one other than -1 (`'all'`) slices columns off the end of each mask's components (`u[:, :-2]`) while marking none retained in the metadata; a count given as a float (6.0) stops with `TypeError` when an SVD fails with `failure_mode='NaN'` | e | none (fMRIPrep passes 0.5, 24 or `'all'`) | rule B: 0 and the negative criteria other than -1 refused (`ValueError` naming PIPE-54); rule A: a float count taken by its integer part; `reproduce` nipype's (the confounds' part, 2026-11-12) | – |
| PIPE-55 | nipype `compute_noise_components` | an empty mask with a `failure_mode` other than `'error'` returns an empty pre-filter basis, so when it is the last mask the cosine or polynomial basis is lost (CompCor's pre-filter file then holds no basis column) | c | none (tCompCor's mask is never empty; aCompCor's pre-filter file is not used) | rule A: the basis kept; `reproduce` nipype's (the confounds' part, 2026-11-12) | – |
| PIPE-56 | nipype `CompCor` | the repetition time read from the header is converted from milliseconds but not from microseconds (`xyzt_units` usec): it is taken as that many seconds, which gives a cosine basis of millions of columns | c | none (fMRIPrep passes the metadata's repetition time) | rule A: microseconds converted; `reproduce` nipype's seconds (the confounds' part, 2026-11-12) | – |
| PIPE-57 | nipype `compute_noise_components` | a `filter_type` other than `'cosine'`, `'polynomial'` and `False` silently filters nothing, not even the mean, and a float32 series is then decomposed in single precision | e | none (fMRIPrep's `'cosine'`) | rule B: `ValueError`; `reproduce` nipype's on a float64 series (a float32 series refused: numpy's single-precision SVD, `sgesdd`, is not ported) (the confounds' part, 2026-11-12) | **reproduce** (a float32 series: `sgesdd`) |
| PIPE-58 | nipype `compute_noise_components` | `mask_names` shorter than the masks silently drops the masks without a name (`zip`): their components and metadata are not computed | e | none (fMRIPrep names every mask) | rule B: `ValueError`; `reproduce` nipype's (the confounds' part, 2026-11-12) | – |
| PIPE-59 | nipype `compute_noise_components` | an SVD that fails with `failure_mode='NaN'` is replaced by `T` NaN singular values whatever the decomposition's size `min(T, N)`, and with `components_criterion='all'` by one NaN component while all `T` values are marked retained (CompCor's metadata then names every one after the first component) | c | none (no SVD fails on fMRIPrep's finite series) | rule A: the decomposition's size `min(T, N)`; `reproduce` nipype's (the confounds' part, 2026-11-12) | – |
| PIPE-60 | nipy `rotation_vec2mat` (nipype `normalize_mc_params(..., 'NIPY')`) | the angle of a rotation vector given as integers is the square root of its sum of squares computed in the vector's own type, which wraps around silently (a component of an int8 vector from 12, int16 from 182, int32 from 46,341; an int64 vector when the sum passes 2^63), so `normalize_mc_params(params, 'NIPY')` of such a row is another rotation or numpy's `LinAlgError` | c | none (no nipype path passes integers: `FramewiseDisplacement` reads float64) | rule A: the angle from the exact sum of squares; `reproduce` nipy's wrapped arithmetic, named exactly where the squares wrap (the confounds' part, 2026-11-12) | – |
| PIPE-61 | niworkflows `AddTSVHeader` | numpy's `loadtxt` squeezes a table of one row to a vector, which `savetxt` writes as one column (the row's values one under the other), and a table of one value to a scalar, which `savetxt` refuses (`ValueError: Expected 1D or 2D array, got 0D array instead`) | c | none in the oracle runs | rule A: the table's shape kept (read again with `ndmin=2`); `reproduce` niworkflows' (the confounds' part, 2026-11-12) | – |
| PIPE-62 | niworkflows `AddTSVHeader` | a header with another number of names than the table's columns is written as given, so the file's header and rows disagree | e | none (fMRIPrep's headers match) | rule B: `ValueError`; `reproduce` the file written, with a notice (the confounds' part, 2026-11-12) | – |
| PIPE-63 | fMRIPrep `GatherConfounds` | a shorter table is aligned with the last rows (its missing rows first), but pandas' `concat(axis=1)` joins the row labels without sorting them: when an earlier table is the shorter one (no `signals` table, a DVARS table of `T - 1` rows first), the first volume's row is written last and every other row one volume early | c | none (fMRIPrep's full-length `signals` table comes first: the 36 real `concat` nodes are identical) | rule A: the rows in volume order (the labels sorted), named when the order changes; `reproduce` pandas' order (the confounds' part, 2026-11-12) | – |
| PIPE-64 | niworkflows `parse_formula` | the shorthands (`wm`, `gsr`, `rps`, `fd`, `acc`, `tcc`, `dv`, `dvall`, `nss`, `spikes`, `others`) are replaced as text, anywhere and again inside every group: a name that holds one is rewritten (`std_dvars` becomes `std_std_dvarsars`, `csf_wm` becomes `csf_white_matter`), `dvall` becomes `std_dvarsall` (`dv` is replaced first), a shorthand that matches no column leaves an empty term (`IndexError: string index out of range`), and the names `others` leaves out lose every `d<digits>` and `^<digits>` in them | e | none for fMRIPrep's own formula (`(others)^2` on fMRIPrep's table fails with `KeyError`) | rule A: the shorthands and `others` replaced where they are whole words, once at the top level, one that matches nothing a term without columns, named where niworkflows' text would differ; `reproduce` niworkflows' (the confounds' part, 2026-11-12) | – |
| PIPE-65 | niworkflows `parse_formula` | a term's operators are read with regular expressions over the whole term: text around a group other than a derivative before it and an exponent after it is ignored (`foo(a)`, `(a)b` and `d1x(a)` give `a`'s columns), an exponent after a group that holds another single-caret exponent fails with `TypeError` (`((a)^2)^3`), and a name that starts like a derivative or ends like an exponent (`d1a`, `a^2`) is taken for an operator without its group (`TypeError`) | e | none (fMRIPrep's formula) | rule B for the ignored text (`ValueError`), rule A for the rest (the exponent read after the group only: `((x)^2)^3` is `x_power2_power3`; a term without a complete group is a name); `reproduce` niworkflows' (the confounds' part, 2026-11-12) | – |
| PIPE-66 | niworkflows `parse_formula`, `ExpandModel` | a variable reached by two terms of the formula (`a + (a)^^2`) is repeated: twice in `parse_formula`'s table and four times in `ExpandModel`'s file (pandas selects every column of a repeated name each time it is named), and a group that repeats one fails with pandas' `ValueError` (`Shape of passed values ...`) | e | none (fMRIPrep's formula) | rule A: each name once (its first column); `reproduce` niworkflows' (the confounds' part, 2026-11-12) | – |
| PIPE-67 | niworkflows `spike_regressors` | each lag is added to the volumes the earlier lags flagged, so lags `[1, 2]` (or `[0, 1, 2]`) flag the third volume after a spike too | c | none (fMRIPrep's `SpikeRegressors` uses no lags) | rule A: the union of the flagged volumes and each lag added to them, named after `minimum_contiguous`'s filling; `reproduce` niworkflows' (the confounds' part, 2026-11-12) | – |
| PIPE-68 | niworkflows `spike_regressors` | `minimum_contiguous` counts the last run of unflagged volumes one volume longer than it is (its end is taken one past the table), so a final run one volume shorter than the minimum is not flagged | c | none (fMRIPrep passes no `minimum_contiguous`) | rule A: the run's true length; `reproduce` niworkflows' (the confounds' part, 2026-11-12) | – |
| PIPE-69 | niworkflows `spike_regressors` | a criterion other than `'<'` and `'>'` is skipped without an error (when every criterion is: `TypeError: reduce() of empty iterable with no initial value`) | e | none (the interface always passes `'>'`) | rule B: `ValueError` (the function only); `reproduce` niworkflows' (the confounds' part, 2026-11-12) | – |
| PIPE-70 | niworkflows `NormalizeMotionParams` | numpy's `loadtxt` squeezes a table of one row to a vector, which numpy's `apply_along_axis` refuses (`AxisError: axis 1 is out of bounds for array of dimension 1`) | c | none (a one-volume run) | rule A: the row kept; `reproduce` numpy's `AxisError` (the confounds' part, 2026-11-12) | – |
| PIPE-71 | nitransforms `linear.load` (fMRIPrep `FSLMotionParams`, `FSLRMSDeviation`) | a transform file of one transform is loaded as one `Affine`, whose 4 × 4 matrix fMRIPrep's `FSLMotionParams` and `FSLRMSDeviation` then take as a series of four (its rows): a one-volume series stops with numpy's `AxisError` | c | a one-volume BOLD run stops the confounds workflow | rule A: a series of one (the motion parameters one row, `rmsd` one `n/a`), named in both modes; `reproduce` numpy's `AxisError` (the confounds' part, 2026-11-12) | – |
| PIPE-72 | fMRIPrep `FSLMotionParams` | a reference image whose centre of gravity is undefined (under 25.2.7 a constant image, whose weights `value - min` are all zero; under 25.2.6 a sum of zero; in either a NaN or infinite voxel) gives NaN or infinite translations in every row without an error, which `FramewiseDisplacement` turns into `n/a` everywhere | c | none in the oracle runs (a degenerate reference: no FD spike at all) | rule B: `ValueError` naming PIPE-72; `reproduce` fMRIPrep's values, with the notice (the confounds' part, 2026-11-12) | – |
| PIPE-73 | nitransforms `ITKLinearTransform` | every ITK text transform is read in single precision (numpy's `genfromtxt` with `dtype="f4"`), the double-precision ones (`AffineTransform_double_3_3`) too, so their parameters are rounded to float32 | c | none (fMRIPrep's head-motion files are `AffineTransform_float_3_3`) | rule A: a type named `_double_` read in float64, named with the values the rounding changes; `reproduce` float32 (the confounds' part, 2026-11-12) | – |
| PIPE-74 | fMRIPrep `_binary_union` | the masks are cast to int64 with numpy's cast, undefined in C for NaN, infinities and values beyond int64's range: on x86-64 they become the most negative int64, so a voxel of +inf or 1e19 (or a uint64 value from 2^63) is outside the union | a | none (its inputs are uint8 and `MultiLabel` masks) | D13's rule for undefined conversions: clamped (+inf and values from 2^63 inside; NaN and -inf outside in both modes), named with the voxels at or above 2^63; `reproduce` x86-64's casts (the confounds' part, 2026-11-12) | – |
| PIPE-75 | fMRIPrep `_binary_union` | masks of different shapes are broadcast without an error (a mask of shape `(X, Y, 1)` is taken for every slice of an `(X, Y, Z)` one) | c | none (the masks share the BOLD grid) | rule B: `ValueError` (also for shapes numpy cannot broadcast); `reproduce` numpy's broadcasting or its `ValueError` (the confounds' part, 2026-11-12) | – |
| PIPE-76 | fMRIPrep `acompcor_masks` | with `is_aseg` the grey-matter map is cast to uint8 with numpy's cast before the test `> 0`: integers wrap (-1 is 255, inside; 256 is 0, outside), and floats out of int32's range or NaN are undefined in C (on x86-64 0, outside; a float in range keeps its truncated int32's low byte: 300.0 is 44) | a | only with FreeSurfer's path on grey-matter maps outside [0, 255]: none on FAST's maps | D13's rule (rule A for the integer wrap): clamped to [0, 255] first (grey matter is the voxels at or above 1), named with the voxels the two put differently; `reproduce` numpy's x86-64 cast (the confounds' part, 2026-11-12) | – |
| PIPE-77 | niworkflows `BinaryDilation` | a negative radius (`traits.Int` takes it) dilates with scikit-image's ball of that radius, an arbitrary footprint: -1 is one false element, so the dilated mask is empty; -2 the cross of radius 1 | e | none (fMRIPrep's radius 2) | rule B: `ValueError`; `reproduce` niworkflows' (with the ball of negative radii as scikit-image computes it) (the confounds' part, 2026-11-12) | – |
| PIPE-78 | niworkflows `SignalExtraction` | a class label holding a tab or a line break is written as it is, which breaks the table's columns or rows | c | none (fMRIPrep's labels) | rule B: `ValueError`; `reproduce` the file, with a notice (the confounds' part, 2026-11-12) | – |
| PIPE-79 | fMRIPrep `init_bold_confs_wf` (`aCompCorMasks`) | fMRIPrep passes `is_aseg=freesurfer` (`run_reconall`, its default), but its tissue maps are always FAST's partial-volume maps (sMRIPrep's `fast2bids`): with FreeSurfer the aseg path smooths partial volumes again (`mask2vf`) and its grey matter is only the voxels whose fraction is exactly 1 (the uint8 truncation), dilated by `ball(3)` (ds005454's own FAST maps: CSF 243,706 → 33,031 voxels, WM 156,468 → 182,036) | c? | every run with FreeSurfer (fMRIPrep's default): its aCompCor masks | rule D: to be measured on fMRIPrep runs with FreeSurfer (planned on the lab's server); fMRIPrep's wiring kept in both modes until then, documented (the confounds' part, 2026-11-12) | **measure** (fMRIPrep's runs with FreeSurfer) |
| PIPE-80 | nipype `CommandLine` (ANTs, FSL, AFNI interfaces) | some file names are written into the command line unquoted (the files inside ANTs' bracketed arguments: `ApplyTransforms`' `--transform [ f, 1 ]` and `--output`, `Registration`'s `--metric`, `--masks`, `--initial-moving-transform` and `--output`, `N4BiasFieldCorrection`'s and `DenoiseImage`'s `[ out, extra ]`; `ApplyTransforms`' `--transform f`, `MultiImageMaths`' operands, `TOPUP`'s `--datain` file), and the line runs through the shell, so a file name with a blank is split into several words (one with a quote breaks the line); `BET` makes its input's name relative after quoting it: the program gets other file names and fails | e | none on the oracle runs (no blank in their paths); a dataset, working directory or output folder whose path holds a blank or a quote makes fMRIPrep's ANTs, TOPUP and BET nodes fail | rule A: the program gets the quoted line's words, nipype's line kept as `command.txt` holds it; `reproduce` nipype's line and its failure; the notice in both modes where the two differ (the confounds' part, 2026-11-12) | – |
| PIPE-81 | nipype `nipypecli run` | `nipypecli run` gives an input of a compound trait (`traits.Either`) the argparse type of the input before it in name order, a variable left from the loop's previous iteration (CompCor's `num_components` reads text, so a number of components is refused; `save_pre_filter` and `save_metadata` read a float, so a file name or `True` is refused), and cannot build the parser of an interface whose first input is compound (`UnboundLocalError`: niworkflows' `TSV2JSON`) or that has a list of compound items (`AttributeError`: niworkflows' `DictMerge`, fMRIPrep's `FMRISummary`) | e | anyone running fMRIPrep's confounds nodes through nipype's command line (the 9 CompCor calls of the 51 real calls of three oracle runs refused) | rule A: a compound input read by its trait's alternatives, the first that takes it; every parser built; `reproduce` nipype's (the confounds' part, 2026-11-13) | – |
| PIPE-82 | nipype `nipypecli run` | `nipypecli run` reads an input's text by the type of its default value, not by its trait: a float input whose default is an integer reads only integers (CompCor's `high_pass_cutoff`, so fMRIPrep's own `128.0` is refused; `FramewiseDisplacement`'s `radius`), and the texts of a tuple (`aCompCorMasks`' `bold_zooms`, `RegridToZooms`' `zooms`, the plots' `figsize`), an optional dictionary or an enumeration's values that are not text (CompCor's `pre_filter False`, `GenerateSamplingReference`'s `xform_code`) reach the trait unconverted and are refused whatever is given; a list of booleans reads every text but the empty one as true | e | anyone running fMRIPrep's confounds nodes through nipype's command line (the 3 `fdisp` and 3 `acc_masks` calls of the 51 real calls refused) | rule A: each text read by its trait (a float as a float, a tuple as a Python literal, a dictionary as JSON, an enumeration's value by its text, a boolean from `True`/`1` or `False`/`0`); `reproduce` nipype's (the confounds' part, 2026-11-13) | – |
| PIPE-83 | nipype `nipypecli run` | a boolean input whose default is true is a `store_true` flag, which cannot be turned off (`ComputeDVARS`' `remove_zerovariance` and `save_std`, `IntraModalMerge`'s `hmc`), and two variable-length positional inputs are split by argparse's greedy matching (niworkflows' `SignalExtraction` given fMRIPrep's five labels and five files takes nine values as labels: `ValueError: Number of masks must match number of labels`) | e | anyone running these interfaces through nipype's command line | rule C: kept (nipype's design), the same in both modes; no switch (the confounds' part, 2026-11-13) | – |
| SCI-01 | SciPy `map_coordinates` | huge or NaN coordinates read outside the array | a | none | NaN | – |
| SCI-02 | SciPy `map_coordinates` | undefined conversions answered as x86-64 does | a | none | clamps and warns by default; `reproduce` gives x86-64's answers (2026-10-12) | – |
| SCI-03 | SciPy splines | `reflect`, `grid-mirror` do not interpolate on short axes (SciPy up to 1.17) | c | none | fixed in SciPy 1.18, whose initialisation larmorx follows in both modes since 2026-10-29 (corrected by default from 2026-10-11 until then) | – |
| SCI-04 | SciPy on aarch64 | fused multiply-adds change last bits | d | ARM machines | never fuses | – |
| SCI-05 | SciPy `map_coordinates` | a NaN coordinate with orders 2 to 5 and mode `nearest` (the suite's 3D float32 inputs, `prefilter=False` mostly): the output there is NaN in every run, but its sign and payload vary between runs on the same inputs (SciPy 1.15.3 and 1.18.1 alike) | b | none known (fMRIPrep's resampling uses other modes) | deterministic (larmorx follows SciPy 1.18.1, bit for bit; NaN values compared alike); not reproduced; the resample-series step counts NaN values alike and runs the shared releases twice (2026-10-30) | – |
| SCI-06 | SciPy `binary_erosion`, `binary_dilation` | an origin that puts the centre before the structure: a segmentation fault or memory's values | a | none | rule B: `ValueError("invalid origin")` (never reproduced) (2026-11-09) | – |
| SCI-07 | SciPy n-dimensional filters | a coordinate two whole periods before an axis maps to index -1 (a footprint over eight times the axis) | a | none | index 0, the reflection's value (never reproduced) (2026-11-09) | – |
| SCI-08 | SciPy `_rank_filter_1d` | a window much larger than the input, or a large `wrap` origin, reads before or after it | a | none | the mode's extension (never reproduced) (2026-11-09) | – |
| SCI-09 | SciPy `rank_filter`, `median_filter`, `percentile_filter` | on a 1-D input the running rank takes the footprint's whole window, its false elements included | c | none (sdcflows' filters are 3-D) | rule A: the n-dimensional filter, with a warning; `reproduce` SciPy's (2026-11-09) | – |
| SCI-10 | SciPy binary morphology | more than one pass: the first reads the mask's truth, the later ones the mask cast to `int8` (0.5, 256 false) | c | none (sdcflows' masks are boolean) | rule A: the truth in every pass, with a warning; `reproduce` SciPy's (2026-11-09) | – |
| SCI-11 | SciPy binary morphology | until nothing changes, with a structure whose centre is false: two states alternate for ever | a | none | rule B: `RuntimeError` when a state repeats (never reproduced) (2026-11-09) | – |
| SCI-12 | SciPy grey morphology | the structure's values added in the input's type (a `uint8` dilation wraps), the running result in double | c? | none (float images) | rule C: kept (SciPy's definition) (2026-11-09) | – |
| SCI-13 | SciPy `watershed_ift` | neighbours by C-order offsets checked only against the size: the last element of a row neighbours the first of the next | c | none (sdcflows' `epi_mask` only) | rule A, measured (rule D): corrected by default, `reproduce` SciPy's; `epi_mask`'s masks better on 3 of 4 oracle references against fMRIPrep's own BOLD masks, the same on 1 (2026-11-09) | – |
| SCI-14 | SciPy `watershed_ift` | an element alone in its queue is not taken out when its cost drops: queues join, elements are never processed or processed at the wrong level | c | none (sdcflows' `epi_mask` only) | rule A (with SCI-13's measurement): corrected by default, `reproduce` SciPy's (2026-11-09) | – |
| SCI-15 | SciPy `watershed_ift` | markers and labels read as C `int`s: `2**32 + 5` is 5 | c | none | rule A: 64 bits; `reproduce` SciPy's (2026-11-09) | – |
| SCI-16 | SciPy `watershed_ift` | above 2 GiB of input or output it reads and writes outside its arrays | a | none | 64-bit offsets in both modes, with a warning (never reproduced) (2026-11-09) | – |
| SCI-17 | SciPy 1.15 `_rank_filter_1d` | an input shorter than half the footprint returns before writing (gh-23293) | c | none | fixed in SciPy 1.18, which larmorx follows in both modes (2026-11-09) | – |
| SCI-18 | SciPy 1.18.1 `scipy.linalg.inv` | for a general matrix whose norm (SciPy's `norm1_`) overflows, LAPACK `dgecon` returns `info = -5` without an estimate, `getri` is skipped and SciPy returns the LU factors as the inverse, with no error or warning | c | none (an image affine's entries are far from 1e308) | rule A: the inverse (`getri`, SciPy 1.15's result), with a notice; `reproduce` the LU factors (2026-11-09) | – |
| SCI-19 | SciPy 1.18.1 `scipy.linalg.inv` | the general path's `norm1_` sums the rows of its column-major copy (the infinity norm) and `dgecon` combines it with its 1-norm estimate of the inverse: the `LinAlgWarning`'s test `rcond < eps` and the `rcond` it prints use a mixed estimate (within a factor 4 of the 1-norm's for 4 x 4; the symmetric path's norm is right) | f | none (only the warning; the inverse is unchanged) | kept in both modes, documented (a message: near the threshold the 1-norm would warn about 10,234 of 20,000 matrices instead of 10,249, `probe_sci19_norm.py`; no inverse changes) (2026-11-09) | – |
| SCI-20 | SciPy 1.18.1 `scipy.linalg.inv` | for a diagonal matrix the warning's test `max(abs(a)) · max(abs(1/a)) > 1/eps` is right, but the value printed as "rcond" is that product, the condition number ("rcond = 2e+17") | f | none (a message) | kept in both modes (SciPy's text) (2026-11-09) | – |
| SCI-21 | SciPy `rank_filter`, `median_filter`, `percentile_filter` (`_rank_filter_1d`) | for a float32, float64 or int64 1-D input SciPy hands its C++ the output array itself, which writes the input's type into it: an output of another type or byte order gets the bytes reinterpreted (`output=np.float32` of a float64 input, `">f8"`, an int16 array), past its end when its items are smaller (the heap corrupted: a crash at exit, or a hang) | a | none (sdcflows' and niworkflows' median filters are 3-D) | rule A: the values cast into the output (SciPy's own handling of every other input type), with a notice; `reproduce` SciPy's bytes where they are the output's own (never past its end; the notice gives the count) (2026-11-09) | – |
| SCI-22 | SciPy `rank_filter`, `median_filter`, `percentile_filter` (`_rank_filter_1d`) | the type dispatch compares dtypes by equality with native ones: `>f4`/`>f8` inputs raise `RuntimeError("Unsupported array type")`, numpy's `longlong` (another type number than `int64` on Linux and macOS) and, where it has 8 bytes (Windows, macOS on Apple silicon), numpy's long double (equal to float64, another type number) the C++'s `TypeError("Unsupported array type")`; the n-dimensional filters take both | c | none | rule A: filtered (the native copy's result), with a notice; `reproduce` SciPy's errors (2026-11-09) | – |
| SCI-23 | SciPy `rank_filter`, `median_filter`, `percentile_filter` (`_rank_filter_1d`) | into a non-contiguous output of the input's type the C++ writes into numpy's `WRITEBACKIFCOPY` copy and drops it without resolving it: numpy writes it back and warns (`RuntimeWarning: WRITEBACKIFCOPY detected in clearing of array. ...`; numpy 2.3: `in array_dealloc.`) | f | none (a warning) | rule A (the values are right; the warning reports SciPy's mistake): no warning by default; `reproduce` numpy's warning, its text by the running numpy's release (2026-11-09) | – |
| SCI-24 | SciPy 1.15.3 `_rank_filter_1d` | an error its C++ raises (a `longlong` input, a `cval` its type cannot take) is left set while it returns `None`: CPython raises `SystemError: <built-in function rank_filter> returned a result with an exception set` | f | none | fixed in SciPy 1.18.1 (it checks `PyErr_Occurred`), whose error larmorx gives in both modes (2026-11-09) | – |
| SCI-25 | SciPy `binary_erosion`, `binary_closing` (`NI_BinaryErosion2`) | for more than one pass with the structure's centre true and no `brute_force`, the later passes mark each element outside the mask by the first byte of its output element (restored at the end), which is 0 for both 0.0 and 1.0 in a float32 or float64 output array: those elements are eroded (`binary_erosion(ones(5), iterations=4, mask=[1, 1, 1, 0, 0], output=zeros(5))` gives `[0, 0, 0, 0, 1]`, a bool output `[0, 0, 0, 1, 1]`) | a | none (sdcflows' and niworkflows' binary morphology writes bool results) | rule A: the outside elements kept (every other output type's result), with a notice when SciPy's differs; `reproduce` SciPy's (2026-11-09) | – |
| SCI-26 | SciPy `binary_erosion`, `binary_dilation`, `binary_opening`, `binary_closing`, `binary_propagation`, `binary_fill_holes` (`Py_BinaryErosion2`) | the propagation strategy's second C call takes the output through `NI_ObjectToInputOutputArray` and never resolves its write-back copy: into a byte-swapped or misaligned output array numpy warns when the copy is freed (`RuntimeWarning: WRITEBACKIFCOPY detected in clearing of array. ...`; numpy 2.3: `in array_dealloc.`) and writes it back | f | none (a warning) | rule A (the values are right): no warning by default; `reproduce` numpy's warning, its text by the running numpy's release (2026-11-09) | – |
| SCI-27 | SciPy `label` (`_ni_label._label`) | Cython's typed buffers refuse a byte-swapped input or output (`ValueError: Big-endian buffer not supported on little-endian compiler`, also for `output=">i4"`), which every other function of `ndimage` takes (a big-endian NIfTI file's data are such an array) | c | none | rule A: labelled as the native copy (the labels written into a big-endian output), with a notice; `reproduce` SciPy's error (2026-11-09) | – |
| SCI-28 | SciPy `label` (`_ni_label._label`) | the labels are written through the output's data pointer whatever its flags | f | none | rule B: `ValueError("output array is read-only. ...")` (SciPy's message for its other functions); `reproduce` writes them as SciPy (numpy's flag lifted for the write where numpy allows it; memory numpy does not own as writeable is never written) (2026-11-09) | – |
| SCI-29 | SciPy `label` (`_ni_label._label`) | a bool output is viewed as `uint8` and its overflow check passes up to 255, so labels above 1 are written as their bytes: a `bool` array holding 2, 3, ... (beyond 255 working labels SciPy retries and refuses, as for any type the labels do not fit) | a | none | rule A: labels above 1 refused as labels that do not fit (`insufficient bit-depth in requested output type`), with a notice; `reproduce` SciPy's bytes (its working labels counted as `_ni_label` counts them) (2026-11-09) | – |
| SCI-30 | SciPy `sum_labels`, `sum`, `center_of_mass` (`_stats`) | with a 0-d index array SciPy indexes its sums with it (a numpy scalar) and assigns into it (`TypeError: 'numpy.int64' object does not support item assignment`); an empty input with a sequence index fails in `labels.min()` (`ValueError: zero-size array to reduction operation minimum which has no identity`) or, for `uint64` labels, in numpy's `IndexError` | f | none | rule A: the 0-d index's one sum as a scalar, the empty input's zero counts and sums of the index's shape, with a notice (one per `center_of_mass` call); `reproduce` SciPy's errors (2026-11-09) | – |
| SCI-31 | SciPy `binary_erosion`, `binary_dilation`, `binary_opening`, `binary_closing`, `binary_propagation` (`NI_BinaryErosion2`) | the propagation strategy (iterations other than 1, the structure's centre true, no `brute_force`) casts the mask with `np.asarray(mask, dtype=np.int8)`, which returns the caller's own `int8` array, and uses it as its scratch: the mask is left `-1` where it was true and the first pass's output (its first byte) where it was false; `binary_closing`'s erosion then reads the overwritten mask, so its result differs (456 of 589 closings with an `int8` mask and more than one pass) | a | none (sdcflows' and niworkflows' masks are boolean) | rule A: the caller's mask left as given, with a notice; `reproduce` writes SciPy's values into it (a read-only one where numpy lets its flag be lifted) (2026-11-09) | – |
| SCI-32 | SciPy `binary_dilation`, `binary_propagation`, `binary_fill_holes`, the dilations of `binary_opening` and `binary_closing` (`NI_BinaryErosion2`) | with a valid non-zero origin and the propagation strategy (iterations other than 1, no `brute_force`) the result sometimes differs from SciPy's own brute force, and the process sometimes dies (heap corruption: `malloc(): unsorted double linked list corrupted`, aborts and segmentation faults, at the call or at exit); a zero origin, the brute force and the erosion are unaffected | a | none (sdcflows' and niworkflows' binary morphology has no origin) | the brute force's result in both modes (memory is never reproduced) (2026-11-09) | – |
| SCI-41 | SciPy `linalg.solve` (nitime's AR(1) in nipype's DVARS) | SciPy 1.15 solves a diagonal system (every 1 × 1 one) by dividing, so a singular one gives inf or NaN with `RuntimeWarning`s only (its general path raises `LinAlgError: Matrix is singular.`), and checks only the matrix for infinities and NaNs, not the right-hand side; SciPy 1.18 raises `LinAlgError: A singular matrix detected.` and checks both | c | none (a finite `r0` bounds `r1` in DVARS; the zero case is PIPE-50's) | rule B: DVARS takes SciPy 1.18's checks with every release; `_core.scipy_solve_1x1` gives each release's exact behaviour (the confounds' part, 2026-11-11) | – |
| NP-01 | numpy, OpenBLAS, Accelerate | 4×4 products and inverses depend on the CPU's kernel | d | every run | one order everywhere | – |
| NP-02 | nibabel, numpy SVD | axis choice at exactly 45° follows the SVD's rounding | d | none | vnl's SVD (`lx.transforms`); numpy's own SVD, as x86-64 Linux computes it, in `lx.sdcflows`' orientation decisions (2026-11-08) | – |
| NP-03 | numpy float32 `log` | on x86-64 CPUs with AVX2 and FMA3 or AVX-512 numpy's own kernel, not correctly rounded (10,947,841 of the 201,326,593 floats in [1, 2^24] up to 3 units in the last place from the exact value; 78.4 million of all positive floats, up to 4), the C library's `logf` on other CPUs: results depend on the CPU | d | every multi-echo run's T2* and S0 (tedana's log-linear fit and the curve fit's start: 32,950 values of fMRIPrep's ds003592 call) | correctly rounded by default, named exactly where a written value or printed line changes; `reproduce` numpy's kernel (`larmorx_core::math::logf_numpy`, numpy's on all 2^32 inputs; the t2smap replica, 2026-11-08) | – |
| NP-04 | numpy float64 `exp`, `log` and `power` on AVX-512 | on x86-64 CPUs with AVX-512 numpy's own (SVML) kernels, which differ from the C library's (`exp` on 4.1 % of the arguments in [−800, 0], `log` on 0.10 % in [0, 10]; `power` on 2.6 % of cubes, niworkflows' `exponential_terms`: the confounds' part, 2026-11-12); the C library's elsewhere: results depend on the CPU | d | multi-echo runs on AVX-512 machines (22,899 values of fMRIPrep's ds003592 call differ from the AVX2 path) | the non-AVX-512 path is the reference (the C library's functions, GLIBC-07; the oracles run with `NPY_DISABLE_CPU_FEATURES`); the AVX-512 kernels not reproduced, their spread measured in the t2smap replica's record (2026-11-08) | – (decided 2026-11-08) |
| NP-09 | numpy 2.5.4 (OpenBLAS 0.3.34's Haswell kernels on AMD Zen 4/5) | OpenBLAS from 0.3.31 sets the products' depth block (`GEMM_Q`) to 512 for every core's table on AMD CPUs with an L2 of 1 MiB, an L3 a multiple of 32 MiB and AVX-512; with it the Haswell kernel's 12-column paths overflow their stack buffer on depth blocks above 298 steps: `a @ b` with about 25 rows or more and an inner dimension of 384 to 512, 700, 768, 1,024, ... crashes (SIGSEGV) or hangs, and so do LAPACK's blocked QR, LQ, bidiagonal and divide-and-conquer paths (numpy's `svd` and `qr` at CompCor's sizes); the results of that class that do not crash follow memory numpy never wrote (they change from run to run: 83 to 96 of 92 to 96 identical in four runs) | a | none (fMRIPrep's image runs numpy 2.2.6 on OpenBLAS 0.3.30, without the block); a user of numpy 2.5.4 with `OPENBLAS_CORETYPE=Haswell` on such a CPU | never reproduced (a crash): larmorx's depth block is 256, a real Haswell's and every oracle's (`gemm_q=512` exists for validation only); the confounds' numpy 2.5.4 checks and records run with `OPENBLAS_L2_SIZE=512`, which keeps 256; the suites report the class's tallies as values (the confounds' part, 2026-11-11) | – |
| NP-10 | numpy 2.3.5 and 2.2.6 `svd`, `pinv`, `lstsq` | numpy's `svd` (so `pinv`, nipype's `fallback_svd` and SciPy's `Rotation.from_matrix`) and `lstsq` hand a matrix holding ±inf to LAPACK, whose scaling turns it into NaN: of 28 `svd` probe cases 7 hang (an infinite loop), 9 return infinite or NaN values without an error (most after three `DLASCL` "parameter number 5 had an illegal value" messages), 12 raise `LinAlgError`; of 40 `lstsq` cases 6 hang and 34 raise; numpy 2.5.4 raises `LinAlgError` on all 68 (numpy issue 32591) | a | none (fMRIPrep's series are finite, and CompCor zeroes non-finite voxels first) | rule B: numpy 2.5.4's `LinAlgError` for every release in both modes; the hang never reproduced, nor the garbage results (the same undefined input class) (the confounds' part, 2026-11-11) | – (never reproduced) |
| NIB-01 | nibabel | compression decided by the file name | e | none | decided by content | – (decided 2026-10-23: larmorx's behaviour kept) |
| NIB-02 | nibabel | `vox_offset` 0: header read as data | c | none | refuses | – (decided 2026-10-23: larmorx's behaviour kept) |
| NIB-03 | nibabel | complex data: imaginary part dropped | c | none | raises | – (decided 2026-10-23: larmorx's behaviour kept) |
| NIB-04 | nibabel | qform precision depends on the platform | d | none | f64 everywhere (`lx.load`); x86-64 Linux's extended precision, emulated exactly on every platform, in `lx.io.load_nibabel` (2026-11-08) | – |
| GLIBC-01 | glibc 2.35 | `exp`, `log`, `sin`, `cos` not correctly rounded | d | every ANTs run | correctly rounded | – |
| GLIBC-02 | glibc 2.35 | `expf`, `logf`, `powf` not correctly rounded | d | N4, DenoiseImage | correctly rounded | – |
| GLIBC-03 | glibc 2.35 | `sinf`, `cosf` not correctly rounded; two builds differ | d | none | see entry | – |
| GLIBC-04 | glibc 2.35 | `pow` not correctly rounded for 5 filter-pole powers | d | none | exact | – |
| GLIBC-05 | glibc 2.35 | `cbrtf` not correctly rounded (one unit in the last place on 10.6 % of float inputs): 3dUnifize `-EPI`'s radius (18.3 mm over the cube root of the voxel volume) changes its ball of neighbours or its printed radius on some voxel sizes (11.969702 mm³: radius 8 with glibc's, 7.9999995 correctly rounded) | d | none (fMRIPrep does not call `-EPI`) | correctly rounded by default (`larmorx_core::math::cbrtf`), named where glibc's last bit changes the ball within the grid or the printed radius; `reproduce` uses glibc 2.35's bits (`larmorx_core::math::cbrtf_glibc`, clean-room from `specs/cbrtf.md`, proved on all 2^32 inputs) in both implementations (2026-10-30: the clean-room original, then the replica, whose last-bit warning is gone) | – |
| GLIBC-06 | glibc 2.35 | `tanh` (double) not correctly rounded: one unit (rarely two) in the last place on 21.3 % of 805 million random arguments and on 22,506 of CORE-MATH's 62,880 worst cases; FSL's `bet2` takes its smoothness weight from it at every vertex of every iteration, and the reruns of a surface whose first pass self-intersects amplify that last bit into another surface and mask (`specs/bet.md` §4.5, §8.1) | d | every BET run's surface (measured on the standard tier's 13 real images: the same outputs on 9; other masks on the three rerun cases, Dice 0.9959, 0.9848, 0.9920, and ds000005's BOLD first volume, 0.9966) | glibc's bits in both modes for now (`larmorx_core::math::tanh_glibc`, fdlibm's, proved equal to glibc 2.35's on 12.9 billion arguments); the correctly rounded `larmorx_core::math::tanh` (CORE-MATH) ported and verified, its notice wired (2026-10-30, BET's clean-room part 2a). BET's default keeps glibc's bits (the user, 2026-10-31, rule C: the correctly rounded surface is another surface, not a more accurate one, and its exact notice would make a run 1.9 times slower); the correctly rounded `tanh` on request | – (decided 2026-10-31: glibc's bits kept by default) |
| GLIBC-07 | glibc 2.35 | the double-precision `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `exp`, `log` and `pow` are not correctly rounded (on image intensities, of 6.7 × 10^7 arguments each, one unit in the last place on: `sin` 0.12 %, `cos` 0.085 %, `tan` 0.21 %, `asin` 0.16 %, `acos` 0.071 %, `atan` 0.083 %, `exp` 0.076 %, `log` 0.021 %, `pow` 0.083 %), nor is `sincos` (0.148 % of the FFT's twiddle angles), which gives the twiddle factors of fslmaths' FFT convolution through `cexp` (of the transform lengths 1 to 256, 80 hold a factor one unit away from the exact one): fslmaths' `-sin` ... `-pow` of a double image (`-dt double`; no float result differs) and a few voxels of an FFT convolution (random testing met it once in 114,906 fslmaths cases); in FSL's and AFNI's programs the single-precision `sinf`, `cosf`, `atan2f`, `expf`, `logf` and `powf` too (the functions themselves: GLIBC-02, GLIBC-03), whose last bits reach fslmaths' kernels, `-bptf`, `-tfce` and `-roc`, fslstats' `-e` and `-E`, 3dTshift's `-wsinc5` and `-wsinc9` weights (about 1 % of them), and the paths of the iterative programs (FLIRT and its programs, mcflirt's mutual information, FAST, topup's smoothing, bet2's powers, betsurf's blurring). glibc chooses an FMA build of each of the nine functions at run time on x86-64 CPUs with FMA (every one since 2013, the oracle machines too), and the two builds differ from each other: FSL's own double results depend on the CPU; "glibc's bits" here means the FMA build's (the orchestrator's decision, 2026-11-03); `sincos` has one build; and numpy's float64 `exp` and `log` (the C library's on x86-64 CPUs without AVX-512) and SciPy's powers (C's `pow`), which tedana's `t2smap` takes for its S0, the curve fit's model, the T2* floor, the RMSE and the combination's weights | d | none (fMRIPrep's fslmaths calls compute in float, and its `-s` convolves by separable sums); every multi-echo run's last bits through tedana (810 values of fMRIPrep's ds003592 call) | correctly rounded by default (CORE-MATH, its `tan` ported 2026-11-03); `reproduce` gives glibc's bits (the FMA build's) through `larmorx_core::math`'s `*_glibc` functions: `exp`, `log`, `pow` and the single-precision ones translated from the permissive code glibc carries (Arm's Optimized Routines, fdlibm), and `sin`, `cos` and `sincos` (IBM's Accurate Mathematical Library in glibc, LGPL, never copied or translated) written by a clean-room implementer from a behaviour spec (`specs/glibc-dbl.md`; its table of sines and cosines from a definition, no glibc data; 768 of 768 blocks and 184 special arguments of the black-box record, 1.18 × 10^10 fresh arguments per function against the system's glibc, 0 differ, 2026-11-04); `tan`, `asin`, `acos` and `atan` correctly rounded in both modes (the user's decision of 2026-11-04: glibc's tables for them are searched and fitted data that no definition reproduces), the record's `fn/double-tan` an expected divergence. The clean-room originals' `reproduce` uses them since 2026-11-04 (fslmaths' double functions, kernels, `-bptf`, `-tfce`, `-roc`; fslstats' `-e`, `-E`; FLIRT and its programs; mcflirt's mutual information; FAST; topup's smoothing; bet2's powers; betsurf's blurring; 3dTshift's weighted sinc; since 2026-11-06 prelude's `-c` arctangent, `atan2f`): FAST's fMRIPrep calls and 41 FLIRT cases, the default registration among them, now give FSL's bytes; named in both modes only where a value differs exactly (fslmaths' voxelwise functions, fslstats, avscale, makerot, `convert_xfm -fixscaleskew`, 3dTshift, prelude's `-c` phases), never by the iterative programs or fslmaths' filters (the user's decision of 2026-11-04); fslmaths' clean-room FFT none (a direct sum). The replicas: `exp`, `log`, `pow` (fslmaths' replica 2026-11-03); `sin`, `cos`, `sincos` since 2026-11-04 (step (b), BET's `-S`/`-B`/`-A`/`-A2` part, relay 1), wherever FSL's and AFNI's sources call them: fslmaths' double `-sin` and `-cos` (named exactly where a voxel changes), the FFT convolution's twiddle factors (Armadillo's 65,792 factors of the lengths 1 to 256 and their transforms bit for bit; `difftest/fft-twiddles-glibc-sincos` a pass; a filter, named nothing), the sinc kernels' windows (FLIRT, applyxfm4D, mcflirt; the same float kernels in both modes at every width from 1 to 1001), avscale's half transforms (named where its report changes), and the AFNI replicas' FFT tables and 3dTshift's Fourier phase factors (AFNI's build calls `sincos`; the same floats in both modes on every table length and every float argument). tedana's `t2smap` replica (2026-11-08): numpy's float64 `exp`, `log` and C's `pow` correctly rounded by default, glibc 2.35's bits with `reproduce` (`exp_glibc`, `log_glibc`, numpy's negative `log` as C's +NaN), named exactly where a written value or printed line changes (a second pass, writing nothing); its clean-room original names it in one pass where a written log-linear S0 would differ (`specs/t2smap.md` §15.2). The confounds (2026-11-12): numpy's float64 `cos` in nipype's cosine basis (the default flips the sign of 88 CompCor columns in 20 of fMRIPrep's 108 real components files, their magnitudes the same, and moves 44 by one unit in the 10th decimal: an expected difference, the regressors equivalent), nipy's `sin` and `cos`, niworkflows' powers and `exp` likewise, named exactly where a value changes; SciPy's `as_euler` takes `atan2` and `hypot` correctly rounded in both modes (`atan2` changes 15 of the 22,293 rotation cells of the 36 real files under `reproduce`, `hypot` none); FreeSurfer's robust registration's matrix square roots (2026-11-20) take `hypot` correctly rounded in both modes inside the complex absolute value and square root (`cabs`, `csqrt`; measured at `mri_robust_register`'s replays); its Powell registration's joint-histogram costs (2026-11-23: `MI`, `NMI`, `ECC`) take `log2`, correctly rounded by default (CORE-MATH's), glibc 2.35's bits with `reproduce` (`log2_glibc`: Arm's code without fused operations, glibc's one x86-64 build, equal to the system's `log2` on 2,147,552,192 arguments; glibc's not correctly rounded on 0.0005 to 0.1 % of them), named nowhere (iterative) | none for `sin`, `cos` and `sincos` (2026-11-04); `tan`, `asin`, `acos`, `atan` correctly rounded in both modes (decided); **reproduce** for `atan2` in SciPy's `as_euler` (the confounds' motion parameters: a clean-room `atan2_glibc`, next-steps) |
| ANTSPY-01 | ANTsPy 0.6.3 | inverts an affine without being asked | c? | none | never inverts unasked | – |
| ANTSPY-02 | ANTsPy 0.6.3 | double transforms rounded to float32 | c | none | – | – |
| ANTSPY-03 | ANTsPy 0.6.3 | header direction transposed and rounded | c | none | – | – |
| SDC-01 | sdcflows `grid_bspline_weights` | a sampling position beyond the first or the last control point gets SciPy's extrapolated end polynomial, not the cubic B-spline (−3.27 instead of 0.0208 at 1.5 spacings beyond) | c | none (fMRIPrep's reconstructions are evaluated on the field map's grid, inside the knots: 28 of 28 in the oracle runs); sdcflows' own unwarping: up to 70 Hz outside the BOLD mask (ds005040) | rule D measured, then A: the B-spline's value by default (the same bits inside the grid), `reproduce` sdcflows' (field maps part A, 2026-11-08) | – |
| SDC-02 | sdcflows `grid_bspline_weights` | on a sampling grid rotated relative to the control grid: per-axis weights, each from one index of the voxel (a warning, then a wrong field: 2.3 Hz RMS at 0.5°, 20 Hz at 5°, up to 1,132 Hz) | c | none (fMRIPrep's reconstruction refuses non-aligned grids); sdcflows' own unwarping with fMRIPrep's registrations (rotations of 0.9 to 1.5°): 1.5 to 4.6 Hz RMS, up to 49 Hz, in the brain | rule D measured, then A: the weights at every voxel's own position by default, `reproduce` sdcflows' separable product with its warning (field maps part A, 2026-11-08) | – |
| SDC-03 | sdcflows `CheckRegister` | the translation test is signed (a large negative shift passes); its critical message prints "{mag_files}" | c, f | none (no oracle run registers two magnitudes) | rule A; the branch (FreeSurfer's `mri_robust_register`) is not ported yet: `NotImplementedError` | switch (with the FreeSurfer part) |
| SDC-04 | sdcflows `PhaseMap2rads` (`au2rads`) | a constant phase map becomes NaN everywhere (0 / 0), no error | c | none | rule B: a `ValueError` by default, `reproduce` the NaN map (field maps part A, 2026-11-08) | – |
| SDC-05 | sdcflows `B0FieldTransform.apply` | an integer or numpy float32 readout time fails (`TypeError` in `zip`) | c | none (fMRIPrep passes floats) | rule A: accepted as the float, named; `reproduce` sdcflows' `TypeError` (field maps part A, 2026-11-08) | – |
| SDC-06 | sdcflows `bspline_grid`, `BSplineApprox` | a field map stored as a 4D image of one volume (as fMRIPrep writes `desc-preproc_fieldmap`) fails with numpy's broadcasting `ValueError` | c | none (fMRIPrep fits 3D maps) | rule A: the first three zooms (several volumes: a clear error), named; `reproduce` sdcflows' error (field maps part A, 2026-11-08) | – |
| SDC-07 | sdcflows `TOPUPCoeffReorient` | TOPUP's coefficients (a field in Hz) negated for a BIDS `i` direction: the field inverted (r = −0.999 with the true field) | c | none (fMRIPrep passes FSL's letters, never negated) | rule D measured, then A: never negated, named; `reproduce` negates (field maps part A, 2026-11-08) | – |
| SDC-08 | sdcflows `B0FieldTransform.apply`, `ApplyCoeffsField` | a series read from a file whose axes already run to R, A, S fails (`AttributeError`: numpy's `rollaxis` on nibabel's `ArrayProxy`) | c | none (fMRIPrep uses its own resampler) | rule A: unwarped, named; `reproduce` sdcflows' error (field maps part A, 2026-11-08) | – |
| SDC-09 | sdcflows `SubtractPhases` | no `EchoTime`: Python's `TypeError` of a comparison with None | c | none | rule B: a `ValueError` naming the metadata; `reproduce` the `TypeError` (field maps part A, 2026-11-08) | – |
| SDC-10 | sdcflows `B0FieldTransform.fit(approx=True)` (`ApplyCoeffsField`, sdcflows' unwarping workflow) | on a target not aligned with the coefficients the intermediate grid is built around, and resampled at, the target as given: `xfm_data2fmap` is ignored (ds002603's BOLD references: 7.7 to 8.5 Hz RMS, up to 87 Hz, in the brain) | c | none (fMRIPrep uses its own reconstruction) | rule A: built and sampled where the transform puts the target, named; `reproduce` sdcflows' field (field maps part A, 2026-11-08) | – |
| SDC-11 | sdcflows `resample_to_zooms` (`BSplineApprox`'s resize to `zooms_min`) | onto a grid of a single voxel it fails with nitransforms' bare `AssertionError` (`assert targets.ndim == 2` after numpy's squeeze of the one target point): a field map whose whole extent is below `zooms_min` cannot be fitted | c | none (fMRIPrep's field maps are larger than `zooms_min`) | rule A: the one voxel resampled and the fit made, named; `reproduce` the `AssertionError` (field maps part A, 2026-11-08: its random-testing trial) | – |
| SDC-12 | sdcflows `ReorientImageAndMetadata` | checks the upper-cased orientation code but reorients to the code as given: a lower-case one (`las`) fails in nibabel | c | none (fMRIPrep's PEPOLAR wiring passes `LAS`) | rule A: the upper-cased code; `reproduce` nibabel's error (`lx.sdcflows`, field maps part B) (2026-11-09) | – |
| SDC-13 | sdcflows `Deoblique`, `Reoblique` | nibabel's obliquity (radians) against `OBLIQUE_THRESHOLD_DEG = 0.5`: they act only beyond 28.6°; `_deoblique` centres the plumb grid in voxels and compares axis codes by position | c | the SyN runs' EPIs (oblique up to 20.7°): left as they are | rule D measured, then C: kept in both modes (made plumb as meant, fMRIPrep's most oblique SyN EPI gets a field 8.2 Hz apart at the 95th percentile, another ANTs seed 1.7 Hz, and an unwarped reference no closer to the anatomy) (2026-11-09) | – |
| SDC-14 | sdcflows `_norm_lap` | an image with no positive (or no negative) value after the median's subtraction fails with numpy's `IndexError` (the percentile of nothing) | c | none | rule B: a `ValueError` saying so; `reproduce` numpy's `IndexError` (2026-11-09) | – |
| SDC-15 | sdcflows `init_syn_sdc_wf` | the `zooms_epi` node regrids the clipped EPI and nothing reads it | c | every SyN run (dead work) | rule C: kept as sdcflows (no result depends on it); larmorx does not compute it (2026-11-09) | – |
| SDC-16 | sdcflows `_warp_dir` | the restriction's 1.0 at the phase-encoding axis's position among the fixed image's voxel axes, while ANTs weighs the physical axes: a sagittal or coronal grid frees another axis | c | none (fMRIPrep's SyN EPIs are axial) | rule A: the phase encoding's world axis; `reproduce` sdcflows' position, with a warning (2026-11-09) | – |
| SDC-17 | sdcflows `find_estimators` (2.17.1) | `bids_filters` also restrict the fieldmap-less anatomy and targets, no sessionless T1w serves sessioned runs, the `acquisition`/`ceagent` filters never reach the EPI heuristics (`acquisitions`) | c | none (fMRIPrep 25.2.x runs sdcflows 2.15, which has the corrections) | rule A (the upstream's own correction): 2.15.2's search; `reproduce` 2.17.1's, with notices (2026-11-09) | – |
| SDC-18 | sdcflows `bidict` | a new estimator gets the last free `auto_` index in `range(len(used) + 1)`, not the first | c | every run with unnamed estimators (the names in its derivatives) | rule C: kept (the names are in fMRIPrep's and sdcflows' derivatives and logs) (2026-11-09) | – |
| SDC-19 | sdcflows `find_estimators` | the named estimators are built in a `set`'s order, which changes between processes | b | runs with several named estimators (their order) | pybids' natural order in both modes (nondeterminism is never reproduced) (2026-11-09) | – |
| SDC-20 | sdcflows `get_identifier` | the `KeyError` for an unknown index table is the raw string `'{by}'` | f | none | rule A (a message): the table's name; `reproduce` the literal text (2026-11-09) | – |
| SDC-21 | sdcflows `find_estimators` | case-insensitive regex filters: subject `01` matches `010`, `part-mag` matches `part-imag`, `pe` matches `PE`: other subjects' or identifiers' files join the estimator | c | datasets with list-valued `B0FieldIdentifier`s and several subjects in one index | rule A: exact filters and list membership; `reproduce` sdcflows' (2026-11-09) | – |
| SDC-22 | sdcflows `get_workflow`, `init_fmap_preproc_wf` | every keyword argument goes to the estimator's `init_*_wf`, which ignores the ones it does not take: a misspelt option is ignored | e | none | rule B: a `TypeError` for an argument no estimator workflow takes; `reproduce` sdcflows' (2026-11-09) | – |
| SDC-23 | sdcflows `init_3dQwarp_wf` | `inputnode.in_reference` is connected but not declared (`in_data`, `metadata`): its `fmap_ref` can never be computed | a | none (fMRIPrep does not run 3dQwarp's estimation) | the workflow waits for `3dQwarp`'s port (`NotImplementedError`); then rule B, a clear error (2026-11-09) | switch (with 3dQwarp) |
| SDC-24 | sdcflows `_qwarp2ants` | `np.squeeze` drops every axis of length one before the vector axis: a one-slice warp loses a spatial axis and ANTs does not read it as a displacement field | c | none | rule A: only the axes after the third dropped; `reproduce` sdcflows' (2026-11-09) | – |
| SDC-25 | sdcflows `init_unwarp_wf` | the output documented as the displacement field is never connected: nipype leaves it undefined | c | none (no caller reads it) | rule C: kept (`None`); the same field is `B0FieldTransform.to_displacements` (2026-11-09) | – |
| SDC-26 | sdcflows `init_unwarp_wf`, `ApplyCoeffsField` | `fmap2data_xfm` and `data2fmap_xfm`, declared exclusive, are both set by the graph and `data2fmap_xfm` wins without a word | e | none | rule B: a `ValueError`; `reproduce` sdcflows' (2026-11-09) | – |
| SDC-27 | sdcflows `match_histogram` | matched float values assigned into an integer image with numpy's cast: values its type cannot hold and NaN convert undefined (x86-64: wrapped) | a | none (no workflow calls it) | D13's rule: clamped (NaN to 0) with a warning; `reproduce` x86-64's casts (2026-11-09) | – |
| SDC-28 | sdcflows `epi_mask` | `np.round(1e3 * wshed / wshed.max())` cast to `uint16`: a flat residual, NaN, infinity or overflow converts undefined (x86-64: 0) | a | none (no workflow calls it) | D13's rule: clamped (NaN 0, infinity 65,535) with a warning; `reproduce` x86-64's 0 (2026-11-09) | – |
| SDC-29 | sdcflows' BIDS app | a participant without field maps gets SyN estimators without their anatomical inputs: they fail when run, after the other estimators' work | e | none (fMRIPrep wires them) | rule B: the run stops before any work naming them and `--no-fmapless`; `reproduce` sdcflows' order and failure (2026-11-09) | – |
| SDC-30 | sdcflows' BIDS app | recorded and never used: every session is estimated | e | none | rule A: the sessions given; `reproduce` every session (2026-11-09) | – |
| SDC-31 | sdcflows' BIDS app | read and never used | e | none | rule A: its `fmap` entry restricts the field maps (fMRIPrep's convention); `reproduce` ignored (2026-11-09) | – |
| SDC-32 | sdcflows' BIDS app | recorded, and every estimator built with `sloppy=False, debug=False` | e | none | rule A: they reach the workflows; `reproduce` ignored (2026-11-09) | – |
| SDC-33 | sdcflows' BIDS app | a `--mem-gb` unit `_to_gb` cannot look up, a missing or non-JSON `--bids-filter-file`, a missing `--use-plugin` file: a traceback, exit 1 | e | none | rule B: argparse's error (exit 2); `reproduce` the traceback (2026-11-09) | – |
| SDC-34 | sdcflows' BIDS app | a non-integer `--nprocs` is named by a `functools.partial` representation; missing labels and `analysis_level` in a `set`'s order | b | none | `invalid _min_one value`; sorted (nondeterminism is never reproduced) (2026-11-09) | – |
| SDC-35 | sdcflows' BIDS app | the file is read with PyYAML's `load` without the `Loader` PyYAML 6 requires (`TypeError`) | e | none | rule A: accepted (it must exist; no effect); `reproduce` the `TypeError` (2026-11-09) | – |
| SDC-36 | sdcflows' BIDS app | one registry for every participant: two participants with the same `B0FieldIdentifier` (unique only within a participant in BIDS) stop it with `KeyError` | c | none (fMRIPrep: PIPE-32) | rule A: a registry per participant (the automatic names kept); `reproduce` the `KeyError` (2026-11-09) | – |
| SDC-37 | sdcflows `brain_masker` | the rough mask's largest component is the background (size 0): the whole image is the brain; a constant image divides 0 by 0 | c | none | rule B: a `ValueError`; `reproduce` sdcflows' (2026-11-09) | – |
| SDC-38 | sdcflows `brain_masker` | with no seed left after the rough mask's erosion by `ball(5)` the random walker renumbers label 2 as 1 and the background's probability is taken as the brain's | c | none | rule B: a `ValueError`; `reproduce` sdcflows' (2026-11-09) | – |
| SDC-39 | sdcflows `brain_masker` | `grey_closing(structure=ball(1))` is SciPy's non-flat closing where the flat closing by the ball is meant (last-bit differences) | c? | every phase-difference and PEPOLAR estimate (probabilities in their last bits) | rule D measured, then C: kept (14 inputs of the oracle runs: probabilities at most 1.7e-06 apart, the masks on no voxel) (2026-11-09) | – |
| SDC-40 | sdcflows' BIDS app | the database is built first, so an output folder equal to the dataset (refused next) gets `.bids_db` written into the dataset | e | none | larmorx writes no database (nothing to reproduce) (2026-11-09) | – |
| SDC-41 | sdcflows `config` | `os.path.join(os.getenv('HOME'), ...)` for TemplateFlow's folder: a `TypeError` at import where `HOME` is unset (Windows) | a | none (Linux images) | the home folder Python finds (a crash, never reproduced) (2026-11-09) | – |
| SDC-42 | sdcflows `init_sdcflows_wf` | the figures are named `desc-EstimatorType.PEPOLAR_fieldmap.svg` (the enum's text), not the method's name | c | sdcflows' app's reports (fMRIPrep names them itself) | the reports are larmorprepx's (D7): rule A there, `reproduce` the enum's text (2026-11-09) | switch (with the reports) |
| SDC-43 | sdcflows `get_trt` | a zero or empty `TotalReadoutTime` raises `ValueError` whose message is only the value in quotes (`'0'`) | f | none | the same message (kept) (2026-11-09) | – |
| SDC-44 | sdcflows `_warp_dir` | the oblique-dataset message goes through `Logger.warn` (a `DeprecationWarning`) | f | every oblique SyN run (a deprecation warning) | the same message through `warning` (2026-11-09) | – |
| SDC-45 | sdcflows `FieldmapFile`, `find_anatomical_estimators` | `FieldmapFile` parses its entities from the file's absolute path, where pybids' derivatives patterns (`den-`, `res-`, `desc-`, `label-`, ...) have no separator before them, and the fieldmap-less search queries the raw layout with every entity of its targets: a dataset below a folder such as `golden-clone` or `andres-lab` stops it with `ValueError: 'den' is not a recognized entity` | a | `--use-syn-sdc` (and sdcflows' BIDS app) on a dataset stored below such a folder (outside the container wrappers, which mount it at `/data`) | rule A: the entities of the path from the participant's `sub-*` folder (niworkflows' `relative_to_root`; a file below none keeps sdcflows' parse), with a warning when they changed; `reproduce` sdcflows' entities and error (2026-11-09) | – |
| SDC-46 | sdcflows `brain_masker` | the random walker's probabilities are cropped with `[..., padding:-padding, ...]`, an empty slice for `padding=0`: the probability and the mask are written as 0 x 0 x 0 images and the brain unmasked (an empty boolean index changes nothing) | a | none (sdcflows' `BrainExtraction` pads by 5) | rule A: the whole image's probability and mask, with a notice; `reproduce` sdcflows' empty images and unmasked brain (2026-11-09) | – |
| SKI-01 | scikit-image `random_walker` | with a mask, nodes numbered by the remaining edges' ends but labels by the mask: a mask pixel without neighbours shifts every later node (probabilities off by up to 0.59) | c | none (`brain_masker`'s markers isolate no pixel) | rule A: both numbered by the mask, with a warning; `reproduce` scikit-image's (2026-11-09) | – |
| SKI-02 | scikit-image `match_histograms` | an unsigned image's reference counted with `bincount`: a float or negative reference, or a `uint64` image, refused | c | none (no workflow calls it) | rule A: counted with `unique`, scikit-image's result wherever it gives one; `reproduce` its error (2026-11-09) | – |
| SKI-03 | scikit-image `random_walker` | labels that are not consecutive come back as their consecutive renumbering (3 and 7 as 1 and 2) | c | none (`brain_masker`'s labels are 1 and 2) | rule A: the labels given, with a warning; `reproduce` scikit-image's (2026-11-09) | – |
| SKI-04 | scikit-image `random_walker` | `return_full_prob` with no pixel to segment returns the seeds' boolean masks along the last axis, not `(nlabels, ...)` probabilities | c | none | rule A: the documented probabilities, with a warning; `reproduce` scikit-image's (2026-11-09) | – |
| PD-01 | pandas `read_csv` (3.0.6 and 2.2.3) | the default float parser (`precise_xstrtod`) keeps at most 17 digit characters, the leading zeros of `0.00...` included, accumulates them in a double and divides by one power of ten, so most values `to_csv` writes (their shortest `repr`, up to 17 significant digits) are read back as another double, one or more units in the last place off (186,107 of 200,000 motion-like values) | d | every run: most motion, FD, RMSD, signal and expansion values of the confounds file are pandas-perturbed (the default changes 90,043 of 1,862,699 cells of the 36 final tables) | rule A (decision D3): the correctly rounded value of the same text; `reproduce` pandas' parse at every node boundary of fMRIPrep's chain, which gives fMRIPrep's bytes (the confounds' part, 2026-11-12) | – |
| PD-02 | pandas `to_json` (ujson) | the 10-decimal formatting of doubles (ujson's `Buffer_AppendDoubleUnchecked`) multiplies the fraction by 1e10 in floating point, truncates it and rounds the remainder, ties of an even last digit down and of a last digit 0 up, so some values are written with another 10th decimal than the correctly rounded one (1,642 of 200,028) | d | none on fMRIPrep's metadata (nipype's `%.10f` texts: the two agree) | rule A (decision D3): correctly rounded 10-decimal values; `reproduce` ujson's text (the confounds' part, 2026-11-12) | – |
| PD-03 | pandas `read_csv` | an integer column with missing values marks them with int64's minimum before turning them into NaN, so a value equal to -9223372036854775808 in it is read as NaN | c | none | rule A: the value kept (as a float); `reproduce` pandas' (the confounds' part, 2026-11-12) | – |
| TED-01 † | tedana `t2smap` (adaptive mask) | a NaN among the first echo's temporal means (a NaN sample, or no volume left) makes the dropout method's 33rd percentile NaN: `ValueError: attempt to get argmax of an empty sequence` | c | none | rule A: the percentile and the reference voxels from the means that are not NaN (an infinite mean kept, as tedana keeps it: since 2026-11-12, it was left out with the NaN ones before); none left: a clear error, named; `reproduce` tedana's error (the t2smap replica, 2026-11-08; the clean-room original, 2026-11-11) | – |
| TED-02 † | tedana `t2smap --exclude` | an index equal to the number of volumes is accepted, then numpy's `IndexError` | e | none | rule B: refused with the check's own message, as a larger index is; `reproduce` tedana's error (2026-11-08) | – |
| TED-03 † | tedana `t2smap` without `--mask` | when nilearn's `compute_epi_mask` finds no voxel (its `MaskWarning`) the run goes on and fails with `IndexError: index -1 is out of bounds for axis 0 with size 0`; with too few voxels for the adaptive mask's threshold, the argmax `ValueError` | c | none (fMRIPrep passes its BOLD mask) | rule B: a clear error; `reproduce` tedana's (2026-11-08) | – |
| TED-04 † | tedana `t2smap --mask` | a mask is applied by voxel index, its affine never compared with the data's: a mask of the same shape in another space is used silently | c | none (the four real calls' masks have the data's affine) | rule B: refused with nilearn's own "Mask affine ... is different from img affine" message (the mask against the first echo); `reproduce` uses it (2026-11-08) | – |
| TED-05 † | tedana `t2smap` (26.x) | only the limited T2* map is capped (values above ten times its 99.5th percentile set to it); the full map, which weights the optimal combination and which fMRIPrep keeps as its T2* map, keeps the fit's largest values (up to 239,794 s on fMRIPrep's ds003592 call); tedana 25.0.1 capped the full map too | c | none with fMRIPrep 25.2.6 (tedana 25.0.1); with tedana 26: 2 to 34 voxels of each of fMRIPrep's four multi-echo calls, and the combination's weights there | rule A (tedana's history shows no reason: ME-ICA/tedana#1290): the full map gets the limited map's cap, named with the count; `reproduce` tedana 26.0.3's uncapped map (2026-11-08) | – |
| TED-06 † | tedana `t2smap --fittype curvefit` | a voxel whose log-linear start lies outside the curve fit's bounds (a T2* ≤ 0: a signal rising with the echo time) is reported as a failed fit and keeps the log-linear estimate | c | every multi-echo run (1,919 of the 1,930 failures on fMRIPrep's four calls) | rule D measured, then C: kept and documented (refits from the clipped start beat the log-linear residuals in only 15 to 29 % of these voxels); no switch (2026-11-08) | – (rule C: kept) |
| TED-07 † | tedana `t2smap --fittype curvefit --verbose` | the T2* and S0 variance maps are written swapped (each holds the other's variance) | c | none (fMRIPrep does not pass `--verbose`) | rule A: each written under its own name, named; `reproduce` swaps them (2026-11-08) | – |
| TED-08 † | tedana `t2smap --fittype curvefit` | a voxel with one good echo is fitted with two and kept in the full maps, but a failure of that fit is not marked in the failures map, nor are its variances in the `--verbose` maps | c | none (fMRIPrep keeps the T2* map and the combined series) | rule A: marked and written, named; `reproduce` tedana's maps (2026-11-08) | – |
| TED-09 † | tedana `t2smap` (the log-linear fit, the curve fit's start) | one infinite sample (or an integer scaled beyond float32) makes the T2* and S0 of every voxel with the same number of good echoes NaN (one least-squares problem for them all) | c | none known (no infinite value in the oracle runs) | rule A: that voxel NaN alone, the others solved without it, named; `reproduce` tedana's (2026-11-08) | – |
| TED-10 † | tedana `t2smap -e` | an infinite echo time is accepted (taken as milliseconds) and fails in numpy's least squares: `LinAlgError: SVD did not converge in Linear Least Squares` | e | none | rule B: a clear error; `reproduce` tedana's (2026-11-08) | – |
| TED-11 † | tedana `t2smap --n-independent-echos 0` | Python's `ZeroDivisionError` | e | none | rule B: a clear error; `reproduce` tedana's (2026-11-08) | – |
| TED-12 † | tedana `t2smap` with one echo | accepted, then an unrelated numpy error (`IndexError: invalid index to scalar variable`, or `column_stack`'s `ValueError`) | e | none | rule B: a clear error; `reproduce` tedana's (2026-11-08) | – |
| TED-13 † | tedana `t2smap --dummy-scans` | a count that removes every volume fails, after numpy's "Mean of empty slice" warnings, with the argmax `ValueError`; a negative count shifts `--exclude`'s indices up instead | e | none | rule B: a clear error; `reproduce` tedana's (2026-11-08) | – |
| TED-14 † | tedana `t2smap --debug` | the T2* floor's message counts echoes times voxels as voxels (its count and percentage are wrong for more than one echo) | f | none | rule A: the voxels counted (a message only); `reproduce` tedana's text (2026-11-08) | – |
| TED-15 † | tedana `t2smap --combmode paid` | a voxel whose good echoes are constant over time (every voxel of a one-volume series) gets weights summing to zero and the run fails with numpy's `ZeroDivisionError: Weights sum to zero, can't be normalized` | c | none (fMRIPrep combines with `t2s`) | rule A: those voxels weighted equally, named (a one-volume series: rule B, a clear error); `reproduce` tedana's (2026-11-08) | – |
| TED-16 † | tedana `t2smap --exclude` | a list that removes every volume is accepted: nothing is fitted, and every voxel's T2* (500 ms) and S0 (1) and their combination are written with exit status 0 (the curve fit fails with an empty-minimum `ValueError`, the dropout method with the argmax error) | e | none | rule B: a clear error; `reproduce` tedana's (2026-11-08, its random-testing trial) | – |
| TED-17 † | tedana `t2smap` | a single voxel left for the fit (a one-voxel mask, or one voxel with good signal) fails with `IndexError: too many indices for array` (both fit types and fit modes) | c | none | rule A: fitted, named; `reproduce` tedana's error (2026-11-08, its random-testing trial) | – |
| TED-18 † | tedana `t2smap` | the limited T2* map's cap is its 99.5th percentile, 0 when more than 99.5 % of its values are 0 (voxels of one good echo): every positive limited T2* is set to 0, and the RMSE computed with T2* = 0 | c | none | rule A: no cap of 0 or less, on either map, named; `reproduce` tedana's (2026-11-08, its random-testing trial) | – |
| TED-31 | tedana `t2smap` | no voxel left for the fit (the adaptive mask removes every voxel of the mask): after the adaptive mask image, `Computing T2* map` and the echo times' check, `IndexError: index 0 is out of bounds for axis 1 with size 0` (both fit types and fit modes; with `--fitmode ts` and no volume left neither the check nor this error is reached) | c | none (fMRIPrep's masks hold good signal) | rule B: a clear error, named (`no voxel of the mask has good signal ..., so there is nothing to fit`); `reproduce` tedana's error; both implementations (found by the clean-room original's black-box probe, 2026-11-11; the replica since 2026-11-12) | – |
| TED-46 | tedana `t2smap` (the log-linear fit, the curve fit's start) | a voxel whose log-linear observations are all equal, finite and not all 0 (saturated samples: no decay), in a group with two distinct echo times, gets the batched least squares' rounding noise as its slope, never 0, its sign set by the voxel's place in the batch and the LAPACK and BLAS builds: T2* 1 ms (negative noise) or 1e16 ms and more (positive), never the 500 ms of no decay, and the limited map's cap can move with them; the curve fit started there ends at T2* 1 ms or beyond 1e16 ms with S0 x + 0.5 | c | none on fMRIPrep's calls (no such voxel in the oracle runs) | rule A: the slope 0 (S0 exp(y), T2* 500 ms after the floor), the group's other voxels unchanged; in the curve fit its exact solution (S0 the samples' value, not a failure; rule D measured first, `validation/investigations/t2smap-spec/ted46_curvefit.py`); named; `reproduce` tedana's noise bit for bit (the ports of numpy's `lstsq` and SciPy's `curve_fit`); both implementations (found by the clean-room original's random testing, 2026-11-11; spec writers 2 and 4) | – |
| AFNI-01 † | 3dTshift, 3dAutomask, 3dUnifize | negative `scl_slope`: output sign-flipped and scaled | c | rare | corrected by default in both implementations (replica 2026-10-12); the clean-room originals of 3dAutomask and 3dUnifize since 2026-10-23 | – |
| AFNI-02 † | 3dTshift, 3dAutomask, 3dUnifize | float32 with slope and intercept scaled twice | c | rare | corrected by default in both implementations (scales once; replica 2026-10-12); the clean-room originals of 3dAutomask and 3dUnifize since 2026-10-23 | – |
| AFNI-03 † | 3dTshift (3dAutomask, 3dUnifize: no slice timing written) | header slice code 2 (sequential decreasing): no shift (AFNI 25.2.09; **fixed in AFNI 26.3.05**) | c | none | corrected by default in both implementations (replica 2026-10-12); fixed upstream in AFNI 26.3.05 exactly as larmorx corrected it: both implementations follow 26.3.05 in both modes and name it no more (the GPL replicas and the clean-room originals, 2026-10-29) | – |
| AFNI-04 † | 3dTshift | can crash for a shift beyond the series on odd slices | a | none | defined (zeros) | – |
| AFNI-05 † | 3dTshift | `-no_detrend` de-means one voxel of each pair only (AFNI 25.2.09; **fixed in AFNI 26.3.05**) | c | none | corrected by default in both implementations (replica 2026-10-12); fixed upstream in AFNI 26.3.05 exactly as larmorx corrected it: both implementations follow 26.3.05 in both modes and name it no more (the GPL replica and the clean-room original, 2026-10-29) | – |
| AFNI-06 † | 3dTshift | `-rlt+` restores the intercept; the help says the mean | f | none | AFNI's behaviour, in both implementations and both modes; larmorx's docs say what `-rlt+` does | – (decided 2026-10-12: the help text is the error) |
| AFNI-07 † | 3dTshift, 3dAutomask, 3dUnifize | metre or micron units: voxel sizes converted; the origin not (plumb grid) or the whole sform not (oblique grid) | c | rare | corrected by default in both implementations (converts), `reproduce` gives AFNI's geometry in both (the original since 2026-10-12, spec §6.1); the clean-room originals of 3dAutomask and 3dUnifize since 2026-10-23 | – |
| AFNI-08 † | 3dTshift, 3dAutomask, 3dUnifize | a copy of the input whose kept slice times are all within 3 ms of 0 gets `slice_end` 0 | c | none | corrected by default in both implementations, with a switch (the original since 2026-10-12, spec §6.2); 3dAutomask's masked input and 3dUnifize `-EPI`, both implementations: named where the kept times are all within 3 ms of 0 (in `reproduce`, every header slice code 2) (2026-10-29) | – |
| AFNI-09 † | 3dTshift | slice-time files rounded two ways | d | none | replica reproduces | – |
| AFNI-10 † | 3dTshift, 3dAutomask, 3dUnifize | AFNI's own header extension (7 digits) wins over the NIfTI header | d | AFNI-written inputs (fMRIPrep's 3dAutomask reads 3dUnifize's output: ds005454's BOLD reference, a header 7th digit) | replicas reproduce; originals ignore (the 3dAutomask original since 2026-10-23: data bit-identical, header as AFNI's without the extension); AFNI's obliquity report comes from the extension's matrix too: on the data panel's 3dAutomask inputs (3dUnifize's outputs) its angle differs in the 5th digit from the original's (20.646870 against 20.646889 for ds000228), and AFNI on the input without its extension prints the original's (2026-10-29: the parity suite explains these messages by AFNI-10) | – |
| AFNI-11 † | 3dTshift, 3dAutomask, 3dUnifize | existing output: not written, exit 0 (unless `-overwrite` or `AFNI_DECONFLICT` says to overwrite, rename or stop) | e | none | error (exit 1) in both implementations; `reproduce` exits 0 without writing; `-overwrite` and `AFNI_DECONFLICT` as AFNI in both modes (both implementations, the original since 2026-10-12; spec §6.3, §7.1); the clean-room originals of 3dAutomask and 3dUnifize since 2026-10-23 | – |
| AFNI-12 † | 3dTshift, 3dAutomask, 3dUnifize | output names with blanks or non-ASCII refused, at the option scan (exit 1) and, for names starting with `3dcalc`, when written (nothing written, exit 0); with `AFNI_ALLOW_ARBITRARY_FILENAMES` only empty names and, when written, names starting with `-` | e | paths with blanks | any name accepted in both implementations; `reproduce` refuses them at both checks, with the variable as AFNI (the original since 2026-10-12; spec §6.3, §7.1); the clean-room originals of 3dAutomask and 3dUnifize since 2026-10-23 | – |
| AFNI-13 † | 3dTshift | unknown pattern: "ERROR", not "FATAL ERROR" | f | none | AFNI's text in both implementations (the original since 2026-10-12) | – |
| AFNI-14 † | 3dTshift | `-no_detrend` with Fourier: "changing default", then fatal | f | none | AFNI's text in both implementations (the original since 2026-10-12) | – |
| AFNI-15 † | AFNI build | parallel make races | b | none | – | – |
| AFNI-16 † | 3dTshift, 3dAutomask, 3dUnifize | a matrix within about 0.01° to 0.024° of plumb (a single-precision test; the angle depends on the voxel size) is written plumb, its tilt discarded | c | slightly oblique inputs | corrected by default in both implementations (keeps the matrix; decided 2026-10-12); `reproduce` writes AFNI's plumb matrix byte for byte in both (the original since 2026-10-12, spec §6.1); the clean-room originals of 3dAutomask and 3dUnifize since 2026-10-23 | – |
| AFNI-17 † | 3dTshift | the slice fields of a copy describe its slice times only to within 3 ms (slices less than 3 ms apart can be shifted by one in the range) | d | none | both implementations reproduce it in both modes (the original since 2026-10-12, spec §6.2) | – |
| AFNI-18 † | 3dTshift, 3dAutomask, 3dUnifize | an input name with a blank is read as a list of datasets (unless `AFNI_PATH_SPACES_OK`): an input in a directory with a blank cannot be opened | e | paths with blanks | both implementations read one file by default, AFNI's list in `reproduce` (2026-10-12; spec §7.1); the clean-room originals of 3dAutomask and 3dUnifize since 2026-10-23 | – |
| AFNI-19 † | 3dTshift | `AFNI_ALLOW_MILLISECONDS` with `-TR` in ms: `toffset` written in ms, labelled seconds | c | none | both implementations write seconds by default, AFNI's in `reproduce` (2026-10-12; spec §7.1) | – |
| AFNI-20 † | 3dTshift, 3dAutomask, 3dUnifize | a one-row dataset written as a 1D text file under the NIfTI name (unless `AFNI_WRITE_1D_AS_PREFIX`) | c | none | NIfTI in both implementations and both modes, the decision named (AFNI's file has a random identifier) | – |
| AFNI-21 † | 3dTshift | warning and error labels in terminal colour codes, also in files and pipes | f | log files | `reproduce` writes them in both implementations (the original since 2026-10-12); plain labels by default | – |
| AFNI-22 † | 3dTshift, 3dAutomask, 3dUnifize | `-Dname=value` with blanks or a blank around `=` sets another value (`-DX=a b` sets `a=b`) | e | none | both implementations read the value as written by default, as AFNI in `reproduce` (2026-10-12; spec §7.1) | – |
| AFNI-23 † | 3dTshift, 3dAutomask, 3dUnifize | `AFNI_NIFTI_SCALE=NO`: integer data keep the slope and lose the intercept, so their values are off by it | c | none | corrected by default in both implementations (decided 2026-10-12; the original the same day): AFNI's integers kept, the intercept written as `scl_inter`; with `-rlt -ignore`, read as without the variable; reproduced with the switch (spec §7.1); the clean-room originals of 3dAutomask and 3dUnifize since 2026-10-23 | – |
| AFNI-24 † | NIfTI library | the quaternion's quotients and sums in `long double`, so results depend on the build (x87 on x86-64) | d | none | both implementations give x86-64's results on every platform (2026-10-12) | – |
| AFNI-25 † | 3dTshift | `-ignore` as the last argument: a crash (exit 1 from AFNI's signal handler, with a crash banner) | a | none | "-ignore needs an argument!", exit 1, in both implementations and both modes | – |
| AFNI-26 † | 3dTshift, 3dAutomask, 3dUnifize | an output that cannot be opened for writing (a missing or read-only directory, a read-only file, a directory of that name): an error message, nothing written, exit 0 | e | none | an error, exit 1, in both implementations by default; `reproduce` writes nothing and exits 0 with AFNI's message in both (the replica and then the original, 2026-10-12; spec §7.1); the clean-room originals of 3dAutomask and 3dUnifize since 2026-10-23 | – |
| AFNI-40 † | 3dAutomask, 3dUnifize | an option's value missing as the last argument (`-peels`, `-nbhrs`, `-clfrac`, `-SI`, `-dilate`, `-erode`; `-T2up`): a crash | a | none | an error (exit 1) in both modes, after AFNI's messages; the clean-room originals of 3dAutomask and 3dUnifize since 2026-10-23 | – |
| AFNI-41 † | 3dAutomask | `-nbhrs` outside 6..26 silently becomes 17 (the range check never runs); 19..26 act as 18 | e (c? until 2026-10-23) | none | refused by default in both implementations (a fatal error naming AFNI-41; the replica since the small-fixes part, the clean-room original since 2026-10-23); `reproduce` keeps AFNI's behaviour | – (rule B, 2026-10-23) |
| AFNI-42 † | 3dAutomask | `-NN1`, `-NN2`, `-NN3` also set the peeling threshold to 6, 18, 26, overriding `-nbhrs` (an explicit `-NN2` peels with 18, the default with 17) | c? | none | AFNI's behaviour in both modes | – (decided 2026-10-23, rule C: AFNI's behaviour kept, documented) |
| AFNI-43 † | 3dAutomask | `-peels 0` peels once; the help says 0 turns the peeling off | c | none | corrected by default (no peel), named when the mask changes; `reproduce` peels once; the clean-room originals of 3dAutomask and 3dUnifize since 2026-10-23; the GPL replica also names it where only the clustering messages differ (2026-10-25); a negative `-peels` peels once in both modes, as the replica's default (the clean-room original before 2026-10-29 did not peel); the clean-room original names it also where only the clustering messages differ and are shown, not with `-q` (2026-10-29) | – |
| AFNI-44 † | 3dAutomask | the large-hole filling runs or not depending on the number of slices only (32 to 93 slices: yes; fewer: no) | c? | every BOLD reference (fMRIPrep's) | AFNI's behaviour in both modes | – (decided 2026-10-23, rule C: AFNI's behaviour kept, documented) |
| AFNI-45 † | 3dUnifize | `-T2up` at or near 100: the percentile read one past the sorted values (memory never written; in AFNI's runs 0, which zeroes the output) | a | none | inverts about the largest value by default, named; `reproduce` fills the read with 0; the clean-room originals of 3dAutomask and 3dUnifize since 2026-10-23 | – |
| AFNI-46 † | 3dUnifize | `-T2` on a 2D image smaller than 16 × 16: an empty automask dereferenced, a crash | a | none | an error (exit 1) in both modes, after AFNI's messages; the clean-room originals of 3dAutomask and 3dUnifize since 2026-10-23 | – |
| AFNI-47 † | 3dUnifize | more than a million voxels with an axis of 2 or 3: the half-size scale image comes back smaller than the input and is read past its end (a crash in AFNI's runs, or values from that memory) | a | none | the scale brought back to the input's grid by default, named; `reproduce` reads AFNI's smaller image, 0 past its end; the clean-room originals of 3dAutomask and 3dUnifize since 2026-10-23 | – |
| AFNI-48 † | 3dUnifize | `-T2` three times: neither inverted back nor edge-clipped (the output stays inverted); the help documents once and twice | e (c? until 2026-10-23) | none | refused by default in both implementations (a fatal error naming AFNI-48; with `-EPI`, which implies `-T2` itself, it runs as in AFNI); `reproduce` keeps AFNI's behaviour | – (rule B, 2026-10-23) |
| AFNI-49 † | 3dUnifize | the help gives `-clfrac`'s default as 0.1, then says it was raised to 0.2 in 2016; the code uses 0.2 | f | none | 0.2; larmorx's docs say so | – |
| AFNI-75 † | 3dUnifize | `-EPI` sets the neighbourhood's radius from the voxel size ("-EPI changes -Urad to N voxels"), unbounded: on micrometre voxels N is about 6100 and the ball of neighbours has about 10¹² points; AFNI fills the machine until it is stopped | c (rule C for the method, 2026-10-25) | none (fMRIPrep does not call `-EPI`; its voxels are millimetres) | the method kept; by default both implementations compute the ball's memory first (AFNI's method: (4/3·π·r³ + 1)·(24 + 4·w) bytes) and stop at once, naming AFNI-75 with the GiB needed, the radius, the voxels and the likely cause (micrometre units), the same words in both (the replica since 2026-10-25, the clean-room original since 2026-10-30, specs/3dUnifize.md §9.1); reproduce attempts it as AFNI does (the original keeps only the ball's lines that reach the grid: the same values, little memory) | – |
| AFNI-86 † | 3dvolreg (`-nocoarserot`) | `-nocoarserot` is read as `-noclip` (its first four letters are tested first): the registered volumes are no longer clipped and `-twopass`'s coarse rotation search stays on | e | none (fMRIPrep does not pass it) | rule A: as the help says by default (the search off, the clipping kept), named; `reproduce` AFNI's reading; the replica 2026-11-06 (`twopass/nocoarserot`, `edge cases/*-nocoarserot`); the clean-room original the same since 2026-11-08 (record `afni-volreg-original`: `afni86`, `afni86-alone`) | – |
| AFNI-87 † | 3dvolreg (byte datasets) | a byte dataset's registered volumes are each stretched from their own minimum and maximum to 0..255.9 and truncated, not rounded | c | none (fMRIPrep's BOLD series are not bytes) | rule A: rounded and clamped bytes by default, named where they differ; `reproduce` AFNI's stretch; the replica 2026-11-06 (`datatypes/byte`, `messages/verbose-byte`); the clean-room original the same since 2026-11-08 (record `afni-volreg-original`: `uint8`, `uint8-fourier`, `verbose-byte`) | – |
| AFNI-88 † | 3dvolreg (an option's value missing) | an option that needs a value, given as the last argument, reads past the arguments: a crash (`-savedisp`'s check is off by one); `-input`, `-rotparent`, `-gridparent` and `-1Dmatrix_save` give a message instead | a | none | an error (exit status 1) in both modes, AFNI's own message where it has one; the replica 2026-11-06 (`errors/*-last`); the clean-room original the same since 2026-11-08 (record `afni-volreg-original`: `afni88-prefix`, `-input`, `-rotparent`, `-matrix`, `-base`) | – |
| AFNI-89 † | 3dvolreg | a base whose least squares cannot be set up (a constant volume, all-zero weights, a dimension below 2) prints the fit's errors, then crashes at the first registered volume | a | none | AFNI's messages, then an error (exit status 1) in both modes; the replica 2026-11-06 (`edge cases/constant-twopass`, permanent case `constant-twopass-lsqfit`); the clean-room original the same since 2026-11-08 (record `afni-volreg-original`: `afni89-const`, `afni89-half`, `afni89-weight`, `afni89-weight-twopass`) | – |
| AFNI-90 † | 3dvolreg (output names) | a `-prefix`, `-dfile` or `-1Dfile` value, or `-weight`'s dataset name, of 256 bytes or more overflows a fixed buffer (AFNI aborts: "buffer overflow detected"); `-maxdisp1D`'s name is cut to its first 997 bytes | a, e | none | rule A: every name kept whole by default, named; `reproduce` refuses the long names where AFNI aborts and cuts `-maxdisp1D`'s; the replica 2026-11-06 (`defects/prefix-255`, `defects/prefix-256`); the clean-room original the same since 2026-11-08 (record `afni-volreg-original`: `afni90-prefix`, `-dfile`, `-1dfile`, `-weight`; `afni90-maxdisp`, a `-maxdisp1D` name of 254 bytes written) | – |
| AFNI-92 † | 3dvolreg (`-nomaxdisp`) | `-maxdisp` (the default) leaves the automask's clip fraction at 0.333 for the rest of the run, so `-nomaxdisp`, an option about an output, changes `-twopass`'s coarse rotation search (its mask with 0.5) | c | none (fMRIPrep keeps `-maxdisp`) | rule A: the same search with and without by default, named; `reproduce` AFNI's; the replica 2026-11-06 (`twopass/nomaxdisp`); the clean-room original the same since 2026-11-08 (record `afni-volreg-original`: `afni92`; named when the first pass with the coarse rotation search starts, as the replica names it) | – |
| AFNI-93 † | 3dvolreg (`-twopass`) | on a volume too thin for the coarse search's edge every candidate's region holds no voxel and scores 0, so the first candidate wins: a start shifted by −2 steps along z and rotated by −9°, −18°, −9° | c | none (BOLD volumes are thick enough) | rule A: such candidates are not taken by default (no shift, no rotation), named; `reproduce` AFNI's; the replica 2026-11-06 (`edge cases/four-slices-twopass`, `four-slices-nocoarserot`); the clean-room original the same since 2026-11-08 (record `afni-volreg-original`: `afni93`, `afni93-one-slice`) | – |
| AFNI-94 † | 3dvolreg (`-twopass -coarse 1`) | on a volume of 120 voxels or more along every axis the subsampled coarse search halves its step to 0 and never ends | a | none (fMRIPrep's `-coarse` is the default) | an error before the work, in both modes; the replica 2026-11-06 (`defects/coarse-1-large`, 120³ voxels); the clean-room original the same since 2026-11-08 (record `afni-volreg-original`: `afni94`) | – |
| AFNI-95 † | 3dvolreg (`-base`) | a second `-base` is refused only when the first was a dataset or an index above 0: `-base 0 -base 3` registers to volume 3 | e | none | rule B: refused by default ("Can't have two -base arguments", exit status 1), named; `reproduce` AFNI's; the replica 2026-11-06 (`errors/base-twice`); the clean-room original the same since 2026-11-08 (record `afni-volreg-original`: `afni95`) | – |
| AFNI-96 † | 3dvolreg (`-rotparent`) | a `-rotparent` dataset with `VOLREG_MATVEC_000000` but without `VOLREG_CENTER_OLD` or `VOLREG_CENTER_BASE`, or with fewer than 3 numbers in one, is read through a null pointer or past the attribute | a | none | an error (exit status 1) in both modes, naming the attribute; the replica 2026-11-06 (read from the source; no suite case: such a dataset needs a hand-made AFNI extension, larmorx writes none); the clean-room original the same since 2026-11-08 (record `afni-volreg-original`: `afni96-centre` and `afni96-base`, AFNI-written `-rotparent` datasets with an attribute dropped, where AFNI crashes; `afni96-short`, a centre of two numbers, an expected divergence: AFNI reads past it and goes on) | – |
| AFNI-97 † | 3dvolreg (`-Fourier`, `-final Fourier`) | a rotation whose shear shifts the last of an odd count of rows, and the previous pair's second row, beyond the row length clears the missing second row through a null pointer: a crash (rotations far beyond a head's motion, as a runaway first pass reaches) | a | none (fMRIPrep's head motions are small) | rule A: the row cleared alone by default, as AFNI clears a pair, named; `reproduce` stops where AFNI crashes, after AFNI's messages; the replica 2026-11-06 (random testing's trial; permanent cases `fourier-lone-row-default`, `fourier-lone-row-null`); the clean-room original the same since 2026-11-08 (no suite case: its random-testing trial met it on AFNI's runaway first passes, small uint8 or int16 series with `-Fourier -twopass`; whether a run meets it follows the ties, so random testing accepts an exit status that differs only by AFNI-97) | – |
| AFNI-98 † | 3dvolreg (messages) | with `-input`, the messages about a base index beyond the volumes and a weight of another size print the argument after the options instead of the dataset: `(null)` when there is none | f | none | rule A: the dataset's name by default; `reproduce` AFNI's text; the replica 2026-11-07 (`errors/base-beyond-input`, `base-beyond-input-stray`); the clean-room original the same since 2026-11-08 (record `afni-volreg-original`: `afni98-base`, `afni98-weight`) | – |
| AFNI-99 † | 3dvolreg (`-maxdisp`, `-savedisp`) | the maximum displacements and `-savedisp`'s fields convert the matrix to the dataset's axes with their signs but leave the voxel positions unsigned: for an axis stored L2R, P2A or S2I (RAS and LAS storage among them) they are the displacements of the position mirrored about the axis' centre (the same data stored RAS and LPS: 1.718 against 1.672 mm; `-savedisp`'s fields off by up to 12.3 mm) | c | none for the registered volumes; the `-maxdisp1D` values fMRIPrep writes and does not use (RobustAverage takes the registered volumes only) | rule A: the displacements of the voxels themselves by default, named where a value printed or written changes; `reproduce` AFNI's; the replica 2026-11-07 (every fMRIPrep call's `-maxdisp1D` files, `outputs/savedisp-oblique`, `datatypes/s3_oblique`, `s4_sagittal`; the site's example, LAS against LPS); the clean-room original the same since 2026-11-08 (record `afni-volreg-original`: `afni99-lps`, `afni99-ras`, `afni99-savedisp` and every fMRIPrep call's `-maxdisp1D` files, 17 cases) | – |
| FSL-01 † | mcflirt | last volume not initialised from the previous one | c | every run | corrected by default (`upstream_defects`, 2026-10-11); on a synthetic series with large motion mcflirt's last volume converges to a 180° rotation, the corrected one to 0.36 mm from the truth ([mri-hmc-normcorr-count.md](../validation/mri-hmc-normcorr-count.md)) | – |
| FSL-02 † | mcflirt | normalised correlation effectively uncentred | c | every run | reproduces; the corrected count is opt-in (`normcorr_count="weights"`), measured in [mri-hmc-normcorr-count.md](../validation/mri-hmc-normcorr-count.md): a change about the size of mcflirt's band, no gain against the ground truth | – (decided 2026-10-23, rule C: mcflirt's behaviour kept; the corrected count stays opt-in) |
| FSL-03 † | mcflirt | in-plane mode pads the first stage's reference twice | c, f | none | corrected by default (`upstream_defects`, 2026-10-11) | – |
| FSL-04 † | mcflirt `-gdt` | reference gradient unused; absolute `-out` aborts | c, a | none | refused by default (both implementations); the replica reproduces it with `reproduce` (2026-10-24) | – |
| FSL-05 † | mcflirt | `-scaling`, `-hist` ignored; `-edge` not an option | e | none | ignored with a warning; `-edge` explained (2026-10-11) | – |
| FSL-06 † | mcflirt | unknown `-cost` silently keeps normcorr | e | none | corrected by default (`upstream_defects`, 2026-10-11): an error | – |
| FSL-07 † | mcflirt | numeric arguments read without a check (a word that is not a number reads as 0, trailing characters are ignored); `-help` alone exits 1 | e | none | corrected by default (`upstream_defects`, 2026-10-11) | – |
| FSL-08 † | mcflirt `-stats`, `-meanvol` | end slices left 0; names with the extension inside (the `-stats` images and `-meanvol`'s `_mean_reg`) | c, e | none | corrected by default (`upstream_defects`, 2026-10-11); the replica names it for `-meanvol` alone too (2026-10-25, random testing `fsl-mcflirt:20261025:616`) | – |
| FSL-09 † | mcflirt, flirt (writing an output in another data type) | output types: int8 → uint8, truncation, no clamping | c, a | none | corrected by default (`upstream_defects`, 2026-10-11): int8 kept, rounded and clamped; `reproduce` truncates and wraps as x86-64 does; FLIRT's replica names it also for values out of the output type's range (a negative `-setbackground` into uint8), 2026-11-01; applyxfm4D (FLIRT part 3, 2026-11-01): the same correction, int8 kept; the clean-room original of FLIRT the same (2026-11-02) | – |
| FSL-10 † | mcflirt | units forced to mm and s: a TR in ms becomes s | c | ms-unit inputs | corrected by default (`upstream_defects`, 2026-10-11) | – |
| FSL-11 † | every FSL program that writes an image (mcflirt, flirt, applyxfm4D, bet2, bet, betsurf, fast, topup, applytopup, fslmaths, fslroi, standard_space_roi, prelude) | `FSLOUTPUTTYPE` unset: stops with an error at its first image (exit 1), after what it wrote before (mcflirt: the matrices and the `.par` file; flirt: its `-omat` matrix; betsurf: the inner skull's mesh); `standard_space_roi`'s script goes on after its steps stop there and exits 0 without an image | e | none | writes `.nii.gz` (the bytes `FSLOUTPUTTYPE=NIFTI_GZ` gives) and names FSL-11 on one line per command, saying what FSL's program does instead: every FSL tool's clean-room original and `larmorx-nc` replica since 2026-11-11, in one text (`larmorx_core::defects::fsl11_notice`; FLIRT's and mcflirt's wrote `.nii.gz` without a notice since 2026-11-02); `reproduce` prints FSL's message and stops where FSL does, checked against FSL 6.0.7.23's own runs for every tool (`tests/parity/test_fsl_output_types_clean_room.py`, `test_fsl_output_types_replica.py`) | – (decided 2026-10-23: larmorx's behaviour kept; extended to every FSL tool 2026-11-11) |
| FSL-12 † | mcflirt | impossible inputs abort after the whole estimation | a | none | refuses first | – |
| FSL-13 † | mcflirt | `.mat` directory quirks without `-mats` | e | none | corrected by default (`upstream_defects`, 2026-10-11) | – |
| FSL-14 † | mcflirt, flirt | one NaN voxel makes the volume's matrix NaN | c | rare | corrected by default (`upstream_defects`, 2026-10-11); FLIRT's replica names it whenever the pair's volumes hold NaN or infinite values (silent where they lie outside the cost's points), 2026-11-01; FLIRT's clean-room original: non-finite values left out of the costs by default (2026-11-02) | – |
| FSL-15 † | mcflirt `-init` | affects the final resampling only | c (c? until 2026-10-24) | none | reproduces | – (decided 2026-10-24, rule C: as documented, "apply to all vols"; kept and documented) |
| FSL-16 † | mcflirt | rotations orthogonal only to about 1e-8 | d | every run | reproduces | – (D11) |
| FSL-17 † | mcflirt | implementation differs from its paper | f | every run | follows the implementation | – (D11) |
| FSL-18 † | mcflirt Woods cost | squared bin counts | – (c? until 2026-10-24) | none | reproduces | – (decided 2026-10-24, rule C: not a defect; `n_b² σ_b / Σ_b` is Woods' `n_b σ_b / μ_b`) |
| FSL-20 † | mcflirt | `.mat` directory not creatable (a missing parent): message, exit 0, nothing more written | e | none | the replica: an error by default (rule B, 2026-10-24), mcflirt's exit 0 with reproduce; the clean-room original the same since 2026-10-30 (specs/mcflirt.md §10.6: by default every text output opened before anything is written, an uncreatable .mat directory an error naming FSL-20; reproduce mcflirt's message, exit 0, nothing more written) | – |
| FSL-21 † | mcflirt histogram costs, flirt (`-bins` below 8: 0 bins at the 8 mm scale) | `-bins` below 8: no bins in the first stage; arbitrary matrices, `corratio` writes before its arrays and aborts | a | none | the replica: refused by default (rule B, 2026-10-24); reproduce gives mcflirt's matrices and, for corratio, its abort; the clean-room original since 2026-10-30: refused by default before any work (CLI and Python API, whatever the series; -stages 0 runs), reproduce runs appendix B's costs with no bins (FSL-21 named) and ends with an error where corratio aborts (specs/mcflirt.md §12.1); the FLIRT replica (2026-11-01): refused in both modes (FLIRT: the heap corruption, then glibc's abort); FLIRT's clean-room original: refused in both modes where a histogram cost is evaluated at a scale with no bins, or for negative bins at any cost (2026-11-02) | – |
| FSL-22 † | the background value: mcflirt, flirt, applyxfm4D | the background value (the 10th percentile of the 2-voxel border) comes from a sort whose order is undefined when border voxels are NaN: the order, and so the pad value of mcflirt's and FLIRT's outputs, depends on the voxels' positions | a | none (fMRIPrep's inputs have no NaN) | NaNs sorted last by default (defined; D13, 2026-10-11); `reproduce` exact (SGI STL's sort), 2026-10-26: libstdc++'s order of the NaN values, move for move, from the SGI STL's introsort (HP/SGI permission notice) with libstdc++'s pivot step, not from libstdc++'s code; both name FSL-22 when NaN border voxels make the original's order undefined; FLIRT's replica uses the same switch since 2026-11-01 (its padding and pyramid levels: NaN last by default, libstdc++'s order with `reproduce`, named); applyxfm4D's replica the same since 2026-11-02 (its padding value, in the image's type); FLIRT's clean-room original: the same (NaNs sorted last by default, libstdc++'s order with `reproduce`), named (2026-11-02) | – |
| FSL-40 † | bet2 | names lose their first `.hdr` wherever it stands; a name with `.img` and no `.hdr` aborts | e | none | corrected by default (`upstream_defects`, 2026-10-24): a trailing extension removed | – |
| FSL-41 † | bet2 | no voxel strictly between the 2nd and 98th percentiles inside the initial sphere (a constant or binary image): the median read from an empty list, crash (FSL 6.0.7.17; **fixed in FSL 6.0.7.23**: the robust maximum) | a | none | refused by default, `reproduce` took the median as 0 (2026-10-25); since FSL 6.0.7.23 (2026-10-29) both modes take 6.0.7.23's robust maximum and name nothing; a constant image then meets FSL-43's crash, which the default refuses, naming FSL-43 | – |
| FSL-42 † | bet2 | NaN `-f`/`-g`, a negative, NaN or infinite `-r`, `-w` ≤ 0, a non-finite `-c` or search depth used as given | e | none | refused by default, naming the value (rule B, 2026-10-24); `reproduce` computes with it | – |
| FSL-43 † | bet2, betsurf | a mask's fill starts at the surface's centroid without a bounds check: outside the image FSL reaches each point by its linear index (other voxels of the volume, or memory beyond it, which it reads and writes, and may crash on); at a NaN centre it writes far from the volume and crashes | a | none | the fill starts at the nearest voxel inside (rule A, 2026-10-24); `reproduce` does FSL's fill point by point by the linear index, memory beyond the volume read as not part of the mask and never written, and names the number of those reads (2026-10-29; before: FSL's defined part one voxel outside only); at a NaN centre it skips the fill (the mask holds the drawn surface) and names FSL-43 (2026-10-25) | – |
| FSL-44 † | bet | arguments expanded unquoted: names with blanks split into words, an empty argument ends the options | e | none | corrected by default (`upstream_defects`, 2026-10-24) | – |
| FSL-45 † | bet `-Z` | the crop back runs `imglob` without `${FSLDIR}/bin`: off the PATH the outputs stay padded, on it other images are cropped too | c | none (fMRIPrep's image has no `dc`: its `bet -Z` stops earlier) | corrected by default (`upstream_defects`, 2026-10-24) | – |
| FSL-46 † | bet | the cleanup removes every `<output>_tmp*` file, also files the run did not create | c | none | corrected by default (`upstream_defects`, 2026-10-24) | – |
| FSL-47 † | betsurf `--t1only` | the scalp mask is filled from the outer skull surface's centre, in the padded grid | c | none | corrected by default (`upstream_defects`, 2026-10-24), named when the mask changes | – |
| FSL-48 † | betsurf | a T2 on another grid than the T1 is sampled at the T1's voxel coordinates | e | none | refused by default (rule B, 2026-10-24) | – |
| FSL-49 † | betsurf | when the T2's scalp lies beyond the T1's, the T1's estimate is validated and kept (`outskin = outskin`, flagged "very suspicious" in FSL's source) | c (c? until 2026-10-24) | none | kept as FSL's and documented (rule C, 2026-10-24) | – |
| FSL-50 † | betsurf | one profile with an empty search range ends the program, status 255, no message, no output | c | none | the profile dropped (rule A, 2026-10-24); random testing 2026-10-31 (cases 216 and 635): a profile FSL sets aside without stopping where the clean-room original's `reproduce` stops; when FSL stops and when it only sets the profile aside is a question for the spec writer; the clean-room original 2026-11-05 (relay 7 of the catch-up): on all 43 images of the trials of 2026-10-31 and 2026-11-04 where step 7's search range is empty, FSL 6.0.7.23 runs to the end and counts only the profile's scalp (case 617 of `2026-11-04-bet-options-6b`: the scalp 0.41 mm from FSL's when counted, 5.76 mm when dropped), so the original counts the scalp in both modes and no longer stops in `reproduce` (permanent case `original-betsurf-empty-range-scalp-only`) | – |
| FSL-51 † | betsurf | profile searches can read past the profile's samples (memory never set) and use it | a | none | the profile dropped; `reproduce` reads "nothing there" and warns | – |
| FSL-52 † | betsurf | mesh files read without checks: values never set, faces naming missing vertices, an empty mesh | a | none | refused by default, naming the problem; `reproduce` takes 0 for the values FSL never sets and leaves out the faces naming missing vertices, names FSL-52 and writes the outputs (D13's failure case, 2026-10-25); an empty mesh refused in both modes | – |
| FSL-53 † | betsurf | a matrix with fewer than the 12 numbers used: entries never set | e | none | refused by default (rule B, 2026-10-24); `reproduce` uses 0 and warns | – |
| FSL-54 † | betsurf `--t1only` | exits 0 when it fails (too few arguments, matrix not found) | e | none | corrected by default (`upstream_defects`, 2026-10-24) | – |
| FSL-55 † | betsurf | a NaN in the T1 inside the brain surface: the 98th percentile's selection is undefined | a | none | refused by default (rule B, 2026-10-24); `reproduce` runs libstdc++'s selection, stopped at the vector's ends | – |
| FSL-56 † | FSL's NIfTI writer | two or more extensions of different sizes: `vox_offset` counts the first one's size once per extension (observed: FSL writes the extensions in full and the data right after them; only the recorded `vox_offset` is wrong) | c | none (extensions are dropped unless `FSL_LOAD_NIFTI_EXTENSIONS`) | corrected by default (`upstream_defects`, 2026-10-24), in every FSL replica (the switch is the core's) | – |
| FSL-57 † | betsurf | the smoothness weight is set to 0 where a mask applies after the term was computed (no effect) | c (c? until 2026-10-24) | every betsurf run | kept as FSL's and documented (rule C, 2026-10-24) | – |
| FSL-58 † | betsurf | no voxel of the T1 inside the brain surface (a surface outside the image, a tiny image): the 98th percentile is read from an empty list, before its start; FSL crashes or uses memory it never wrote | a | none | refused by default, naming the entry; `reproduce` takes the percentile as 0 and goes on (D13's failure case; found by random testing, 2026-10-26) | – |
| FSL-59 † | mcflirt | FSL 6.0.7.23 only: `-sinc_final` and `-nn_final` resample with trilinear interpolation, whatever the option asks (the same behaviour as applytopup's first volume, FSL-132) | c | none (fMRIPrep uses the default) | corrected by default in both implementations (the method asked for, FSL 6.0.7.17's result); `reproduce` trilinear; named where the two series differ (the replica and the clean-room original, 2026-10-29) | – |
| FSL-60 † | FSL's NIfTI layer (NewNifti 5.0.0) | FSL 6.0.7.23 only: an image name holding `.img` before its extension (a directory, the file's stem) is opened with its last `.img` made `.hdr`: another file is read or written, or the program aborts | c | none | corrected by default (the name given); `reproduce` renames as FSL 6.0.7.23 does (a pair's header renamed, its data file not); named by the program: the replicas and the clean-room head-motion correction's command line (`larmorx mri hmc`; its Python API opens the name given) (2026-10-29) | – |
| FSL-61 † | bet2 | FSL 6.0.7.23 only: `--binaryMask` with a mask on another grid than the input: the brain mask is applied over the input's dimensions, reading and writing outside it | a | none | refused in both modes (rule B; FSL's result depends on memory), named (2026-10-29) | – |
| FSL-62 † | bet2 | FSL 6.0.7.23 only: `--ct` with `--binaryMask` converts the mask instead of the CT image and writes the mask, masked, as the brain image (observed by the clean-room implementer: the mask as read, its 0 and 1, masked, is written as the brain image) | c | none | corrected by default (the CT input masked; rule A); `reproduce` gives FSL's; named (2026-10-29) | – |
| FSL-63 † | bet (script) | with `-R`, and with `-B -s` (its robust run, `bet:388`; 2026-11-04), a leading `-e` among bet2's options (the mesh) is dropped, and backslashes in the later options are read as escapes (FSL 6.0.7.17 and 6.0.7.23) | a | none (fMRIPrep's calls do not combine `-R` and `-e`) | corrected by default (the options as given); `reproduce` passes them through bash's `echo` as FSL does; named where they differ (2026-10-29) | – |
| FSL-64 † | FSL 6.0.7.23 (Armadillo 14.2.1, OpenBLAS 0.3.33) | the last bits of its 4 × 4 inverses, solves and determinants, and so of mcflirt's and BET's results computed from them, depend on the CPU: OpenBLAS chooses its kernels at start-up, and those of AVX-512 CPUs fuse multiplications and additions that the others round separately (on this AMD Zen 4, 1 of mcflirt's 137 recorded runs changes: a relative rms of identical volumes, 8.07e-15 against 7.98e-15 mm) | d | the last bits of mcflirt's and BET's outputs depend on the machine (an AVX-512 server against an AVX2 laptop) | one order everywhere: the Haswell kernels' (as numpy's, NP-01); the harness runs FSL on that core (`OPENBLAS_CORETYPE=Haswell`, 2026-10-29) | – |
| FSL-65 † | mcflirt | an output text file that cannot be opened (its name a directory, its directory missing or not writable): `-plots`' `.par` ends the run at volume 0's line with "error: unable to open output file!" and **status 0**, after the `.mat` directory's `MAT_0000` and the `.rms` files (no other matrix, no corrected series); an `.rms` file is silently not written (status 0) | e | none (fMRIPrep's `-out` is in an existing work directory) | the clean-room original since 2026-10-30 (specs/mcflirt.md §10.6): an error by default (exit 1, the file and FSL-65 named, nothing written), mcflirt's behaviour with reproduce (an unopenable .par: its message after MAT_0000 and the .rms files, exit 0; an unopenable .rms: not written); the replica the same since 2026-10-30 (by default the .mat directory, the .par and the .rms files opened before anything is written, an existing file kept until written; reproduce in mcflirt's order) | – |
| FSL-66 † | mcflirt, flirt (a negative number of bins at a scale: FLIRT catches `std::bad_array_new_length` and exits 0, FSL-68) | a negative `-bins`: each stage has `-bins / scale` bins (truncated toward zero), prepared for **every** cost function; with −1 bins (`-bins` −8 to −15, or −4 to −7 with two stages or more) the process is killed by `SIGFPE` (an integer division by zero), with −2 or fewer (−16 and below) it aborts with `std::bad_array_new_length`; nothing written | a | none (fMRIPrep passes no `-bins`) | the clean-room original since 2026-10-30 (specs/mcflirt.md §12.1): refused by default before any work (exit 1, every cost, -stages 1 or more), with reproduce an error saying how mcflirt ends where it crashes (its own lines first: none for SIGFPE, the two std::bad_array_new_length lines), mcflirt's run elsewhere (-3 to -1 with normcorr, leastsquares); the replica the same since 2026-10-30 (its own line saying how mcflirt ends, after mcflirt's; FSL-21 named in reproduce too); FLIRT's clean-room original: refused in both modes where a histogram cost is evaluated at a scale with no bins, or for negative bins at any cost (2026-11-02) | – |
| FSL-67 † | flirt (BBR, `-wmseg`) | the boundary points' normals: the gradient of the smoothed segmentation (in the segmentation's voxel units) is divided by the voxel sizes of the current reference level (FLIRT's isotropic resampling of the reference), not the segmentation's, before normalising: on an anisotropic segmentation the normals are the voxel-gradient's directions, not the mm-gradient's | c? | small: fMRIPrep's T1w masks are 0.85 × 0.83 × 0.83 mm or similar | kept in both modes (rule D then C, measured 2026-11-01: computing the normals in millimetres moves fMRIPrep's three BBR results by 0.016, 0 and 0.025 mm on average over the brain, BBR's own sensitivity; on an anisotropic 0.85 × 0.83 × 2.5 mm segmentation with a known motion the corrected and FLIRT's normals end 0.060 and 0.063 mm from the truth on average, 0.092 and 0.092 mm at the 95th percentile: no gain; `validation/investigations/fsl-flirt/fsl67_measure.py`); FLIRT's clean-room original: kept (2026-11-02) | – |
| FSL-68 † | flirt | every error after the command line (an image or matrix file that cannot be read, a matrix of the wrong size, an unknown `-bbrtype`) ends with exit status 0: `main` catches every exception, prints its message and returns 0, nothing written | e | nipype sees the missing outputs only | an error by default (exit 1, FSL's message); `reproduce` exits 0 (rule B); named (2026-11-01); midtrans's equivalent is FSL-78; since FLIRT part 3 also the exceptions thrown inside a cost evaluation (a singular matrix: `inv(): matrix is singular`) and newimage's `Out of memory`; FLIRT's clean-room original: exit 1 by default, FSL's 0 with `reproduce`, named (2026-11-02) | – |
| FSL-69 † | flirt | a `setscale` the data are too coarse for (`min_sampling > 1.25·scale`, e.g. the default schedule's `setscale 2` on 3 mm data) only resets the input: the previous scale's image pair stays, now comparing its reference level with the clamped, unblurred input (the pair holds references to `main`'s volumes) | c? | every 3 mm BOLD reference registered with FLIRT's default schedule | kept (rule C: FLIRT's results, and the pipelines', depend on it), documented (2026-11-01) | – |
| FSL-70 † | flirt (schedule) | a matrix name FLIRT cannot interpret (`Uq`, an empty word from the trailing-blank quirk) leaves the list pointer uninitialised; `U[` names a 28th list (out of bounds) | a | none | refused in both modes after FSL's message (2026-11-01) | – |
| FSL-71 † | flirt (BBR) | `setoption bbrstep` below 1: the loop over the boundary points never ends (0) or reads before its arrays (negative) | a | none | refused in both modes when BBR's cost uses it (2026-11-01); FLIRT's clean-room original: refused in both modes (2026-11-02) | – |
| FSL-72 † | flirt (schedule) | `read` or `readparams` of a file with a word that is not a number: the program never finishes (it adds rows for ever) | a | none | refused in both modes (2026-11-01); FLIRT's clean-room original: refused in both modes (2026-11-02) | – |
| FSL-73 † | flirt | `-pedir` without a field map read (no `-fieldmap`; or `-applyxfm`, which never reads it): the empty field map is interpolated | a | none | refused in both modes (2026-11-01) | – |
| FSL-74 † | flirt | the usage text lists `-displayinit` (the option is `-printinit`) and leaves `woods` (accepted) out of `-cost` | f | none | the same text (FSL's messages kept) | – |
| FSL-75 † | the background value (the 10th percentile of the 2-voxel border), used by FLIRT's pyramid levels, its padding without `-setbackground` and the sinc fallback, and by mcflirt's padding and pyramid; computed (never used) by fslmaths' `-subsamp2` and `-subsamp2offc` | the percentile is taken from the first `2(x−2ex)(y−2ey)ez + 2(x−2ex)z·ey + 2yz·ex` border values (`e` = min(2, n−1)), too few when the volume is 3 voxels wide along x (and 2 or more along y or z) or along y (2 or more along z, x not 2 or 4): the other border values are written past the end of FSL's memory (heap corruption: FSL aborts later, segfaults, or finishes, depending on the heap's layout), and the percentile is of the values that fit; at 1 × 1 × 1 there is no value and an arbitrary one is read | a | none (fMRIPrep's levels are far larger); FLIRT's pyramid meets it on images of 5 or 6 voxels along x or y, or a 3-voxel level of a small field of view (a 25 × 30 × 27 image at 0.5 × 1.2 × 1 mm reaches 3 × 3 × 3) | rule A: the percentile of the whole border by default, the values that fit FSL's buffer with `reproduce` (FSL's result where it survives), named in both modes; a single voxel refused in both modes (rule B); traced with a hardware watchpoint (2026-11-01). applyxfm4D's (a volume 3 voxels wide) and mcflirt's replicas the same since 2026-11-01 (part 3: mcflirt's pads with the whole border by default, FSL's values with `reproduce`, named; FSL aborts with a double free on such a series); FLIRT's clean-room original: the same (the whole border by default, FSL's buffer with `reproduce`, a single voxel refused in both modes, also a 1 x 1 x 1 level of the pyramid), named (2026-11-02); fslmaths' replica: `-subsamp2` and `-subsamp2offc` of an image 3 voxels wide name FSL-75 in both modes (fslmaths may abort there with glibc's double free or corruption; the value is never used, so the output is the same), a 1 × 1 × 1 image refused by `reproduce` (2026-11-03, random testing's permanent case `subsamp2-three-wide`); fslmaths' clean-room original the same, named in both modes (2026-11-03: random testing's 7 cases where FSL's heap corruption ended it before it wrote; its record compares the outputs where FSL ends by a signal, `difftest/fsl75-subsamp2offc-heap`) | – |
| FSL-76 † | makerot | the axis is divided by the square root of its length (`ax / sqrt(norm2(ax))`, `norm2` being the length): for an axis that is not of unit length the rotation is by the angle times the square root of the length (30 degrees about 0,0,4 give 60; the help calls the axis "unnormalised") | a | none (fMRIPrep does not run makerot) | rule A: divided by its length by default, FSL's with `reproduce`, named where the matrix changes (2026-11-01) | – |
| FSL-77 † | makerot | `axis.value()[0..2]` and `centre.value()[0..2]` are read whatever the vectors' sizes: fewer than three values read past the vector (its buffer: the default's zeros, or the values an earlier occurrence of the option left: `-a 1,2,3 -a 7` is 7,2,3), more are ignored | a | none | rule B: refused by default (a message naming FSL-77); FSL's reading with `reproduce`, named (2026-11-01) | – |
| FSL-78 † | midtrans | every error (a singular `AAᵀ` in the Procrustes average, a singular input matrix, the determinant of a non-square matrix, an image that cannot be read) prints its message and exits with status 0, nothing written | e | none (fMRIPrep does not run midtrans) | rule B: exit status 1 by default with FSL's message, 0 with `reproduce`, named in both (2026-11-01) | – |
| FSL-79 † | applyxfm4D (spline interpolation of integer images) | spline interpolation of a char, short or int image: each deconvolution pass's coefficients are stored in the image's integer type (rounded half up, toward zero below −0.5) and the interpolated value is truncated to that type before the output's float: the coefficients of a coarser, shifted spline and integer values before the output's own conversion | c | none (fMRIPrep resamples with its own resampler) | rule A: the float image's coefficients and values by default, FSL's with `reproduce`; named where the written output changes (2026-11-01) | – |
| FSL-80 † | applyxfm4D `-3D` | a sinc kernel other than the default (blackman, full width 7) is asked for (e.g. a rectangular window of width 9), and the default kernel is used instead: the program's cache of kernels takes any two different kernels for the same one | c | none | rule A: the rectangular width-9 kernel the program asks for by default, blackman 7 with `reproduce`; named where the written output changes (2026-11-01) | – |
| FSL-81 † | aff2rigid (FSL 6.0.7.23's Python script) | `from numpy import *` then `mat(zeros((4,1)))`: NumPy 2 (FSL's 2.4.6) removed `mat`, so the script stops with `NameError` before writing its matrix | a | none | rule A: the matrix computed by default (identical to FSL's script with `mat` restored on 22 matrices, `validation/probes/fsl-flirt-programs/aff2rigid_mat.py`), FSL's traceback and exit status 1 with `reproduce`, named in both (2026-11-01) | – |
| FSL-90 † | flirt (`-anglerep quaternion`) | the search's starting points hold Euler angles, but FLIRT composes each with the quaternion representation: the three angles are read as a quaternion's vector part, so a starting point whose angles' squares sum above 1 loses its rotation (FLIRT prints `Parameters do not form a valid axis - greater than unity`) and the others start from another rotation than the search found | c | none (fMRIPrep's FLIRT calls use Euler angles) | rule A: composed as Euler angles by default, FLIRT's composition with `reproduce`, named in both modes (measured on `real/anglerep-quaternion`: four of its five starting points lose their rotation in FLIRT; FLIRT's matrix lies 0.37 mm from the same registration with Euler angles, the corrected one 0.23 mm); FLIRT's replica 2026-11-02; the clean-room original in its part 2 (`specs/flirt.md` §11) | – |
| FSL-91 † | flirt (`-refweight`, `-inweight`) | a weight with no voxel of at least 0.01 (an empty weighting mask: an image of zeros, a mask that misses the image) is accepted: the weighted images are filtered to zeros and every weight is 0, so every cost is constant (BBR's NaN, with a warning at every evaluation), and FLIRT writes, with exit status 0, the matrix its search happens to end at (a rotation of 95 to 143 degrees on the suite's images), deterministically | c | none (fMRIPrep passes no weights to FLIRT) | rule B: a registration with such a weight refused by default (exit status 1, nothing written), FLIRT's run with `reproduce`, named in both modes; FLIRT's replica 2026-11-02; the clean-room original in its part 2 | – |
| FSL-92 † | flirt | an input or reference of one voxel (1 × 1 × 1) is registered: one value cannot measure an alignment, and FLIRT writes the matrix its search happens to end at (a rotation of 95 to 143 degrees), deterministically | c | none | rule B: refused by default (exit status 1, nothing written), FLIRT's run with `reproduce`, named in both modes; FLIRT's replica 2026-11-02; the clean-room original in its part 2 | – |
| FSL-93 † | flirt | a voxel size of 0 in the input's or reference's header (which reading the image counts as 1) makes the base scale 0: every voxel size divided by it is infinite, the initial matrix NaN, the pyramid's grid sizes an undefined conversion of infinity, and FLIRT never finishes (still running after 60 minutes, its memory constant); `-basescale 0` the same | a | none (fMRIPrep passes `-basescale 1`) | rule A: a header size of 0 counted as 1 for the base scale too by default, named; refused with `reproduce` (FLIRT never finishes); `-basescale 0` refused in both modes; FLIRT's replica 2026-11-02; the clean-room original in its part 2 | – |
| FSL-96 † | fast (`-p`) | the probability maps `-p` writes are never computed outside the brain mask (the voxels of value 0 or below), nor anywhere with `--nopve` when FAST runs no initialisation iteration (`-W 0 -O 0`) or starts from priors (`-a`): FAST saves whatever its memory held there (zeros in fMRIPrep's calls on the record's three oracle runs; in two multi-channel cases, values that change from run to run) | a | none in practice (fMRIPrep passes `-p` but keeps only the partial-volume maps and their segmentation) | memory never written (D13, 2026-10-11): 0 in both modes, named in both; FAST's replica 2026-11-02, its clean-room original 2026-11-03 | – |
| FSL-97 † | fast (`-S n -N` with `-b` or `-B`) | with several channels and `-N`, the bias field `-b` saves and `-B` divides by is never computed: FAST saves whatever its memory held (infinite fields, and images of zeros inside the brain, were seen) | a | none (fMRIPrep segments one channel) | memory never written: no bias field in both modes (the field 1, each channel's own image), named in both; FAST's replica 2026-11-02, its clean-room original 2026-11-03 | – |
| FSL-98 † | fast (`-S n`) | with several channels, sorting the classes by channel 1's means gives each sorted class the covariance, posteriors and other channels' means of another class (the inverse of the sorting permutation): right only when the permutation is its own inverse (no change, a swap, `-t 2`'s reversal), wrong when the classes move in a cycle (seen on MNI152NLin2009cAsym's T1w and T2w named in that order, the T2w being channel 1, and with `-s` intensities in a cyclic order) | c | none (fMRIPrep segments one channel) | rule A: each class keeps its own statistics by default, named when the permutation is not its own inverse; FAST's with `reproduce`; FAST's replica 2026-11-02 (`multi/s2-outputs`: 2,345,041 values change; `multi/s2-manualseg-cycle`: 1,127,023); its clean-room original 2026-11-03 (2,345,055 and 1,127,078) | – |
| FSL-99 † | fast | numeric options without meaning are used as given: a smoothness (`-H`, `-f`, `-R`) that is not a finite number (a NaN `-H` passes the check for a negative one and estimates the smoothness against a table of zeros, or with several channels against memory never written), a bias field smoothing extent (`-l`) of 0 or less or not finite (every voxel ends in class 1), fewer than one class (`-n`; FAST aborts, or with `--nopve` and `-n 0` writes an empty segmentation) | e | none (fMRIPrep passes `-I 0` and FAST's defaults) | rule B: refused by default (`larmorx-nc: error: fast: ...`, exit status 1), FAST's arithmetic (and its aborts) with `reproduce`, named; FAST's replica 2026-11-02, its clean-room original 2026-11-03 (`larmorx: error: fast: ...`; with several channels and a NaN `-H`, `reproduce` takes 0 for the smoothness FAST estimates from memory it never wrote, named) | – |
| FSL-100 † | fast | with `FSLDIR` unset FAST aborts (`std::logic_error`) before it segments, even when no priors are asked for (`-A` avoids it) | a | none (fMRIPrep sets `FSLDIR`) | segments without `FSLDIR` by default (with `-a` and no `-A`: an error asking for the priors' names), FAST's abort with `reproduce`, named; FAST's replica 2026-11-02, its clean-room original 2026-11-03 | – |
| FSL-101 † | fast (`-a`) | when FLIRT cannot register the priors (a matrix it cannot read, a prior it cannot resample, an output type it cannot write), FAST prints that the priors are not used, then initialises from priors it never allocated: it crashes; with several channels whose first voxel is in the mask it aborts (`Out of Bounds (time index)`); on an empty mask it runs on | a | none (fMRIPrep does not pass `-a`) | segments without the priors by default, named; `reproduce` gives FAST's messages and its abort, or its run on an empty mask, and refuses where FAST crashes; FAST's replica 2026-11-02 (random testing's trial: three permanent cases); its clean-room original 2026-11-03 (its trial: `-v`'s line before the crash, a permanent case) | – |
| FSL-102 † | fast (`-a`) | the priors are registered by running FLIRT through the shell with the names unquoted: a name with a blank is split into words and the shell's special characters in names are interpreted; with `FSLDIR` unset and `-A` the command starts with the text `(null)`, a syntax error of the shell's | e | none | each name passed whole and FLIRT's replica run in the same process by default (no shell, no `FSLDIR`), named when a name holds a blank or a special character or `FSLDIR` is unset; `reproduce` splits the names at blanks and prints the shell's syntax error, and refuses the special characters (their expansion is not reproduced); FAST's replica 2026-11-02, its clean-room original 2026-11-03 (FLIRT's clean-room original in the same process) | – |
| FSL-103 † | fast | the brain mask (every voxel above 0) leaves out the voxels equal to the image's maximum when the maximum is 2^24 or more (the upper bound, the maximum + 1, rounds to the maximum in single precision) | c | none (fMRIPrep's T1w is far below 2^24) | rule A: every finite voxel above 0 by default, named when it changes the mask; FAST's mask with `reproduce`; FAST's replica 2026-11-02 (`opt/big`: 14,975 values change); its clean-room original 2026-11-03 (10,439) | – |
| FSL-104 † | fast (`-S n`) | channels of different sizes: FAST reads and writes the smaller images past their ends (over channel 1's grid); when channel 1 fits inside every other channel it reads their corners and aborts at the percentiles (`mask and vol have different sizes`) unless `-s` gives every mean | a | none | refused by default; `reproduce` gives FAST's abort where its reads stay inside the images and refuses otherwise (FAST corrupts its heap); FAST's replica 2026-11-02, its clean-room original 2026-11-03 | – |
| FSL-111 | applyxfm4D (8-bit unsigned images) | an image stored as uint8 is read as signed bytes: its values 128 to 255 are taken as v − 256 (255 as −1), so the interpolation between values on both sides of 127/128, the background value (the border's 10th percentile) and the spline's coefficients are those of the negative values (a profile 100, 140 interpolated 0.4 of the way gives 13, not 116); nearest neighbour writes the stored bytes back (the output's conversion wraps them to bytes) but for the padding voxels; `flirt -applyxfm` reads the same image as stored | c | none (fMRIPrep resamples with its own resampler) | rule A: read as stored by default in both implementations, FSL's reading with `reproduce`, named where a written value changes (the clean-room original 2026-11-02; the replica 2026-11-03, `programs/applyxfm4D-uint8`, `programs/applyxfm4D-uint8-3d-spline`: its default compares both readings and names FSL-111 where the bytes written differ, its `reproduce` reads as FSL without a notice) | – |
| FSL-116 † | topup (`--nthr`, `FSL_NUM_THREADS`) | above one thread the result changes with the thread count: on fMRIPrep's call on ds005040 at `--nthr=4` the field moves by up to 26 Hz (3.2 Hz inside sdcflows' brain mask) and the corrected images by up to 6,255 (of about 10^5), on ds001600 by up to 5.8 Hz (0.05 Hz inside the mask); `FSL_NUM_THREADS=4` with `--nthr=1` moves the coefficients by up to 3.8e-6 Hz; OpenBLAS's own threads changed nothing on two cases | b | none in its calls (no `--nthr`; fMRIPrep's own outputs are FSL's one-thread result on both oracle runs) | the one-thread result at any thread count, never reproduced (class b); topup's replica 2026-11-03 (`thr/` cases; the site's page shows FSL's band on fMRIPrep's two calls) | – |
| FSL-117 † | topup (`--regmod=membrane_energy`, Levenberg-Marquardt) | the Hessian of the membrane energy is taken in other units than its cost and gradient (each first derivative divided by the voxel size in mm, where the cost counts in voxels): the steps do not follow the cost they minimise | c | none (sdcflows' configuration uses the bending energy) | rule D measured, then A: the Hessian in the cost's units by default (the final cost 0.00 to 1.66 % lower, never higher), named on every such run with a non-zero λ; FSL's with `reproduce`; topup's replica 2026-11-03 (`opt/membrane-lm`: 22,006 values change) | – |
| FSL-118 † | topup (`--regrid=1`) | with subsampling factors whose largest does not divide the others (3 and 2) topup stops at the first level that uses a smaller one ("invalid subsampling factor") | c | none (sdcflows' factors are 2 and 1) | rule A: the grid grows by the factors' least common multiple (the same grid wherever FSL runs), named; FSL's error with `reproduce`; topup's replica 2026-11-03 (`err/subsamp-mixed`) | – |
| FSL-119 † | topup (`--fout`, `--featout`) | the field maps carry the input's intent parameters shifted by one place: (0, p1, p2) instead of (p1, p2, p3) | c | none (fMRIPrep's merged pair has none) | rule A: (p1, p2, p3) by default, named when they differ; FSL's with `reproduce`; topup's replica 2026-11-03 (`opt/intent`) | – |
| FSL-120 † | topup (`--acqp`) | an `--acqp` file whose rows do not match the images is reported as a mismatch with the empty `--datain` value ("Mismatch between <imain> and ") | f | none (fMRIPrep passes `--datain`) | the message names the `--acqp` file by default; FSL's with `reproduce`; topup's replica 2026-11-03 (`err/acqp-rows`) | – |
| FSL-121 † | topup (`--config`) | with `FSLDIR` unset and a configuration name not found in the working directory, topup ends with the C++ library's "basic_string: construction from null is not valid" (exit status 1) | a | none (fMRIPrep passes a path) | rule B: an error naming the configuration and `FSLDIR` by default; FSL's message with `reproduce`; topup's replica 2026-11-03 (`cfg/fsldir-unset`) | – |
| FSL-122 † | topup (`--config`) | a configuration line whose text after its first word exceeds 1023 characters ends the reading: the rest of the file is ignored, silently | e | none | rule A: lines of any length by default, named when a setting followed; FSL's reading with `reproduce`; topup's replica 2026-11-03 (`cfg/long-line`: 25,178 values change) | – |
| FSL-123 † | topup (`--miter`) | a negative number of iterations is accepted and runs no iteration at that level, silently | e | none | rule B: refused by default, named; FSL's with `reproduce`; topup's replica 2026-11-03 (`err/miter-negative`) | – |
| FSL-124 † | topup (`--warpres`) | a negative knot spacing whose ratio to the voxel size rounds below 0 gives a spacing of about 4.29 × 10^9 voxels: topup exhausts the memory (killed in a 24 GiB box) | a | none | refused in both modes (the default any negative `--warpres`, `reproduce` where FSL's spacing wraps), named; topup's replica 2026-11-03 (`opt/warpres-negative`: FSL not run, an expected divergence) | – |
| FSL-125 † | topup (`--fwhm`) | a negative smoothing width is accepted and acts as no smoothing (a kernel of a width that is not positive is the identity), silently (results differ from the positive width's) | e | none | rule B: refused by default, named; FSL's with `reproduce`; topup's replica 2026-11-03 (`opt/fwhm-negative`) | – |
| FSL-126 † | topup (`--lambda`) | a negative regularisation weight is accepted: the cost goes below 0 (−993,254 on the half-resolution pair) and the field to large values | e | none | rule B: refused by default, named; FSL's with `reproduce`; topup's replica 2026-11-03 (`opt/lambda-negative`) | – |
| FSL-127 † | FSL's warp library (resampling in threads) | an error inside a worker thread ends the program with an abort instead of the error the one-thread run reports | a | none (topup and applytopup never reach it) | the error at any thread count (`larmorx-nc-core`, 2026-11-03); unreachable from topup and applytopup | – |
| FSL-128 † | FSL's spline interpolator (values with derivatives, one derivative, the gradient) | an argument of the wrong length is not refused (the error is built but never raised): arrays read and written past their ends | a | none (unreachable from topup and applytopup) | refused (`larmorx-nc-core`, 2026-11-03) | – |
| FSL-129 † | FSL's warp library (resampling a list of slices) | the list of slices is checked only when it is empty: a slice beyond the output is written through its extrapolation | a | none (unreachable) | refused (`larmorx-nc-core`, 2026-11-03) | – |
| FSL-130 † | FSL's sparse matrices (subtraction) | subtracting one sparse matrix from another returns the second, negated | c | none (topup and applytopup never subtract) | kept as FSL computes it in `larmorx-nc-core` (its member subtraction; `-=` subtracts), to decide by rules A-D when a replica reaches it (2026-11-03) | – |
| FSL-131 † | FSL's sparse matrices (reading a file) | the rows' order is checked against the entry about to be written rather than the previous one, and a column index of 0 writes before the array | a | none (topup does not read sparse matrices from files) | refused ("File internally inconsistent"; `larmorx-nc-core`, 2026-11-03) | – |
| FSL-132 † | applytopup (`--interp=spline`, the default) | the first volume of the first image is resampled with trilinear interpolation whatever `--interp` asks (every other volume with spline); the same behaviour as mcflirt's FSL-59 (a volume of a series read before its interpolation is set keeps the earlier one) | c | none (fMRIPrep corrects with its own resampler, not applytopup) | rule A: every volume with the method asked for by default, named; FSL's with `reproduce`; topup's replica 2026-11-03 (`at/lsr-y`: 5,136 values change; `at/jac-y`: 20,480) | – |
| FSL-133 † | applytopup (`--method=lsr`, `vb2D`, `vb3D`, `vb4D`) | a negative index along a phase-encoding line wraps by 2^32 modulo the line's length instead of around the line: wrong for lengths that do not divide 2^32 (30, 96, 100, …) | c | none | rule A: wrapped around the line by default, named where a value read changes; FSL's with `reproduce`; topup's replica 2026-11-03 (`at/lsr-crop`, lines of 30: up to 1,466 of about 20,000); the clean-room original 2026-11-04 (`at/lsr-long`, `at/vb2d-long`, `at/vb3d-long`, `at/vb4d-long` within the thresholds in `reproduce`) | – |
| FSL-134 † | applytopup (a field image as `--topup`; a field on another grid) | with a field image (topup's `--fout`, fugue's), `--method=jac` scales the displacement along y by the x voxel size; a field on another grid is not refused (`jac` lays a field of the images' voxel count in another shape as stored, its Jacobian taken at the field's own indices and 0 beyond the field's grid, or copies it into the image's grid; `lsr` reads its lines past their end) | c, a | none | rule A: the y voxel size by default; rule B: another grid refused by default, in both modes where FSL reads past the lines; FSL's with `reproduce`; topup's replica 2026-11-03 (`at/jac-field-aniso`, `at/jac-other-grid`, `at/jac-other-shape`, `at/lsr-other-grid`, `at/vb-other-grid`); the clean-room original's `reproduce` lays a field of the images' voxel count in another shape as FSL does since 2026-11-04 (`at/jac-other-shape` within the thresholds) | – |
| FSL-135 † | applytopup (`--method`) | an unknown method writes nothing and exits with status 0, silently; `lsr` and the `vb` methods without movements (a field image, or no `_movpar.txt`) abort ("Index i out of bound") | e, a | none | rule B: refusals with the reason by default, named; FSL's with `reproduce`; topup's replica 2026-11-03 (`at/method-unknown`, `at/lsr-no-movements`, `at/vb-no-movements`) | – |
| FSL-141 † | applytopup (`--method=vb2D`, `vb3D`, `vb4D`, undocumented) | the counts of values in the noise prior's shapes are computed in 32-bit signed integers: beyond 2^31 values (very large `vb4D` inputs) they wrap (undefined behaviour) to wrong, even negative, counts | a | none | 64-bit counts by default, named when they differ; the wrapped values with `reproduce`; topup's replica 2026-11-03 (no case: it needs more than 2^31 values) | – |
| FSL-142 † | applytopup (`vb3D`, `vb4D`) | the noise prior counts two data points per line whatever the collection holds (`vb2D` counts every image's): with three or more images along one phase-encoding axis it has too few | c | none | rule A: every image's points by default, named; FSL's with `reproduce`; topup's replica 2026-11-03 (`at/vb3d-three`) | – |
| FSL-143 † | applytopup (`vb3D`, `vb4D`) | the smoothness prior couples neighbouring slices with half the weight of the second-difference operator it is built from (the in-slice coupling has its full weight): the assembled precision is not positive definite (an 8 × 6 × 5 grid: smallest eigenvalue −2.7, +0.40 corrected) and the iterations diverge (`at/vb3d-y`: −3.85 × 10^10 to 3.53 × 10^10 for an input of 0 to 1.09 × 10^5) | c | none | rule A, measured: the full weight by default (−1.68 × 10^4 to 1.18 × 10^5, mean 2.13 × 10^4, as `vb2D`'s), named on every such run; FSL's with `reproduce`; topup's replica 2026-11-03 (every `at/vb3d-*` and `at/vb4d-*` case: 18,852 values change on `at/vb3d-y`) | – |
| FSL-144 | applytopup (`--method=jac`, a phase encoding along z) | a phase-encoding vector with a z component (which topup refuses: it estimates no field along z) has that component left out of the displacement: an image encoded along z is written uncorrected, silently | c | none (fMRIPrep corrects with its own resampler) | rule B: refused by default in both implementations, named; FSL's output with `reproduce` (2026-11-03, `at/jac-z` of both records: the clean-room original, then the replica) | – |
| FSL-145 | topup (`--splineorder=2`) | an axis shorter than two knot spacings gets two quadratic B-spline coefficients, and one when it is shorter than one spacing (at a spacing of 2 only an axis of one voxel is short: axes of 2 and 3 voxels get the general count; every other axis ceil((2n + k − 4) / 2k) + 2): the field's support ends inside the axis and it is forced towards 0 at its far end; a level that refits a field of one coefficient stops topup (`Error occurred when preparing to run topup`, `Mat::operator(): index out of bounds`) | c | none (fMRIPrep's configuration uses cubic splines) | rule A: the general count by default in both implementations, named; FSL's count with `reproduce` (the clean-room original 2026-11-03, found by random testing: `difftest/fsl145-short-axis`; the replica the same day: `opt/fsl145-short-axis`, `opt/fsl145-one-coefficient` with FSL's error); applytopup reads a coefficient file of either count by default, FSL's only with `reproduce` (FSL aborts on the other: `Unable to read file`); the clean-room original's `reproduce` FSL's counts and FSL's errors since 2026-11-04, also at the outputs' refit (`Error occured while writing output from topup`; `opt/fsl145-one-coefficient` rejected by both alike) | – |
| FSL-146 | topup (volumes encoded along different axes: AP, PA, LR, RL) | the cost's gradient leaves out of each axis' Jacobian term the volumes not encoded along that axis, so it is not the cost's gradient: the minimisers step in a wrong direction (a first Levenberg-Marquardt step can raise the cost) and stop where the false gradient vanishes | c | rare (sdcflows' PEPOLAR estimation from field maps along two axes; none in the oracle runs) | rule A, measured: the cost's own gradient by default in the clean-room original, named (its final cost as low as FSL's or lower in 86 to 89 % of random testing's differing four-volume cases); FSL's with `reproduce` (2026-11-03, found by random testing: `difftest/fsl146-mixed-axes`); the replica the same since 2026-11-03 (`opt/fsl146-four-axes`); the volumes left out are those whose encoding along the axis is 0, whatever their read-out time (the clean-room original's trigger corrected 2026-11-04) | – |
| FSL-151 † | fslmaths (integer types: `-dt char`, `short`, `int`, `-odt`, `-rem`) | a value converted to an integer type outside its range, or NaN, wraps around or becomes the most negative integer (`-odt short` writes 40000 as −25536, `-odt char` 256 as 0 and −1 as 255) | c | none (fMRIPrep's calls compute and write float) | rule A: clamped to the type's range, NaN as 0, named; x86-64's values with `reproduce`; fslmaths' replica 2026-11-03 (`dt/odt-char`, `dt/odt-int`, `dt/odt-nan`, `dt/int-overflow`, `dt/int-exp`) | – |
| FSL-152 † | fslmaths (`-thr`, `-uthr` and their percentage forms, `-bin`, `-binv`, `-mas`) | the other side of the range is bounded by the image's maximum plus 1 (minimum minus 1), which wraps around under `-dt char` and `int` and rounds back to the maximum from 2^24 (and stays infinite): the largest (or smallest) voxels are zeroed | c | none (masks of 0 and 1, float) | rule A: that side bounds nothing, named; FSL's with `reproduce`; fslmaths' replica 2026-11-03 (`d13/bin-large`, `d13/bin-char`, `d13/thr-inf`, `d13/uthr-char`) | – |
| FSL-153 † | fslmaths (thresholds, `-bin`, `-mas`, `-range`, the robust range, `-Tmax`, `-Tmin`, `-Tmaxn` and their X, Y, Z forms, `-tfce`, `-roc`) | a NaN first voxel makes the image's minimum and maximum NaN (every voxel thresholded away, a NaN display range, no TFCE threshold, no ROC threshold); NaN voxels count in the robust range's lowest bin; along a dimension a NaN first value makes the maximum and minimum NaN and the maximum's index 0 | c | none (fMRIPrep's images hold no NaN) | rule A: NaN values left out, named where the output changes; FSL's with `reproduce`; fslmaths' replica 2026-11-03 (`d13/nan-*`, `d13/Tmax-nan`, `d13/Tmin-nan`, `d13/Tmaxn-nan`, `d13/tfce-nan`, `d13/roc-nan`) | – |
| FSL-154 † | fslmaths (`-dt char`, `-dt input` on uint8 images) | the values 128 to 255 are computed as negative (signed bytes): thresholds, comparisons, divisions and conversions to other types treat them as negative | c | none | rule A: unsigned bytes for a uint8 image, named for every image the unsigned type reads; FSL's signed bytes with `reproduce`; fslmaths' replica 2026-11-03 (`dt/char`, `dt/input-char`, `d13/char-uint8-thr`, `d13/input-uint8-div`); fslmaths' clean-room original the same, named for every uint8 image computed unsigned (random testing, findings 29) | – |
| FSL-155 † | fslmaths (`-dt input`) | an image stored as int8, uint16, uint32, int64, uint64 or float128: nothing computed, no output written, exit status 0, silently | c | none | rule A: computed in the closest type (as `-odt input` names it), named; FSL's with `reproduce`; fslmaths' replica 2026-11-03 (`dt/input-uint16`, `dt/input-int8`) | – |
| FSL-156 † | fslmaths (`-rem`, `-div` under an integer `-dt`, `-grid`) | an integer division by zero (`-rem` by a number or a voxel whose integer part is 0, `-div` by such a number under `-dt char`, `short` or `int`, `-grid` with a spacing of 0, the most negative int divided by −1): a floating-point exception, no output | a | none | refused in both modes (rule B); fslmaths' replica 2026-11-03 (`d13/rem-zero`, `d13/rem-half`, `d13/rem-image-half`, `d13/div-int-half`, `d13/grid-zero`) | – |
| FSL-157 † | fslmaths (`-odt input` on int8 and uint16 images) | the result is truncated toward zero instead of rounded as the other integer outputs are, and an int8 output is written as uint8 (a negative value becomes another) | c | none | rule A: rounded, int8 written as int8, named; FSL's with `reproduce`; uint16 written as int32 as FSL does (rule C); fslmaths' replica 2026-11-03 (`d13/odt-input-int8`, `d13/odt-input-uint16-round`, `dt/odt-input-uint16`); fslmaths' clean-room original the same, named for every int8 image written with `-odt input` (random testing, findings 29) | – |
| FSL-158 † | fslmaths | an operation with more arguments than remain before the output name reads past the end of the command line: a crash, the environment's strings read as arguments, or an abort | a | none | refused in both modes; the abort FSL defines (a null argument) reproduced; fslmaths' replica 2026-11-03 (`cli/dt-no-input`, `d13/grid-null`) | – |
| FSL-159 † | fslmaths (`-div`, `-rem`, `-max`, `-min` with an image) | an image of another size than the input is not refused: `-div` and `-rem` read the image's own corner of the same voxel indices, `-max` and `-min` read misplaced values, or past the image's end when it is smaller | c, a | none (combine_masks' two masks share a grid) | rule B: refused as the other operations refuse it, named; FSL's with `reproduce` where it reads inside the image, refused beyond; fslmaths' replica 2026-11-03 (`d13/div-other`, `d13/rem-other`, `d13/max-other`, `d13/min-small`) | – |
| FSL-160 † | fslmaths (`-s 0`, `-kernel gauss 0`, `-fmean`, `-fmeanu`) | a Gaussian kernel of zero width divides 0 by 0 at its centre: the convolutions make every voxel NaN instead of leaving the image as it is | c | none (goodvoxels' `-s 5`) | rule A: the unit impulse in the convolutions, named; FSL's with `reproduce`; fslmaths' replica 2026-11-03 (`d13/s-zero`, `d13/gauss-zero`) | – |
| FSL-161 † | fslmaths (`-kernel`, `-s`, `-dog_edge`) | a kernel without voxels (a size of 0 or below, a negative sigma or radius, an unknown kernel type) is used anyway: the morphological filters leave the image, `-fmean` and `-fmeanu` make it NaN or 0, `-s` 0, with `ERROR:: Empty mask image` | c | none | rule B: an error, named; FSL's filtering with `reproduce`; fslmaths' replica 2026-11-03 (`d13/kernel-*`, `d13/gauss-negative`, `d13/s-negative`, `d13/dog-negative`) | – |
| FSL-162 † | fslmaths (`-fmedian`, `-dilD`, `-rank`, `-ranknorm`) | a NaN under the kernel (or in a voxel's series) stops the program (an uncaught exception: `sort(): detected NaN`), no output | a | none measured (goodvoxels' `-dilD` on ds005040: no NaN) | rule A: NaN values left out of the median, mode and ranks, named; FSL's exception with `reproduce`; fslmaths' replica 2026-11-03 (`d13/fmedian-nan`, `d13/dilD-nan`, `d13/rank-nan`, `d13/ranknorm-nan`) | – |
| FSL-163 † | fslmaths (`-subsamp2`, `-subsamp2offc` of a 4D image) | an uncaught exception (3D only method called by higher-dimensional volume), or for `-subsamp2offc` of even sizes the first volume only | a | none | rule A: every volume subsampled, named; FSL's with `reproduce`; fslmaths' replica 2026-11-03 (`d13/subsamp2-4d`, `d13/subsamp2offc-4d-odd`, `d13/subsamp2offc-4d-even`) | – |
| FSL-164 † | fslmaths (`-dog_edge` of a 4D image) | the first volume alone is filtered; the other volumes' zero crossings come from their unfiltered values | c | none | rule A: every volume filtered, named where it changes a voxel; FSL's with `reproduce`; fslmaths' replica 2026-11-03 (`d13/dog-4d`) | – |
| FSL-165 † | fslmaths (`-fillh`, `-fillh26`) | an image with a size of 1 along an axis (a single slice) crashes (an integer division by zero in the edge test) | a | none | rule A: filled in its plane, named; refused with `reproduce`; fslmaths' replica 2026-11-03 (`d13/fillh-2d`); fslmaths' clean-room original the same, an axis of size 1 no edge for every such image (random testing, findings 27) | – |
| FSL-166 † | fslmaths (`-tensor_decomp`) | a voxel whose tensor holds NaN or infinity stops the program (an uncaught index exception), no output | a | none | rule A: that voxel 0 in every output, named; FSL's exception with `reproduce`; fslmaths' replica 2026-11-03 (`d13/tensor-nan`) | – |
| FSL-167 † | fslmaths (`-Tstd`, `-Xstd`, `-Ystd`, `-Zstd`, `-ranknorm`) | the variance is taken without the clamp at 0 and the guard for one value that the masked variance has: a nearly constant series gives NaN, a dimension of size 1 (`-Tstd` of a 3D image) NaN instead of 0 | c | goodvoxels' `-Tstd` (the same values on ds005040) | rule A: the masked form, named where it differs; FSL's with `reproduce`; fslmaths' replica 2026-11-03 (`d13/Tstd-3d`, `d13/Tstd-negative`, `d13/ranknorm-negative`, `d13/ranknorm-3d`) | – |
| FSL-168 † | fslmaths (`-Tmedian`, `-Tperc` and their X, Y, Z forms) | values holding NaN are sorted with a comparison NaN breaks: the value taken is arbitrary (deterministic for one build), and the sort can read and write outside the values | c | none | rule A: NaN values left out, named; FSL's sequence with `reproduce`, refused where it leaves the values; fslmaths' replica 2026-11-03 (`d13/Tmedian-nan`, `d13/Tperc-nan`) | – |
| FSL-169 † | fslmaths (`-pval`, `-pval0`, `-cpval`) | a NaN statistic gets a p-value (the smallest from `-pval`, 0 from `-cpval`), a NaN permutation value counts as smaller, `-cpval`'s permutation maximum is the maximum after its last NaN | c | none | rule A: NaN p-values for NaN statistics, NaN permutation values left out, named; FSL's with `reproduce`; fslmaths' replica 2026-11-03 (`d13/pval-nan`, `d13/pval0-nan`, `d13/cpval-nan`) | – |
| FSL-170 † | fslmaths (`-ztop`) | an infinite z gives NaN instead of 0 (for +inf) or 1 (for −inf) | c | none | rule A: 0 or 1, named; FSL's with `reproduce`; fslmaths' replica 2026-11-03 (`d13/ztop-inf`) | – |
| FSL-171 † | fslmaths (`-bptf`) | a sigma whose filter half-width is not a valid int (+inf, or above about 3.6 × 10^8 volumes for the high-pass, 5.4 × 10^7 for the low-pass): a crash, or an uncaught exception (`std::bad_array_new_length`) | a, c | none (fMRIPrep's confounds filter elsewhere) | rule B: an error, named; FSL's exception with `reproduce`, refused where FSL crashes; fslmaths' replica 2026-11-03 (`d13/bptf-*`) | – |
| FSL-172 † | fslmaths (`-ptoz`) | a p-value below about 1.1 × 10^−16 gives an infinite z and prints `ndtri domain error` per voxel, instead of its z (about 8.2 or more) | c | none | rule A: the p-value's z, named; FSL's with `reproduce`; fslmaths' replica 2026-11-03 (`d13/ptoz-tiny`) | – |
| FSL-173 † | fslmaths (`-tfce`) | its two loops over the voxels above the lowest threshold read one element past the list (the value never changes the result; the read may fall outside the program's memory when the list fills its allocation) | a | none | the bound tested first in both modes: no effect, never named (2026-11-03) | – |
| FSL-174 † | fslmaths (`-tfce`, `-tfceS`, `-tfce_delta`, `-tfce_minT`) | a threshold step that cannot advance (below the float threshold's precision, NaN, negative for `-tfceS`): `-tfce` never ends (or gives zeros for NaN), `-tfceS` stops with an uncaught exception once its arrays are full | a, c | none | rule B: an error, named; with `reproduce` `-tfce`'s endless loop refused, `-tfceS`'s exception reproduced; fslmaths' replica 2026-11-03 (`d13/tfce-stall`, `d13/tfce-delta-nan`, `d13/tfceS-stall`, `d13/tfceS-negative-delta`) | – |
| FSL-175 † | fslmaths (`-tfce` with the automatic step) | an image whose maximum is 0 or below stops with `tfce requires a positive deltaT input`, where no voxel is above the lowest threshold and the enhancement is 0 everywhere | c | none | rule A: zeros, named; FSL's error with `reproduce`; fslmaths' replica 2026-11-03 (`d13/tfce-zero`, `d13/tfce-negative`) | – |
| FSL-176 † | fslmaths (`-tfce`, `-tfceS`) | any connectivity is accepted: `-tfce` joins the neighbours of the largest of 6, 18, 26 not above it (none below 6), `-tfceS` none at all unless exactly 6, 18 or 26 | c | none | rule B: an error unless 6, 18 or 26, named; FSL's with `reproduce`; fslmaths' replica 2026-11-03 (`d13/tfce-conn7`, `d13/tfceS-conn7`) | – |
| FSL-177 † | fslmaths (`-tfceS`) | its arrays of thresholds are sized without the lowest threshold and the float sums' rounding: a negative `-tfce_minT` or one more step stops the program (an uncaught exception), and arrays without an element, or a volume without any cluster, divide by zero | a | none | rule A: arrays as long as the thresholds taken, named; FSL's exception with `reproduce`, the division refused; fslmaths' replica 2026-11-03 (`d13/tfceS-minT`) | – |
| FSL-178 † | fslmaths (`-tfceS`) | a voxel outside the image is read at its offset from the image's start (another voxel), or outside the image's memory | a | none | rule B: an error, named; FSL's result with `reproduce` where the offset lies inside the volume, refused beyond; fslmaths' replica 2026-11-03 (`d13/tfceS-outside`, `d13/tfceS-far`) | – |
| FSL-179 † | fslmaths (`-roc` with a noise image) | a noise image of another size than the input is indexed with the input's sizes: volumes missed (their raw values then set the thresholds' range) or reached twice, and a smaller one read and written outside its memory | a, c | none | rule B: an error, named; FSL's result with `reproduce` where every offset is inside the noise image, refused beyond; fslmaths' replica 2026-11-03 (`d13/roc-noise-larger`, `d13/roc-noise-smaller`) | – |
| FSL-180 † | fslmaths (`-roc`) | a truth image without true voxels (or, without a noise image, without zero voxels) divides 0 by 0 for the rates, writes them as NaN to the curve and stops in its quartiles' sort (an uncaught exception) | c | none | rule B: an error before the curve, named; FSL's curve and exception with `reproduce`; fslmaths' replica 2026-11-03 (`d13/roc-no-true`, `d13/roc-no-noise`) | – |
| FSL-181 † | fslstats (`-R`, `-x`, `-X`, `-p`, `-P`, `-r`, `-h`, `-H`, `-e`, `-E`) | NaN values among the voxels counted: a NaN first value makes `-R` NaN (and `-x`, `-X` the first voxel); the percentiles sort values holding NaN with a comparison NaN breaks (an arbitrary value, the sort can step outside the values); the histograms and the robust range count NaN in their first bin | c | none (fMRIPrep's and BET's images hold no NaN) | rule A: NaN values left out, named when the printed output changes; FSL's values with `reproduce` (the sort replayed, refused where it leaves the values); fslstats' replica 2026-11-03 (`d13/nan-*`, `d13/nan2-*`) | – |
| FSL-182 † | fslstats (`-s`, `-S` without a mask) | `-s` takes the variance without the clamp at 0 and the guard for one value (NaN for a single voxel or a nearly constant image); `-S` squares each value in single precision and does not clamp (a constant image's standard deviation a few parts in ten thousand instead of 0) | c | goodvoxels' two `-S` calls (the same printed values on ds005040) | rule A: the masked forms, named when the printed value changes (on ds005040's BOLD mean `-S` prints 29842.182847, the masked form 29842.182845, as `-s`); FSL's with `reproduce`; fslstats' replica 2026-11-03 (`d13/const01-s`, `d13/one-s`, `d13/S`) | – |
| FSL-183 † | fslstats (`-t` with `-k` or `-d`) | the time point's volume of a 4D mask or difference image is picked but never used: a 4D mask is refused, a 3D difference image stops at the second time point, a 4D one at the first | c | none | rule A: the time point's volume, named; FSL's errors with `reproduce`; fslstats' replica 2026-11-03 (`d13/t-k4`, `d13/t-d3`, `d13/t-d4`) | – |
| FSL-184 † | fslstats (`-x`, `-X`) | a mask or thresholds that select no voxel: the coordinates of an empty list are read, fslstats crashes | a | none | refused in both modes (rule B); fslstats' replica 2026-11-03 (`d13/x-empty`, `d13/X-empty`) | – |
| FSL-185 † | fslstats (`-e`, `-E`) | an image whose robust range is empty (constant after the thresholds and masks) crashes (an integer division by zero) instead of giving the entropy 0 | a | none | rule A: the entropy 0, named; refused with `reproduce`; fslstats' replica 2026-11-03 (`d13/e-const`, `d13/E-const`) | – |
| FSL-186 † | fslstats (`-H`) | a maximum not above the minimum prints no histogram, without a message | c | none | rule B: an error, named; FSL's empty output with `reproduce`; fslstats' replica 2026-11-03 (`d13/H-equal`, `d13/H-reversed`) | – |
| FSL-187 † | fslstats (`-H`, `-e`, `-E`, `-r`), fslmaths (`-thrp`, `-thrP`, `-uthrp`, `-uthrP`), bet2, flirt (the robust range and the histograms) | a value more than about two billion bin widths above a histogram's range is counted in its first bin instead of its last (its bin number does not fit in an int): the histograms, and the robust range's 2 % and 98 % limits when most values are packed far below one value above them | c | none (measured, rule D: none of fMRIPrep's 66 `bet` and `flirt -bbr` inputs of the oracle runs, BET's 13 real images, or the FLIRT and FAST replica suites' inputs reaches it; the smallest trigger 99 values on [0, 1) and one at 10^12) | rule A: the last bin, named where the result changes (fslstats' printed numbers, fslmaths' thresholded voxels, bet2's and flirt's limits); FSL's bins with `reproduce`; fslmaths' and fslstats' replica 2026-11-03 (`d13/H-far`, `d13/e-far`, `d13/thrp-far`, `d13/uthrP-far`), the BET and FLIRT replicas the same (their records unchanged); BET's and FLIRT's clean-room originals 2026-11-03 (`reproduce`: FSL's first bin; the default named where it moves the range; findings 22 of `docs/findings/fsl-maths-original.md`), fslmaths' and fslstats' clean-room originals the same | – |
| FSL-188 † | fslstats (`-w` of a 4D image) | without nonzero voxels the time range is a first volume of tsize − 1 with a size of 2 − tsize (negative from three volumes), while x, y and z cover the whole image | c | none | rule A: the whole time range, named; FSL's with `reproduce`; fslstats' replica 2026-11-03 (`d13/w-zeros4`, `d13/w-zeros3`) | – |
| FSL-189 † | fslstats (`-json` with `-v`, `-V`) | the voxel counts are written in single precision: above 16,777,216 voxels the count is rounded | c | none | rule A: the exact count, named when it survives into the JSON; FSL's with `reproduce`; fslstats' replica 2026-11-03 (`d13/json-v-big`, `d13/json-v-replaced`) | – |
| FSL-191 | fslmaths (`-fmean`, `-fmeanu` with a kernel large enough for FSL's FFT convolution: nvox · nker > 44 · 2 nvox · log2(2 nvox)) | one NaN or infinite voxel makes every voxel of its volume NaN, where the direct sum FSL takes for smaller kernels leaves NaN only within the kernel's reach: the result depends on the kernel's and the image's sizes (black-box runs: 2,288 of 2,288 voxels NaN on the FFT path, 120 on the direct one; findings 9 of `docs/findings/fsl-maths-original.md`) | c | none (goodvoxels' `-s 5` is separable) | rule A: the direct sum's local result by default in the clean-room original, named where it differs; FSL's NaN volume with `reproduce` (2026-11-03, `orig/fft-nan-local`); the replica gives FSL's NaN volume in both modes | replica |
| FSL-192 | fslmaths (`-fmean`, `-fmeanu` with a kernel large enough for FSL's FFT convolution) | the kernel is applied mirrored along every axis (a true convolution), where the direct sum FSL takes for smaller kernels or larger images applies it as stored (a correlation): for a kernel that is not point-symmetric, or of an even size, the result depends on the kernel's and the image's sizes (black-box impulse probes: the same 13 × 11 × 9 kernel lands as stored on a 23³ impulse (FFT) and mirrored on a 25³ one (direct); an even 14 × 12 × 10 kernel likewise on 15³ and 67³; findings 14) | c | none (goodvoxels' `-s 5` is separable) | rule A: the direct sum's orientation at every size by default in the clean-room original, named where it changes the result; FSL's mirroring with `reproduce` (2026-11-03, `orig/fft-asym`, `orig/direct-asym`); the replica mirrors in both modes | replica |
| FSL-193 | fslmaths (`-roc` with a curve file that cannot be written: a folder that does not exist, no permission) | no curve is written and nothing is said: the run goes on, prints the area and exits 0 (black-box run `-roc -0.05 nodir/roc.txt`; findings 20) | c | none (no `-roc`) | rule B: an error naming the file by default in the clean-room original; FSL's silent skip with `reproduce` (2026-11-03, `orig/roc-nodir`); the replica (larmorx-nc) presumably skips silently in both modes (not run here) | replica |
| FSL-201 † | topup (`--estmov=1`) | with the movements estimated, the derivatives of the cost with respect to the rotations are forward differences (steps of 10⁻⁵ rad) of rotation matrices built from a single-precision angle, cosine and sine (their axis entry slightly different from 1): the rounding divided by the step makes the gradient and the Gauss-Newton Hessian of the movements other than the cost's (their rotation entries 0.25 to 39 % off on ds005040's pair at half resolution), so the minimisers end elsewhere than the cost's minimum | c | none (sdcflows' `b02b0.cnf` estimates no movements; FSL's own `b02b0.cnf` estimates them in its first five levels) | rule D measured, then A: the exact derivatives by default, named; FSL's with `reproduce`; topup's replica 2026-11-03 (the 37 cases of its record that estimate the movements); measured on 22 runs that estimate them: the exact derivatives' final cost lower or equal in 18, 0.004 to 0.13 % higher in 4 runs cut short, lower in 8 of 8 random cases whose volumes moved (0.01 to 44 %), 38 % lower after 60 iterations of scaled conjugate gradients on the half-resolution pair; fMRIPrep's two calls unchanged (`validation/investigations/spec-answers-3/measure_fsl201.py`); the clean-room original's `reproduce` FSL's matrices and forward differences since 2026-11-04 (its first gradients FSL's to 2e-5 and 1e-6; FSL's own path not determined beyond its inputs' last bits: its runs with the read-out times changed in their last 1 to 256 bits spread as far as the original's from it, `validation/investigations/cleanroom-topup/fsl201_spread.py`) | – |
| FSL-202 † | fast (one channel) | each class's variance in the logarithm of the intensities is the mean of the squares minus the square of the mean, that square of a single-precision mean rounded to single precision: most digits cancel (the squared means about 40 to 300, the variances 0.002 to 0.2), so the statistics, and through them the classes and the partial volumes, move with the mean's last bit; most of FAST's own last-bit band (the C library against correctly rounded maths) is this cancellation | c | fMRIPrep's FAST call: its default outputs change toward the exactly computed statistics (ds000005 `_seg` 54 and `_mixeltype` 112 voxels, ds000228 66 and 89, ds005003 391 and 453); `reproduce` unchanged | rule D measured, then A: the mean's square taken in double precision by default, named; FSL's with `reproduce`; FAST's replica 2026-11-03 (every single-channel case of its record, fMRIPrep's three calls included); measured on seven cases (`variance_measure.py`, `variance_reference.py`): the default 0 or 1 label voxel from FAST computed with its class statistics in double precision throughout where FSL's is 1 to 844, its own last-bit band 0 voxels where FSL's is 3 to 807; its clean-room original 2026-11-05 (with glibc's functions its default is the replica's bit for bit on every single-channel case of its record) | – |
| FSL-203 † | fast | an image whose first voxel is NaN: the intensity extrema, seeded with the first voxel, become NaN, so the rule for negative values is skipped and one channel's brain mask is empty: FAST stops with exit status 255 (with `-s`, runs on an empty mask) | c | none (fMRIPrep's T1w brains have a background of 0) | rule A: the extrema over the values that are numbers by default, named when an input's first voxel is NaN; FSL's with `reproduce`; FAST's replica 2026-11-03 (`opt/nan-first`), its clean-room original 2026-11-05 (`opt/nan-first`) | – |
| FSL-204 † | pointflirt | two coordinate files that hold no point (empty or missing): pointflirt crashes (segmentation fault) after its messages | a | none | refused in both modes after FSL's lines (`pointflirt: no points in the coordinate files (FSL-204)`, exit status 1); FLIRT's replica 2026-11-03 (`programs/pointflirt-no-points`); the clean-room original 2026-11-05, after `-v`'s headings as FSL prints them (`programs/pointflirt-no-points`, `programs/pointflirt-no-points-verbose`) | – |
| FSL-211 † | standard_space_roi | the script expands its arguments unquoted: a name with a blank is split into words (an input, reference or mask with a blank is reported not valid, an output with a blank writes and removes other files, an option with a blank ends the options with a message of the shell's `[`), and FLIRT's options given after the script's are split again | e | none (fMRIPrep does not run it) | names as given by default; `reproduce` splits them as bash does, with `[`'s messages and lines (a name with `*`, `?` or `[` refused: the shell's pathname expansion is not reproduced); the replica 2026-11-04 (`defects/output-blank`, `input-blank`, `option-blank`); the clean-room original 2026-11-05, bash 5.2's `test` evaluated on the split words (the same three cases FSL's byte for byte) | – |
| FSL-212 † | standard_space_roi | the cleanup (`rm ${out}_tmp*`) removes every file whose name starts with <output>_tmp, also files the run did not create | c | none | only this run's temporary files by default (the others named); the glob, `/bin/rm`'s messages and status with `reproduce`; the replica 2026-11-04 (`defects/cleanup-glob`); the clean-room original 2026-11-05 (the same case) | – |
| FSL-213 † | standard_space_roi | `maskthr` is never initialised: a variable of that name in the environment is applied, as fslmaths options, to the standard-space mask transformed into the input's space (the script sets it only for `-b`) | c | none | ignored by default (named when set); applied with `reproduce`; the replica 2026-11-04 (`defects/maskthr-env`, never cached: not in the oracle cache's key); the clean-room original 2026-11-05 (the same case) | – |
| FSL-214 † | standard_space_roi | no step's status is checked: after a program fails (FLIRT refusing an option, an image that cannot be read or written) the next steps run on missing files and the script exits with its cleanup's status, 0 when its temporary files exist, mostly without an output | c | none | rule B: stops at the first program that fails by default (exit 1, the temporary files removed unless `-d`); goes on with `reproduce`; the replica 2026-11-04 (`defects/flirt-refuses`); the clean-room original 2026-11-05, every program's own failure printed in `reproduce` (`defects/flirt-refuses`, `option-blank`, `output-blank` FSL's byte for byte) | – |
| FSL-215 † | fslroi | exits with status 0 after the errors it reports (an image that cannot be read, `Invalid ROI dimensions`, a time index outside the series), with no output | c | none (the scripts' regions are valid) | exit 1 by default, the messages unchanged; 0 with `reproduce`; the replica 2026-11-04 (`fslroi/invalid-roi`, `time-out-of-bounds`, `missing-input`); the clean-room original 2026-11-05 (the same cases) | – |
| FSL-216 † | bet (script) | `-S` computes its eye threshold (3.5 standard deviations above the brain's mean) with `dc` from what `fslstats -M` and `-S` print: a number printed with an exponent (a mean of 1,000,000 or more: `2.1e+06`) has its `e` and sign read as commands (dc's message lands in the threshold, `fslmaths -uthr` fails), a minus sign is a subtraction, and `nan` or `inf` (NaN or infinite voxels in the brain) are commands, so the threshold is garbage | c | none (fMRIPrep does not run `bet -S`) | rule A: the numbers read as numbers by default; rule B: a mean or deviation that is not a number refused (exit 1); `reproduce` gives what GNU dc 1.4.1 prints, its messages too; the replica 2026-11-04 (`defects/eyes-threshold-exponent`; the NaN branch in a unit test: NaN voxels reach FLIRT first, FSL-14); the clean-room original 2026-11-05 (`defects/eyes-negative-mean`: FSL's one `dc: stack empty` and the mean's magnitude, bit for bit; `defects/eyes-threshold-exponent`, `defects/eyes-nan`); observed 2026-11-05: FSL 6.0.7.23's `fslstats -M` and `-S` print six decimals (`1951833.117037`), so no exponent reaches dc, and FSL's script never reaches the threshold with `nan` or `inf` (its FLIRT's NaN matrix ends `standard_space_roi`'s steps first): the original refuses them in both modes (dc's commands not reproduced) | – |
| FSL-217 † | fslroi, fslmerge (and through them `bet -F`, `-Z`) | an int8 image is read and written in the closest templated type, uint8, with the same bytes: every negative value becomes 128 to 255 (bet -F and -Z then run bet2 on the wrapped values) | c | none (fMRIPrep's inputs are not int8) | rule A: int8 kept with its values (fslroi's output named, its type differs; inside `bet` named where a value is negative or `-d` keeps the int8 file); FSL's uint8 with `reproduce` (named where a value is negative); found 2026-11-04 by the spec writer (`specs/standard_space_roi.md` §3.2); the replica 2026-11-04 (`fslroi/int8-negative`, `fslroi/int8-positive`, `fslroi/type-head-i8`, `bet/fmri-int8`, `bet/fmri-int8-positive`, `bet/small-fov-int8`, `bet/small-fov-int8-debug`: FSL's uint8 confirmed, the default's change named exactly); the clean-room original's `fslroi` 2026-11-05 (`fslroi/int8-negative`, `int8-positive`, `type-head-i8`) and its `bet -F` and `-Z` 2026-11-05 (`bet/fmri-int8`, `bet/fmri-int8-positive`, `bet/small-fov-int8`, `bet/small-fov-int8-debug`: FSL's uint8 in `reproduce`, the default's change named) | – |
| FSL-241 | midtrans | transforms whose averages reach beyond double precision (a scale of 1e200, whose determinant overflows and so passes the `|det| < 1e-6` test, or a translation of 1e300): midtrans writes rows of NaN with exit status 0, or reports its failed singular value decomposition as a matrix-size error (`matrix multiplication: incompatible matrix dimensions: 0x0 and 3x1`) with exit status 0, instead of saying that the transforms cannot be averaged | c | none (fMRIPrep does not run midtrans) | rule B: the clean-room original refuses in both modes since 2026-11-05 (exit status 1; FSL's values are not specified, `specs/flirt.md` §15.5); the replica writes FSL's NaN rows and refuses the failed decomposition, in both modes (observed 2026-11-05); found by the clean-room catch-up (`programs/midtrans-overflow`, `programs/midtrans-overflow-svd`) | replica |
| FSL-242 | topup | with `--minmet=1` (scaled conjugate gradients), a level whose last iteration's step is rejected (its cost above the current point's) ends at that rejected point, not at the lowest cost the level found: the next level, or the outputs, start from a worse field (and movements) than the level had (observed with `-v`: `topup-trial-06854` of the catch-up's trial, whose second level rejects its one step, 4120.88 above 1193.2, and whose third level starts from it, 4164.96; `--miter` counts every iteration, the rejected ones too, FSL's design kept in both modes) | c | possible on fMRIPrep's calls, whose last levels are scaled conjugate gradients (sdcflows' configuration), wherever a level's last step is rejected: none on the record's two oracle runs | rule A: the clean-room original ends at the lowest cost by default and at FSL's rejected point with `reproduce`, named on every run where a level ends so (since 2026-11-05; permanent cases `scg-rejected-last-step`, `scg-every-iteration-counts`; found by the clean-room catch-up's random-testing trial) | replica |
| FSL-261 † | prelude (`--removeramps`) | the ramps' loops stop one short (`x < maxx`, `y < maxy`, `z < maxz`) in the estimate, the removal and the restoration: the last column, row and slice never count in the ramps and are unwrapped with their ramp while the rest is unwrapped without it (restored after); an image of one slice gets no ramp removed at all | c | none (fMRIPrep does not ask for the ramps) | rule A: every column, row and slice by default, named where the outputs or `-v`'s lines change; `reproduce` FSL's loops; the replica 2026-11-06 (`opt/removeramps*`; fMRIPrep's ds002422 run-02 call with `--removeramps`: 885 values by at most 4.8e-7 rad, the site's example); the clean-room original the same in both modes since 2026-11-06 (record `fsl-prelude`) | – |
| FSL-262 † | prelude (`--savemask`, `-l`) | with several volumes each volume's mask and labels are written to the same file in turn: only the last volume's are kept | c | none (one volume, no saved mask) | rule A: one series of every processed volume's by default, named; `reproduce` FSL's; the replica 2026-11-06 (`opt/series-saved`); the clean-room original the same in both modes since 2026-11-06 (record `fsl-prelude`) | – |
| FSL-263 † | prelude (`-c`) | an image that is not complex is read as complex: its bytes as floats (right only for float32 data, without its scaling; a 16-bit image read past its end) and every imaginary value from memory never written (zeros in practice) | a | none (no `-c`) | rule B: refused by default ("the complex input <name> is a <type> image, not a complex one", exit 1); `reproduce` FSL's reading, the values beyond the buffer and the imaginary parts named and filled with zeros; the replica 2026-11-06 (`opt/complex-real`, `opt/complex-int16`); the clean-room original the same in both modes since 2026-11-06 (record `fsl-prelude`) | – |
| FSL-264 † | prelude (`-c`) | a big-endian complex64 image has each value's 8 bytes swapped as one, so its real and imaginary parts change places and the phase is wrong | c | none | rule A: each float swapped on its own by default, named; `reproduce` FSL's; the replica 2026-11-06 (`opt/complex-big-endian`); the clean-room original the same in both modes since 2026-11-06 (record `fsl-prelude`) | – |
| FSL-265 † | prelude (`-c`) | a complex128 image is read with no width: its buffer is empty and every value comes from memory past it (zeros in practice) | a | none | rule A: read as complex128 and converted by default, named; `reproduce` zeros, the undefined values named; the replica 2026-11-06 (`opt/complex128`, an expected divergence on the site); the clean-room original the same in both modes since 2026-11-06 (record `fsl-prelude`) | – |
| FSL-266 † | prelude (`-v --removeramps`) | the ramp-free phase is saved as `grot` in the working directory, replacing any file of that name | c | none | rule A: not written by default, named; `reproduce` writes it; the replica 2026-11-06 (`opt/removeramps-verbose`); the clean-room original the same in both modes since 2026-11-06 (record `fsl-prelude`) | – |
| FSL-267 † | prelude (messages) | the range error says "Allowable range is 6.283 radians" while the check is 3π; "Removed linear ramps" is printed again after the ramps are restored | f | none | kept as FSL prints them (no switch), by both implementations | – |
| FSL-268 † | prelude (NaN in the magnitude or mask) | NaN values enter the sort of the percentiles that set the default threshold (their place undefined: the sort may read outside the values), and a NaN first voxel makes the maximum NaN, so the mask is empty and the unwrapped phase all zeros | c, a | none (sdcflows' clipped magnitude and mask hold no NaN) | rule A: NaN left out of the threshold and the maximum by default, named where the mask changes; `reproduce` FSL's, a sort that would read outside the values refused (memory FSL does not own); the replica 2026-11-06 (`opt/nan-magnitude`, `opt/nan-first-magnitude`); the clean-room original the same in both modes since 2026-11-06 (record `fsl-prelude`) | – |
| FSL-269 † | prelude (NaN phases in the mask) | NaN phases inside the mask are labelled (their bin 1) and their constraints, NaN, are merged last with an offset of about 2^31 cycles, so a region labelled with a NaN voxel, or merged into one through a NaN constraint, moves by about 2^31 cycles (1.35e10 rad written in 2,608 voxels); with `-s`, NaN differences between slices enter the median's sort (undefined order) | c, a | none (sdcflows' `au2rads`: a NaN anywhere would make every value NaN) | rule A: NaN voxels left out of the mask by default and put back as NaN in the output, named where the outputs or `-v`'s lines change; `reproduce` FSL's, the `-s` sort outside the values refused; the replica 2026-11-06 (`opt/nan-phase*`); the clean-room original the same in both modes since 2026-11-06 (record `fsl-prelude`) | – |
| FSL-270 † | prelude (`--start`, `--end`) | `--end` before `--start` processes no volume and writes no unwrapped output, yet exits 0 | e | none | rule B: refused by default ("no volume to process: --end (<e>) is before --start (<s>)", exit 1); `reproduce` FSL's, named; the replica 2026-11-06 (`err/empty-range`); the clean-room original the same in both modes since 2026-11-06 (record `fsl-prelude`) | – |
| FSL-271 † | prelude (`-a`, `-m`) | a magnitude or mask image of another size than the phase is read by the phase's voxel indices (outside its own extent by its extrapolation), so the mask does not correspond to the phase | c | none (sdcflows' images share the phase's grid) | rule B: refused by default ("the magnitude (mask) image has another size than the phase image", exit 1); `reproduce` FSL's reading, named; the replica 2026-11-06 (`err/size-mismatch*`); the clean-room original the same in both modes since 2026-11-06 (record `fsl-prelude`) | – |
| FSL-272 † | prelude | the phase range check (more than 3π refused) and the rewrap to [−π, π] (beyond 1.001π) take the image's maximum and minimum from its first value on: a NaN first value (the first voxel of a masked or divided phase map) makes both NaN, so a phase from 0 to 2π is not rewrapped and is unwrapped with whole cycles wrong in some regions, and a phase of any range is not refused (measured with FSL's runs, `validation/investigations/prelude-spec/fsl272_measure.py`: fMRIPrep's seven prelude calls and a synthetic map moved to [0, 2π) with the first value NaN: 7 of 8 unwrapped whole cycles from FSL's own result without the NaN, in 0.1 to 100 % of the mask, up to 18.8 rad; a 4π range processed, exit 0) | c | none for fMRIPrep's calls (sdcflows' `au2rads` rescales the phase to [0, 2π] from its minimum and maximum, so a NaN anywhere would make every value NaN); other users' phase maps in [0, 2π] with a NaN first voxel | rule D measured, then A: the replica (2026-11-06) takes the extrema of the values that are not NaN by default (the rewrap, or FSL's range error with status 255, as without the NaN), FSL's with `reproduce`, named when the two decide differently; the clean-room original the same in both modes since 2026-11-06 (record `fsl-prelude`), from `specs/prelude.md` §4.2 and §9.1 (suite cases `opt/nan-first-twopi`, `opt/nan-first-range`; the site's example on ds002603's map: the default gives FSL's own result without the NaN bit for bit) | – |
| FSL-273 † | applytopup | `--method=jac` divides the field's derivatives by the field's own voxel sizes (a coefficient field's intent parameters, a field image's header) while the displacement it applies is laid at the images' voxel indices in the images' voxel sizes: a field of the images' shape whose voxel sizes differ from the images' gets a Jacobian determinant scaled along each encoded axis by their ratio (`dx/fx`, `dy/fy`; a field image `dx/fx`, `dx/fy` with FSL-134), not the Jacobian of the displacement applied, so the intensities are modulated wrongly (black box: FSL's outputs on one image's data stored with 6, 4 and 3 mm voxels are `S (1 + c g)` with `c = dy/fy`, `validation/investigations/spec-answers-4/jac_scales.py`) | c | none on fMRIPrep's calls (sdcflows applies its own field; topup's coefficients are on the images' grid) | rule A: the replica (2026-11-06) computes the Jacobian of the mapping applied by default (the same numbers wherever the voxel sizes agree), FSL's scales with `reproduce`, named when an encoded axis' voxel sizes differ (suite cases `at/jac-coef-aniso`, `at/jac-field-aniso`); the clean-room original: a field image already so, a coefficient field since 2026-11-07 (PRELUDE's clean-room original part: scale 1 by default, FSL's `dx / fx` with `reproduce`, named; `at/jac-coef-aniso`; `validation/investigations/cleanroom-topup/jac_fsl273.py`) | – |

**Counts** (858 entries, recounted from the table on 2026-11-18, after FreeSurfer's volume programs, track C's relay 40 (FS-966 to FS-968 new: the robust registration's orientation and convergence distance); before it track C's relay 39 (FS-962 to FS-965 new: the B-splines' thin volumes, single-voxel axes and other degrees, a histogram's bin count); before it track C's relay 38 (FS-961 new: a downsampling factor that is negative or infinite); before it track C's relay 37 (FS-960 new: a tensor volume's rows); before it track C's relay 36 (FS-958 and FS-959 new: libtiff's reads into no buffer); before it track C's relay 35 (FS-894 and FS-951 to FS-957 new: CTN's element reading, the LTA conversions and composition); before it track C's relay 34 (FS-886 to FS-893 new: the LTA writers, ltaapply, rotmat, voxlist); before it track C's relay 33 (FS-829, FS-835 to FS-840 and FS-881 to FS-885 new: libtiff's codecs); before it track C's relay 32 (FS-814 to FS-834 new, FS-829 left free: libtiff's); before it track C's relay 31 (FS-813 new: IJG libjpeg's); before it track C's relay 30 (FS-809 to FS-812 new: zlib's); before it track C's relay 29 (FS-802 to FS-808 new: mri2.cpp's rest); before it track C's relay 28 (FS-797 to FS-801 new: MINC's writer); before it track C's relay 27 (FS-774 to FS-796 new: MINC's and netCDF's); before it track C's relay 26 (FS-518 to FS-520 and FS-761 to FS-773 new: NrrdIO's); before it track C's relays 22 to 25 (FS-487 to FS-517 new); before it track C's relays 18 to 21 (FS-326 to FS-330 and FS-461 to FS-486 new); before it track C's relays 15 to 17 (FS-311 to FS-325 new); before it track C's relays 11 to 14 (FS-285 to FS-310 and ITK-117 new); before it track C's relays 7 and 8 (FS-90 to FS-99 and FS-281 to FS-284 new); before it the confounds' part (PIPE-41 to PIPE-83, PD-01 to PD-03, NP-09, NP-10 and SCI-41 new; PIPE-84 to PIPE-90, PD-04 to PD-10, NP-11 to NP-20 and SCI-42 to SCI-55 unused); before it FreeSurfer's foundations, track C's relays 2 to 6 (ITK-103 to ITK-116 and FS-71 to FS-89 new; FreeSurfer's FS-01 to FS-51 and FS-100 to FS-104 are in `larmorx_core::defects` and enter this table with their tracks' handoffs); before it `t2smap`'s clean-room part (TED-31 and TED-46 new; TED-32 to TED-45, TED-47 to TED-55 and FSL-280 to FSL-289 unused); before it the field maps' part B (SDC-12 to SDC-46, PIPE-18 to PIPE-40, SCI-06 to SCI-32 and SKI-01 to SKI-04 new; SDC-47 to SDC-55 and SCI-33 to SCI-40 unused); before it tedana's `t2smap` replica (TED-01 to TED-18, NP-03 and NP-04 new; TED-19 to TED-30 unused) and the field maps' part A (SDC-01 to SDC-11 new)
(`scripts/orchestration/register_counts.py`); an entry with two classes counts under its first; "c (c? until …)"
entries, decided, count as (c)):

| Class | Entries | of them questionable (c?) |
|---|---|---|
| (a) crash, undefined behaviour, out of bounds | 294 | |
| (b) race, nondeterminism | 23 | |
| (c) deterministic bug that changes results | 384 | 17 |
| (d) imprecision | 29 | |
| (e) command-line or parsing quirk | 95 | |
| (f) documentation or message only | 31 | |
| explained, not a defect | 2 | |

The gap column today (2026-11-13): no **decide**; no **yes** (FSL-67 measured in FLIRT's part 2 and
kept, rule C); one rule 8; **switch** for SDC-03 (with the FreeSurfer part: `CheckRegister`'s
registration branch is not ported yet), SDC-23 (with AFNI's `3dQwarp`), SDC-42 (with larmorprepx's reports) and PIPE-36 (with
larmorprepx's BOLD stages); **measure** for PIPE-35 (rule D, with the anatomical brain extraction's port) and PIPE-79 (rule D, on fMRIPrep's runs with FreeSurfer); **reproduce** for PIPE-57 (a float32 series: numpy's single-precision SVD) and GLIBC-07's `atan2` (SciPy's `as_euler` in the confounds' motion parameters); PIPE-42 later (with larmorprepx's reports); no **original** (3dvolreg's clean-room original closed AFNI-86 to AFNI-99's thirteen, AFNI-91 unused, on 2026-11-08; PRELUDE's clean-room original FSL-261 to FSL-273's on 2026-11-07); **replica** for FSL-191 to FSL-193, FSL-241 and FSL-242.

Sixteen entries have a second class: ANTS-12, FSL-03 and SDC-03 (f), ANTS-24 (f), FSL-04, FSL-09, FSL-134,
FSL-135, FSL-159, FSL-268 and FSL-269 (a), FSL-08 and AFNI-90 (e), FSL-171, FSL-174 and FSL-179 (c). ANTS-46 (an early stop) was explained by A4 part 2 as ITK's design, and FSL-18 (Woods' cost) by the mcflirt replica (2026-10-24) as Woods' own criterion. Gap
column (2026-10-12, after completing 3dTshift, part 2b, and AFNI-26's switch): no **yes**, no
**replica** and no **original** left (the 9 original gaps, AFNI-07, -08, -11, -12, -16, -18,
-19, -22 and -23, closed by the clean-room original that day, and AFNI-26, added the same day
and closed by the original after the replica), 18 decide, 1 rule 8, 1 open. AFNI-06 was decided (class f, kept), AFNI-16 (a
defect, corrected by default) and AFNI-23 (a defect, corrected by default) on 2026-10-12;
AFNI-17 (an imprecision) was added the same day, and AFNI-25 and AFNI-26 (found by the
clean-room implementer of part 2b) after it. The first D13
switches (2026-10-11) corrected 13 entries; part 1 (2026-10-12) the 29 ANTs and ITK entries
marked **yes**, ANTS-06 and SCI-02 (decided), ANTS-47 (new), and gave ANTS-07, -19, -28, -29
and ITK-08 a compatibility switch (Decisions, item 5);
part 2b (2026-10-12) gave the 3dTshift replica the original's corrections (AFNI-01, -02, -03,
-05, -07) and switches for AFNI-08 (its trigger found), AFNI-11 and AFNI-12 (item 5), and
added AFNI-16; completing 3dTshift, part 1 (2026-10-12), changed the replica's default for
AFNI-16 and its `reproduce` for AFNI-12's second check, and wrote the spec additions the
clean-room original needs (`specs/3dTshift.md` §6.1 to §6.5); part 2a (2026-10-12) gave the
replica AFNI's global options and environment variables (spec §7.1), corrected AFNI-11 and
AFNI-12 for them, and added AFNI-18 to AFNI-24; AFNI-23, decided the same day, is corrected by
default in the replica. A4 part 1 (ITK's HDF5 transform files, 2026-10-16) added ITK-12 to
ITK-17, HDF-01 and PIPE-17, the class (c) ones corrected by default with a switch; A4 part 2
(antsApplyTransforms' transform outputs, 2026-10-16) added ANTS-48, and antsRegistration's
linear stages ANTS-49 to ANTS-51 and ITK-18. A4 part 3 (antsAI and antsAffineInitializer,
2026-10-17) added ANTS-52 to ANTS-60 and ITK-19 to ITK-21: ANTS-52, -53, -56 and ITK-19
corrected by default with a switch, ANTS-55 refused by default with a switch, ANTS-54 and
ITK-21 to decide; both decided the same day (defects, corrected by default) and corrected with
a switch (2026-10-17). A4 part 4 (antsRegistration's point-set metrics, 2026-10-18) added
ANTS-61 to ANTS-70 and ITK-22 to ITK-29: ANTS-61, -65, ITK-22, -23, -26 and -28 corrected by
default with a switch; ANTS-62, -63 and -66 (class (a)) corrected by default, their defined
parts reproduced on request; ANTS-64, -69 and ITK-25 not reproduced; ITK-27 an imprecision;
ANTS-67, -68, -70, ITK-24 and ITK-29 to decide. A5 part 1 (SyN, 2026-10-19) added ANTS-71 to
ANTS-74 and ITK-30 to ITK-34; A5 part 2 (the B-spline and displacement-field stages,
2026-10-20) added ANTS-75 to ANTS-78 and ITK-35: ANTS-75 and ANTS-76 corrected by default with
a switch, ANTS-77 refused (class (a)), ANTS-78 and ITK-35 to decide. The user decided
ANTS-67, -68, -70, -78, ITK-24, -29 and -35 on 2026-10-21 (defects, corrected by default with a
switch); A5 part 3 (the velocity-field stages, `antsApplyTransforms` with B-spline transforms,
2026-10-22) corrected them, each with its measured effect ([ants-velocity.md](ants-velocity.md)),
and added ANTS-79 to ANTS-82 and ITK-36 to ITK-42: every class (c) and (e) one corrected by
default with a switch, ITK-41 (class (a)) completed by default and refused where ANTs crashes,
ANTS-82 (class (b)) not reproduced. A6 (Atropos, 2026-10-22, in parallel with A5 part 3) added ANTS-90 to ANTS-107, ITK-50 and ITK-51: every class (c) and (e) one corrected by default with a switch, ANTS-105 and ANTS-107 (class (a)) run or are filled deterministically by default, ANTS-106 (c?) left as ANTs; the user decided ANTS-106 on 2026-10-22 (corrected by default with a switch, to implement). On 2026-10-23 the user decided all of them by four standing rules (decision log): the gap column has no **decide** left; after the antsAI merge the same day it had 10 **yes** (decided, to implement: ANTS-17, -22, -23, -32, -40, -44, -116, ITK-06, AFNI-41, -48), all done by the small-fixes part (below). Before that, the gap column had 22 **decide** (recounted 2026-10-23 from the table, after A5 part 3, A6 and the AFNI masks part were merged; an earlier count of 14 that day had missed the † rows; listed under "Waiting for the user" in [next-steps.md](../next-steps.md)), 1 **yes** (ANTS-106, to implement) and 1 rule 8.
The AFNI part of 2026-10-23 (3dAutomask and 3dUnifize, a GPL replica each; in parallel with
`antsAI -b`) added AFNI-40 to AFNI-49 and extended AFNI-01 (3dAutomask's average of a series
and 3dUnifize's `-EPI` median drop a negative scale factor, as 3dTshift's extraction does):
AFNI-43 (class (c)) corrected by default with a switch; AFNI-45 and AFNI-47 (class (a), reads
of memory AFNI never wrote) defined by default, filled deterministically with 0 on request;
AFNI-40 and AFNI-46 (crashes) refused in both modes; AFNI-49 a help text; AFNI-41, -42, -44 and
-48 to decide. The dataset defects 3dTshift found (AFNI-01, -02, -07, -08, -11, -12, -16, -18,
-20, -22, -23, -26) apply to both programs and are handled by the same replica code; their
tool in `larmorx_core::defects` is now "AFNI".
antsAI's blob alignment (2026-10-23, in parallel with AFNI's 3dAutomask and 3dUnifize) added
ANTS-110 to ANTS-116 (ANTS-113 unused) and ITK-60: ANTS-110, -111, -112, -114 and ITK-60
corrected by default with a switch, ANTS-115 (class (a)) refused, ANTS-116 decided by the rules the same day (rule A; done by the small-fixes part); ANTS-60
measured (a crash at every thread count above one) and now met with the one-thread result; and
corrected ANTS-106 as the user decided on 2026-10-22.
The part of 2026-10-23 and 24 that implemented the decisions taken by the rules on the 23rd ("small
fixes"; one replica author) corrected ANTS-17, -22, -23, -32, -44 and -116 by default with a
switch (rule A), measured ANTS-40 on fMRIPrep's 25 N4 calls and phantoms and corrected it by
default (rule D, then A), measured ITK-06 and kept it (rule D, then C), and made AFNI-41 and
AFNI-48 a fatal error by default in the GPL replicas (rule B; `reproduce` keeps AFNI's
behaviour). The gap column has no **yes** and no **decide** left.
The clean-room originals of 3dAutomask and 3dUnifize (2026-10-23, written from the specs by an
implementer who never read AFNI's source) correct the same defects by default with the same
switch, and implement the user's decisions of 2026-10-23: AFNI-41 and AFNI-48 refused by default
(rule B), AFNI-42 and AFNI-44 kept (rule C). The **yes** of AFNI-41 and AFNI-48 is done for the
originals.
Differential random testing (2026-10-25; [validation/difftest.md](../validation/difftest.md))
added ANTS-160 (class (a): refused in both modes), ANTS-161 (rule B: refused, named), ANTS-162
(rule C for the method, with a guard by default: the case of its first night that filled the
machine), ANTS-163 (class (a): refused, named), ITK-95 (rule A: the identity), ITK-96 (class (a);
ITK-15's writer behaviour, met in antsRegistration's inverse composite), ITK-97 (rule A: dropped
by default, reproduced), ITK-98 and ITK-99 (class (a)), ITK-100 (rule B: an error by default,
reproduced), AFNI-75 (rule C for the method, with a guard by default, as ANTS-162); it extended
ANTS-99 to N4BiasFieldCorrection and DenoiseImage, ANTS-14 to DenoiseImage's Rician bias, and
AFNI-03 to 3dAutomask and 3dUnifize; and it found ITK-01's notice missing in antsRegistration's
field lookups and ANTS-51's velocity fields not reproduced under a `.mat` name. The larmorx
mistakes it found were fixed the same day, each with a unit test and, where the original's
result is defined, a permanent case ([triage](../../validation/difftest/triage.toml)). No entry
it added is **decide** or **yes**; the gaps it left (switches and notices to add, AFNI-75's guard
in the clean-room original) are listed below ("Random testing's gaps").
The BET replica (merged 2026-10-26) added FSL-40 to FSL-58 (19 entries: (a) FSL-41, -43, -51,
-52, -55, -58; (c) FSL-45, -46, -47, -49, -50, -56, -57, of them FSL-49 and FSL-57 questionable
and decided by rule C; (e) FSL-40, -42, -44, -48, -53, -54), every one settled by rules A to D or
a D13 failure case, and completed FSL-22's `reproduce` (libstdc++'s order, 2026-10-26). No entry
it added is **decide** or **yes** (below, "The BET replica").
**2026-10-29, the version update (AFNI 25.2.09 → 26.3.05):** of the AFNI entries, AFNI-03 and
AFNI-05 are fixed upstream in 26.3.05, the same way larmorx corrected them; the GPL replicas
follow 26.3.05 (both modes, no notice), the clean-room originals reproduce 25.2.09 until aligned.
No other AFNI entry changed (the source of every translated file and the machine code of every
function of the three programs compared: `validation/investigations/version-afni/`). No new
defect; no ID of AFNI-76 to AFNI-85 used.
**2026-10-29, the version update (FSL 6.0.7.17 → 6.0.7.23):** FSL-41 is fixed upstream
(fsl-bet2 2111.9: the robust maximum as the median of an empty list); the replica follows it in
both modes. Four new entries, all of FSL 6.0.7.23 only: FSL-59 (mcflirt's `-sinc_final` and
`-nn_final` resample trilinearly), FSL-60 (FSL's NIfTI library 5.0.0 renames names holding `.img`),
FSL-61 and FSL-62 (bet2's new `--binaryMask` on another grid, and with `--ct`). No other FSL
entry changed. Not a defect, recorded in `findings/fsl-mcflirt.md`: FSL 6.0.7.23's Armadillo
14.2.1 inverts 4 × 4 matrices through LAPACK; the replica keeps Armadillo 10.5.1's closed form
for now (the last bits of 5 of 203 standard-tier cases; a follow-up). Random testing of the
update (2026-10-29) found FSL-63 (`bet -R` drops a leading `-e`), and
corrected FSL-43's `reproduce`: FSL's fill from outside the image reaches voxels by their
linear index (and memory beyond the volume), which the replica now does point by point.
**2026-10-29, the version update's part 3 (SciPy, numpy, OpenBLAS; FSL 6.0.7.23's matrix
library):** FSL-64 new (class d: FSL 6.0.7.23's 4 × 4 arithmetic depends on the CPU; the harness
pins FSL's OpenBLAS core); SCI-03 fixed in SciPy 1.18.1, followed in both modes. No **decide**
entry added.
**2026-10-30, the spec writer's black-box runs of mcflirt 6.0.7.23:** FSL-65 (class e: an
unopenable `.par` or `.rms` file, status 0) and FSL-66 (class a: a negative `-bins` crashes mcflirt)
new, both refused by default by rule B, to do in the replica and the clean-room original; no
**decide** entry added.
**2026-10-30, the clean-room `cbrtf` (the user's decision):** GLIBC-05 new (class d: glibc 2.35's
`cbrtf` not correctly rounded; 3dUnifize `-EPI`'s radius); the clean-room original corrected and
switchable, the replica's switch to do.
**2026-10-30, the replica side:** GLIBC-05 done in the AFNI replica (`cbrtf_glibc` with
`reproduce`, the clean-room original's notice by default; `specs/cbrtf.md` §7.3 and §7.6 run:
`cbrtf_glibc` equal to the glibc translation on all 2^32 inputs, and the replica's `reproduce`
radius glibc's on every float32 voxel volume); FSL-65 and FSL-66 done in the mcflirt replica (the
D13 gaps of both closed); SCI-05's cause found (a NaN coordinate's index overflow, in SciPy 1.18.1
as well) and the resample-series step made robust to it. No new entry, no **decide** entry.
**2026-10-30, BET's clean-room original, part 2a:** GLIBC-06 new (class d: glibc 2.35's double
`tanh` not correctly rounded; BET's smoothness weight, amplified by the reruns); glibc's bits
(`tanh_glibc`, from netlib's fdlibm) in both modes and the correctly rounded `tanh` ported; one
**decide** entry: which of the two is BET's default ("Waiting for the user" in
[next-steps.md](../next-steps.md)).
**2026-10-31, the user's decision:** GLIBC-06 decided (glibc's bits by default, rule C; the
correctly rounded `tanh` on request); the gap column has no **decide** left.
**2026-11-01, BET's clean-room original complete:** `crates/larmorx-fsl` (`bet2` and the `bet`
script since 2026-10-30, `betsurf` since 2026-10-31) shares the replica's corrections and
`reproduce` switches of FSL-40 to FSL-58 and FSL-60 to FSL-63 (FSL-49 and FSL-57 kept as FSL's); no
new entry (`bet2 -c 0 0 0` as "no centre" and `bet -F -d`'s float64 `_tmp` are FSL's normal
behaviour, now followed).
**2026-11-01, FLIRT's replica (part 1):** FSL-67 to FSL-74 (one switch, FSL-68; four refusals,
FSL-70 to FSL-73; one to measure, FSL-67, rule D; one kept, FSL-69, rule C; one message, FSL-74);
FLIRT also meets FSL-09, -11, -14, -21 and -66. No new **decide** entry.
**2026-11-01, FLIRT's replica (part 2):** FSL-67 decided (rule D measured, then C: kept in both
modes), FSL-75 to FSL-77 added (FSL-75 by rule A after the trial found FLIRT surviving the overflow on
an ordinary image, its single-voxel case by rule B; FSL-76 rule A; FSL-77 rule B); FSL-09, FSL-14 and
FSL-22 named by FLIRT's replica too. No new **decide** entry.
**2026-11-02, FLIRT's clean-room original (part 1):** no new entry (FSL-90 to FSL-95 unused); `flirt` and `convert_xfm` in `crates/larmorx-fsl` follow the replica's decisions for FSL-09, 11, 14, 21, 22, 66, 67, 68, 71, 72 and 75 (the rows say how). The summary rows FSL-07, 09, 22, 56, 72, 75, 78, 79 and 80 reworded to behaviour only, as the table's rule asks (they named FSL's routines; the clean-room implementer saw them in a search of the table).
**2026-11-02, FLIRT's spec answers (the spec writer):** FSL-90 (rule A), FSL-91 and FSL-92 (rule
B) and FSL-93 (rule A; `-basescale 0` refused in both modes) added, from the clean-room original's
two candidate refusals and two leads of the spec answers; each in FLIRT's replica with its
`reproduce` switch (FSL-93's a refusal: FLIRT never finishes) and in `specs/flirt.md` §11 for the
clean-room original's part 2. FSL-94 and FSL-95 unused. No new **decide** entry.
**2026-11-02, FLIRT's clean-room original (part 2):** FSL-111 (applyxfm4D's uint8 images read as
signed bytes; rule A), found by the clean-room original's black-box runs (relay 6), the register's first
FSL entry open to everyone (its own section, "FSL: black-box findings"); the replica's switch is still to
do. FSL-112 to FSL-115 unused. The clean-room original follows the replica's decisions for FSL-76, 78, 79,
81 and FSL-90 to FSL-93 too. No new **decide** entry.

**2026-11-02, FLIRT's replica (part 3):** FSL-78 (rule B), FSL-79, FSL-80 and FSL-81 (rule A)
added, each with its `reproduce` switch; FSL-75 named in applyxfm4D and in mcflirt's replica; FSL-09,
FSL-22 and FSL-68 cover applyxfm4D and midtrans too. No new **decide** entry.
**2026-11-02, FAST's replica:** FSL-96 to FSL-104 added: FSL-96 and FSL-97 (memory FAST never
writes: defined values in both modes, named), FSL-98 and FSL-103 (rule A), FSL-99 (rule B),
FSL-100 and FSL-101 (FAST aborts or crashes: the default segments; FSL-101's `reproduce` refined by
random testing's trial), FSL-102 (the shell), FSL-104 (out of bounds: refused); each with its
`reproduce` switch where FAST's behaviour is defined. Inside `-a`, FAST meets FLIRT's FSL-09 and
FSL-68 (FLIRT's replica). FSL-105 to FSL-110 unused. Kept as FAST's (rule C): the input is the last
word and parsing stops at the first word that is not an option, `-P` and `-A` without `-a` do
nothing, a missing input aborts; two rule-D candidates (the multi-channel initialisation and bias
field) wait for a measurement on real T1w and T2w pairs (next-steps). No new **decide** entry.
**2026-11-03, topup's replica:** FSL-116 to FSL-135 and FSL-141 to FSL-143 added (FSL-136 to
FSL-140 were FAST's clean-room part's, unused): FSL-116 (class b: the result depends on the
thread count; the one-thread result at any count, never reproduced); FSL-117 (rule D measured,
then A), FSL-118, FSL-119, FSL-122, FSL-132, FSL-133, FSL-142 and FSL-143 (rule A; FSL-143
measured), FSL-121, FSL-123, FSL-125, FSL-126 and FSL-135 (rule B), FSL-124 (refused in both
modes: FSL exhausts the memory), FSL-134 (rules A and B), FSL-120 (a message), FSL-141 (a 32-bit
overflow), each with its `reproduce` switch where FSL's behaviour is defined; FSL-127 to FSL-131
are defects of FSL's libraries (the warps, the spline interpolator, the sparse matrices) that
topup and applytopup never reach, translated once into `larmorx-nc-core` for the replicas to
come. FSL-132 has FSL-59's cause; mcflirt is the only other FSL replica that meets it. Kept as
FSL's (rule C): `--iout`'s mean written as `<iout>_mean` after the full name, a log file that
cannot be written skipped, `--rbmout` into a missing directory reported and run on (exit
status 0), two volumes with the same phase encoding run (the field set by the regularisation
alone), `--nthr` above the cores taken as the cores, negative as the hardware's count, 0 as
`FSL_NUM_THREADS` (else 1), `--miter=0` runs no iteration, a phase encoding along z refused by
FSL's own message; applytopup's `--invert` declared but not accepted, `-v` read but unused,
`--inindex` read as `atoi` reads it, coefficients without `_movpar.txt` reported and corrected
without movements, a `_movpar.txt` of 4 × 4 matrices ignored by `jac` and used by `lsr`, the
`vb` methods' printed counts of the first collection only, their first estimate from the
one-dimensional prior, their sum of the collections' restorations and their masking at the end.
No new **decide** entry.
**2026-11-03, the fslmaths and fslstats replica:** FSL-151 to FSL-189 added (the part's range
FSL-151 to FSL-190; FSL-190 unused) and GLIBC-07 (class d): FSL-151 to FSL-155, FSL-157, FSL-160,
FSL-162 to FSL-170, FSL-172, FSL-175, FSL-177, FSL-181 to FSL-183, FSL-185, FSL-188 and FSL-189
(rule A), FSL-159, FSL-161, FSL-171, FSL-174, FSL-176, FSL-178 to FSL-180 and FSL-186 (rule B),
FSL-156, FSL-158 and FSL-184 (crashes refused in both modes; FSL-158's defined abort reproduced),
FSL-173 (a read past a list that never changes the result: tested first in both modes, never
named), FSL-187 (rule D measured, then A; it reaches the robust range shared with BET and FLIRT,
whose records stayed identical), each with its `reproduce` switch where FSL's behaviour is
defined. FSL-75 (FLIRT's) reaches fslmaths' `-subsamp2` too. GLIBC-07: glibc 2.35's double
functions and `sincos` are not correctly rounded; correctly rounded by default, glibc's bits (the
FMA build's) with `reproduce` for `exp`, `log` and `pow`, correctly rounded in both modes for IBM's
six functions and `sincos` (gap: **reproduce**, by the `cbrtf` route when scheduled). Kept as FSL's
(rule C): uint16 written as int32 by `-odt input` (its values all fit), `-w`'s 3D answer, `-inm`
of an image of zeros (FSL's error and NaN), the off-centre kernel warnings, a `-kernel file` with
an infinite value (Armadillo's exception, both modes), `-Tar1`'s integer truncation, `-bptf`'s
weights' integer wrap beyond 46,341 volumes. The count paragraph above is the orchestrator's to
redo (`scripts/orchestration/register_counts.py`). No new **decide** entry.
**2026-11-03, the spec answers for topup, FAST and FLIRT (the spec writer):** FSL-201 (topup's
rotation derivatives with the movements estimated: rule D measured, then A), FSL-202 (FAST's
single-channel variance: rule D measured, then A; it changes the default outputs of fMRIPrep's
FAST call, toward the exactly computed statistics), FSL-203 (FAST and a NaN first voxel: rule A)
and FSL-204 (pointflirt without points crashes: refused in both modes) added, each in its replica
with its `reproduce` switch where FSL's behaviour is defined, and in `specs/topup.md`,
`specs/fast.md` and `specs/flirt.md` for the clean-room originals (gap **original** or
**reproduce** until their next parts). FSL-111, FSL-144, FSL-145 and FSL-146 corrected by default
in the replicas too (gap –; FSL-145's `reproduce` in the clean-room original to complete);
FSL-125's and FSL-134's behaviour and FSL-145's count stated precisely. Kept as FSL's (rule C):
topup's refit penalty between levels (the two wrap-around second differences, weight 0.005) and
applytopup `lsr`'s matrices on folded lines. FSL-205 to FSL-210 unused. The count paragraph above
is the orchestrator's to redo (`scripts/orchestration/register_counts.py`). No new **decide**
entry.
**2026-11-04, glibc's exact maths for `reproduce`, first half (the spec writer and replica
author):** no new entry. GLIBC-02 and GLIBC-03: glibc 2.35's functions from permissive code
(Arm's Optimized Routines: `sinf`, `cosf`, `sincosf`, `logf`, `expf`, `powf`, `exp`, `log`,
`pow`; fdlibm: `atanf`, `atan2f`) are one translation in `larmorx_core::math`, shared by the FSL
and AFNI replicas and open to the clean-room originals' `reproduce` (the user's decision of
2026-11-04), proved equal to glibc 2.35 bit for bit; no replica's result moved. GLIBC-07:
`specs/glibc-dbl.md` for `sin`, `cos` and `sincos`, with the black-box record of the seven IBM
functions; the user decided its table (from the definition) and that `tan`, `asin`, `acos` and
`atan` stay correctly rounded in both modes; the gap column's **reproduce** now names the second
half. The counts are unchanged. No new **decide** entry.
**2026-11-04, glibc's exact maths for `reproduce`, second half (the clean-room implementer):** no
new entry. GLIBC-07: `sin_glibc`, `cos_glibc`, `sincos_glibc` (clean-room, from
`specs/glibc-dbl.md`); every clean-room original's `reproduce` path the specs name wired to the
`*_glibc` functions; FAST's fMRIPrep calls and every single-channel case, 41 FLIRT cases (the
default registration among them), fslmaths' double functions and 3dTshift's weighted sinc now the
originals' bits in `reproduce`; GLIBC-07 named exactly in the pointwise programs only (the user's
decision); its description now names the single-precision functions FSL's and AFNI's programs
call; the gap column's **reproduce** names the replicas' step (b) only. The counts are unchanged.
No new **decide** entry.

## D13 gaps: what the next task switches to "correct by default"

The class (c) and (e) defects, and one class (a) read, that larmorx reproduced by default
before D13. For each: the larmorx code path the fix touches. Every fix needs, per the [porting
guide](../porting-guide.md) §8: the corrected default, a warning when the original's result
would have differed, the compatibility switch, a parity run with the switch (bit for bit as
today) and one with the default (the fix's effect reported), and re-recorded golden checksums
for the outputs that change ([validation/golden.md](../validation/golden.md), "Recording").
The proposed fix is in each entry; "(to confirm)" marks a fix whose intended behaviour the
upstream does not state.

**Status (2026-10-12).** The shared switch is in place (`upstream_defects=`,
`LARMORX_UPSTREAM_DEFECTS`, `larmorx_core::defects`; [api/upstream-defects.md](../api/upstream-defects.md)).
Done: fMRIPrep's libraries and SciPy (PIPE-03, PIPE-04, SCI-03; SCI-02 with part 1),
head-motion correction (every FSL entry below; FSL-02 measured, opt-in), the slice-timing
original (AFNI-01, -02, -03, -05, -07; AFNI-08 needs its trigger, see below), and (part 1,
2026-10-12) every ANTs and ITK entry below, with ANTS-06, ANTS-07, ANTS-19, ANTS-28, ANTS-29,
ANTS-47, ITK-08 and SCI-02. What each correction changed in the parity cases is in the
records' "D13 fix pass" lines ([ants-image-math.md](../validation/ants-image-math.md) and the
other ANTs records). Part 2b (2026-10-12) did the 3dTshift replica's switch
([afni-tshift-replica.md](../validation/afni-tshift-replica.md)), and (2026-10-12, completing
3dTshift, part 1) the replica's AFNI-16 default and the spec additions
(`specs/3dTshift.md` §6.1 to §6.5), and (part 2a) AFNI's global options and environment
variables in the replica, with AFNI-18, -19 and -22 (spec §7.1), and AFNI-23 corrected by
default (decided 2026-10-12). The clean-room original followed (completing 3dTshift, part 2b, 2026-10-12): `reproduce`
for AFNI-07 on oblique grids, AFNI-08, AFNI-11, AFNI-12, AFNI-16, AFNI-18, AFNI-19, AFNI-22 and
AFNI-23, AFNI-03's notice when the corrected times make the output a copy, and AFNI's global
options and variables (spec §6.1 to §6.5 and §7.1). AFNI-26's switch, found the same day,
followed in the replica and then in the clean-room original (2026-10-12): nothing is left for
3dTshift.

**Main package (`crates/`, `python/larmorx/`), ANTs and ITK** (done 2026-10-12):

| ID | Defect | Code path | fMRIPrep |
|---|---|---|---|
| ANTS-20 | `GetLargestComponent`: nothing kept → every voxel 1 | `larmorx_ants::image_math::components::largest_component` (CLI and `lx.ants.largest_component`) | sMRIPrep's brain extraction calls it 4 times |
| ANTS-38 | N4: a first-voxel minimum left out of the histogram | `larmorx_image::n4::sharpen` (range loop) | every N4, when triggered |
| ANTS-43 | DenoiseImage: Rician correction NaN → bias 0 | `larmorx_image::adaptive_denoising` (correction factor) | the denoised T1w, effect not measured |
| ANTS-12 | `TruncateImageIntensity`: histogram range `else if` | `larmorx_ants::image_math::intensity::truncate_image_intensity` | sMRIPrep's two truncations, when triggered |
| ANTS-19 (a) | `FillHoles` with `holeparam ≤ 1` reads outside the image | `larmorx_ants::image_math::morphology::fill_holes` (needs: what an outside neighbour counts as) | none (`FillHoles 2`) |
| ANTS-11 | `Neg`: range `else if` | `larmorx_ants::image_math::arithmetic::negative` | none |
| ANTS-08, 09, 10 | `/` keeps the previous result; `total`/`mean` running sums; `vtotal` zeros | `larmorx_ants::image_math::arithmetic` | none |
| ANTS-13 | `Normalize`: range from 0 and 1e9 | `larmorx_ants::image_math::intensity::normalize` | none |
| ANTS-14 | `G`: NaN kernel above ≈709 voxels² | `larmorx_image::discrete_gaussian` (Bessel kernel) | none |
| ANTS-25 | Otsu with a mask: range from `FLT_MIN`, `else if` | `larmorx_ants::threshold_image` (`threshold_image.rs:106`; CLI and `lx.ants.otsu_threshold`) | none |
| ANTS-39 | N4: 256 bins → 1024-point FFT | `larmorx_image::n4` (padded size, `n4.rs:157`) | none (200 bins) |
| ITK-01 | `Math::Floor` of tiny negatives | `larmorx_core::IndexFloor` in the 4D paths of `larmorx_ants::resample`, the field and sinc lookups | none seen |
| ITK-02 | extra dimensions read with an identity direction | `larmorx_ants::image::from_itk` (`image.rs:407`) | none seen |
| ITK-03 | float labels stop at 2^24 | `larmorx_ants::image_math::morphology::float_labels` | latent |
| ANTS-04 | ImageMath exits 0 after a failure | `larmorx_ants::cli::image_math` (dispatch, `OpError`) | hides failed steps |
| ANTS-27 | MultiplyImages: unreadable file → × 0 | `larmorx_ants::cli::multiply_images` | a missing file zeroes a mask silently |
| ANTS-36 | N4: unreadable mask becomes ones; `-r` without a mask | `larmorx_ants::cli::n4_bias_field_correction` | fMRIPrep passes `-r` without a mask |
| ANTS-35 | N4: options without brackets set nothing | `larmorx_ants::cli::n4_bias_field_correction` | none |
| ANTS-16 | `Laplacian` flag from the sigma argument | `larmorx_ants::cli::image_math::gaussian` | none (`1.5 1` gives the same) |
| ANTS-15 | `G`, SmoothImage: wrong number of sigmas | `larmorx_ants::cli::image_math::gaussian`, `larmorx_ants::cli::smooth_image` | none |
| ANTS-03 | names of 3 characters or fewer | `larmorx_ants::image` (`image.rs:384`, `:398`), the ImageMath writers (`output.len() > 3`) | none |
| ANTS-05 | ImageMath operand parsing | `larmorx_ants::cli::cstd::from_string_f32` | none |
| ANTS-24 | ThresholdImage mode names | `larmorx_ants::cli::threshold_image` | none |
| ANTS-30 | ResampleImage's seventh argument (designed: [api/ants-resample-image.md](../api/ants-resample-image.md), "The seventh argument") | `larmorx_ants::cli::resample_image` | none |
| ANTS-31 | ResampleImageBySpacing's arguments | `larmorx_ants::cli::resample_image_by_spacing` | none |
| ANTS-33 | antsApplyTransforms: `-u`, ignored interpolator parameters | `larmorx_ants::cli::apply_transforms`, `OutputType::from_name` | none |

**The decisions of 2026-10-23** (done 2026-10-24, the small-fixes part):

| ID | Defect | Code path | fMRIPrep |
|---|---|---|---|
| ANTS-17 | `ME` keeps other labels, `MO r 0` dilates the zeros | `larmorx_ants::image_math::morphology::morphological` | none |
| ANTS-22 | fractional `PadImage` | `larmorx_ants::image_math::morphology::pad_image` | none |
| ANTS-23 | `ExtractContours` labels truncated | `larmorx_ants::image_math::components::extract_contours` | none |
| ANTS-32 | ResampleImageBySpacing's sigma in mm, outside value | `larmorx_ants::resample_image_by_spacing` (`physical_sigma`, the outside value) | none |
| ANTS-40 | N4's zero and negative voxels in the fit | `larmorx_image::n4` (`nonpositive`, the included voxels) | every N4 with such voxels (16 of 25 calls) |
| ANTS-44 | DenoiseImage's bias outside the mask | `larmorx_image::adaptive_denoising` (`bias_written`) | none (no mask) |
| ANTS-116 | antsAI's patch orientation | `larmorx_ants::ai_blobs` (`Patches::correlation`) | none |
| AFNI-41, AFNI-48 | refused (rule B) | the GPL replicas' command lines (`larmorx-gpl-afni` `cli::automask`, `cli::unifize`) | none |

**The mcflirt replica** (`larmorx-nc`, merged 2026-10-25; its follow-up the same day found no new
defect of mcflirt: the panel's two differing calls and the random tests' 61 findings were the
replica's own, `atanf`'s `aT[0]` taken from fdlibm's comment and a missing FSL-08 notice for
`-meanvol`, both fixed): FSL-04 refused by default with the
switch; the new FSL-20 and FSL-21 refused by default (rule B), each with `reproduce`; it shares
the clean-room original's corrections of FSL-01, -03, -05 to -10, -13 and -14. FSL-65 and FSL-66 refused by default with
the switch since 2026-10-30, as in the clean-room original (FSL-21 now named in `reproduce` too).

**The BET replica** (`larmorx-nc`, built 2026-10-24, its FSL libraries joined to
`larmorx-nc-core` 2026-10-25, merged 2026-10-26): FSL-40 to FSL-58 from fsl-bet2 2111.8,
fsl-meshclass 2111.0 and FSL's image libraries ([fsl-bet.md](fsl-bet.md)), each settled by rules
A to D: corrected by default FSL-40, -43, -44, -45, -46, -47, -50, -51, -54, -56; refused by
default (rule B) FSL-42, -48, -53, -55; kept (rule C) FSL-49, -57; FSL-41 and FSL-52, where FSL
crashes on what it leaves undefined, refused by default with `reproduce` filling the undefined
part deterministically (D13's failure cases), as for FSL-43's crash class and FSL-58 (betsurf
with no voxel inside the brain surface, found by BET's first random tests, 2026-10-26). FSL-22
reproduced exactly in `reproduce` (the core's background value with libstdc++'s order, from the SGI
STL's introsort; 2026-10-26). The options `-S`, `-B`, `-A`, `-A2` with `standard_space_roi` and `fslroi` (2026-11-04):
FSL-211 to FSL-217, each with `reproduce`: corrected by default FSL-211, -212, -213, -215, -216
(its NaN and infinite values refused, rule B) and -217; stopped at the first failure (rule B)
FSL-214; FSL-63 named for `-B -s` too. BET's clean-room original is complete (2026-11-01) but
for these options, `standard_space_roi` and `fslroi` (the clean-room catch-up, from
`specs/bet.md` §5.3 and §5.4 and `specs/standard_space_roi.md`).

**The PRELUDE replica** (`larmorx-nc`, 2026-11-06; FSL 6.0.7.23's `prelude`, fsl-fugue 2603.0,
[fsl-prelude.md](fsl-prelude.md)): FSL-261 to FSL-272, each with `reproduce`: corrected by default
FSL-261, -262, -264, -265, -266, -268, -269 and -272 (rule D measured, then A); refused by default
(rule B) FSL-263, -270 and -271; FSL-267 (messages) kept. Where FSL's result depends on memory it
does not own (FSL-268's and FSL-269's sorts reaching outside the values) `reproduce` refuses, and
FSL-263's and FSL-265's undefined values are filled with zeros and named. The spec writer of the
same part found FSL-273 in applytopup (`--method=jac` with a field of other voxel sizes): the topup
replica corrects it by default. PRELUDE's clean-room original followed (2026-11-07, `crates/larmorx-fsl`, record
`fsl-prelude`): FSL-261 to FSL-272 the same by default as the replica's, `reproduce` FSL's.
**The 3dvolreg replica** (`crates/larmorx-afni-replica`, 2026-11-06 and 07; AFNI 26.3.05's
`3dvolreg`, [afni-volreg.md](afni-volreg.md)): AFNI-86 to AFNI-99 (AFNI-91 unused), each with
`reproduce`: corrected by default AFNI-86, -87, -90, -92, -93, -97, -98 and -99 (rule A); refused
by default AFNI-95 (rule B); refused in both modes AFNI-88, -89, -94 and -96 (crashes, an endless
loop, a null pointer; AFNI's messages first where it prints them). AFNI-97's `reproduce` stops where
AFNI crashes. Kept in both modes and documented, without an ID (rule C): the blur's row-end mirrors
(measured, rule D: at most 1.5e-5° and 1.1e-5 mm), `-twopass`'s first-pass weight built from the
base and the first volume even when they are one, the nearest-neighbour shift's floor, the help's
`-maxite 66` and `AFNI_ROTA_ZPAD`, `-maxdisp1D -`'s `-_delt` file. The AFNI tools' shared entries
apply as in 3dTshift (AFNI-01 on `-tshift`'s path, -11, -12, -18, -21, -26; GLIBC-07). 3dvolreg's
clean-room original (`crates/larmorx-afni`, 2026-11-08, from `specs/3dvolreg.md` and black-box runs of
AFNI and the replica; [afni-volreg-clean-room.md](afni-volreg-clean-room.md)) handles every one as the
replica does (the same defaults, `reproduce` and refusals), and the shared entries as 3dTshift's
original; its random-testing
trial met AFNI-97 on AFNI's runaway Fourier first passes (small uint8 or int16 series with `-Fourier
-twopass`). No new defect was found (AFNI-100 to AFNI-110 unused).
**The sdcflows port** (`crates/larmorx-sdcflows`, `lx.sdcflows`, 2026-11-08; sdcflows 2.17.1,
[sdcflows-fieldmap.md](sdcflows-fieldmap.md)): SDC-01 to SDC-11 (SDC-12 to SDC-30 unused), each
with `reproduce` (sdcflows' result bit for bit): corrected by default SDC-01, -02 and -07 (rule D
measured, then A), SDC-05, -06, -08, -10 and -11 (rule A); a clear error by default SDC-04 and
SDC-09 (rule B); SDC-03 (rule A) with the FreeSurfer part, whose `mri_robust_register` its branch
runs (gap **switch**). Kept and documented, without an ID (rule C): `CheckB0Units`' rad/s map
re-quantised into the input's stored type by nibabel's writer, the header's zooms against the
affine's (equal on every oracle field map); PIPE-14 (`apply`'s head-motion transforms ignored with
sdcflows' own warning) kept too. No numpy, SciPy, scikit-learn or OpenBLAS defect was found on
these paths.
**The t2smap replica** (`crates-gpl/larmorx-gpl-tedana`, the `larmorx-gpl` program, `lx.tedana.t2smap`,
2026-11-08; tedana 26.0.3, [tedana-t2smap.md](tedana-t2smap.md), restricted): TED-01 to TED-18
(TED-19 to TED-30 unused), each with `reproduce` (tedana's result, messages and exit status bit for
bit) but TED-06: corrected by default TED-01, TED-05, TED-07, TED-08, TED-09, TED-14, TED-17 and
TED-18 (rule A), TED-15 (rule A; a one-volume series rule B); a clear error by default TED-02,
TED-03, TED-04, TED-10 to TED-13 and TED-16 (rule B); TED-06 (rule D measured, then C: kept and
documented, no switch). TED-05: tedana 26's full T2* map is no longer capped, without a reason in
its history (ME-ICA/tedana#1290; tedana 25.0.1, fMRIPrep 25.2.6's, capped it): rule A. Library
entries: NP-03 (numpy's float32 `log` kernel; switch and notice), NP-04 (numpy's AVX-512 `exp` and
`log`; a reference choice, no switch) and GLIBC-07's numpy and SciPy uses (switch and notice). Kept
as tedana's, not defects: `--debug`'s help promising a TSV log file, the dropout mask appended twice,
RepLGR lines that go nowhere (the findings).
**t2smap's clean-room original** (`crates/larmorx-tedana`, `lx.tedana.t2smap(implementation="clean-room")`,
2026-11-11 and 12; [tedana-t2smap-clean-room.md](tedana-t2smap-clean-room.md)): every TED entry as the replica
(the same defaults and notices, `larmorx_core::defects`), each with `reproduce` giving tedana's files,
messages and exit status (the fitted numbers within `specs/t2smap.md` §17.3, its own solvers; tedana's bits
at TED-46's voxels). New, found by its black-box probe and random testing and corrected by both
implementations (the replica from 2026-11-12): TED-31 (rule B) and TED-46 (rule A; in the curve fit rule D
measured, then A); TED-32 to TED-45 and TED-47 to TED-55 unused. TED-01's default narrowed to the NaN means
(tedana sorts an infinite one). The main package's own `topup` settings found no FSL defect (FSL-280 to
FSL-289 unused).
**The field maps' part B** (`lx.sdcflows`, `lx.niworkflows`, `lx.ndimage`, `lx.skimage`, `lx.bids`,
larmorprepx's field-map stages and `larmorx sdcflows sdcflows`, 2026-11-09 and 10; sdcflows 2.17.1 with
2.15.2's estimator search, niworkflows 1.15.4, nipype 1.12.0, pybids 0.22.0, scikit-image 0.26.0, SciPy
1.18.1 and fMRIPrep 25.2.7's field-map steps; [sdcflows-estimation.md](sdcflows-estimation.md),
[scipy-ndimage-filters.md](scipy-ndimage-filters.md)): SDC-12 to SDC-46, PIPE-18 to PIPE-40, SCI-06 to
SCI-32 and SKI-01 to SKI-04 (89 entries; SDC-47 to SDC-55, SCI-33 to SCI-40, NP-05 to NP-08 and NIB-05
to NIB-08 unused), 61 with `reproduce` (the original's result, messages and exit status bit for bit;
`larmorx_core::defects`): corrected by default PIPE-18, PIPE-21, PIPE-23, PIPE-24, PIPE-25, PIPE-27, PIPE-30, PIPE-32, PIPE-37, PIPE-40, SCI-09, SCI-10, SCI-13, SCI-14, SCI-15, SCI-18, SCI-21, SCI-22, SCI-23, SCI-25, SCI-26, SCI-27, SCI-29, SCI-30, SCI-31, SDC-12, SDC-16, SDC-17, SDC-20, SDC-21, SDC-24, SDC-30, SDC-31, SDC-32, SDC-35, SDC-36, SDC-45, SDC-46, SKI-01, SKI-02, SKI-03 and SKI-04 (rule A); a clear error by
default PIPE-19, PIPE-28, PIPE-31, PIPE-33, PIPE-34, SCI-06, SCI-11, SCI-28, SDC-14, SDC-22, SDC-26, SDC-29, SDC-33, SDC-37 and SDC-38 (rule B); kept and documented PIPE-22, PIPE-38, SCI-12, SDC-13, SDC-15, SDC-18, SDC-25 and SDC-39 (rule C, SDC-13 and SDC-39 measured
first); undefined conversions clamped with a warning (D13's rule) SDC-27, SDC-28 and PIPE-29; never
reproduced (nondeterminism or memory never written: D13) SDC-19, SDC-34, PIPE-26, PIPE-39, SCI-07,
SCI-08, SCI-16 and SCI-32; fixed upstream and followed SCI-17 and SCI-24; messages kept SCI-19,
SCI-20, SDC-43 and SDC-44. Open: PIPE-35 (rule D: measured with the anatomical brain extraction's
port), the switches of SDC-23 (with AFNI's `3dQwarp`), SDC-42 (with larmorprepx's reports) and PIPE-36
(with larmorprepx's BOLD stages). Upstream (`docs/upstream-reports/`, drafts not yet filed): reports for
SDC-45, PIPE-36, SCI-21 (with SCI-22 and SCI-23) and SCI-25, comments for the open issues sdcflows#455
(PIPE-32, SDC-36) and SciPy#24502 (SCI-29); PIPE-37 is fixed on pybids' master (#1273, not yet released),
SCI-26 on SciPy's main (#25646, for 2.0.0).

**The confounds' part** (`lx.confounds`, the confound steps of `lx.niworkflows`, `lx.nipype` and `larmorx nipype run`, larmorprepx's `bold_confounds`, `crates/larmorx-confounds`, and numpy's and SciPy's linear algebra and FFTs in `larmorx_transform::openblas`, `numpy_linalg` and `larmorx_core::numpy`, 2026-11-11 to 13; fMRIPrep 25.2.7 (25.2.6 for the step), nipype 1.12.0, niworkflows 1.15.4, nitime 0.12.1, nipy 0.6.1, pandas 3.0.6 (2.2.3), numpy 2.5.4 (2.3.5, 2.2.6) and SciPy 1.18.1 (1.15.3) with their OpenBLAS and LAPACK; [confounds-workflow.md](confounds-workflow.md) and the files it links): PIPE-41 to PIPE-83, PD-01 to PD-03, NP-09, NP-10 and SCI-41 (49 entries; PIPE-84 to PIPE-90, PD-04 to PD-10, NP-11 to NP-20 and SCI-42 to SCI-55 unused), 41 with `reproduce` (the original's result, messages and exit status bit for bit; `larmorx_core::defects`): corrected by default PIPE-41, PIPE-44, PIPE-45, PIPE-46, PIPE-50, PIPE-51, PIPE-52, PIPE-55, PIPE-56, PIPE-59, PIPE-60, PIPE-61, PIPE-63, PIPE-64, PIPE-66, PIPE-67, PIPE-68, PIPE-70, PIPE-71, PIPE-73, PIPE-80, PIPE-81, PIPE-82, PD-01, PD-02 and PD-03 (rule A) and PIPE-47 (rule D measured, then A); a clear error by default PIPE-53, PIPE-57, PIPE-58, PIPE-62, PIPE-69, PIPE-72, PIPE-75, PIPE-77, PIPE-78 and SCI-41 (rule B), PIPE-54 and PIPE-65 (rule B, rule A for a float count and for the rest of a term); undefined conversions clamped with a notice (D13's rule) PIPE-74 and PIPE-76; one order in both modes (nondeterminism, never reproduced) PIPE-43; kept and documented PIPE-48, PIPE-49 and PIPE-83 (rule C, no switch); never reproduced NP-09 (a crash: larmorx blocks the products' depth by 256) and NP-10 (rule B in both modes: a hang, and garbage from the same undefined input class). Open: PIPE-79 (rule D: measured on fMRIPrep runs with FreeSurfer), PIPE-42 (with larmorprepx's reports), PIPE-57's `reproduce` of a float32 series (numpy's `sgesdd`). The libraries' existing entries: GLIBC-07 (numpy's float64 `cos` in nipype's cosine basis, nipy's `sin` and `cos`, niworkflows' powers, `exp`: correctly rounded by default, glibc's with `reproduce`; SciPy's `atan2` and `hypot` correctly rounded in both modes, `atan2` a D13 gap until a clean-room `atan2_glibc` (15 of 22,293 rotation cells of the 36 real files), `hypot` none (no real cell)), NP-04 (numpy's AVX-512 `power` too), PIPE-23 (nipype's own `NonSteadyStateDetector` too) and PIPE-08 (the motion parameters ported; fMRIPrep's centre kept in both modes, decided with larmorprepx). Found on the way and corrected: larmorx's own `DBDSQR` tolerance (`TOLMUL`, now 2^6.625 correctly rounded) in the field maps' `numpy_linalg` code; every record it reaches re-made from one clean commit, no result changed ([confounds-workflow.md](confounds-workflow.md)). Upstream: no report drafted yet (a follow-up).

**Random testing's gaps** (2026-10-25, open; found by differential random testing,
[validation/difftest.md](../validation/difftest.md); every default is already correct, these are
switches and notices still to add):

| ID | Defect | Code path | fMRIPrep |
|---|---|---|---|
| ANTS-161 | ResampleImage's Gaussian sigma or alpha ≤ 0 (`reproduce`: ANTs' NaN image, vnl's messages) | `larmorx_ants::cli::resample_image` | none |
| ITK-01 | the notice in antsRegistration's displacement-field lookups (each lookup's floor counts are dropped) | `larmorx_registration::field::FieldXfm` | none |
| ITK-95 | GO/GC/GD/GE on a first axis of one voxel, at radius 0 and above (`reproduce` and the notice) | `larmorx_image::morphology` (ITK's moving histogram) | none |
| ITK-96 | antsRegistration's part-written inverse composite when a displacement field has no inverse (`reproduce`) | `larmorx_ants::cli::registration` (the writer, `larmorx_io::itk_hdf5`, already reproduces ITK-15's file) | none |
| ITK-97 | the time-varying velocity-field stages: not named (their metrics drop such points in both modes; their sampling is clock-seeded, ANTS-82) | `larmorx_registration::time_varying` | none |
| ITK-98 | the notice in antsRegistration's warped outputs and the N-D resampler (both use the repeated mirror) | `larmorx_registration::resample` | none |
| ANTS-51 | a velocity field written under a `.mat` name in `reproduce` (ANTs writes the velocity lattice) | `larmorx_ants::cli::registration` (`write_one_transform`) | none |

**Main package, fMRIPrep's libraries and SciPy** (done 2026-10-11):

| ID | Defect | Code path | fMRIPrep |
|---|---|---|---|
| PIPE-03 | `ResampleSeries`' Jacobian along the wrong target axis | `larmorx_transform::resample_series` (Jacobian), `lx.transforms.resample_series` | PEPOLAR field maps (Jacobian on by default), T1w and standard spaces |
| PIPE-04 | `.h5` composites read in name order | `python/larmorx/transforms/chain.py:348` (`lx.transforms.load_transforms`) | latent (11+ transforms) |
| SCI-03 | `reflect`/`grid-mirror` splines do not interpolate | `larmorx_interp::ndimage::splines` (`lx.ndimage`) | fixed upstream in SciPy 1.18 (2026-10-29) |

**Head-motion correction, clean-room original (`crates/larmorx-mri`; fixes need only the
spec, which describes each behaviour)** (done 2026-10-11; FSL-09's reproduced conversion wraps
around beyond the type's range, as mcflirt does on x86-64, observed and added to
`specs/mcflirt.md` §9.4):

| ID | Defect | Code path | fMRIPrep |
|---|---|---|---|
| FSL-01 | last volume not initialised from the previous one | `larmorx_mri::hmc::estimate::chains` | every run's last volume |
| FSL-14 | one NaN voxel makes the matrix NaN | the centre of mass, `larmorx_mri::hmc::rigid` | rare |
| FSL-03 | in-plane mode pads the first stage's reference twice | `larmorx_mri::hmc::estimate` (`estimate.rs:336`) | none |
| FSL-08 | `-stats`: end slices 0; output names | `larmorx_mri::hmc::stats::temporal`, `larmorx_mri::cli::hmc::write_outputs` | none |
| FSL-09 | output types: int8 → uint8, truncation | `larmorx_mri::hmc::image::output_type` and the conversion after it | none |
| FSL-10 | units forced to mm and s | `larmorx_mri::hmc::image` (`image.rs:315`) | ms-unit inputs |
| FSL-05, 06, 07 | ignored options, unknown costs, `atoi` | `larmorx_mri::cli::hmc` (option parsing) | none |
| FSL-13 | `.mat` directory without `-mats` | `larmorx_mri::cli::hmc::write_outputs` | none |

**Slice-timing correction, both implementations** (the clean-room original in
`crates/larmorx-afni`, the replica in `crates-gpl/larmorx-gpl-afni`; the replica's defaults
must change with the original's, see "Decisions" item 3). The original is done
(2026-10-11): AFNI-02's and AFNI-07's observable behaviour was settled by black-box runs and
added to `specs/3dTshift.md` §6; AFNI-08's was not found (no input tried, among more than 500
black-box runs, made 3dTshift write `slice_end` 0), so the original writes `nz − 1` in every
case and has no switch for it until the spec describes the trigger (it does since
2026-10-12, §6.2). The replica is done too
(2026-10-12): every entry below corrected by default, `reproduce` giving AFNI's output bytes,
AFNI-08's trigger found in the source (a "copy of the input" that keeps slice times all within
3 ms of 0, e.g. header slice code 1 with a 0.5 ms duration and a 1 ms TR) and confirmed with
the oracle, and AFNI-11 and AFNI-12 given a switch:

| ID | Defect | Code path | fMRIPrep |
|---|---|---|---|
| AFNI-01 | negative `scl_slope` | original: `larmorx_afni::dataset` (reading and storing back), its warning; the replica's dataset reader and writer; `lx.afni.tshift`'s warning | rare |
| AFNI-05 | `-no_detrend` voxel pairs | none since AFNI 26.3.05 (both modes de-mean every voxel): original `larmorx_afni::tshift`; the replica | none |
| AFNI-03 | header slice code 2 | none since AFNI 26.3.05 (both modes read code 2 as NIfTI defines it): original `larmorx_afni::timing::header_timing`; the replica's header reader | none (fMRIPrep passes `-tpattern`) |
| AFNI-02 | float32 with slope and intercept scaled twice | replica: its dataset reader (fix by default). Original: already scales once; it needs the warning and the switch, so the spec writer first adds the behaviour to `specs/3dTshift.md` §6 | rare |
| AFNI-07 | metre or micron units | replica: its writer (fix by default). Original: already converts; needs the switch, after a spec addition (§6) | rare |
| AFNI-08 | all-zero slice-time list | the replica's writer; the original's (`larmorx_afni::timing::copy_slice_fields`, 2026-10-12) | none |
| AFNI-11, AFNI-12 | existing output; refused names | the replica's command line (switch); the original's (`larmorx_afni::cli::tshift`, `larmorx_afni::output`, 2026-10-12) | paths with blanks |
| AFNI-16 | a nearly plumb matrix written plumb | the replica's writer (default changed 2026-10-12); the original's (`larmorx_afni::geometry`, 2026-10-12) | slightly oblique inputs |
| AFNI-18, AFNI-19, AFNI-22 | an input name with a blank; `AFNI_ALLOW_MILLISECONDS`; `-D` values | the replica's input opening, writer and global options (2026-10-12); the original's (`larmorx_afni::input`, `larmorx_afni::settings`, `larmorx_afni::cli::tshift`, 2026-10-12) | paths with blanks |
| AFNI-23 | `AFNI_NIFTI_SCALE=NO` drops the intercept | the replica's reader, writer and `-rlt` path (2026-10-12); the original's (`larmorx_afni::dataset::intercept_plan`, 2026-10-12) | none |
| AFNI-26 | a failed write exits 0 | the replica's command line (2026-10-12); the original's (`larmorx_afni::output::cannot_open`, `larmorx_afni::cli::tshift`, 2026-10-12): `reproduce` prints the NIfTI library's message, `-verbose`'s line, writes nothing and exits 0 (spec §7.1, "A failed write"; parity cases `errors/missing-directory*`, rejected by both with AFNI's exit status and messages in both records) | none |

### Decisions needed before switching

**Decided by the user on 2026-10-11** (decision log, "D13's details"):
- Item 1, undefined conversions: **clamp and warn by default**; the compatibility switch
  reproduces x86-64's wraparound. **Done 2026-10-12** (ANTS-06, SCI-02).
- Item 3, replicas: **the same corrected default as the originals**; the compatibility switch
  must give **exactly the original program's result**.
- Item 4, FSL-02: **measure first** (against mcflirt's band and the synthetic ground truth),
  then decide between fixing by default and keeping it opt-in. **Measured 2026-10-11**
  ([mri-hmc-normcorr-count.md](../validation/mri-hmc-normcorr-count.md)): the corrected count
  moves the matrices by about mcflirt's own variability (0.014 to 0.033 mm at the 95th
  percentile on 19 real runs; band 0.016 to 0.10 mm; 24 of 28 band runs within the band) and
  is not more accurate on the synthetic ground truth (better on 5 of 8 series, worse on 3, by
  0.001 to 0.16 mm). **Decided by the user (2026-10-11): it stays opt-in** (`normcorr_count="weights"`); mcflirt's count remains the default.
- Item 5, refusals: **a switch for these too.** Where the original's output is deterministic
  (e.g. a one-voxel image with infinite spacing), the switch reproduces it exactly. Where it
  depends on memory contents and changes from run to run (an unfilled buffer, an out-of-bounds
  read), no program can reproduce it, not even the original. There the switch reproduces
  everything defined (exit code, files, headers), fills the undefined part deterministically
  and warns that it does. **Done 2026-10-12** for the ANTs and ITK entries: ANTS-29 and ITK-08
  exactly; ANTS-07, ANTS-19 and ANTS-28 with the undefined reads or buffer as 0 (their parity
  cases compare everything but the values). ANTS-02 and ANTS-26 (crashes and a hang) and
  ResampleImage's wrong-length spacing list (an abort after an uninitialised read) define
  nothing beyond the failure: exit 1 in both modes. **Done 2026-10-12** for the 3dTshift
  replica's AFNI-11 and AFNI-12 (AFNI's result with its environment variables unset); the
  clean-room original's switches for them wait for a spec addition.
- Items 2, 6 and 7, defaults until decided otherwise: questionable behaviours stay faithful
  and documented until evidence shows a bug; pipeline choices are made with larmorprepx;
  ResampleImage's corrected command line is designed by the implementer and reviewed. Item 7's
  design (2026-10-12, to review): [api/ants-resample-image.md](../api/ants-resample-image.md),
  "The seventh argument".
   Decided by the rules of 2026-10-23 and done the same day: ANTS-17, ANTS-22, ANTS-23,
   ANTS-32, ANTS-44 corrected (rule A); ANTS-40 measured and corrected (D, then A); ITK-06
   measured and kept (D, then C).

The original proposals, for the record:

1. **Undefined conversions** (ANTS-06, SCI-02). On 2026-10-09 larmorx decided that its
   command lines reproduce ANTs on x86-64 where C++ is undefined (an out-of-range `-u` cast
   wraps through int32), as fMRIPrep users see. D13 says undefined behaviour is never
   reproduced. Proposal: the default saturates (as `lx.ants.apply_transforms(dtype=...)`
   already does) and warns; the compatibility switch keeps the x86-64 answers.
2. **Questionable behaviours (c?)**: is each a bug? ANTS-17, ANTS-22, ANTS-23, ANTS-32,
   ANTS-40, ANTS-44, ITK-06, PIPE-05, PIPE-07, AFNI-06 (decided 2026-10-12: kept, class f),
   AFNI-23 (decided 2026-10-12: a defect, corrected by default), FSL-15, FSL-18. ANTS-40 (N4's
   non-positive log values) and PIPE-05 (no displacement beyond the field) change every run
   they touch, so a fix would move many results. Added by A4 part 3 (2026-10-17): ANTS-54
   (antsAffineInitializer ignores its local-search argument: honouring it would change
   niworkflows' initialization, which passes 10 where ANTs runs 20) and ITK-21 (the learning
   rate carried from one start point to the next in antsAffineInitializer); both decided by
   the user on 2026-10-17 (defects, corrected by default with a switch) and done the same day.
   Added by A4 part 4 (2026-10-18), all in antsRegistration's point-set metrics, which
   fMRIPrep does not use: ANTS-67 (IGDM's `kNeighborhood` and `gradientSigma` ignored), ANTS-68
   (IGDM's derivative without the `1/σ²` factors), ANTS-70 (IGDM's distance sigma, the standard
   deviation of the nearest distances, 0 for identical point sets), ITK-24 (JHCT's total
   number of points without the fixed ones) and ITK-29 (the Parzen kernel sigma used as a
   variance). Each changes results wherever the metric is used; none is reached by fMRIPrep.
   All five decided by the user on 2026-10-21 (defects, corrected by default with a switch),
   with ANTS-78 and ITK-35, and done by A5 part 3 (2026-10-22).
3. **D13 for replicas.** `implementation="auto"` runs the replica whenever it is installed. If
   only the original fixed a defect, installing `larmorx[exact]` would bring it back. This
   register reads D13 as: both implementations have the same corrected default, and the
   replica's bit-exactness is what its compatibility switch keeps. To confirm.
4. **FSL-02** (mcflirt's inflated weight count): a clear bug, but fixing it changes the cost of
   every run, with an effect not yet measured against mcflirt's band. Proposal: measure first,
   then decide between D13 (fix) and keeping it as mcflirt's algorithm (D11 territory).
5. **Refusals or fixes without a switch.** Where the original's result is an empty file, a
   failure, garbage or lost data, larmorx refuses or does the right thing, and parity lists an
   expected divergence: ANTS-29, ITK-08, NIB-01, NIB-02, NIB-03, AFNI-11, AFNI-12 (FSL-11 has its
   switch: `reproduce` gives FSL's message and stops where FSL does, for every FSL tool since
   2026-11-11). D13 asks for a switch for every class (c) and (e) defect; proposed: none for these.
6. **Pipeline-level choices for larmorprepx** (not tool code): PIPE-01 (the BOLD reference's
   N4 with the intended shrink factor 2, or the factor 4 fMRIPrep really uses) and PIPE-08
   (motion parameters about mcflirt's centre or fMRIPrep's).
7. **ANTS-30** (ResampleImage's seventh argument): the upstream documents no position for the
   interpolator's parameter, so the corrected command line needs a design.

### Also pending, not D13

- **ANTS-41, rule 8 (decided and done 2026-10-11):** N4 follows the C++ source, not the
  GCC 11 build; the ANTs oracle is rebuilt by a fixed compiler and every ANTs suite is re-run
  against it; the N4 record and golden checksums changed.
- **`antsApplyTransforms --float 1` in single precision** (decided 2026-10-11, before A4):
  larmorx's own difference, not an upstream defect ([validation/fmriprep-stages.md](../validation/fmriprep-stages.md),
  stage A11).

## ANTs and ITK

ANTs v2.6.5 and ITK v5.4.5 unless stated. Details in [ants-cli.md](ants-cli.md),
[ants-image-programs.md](ants-image-programs.md), [ants-gaussian-filters.md](ants-gaussian-filters.md),
[ants-morphology.md](ants-morphology.md), [ants-n4.md](ants-n4.md), [ants-denoise.md](ants-denoise.md),
[itk-nifti.md](itk-nifti.md), [itk-resampling.md](itk-resampling.md),
[fmriprep-oracle.md](fmriprep-oracle.md).

### ANTS-01 Parser rejections — (e)
- **What:** brackets are rewritten only at the ends of a word (`Gaussian(1x2x3,2)` is
  rejected); short options take two characters (`-tf` is the long option `tf`); `Convert<T>`
  is strict (`-s 2.5`, `-r true`, `-d 3d` abort); DenoiseImage's `-r [2]` reads the option's
  empty name and exits 1.
- **Evidence:** read: `antsCommandLineParser.cxx:201`, `antsCommandLineOption.cxx:42,64`;
  verified (N4, DenoiseImage).
- **fMRIPrep:** none; nipype's command lines parse.
- **larmorx:** the same rejections, with a reason and exit 1 where ANTs aborts.
- **D13 / gap:** the results never change, only what is accepted. No gap.

### ANTS-02 Crashes on missing files and arguments — (a)
- **What:** ImageMath, N4 and DenoiseImage dereference a null image when the input is missing
  (SIGSEGV), and so does antsRegistration when a metric's image is missing (after
  "All_Command_lines_OK"); MultiplyImages without its first file or output name aborts (`throw;`); PadImage
  without its pad and ReplaceVoxelValue without its value pass a null pointer to `atof`;
  SmoothImage without an output name, `std::stoi`/`std::stof` of text, ITK exceptions outside
  a `try` (`ThresholdAtMean` above the maximum, `RescaleImage` reversed), a morphology radius
  of −1 (`std::bad_alloc`) and a `PadImage` to zero or negative size all abort.
- **Evidence:** verified: every "rejected by both" table in the ANTs records.
- **fMRIPrep:** none.
- **larmorx:** exit 1 with a message that says what ANTs would have done.
- **D13 / gap:** never reproduced. No gap.

### ANTS-03 Short file names are not read or written — (e)
- **What:** `ReadImage` fails silently for names shorter than 3 characters, `WriteImage`
  writes nothing for them, and ImageMath writes only names longer than 3 characters; the
  program exits 0.
- **Evidence:** read: `Utilities/ReadWriteData.h:204,227,526`, `ImageMath_Templates.hxx:5755,8281`.
- **fMRIPrep:** none (nipype's names are long).
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): any non-empty name is read and written
  (`larmorx_ants::image::{read_with, write_with}`, ImageMath's `Context::write_if_long`,
  `PadImage`); the warning comes when such a file was read or written. `reproduce` skips them
  as ANTs does (and exits 1 where ANTs' `PadImage` crashes on the null image).
- **D13 / gap:** done. No gap.

### ANTS-04 ImageMath exits 0 after a failed operation — (e)
- **What:** the dispatch tables return `EXIT_SUCCESS` whatever the operation returned, so an
  operation that prints an error and writes nothing still exits 0 (`Mattes` and
  `ComponentToVector` excepted).
- **Evidence:** read: `ImageMath_Templates.hxx:14892-15435`; verified.
- **fMRIPrep:** a failed ImageMath step goes unnoticed until a later node misses its file.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): exit 1 after an operation that reports a failure and writes
  nothing (`larmorx_ants::cli::image_math`, `OpError::Reported`); `reproduce` exits 0. None of
  the operations ported so far reports one (their failures are ANTS-02 crashes, exit 1 in both
  modes), so the switch waits for the operations that do.
- **D13 / gap:** done. No gap.

### ANTS-05 ImageMath's operand parsing — (e)
- **What:** `from_string<float>` decides between a number and an image: `7 ` (trailing space)
  is an image, `1e` and `-` are the number 0, `1e40` is `FLT_MAX`, and no operand at all is
  the number 1.
- **Evidence:** read: `ImageMath_Templates.hxx:212` (libstdc++'s `num_get`); validated
  (`arithmetic/operand-*`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12) (`larmorx_ants::cli::image_math::arithmetic`,
  `cstd::strict_f32`): an operand that is exactly a decimal number is a number, a malformed or
  out-of-range one (`1e`, `-`, `1e40`) is an error, anything else an image (`7 ` with a blank
  stays a file name, as in ANTs); no operand is an error except for `abs`, `exp`, `total`,
  `mean` and `vtotal`, where ANTs' implicit 1 means the image alone. The warning comes where
  ANTs' reading differs.
- **D13 / gap:** done. No gap.

### ANTS-06 Out-of-range conversions to integers — (a)
- **What:** C++ leaves the conversion of an out-of-range or NaN floating value to an integer
  undefined; ANTs on x86-64 answers with `cvttsd2si`'s wrap, ARM builds saturate:
  - antsApplyTransforms `-u uchar` turns 400.7 into 144 and −3.7 into 253;
  - ResampleImage's `unsigned int` pixels turn −1 into 4294967295;
  - DenoiseImage's mask, read as `unsigned char`, turns 256 into 0 and −1 into 255;
  - ExtractContours turns a negative value into a label near 2^64.
  (Truncating in-range values, e.g. a mask of 0.999 read as 0, is defined C++ and not part of
  this entry.)
- **Evidence:** verified on x86-64 (`-u uchar`, `-u char`); validated (ResampleImage
  `pixel-type/*`, DenoiseImage masks, `extract-contours`).
- **fMRIPrep:** none seen; ANTs' results differ between x86-64 and ARM machines here.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12), as decided (Decisions, item 1): out-of-range values clamp to
  the type's range and NaN becomes 0, with a warning that counts them, in every conversion
  above (`larmorx_ants::image::convert_voxels` for the readers, `cli::apply_transforms::cast_output`
  and `lx.ants.apply_transforms(dtype=...)`, ResampleImage's sizes, `extract_contours`);
  `reproduce` gives x86-64's wrap on every platform. A negative morphology radius stays an
  error in both modes (it is a parameter, and ANTs aborts on it).
- **D13 / gap:** done. No gap.

### ANTS-07 A smaller operand image is read out of bounds — (a)
- **What:** ImageMath's voxel-wise operations read the second image at the first image's
  indices with its own strides; a smaller second image is read past its end. (Its geometry is
  ignored even when it is larger.)
- **Evidence:** read: `ImageMath_Templates.hxx:5583-5762`; validated (`arithmetic/larger-operand`).
- **fMRIPrep:** none.
- **larmorx:** a larger operand as ANTs; a smaller one is an error by default. `reproduce`
  (Decisions, item 5) reads it as ANTs does, at the first image's indices with the second's
  strides, where the reads stay inside its buffer, and takes the reads beyond it as 0, with a
  warning that counts them (`larmorx_ants::image_math::arithmetic::operand_values`).
- **D13 / gap:** done (2026-10-12). No gap.

### ANTS-08 ImageMath `/` keeps the previous voxel's result — (c)
- **What:** the quotient is computed only where the divisor is positive; every other voxel
  gets the previous voxel's result (0 before the first division), because the result variable
  is not reset.
- **Evidence:** read: `ImageMath_Templates.hxx:5583-5762`; validated (`arithmetic//-*`).
- **fMRIPrep:** none (not used).
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): the quotient wherever the divisor is not 0, 0 where it is
  (`larmorx_ants::image_math::arithmetic`, the command line and `lx.ants.image_arithmetic`);
  the warning counts the voxels that change.
- **D13 / gap:** done. No gap.

### ANTS-09 ImageMath `total` and `mean` write running sums — (c)
- **What:** the printed total and mean are right, but every voxel of the written image holds
  the running sum at that voxel.
- **Evidence:** read: `ImageMath_Templates.hxx:5583-5762`; validated.
- **fMRIPrep:** none.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): every voxel holds the printed value, the total or the mean
  (`larmorx_ants::image_math::arithmetic`).
- **D13 / gap:** done. No gap.

### ANTS-10 ImageMath `vtotal` writes zeros — (c)
- **What:** `vtotal` is dispatched to the arithmetic function, which has no branch for it: the
  output is all zeros, exit 0.
- **Evidence:** read; validated.
- **fMRIPrep:** none.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): an error (exit 1); `reproduce` writes the zeros.
- **D13 / gap:** done. No gap.

### ANTS-11 ImageMath `Neg` misses the range — (c)
- **What:** the range is found with `if (v > max) max = v; else if (v < min) min = v;` from
  ∓1e12: a voxel that raises the maximum is never compared with the minimum. In an image whose
  values increase in memory order the minimum stays 1e12 and the result (`max − v`) carries
  errors of about 1e-4.
- **Evidence:** read: `ImageMath_Templates.hxx:7495`; validated.
- **fMRIPrep:** none.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): the true range (`larmorx_ants::image_math::arithmetic::negative`);
  the warning comes when ANTs' range differs.
- **D13 / gap:** done. No gap.

### ANTS-12 `TruncateImageIntensity`'s histogram range — (c), (f)
- **What:** the range is found with `if (v < min) ... else if (v > max)`: if the first
  positive voxel in memory is the brightest, it only sets the minimum, the maximum becomes the
  next brightest, and the brightest voxel falls outside the histogram. (f): the usage says 65
  bins; the code uses 64.
- **Evidence:** read: `ImageMath_Templates.hxx:966-1110`; validated
  (`truncate/first-voxel-max`, fMRIPrep's `0.01 0.999 256`).
- **fMRIPrep:** sMRIPrep truncates the T1w twice (stages A03, A10); it matters only when the
  first positive voxel is the brightest (not on ds000005).
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): the true range of the counted voxels
  (`larmorx_ants::image_math::intensity::truncate_image_intensity`); the warning comes when
  ANTs' range differs. The usage's 65 bins (f) is not D13.
- **D13 / gap:** done. No gap.

### ANTS-13 ImageMath `Normalize`'s range starts at 0 and 1e9 — (c)
- **What:** range mode starts from `max = 0` and `min = 1e9`: an image without a positive
  value keeps the maximum 0, an image whose values all exceed 1e9 keeps the minimum 1e9.
- **Evidence:** read: `ImageMath_Templates.hxx:9099-9118`; validated.
- **fMRIPrep:** none.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): the true range (`larmorx_ants::image_math::intensity::normalize`).
- **D13 / gap:** done. No gap.

### ANTS-14 ImageMath `G` gives NaN for large variances — (c)
- **What:** ITK's `GaussianOperator` computes `e^t` in the Bessel function `I_0`; above a
  variance of about 709 voxels², `e^t` overflows and the kernel is NaN, so the whole image is
  NaN (`G img 41` on 1.5 mm voxels).
- **Evidence:** read: `itkGaussianOperator.hxx:25-199`; validated (`G/huge-variance`).
- **fMRIPrep:** none (not used).
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): where ITK's coefficients are not finite, the kernel of
  `e^{−t} I_k(t)`, computed with exponentially scaled Bessel functions and a Miller recurrence
  started above both `k` and `t` (ITK's start is too low for such `t`, ITK-11); elsewhere
  ITK's kernel bit for bit (`larmorx_image::discrete_gaussian::gaussian_kernel_corrected`,
  `DiscreteGaussianOptions::upstream_defects`).
  DenoiseImage's Rician bias smoothing (variance 2 mm²) meets it on micrometre voxels; until
  2026-10-25 larmorx used the corrected kernel there in both modes. Now `reproduce` keeps ITK's
  NaN kernel (the bias left unsmoothed, as in ANTs) and both modes name ANTS-14 (random testing,
  `ants-denoise:20261025:41`).
- **D13 / gap:** done. No gap.

### ANTS-15 A wrong number of sigmas is not an error — (e)
- **What:** ImageMath `G` with a sigma count other than 1 or the dimension prints "Incorrect
  sigma vector size" and filters with variance 0 (the image comes back unchanged); SmoothImage
  prints the same and smooths with ITK's default of 1 mm. Both exit 0.
- **Evidence:** read: `ImageMath_Templates.hxx:8161-8211`, `SmoothImage.cxx`; validated
  (`G/no-sigma`, `G/wrong-length`, `gaussian/wrong-length`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): exit 1 with the message (`larmorx_ants::cli::image_math::gaussian`,
  `larmorx_ants::cli::smooth_image`); Python's functions raise `ValueError` in both modes.
- **D13 / gap:** done. No gap.

### ANTS-16 `Laplacian` reads its flag from the sigma — (e)
- **What:** `LaplacianImage` does not advance past the sigma, so `sig = atof(argv[5])` and
  `normalize = std::stoi(argv[5])`: `Laplacian img 1.5 0` normalises, `0.8 1` does not,
  `.5` aborts, `-1` normalises.
- **Evidence:** read: `ImageMath_Templates.hxx:9235-9285` (9244-9257); validated
  (`laplacian/*`).
- **fMRIPrep:** `Laplacian img 1.5 1` normalises either way: same result.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): the flag from its own argument (`argv[6]`), as `Grad` reads
  it (`larmorx_ants::cli::image_math::gaussian`); the warning comes when the two readings
  differ. `lx.ants.laplacian(img, sigma, normalize=...)` takes them separately anyway.
- **D13 / gap:** done. No gap.

### ANTS-17 `MO` with value 0, `ME` on label maps — (c)
- **What:** ITK's binary opening erodes with its own background value, 0 by default, so
  `MO r 0` (foreground 0) erodes nothing and is a plain dilation of the zeros. ANTs' `ME`
  thresholds the eroded image at 0.5, so on a label map it erodes one label and leaves the
  others above 0.5 as 1.
- **Evidence:** read: `itkBinaryMorphologicalOpeningImageFilter.hxx:40,63`,
  `antsUtilities.h:230-247`; validated (`MO-value-0`, `ME-labels`; the corrections against
  SciPy's binary erosion and opening: `ME-labels-known`, `ME-value-0.3-known`, `MO-value-0-known`,
  bit for bit).
- **fMRIPrep:** none (binary masks with value 1).
- **larmorx:** corrected by default (2026-10-23, rule A): `ME r v` is 1 where the voxel still holds
  `v` after the erosion (the eroded mask of that value), 0 elsewhere; `MO r 0` opens the zeros (an
  erosion with the background 1, then a dilation), the zeros it removes becoming 1. Named where the
  output changes; `reproduce` gives ANTs' output ([ants-morphology.md](ants-morphology.md)).
- **D13 / gap:** done. No gap.

### ANTS-18 Signed zeros in grayscale morphology — (b)
- **What:** ITK's moving-histogram dilation and erosion keep `-0.0` and `+0.0` in one map
  entry whose key is whichever came first, so where a neighbourhood's extreme is zero its sign
  depends on the filling order, which follows ITK's thread split (`GD` on an image of signed
  zeros: up to 820 of 1,680 values differ in sign).
- **Evidence:** read: `itkMorphologyHistogram.h`; verified (`GD-signed-zeros`, `GC-signed-zeros`).
- **fMRIPrep:** none (NIfTI images rarely hold `-0.0`).
- **larmorx:** a zero maximum is `+0.0`, a zero minimum `-0.0` (`f32::total_cmp`).
- **D13 / gap:** never reproduced. No gap.

### ANTS-19 `FillHoles` reads outside the image — (a)
- **What:** with `holeparam ≤ 1`, the hole statistics read the binary image at unclamped
  neighbour indices with `GetPixel`: one row past an edge lands on the neighbouring row; on
  the first or last slice the read lands before or after the buffer, and the result depends on
  whatever memory is there.
- **Evidence:** read: `ImageMath_Templates.hxx:8996`; verified (ANTs exits 0 with some output).
- **fMRIPrep:** none (fMRIPrep and sMRIPrep call `FillHoles 2`).
- **larmorx:** corrected by default (2026-10-12): a neighbour outside the image is not
  counted (`larmorx_ants::image_math::morphology::fill_holes`). `reproduce` (Decisions, item 5)
  reads the neighbours that land inside the buffer as ANTs does and takes those beyond it as
  background, with a warning; ANTs' own result there depends on memory, so the parity case
  `fill-holes/hole-first-slice-0.5` compares everything but the values.
- **D13 / gap:** done. No gap.

### ANTS-20 `GetLargestComponent` turns an empty result into a full image — (c)
- **What:** each kept component's voxels get the component's size; the largest value is found
  and every voxel at least that large becomes 1. When no component reaches `smallest` voxels
  (default 50), or the input is empty, the largest value is 0, so **every voxel becomes 1**,
  background included. (Ties keep every largest component.)
- **Evidence:** read: `ImageMath_Templates.hxx:429-563`; validated (`largest-component/empty`,
  `min-size-above-all`).
- **fMRIPrep:** sMRIPrep's brain extraction calls it four times with the default 50 (the
  dilated brain mask, the WM and GM classes, a final cleanup): a class with no component of 50
  voxels would become the whole image.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): an all-zero image when nothing is kept
  (`larmorx_ants::image_math::components::largest_component`, `lx.ants.largest_component`).
- **D13 / gap:** done. No gap.

### ANTS-21 `ClusterThresholdVariate` reads outside the image — (a)
- **What:** after its histogram loop it reads the mask at the iterator's index, which is
  already past the end of the region, and decides with that value which voxels to zero.
- **Evidence:** read: `ImageMath_Templates.hxx:567-673`.
- **fMRIPrep:** none.
- **larmorx:** not ported ("not supported yet").
- **D13 / gap:** never reproduced. No gap.

### ANTS-22 `PadImage` with a fractional pad — (c)
- **What:** each size becomes `(unsigned)(size + 2p)` but the image is copied at
  `(unsigned)(i + p)`: a pad of 2.5 adds 5 voxels and shifts by 2, so the padding is
  asymmetric. A negative fractional pad also moves the data one voxel more than the origin
  and leaves the last row of each axis the pad value.
- **Evidence:** read: `ImageMath_Templates.hxx:1955-2053`; validated (`pad-image`;
  `pad-fraction-known`, `depad-fraction-known` against NumPy's `pad` and slicing, bit for bit,
  the origin within 1e-4 mm).
- **fMRIPrep:** none (integer pads).
- **larmorx:** corrected by default (2026-10-23, rule A): `trunc(p)` voxels on each side (cropped
  for a negative pad), the data where the new origin says. Named where the pad is fractional;
  `reproduce` gives ANTs' output.
- **D13 / gap:** done. No gap.

### ANTS-23 `ExtractContours` labels by truncated value — (c)
- **What:** each run's label is `static_cast<SizeValueType>(value)`: 1.2 and 1.7 are both
  label 1 and no contour separates them; 0.6 is background.
- **Evidence:** read: `itkLabelContourImageFilter.hxx:144`; validated (`extract-contours`;
  `float-labels-known`, `float-labels-faces-known` against NumPy's neighbour comparison, bit for
  bit).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (2026-10-23, rule A): every value is its own label (±0 the
  background, NaN one label), so 1.2 and 1.7 are separated by a contour and 0.6 is a region.
  Named where the output changes; `reproduce` gives ANTs' output.
- **D13 / gap:** done. No gap.

### ANTS-24 ThresholdImage's arguments — (e), (f)
- **What:** (e) a mode other than exactly `Otsu` or `Kmeans` is a range threshold whose lower
  bound is `atof(mode)`: `otsu 2` thresholds at [0, 2]. (f) The sixth argument is always read
  as a mask image first, so a range threshold with an inside value prints
  " file 255 does not exist . " before using 255.
- **Evidence:** read: `ThresholdImage.cxx:431`; verified; validated.
- **fMRIPrep:** none (a range threshold with numbers).
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): a lower bound must be text that `strtod` reads entirely
  (decimal, hexadecimal, `inf`, `nan`); anything else is an error
  (`larmorx_ants::cli::threshold_image`, `cstd::strtod_reads_all`). The (f) message is kept.
- **D13 / gap:** done. No gap.

### ANTS-25 ThresholdImage Otsu with a mask: its range — (c)
- **What:** ANTs' own masked Otsu starts the maximum at `NumericTraits<float>::min()`, which is
  `FLT_MIN` (the smallest positive float), and updates it only when a voxel does not lower the
  minimum: an image without positive values keeps a maximum of `FLT_MIN`, and the first voxel
  is never a candidate for the minimum.
- **Evidence:** read: `ThresholdImage.cxx:152-262` (`:186`); validated.
- **fMRIPrep:** none (not used).
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): the true range of the voxels in the mask
  (`larmorx_ants::threshold_image`; the command line and `lx.ants.otsu_threshold`).
- **D13 / gap:** done. No gap.

### ANTS-26 `Otsu 0` never returns — (a)
- **What:** with zero thresholds, `IncrementThresholds` never returns false.
- **Evidence:** read (not run).
- **fMRIPrep:** none.
- **larmorx:** an error.
- **D13 / gap:** never reproduced. No gap.

### ANTS-27 MultiplyImages multiplies by 0 when a file is missing — (e)
- **What:** a second argument that cannot be read as an image is `atof`'d: a missing or
  misspelt file multiplies by 0, without a message.
- **Evidence:** read: `MultiplyImages.cxx:80-86`; verified.
- **fMRIPrep:** sMRIPrep's brain extraction multiplies two images (node `08_mult_gm`); a
  missing file would zero the result silently.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): an argument that is neither a readable image nor a number is an
  error (`larmorx_ants::cli::multiply_images`); `lx.ants.multiply_images` raises
  `FileNotFoundError` in both modes.
- **D13 / gap:** done. No gap.

### ANTS-28 Uninitialised memory reaches the output — (a)
- **What:** ResampleImageBySpacing with a smoothed axis of fewer than 4 voxels catches ITK's
  exception ("Exception catched !") and resamples the smoothing filter's never-written buffer:
  values up to ±1e27, different on every run, exit 0. ResampleImage with a spacing list of the
  wrong length leaves the spacing uninitialised (then aborts); SmoothImage's median with a sigma
  list of the wrong length leaves the radius uninitialised.
- **Evidence:** verified (three runs, three outputs); read.
- **fMRIPrep:** none.
- **larmorx:** refuses with ITK's message by default. `reproduce` (Decisions, item 5):
  ResampleImageBySpacing prints what ANTs prints (ITK's two addresses and build directory as
  `0x0` and `<ITK source>`), resamples the buffer filled with zeros, writes the same file and
  exits 0, with a warning; SmoothImage's median uses radius 0. The parity case
  `errors/thin-smoothed-axis` compares everything but the values.
- **D13 / gap:** done (2026-10-12). No gap.

### ANTS-29 ResampleImage to size 1 — (c)
- **What:** by size, the spacing is `old · (n − 1) / (size − 1)`: for size 1 it is infinite;
  vnl's SVD then fails on the grid matrix and ANTs writes a 1 × 1 × 1 image of 0 with infinite
  spacing, exit 0.
- **Evidence:** read: `ResampleImage.cxx:136`; verified.
- **fMRIPrep:** none.
- **larmorx:** refuses sizes below 2 by default; `reproduce` (Decisions, item 5) writes ANTs'
  image byte for byte: spacing `inf`, origin NaN (`origin + D · diag(s) · 0`, as ITK's writer
  computes it), voxels 0 (`larmorx_ants::resample_image::output_geometry`); parity case
  `errors/size-1`.
- **D13 / gap:** done (2026-10-12). No gap.

### ANTS-30 ResampleImage reads its seventh argument twice — (e)
- **What:** `std::stoi(argv[7])` is the pixel type, and the same text is the interpolator's
  parameter (Gaussian sigmas, windowed-sinc window, B-spline order): `… 2 1.5x1.5x1.5` resamples
  an `unsigned char` image; a window letter can never be given (`… 3 l` aborts), so only the
  default Hamming window is reachable; `b` would be a second Lanczos anyway (line 76).
- **Evidence:** read: `ResampleImage.cxx:331-334`, `:144-236`; validated (`interpolation/*`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12) (`larmorx_ants::cli::resample_image`), with the design of
  [api/ants-resample-image.md](../api/ants-resample-image.md), "The seventh argument": each
  interpolator's parameters follow it where ANTs reads them (Gaussian sigma and alpha in
  arguments 7 and 8, the window letter or the B-spline order in 7), and the pixel type comes
  after them (argument 7 for linear and nearest neighbour, as in ANTs; 8 for windowed sinc and
  B-spline; 9 for Gaussian). The window `b` is Blackman, as the usage says (ANTs' code builds
  a second Lanczos). The warning comes when the two readings differ.
- **D13 / gap:** done; the design approved by the user on 2026-10-22 (decision log). No gap.

### ANTS-31 ResampleImageBySpacing's arguments — (e)
- **What:** in 2D the `nn` flag is read from the `addvox` argument whenever an eighth argument
  exists; in 4D it is read as soon as `argc > 9`, so an `addvox` without `nn` aborts; a
  dimension other than 2, 3 or 4 does nothing and exits 0.
- **Evidence:** read: `ResampleImageBySpacing.cxx:130,393`; validated.
- **fMRIPrep:** none.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): `nn` from its own argument in 2D and 4D, other dimensions an
  error (`larmorx_ants::cli::resample_image_by_spacing`).
- **D13 / gap:** done. No gap.

### ANTS-32 ResampleImageBySpacing's smoothing and outside value — (c)
- **What:** the smoothing sigma is `out/in − 1`, a ratio, which ITK takes in millimetres and
  divides by the spacing again (1 → 2 mm smooths one voxel, 2 → 4 mm half a voxel). Points
  beyond the input get the input's value at index `(1, 1, …)`.
- **Evidence:** read: `ResampleImageBySpacing.cxx:144,190,277,406`; validated
  (`sigma-in-voxels-known`: the 2 mm phantom to 4 mm gives, bit for bit, what ANTs gives for the
  same voxels at 1 mm to 2 mm, where its millimetres are voxels; `outside-zero-known`: ANTs'
  output with its outside voxels 0).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (2026-10-23, rule A): the sigma `out/in − 1` is in input
  voxels (`(out/in − 1) · in` mm, what the ratio means: 1 → 2 mm smooths one voxel at any
  spacing), and the points beyond the input are 0; a one-voxel axis is no longer smoothed into
  ITK's exception. One notice names what changed; `reproduce` gives ANTs' output.
- **D13 / gap:** done. No gap.

### ANTS-33 antsApplyTransforms ignores what it does not understand — (e)
- **What:** an unknown `-u` name silently keeps the default output type; `MultiLabel[sigma,alpha]`
  ignores alpha (always 4.0); `GenericLabel[...]` ignores its parameter (always linear).
- **Evidence:** read: `antsApplyTransforms.cxx:1453-1600`, `make_interpolator_snip.tmpl:127`.
- **fMRIPrep:** none (no alpha, known types).
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): an unknown `-u` type is an error; `MultiLabel`'s alpha is used;
  `GenericLabel[Linear]` and `GenericLabel[NearestNeighbor]` are honoured, any other parameter
  is an error (`larmorx_ants::cli::apply_transforms`).
- **D13 / gap:** done. No gap.

### ANTS-34 `GenericLabel` never finishes on intensity images — (a)
- **What:** ITK's `LabelImageGenericInterpolateImageFunction` interpolates every distinct
  value of the image at every voxel; a float intensity image has as many labels as values, so
  it practically never finishes (still running after 9 minutes on a boldref → 1 mm T1w grid).
- **Evidence:** verified.
- **fMRIPrep:** none.
- **larmorx:** evaluates only the labels among the 8 neighbours, with the same result (D11).
- **D13 / gap:** not reproduced. No gap.

### ANTS-35 N4's options without brackets set nothing — (e)
- **What:** `-c`, `-b` and `-t` read only bracketed parameters: `-c 50x50`, `-b 200` and
  `-t 0.15` leave ITK's defaults (one level of 50 iterations, threshold 0.001, 4 control
  points), silently.
- **Evidence:** read: `N4BiasFieldCorrection.cxx:196-227,241-335,389-407`; validated
  (`options/no-brackets`).
- **fMRIPrep:** none (nipype writes brackets).
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): an unbracketed value is the option's first parameter
  (`-c 50x50` is `-c [50x50]`; `larmorx_ants::cli::n4_bias_field_correction`).
- **D13 / gap:** done. No gap.

### ANTS-36 N4's mask and rescaling — (e)
- **What:** a mask that cannot be read is replaced by an image of ones ("Mask not read") and
  still counts as given, so restoration and rescaling run; rescaling never runs without a mask,
  and `-r 1` is the same as nothing.
- **Evidence:** read: `N4BiasFieldCorrection.cxx:113-134,495-532`; validated (`options/missing-mask`).
- **fMRIPrep:** the BOLD reference's N4 passes `-r` without `-x`: it does nothing.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): an unreadable mask is an error; `-r` without a mask does
  nothing in both modes, and a warning says so (`larmorx_ants::cli::n4_bias_field_correction`).
- **D13 / gap:** done. No gap.

### ANTS-37 N4 depends on the thread count — (b)
- **What:** ITK's B-spline fit splits the points among work units and sums per-unit lattices;
  float addition is not associative, so the result follows the thread count: against one
  thread, 2 to 12 threads move a T1w by up to 9.5e-4 relative and a BOLD reference by up to
  6.5e-3.
- **Evidence:** read: `itkBSplineScatteredDataPointSetToImageFilter.hxx:335-363,444-452,653-686`;
  verified.
- **fMRIPrep:** both brain-extraction N4s run with `NSLOTS=8`, so they depend on the machine.
- **larmorx:** ANTs' single-thread result on any thread count.
- **D13 / gap:** never reproduced. No gap.

### ANTS-38 N4's histogram range drops a first-voxel minimum — (c)
- **What:** ITK's `SharpenImage` finds the range with `if (v > max) ... else if (v < min)` from
  ∓`FLT_MAX`: the first included voxel always becomes the maximum and is never compared with
  the minimum. If it is the unique smallest value, the histogram's minimum is the next
  smallest; its own bin index is negative, wraps to a huge unsigned value, so it is left out of
  the histogram and sharpened to the last value of the mapping. If the values increase in
  memory order, the minimum is never set at all.
- **Evidence:** read: `itkN4BiasFieldCorrectionImageFilter.hxx:285-294`; validated (`inputs/ramp`).
- **fMRIPrep:** every N4 run, when the first included voxel of the log image is its unique
  minimum (with a mask: the first voxel of the mask in memory order). None of the fMRIPrep,
  sMRIPrep and sdcflows command lines of the parity suite meets it (2026-10-12); 3 masked
  cases on a generated phantom and the `inputs/ramp` case do, by up to 3.9e3.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): the true range (`larmorx_image::n4::sharpen`,
  `N4Parameters::upstream_defects`); the warning comes when ITK's range differs.
- **D13 / gap:** done. No gap.

### ANTS-39 N4's FFT size for 256 bins — (c)
- **What:** the histogram is padded to `2^(ceil(logf(bins) / log(2.0)) + 1)`, a float log
  divided by a double log: for 256 bins the quotient is slightly above 8, so the FFT has 1024
  points instead of 512.
- **Evidence:** read: `itkN4BiasFieldCorrectionImageFilter.hxx:331-343`; verified
  (`options/histogram-256`).
- **fMRIPrep:** none (200 bins).
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): `2^(ceil(log2(bins)) + 1)` points (`larmorx_image::n4::padding_exponent`).
  Both sizes are enough for the convolution, so they differ only in the FFTs' rounding: the
  sharpening is computed with both sizes when they differ, and the warning comes only where a
  voxel's sharpened value changes (rare: no golden or parity case so far).
- **D13 / gap:** done. No gap.

### ANTS-40 N4 keeps zero and negative values in the log image — (c)
- **What:** an included voxel is replaced by `logf(v)` only if `v > 0`; 0 stays 0 (the log of
  an intensity of 1) and negative values stay negative, inside the histogram. Without a mask, a
  raw image's zero background enters the histogram at log value 0.
- **Evidence:** read: `itkN4BiasFieldCorrectionImageFilter.hxx:137-143`; validated
  (`inputs/outliers`; `inputs/zero-background-known`: larmorx's default equals ANTs' own field
  with a mask of the positive voxels); measured
  ([investigation](../../validation/investigations/ants-40-n4-nonpositive/README.md)): 16 of
  the 25 N4 calls of the five oracle runs use 0 or negative voxels (every final anatomical N4:
  1 to 9 zeros of 10,657 to 35,692 voxels, or 43 negative values; 3 of 6 BOLD references; all 6
  field-map magnitudes, about half their voxels; both T1w-template N4s of ds005454); leaving them
  out changes the field by a global factor of 0.77 to 1.46 and its shape by 0.6 % to 36 % (99th
  percentile), against ANTs' own thread band of 2.1e-6 to 3.1e-3; on phantoms with a known field
  the shape error falls from 0.026 to 0.0097, and the white matter's CV falls on all five final
  N4s (ds005454: 0.0762 → 0.0689, where ANTs' field is 1.0000 to 1.0002: no correction).
- **fMRIPrep:** every N4 (none has a mask): sMRIPrep's final N4 of the brain extraction (and on
  ds005454 sub-16 it corrected nothing), the BOLD references, sdcflows' field-map magnitudes,
  the T1w templates' N4s.
- **larmorx:** corrected by default (2026-10-23, measured, then rule A): the voxels N4 uses whose
  value is 0, negative or NaN take no part in the histogram, the fit or the convergence measure
  (what a mask of the positive voxels does); named with their count; `reproduce` keeps ITK's log
  image ([ants-n4.md](ants-n4.md), "Zero and negative values").
- **D13 / gap:** done. No gap. (Every unmasked N4 with such voxels changes: fMRIPrep's
  comparisons at the end will see it, by design.)

### ANTS-41 ANTs built by GCC 11.4 drops two float roundings (a compiler bug) — (d)
- **What:** not a source defect: a GCC defect. ANTs 2.6.5 built by GCC 11.4 at `-O3` (the
  repository's first oracle, kept as `oracles/ants-2.6.5-gcc11-O3`) computes the B-spline
  fit's `r[0]`, `r[1]` and the points' first two coordinates in double precision in its 2D and
  3D instantiations, where the source rounds them to float (`Scattered.hxx:433-439`,
  `itkImageBase.h:589-598`). GCC's SLP vectorizer builds a `vector(2) double` →
  `vector(2) float` → `vector(2) double` round trip and match.pd's rule for two conversions in
  a row folds it away, comparing `TYPE_PRECISION` (a vector's lane count) instead of the
  element precision: GCC bug 110182, wrong code, fixed in GCC 11.5, 12.4 and 13.2. ANTs built
  at `-O3` by Ubuntu 22.04's GCC 11.4 has it (GCC 12.3 miscompiles the reproduction too).
- **Evidence:** verified: GCC's dumps (the round trips present after `slp1`, gone after
  `fre5`); a 40-line reproduction (GCC 11.4 and 12.3 miscompile it at `-O3`; `-O2`,
  `-fno-tree-vectorize`, `-fno-tree-slp-vectorize`, GCC 8.4, 13.3 and 14.3 do not); N4
  recompiled with each flag set; the disassembly; three other builds (fMRIPrep's ANTs 2.6.2 by
  GCC 14.3, ANTsPy 0.6.3 by GCC 10.2, the new oracle by GCC 14.3) follow the source
  ([ants-n4.md](ants-n4.md), "GCC 11 miscompiles the fit").
- **fMRIPrep:** none; its build follows the source.
- **larmorx:** follows the source since 2026-10-11. `gcc11_double_axes` reproduces the
  miscompiled build for comparisons only; the oracle is built by conda-forge's GCC 14.3 and
  `scripts/build_ants_oracle.sh` refuses a compiler that fails its probe of the bug.
- **D13 / gap:** none: a compiler artefact is not reproduced (rule 8), so there is no
  compatibility switch.

### ANTS-42 DenoiseImage depends on threads and races — (b)
- **What:** the filter splits the centres into slabs (4 work units per thread); each centre adds
  to the output and count of its whole patch and overwrites the bias image there, so near each
  slab border two units write the same voxels in an order that depends on scheduling. On a T1w:
  21 % of voxels change at 2 threads (by up to 97), 85 % at 12 (up to 271); from 8 threads the
  result can change from run to run (seen 2026-10-12; six runs at 8 threads and three at 12 gave
  the same bytes on 2026-10-21, `docs/findings/ants-denoise.md`).
- **Evidence:** read: AdaptiveDenoising `itkAdaptiveNonLocalMeansDenoisingImageFilter.hxx:61`,
  ITK `itkPoolMultiThreader.cxx:88-95`; verified (three runs per thread count).
- **fMRIPrep:** sMRIPrep denoises the T1w with `NSLOTS=8`: fMRIPrep's denoised T1w is not
  reproducible, even on the same machine.
- **larmorx:** ANTs' single-thread result on any thread count.
- **D13 / gap:** never reproduced. No gap.

### ANTS-43 DenoiseImage's Rician correction becomes NaN — (c)
- **What:** for a high SNR, the correction factor's `float(I₀)` overflows while `expf`
  underflows; `0 · ∞` is NaN, which passes both range comparisons, and the bias, NaN, becomes 0.
- **Evidence:** read: `itkAdaptiveNonLocalMeansDenoisingImageFilter.hxx:397-494` (`:482`).
- **fMRIPrep:** sMRIPrep's denoising runs with the Rician model, and meets it. Measured
  2026-10-12 on sMRIPrep's command (one thread's result): on ds000005's and ds000210's raw
  T1w the factor is NaN in 7.4 % and 8.4 % of the voxels, and the corrected bias lowers them
  by a median of 0.58 and 2.9, at most 2.8 and 17.7 (0.7 % of each image's 99th percentile);
  ANTs' own result moves by up to 271 between thread counts on such an image (ANTS-42). In the
  parity suite the correction changes 25 of 40 compared cases.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): the factor computed in double with exponentially scaled Bessel
  functions, then ITK's range checks (`larmorx_image::adaptive_denoising`,
  `AdaptiveNlmParameters::upstream_defects`); the warning counts the voxels whose factor ITK
  makes NaN.
- **D13 / gap:** done. No gap.

### ANTS-47 DenoiseImage takes an unreadable mask for no mask — (e)
- **What:** a mask file that cannot be read (missing, misspelt) leaves the mask null, and the
  filter then runs on every voxel, exit 0; only `ReadImage`'s " file … does not exist . " says
  anything.
- **Evidence:** read: `DenoiseImage.cxx:184-195`; validated (`options/missing-mask`).
- **fMRIPrep:** none (sMRIPrep gives no mask).
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): an error (`larmorx_ants::cli::denoise_image`); `reproduce` denoises
  the whole image, with a warning.
- **D13 / gap:** done. No gap.

### ANTS-48 antsApplyTransforms' transform outputs crash or abort — (a)
- **What:** with `-o Linear[...]`, `-o CompositeTransform[...]` or `-o DisplacementField[...]`:
  an output name whose extension no transform writer takes makes ITK throw, uncaught, and the
  program aborts (exit 134); an input image without a reference image is still resampled, onto
  a null reference (segmentation fault); a Gaussian or MultiLabel interpolator without an
  input image reads its default sigmas from `inputImages[0]` of an empty vector; and
  `CollapseLinearTransforms` dereferences the null `dynamic_cast` of an `IdentityTransform`.
- **Evidence:** read: `antsApplyTransforms.cxx:578-633, 693-698`,
  `itkantsRegistrationHelper.hxx:3790-3794`; verified (the oracle exits 134, −11 and −11,
  2026-10-16; the `transform-output/errors/*` cases).
- **fMRIPrep:** none.
- **larmorx:** refuses each with a message, exit 1, in both modes.
- **D13 / gap:** class (a), not reproduced. No gap.

### ANTS-44 DenoiseImage's bias outside the mask — (c)
- **What:** the voxels outside the mask that the patches of centres in the mask reach are
  denoised like the others, but ITK smooths and corrects the Rician bias only inside the mask
  (and where the smoothed bias is positive), so those voxels keep the raw noise estimate of the
  last such centre.
- **Evidence:** read: `itkAdaptiveNonLocalMeansDenoisingImageFilter.hxx:397-494`; validated
  (the unit test against a reference implementation in both modes; the record's fix pass).
- **fMRIPrep:** none (no mask).
- **larmorx:** corrected by default (2026-10-23, rule A): every voxel a patch of a centre in the
  mask reaches gets the smoothed and corrected bias; the voxels outside the mask no such patch
  reaches are not denoised, as in ITK. Named with the number of voxels it changes; `reproduce`
  gives ANTs' output.
- **D13 / gap:** done. No gap.

### ANTS-45 Errors explained only with `-v` — (f)
- **What:** N4 exits 1 on a weight image on another grid, and on a mesh of the wrong length,
  but says why only with `-v`; DenoiseImage's invalid noise model and radii likewise; so do
  most of antsRegistration's checks (a missing dimension, option or metric; inconsistent
  levels; an unreadable initial transform), which print to standard output or error only with
  `-v` (parity cases `errors/version-0`, `errors/no-dimension-quiet`,
  `errors/unbalanced-bracket`).
- **Evidence:** read; verified.
- **fMRIPrep:** none.
- **larmorx:** always prints the reason; exit codes as ANTs'.
- **D13 / gap:** not D13. No gap.

### ANTS-46 The BOLD reference's affine registration stops early — explained, not a defect
- **What:** fMRIPrep's affine registration of the BOLD reference to MNI (`Affine[0.1]`, Mattes
  64 bins, `Random 0.2`, convergence `[200, 1e-09, 10]`) ends after iteration 25 of 200 with a
  convergence value of 1.9e-6, above its threshold.
- **Explained (A4 part 2, 2026-10-17):** the last `DIAGNOSTIC` line shows the convergence value
  computed at that iteration; the optimizer stops at the *next* evaluation, before it prints
  anything, because `WindowConvergenceMonitoringFunction` gives the negative slope of a line
  fitted to the last 10 metric values, normalised by their sum: it is **negative** when the
  metric rose over the window, and `GradientDescentOptimizerv4::ResumeOptimization` stops when
  it is `≤ 1e-9`. With `Random 0.2` sampling the metric fluctuates near the optimum, so the
  registration stops as soon as it stops improving, which is what the test is for. Re-running
  fMRIPrep's command line (ds000005, run 1) with `ANTS_RANDOM_SEED=42`: ANTs and larmorx both
  print 36 identical lines and stop at the 37th evaluation, convergence value −1.56e-6.
- **Evidence:** read: `itkGradientDescentOptimizerv4.hxx:72-140` (`ResumeOptimization`, the test at 126),
  `itkWindowConvergenceMonitoringFunction.hxx`; validated (`real/ds000005-sub-01/boldref-affine`
  in `docs/validation/ants-registration.md`).
- **fMRIPrep:** every run; by design.
- **larmorx:** the same stop.
- **D13 / gap:** not a defect. No gap.

### ANTS-49 A linear stage that throws is dropped — (e)
- **What:** `AddLinearTransformToCompositeTransform` catches an ITK exception from the
  registration (a Demons metric in a linear stage, "All samples map outside moving image
  buffer", a joint PDF that sums to zero, ...), logs "Exception caught:" and returns
  `EXIT_FAILURE`, which `DoRegistration` ignores: the stage's transform is not added, the next
  stages run without it, the outputs are written and the program exits 0. Only `--verbose`
  shows the exception.
- **Evidence:** read: `itkantsRegistrationHelper.h:1072-1089`, `itkantsRegistrationHelper.hxx:1464`
  (return value unused); verified (`metrics/demons`, `metrics/no-overlap`).
- **fMRIPrep:** none seen.
- **larmorx:** corrected by default (A4 part 2): the exception is printed as ANTs prints it and the
  run stops with an error naming the stage; `reproduce` drops the stage and goes on, with a
  warning.
- **D13 / gap:** done. No gap.

### ANTS-50 `--save-state` after linear stages only — (e)
- **What:** the registration state is set by SyN stages only; after linear stages
  `antsRegistration` finds it null and returns `EXIT_FAILURE` with no message, after writing the
  warped images and before writing any transform. The option's own description says the state
  is the composite transform "unless the last transform is a SyN transform".
- **Evidence:** read: `antsRegistrationTemplateHeader.h:1301-1307`; verified
  (`initial/save-state`).
- **fMRIPrep:** none (fMRIPrep does not save states).
- **larmorx:** corrected by default (A4 part 2): the state file holds every transform of the
  registration (initial and computed, not collapsed), which `--restore-state` reads back, and
  the outputs follow; `reproduce` exits 1 as ANTs does, with a warning.
- **D13 / gap:** done. No gap.

### ANTS-51 Transform files without collapsing: names and the end of the list — (a)
- **What:** with `-z 0` the transforms are written one file each, named after the stages in
  order (`TransformTypeNames`, popped once per file). The initial transforms are skipped by
  counting the `-r` options, not the transforms they hold: a composite `-r` file, or a
  `--restore-state` file (not counted at all), makes ANTs write an initial transform under a
  stage's name, and then pop from the empty list (undefined behaviour: a garbage name, the
  writer's "Could not create IO object", a segmentation fault). With
  `--initialize-transforms-per-stage` (which needs `-a 1`, so it never reaches this code) the
  same miscount would follow.
- **Evidence:** read: `antsRegistrationTemplateHeader.h:1429-1440`; verified (the oracle exits
  −11 after writing `r1BOGUS.XXXX`, `initial/names-restored`).
- **fMRIPrep:** none (it collapses).
- **larmorx:** corrected by default (A4 part 2): every transform a stage computed is written, at
  its position, named after that stage; `reproduce` writes ANTs' files up to the point where
  ANTs reads past the end of its list, then stops with an error.
- **D13 / gap:** class (a): the crash is not reproduced. Gap (random testing, 2026-10-25,
  `ants-registration:20261025:979` and `:1353`): where the misnaming puts a stage's field under a
  `.mat` or `.txt` name, ANTs' `WriteTransform` (`itkantsReadWriteTransform.h:146-170`) writes the
  transform object itself; larmorx now writes a Gaussian or B-spline smoothing displacement field
  with its own class (bit-identical), but a time-varying (or exponential) velocity field's own
  parameters (the velocity lattice, and its fixed parameters) are not reproduced: larmorx writes
  the integrated displacement field there.

### ANTS-52 antsAI's translation grid ignored by some transforms — (c)
- **What:** for each translation of `-g [step,AxBxC]`, `antsAI` builds the start point from
  the affine search transform, translated and rotated; the `Rigid` and `Similarity` start
  points take only its matrix and the *initial* offset in 2D, and the `Similarity` one in 3D
  never translates, so every translation repeats the same start point (the 3D `Rigid` one is
  translated). `-v` counts them all ("Starting optimizer with N starting points").
- **Evidence:** read: `antsAI.cxx:1411-1432, 1478-1486`; validated (`search/2d-rigid-grid`,
  `search/similarity-grid`: the reproduced results equal the runs without a grid).
- **fMRIPrep:** none (its grids, `[40,0x40x40]`, go with `Affine`).
- **larmorx:** corrected by default (A4 part 3): the offset is translated as the 3D rigid start
  point's is; named when the best start point is a translated one. `reproduce` ignores the
  grid, with a notice.
- **D13 / gap:** done. No gap.

### ANTS-53 antsAI's alignments with iterations write no transform — (e)
- **What:** `AlignGeometricCenters` and `AlignCentersOfMass` with `-c n`, `n > 0`, go on to the
  search: the metric is set up (with its default `IdentityTransform`, whose scales are "1"
  after a warning), the loops list no start point but count them, the optimizer does nothing,
  and the transform writer gets no transform: ITK's MATLAB writer leaves an empty file (exit
  0); its text and HDF5 writers read the first transform of an empty list and crash. The help
  says "the metric isn't actually used" for these two.
- **Evidence:** read: `antsAI.cxx:831-855, 1058-1117, 1338-1577`; verified (an empty `.mat`,
  exit 0; `.txt`, `.h5`: exit −11); validated (`search/align-with-iterations*`,
  `messages/align-iterations-*`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A4 part 3): the alignment is written as with 0
  iterations; `reproduce` writes the empty `.mat`, with ANTs' messages, and refuses the text
  and HDF5 cases (the crash).
- **D13 / gap:** done. No gap.

### ANTS-54 antsAffineInitializer ignores its local-search argument — (c; c? until 2026-10-17)
- **What:** the usage describes the eighth argument as the number of local-optimization
  iterations per start point ("Default = 20"); the code skips it unread
  (`// NOT USED: localoptimizeriterations = std::stoi(...)`) and always runs
  `localSearchIterations = 20`.
- **Evidence:** read: `antsAffineInitializer.cxx:193, 235-239, 405`; validated
  (`search/local-search-text`: text there is not even parsed).
- **fMRIPrep:** niworkflows' `AffineInitializer` passes `10` (nipype's default); ANTs runs 20.
- **larmorx:** corrected by default (2026-10-17, the user's decision of that day): the argument
  is read as the commented-out line would read it (`std::stoi`) and gives each start point's
  iterations; 0 runs no local search (`if (localSearchIterations > 0)
  SetLocalOptimizer(...)`, the code's own path); text that is not such a number, a negative
  value or one beyond `int` is an error (exit 1). A notice names ANTS-54 wherever the argument
  is not 20. `reproduce` skips the argument and runs 20, with a notice when it says otherwise.
  On niworkflows' arguments (`15 0.1 0 10`, the 2 mm MNI template and fMRIPrep's T1w of
  ds000005, `real/mni-2mm` of [ants-affine-initializer.md](../validation/ants-affine-initializer.md)),
  larmorx's default (10 iterations, each start point at 0.1, with ITK-21) moves the transform
  by up to 1.41 mm in its translation and 0.15 in its matrix from ANTs' result.
  larmorprepx will pass 20, what fMRIPrep effectively runs.
- **D13 / gap:** done (2026-10-17): the argument is honoured by default, `reproduce` gives
  ANTs' 20. No gap.

### ANTS-55 antsAI reads a short translation grid past its end — (a)
- **What:** `-g [s,AxB]` in 3D (or `[s,A]`) gives a vector of fewer extents than dimensions;
  the search loops read `translationSearchGrid[2]` past its end (undefined).
- **Evidence:** read: `antsAI.cxx:756-772, 1454-1468`; verified (the oracle reads 0 on this
  machine).
- **fMRIPrep:** none.
- **larmorx:** refuses by default (A4 part 3); `reproduce` reads the missing extents as 0, with
  a notice.
- **D13 / gap:** class (a), the defined part reproduced on request. No gap.

### ANTS-56 antsAffineInitializer runs any other dimension as 2D — (e)
- **What:** `switch (std::stoi(argv[1]))` handles 2, 3 and 4; anything else falls through to
  `antsAffineInitializerImp<2>`.
- **Evidence:** read: `antsAffineInitializer.cxx:610-625`; validated (`messages/dimension-5`,
  `-1`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A4 part 3): an error; `reproduce` runs it as 2D, with a
  notice.
- **D13 / gap:** done. No gap.

### ANTS-57 antsAffineInitializer aborts on two or three arguments — (a)
- **What:** the usage is printed only below two arguments; with two or three,
  `std::string(argv[k])` of the null pointer after the last one throws `std::logic_error`
  ("basic_string: construction from null is not valid") and the program aborts.
- **Evidence:** read: `antsAffineInitializer.cxx:205-212, 590`; verified (exit 134).
- **fMRIPrep:** none.
- **larmorx:** prints ANTs' message and exits 1, in both modes.
- **D13 / gap:** class (a), not reproduced. No gap.

### ANTS-58 antsAI's Random sampling and seed 0 are not repeatable — (b)
- **What:** `Random` sampling draws its voxels with `ImageRandomConstIteratorWithIndex`, whose
  generator `antsAI` never seeds (the clock); `--random-seed 0` (or `ANTS_RANDOM_SEED=0`) leaves
  the perturbations' generator seeded from the clock too. Two runs give different transforms
  (by up to 0.04 mm on the phantoms).
- **Evidence:** read: `antsAI.cxx:1268-1334`; verified (two runs differ); validated
  (`random/*`, reported).
- **fMRIPrep:** none (`Regular` sampling with `ANTS_RANDOM_SEED` set).
- **larmorx:** seeds both generators from the seed (121212 for 0): repeatable.
- **D13 / gap:** class (b), not reproduced. No gap.

### ANTS-59 antsAI's convergence window: help and code disagree — (f)
- **What:** `--convergence [n,threshold,window]`'s help gives `convergenceWindowSize=10`; the
  code's default is 5.
- **Evidence:** read: `antsAI.cxx:720, 1696`.
- **fMRIPrep:** none (nipype passes the window).
- **larmorx:** follows the code; the menus print ANTs' text; documented in `docs/api/ants-ai.md`.
- **D13 / gap:** not D13. No gap.

### ANTS-60 antsAI's blob detector writes past its per-thread heaps — (a)
- **What:** `MultiScaleLaplacianBlobDetectorImageFilter::GenerateData` sizes `m_BlobHeapPerThread`
  by `GetGlobalDefaultNumberOfThreads()` ("FIXME - setting to 2 threads"), but runs
  `ThreadedGenerateData` through `SingleMethodExecute` on the multi-threader's work units,
  which ITK 5's pool threader makes four times the thread count when there is more than one
  thread: work units past the thread count index the vector past its end.
- **Evidence:** read: `Utilities/itkMultiScaleLaplacianBlobDetectorImageFilter.hxx:79-81, 199`,
  ITK v5.4.5 `Modules/Core/Common/src/itkPoolMultiThreader.cxx:88-95`; verified 2026-10-23:
  `antsAI -b` crashes (signal 11) at 2, 4 and 6 threads in every run, on fMRIPrep's T1w of
  ds000005 and on phantoms (the record's thread band); at one thread its runs are identical.
- **fMRIPrep:** none (it does not align blobs).
- **larmorx:** computes the one-work-unit result at any thread count (2026-10-23).
- **D13 / gap:** class (a), not reproduced. No gap.
### ANTS-61 IGDM with another kind of metric gets no input — (c)
- **What:** `DoRegistration` instantiates the registration method for one kind of point set,
  chosen by the stage's **first** metric (`if (stageMetricList[0].m_MetricType != IGDM)`, the
  labelled point sets; otherwise the intensity ones), and gives it only that kind. A stage
  that combines IGDM with ICP, PSE or JHCT, or lists IGDM after an image metric, leaves the
  other metrics without their point sets: `ImageRegistrationMethodv4` throws "Mismatch between
  number of image pairs and the number of metrics" (the stage is dropped, ANTS-49), or, where
  the counts happen to agree, a metric is cast to the other kind's type and ANTs crashes.
- **Evidence:** read: `itkantsRegistrationHelper.hxx:1188-1240, 1462-1735`,
  `itkImageRegistrationMethodv4.hxx:306`; validated (`point-sets/icp-then-igdm`,
  `point-sets/mattes-then-igdm`, [ants-registration](../validation/ants-registration.md)).
- **fMRIPrep:** none (no point-set metric).
- **larmorx:** corrected by default (A4 part 4): every metric of the stage gets its own inputs,
  with a notice (on the synthetic cases the corrected stage moves the transform by 2e-6 to 0.56
  from ANTs' dropped stage). `reproduce` throws ITK's exception as ANTs, or stops with a message
  where ANTs crashes. SyN stages (A5 part 1): ANTs' SyN method holds labelled point sets only,
  so every IGDM metric is without input (IGDM first is refused by ANTs itself, "Intensity point
  set metric is not implemented yet for the specified transform."); corrected, IGDM runs in
  tangent space with its own inputs (`syn-point-sets/cc-and-igdm`, `cc-igdm-icp`).
- **D13 / gap:** done. No gap.

### ANTS-62 A text point set's final newline adds a record — (a)
- **What:** `ReadPointsFromAvantsFile` loops `while (!inputFile.eof())`; after the last line's
  newline the stream is not yet at its end, so one more iteration reads nothing, and the point
  and label it adds are the loop's uninitialised variables (in the oracle's build, the previous
  record's values: a copy of the last point).
- **Evidence:** read: `Utilities/itkLabeledPointSetFileReader.hxx:167-197`; verified (the
  oracle reads one more point); validated (`point-sets/icp-text`,
  `point-sets/icp-text-no-final-newline`, `point-sets/jhct-text`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A4 part 4): no extra record, with a notice naming the file
  (on `icp-text` the transform moves by up to 0.012). `reproduce` adds a copy of the last
  record, as the oracle's build does, with a notice that the value is undefined in ANTs.
- **D13 / gap:** class (a), its defined part reproduced on request. No gap.

### ANTS-63 A binary VTK point set's labels are read short — (a)
- **What:** `ReadScalarsFromVTKFile` allocates `numberOfPoints × numberOfComponents` integers but
  reads `numberOfComponents * sizeof(float)` bytes: one point's labels. The others are
  uninitialised memory.
- **Evidence:** read: `Utilities/itkLabeledPointSetFileReader.hxx:348-360`; validated
  (`point-sets/icp-vtk-binary`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A4 part 4): every label is read, with a notice (the
  synthetic case's transform moves by up to 1.7). `reproduce` reads ANTs' bytes and takes the
  unread labels as 0, with a notice.
- **D13 / gap:** class (a), the defined part reproduced on request. No gap.

### ANTS-64 A point set's random fraction is seeded from the clock — (b)
- **What:** a sampling percentage below 1 keeps each point with probability `p`, drawn from a
  Mersenne twister seeded with `SetSeed()`, the clock; `ANTS_RANDOM_SEED` does not reach it.
  Two runs of ANTs keep different points.
- **Evidence:** read: `Utilities/itkLabeledPointSetFileReader.hxx:99-125`; verified (two runs
  differ); validated (`point-sets/icp-sampled`, an expected divergence).
- **fMRIPrep:** none.
- **larmorx:** the generator is seeded from the registration's seed (`--random-seed`,
  `ANTS_RANDOM_SEED`, else 121212): repeatable.
- **D13 / gap:** class (b), not reproduced. No gap.

### ANTS-65 IGDM's estimated intensity sigma — (c)
- **What:** `EstimateIntensityDistanceSigma` tracks each point set's extremes with
  `if (v > max) max = v; else if (v > min) min = v;`: the minima start at the largest value and
  are never updated. It then takes `std::max(maxMoving, maxFixed) - std::min(minMoving,
  maxMoving)`, with the moving maximum where the fixed minimum belongs: the result is the
  difference of the two maxima (0 when they agree, and then the larger maximum, the code's
  fallback), not the intensities' range.
- **Evidence:** read: `Temporary/itkMeanSquaresPointSetToPointSetIntensityMetricv4.hxx:224-307`;
  validated (every `point-sets/igdm*` case without given sigmas).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A4 part 4): the range of both point sets' centre
  intensities (the larger maximum when it is 0, as ANTs falls back), with a notice giving both
  values (on the synthetic `igdm` case 131.9 against ANTs' 320.0). `reproduce` as ANTs.
- **D13 / gap:** done. No gap.

### ANTS-66 IGDM's value reads before its intensity arrays — (a)
- **What:** `GetLocalNeighborhoodValue` (the line search's value) computes the neighbourhood's
  centre as `static_cast<SizeValueType>(-0.5 * numberOfVoxelsInNeighborhood) * (D + 1)`: for a
  neighbourhood of more than one voxel (a radius of 1 or more) a negative number converted to
  an unsigned index, and the intensities are read far before both arrays (undefined).
  `GetLocalNeighborhoodValueAndDerivative` uses `+0.5`, the centre.
- **Evidence:** read: `Temporary/itkMeanSquaresPointSetToPointSetIntensityMetricv4.hxx:348-355,
  398-403`; validated (`point-sets/igdm-neighbourhood`, `point-sets/igdm-2d`: expected
  divergences; `point-sets/igdm-2d-radius-0`, a radius of 0, passes).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A4 part 4): the value reads the centre as the derivative
  does, with a notice. `reproduce` takes the two intensities as equal (the intensity term 1),
  with a notice; on one 3D case that equals the oracle's output by chance.
- **D13 / gap:** class (a), the defined part reproduced on request. No gap.

### ANTS-67 IGDM's `kNeighborhood` and `gradientSigma` do nothing — (c?)
- **What:** `IGDM[...,kNeighborhood,gradientSigma]` are parsed; `kNeighborhood` goes to
  `AddMetric` but IGDM's setup never passes it on (one nearest point), and `gradientSigma`
  reaches `ImageIntensityAndGradientToPointSetFilter::SetSigma`, which only the Gaussian
  gradient filter would use; the filter uses central differences
  (`m_UseCentralDifferenceFunction = true`).
- **Evidence:** read: `antsRegistrationTemplateHeader.h:1114-1160`,
  `itkantsRegistrationHelper.hxx:1067-1095`, `Utilities/itkImageIntensityAndGradientToPointSetFilter.hxx:29-95`.
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A5 part 3, 2026-10-22): the value and derivative are the
  means over the `kNeighborhood` nearest moving points, and the gradients are
  `GradientRecursiveGaussianImageFilter` derivatives of sigma `gradientSigma` mm (the filter's
  other branch; `NormalizeAcrossScale` off, the image's direction used; a sigma not above 0
  keeps central differences); a notice names both. `reproduce`: both ignored, as ANTs.
- **Measured** ([ants-velocity.md](ants-velocity.md)): on the point-set phantoms (a shift of
  3.77 mm, given sigmas) the translation error falls from ANTs' 3.77 mm (IGDM does not move)
  to 0.92 mm with 5 neighbours and 0.62 mm with 5 neighbours and gradients of 1.5 mm.
- **D13 / gap:** decided 2026-10-21 (decision log): a defect, corrected by default with a
  switch. Done. No gap.

### ANTS-68 IGDM's derivative lacks the Gaussians' 1/σ² — (c?)
- **What:** the value is `−exp(−½ d²/σ_d²) · exp(−½ Δ²/σ_i²)`; the local derivative is
  `(closest − point) · I · D + I · D · Δ · ∇I` without the `1/σ_d²` and `1/σ_i²` of the
  gradient: its direction is not the value's gradient where the two terms disagree, and its
  size scales with `σ²`.
- **Evidence:** read: `Temporary/itkMeanSquaresPointSetToPointSetIntensityMetricv4.hxx:396-417`.
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A5 part 3): `(c − p)/σ_d² · I·D + I·D·Δ·∇I/σ_i²`, the
  value's gradient (ITK's descent direction, as for the other point-set metrics); a notice.
  `reproduce` as ANTs.
- **Measured:** with one neighbour and central differences (the derivative alone), ANTs' IGDM
  does not move on the phantoms (3.77 mm error, the whole shift: its derivative is no direction
  the line search can descend); corrected 3.30 mm after 40 iterations.
- **D13 / gap:** decided 2026-10-21: a defect, corrected by default with a switch. Done. No gap.

### ANTS-69 Crashes and a hang with point-set metrics — (a)
- **What:** ANTs crashes (a) in a stage of point-set metrics without a fixed mask (the spacing
  of a null virtual image); (b) with warped outputs, `--print-similarity-measure-interval` or
  `--write-interval-volumes` when the first metric is a point-set metric (the observer and the
  resampler use null images); (c) with a point set it cannot read (a message, then a null
  point set); (d) with a Regular or Random sampling strategy in a stage that also holds a
  point-set metric (`SetMetricSamplePoints` casts every metric to an image metric); (e) when the
  transform's parameters become NaN (the k-d tree finds no point and an index past the moving
  set is used; IGDM with ANTS-70). A text point set with a word among its numbers sets the
  stream's fail bit without reaching its end, and the reader loops forever.
- **Evidence:** read: `itkantsRegistrationHelper.hxx` (the virtual domain, the observer),
  `itkImageRegistrationMethodv4.hxx` (`SetMetricSamplePoints`),
  `Utilities/itkLabeledPointSetFileReader.hxx:174`; verified (segmentation faults, the hang);
  validated (`point-sets/icp-no-mask`, `-warped`, `-print-similarity`, `-interval-volumes`,
  `-missing`, `-short-name`, `mattes-regular-then-icp`: rejected by both, ANTs' output up to the
  crash compared; `icp-text-garbage`: an expected divergence).
- **fMRIPrep:** none.
- **larmorx:** prints what ANTs printed up to the crash and stops with a message naming it
  (exit 1); refuses the garbage text file.
- **D13 / gap:** class (a), not reproduced. No gap.

### ANTS-70 IGDM's estimated distance sigma can be 0 — (c?)
- **What:** `EstimateEuclideanDistanceSigma` takes the **standard deviation** of the distances
  from each fixed point to its nearest moving point (Welford's running variance). When every
  distance is the same, identical point sets above all (an image registered to itself), the
  sigma is 0, the distance term `exp(−½ (d/0)²)` is NaN, and so are the parameters after the
  first step.
- **Evidence:** read: `Temporary/itkMeanSquaresPointSetToPointSetIntensityMetricv4.hxx:176-219`;
  verified by larmorx (identical masks: NaN parameters).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A5 part 3): an estimate below one voxel of the virtual
  domain (its smallest spacing; 0 above all) is raised to that voxel, with a notice giving both.
  `reproduce` keeps the estimate; where the parameters become NaN, the nearest-neighbour search
  finds no point and IGDM's `GetPointData` throws ("The corresponding data for point [nan, …]
  (pointId = 18446744073709551615) does not exist."), the stage is dropped (ANTS-49), as in
  ANTs (verified; the NaN signs ANTs prints depend on its compiler: the parity suite masks them).
- **Measured:** a point set registered to itself moved by half a voxel: ANTs' parameters become
  NaN and the stage is dropped; corrected, the registration runs. On the phantoms the estimate
  is below the 2 mm voxel and the floor applies (translation error 3.33 mm against ANTs' 3.77 mm
  with estimated sigmas).
- **D13 / gap:** decided 2026-10-21: a defect, corrected by default with a switch. Done. No gap.


### ANTS-71 `--print-similarity-measure-interval` in SyN stages crashes — (a)
- **What:** the SyN observer computes the full-scale similarity (CC of radius 4 between the
  original images) with the registration's fixed initial transform and the moving composite's
  transforms as it finds them: without `-q` the fixed transform is a null pointer, without a
  moving transform before the stage the composite it reads is empty, and with several metrics
  it casts the multi-metric to an image metric (null). Each is a segmentation fault after the
  first `DIAGNOSTIC` line of the interval.
- **Evidence:** read: `antsDisplacementAndVelocityFieldRegistrationCommandIterationUpdate.h` (the SyN observer's
  `UpdateFullScaleMetricValue`); verified; validated (`syn/print-similarity-crash`,
  `-multi-crash`: rejected by both, ANTs' output up to the crash identical).
- **fMRIPrep:** none (fMRIPrep does not print the similarity).
- **larmorx:** `reproduce` prints what ANTs printed up to the crash and stops with a message;
  corrected (the default), the missing transforms are the identity and the first metric's
  images are compared.
- **D13 / gap:** class (a), not reproduced. No gap.

### ANTS-72 Linear stages after a displacement field are not repeatable — (b)
- **What:** `RegistrationParameterScalesFromPhysicalShift` estimates the scales and the
  learning rate from the corners of the virtual domain only when the moving transform is
  linear; when the composite holds a displacement field (a SyN stage before, `-r field.nii.gz`,
  a restored state), it samples 1000 voxels (`SizeOfSmallDomain`) with
  `ImageRandomConstIteratorWithIndex`, whose Mersenne twister ITK seeds from the clock. Two runs
  of ANTs differ from the first iteration of that stage, `--random-seed` or not.
- **Evidence:** read: `itkRegistrationParameterScalesEstimator.hxx` (`SampleVirtualDomainRandomly`);
  verified (two ANTs runs of `syn/then-linear` differ).
  Also met by the corrections record's ITK-35 references (2026-10-23): ANTs with a B-spline
  transform sampled as a displacement field, then a linear stage, at one thread with
  ANTS_RANDOM_SEED fixed, gives five different transforms in five runs (up to 8.5 mm apart,
  record `ants-registration-corrections`, table "ITK-35's references"); with `time()` and
  `clock()` fixed by a preloaded
  library the runs are identical, and the first metric value of the linear stage is the same in
  every run (its scales differ from the second iteration on). The record runs that reference
  five times and gives the median, the range and ANTs' own spread.
- **fMRIPrep:** none: its linear stages come before SyN.
- **larmorx:** draws the voxels with the stage's seed, so the result is repeatable; the parity
  cases are expected divergences.
- **D13 / gap:** class (b), not reproduced. No gap.

### ANTS-73 Any image is read as an initial displacement field — (e)
- **What:** `itk::ants::ReadTransform` reads a file whose last extension is not a transform
  file's as `Image<Vector<R, D>, D>`. ITK's reader converts whatever the file holds
  (`ConvertPixelBuffer`): a scalar image gives vectors whose components all equal the voxel's
  value (in 2D both "complex" parts), two components in 3D their product in all three
  ("intensity and alpha"), two in 4D only the first vector (the conversion never advances its
  output; the others are uninitialised), more components the first `D`, and an image of fewer
  dimensions is one slice thick. ANTs registers with the result without a word.
- **Evidence:** read: `itkConvertPixelBuffer.hxx:47-160, 290-490, 540-615`; validated
  (`syn/initial-scalar`, `-scalar-2d`, `-field-2d-in-3d`: identical to ANTs with the switch).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A5 part 1): refused with a message naming ANTS-73;
  `reproduce` converts as ITK (the unset vectors of the 4D case are zeros, with a notice).
- **D13 / gap:** done. No gap.

### ANTS-74 `--save-state` after linear stages that follow SyN — (c)
- **What:** the registration state is set only by SyN stages (and `--restore-state`). After a
  SyN stage followed by linear stages, `--save-state` writes the SyN stage's state (its
  composite, fixed-to-middle and moving-to-middle transforms) without the linear stages,
  although the option's description says the state is the composite transform unless the last
  transform is SyN's.
- **Evidence:** read: `antsRegistrationTemplateHeader.h:1301-1341`,
  `itkantsRegistrationHelper.hxx:2197-2205`; validated (`syn/save-state-then-translation`,
  `syn/restore-state-then-translation`: the saved state identical to ANTs' with the switch,
  checked by hand; the cases are expected divergences through ANTS-72).
- **fMRIPrep:** none (fMRIPrep does not save states).
- **larmorx:** corrected by default (A5 part 1): the state holds every transform, as ANTS-50's
  correction does after linear stages; `reproduce` writes ANTs' stale state.
- **D13 / gap:** done. No gap.

### ANTS-75 The observer's transform copies refuse fields and B-spline transforms — (c)
- **What:** `antsRegistrationOptimizerCommandIterationUpdate` copies the fixed and moving
  composites for the full-scale similarity (`--print-similarity-measure-interval`) and for the
  interval volumes (`--write-interval-volumes`) with `CreateAnother()`, `SetParameters`, then
  `SetFixedParameters`. A new displacement field transform has no field when its parameters are
  set, and throws (`Input parameters size (..) does not match internal size (0).`); a new
  B-spline transform has a mesh of 1 (`D·4^D` parameters) and throws for any other mesh
  (`Mismatch between parameters size .. and expected number of parameters ..`). The exception
  ends the stage at its first iteration: with an initial field, or in a
  `GaussianDisplacementField`, `BSplineDisplacementField` or `BSpline` stage, the options cannot
  be used.
- **Evidence:** read: `antsRegistrationOptimizerCommandIterationUpdate.h:256-302, 370`,
  `itkDisplacementFieldTransform.h:281`, `itkBSplineBaseTransform.hxx:50`; validated
  (`displacement-field/gaussian-print-similarity`, `-interval-volumes`,
  `bspline/print-similarity`, and `bspline/print-similarity-mesh-1`, where the copy works).
- **fMRIPrep:** none (fMRIPrep sets neither option).
- **larmorx:** corrected by default (A5 part 2): the similarity and the volumes use the
  transforms as they are, with a notice; `reproduce` fails as ANTs.
- **D13 / gap:** done. No gap.

### ANTS-76 The collapse loses transforms around B-spline transforms — (c)
- **What:** `CollapseCompositeTransform` (`-z 1`, the default) handles linear and
  displacement-field runs. A transform of another category (a `BSplineTransform`) is kept as it
  is but upsets the run logic: the transforms before the first linear transform or field are
  added as they are, and a first linear transform or field that is the queue's last is never
  added (`-r bspline.txt` then a SyN stage: the SyN fields are lost, only `0BSpline.txt` is
  written); after a linear or field run, a B-spline transform following another is never added
  at the end of the queue, and before more linear transforms or fields it joins their run, whose
  collapse throws outside a try block (a crash).
- **Evidence:** read: `itkantsRegistrationHelper.hxx:3896-3992`; validated
  (`bspline-syn/initial-bspline`, `bspline/initial-bspline-syn`,
  `bspline/initial-bspline-syn-composite`: reproduced; corrected, the fields are written).
- **fMRIPrep:** none (fMRIPrep uses no B-spline transform).
- **larmorx:** corrected by default (A5 part 2): every B-spline transform is kept and ends the
  run before it, the linear and field runs around them collapsed as ANTs collapses runs, a
  notice where the result differs; `reproduce` collapses as ANTs and stops where it crashes.
- **D13 / gap:** done. No gap.

### ANTS-77 A B-spline mesh size of 0 — (a)
- **What:** a `BSpline` stage whose mesh has a size of 0, or fewer sizes than dimensions (the
  missing ones read past the end of the vector, `itkantsRegistrationHelper.hxx:3474`), divides
  the physical dimensions by 0: the coefficient grid's spacing is infinite and its geometry NaN,
  vnl prints its SVD warnings ("suspicious return value (3) from SVDC") for every inversion, and
  the registration throws on an image region with garbage indices (`-4611686018427387904`).
- **Evidence:** verified (`BSpline[0.2,0x2x2]`, `BSpline[0.2,2x2]` in 3D: exit 1 after the
  warnings).
- **fMRIPrep:** none.
- **larmorx:** refused with a message (exit 1), after the stage's messages (A5 part 2);
  `bspline/mesh-0` and `bspline/mesh-short` are expected divergences.
- **D13 / gap:** none (class (a): never reproduced).

### ANTS-78 BSplineDisplacementField doubles its base-level mesh — (c?)
- **What:** `-t BSplineDisplacementField[step,updateMesh,totalMesh,order]` takes the meshes "at
  the base level" (the option's help and the log's `updateMeshSizeAtBaseLevel`), but the level
  adaptors set `mesh << (level + 1)`: the base level already uses twice the mesh asked for.
  B-spline SyN and the `BSpline` transform use `mesh << level`.
- **Evidence:** read: `itkantsRegistrationHelper.hxx:1933-1934` (against `:2302-2303` for
  B-spline SyN and `:3493` for `BSpline`); validated (every `displacement-field/bspline-*` case reproduces it).
- **fMRIPrep:** none (fMRIPrep uses no B-spline displacement field).
- **Also:** `BSplineExponential`'s adaptor does the same (A5 part 3).
- **larmorx:** corrected by default (A5 part 3): `mesh << level`, a notice wherever a mesh is
  positive. The corrected stage with twice the mesh is ANTs' stage byte for byte (verified for
  both stages). A coarse mesh at a shrunken level can leave the scales estimator's probe
  nothing (every control point on the pinned boundary): ITK-42, corrected too.
- **Measured:** on the registration phantoms the fields move by up to 3.0 to 5.5 mm (mean 1.1 to
  2.1 mm) for meshes of 3 to 5 or a knot spacing of 12 mm, 0.12 mm for `BSplineExponential`.
- **D13 / gap:** decided 2026-10-21: a defect, corrected by default with a switch. Done. No gap.


### ANTS-79 The time-varying stages read their parameters from the last `-t` — (e)
- **What:** for `TimeVaryingVelocityField` the number of time indices, and for
  `TimeVaryingBSplineVelocityField` the mesh, are parsed from
  `transformOption->GetFunction(0)` (the last `-t` on the command line) instead of the stage's
  own function: with several stages, each takes the last one's.
- **Evidence:** read: `antsRegistrationTemplateHeader.h` (the two cases); validated
  (`time-varying/two-stages`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: each stage its own, a notice where they differ;
  `reproduce` as ANTs.
- **D13 / gap:** class (e), corrected with a switch. No gap.

### ANTS-80 The exponential stages take their sigmas as millimetres — (c)
- **What:** `-s 2x0vox` in an `Exponential` or `BSplineExponential` stage: the stage never calls
  `SetSmoothingSigmasAreSpecifiedInPhysicalUnits`, so the method's default (physical units)
  applies; ANTs logs the sigmas as given.
- **Evidence:** read: `itkantsRegistrationHelper.hxx:3092-3360`; validated (`-s 2x0mm` gives
  the result of `-s 2x0vox` in ANTs: `exponential/sigmas-in-mm`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: the units as given, a notice; `reproduce` as ANTs.
- **D13 / gap:** class (c), corrected with a switch. No gap.

### ANTS-81 `Exp` writes no inverse field — (e)
- **What:** without collapsing, a stage's files are named after the name it was given, and the
  list of transforms with an inverse field has `exponential` but not `exp`: `-t Exp[...] -z 0`
  writes `Warp` and `VelocityField` but no `InverseWarp`.
- **Evidence:** read: `antsRegistrationTemplateHeader.h:1292-1532`; validated
  (`exponential/short-name`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: written, a notice; `reproduce` as ANTs.
- **D13 / gap:** class (e), corrected with a switch. No gap.

### ANTS-82 Three stages sample from the clock — (b)
- **What:** `Exponential`, `BSplineExponential` and `TimeVaryingVelocityField` never call
  `MetricSamplingReinitializeSeed`: a `Regular` or `Random` sampling strategy draws its points
  with ITK's generator seeded from the clock, `--random-seed` and `ANTS_RANDOM_SEED`
  notwithstanding (`TimeVaryingBSplineVelocityField` reseeds through
  `PrepareRegistrationMethod`).
- **Evidence:** read: `itkantsRegistrationHelper.hxx` (the four cases); verified (two runs
  differ); validated (the `*-sampling` cases: expected divergences).
- **fMRIPrep:** none.
- **larmorx:** the registration's seed: repeatable.
- **D13 / gap:** class (b), not reproduced. No gap.


### ANTS-90 Atropos' second k-means changes nothing — (c)
- **What:** with several intensity images, `KMeans` labels the voxels by a k-means of the first
  image, then runs a second k-means on all images. It seeds that one with
  `stats->GetMean(j + 1)` (`Atropos.hxx:1163`): the statistics of the *mask* on the first image,
  so class 1 starts at the mask's mean and the others at 0 (ITK's value for a missing label);
  and it then relabels the voxels from the first classifier's output (`classifier`, not
  `classifier2`, `:1260`). The second k-means is computed and thrown away.
- **Evidence:** read; validated (`kmeans-multivariate`, `log-euclidean`: larmorx reproduces
  ANTs bit for bit with CORE-MATH; corrected, the initial labelling changes).
- **fMRIPrep:** none (sMRIPrep segments one image).
- **larmorx:** corrected by default: the second k-means starts from each class's means in every
  image and its labels are kept, with a notice where they differ; `reproduce` keeps the first
  k-means' labels (A6).
- **D13 / gap:** none.

### ANTS-91 Atropos' Otsu range — (c)
- **What:** `GenerateInitialClassLabelingWithOtsuThresholding` starts the maximum at
  `NumericTraits<float>::min()` (the smallest positive float, not the lowest) and updates it in
  an `else if` after the minimum (`Atropos.hxx:907-922`): a voxel that lowers the minimum never
  raises the maximum, and an image of negative values keeps a maximum of 1.2e-38. The 200-bin
  histogram then misses values or spans an empty range.
- **Evidence:** read; validated (the parity suite's Otsu cases).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: the image's range in the mask, with a notice where it
  differs (A6).
- **D13 / gap:** none.

### ANTS-92 Atropos' random labels outside the mask — (c)
- **What:** `Random` draws a label for every voxel of the image (`Atropos.hxx:622-629`); the
  voxels outside the mask keep theirs until the first update, and enter the classes' first
  estimates.
- **Evidence:** read; validated (`random`, `real/ds000005/random`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: the voxels outside the mask stay unlabelled (the draws
  keep ANTs' order, so the voxels inside get ANTs' labels), with a notice (A6).
- **D13 / gap:** none.

### ANTS-93 Atropos' adaptive smoothing weights in reverse order — (c)
- **What:** `Atropos.cxx:612-637` loops over the `-a` options from the first given to the last
  (the parser stores them in reverse), sets image `count`, but reads its weight from
  `GetFunction(count)`, counted from the last option: with several images, the first gets the
  last option's weight.
- **Evidence:** read.
- **fMRIPrep:** none.
- **larmorx:** corrected by default: each image its own weight, with a notice where they differ
  (A6).
- **D13 / gap:** none.

### ANTS-94 Atropos' outlier filters keep their previous output — (c)
- **What:** the outlier filter is created once and its output list is never cleared.
  `BoxPlotQuantileListSampleFilter::GenerateData` re-runs itself on its own output (an
  `Update` inside `GenerateData`, verified with ITK's code instrumented), so the whiskers come
  from a histogram of the input winsorized at bounds computed from the previous call's values
  plus the kept ones; `GrubbsRosnerListSampleFilter` appends to its output, so Atropos'
  samples of the second and later images are the first image's values, and the sample grows by
  the number of masked voxels at every call (then ANTS-107).
- **Evidence:** read (`antsBoxPlotQuantileListSampleFilter.hxx:46-140`,
  `antsGrubbsRosnerListSampleFilter.hxx`, `Atropos.hxx:1760-1800`); validated (`box-plot`,
  `grubbs-rosner`: identical with CORE-MATH; the multivariate Grubbs case stops identically).
- **fMRIPrep:** none (sMRIPrep uses no outlier handling).
- **larmorx:** corrected by default: each call filters its own input, with a notice where the
  result differs (A6).
- **D13 / gap:** none.

### ANTS-95 ManifoldParzenWindows ignores the posterior weights — (c)
- **What:** `ManifoldParzenWindowsListSampleFunction` builds its Parzen windows from the whole
  sample and `Evaluate` weighs every sample alike: the posterior weights Atropos sets are never
  used, so every class has the same density up to a constant.
- **Evidence:** read (`antsManifoldParzenWindowsListSampleFunction.hxx:175`); validated
  (`manifold-parzen`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: the windows weighed by the posteriors, with a notice (A6).
- **D13 / gap:** none.

### ANTS-96 Partial-volume classes are never re-estimated — (c)
- **What:** `UpdateClassLabeling` re-estimates a partial-volume class only when
  `n == labelSet[d] − 1` (`Atropos.hxx:1413-1421`), `n` the partial-volume class's own index:
  never true. Its Gaussian keeps the means of the initial labelling.
- **Evidence:** read; validated (`partial-volume-likelihoods`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: re-estimated at every iteration from its two classes'
  posteriors, with a notice (A6).
- **D13 / gap:** none.

### ANTS-97 Sparse priors store voxel numbers in float — (c)
- **What:** with `--minimize-memory-usage` the prior probability images are kept as point sets
  whose points are the voxel numbers stored as `float` coordinates: above 2^24 voxels the
  numbers round, and priors land on neighbouring voxels.
- **Evidence:** read (`Atropos.hxx:190-230`, `:279-300`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: exact voxel numbers, with a notice where rounding would
  have moved a prior (A6).
- **D13 / gap:** none.

### ANTS-98 Atropos' K-means range from the mask's label 1 — (c)
- **What:** `KMeans` spreads its initial centres over the first image's range among the
  voxels whose mask value is 1 (`LabelStatisticsImageFilter::GetMinimum(1)`,
  `Atropos.hxx:1011-1012`), although every non-zero voxel is segmented. A mask without 1s (a
  mask of 255s) gives ITK's defaults for a missing label, `FLT_MAX` and `−FLT_MAX`: infinite
  centres in `float`, every voxel in one class, and ITK's LabelMap error.
- **Evidence:** read; validated (`mask-255`: both stop with the same message).
- **fMRIPrep:** none (fMRIPrep's masks hold 0 and 1).
- **larmorx:** corrected by default: the range of the mask's non-zero voxels, with a notice
  where it differs (A6).
- **D13 / gap:** none.

### ANTS-99 Atropos without -d is always 3D — (e)
- **What:** without `-d`, `Atropos.cxx:1710-1712` asks a new image IO for the number of
  dimensions before it has read the file's header; NIfTI's IO answers its default, 3. A 2D or
  4D image is then read as 3D.
- **Also** N4BiasFieldCorrection and DenoiseImage (`N4.cxx:917-919`, `DenoiseImage.cxx:647-649`):
  the same call before the header is read. Found by random testing (2026-10-25,
  `ants-denoise:20261025:188` and `:254`: a 2D and a 4D image without `-d`, written by ANTs as
  3D); until then larmorx used the file's dimension in both modes with no notice. Now the file's
  dimension by default, 3 in `reproduce`, ANTS-99 named in both modes.
- **Evidence:** read; validated (`no-dimension`).
- **fMRIPrep:** none (nipype passes `--image-dimensionality`).
- **larmorx:** corrected by default: the first image's dimension, with a notice (A6).
- **D13 / gap:** none.

### ANTS-100 Vector priors all hold the last component — (c)
- **What:** prior probability images given as one vector image are extracted with one
  `VectorIndexSelectionCastImageFilter`, its index set and `Update`d for each class, and its
  output pointer handed to the filter each time (`Atropos.cxx:242-249`): every class keeps the
  same image, the last component, which each class's normalization then rescales in place.
- **Evidence:** read; validated (`priors-vector`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: each class its component, with a notice (A6).
- **D13 / gap:** none.

### ANTS-101 An unknown posterior formulation runs Socrates — (e)
- **What:** `-p Zeno` matches none of the four names (`Atropos.cxx:344-360`) and Atropos runs
  its default formulation, silently.
- **Evidence:** validated (`unknown-formulation`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: an error naming the four; `reproduce` runs Socrates, with
  a notice (A6).
- **D13 / gap:** none.

### ANTS-102 `--icm [1,2]` aborts — (a)
- **What:** `Atropos.cxx:711` converts the `--icm` option's name to a bool; in the documented
  form `--icm [async,iterations,codes]` the name is empty, the parser throws, and ANTs aborts
  ("Unable to convert '' to type 'b'"). `--icm 1[1,2]` works. nipype's `Atropos` interface
  writes the bracketed form whenever `icm_use_synchronous_update` is set
  (`nipype/interfaces/ants/segmentation.py:219-223`), so such nipype calls abort with ANTs 2.6.5.
- **Evidence:** validated (`icm-brackets`).
- **fMRIPrep:** none (sMRIPrep does not set the ICM options).
- **larmorx:** read as documented; `reproduce` stops with ANTs' message (exit 1) (A6).
- **D13 / gap:** none.

### ANTS-103 The joint shape and orientation model reads an unset coordinate — (a)
- **What:** `JointHistogramParzenShapeAndOrientationListSampleFunction::Evaluate` looks its
  shape and first orientation histograms up at the measurement's first two components (raw
  tensor values, not the eigenvalues and angles the histograms were filled with), at a point
  whose second coordinate it never sets
  (`antsJointHistogramParzenShapeAndOrientationListSampleFunction.hxx:581-608`).
- **Evidence:** read; validated (`joint-shape-orientation`: with the unset coordinate 0, larmorx
  reproduces the oracle's result).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: evaluated at the tensor's normalized eigenvalues and its
  principal direction's angles, where the histograms were filled; `reproduce` takes the unset
  coordinate as 0, with a notice (A6).
- **D13 / gap:** none.

### ANTS-104 ManifoldParzenWindows' local covariances — (c)
- **What:** with a covariance neighbourhood (`ManifoldParzenWindows[s,k,c>0,σ]`) each sample's
  covariance accumulates its neighbours' products into a running matrix whose diagonal is
  doubled at every neighbour and whose lower triangle receives the running upper values.
- **Evidence:** read (`antsManifoldParzenWindowsListSampleFunction.hxx`); validated
  (`manifold-parzen-covariance`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: the weighted local covariance, with a notice (A6).
- **D13 / gap:** none.

### ANTS-105 Minimized memory with priors and a mask crashes — (a)
- **What:** `Atropos.cxx:440` checks the priors against the mask through
  `GetPriorProbabilityImage`, which with `--minimize-memory-usage` rebuilds the prior on the
  first intensity image's grid, before any intensity image is set: a segmentation fault.
- **Evidence:** validated (`priors-minimize-memory`: ANTs killed by SIGSEGV).
- **fMRIPrep:** none.
- **larmorx:** runs; `reproduce` stops where ANTs crashes, with a message (A6).
- **D13 / gap:** none.

### ANTS-106 Partial-volume classes with an MRF hardly win a voxel — (c)
- **What:** with `--use-partial-volume-likelihoods 1`, `ComputeMRFDeltaMatrix`
  (`Atropos.hxx:546-606`) gives two labels of one partial-volume set −1, the same label −2 and
  any other pair +1; it compares the *tissue* labels of each set, never the partial-volume
  class's own label, so a partial-volume label is +1 against every neighbour. No voxel starts
  with a partial-volume label, the MRF makes them improbable everywhere, and the first update
  stops: "Updating the class labeling resulted in 3 non-zero label sets but 5 is requested".
  Without the MRF (`-m [0,...]`) partial-volume classes work.
- **Evidence:** read; validated (`partial-volume-with-mrf`: both stop identically;
  `partial-volume-likelihoods` without the MRF: identical with CORE-MATH); measured on a phantom
  of known fractions (the record's `partial-volume-phantom-mrf-*`): with the MRF at 0.1, ANTs
  labels Dice 0.295 and 0.405 of the two partial-volume classes and 94.0 % of the voxels as the
  truth, corrected 0.862, 0.805 and 97.7 %; at 0.3 ANTs stops, corrected 0.835, 0.801, 97.8 %
  (record); sMRIPrep's call with partial-volume classes stops in ANTs on fMRIPrep's T1w of
  ds000005 and ds005040, and runs corrected.
- **fMRIPrep:** none.
- **larmorx:** corrected by default (2026-10-23, the user's decision of 2026-10-22): a
  partial-volume label is a member of its own set, −1 with its two tissues, −2 with itself, +1
  with any other label; a notice wherever partial-volume classes meet the MRF; `reproduce` keeps
  ANTs' energies (and its stop).
- **D13 / gap:** done. No gap.
### ANTS-107 Grubbs-Rosner's grown sample is weighed with uninitialized memory — (a)
- **What:** with Grubbs-Rosner the samples grow by the masked voxels at every update
  (ANTS-94). `UpdateClassLabeling` allocates the weights for the grown sample
  (`WeightArrayType weights(totalSampleSize)`, a `vnl_vector` left uninitialized) and sets those
  of the masked voxels only (`Atropos.hxx:1361-1372`): from the second update on, the weighted
  means and covariances include whatever the heap held. The same command line gives different
  posteriors when only the length of the output paths changes (18,700 of 35,551 posterior
  values between output directories of 139 and 145 characters; with fresh memory the extra
  weights are 0).
- **Evidence:** verified (`grubbs-rosner` and `grubbs-rosner-outliers` at several output
  paths).
- **fMRIPrep:** none.
- **larmorx:** not met by default (ANTS-94 corrected: the sample does not grow); `reproduce`
  weighs the extra samples 0, what a fresh allocation holds, with a notice (A6). The parity
  cases report ANTs' values without requiring them.
- **D13 / gap:** none.

### ANTS-110 antsAI's blob landmarks test displacement lengths, not distances — (c)
- **What:** `GetTransformFromFeatureMatching` keeps a matched blob pair as a landmark when at
  least 3 other pairs have a "distance ratio" within 0.1 of 1. Its comment, and ImageMath's
  `MatchBlobs` (`ImageMath_Templates.hxx:14320-14366`), mean the ratio of the distances between
  two pairs' blobs in the moving and in the fixed image (a rigid motion preserves them), but the
  code divides the squared lengths of the two pairs' displacements:
  `|f_j − m_j|² / |f_i − m_i|²` (`antsAI.cxx:551-552`, assigned symmetrically inside the double
  loop, so `r(i, j)` ends as the smaller over the larger by index). For a pure translation every
  true pair has the same displacement and the test happens to be strict; for any rotation the
  displacements differ and ANTs keeps no pair, or the wrong ones.
- **Evidence:** read; validated (record `ants-ai`, category `blobs`, and
  `real/ds000005-sub-01/blobs-t1w-*`): a phantom rotated by 7° and 4°, ANTs' rigid fit 34 mm
  and its affine fit 653 mm off; a T1w rotated by 8°, no landmark (ANTS-114: NaN); corrected,
  the phantom keeps no landmark (an error) and the T1w (rotated by 8° in millimetres) a rotation
  of 8.5°, 1.0 mm from the truth on average (record, "Blob alignment against the known
  transforms"; evidence page).
- **fMRIPrep:** none (fMRIPrep does not run `antsAI -b`).
- **larmorx:** corrected by default (2026-10-23): the ratio of the distances,
  `|m_i − m_j|² / |f_i − f_j|²`, a notice where ANTs' test keeps other pairs; `reproduce` keeps
  ANTs' test. For a translation the corrected test admits a pair matched to a neighbouring blob
  (the T1w's shifted copy: 11 landmarks instead of 10, 1.2 mm off on average where ANTs is
  exact).
- **D13 / gap:** done. No gap.

### ANTS-111 antsAI pairs the first blobs again once the correlations run out — (c)
- **What:** the pairing loop takes `arg_max` of the correspondence matrix and zeroes the chosen
  row and column; once every entry is 0, `arg_max` returns entry (0, 0), and while the moving
  blob 0 passes the radius and brightness tests the loop pairs fixed blob 0 with moving blob 0
  again, at every step, until it has `m` pairs or has tried every fixed blob
  (`antsAI.cxx:499-525`).
- **Evidence:** read; validated (the phantoms of the record, the noise case: ANTs' pairs end in
  repeated (0, 0)).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (2026-10-23): the pairing stops when no positive
  correlation is left, a notice with the number of pairs ANTs adds; `reproduce` keeps them.
- **D13 / gap:** done. No gap.

### ANTS-112 antsAI's blob detector does not keep the strongest maxima — (c)
- **What:** `MultiScaleLaplacianBlobDetectorImageFilter` keeps per work unit a min-heap of at
  most N blobs and merges the heaps after each scale. (1) After each scale the weakest blob
  kept becomes the threshold every later scale's candidates must exceed
  (`itkMultiScaleLaplacianBlobDetectorImageFilter.hxx:161-163`), even while fewer than N blobs
  are kept, so weaker maxima of later scales are dropped although there is room. (2) While a
  heap fills, its threshold is not updated (`:296-307`); the first candidate after it is full
  is compared with the stale threshold instead of the heap's weakest value, and a weaker
  maximum can push out the heap's weakest one.
- **Evidence:** read; the corrected and ANTs' lists are computed from the same candidates
  (`larmorx_image::blobs`), unit tests on constructed scale stacks; on the record's phantoms and
  real images the largest scales already fill the list and the two agree (no notice).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (2026-10-23): the N strongest maxima, a notice where the
  lists differ; `reproduce` keeps ANTs' list.
- **D13 / gap:** done. No gap.

### ANTS-114 antsAI's rigid blob alignment without landmarks writes NaNs — (c)
- **What:** with no landmark, ITK's rigid landmark fits (`VersorRigid3DTransform`,
  `Rigid2DTransform`) divide the landmarks' sums by their count, 0, and the transform is NaN;
  antsAI starts its search from it and writes a transform of NaNs, exit 0. (The affine fit
  throws instead: "insufficient number of landmarks", which antsAI does not catch: it aborts.)
- **Evidence:** read (`itkLandmarkBasedTransformInitializer.hxx`); validated (the T1w rotated by
  8°, the noise and constant cases).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (2026-10-23): an error ("no blob pair kept its distances to 3
  others: there is no landmark for the rigid fit"), exit 1; `reproduce` writes ANTs' NaNs.
- **D13 / gap:** done. No gap.

### ANTS-115 antsAI dereferences a null transform when a blob list is empty — (a)
- **What:** when either image has no blob, `GetTransformFromFeatureMatching` prints "The moving
  image or fixed image blobs list is empty." and returns a null pointer
  (`antsAI.cxx:471-475`), which the caller dereferences (`:918`, `:928`): a crash.
- **Evidence:** read.
- **fMRIPrep:** none.
- **larmorx:** prints ANTs' message and refuses (exit 1), in both modes (class (a)).
- **D13 / gap:** class (a), not reproduced. No gap.

### ANTS-116 antsAI compares blob patches possibly reflected — (c)
- **What:** `PatchCorrelation` turns the moving patch onto the fixed one with Wahba's
  `A = V·Uᵀ` of the patches' principal axes (`antsAI.cxx:228-262`), without the determinant
  check that antsAI's own principal-axes alignment makes (`:1001-1023`); and the axes come from
  `vnl_symmetric_eigensystem`, whose eigenvectors' signs are arbitrary. Identical patches can
  then be compared reflected or turned by 180°: on fMRIPrep's T1w of ds000005 against its own
  shifted copy, only 4 of 11 identical blob pairs correlate at 1.
- **Evidence:** read; verified (the blob probe and `lx.ants.blob_alignment`); measured
  ([investigation](../../validation/investigations/ants-116-blob-orientation/README.md)): of the
  identical blob pairs whose patches fit in both images, ANTs correlates 4 of 13 at 1 on the T1w
  and its shifted copy (5 of 19, 14 of 28 on the 3D and 2D phantoms), the correction all of them.
- **fMRIPrep:** none.
- **larmorx:** corrected by default (2026-10-23, rule A): every sign combination of the moving
  patch's axes (4 in 3D, 2 in 2D), each with Kabsch's proper rotation, the largest correlation
  kept; ANTs' rotation is one of the candidates when it is proper (its correlation reused bit for
  bit), a reflection never is. Named where the pairs, the landmarks or the transform change;
  `reproduce` keeps ANTs' method. With it the blob alignment finds every translation exactly, the
  3D rotated phantom 0.50 mm off (ANTs 34 mm), the 2D one 0.85 mm off (ANTs 6.2 mm), the rotated
  T1w 1.08 mm off (ANTs: no landmark).
- **D13 / gap:** done. No gap.

### ANTS-160 ResampleImage reads missing Gaussian sigmas past their list — (a)
- **What:** `ResampleImage d in out size 1 2 <sigmas>` copies `ImageDimension` sigmas from
  `ConvertVector(argv[7])` (`ResampleImage.cxx:178-182`) whatever its length: with fewer values
  than dimensions it reads past the end of the vector. With the heap's contents (in practice
  NaN or 0) the Gaussian weights are NaN, vnl prints "vnl_gamma_cont_frac : Failed to converge
  in 100 steps" for each evaluation, and ANTs writes an image of zeros (an integer type) or NaN,
  exit 0.
- **Evidence:** read; verified (random testing, `ants-resample-image:trial1:5`; `2 1` and
  `2 1x1` in 3D; `validation/investigations/difftest/probe_resample_sigma.py`).
- **fMRIPrep:** none (no Gaussian `ResampleImage`).
- **larmorx:** refused in both modes, the message naming ANTS-160 (2026-10-25); the permanent
  case `difftest/gaussian-sigmas-short` is an expected divergence.
- **D13 / gap:** none (class (a): never reproduced; its ANTs runs are never cached).

### ANTS-161 ResampleImage's Gaussian interpolation with a zero or negative sigma — (c)
- **What:** a sigma or alpha of 0 or less (`… 2 0x0x0`, `… 2 1x1x1 0`) makes ITK's
  `GaussianInterpolateImageFunction` divide by zero: infinite scaling, NaN error-function
  weights (vnl prints its convergence messages for each), an image of NaN (zeros once cast to an
  integer type), exit 0. A negative sigma also becomes the pixel type through ANTS-30 (`-1`:
  "Unsupported pixel type").
- **Evidence:** verified (`probe_resample_sigma.py`).
- **fMRIPrep:** none.
- **larmorx:** refused in both modes ("Gaussian sigma and alpha must be positive"), as the Python
  API always did. Decided by rule B (the input makes no sense, ANTs silently writes NaN) on
  2026-10-25.
- **D13 / gap:** the switch: `reproduce` should give ANTs' NaN image (and vnl's messages).

### ANTS-162 Lattices, paddings and grids sized from the physical extent, unchecked — (c)
- **What:** with `-b [distance, order]`, N4BiasFieldCorrection (`N4BiasFieldCorrection.cxx:
  253-280`) gives each axis `ceil((n - 1) spacing / distance)` spans and pads the image by
  `(spans distance - domain) / spacing + 0.5` voxels so the domain is a whole number of spans;
  ITK's N4 filter fits a lattice of `spans 2^level + order` control points per axis at each
  fitting level (one per `-c` entry, 4 by default). ResampleImage and ResampleImageBySpacing
  make an output grid of `extent / spacing` voxels per axis. Nothing bounds any of them. A
  distance far below the extent (a header in metres: the extent 1000 times what it looks)
  gives billions of control points; a distance far above an axis's extent pads that axis by up
  to `distance / spacing` voxels (a 4D image's time axis in seconds, a header in micrometres);
  millimetre output voxels for an image in metres give billions of voxels. The allocation
  succeeds (Linux overcommits) and the program fills the machine while it writes it, until the
  kernel stops it.
- **Evidence:** measured (differential random testing, 2026-10-25). `ants-n4:20261025:24`
  (`-d 4 -s 3 -b [20,3]`, a 14×28×23×7 image of 4×1×1 m voxels, TR 3 s: 52×27×22 m and 18 s)
  grew to 28 GB resident in four minutes on the first night and took the machine down; random
  testing now holds every case in a memory box. `validation/investigations/difftest/
  n4_memory.py` on smaller variants of its input (each run in a cgroup leaf of its own, peak from
  `memory.peak`): ANTs needs 17 bytes per control point of the largest level and 25 per padded
  voxel, larmorx 12 and 21; 3.3·10⁻⁷ s (ANTs) and 2.6·10⁻⁷ s (larmorx) per control point and
  iteration; the replica bit-identical to ANTs in every variant both finished
  (`docs/findings/ants-n4.md`, "Memory"). The case itself needs 246 GiB at its first level and
  344 TB at its fourth (larmorx 174 GiB and 243 TB), about 72 hours of computation at the first
  level: beyond any machine, like `:56` (2.6 TB) and `:108` (5 TB). ResampleImageBySpacing
  (`scaled_memory.py`): 7.3 bytes per output voxel for ANTs, 12.5 to 16 for larmorx before the
  memory work of the same day, which brought every resampler call measured to ANTs' peak plus
  the interpreter's few MiB ([ants-image-programs.md](ants-image-programs.md), "Memory against
  ANTs").
- **fMRIPrep:** none.
- **larmorx:** the method is kept (rule C: the memory is the work asked for; nothing in the
  result is wrong): the same lattice, padding and grid, the replica bit-identical. By default
  (D13: a crash is never reproduced by default, and exhausting the machine is one) a guard
  computes the bytes larmorx will need before it allocates (`larmorx_core::alloc::check_plan`:
  the largest lattice and the padded image for N4, the output grid for the resamplers) and,
  when they exceed the machine's physical memory or `LARMORX_MEMORY_LIMIT`, stops at once with
  the GiB needed and the likely cause ("the image's voxels are 4000 x 1000 x 1000 x 3 mm, the
  fourth axis in s: it spans 52000 x 27000 x 22000 x 18 against a spline distance of 20 (a
  header whose units are metres or micrometres makes an image 1000 times larger or smaller than
  it looks)"), naming ANTS-162. Every case that fits is unchanged, bit for bit. `reproduce`
  attempts it as ANTs does. Permanent cases `difftest/lattice-beyond-any-machine-4d-metres`,
  `-3d-metres` and `-order-5` (n4:24, :56, :108) expect the guard's error; neither ANTs nor
  larmorx's `reproduce` runs on them. Decided 2026-10-25 (orchestrator, by the rules).
- **D13 / gap:** none. Follow-up (D11): a sparse lattice with the padding kept virtual (a control
  point without data in its support stays 0, and so do its refinements) would give the same
  result in memory proportional to the data.

### ANTS-163 A mask of another size is read at the image's indices — (a)
- **What:** ImageMath's `Normalize` with a mask and `TruncateImageIntensity` with a mask read the
  mask with `GetPixel` at each image voxel's index; a mask smaller than the image (a 3D mask for
  a 4D image of more than one volume: `ImageMath 4 out Normalize a.nii mask.nii`) is read
  outside its buffer.
- **Evidence:** read; verified (random testing, `ants-image-math:20261025:14`: ANTs exit 0 on a
  1×1×1×2 image with a 1×1×1 mask).
- **fMRIPrep:** none.
- **larmorx:** refused in both modes (as before), the message now naming ANTS-163 (2026-10-25).
- **D13 / gap:** none (class (a)).

### ITK-18 The joint-histogram MI swaps its marginals — (c)
- **What:** `JointHistogramMutualInformationImageToImageMetricv4::InitializeForIteration` sums
  the joint density along its first index (the fixed image's bin) into what it calls the
  fixed image's marginal, and along the second into the moving image's: each image gets the
  other's marginal. `ComputeValue` (`p(f,m) log p(f,m) / (p_f · p_m)`) and the derivative
  (`p_m` at the moving value) use them under their names, so the value is not the mutual
  information and the derivative not its gradient (unless the two marginals agree).
- **Evidence:** read: `itkJointHistogramMutualInformationImageToImageMetricv4.hxx:263-295`;
  validated (`metrics/mi2*`: reproduced bit for bit; corrected, a 5-iteration affine changes
  its parameters by up to 0.06).
- **fMRIPrep:** none (fMRIPrep and its libraries use `Mattes` and `CC`).
- **larmorx:** corrected by default (A4 part 2): each image gets its own marginal, with a
  notice; `reproduce` swaps them as ITK does.
- **D13 / gap:** done. No gap.

### ITK-19 A start point that throws keeps the previous value — (c)
- **What:** `MultiStartOptimizerv4::ResumeOptimization` catches an exception in a start point
  (a warning), skips `m_CurrentMetricValue = GetValue()`, and still compares the stale value
  with the minimum: the start point that threw gets the previous start point's value (0 before
  the first), so a first start point that throws stays the best unless another value is below
  0, and the observer's `metricValues[bestIndex]` can point at another start point's value or
  past the end of the list.
- **Evidence:** read: `itkMultiStartOptimizerv4.hxx:160-225`; verified (fMRIPrep's BOLD
  `init_aff`, ds000005 run 1: start points 66 and 213 throw, reproduced bit for bit);
  validated (`real/ds000005-sub-01/bold-mixedgamblestask-run-01`).
- **fMRIPrep:** possible: in the run above the throwing start points were not the best.
- **larmorx:** corrected by default (A4 part 3): start points that throw take no part, a notice
  when ITK would have kept one as the best; `reproduce` as ITK.
- **D13 / gap:** done. No gap.

### ITK-20 The Mattes metric is unusable after a refused histogram spacing — (a)
- **What:** the Mattes threader allocates its joint histogram as an image whose spacing is the
  two bin sizes; when the analysis region has one intensity or none (an empty mask: the range
  stays `[FLT_MAX, −FLT_MAX]`), `ImageBase::SetSpacing` throws (ANTs builds ITK with
  `ITK_LEGACY_REMOVE`, so negative spacings throw too) after the image was created without a
  buffer, and the next evaluation of the metric crashes in `FillBuffer`.
- **Evidence:** read: `itkMattesMutualInformationImageToImageMetricv4GetValueAndDerivativeThreader.hxx:96-124`,
  `itkImageBase.hxx:75-92`; verified (an instrumented `antsAI`: the second start point's
  `FillBuffer` on a null buffer, exit −11).
- **fMRIPrep:** none.
- **larmorx:** the first evaluation throws ITK's exception; where ITK would crash next, larmorx
  refuses (A4 part 3).
- **D13 / gap:** class (a), not reproduced. No gap.

### ITK-21 The learning rate carries over between start points — (c; c? until 2026-10-17)
- **What:** `antsAffineInitializer` gives its local optimizer scales with `SetScales` and no
  scales estimator, so `GradientDescentOptimizerv4` never re-estimates the learning rate: the
  rate the golden-section line search leaves at the end of one start point is where the next
  one starts. Each start point's result depends on the one before it.
- **Evidence:** read: `antsAffineInitializer.cxx:405-470`,
  `itkGradientDescentOptimizerv4.hxx` (`EstimateLearningRate` returns without an estimator);
  validated (every `search/*` case of `ants-affine-initializer` reproduces it bit for bit).
- **fMRIPrep:** every niworkflows initialization without an initial transform.
- **larmorx:** corrected by default (2026-10-17, the user's decision of that day: a multi-start
  search compares its start points, so each must be evaluated alike and independently of their
  order): every start point's local search begins at the configured learning rate, 0.1
  (`multistart::Corrections::restart_learning_rate`). The search also runs the other way, to
  name ITK-21 exactly where the correction changes the result, saying whether another start
  point is chosen or the same one ends elsewhere; this doubles the search's time (only with a
  local search and more than one start point). `reproduce` carries the rate over, as ITK
  does, bit for bit. On niworkflows' arguments with the MNI template and fMRIPrep's T1w, the
  same start point (14 of 16) is chosen either way and its parameters move by up to about 1.9.
- **D13 / gap:** done (2026-10-17): corrected by default, `reproduce` gives ITK's carry-over.
  No gap.

### ITK-22 A label the moving set lacks stops the stage — (c)
- **What:** `LabeledPointSetToPointSetMetricv4` runs one metric per label common to both point
  sets. Label sets that differ give the warning "The label sets are not bijective" at every
  level's `Initialize`; then the first fixed point whose label the moving set lacks throws
  "Label not found in common label set" in `GetLocalNeighborhoodValue` or its derivative, and
  the stage is dropped (ANTS-49): one stray label ends the registration.
- **Evidence:** read: `itkLabeledPointSetToPointSetMetricv4.hxx:84-117, 225-236`; validated
  (`point-sets/icp-not-bijective`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A4 part 4): fixed points of labels the moving set lacks take
  no part, with a notice (an error when no label is common, where nothing can be matched).
  `reproduce` throws ITK's exception, as ANTs. In SyN stages (A5 part 1) the moving-to-middle
  update swaps the sets, so a label only the moving set has throws too (in the second
  evaluation; `syn-point-sets/icp-moving-extra-label`); the correction applies both ways. A SyN
  stage's exception is not dropped (ANTs exits 1).
- **D13 / gap:** done. No gap.

### ITK-23 An identity covariance keeps the univariate prefactor — (c)
- **What:** a new `GaussianMembershipFunction` has the identity covariance and the univariate
  prefactor `1/√(2π)`; `SetCovariance` returns early when the covariance it is given equals the
  one it has, so a Gaussian of identity covariance keeps `1/√(2π)` instead of `(2π)^(−D/2)`.
  JHCT sets the identity times `pointSetSigma²` for isotropic covariances: with a sigma of 1,
  every Gaussian of the density has the wrong normalisation.
- **Evidence:** read: `Modules/Numerics/Statistics/include/itkGaussianMembershipFunction.hxx:32,
  103-107, 133`; validated (`point-sets/jhct-isotropic`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A4 part 4): the covariance is set like any other, with a
  notice (the synthetic case's transform moves by 1e-14). `reproduce` as ITK.
- **D13 / gap:** done. No gap.

### ITK-24 JHCT's number of points leaves out the fixed ones — (c?)
- **What:** `Initialize` computes `m_TotalNumberOfPoints = m_NumberOfValidPoints + moving points`
  for its prefactors, but `m_NumberOfValidPoints` is only counted later, in
  `InitializeForIteration`: at `Initialize` it is 0, so the total is the moving points alone.
- **Evidence:** read: `itkJensenHavrdaCharvatTsallisPointSetToPointSetMetricv4.hxx:41-63`,
  `itkPointSetToPointSetMetricWithIndexv4.hxx` (`InitializeForIteration`); validated (every JHCT
  case reproduces it).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A5 part 3): the clone's valid fixed points (all of its
  label's: a clone has no virtual domain) plus its moving points; a notice. `reproduce` as ITK.
- **Measured:** the total scales the value and the derivative alike, which the line search and
  the learning rate cancel: parameters within 1.1e-5 of ITK's (isotropic, sigma 2).
- **D13 / gap:** decided 2026-10-21: a defect, corrected by default with a switch. Done. No gap.

### ITK-25 The Parzen covariances read past their neighbours — (a)
- **What:** `ManifoldParzenWindowsPointSetFunction::SetInputPointSet` asks the points locator
  for `m_CovarianceKNeighborhood` (5) neighbours and loops over 5 entries of the returned list,
  which is shorter when the point set (one label's points) has fewer: a read past its end.
- **Evidence:** read: `itkManifoldParzenWindowsPointSetFunction.hxx:86-117`.
- **fMRIPrep:** none.
- **larmorx:** uses the neighbours there are, in both modes, with a notice (the read's values
  are undefined in ITK).
- **D13 / gap:** class (a), not reproduced. No gap.

### ITK-26 The Parzen covariances count the diagonal twice — (c)
- **What:** the anisotropic covariance loop `for (m) for (n = m; …) { Cout(m, n) += c;
  Cout(n, m) += c; }` adds each diagonal product twice: the diagonal is doubled against the
  off-diagonal terms, a covariance that is not the weighted covariance of the neighbours.
- **Evidence:** read: `itkManifoldParzenWindowsPointSetFunction.hxx:106-114`; validated (every
  anisotropic JHCT case).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A4 part 4): once, with a notice (on the synthetic cases the
  transform moves by 0.027 to 0.047). `reproduce` as ITK.
- **D13 / gap:** done. No gap.

### ITK-27 Adding compensated sums adds the compensation first — (d)
- **What:** `CompensatedSummation::operator+=(const Self &)` adds the other sum's compensation,
  then its sum, as two elements; the per-thread sums of the point-set metrics are combined so.
  The result differs from the exact sum by rounding, and with the thread count.
- **Evidence:** read: `Modules/Core/Common/include/itkCompensatedSummation.hxx:104-109`,
  `itkPointSetToPointSetMetricWithIndexv4.hxx:179-215`.
- **fMRIPrep:** none.
- **larmorx:** reproduces it for its one work unit (ANTs' one-thread result).
- **D13 / gap:** not D13 (D11).

### ITK-28 JHCT tests alpha = 1 two ways — (c)
- **What:** `Initialize` divides the prefactor by `alpha − 1` when `m_Alpha != 1.0`;
  `ComputeValueAndDerivative` takes the logarithm (the Shannon case) when
  `Math::AlmostEquals(m_Alpha, 1)`, within 4 ulps. An alpha within 4 ulps of 1, not 1, gets the
  logarithm and a prefactor divided by almost 0.
- **Evidence:** read: `itkJensenHavrdaCharvatTsallisPointSetToPointSetMetricv4.hxx:59-62, 121`;
  validated (`point-sets/jhct-alpha-1`: exactly 1, both tests agree).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A4 part 4): both test `AlmostEquals`, with a notice.
  `reproduce` as ITK.
- **D13 / gap:** done. No gap.

### ITK-29 The Parzen kernel sigma is used as a variance — (c?)
- **What:** each point's initial Gaussian has the covariance `identity × m_KernelSigma` (ANTs
  sets 10): the sigma unsquared, where the regularisation sigma is squared
  (`Math::sqr(m_RegularizationSigma)`).
- **Evidence:** read: `itkManifoldParzenWindowsPointSetFunction.hxx:56-60, 129, 138`,
  `itkantsRegistrationHelper.hxx:1058`.
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A5 part 3): the kernel covariance `σ²·I` (100·I for ANTs'
  10); a notice where the local covariances are used (anisotropic). `reproduce` as ITK.
- **Measured:** with ITK-24 and ITK-26 corrected too, the translation error on the phantoms
  goes from 0.027 to 0.010 mm (sigma 1, α 1.1) and from 0.104 to 0.058 mm (sigma 2, α 1.5).
- **D13 / gap:** decided 2026-10-21: a defect, corrected by default with a switch. Done. No gap.


### ITK-30 GC with a displacement field: the whole derivative in one voxel — (c)
- **What:** `CorrelationImageToImageMetricv4` is meant to refuse transforms of local support
  (its constructor checks, before any transform is set, so the check never fires). With SyN's
  displacement fields its per-thread sums are sized for every parameter but indexed by the
  local parameter, so every point's `f·g` and `m·g` terms go to the first `D` entries and the
  whole vector is then scaled: only the first voxel's update is not 0, and the stage barely
  moves.
- **Evidence:** read: `itkCorrelationImageToImageMetricv4HelperThreader.hxx`,
  `itkCorrelationImageToImageMetricv4.hxx` (constructor); validated (`syn/gc`: identical to
  ANTs with the switch).
- **fMRIPrep:** none (fMRIPrep's SyN stages use CC).
- **larmorx:** corrected by default (A5 part 1): each voxel gets its own point's terms;
  `reproduce` as ITK, with a notice.
- **D13 / gap:** done. No gap.

### ITK-31 SyN keeps a stale mask for the role without one — (c)
- **What:** `SyNImageRegistrationMethod::ComputeMetricGradientField` resamples and sets the
  fixed and moving masks only for the roles that have one (`if (fixedImageMasks[n])`). With a
  fixed mask and no moving mask (or the reverse), the metric object keeps the mask set by the
  previous call; since SyN swaps the roles, the second call of each iteration, and every call
  from the second iteration on, sees a resampled mask where the stage has none.
- **Evidence:** read: `itkSyNImageRegistrationMethod.hxx:368-426, 502-557`; validated
  (`syn/fixed-mask-only`, `syn/moving-mask-only` on a mask of another grid: identical to ANTs
  with the switch).
- **fMRIPrep:** every run: sMRIPrep's brain extraction (`antsBrainExtraction`) gives its SyN
  stage a fixed mask only (`--masks [template mask, NULL]`), so from the second evaluation the
  metric's moving role keeps the fixed mask resampled for the previous evaluation. Corrected,
  ds000005's brain extraction (full size) keeps its affine transform and its field moves in 79 %
  of the voxels by a median of 0.0004 mm, at most 0.18 mm (0.02 % of the voxels by more than
  0.1 mm), well inside ANTs' own thread band; the full record's fix pass names ITK-31 in all ten
  brain extractions (small and full size).
- **larmorx:** corrected by default (A5 part 1): a role without a mask has none; `reproduce` as
  ITK, with a notice.
- **D13 / gap:** done. No gap.

### ITK-32 The labelled point-set metric keeps its first per-label metrics — (c)
- **What:** `LabeledPointSetToPointSetMetricv4::Initialize` clones one metric per common label,
  initialises it (in tangent space, its moving points mapped into the virtual domain) and
  appends it to `m_PointSetMetricClones`, which is never cleared; the evaluations look a label
  up by its position in the common labels and use the first clones. SyN initialises the metric
  twice per iteration, so every evaluation compares with the moving points as the stage's first
  evaluation mapped them, and the moving-to-middle update compares the moving points with
  themselves. (In linear stages the clones' moving points are not mapped, so it does not
  matter.)
- **Evidence:** read: `itkLabeledPointSetToPointSetMetricv4.hxx:44-124`; validated
  (`syn-point-sets/icp`, `pse`, `jhct` and the others: identical to ANTs with the switch).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A5 part 1): each evaluation uses its own initialisation's
  metrics; `reproduce` as ITK, with a notice.
- **D13 / gap:** done. No gap.

### ITK-33 Point-set metrics among several metrics get identity transforms in SyN — (c)
- **What:** in `ComputeMetricGradientField`, a point-set metric of a multi-metric is given the
  fixed and moving composites (`multiMetric->SetFixedTransform`, which sets every metric's),
  then, because the multi-metric is not itself a point-set metric, every metric of it gets the
  identity displacement field transforms meant for the pre-resampled images. A point-set metric
  among several is thus evaluated where its points were read: it never sees the initial
  transforms or the deformation (the single-metric path excludes point sets from the identity).
- **Evidence:** read: `itkSyNImageRegistrationMethod.hxx:316-328, 566-590`; validated
  (`syn-point-sets/cc-and-icp`, `icp-and-cc`: identical to ANTs with the switch).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A5 part 1): the point-set metrics are evaluated through the
  composites, as a single point-set metric is; `reproduce` as ITK, with a notice.
- **D13 / gap:** done. No gap.

### ITK-34 Point-set derivatives added into the field without synchronisation — (b)
- **What:** `CalculateValueAndDerivative` splits the fixed points into one range per work unit
  and, for transforms of local support, adds each point's derivative into the shared derivative
  array (`StorePointDerivative`, `field[offset + i] += ...`) from all the threads at once. Two
  points of different ranges at the same virtual voxel race: SyN with ICP gave three different
  fields in three runs at 4 threads (one of them the one-thread field) and two in two runs at 8
  (`syn-point-sets/icp`; the records' thread band, 0.023 to 0.025 mm).
- **Evidence:** read: `itkPointSetToPointSetMetricWithIndexv4.hxx:275-377, 437-466`; verified
  (2026-10-19: seven runs of the same command at 1, 4 and 8 threads).
- **fMRIPrep:** none (no point-set metric).
- **larmorx:** the points in order, as one thread adds them, at any thread count.
- **D13 / gap:** class (b), not reproduced. No gap.

### ITK-01 `Math::Floor` of tiny negative values — (c)
- **What:** on x86-64 `itk::Math::Floor` (and `vnl_math::floor`) is
  `round_half_to_even(2x − 0.5) >> 1`; for x in [−2⁻²⁶, 0) in float ([−2⁻⁵⁵, 0) in double) it
  gives 0, not −1, so 4D linear interpolation (`EvaluateUnoptimized`) mixes in the next voxel
  with a tiny negative weight.
- **Evidence:** read: `itkMathDetail.h:414-422`; verified (the last 7 voxels of a 4D case).
- **fMRIPrep:** none seen.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): the exact floor (`larmorx_core::IndexFloor`, in the 4D linear
  paths of `larmorx_ants::resample`, antsApplyTransforms' displacement-field and windowed-sinc
  lookups, and DenoiseImage's noise resampling). The two floors differ in the last bits of a
  value at most, and mostly not at all once it is stored, so each output voxel that met a
  differing floor is computed again with the other one, and the warning counts the voxels
  whose stored value changed. `reproduce` takes ITK's floor
  (`larmorx_image::grid::{vnl_floor_f32, itk_floor_f64}`, `ItkReal::itk_floor`).
- **D13 / gap:** done, except the notice in antsRegistration's displacement-field lookups
  (`larmorx_registration::field::FieldXfm`, each lookup with a floor of its own whose counts are
  dropped): random testing found a field value one float ulp from ANTs' by default, with no
  notice (`ants-registration:trial2:35`; `reproduce` exact).

### ITK-02 Extra dimensions are read with an identity direction — (c)
- **What:** a file with more dimensions than the program's `D` is read as its first
  `D`-dimensional block with the ImageIO's default (identity) direction; origin and spacing are
  kept. `ImageMath 3 ... m bold.nii.gz 2` writes the first volume axis-aligned, even if the BOLD
  is oblique.
- **Evidence:** read: `itkImageFileReader.hxx` (`GenerateOutputInformation`); validated
  (`arithmetic/dim3-of-4d`, N4 `inputs/dim3-of-4d`).
- **fMRIPrep:** none seen.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): the top-left `D × D` block of the file's direction, where the
  first `D` axes do not reach into the others (every NIfTI time series read in 3D); where they
  do (an oblique 3D file read in 2D) no `D`-dimensional direction describes the block, and
  ITK's identity is kept in both modes (`larmorx_ants::image::from_itk`).
- **D13 / gap:** done. No gap.

### ITK-03 Float labels stop at 2^24 — (c), latent
- **What:** `RelabelComponentImageFilter` counts the new labels in the output pixel type; with
  a `float` output, as in ANTs, `label + 1` stops growing at 2^24.
- **Evidence:** read: `itkRelabelComponentImageFilter.hxx`.
- **fMRIPrep:** latent (16.7 million components).
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): labels counted in integers
  (`larmorx_ants::image_math::components::cluster_sizes`, `GetLargestComponent`).
- **D13 / gap:** done. No gap.

### ITK-04 Danielsson's distance map is approximate — (d)
- **What:** offsets propagate through axis neighbours only, so distances are not exactly
  Euclidean, and they depend on the visiting order.
- **Evidence:** read: `itkDanielssonDistanceMapImageFilter.hxx:202-402`; validated.
- **fMRIPrep:** none (FillHoles uses it only as an exact background test).
- **larmorx:** replays ITK's visits (bit-identical).
- **D13 / gap:** not D13; an exact map (Maurer) is a D11 option.

### ITK-05 `vnl_erf` in the Gaussian interpolators — (d)
- **What:** the Gaussian and MultiLabel interpolators use vnl's `erf`, with a relative error of
  3e-7, not the C library's.
- **Evidence:** read ([itk-resampling.md](itk-resampling.md)).
- **fMRIPrep:** antsApplyTransforms with Gaussian or MultiLabel interpolation.
- **larmorx:** reproduces.
- **D13 / gap:** not D13; a D11 option.

### ITK-06 Non-finite values read as 0 — (c?)
- **What:** nifti_clib replaces every NaN and ±inf of float data by 0 as it reads, so no ANTs
  program sees a non-finite value (`ImageMath abs` turns `-inf` into 0).
- **Evidence:** read: `nifti1_io.c:5013-5049`; verified (`head-outliers`); measured
  ([investigation](../../validation/investigations/itk-06-nonfinite/README.md)): the five
  oracle runs pass 509 images to ANTs programs, 420 of them float, none with a NaN or an
  infinity; of the test-data catalog's 149 NIfTI files one has NaN (nibabel's
  `resampled_anat_moved.nii`, outside its field of view). Kept as values, one NaN slab makes
  every value of a smoothed or `ResampleImageBySpacing`d image NaN, and spreads through
  antsApplyTransforms, TruncateImageIntensity, N4 and DenoiseImage (8,906 to 31,741 NaN values;
  DenoiseImage also moves 1.2 million others by up to 16 %).
- **fMRIPrep:** none (no non-finite input in the oracle runs).
- **larmorx:** nifti_clib's behaviour in both modes, documented on the API pages (an image that
  marks missing data with NaN is read with 0 there).
- **D13 / gap:** decided 2026-10-23 (decision log): measured (rule D), then rule C: kept and
  documented, nifti_clib's deliberate design ("fix bad floats"), what every ITK and ANTs user
  gets, with nothing to gain for the pipelines and a NaN that would spread through every
  smoothing step. No gap.

### ITK-07 Integer data scaled in float32 — (d)
- **What:** ITK casts integer values to float and scales in double, then rounds to float; a
  scaled int16 BOLD differs from nibabel's float64 scaling by float32 rounding.
- **Evidence:** read: `itkNiftiImageIO.cxx:600-640,745-795,1275-1310`.
- **fMRIPrep:** scaled inputs to ANTs programs.
- **larmorx:** reproduces in the ANTs programs.
- **D13 / gap:** not D13.

### ITK-08 nifti_clib opens a different file — (e)
- **What:** asked for `x.nii.gz`, a reader built on nifti_clib reads the header from
  `x.nii.gz` and the voxels from `x.nii` when both exist (`nifti_findimgname` tries `.nii`
  before `.nii.gz`).
- **Evidence:** verified with SimpleITK (it corrupted an early benchmark) and with the ANTs
  2.6.5 oracle (ImageMath on `x.nii.gz` with a different `x.nii` beside it, 2026-10-12).
- **fMRIPrep:** none.
- **larmorx:** opens exactly the path given, by default; `reproduce` (Decisions, item 5) reads
  the voxels from the file nifti_clib picks (`larmorx_io::nifti::NiftiPaths::nifti_clib_image_path`,
  the ANTs programs' readers). Where such a file is beside the named one, both are read, and
  the warning comes when their voxels differ (2026-10-12).
- **D13 / gap:** done. No gap.

### ITK-10 A versor axis of norm ≥ 1 can fail to load in float — (c)
- **What:** `VersorRigid3DTransform<float>::SetParameters` (and `Similarity3DTransform<float>`)
  scales an axis whose norm reaches `1 − 1e-10` down to norm `1/(1 + 1e-10)`, in double, and
  stores it as float; rounded to float, the axis can again be longer than 1, and
  `Versor<float>::Set` throws ("Trying to initialize a Versor with a vector whose magnitude is
  greater than 1"). The same file reads fine in double. So `antsApplyTransforms --float 1`
  cannot use some valid versor transforms (axis norm ≥ 1 means a rotation by 180°: such
  parameters are the axis scaled by its norm).
- **Evidence:** read: `itkVersorRigid3DTransform.hxx` (`SetParameters`), `itkVersor.hxx`
  (`Set(const VectorType &)`); verified: parameters `-0.7041559 0.63925344 0.3665738 1 2 3`,
  ANTs 2.6.5 exits 0 with `--float 0` and 1 with `--float 1` ([ants-float.md](ants-float.md)).
- **fMRIPrep:** none seen (fMRIPrep's float transforms are affines).
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12): the versor is computed in double and stored as float, so the
  transform loads (`larmorx_transform::linear::versor`, `TransformChain::prepare`);
  `reproduce` refuses it as ITK does ("versor with magnitude greater than 1 in single
  precision").
- **D13 / gap:** done. No gap.

### ITK-11 `GaussianOperator`'s Bessel functions lose accuracy for large variances — (d)
- **What:** the discrete Gaussian kernel's coefficients `e^{−t} I_k(t)` use Numerical Recipes'
  `bessi`, whose Miller recurrence starts at order `2(k + √(40k))` whatever `t` is; for `t` well
  above that start the ratios `I_k / I_0` are wrong. Against `scipy.special.ive`, the largest
  relative error of a coefficient (k ≤ 32) is 1e-7 up to a variance of 25 voxels², 1.4e-5 at
  50, 1.5e-3 at 100, 5 % at 200 and 52 % at 700, always at k ≈ 3 (the coefficients are then
  normalised, so the kernel keeps its sum but not its shape).
- **Evidence:** read: `itkGaussianOperator.hxx` (`ModifiedBesselI`); measured (the recurrence
  replayed in Python, 2026-10-12).
- **fMRIPrep:** none (`G` is not used).
- **larmorx:** reproduces ITK's kernel bit for bit wherever it is finite; the kernel that
  corrects ANTS-14 (variances above about 709) starts the recurrence above `k + t`.
- **D13 / gap:** not D13 (an imprecision); an accurate kernel is a D11 option.

### ITK-09 ITK's HDF5 writer is not byte-reproducible — (b)
- **What:** ITK stores object modification times, so writing the same transform twice gives
  different bytes; only the datasets are reproducible.
- **Evidence:** verified.
- **fMRIPrep:** none (values unaffected).
- **larmorx:** `lx.transforms.write` gives the same bytes (verified 2026-10-11: two writes
  1.5 s apart are identical). Since 2026-10-16 the writer is larmorx's own (crate
  `larmorx-hdf5`): every object header records `Hdf5WriteOptions.time`, 0 by default; the
  validation passes ITK's time to compare bytes ([itk-hdf5.md](itk-hdf5.md)).
- **D13 / gap:** not reproduced. No gap.

### ITK-12 A fixed-length `TransformType` string cannot be read — (c)
- **What:** `HDF5TransformIOTemplate::Read` reads `TransformType` with a variable-length
  `C_S1` memory type; HDF5 has no conversion from a fixed-length string, so a file whose type
  is stored as one (as h5py writes a `numpy.bytes_` array) fails: "H5Dread failed for variable
  length string".
- **Evidence:** read: `itkHDF5TransformIO.cxx:307-316`; verified (h5py-written file, ANTs
  2.6.5, 2026-10-16; validation `itk-hdf5`, `errors/h5py/fixed-string`).
- **fMRIPrep:** none (ITK writes variable-length strings).
- **larmorx:** reads the string by default, with a warning; `reproduce` fails with ITK's
  messages (`larmorx_io::itk_hdf5`).
- **D13 / gap:** done. No gap.

### ITK-13 Wrong messages for a parameter dataset of the wrong class or rank — (f)
- **What:** `ReadParameters` and `ReadFixedParameters` report a non-float dataset as "Wrong
  data type for <path>in HDF5 File" (no blank) and a dataset of rank other than 1 as "Wrong #
  of dims for TransformType in HDF5 File", whatever the dataset.
- **Evidence:** read: `itkHDF5TransformIO.cxx:171, 176, 218, 223`; verified.
- **fMRIPrep:** none.
- **larmorx:** names the dataset, with a blank; `reproduce` prints ITK's text.
- **D13 / gap:** messages only. No gap.

### ITK-14 Parameters wider than 8 bytes are read through float — (c)
- **What:** `ReadParameters` reads a dataset whose type is 8 bytes as `NATIVE_DOUBLE` and every
  other floating-point type as `NATIVE_FLOAT`: `long double` (x87, 16 bytes) and IEEE
  quadruple parameters lose their precision, even in the double reader.
- **Evidence:** read: `itkHDF5TransformIO.cxx:186-204`; verified (h5py-written `long double`
  parameters, ANTs 2.6.5).
- **fMRIPrep:** none (ITK writes float or double).
- **larmorx:** reads them in the reader's precision by default, warning where the values
  differ; `reproduce` goes through float.
- **D13 / gap:** done. No gap.

### ITK-15 A transform without parameters cannot be written with compression — (c)
- **What:** `WriteParameters` with compression sets a chunk of `min(n, 1 Mi)` values; for a
  transform without parameters (`IdentityTransform`) that is 0, `H5Pset_chunk` fails ("all
  chunk dimensions must be positive"), and `Write` throws "H5Pset_chunk failed". ANTs always
  asks for compression, so ANTs' writer (`itk::ants::WriteTransform`, as in
  `CompositeTransformUtil --assemble`) cannot store an `IdentityTransform` in `.h5`; the file
  is left with what was written before, the transform's empty fixed parameters included, and
  ITK cannot read it back (its `TransformParameters` is missing).
- **Evidence:** read: `itkHDF5TransformIO.cxx:127-138, 462`; verified
  (`CompositeTransformUtil --assemble out.h5 affine.mat identity.txt`, ANTs 2.6.5,
  2026-10-16; validation `itk-hdf5`, `write/itk15-identity-compressed`).
- **fMRIPrep:** none (its transforms have parameters; `antsApplyTransforms -t identity` is a
  12-parameter `MatrixOffsetTransformBase`).
- **larmorx:** stores the empty parameters uncompressed (as ITK does without compression),
  with a warning; `reproduce` fails as ITK does and writes the file ITK leaves, byte for byte.
- **D13 / gap:** done. No gap.

### ITK-16 A null `TransformType` string — (a)
- **What:** a variable-length `TransformType` that is HDF5's null string reads as a null
  `char *`, from which ITK's C++ binding builds a `std::string`: undefined behaviour.
- **Evidence:** read: ITK's HDF5 1.12.1 C++ binding, `c++/src/H5DataSet.cpp:747-763`
  (`p_read_variable_len`: `strg = strg_C`).
- **fMRIPrep:** none.
- **larmorx:** refuses the file in both modes.
- **D13 / gap:** class (a), not reproduced. No gap.

### ITK-17 A composite component of another dimension — (a)
- **What:** `CompositeTransformIOHelperTemplate::InternalSetTransformList` adds each
  component with a `static_cast` to the composite's dimension, so a 2-D transform in a 3-D
  composite becomes a 3-D transform pointer to a 2-D object; antsApplyTransforms runs on and
  exits 0.
- **Evidence:** read: `itkCompositeTransformIOHelper.cxx:197-206`; verified (an h5py-written 3-D
  composite holding `AffineTransform_double_2_2`, ANTs 2.6.5 exits 0, 2026-10-16).
- **fMRIPrep:** none.
- **larmorx:** refuses the file in both modes.
- **D13 / gap:** class (a), not reproduced. No gap.

### HDF-01 HDF5 1.12 converts non-native floats with state carried over — (c)
- **What:** `H5T__conv_f_f` (the soft conversion between floating-point formats that are not
  the platform's, such as half precision, x87 extended or a custom format) keeps variables from
  one element to the next: after a denormalized value every later value of the same conversion
  buffer rounds as a denormal, an unnormalized zero takes the previous value's mantissa width,
  and a denormal that rounds up to the smallest normal loses the carry. ITK reads such
  parameters through it.
- **Evidence:** read: HDF5 1.12.1 `src/H5Tconv.c` (`H5T__conv_f_f`).
- **fMRIPrep:** none (its parameters are native floats).
- **larmorx:** computes each element on its own by default and warns where HDF5's result
  differs; `reproduce` carries the state as HDF5 does (`larmorx_hdf5::datatype::conv_f_f`).
- **D13 / gap:** done. No gap.


### ITK-35 B-spline transforms have no Jacobian with respect to position — (c?)
- **What:** `BSplineBaseTransform::ComputeJacobianWithRespectToPosition` throws ("not yet
  implemented for BSplineTransform"). `CompositeTransform`'s Jacobian with respect to the active
  transform's parameters needs it for every transform applied after the active one, so a stage
  after a `BSpline` stage, or with a B-spline initial transform, fails at its first derivative
  unless its metric works on identity fields (SyN, B-spline SyN): a linear stage is then dropped
  (ANTS-49), a displacement-field or `BSpline` stage ends the run with exit 1. The Jacobian is
  well defined (the derivative of the cubic B-spline sum) and cheap.
- **Evidence:** read: `itkBSplineBaseTransform.h:301`, `itkCompositeTransform.hxx`
  (`ComputeJacobianWithRespectToParametersCachedTemporaries`); validated (`bspline/then-affine`,
  `bspline/then-bspline`, `bspline/initial-bspline-affine`: identical messages).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (A5 part 3): `BSplineXfm::jacobian_position`, the identity
  plus `Σ c_k ⊗ ∇w_k` (the cubic kernel's derivative along one axis times its values along the
  others, through the grid's point-to-index matrix); a notice. `reproduce` fails as ITK.
- **Validated:** against finite differences of the transform (1e-6), of the composite's
  Jacobian (1e-5) and of MeanSquares through it (as accurate as without it); against the closest
  runs ANTs can do (the moving image resampled through the B-spline transform; the transform as
  a displacement field): within 0.3 to 0.4 mm on the phantoms with a mask
  ([ants-velocity.md](ants-velocity.md)). Without a mask a later linear stage can stall where
  points cross the B-spline transform's valid-region border (the transform jumps there).
- **D13 / gap:** decided 2026-10-21: a defect, corrected by default with a switch. Done. No gap.

### ITK-36 The time-varying B-spline method's multi-metric transforms — (c)
- **What:** `TimeVaryingBSplineVelocityFieldImageRegistrationMethod` sets each metric's fixed
  and moving transforms through the multi-metric (`SetFixedTransform` on the whole queue), so
  all metrics are evaluated with the transforms the last metric set: point-set metrics listed
  before an image metric see identity fields (never the deformation); image metrics listed after
  a point-set metric get the flows on top of their already resampled images (warped twice).
- **Evidence:** read: `itkTimeVaryingBSplineVelocityFieldImageRegistrationMethod.hxx:100-200`;
  validated (`time-varying-bspline/cc-and-icp`, `meansquares-icp-cc`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: each metric its own transforms, a notice; `reproduce` as ITK.
- **D13 / gap:** class (c), corrected with a switch. No gap.

### ITK-37 Stale inverse fields at the first and last time samples — (c)
- **What:** at the first time sample the method zeroes the fixed flow's displacement field but
  keeps the previous integration's inverse field (likewise the moving flow at the last), and the
  point-set metrics map their points with those inverses.
- **Evidence:** read: same file; validated (the point-set cases of `time-varying-bspline`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: zeroed too, a notice; `reproduce` as ITK.
- **D13 / gap:** class (c), corrected with a switch. No gap.

### ITK-38 Physical points in a parametric domain — (c)
- **What:** with a single point-set metric, the method fits the points' derivatives (and the
  domain's boundary points) at their physical positions in the B-spline's parametric domain,
  which has the domain's origin and spacing but not its direction: with any direction but the
  identity (NIfTI files stored in RAS order read as LPS: x and y flipped) the points fall outside
  and `BSplineScatteredDataPointSetToImageFilter` throws "The reparameterized point component …
  is outside the corresponding parametric domain".
- **Evidence:** read: same file; verified; validated (`time-varying-bspline/icp-ras`, rejected
  by both, and the `-lpsid` phantoms' cases, identical).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: the points mapped through the domain's continuous index into
  the parametric domain, a notice; `reproduce` as ITK.
- **D13 / gap:** class (c), corrected with a switch. No gap.

### ITK-39 The time-varying method ignores the fixed initial transforms — (c)
- **What:** `TimeVaryingVelocityFieldImageRegistrationMethodv4` resamples the fixed images
  through the flow from `t` back to 0 alone; `antsRegistration -q` (its fixed initial transform)
  is never applied.
- **Evidence:** read: `itkTimeVaryingVelocityFieldImageRegistrationMethodv4.hxx`; validated
  (`time-varying/fixed-initial`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: applied before the flow, a notice; `reproduce` as ITK.
- **D13 / gap:** class (c), corrected with a switch. No gap.

### ITK-40 The time-varying methods' masks are not moved — (c)
- **What:** both time-varying methods resample the images through the flows onto the virtual
  domain and give the metric identity transforms, but give it the stage's masks as they are: the
  masks no longer cover the resampled images.
- **Evidence:** read: both methods; validated (the `masks` cases).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: the masks resampled through the same transforms (nearest
  neighbour), a notice where that changes which voxels they hold; `reproduce` as ITK.
- **D13 / gap:** class (c), corrected with a switch. No gap.

### ITK-41 Velocity-field transforms that never integrated — (a)
- **What:** a stage that neither iterates nor resamples (one level, 0 iterations) never
  integrates its velocity field: a time-varying transform's displacement field has no
  interpolator input and the next point it maps crashes (antsRegistration's warped images); an
  exponential transform keeps its velocity image as its field and has no inverse field, so the
  inverse warped image throws "No displacement field is specified."
- **Evidence:** read: `itkVelocityFieldTransform.hxx`, `itkConstantVelocityFieldTransform.hxx`;
  verified; validated (`*/zero-iterations*`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: integrated (zero fields where nothing was optimised), a
  notice; `reproduce` throws ITK's exception and refuses where ANTs crashes.
- **D13 / gap:** class (a), the crash not reproduced. No gap.

### ITK-42 Scales all below epsilon — (c)
- **What:** `RegistrationParameterScalesFromPhysicalShift` probes a transform of local support
  with a unit change of the central voxel's parameters. Where a B-spline-smoothed update field
  pins every control point to its stationary boundary (a coarse mesh at a shrunken level, e.g.
  `BSplineDisplacementField` 3x3x3 at shrink 2 with ANTS-78 corrected, or a total mesh of 1 in
  ANTs), the probe vanishes and every scale is about 4e-24 to 5e-22 (equal, or equal but for
  rounding on an oblique grid); `ObjectToObjectOptimizerBase`
  refuses scales ≤ ε ("m_Scales values must be > epsilon") and the stage fails, although equal
  scales cancel in the learning rate the optimizer estimates (the scaled gradient `g/s`, the rate
  proportional to `s`).
- **Evidence:** read: `itkObjectToObjectOptimizerBase.cxx:130`,
  `itkRegistrationParameterScalesFromShiftBase.hxx`; validated
  (`displacement-field/bspline-coarse-total`, `corrections/bspline-field-coarse`).
- **fMRIPrep:** none.
- **larmorx:** corrected by default: scales all not above ε replaced by ones, a notice;
  `reproduce` throws as ITK.
- **D13 / gap:** class (c), corrected with a switch. No gap.

### ITK-50 K-means leaves out the k-d tree's split points — (c)
- **What:** `KdTreeBasedKmeansEstimator::Filter` adds a whole node to its closest candidate
  when one candidate remains, and otherwise recurses into the node's two halves
  (`itkKdTreeBasedKmeansEstimator.hxx:198-227`). A non-terminal node of
  `WeightedCentroidKdTreeGenerator`'s tree holds one point itself, the one it is split at (the
  median of its partition dimension); the recursion visits only the halves, so that point is
  left out of the new centres whenever its node is divided between candidates. Each k-means
  pass misses up to one point per divided node.
- **Evidence:** read; validated (every K-means case of the Atropos suite reproduces it with
  `reproduce`, bit for bit with CORE-MATH).
- **fMRIPrep:** every run: sMRIPrep's Atropos call initializes with `KMeans[3]`. Corrected, on
  the five oracle runs 1 to 25 of 0.8 to 2.5 million brain voxels change label (Dice ≥ 0.99999
  for every class) and the posteriors move by at most 0.14; ANTs' own runs with the clock's seed
  differ in 287 labels on ds000005 ([ants-atropos.md](ants-atropos.md)).
- **larmorx:** corrected by default: every point counted, with a notice where the centres
  change (`larmorx_image::kdtree::Kmeans::fix_split_points`); `reproduce` as ITK (A6).
- **D13 / gap:** none.

### ITK-51 Student's distribution is NaN above about 340 degrees of freedom — (c)
- **What:** `TDistribution::PDF` divides `dgamma((n+1)/2)` by `dgamma(n/2)`
  (`itkTDistribution.cxx:84-85`); SLATEC's `dgamma` overflows above 171.6 (it prints "X SO BIG
  GAMMA OVERFLOWS" and returns infinity), so for more than about 340 degrees of freedom the
  density is ∞/∞ = NaN, and `InverseCDF`'s Newton steps (`:215-219`) make the quantile NaN.
  `GrubbsRosnerListSampleFilter` compares its statistic with a NaN critical value: false, so it
  never finds an outlier in a sample of more than about 342 values (any image), and its
  winsorizing bounds are NaN.
- **Evidence:** read; verified (`grubbs-rosner-outliers`: six outliers 1,800 to 3,800 above a
  phantom's brightest tissue are kept; SLATEC's messages on standard error, as ANTs prints
  them).
- **fMRIPrep:** none (sMRIPrep uses no outlier handling).
- **larmorx:** corrected by default: where the Gamma functions would overflow, their ratio is
  taken through `dlngam` (smaller arguments as ITK computes them, bit for bit), with a notice
  where Grubbs-Rosner's result changes; `reproduce` as ITK, its SLATEC messages included (A6).
- **D13 / gap:** none.

### ITK-60 The 2D rigid landmark fit takes −90° near a quarter turn — (c)
- **What:** `LandmarkBasedTransformInitializer`'s `Rigid2DTransform` fit computes the angle as
  `atan2(s_cross, s_dot)` of the summed cross and dot products of the centred landmarks, but
  when `|s_dot| ≤ 5e-5` it takes `−π/2` whatever the sign of `s_cross`
  (`itkLandmarkBasedTransformInitializer.hxx:724-731`): a quarter turn one way gives the
  rotation the other way. With fewer than 2 landmarks it warns ("Less than 2 landmarks
  available. Rotation is not computed", `:735`).
- **Evidence:** read; unit tests of `larmorx_registration::landmark` against ITK's build.
- **fMRIPrep:** none (antsAI `-b` in 2D only).
- **larmorx:** corrected by default (2026-10-23): `atan2` there too, a notice where the angle
  differs; `reproduce` keeps −π/2.
- **D13 / gap:** done. No gap.

### ITK-95 Grayscale morphology on a first axis of one voxel — (c)
- **What:** ImageMath's `GO`, `GC`, `GD` and `GE` with a radius of 0 use a one-voxel
  `BinaryBallStructuringElement`, which `GrayscaleDilateImageFilter` and its siblings run with
  `MovingHistogramImageFilter`. On an image whose first axis has one voxel (1×3×1, 1×3×4, 1×4 in
  2D), the line-by-line histogram moves empty some voxels' histograms, which then give the
  boundary value: ±FLT_MAX (3.4e38) instead of the voxel's own value. A radius of 0 is the
  identity on every other image. The same filters on such an image with a radius above 0 give
  values from outside the structuring element.
- **Evidence:** verified (random testing, `ants-image-math:trial1:47`;
  `validation/investigations/difftest/morphology_radius0.py`: which voxels, per shape and
  operation). Above radius 0: `ants-image-math:20261025:1541` (`ImageMath 4 out GD a 3`, a 4D
  image of 1x7x4x6 voxels): ANTs writes 99 at two voxels where the maximum over ITK's ball of
  radius 3 (the offsets within 3.5 voxels) is 97, larmorx's value; computed by brute force over
  the ball.
- **fMRIPrep:** none (its radii are 1 and more, on images with no axis of one voxel).
- **larmorx:** the true result in both modes (the identity at radius 0; larmorx computes the
  ball's extremum directly, not with ITK's moving histogram). Decided by rule A (the input makes
  sense, the result is wrong) on 2026-10-25.
- **D13 / gap:** the switch and the notice: `reproduce` should give ITK's values (its
  moving-histogram order), and the default should name ITK-95 where they differ.

### ITK-96 The HDF5 writer fails on a transform without parameters — (a)
- **What:** ITK's `HDF5TransformIOTemplate::Write` stores each transform's parameters as a
  chunked, compressed dataset; a transform with no parameters (an `IdentityTransform`, or the
  inverse that a displacement field without an inverse field gives in antsRegistration's
  inverse composite) asks for a chunk of 0 values: `H5Pset_chunk` fails ("all chunk dimensions
  must be positive"), ITK throws, and the file stays part-written (`itkHDF5TransformIO.cxx:462`).
  It is ITK-15's writer behaviour, met where antsRegistration writes its inverse composite.
- **Evidence:** verified (random testing, `itk-transforms:trial2`, `ants-registration:20261025:375`:
  ANTs writes `rInverseComposite.h5` part-written and 14 lines of HDF5 errors).
- **fMRIPrep:** none.
- **larmorx:** antsRegistration writes no inverse composite there and names ITK-96, in both
  modes (`larmorx_ants::cli::registration`); larmorx's HDF5 writer itself stores a transform
  without parameters uncompressed by default and gives ITK's error and part-written file in
  `reproduce` (ITK-15, `larmorx_io::itk_hdf5`).
- **D13 / gap:** the switch: antsRegistration's `reproduce` should write the part-written
  inverse composite and HDF5's messages.

### ITK-97 A sampled metric's derivative outside the virtual region is aliased — (c)
- **What:** with a sampling strategy and a shrink factor, ANTs draws the sample points on the
  fixed image while the stage's virtual domain is the shrunk one; a point near the edge can have
  a virtual index outside the shrunk region. For a transform of local support (the
  displacement-field stages), `ImageToImageMetricv4GetValueAndDerivativeThreaderBase::
  StorePointDerivativeResult` (line 309) adds the point's derivative at
  `ComputeParameterOffsetFromVirtualIndex(index)`, `ComputeOffset(index) · D` without a bounds
  check (`itkObjectToObjectMetric.hxx:346-352`): one past the end of a row is the next row's first
  voxel, and so on (Mattes stores the point's joint-PDF index there in the same way).
- **Evidence:** read; verified (random testing, 2026-10-25: `ants-registration:20261025:263`,
  `:353`, `:387`, `:437`, `:564`: the metric differs from the fourth iteration in the 12th digit,
  identical with `None` sampling or without the shrink factor; reproduced, all five are now
  bit-identical; `validation/investigations/difftest/bisect_registration.py`).
- **fMRIPrep:** none.
- **larmorx:** by default the derivative of such a point is dropped (its value still counts);
  `reproduce` adds it where ITK does (`larmorx_registration::metric::OutsideDerivatives`); both
  modes name ITK-97 with the number of derivatives (points times evaluations). Decided by rule A
  (the input makes sense; the derivative lands on a voxel it does not belong to) on 2026-10-25.
- **D13 / gap:** the linear, displacement-field, SyN and B-spline SyN stages alias in `reproduce`
  and name it in both modes; the time-varying velocity-field stages drop such points in both modes
  and do not name it (their sampling is clock-seeded, ANTS-82, so `reproduce` is not comparable).

### ITK-98 B-spline interpolation reads outside the coefficients on a short axis — (a)
- **What:** `BSplineInterpolateImageFunction::ApplyMirrorBoundaryConditions`
  (`itkBSplineInterpolateImageFunction.hxx:462-495`) mirrors each support index once at each end
  of an axis (`i < 0: -i`; `i >= end: 2 end - i`). On an axis of 2 voxels (orders 3 and 4) or 2
  or 3 voxels (order 5) the points near the end get an index of -1 (or more) after the mirror,
  and `m_Coefficients->GetPixel` reads outside the coefficient image's buffer: the result
  depends on memory ITK never wrote. Orders 0 to 2 are never affected; an axis of one voxel is
  handled.
- **Evidence:** read; verified (random testing, `ants-resample-image:20261025:4` and `:14`,
  where larmorx panicked on the index -1: `ResampleImage 3 a out 19x11x8 1 4 5` on a 3×2×2 image,
  `ResampleImage 3 a out 2.5 0 4` on 2×3×1).
- **fMRIPrep:** none.
- **larmorx:** by default the mirror is repeated until the index lies inside the axis: the
  decomposition (`BSplineDecompositionImageFilter`) assumes the whole-sample mirror of period
  `2 (L - 1)`, so this is the exact continuation of the interpolant (symmetric about every
  sample, as the unit test `a_short_axis_is_mirrored_again` checks). `reproduce` keeps ITK's
  single mirror, everything ITK reads inside the image reproduced, and takes the reads outside it
  as 0. Both modes name ITK-98 with the number of output voxels concerned
  (`larmorx_interp::BSplineMirror`; ResampleImage and antsApplyTransforms). Class (a), never
  reproduced by default; its ANTs runs are never cached.
- **D13 / gap:** the notice in antsRegistration's warped outputs and the N-D resampler
  (`larmorx_registration::resample`), which use the repeated mirror without naming it.

### ITK-99 A sampled metric writes a derivative past its array — (a)
- **What:** as ITK-97, with a linear offset before the array's start or past its end (an index
  before the first voxel, or past the last plane): ITK writes outside the per-thread derivative
  array.
- **Evidence:** read (no crash seen in the random cases).
- **fMRIPrep:** none.
- **larmorx:** dropped in both modes, named ITK-99 (class (a): memory it does not own; its ANTs
  runs are never cached).
- **D13 / gap:** none.

### ITK-100 A later level's zero Mattes bin size is used silently — (e)
- **What:** `MattesMutualInformationImageToImageMetricv4GetValueAndDerivativeThreader::
  BeforeThreadedExecution` (`...Threader.hxx:96-124`) creates its joint histogram images, with
  the two bin sizes as their spacing, only when none exist with the same number of work units
  and bins; the metric object, and so the images, last the whole stage. At the first level a
  bin size of 0 (an analysis region of one intensity: the sampled points, or the masked or whole
  fixed image) makes `ImageBase::SetSpacing` throw (`itkImageBase.hxx:77`); at a later level
  `Initialize` computes the new bin sizes (`itkMattesMutualInformationImageToImageMetricv4.hxx:
  254-261`) and the images are only refilled, so a bin size of 0 is used: every fixed value
  divides by 0, the bin indices are NaN or infinite and clamp to the histogram's edges, and the
  metric is 0 (ANTs then stops the level after its convergence window).
- **Evidence:** read; verified (random testing, 2026-10-25: `ants-registration:20261025:884`, a
  BSpline stage with MI, `Regular` sampling or none, a sparse mask where the full-resolution
  fixed image has one intensity: ANTs' second level prints a metric of `-0` and exits 0; larmorx
  threw the first level's exception at the second level in both modes; now bit-identical in
  `reproduce`).
- **fMRIPrep:** none (its masks hold the brain's intensities at every level).
- **larmorx:** by default the first level's exception at any level (rule B: the input makes no
  sense for mutual information, and ITK silently computes an arbitrary 0 where its first level
  refuses), with a notice naming ITK-100; `reproduce` uses the bin size as ITK does, named
  (`larmorx_registration::metric::mattes::check_joint_pdf_spacing`; unit test
  `a_later_level_zero_bin_size_is_used_as_itk_uses_it`). Decided by rule B on 2026-10-25.
- **D13 / gap:** none.

### ITK-101 A copy of `vnl_random` returns uninitialised memory from `normal()` — (a)
- **What:** `vnl_random`'s copy constructor and `operator=` (`core/vnl/vnl_random.cxx` 29-54 in ITK
  4.13.2, the same in 5.4.5) copy `mz_previous_normal_flag` but not `mz_previous_normal`, so a copy
  made between the two halves of a polar pair returns uninitialised memory from its next `normal()`
  or `normal64()`.
- **Evidence:** read (`docs/findings/vnl-random.md`, F-VNLR-2).
- **fMRIPrep:** none. **FreeSurfer:** none on its default paths (`docs/findings/freesurfer-permissive.md`, closed to FreeSurfer's clean-room implementers).
- **larmorx:** `larmorx_core::vnl_random::VnlRandom`'s `Clone` copies the cached number; no
  `reproduce` switch (memory contents are never reproduced, D13). Found 2026-11-12 (FreeSurfer's
  foundations, item 3.1-04).
- **D13 / gap:** none.

### ITK-102 `vnl_random::lrand32(lower, upper)` overflows `int` — (a)
- **What:** the range is `upper - lower + 1` computed in `int` (`vnl_random.cxx` 179-191 in ITK
  4.13.2, the same in 5.4.5): beyond `2^31 - 1` it overflows (undefined behaviour; with GCC a range
  of `2^32` divides by zero, and one from `2^31` to `2^32 - 1` makes the rejection loop never end),
  and `lower > upper`
  (the assertion is off under `NDEBUG`) divides by zero or never returns.
- **Evidence:** read (`docs/findings/vnl-random.md`, F-VNLR-3).
- **fMRIPrep:** none. **FreeSurfer:** none on its default paths.
- **larmorx:** `VnlRandom::lrand32_range` computes the range in 64 bits, accepts every draw for the
  full range of `int`, and refuses `lower > upper` (a panic, as the assertion); no `reproduce`
  switch (a division by zero and a loop without end are never reproduced, D13). Found 2026-11-12.
- **D13 / gap:** none.

### ITK-103 VXL's L-BFGS line search drops Nocedal's modified function values — (c)
- **What:** in `mcsrch_`'s first stage, when the function decreased but not enough (`stage1 && f
  <= fx && f > ftest1`), Nocedal's Fortran calls `MCSTEP(STX, FXM, DGXM, STY, FYM, DGYM, STP, FM,
  DGM, ...)`; VXL's edited translation (`v3p/netlib/opt/lbfgs.c`, ITK 4.13.2 and 5.4.5) keeps the
  state in a struct and its `mcstep_` reads the struct's `fx`, `fy` (the unmodified values) and
  writes the new ones there, after which `fx = fxm + stx·dgtest` is rebuilt from the stale `fxm`.
- **Evidence:** read (`docs/findings/vnl-netlib.md`, F-VNLN-2); measured on the port, which
  reproduces VXL bit for bit (`validation/probes/fs-vnl`): 200,000 smooth problems at memory 7,
  line-search accuracy 0.1 and `xtol` 1e-16, and at VNL's defaults, Nocedal's first stage changed
  no run (the same
  12,952,884 evaluations, final values and line-search failures); in the probe's 600,000 mixed
  problems (some with wrong gradients) it changed 137 runs: more evaluations in 114, fewer in none,
  a lower final value in 13 and a higher one in 11, the same 176,646 line-search failures.
- **fMRIPrep:** none. **FreeSurfer:** its L-BFGS minimizations (`docs/findings/freesurfer-permissive.md`, closed to FreeSurfer's clean-room implementers).
- **larmorx:** rule D, then C (a correction measured to bring no gain): VXL's behaviour in both
  modes; Nocedal's on request (`larmorx_core::vnl_lbfgs::LbfgsGlobal::nocedal_first_stage` with
  `fix`), named where it changes the search's state. Found 2026-11-12 (FreeSurfer's foundations,
  item 3.1-07).
- **D13 / gap:** – (decided 2026-11-12 by the rules: VXL's kept, Nocedal's opt-in).

### ITK-104 VXL's L-BFGS resets `ys` on every call — (c)
- **What:** `v3p/netlib/opt/lbfgs.c` (ITK 4.13.2, the same in 5.4.5) declares `ys` a local
  initialised to 0; Nocedal's Fortran `SAVE`s it. With `DIAGCO` true the routine returns
  `IFLAG = 2` for the caller's diagonal and resumes at `L100`, which computes `1/ys`: infinite.
- **Evidence:** read (`docs/findings/vnl-netlib.md`, F-VNLN-3); `validation/probes/fs-vnl` reaches
  it with a caller's diagonal (bit-identical under `reproduce`).
- **fMRIPrep:** none. **FreeSurfer:** none (it never supplies the diagonal, as `vnl_lbfgs` does not).
- **larmorx:** `larmorx_core::vnl_lbfgs::lbfgs` keeps `ys` between calls (rule A); `reproduce`
  resets it, both named. Found 2026-11-12 (FreeSurfer's foundations, item 3.1-07).
- **D13 / gap:** none.

### ITK-105 VXL's L-BFGS scales its printed vectors from a signed value — (f)
- **What:** `write50` (`lbfgs.c`) keeps the value that last exceeded the running maximum in
  magnitude with its sign (`if (fabs(v[i]) > vmax) vmax = v[i]`), so a negative one makes later
  smaller magnitudes "larger"; a vector of zeros gives `log(0)`, a scale of 0 and `-nan` values.
  Printed text only (`IPRINT(2) >= 1`).
- **Evidence:** read (F-VNLN-4); the probe compares the text under `reproduce`.
- **fMRIPrep:** none. **FreeSurfer:** a diagnostic print only (`docs/findings/freesurfer-permissive.md`, closed to FreeSurfer's clean-room implementers).
- **larmorx:** the scale from the largest magnitude, a zero vector unscaled (rule A); `reproduce`
  VXL's, named. Found 2026-11-12.
- **D13 / gap:** none.

### ITK-106 VXL's L-BFGS prints its vectors from the double before each array — (a)
- **What:** `lb1_` decrements `x` and `g` for Fortran's indexing and passes the decremented
  pointers to `write50`, which indexes from 0: "VECTOR X=", "GRADIENT VECTOR G=" and "FINAL POINT
  X=" start with the double before each array (memory the routine does not own) and drop the last
  element.
- **Evidence:** verified (`validation/probes/fs-vnl`: VXL printed `0.00000` and once
  `9.881313e-323 x` there; F-VNLN-4).
- **fMRIPrep:** none. **FreeSurfer:** a diagnostic print only.
- **larmorx:** prints the vectors (rule A); `reproduce` prints VXL's window with the value before
  the array as 0 (memory contents are never reproduced, D13), named. Found 2026-11-12.
- **D13 / gap:** none.

### ITK-107 `vnl_inverse` of a singular fixed matrix returns memory — (a)
- **What:** `vnl_inverse(vnl_matrix_fixed<T, n, n>)` for n = 2, 3, 4 (`core/vnl/vnl_inverse.h`)
  returns `vnl_matrix_fixed<T, n, n>()` when the determinant is 0 (its assertion is compiled out by
  `NDEBUG`), and that constructor initialises nothing.
- **Evidence:** read (F-VNLN-6).
- **fMRIPrep:** none. **FreeSurfer:** a matrix square root of a singular 3 × 3 block (`docs/findings/freesurfer-permissive.md`, closed to FreeSurfer's clean-room implementers).
- **larmorx:** `larmorx_core::vnl_fixed::inverse*` give the zero matrix (as before for double);
  no `reproduce` (memory). Found 2026-11-12.
- **D13 / gap:** none.

### ITK-108 `vnl_cholesky::rcond()` of a matrix that is not positive definite is memory — (a)
- **What:** `rcond_` is never initialised; `dpoco` sets it only when the factorization succeeds,
  so `rcond()` and the `estimate_condition` mode's message (`vnl_cholesky: rcond=... so N
  dimensions of non-posdeffness`) give memory contents otherwise.
- **Evidence:** read (F-VNLN-6); the probe compares the message up to the value.
- **fMRIPrep:** none. **FreeSurfer:** none on its default paths.
- **larmorx:** `rcond()` is `None` there and the message prints 0, with a notice; no `reproduce`
  (memory). Found 2026-11-12.
- **D13 / gap:** none.

### ITK-109 `vnl_cholesky::determinant()` never returns on a non-finite mantissa — (a)
- **What:** LINPACK's `dpodi` (job 10) keeps `det[0]` in [1, 10) with `goto` loops on
  `det[0] >= 1` and `det[0] < 10`: an infinite or NaN diagonal entry of the factor, or one whose
  square times the mantissa overflows (above about 1.3e154 from finite numbers), never leaves them.
- **Evidence:** read (F-VNLN-7).
- **fMRIPrep:** none. **FreeSurfer:** none on its default paths.
- **larmorx:** stops there: the non-finite mantissa itself, or for a finite factor the square in
  two steps (the true value); both modes (a loop without end is never reproduced, D13), named.
  Found 2026-11-12.
- **D13 / gap:** none.

### ITK-110 `vnl_real_eigensystem` never writes `Vreal`'s complex columns — (a)
- **What:** `Vreal` is allocated uninitialised and written only for real eigenvalues
  (`vnl_real_eigensystem.cxx` 54-69): the two columns of a complex pair are memory contents.
- **Evidence:** read; verified (the probe skips 35,808 such columns at scale 1, F-VNLN-6).
- **fMRIPrep:** none. **FreeSurfer:** a non-symmetric eigensystem with complex eigenvalues (`docs/findings/freesurfer-permissive.md`, closed to FreeSurfer's clean-room implementers).
- **larmorx:** those columns are 0, flagged (`vreal_written`) and named; no `reproduce` (memory).
  Found 2026-11-12.
- **D13 / gap:** none.

### ITK-111 A failed `hqr2` leaves `vnl_real_eigensystem` reading unwritten eigenvalues — (a)
- **What:** when EISPACK's `hqr2` fails after 30·n iterations it returns `ierr` without the
  eigenvalues it has not found; `vnl_real_eigensystem` prints its message and builds `D` and `V`
  from `wr`, `wi` anyway, vectors allocated uninitialised.
- **Evidence:** read (F-VNLN-6).
- **fMRIPrep:** none. **FreeSurfer:** none known (non-converging matrices).
- **larmorx:** those eigenvalues are 0, named; the message as VNL prints it; no `reproduce`
  (memory). Found 2026-11-12.
- **D13 / gap:** none.

### ITK-112 EISPACK's `balanc` never returns on non-finite entries — (a)
- **What:** `balanc`'s scaling loops (`L210`, `L230`: `goto` loops on `c >= g` and `c < g`) never
  end when a row or column sum of the part it balances is infinite or NaN (an infinite or NaN
  off-diagonal entry, or entries near the largest double): every `vnl_real_eigensystem` hangs.
- **Evidence:** read (F-VNLN-7).
- **fMRIPrep:** none. **FreeSurfer:** a non-symmetric eigensystem of such a matrix.
- **larmorx:** `vnl_eigen::real_eigensystem` returns an error (rule B: the input makes no sense);
  both modes (a loop without end is never reproduced, D13). Found 2026-11-12.
- **D13 / gap:** none.

### ITK-113 `vnl_qr::solve` of one row with a zero entry returns memory — (a)
- **What:** LINPACK's `xqrsl` with `ju = 0` (one row) returns `info = 1` without writing the
  solution when the entry is 0; `vnl_qr::solve` (and `inverse`) return their uninitialised vector.
- **Evidence:** read; verified (the probe skips 64 such solutions at scale 1).
- **fMRIPrep:** none. **FreeSurfer:** none on its default paths.
- **larmorx:** the solution is 0, `info` 1; no `reproduce` (memory). Found 2026-11-12.
- **D13 / gap:** none.

### ITK-114 `vnl_brent_minimizer` can loop for ever — (a)
- **What:** the loop ends only when the point is within the tolerance of the bracket's midpoint.
  On a bracket with an infinite end where the cost is NaN or not lower than at the best point, the
  golden-section step lands on that end again and nothing changes; on a bracket whose ends sum
  beyond the double range the midpoint is infinite and two points a tolerance apart take turns.
  `vnl_powell` on a cost that falls without end makes such brackets. Either way the loop's state
  comes back and repeats for ever.
- **Evidence:** verified (`validation/probes/fs-vnl`, family `unbounded`: 662 of 17,000
  minimizations on falling costs; VNL is not called for them).
- **fMRIPrep:** none. **FreeSurfer:** none on the costs its programs minimize (bounded).
- **larmorx:** the port keeps the loop's state and finds the repetition (Brent's cycle detection);
  it stops at the best point with a notice, in both modes (a hang is never reproduced, D13).
  Found 2026-11-13.
- **D13 / gap:** none.

### ITK-115 EISPACK's `pythag` never returns on NaNs and two infinities — (a)
- **What:** `pythag(a, b)` iterates on `r = (min/max)^2` (f2c's macros) until `4 + r == 4`; a NaN
  `b`, two NaNs or two infinities make `r` NaN and the loop never ends. `vnl_symmetric_eigensystem`
  passes it the subdiagonal entries of the matrix's tridiagonal form, so a matrix with an infinite
  or NaN entry usually hangs it; when an earlier step leaves a NaN at the end of the subdiagonal,
  `tql2` first reads and writes one element past its arrays and then makes such a call.
- **Evidence:** verified (`validation/probes/fs-vnl`, family `nonfinite`: every one of 2,001
  eigensystems and 222 sampled `pythag` pairs the port says never return was still computing in
  VNL at the time limit).
- **fMRIPrep:** none. **FreeSurfer:** a symmetric eigensystem of such a matrix (none on its
  default paths).
- **larmorx:** `pythag` returns nothing there and the eigensystem stops, `ierr` the eigenvalue it
  was working on, with a notice (`never_returns`), in both modes. Found 2026-11-13.
- **D13 / gap:** none.

### ITK-116 LINPACK's `ssvdc` can loop for ever on infinite entries — (a)
- **What:** only the QR steps count towards the limit of 1,000 iterations; the deflation and
  splitting steps do not, and on a matrix with an infinite entry they can come back to the same
  singular values and superdiagonal again and again.
- **Evidence:** verified (`validation/probes/fs-vnl`, family `nonfinite`: 129 of 2,003 matrices,
  all still computing in VNL at the time limit).
- **fMRIPrep:** none. **FreeSurfer:** a float SVD of such a matrix (none on its default paths).
- **larmorx:** the port finds the repetition and stops with `info` set to the current `m`, as at
  the iteration limit, with a notice, in both modes. Found 2026-11-13.
- **D13 / gap:** none.

### ITK-117 `vnl_real_eigensystem` reads and writes past its arrays on a NaN eigenvalue — (memory)
- **What:** VNL copies EISPACK's eigenvalues out pairwise: an eigenvalue whose imaginary part is
  not 0 starts a complex pair, and the next column is its conjugate. A NaN imaginary part is not 0,
  so on the last eigenvalue VNL reads the eigenvector's imaginary parts from one row past its
  `n × n` matrix and writes the conjugate eigenvalue one element past `D`; `Vreal`'s column is
  never written.
- **Evidence:** verified (`validation/probes/fs-vnl`, family `eignan`: 266 of 17,568 matrices
  made VNL's process crash; on the others the column's imaginary parts are memory contents).
- **fMRIPrep:** none. **FreeSurfer:** a real eigensystem of a matrix with a NaN entry (none on its
  default paths).
- **larmorx:** `V`'s imaginary parts in that column are 0, `Vreal`'s column is left unwritten as
  VNL leaves it (`vreal_written` false), with a notice, in both modes. Found 2026-11-13.
- **D13 / gap:** none (memory is never reproduced).

## FreeSurfer's bundled libraries: MINC's volume_io, nifticlib, zlib

Found in FreeSurfer's foundations, items 3.1-14 and 3.1-15 (2026-11-12/13), in the upstreams the
permissive ports follow (MINC 1.5.1, nifticlib 2.0.0, zlib 1.2.11); FreeSurfer's own copies, measured
by behaviour, are in `docs/findings/minc-xfm.md` and `nifti-znz.md`. The check:
`validation/probes/fs-minc-nifti`.

### FS-71 Compressed inputs through the shell — (a)
- **What:** `open_file` (volume_io `Prog_utils/files.c`) decompresses a name ending in `.z`, `.Z` or
  `.gz` (or a missing name whose compressed file exists) with `system("gunzip -c %s > %s")`, then
  `bunzip2 -c`, into a temporary file, the name unquoted.
- **Evidence:** read.
- **fMRIPrep:** none. **FreeSurfer:** none on its default paths (`docs/findings/freesurfer-permissive.md`, closed to FreeSurfer's clean-room implementers).
- **larmorx:** gzip and bzip2 decompressed in memory (`compress`'s `.Z` and `pack`'s `.z` are not
  decoded: the failure message); a notice when the name holds a character the shell would split or
  interpret. Not reproduced (it depends on the shell and on other files). Found 2026-11-12.
- **D13 / gap:** none.

### FS-72 A spline's number list read forever — (a)
- **What:** `mni_input_reals` loops until `mni_input_real` returns `ERROR`; at the end of the file
  after white space it returns `END_OF_FILE` each time (the white space pushed back and read again),
  so the list grows until memory runs out.
- **Evidence:** read; verified (the probe never runs MINC on such files: 390 of 20,000, with FS-73
  and FS-74).
- **fMRIPrep:** none. **FreeSurfer:** none on its default paths.
- **larmorx:** the list stops there, `Expected ';', found end of file.`, named. Found 2026-11-12.
- **D13 / gap:** none.

### FS-73 `Number_Dimensions` of 0 or less — (a)
- **What:** `input_one_transform` divides the number of values read by `Number_Dimensions` (a crash
  at 0) and sizes its arrays with it (negative sizes below 0).
- **Evidence:** read.
- **fMRIPrep:** none. **FreeSurfer:** none.
- **larmorx:** `input_transform(): Number_Dimensions must be positive (it is <n>).` (rule B), named.
  Found 2026-11-12.
- **D13 / gap:** none.

### FS-74 An empty `Points` list — (a)
- **What:** reading frees `points_1d`, never set when the list is empty; writing a spline with no
  points writes no `;` after `Points =`, so the file cannot be read back.
- **Evidence:** read.
- **fMRIPrep:** none. **FreeSurfer:** none.
- **larmorx:** a spline with no points (its affine part, which the format allows: rule A); the
  writer writes the `;` on a line of its own; named. Found 2026-11-12.
- **D13 / gap:** none.

### FS-75 An empty expansion at the start of a file name — (a)
- **What:** `expand_filename` grows its result only for characters it copies; a `$VAR` (or `~`)
  whose value is empty, first in the name, `strcpy`s into a result never allocated.
- **Evidence:** verified (MINC 1.5.1 built from its tarball crashes; 327 of 40,000 generated names).
- **fMRIPrep:** none. **FreeSurfer:** none on its default paths.
- **larmorx:** expands to nothing, named. Found 2026-11-13.
- **D13 / gap:** none.

### FS-76 A member size of 0 in znzlib — (a)
- **What:** `znzread`/`znzwrite` on a compressed file return `nmemb - remain/size` with `size` 0.
- **Evidence:** verified (the probe's first run stopped with SIGFPE).
- **fMRIPrep:** none. **FreeSurfer:** none.
- **larmorx:** 0, named. Found 2026-11-13.
- **D13 / gap:** none.

### FS-77 A partly read member counted as read — (c)
- **What:** `znzread` on a compressed file returns `nmemb - remain/size`: with 7 bytes left, 4
  members of 2 bytes come back as 4 (and the warning `** znzread: read short by 1 bytes`); with
  more than one member missing the count is still one too many whenever the shortfall is not a
  whole number of members.
- **Evidence:** verified (nifticlib 2.0.0 built from its tarball).
- **fMRIPrep:** none. **FreeSurfer:** none on its default paths (`docs/findings/freesurfer-permissive.md`, closed to FreeSurfer's clean-room implementers).
- **larmorx:** the complete members (rule A), named; `reproduce` gives nifticlib's count. Found
  2026-11-13.
- **D13 / gap:** none.

### FS-78 zlib 1.2.11 writes unset memory for a gap before the first write — (a)
- **What:** `gz_zero` clears its input buffer once, on its first pass, which comes before
  `gz_comp` allocates the buffer when nothing was written yet; every later pass sends the buffer's
  unset contents (`gzseek` forward, then `gzputc`, `gzflush` or `gzclose`; `gzwrite` allocates
  first, so it writes zeros).
- **Evidence:** verified (the system's zlib 1.2.11: 77 of 2,000 write scripts in the probe's
  scale-1 run).
- **fMRIPrep:** none. **FreeSurfer:** none on its default paths.
- **larmorx:** zeros, named; never reproduced (memory contents). Found 2026-11-13.
- **D13 / gap:** none.

### FS-79 MINC volume_io drops a Windows path's backslashes — (c, rule A)
- **What:** `expand_filename` takes a backslash as an escape (it drops it and keeps the next
  character), and the file-name helpers split directories at `/` only; a Windows path such as
  `C:\Users\RUNNER~1\AppData\Local\Temp\...\t1` becomes one name with a `.` in it, so the
  default `.xfm` suffix is not added and the file is not found.
- **Evidence:** verified (CI's Windows x64 and arm64 jobs on main f43acf5b:
  `xfm::tests::files_compressed_defaults_and_dialects`; the rules checked on every platform by
  `expansion_of_names`).
- **fMRIPrep:** none. **FreeSurfer:** none (it does not run on Windows).
- **larmorx:** on Windows a backslash separates directories (never an escape; a `$NAME` ends at
  it; `\` and a drive letter with `:` start an absolute name); elsewhere volume_io's rules;
  `reproduce` keeps the escape on Windows too; a notice in both modes. A `~` not at the start of
  a name (`RUNNER~1`) and blanks were already kept as volume_io keeps them. Found 2026-11-13.
- **D13 / gap:** none.

### FS-80 to FS-87 gifticlib 1.12: GIFTI files read through memory never written, null pointers and a 6-byte FLOAT128
- **What:** gifticlib 1.12's reader and writer, as `docs/findings/gifti.md` describes them (its
  table): label colours and keys never written (FS-80); the Base64 bytes carried across a piece
  from the wrong place after skipped characters (FS-81); `NIFTI_TYPE_FLOAT128` sized as 6 bytes
  (FS-82); the ASCII decoder's piece counters persisting across arrays (FS-83); a nameless `MD`
  compared through a null pointer (FS-84); elements outside their parents, a left-out array's
  `Data` before any stored one, writing past `Dim7` or past the data (FS-85); text after a CDATA
  section or a child element inside a text element written through a null pointer (FS-86, which
  crashes on `<Name> <![CDATA[x]]> </Name>`, a well-formed file); the `MatrixData` messages at
  verbosity 6 and 7 showing the `Data` buffer (FS-87).
- **Evidence:** verified (`validation/probes/fs-gifti`: gifticlib 1.12 from its commit 8ec2a95
  and FreeSurfer 8.2.0's copy, generated files in forked children; the crashes reproduced under
  gdb).
- **fMRIPrep:** none. **FreeSurfer:** none on its default paths (it writes its GIFTI files
  itself; `docs/findings/freesurfer-permissive.md`, closed to FreeSurfer's clean-room implementers).
- **larmorx:** corrected by default where the input makes sense (FS-81 to FS-83, FS-87, rule A),
  with `reproduce` giving gifticlib's results; crashes and memory never written are never
  reproduced (FS-80, FS-84 to FS-86: zeros, skipped elements or the text appended, named). Found
  2026-11-13.
- **D13 / gap:** none.

### FS-88, FS-89 expat 2.0.1 reads past the document — (a)
- **What:** FS-88: in a UTF-16 document of an odd length, a token cut by the odd byte at the end
  (white space, a name, a literal, `]`) is passed on with the odd end, and expat's UTF-16
  conversion loops step over it and read past the buffer (a crash or a hang). FS-89: an XML
  declaration's error reported inside a multibyte character (expat 2.0.1's one-byte `toAscii`
  stops in the middle of a non-ASCII character of a pseudo-attribute's name) makes
  `XML_GetCurrentLineNumber`'s count step over the error position and read past the buffer (a
  crash).
- **Evidence:** verified (`validation/probes/fs-gifti`: expat 2.0.1 from its tag and FreeSurfer's
  copy, both crash; gdb in `normal_updatePosition` and the conversion loops).
- **fMRIPrep:** none. **FreeSurfer:** none (its GIFTI files are UTF-8 with an ASCII declaration).
- **larmorx:** the odd byte dropped (FS-88), the lines counted up to the character (FS-89), named,
  in both modes. Found 2026-11-13.
- **D13 / gap:** none.

### FS-90 to FS-98 CTN 3.0.6: DICOM files read past their values, through closed objects, and big-endian values swapped wrong
- **What:** CTN 3.0.6's `DCM_OpenFile`, as `docs/findings/ctn-dicom.md` describes it (its table):
  long messages and file names overflow fixed buffers (FS-90); an element of undefined length that
  is no sequence is read with a count of -1, taken for complete, and its value's bytes are read as
  the next elements (FS-91); the special elements read past short values (FS-92) and a short group
  length or a long Waveform Data Representation written past their memory (FS-93); FreeSurfer's
  copy swaps big-endian UL and SL in 2-byte pairs (FS-94); CTN 3.0.6 swaps a UL or SL of a length
  not a multiple of 4 past its end (FS-95) and leaves big-endian FD and FL unswapped (FS-96);
  nesting exhausts the stack (FS-97); an odd encapsulated fragment closes the object the reader
  then writes through (FS-98).
- **Evidence:** verified (`validation/probes/fs-dicom`: CTN 3.0.6 built from its source and
  FreeSurfer 8.2.0's copy, 10,030 generated files opened 11 times each in forked children; the
  crashes are the children's signals).
- **fMRIPrep:** none. **FreeSurfer:** none on its default paths (no default path reads DICOM; its
  volume readers ask CTN only whether a file is DICOM; `docs/findings/freesurfer-permissive.md`,
  closed to FreeSurfer's clean-room implementers).
- **larmorx:** corrected by default where the input makes sense (FS-91, FS-94, FS-96, rule A), with
  `reproduce` giving the original's results; crashes and memory never written are never reproduced
  (FS-90, FS-92, FS-93, FS-95, FS-97, FS-98: the defined part kept, zeros or an error, named).
  Found 2026-11-13.
- **D13 / gap:** none.

### FS-99 nlohmann/json 3.2.0's writer: the indent string's growth and its recursion — (c, rule A; a)
- **What:** the serializer's indent string starts with 512 copies of the indent character and,
  each time a level's indent passes its length, is doubled with spaces (`resize(2 * size, ' ')`):
  a tab-indented document nested past 512 characters of indent gets spaces; an indent step larger
  than the doubled string (`dump(2000)`) is written from past the string's memory. The writer and
  `basic_json`'s destructor recurse once per nesting level, so a value nested deeply enough
  exhausts the stack (the parser itself does not recurse).
- **Evidence:** verified (`validation/probes/fs-json`: nlohmann/json 3.2.0 and FreeSurfer 8.2.0's
  copy, documents nested 130 and 300 levels with indents 4 and a tab: the spaces reproduced).
- **fMRIPrep:** none. **FreeSurfer:** none (`mri_seg_overlap` writes with an indent of 4, three
  levels deep).
- **larmorx:** the indent character kept past 512 (rule A; `reproduce` the spaces, named); the
  string extended rather than read past; the writer and the values without recursion (nesting of
  10,000 levels or more named). Found 2026-11-13.
- **D13 / gap:** none.

### FS-281 to FS-284 miniz 1.15's inflater: zeros past the end, undefined symbols, uncovered patterns, distances past the output — (b, rule B; a)
- **What:** miniz 1.15 r4's `tinfl_decompress` and `mz_inflate`, as `docs/findings/miniz-inflate.md`
  describes them: with no more input to come, a stream that ends early is padded with zero bytes
  and decoded on (FS-281); the undefined length symbols 286 and 287 copy 3 bytes as a length of 0
  (past the buffer within 3 bytes of its end) and the undefined distance symbols 30 and 31 copy
  the byte under the cursor (FS-282); an incomplete code (none, or one code of any length) is
  accepted and a pattern without a code decodes as symbol 0 (FS-283); through the stream API's
  dictionary, a distance farther back than the output so far reads memory never written (FS-284).
- **Evidence:** verified (`validation/probes/fs-misc`: miniz 1.15 r4 and FreeSurfer 8.2.0's copy
  built by GCC 8.4.0, generated streams with these symbols, patterns and distances; the
  dictionary allocated zeroed to make FS-284 comparable).
- **fMRIPrep:** none. **FreeSurfer:** none on its default paths (only dcm2niix's reading of GE
  DICOM protocol data inflates, through `MZ_SYNC_FLUSH`; `docs/findings/freesurfer-permissive.md`,
  closed to FreeSurfer's clean-room implementers).
- **larmorx:** the stream fails at the defect (FS-281 to FS-283 rule B, FS-284 memory never
  written); `reproduce` gives miniz's bytes where they are defined (the zeros, the copies within
  the buffer, symbol 0, zeros for the dictionary never written), named. Found 2026-11-13.
- **D13 / gap:** none.

### FS-285 to FS-297 FreeSurfer 8.2.0's fs.volume: the volume-geometry block, the voxel arithmetic — (a, rule A; b, rule B; memory; crash)
- **What:** reading the volume-geometry block of linear transform and surface files: long words
  written past their buffers (FS-285, FS-286: the second word's overflow changes which key is
  compared), a blank line counted as the line before (FS-287), a blank first line compared as
  memory never written (FS-288). The voxel arithmetic: smaller second volumes, destinations or
  frames read and written at other voxels or outside (FS-289, FS-290), byte-only functions on other
  types (FS-291), `MRIdivide`'s byte loop after a zero divisor (FS-292), `MRIextractInto`'s freed
  destination (FS-293), negative row lengths (FS-294), truncated voxel sizes in the start and end
  positions (FS-295), 64-bit rows copied from half their column (FS-297); a NaN stored into a byte
  volume (FS-296).
- **Evidence:** verified (`validation/probes/fs-volume`: FreeSurfer 8.2.0's functions from the unit
  oracle's build against the port; seed 7, 37,000 cases, every comparable line identical with
  `reproduce`). The mechanisms: `docs/findings/freesurfer-volume.md` (closed to FreeSurfer's
  clean-room implementers).
- **fMRIPrep:** none known. **FreeSurfer:** none known on its default paths (the replays of the first
  programs that use these functions will say).
- **larmorx:** corrected by default where the rule says (FS-286, FS-287, FS-289, FS-292, FS-295,
  FS-297 rule A; FS-291 rule B); memory and crashes defined in both modes (FS-285, FS-288, FS-290,
  FS-293, FS-294, FS-296); `reproduce` gives the official build's result wherever it is defined.
  Found 2026-11-13.
- **D13 / gap:** none.

### FS-298 to FS-310 FreeSurfer 8.2.0's fs.volume: the samplers, the moves, the head box, reading transforms — (a, rule A; memory; crash)
- **What:** the samplers read 64-bit integer volumes as 32-bit halves (FS-298); cubic sampling
  divides by the number of points where its weights sum to 8 (FS-299) and, per frame, adds window
  points never read (FS-300); the sinc samplers write past 128 weights (FS-302). The translation and
  rotations write bytes into volumes of other types (FS-301), store a value never set for types the
  sampler refuses (FS-303) and crash after a rotation that cannot be inverted (FS-304). The head box
  of a volume whose centre of mass is not a number never returns (FS-305). Reading transforms: long
  names (FS-306), an `.xfm` ending in a % line (FS-307), an `.lta` without its header lines (FS-308,
  FS-309), a `%Generated by` line ending in `src` or `dst` (FS-310).
- **Evidence:** verified (`validation/probes/fs-volume`: FreeSurfer 8.2.0's functions from the unit
  oracle's build against the port; seed 7, 10,000 sampler cases, 6,000 move and head-box cases and
  2,000 transform-reading cases, every comparable line identical with `reproduce`). The mechanisms:
  `docs/findings/freesurfer-volume.md` (closed to FreeSurfer's clean-room implementers).
- **fMRIPrep:** none known. **FreeSurfer:** none known on its default paths (the replays of the
  first programs that use these functions will say).
- **larmorx:** corrected by default where the rule says (FS-298, FS-299, FS-301 rule A); memory and
  crashes defined in both modes (FS-300, FS-302 to FS-310); `reproduce` gives the official build's
  result wherever it is defined. Found 2026-11-13.
- **D13 / gap:** none.

### FS-311 to FS-315 FreeSurfer 8.2.0's fs.volume: the CMA labels and segmentation functions — (a, rule A; crash; memory)
- **What:** the segmentation functions turn a NaN or out-of-range voxel into the label -2147483648
  (FS-311); the supratentorial and cortical gray matter volume corrections count each thalamus voxel
  twice (FS-312), and the cortical one subtracts the left vessel label but not the right (FS-313);
  reading the cached brain volume statistics aborts on a measure's line without a number that ends
  in white space (FS-314); the left-right swap by label lists reads short lists past their end
  (FS-315).
- **Evidence:** verified (`validation/probes/fs-volume`, commands `cmalab`, `cmavol`, `lrswap`,
  `fixrib`, `lrseg`, `ohe`, `bvc`, `bvr`: FreeSurfer 8.2.0's functions from the unit oracle's build
  against the port; seed 7, 8,000 cases, every comparable line identical with `reproduce`, `fix`
  different only with its notices). The mechanisms: `docs/findings/freesurfer-volume.md` §8 (closed
  to FreeSurfer's clean-room implementers).
- **fMRIPrep:** none. **FreeSurfer:** FS-312 and FS-313 only where the statistics are computed without
  recon-all's cache; none known otherwise.
- **larmorx:** corrected by default (FS-311, FS-312, FS-313, rule A; FS-314 no number from the line);
  FS-315 an error in both modes; `reproduce` gives the official build's result wherever it is defined.
  Found 2026-11-13.
- **D13 / gap:** none.

### FS-316 to FS-319 FreeSurfer 8.2.0's fs.volume: resolution, fills, resampling by whole factors, changes of type — (c, rule A; a, D13; a, crash)
- **What:** the flood fill of a byte volume clamps a seed row or slice past the volume's height or depth
  to the width minus one (FS-316); downsampling by factors and the change of type with rescaling convert
  out-of-range numbers or NaN to the integer -2147483648 (FS-317); the mean of a frame's voxels above a
  threshold is always frame 0's (FS-318); upsampling with the sum conserved of a volume whose change to
  floats fails crashes (FS-319).
- **Evidence:** verified (`validation/probes/fs-volume`, commands `setres`, `vfill`, `fillfg`, `explane`,
  `fillplane`, `ups`, `dns2`, `dnsn`, `mft`, `lim`, `chtype`: FreeSurfer 8.2.0's functions from the unit
  oracle's build against the port; seed 13, 11,000 cases, every comparable line identical with
  `reproduce`, `fix` different only with its notices). The mechanisms: `docs/findings/freesurfer-volume.md`
  §9 (closed to FreeSurfer's clean-room implementers).
- **fMRIPrep:** none. **FreeSurfer:** none known on recon-all's paths.
- **larmorx:** corrected by default (FS-316, FS-318, rule A; FS-317 clamped, D13); FS-319 an error in
  both modes; `reproduce` gives the official build's result wherever it is defined. Found 2026-11-13. Downsampling factors (2026-11-18, rule B): a factor of 0, -0 or NaN, or one that puts an extent beyond the `int` range (FS-317), and a negative or infinite one (FS-961), are refused with a clear error by default; `reproduce` gives FreeSurfer's results, all deterministic (`validation/probes/fs-volume/dns_hand_cases.txt`: 64 of 64 identical with `reproduce`).
- **D13 / gap:** none.

### FS-320 to FS-325 FreeSurfer 8.2.0's fs.volume: splatting, derivatives, neighbour counts, linear transforms — (c, rule A; a, memory, out of bounds, hang)
- **What:** trilinear splatting into an integer volume wraps a sum beyond the voxel type's range (FS-320)
  and adds into a volume of 64-bit integers as 32-bit halves (FS-321); the directional derivatives and
  gradients of a volume of a type the trilinear sampler refuses use values never written (FS-322); the
  neighbour counts of a voxel more than 500 voxels outside read past the index tables (FS-323); the
  derivative at an infinite scale never returns (FS-324); the linear transform of a volume stores the last
  successful sample where one fails, and before the first a value never written (FS-325).
- **Evidence:** verified (`validation/probes/fs-volume`, commands `splat`, `sseq`, `sxyz`, `tkern`,
  `deriv`, `grad`, `nbrs`, `lxf`, `rsmat`: FreeSurfer 8.2.0's functions from the unit oracle's build against
  the port; seed 7, 22,000 cases, every comparable line identical with `reproduce`, `fix` different only
  with its notices). The mechanisms: `docs/findings/freesurfer-volume.md` §10 (closed to FreeSurfer's
  clean-room implementers).
- **fMRIPrep:** none. **FreeSurfer:** none known on recon-all's paths.
- **larmorx:** corrected by default (FS-320, FS-321, rule A); FS-322 and FS-325 take 0 where FreeSurfer's
  value was never written, FS-323 and FS-324 are errors, in both modes; `reproduce` gives the official
  build's result wherever it is defined. Found 2026-11-13.
- **D13 / gap:** none.

### FS-326 to FS-328, FS-461 FreeSurfer 8.2.0's fs.volume: resampling onto a template, value replacement — (c, rule A; a, crash)
- **What:** resampling by voting counts each label's votes in a byte, so counts stop at 255 and a label
  with more votes can lose to a lower one (FS-326); voting onto a template whose orientation is unknown or
  whose matrix does not invert crashes (FS-327); resampling a volume of 64-bit integers writes 32-bit halves
  of other voxels (FS-328); replacing a value in a byte volume touches frame 0 only (FS-461). Kept (rule
  C): the fill value of `MRIresampleFill` shows only in a volume of a type the sampling does not write.
- **Evidence:** verified (`validation/probes/fs-volume`, commands `rsfill`, `repval`: FreeSurfer 8.2.0's
  functions from the unit oracle's build against the port; seed 13, 4,000 cases, every comparable line
  identical with `reproduce`, `fix` different only with its notices; FS-326 and FS-461 by the port's tests).
  The mechanisms: `docs/findings/freesurfer-volume.md` §11 (closed to FreeSurfer's clean-room implementers).
- **fMRIPrep:** none. **FreeSurfer:** none known on recon-all's paths.
- **larmorx:** corrected by default (FS-326, FS-328, FS-461, rule A); FS-327 an error in both modes;
  `reproduce` gives the official build's result wherever it is defined. Found 2026-11-13.
- **D13 / gap:** none.

### FS-329, FS-330, FS-462 to FS-468 FreeSurfer 8.2.0's fs.volume: statistics, orientation strings, voxel-to-RAS matrices, 2-D images, neighbourhoods and labels — (c, rule A; a, memory, crash, undefined conversion)
- **What:** the statistics of a volume of 64-bit integers read 32-bit halves (FS-329), and the printed
  statistics of a volume without voxels or of an unread type are values never written (FS-330); the centre
  of a sampled volume divides by an extent that may be 0 (FS-462); an orientation string of fewer than two
  characters is read past its end (FS-463); a voxel-to-RAS matrix smaller than 3 x 4 is read past its
  elements (FS-464); the conversions between slices and 2-D images write or read past an image's pixels
  (FS-465), and an RGB image's later frames are read from the wrong place (FS-466); the parcellation
  smoothing counts negative labels outside its array (FS-467); the clipping of bright white matter stores
  out-of-range values through a byte (FS-468). Kept (rule C): that clipping stores every voxel as a whole
  byte, so a T1 volume of floats loses its fractions (FreeSurfer's T1 volume is bytes).
- **Evidence:** verified (`validation/probes/fs-volume`, part 9: FreeSurfer 8.2.0's functions from the unit
  oracle's build against the port; seed 13, 20,000 cases, every comparable line identical with `reproduce`,
  `fix` different only with its notices; FS-329 and FS-466 by the port's tests). The mechanisms:
  `docs/findings/freesurfer-volume.md` §12 (closed to FreeSurfer's clean-room implementers).
- **fMRIPrep:** none. **FreeSurfer:** none known on recon-all's paths.
- **larmorx:** corrected by default (FS-329, FS-466, FS-468, rule A and the D13 rule for undefined
  conversions); FS-330, FS-463, FS-465, FS-467 defined in both modes (0, the string's end, the pixels only, a
  bin of its own), FS-462 and FS-464 errors in both modes; `reproduce` gives the official build's result
  wherever it is defined. Found 2026-11-13.
- **D13 / gap:** none.

### FS-469 to FS-481 FreeSurfer 8.2.0's fs.volume: the partial-volume count, frames, orders, fractions, difference lists and mri2.cpp's voxelwise operations — (c, rule A; a, memory, crash)
- **What:** the partial-volume count of a label weighs a border voxel of an out-of-range label with memory
  contents (FS-469) and crashes without an intensity volume (FS-470) or with a negative or huge label limit
  (FS-471); narrow integer stores wrap (FS-472); the slice reversal reads b-tables past their rows (FS-473);
  the order by value keeps coordinates and values in bytes (FS-474); the partial-volume fractions count label 0
  outside the volume (FS-475) and never mark the last label in their second pass (FS-476); a difference list
  accepts an index at the extent (FS-477) and, applied in place, loses the colour table (FS-478); the
  intracranial volume estimate crashes on a transform file without a transform (FS-479); the vote's zero
  exclusion skips the last run (FS-480); the reshape of a 64-bit integer volume copies 32-bit halves (FS-481).
- **Evidence:** verified (`validation/probes/fs-volume`, part 10: FreeSurfer 8.2.0's functions from the unit
  oracle's build against the port; seeds 7 and 13, 65,000 cases, every comparable line identical with
  `reproduce`, `fix` different only with its notices). The mechanisms: `docs/findings/freesurfer-volume.md`
  §13 and §14 (closed to FreeSurfer's clean-room implementers).
- **fMRIPrep:** none. **FreeSurfer:** none known on recon-all's paths (mri_segstats' partial-volume counts
  pass the largest label plus one).
- **larmorx:** corrected by default (FS-472, FS-474, FS-476, FS-477, FS-478, FS-480, FS-481, rule A);
  FS-469, FS-473, FS-475 defined in both modes (the window mean, 0, label 0 left out); FS-470, FS-479 and a
  negative FS-471 errors in both modes; `reproduce` gives the official build's result wherever it is
  defined. Found 2026-11-14.
- **D13 / gap:** none.

### FS-482 to FS-486 FreeSurfer 8.2.0's fs.volume: volume-to-volume resampling, the frame PCA and voxel neighbourhood measures — (c, rule A; a, memory, crash)
- **What:** the resampling with a voxel-shift map takes, for a map of a type the sampler refuses, a shift never
  written (FS-482); the masked frame covariance and PCA count the mask voxels above 0.5 but sum those not below
  0.5 (FS-483); the PCA of a volume without frames crashes (FS-484); the gradient-direction measure near the far
  faces reads a window it filled only partly (FS-485). FS-486 withdrawn (not reached, 2026-11-23): the second
  derivative along the gradient of a refused type was thought to subtract a sample never written, but its first
  sample is the nearest one, which always sets the value.
- **Evidence:** verified (`validation/probes/fs-volume`, part 11: FreeSurfer 8.2.0's functions from the unit
  oracle's build against the port; seeds 7 and 13, 16,000 cases of the new commands, every comparable line
  identical with `reproduce`, `fix` different only with its notices). The mechanisms:
  `docs/findings/freesurfer-volume.md` §15 and §16 (closed to FreeSurfer's clean-room implementers).
- **fMRIPrep:** none. **FreeSurfer:** FS-485 possible in mri_segment near the volume's far faces (background in
  recon-all's volumes); the others none known.
- **larmorx:** FS-483 and FS-485 corrected by default (rule A); FS-482 defined in both modes (0); FS-484
  an error in both modes; `reproduce` gives the official build's result wherever it is defined. Found
  2026-11-14.
- **D13 / gap:** none.

### FS-487 to FS-490 FreeSurfer 8.2.0's fs.volume: the Talairach helpers, the segment mask and histogram — (a, crash, memory; c, rule A)
- **What:** the Talairach point conversions transform a point with a matrix their helper could not make without
  ending the program (a transform matrix that is not 4 x 4: `NULL`; a singular one ends the program in the products)
  and crash; the Talairach-to-voxel matrix of a transform array
  that holds no transform reads past the array (FS-487); the resampling out of Talairach space without a target
  volume uses it before its own check and crashes (FS-488); the mask of listed labels made in the segmentation
  itself clears each voxel before reading it (FS-489); the histogram of a segment with 0 bins counts before the array
  (FS-490).
- **Evidence:** verified (`validation/probes/fs-volume`, part 12: FreeSurfer 8.2.0's functions from the unit
  oracle's build against the port; parts 12 and 13, seeds 7 and 13, 10,000 cases of the new commands, every comparable line
  identical with `reproduce`, `fix` different only with its notices). The mechanisms:
  `docs/findings/freesurfer-volume.md` §17 and §18 (closed to FreeSurfer's clean-room implementers).
- **fMRIPrep:** none. **FreeSurfer:** none known (recon-all's transforms hold one invertible transform and its
  callers give a target).
- **larmorx:** errors in both modes where FreeSurfer crashes; for the empty transform array no matrix in both modes
  (`MatrixInverse: NULL input matrix!`, what FreeSurfer's read gave on the probe's runs); FS-489 corrected by default
  (rule A); FS-490 counted nowhere in both modes. Found 2026-11-14.
- **D13 / gap:** none.

### FS-491 to FS-497 FreeSurfer 8.2.0's fs.volume: the conformed template, segmentation morphology, masks, percentiles — (a, memory, hang; c, rule A)
- **What:** the conformed template that keeps a volume's direction cosines reads a voxel size and field of view
  past its arrays when the volume's orientation lacks an axis (FS-491) and converts fields of view to 32-bit
  integers without a check (FS-492); the erosion and dilation of a segmentation with a count that never reaches 1
  never end (FS-493); the threshold mask of byte volumes stores an out-of-range replacement as a truncated byte
  (FS-494); the percentile threshold at or past the end of its sorted list returns 0 (FS-495) or reads memory it
  does not own (FS-496); dilating a complex segmentation until nothing changes never ends (FS-497).
- **Evidence:** verified (`validation/probes/fs-volume`, part 14: FreeSurfer 8.2.0's functions from the unit
  oracle's build against the port; seeds 7 and 13, every comparable line identical with `reproduce`, `fix` different
  only with its notices); the open probe `validation/investigations/freesurfer-volume-probe/` (groups `vconf`, `vset`,
  `vmorph`, `vmask`, `vrules22`, 2026-11-23). The mechanisms: `docs/findings/freesurfer-volume.md` §19 and §20 (closed
  to FreeSurfer's clean-room implementers).
- **fMRIPrep:** none. **FreeSurfer:** none known (recon-all's conforming does not keep the cosines; its callers pass
  counts of 1 or more and percentages below 100).
- **larmorx:** FS-491 an error by default (zeros with `reproduce`: FreeSurfer's end, as the values it reads never
  reach an output); FS-492, FS-494, FS-495 corrected by default
  (rule A); FS-493 and FS-497 errors in both modes; FS-496 the largest value by default (0 with `reproduce`). Found
  2026-11-14.
- **D13 / gap:** none.

### FS-498 to FS-503 FreeSurfer 8.2.0's fs.volume: the volume histograms — (a, memory, crash, hang; b; c, rule A)
- **What:** the histograms of a whole volume, of a region of bytes and of a label in a region do not keep a voxel's bin
  inside the histogram (FS-498); the histogram equalisation indexes its histograms by intensity, past their arrays
  for a negative low limit or a volume whose minimum is not 0 (FS-499), and sets the bin values of the wrong histogram
  (FS-500); the white-matter segmentation by histograms crashes on integer volumes and huge ranges (FS-501) and never
  ends for a gray-matter limit below -1 (FS-502); the thresholded region histogram's counts depend on the thread count
  (FS-503).
- **Evidence:** verified (`validation/probes/fs-volume`, part 15: FreeSurfer 8.2.0's functions from the unit oracle's
  build against the port; seeds 7 and 13, every comparable line identical with `reproduce`, `fix` different only with
  its notices); the open probe `validation/investigations/freesurfer-volume-probe/` (groups `vhist` and `vrules23`,
  2026-11-24: FS-498's NaN bins and one-bin windows, FS-499's `free()` aborts, FS-501's crashes and FS-502's hang
  among their lines). The mechanisms: `docs/findings/freesurfer-volume.md` §21 (closed to FreeSurfer's clean-room
  implementers).
- **fMRIPrep:** none. **FreeSurfer:** none known (its callers histogram finite byte volumes from 0 to 255 with
  positive limits).
- **larmorx:** FS-498 bins kept inside by default (rule A); FS-499 reads 0 and writes dropped in both modes; FS-500
  corrected by default (rule A); FS-501 and FS-502 errors in both modes; FS-503 one thread's order. Found 2026-11-14.
- **D13 / gap:** none.

### FS-504 to FS-517 FreeSurfer 8.2.0's fs.volume: transform arrays, segmentations onto another grid, crops — (a, memory, crash, hang; b; c, rule A)
- **What:** the transform-array operations read missing arrays, transforms and matrices (FS-504), lose an inverse
  computed into an inverse without a matrix (FS-505), convert physical-voxel arrays to RAS wrongly (FS-506), convert
  only the first of several tkregister transforms (FS-507) and use a freed matrix after a failed FSL conversion
  (FS-508); the segmentation mapping's tissue-type vote reads outside its colour table and arrays (FS-509) and tests
  the wrong label's share (FS-510); the SPM warp stores a value never written (FS-511); the slice concatenation copies
  rows by the width (FS-512); the shift wraps rows and slices by the width (FS-513); the amygdala-cortex junction's
  threads race on shared voxels (FS-514); the crop around an RAS point leaves its field of view unset for some
  orientations (FS-515) and decides its LTA's direction backwards (FS-516); the crop around a voxel never ends for
  limits beyond int (FS-517).
- **Evidence:** verified (`validation/probes/fs-volume`, part 16: FreeSurfer 8.2.0's functions from the unit oracle's
  build against the port; seeds 7 and 13, every comparable line identical with `reproduce`, `fix` different only with
  its notices; FS-505 to FS-507 also by unit tests of the round trips); the open probe
  `validation/investigations/freesurfer-volume-probe/` (groups `vltawr`, `vltaxf`, `vltamisc`, `vrot` and `vrules25`,
  2026-11-24, part 11b: FS-504's writers of an array without transforms (crashes), its point weights (memory) and its
  coronal change (FreeSurfer ends in its matrix product in every run)). The mechanisms:
  `docs/findings/freesurfer-volume.md` §22 to §24 (closed to FreeSurfer's clean-room implementers).
- **fMRIPrep:** none. **FreeSurfer:** none known on recon-all's paths (one-transform arrays, FreeSurfer's colour
  tables, square slices).
- **larmorx:** FS-505, FS-506, FS-507, FS-510, FS-512, FS-513, FS-516 corrected by default (rule A); FS-504, FS-508,
  FS-509, FS-515, FS-517 errors in both modes; FS-511 0 in both modes; FS-514 one thread's order. Found 2026-11-14.
- **D13 / gap:** none.

### FS-518 to FS-520, FS-761 to FS-773 NrrdIO's NRRD reader — (a, crash, hang, exit, memory; c, rule A; e, rule B; f)
- **What:** NrrdIO r3991 (Teem 1.9.0's NrrdIO, with which FreeSurfer 8.2.0's programs read `.nrrd` and `.nhdr`
  volumes) misreads three space names (FS-518), resets the centering for `kinds: none` (FS-519), exits for a
  `3-gradient` axis (FS-520), never returns from a comment with an unprintable character (FS-761), aborts on messages
  longer than 256 bytes (FS-762), drops a last line without its newline (FS-763), prints the wrong number for a large
  space dimension (FS-764), writes a 17th value past its array for 16 dimensions (FS-765), formats data file templates
  with missing arguments or past their buffer (FS-766), overflows its ASCII token buffer (FS-767) and its data size
  (FS-768), reads high bytes in hex data by their low 7 bits (FS-769), fails a header in `/` with a relative data file
  (FS-770), reads outside its axis array when the data file comes before the dimension (FS-771), prints stale buffer
  bytes after a failed data file list (FS-772), and on Windows separates directories with `/` only (FS-773).
- **Evidence:** verified (`validation/probes/fs-nrrd-minc`: NrrdIO r3991 built from its source and FreeSurfer 8.2.0's
  own copy, every call in a forked child; 9,500 generated files, every comparison of the port with `reproduce`
  identical to both; the hangs, aborts and crashes seen in both originals). The mechanisms: `docs/findings/nrrdio.md`
  (closed to a clean room of this reader).
- **fMRIPrep:** none. **FreeSurfer:** none on recon-all's paths (no NRRD input).
- **larmorx:** FS-518, FS-519, FS-520, FS-763, FS-764, FS-770, FS-773 corrected by default (rule A); FS-769 an error
  by default (rule B); FS-761 corrected by default, an error with `reproduce`; FS-762, FS-765 to FS-768, FS-771 the same
  in both modes; FS-772 emulated. Found 2026-11-14.
- **D13 / gap:** none.

### FS-774 to FS-796 MINC 1.5.1's volume input over netCDF 3.6.0-p1 — (a, crash, memory, undefined conversion; c, rules A and B)
- **What:** MINC 1.5.1's volume_io and libsrc, over netCDF 3.6.0-p1's classic reader (with which FreeSurfer 8.2.0's
  programs read `.mnc` volumes), decompress through the shell with the name unquoted (FS-774), read negative offsets
  (FS-776), divide by zero for a wrapped element count (FS-777), parse zeros past a file's end for absurd counts
  (FS-778), go on with values never written for files without an image, empty strings, missing `spacing`, char images,
  foreign `image-max` dimensions and short cosine lists (FS-779 to FS-781, FS-784, FS-785, FS-792), overflow buffers for
  long names and many dimensions (FS-782, FS-783), convert NaN and out-of-range bounds with C's undefined conversions
  (FS-786, FS-787), count large volumes in 32 bits (FS-789), read empty dimensions through null pointers (FS-790), keep
  the previous dimension's cosines (FS-791), read an earlier block past a short file's end (FS-793), and scramble a
  volume with a dimension of size 1 whose order differs from the volume's (FS-794 to FS-796). FreeSurfer 8.2.0's own
  copy of MINC also refuses doubles (FS-775) and compressed files (FS-788), each ending the program.
- **Evidence:** verified (`validation/probes/fs-nrrd-minc`: MINC 1.5.1 and netCDF 3.6.0-p1 built from their release
  tarballs, and FreeSurfer 8.2.0's own copies, every read in a forked child; 23,000 generated files: every comparison of
  the port with `reproduce` identical to both originals but the cases these defects' undefined behaviour makes
  incomparable, counted). The mechanisms: `docs/findings/minc-volumes.md` (closed to a clean room of these routines);
  FreeSurfer's copy: `docs/findings/freesurfer-permissive.md` (closed to FreeSurfer's clean-room implementers).
- **fMRIPrep:** none. **FreeSurfer:** none on recon-all's paths (no MINC input), only where a user gives a `.mnc` volume.
- **larmorx:** FS-775, FS-788, FS-793, FS-794 corrected by default (rule A); FS-781 and FS-791 by rule B; FS-786 and
  FS-787 clamped (D13); the rest defined in both modes. Found 2026-11-15.

### FS-797 to FS-801 MINC 1.5.1's volume output over netCDF 3.6.0-p1 — (a, crash, memory; c, rule A)
- **What:** writing a volume as MINC 1 (volume_io's `output_volume`, with which FreeSurfer 8.2.0's `mincWrite`
  writes `.mnc` files): a volume with a dimension of size 0 is allocated with pointers into no bytes (FS-798), a
  volume never allocated is read through null or unset pointers (FS-799), a volume without spatial axes takes its
  transform from memory never written (FS-800), a volume created without a type keeps a range and sign never
  written (FS-801); FreeSurfer's own copy also refuses a fourth (time) dimension, ending the program (FS-797). A
  char volume is FS-781 on this path too.
- **Evidence:** verified (`validation/probes/fs-nrrd-minc`'s write mode: every case set up and written by MINC
  1.5.1 and netCDF 3.6.0-p1 built from their release tarballs and by FreeSurfer 8.2.0's own copies in a forked
  child; 12,000 cases over six seeds, 17,433 comparisons: the files, step dumps, messages and exit statuses of
  the port with `reproduce` identical to both originals but the 1,738 cases these defects' undefined behaviour
  makes incomparable, counted). The mechanisms: `docs/findings/minc-volumes.md` ("Writing a volume"); FreeSurfer's copy:
  `docs/findings/freesurfer-permissive.md` (closed to FreeSurfer's clean-room implementers).
- **fMRIPrep:** none. **FreeSurfer:** none on recon-all's paths (no MINC output); FS-797 for any `mri_convert ...
  out.mnc` of a multi-frame volume.
- **larmorx:** FS-797 corrected by default (rule A); FS-798 to FS-801 defined in both modes. Found 2026-11-15.
- **D13 / gap:** none.

### FS-802 to FS-808 FreeSurfer 8.2.0's fs.volume: bright voxels outside the white matter, binary volumes — (a, memory; c, rule A; e, rule B)
- **What:** finding bright voxels outside the white matter takes each T1 value as a wrapped byte (FS-802); binarizing
  from a first frame above 0 writes masked and edge voxels into the wrong output frames (FS-803); the binary
  dilation and erosion read a voxel's own value from a frame its working copy lacks (FS-804), select the chosen
  frame again from the one-frame binarized volume (FS-805), accept a frame one past the last (FS-806), go on after
  their own check fails (FS-807) and compare a multi-frame input's thresholds with its byte copy when no working type
  is chosen (FS-808).
- **Evidence:** verified (`validation/probes/fs-volume`, part 17: FreeSurfer 8.2.0's functions from the unit oracle's
  build against the port; seeds 7 and 13, 11,000 cases each, every comparable line identical with `reproduce`, `fix`
  different only with its notices); the open probe `validation/investigations/freesurfer-volume-probe/` (groups
  `vbright`, `vbin`, `vdem` and `vrules24`, 2026-11-24: FS-802's values in floats, shorts and ints, FS-803's crashes,
  FS-804's to FS-806's frames past a one-frame copy, FS-807's and FS-808's settings among their lines; `vdem`, 2026-11-25:
  FreeSurfer's copies of two- and three-frame `float` volumes with the working types `int` and `float`, the `float`
  copy keeping a NaN that passes the thresholds, as a byte copy would not). The mechanisms:
  `docs/findings/freesurfer-volume.md` §25 (closed to FreeSurfer's clean-room implementers).
- **fMRIPrep:** none. **FreeSurfer:** none known on recon-all's paths (`mris_place_surface` reads a byte
  `brain.finalsurfs`; its ventricle fill morphs frame 0 of a one-frame volume).
- **larmorx:** FS-802, FS-803, FS-804, FS-805, FS-808 corrected by default (rule A); FS-806, FS-807 by rule B. Found
  2026-11-15.
- **D13 / gap:** none.
### FS-886 to FS-893 FreeSurfer 8.2.0's fs.volume: transforms at a point, a subject's transform for tkregister, voxel lists — (a, memory, hang; c, rules A and C)
- **What:** the weighted transform at a point keeps at most 4,096 weights (FS-886); making a subject's transform work
  with tkregister's coordinates builds its paths in 2,000 bytes (FS-887); a voxel list of a range's border voxels takes
  the interior's count (FS-888); a negative skip never ends (FS-889); the voxel-list functions read and write past their
  arrays for counts and indices beyond them (FS-890); sorting a list leaves the frame indices behind (FS-891); a list made
  from a volume never gets its maximum count (FS-892); copying a list with spline slopes zeroes them (FS-893).
- **Evidence:** verified (`validation/probes/fs-volume`, part 18: FreeSurfer 8.2.0's functions from the unit oracle's
  build against the port; seeds 7 and 13, 18,000 cases each, every comparable line identical with `reproduce`, `fix`
  different only with its notices); the open probe `validation/investigations/freesurfer-volume-probe/` (groups `vcc`
  and `vrules24`, 2026-11-24: `VLSTcreateInRegion`'s FS-889 (its hang ended by the alarm), FS-890 (a second frame past
  the count) and FS-892 among their lines; groups `vltamisc`, `vlst` and `vrules25`, 2026-11-24, part 11b:
  `LTAtransformAtPoint`'s weights, `VLSTcreate`'s border count (FS-888) into a list large enough and past new arrays
  (FS-890), its two negative skips (FS-889, ended by the alarm), the sorts and copies past a list's arrays (FS-890),
  the sort's frames (FS-891), the copies' slope arrays and their end (FS-893)). The mechanisms:
  `docs/findings/freesurfer-volume.md` §26 and §27 (closed to FreeSurfer's clean-room implementers).
- **fMRIPrep:** none. **FreeSurfer:** none known on recon-all's paths (`mri_ca_label`, `gcamorph.cpp` and `mrimorph.cpp`
  make whole one-frame lists with skip 0; recon-all's arrays hold one transform; subjects' paths are short).
- **larmorx:** FS-888, FS-891 corrected by default (rule A); FS-886, FS-887, FS-889, FS-890 errors (rule B); FS-892,
  FS-893 kept (rule C). Found 2026-11-16.
- **D13 / gap:** none.
### FS-894, FS-951 to FS-953 CTN 3.0.6: an element's value asked for — a misnamed routine, a sequence read as data, a failed read taken for complete, an odd swap — (f, rule C; a, rule B)
- **What:** CTN 3.0.6's `DCM_GetElement` and `DCM_GetElementValue`, as `docs/findings/ctn-dicom.md` describes them:
  the messages name the routine `DCM_GetElementVM` and show a group with no element as its number twice (FS-894); a
  sequence asked for with a request that does not say SQ is copied from the memory of its list of items (FS-951); a
  request of 4 GiB - 1 bytes of pixel data left in the file fails to read and is taken for complete (FS-952); an odd
  count of big-endian 16-bit pixel data is swapped past its end until the count wraps (FS-953).
- **Evidence:** verified (`validation/probes/fs-dicom`, its element script: CTN 3.0.6 built from its source and
  FreeSurfer 8.2.0's copy, 10,038 generated files opened five times each with element requests on every object, in
  forked children: 0 different, every request of the explained cases whose original finished checked one by one).
- **fMRIPrep:** none. **FreeSurfer:** none on its default paths (no default path reads DICOM; its DICOM reader asks
  for whole values with the element `DCM_GetElement` gave, refuses an undefined pixel length first).
- **larmorx:** FS-894 kept (rule C: messages only); FS-951 and FS-952 errors (rule B), `reproduce` CTN's result with
  the bytes it never wrote left out; FS-953 the whole pairs swapped in both modes (a crash is never reproduced), named.
  Found 2026-11-16.
- **D13 / gap:** none.

### FS-954 to FS-957 FreeSurfer 8.2.0's fs.volume: transform arrays converted between voxel and RAS coordinates and composed — (c, rules A and C; a, rule A)
- **What:** converting an array to voxel coordinates stores every converted matrix in the first transform (FS-954) and,
  without a destination volume, crashes copying its geometry (FS-957); converting to RAS without volumes runs the
  conversion the other way, as FreeSurfer has kept on purpose since 2018 (FS-955); composing with a left and a right
  matrix into another array keeps only the right product (FS-956).
- **Evidence:** verified (`validation/probes/fs-volume`, part 19: FreeSurfer 8.2.0's functions from the unit oracle's
  build against the port; seeds 7 and 13, 4,000 cases each, every comparable line identical with `reproduce`, `fix`
  different only with its notices; every FS-957 case of seed 7, 111, is a segmentation fault of the original); the open
  probe `validation/investigations/freesurfer-volume-probe/` (groups `vltacv`, `vltacmp` and `vrules26`, 2026-11-25,
  part 11c: FS-954 with two and three transforms, FS-955 with valid and invalid geometries, FS-956 into a new array, into
  another and in place (both products there), FS-957's crashes). The mechanisms:
  `docs/findings/freesurfer-volume.md` §28 (closed to FreeSurfer's clean-room implementers).
- **fMRIPrep:** none. **FreeSurfer:** none on recon-all's default steps (the callers are `mri_nl_align`,
  `mri_linear_align`, `mri_hires_register`, `mri_jacobian`, `mris_ca_deform`, `mri_apply_bias`; arrays of one transform).
- **larmorx:** FS-954, FS-956, FS-957 corrected by default (rule A), `reproduce` FreeSurfer's (FS-957: an error where it
  crashes); FS-955 kept (rule C). Found 2026-11-16.
- **D13 / gap:** none.
### FS-958, FS-959 libtiff 3.6.1: rows read into no buffer, strips and tiles started with a count of 0 — (a, crash)
- **What:** libtiff 3.6.1 as FreeSurfer 8.2.0 builds it (`docs/findings/libtiff-3.6.1.md`, "Reads into no buffer"):
  `TIFFReadScanline` and `TIFFReadTile` given a null pointer for a row or tile of more than 0 bytes write the decoded
  bytes through it once the codec decodes any (and byte-swap them there for a file of the other byte order); Deflate's
  zlib refuses the null buffer before anything (`ZIPDecode: <name>: zlib error: <zlib's message>`, -1) (FS-958).
  Starting a strip or tile divides by the strips per image or by the tiles across or down; a count of 0 (32-bit
  overflows) ends the program with SIGFPE (FS-959). A row of 0 bytes into no buffer (FreeSurfer's image 0 pixels wide)
  is defined: every codec but Deflate reads it as into a buffer of no bytes, Deflate refuses it.
- **Evidence:** verified (`validation/probes/fs-tiff`, its `nopix` and `null` modes: libtiff 3.6.1 built from its
  release and FreeSurfer's `libtiff.a`, files mostly 0 pixels wide read into no buffer and into buffers of no bytes,
  and the generated files read into no buffer; every crash of the original with one of the two noted).
- **fMRIPrep:** none. **FreeSurfer:** none on its default paths (TIFF is read only through its image readers).
- **larmorx:** FS-958 decoded and dropped, nothing swapped; FS-959 row, column and sample 0; both noted in both modes
  (a crash is never reproduced). Found 2026-11-16.
- **D13 / gap:** none.
### FS-960 FreeSurfer 8.2.0's fs.volume: a tensor volume's rows all at its first voxel — (c, rule A)
- **What:** the voxel operations that walk a volume through its rows directly, with an element type of their own
  (bytes or floats whatever the volume's type), find every row of a tensor volume (type 6), of every slice and frame,
  at the volume's first voxel: element `x` of any row is element `x` from the start of the volume's buffer. A walk
  then reads the same first values for every row, and writes every row over them (the last row written stays, the
  rest of the volume is not touched). The volume's other accesses are not affected. FS-166 is the same row layout
  seen by the full copy.
- **Evidence:** verified (`validation/probes/fs-volume`, tensor volumes among the random types and as the
  destinations of `MRIinvertContrast`, `MRIscaleAndMultiply` and the moves: seed 7's 224 such lines of those
  commands, 168 comparable, all identical with `reproduce`, 18 with the rows stepped; every command at seed 7, 33
  comparable such lines, all identical, 9 with the rows stepped).
- **fMRIPrep:** none. **FreeSurfer:** none known on its default paths (no reached program makes a tensor volume).
- **larmorx:** each row at its own place by default; `reproduce` FreeSurfer's rows; noted in both modes where a walk
  reaches a row but slice 0's row 0. Found 2026-11-17 (track E's spec read-through, `specs/freesurfer-volume.md` §6).
- **D13 / gap:** none.
### FS-961 FreeSurfer 8.2.0's fs.volume: downsampling by a negative or infinite factor — (e, rule B)
- **What:** downsampling a volume by factors (`MRIdownsampleN`) takes a negative or infinite factor: a
  negative factor gives an extent below 0 (or 0), an infinite one an extent of 0. With a new volume, its
  allocation then fails (`MRI::Shape::Shape(): volume size must be greater than 0 in every dimension`, then
  `error: could not allocate memory for slice 1 out of <n>` or `for <n> slices`, status 1), except that an
  infinite factor along the width returns a volume 0 voxels wide; with a given destination, `ERROR:
  MRIdownsampleN: dimension mismatch` and no volume. The factors 0, -0 and NaN, and factors so small that an
  extent passes the `int` range, give -2147483648 through FS-317's conversion and the same kinds of errors
  (`error: could not allocate -2147482648 elt index array`, status 254).
- **Evidence:** verified (`validation/probes/fs-volume/dns_hand_cases.txt`: 16 factor triples, 0, -0, quiet
  and signalling NaNs, -1, -3, -0.5, plus and minus infinity, 1e-40, 1e-30, on two seeded cases without and
  two with a destination: 64 of 64 lines identical with `reproduce`; the seeded generator draws such factors
  since).
- **fMRIPrep:** none. **FreeSurfer:** none known (its programs' factors are positive).
- **larmorx:** refused by default before anything is made (`MRIdownsampleN: the downsampling factors must be
  positive and leave every extent within the int range (Fc <fc>, Fr <fr>, Fs <fs>)`, status 252, rule B),
  with FS-317's cases; `reproduce` gives FreeSurfer's results. Found 2026-11-18 (track E's spec
  read-through of `specs/freesurfer-volume.md` part 6a: a factor of 0 would have made the default clamp the
  extent to 2,147,483,647).
- **D13 / gap:** none.
### FS-962 to FS-964 FreeSurfer 8.2.0's fs.bspline: the upsampling of a thin volume, the pyramids' single-voxel axes, sampling a B-spline of another degree — (c, rule A; c, rule D; a, memory)
- **What:** (FS-962) doubling a volume's resolution with cubic B-splines (`MRIupsample2BSpline`), on a
  volume one row high (one slice deep), copies the source's own row (slice) over the destination's
  expanded lines, at the destination's doubled columns (and rows), so the output holds the source's voxels
  at the wrong places and voxels read past the source's extent. (FS-963) halving and doubling the
  resolution (`MRIdownsample2BSpline`, `MRIupsample2BSpline`) change the voxel size of an axis of one voxel,
  which they do not resample: halving doubles it (with `thick` and `ps`) and puts the voxel's centre half a
  source voxel off, doubling halves it. (FS-964) sampling a B-spline whose degree is not 2 to 9 (one
  allocated and never computed) on a volume of one voxel with a degree below 0 reads interpolation indices
  never set; with a degree above 9 the indices are written past their arrays.
- **Evidence:** verified (the probe `validation/probes/fs-volume`, its B-spline commands: seeds 7 and 13,
  2,100 cases of them, 0 different with `reproduce` where FreeSurfer stays within its memory; FS-962's
  copies mostly read past the source's buffer, so most of its cases are not comparable).
- **fMRIPrep:** none. **FreeSurfer:** FS-962 none (no program calls the upsampling); FS-963 only
  `mri_robust_register`'s pyramid on two-dimensional images; FS-964 none (the computation refuses other
  degrees).
- **larmorx:** FS-962: the expanded lines kept by default (rule A), `reproduce` copies as FreeSurfer does;
  FS-963: FreeSurfer's geometry in both modes until `mri_robust_register`'s port measures whether a
  correction changes its two-dimensional registrations (rule D); FS-964: an error in both modes, but under
  `reproduce` a degree above 9 on coefficients with an axis longer than one voxel ends as FreeSurfer does
  (its stores past the index arrays come first, then `Invalid spline degree` on standard output and status
  1: the official build stores one to three indices per axis at about four times the degree in bytes past
  the arrays, deterministic while those bytes are inside the stack; degree 100,000 crashed in the probe,
  every degree from 10 to 10,000 and 2^31 - 1 ended so; relay 41, the fs.bspline clean room's item 50). Found
  2026-11-18 (queue 3.2-01).
- **D13 / gap:** FS-963's measurement (3.2-13).

### FS-965 FreeSurfer 8.2.0's fs.volume: histograms whose bin count is the values' range — (a, memory, rule B)
- **What:** the volume histograms (`MRIhistogram`, `MRIhistogramRegion`, `MRIhistogramLabel`,
  `MRIhistogramLabelRegion`, `MRIhistogramVoxel`, `MRIhistogramRegionWithThreshold`, the region histogram)
  asked for 0 bins or fewer take one bin per unit of the values' range: a range of 1.1 × 10^9 asks for two
  arrays of 1.1 × 10^9 bins (9,008,828,424 bytes), allocated and then filled.
- **Evidence:** observed (the probe's seed 1 after relay 39 of track C: an integer volume painted with
  values up to 1.1 × 10^9; the port's default run grew past its 24 GiB memory box and was killed there).
- **fMRIPrep:** none. **FreeSurfer:** none known (recon-all's histograms are of bytes or of given counts).
- **larmorx:** a count above 2^26 bins (512 MiB) refused with a clear error in both modes (`HISTOalloc(<n>):
  a histogram of <n> bins (the values' range, <min> to <max>) is refused (FreeSurfer allocates <bytes>
  bytes here)`, status 254), rule B; FreeSurfer's result there depends on the machine's memory. Found
  2026-11-18.
- **D13 / gap:** none.
### FS-966 to FS-968 FreeSurfer 8.2.0's fs.robust: the orientation of a symmetric or non-finite image, the distance from a failed SVD — (a, memory; a, rule B; c, rule B)
- **What:** (FS-966) the principal axes of an image's intensities (`CostFunctions::orientation`) sort the three
  eigenvalues by finding the largest and the smallest from the first; when none is above another (all equal, or
  NaN) both are the first and the middle axis is read from a fourth column of the 3 x 3 eigenvector matrix:
  two numbers of the first column and one past the matrix. (FS-967) the same on an image with an infinite or
  NaN voxel: VNL's symmetric eigensystem never returns (the program hangs) or stops without eigenvectors
  (`vnl_symmetric_eigensystem: ierr = <i>`), which are then read (memory never written). (FS-968) the distance
  between two rigid transforms (`MyMatrix::RigidTransDistSq`) inverts the first with VNL's SVD; on a matrix
  with an infinite or NaN entry the SVD can stop without converging (VNL's `suspicious return value` warning)
  and the distance is computed from the decomposition reached.
- **Evidence:** verified (the probe `validation/probes/fs-robust`: FreeSurfer's `mri_robust_register/` files
  compiled with the official flags; seeds 1, 7 and 13, 16,100 cases: every FS-966 and FS-967 case with the
  official code hanging or reading the eigenvector matrix past its end, FS-968's lines identical with
  `reproduce` but for the NaNs' bits).
- **fMRIPrep:** none. **FreeSurfer:** FS-966 only with `--initorient` on an image whose intensity
  distribution is isotropic; FS-967 none (the centroids, computed first, end both programs on such an
  image); FS-968 none (the registration's transforms are finite).
- **larmorx:** FS-966: the eigensystem's own order by default; `reproduce` reads FreeSurfer's fourth column
  (0 for the number past the matrix). FS-967 (rule B): an error and status 1 by default (as the centroid ends
  on such an image); `reproduce` FreeSurfer's result where VNL returns with eigenvectors, the same error where
  it hangs or leaves them unwritten. FS-968 (rule B): after VNL's warning an error and status 1 by default;
  `reproduce` FreeSurfer's number. Found 2026-11-18 (queue 3.2-02).
- **D13 / gap:** FS-968's NaNs' bits under `reproduce` (VNL's double SVD's operand orders are not yet read from
  the official build's object code).
### FS-969 and FS-970 FreeSurfer 8.2.0's fs.robust: the matrix square root of a non-finite or an empty matrix — (c, rule B; c, rule B)
- **What:** (FS-969) the robust registration's matrix square root (`MyMatrix::MatrixSqrt`, from LAPACK's
  complex Schur form `zgees_` in `SchurComplex`) of a matrix with an infinite or NaN element: LAPACK's
  `zlahqr` never converges on it (an infinite element becomes NaN in `zlascl`'s scaling), `zhseqr` retries
  with `zlaqr0` on a 49 x 49 copy, `SchurComplex` prints `info = 2, something went wrong:` and `the QR
  iteration failed, but the last 0 eigenvalues may be correct` (on the 2 x 2 matrices observed) and goes
  on, its `assert(info == 0)` compiled out; where the NaN is isolated by `zgebal`'s permutations the NaNs
  pass through the products instead. The square root's two checks (`Result too imaginary`, `not close
  enough`) never fail on NaNs, so a NaN matrix is returned. (FS-970) an empty matrix: `zgees_` refuses
  `LDA = 0` (`XERBLA`: ` ** On entry to ZGEES parameter number  6 had an illegal value` on standard
  output, then Fortran's `STOP`): the program ends with status 0.
- **Evidence:** verified (the probe `validation/probes/fs-robust`, `check.py --family sqrtm`: FreeSurfer's
  `MyMatrix.cpp` compiled with the official flags and Ubuntu 22.04's static LAPACK, as the official
  binary links it; seeds 1, 7 and 13, 10,200 cases: 135 FS-969 matrices on which `zlahqr` does not
  converge, 516 FS-970 ends, every other line reproduced bit for bit).
- **fMRIPrep:** none. **FreeSurfer:** none (the registration's transforms are finite, its matrices 3 x 3
  and 4 x 4).
- **larmorx:** FS-969 (rule B): an error and status 1 by default; `reproduce` FreeSurfer's result where
  `zlahqr` converges, an error where `zlaqr0` would run (not ported). FS-970 (rule B): an error and status
  1 by default; `reproduce` LAPACK's line and status 0. Found 2026-11-20 (queue 3.2-02, its second part).
- **D13 / gap:** FS-969's `reproduce` where `zlaqr0` runs (`zlaqr0`, `zlaqr3`, `zlaqr4`, `zlaqr5`,
  `ztrexc`: about 3,000 lines of LAPACK, for non-finite matrices only).
### FS-1061 to FS-1067 FreeSurfer 8.2.0's fs.robust: the registration step and its solvers — (a, overflow; c, rule D pending; a, memory; a, out of bounds; a, crash; a, out of bounds; a and c, rule B)
- **What:** (FS-1061) a robust registration step of an image pair of more than 2,147,483,647 voxels
  and frames numbers its system's rows in 32-bit integers, which wrap: some voxels would get other
  voxels' weights. (FS-1062) a subsampled step (`--subsample`) forms its system with the subsampled
  grid's positions while it reads the image at twice them: its rotation, scale and shear columns are
  half what the image's positions give. (FS-1063) a transformation model set from a `double` parameter
  vector of another length than its own is left with memory contents: every step of the registration
  in double precision with an intensity scale (`--doubleprec --iscale`) builds its matrix from them
  (observed: a three-parameter model's parameters `00000005e2c796d5 0 0`, the first a pointer's bits).
  (FS-1064) the median and median absolute deviation of an empty list read memory before and past it.
  (FS-1065) the robust location of a set of values (Tukey's biweight; `mri_robust_template --average
  2`) writes its weights through an empty vector: a crash unless the first robust sigma is below
  `2e-6`. (FS-1066) the least-squares location without a design matrix writes the mean past its result
  and returns memory contents. (FS-1067) a step's system with fewer rows (usable voxels) than
  parameters: the robust solve reads past its arrays (memory contents) and the least squares gives
  VNL's minimum-norm solution. The details: `docs/findings/freesurfer-robust.md` §6 (closed to
  FreeSurfer's clean-room implementers).
- **Evidence:** verified (the probe `validation/probes/fs-robust`, `check.py --family regstep`:
  FreeSurfer's `Regression`, `RobustGaussian`, `Transformation`, `Quaternion` and `RegistrationStep`
  compiled with the official flags; seeds 1, 7, 13, 4,000 cases: FS-1063 49 times in seed 1's 1,000
  (memory contents in the official output), FS-1065 crashes, FS-1066 and FS-1067 memory contents, every
  other line reproduced bit for bit); FS-1061 and FS-1062 from the source.
- **fMRIPrep:** FS-1062 possibly: sMRIPrep averages several T1w images with `mri_robust_template
  --subsample 200` (to measure); the others none. **FreeSurfer:** recon-all's averaging of several T1w
  inputs likewise for FS-1062.
- **larmorx:** FS-1061 computed as FreeSurfer, noted; FS-1062 kept (rule D: measured with FS-963 at the
  replays of `mri_robust_register` and `mri_robust_template`, queue 3.2-13 to 3.2-16); FS-1063 the vector's
  first parameters in both modes; FS-1064 NaN; FS-1065 the weights sized to the values; FS-1066 the mean;
  FS-1067 (rule B) an error and status 1 by default, `reproduce` ends too. Each noted. Found 2026-11-22
  (queue 3.2-03, its first part).
- **D13 / gap:** FS-1063 to FS-1066 are memory contents or a crash (not reproduced); FS-1067's least
  squares of a wide matrix under `reproduce` (not ported).
### FS-1068 and FS-1069 FreeSurfer 8.2.0's fs.robust: the registration — (a, crash; a, out of bounds)
- **What:** (FS-1068) the half-way maps of a robust registration that ran no iteration (the finest level
  skipped by `--highit 0` where the images are too small for a coarser level) are read from empty
  matrices: a crash or memory contents. (FS-1069) a registration step of two images of different extents,
  frames or types reads past the smaller one: an intensity-only registration without symmetry
  (`--iscaleonly --nosym`) of images of different sizes reaches it (FreeSurfer's size checks of the step
  are compiled out). The details: `docs/findings/freesurfer-robust.md` §7 (closed to FreeSurfer's
  clean-room implementers).
- **Evidence:** verified (the probe `validation/probes/fs-robust`, `check.py --family reg`: FreeSurfer's
  `RegRobust` and `Registration` compiled with the official flags on 1,360 registrations of analytic
  volume pairs, seeds 1, 7 and 13: FS-1069's cases abort in FreeSurfer, every other line but FS-1063's
  reproduced bit for bit); FS-1068 from the source and the probe (the maps read before any iteration).
- **fMRIPrep:** none. **FreeSurfer:** none on recon-all's default paths.
- **larmorx:** both an error and status 1 in both modes, noted. Found 2026-11-22 (queue 3.2-03, its
  second part).
- **D13 / gap:** none (a crash and memory contents are not reproduced).

### FS-1070 to FS-1073 FreeSurfer 8.2.0's `mri_robust_register` — (a, crash; a, crash; a, memory; a, memory)
- **What:** (FS-1070) an option that takes an argument given last makes the program abort (a name) or
  crash (a number). (FS-1071) an `--lta` name of 1,024 bytes or more makes it abort after its results are
  printed, before the transform is written. (FS-1072) `--ixform` of a morph reads the morph as a linear
  transform array. (FS-1073) in double precision with an intensity scale (`--doubleprec --iscale`),
  FS-1063's memory contents are, for five of the models, the solution with its first two parameters
  replaced by the memory allocator's words (glibc 2.35: a tiny positive number and 0): the step's x and y
  translations are lost and the registration goes elsewhere. The details:
  `docs/findings/freesurfer-robust-register.md` §2 (closed to FreeSurfer's clean-room implementers).
- **Evidence:** verified (the probe `validation/probes/fs-robust-register`, `check.py`: the official
  program on 900 seeded and hand-made cases of seeds 1, 7 and 13; FS-1070 and FS-1071 measured, FS-1071
  with a 1,211-byte name; FS-1073: every double-precision intensity-scaled case of the five models
  reproduced, 33 cases); FS-1072 from the source.
- **fMRIPrep:** none (its call, `--satit --iscale`, reaches none). **FreeSurfer:** none on recon-all's
  default paths (it runs the program only for `-all-info`).
- **larmorx:** FS-1070 an error naming the option, status 1 (`reproduce` aborts as FreeSurfer where it
  aborts); FS-1071 the name used (`reproduce` aborts); FS-1072 an error in both modes; FS-1073 the step's
  solution (`reproduce` FreeSurfer's values). Found 2026-11-22 (queue 3.2-13).
- **D13 / gap:** FS-1070's segmentation faults and FS-1072 are not reproduced (a crash, memory); FS-1063's
  other models stay as decided (the solution in both modes).
- **FS-1074** (a, crash; rule B; relay 45 of track C): the entropy images (`--cost ROBENT`) with
  `--entradius` below 0 ask for a box of a negative side: for a 3-D image the program prints its Gaussian
  line and aborts (`terminate called after throwing an instance of 'std::bad_array_new_length'`, status
  134); for a 2-D image it registers images of zeros. A radius whose cube of weights holds 2^31 or more
  entries aborts or writes past the weights. Evidence: verified (the probe's entropy cases: the abort
  reproduced byte for byte with `reproduce`; the 2-D zeros compared). larmorx: an error by default
  (`MyMRI::entropyImage: the entropy radius <r> gives no box of voxels (FreeSurfer fails here)`, status
  1); `reproduce` the abort or the zeros; the error in both modes where FreeSurfer writes past its
  weights. fMRIPrep and recon-all: none. Found 2026-11-23 (queue 3.2-13).
- **FS-1075** (a, memory: released; rule A; relay 48 of track C): the half-way outputs (`--halfmov`,
  `--halfdst`, `--halfweights`, `--halfmovlta`, `--halfdstlta`) after a registration with a cost other than
  ROB and ROBENT take the half-way space's geometry from memory the program has already released. Measured
  on 24 cases of every such cost, three runs each (never served from a cache): of the 21 that reach it, 5
  gave the registration's target in all three runs (the memory still held it), 16 memory contents (13 of
  them different from run to run): runs ending with status 1 (`MRI::Shape::Shape(): volume size must be
  greater than 0 in every dimension`, `could not allocate memory for slice ...`) or 252, sizes that exhaust
  the memory, garbage geometry with status 0. Evidence: measured. larmorx: the registration's target at the
  last resolution it registered (the destination as the registration resampled it), in both modes, named;
  FreeSurfer's printed half-way maps as they are (identical on the 19 comparable cases; every byte identical
  on the 4 whose memory held the target). fMRIPrep and recon-all: none. Found 2026-11-23 (queue 3.2-13).
- **FS-1076** (a, out of bounds; rule B; relay 48 of track C): `--test <n> <image>` on an image of 16 to 31
  voxels along its smallest axis: the test's image pair is made from the pyramid's second level, which a
  one-level pyramid does not have; FreeSurfer takes the level the pyramid dropped (below 16 voxels), whose
  registration then stops on its size (status 1). Evidence: verified (`reproduce` identical on the probe's
  three cases). larmorx: an error by default after the test's line, status 1; `reproduce` the dropped level.
  fMRIPrep and recon-all: none (a test mode). Found 2026-11-23 (queue 3.2-13).
- **FS-1077** (a, crash; relay 48 of track C): `--test` on an image that does not read: FreeSurfer prints
  the reader's error and ` Read MRI <image> successfully!`, then dies of a segmentation fault. Evidence:
  measured. larmorx: an error in both modes, status 1. fMRIPrep and recon-all: none. Found 2026-11-23.
- **FS-1078** (c, rule A; relay 48 of track C): `--test 5` and `--test 6` write their pattern (`x + y + z +
  1` over the first third of each axis) byte by byte: in an image of shorts or floats (the pyramid keeps the
  input's type) the first bytes of each row change instead of the pattern's voxels. Evidence: verified
  (`reproduce` identical on the probe's four short and float cases). larmorx: the pattern's values as voxel
  values by default; `reproduce` the bytes. fMRIPrep and recon-all: none. Found 2026-11-23.
- **FS-1079** (a, crash; rule A; relay 49 of track C): `--debug` with a half-way image (`--halfmov`,
  `--halfdst`) after a registration with a cost other than ROB and ROBENT: after writing the image the
  program would print its means over the registration's weights, and that registration has none: it dies
  of a segmentation fault. Evidence: measured (the half-way family's 24 cases with `--debug --halfmov`, two
  runs each, never served from a cache: the 6 whose half-way geometry FS-1075 left intact died so in both
  runs, the image written; the others ended earlier on FS-1075). larmorx: the means' line not printed by
  default, the program goes on; `reproduce` ends there with status 139. fMRIPrep and recon-all: none.
  Found 2026-11-24 (queue 3.2-13).
- **FS-1080 to FS-1098** (relay 50 of track C, `mri_robust_template`, queue 3.2-14; each measured on
  the official program with the probe `validation/probes/fs-robust-template/`, seeds 1, 7, 13 x 300 and
  the prelude's cases of each path): the command line's crashes (FS-1080: an error by default,
  `reproduce` the crash's status); the registrations' threads (FS-1081: the one-thread order); the
  random target's seed (FS-1082: an undefined conversion, the largest value by default; FS-1083: the
  clock, 0 by default); the masks (FS-1084: names read past their list, an error in both modes; FS-1085,
  FS-1086: a 4-D input's mask that does not read or several masks, crashes, errors by default); the
  initial transforms (FS-1087: one that does not read, FreeSurfer's own message by default; FS-1088: a
  morph, an error; FS-1089: too few for a 4-D input, an error by default); the 4-D `--mapmov` image's
  default header (FS-1090, the template's by default); `--conform`'s unfinished template (FS-1091,
  kept); `--inittp` past the inputs (FS-1092, an error) and `--inittp 0` with nothing to map by
  (FS-1093, an error by default); `--weights --leastsquares`' heap writes (FS-1094, no weights kept);
  `--average 3`'s matrix past memory (FS-1095, an error above 2,048 voxels); a failed write with status
  0 (FS-1096, status 1 by default); a 4-D input's random target always frame 1 (FS-1097, kept); the
  debug folder two bytes short (FS-1098, the folder by default). fMRIPrep and recon-all: none of them
  on their calls (`--inittp 1 --fixtp --noit`, one thread). Found 2026-11-24.
- **FS-1099, FS-1100, FS-1311, FS-1312** (relay 51 of track C, `mri_robust_template`'s affine mean
  space, `--affine` without `--fixtp`, queue 3.2-15; measured with fs-robust's probe, family `logm`,
  seeds 1, 7, 13: 9,600 calls of the matrix logarithm, exponential and geometric mean, and the
  template probe's affine cases against the official sources rebuilt with the exponential's numbers
  defined): every official affine mean space is memory contents (FS-1311: the exponential reads
  uninitialized memory; the method's numbers in both modes); the logarithm refuses about one ordinary
  near-identity transform in twenty for a rounding-level imaginary part (FS-1312, a looser bound by
  default); a term missing from the equations between eigenvalue groups (FS-1100, correct by default);
  a nonpositive real eigenvalue's message followed by a non-principal logarithm (FS-1099, status 1 by
  default). fMRIPrep and recon-all: none (they pass `--fixtp`). Found 2026-11-24.
- **FS-1313 to FS-1327** (relay 52 of track C, `mri_coreg`, queue 3.2-17; measured with the
  fs-coreg probe's prelude and seeded pairs against the official program, and fMRIPrep's and
  bbregister's calls on four recorded heads): the command line's memory faults (more than 10
  separations FS-1313, `--threads` without a number FS-1314, `--dof` above 12 FS-1322), the
  stand-alone options' (`--par2mat`'s and `--rms`'s unread numbers FS-1316, `--rms`'s crashes
  FS-1317, `--lrrev` without a left-right axis FS-1318), the crashes of a missing environment
  (FS-1315), unopened outputs (FS-1324), a singular final matrix (FS-1325), NaN coordinates
  (FS-1321), a separation of 0 or less (FS-1323: `--sep 0`'s SIGFPE reproduced), the brute force
  that never ends (FS-1319), the saturation percentile one past its values (FS-1320: the last
  value by default) and `--landmarks`' unread numbers (FS-1326) and singular systems (FS-1327).
  fMRIPrep and bbregister: none of them on their calls. Found 2026-11-25.
- **FS-1328 to FS-1334** (relay 53 of track C, `AntsN4BiasFieldCorrectionFs` and
  `AntsDenoiseImageFs`, queue 3.2-18 and 3.2-30; measured with the fs-ants probe's random cases
  and golden cases against the official programs, the six recorded heads and the recorded steps):
  unreadable inputs (FS-1328, FS-1333: crashes), the rescale's mask that changes only the mean
  (FS-1329, rule A), ITK's uncaught exceptions (FS-1330: aborts), a negative iteration count
  (FS-1331: about 4.3 billion iterations), the thread-count-dependent output of
  `--threads-nondetermistic` (FS-1332) and the denoiser's status 0 after a failed write (FS-1334,
  rule A). recon-all: none of them on its calls. ITK's N4 defects ANTS-38 and ANTS-39 reach
  FreeSurfer's N4 too (larmorx-image's port, the same handling); ANTS-40 reaches every recon-all
  call (the zero voxels of the conformed head inside N4's log image) and is kept there in both
  modes: FS-1335, rule C until measured on recon-all's stream (the orchestrator, 2026-11-30;
  `docs/findings/freesurfer-ants-n4.md` §8). Found 2026-11-30.
- **FS-1336** (relay 54 of track C, the user's rule of 2026-11-30 on threads): `mri_robust_register`'s
  Powell costs are OpenMP reductions whose partial sums meet in the order the threads finish; above one
  thread its printed costs, and at times its transform, change from run to run (the fs-robust-threads
  probe on a recorded head). fMRIPrep's and recon-all's calls of `mri_robust_register`,
  `mri_robust_template` and `mri_coreg` give the same files at 1, 4 and 8 threads (FreeSurfer's
  standard output with three template inputs aside: FS-1081, its lines interleave). Found 2026-12-06.
- **FS-1343 to FS-1345** (relay 62 of track A, `mri_nu_correct.mni`, queue 3.2-23; its 85 probe cases
  against the official script and recon-all's 18 recorded steps): the script stops without `bc` (FS-1343,
  corrected: larmorx computes the ratio as GNU bc prints it), `--version` matched inside any argument
  (FS-1344, corrected), and the help's wrong default, MNI N3's ignored options with `--ants-n4`, `--version`'s
  status and `--log /dev/null` (FS-1345, kept, register only). Found 2026-12-10.
- **FS-1371 to FS-1376** (relay 57 of track C, `mri_em_register`, wave 3.3's first atlas program, queue
  3.3-11 to 3.3-13; the 18 recorded steps replayed and standard output compared with recon-all's logs):
  the discarded EM alignment run with a clamp of 0 (FS-1371), the stable samples' read before the label
  counts and their address comparison (FS-1372, FS-1373), a long output name (FS-1374), an option without
  its values (FS-1375), and `-skull`, which only widens the unknown samples' neighbourhood (FS-1376: the
  skull atlas's code never runs). recon-all: FS-1371, FS-1373 and FS-1376 on its calls, all kept (rule C).
  Found 2026-12-10.
- **FS-1377 to FS-1393** (relay 58 of track C, `mri_em_register`'s options against the official program on a
  synthetic atlas and head, `validation/probes/fs-emreg/`): the modes' histogram (FS-1377, FS-1378), `-lh`/`-rh`
  (FS-1379, FS-1385), messages and memory of `-t2mask`, `-t` and `-l` (FS-1380 to FS-1382), the crashes of
  `-contrast`, `-samples` and `-norm` of an `int` volume (FS-1383, FS-1387, FS-1389), `-renorm`'s lines (FS-1384,
  FS-1386), `-norm`'s bias field of an odd extent (FS-1388), `-example` (FS-1390, FS-1391), `-insert` (FS-1392,
  FS-1393), the endless search of a criterion that is not a number (FS-1394). FS-1374 measured: the official build aborts on a 100-character name. None reaches recon-all's calls.
  Found 2026-12-10.
- **FS-1441 to FS-1450** (relay 59 of track C, the last options of `mri_em_register` against the official program,
  `validation/probes/fs-emreg/`): `-exvivo`'s atlas update through a stale inverse and its crash (FS-1441, FS-1442),
  its fixed output file and criterion (FS-1443, kept), `-w`'s snapshots sharing the search's matrix (FS-1444), the
  FLASH and parameter mappings' crashes, memory and false success (FS-1445 to FS-1449), and the multispectral samples'
  covariance without its lower triangle (FS-1450, found by the probe's first two-input cases). None reaches recon-all's
  calls. Found 2026-12-10.
- **FS-1401 and FS-1402** (relay 64 of track A, `mri_ca_register`'s replica, its first pieces checked call by call
  against FreeSurfer's own functions on the 12 recorded classic runs, `validation/probes/fs-careg/`): the Jacobian
  term's intended limit never applies in the OpenMP build (FS-1401, kept; rule D, to be measured once the
  registration runs), and the smoothness energy's last bits depend on the thread count (FS-1402, the one-thread value
  for any count). Both reach every recon-all classic run. Found 2026-12-10.
- **FS-1403 and FS-1404** (relay 65 of track A, `mri_ca_register`'s label term, checked call by call on the 12
  recorded classic runs): a removed outlier's neighbours read past the morph grid's first or last row (FS-1403, read
  as absent with a notice), and the label term's consistency check that tests the morph's own status instead of the
  hand-placed nodes' (FS-1404, no effect without `-twm`). Found 2026-12-10.

### FS-809 to FS-812 zlib 1.2.11 (Ubuntu 22.04's build): deflatePrime with bytes waiting, the stored window's hash count, the dictionary past the window — (a, memory and out of bounds; rules A and B)
- **What:** `deflatePrime` called while compressed bytes wait behind some already handed out writes its bits at the
  wrong place and the next `deflate` hands out bytes never written (FS-809); its room check lets repeated calls write
  past the pending buffer (FS-810); after storing (level 0) slid its window, a switch to compressing can read far
  before the window and crash (FS-811); after `deflateResetKeep` and a switch to level 0, `deflateGetDictionary`
  copies from past the window (FS-812).
- **Evidence:** verified (`validation/probes/zlib-deflate`: 100,000 generated streams through Ubuntu 22.04's
  `libz.so.1` with its allocations zeroed and filled with 0xa5, and through the port: 1,095 where zlib's output
  depends on memory it never set, all FS-809, equal to the port's `reproduce` with zeroed memory; 171 the port found
  zlib would write or read past a buffer or crash, not run there (the probe's first runs ended with signal 11)).
  `docs/findings/zlib-deflate.md`.
- **fMRIPrep:** none. **FreeSurfer:** none known (outside the calls its gzip, GIFTI and TIFF writers make).
- **larmorx:** FS-809 corrected by default (rule A); FS-810 refused (rule B); FS-811 and FS-812 defined in both modes
  (a crash and memory contents are never reproduced). Found 2026-11-15.
- **D13 / gap:** none.

### FS-813 IJG libjpeg 6b: a component named twice in one scan — (a, memory: never written; rule B)
- **What:** IJG 6b does not check that a scan's component selectors differ (T.81 B.2.3 requires it; libjpeg 9 checks).
  A file whose frame gives two components one identifier, or whose scan lists one identifier twice, decodes without a
  message: with one scan, the component the scan leaves out is never written and its rows are whatever the decoder's
  sample buffer held; with several scans, the second copy's coefficients replace the first's.
- **Evidence:** verified (`validation/probes/fs-jpeg`, `file` on both shapes: IJG 6b's release and FreeSurfer 8.2.0's
  `libjpeg.a` give the same output, a fresh child's buffer zeros; the port's `reproduce` the same bytes).
  `docs/findings/jpeg-6b.md`.
- **fMRIPrep:** none. **FreeSurfer:** none on a default path (its TIFF/JPEG image readers only).
- **larmorx:** refused by default with libjpeg 9's message, exit status 1 (rule B); `reproduce` decodes as IJG 6b, the
  never-written rows zeros. Found 2026-11-15.
- **D13 / gap:** none.

### FS-814..FS-834 libtiff 3.6.1: the reader's and writer's defects (FS-829 not used)
- **What:** libtiff 3.6.1 as FreeSurfer 8.2.0 builds it (`docs/findings/libtiff-3.6.1.md`):
  - **FS-814** (a (hang)): counting the directories of a file whose chain of directories loops back never returns. larmorx: counts up to the first directory seen again (rule A), noted; a hang is never reproduced.
  - **FS-815** (a (crash)): a size in bytes that does not fit 32 bits is allocated cut to 32 bits and then written past. larmorx: refused as an allocation failure with libtiff's `No space ...` (rule B), noted in both modes.
  - **FS-816** (a (crash, endless recursion)): a second Compression field naming another codec with private tags keeps the first codec's tag methods after freeing it: the next `TIFFSetField`/`TIFFGetField` runs them on freed or mismatched state. larmorx: the current codec's methods, noted in both modes.
  - **FS-817** (a (out of bounds: past the strip's data)): a PackBits run or literal at the end of a strip's data takes bytes an earlier strip left in the raw buffer; the old-style LZW test reads two bytes of a one-byte strip. larmorx: stops at the end of the data as libtiff 4 does (rule A), noted; `reproduce` the bytes the buffer holds.
  - **FS-818** (a (memory: never written; crash)): damaged LZW data uses table entries never written (codes 256 and 257 after a Clear); the old-style decoder follows null links and writes before its row; an entry linked to itself is followed for ever. larmorx: zeros, decoding stopped, nothing written there; noted in both modes.
  - **FS-819** (a (memory: never written)): a decoder reads raw-buffer bytes no read has written (memory contents), as after a failed `TIFFReadDirectory`. larmorx: read as 0, noted in both modes.
  - **FS-820** (a (out of bounds; crash)): an entry whose type matches no entry of its field, that field the last of its table: the check reads past the table and stops checking the directory; later entries are read unchecked and an unknown one crashes. larmorx: every entry checked (rule A), noted; `reproduce` the unchecked reading, the crash refused.
  - **FS-821** (a (crash; out of bounds)): a directory of no strips without StripByteCounts divides by zero or trims index 65535 of empty arrays. larmorx: nothing estimated, noted in both modes.
  - **FS-822** (c (wrong values); a past five samples): per-sample fields given as LONG values for several samples are read as 16-bit halves (`Cannot handle different per-sample values`); past five samples the reader writes past its buffer. larmorx: read as LONG values (rule A), noted; `reproduce` the halves.
  - **FS-823** (a (memory: argument never given)): `cannot read TIFF_ANY type %d for field "%s"` is printed with one argument for two. larmorx: printed with the type and the name, noted in both modes.
  - **FS-824** (a (memory: never written)): ExtraSamples of more than four BYTE values are read as half as many 16-bit values, the rest memory never written. larmorx: the bytes are the values (rule A), noted; `reproduce` the pairs, the rest zeros.
  - **FS-825** (a (nondeterministic; crash)): the string is passed where the count goes: the count is an address, the copy reads a pointer never given. larmorx: set as one value, noted in both modes.
  - **FS-826** (a (crash)): reading a strip or tile of a directory whose arrays a failed `TIFFReadDirectory` never read reads a null pointer. larmorx: refused, noted in both modes.
  - **FS-827** (a (undefined conversion)): a rational written from NaN, an infinity or a value above 4294967295 is converted out of range. larmorx: clamped to 0 or 4294967295, noted; `reproduce` x86-64's result.
  - **FS-828** (a (memory: never written)): a directory counting more entries than it fills writes the rest as memory never written. larmorx: zeros, noted in both modes.
  - **FS-830** (a (out of bounds write)): after a failed `TIFFReadDirectory` the previous directory's scanline and tile sizes stay: a read writes that many bytes into a buffer sized for the new directory. larmorx: only the caller's buffer is written, noted in both modes.
  - **FS-831** (a (crash)): when a strip's start fails in the codec's setup, the next row is decoded without a start: the decoder's input was never set. larmorx: nothing decoded, noted in both modes.
  - **FS-832** (a (out of bounds)): the predictor works by whole pixels while bytes are left, past a row whose length is not a multiple of the pixel's. larmorx: past the caller's buffer nothing is touched (within it as libtiff), noted.
  - **FS-833** (a (out of bounds)): a negative strip or tile size (a stripped image's `TIFFTileSize` overflowing; kept after a failed directory read) copies or inflates about 2^64 bytes. larmorx: nothing written, noted in both modes.
  - **FS-834** (a (nondeterministic)): several values, a floating-point or a string type are passed as an address or a floating-point argument where one integer goes: SamplesPerPixel becomes an address's bits or a register never set. larmorx: ignored with libtiff's incorrect-count warning (rule B), noted in both modes.
- **Evidence:** verified (`validation/probes/fs-tiff`: generated, odd and damaged files read by libtiff 3.6.1's release
  and FreeSurfer's `libtiff.a` in forked children, the port in both modes; a scanline writer's files byte for byte). Many of these are reached only after a `TIFFSetDirectory` that fails, by a caller that
  reads on without testing its result.
- **fMRIPrep:** none. **FreeSurfer:** none on a default path (its TIFF image readers and writer only).
- **larmorx:** corrected by default; `reproduce` gives libtiff's result where it is deterministic; memory contents,
  crashes and hangs are never reproduced (noted). Found 2026-11-15/16.
- **D13 / gap:** none.

### FS-829, FS-835..FS-840, FS-881..FS-885 libtiff 3.6.1: the CCITT, NeXT, ThunderScan, PixarLog and SGILog decoders
- **What:** libtiff 3.6.1's remaining decoders as FreeSurfer 8.2.0 builds them (`docs/findings/libtiff-3.6.1.md`):
  - **FS-829** (c): PixarLog's row buffer is sized by the rows per strip in 32 bits and its allocation never checked; where it fails (about 8 GiB for the default rows per strip) every row fails with `zlib error: (null)`. larmorx: the buffer a row needs (rule A), noted.
  - **FS-835** (a (out of bounds write)): the NeXT, ThunderScan, CCITT, PixarLog and SGILog decoders write past the buffer they are given when the data asks for more pixels than a row holds. larmorx: only the buffer is written, noted in both modes.
  - **FS-836** (a; c for tiles): NeXT's unchecked reads, spans and runs, and its tiles counted in image pixels. larmorx: libtiff 4.0.10's decoder (rule A), noted.
  - **FS-837** (a (out of bounds write)): ThunderScan's runs and deltas written past the row's pixel count. larmorx: nothing written past the row (rule A), noted.
  - **FS-838** (a (out of bounds; memory; hang)): the CCITT decoders' run block read and written outside or read where never written by damaged data; a row size of 0 never returns. larmorx: as libtiff 4, the block cleared, the row stopped (`Buffer overflow`), noted in both modes.
  - **FS-839** (c): CCITT RLE/W aligns rows by the bits its decoder holds: valid images decode wrong. larmorx: each row at the next 16-bit boundary (rule A), noted.
  - **FS-840** (a (out of bounds; memory)): PixarLog inflates past its buffer, looks up unmasked first codes, and for 11- and 12-bit samples reads codes never inflated and writes past the buffer. larmorx: libtiff 4.0.10's decoder (rule A), noted in both modes.
  - **FS-881** (c): PixarLog's 12-bit decoder gives each pixel the next one's value for one, two or more than four samples a pixel. larmorx: each pixel its own value (rule A), noted.
  - **FS-882** (c): SGILog's translation buffer in an int: every LogL or LogLuv image without RowsPerStrip fails with `No space`. larmorx: a strip's or a tile's pixels, as libtiff 4.0.10 (rule A), noted.
  - **FS-883** (a (out of bounds; hang)): SGILog's loops not stopped at the row's end or the data's; rows of 0 bytes never end. larmorx: stopped as libtiff 4.0.10 (rule A), noted.
  - **FS-884** (a (out of bounds write)): SGILog pixels written past a translation buffer smaller than a row. larmorx: not written, noted in both modes.
  - **FS-885** (a (crash)): a FaxSubAddress before the Compression field: the codec's tag method takes the count of the unknown tag it was first read as for the string's address. larmorx: set from the string, noted in both modes.
- **Evidence:** verified (`validation/probes/fs-tiff`: generated CCITT, NeXT, ThunderScan, PixarLog and SGILog files,
  valid and damaged, read by libtiff 3.6.1's release and FreeSurfer's `libtiff.a`, the port in both modes; unit tests
  that decode clean CCITT, PixarLog and SGILog strips to their images).
- **fMRIPrep:** none. **FreeSurfer:** none on a default path (its TIFF image readers only).
- **larmorx:** corrected by default; `reproduce` gives libtiff's result where it is deterministic; memory contents,
  crashes and hangs are never reproduced (noted). Found 2026-11-16.
- **D13 / gap:** none.

## fMRIPrep and its libraries

fMRIPrep 25.2.6 (the oracle runs) or its source at `21a490fb`, niworkflows 1.15.2, sdcflows
2.15.1, nipype 1.12.0, nitransforms 25.1.0. The field maps' part B (2026-11-09) ported niworkflows
1.15.4's, nipype 1.12.0's, pybids 0.22.0's and fMRIPrep 25.2.7's field-map steps and SciPy 1.18.1's
ndimage filters, morphology and measurements: PIPE-18 to PIPE-40 and SCI-06 to SCI-32
([sdcflows-estimation.md](sdcflows-estimation.md), [scipy-ndimage-filters.md](scipy-ndimage-filters.md)). Details in [fmriprep-oracle.md](fmriprep-oracle.md),
[fmriprep-resampling.md](fmriprep-resampling.md), [scipy-ndimage.md](scipy-ndimage.md) and
`docs/analysis/01-04`. The confounds' part (2026-11-11 to 13) ported fMRIPrep 25.2.7's confound estimation (25.2.6's for
the step), nipype 1.12.0's confounds module and command line, niworkflows 1.15.4's confound
interfaces and the pandas, nitime, nipy, numpy and SciPy code under them: PIPE-41 to PIPE-83,
PD-01 to PD-03, NP-09, NP-10 and SCI-41 ([confounds-workflow.md](confounds-workflow.md) and the files
it links).

### PIPE-01 nipype drops `shrink_factor` — (c)
- **What:** niworkflows passes `shrink_factor=2` to `pe.Node(...)` instead of the N4
  interface; nipype's `Node` silently drops unknown keyword arguments, so the BOLD reference's
  N4 runs with ANTs' default shrink factor 4.
- **Evidence:** read: `niworkflows/func/util.py:378-383` (1.15.2), nipype
  `pipeline/engine/nodes.py:105,181`; verified (`command.txt` of the oracle run: no
  `--shrink-factor`).
- **fMRIPrep:** every run's BOLD reference.
- **larmorx:** not a tool defect: the tools do what they are asked, and the stage comparison
  passes fMRIPrep's command as it ran.
- **D13 / gap:** decided 2026-10-23 (decision log): decided when larmorprepx is built, by the usual rule (the intended behaviour by default, fMRIPrep's on request). Was: **decide** for larmorprepx: the intended 2 or the factor 4 fMRIPrep uses.

### PIPE-02 The one-shot resampler races with OpenBLAS — (b)
- **What:** `ResampleSeries` resamples volumes concurrently (asyncio tasks in a thread pool);
  each maps its coordinates with nibabel's `apply_affine`, an OpenBLAS product. With OpenBLAS's
  pthreads build running threads of its own, results go wrong: 22,635 voxels wrong in 12 of 240
  volumes (by up to 846, data up to 1,320), other volumes on a second run.
- **Evidence:** read: `fmriprep/interfaces/resampling.py:292-297,396-425`,
  `fmriprep/utils/asynctools.py:5-8`; verified (run 01's MNI resampling re-run in fMRIPrep's
  image with `OMP_NUM_THREADS=8`).
- **fMRIPrep:** prevented only by the image's `ENV OMP_NUM_THREADS=1`
  (`fmriprep/Dockerfile:90-91`): fMRIPrep outside its image (pip, pixi), or in Apptainer without
  `--cleanenv` where `OMP_NUM_THREADS` is set, corrupts volumes and reports nothing.
- **larmorx:** the products are its own, in Rust; the result does not depend on any thread count.
- **D13 / gap:** never reproduced. No gap.

### PIPE-03 The Jacobian is taken along the wrong axis — (c)
- **What:** `np.gradient(vsm, axis=pe_info[0])` uses the phase-encoding axis index of the
  *source* grid on the *target* array. It is the right derivative only when the target's axes
  match the source's (the native boldref); in T1w or standard space it differentiates along
  whatever target axis has that index.
- **Evidence:** read: `fmriprep/interfaces/resampling.py:316`; verified on a real PEPOLAR run
  (2026-10-12, below): the stage comparison of fMRIPrep 25.2.6's ds005040 run reproduces its
  four field-map `ResampleSeries` outputs bit for bit with `upstream_defects="reproduce"`
  ([fmriprep-stages-ds005040](../validation/fmriprep-stages-ds005040.md)). First measured on
  real geometry with a synthetic field map (ds000005 has no field maps; the ds001600 run
  skipped its BOLD runs).
- **fMRIPrep:** the Jacobian is on by default for PEPOLAR field maps only
  (`fmriprep/workflows/base.py:853-858` in 25.2.6; `_jacobian_for` at `21a490fb`), and with
  `--force fmap-jacobian` for every kind; outputs in standard spaces (the derivative steps
  over one target voxel, which in BOLD voxels is the wrong length and, when the grids are
  rotated, the wrong direction: 0.57 BOLD voxels in MNI res-2 for ds005040's 3 mm BOLD, so 57 %
  of the correction; 1.65 for ds005454's 1.4 mm BOLD, an amplified one), and in `space-T1w`
  when the BOLD is acquired obliquely (fMRIPrep's `space-T1w` grid is the T1w's orientation at
  the BOLD's voxel size, so only the angle between the grids matters there: 3° for ds005040,
  25° for ds005454).
- **larmorx:** corrected by default (2026-10-11): the Jacobian is `1 + ∇_t vsm · ∂t/∂s_pe`,
  the derivative along the phase-encoding direction mapped into the target grid (the Jacobian
  determinant of the corrected mapping relative to the uncorrected one, by the matrix
  determinant lemma; `∂t/∂s_pe` is column `pe` of the inverse Jacobian of the target-to-source
  voxel map, exact for chains of affines, by central differences through a displacement field).
  On the source's own grid it is fMRIPrep's float32 value bit for bit. A warning says when the
  two differ; `upstream_defects="reproduce"` gives fMRIPrep's
  (`larmorx_transform::resample_series`, `lx.transforms.resample_series`). The effect is in
  [validation/resample-series.md](../validation/resample-series.md) ("D13 fix pass").
- **Measured on real geometry** (2026-10-11,
  [validation/resample-series-jacobian.md](../validation/resample-series-jacobian.md)): the
  grids and transforms of fMRIPrep's ds000005 run with a synthetic 3 T-like field map (shifts up
  to 3.6 voxels, exact factor 0.57 to 1.43). On the native grid the two factors are
  bit-identical. In T1w space fMRIPrep's factor spans only 0.82 to 1.18; it is off the exact
  factor by more than 0.01 (1 % of the signal) in 40 % of brain voxels, by more than 0.05 in
  21 %, with a 99th-percentile error of 0.23. In MNI res-2: 33 % and 14 %, 99th percentile
  0.16. larmorx's factor is within 0.002 (T1w) and 0.008 (MNI) of the exact one at the 99th
  percentile. (fMRIPrep's own `space-T1w` BOLD is not on the 1 mm T1w grid used there but at
  the BOLD's voxel size; on that grid ds000005's 31° angle between the BOLD's `j` axis and the
  T1w's still separates the factors by more than 0.01 in 36 % of brain voxels.)
- **Measured on fMRIPrep's own field maps** (2026-10-12,
  [validation/resample-series-jacobian.md](../validation/resample-series-jacobian.md), "On
  fMRIPrep's own field maps", and the stage records). ds005040 sub-002 (PEPOLAR with `topup`,
  3×3×3.3 mm BOLD, Jacobian on as fMRIPrep runs it): on the boldref grid (`desc-preproc_bold`
  and the unwarped boldref) larmorx's default is fMRIPrep's output bit for bit; in `space-T1w`
  (3 mm) it changes 78.8 % of brain voxels by more than 0.1 % and 2.8 % by more than 1 %
  (99th percentile 1.4 %, largest 6.8 %); in MNI res-2, 95.6 % by more than 0.1 %, 59.5 % by
  more than 1 %, 5.6 % by more than 5 % (99th percentile 11 %, largest 56 %), the changes above
  10 % almost all (94 %) below z = −10 mm, mostly lateral: the inferior temporal lobes,
  where the field is steepest. Against the factor on the BOLD's own grid carried to each output
  grid (a reference with no choice of axis), fMRIPrep's MNI factor is off by 0.012 (median),
  0.10 (99th percentile), larmorx's by 0.005 and 0.063 (the reference's own error, from 3 mm
  central differences, is part of both). ds005454 sub-16 (`phasediff`, oblique 1.4 mm BOLD:
  fMRIPrep runs it without the Jacobian, so larmorx's default leaves its outputs unchanged;
  with the Jacobian forced on): fMRIPrep's factor is off the reference by 0.031 / 0.39 (median
  / 99th percentile) in `space-T1w` and 0.021 / 0.26 in MNI, larmorx's by 0.0006 / 0.007 and
  0.0011 / 0.016; larmorx's default would change 79 % (`space-T1w`) and 71 % (MNI) of brain
  voxels by more than 1 %. ds005752's field map is not used by fMRIPrep (no `IntendedFor`), so
  it does not reach `ResampleSeries`.
- **D13 / gap:** done.

### PIPE-04 `.h5` composites read in name order — (c), latent
- **What:** nitransforms iterates `list(h5group.values())[1:]`, which is h5py's name order: for
  a composite of 11 or more transforms, `"10"` sorts before `"2"` and the chain is misordered.
- **Evidence:** read: `nitransforms/io/itk.py:391`; not verified with such a file.
- **fMRIPrep:** latent (its composites have 2 or 3 transforms).
- **larmorx:** numeric order by default (2026-10-11), with a warning when the two orders
  differ; `upstream_defects="reproduce"` gives the name order (`lx.transforms.load_itk_composite`,
  `load_transforms`, `resample_series`). `lx.transforms.read` sorts numerically.
- **D13 / gap:** done.

### PIPE-05 No displacement beyond a field's last nodes — (c?)
- **What:** `DenseFieldTransform.map` interpolates the field with `cval` NaN and replaces NaN
  results by the input point, so points beyond the outermost nodes are not displaced at all: a
  discontinuity at the field's edge. ITK's `DisplacementFieldTransform` does the same beyond
  half a voxel.
- **Evidence:** read: `nitransforms/nonlinear.py:185-209`; verified: 31,411 of 1,082,035 MNI
  res-2 points (2.9 %) with a res-1 warp.
- **fMRIPrep:** every MNI resampling, at the edge of the warp's field of view.
- **larmorx:** reproduces.
- **D13 / gap:** decided 2026-10-23 (decision log): decided when larmorprepx is built, by the usual rule (the intended behaviour by default, fMRIPrep's on request). Was: **decide.**

### PIPE-06 Float32 roundings at every step — (d)
- **What:** nitransforms parses ITK text parameters as float32 (`io/itk.py:200-203`; ANTs reads
  them in double, about 1e-7 relative apart) and converts coordinates to float32 before every
  affine (`base.py:351-375`); fMRIPrep rounds the target grid's coordinates to float32
  (`resampling.py:572`); the voxel-shift map is float32 (NumPy 2's NEP 50).
- **Evidence:** read; validated (resample-series, bit-identical).
- **fMRIPrep:** every run.
- **larmorx:** reproduces.
- **D13 / gap:** not D13; double precision is a D11 option.

### PIPE-07 A one-transform head-motion file — (c?)
- **What:** `nt.linear.load` turns a one-transform list into an `Affine`, which `resample_image`
  applies in world space as part of the chain (float32-rounded input), not as a voxel-to-voxel
  head-motion matrix.
- **Evidence:** read: `nitransforms/linear.py:451-452`.
- **fMRIPrep:** one-volume series.
- **larmorx:** reproduces.
- **D13 / gap:** decided 2026-10-23 (decision log): decided when larmorprepx is built, by the usual rule (the intended behaviour by default, fMRIPrep's on request). Was: **decide.**

### PIPE-08 Motion parameters about another centre — (c?)
- **What:** fMRIPrep recomputes the motion parameters from the ITK transforms about
  `zooms × scipy.ndimage.center_of_mass(boldref)`, in file order and without subtracting the
  minimum; mcflirt's own parameters use the centre of mass with the minimum subtracted, in its
  radiological order. The translations (and FD) are therefore about a different point.
- **Evidence:** read: `fmriprep/interfaces/confounds.py:102-229`; the mcflirt rule in
  `specs/mcflirt.md` §2, §10.3.
- **fMRIPrep:** every run's motion confounds.
- **larmorx:** the confounds are ported (`lx.confounds.fsl_motion_params`, the confounds' part,
  2026-11-12): fMRIPrep's centre (25.2.6's and 25.2.7's forms) in both modes, bit for bit
  ([confounds-motion.md](confounds-motion.md)); which centre larmorprepx uses by default is
  decided when larmorprepx is built.
- **D13 / gap:** decided 2026-10-23 (decision log): decided when larmorprepx is built, by the usual rule (the intended behaviour by default, fMRIPrep's on request). Was: **decide** for larmorprepx.

### PIPE-09 Misleading log lines and wasted space — (f)
- **What:** the DataSink logs "Changing ... dtype from float64 to float64" for a mask it writes
  as `uint8`, and "int16 to int16" for a boldref written as float32; `fsl2itk` warns
  "Multithreading is deprecated" because fMRIPrep still passes `num_threads`; masks in T1w and
  MNI space pass through the working directory as float64 (8 bytes per voxel).
- **Evidence:** verified (`fmriprep.log`, nibabel on the outputs).
- **fMRIPrep:** every run.
- **larmorx:** –.
- **D13 / gap:** not D13.

### PIPE-10 Options that do nothing — (e)
- **What:** `--force-bbr`, `--force-no-bbr` and `--force-syn` only print a deprecation notice
  (`fmriprep/cli/parser.py:50-70`); `--fmap-bspline` and `--fmap-no-demean` are stored and never
  read (`fmriprep/config.py:585-588`); `maxtasksperchild: 1` is read only by nipype's
  LegacyMultiProc, not by the MultiProc plugin fMRIPrep uses (`config.py:324-327`, nipype
  `multiproc.py:159-167`).
- **Evidence:** read (`docs/analysis/01`, `04`).
- **fMRIPrep:** users of those options.
- **larmorx:** –; larmorprepx must not copy them.
- **D13 / gap:** no tool code. No gap.

### PIPE-11 sMRIPrep: a registration fallback crashes downstream — (a)
- **What:** only `t1w-mni_registration_{precise,testing}_000.json` write a composite transform;
  if attempt 000 fails and 001 or 002 succeeds, `composite_transform` is undefined but sMRIPrep
  reads it (`smriprep/workflows/fit/registration.py:241-244`).
- **Evidence:** read (`docs/analysis/02`).
- **fMRIPrep:** after a failed first registration attempt.
- **larmorx:** –; larmorprepx must not copy it.
- **D13 / gap:** no tool code. No gap.

### PIPE-12 sMRIPrep: a default that is not an allowed choice — (e)
- **What:** the default `'first'` for `--subject-anatomical-reference` is not one of the allowed
  choices (`first-lex`, `unbiased`, `sessionwise`).
- **Evidence:** read: `smriprep/cli/run.py:140`.
- **fMRIPrep:** none (fMRIPrep's own CLI).
- **larmorx:** –.
- **D13 / gap:** no tool code. No gap.

### PIPE-13 sMRIPrep: the report text prints a module — (f)
- **What:** the boilerplate f-string uses `{image}`, which renders nipype's `image` module
  instead of the image type.
- **Evidence:** read: `smriprep/workflows/anatomical.py:1446`.
- **fMRIPrep:** the methods text of every report.
- **larmorx:** –.
- **D13 / gap:** not D13.

### PIPE-14 sdcflows ignores head motion when applying a field — (c)
- **What:** `B0FieldTransform.apply` accepts head-motion transforms and ignores them, with a
  warning that says so (sdcflows 2.15.1 and 2.17.1: "Head-motion compensating (realignment)
  transforms are ignored when applying the unwarp with SDCFlows. This feature will be enabled as
  soon as unit tests are implemented for its quality assurance.").
- **Evidence:** read: `sdcflows/transform.py:509-524` (`docs/analysis/03`); validated (the
  port's `check_apply.py`: the warning and the unwarped series sdcflows').
- **fMRIPrep:** none (fMRIPrep applies the field in `ResampleSeries`).
- **larmorx:** `lx.sdcflows.B0FieldTransform.apply` and `apply_coeffs_field` (field maps part A,
  2026-11-08) ignore them with sdcflows' warning: a feature sdcflows has not enabled yet and says
  so, kept (rule C); fMRIPrep's head motion is `lx.transforms.resample_series`' job.
- **D13 / gap:** rule C (kept and documented). No gap.

### PIPE-15 nipype's `MCFLIRT` interface — (e)
- **What:** `use_contour` emits `-edge`, which mcflirt rejects; with FSL 6 or later the
  interface expects the `-stats` images as `<out>_variance.nii.gz`, which mcflirt does not write
  (FSL-08).
- **Evidence:** verified.
- **fMRIPrep:** none (it uses neither).
- **larmorx:** `larmorx mri hmc` rejects `-edge` and writes mcflirt's names, as mcflirt does.
- **D13 / gap:** nipype's defect; the names are FSL-08's gap.

### PIPE-16 nipype writes N4's corrected image in the input's data type — (c?)
- **What:** nipype's `N4BiasFieldCorrection` interface, with `copy_header=True`, copies the
  input's header onto the outputs after ANTs has written them, and for the corrected image
  keeps **the input's data type** (`_copy_header_map = {"output_image": ("input_image",
  False), ...}`, `keep_dtype=False`; `nipype.utils.imagemanip.copy_header`). When the input is
  an integer image, nibabel re-quantizes N4's float32 result to that type with a scale factor
  of its choosing. sdcflows' brain extraction of the field-map reference (`fmap_preproc_wf/
  <estimator>/brainextraction_wf/n4`) runs N4 with `copy_header=True` on its clipped
  reference, which is int16 (`clipper_pre`): fMRIPrep's corrected reference is N4's output
  rounded to int16 with `scl_slope` 0.0032 and `scl_inter` 105.19 (ds005040).
- **Evidence:** read: nipype 1.12.0 `interfaces/ants/segmentation.py:503-506`,
  `interfaces/mixins/fixheader.py:117-134`, `utils/imagemanip.py:6-20`; sdcflows 2.15.1
  `workflows/ancillary.py:86-91`; verified (fMRIPrep 25.2.6's ds005040 run: the node's output
  is int16 with a scale factor; ANTs' own output, re-run in fMRIPrep's image at the node's 8
  threads, is float32 and differs from it in all 98,545 nonzero voxels, by up to 1.6e-3
  (3e-3 relative at the dimmest voxels, median 1.8e-5); after nipype's own `copy_header` on
  that re-run, bit-identical to fMRIPrep's output).
- **fMRIPrep:** every field-map estimation whose reference is clipped to an integer image
  (sdcflows' `BrainExtraction` mask comes from it); the brain-extraction N4s of the T1w and
  the BOLD reference have float32 inputs, so their data are unchanged.
- **larmorx:** not a tool defect: `larmorx ants N4BiasFieldCorrection` writes float32, as ANTs
  does. The stage comparison runs nipype's own `copy_header` on every run before comparing
  (`larmorx_validation.stages.nodes._NipypePost`).
- **D13 / gap:** decided by the user on 2026-10-21 (decision log): larmorprepx keeps N4's
  float32 output by default; `reproduce` writes the input's type as fMRIPrep does. To implement
  with larmorprepx.

### PIPE-17 nitransforms skips the first group of an `.h5` file — (c)
- **What:** `ITKCompositeH5.from_h5obj` reads `list(h5group.values())[1:]`, assuming group `0` is
  the composite. A file of one transform (what `antsApplyTransforms -o Linear[x.h5]` writes)
  gives an empty list, and `TransformChain([])` fails with `IndexError`; a file of several
  transforms without a composite loses its first; an empty composite fails the same way. The
  misspelt-name check looks at group `1` only.
- **Evidence:** read: nitransforms 25.1.0 `io/itk.py:381-430`, `manip.py:94`; verified
  (validation `itk-hdf5`, `read/itk/linear`, 2026-10-16).
- **fMRIPrep:** none (its composites start with the composite).
- **larmorx:** `lx.transforms.load_itk_composite` reads the first group when it is not a
  composite and an empty composite as the identity, with a warning; `reproduce` behaves as
  nitransforms.
- **D13 / gap:** done. No gap.

### PIPE-18 `IntraModalMerge`'s grand-mean scaling cannot run — (c)
- **What:** niworkflows `IntraModalMerge`: `grand_mean_scaling` indexes the series with a mask of the wrong shape: numpy's `IndexError` for every series of two or more volumes.
- **Evidence:** validated (`check_merge.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (fMRIPrep leaves it off).
- **larmorx:** rule A: each volume scaled by the largest median over its own in the mask, with a warning; `reproduce` the `IndexError` (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-19 `IntraModalMerge` averages a 6- or 7-D image — (c)
- **What:** niworkflows `IntraModalMerge`: a 6- or 7-dimensional image passes the check for more than four dimensions and is averaged over its fourth axis.
- **Evidence:** validated (`check_merge.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule B: niworkflows' own error; `reproduce` numpy's mean (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-20 A missing readout time silently skips the field map — (c)
- **What:** fMRIPrep `DistortionParameters`: a missing readout time or phase-encoding direction becomes undefined outputs: the run is resampled without its field map, the report still names the correction.
- **Evidence:** validated (`check_bold_fmap.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** BOLD runs without readout metadata whose estimator has it.
- **larmorx:** the interface: rule C (its documented design) with a warning; larmorprepx's pipeline: rule B, fMRIPrep's own "Missing readout time information" error; `reproduce` the silent skip with a warning (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-21 The direct field evaluation returns a mirrored field — (c)
- **What:** fMRIPrep `ReconstructFieldmap`: the field on the target projected into the field map's space and made positive (a LAS target's voxels reversed), while the resampler reads it on the target's grid: up to 159 Hz on a synthetic LAS target.
- **Evidence:** validated (`check_bold_steps.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** direct field maps on LAS targets (the SyN runs' path).
- **larmorx:** rule A: the values on the target's grid; `reproduce` fMRIPrep's image (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-22 nitransforms writes ITK text with six digits — (c?)
- **What:** nitransforms (fMRIPrep's `itk_mat2txt`): the `desc-fmap_xfm` parameters written with `"%g"`, read back by every later `ReconstructFieldmap`.
- **Evidence:** measured on the 7 transforms; [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** every run with a field map (corners within 7.9e-05 mm).
- **larmorx:** rule C: kept (a correction measured to bring no gain) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-23 nipype's `is_outlier` with a zero spread — (c)
- **What:** nipype `is_outlier` (`NonsteadyStatesDetector`): a median absolute deviation of 0 makes the values at the median 0/0, NaN outliers: every leading volume non-steady.
- **Evidence:** validated (`check_syn_preprocessing.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none in the oracle runs (a constant or padded series).
- **larmorx:** rule A: a z-score of 0 at the median; `reproduce` nipype's (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-24 `ValidateImage`'s report fails on unit codes 4 to 7 — (c)
- **What:** niworkflows `ValidateImage`: nibabel's `get_xyzt_units` raises `KeyError` for a spatial unit code 4 to 7.
- **Evidence:** validated; [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule A: the translation reported in mm; `reproduce` the `KeyError` (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-25 A BOLD run naming an estimator's alias gets no field map — (c)
- **What:** fMRIPrep `get_estimator`: with several `B0FieldIdentifier` values on the sources, the estimator is named after one in a set's order; a run whose `B0FieldSource` is another gets none.
- **Evidence:** measured on the `sdc21` tree (`check_estimators.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** datasets with aliases (sdcflows' own test data).
- **larmorx:** rule A: the alias reaches its estimator, with a warning; `reproduce` fMRIPrep's (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-26 `DerivativesDataSink` matches list entities in a set's order — (b)
- **What:** niworkflows `DerivativesDataSink`: with two or more list-valued entity inputs the files are matched to the names in a Python `set`'s order.
- **Evidence:** read; [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (fMRIPrep's field-map sinks have one).
- **larmorx:** the entities' sorted order, with a warning (nondeterminism is never reproduced) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-27 `DerivativesDataSink`'s data-type warning names one type twice — (f)
- **What:** niworkflows `DerivativesDataSink`: "from float32 to float32": the original type named twice.
- **Evidence:** validated (`check_derivatives.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** every coerced derivative's log line.
- **larmorx:** rule A (a message): the new type; `reproduce` niworkflows' text (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-28 `compress` shorter than the files — (e)
- **What:** niworkflows `DerivativesDataSink`: fewer `compress` values than files (but more than one): Python's `IndexError`.
- **Evidence:** validated (`check_derivatives.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule B: a `ValueError`; `reproduce` the `IndexError` (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-29 `DerivativesDataSink`'s undefined integer coercion — (a)
- **What:** niworkflows `DerivativesDataSink`: values out of the integer type's range and NaN cast with numpy's cast (undefined in C).
- **Evidence:** validated (`check_derivatives.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none in the oracle runs.
- **larmorx:** D13's rule: clamped (NaN to 0) with a warning; `reproduce` x86-64's casts (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-30 A `RepetitionTime` for a 3-D image stops the sink — (c)
- **What:** niworkflows `DerivativesDataSink`: the header fix sets four voxel sizes on an image that is not 4-D: nibabel's `HeaderDataError`.
- **Evidence:** validated (`check_derivatives.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule A: the fourth size only on a 4-D image, the sidecar with the value; `reproduce` the error (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-31 A precomputed field map with a missing file — (e)
- **What:** fMRIPrep `init_single_subject_wf`: derivatives lacking the field map, reference or coefficients file stop the graph's construction with a bare `KeyError`.
- **Evidence:** validated (`check_fmap_stage.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** `--derivatives` users with incomplete field-map derivatives.
- **larmorx:** rule B: a `ValueError` naming the identifier and the files; `reproduce` the `KeyError` (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-32 Participants sharing an identifier stop fMRIPrep — (c)
- **What:** fMRIPrep `map_fieldmap_estimation`: every participant of a run goes into sdcflows' one registry: a second participant with a `B0FieldIdentifier` an earlier one used stops it with `KeyError: "'<id>' is already  in mapping"`.
- **Evidence:** verified with fMRIPrep 25.2.7's own function (`relay17/probe_shared_identifier.py`); [sdcflows-estimation.md](sdcflows-estimation.md); upstream: sdcflows' open issue #455 (fMRIPrep's #3354, closed as not planned, is the same failure); a comment with a reproducer and a contained fix drafted, [sdcflows-shared-b0fieldidentifier.md](../upstream-reports/sdcflows-shared-b0fieldidentifier.md) (not yet posted).
- **fMRIPrep:** multi-participant runs whose participants share field-map identifiers (allowed by BIDS).
- **larmorx:** rule A: each participant searched in its own registry (automatic names kept), entries added to the shared one where free, with a warning; `reproduce` the `KeyError` (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-33 `IntensityClip` of a constant image — (c)
- **What:** niworkflows `IntensityClip`: an image constant between its percentiles divided by its maximum, 0: NaN, cast to `int16`/`uint8` by an undefined conversion (0 on x86-64).
- **Evidence:** validated (`tests/python/test_fmap_defects.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule B: a `ValueError`; `reproduce` niworkflows' result with x86-64's NaN and casts on every platform (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-34 `RobustAverage` of a zero-mean volume — (c)
- **What:** niworkflows `RobustAverage`: a gathered volume whose mean is 0 after the clipping is divided by it: NaN or infinite voxels, registered and averaged.
- **Evidence:** validated (`tests/python/test_fmap_defects.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule B: a `ValueError` naming the volumes; `reproduce` niworkflows' (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-35 `RegridToZooms(smooth=True)` never smooths a coarser grid — (c?)
- **What:** niworkflows `resample_by_spacing`, `RegridToZooms`: `smooth=True` sets the Gaussian's sigma to `max(0, (old / new - 1) / 2)` voxels, positive only for a finer grid: the coarser grid (the anti-aliasing case) is never smoothed (scikit-image's `rescale`: `(new / old - 1) / 2`).
- **Evidence:** read and validated (`check_regrid.py`: fMRIPrep's 46 `res_tmpl`/`res_target` nodes; `relay18/probe_regrid_edges.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** every run's brain extraction regrids the 1 mm T1w and the OASIS template to 4 mm with `smooth=True`, so unsmoothed, before antsAI's initialisation (`res_tmpl`, `res_target`).
- **larmorx:** rule D (agreed 2026-11-09): niworkflows' sigma in both modes until the measurement, with the anatomical brain extraction's port, of whether smoothing the 4 mm grids changes antsAI's initialisation and the brain mask; then rule A (a switch and a `larmorx_core::defects` entry) or C (field maps part B, 2026-11-09).
- **D13 / gap:** measure (anatomical brain extraction).

### PIPE-36 fMRIPrep's `extract_entities` from the folders above the dataset — (a)
- **What:** fMRIPrep `extract_entities`, `get_sbrefs`, `collect_derivatives`' entities: `extract_entities` parses the absolute BOLD paths (pybids' `parse_file_entities`, whose derivatives patterns `den-`, `res-`, `desc-`, ... have no separator before them) and `get_sbrefs` queries the raw layout with them: below a folder such as `golden-x` or `andres-lab` every BOLD run stops `init_bold_fit_wf` with `ValueError: 'den' is not a recognized entity`.
- **Evidence:** verified with fMRIPrep 25.2.7's own `extract_entities` and `get_sbrefs` (from its source) on pybids 0.22.0 (`check_estimators.py --sections roots`, its INFO lines); [sdcflows-estimation.md](sdcflows-estimation.md), "Entities from the folders above a dataset"; upstream: a report drafted, [fmriprep-entities-from-parent-folders.md](../upstream-reports/fmriprep-entities-from-parent-folders.md) (not yet filed); pybids' fix of PIPE-37 (#1273) leaves it, and below a folder named as a datatype makes it silent (no single-band reference found; measured).
- **fMRIPrep:** every BOLD run of a dataset stored below such a folder (outside the container wrappers, which mount it at `/data`).
- **larmorx:** not ported yet (larmorprepx's BOLD stages): rule A when ported, the entities of the BIDS part, `reproduce` fMRIPrep's (field maps part B, 2026-11-09).
- **D13 / gap:** switch (larmorprepx's BOLD stages).

### PIPE-37 pybids' index takes entities from the folders above the dataset — (a)
- **What:** pybids `BIDSLayout` (`BIDSLayoutIndexer`): the index matches the entity patterns against each file's absolute path (`Entity.match_file`): below a folder named `func`, `sub-pilot` or `run-2` every file gets `datatype` `func`, `subject` `pilot` (its own label lost) or `run` 2; with the derivatives configuration (unanchored `den-`, `res-`, `desc-`, ...) below `golden-x` or `andres-lab` every file gets `den` or `res`.
- **Evidence:** validated (`check_estimators.py --sections roots`, and `index` on every other dataset: the same as pybids; `test_pipe37_*`); [sdcflows-estimation.md](sdcflows-estimation.md), "Entities from the folders above a dataset"; upstream: reported as pybids #1270 and fixed on pybids' master by #1273 (2026-08-24), not yet released (0.22.0 the newest on 2026-11-10): nothing to file; `lx.bids`' default index = that fix's on the reproducer's four folders (`relay32/pipe37_against_pybids_master.py`), [pybids-entities-from-parent-folders.md](../upstream-reports/pybids-entities-from-parent-folders.md).
- **fMRIPrep:** a dataset (or a derivatives dataset) stored below such a folder: participants not found, derivatives not matched (outside the container wrappers).
- **larmorx:** rule A: the patterns matched against the path below the root (`/`-rooted, as the ignore patterns), with a warning when that changed an entity; `reproduce` pybids' index; `parse_file_entities` parses the path it is given, as pybids' (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-38 `DenoiseImage` lists a noise image it does not write — (c)
- **What:** nipype `DenoiseImage` (`CommandLine._list_outputs`): nipype lists every `name_source` input's file name, so `noise_image` (`<in>_noise`) is among the outputs without `save_noise` or `noise_image`, a file the program never writes.
- **Evidence:** verified (random testing, relay 27: the permanent case `denoise-image-lists-noise-image`; `test_pipe38_*`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (fMRIPrep and sdcflows use `output_image` only).
- **larmorx:** rule C: nipype's listing kept (`larmorx._nipype.denoise_image`; nothing larmorx runs reads it) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-39 nipype checks an interface's outputs in a hash-dependent order — (b)
- **What:** nipype `BaseInterface.aggregate_outputs`: the outputs are set (and checked by traits) in the order of `set(predicted_outputs)`, which follows the process's string hashes (`PYTHONHASHSEED`): with several invalid outputs the `TraitError` names any of them, from process to process (`GetReadoutTime` of `PhaseEncodingDirection` `'j+'`: `pe_direction` or `pe_dir_fsl`; with a string readout time also `readout_time`).
- **Evidence:** measured (four processes, three orders; random testing, relay 27: the permanent cases `readout-time-*`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (a message of a failing run).
- **larmorx:** the outputs checked in their declared order, traits' `TraitError` and message (`GetReadoutTime`, `DistortionParameters`); not reproduced (nondeterministic) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-40 `IntraModalMerge` reorients the series but not its mask — (a)
- **What:** niworkflows `IntraModalMerge`: with `to_ras` the inputs are reoriented to RAS but `in_mask` is not, so `grand_mean_scaling` indexes the RAS series with the mask on the input's grid: numpy's `IndexError` when the shapes differ, a mirrored or permuted mask when they agree (its indexing fails anyway for two or more volumes: PIPE-18).
- **Evidence:** validated (random testing, relay 27: the permanent case `intra-modal-merge-ras-mask`; `test_pipe40_*`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (fMRIPrep's `IntraModalMerge` calls have no grand-mean scaling).
- **larmorx:** rule A: the mask reoriented with the series, with a notice; `reproduce` niworkflows' (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### PIPE-41 The confounds' JSON never describes the tissue signals — (c)
- **What:** fMRIPrep `init_bold_confs_wf`: `merge_confound_metadata`'s third input is set to the tissue signals' metadata (`{"Method": "Mean"}` for `global_signal`, `csf`, `white_matter`, `csf_wm` and `tcompcor`) and then connected to the crown's metadata, which replaces it: the confounds' JSON never describes those five columns.
- **Evidence:** validated (`check_workflow.py`: nipype's graph of fMRIPrep 25.2.7's workflow for eight option sets; the 36 oracle workflows: the default adds exactly the five keys and changes no other entry); [confounds-workflow.md](confounds-workflow.md).
- **fMRIPrep:** every run (all 36 oracle files lack the five entries).
- **larmorx:** rule A: the five entries kept (`[tcc, acc, signals, crown, motion]` into `DictMerge`), named with every run; `reproduce` fMRIPrep's four inputs (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-42 The CompCor variance reportlet never shows crownCompCor — (c)
- **What:** fMRIPrep `init_bold_confs_wf`: `merge_compcor_metadata` is a `Merge(2)` with the crown's metadata wired to `in3`, an input it does not have: the CompCor variance reportlet never shows crownCompCor.
- **Evidence:** read; validated as a graph (`check_workflow.py`); [confounds-workflow.md](confounds-workflow.md).
- **fMRIPrep:** every run's report (the CompCor variance plot).
- **larmorx:** rule A, with larmorprepx's reports: the workflow returns the three CompCor metadata files; nothing is drawn yet (the confounds' part, 2026-11-12).
- **D13 / gap:** later, with larmorprepx's reports (the reportlet is not drawn yet).

### PIPE-43 The expansion's column order changes between fMRIPrep processes — (b)
- **What:** niworkflows `parse_formula` (`ExpandModel`): the variables of each group of a model formula, and the columns `others` stands for, are ordered as a Python `set` of strings, whose order follows the process's hash seed: `ExpandModel` writes a variable's expansion columns in another order from one run to the next (`x_power2` before `x_derivative1_power2` in 169 groups of the 36 oracle files, after it in 155); the values do not depend on it.
- **Evidence:** measured (`survey_column_order.py`: every one of the 36 files' orders is one niworkflows can produce); validated (`check_model.py`: niworkflows with an insertion-ordered `set` gives larmorx's bytes); [confounds-model.md](confounds-model.md).
- **fMRIPrep:** every run's `desc-confounds_timeseries.tsv` (the column order only).
- **larmorx:** one order in both modes, the first occurrence's (decision D5), never the hash-seeded one (nondeterminism is never reproduced); a notice where another set order would change the result; comparisons by column name (the confounds' part, 2026-11-12).
- **D13 / gap:** never reproduced (nondeterminism); no gap.

### PIPE-44 A mask without components ends CompCor's loop — (c)
- **What:** nipype `compute_noise_components`: a mask that gives no component (an empty mask with `components_criterion='all'`) ends the loop over the masks (`break`): the masks after it are skipped, their components and metadata lost, and when no component was found `failure_mode='NaN'` stops with `ValueError: need at least one array to concatenate` instead of returning.
- **Evidence:** validated (`check_compcor.py`; random testing's permanent cases `compcor-pipe44-*`); [confounds-compcor.md](confounds-compcor.md).
- **fMRIPrep:** none in the 36 runs (fMRIPrep asks for `'all'` only with `--return-all-components`; an empty CSF mask would then skip the WM and combined masks).
- **larmorx:** rule A: the loop goes on with the next mask; no component and empty metadata when none is found, named where a later mask adds components or changes the basis; `reproduce` nipype's (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-45 CompCor zeroes only the voxels whose sum is NaN — (c)
- **What:** nipype `compute_noise_components`: only the voxels whose float sum over time is NaN are zeroed: a voxel holding an infinity (and no NaN) reaches the pre-filter and the SVD, which then fails (every component of the mask NaN with `failure_mode='NaN'`, or `ValueError: array must not contain infs or NaNs`), while a finite voxel whose float32 sum overflows both ways is zeroed.
- **Evidence:** validated (`check_compcor.py`, `probe_compcor_defects.py`); [confounds-compcor.md](confounds-compcor.md).
- **fMRIPrep:** none (fMRIPrep's series are finite).
- **larmorx:** rule A: exactly the voxels holding a non-finite value are zeroed; `reproduce` nipype's (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-46 One voxel with a zero predicted spread stops DVARS — (c)
- **What:** nipype `compute_dvars`: the voxel-wise standardisation, which runs whatever DVARS the caller asked for, turns numpy's floating-point warnings into errors: a voxel whose predicted difference SD is 0 (every series of two volumes; a robust SD of 0 kept by `remove_zerovariance=False`; an AR(1) estimate of exactly 1) stops the whole computation with `RuntimeWarning: divide by zero encountered in divide` (or `invalid value`), and every DVARS series is lost.
- **Evidence:** validated (`check_dvars.py`; `probe_ar1_above_one.py`: 22 of 64 smooth full-period sines of 20,000 to 40,000 volumes reach an estimate of exactly 1); [confounds-dvars.md](confounds-dvars.md).
- **fMRIPrep:** none in the 36 real calls (fMRIPrep's `remove_zerovariance=True` reaches it only through an AR(1) estimate of exactly 1; the largest of the real calls 0.98958).
- **larmorx:** rule A, after measuring how it is reached: the voxels whose predicted SD is 0 left out of the voxel-wise mean (NaN when none is left), named where the series change; `reproduce` nipype's `RuntimeWarning` in numpy's order of the checks (the confounds' part, 2026-11-11).
- **D13 / gap:** done.

### PIPE-47 An AR(1) estimate above 1 makes DVARS NaN — (c)
- **What:** nipype `compute_dvars`: an AR(1) estimate above 1, which the float32 FFT's rounding gives for a series whose lag-1 autocorrelation is just below 1 (the exact Yule-Walker estimate of the biased autocorrelation is below 1), makes the predicted difference SD the square root of a negative number: every standardised and voxel-wise DVARS value is NaN, without an error.
- **Evidence:** measured (`probe_ar1_above_one.py`: 2 of the 64 full-period sines, 30,000 and 40,000 volumes, give 1.0000001); validated (`check_dvars.py`); [confounds-dvars.md](confounds-dvars.md).
- **fMRIPrep:** none (BOLD-like series: at most 0.99986 of 4,000 structured series; the 36 real calls at most 0.98958).
- **larmorx:** rule D measured, then A: the estimate clamped at 1 (a predicted SD of 0: PIPE-46's exclusion); `reproduce` NaN (the confounds' part, 2026-11-11).
- **D13 / gap:** done.

### PIPE-48 The robust CompCor nodes sleep before retrying — (c?)
- **What:** niworkflows `RobustACompCor`, `RobustTCompCor`: fMRIPrep's three CompCor nodes retry a failed decomposition (a workaround for a random MKL failure): the loop catches `LinAlgError` only and sleeps `randint(10 f - 6, 10 f)` seconds before each of 10 retries, then raises the same error (measured: 11 attempts, 520 s of sleeps).
- **Evidence:** measured (niworkflows' `sleep` replaced, nipype's CompCor made to raise: `check_nipype_misc.py`'s robust wrappers); [confounds-compcor.md](confounds-compcor.md).
- **fMRIPrep:** none on the results (up to about 9 minutes before the same error; with fMRIPrep's `failure_mode='NaN'` the SVD's errors never reach the loop).
- **larmorx:** rule C: kept and documented, no switch: larmorx's computation is deterministic, so a retry would give the same error, and it raises at once (the confounds' part, 2026-11-12).
- **D13 / gap:** kept (rule C), no switch; no gap.

### PIPE-49 The crown's components not retained stay in the JSON — (c?)
- **What:** fMRIPrep `init_bold_confs_wf`: the crown's metadata are not filtered (`FilterDropped` runs on the tCompCor and aCompCor metadata only), so the confounds' JSON lists the crown's components not retained as `dropped_<k>`.
- **Evidence:** read; validated (`check_workflow.py`: the 36 JSON files byte for byte); [confounds-workflow.md](confounds-workflow.md).
- **fMRIPrep:** every run's JSON (ds005454: 256 `dropped_` entries of the crown).
- **larmorx:** rule C: kept, as fMRIPrep's documentation describes the `dropped` entries (`docs/outputs.rst`), so users may rely on them; no switch (the confounds' part, 2026-11-12).
- **D13 / gap:** kept (rule C), no switch; no gap.

### PIPE-50 A zero series makes DVARS NaN or stops it — (c)
- **What:** nipype `compute_dvars`: a voxel whose demeaned series is all zeros (an all-zero voxel, or a constant one whose `regress_poly(0)` residual rounds to exactly 0, kept by `remove_zerovariance=False`, nipype's function default) has the Yule-Walker equation `0 · a = 0`: with SciPy 1.15 nitime's solve returns NaN, which makes every standardised and voxel-wise DVARS value NaN without an error; with SciPy 1.18 it stops with `LinAlgError: A singular matrix detected.`.
- **Evidence:** validated (`check_dvars.py` in both SciPy releases); [confounds-dvars.md](confounds-dvars.md).
- **fMRIPrep:** none (fMRIPrep's `remove_zerovariance=True` drops such voxels).
- **larmorx:** rule A: the minimum-norm solution 0 (the predicted SD 0, as its robust SD), then PIPE-46's exclusion; `reproduce` the SciPy release's NaN or error (the confounds' part, 2026-11-11).
- **D13 / gap:** done.

### PIPE-51 `TSNR` writes integer series' maps as integers — (c)
- **What:** nipype `TSNR`: the maps of a series stored as integers (tSNR, mean, standard deviation, the detrended series) are written in that integer type, quantized by nibabel's scaling (256 levels for uint8, 65,536 for int16): the check meant to switch the header to float32 for integer data never fires, as the data are float32 by then.
- **Evidence:** validated (`check_nipype_misc.py`: nine stored types; 28 runs on the oracle runs' raw BOLD series); [confounds-compcor.md](confounds-compcor.md).
- **fMRIPrep:** none in the oracle runs (fMRIPrep's report runs `TSNR` on its float32 preprocessed series).
- **larmorx:** rule A: written as float32 (the check's intent); `reproduce` nipype's quantized integer maps (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-52 `regress_poly` returns the wrong regressors — (c)
- **What:** nipype `regress_poly`: the non-constant regressors it returns (CompCor's Legendre pre-filter file) are `X[:, :-1]`, the constant and every polynomial but the highest, not the polynomials of degree 1 to `d`.
- **Evidence:** validated (`check_compcor.py`); [confounds-compcor.md](confounds-compcor.md).
- **fMRIPrep:** none (fMRIPrep's pre-filter is the cosine basis).
- **larmorx:** rule A: the polynomials of degree 1 to `d`; `reproduce` nipype's columns (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-53 An axis other than the last regresses the wrong values — (c)
- **What:** nipype `regress_poly`, `cosine_filter`: an `axis` other than the last takes that axis' length as the series' length but reshapes the data in memory order to rows of that length, so the series regressed are runs of consecutive values across voxels and volumes, without an error.
- **Evidence:** validated (`check_compcor.py`); [confounds-compcor.md](confounds-compcor.md).
- **fMRIPrep:** none (fMRIPrep's calls use the last axis).
- **larmorx:** rule B: `ValueError`; `reproduce` nipype's regression of the reshaped values (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-54 `components_criterion` of 0, below -1 or a float — (e)
- **What:** nipype `compute_noise_components`: a `components_criterion` of 0 ends the loop over the masks at the first one, and a negative one other than -1 (`'all'`) slices columns off the end of each mask's components (`u[:, :-2]`) while marking none retained in the metadata; a count given as a float (6.0) stops with `TypeError` when an SVD fails with `failure_mode='NaN'`.
- **Evidence:** validated (`check_compcor.py`); [confounds-compcor.md](confounds-compcor.md).
- **fMRIPrep:** none (fMRIPrep passes 0.5, 24 or `'all'`).
- **larmorx:** rule B: 0 and the negative criteria other than -1 refused (`ValueError` naming PIPE-54); rule A: a float count taken by its integer part; `reproduce` nipype's (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-55 An empty last mask loses CompCor's pre-filter basis — (c)
- **What:** nipype `compute_noise_components`: an empty mask with a `failure_mode` other than `'error'` returns an empty pre-filter basis, so when it is the last mask the cosine or polynomial basis is lost (CompCor's pre-filter file then holds no basis column).
- **Evidence:** validated (`check_compcor.py`; the golden case `py.confounds.compcor`'s empty masks with `merge_method="none"`); [confounds-compcor.md](confounds-compcor.md).
- **fMRIPrep:** none (tCompCor's mask is never empty; aCompCor's pre-filter file is not used).
- **larmorx:** rule A: the basis kept; `reproduce` nipype's (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-56 A repetition time in microseconds is taken as seconds — (c)
- **What:** nipype `CompCor`: the repetition time read from the header is converted from milliseconds but not from microseconds (`xyzt_units` usec): it is taken as that many seconds, which gives a cosine basis of millions of columns.
- **Evidence:** validated (`check_compcor.py`); [confounds-compcor.md](confounds-compcor.md).
- **fMRIPrep:** none (fMRIPrep passes the metadata's repetition time).
- **larmorx:** rule A: microseconds converted; `reproduce` nipype's seconds (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-57 An unknown `filter_type` filters nothing — (e)
- **What:** nipype `compute_noise_components`: a `filter_type` other than `'cosine'`, `'polynomial'` and `False` silently filters nothing, not even the mean, and a float32 series is then decomposed in single precision.
- **Evidence:** validated (`check_compcor.py`: 4 cases refused for `sgesdd`); [confounds-compcor.md](confounds-compcor.md).
- **fMRIPrep:** none (fMRIPrep's `'cosine'`).
- **larmorx:** rule B: `ValueError`; `reproduce` nipype's on a float64 series (a float32 series refused: numpy's single-precision SVD, `sgesdd`, is not ported) (the confounds' part, 2026-11-12).
- **D13 / gap:** **reproduce** for a float32 series (numpy's single-precision SVD, `sgesdd`, a follow-up); done otherwise.

### PIPE-58 `mask_names` shorter than the masks drops masks — (e)
- **What:** nipype `compute_noise_components`: `mask_names` shorter than the masks silently drops the masks without a name (`zip`): their components and metadata are not computed.
- **Evidence:** validated (`check_compcor.py`); [confounds-compcor.md](confounds-compcor.md).
- **fMRIPrep:** none (fMRIPrep names every mask).
- **larmorx:** rule B: `ValueError`; `reproduce` nipype's (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-59 A failed SVD's NaN components have the wrong size — (c)
- **What:** nipype `compute_noise_components`: an SVD that fails with `failure_mode='NaN'` is replaced by `T` NaN singular values whatever the decomposition's size `min(T, N)`, and with `components_criterion='all'` by one NaN component while all `T` values are marked retained (CompCor's metadata then names every one after the first component).
- **Evidence:** validated (`check_compcor.py`, forced failures); [confounds-compcor.md](confounds-compcor.md).
- **fMRIPrep:** none (no SVD fails on fMRIPrep's finite series).
- **larmorx:** rule A: the decomposition's size `min(T, N)`; `reproduce` nipype's (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-60 An integer rotation vector's squares wrap around — (c)
- **What:** nipy `rotation_vec2mat` (nipype `normalize_mc_params(..., 'NIPY')`): the angle of a rotation vector given as integers is the square root of its sum of squares computed in the vector's own type, which wraps around silently (a component of an int8 vector from 12, int16 from 182, int32 from 46,341; an int64 vector when the sum passes 2^63), so `normalize_mc_params(params, 'NIPY')` of such a row is another rotation or numpy's `LinAlgError`.
- **Evidence:** validated (`check_nipype_misc.py`'s `nipy` section, nipy 0.6.1 injected: 3,477 rows per mode); [confounds-compcor.md](confounds-compcor.md).
- **fMRIPrep:** none (no nipype path passes integers: `FramewiseDisplacement` reads float64).
- **larmorx:** rule A: the angle from the exact sum of squares; `reproduce` nipy's wrapped arithmetic, named exactly where the squares wrap (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-61 `AddTSVHeader` of one row or one value — (c)
- **What:** niworkflows `AddTSVHeader`: numpy's `loadtxt` squeezes a table of one row to a vector, which `savetxt` writes as one column (the row's values one under the other), and a table of one value to a scalar, which `savetxt` refuses (`ValueError: Expected 1D or 2D array, got 0D array instead`).
- **Evidence:** validated (`check_tables.py`); [confounds-pandas.md](confounds-pandas.md).
- **fMRIPrep:** none in the oracle runs.
- **larmorx:** rule A: the table's shape kept (read again with `ndmin=2`); `reproduce` niworkflows' (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-62 A header of another width is written as given — (e)
- **What:** niworkflows `AddTSVHeader`: a header with another number of names than the table's columns is written as given, so the file's header and rows disagree.
- **Evidence:** validated (`check_tables.py`); [confounds-pandas.md](confounds-pandas.md).
- **fMRIPrep:** none (fMRIPrep's headers match).
- **larmorx:** rule B: `ValueError`; `reproduce` the file written, with a notice (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-63 A shorter table first shifts every row — (c)
- **What:** fMRIPrep `GatherConfounds`: a shorter table is aligned with the last rows (its missing rows first), but pandas' `concat(axis=1)` joins the row labels without sorting them: when an earlier table is the shorter one (no `signals` table, a DVARS table of `T - 1` rows first), the first volume's row is written last and every other row one volume early.
- **Evidence:** validated (`check_tables.py`, pandas 3.0.6 and 2.2.3); [confounds-pandas.md](confounds-pandas.md).
- **fMRIPrep:** none (fMRIPrep's full-length `signals` table comes first: the 36 real `concat` nodes are identical).
- **larmorx:** rule A: the rows in volume order (the labels sorted), named when the order changes; `reproduce` pandas' order (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-64 The formula's shorthands are replaced as text — (e)
- **What:** niworkflows `parse_formula`: the shorthands (`wm`, `gsr`, `rps`, `fd`, `acc`, `tcc`, `dv`, `dvall`, `nss`, `spikes`, `others`) are replaced as text, anywhere and again inside every group: a name that holds one is rewritten (`std_dvars` becomes `std_std_dvarsars`, `csf_wm` becomes `csf_white_matter`), `dvall` becomes `std_dvarsall` (`dv` is replaced first), a shorthand that matches no column leaves an empty term (`IndexError: string index out of range`), and the names `others` leaves out lose every `d<digits>` and `^<digits>` in them.
- **Evidence:** validated (`check_model.py`); [confounds-model.md](confounds-model.md).
- **fMRIPrep:** none for fMRIPrep's own formula (`(others)^2` on fMRIPrep's table fails with `KeyError`).
- **larmorx:** rule A: the shorthands and `others` replaced where they are whole words, once at the top level, one that matches nothing a term without columns, named where niworkflows' text would differ; `reproduce` niworkflows' (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-65 A term's operators are found anywhere in it — (e)
- **What:** niworkflows `parse_formula`: a term's operators are read with regular expressions over the whole term: text around a group other than a derivative before it and an exponent after it is ignored (`foo(a)`, `(a)b` and `d1x(a)` give `a`'s columns), an exponent after a group that holds another single-caret exponent fails with `TypeError` (`((a)^2)^3`), and a name that starts like a derivative or ends like an exponent (`d1a`, `a^2`) is taken for an operator without its group (`TypeError`).
- **Evidence:** validated (`check_model.py`); [confounds-model.md](confounds-model.md).
- **fMRIPrep:** none (fMRIPrep's formula).
- **larmorx:** rule B for the ignored text (`ValueError`), rule A for the rest (the exponent read after the group only: `((x)^2)^3` is `x_power2_power3`; a term without a complete group is a name); `reproduce` niworkflows' (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-66 A variable reached by two terms is repeated — (e)
- **What:** niworkflows `parse_formula`, `ExpandModel`: a variable reached by two terms of the formula (`a + (a)^^2`) is repeated: twice in `parse_formula`'s table and four times in `ExpandModel`'s file (pandas selects every column of a repeated name each time it is named), and a group that repeats one fails with pandas' `ValueError` (`Shape of passed values ...`).
- **Evidence:** validated (`check_model.py`, pandas 3.0.6 and 2.2.3); [confounds-model.md](confounds-model.md).
- **fMRIPrep:** none (fMRIPrep's formula).
- **larmorx:** rule A: each name once (its first column); `reproduce` niworkflows' (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-67 The spike regressors' lags compound — (c)
- **What:** niworkflows `spike_regressors`: each lag is added to the volumes the earlier lags flagged, so lags `[1, 2]` (or `[0, 1, 2]`) flag the third volume after a spike too.
- **Evidence:** validated (`check_model.py`; random testing's permanent case `spikes-pipe67-after-filling`); [confounds-model.md](confounds-model.md).
- **fMRIPrep:** none (fMRIPrep's `SpikeRegressors` uses no lags).
- **larmorx:** rule A: the union of the flagged volumes and each lag added to them, named after `minimum_contiguous`'s filling; `reproduce` niworkflows' (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-68 `minimum_contiguous` counts the last run one volume longer — (c)
- **What:** niworkflows `spike_regressors`: `minimum_contiguous` counts the last run of unflagged volumes one volume longer than it is (its end is taken one past the table), so a final run one volume shorter than the minimum is not flagged.
- **Evidence:** validated (`check_model.py`); [confounds-model.md](confounds-model.md).
- **fMRIPrep:** none (fMRIPrep passes no `minimum_contiguous`).
- **larmorx:** rule A: the run's true length; `reproduce` niworkflows' (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-69 An unknown criterion is skipped — (e)
- **What:** niworkflows `spike_regressors`: a criterion other than `'<'` and `'>'` is skipped without an error (when every criterion is: `TypeError: reduce() of empty iterable with no initial value`).
- **Evidence:** validated (`check_model.py`); [confounds-model.md](confounds-model.md).
- **fMRIPrep:** none (the interface always passes `'>'`).
- **larmorx:** rule B: `ValueError` (the function only); `reproduce` niworkflows' (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-70 `NormalizeMotionParams` of one row — (c)
- **What:** niworkflows `NormalizeMotionParams`: numpy's `loadtxt` squeezes a table of one row to a vector, which numpy's `apply_along_axis` refuses (`AxisError: axis 1 is out of bounds for array of dimension 1`).
- **Evidence:** validated (`check_model.py`); [confounds-model.md](confounds-model.md).
- **fMRIPrep:** none (a one-volume run).
- **larmorx:** rule A: the row kept; `reproduce` numpy's `AxisError` (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-71 One transform is read as a series of four — (c)
- **What:** nitransforms `linear.load` (fMRIPrep `FSLMotionParams`, `FSLRMSDeviation`): a transform file of one transform is loaded as one `Affine`, whose 4 × 4 matrix fMRIPrep's `FSLMotionParams` and `FSLRMSDeviation` then take as a series of four (its rows): a one-volume series stops with numpy's `AxisError`.
- **Evidence:** validated (`check_motion.py`); [confounds-motion.md](confounds-motion.md).
- **fMRIPrep:** a one-volume BOLD run stops the confounds workflow.
- **larmorx:** rule A: a series of one (the motion parameters one row, `rmsd` one `n/a`), named in both modes; `reproduce` numpy's `AxisError` (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-72 An undefined centre of gravity gives NaN translations — (c)
- **What:** fMRIPrep `FSLMotionParams`: a reference image whose centre of gravity is undefined (under 25.2.7 a constant image, whose weights `value - min` are all zero; under 25.2.6 a sum of zero; in either a NaN or infinite voxel) gives NaN or infinite translations in every row without an error, which `FramewiseDisplacement` turns into `n/a` everywhere.
- **Evidence:** validated (`check_motion.py`, both fMRIPrep releases' forms); [confounds-motion.md](confounds-motion.md).
- **fMRIPrep:** none in the oracle runs (a degenerate reference: no FD spike at all).
- **larmorx:** rule B: `ValueError` naming PIPE-72; `reproduce` fMRIPrep's values, with the notice (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-73 Double-precision ITK text transforms read in float32 — (c)
- **What:** nitransforms `ITKLinearTransform`: every ITK text transform is read in single precision (numpy's `genfromtxt` with `dtype="f4"`), the double-precision ones (`AffineTransform_double_3_3`) too, so their parameters are rounded to float32.
- **Evidence:** validated (`check_motion.py` against `nitransforms.linear.load`); [confounds-motion.md](confounds-motion.md).
- **fMRIPrep:** none (fMRIPrep's head-motion files are `AffineTransform_float_3_3`).
- **larmorx:** rule A: a type named `_double_` read in float64, named with the values the rounding changes; `reproduce` float32 (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-74 The masks' union casts with an undefined conversion — (a)
- **What:** fMRIPrep `_binary_union`: the masks are cast to int64 with numpy's cast, undefined in C for NaN, infinities and values beyond int64's range: on x86-64 they become the most negative int64, so a voxel of +inf or 1e19 (or a uint64 value from 2^63) is outside the union.
- **Evidence:** measured (`probe_mask_casts.py`, the same in numpy 2.5.4, 2.3.5 and 2.2.6); validated (`check_masks.py`); [confounds-masks.md](confounds-masks.md).
- **fMRIPrep:** none (its inputs are uint8 and `MultiLabel` masks).
- **larmorx:** D13's rule for undefined conversions: clamped (+inf and values from 2^63 inside; NaN and -inf outside in both modes), named with the voxels at or above 2^63; `reproduce` x86-64's casts (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-75 Masks of different shapes are broadcast — (c)
- **What:** fMRIPrep `_binary_union`: masks of different shapes are broadcast without an error (a mask of shape `(X, Y, 1)` is taken for every slice of an `(X, Y, Z)` one).
- **Evidence:** validated (`check_masks.py`); [confounds-masks.md](confounds-masks.md).
- **fMRIPrep:** none (the masks share the BOLD grid).
- **larmorx:** rule B: `ValueError` (also for shapes numpy cannot broadcast); `reproduce` numpy's broadcasting or its `ValueError` (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-76 The aseg path casts the grey-matter map to uint8 — (a)
- **What:** fMRIPrep `acompcor_masks`: with `is_aseg` the grey-matter map is cast to uint8 with numpy's cast before the test `> 0`: integers wrap (-1 is 255, inside; 256 is 0, outside), and floats out of int32's range or NaN are undefined in C (on x86-64 0, outside; a float in range keeps its truncated int32's low byte: 300.0 is 44).
- **Evidence:** measured (`probe_mask_casts.py`); validated (`check_masks.py`); [confounds-masks.md](confounds-masks.md).
- **fMRIPrep:** only with FreeSurfer's path on grey-matter maps outside [0, 255]: none on FAST's maps.
- **larmorx:** D13's rule (rule A for the integer wrap): clamped to [0, 255] first (grey matter is the voxels at or above 1), named with the voxels the two put differently; `reproduce` numpy's x86-64 cast (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-77 A negative dilation radius — (e)
- **What:** niworkflows `BinaryDilation`: a negative radius (`traits.Int` takes it) dilates with scikit-image's ball of that radius, an arbitrary footprint: -1 is one false element, so the dilated mask is empty; -2 the cross of radius 1.
- **Evidence:** validated (`check_masks.py`); [confounds-masks.md](confounds-masks.md).
- **fMRIPrep:** none (fMRIPrep's radius 2).
- **larmorx:** rule B: `ValueError`; `reproduce` niworkflows' (with the ball of negative radii as scikit-image computes it) (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-78 A class label with a tab or a line break breaks the table — (c)
- **What:** niworkflows `SignalExtraction`: a class label holding a tab or a line break is written as it is, which breaks the table's columns or rows.
- **Evidence:** validated (`check_masks.py`); [confounds-masks.md](confounds-masks.md).
- **fMRIPrep:** none (fMRIPrep's labels).
- **larmorx:** rule B: `ValueError`; `reproduce` the file, with a notice (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-79 With FreeSurfer the aseg path is fed FAST's maps — (c?)
- **What:** fMRIPrep `init_bold_confs_wf` (`aCompCorMasks`): fMRIPrep passes `is_aseg=freesurfer` (`run_reconall`, its default), but its tissue maps are always FAST's partial-volume maps (sMRIPrep's `fast2bids`): with FreeSurfer the aseg path smooths partial volumes again (`mask2vf`) and its grey matter is only the voxels whose fraction is exactly 1 (the uint8 truncation), dilated by `ball(3)` (ds005454's own FAST maps: CSF 243,706 → 33,031 voxels, WM 156,468 → 182,036).
- **Evidence:** measured on the oracle runs' own FAST maps (none of the oracle runs has FreeSurfer); validated as a graph (`check_workflow.py`'s FreeSurfer option set); [confounds-masks.md](confounds-masks.md).
- **fMRIPrep:** every run with FreeSurfer (fMRIPrep's default): its aCompCor masks.
- **larmorx:** rule D: to be measured on fMRIPrep runs with FreeSurfer (planned on the lab's server); fMRIPrep's wiring kept in both modes until then, documented (the confounds' part, 2026-11-12).
- **D13 / gap:** **measure** (rule D: fMRIPrep's runs with FreeSurfer, planned on the lab's server); then rule A or C.

### PIPE-80 File names with a blank split nipype's command lines — (e)
- **What:** nipype `CommandLine` (ANTs, FSL, AFNI interfaces): some file names are written into the command line unquoted (the files inside ANTs' bracketed arguments: `ApplyTransforms`' `--transform [ f, 1 ]` and `--output`, `Registration`'s `--metric`, `--masks`, `--initial-moving-transform` and `--output`, `N4BiasFieldCorrection`'s and `DenoiseImage`'s `[ out, extra ]`; `ApplyTransforms`' `--transform f`, `MultiImageMaths`' operands, `TOPUP`'s `--datain` file), and the line runs through the shell, so a file name with a blank is split into several words (one with a quote breaks the line); `BET` makes its input's name relative after quoting it: the program gets other file names and fails.
- **Evidence:** verified (antsApplyTransforms below a folder named `a b`); validated (`tests/python/test_nipype_paths.py`, the golden cases below `a b/`, the field maps' command-line checks re-run); [confounds-workflow.md](confounds-workflow.md).
- **fMRIPrep:** none on the oracle runs (no blank in their paths); a dataset, working directory or output folder whose path holds a blank or a quote makes fMRIPrep's ANTs, TOPUP and BET nodes fail.
- **larmorx:** rule A: the program gets the quoted line's words, nipype's line kept as `command.txt` holds it; `reproduce` nipype's line and its failure; the notice in both modes where the two differ (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PIPE-81 A compound input gets the previous input's type — (e)
- **What:** nipype `nipypecli run`: `nipypecli run` gives an input of a compound trait (`traits.Either`) the argparse type of the input before it in name order, a variable left from the loop's previous iteration (CompCor's `num_components` reads text, so a number of components is refused; `save_pre_filter` and `save_metadata` read a float, so a file name or `True` is refused), and cannot build the parser of an interface whose first input is compound (`UnboundLocalError`: niworkflows' `TSV2JSON`) or that has a list of compound items (`AttributeError`: niworkflows' `DictMerge`, fMRIPrep's `FMRISummary`).
- **Evidence:** validated (`check_nipype_cli.py`: 226 of 226 cases against `nipypecli`, the 51 real calls included); [confounds-nipype-cli.md](confounds-nipype-cli.md).
- **fMRIPrep:** anyone running fMRIPrep's confounds nodes through nipype's command line (the 9 CompCor calls of the 51 real calls of three oracle runs refused).
- **larmorx:** rule A: a compound input read by its trait's alternatives, the first that takes it; every parser built; `reproduce` nipype's (the confounds' part, 2026-11-13).
- **D13 / gap:** done.

### PIPE-82 Texts read by the default value's type, not the trait — (e)
- **What:** nipype `nipypecli run`: `nipypecli run` reads an input's text by the type of its default value, not by its trait: a float input whose default is an integer reads only integers (CompCor's `high_pass_cutoff`, so fMRIPrep's own `128.0` is refused; `FramewiseDisplacement`'s `radius`), and the texts of a tuple (`aCompCorMasks`' `bold_zooms`, `RegridToZooms`' `zooms`, the plots' `figsize`), an optional dictionary or an enumeration's values that are not text (CompCor's `pre_filter False`, `GenerateSamplingReference`'s `xform_code`) reach the trait unconverted and are refused whatever is given; a list of booleans reads every text but the empty one as true.
- **Evidence:** validated (`check_nipype_cli.py`); [confounds-nipype-cli.md](confounds-nipype-cli.md).
- **fMRIPrep:** anyone running fMRIPrep's confounds nodes through nipype's command line (the 3 `fdisp` and 3 `acc_masks` calls of the 51 real calls refused).
- **larmorx:** rule A: each text read by its trait (a float as a float, a tuple as a Python literal, a dictionary as JSON, an enumeration's value by its text, a boolean from `True`/`1` or `False`/`0`); `reproduce` nipype's (the confounds' part, 2026-11-13).
- **D13 / gap:** done.

### PIPE-83 The command line's limits: flags that stay true, greedy positionals — (e)
- **What:** nipype `nipypecli run`: a boolean input whose default is true is a `store_true` flag, which cannot be turned off (`ComputeDVARS`' `remove_zerovariance` and `save_std`, `IntraModalMerge`'s `hmc`), and two variable-length positional inputs are split by argparse's greedy matching (niworkflows' `SignalExtraction` given fMRIPrep's five labels and five files takes nine values as labels: `ValueError: Number of masks must match number of labels`).
- **Evidence:** validated (`check_nipype_cli.py`); [confounds-nipype-cli.md](confounds-nipype-cli.md).
- **fMRIPrep:** anyone running these interfaces through nipype's command line.
- **larmorx:** rule C: kept (nipype's design), the same in both modes; no switch (the confounds' part, 2026-11-13).
- **D13 / gap:** kept (rule C), no switch; no gap.

### SCI-01 `map_coordinates` reads outside its array — (a)
- **What:** coordinates go through `(npy_intp)floor(cc)`, undefined for NaN and beyond ±2^63; on
  x86-64 the start index wraps, the edge test is skipped, and SciPy reads memory outside its
  array (a 1D float64 array at coordinate 1e20, order 3: one element before the buffer).
- **Evidence:** read: `scipy/ndimage/src/ni_interpolation.c:466-588` (v1.15.2); verified.
- **fMRIPrep:** none (displacement-field NaNs are replaced before interpolation).
- **larmorx:** NaN where SciPy would read outside (expected divergence
  `ndimage/overflowing-coordinates`).
- **D13 / gap:** never reproduced. No gap.

### SCI-02 Undefined conversions answered as x86-64 does — (a)
- **What:** where SciPy stays inside its array, NaN coordinates and NaN results converted to an
  integer output follow x86-64's `cvttsd2si`: 0 for int8, int16 and unsigned types,
  `INT32_MIN` for int32, `INT64_MIN` for int64.
- **Evidence:** read; verified.
- **fMRIPrep:** none.
- **larmorx:** corrected by default (`upstream_defects`, 2026-10-12), as decided with ANTS-06: NaN results become 0 in signed integer
  outputs, and a `cval` that an integer input type cannot hold is clamped (NaN to 0), with a
  warning that counts them (`larmorx_interp::ndimage`); `reproduce` gives x86-64's answers on
  every platform.
- **D13 / gap:** done. No gap.

### SCI-03 `reflect` splines do not interpolate on short axes — (c)
- **What:** with `reflect` or `grid-mirror`, `map_coordinates` at integer coordinates misses
  the samples on short axes: on a 6 × 5 × 4 array of values around 10, by up to 2.5e-6 (order
  2), 1.4e-4 (3), 2.1e-3 (4) and 1.0e-2 (5); every other mode returns the samples to 1e-14.
- **Evidence:** verified in SciPy 1.15 ([scipy-ndimage.md](scipy-ndimage.md)).
- **fMRIPrep:** none (`grid-constant`).
- **larmorx:** corrected by default (2026-10-11 to 2026-10-28), `reproduce` giving SciPy's.
  **SciPy 1.18 fixed it** (`ni_splines.c`: the sum in a variable of its own, then
  `c[0] += sum·z/(1 − z^2n)`; the rounding of its scaling differs from larmorx's correction);
  larmorx follows SciPy 1.18.1 in both modes since 2026-10-29 and names nothing
  (`docs/findings/scipy-ndimage.md`, "SciPy 1.18.1"). Under SciPy 1.15 the resample-series
  cases the change reaches are expected divergences (`python_versions.CHANGES`).
- **D13 / gap:** done (fixed upstream).

### SCI-04 Fused multiply-adds on aarch64 — (d)
- **What:** SciPy's x86-64 wheels target baseline x86-64 and cannot fuse; on aarch64 GCC
  contracts `a*b + c` by default, so SciPy's results there can differ in the last bits.
- **Evidence:** read (build defaults); not verified on aarch64.
- **fMRIPrep:** ARM machines.
- **larmorx:** never contracts: SciPy's x86-64 bits everywhere.
- **D13 / gap:** not D13.

### SCI-05 `map_coordinates` gives a NaN coordinate a NaN read from memory never written (SciPy 1.15.3 and 1.18.1) — (b)
- **What:** `scipy.ndimage.map_coordinates` with `mode="nearest"` and orders 2 to 5 on a NaN
  coordinate returns NaN in every run, but with another sign or payload from run to run on the
  same inputs (`7fc00000`, `ffd7ff97`, `fff7fff7`, `7ff8000000000000`, ...). **Cause** (read
  2026-10-30 from SciPy's source, `scipy/ndimage/src/ni_interpolation.c`, `NI_GeometricTransform`,
  the same code in 1.15.2 and 1.18.1): the filter's first index is `(npy_intp)floor(NaN) -
  order / 2`; x86-64 converts NaN to `INT64_MIN`, and for orders 2 to 5 subtracting 1 or 2
  overflows (undefined in C; it wraps to near `INT64_MAX`). The border test `start < 0 || start +
  order >= len` then fails (its sum overflows too), so the coefficients are read at the unchecked
  offset `stride × start`, which wraps to one or two strides before the array on each axis: memory
  the call never wrote. The NaN coordinate's spline weights are NaN, so the output is NaN whatever
  was read; when a value read is itself a NaN, its sign and payload pass into the product
  (`coeff *= weight`). Orders 0 and 1 subtract nothing and take the border path: they never vary.
- **Evidence:** measured (2026-10-29: the resample-series record's "originals' own step" detail of
  `ndimage/nearest-order5` differed between two runs); verified (2026-10-30,
  `validation/investigations/replica-side/sci05_probe.py`: the suite's `nearest-order<K>` inputs,
  each call 20 times in one process, three processes per environment of 1,296 calls each: SciPy
  1.15.3 2, 7 and 7 calls vary, SciPy 1.18.1 1, 2 and 1; always and only the output at the NaN
  coordinate, orders 2 to 5, NaN in every run, only its bits differing). The earlier "not in SciPy
  1.18.1" was two runs that happened to agree.
- **larmorx:** deterministic, bit for bit SciPy 1.18.1's elsewhere; the suites compare NaN values
  alike (`resample_series._bits`), so no comparison changes. The resample-series step (2026-10-30)
  digests the originals' outputs with NaN values counted alike and runs the shared releases' cases
  twice, reporting a comparison whose original varies between the two as varying, never as changed
  or identical (`parity.python_versions`, `STEP_PASSES`, `VARIES`).
- **D13 / gap:** class (b), never reproduced.
### SCI-06 Binary morphology with an origin before its structure — (a)
- **What:** SciPy `binary_erosion`, `binary_dilation`: an origin that puts the centre before the structure: a segmentation fault or memory's values.
- **Evidence:** verified (`probe_origin_crash.py`); [scipy-ndimage-filters.md](scipy-ndimage-filters.md).
- **fMRIPrep:** none.
- **larmorx:** rule B: `ValueError("invalid origin")` (never reproduced) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-07 The `reflect` filters read before the array — (a)
- **What:** SciPy n-dimensional filters: a coordinate two whole periods before an axis maps to index -1 (a footprint over eight times the axis).
- **Evidence:** read and verified; [scipy-ndimage-filters.md](scipy-ndimage-filters.md).
- **fMRIPrep:** none.
- **larmorx:** index 0, the reflection's value (never reproduced) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-08 The 1-D rank filter reads outside a short input — (a)
- **What:** SciPy `_rank_filter_1d`: a window much larger than the input, or a large `wrap` origin, reads before or after it.
- **Evidence:** read and verified (`check_ndimage.py`); [scipy-ndimage-filters.md](scipy-ndimage-filters.md).
- **fMRIPrep:** none.
- **larmorx:** the mode's extension (never reproduced) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-09 The 1-D rank filter ignores the footprint's holes — (c)
- **What:** SciPy `rank_filter`, `median_filter`, `percentile_filter`: on a 1-D input the running rank takes the footprint's whole window, its false elements included.
- **Evidence:** validated (`tests/python/test_fmap_defects.py`); [scipy-ndimage-filters.md](scipy-ndimage-filters.md).
- **fMRIPrep:** none (sdcflows' filters are 3-D).
- **larmorx:** rule A: the n-dimensional filter, with a warning; `reproduce` SciPy's (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-10 The binary propagation's `int8` mask — (c)
- **What:** SciPy binary morphology: more than one pass: the first reads the mask's truth, the later ones the mask cast to `int8` (0.5, 256 false).
- **Evidence:** validated (`tests/python/test_fmap_defects.py`); [scipy-ndimage-filters.md](scipy-ndimage-filters.md).
- **fMRIPrep:** none (sdcflows' masks are boolean).
- **larmorx:** rule A: the truth in every pass, with a warning; `reproduce` SciPy's (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-11 Binary iterations that never end — (a)
- **What:** SciPy binary morphology: until nothing changes, with a structure whose centre is false: two states alternate for ever.
- **Evidence:** verified; [scipy-ndimage-filters.md](scipy-ndimage-filters.md).
- **fMRIPrep:** none.
- **larmorx:** rule B: `RuntimeError` when a state repeats (never reproduced) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-12 Non-flat structures added in the element type — (c?)
- **What:** SciPy grey morphology: the structure's values added in the input's type (a `uint8` dilation wraps), the running result in double.
- **Evidence:** verified (`probe_int_casts.py`); [scipy-ndimage-filters.md](scipy-ndimage-filters.md).
- **fMRIPrep:** none (float images).
- **larmorx:** rule C: kept (SciPy's definition) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-13 `watershed_ift` links elements across the edges — (c)
- **What:** SciPy `watershed_ift`: neighbours by C-order offsets checked only against the size: the last element of a row neighbours the first of the next.
- **Evidence:** validated (600 cases, `check_epi_mask.py`; `measure_watershed_masks.py`); [scipy-ndimage-filters.md](scipy-ndimage-filters.md).
- **fMRIPrep:** none (sdcflows' `epi_mask` only).
- **larmorx:** rule A, measured (rule D): corrected by default, `reproduce` SciPy's; `epi_mask`'s masks better on 3 of 4 oracle references against fMRIPrep's own BOLD masks, the same on 1 (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-14 `watershed_ift` leaves an element alone in its queue — (c)
- **What:** SciPy `watershed_ift`: an element alone in its queue is not taken out when its cost drops: queues join, elements are never processed or processed at the wrong level.
- **Evidence:** validated (`probe_watershed_queue.py`: 37 of 20,000 1-D cases); [scipy-ndimage-filters.md](scipy-ndimage-filters.md).
- **fMRIPrep:** none (sdcflows' `epi_mask` only).
- **larmorx:** rule A (with SCI-13's measurement): corrected by default, `reproduce` SciPy's (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-15 `watershed_ift`'s 32-bit markers — (c)
- **What:** SciPy `watershed_ift`: markers and labels read as C `int`s: `2**32 + 5` is 5.
- **Evidence:** validated (`check_epi_mask.py`); [scipy-ndimage-filters.md](scipy-ndimage-filters.md).
- **fMRIPrep:** none.
- **larmorx:** rule A: 64 bits; `reproduce` SciPy's (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-16 `watershed_ift`'s 32-bit byte offsets — (a)
- **What:** SciPy `watershed_ift`: above 2 GiB of input or output it reads and writes outside its arrays.
- **Evidence:** read; [scipy-ndimage-filters.md](scipy-ndimage-filters.md).
- **fMRIPrep:** none.
- **larmorx:** 64-bit offsets in both modes, with a warning (never reproduced) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-17 SciPy 1.15's short-input 1-D rank filter returns zeros — (c)
- **What:** SciPy 1.15 `_rank_filter_1d`: an input shorter than half the footprint returns before writing (gh-23293).
- **Evidence:** verified (SciPy 1.15.3, 30 of 30 cases); [scipy-ndimage-filters.md](scipy-ndimage-filters.md).
- **fMRIPrep:** none.
- **larmorx:** fixed in SciPy 1.18, which larmorx follows in both modes (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-18 SciPy 1.18's `inv` returns the LU factors when the norm overflows — (c)
- **What:** SciPy 1.18.1 `scipy.linalg.inv`: for a general matrix whose norm (SciPy's `norm1_`) overflows, LAPACK `dgecon` returns `info = -5` without an estimate, `getri` is skipped and SciPy returns the LU factors as the inverse, with no error or warning.
- **Evidence:** validated (`check_scipy_inv.py`, the "norm overflow" case, both environments); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (an image affine's entries are far from 1e308).
- **larmorx:** rule A: the inverse (`getri`, SciPy 1.15's result), with a notice; `reproduce` the LU factors (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-19 SciPy 1.18's `inv` passes the infinity norm to `gecon` as the 1-norm — (f)
- **What:** SciPy 1.18.1 `scipy.linalg.inv`: the general path's `norm1_` sums the rows of its column-major copy (the infinity norm) and `dgecon` combines it with its 1-norm estimate of the inverse: the `LinAlgWarning`'s test `rcond < eps` and the `rcond` it prints use a mixed estimate (within a factor 4 of the 1-norm's for 4 x 4; the symmetric path's norm is right).
- **Evidence:** read and measured (`check_scipy_inv.py`: every non-diagonal `rcond` = SciPy's LAPACK estimate on the same factors; `probe_sci19_norm.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (only the warning; the inverse is unchanged).
- **larmorx:** kept in both modes, documented (a message: near the threshold the 1-norm would warn about 10,234 of 20,000 matrices instead of 10,249, `probe_sci19_norm.py`; no inverse changes) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-20 SciPy 1.18's diagonal `inv` prints the condition number as `rcond` — (f)
- **What:** SciPy 1.18.1 `scipy.linalg.inv`: for a diagonal matrix the warning's test `max(abs(a)) · max(abs(1/a)) > 1/eps` is right, but the value printed as "rcond" is that product, the condition number ("rcond = 2e+17").
- **Evidence:** validated (`check_scipy_inv.py`, `tests/python/test_regrid_scipy_inv.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (a message).
- **larmorx:** kept in both modes (SciPy's text) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-21 The 1-D rank filters write the input's type into an output of another type — (a)
- **What:** SciPy `rank_filter`, `median_filter`, `percentile_filter` (`_rank_filter_1d`): for a float32, float64 or int64 1-D input SciPy hands its C++ the output array itself, which writes the input's type into it: an output of another type or byte order gets the bytes reinterpreted (`output=np.float32` of a float64 input, `">f8"`, an int16 array), past its end when its items are smaller (the heap corrupted: a crash at exit, or a hang).
- **Evidence:** validated (`check_ndimage.py --sections arguments`: 36 cases, each SciPy call in a process of its own, both modes, both environments; SciPy's process after the write is random: it crashes before or after printing, or hangs (15 of 36 calls had more than one outcome in 10 processes per environment, `relay24/probe_sci21.py`), its printed bytes never differed, so each call is one case whatever its processes did); [scipy-ndimage-filters.md](scipy-ndimage-filters.md); upstream: a report drafted (with SCI-22 and SCI-23), [scipy-rank-filter-1d-output-type.md](../upstream-reports/scipy-rank-filter-1d-output-type.md) (not yet filed).
- **fMRIPrep:** none (sdcflows' and niworkflows' median filters are 3-D).
- **larmorx:** rule A: the values cast into the output (SciPy's own handling of every other input type), with a notice; `reproduce` SciPy's bytes where they are the output's own (never past its end; the notice gives the count) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-22 The 1-D rank filters refuse big-endian floats and `longlong` — (c)
- **What:** SciPy `rank_filter`, `median_filter`, `percentile_filter` (`_rank_filter_1d`): the type dispatch compares dtypes by equality with native ones: `>f4`/`>f8` inputs raise `RuntimeError("Unsupported array type")`, numpy's `longlong` (another type number than `int64` on Linux and macOS) and, where it has 8 bytes (Windows, macOS on Apple silicon), numpy's long double (equal to float64, another type number) the C++'s `TypeError("Unsupported array type")`; the n-dimensional filters take both.
- **Evidence:** validated (`check_ndimage.py --sections arguments`, both modes, both environments); [scipy-ndimage-filters.md](scipy-ndimage-filters.md); upstream: in SCI-21's report, [scipy-rank-filter-1d-output-type.md](../upstream-reports/scipy-rank-filter-1d-output-type.md) (not yet filed).; the 8-byte long double (Windows, macOS on Apple silicon): SciPy 1.18.1's `_rank_filter_1d.cpp` switches on the type number (`NPY_FLOAT`, `NPY_DOUBLE`, `NPY_INT64`), checked by larmorx's tests on those CI platforms (2026-11-10)
- **fMRIPrep:** none.
- **larmorx:** rule A: filtered (the native copy's result), with a notice; `reproduce` SciPy's errors (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-23 The 1-D rank filters leave numpy's write-back copy unresolved — (f)
- **What:** SciPy `rank_filter`, `median_filter`, `percentile_filter` (`_rank_filter_1d`): into a non-contiguous output of the input's type the C++ writes into numpy's `WRITEBACKIFCOPY` copy and drops it without resolving it: numpy writes it back and warns (`RuntimeWarning: WRITEBACKIFCOPY detected in clearing of array. ...`; numpy 2.3: `in array_dealloc.`).
- **Evidence:** validated (`check_ndimage.py --sections arguments`, both modes, both environments); [scipy-ndimage-filters.md](scipy-ndimage-filters.md); upstream: in SCI-21's report, [scipy-rank-filter-1d-output-type.md](../upstream-reports/scipy-rank-filter-1d-output-type.md) (not yet filed); SciPy's #25646 (the write-back of three `nd_image.c` functions) does not cover `_rank_filter_1d.cpp`.
- **fMRIPrep:** none (a warning).
- **larmorx:** rule A (the values are right; the warning reports SciPy's mistake): no warning by default; `reproduce` numpy's warning, its text by the running numpy's release (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-24 SciPy 1.15.3's 1-D rank filter returns with an error set — (f)
- **What:** SciPy 1.15.3 `_rank_filter_1d`: an error its C++ raises (a `longlong` input, a `cval` its type cannot take) is left set while it returns `None`: CPython raises `SystemError: <built-in function rank_filter> returned a result with an exception set`.
- **Evidence:** verified (SciPy 1.15.3, `check_ndimage.py --sections arguments`: 6 cases); [scipy-ndimage-filters.md](scipy-ndimage-filters.md).
- **fMRIPrep:** none.
- **larmorx:** fixed in SciPy 1.18.1 (it checks `PyErr_Occurred`), whose error larmorx gives in both modes (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-25 An iterated binary erosion into a float output erodes outside the mask — (a)
- **What:** SciPy `binary_erosion`, `binary_closing` (`NI_BinaryErosion2`): for more than one pass with the structure's centre true and no `brute_force`, the later passes mark each element outside the mask by the first byte of its output element (restored at the end), which is 0 for both 0.0 and 1.0 in a float32 or float64 output array: those elements are eroded (`binary_erosion(ones(5), iterations=4, mask=[1, 1, 1, 0, 0], output=zeros(5))` gives `[0, 0, 0, 0, 1]`, a bool output `[0, 0, 0, 1, 1]`).
- **Evidence:** validated (`relay22/morph_cases.py`'s SCI-25 family: 600 of 2,520 float results differ from SciPy's bool result; `reproduce` = SciPy in 2,880 of 2,880, both environments); [scipy-ndimage-filters.md](scipy-ndimage-filters.md); upstream: a report drafted, [scipy-binary-erosion-float-output-mask.md](../upstream-reports/scipy-binary-erosion-float-output-mask.md) (not yet filed).
- **fMRIPrep:** none (sdcflows' and niworkflows' binary morphology writes bool results).
- **larmorx:** rule A: the outside elements kept (every other output type's result), with a notice when SciPy's differs; `reproduce` SciPy's (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-26 The iterated binary erosion leaves numpy's write-back copy unresolved — (f)
- **What:** SciPy `binary_erosion`, `binary_dilation`, `binary_opening`, `binary_closing`, `binary_propagation`, `binary_fill_holes` (`Py_BinaryErosion2`): the propagation strategy's second C call takes the output through `NI_ObjectToInputOutputArray` and never resolves its write-back copy: into a byte-swapped or misaligned output array numpy warns when the copy is freed (`RuntimeWarning: WRITEBACKIFCOPY detected in clearing of array. ...`; numpy 2.3: `in array_dealloc.`) and writes it back.
- **Evidence:** validated (`check_ndimage.py --sections arguments`, 13 cases, both modes, both environments); [scipy-ndimage-filters.md](scipy-ndimage-filters.md); upstream: fixed on SciPy's main by #25646 (2026-08-16, milestone 2.0.0; issue #25641), after 1.18.1: "fixed upstream and followed" when larmorx follows that release.
- **fMRIPrep:** none (a warning).
- **larmorx:** rule A (the values are right): no warning by default; `reproduce` numpy's warning, its text by the running numpy's release (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-27 `label` refuses big-endian arrays — (c)
- **What:** SciPy `label` (`_ni_label._label`): Cython's typed buffers refuse a byte-swapped input or output (`ValueError: Big-endian buffer not supported on little-endian compiler`, also for `output=">i4"`), which every other function of `ndimage` takes (a big-endian NIfTI file's data are such an array).
- **Evidence:** validated (`check_ndimage.py --sections arguments`, 5 cases, both modes, both environments); [scipy-ndimage-filters.md](scipy-ndimage-filters.md).
- **fMRIPrep:** none.
- **larmorx:** rule A: labelled as the native copy (the labels written into a big-endian output), with a notice; `reproduce` SciPy's error (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-28 `label` writes into a read-only output array — (f)
- **What:** SciPy `label` (`_ni_label._label`): the labels are written through the output's data pointer whatever its flags.
- **Evidence:** validated (`check_ndimage.py --sections arguments`, both modes, both environments); [scipy-ndimage-filters.md](scipy-ndimage-filters.md).
- **fMRIPrep:** none.
- **larmorx:** rule B: `ValueError("output array is read-only. ...")` (SciPy's message for its other functions); `reproduce` writes them as SciPy (numpy's flag lifted for the write where numpy allows it; memory numpy does not own as writeable is never written) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-29 `label` writes label bytes into a bool output — (a)
- **What:** SciPy `label` (`_ni_label._label`): a bool output is viewed as `uint8` and its overflow check passes up to 255, so labels above 1 are written as their bytes: a `bool` array holding 2, 3, ... (beyond 255 working labels SciPy retries and refuses, as for any type the labels do not fit).
- **Evidence:** validated (`check_ndimage.py --sections arguments`: 37 cases, both modes, both environments); [scipy-ndimage-filters.md](scipy-ndimage-filters.md); upstream: SciPy's open issue #24502 (its PR #24579 closed unmerged); a comment drafted, [scipy-label-bool-output.md](../upstream-reports/scipy-label-bool-output.md) (not yet posted).
- **fMRIPrep:** none.
- **larmorx:** rule A: labels above 1 refused as labels that do not fit (`insufficient bit-depth in requested output type`), with a notice; `reproduce` SciPy's bytes (its working labels counted as `_ni_label` counts them) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-30 The sums per label fail on a 0-d index or an empty input — (f)
- **What:** SciPy `sum_labels`, `sum`, `center_of_mass` (`_stats`): with a 0-d index array SciPy indexes its sums with it (a numpy scalar) and assigns into it (`TypeError: 'numpy.int64' object does not support item assignment`); an empty input with a sequence index fails in `labels.min()` (`ValueError: zero-size array to reduction operation minimum which has no identity`) or, for `uint64` labels, in numpy's `IndexError`.
- **Evidence:** validated (`check_ndimage.py --sections arguments`: 12 cases, both modes, both environments); [scipy-ndimage-filters.md](scipy-ndimage-filters.md).
- **fMRIPrep:** none.
- **larmorx:** rule A: the 0-d index's one sum as a scalar, the empty input's zero counts and sums of the index's shape, with a notice (one per `center_of_mass` call); `reproduce` SciPy's errors (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-31 The iterated binary morphology overwrites the caller's `int8` mask — (a)
- **What:** SciPy `binary_erosion`, `binary_dilation`, `binary_opening`, `binary_closing`, `binary_propagation` (`NI_BinaryErosion2`): the propagation strategy (iterations other than 1, the structure's centre true, no `brute_force`) casts the mask with `np.asarray(mask, dtype=np.int8)`, which returns the caller's own `int8` array, and uses it as its scratch: the mask is left `-1` where it was true and the first pass's output (its first byte) where it was false; `binary_closing`'s erosion then reads the overwritten mask, so its result differs (456 of 589 closings with an `int8` mask and more than one pass).
- **Evidence:** validated (`relay27/probe_sci31.py`: SciPy 1.18.1 and 1.15.3, 3,000 calls of the five functions, `reproduce` = SciPy in result and mask afterwards; `test_sci31_the_callers_int8_mask`; the permanent case `binary-erosion-int8-mask-overwritten`); [scipy-ndimage-filters.md](scipy-ndimage-filters.md).
- **fMRIPrep:** none (sdcflows' and niworkflows' masks are boolean).
- **larmorx:** rule A: the caller's mask left as given, with a notice; `reproduce` writes SciPy's values into it (a read-only one where numpy lets its flag be lifted) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-32 The dilation's propagation strategy with an origin reads and writes outside its arrays — (a)
- **What:** SciPy `binary_dilation`, `binary_propagation`, `binary_fill_holes`, the dilations of `binary_opening` and `binary_closing` (`NI_BinaryErosion2`): with a valid non-zero origin and the propagation strategy (iterations other than 1, no `brute_force`) the result sometimes differs from SciPy's own brute force, and the process sometimes dies (heap corruption: `malloc(): unsorted double linked list corrupted`, aborts and segmentation faults, at the call or at exit); a zero origin, the brute force and the erosion are unaffected.
- **Evidence:** measured (`relay27/probe_sci32.py`, one process per case: of 120 dilations with an origin 1 differed from the brute force, of 120 propagations 1 differed and 2 died, every larmorx result = the brute force; none with a zero origin); [scipy-ndimage-filters.md](scipy-ndimage-filters.md).
- **fMRIPrep:** none (sdcflows' and niworkflows' binary morphology has no origin).
- **larmorx:** the brute force's result in both modes (memory is never reproduced) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SCI-41 SciPy 1.15 solves a singular diagonal system silently — (c)
- **What:** SciPy `linalg.solve` (nitime's AR(1) in nipype's DVARS): SciPy 1.15 solves a diagonal system (every 1 × 1 one) by dividing, so a singular one gives inf or NaN with `RuntimeWarning`s only (its general path raises `LinAlgError: Matrix is singular.`), and checks only the matrix for infinities and NaNs, not the right-hand side; SciPy 1.18 raises `LinAlgError: A singular matrix detected.` and checks both.
- **Evidence:** validated (`check_dvars.py` in both SciPy releases); [confounds-dvars.md](confounds-dvars.md).
- **fMRIPrep:** none (a finite `r0` bounds `r1` in DVARS; the zero case is PIPE-50's).
- **larmorx:** rule B: DVARS takes SciPy 1.18's checks with every release; `_core.scipy_solve_1x1` gives each release's exact behaviour (the confounds' part, 2026-11-11).
- **D13 / gap:** done.

### NP-01 numpy's matrices depend on the CPU — (d)
- **What:** numpy's 4×4 products and inverses run in BLAS and LAPACK kernels chosen at run time:
  OpenBLAS's Haswell, SkylakeX, SandyBridge, Nehalem or Prescott kernels on x86-64, others on
  ARM, Accelerate on macOS. Without FMA, products of random affines differ from Haswell's in
  98.7 % of cases; inverses of affines in 18.5 % under SandyBridge; CI saw 1-112 ulp between
  platforms.
- **Evidence:** verified ([numpy-blas.md](numpy-blas.md)).
- **fMRIPrep:** its last bits depend on the machine.
- **larmorx:** OpenBLAS's Haswell order on every platform (`larmorx_transform::openblas`).
- **D13 / gap:** not D13.

### NP-02 Axis choice at exactly 45° — (d)
- **What:** nibabel's `io_orientation` decides axes from `np.linalg.svd`; for grids rotated by
  exactly 45° the cosines tie and the choice follows the SVD's rounding, which is
  platform-dependent.
- **Evidence:** validated (`orientation/45-degrees`).
- **fMRIPrep:** none.
- **larmorx:** vnl's LINPACK SVD; nibabel's choice on 4,300 of 4,800 such grids (expected
  divergence). Since 2026-11-08 `lx.sdcflows` decides orientations with
  `larmorx.io.nibabel_header.io_orientation`, numpy's own SVD replicated (`larmorx_transform::numpy_linalg`:
  LAPACK 3.12.1 or 3.12.0 on OpenBLAS's Haswell kernels), so it makes nibabel's choice at a tie as
  numpy makes it on x86-64 Linux, on every platform ([sdcflows-fieldmap.md](sdcflows-fieldmap.md));
  the resampler's `lx.transforms.ensure_positive_cosines` keeps vnl's (a follow-up in
  [next-steps](../next-steps.md)).
- **D13 / gap:** not D13.

### NP-03 numpy's float32 `log` depends on the CPU and is not correctly rounded — (d)
- **What:** on x86-64 CPUs with AVX2 and FMA3 or AVX-512, numpy's float32 `log` is numpy's own
  kernel, which is not correctly rounded: 10,947,841 of the 201,326,593 floats in [1, 2^24] get a
  result up to 3 units in the last place from the exact value (78.4 million of all positive
  floats, up to 4); on other CPUs it is the C library's `logf`. tedana's `t2smap` takes it for its
  log-linear T2* and S0 fit (the logarithm of the float32 data plus 1), so its maps' last bits, and
  the curve fit started from them, depend on the CPU.
- **Evidence:** validated: `larmorx_core::math::logf_numpy` gives numpy's float32 `log` on all 2^32
  inputs, its AVX-512 and AVX2/FMA3 paths, numpy 2.3.5 and 2.5.4
  (`validation/investigations/t2smap/numerics/`); the fix pass of the record
  [tedana-t2smap-replica](../validation/tedana-t2smap-replica.md).
- **fMRIPrep:** every multi-echo run's T2* and S0 maps (32,950 values of fMRIPrep's ds003592 call
  differ between the two functions, the curve fit's start included).
- **larmorx:** the t2smap replica (2026-11-08): the correctly rounded `logf` by default;
  `reproduce` numpy's kernel (`logf_numpy`, dispatched as numpy dispatches it, the same bits on
  every platform); NP-03 named exactly where a written value or printed line changes (the stages
  run again with the other function, writing nothing). Its clean-room original names nothing for
  it (`specs/t2smap.md` §15.2: the one-pass rule).
- **D13 / gap:** not D13 (class d); the switch and the notice are in place.

### NP-04 numpy's float64 `exp`, `log` and `power` on AVX-512 CPUs — (d)
- **What:** on x86-64 CPUs with AVX-512, numpy's float64 `exp` and `log` are numpy's own (SVML)
  kernels, which differ from the C library's (`exp` on 4.1 % of the arguments in [−800, 0],
  tedana's `exp(−TE/T2*)`; `log` on 0.10 % in [0, 10]); on other CPUs they are the C library's
  (glibc 2.35's: GLIBC-07). tedana's results differ between AVX2 and AVX-512 machines.
- **Evidence:** measured (`validation/investigations/t2smap/probes/simd_probe.py`; the record
  [tedana-t2smap-replica](../validation/tedana-t2smap-replica.md)'s spread: 22,899 values of
  fMRIPrep's ds003592 call differ with the AVX-512 kernels on, 8 of a synthetic curve-fit case, 0
  of the log-linear ones).
- **fMRIPrep:** multi-echo runs on AVX-512 machines (numpy chooses its kernels at run time).
- **larmorx:** the reference is the non-AVX-512 path (the t2smap part's decision D2, 2026-11-08):
  the replica's `reproduce` follows the C library's functions (`larmorx_core::math`'s
  `exp_glibc`, `log_glibc`), and its records run numpy with `NPY_DISABLE_CPU_FEATURES` naming the
  AVX-512 features; the AVX-512 kernels are not reproduced (the record measures their spread).
- **The confounds** (2026-11-12): numpy's float64 `power` (exponents other than -1, 0, 0.5, 1 and 2:
  niworkflows' `exponential_terms`) is SVML's on AVX-512 CPUs too, and differs from glibc's `pow` on
  3,669 of 140,011 cubes (2.6 %) and 2,730 to 3,376 of the other exponents; nipy's `exp` of the
  log-scales (FramewiseDisplacement's `NIPY` source, 12 or more values) likewise. Not followed: the
  default is the correctly rounded `pow`, `reproduce` glibc's (GLIBC-07); random testing compares
  powers above 2 only with numpy's AVX-512 kernels off ([confounds-model.md](confounds-model.md)).
  fMRIPrep's formula only squares (exact).
- **D13 / gap:** not D13 (class d); no switch (decided 2026-11-08).

### NP-09 numpy 2.5.4 crashes on AMD Zen 4/5 CPUs under the Haswell kernels — (a)
- **What:** numpy 2.5.4 (OpenBLAS 0.3.34's Haswell kernels on AMD Zen 4/5): OpenBLAS from 0.3.31 sets the products' depth block (`GEMM_Q`) to 512 for every core's table on AMD CPUs with an L2 of 1 MiB, an L3 a multiple of 32 MiB and AVX-512; with it the Haswell kernel's 12-column paths overflow their stack buffer on depth blocks above 298 steps: `a @ b` with about 25 rows or more and an inner dimension of 384 to 512, 700, 768, 1,024, ... crashes (SIGSEGV) or hangs, and so do LAPACK's blocked QR, LQ, bidiagonal and divide-and-conquer paths (numpy's `svd` and `qr` at CompCor's sizes); the results of that class that do not crash follow memory numpy never wrote (they change from run to run: 83 to 96 of 92 to 96 identical in four runs).
- **Evidence:** verified (`probe_haswell_crash.py`: 16 of 144 shapes crash at one thread, 14 at eight, none with the CPU's own core, none in numpy 2.3.5, none with `OPENBLAS_L2_SIZE=512`); every crash and hang of the checks in the predicted class; [confounds-blas.md](confounds-blas.md).
- **fMRIPrep:** none (fMRIPrep's image runs numpy 2.2.6 on OpenBLAS 0.3.30, without the block); a user of numpy 2.5.4 with `OPENBLAS_CORETYPE=Haswell` on such a CPU.
- **larmorx:** never reproduced (a crash): larmorx's depth block is 256, a real Haswell's and every oracle's (`gemm_q=512` exists for validation only); the confounds' numpy 2.5.4 checks and records run with `OPENBLAS_L2_SIZE=512`, which keeps 256; the suites report the class's tallies as values (the confounds' part, 2026-11-11).
- **D13 / gap:** never reproduced (a crash); no gap.

### NP-10 numpy's SVD and least squares of a matrix with an infinity hang or return garbage — (a)
- **What:** numpy 2.3.5 and 2.2.6 `svd`, `pinv`, `lstsq`: numpy's `svd` (so `pinv`, nipype's `fallback_svd` and SciPy's `Rotation.from_matrix`) and `lstsq` hand a matrix holding ±inf to LAPACK, whose scaling turns it into NaN: of 28 `svd` probe cases 7 hang (an infinite loop), 9 return infinite or NaN values without an error (most after three `DLASCL` "parameter number 5 had an illegal value" messages), 12 raise `LinAlgError`; of 40 `lstsq` cases 6 hang and 34 raise; numpy 2.5.4 raises `LinAlgError` on all 68 (numpy issue 32591).
- **Evidence:** verified (`probe_svd_inf.py`, `probe_lstsq_inf.py`); validated (`check_gesdd.py`, `check_gelsd.py`, `check_motion.py`); [confounds-blas.md](confounds-blas.md).
- **fMRIPrep:** none (fMRIPrep's series are finite, and CompCor zeroes non-finite voxels first).
- **larmorx:** rule B: numpy 2.5.4's `LinAlgError` for every release in both modes; the hang never reproduced, nor the garbage results (the same undefined input class) (the confounds' part, 2026-11-11).
- **D13 / gap:** never reproduced (a hang, and garbage from the same undefined input class); no gap.

### NIB-01 Compression decided by the file name — (e)
- **What:** nibabel 5.4 decides gzip from the name: a gzipped file named `.nii` fails, an
  uncompressed `.nii.gz` is not read.
- **Evidence:** validated (expected divergences in [nifti-io](../validation/nifti-io.md)).
- **fMRIPrep:** none.
- **larmorx:** decides from the content.
- **D13 / gap:** decided 2026-10-23 (decision log): larmorx's behaviour kept (the safer one). Was: **decide** (Decisions, item 5: no switch proposed).

### NIB-02 `vox_offset` 0 reads the header as data — (c)
- **What:** a single-file image with `vox_offset = 0` is read with the header bytes as voxel
  data.
- **Evidence:** validated (`malformed/vox-offset-zero.nii`).
- **fMRIPrep:** none.
- **larmorx:** refuses.
- **D13 / gap:** decided 2026-10-23 (decision log): larmorx's behaviour kept (the safer one). Was: **decide** (item 5).

### NIB-03 Complex data lose their imaginary part — (c)
- **What:** `get_fdata` on complex data silently drops the imaginary part.
- **Evidence:** validated.
- **fMRIPrep:** none.
- **larmorx:** raises.
- **D13 / gap:** decided 2026-10-23 (decision log): larmorx's behaviour kept (the safer one). Was: **decide** (item 5).

### NIB-04 qform precision depends on the platform — (d)
- **What:** nibabel computes the qform in `numpy.longdouble`: 80-bit on Linux x86-64 and on Intel
  macOS, IEEE quad precision (128-bit) on Linux aarch64, 64-bit on macOS on Apple silicon and on
  Windows (numpy's documentation of `numpy.longdouble`; the record measured Linux x86-64).
- **Evidence:** validated (within 1e-9 mm).
- **fMRIPrep:** none.
- **larmorx:** f64 everywhere (`lx.load`). `lx.io.load_nibabel` and `lx.io.nibabel_affine`
  (2026-11-08, for the ports of nibabel-based Python programs, `lx.sdcflows` first) compute it as
  nibabel does on x86-64 Linux, x87's extended precision emulated in exact rational arithmetic, so
  every platform gets Linux's bits; and `lx.io.save_nibabel` writes the slope and intercept nibabel
  computes there ([sdcflows-fieldmap.md](sdcflows-fieldmap.md)).
- **D13 / gap:** not D13.

### GLIBC-01 `exp`, `log`, `sin`, `cos` are not correctly rounded — (d)
- **What:** glibc 2.35 misrounds about 0.08 % of `exp`, 0.04 % of `log`, 0.2 % of `sin` and
  0.13 % of `cos` results; FFT twiddles through `sincos`: 1 of 2,048 at 1024 points. ITK calls
  them in Gaussian and windowed-sinc weights, Euler matrices, N4's FFT and kernel, and
  DenoiseImage's Bessel functions; macOS and Windows have their own libraries.
- **Evidence:** verified against mpmath ([platform-math.md](platform-math.md)).
- **fMRIPrep:** last bits of ANTs results, different on other platforms.
- **larmorx:** correctly rounded CORE-MATH ports (rule 5); `LD_PRELOAD` of
  `scripts/build_crmath_preload.sh` makes ANTs do the same for parity.
- **D13 / gap:** not D13.

### GLIBC-02 `expf`, `logf`, `powf` are not correctly rounded — (d)
- **What:** `expf` misrounds 170,648 of 4,278,190,080 finite floats (0.004 %), `logf` 416,908
  of 2,139,095,039 positive floats (0.019 %, among them the integers 1579, 3100, 4935, 12014,
  18627, 47539, 56198, 58259, 62326 and 64341), `powf` about 0.06 % of random inputs. One
  misrounded `logf` changes a whole N4 run, about as much as a different thread count.
- **Evidence:** verified on every float input ([platform-math.md](platform-math.md)).
- **fMRIPrep:** N4 (`logf` of every voxel, `expf`), DenoiseImage (`expf` per patch pair),
  ImageMath `^`.
- **larmorx:** correctly rounded (`larmorx_core::math::{expf, logf, powf}`).
  The mcflirt replica (`larmorx-nc`) carries glibc 2.35's FMA build of `sinf`, `cosf`,
  `sincosf` and `logf`, translated from Arm's Optimized Routines (MIT) and verified on all 2^32
  inputs (`crates-nc/larmorx-nc-core/tools/glibc-float-verify`), as FSL's Linux binaries call
  them (2026-10-24). Since 2026-11-04 that translation, with `expf`, `powf` and the double
  `exp`, `log` and `pow`, is `larmorx_core::math`'s (`sinf_glibc`, `cosf_glibc`, `sincosf_glibc`,
  `logf_glibc`, `expf_glibc`, `powf_glibc`, `exp_glibc`, `log_glibc`, `pow_glibc`; the user's
  decision of 2026-11-04): one copy, which the FSL and AFNI replicas re-export and the clean-room
  originals' `reproduce` may call, proved equal to glibc 2.35 itself bit for bit, NaN bits
  included, on all 2^32 inputs of each one-argument float function and on at least 10^9 sampled
  arguments of the others (`validation/investigations/glibc-maths/`); no replica's result moved.
- **D13 / gap:** not D13.

### GLIBC-03 `sinf`, `cosf` are not correctly rounded, and two builds differ — (d)
- **What:** over all 2^32 floats, glibc 2.35's `sinf` misrounds 29.4 million inputs and `cosf`
  28.2 million. glibc chooses between an FMA and an SSE2 build at load time, and they disagree
  on 12 `sinf` and 22 `cosf` inputs, so AFNI's weighted-sinc output can depend on the CPU.
- **Evidence:** verified on all 2^32 inputs of both functions (2026-10-10, with the
  verification tool of the 3dTshift replica).
- **fMRIPrep:** none (3dTshift's default interpolation is Fourier).
- **larmorx:** the 3dTshift original uses correctly rounded functions; the replica carries
  glibc's FMA build, the one this machine's AFNI runs: since 2026-10-29 from Arm's Optimized
  Routines v19.11 (MIT, the code glibc 2.35 ships), since 2026-11-04 as `larmorx_core::math`'s
  `sinf_glibc` and `cosf_glibc` (one copy for the AFNI and FSL replicas and `reproduce`; glibc's
  SSE2 build is `sinf_glibc_sse2` and `cosf_glibc_sse2`, proved equal to it with glibc's FMA
  build switched off, on all 2^32 inputs).
  `Euler3DTransform<float>` calls them too, under `antsApplyTransforms --float 1`; larmorx uses
  correctly rounded ports of CORE-MATH's `sinf` and `cosf` there (2026-10-11), and the CORE-MATH
  preload replaces glibc's `sinf`, `cosf` and `sincosf` ([ants-float.md](ants-float.md)).
  The mcflirt replica (`larmorx-nc`) carries glibc 2.35's FMA build of `sinf`, `cosf`,
  `sincosf` and `logf`, translated from Arm's Optimized Routines (MIT) and verified on all 2^32
  inputs (`crates-nc/larmorx-nc-core/tools/glibc-float-verify`), as FSL's Linux binaries call
  them (2026-10-24). glibc 2.35's `atanf` (fdlibm, no FMA build) is not correctly
  rounded on 21,089,462 of the 2^32 inputs (0.49 %), 7,060 with |x| ≤ 0.05; the replica carries it
  bit for bit (`atanf` on all 2^32 inputs, `atan2f` on 3 × 2^30 seeded pairs: 0 differences;
  2026-10-25), since 2026-11-04 as `larmorx_core::math`'s `atanf_glibc` and `atan2f_glibc`
  (fdlibm's, Sun's notice; one copy, which the replica core re-exports).
- **D13 / gap:** not D13.

### GLIBC-04 `pow` for SciPy's filter poles — (d)
- **What:** glibc 2.35's `pow` misrounds 5 of 12,012 powers of the six B-spline filter poles,
  all below 1e-100, where they cannot change a coefficient.
- **Evidence:** verified against exact rational arithmetic.
- **fMRIPrep:** none.
- **larmorx:** exact (`larmorx_core::math::powi`).
- **D13 / gap:** not D13.

### GLIBC-07 The double-precision `sin` ... `pow`, and `sincos` — (d)
- **What:** glibc 2.35's double `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `exp`, `log` and
  `pow` are not correctly rounded: on image intensities (2^26 random arguments each) one unit in
  the last place on `sin` 0.12 %, `cos` 0.085 %, `tan` 0.21 %, `asin` 0.16 % and `acos` 0.071 %
  (on [−1, 1]), `atan` 0.083 %, `exp` 0.076 %, `log` 0.021 %, `pow` 0.083 % of them; no result
  rounded to float differs. Nor is `sincos` (0.148 % of the angles on [−2π, 2π]), which `cexp`
  takes: FSL's Armadillo builds each Kiss FFT twiddle factor with it, so 80 of the transform
  lengths 1 to 256 hold a factor one unit away from the exact one. Each of the nine functions has
  an FMA build that glibc chooses at run time on x86-64 CPUs with FMA (every one since 2013, the
  oracle machines too), and the two builds differ from each other (0.04 to 0.07 % for `sin` and
  `cos`): FSL's own double results depend on the CPU; `sincos` has one build. "glibc's bits"
  means the FMA build's (the orchestrator's decision, 2026-11-03); the other build is a variant
  to note, not a target.
- **Evidence:** `validation/probes/glibc-double-maths` (glibc's functions called as black boxes;
  both builds' counts in its README); `validation/probes/fsl-avwutils-lib` ("The FFT": FSL's own
  factors given to the replica's engine reproduce Armadillo's transforms on every length 1 to
  256, 0 of 197,376 values differ, and the trial's case end to end); on a real image (fslmaths
  `-dt double` on FSL's mean of ds005040's BOLD series, the site's page): `sin` 211, `cos` 84,
  `tan` 313, `asin` 209, `acos` 20, `atan` 200 of 136,400 values one unit from FSL's; `exp` 110
  and `log` 15 values corrected by the default mode. `specs/glibc-dbl.md` §10 (2026-11-04): a
  black-box record of glibc's seven IBM functions (`validation/investigations/glibc-dbl/`: seeded
  families of arguments, 1,600 hashes over 6.7 × 10^9 results) and their shares differing from
  the correctly rounded value: `sin` 0.100 %, `cos` 0.092 %, `sincos` 0.108 % (sine) and 0.099 %
  (cosine), `tan` 0.188 %, `asin` 0.077 %, `acos` 0.053 %, `atan` 0.065 % over all families,
  0.12 to 0.25 % on uniform angles and on float values. `acos` measured again for FreeSurfer's
  `reproduce` (2026-11-18, `validation/investigations/glibc-acos/`: 9.6 × 10^9 arguments, uniform on
  [−1, 1), every binade, the subnormals, the neighbourhoods of 0, 0.5, 1 and the path limits, CORE-MATH's
  264,099 worst cases with their neighbours, special arguments): 4,364,142 results one unit from the
  correctly rounded value (0.0454 %; 0.0705 % of uniform arguments), random ones only from |x| about 2^-9
  up, hard cases at every scale down to 2^-55, none within 2^24 units of 0 or 1; special arguments and NaN
  bits equal; glibc's build without FMA differs from its FMA build (206,113 and 281,374 arguments of the
  7.4 × 10^8 neighbours differ from the correctly rounded value in only one of the two).
- **fMRIPrep:** none (its fslmaths calls compute in float; its `-s` convolves by separable sums).
- **larmorx:** correctly rounded by default (`larmorx_core::math`; CORE-MATH's `tan` ported
  2026-11-03); in fslmaths' replica `reproduce` gives glibc's bits for `exp`, `log` and `pow`
  (Arm's Optimized Routines, the code glibc ships; since 2026-11-04 one translation,
  `larmorx_core::math`'s `exp_glibc`, `log_glibc` and `pow_glibc`, which the replica core
  re-exports), named where they change a voxel; the six IBM functions and `sincos` (LGPL, never
  copied or translated) are correctly rounded in both modes today: the record's `fn/double-tan`
  and random testing's permanent case `fft-twiddles-glibc-sincos` are expected divergences.
  **Decided by the user (2026-11-04, decision log "GLIBC-07's tables"):** `sin`, `cos` and
  `sincos` get glibc's bits for `reproduce` by the `cbrtf` route. `specs/glibc-dbl.md` (written
  2026-11-04) gives the method as mathematics, proved by a model written from its text alone on
  all 3.2 × 10^9 arguments of the record and every special argument, NaN bits included; its
  table of sines and cosines of N/128 comes from the table's definition, which gives 422 of
  glibc's 440 numbers: the 18 others changed no result on 1.9 × 10^10 arguments per function
  (about one result in 10^16 of those that read them could differ; none is known), and no
  number from glibc's code enters larmorx. `tan`, `asin`, `acos` and `atan` stay correctly
  rounded in `reproduce` too: their tables in glibc are searched points and fitted polynomials
  (about 4,000 numbers) that no definition reproduces, and they reach only fslmaths' double
  `-tan`, `-asin`, `-acos` and `-atan`.
  **The glibc maths part, second half (2026-11-04):** `sin_glibc`, `cos_glibc` and
  `sincos_glibc` in `larmorx_core::math`, written by a clean-room implementer from
  `specs/glibc-dbl.md` alone (and the build without FMA, `sin_glibc_sse2`, `cos_glibc_sse2`):
  768 of 768 blocks and 184 of 184 special arguments of the black-box record per function, and
  11,811,160,064 fresh arguments per function against the system's glibc (5,905,580,032 for its
  build without FMA), 0 differ; 1.6 to 2.9 times CORE-MATH's time, as fast as glibc or faster
  (`validation/investigations/cleanroom-glibc-dbl/`). One choice per call,
  `larmorx_core::math::Libm` (correctly rounded, or glibc's with `reproduce`), in every
  clean-room original whose spec names glibc's functions: fslmaths (the double functions, the
  kernels, `-dog_edge`, `-bptf`, `-tfce`/`-tfceS`, `-roc`), fslstats (`-e`, `-E`), FLIRT and its
  programs (the rotations' `sinf`/`cosf`, the decomposition's `atan2f`, the blurs' `exp`, the
  sinc kernel, the mutual information's `logf`; avscale, makerot, `convert_xfm -fixscaleskew`),
  mcflirt's mutual-information costs, FAST, topup's smoothing, bet2's powers, betsurf's blurring
  and 3dTshift's `-wsinc5`/`-wsinc9`. In `reproduce`, FAST's three fMRIPrep calls and every
  single-channel case give FSL's values bit for bit (Dice 0.998 to 0.99998 before), and 41 FLIRT
  cases FSL's bytes (the default 12-dof registration and the windowed sinc among them;
  fMRIPrep's three boundary-based calls 0.0065, 0.0002 and under 0.00001 mm from FSL's); a few
  fits moved the other way within their thresholds, by their own sensitivity to the last bits
  (`bbr/default` 0.020 to 0.069 mm, threshold 0.1). Named in both modes exactly where a value
  differs: fslmaths' voxelwise functions, fslstats, avscale, makerot, `convert_xfm
  -fixscaleskew` and 3dTshift; the iterative programs and fslmaths' filters name nothing (the
  user's decision of 2026-11-04, decision log). Not wired: `tan`, `asin`, `acos`, `atan`
  (decided), fslmaths' `-ztop`/`-ptoz`, and mcflirt's and topup's rotations (their specs name
  no glibc function).
- **tedana's `t2smap`** (the replica, 2026-11-08): numpy's float64 `exp` and `log` are the C
  library's on x86-64 CPUs without AVX-512 (numpy's wheels bind glibc's `exp@GLIBC_2.2.5` and
  `log@GLIBC_2.2.5`; numpy's `log` of a negative number gives C's +NaN; on AVX-512 CPUs NP-04), and
  SciPy's curve fit raises its residuals' powers with C's `pow`: tedana takes them for its S0 (the
  exponential of the log-linear intercept), the curve fit's model, the T2* floor, the RMSE and the
  combination's weights. The replica's default uses the correctly rounded functions, `reproduce`
  glibc 2.35's (`exp_glibc`, `log_glibc`), and names GLIBC-07 exactly where a written value or
  printed line changes (the stages run again with the other functions, writing nothing): 810
  values of fMRIPrep's ds003592 call. Its clean-room original names it in one pass, only where a
  written log-linear S0 would differ (`specs/t2smap.md` §15.2, the orchestrator's decision of
  2026-11-08 after the user's of 2026-11-04).
- **The confounds** (2026-11-12): numpy's float64 `cos` in nipype's cosine basis (`_cosine_drift`,
  the CompCor pre-filter) is glibc's: the default's correctly rounded `cos` changes the basis' last
  bits in 81 of fMRIPrep's 108 real CompCor nodes, which flips the sign of 88 component columns in
  20 nodes' components files (an SVD vector's sign follows those bits; the 10-decimal magnitudes are
  the same) and moves 44 columns by one unit in the 10th decimal; the pre-filter files and metadata
  never change, and a model fitted with a column or its negative removes the same signal: an
  expected difference, shown on the site with its reason; `reproduce` (`cos_glibc`) gives fMRIPrep's
  bytes ([confounds-compcor.md](confounds-compcor.md)). nipy's `sin` and `cos` (the `NIPY` motion
  source), niworkflows' powers (`pow`) and the log-scales' `exp` the same way, named exactly per row
  or file. SciPy's `Rotation.as_euler` (fMRIPrep's `rot_*` columns) takes C's `atan2` and `hypot`:
  larmorx's are correctly rounded in both modes (decision D4, as `atan`), so under `reproduce` 15 of
  the 22,293 rotation cells of the 36 real files (12 files) differ by glibc's `atan2`, none by
  `hypot` (glibc 2.35's `hypot` is not correctly rounded on about 0.6 % of unit-quaternion-like
  pairs; CORE-MATH's `cr_hypot` is in `larmorx_core::math`): a clean-room `atan2_glibc` from a
  behaviour spec makes `reproduce` exact there (next-steps); `hypot` needs none
  ([confounds-motion.md](confounds-motion.md)).
- **D13 / gap:** **reproduce** for the replicas' `sin`, `cos` and `sincos` (step (b), the first
  relay of the BET part: fslmaths' replica's double `-sin` and `-cos` and its FFT's twiddle
  factors on `larmorx_core::math`'s `sin_glibc`, `cos_glibc`, `sincos_glibc`). None for the
  clean-room originals; none for `tan`, `asin`, `acos` and `atan` (decided: correctly rounded in
  both modes); **reproduce** for `atan2` in SciPy's `as_euler` (the confounds' motion parameters,
  until a clean-room `atan2_glibc`).

### ANTSPY-01 `ants.apply_transforms` inverts unasked — (c?)
- **What:** when given exactly two transforms, the first a `.mat` and the second not,
  `whichtoinvert` defaults to `(True, False)`: the affine is inverted without being asked.
- **Evidence:** read: `ants/registration/apply_transforms.py` (ANTsPy 0.6.3).
- **fMRIPrep:** none (fMRIPrep does not use ANTsPy).
- **larmorx:** `lx.ants.apply_transforms` inverts nothing unless asked.
- **D13 / gap:** no larmorx code. No gap.

### ANTSPY-02 `ants.create_ants_transform` rounds to float32 — (c)
- **What:** parameters are rounded to float32 even with `precision="double"` (an angle of 0.1
  is written as `0.10000000149011612`).
- **Evidence:** verified.
- **fMRIPrep:** none.
- **larmorx:** –; the test data write ITK text directly.
- **D13 / gap:** no larmorx code. No gap.

### ANTSPY-03 `ants.image_header_info`'s direction — (c)
- **What:** the direction is returned transposed and rounded to 4 decimals.
- **Evidence:** verified.
- **fMRIPrep:** none.
- **larmorx:** not used as a geometry oracle.
- **D13 / gap:** no larmorx code. No gap.

## sdcflows: field-map estimation (SDC-)

sdcflows 2.17.1 (the newest release; fMRIPrep 25.2.6's 2.15.1 is byte-identical on these
paths), ported bit for bit in `lx.sdcflows` (`crates/larmorx-sdcflows`; the field maps' part A,
2026-11-08). Apache-2.0: open to everyone. The evidence and the arithmetic behind every entry:
[sdcflows-fieldmap.md](sdcflows-fieldmap.md). No defect of numpy, SciPy, scikit-learn or
OpenBLAS was found on these paths (NP-, SCI- and SKL- IDs unused); the LAPACK 3.12.0 → 3.12.1 step
between numpy 2.3.5 and 2.5.4 changes nibabel's quaternions, a change of release recorded in the
findings, not a defect. PIPE-14 (head motion ignored by `apply`, with sdcflows' warning) stays
under fMRIPrep's libraries above.

The field maps' part B (2026-11-09 and 10) ported the rest of sdcflows 2.17.1 bit for bit: the PEPOLAR,
fieldmap-less (SyN) and direct estimation, `brain_masker` and the other masks, the estimators of a
BIDS dataset (with sdcflows 2.15.2's search corrections, SDC-17), the workflows, the derivatives and
the BIDS app (`larmorx sdcflows sdcflows`): SDC-12 to SDC-46, with the evidence in
[sdcflows-estimation.md](sdcflows-estimation.md). Its libraries' entries are under their families:
niworkflows', nipype's, pybids' and fMRIPrep's PIPE-18 to PIPE-40, SciPy's SCI-06 to SCI-32 and
scikit-image's SKI-01 to SKI-04 (below).

### SDC-01 Weights beyond the control grid continue the end polynomial — (c)
- **What:** `grid_bspline_weights` evaluates `BSpline(arange(-3, K + 3), eye(K + 2), 3)` with
  SciPy's extrapolation, whose base interval is `[0, K - 1]`: a sampling position beyond the
  first or the last control point (within distance 2 of a kept knot) gets the end interval's
  polynomial continued: knot 0's weight at -0.5 is 0.354 instead of 0.479, at -1.5 -3.27
  instead of 0.0208, at -1.75 -5.08 instead of 0.0026.
- **Evidence:** read (`sdcflows/transform.py`, `grid_bspline_weights`); validated
  (`check_weights.py`: sdcflows' matrix reproduced bit for bit, the corrected one equal to
  sdcflows' construction with the knots continued); measured (`measure_sdc01_02.py`).
- **fMRIPrep:** none: its `ReconstructFieldmap` evaluates the weights on the target only when
  the projected target is aligned with the coefficients, which none of the 28 reconstructions of
  the oracle runs is; the field map's own grid lies inside the knots. sdcflows' own unwarping
  (`ApplyCoeffsField`) reaches it: ds005040's BOLD reference has 9,049 voxels (5.5 %) beyond
  TOPUP's grid, all outside the brain mask, where the field differs by up to 70 Hz; ds002603's
  intermediate grids have 19 % of their positions beyond (by up to 380 Hz), none under a BOLD
  voxel.
- **larmorx:** rule D, measured: A. The cubic B-spline's value by default (the same recursion
  on the knots continued beyond the grid; inside `[0, K - 1]` the original's own intervals, so
  the same bits), named where a weight changes; `reproduce` gives sdcflows' weights
  (`lx.sdcflows.grid_bspline_weights`, `collocation_matrix`, `B0FieldTransform`,
  `apply_coeffs_field`, `bspline_approx`; 2026-11-08).
- **D13 / gap:** done.

### SDC-02 A rotated sampling grid gets separable weights — (c)
- **What:** on a sampling grid rotated relative to the control grid, `grid_bspline_weights`
  warns "Image's and B-Spline's grids are not aligned." and still multiplies per-axis weights,
  each computed from one index of the voxel with the others at 0, which is not the field at the
  voxel. On ds005454's field (427 Hz at most) on its own grid rotated about its centre, against
  the field at every voxel's position: 0.23 Hz RMS (4 Hz at most) at 0.05°, 2.3 (40) at 0.5°,
  9.1 (158) at 2°, 20 (345) at 5°, 39 (1,132) at 45°. sdcflows' own approximation
  (`approx=True`) stays within 0.13 Hz of the exact field.
- **Evidence:** read; measured (`measure_sdc01_02.py`, part 2); validated (`check_weights.py`:
  the reproduced matrix and warning are sdcflows', the corrected matrix equals an independent
  numpy construction bit for bit).
- **fMRIPrep:** none: its reconstruction refuses a grid not aligned with the coefficients
  ("Reference passed is not aligned with spline grids"). sdcflows' own unwarping reaches it
  (`ApplyCoeffsField`, `B0FieldTransform.fit`): without a transform, with `approx=False`, and
  on the projected grid of an aligned target whenever the registration rotates: with
  fMRIPrep's registrations of the oracle runs' BOLD references (0.89 to 1.50°), 1.5 to 4.6 Hz
  RMS, up to 49 Hz, inside the brain mask (ds002422 x3, ds005040, ds005454;
  `measure_sdc01_02.py`, part 2b); on ds005454's real `ApplyCoeffsField` call with fMRIPrep's
  registration the field differs by 3.65 Hz RMS (31 Hz at most) in the brain (the site's page).
- **larmorx:** rule D, measured: A. The weights at every voxel's own position by default (its
  coordinates by nibabel's `apply_affine`, each axis' weights rounded to the matrix type, the
  products `(w0 * w1) * w2`, up to 64 per voxel), named; `reproduce` gives sdcflows' matrix and
  warning (2026-11-08).
- **D13 / gap:** done.

### SDC-03 `CheckRegister`'s signed translation test — (c), (f)
- **What:** two magnitude images whose affines differ are registered with FreeSurfer's
  `mri_robust_register --auto_sens`; the registration is refused when a rotation exceeds
  `rot_thresh` or a translation component exceeds `trans_thresh`, but the test is
  `vec > trans_thresh` on the signed components, so a large negative shift is never too big.
  The critical message's first part lacks its f-prefix and prints "{mag_files}".
- **Evidence:** read (`sdcflows/interfaces/fmap.py`, `CheckRegister._run_interface`).
- **fMRIPrep:** none in the oracle runs (no estimator with two magnitudes of different affines).
- **larmorx:** the branch needs FreeSurfer's registration and is not ported:
  `lx.sdcflows.check_register` raises `NotImplementedError` there.
- **D13 / gap:** switch: rule A (|components| and the message's names) with the FreeSurfer part.

### SDC-04 A constant phase map becomes NaN — (c)
- **What:** `au2rads` (`PhaseMap2rads`) rescales `(d - min) * 2π / (max - min)`: a constant map
  gives 0 / 0, NaN everywhere, with only numpy's `RuntimeWarning`.
- **Evidence:** validated (`check_phase.py`).
- **fMRIPrep:** none (a real phase map is not constant).
- **larmorx:** rule B: a `ValueError` by default; `reproduce` gives the NaN map with sdcflows'
  warning (2026-11-08).
- **D13 / gap:** done.

### SDC-05 An integer or float32 readout time fails — (c)
- **What:** `B0FieldTransform.apply` wraps `ro_time` in a list only when it is a Python `float`;
  an `int` or a numpy `float32` reaches `zip` and fails with a `TypeError`.
- **Evidence:** validated (`check_apply.py`: sdcflows' `TypeError` texts reproduced).
- **fMRIPrep:** none (it passes floats; it uses its own resampler).
- **larmorx:** rule A: accepted as the float, named; `reproduce` gives sdcflows' `TypeError`
  (2026-11-08).
- **D13 / gap:** done.

### SDC-06 A 4D field map of one volume fails — (c)
- **What:** `bspline_grid` divides the affine's columns by `img.header.get_zooms()`, every
  zoom: a field map stored as `(X, Y, Z, 1)`, as fMRIPrep writes its `desc-preproc_fieldmap`
  (9 of 9 in the oracle runs), fails with numpy's broadcasting `ValueError`, and `BSplineApprox`
  with it. (Header zooms against the affine's voxel sizes: equal on all 34 field-map images of
  the oracle runs, kept, rule C.)
- **Evidence:** read; validated (`check_weights.py`: the error text; `probe_header_zooms.py`).
- **fMRIPrep:** none (it fits 3D field maps).
- **larmorx:** rule A: the first three zooms (a field map of several volumes: a clear error),
  named; `reproduce` gives sdcflows' error (`bspline_grid`, `bspline_approx`; 2026-11-08).
- **D13 / gap:** done.

### SDC-07 `TOPUPCoeffReorient` inverts the field for a BIDS `i` direction — (c)
- **What:** `_fix_topup_fieldcoeff` negates TOPUP's coefficients when the phase-encoding
  direction, reoriented to RAS, is written `i`, never for FSL's `x`. TOPUP's coefficients are a
  field in Hz, which a left-right flip does not negate: on synthetic left-right blips with a
  known field the negated field correlates r = -0.999 with the truth (RMS 55 Hz), the kept one
  r = +0.999 (0.9 Hz), in LAS and RAS.
- **Evidence:** measured (`measure_sdc_g.py`; TOPUP through `lx.fsl.topup`, whose coefficients
  equal FSL's: `probe_sdc07_topup.py`); validated (`check_coeffs.py`).
- **fMRIPrep:** none (it passes FSL's letters).
- **larmorx:** rule D, measured: A. Never negated, named; `reproduce` negates (2026-11-08).
- **D13 / gap:** done.

### SDC-08 A positive-axes series from a file fails — (c)
- **What:** `B0FieldTransform.apply` (and `ApplyCoeffsField`) on a series whose axes already run
  to R, A and S, read from a file: no reorientation happens, numpy's `rollaxis` receives
  nibabel's `ArrayProxy`, which has no `transpose`: `AttributeError` (also with fMRIPrep's
  sdcflows 2.15.1 and numpy 2.2.6).
- **Evidence:** validated (`check_apply.py`).
- **fMRIPrep:** none (it uses its own resampler).
- **larmorx:** rule A: unwarped, named; `reproduce` gives the `AttributeError` (2026-11-08).
- **D13 / gap:** done.

### SDC-09 `SubtractPhases` without `EchoTime` — (c)
- **What:** `subtract_phases` pops `EchoTime` from each map's metadata and orders the maps by
  it: a missing one is `None`, and the comparison fails with Python's `TypeError`.
- **Evidence:** validated (`check_phase.py`).
- **fMRIPrep:** none (BIDS phase1/phase2 maps carry `EchoTime`).
- **larmorx:** rule B: a `ValueError` that names the missing metadata; `reproduce` gives the
  `TypeError` (2026-11-08).
- **D13 / gap:** done.

### SDC-10 The approximation ignores the data-to-field-map transform — (c)
- **What:** `B0FieldTransform.fit(target, xfm_data2fmap, approx=True)` (the default of
  `ApplyCoeffsField` and of sdcflows' unwarping workflow) on a target not aligned with the
  coefficients builds its intermediate grid with `deoblique_and_zooms(coeffs[-1],
  target_reference)` (the target as given, not the projected reference) and resamples it at the
  target's own coordinates: the field is taken where the target lies before the registration.
  On ds002603's two oblique BOLD references (registrations to the field map of 2.5 and 3.7 mm):
  7.7 and 8.5 Hz RMS, up to 87 Hz, inside the brain mask, against the field where the transform
  puts them; ds005454's reference rotated 5° with a 4 mm transform: 11 Hz RMS, up to 232 Hz.
- **Evidence:** read (`sdcflows/transform.py`, `B0FieldTransform.fit`); measured
  (`measure_sdc01_02.py`, part 3); validated (the reproduced field is sdcflows' bit for bit,
  `check_b0field.py`).
- **fMRIPrep:** none (it reconstructs fields with its own `ReconstructFieldmap`).
- **larmorx:** rule A: the grid built around, and sampled at, the target where the transform
  puts it, named whenever the transform is not the identity; `reproduce` gives sdcflows' field
  (2026-11-08).
- **D13 / gap:** done.

### SDC-11 A resize onto a single voxel fails — (c)
- **What:** `resample_to_zooms(in_file, zooms)` (sdcflows' `utils/tools.py`, used by
  `BSplineApprox` when a voxel size is below `zooms_min`) builds the new grid with
  `np.rint(shape * zooms / new_zooms)` voxels and resamples with nitransforms' `Affine.apply`,
  which squeezes the target points and asserts they are 2-D: a grid of a single voxel (a field
  map whose whole extent is below `zooms_min`) raises a bare `AssertionError`, so the fit cannot
  be made.
- **Evidence:** found by the random-testing trial of 2026-11-08 (10 of its 14 differences,
  smallest a 4 x 4 x 4 field map at 1 mm with `zooms_min` 4; the triage's permanent case
  `sdc11-resize-onto-a-single-voxel`); read (`nitransforms/resampling.py`, `apply`).
- **fMRIPrep:** none (its field maps are much larger than `zooms_min`).
- **larmorx:** rule A: the one voxel resampled and the fit made, named; `reproduce` gives the
  `AssertionError` (2026-11-08).
- **D13 / gap:** done.

### SDC-12 `ReorientImageAndMetadata` reorients to the code as given — (c)
- **What:** sdcflows `ReorientImageAndMetadata`: checks the upper-cased orientation code but reorients to the code as given: a lower-case one (`las`) fails in nibabel.
- **Evidence:** validated (`check_pepolar.py`); [sdcflows-estimation.md](sdcflows-estimation.md), "The PEPOLAR estimation".
- **fMRIPrep:** none (fMRIPrep's PEPOLAR wiring passes `LAS`).
- **larmorx:** rule A: the upper-cased code; `reproduce` nibabel's error (`lx.sdcflows`, field maps part B) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-13 `Deoblique` compares radians with a threshold in degrees — (c)
- **What:** sdcflows `Deoblique`, `Reoblique`: nibabel's obliquity (radians) against `OBLIQUE_THRESHOLD_DEG = 0.5`: they act only beyond 28.6°; `_deoblique` centres the plumb grid in voxels and compares axis codes by position.
- **Evidence:** measured (`relay10/probe_sdc13.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** the SyN runs' EPIs (oblique up to 20.7°): left as they are.
- **larmorx:** rule D measured, then C: kept in both modes (made plumb as meant, fMRIPrep's most oblique SyN EPI gets a field 8.2 Hz apart at the 95th percentile, another ANTs seed 1.7 Hz, and an unwarped reference no closer to the anatomy) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-14 `_norm_lap` of an image without positive or negative values — (c)
- **What:** sdcflows `_norm_lap`: an image with no positive (or no negative) value after the median's subtraction fails with numpy's `IndexError` (the percentile of nothing).
- **Evidence:** validated (`check_syn_sdc.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule B: a `ValueError` saying so; `reproduce` numpy's `IndexError` (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-15 `init_syn_sdc_wf`'s `zooms_epi` is never read — (c)
- **What:** sdcflows `init_syn_sdc_wf`: the `zooms_epi` node regrids the clipped EPI and nothing reads it.
- **Evidence:** read; [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** every SyN run (dead work).
- **larmorx:** rule C: kept as sdcflows (no result depends on it); larmorx does not compute it (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-16 `_warp_dir` frees the wrong world axis on a non-axial grid — (c)
- **What:** sdcflows `_warp_dir`: the restriction's 1.0 at the phase-encoding axis's position among the fixed image's voxel axes, while ANTs weighs the physical axes: a sagittal or coronal grid frees another axis.
- **Evidence:** validated (`check_syn_sdc.py`, `relay10/probe_restrict_axes.py` with ANTs 2.6.5); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (fMRIPrep's SyN EPIs are axial).
- **larmorx:** rule A: the phase encoding's world axis; `reproduce` sdcflows' position, with a warning (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-17 2.17.1 lacks 2.15.2's three estimator-search corrections — (c)
- **What:** sdcflows `find_estimators` (2.17.1): `bids_filters` also restrict the fieldmap-less anatomy and targets, no sessionless T1w serves sessioned runs, the `acquisition`/`ceagent` filters never reach the EPI heuristics (`acquisitions`).
- **Evidence:** validated (`check_estimators.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (fMRIPrep 25.2.x runs sdcflows 2.15, which has the corrections).
- **larmorx:** rule A (the upstream's own correction): 2.15.2's search; `reproduce` 2.17.1's, with notices (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-18 `bidict.add` takes the last free automatic index — (c)
- **What:** sdcflows `bidict`: a new estimator gets the last free `auto_` index in `range(len(used) + 1)`, not the first.
- **Evidence:** read and validated (`check_estimators.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** every run with unnamed estimators (the names in its derivatives).
- **larmorx:** rule C: kept (the names are in fMRIPrep's and sdcflows' derivatives and logs) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-19 `B0FieldIdentifier` estimators in a Python set's order — (b)
- **What:** sdcflows `find_estimators`: the named estimators are built in a `set`'s order, which changes between processes.
- **Evidence:** read; [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** runs with several named estimators (their order).
- **larmorx:** pybids' natural order in both modes (nondeterminism is never reproduced) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-20 `get_identifier`'s message is the literal `'{by}'` — (f)
- **What:** sdcflows `get_identifier`: the `KeyError` for an unknown index table is the raw string `'{by}'`.
- **Evidence:** validated; [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule A (a message): the table's name; `reproduce` the literal text (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-21 List-valued identifiers found by a regular-expression search of every filter — (c)
- **What:** sdcflows `find_estimators`: case-insensitive regex filters: subject `01` matches `010`, `part-mag` matches `part-imag`, `pe` matches `PE`: other subjects' or identifiers' files join the estimator.
- **Evidence:** measured on the `sdc21` tree (`check_estimators.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** datasets with list-valued `B0FieldIdentifier`s and several subjects in one index.
- **larmorx:** rule A: exact filters and list membership; `reproduce` sdcflows' (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-22 Estimator options passed on and ignored silently — (e)
- **What:** sdcflows `get_workflow`, `init_fmap_preproc_wf`: every keyword argument goes to the estimator's `init_*_wf`, which ignores the ones it does not take: a misspelt option is ignored.
- **Evidence:** validated (`check_derivatives.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule B: a `TypeError` for an argument no estimator workflow takes; `reproduce` sdcflows' (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-23 `init_3dQwarp_wf` reads a field its input node lacks — (a)
- **What:** sdcflows `init_3dQwarp_wf`: `inputnode.in_reference` is connected but not declared (`in_data`, `metadata`): its `fmap_ref` can never be computed.
- **Evidence:** read; [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (fMRIPrep does not run 3dQwarp's estimation).
- **larmorx:** the workflow waits for `3dQwarp`'s port (`NotImplementedError`); then rule B, a clear error (field maps part B, 2026-11-09).
- **D13 / gap:** switch (with 3dQwarp).

### SDC-24 `_qwarp2ants` squeezes a spatial axis of length one — (c)
- **What:** sdcflows `_qwarp2ants`: `np.squeeze` drops every axis of length one before the vector axis: a one-slice warp loses a spatial axis and ANTs does not read it as a displacement field.
- **Evidence:** validated (`check_qwarp_steps.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule A: only the axes after the third dropped; `reproduce` sdcflows' (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-25 `init_unwarp_wf`'s `fieldwarp` output is connected to nothing — (c)
- **What:** sdcflows `init_unwarp_wf`: the output documented as the displacement field is never connected: nipype leaves it undefined.
- **Evidence:** read and validated (`check_unwarp.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (no caller reads it).
- **larmorx:** rule C: kept (`None`); the same field is `B0FieldTransform.to_displacements` (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-26 `init_unwarp_wf` given both transforms uses one silently — (e)
- **What:** sdcflows `init_unwarp_wf`, `ApplyCoeffsField`: `fmap2data_xfm` and `data2fmap_xfm`, declared exclusive, are both set by the graph and `data2fmap_xfm` wins without a word.
- **Evidence:** validated (`check_unwarp.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule B: a `ValueError`; `reproduce` sdcflows' (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-27 `match_histogram`'s undefined integer casts — (a)
- **What:** sdcflows `match_histogram`: matched float values assigned into an integer image with numpy's cast: values its type cannot hold and NaN convert undefined (x86-64: wrapped).
- **Evidence:** validated (`check_match_histogram.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (no workflow calls it).
- **larmorx:** D13's rule: clamped (NaN to 0) with a warning; `reproduce` x86-64's casts (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-28 `epi_mask`'s undefined `uint16` levels — (a)
- **What:** sdcflows `epi_mask`: `np.round(1e3 * wshed / wshed.max())` cast to `uint16`: a flat residual, NaN, infinity or overflow converts undefined (x86-64: 0).
- **Evidence:** validated (`check_epi_mask.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (no workflow calls it).
- **larmorx:** D13's rule: clamped (NaN 0, infinity 65,535) with a warning; `reproduce` x86-64's 0 (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-29 The BIDS app builds fieldmap-less estimators without inputs — (e)
- **What:** sdcflows' BIDS app: a participant without field maps gets SyN estimators without their anatomical inputs: they fail when run, after the other estimators' work.
- **Evidence:** validated (`check_app.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (fMRIPrep wires them).
- **larmorx:** rule B: the run stops before any work naming them and `--no-fmapless`; `reproduce` sdcflows' order and failure (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-30 The BIDS app ignores `--session-label` — (e)
- **What:** sdcflows' BIDS app: recorded and never used: every session is estimated.
- **Evidence:** validated (`check_app.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule A: the sessions given; `reproduce` every session (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-31 The BIDS app ignores `--bids-filter-file` — (e)
- **What:** sdcflows' BIDS app: read and never used.
- **Evidence:** validated (`check_app.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule A: its `fmap` entry restricts the field maps (fMRIPrep's convention); `reproduce` ignored (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-32 The BIDS app ignores `--sloppy` and `--debug` — (e)
- **What:** sdcflows' BIDS app: recorded, and every estimator built with `sloppy=False, debug=False`.
- **Evidence:** validated (`check_app.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule A: they reach the workflows; `reproduce` ignored (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-33 The BIDS app accepts values it then fails on — (e)
- **What:** sdcflows' BIDS app: a `--mem-gb` unit `_to_gb` cannot look up, a missing or non-JSON `--bids-filter-file`, a missing `--use-plugin` file: a traceback, exit 1.
- **Evidence:** validated (`check_app.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule B: argparse's error (exit 2); `reproduce` the traceback (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-34 The BIDS app's messages hold a memory address and a set's order — (b)
- **What:** sdcflows' BIDS app: a non-integer `--nprocs` is named by a `functools.partial` representation; missing labels and `analysis_level` in a `set`'s order.
- **Evidence:** validated (`check_app.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** `invalid _min_one value`; sorted (nondeterminism is never reproduced) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-35 `--use-plugin` always stops the BIDS app — (e)
- **What:** sdcflows' BIDS app: the file is read with PyYAML's `load` without the `Loader` PyYAML 6 requires (`TypeError`).
- **Evidence:** validated (`check_app.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule A: accepted (it must exist; no effect); `reproduce` the `TypeError` (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-36 Participants sharing an identifier stop the BIDS app — (c)
- **What:** sdcflows' BIDS app: one registry for every participant: two participants with the same `B0FieldIdentifier` (unique only within a participant in BIDS) stop it with `KeyError`.
- **Evidence:** validated (`check_app.py`, relay 16's two-participant tree); [sdcflows-estimation.md](sdcflows-estimation.md); upstream: sdcflows' open issue #455; the comment drafted for PIPE-32 covers it, [sdcflows-shared-b0fieldidentifier.md](../upstream-reports/sdcflows-shared-b0fieldidentifier.md) (not yet posted).
- **fMRIPrep:** none (fMRIPrep: PIPE-32).
- **larmorx:** rule A: a registry per participant (the automatic names kept); `reproduce` the `KeyError` (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-37 `brain_masker` with no connected component takes the whole image — (c)
- **What:** sdcflows `brain_masker`: the rough mask's largest component is the background (size 0): the whole image is the brain; a constant image divides 0 by 0.
- **Evidence:** validated (`check_skimage.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule B: a `ValueError`; `reproduce` sdcflows' (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-38 `brain_masker` with no brain seed takes the background's probability — (c)
- **What:** sdcflows `brain_masker`: with no seed left after the rough mask's erosion by `ball(5)` the random walker renumbers label 2 as 1 and the background's probability is taken as the brain's.
- **Evidence:** validated; [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule B: a `ValueError`; `reproduce` sdcflows' (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-39 `brain_masker`'s non-flat closing — (c?)
- **What:** sdcflows `brain_masker`: `grey_closing(structure=ball(1))` is SciPy's non-flat closing where the flat closing by the ball is meant (last-bit differences).
- **Evidence:** measured (`relay17/probe_sdc39.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** every phase-difference and PEPOLAR estimate (probabilities in their last bits).
- **larmorx:** rule D measured, then C: kept (14 inputs of the oracle runs: probabilities at most 1.7e-06 apart, the masks on no voxel) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-40 The BIDS app writes pybids' database before its checks — (e)
- **What:** sdcflows' BIDS app: the database is built first, so an output folder equal to the dataset (refused next) gets `.bids_db` written into the dataset.
- **Evidence:** verified (`check_app.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** larmorx writes no database (nothing to reproduce) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-41 sdcflows' configuration fails to import without `HOME` — (a)
- **What:** sdcflows `config`: `os.path.join(os.getenv('HOME'), ...)` for TemplateFlow's folder: a `TypeError` at import where `HOME` is unset (Windows).
- **Evidence:** read; [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (Linux images).
- **larmorx:** the home folder Python finds (a crash, never reproduced) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-42 The reports' figures named after the method enum — (c)
- **What:** sdcflows `init_sdcflows_wf`: the figures are named `desc-EstimatorType.PEPOLAR_fieldmap.svg` (the enum's text), not the method's name.
- **Evidence:** verified (the D8(d) runs' `figures/`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** sdcflows' app's reports (fMRIPrep names them itself).
- **larmorx:** the reports are larmorprepx's (D7): rule A there, `reproduce` the enum's text (field maps part B, 2026-11-09).
- **D13 / gap:** switch (with the reports).

### SDC-43 `get_trt`'s message for a zero readout time — (f)
- **What:** sdcflows `get_trt`: a zero or empty `TotalReadoutTime` raises `ValueError` whose message is only the value in quotes (`'0'`).
- **Evidence:** read; [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** the same message (kept) (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-44 `_warp_dir` logs through the deprecated `Logger.warn` — (f)
- **What:** sdcflows `_warp_dir`: the oblique-dataset message goes through `Logger.warn` (a `DeprecationWarning`).
- **Evidence:** read; [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** every oblique SyN run (a deprecation warning).
- **larmorx:** the same message through `warning` (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-45 `FieldmapFile`'s entities from the folders above the dataset — (a)
- **What:** sdcflows `FieldmapFile`, `find_anatomical_estimators`: `FieldmapFile` parses its entities from the file's absolute path, where pybids' derivatives patterns (`den-`, `res-`, `desc-`, `label-`, ...) have no separator before them, and the fieldmap-less search queries the raw layout with every entity of its targets: a dataset below a folder such as `golden-clone` or `andres-lab` stops it with `ValueError: 'den' is not a recognized entity`.
- **Evidence:** validated (`check_estimators.py --sections roots`: three of sdcflows' test skeletons and ds000228's BIDS input below six folders, both modes against sdcflows 2.17.1 and 2.15.2, 168 comparisons; `relay25/probe_root_entities.py`; `test_sdc45_*`); [sdcflows-estimation.md](sdcflows-estimation.md), "Entities from the folders above a dataset"; upstream: a report drafted, [sdcflows-entities-from-parent-folders.md](../upstream-reports/sdcflows-entities-from-parent-folders.md) (not yet filed); pybids' fix of PIPE-37 (#1273) leaves it, and below a folder named as a datatype makes it silent (an empty `IntendedFor`; measured).
- **fMRIPrep:** `--use-syn-sdc` (and sdcflows' BIDS app) on a dataset stored below such a folder (outside the container wrappers, which mount it at `/data`).
- **larmorx:** rule A: the entities of the path from the participant's `sub-*` folder (niworkflows' `relative_to_root`; a file below none keeps sdcflows' parse), with a warning when they changed; `reproduce` sdcflows' entities and error (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SDC-46 `brain_masker` with `padding=0` writes empty images — (a)
- **What:** sdcflows `brain_masker`: the random walker's probabilities are cropped with `[..., padding:-padding, ...]`, an empty slice for `padding=0`: the probability and the mask are written as 0 x 0 x 0 images and the brain unmasked (an empty boolean index changes nothing).
- **Evidence:** validated (random testing, relay 27: the permanent case `brain-masker-padding-0`; `test_sdc46_brain_masker_without_padding`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (sdcflows' `BrainExtraction` pads by 5).
- **larmorx:** rule A: the whole image's probability and mask, with a notice; `reproduce` sdcflows' empty images and unmasked brain (field maps part B, 2026-11-09).
- **D13 / gap:** done.

## scikit-image (SKI-)

scikit-image 0.26.0's `ball`, `threshold_otsu`, `random_walker` and `match_histograms` (the same
arithmetic in 0.25.2, fMRIPrep 25.2.6's), ported bit for bit in `lx.skimage`
(`crates/larmorx-ndimage/src/skimage`, the field maps' part B, 2026-11-09; BSD-3-Clause,
`filters/thresholding.py` BSD-2-Clause): open to everyone. The evidence:
[sdcflows-estimation.md](sdcflows-estimation.md), [api/skimage.md](../api/skimage.md).

### SKI-01 The random walker's masked Laplacian is misnumbered — (c)
- **What:** scikit-image `random_walker`: with a mask, nodes numbered by the remaining edges' ends but labels by the mask: a mask pixel without neighbours shifts every later node (probabilities off by up to 0.59).
- **Evidence:** validated (`check_skimage.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (`brain_masker`'s markers isolate no pixel).
- **larmorx:** rule A: both numbered by the mask, with a warning; `reproduce` scikit-image's (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SKI-02 `match_histograms` refuses non-integer references of unsigned images — (c)
- **What:** scikit-image `match_histograms`: an unsigned image's reference counted with `bincount`: a float or negative reference, or a `uint64` image, refused.
- **Evidence:** validated (`check_match_histogram.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (no workflow calls it).
- **larmorx:** rule A: counted with `unique`, scikit-image's result wherever it gives one; `reproduce` its error (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SKI-03 `random_walker` returns renumbered labels — (c)
- **What:** scikit-image `random_walker`: labels that are not consecutive come back as their consecutive renumbering (3 and 7 as 1 and 2).
- **Evidence:** validated (`tests/python/test_fmap_defects.py`, scikit-image 0.26.0); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none (`brain_masker`'s labels are 1 and 2).
- **larmorx:** rule A: the labels given, with a warning; `reproduce` scikit-image's (field maps part B, 2026-11-09).
- **D13 / gap:** done.

### SKI-04 `random_walker`'s full probabilities without a pixel to segment — (c)
- **What:** scikit-image `random_walker`: `return_full_prob` with no pixel to segment returns the seeds' boolean masks along the last axis, not `(nlabels, ...)` probabilities.
- **Evidence:** validated (`tests/python/test_fmap_defects.py`); [sdcflows-estimation.md](sdcflows-estimation.md).
- **fMRIPrep:** none.
- **larmorx:** rule A: the documented probabilities, with a warning; `reproduce` scikit-image's (field maps part B, 2026-11-09).
- **D13 / gap:** done.

## pandas (PD-)

pandas 3.0.6 (the newest) and 2.2.3 (fMRIPrep 25.2.6's image), BSD-3-Clause: the tables fMRIPrep's
confound steps read and write four to five times in a row, ported in the confounds' part (2026-11-12;
`crates/larmorx-confounds/src/pandas.rs`, `python/larmorx/confounds/_tables.py`;
[confounds-pandas.md](confounds-pandas.md)). The two releases' steps (no ID) are in the findings.

### PD-01 pandas' float parser is not correctly rounded — (d)
- **What:** pandas `read_csv` (3.0.6 and 2.2.3): the default float parser (`precise_xstrtod`) keeps at most 17 digit characters, the leading zeros of `0.00...` included, accumulates them in a double and divides by one power of ten, so most values `to_csv` writes (their shortest `repr`, up to 17 significant digits) are read back as another double, one or more units in the last place off (186,107 of 200,000 motion-like values).
- **Evidence:** validated (`check_tables.py`'s `parse` section, 160,000 texts per format; the 36 real workflows); [confounds-pandas.md](confounds-pandas.md).
- **fMRIPrep:** every run: most motion, FD, RMSD, signal and expansion values of the confounds file are pandas-perturbed (the default changes 90,043 of 1,862,699 cells of the 36 final tables).
- **larmorx:** rule A (decision D3): the correctly rounded value of the same text; `reproduce` pandas' parse at every node boundary of fMRIPrep's chain, which gives fMRIPrep's bytes (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PD-02 ujson's 10-decimal formatting is not correctly rounded — (d)
- **What:** pandas `to_json` (ujson): the 10-decimal formatting of doubles (ujson's `Buffer_AppendDoubleUnchecked`) multiplies the fraction by 1e10 in floating point, truncates it and rounds the remainder, ties of an even last digit down and of a last digit 0 up, so some values are written with another 10th decimal than the correctly rounded one (1,642 of 200,028).
- **Evidence:** validated (`check_tables.py`); [confounds-pandas.md](confounds-pandas.md).
- **fMRIPrep:** none on fMRIPrep's metadata (nipype's `%.10f` texts: the two agree).
- **larmorx:** rule A (decision D3): correctly rounded 10-decimal values; `reproduce` ujson's text (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

### PD-03 An integer column's minimum value is read as missing — (c)
- **What:** pandas `read_csv`: an integer column with missing values marks them with int64's minimum before turning them into NaN, so a value equal to -9223372036854775808 in it is read as NaN.
- **Evidence:** validated (`check_tables.py`); [confounds-pandas.md](confounds-pandas.md).
- **fMRIPrep:** none.
- **larmorx:** rule A: the value kept (as a float); `reproduce` pandas' (the confounds' part, 2026-11-12).
- **D13 / gap:** done.

## FSL: black-box findings (open to everyone)

Entries found by running FSL's programs, not from its source: anyone may read them, clean-room
implementers included.

### FSL-111 applyxfm4D reads uint8 images as signed bytes (FSL 6.0.7.23) — (c)

**What:** an image stored as uint8 is held as signed bytes: values 128 to 255 read v − 256 (255 as −1).
Interpolating across 127/128 (a profile 100, 140 at 0.4 of the way gives 13, not 116), the background
value (the border's 10th percentile: 180 for a border of 10s and 140 to 250s) and the spline's
coefficients use the negative values; nearest neighbour writes the stored bytes back (the output's
conversion wraps them) but for the padding voxels. `flirt -applyxfm` reads the same image as stored.
**Evidence:** verified (black-box runs of FSL 6.0.7.23's applyxfm4D and flirt on uint8 and int16
profiles, every run through the oracle cache: `validation/investigations/cleanroom-flirt/relay6_u8probe.py`;
the 29 uint8 applyxfm4D findings of the clean-room trial of 2026-11-02); validated in the
clean-room record's `programs/applyxfm4D-*` cases. **fMRIPrep users:** none (fMRIPrep resamples with
its own resampler). **larmorx:** the clean-room original reads the values as stored by default and as
FSL with `reproduce`, naming FSL-111 where a written value changes (2026-11-02, rule A); the replica
the same since 2026-11-03 (`programs/applyxfm4D-uint8`, `programs/applyxfm4D-uint8-3d-spline`: its
default resamples both readings and names FSL-111 where the bytes written differ; its `reproduce`
reads as FSL, without a notice). **D13 gap:** none.

## Restricted: AFNI 3dTshift (source-derived)

> **Clean-room implementers: do not read this section.** Written from AFNI 25.2.09's MCW
> source (GPL), through [afni-tshift.md](afni-tshift.md). The clean-room original's
> implementers work from `specs/3dTshift.md`, which describes the behaviours they need.

### AFNI-01 † A negative `scl_slope` flips the data — (c)
- **What:** extraction applies the brick factor only when it is positive
  (`thd_dsetto1D.c`: `if( DSET_BRICK_FACTOR > 0.0 )`), insertion always divides by it
  (`thd_1Dtodset.c`): int16 data with slope −0.5 come out sign-flipped and doubled.
- **Evidence:** read; verified (scaled mean 942 in, −1884 out); spec §6 (observed).
- **fMRIPrep:** a BOLD file with a negative slope (rare).
- **larmorx:** both implementations apply the factor on extraction too by default, and
  reproduce AFNI with the switch, warning in both modes (the original since 2026-10-11, the
  replica since 2026-10-12: `larmorx_gpl_afni::tshift`, `extract`).
- **D13 / gap:** done.

### AFNI-02 † float32 with slope and intercept is scaled twice — (c)
- **What:** 3dTshift works on `EDIT_full_copy` of the input, whose brick factors are set when
  the header is opened (`edt_fullcopy.c:31`), before the data are loaded (`:44`). For float32
  with both a slope and an intercept the factor is set at open time (`thd_niftiread.c:720`) and
  loading also scales the values (`:1068-1088`): the output stores `2x + 3` with `scl_slope = 2`,
  so a reader sees `4x + 6`.
- **Evidence:** read; verified with the oracle (2026-10-10). No parity case (the test data have
  no such file).
- **fMRIPrep:** float32 BOLD with a slope and an intercept (rare).
- **larmorx:** both implementations scale once by default (no brick factor) and keep the
  factor with the switch, warning in both modes (the original since 2026-10-11, the replica
  since 2026-10-12: `larmorx_gpl_afni::dataset::read`).
- **D13 / gap:** done.

### AFNI-03 † Header slice code 2 shifts nothing — (c)
- **What:** for `slice_code = 2` (sequential decreasing) `THD_open_nifti` loops
  `for( kk=slice_end ; kk >= slice_end ; kk-- )` (`thd_niftiread.c:653`): only `slice_end` is
  visited, every offset stays 0, and 3dTshift warns "input has only 1 time offset" and shifts
  nothing. 3dAutomask and 3dUnifize write no slice timing either (a dataset's slice fields are
  zero); the GPL replicas name AFNI-03 where that changes the written header (random testing,
  trial runs of 2026-10-25).
- **Evidence:** read; validated (`header-timing/code2-seq-dec`); spec §3.2 (observed).
- **fMRIPrep:** none (it passes `-tpattern`).
- **larmorx:** both implementations visit the slices from `slice_end` down to
  `slice_start` by default and reproduced AFNI 25.2.09's zeros with the switch, warning in both
  modes (the replica since 2026-10-12: `larmorx_gpl_afni::dataset::slice_offsets`). Only the
  command line's header-timing path meets it; the Python API requires `slice_times`.
- **AFNI 26.3.05** (2026-10-29): fixed upstream, `thd_niftiread.c:652` now loops down to
  `slice_start`, the same float sums of a double step as larmorx's correction. The GPL replicas
  follow 26.3.05 in both modes (`reproduce` gives 26.3.05's result; 25.2.09's is that of
  earlier larmorx releases) and print no notice; their records show it in "AFNI's own step"
  (`header-timing/code2-*`, the permanent cases `difftest/slice-code-2-masked-afni26` and
  `difftest/epi-slice-code-2-afni26`). The clean-room originals still reproduce 25.2.09 until a
  clean-room agent aligns them (`specs/3dTshift.md` §3.2 and §6.4, `specs/3dAutomask.md` §9,
  marked "AFNI 26.3.05").
- **D13 / gap:** done (fixed upstream).

### AFNI-04 † A NULL write in the Fourier pair shift — (a)
- **What:** when both rows' shifts exceed the series, `fft_shift2` writes
  `f[ii] = g[ii] = 0.0` (`thd_shift2.c:80`) even when `g` is NULL, which it is for the last
  voxel of a slice with an odd number of voxels.
- **Evidence:** read.
- **fMRIPrep:** none (it needs a `-tzero` more than `ntt` TRs from a slice time).
- **larmorx:** the replica clears the one row; the original outputs zeros (spec §5.1).
- **D13 / gap:** never reproduced. No gap.

### AFNI-05 † `-no_detrend` de-means the wrong voxel — (c)
- **What:** for the second voxel of each pair, `THD_const_detrend` is called on the first
  voxel's data (`3dTshift.c:632-633`): the second voxel is never de-meaned and the first is
  de-meaned twice; the first's clipping range is recorded between its two de-meanings.
- **Evidence:** read; validated (`options/*-no-detrend`); spec §4 (observed).
- **fMRIPrep:** none (not used).
- **larmorx:** both implementations de-mean each voxel with its own mean by default and
  reproduced AFNI 25.2.09's pairs with the switch, warning in both modes (the replica since
  2026-10-12: `larmorx_gpl_afni::tshift`, `shift_pair`); the original's last bits are not exact
  in either mode.
- **AFNI 26.3.05** (2026-10-29): fixed upstream, `3dTshift.c:633` now passes `gar+ignore`, the
  computation larmorx's correction made. The GPL replica follows 26.3.05 in both modes (no
  notice); its record shows the step on `options/*-no-detrend`. The clean-room original still
  reproduces 25.2.09's pairs until aligned (`specs/3dTshift.md` §4, marked "AFNI 26.3.05").
- **D13 / gap:** done (fixed upstream).

### AFNI-06 † `-rlt+` restores the intercept — (f; c? until 2026-10-12)
- **What:** AFNI's help says `-rlt+` adds the mean back; 3dTshift adds the fitted trend's
  intercept, its value at the first time point used (a series `50 + 2i` comes back at level 50,
  not 113).
- **Evidence:** spec §4 (observed).
- **fMRIPrep:** none.
- **larmorx:** both reproduce it, in both modes; the Python API calls it
  `restore="intercept"`, and the docs say what it does (`docs/api/afni-tshift.md`, spec §4).
- **D13 / gap:** decided by the user (2026-10-12): AFNI's behaviour is kept and the help text
  is the error (class f, not D13). No gap.

### AFNI-07 † Metre and micron units — (c)
- **What:** `THD_open_nifti` converts the voxel sizes (the axes' steps `xxdel`...) of a header
  in metres or micrometres to millimetres (`thd_niftiread.c:357-360`, `:466-470`), but neither
  the origins (`xxorg`...) nor `ijk_to_dicom_real`. When the dataset is written,
  `THD_set_dataset_attributes` (`thd_dsetatr.c:167-180`) replaces a plumb `ijk_to_dicom_real`
  by the cardinal matrix of the axes (AFNI-16), so a **plumb** grid comes out with its linear
  part in millimetres and its origin in metres; an **oblique** grid keeps the matrix as read,
  so its whole sform stays in metres while `pixdim` is in millimetres. The qform takes the
  axes' origins (`thd_niftiwrite.c:387-389`): unconverted in both cases.
- **Evidence:** read; verified (2026-10-12, with the oracle: plumb and oblique, sform-only and
  qform-only metre inputs, a micrometre input without a transform; the replica's output is
  AFNI's byte for byte in each). The record of 2026-10-10 ("the replica's sform and qform agree
  with AFNI's") covered only a qform-only input, whose sform the replica wrote from the same
  matrix; D13's sform cases showed the difference (2026-10-11).
- **fMRIPrep:** inputs stored in metres or microns (rare).
- **larmorx:** both implementations convert the whole matrix and the origin by default and
  warn (the original since 2026-10-11, the replica since 2026-10-12:
  `larmorx_gpl_afni::dataset::geometry`, `larmorx_gpl_afni::axes`); the replica reproduces AFNI
  byte for byte with the switch. So does the clean-room original since 2026-10-12 (completing
  3dTshift, part 2b; `larmorx_afni::geometry`, from spec §6.1): `defects/oblique-metre` and
  `-zero-origin`, once expected divergences in its record, pass.
- **D13 / gap:** done. The spec describes AFNI's geometry byte for byte (§6.1: 162 inputs, six
  orientations, plumb, nearly plumb and oblique, sform, qform and both, millimetres, metres and
  micrometres), and when the notice is due: metres or micrometres with an origin, or with an
  entry off the axes (an oblique or nearly plumb matrix, whose conversion differs in at least
  one AFNI-16 mode; both implementations name AFNI-07 so, in both modes alike).

### AFNI-08 † An all-zero slice-time list writes `slice_end` 0 — (c)
- **What:** when the output keeps slice offsets, `populate_nifti_image`
  (`thd_niftiwrite.c:519-594`) derives the slice fields; its "all zeros" test
  (`sfirst == slast && MYFPEQ(tlist[sfirst],0.0)`, `:543`) can never be true, so a list of
  zeros (every time within `min_timing_diff`, 0.003, of 0) finds no pattern and gets
  `slice_end = 0`.
- **Trigger** (found 2026-10-12): the output keeps slice offsets only in a "copy of the input"
  (`TS_copy_input_to_output`, `3dTshift.c:703`). A list of zeros cannot reach one: a header
  list is copied only when a time lies outside `[0, TR]`, and AFNI-03's zeros (code 2) and
  codes 7 and up never do; `-tpattern` lists outside the TR are errors. Times all within
  3 ms of 0 but beyond a TR shorter than them do: header slice code 1 with a duration of 0.5 ms
  and a TR of 1 ms (or `-TR 0.001`) over 4 slices gives 0, 0.5, 1, 1.5 ms, a copy, and
  `slice_end = 0`, slice code 0 and duration 0 in the output. A time axis from AFNI's
  extension whose slice count is not `nz` ("dataset temporal pattern is malformed!") is the
  other route.
- **Evidence:** read; verified with the oracle (2026-10-12, the trigger above).
- **fMRIPrep:** none (header field only, in "copy of input" cases with a TR below the slice
  times).
- **larmorx:** the replica makes the test what it meant ("no time away from 0") by default, so
  such a list gets no slice code, no duration and `slice_end = nz − 1`, and reproduces
  `slice_end = 0` with the switch, warning in both modes (2026-10-12:
  `larmorx_gpl_afni::dataset::slice_fields`). The clean-room original does the same since
  2026-10-12 (completing 3dTshift, part 2b; `larmorx_afni::timing::copy_slice_fields`, from
  spec §6.2). Until then it wrote `nz − 1` always and kept the input header's slice code and
  duration in a copy (code 1, 0.5 ms here), where AFNI derives them from the times.
- **D13 / gap:** done. The spec describes the trigger and the derivation of the slice fields of
  a copy (§6.2; the rule matched AFNI's fields on 150 random header timings, 30 of them
  AFNI-08). The same derivation writes AFNI-17's fields and turns a two-slice header code 3
  into code 1; both implementations follow it (`defects/tiny-offsets-copy`,
  `copy/short-slice-spacing`, `copy/alt-two-slices` pass in both records).

### AFNI-09 † Slice-time files are rounded two ways — (d)
- **What:** a line without a letter, `*` or `@` is read with `strtod` and rounded to float
  (two roundings); a line with one, including the `e` of an exponent, with `sscanf("%f")`, which
  rounds once (`mri_read.c:2300-2361`). They differ only for decimal strings at a float
  rounding tie.
- **Evidence:** read.
- **fMRIPrep:** none in practice.
- **larmorx:** the replica reproduces it; the original parses as a double and rounds (spec §3.1).
- **D13 / gap:** not D13.

### AFNI-10 † AFNI's own header extension wins — (d)
- **What:** for files AFNI wrote, the attributes in its extension (numbers printed with 7
  significant digits, `niml_rowtype.c:925`) replace the NIfTI header's time axis, matrix and
  space (`thd_niftiread.c:779-875`, `thd_initdblk.c:1110-1172`); slice offsets read back from 7
  digits differ in the last bit from the header's.
- **Evidence:** verified (OpenNeuro ds000210: shifts differ by up to 3e-8 TR; 21 of 35 million
  int16 values round the other way).
- **fMRIPrep:** AFNI-written inputs; fMRIPrep passes `-TR` and `-tpattern` itself, so only the
  matrix and space reach it.
- **larmorx:** the replica reads the extension; the original ignores it (within thresholds).
- **D13 / gap:** not D13.

### AFNI-11 † An existing output is not written, exit 0 — (e)
- **What:** 3dTshift prints "dataset NOT written to disk!" and exits 0.
- **Evidence:** validated (`errors/existing-output`). AFNI checks when it writes
  (`thd_writedset.c:149-162`): "output dataset name '...' conflicts with existing file" (the
  name without its directory), "dataset NOT written to disk!", and 3dTshift exits 0.
  `AFNI_DECONFLICT` changes this (corrected 2026-10-12, when this entry said that `NO` stops
  early in every case; verified for each value, shifts and copies, with and without
  `-verbose`): exactly `OVERWRITE` overwrites with a warning (`THD_ok_overwrite`,
  `afni_environ.c:804-810`), quietly after `-overwrite` (`:535-540`, which sets that value);
  any other value starting with `O` or `o` overwrites quietly (`thd_writedset.c:150`); one
  starting with `Y` or `y` renames the output to the first free `_AA1` … `_ZZ9` with a warning
  (`:153-157`, `THD_deconflict_prefix`, `thd_opendset.c:455`); one starting with an upper-case
  `N` stops a shift before the work (`THD_deathcon`, `afni_environ.c:791-796`;
  `3dTshift.c:539-540`: "output dataset already exists", exit 1) but not a copy of the input,
  which 3dTshift writes without that test (AFNI-11 then); lower-case `n` and anything else is
  as unset. With `-verbose`, AFNI-11's run still prints `++ Wrote output: ./out_AA1.nii`,
  the name the deconflicting would have chosen, of a file it did not write
  (`3dTshift.c:696-697` and `:709-710`, after `THD_deconflict_prefix` changed the prefix in
  place).
- **fMRIPrep:** none (fresh working directories).
- **larmorx:** an error, exit 1, in both implementations by default; the replica's switch
  (2026-10-12) prints AFNI's two messages, writes nothing and exits 0, as AFNI does with its
  environment variables unset. Since 2026-10-12 (AFNI's global options, `specs/3dTshift.md`
  §7.1) the replica takes `-overwrite` and `AFNI_DECONFLICT` (also as
  `-DAFNI_DECONFLICT=...`) in both modes, with AFNI's messages: AFNI-11 applies only where AFNI
  would not overwrite, rename or stop; `-verbose`'s misleading name is reproduced in
  `reproduce` only. The clean-room original does all of this too since 2026-10-12 (completing
  3dTshift, part 2b; `larmorx_afni::settings`, `larmorx_afni::cli::tshift`, from spec §6.3 and
  §7.1): `errors/existing-output` and `environment/deconflict-*` give AFNI's exit status and
  messages in its record.
- **D13 / gap:** done (item 5, decided: a switch for failures too).

### AFNI-12 † Output names are refused — (e)
- **What:** `THD_filename_ok` (`thd_filestuff.c:638`) refuses a `-prefix` with control
  characters, white space, shell metacharacters or bytes above 127 anywhere in the path, unless
  `AFNI_ALLOW_ARBITRARY_FILENAMES` is yes (`:647`; corrected 2026-10-12: even then an empty
  name is refused, `:643`, and at the second check below a name that begins with `-`,
  `thd_niftiwrite.c:49`; verified: `-d/out.nii` gives "Illegal filename for NIfTI output",
  nothing written, exit 0).
- **Evidence:** read: `3dTshift.c:391-392`; verified (2026-10-12): "** FATAL ERROR: illegal
  value 'a b.nii' after -prefix", exit 1, also for a blank in a directory name. Each of the 127
  ASCII characters and a non-ASCII one tried in a name: refused exactly as `THD_filename_ok`
  says (controls, DEL, white space, `! " & ' ( ) * ; < > ? [ ] { } |`, bytes above 127).
- **A second check, when the file is written** (found 2026-10-12): `THD_filename_ok` accepts
  any name of more than 6 characters that begins with `3dcalc` (`thd_filestuff.c:644-646`), so
  `-prefix '3dcalc a b.nii'` passes the option scan; `THD_write_nifti` checks again
  (`thd_niftiwrite.c:49-53`) the name `THD_write_3dim_dataset` builds, `DSET_DIRNAME` and the
  prefix (`./3dcalc a b.nii`, `thd_writedset.c:186-189`), which no longer begins with `3dcalc`,
  and a name that begins with `-` (a directory `-d/`): "** ERROR: Illegal filename for NIfTI
  output: ./3dcalc a b.nii", nothing written, exit 0. The existing-file check
  (`thd_writedset.c:149-162`) comes first. Verified with the oracle; `3dcalc/x y.nii` passes
  both and is written.
- **fMRIPrep:** outputs in directories with blanks or accents.
- **larmorx:** both implementations accept any path by default; the replica names AFNI-12 when
  the name is one AFNI refuses, and with the switch (2026-10-12) refuses it with AFNI's message
  (`errors/prefix-with-blank`; AFNI's environment variables unset), at both checks since
  2026-10-12 (`larmorx_gpl_afni::cli::tshift::output_name_ok`; tested against the oracle in
  `tests/oracle.rs`); by default it writes such a name and names AFNI-12. Since 2026-10-12 the
  replica reads `AFNI_ALLOW_ARBITRARY_FILENAMES` (also as `-D`) in both modes: with it yes,
  `reproduce` refuses only what AFNI still refuses (`global/D-arbitrary-filenames`,
  `environment/arbitrary-filenames`). The clean-room original does the same since 2026-10-12
  (completing 3dTshift, part 2b; `larmorx_afni::output`, from spec §6.3 and §7.1), at both
  checks.
- **D13 / gap:** done (item 5).

### AFNI-13 † "ERROR", not "FATAL ERROR" — (f)
- **What:** an unknown `-tpattern` name is reported by `ERROR_message`, then 3dTshift exits 1
  (`thd_timeof.c:186-188`, `3dTshift.c:422`).
- **Evidence:** read; validated (`errors/unknown-pattern`).
- **fMRIPrep:** none.
- **larmorx:** both print AFNI's text and exit 1 (the original "FATAL ERROR" until
  2026-10-12, when it took AFNI's messages, part 2b).
- **D13 / gap:** not D13.

### AFNI-14 † "changing default", then fatal — (f)
- **What:** `-no_detrend` while the method is Fourier prints "found -no_detrend, changing
  default to -heptic" as a fatal error and exits.
- **Evidence:** validated (`errors/no-detrend-fourier`).
- **fMRIPrep:** none.
- **larmorx:** both print AFNI's text (the original explained the order needed until
  2026-10-12, when it took AFNI's messages, part 2b).
- **D13 / gap:** not D13.

### AFNI-16 † A nearly plumb sform is written plumb — (c; c? until 2026-10-12)
- **What:** when a dataset is written, `THD_set_dataset_attributes` (`thd_dsetatr.c:167-180`)
  replaces `ijk_to_dicom_real` by the cardinal matrix of the axes (`THD_dicom_card_xform`,
  `thd_coords.c:567`) whenever `THD_compute_oblique_angle` (`thd_coords.c:717`) returns 0: an
  angle of at most 0.01°, computed from `acos` of a float. As the cosine is a float, the
  effective threshold is the angle whose cosine rounds to 1. Exactly (corrected 2026-10-12):
  the cosine of each column is its largest entry over its length, the length the float32
  square root of a float32 sum of float32 squares, so the threshold depends on where the step
  lies between powers of 2: from 0.0099° (a step just below a power of 2) to 0.0242° (a step
  that is one), about 0.014° for most steps (not "about 0.014°" always, as this entry said
  first). Such an input's obliquity is discarded: its sform and qform come out exactly plumb,
  with the axes' steps and origins. Deliberate in AFNI (it avoids calling float noise
  oblique); a defect for larmorx because it moves the grid by up to 0.024° (0.04 mm at 100 mm
  from the origin).
- **Evidence:** read; verified (2026-10-12: an sform 0.006° from plumb comes out plumb, its
  entries up to 4e-4 from the input's; one 0.017° from plumb is kept). The float32 rule
  predicts AFNI's choice on 240 random matrices 0.004° to 0.03° from plumb (sform and qform,
  six orientations) and on 16 matrices at the float32 boundary for steps of 0.8 to 4 mm
  (`specs/3dTshift.md` §6.1).
- **fMRIPrep:** inputs with tiny rotations in their header (scanner rounding); 3dTshift's output
  geometry then differs from its input's by that much.
- **larmorx:** decided by the user (2026-10-12): keep the input's matrix by default, warn
  when AFNI would have written the plumb one, reproduce it on request. The replica does so
  since 2026-10-12 (`larmorx_gpl_afni::axes::snaps`, `written`): a matrix AFNI calls plumb but
  with a non-zero entry off its axes' rows is written as AFNI writes an oblique one; a matrix
  without one is written from its axes in both modes; AFNI-16 is named in both modes when it
  applies; `reproduce` gives AFNI's header byte for byte (`geometry/slightly-oblique`,
  `-qform`, `-metre`). The clean-room original does the same since 2026-10-12 (completing
  3dTshift, part 2b; `larmorx_afni::geometry::plumb_test`, `output_geometry`, from spec §6.1,
  which describes the test, the cardinal matrix and every header field); until then it kept
  the input's matrix in both modes.
- **D13 / gap:** done.

### AFNI-17 † The slice fields of a copy describe its times within 3 ms — (d)
- **What:** `get_slice_timing_pattern` and `populate_nifti_image` (`thd_niftiwrite.c:519-594`)
  compare slice times within `min_timing_diff`, 0.003 (`:19`), whatever the TR. The range of
  slices described starts at the first time away from 0 by 3 ms or more, widened by one slice
  (`:529-576`), so with slices less than 3 ms apart a time-0 slice can drop out of the range:
  header code 1 over slices 0 … 4, 2 ms apart, TR 5 ms (a copy) is written with `slice_start`
  1, `slice_end` 4, code 1, 2 ms, which describes slices 1 … 4 at 0 … 6 ms instead of 2 … 8 ms.
  With such spacings other codes can come out as other patterns (code 4 over 7 slices 0.52 ms
  apart: code 1 over slices 0 … 1, 1.55 ms). Within AFNI's own 3 ms resolution the times are
  right; beyond it they are not. AFNI-08 is the case where every time is within 3 ms of 0.
- **Evidence:** read; verified (2026-10-12): the rule of `specs/3dTshift.md` §6.2 gives AFNI's
  four fields on 150 random header timings, 28 of them different from the header's.
- **fMRIPrep:** none (slice spacings under 3 ms and a TR below the slice times).
- **larmorx:** both implementations reproduce it in both modes: the replica by its translation
  of the two functions, the clean-room original by spec §6.2 since 2026-10-12 (completing
  3dTshift, part 2b; `larmorx_afni::timing::copy_slice_fields`; until then it wrote the
  header's fields back).
- **D13 / gap:** an imprecision, not D13; no gap.

### AFNI-18 † An input name with a blank is read as a list of datasets — (e)
- **What:** `THD_open_dataset` (`thd_mastery.c:89-100`) hands a name that contains a blank,
  and none of `[count `, `[count_afni `, `[1dcat `, to `THD_open_tcat` unless
  `AFNI_PATH_SPACES_OK` is yes. `THD_open_tcat` (`thd_opentcat.c:85`, `:126`) splits it at
  blanks and `~` (`NI_decode_string_list`) and opens each part as a dataset, to join them in
  time. So an input in a directory whose name has a blank (`/data/my study/bold.nii`) cannot
  be opened: `*+ WARNING: THD_open_tcat: can't open dataset /data/my` and `... study/bold.nii`,
  then `** FATAL ERROR: Can't open input dataset '/data/my study/bold.nii'`, exit 1.
- **Evidence:** read; verified 2026-10-12 (`environment/input-with-blank`; with the variable,
  `environment/path-spaces-ok`).
- **fMRIPrep:** a BIDS dataset or working directory whose path has a blank: the slice-timing
  step fails (fMRIPrep passes absolute paths and does not set the variable; not run with
  fMRIPrep itself).
- **larmorx:** the replica (2026-10-12) reads the name as one file by default and names
  AFNI-18 when it has a blank and `AFNI_PATH_SPACES_OK` is not yes; `reproduce` reads a list
  as AFNI does (`larmorx_gpl_afni::cli::tshift::open_dataset`, `open_list`): one dataset is
  that dataset, several are not supported (an error; AFNI joins them in time).
  `lx.afni.tshift` runs the replica with the variable set, so its temporary paths are one file
  each. The clean-room original does the same since 2026-10-12 (completing 3dTshift, part 2b;
  `larmorx_afni::input`, from spec §7.1); until then it read one file in both modes.
- **D13 / gap:** done.

### AFNI-19 † `AFNI_ALLOW_MILLISECONDS` writes the time offset in milliseconds — (c)
- **What:** with the variable yes, `THD_write_3dim_dataset` skips `DSET_UNMSEC`
  (`thd_writedset.c:134`), which otherwise converts a millisecond time axis to seconds before
  writing. `populate_nifti_image` then converts the TR (`thd_niftiwrite.c:466`) but not the
  time origin (`:513`, `toffset = DSET_TIMEORIGIN`), and labels both seconds. 3dTshift's
  output with `-TR 2000ms` gets TR 2 s and `toffset` 750 "s" where 0.75 is meant.
- **Evidence:** read; verified 2026-10-12 (`environment/allow-milliseconds`). No effect on an
  input whose header is in milliseconds, nor on copies (their axis is converted when read).
- **fMRIPrep:** none (it passes `-TR` in seconds and does not set the variable).
- **larmorx:** the replica (2026-10-12) writes `toffset` in seconds by default and names
  AFNI-19 when the two differ; `reproduce` writes AFNI's (`larmorx_gpl_afni::dataset::write`).
  The parity's fix pass shows it. The clean-room original does the same since 2026-10-12
  (completing 3dTshift, part 2b; `larmorx_afni::cli::tshift`, from spec §7.1).
- **D13 / gap:** done.

### AFNI-20 † A dataset of one row is written as a 1D text file — (c)
- **What:** `THD_write_3dim_dataset` writes a dataset with one voxel along y and z as a 1D text
  file (`THD_write_1D`) under the output's name, unless `AFNI_WRITE_1D_AS_PREFIX` is yes
  (`thd_writedset.c:116-121`). `3dTshift -prefix out.nii` on a 64 × 1 × 1 × 100 series writes
  a text file named `out.nii`, which no NIfTI reader opens, with a random dataset identifier in
  its header.
- **Evidence:** read; verified 2026-10-12 (`environment/one-row-dataset`; with the variable,
  `environment/write-1D-as-prefix` writes NIfTI).
- **fMRIPrep:** none (BOLD series have more than one row).
- **larmorx:** both implementations write NIfTI in both modes and name AFNI-20 (as corrected,
  in both modes) when AFNI would have written text (the original since 2026-10-12, part 2b).
  Not reproduced: the random identifier would make the file differ from run to run. An
  expected divergence in both records.
- **D13 / gap:** none: AFNI's output is not deterministic (class (b) in that part), so the
  switch reproduces only the decision, by naming it.

### AFNI-21 † Warning and error labels in terminal colours, also in files — (f)
- **What:** `output_message` (`debugtrace.c:131-153`) writes the labels of warnings and
  errors between the escape codes `ESC[7m` and `ESC[0m` (inverse video) whether standard error
  is a terminal, a file or a pipe, unless `AFNI_MESSAGE_COLORIZE` starts with `N` or `n`. Logs
  of AFNI programs hold the raw codes.
- **Evidence:** read; verified 2026-10-12 (every message check of the `global` and
  `environment` categories compares them byte for byte).
- **fMRIPrep:** its log files of 3dTshift runs hold the codes (cosmetic).
- **larmorx:** both implementations write AFNI's codes in `reproduce` only; by default plain
  labels (`larmorx_gpl_afni::message::Style`; the original since 2026-10-12, part 2b,
  `larmorx_afni::msg`). Nothing is named (messages only).
- **D13 / gap:** not D13.

### AFNI-22 † `-Dname=value` with blanks, or a blank around `=`, sets another value — (e)
- **What:** `AFNI_prefilter_args` (`afni_environ.c:515-517`) hands the text after `-D` to
  `AFNI_setenv` (`:298-327`), which reads it with `sscanf("%255s %1023s")` as two words, makes
  the first `=` a blank and reads again when either is missing, and `putenv`s
  `word1=word2`: `-DX=a b` sets `X` to `a=b`, `-DX= YES` and `-DX =YES` set `X` to `=YES`,
  `-DX=` and `-D=YES` set nothing (silently), and a name over 255 or a value over 1023
  characters is cut. (`-DAFNI_DEBUG=...` also turns on AFNI's tracing, `:317-323`.)
- **Evidence:** read; verified 2026-10-12 (`global/D-message-prefix-with-blank`,
  `global/D-blank-before-value`, `global/D-empty-value`, `global/D-empty-name`,
  `global/D-value-with-blank`).
- **fMRIPrep:** none (it passes no `-D`).
- **larmorx:** the replica (2026-10-12) reads the name before the first `=` and the value
  after it as written, and names AFNI-22 when AFNI's reading would change what a variable
  3dTshift reads does (a different yes or no, or a different value; `environ::same_effect`);
  `reproduce` reads as AFNI does (`environ::afni_setenv`). A `-D` that sets nothing is
  dropped in both modes, with a warning by default. The clean-room original does the same
  since 2026-10-12 (completing 3dTshift, part 2b; `larmorx_afni::settings`, from spec §7.1).
- **D13 / gap:** done.

### AFNI-23 † `AFNI_NIFTI_SCALE=NO` keeps the slope and drops the intercept — (c; c? until 2026-10-12)
- **What:** with the variable starting with `N` or `n` (`thd_niftiread.c:149-150`), uint8 and
  int16 data with both a slope and an intercept are no longer converted to float32; they
  stay integers with the slope as AFNI's scale factor (`:720-722`) and the intercept is
  dropped (AFNI's scale factors have no offset; `THD_load_nifti` scales only float bricks,
  `:1068-1088`). The values 3dTshift shifts, and writes, are then the true values minus the
  intercept: neither the stored integers nor the scaled values.
- **What the variable is for:** it is in no AFNI documentation (`README.environment`) and
  appears nowhere else in the source. It sets `THD_open_nifti`'s `scale_data` ("convert to
  float and apply `scl_slope`/`scl_inter`") to 0. Until AFNI 20.3 (checked in
  `AFNI_20.3.03`'s and `AFNI_16.0.00`'s `thd_niftiread.c`, the same code) no scale factor was set
  when a file was opened, so the variable made uint8 and int16 data be read as stored, slope
  and intercept both ignored: "do not scale". The changes of 26 January 2021 ("do not convert
  NIFTI scaled shorts to float": a slope alone becomes the brick factor) and 8 March 2021 (the
  factor set at open time) made AFNI keep scaled integers as integers wherever a brick factor
  can carry the scaling. Since then the variable no longer stops the slope (for data with a
  slope alone it changes nothing), and its only remaining effect is to keep integers with an
  intercept as integers, which loses the intercept. Neither "do not scale" nor "keep the
  integers" asks for values off by the intercept: the interaction of the two changes is the
  defect.
- **Evidence:** read; verified 2026-10-12 (`environment/nifti-scale-no`, `-copy`, `-rlt`,
  `-rlt-ignore`, `global/D-nifti-scale-no`; by hand on int16 and uint8 inputs, slope 1
  included, every restore mode, `-ignore`, `-no_detrend`, `-tpattern zero`: the values off by
  the intercept to within half a stored unit, except where `-rlt` removes it with the trend;
  int32 and float32 unchanged).
- **fMRIPrep:** none (it does not set the variable).
- **larmorx:** decided by the user (2026-10-12): corrected by default, the values kept right.
  The variable's remaining purpose, integer data kept as integers, is kept too: the replica
  (`dataset::DroppedIntercept`, `dataset::write`, `cli::tshift::rlt_dropped_intercept`) reads
  the data as AFNI does and writes AFNI's stored values and `scl_slope` (1 where AFNI writes 0)
  with the input's intercept as `scl_inter`, so the output reads back as the run without the
  variable, to within half a stored unit (at most 0.185, 0.25 and 0.5 on the inputs above).
  `-rlt` without `-ignore` leaves nothing to correct (AFNI's output is right); with `-ignore`
  the ignored volumes need the intercept and the others do not, so the data are read as
  without the variable (byte for byte the run without it). Named in both modes where the two
  outputs differ; `reproduce` gives AFNI's bytes. Applying both slope and intercept in every
  case (float32 output, the run without the variable) was the alternative; it would make the
  variable do nothing at all. The clean-room original does the same since 2026-10-12
  (completing 3dTshift, part 2b; `larmorx_afni::dataset`, `larmorx_afni::cli::tshift`, from
  spec §7.1, which describes the behaviour and the correction).
- **D13 / gap:** done.

### AFNI-24 † NIfTI quaternions depend on the build's `long double` — (d)
- **What:** `nifti_dmat44_to_quatern` and `nifti_quatern_to_dmat44`
  (`nifti/nifti2/nifti2_io.c:1619-1664`, `:1757-1870`) and `nifti_dmat33_inverse` (`:2306`)
  mix `long double` constants into double formulas (`0.25l * (r32-r23) / a`,
  `r11 + r22 + r33 + 1.0l`, `1.0l - (b*b+c*c+d*d)`, `2.0l * (b*c-a*d) * yd`, `1.0l / deti`).
  On x86-64 Linux these are x87 operations rounded to 64 bits, then to double: the last bit
  of about one quotient in 4,000 differs from a double division. On aarch64 Linux
  (`long double` 128-bit) and Apple silicon (`long double` = double) AFNI's results differ
  from x86-64's there. NIfTI-2 output shows it (the quaternion parameters are written in
  double); NIfTI-1's float fields practically never.
- **Evidence:** read; verified 2026-10-12: a NIfTI-2 output of an oblique input differed from
  AFNI's in the last bit of `quatern_c` until the replica rounded the same way; since then 120
  random oblique inputs (NIfTI-1 and NIfTI-2) and 160 qform-only, near-180° and trace-near-0
  ones give AFNI's header byte for byte. The emulation gives GCC's double for 5 million random
  operations.
- **fMRIPrep:** none (NIfTI-1, and x86-64 builds only).
- **larmorx:** both implementations give x86-64's results on every platform
  (`larmorx_gpl_afni::x87`, 2026-10-12; the original's own emulation `larmorx_afni::x87`,
  part 2b the same day, matched GCC's `long double` on 6 million random operations).
- **D13 / gap:** an imprecision, not D13 (rule 5, D11).

### AFNI-25 † `-ignore` as the last argument crashes — (a)
- **What:** `-ignore` reads its value as `strtod(argv[++nopt],NULL)` without checking `argc`
  (`3dTshift.c:315-318`), unlike `-TR`, `-tzero`, `-slice`, `-prefix` and `-tpattern`, which
  stop with "needs an argument!". As the last argument it passes `argv[argc]`, a null pointer,
  to `strtod`: a segmentation fault. AFNI's signal handler prints "Fatal Signal 11 (SIGSEGV)
  received", its stack and a crash banner with the build's compile date and binary name, appends
  them to `~/.afni.crashlog`, and exits 1. `-voxshift` has the same missing check
  (`:299`): `THD_open_dataset(NULL)` fails and the message prints the null pointer as
  `'(null)'` (glibc's `printf`): "Can't open -voxshift dataset '(null)'", exit 1.
- **Evidence:** read; verified 2026-10-12 with the oracle (`3dTshift -prefix o.nii -ignore`,
  `3dTshift -ignore`, `3dTshift -voxshift`); first seen by the clean-room implementer (spec
  §7.1, observed).
- **fMRIPrep:** none (it always gives `-ignore` a value).
- **larmorx:** both implementations stop with "-ignore needs an argument!" and exit 1 in both
  modes, as for the other options; the exit status is AFNI's. Not reproduced: the crash banner
  (build-specific text) and the line appended to the crash log in the home directory.
  `-voxshift` is not supported by either implementation (an expected divergence in both
  records), so its `'(null)'` message does not arise.
- **D13 / gap:** never reproduced (a null-pointer read). No gap.

### AFNI-26 † A failed write exits 0 — (e)
- **What:** 3dTshift ignores `DSET_write`'s result (`3dTshift.c:696`, `:709`) and exits 0.
  When a NIfTI output cannot be created (a missing or read-only directory),
  `nifti_image_write_engine` prints "** ERROR (nifti_image_write_engine): cannot open output
  file 'NAME'" (`nifti/nifti2/nifti2_io.c:7908-7912`, the NIfTI library's own message, never in
  colour, AFNI-21) and returns 1; `THD_write_nifti` returns it (`thd_niftiwrite.c:126-127`),
  `THD_write_3dim_dataset` returns False (`thd_writedset.c:238-240`), and nothing reads it.
  With `-verbose` AFNI then prints `++ Wrote output: NAME` of a file it did not write, as in
  AFNI-11. Shifts and copies alike. AFNI's own format (`-prefix sub/out`) is not affected:
  its writer creates the missing directory.
- **Evidence:** read; verified 2026-10-12 with the oracle (`-prefix nodir/out.nii`, `.nii.gz`,
  a copy, a read-only directory, `-verbose`); first seen by the clean-room implementer (spec
  §7.1, "A failed write", observed).
- **fMRIPrep:** none (its working directories exist). Were the write to fail, the node would
  still fail: Nipype checks that the output exists (`out_file`, `exists=True`,
  `nipype/interfaces/afni/base.py:145`; `FileNotFoundError` in `aggregate_outputs`,
  `nipype/interfaces/base/core.py:452-460`).
- **More cases** (found by the clean-room implementer's black-box runs, 2026-10-12; read
  since): a read-only file with `-overwrite` or `AFNI_DECONFLICT=O...`, a directory of the
  output's name (AFNI's existing-output tests are `THD_is_file`, a regular file:
  `thd_opendset.c:479`, `:493`, `3dTshift.c:539`, so a directory is no conflict, and renaming
  can choose a directory's name), a renamed output that cannot be written. A one-row dataset
  (AFNI-20) fails silently: AFNI's 1D text writer prints nothing.
- **larmorx:** both implementations check, in both modes and changing nothing on disk, whether
  AFNI's writer could open the output (a directory of that name; an existing file opened for
  writing without truncation; a new one created and removed; only refusals count: not found,
  not a directory, a directory, no permission, a read-only file system, and on Windows not a
  file another program holds open, which the write waits for): the replica's
  `larmorx_gpl_afni::cli::output::cannot_open`, the original's `larmorx_afni::output::cannot_open`
  (2026-10-12). By default: an error, exit 1, naming AFNI-26 (the replica's default refused a
  read-only file only where its rename failed until the same day: on Windows, after 2 s). With
  the switch: the NIfTI library's message with the name AFNI gives (none for a one-row
  dataset), nothing written, `-verbose`'s line, exit 0: AFNI's exit status and messages byte
  for byte on missing and read-only directories, read-only files with `-overwrite` and
  `AFNI_DECONFLICT`, a directory of the output's name, renaming onto one, `.nii` and `.nii.gz`,
  shifts and copies, relative, `./` and absolute names, `-verbose` (`errors/missing-directory*`
  in both records; the rest by hand). A write that fails after the file is opened (a full
  disk) stays an error in both modes: AFNI's messages then depend on where it failed, and it
  may leave part of a file. Not AFNI-26 but larmorx's own difference: an existing writable
  output in a directory that cannot be written, with `-overwrite`, which AFNI rewrites in
  place and larmorx cannot (its temporary file), an error in both modes.
- **D13 / gap:** done (item 5, decided: a switch for failures too).

### AFNI-15 † The build races under `make -j` — (b)
- **What:** AFNI's niml sub-make races in a parallel build; FSL's own `ld` on `PATH` also breaks
  the build.
- **Evidence:** verified (`scripts/build_afni_oracle.sh`).
- **fMRIPrep:** none.
- **larmorx:** the oracle script works around both.
- **D13 / gap:** no larmorx code. No gap.

## Restricted: AFNI 3dAutomask and 3dUnifize (source-derived)

> **Clean-room implementers: do not read this section.** Written from AFNI 25.2.09's source
> (NIH and MCW files), through [afni-automask.md](afni-automask.md) and
> [afni-unifize.md](afni-unifize.md). The clean-room originals' implementers work from
> `specs/3dAutomask.md` and `specs/3dUnifize.md`.

### AFNI-40 † An option's missing value crashes — (a)
- **What:** 3dAutomask's `-peels`, `-nbhrs`, `-clfrac`/`-mfrac`, `-SI`, `-dilate` and `-erode`
  read `argv[++iarg]` without checking it exists (`3dAutomask.c:139-245`), and so does
  3dUnifize's `-T2up` (`3dUnifize.c:1036`; its other options check). As the last argument,
  `strtod(NULL)`/`strtol(NULL)` crash: signal 11, AFNI's crash banner, exit 1. 3dAutomask's
  `-prefix`, `-apply_prefix` and `-depth` pass the NULL to `THD_filename_ok` instead: "-prefix
  (null) is illegal!", exit 1 (reproduced as is).
- **Evidence:** read; verified with the oracle for each option (2026-10-23); parity cases
  `errors/missing-value-*` (3dAutomask) and `errors/T2up-missing` (3dUnifize): AFNI crashes,
  the replica refuses, the messages before the crash compared.
- **fMRIPrep:** none.
- **larmorx:** the replica stops with one fatal line naming the option and AFNI-40, exit 1, in
  both modes, after the messages AFNI prints before the crash. Not reproduced: the crash banner.
- **D13 / gap:** never reproduced. No gap.

### AFNI-41 † `-nbhrs` outside 6..26 is silently 17 — (e)
- **What:** `-nbhrs` sets `nbhrs` directly; the range check reads `new_nbhrs`, which nothing
  sets, so it never runs (`3dAutomask.c:203-206`, `:276-283`); `THD_automask_set_peelcounts`
  replaces values outside 6..26 by 17 (`thd_automask.c:42-46`), and the peeling uses
  `MIN(18, peelthr)` (`:1335`), so 19..26 act as 18. The help: "should be between 6 and 26".
- **Evidence:** read; verified (2026-10-23; parity cases `options/nbhrs-*`: `nbhrs-5`, `-27`,
  `-0`, `-40` and `nbhrs-40-then-NN1`, each refused by default and bit-identical to AFNI with
  `reproduce`).
- **fMRIPrep:** none (it never passes `-nbhrs`).
- **larmorx:** refused by default (2026-10-23, rule B): after the option scan, a last `-nbhrs`
  value outside 6..26 is a fatal error naming the entry (exit 1, nothing read or written),
  whether or not `-NN1/2/3` then override it (AFNI's dead check meant to refuse it); `reproduce`
  keeps AFNI's behaviour (`THD_automask_set_peelcounts`' 17, the peeling's `MIN(18, ·)`), with a
  notice (`crates-gpl/larmorx-gpl-afni/src/cli/automask.rs`, `parse` and `run`).
- **D13 / gap:** done in the replica. The clean-room original follows from the spec (section 8
  of this handoff gives the behaviour to add).

### AFNI-42 † `-NN1/2/3` change the peeling threshold — (c?)
- **What:** `-NN1`, `-NN2`, `-NN3` also set `nbhrs` to 6, 18 and 26 (`3dAutomask.c:262-273`,
  "keep historic default of 17 for NN2 unless changed via NNx or nbhrs options"), overriding
  any `-nbhrs`. The help says "the default peeling processes still use NN2", true of the
  neighbourhood only: an explicit `-NN2` peels with 18 of 18 neighbours where the default peels
  with 17, and `-NN1` with 6.
- **Evidence:** read; verified (parity cases `options/NN*-dilate-erode-depth`,
  `options/nbhrs-then-NN2`).
- **fMRIPrep:** none.
- **larmorx:** AFNI's behaviour in both modes.
- **D13 / gap:** decided 2026-10-23 (decision log): rule C: AFNI's behaviour kept in both modes and documented (AFNI-44 shapes fMRIPrep's BOLD masks). Was: decide.

### AFNI-43 † `-peels 0` peels once — (c)
- **What:** `THD_automask_set_peelcounts`: `peelcount = (p > 0) ? p : 1`
  (`thd_automask.c:44`), so `-peels 0` peels once; the help: "Turn off by setting to 0".
- **Evidence:** read; verified (AFNI's `-peels 0` mask equals its `-peels 1` mask on fMRIPrep's
  BOLD reference of ds005040; parity case `defects/peels-0`; the site's worked example).
- **fMRIPrep:** none (it never passes `-peels`).
- **larmorx:** corrected by default: no peeling, named when the mask changes; `reproduce`
  peels once (`larmorx_gpl_afni::mask::MaskSettings::set_peelcounts`). The GPL replica of
  3dAutomask also names AFNI-43 where the mask is the same but the clustering messages differ
  (random testing, `afni-automask:20261025:118`).
- **D13 / gap:** done.

### AFNI-44 † The large-hole filling depends on the number of slices — (c?)
- **What:** the large-hole step runs when `nmm > 1 || jj > 0` (`thd_automask.c:388-393`), `jj`
  being the last value assigned to it, `rint(0.016 nz)`. With no axis of 94 voxels or more, a
  volume of 32 to 93 slices runs `THD_mask_fillin_completely(1)` (the small holes, until none is
  left) and one with fewer than 32 does not. Whether `jj > 0` was meant is not clear.
- **Evidence:** read. The parity cases meet both sides (the 40-slice phantoms and fMRIPrep's
  BOLD references, which run the step; the 2-slice and 2 × 2 × 2 inputs, which do not), all
  bit-identical to AFNI; no case isolates the step's effect.
- **fMRIPrep:** its BOLD references (most have 32 to 93 slices): AFNI's behaviour is what
  fMRIPrep gets.
- **larmorx:** AFNI's behaviour in both modes.
- **D13 / gap:** decided 2026-10-23 (decision log): rule C: AFNI's behaviour kept in both modes and documented (AFNI-44 shapes fMRIPrep's BOLD masks). Was: decide (probably keep: changing it changes fMRIPrep's masks).

### AFNI-45 † `-T2up` near 100 reads past the sorted values — (a)
- **What:** `mri_invertcontrast_inplace` (`mri_invert.c:44`): `ii = (int)rintf(nhist * uperc *
  0.01f); ucut = hist[ii]` reads `hist[nhist]` when the index rounds to `nhist`: at `-T2up 100`
  always, and for `u` near 100 when `nhist (1 − u/100) < 0.5`. `hist` is a `malloc` of `nvox`
  floats: what it holds there is memory never written (past the allocation when the whole image
  is in the mask). In AFNI's runs it read 0, which inverts every value to 0: the output is all
  zeros.
- **Evidence:** read; verified (2026-10-23; parity cases `defects/T2up-100`,
  `defects/T2up-99.99`; the site's worked example on fMRIPrep's BOLD reference of ds005040).
- **fMRIPrep:** none (it uses the default 98.5).
- **larmorx:** by default the 100th percentile (the largest sorted value), named;
  `reproduce` fills the read with 0 (D13's deterministic fill), named
  (`larmorx_gpl_afni::unifize::invert_contrast`).
- **D13 / gap:** done.

### AFNI-46 † `-T2` on a small 2D image crashes — (a)
- **What:** with `-T2`, the automask of a 2D image smaller than 16 × 16 is NULL
  (`thd_automask.c:2104`); `mri_invertcontrast_inplace` computes it again and dereferences it
  (`3dUnifize.c:1105-1106`, `mri_invert.c:28-34`): signal 11, exit 1.
- **Evidence:** read; verified (parity case `errors/slice-small-T2`).
- **fMRIPrep:** none.
- **larmorx:** an error (exit 1) in both modes, after AFNI's messages.
- **D13 / gap:** never reproduced. No gap.

### AFNI-47 † A thin volume of more than a million voxels reads past its scale image — (a)
- **What:** above 1,000,000 voxels the local white-matter level is computed on a half-size copy
  (`3dUnifize.c:557`). Halving keeps at least one voxel per axis and doubling keeps an axis of 1
  at 1 (`:166-168`, `:227-229`), so an axis of 2 or 3 voxels comes back as 1: the scale image is
  smaller than the input, and `mri_WMunifize` reads it with the input's indices, past its end
  (`:570-576`); `-ssave` writes it the same way.
- **Evidence:** read; verified on a 720 × 720 × 2 phantom (parity case `defects/slab`): AFNI
  crashed (signal 11) reading past the scale image in every run of 2026-10-23; the case
  compares its messages before the crash and is an expected divergence (with other memory
  AFNI would instead multiply the second slice by whatever it reads).
- **fMRIPrep:** none.
- **larmorx:** by default the half-size image is brought back to the input's grid, named;
  `reproduce` reads AFNI's smaller image linearly with 0 past its end, named
  (`larmorx_gpl_afni::unifize::double_up`).
- **D13 / gap:** done.

### AFNI-48 † `-T2` three times leaves the output inverted — (e)
- **What:** `do_T2 == 1` inverts back, `do_T2 == 2` clips the bright edges instead
  (`3dUnifize.c:1193-1198`); a third `-T2` does neither. The help documents once and twice.
- **Evidence:** read; verified (parity cases `options/T2-T2-T2` and `T2-x4`, refused by
  default and bit-identical to AFNI with `reproduce`; `T2-x3-EPI` runs in both modes, as `-EPI`
  sets `do_T2` itself and its path does not use it).
- **fMRIPrep:** none.
- **larmorx:** refused by default (2026-10-23, rule B): `do_T2 >= 3` without `-EPI` is a fatal
  error naming the entry, before the input is read; `reproduce` keeps AFNI's behaviour (neither
  `do_T2 == 1`'s inversion back nor `do_T2 == 2`'s clipping), with a notice
  (`crates-gpl/larmorx-gpl-afni/src/cli/unifize.rs`).
- **D13 / gap:** done in the replica. The clean-room original follows from the spec.

### AFNI-49 † `-clfrac`'s default in 3dUnifize's help — (f)
- **What:** the help gives the default as 0.1 and then says it was raised to 0.2 in 2016
  (`3dUnifize.c:818-822`); the code uses 0.2 (`:659`).
- **Evidence:** read.
- **fMRIPrep:** none (it passes 0.2).
- **larmorx:** 0.2; `docs/api/afni-unifize.md` says so.
- **D13 / gap:** not D13.

### AFNI-75 † `-EPI`'s ball of neighbours grows without bound on tiny voxels — (c)
- **What:** with `-EPI`, 3dUnifize sets the radius of its local-percentile ball to
  `18.3 / cbrt(|dx dy dz|)` voxels, at least 4.14 (`3dUnifize.c:1060-1068`, voxel sizes in mm;
  `-Urad` and `-rbt` are overridden), with no upper bound; `mri_local_percmean` builds the whole
  ball with `MCW_spheremask(1,1,1,radius)` before using it (`:300-302`, `:425-427`;
  `edt_buildmask.c`), looping over a cube of `(2 radius + 1)³` offsets. A header in micrometres
  (`xyzt_units` 3) makes the voxels 1000 times smaller than they look: a radius of about 6100
  voxels, about 10¹² points of 10 bytes, whatever the image's size.
- **Evidence:** measured (differential random testing, 2026-10-25): `afni-unifize:20261025:89`,
  `:118` and `:226` (4D inputs of 25×32×23×6, 15×12×28×4 and 10×30×27×5 voxels in micrometres,
  with `-EPI`): AFNI exceeded the case's 3 GiB limit in the replica's comparison and ran past
  600 s in the original's; the ball needs about 10¹³ bytes (beyond any machine). The replica's
  `sphere(radius)` is AFNI's loop, so its `reproduce` does the same.
- **fMRIPrep:** none.
- **larmorx:** the method is kept (rule C: the radius is AFNI's design for EPI voxels; the
  memory is the work asked for). By default the GPL replica computes the ball's bytes before it
  is built (`larmorx_gpl_afni::unifize::ball_bytes`: `4/3 π r³` points, 24 bytes each while the
  offsets grow, 4 more per worker's buffer) and, when they exceed the machine's physical memory or
  `LARMORX_MEMORY_LIMIT`, stops at once with the GiB needed, the radius and the voxel sizes, and
  the likely cause ("a header whose units are micrometres ..."), naming AFNI-75; every case that
  fits is unchanged, bit for bit. `reproduce` attempts it as AFNI does. Permanent case
  `difftest/epi-ball-beyond-any-machine` (`afni-unifize:20261025:89`) expects the guard's error;
  neither AFNI nor `reproduce` runs on it. Decided 2026-10-25 by the rules, as ANTS-162 (the
  orchestrator's decision of that day: a guard wherever a size grows the same way).
- **D13 / gap:** the clean-room original of 3dUnifize (`crates/larmorx-afni`) has no such guard:
  its spec needs the black-box behaviour ("-EPI changes -Urad to N voxels", N growing as the
  voxels shrink; on micrometre voxels AFNI exhausts memory) and the guard, then its agent.

### AFNI-01 †, extended to 3dAutomask and 3dUnifize
- **What:** 3dAutomask averages a series' sub-bricks through `THD_extract_array`
  (`thd_median.c:273-308`), whose positive-factor test (`thd_dsetto1D.c:187-191`) drops a
  negative factor and its magnitude; 3dUnifize's `-EPI` median goes through the same routine
  (`thd_median.c:35-38`) while each volume is scaled with its factor, so a series with a
  negative `scl_slope` unifizes to all zeros.
- **Evidence:** read; verified (parity cases `defects/negative-slope-4d` of 3dAutomask and
  `defects/EPI-negative-slope` of 3dUnifize).
- **larmorx:** both replicas apply the factor by default, named whenever a negative factor is
  met (with the number of mask voxels it changes, in 3dAutomask); `reproduce` drops it.
- **D13 / gap:** done.

## Restricted: AFNI 3dvolreg (source-derived)

> **Clean-room implementers: do not read this section.** Written from AFNI 26.3.05's source (MCW's
> files, CC BY 4.0, and NIH's), through [afni-volreg.md](afni-volreg.md). The clean-room
> original's implementer works from `specs/3dvolreg.md`.

### AFNI-86 to AFNI-99: 3dvolreg (AFNI 26.3.05) †

Found while translating AFNI 26.3.05's `3dvolreg` (`3dvolreg.c`, `mri_3dalign.c`, `mri_lsqfit.c`,
`thd_rot3d.c`, `thd_shear3d.c`, `thd_shift2.c`, `edt_blur.c`, `thd_rotangles.c` and the routines
they call; the same text in 25.2.09) for the replica (2026-11-06 and 07; the restricted findings
[afni-volreg.md](afni-volreg.md) have the mechanisms and the measurements, the replica's probe
`validation/probes/afni-volreg-trace/`). AFNI-86: `VL_command_line` tests
`strncmp(Argv[Iarg],"-noclip",4)` before `strcmp(...,"-nocoarserot")`. AFNI-87: the byte output
goes through `mri_to_byte`, which scales each image from its own range by `255.9/(max - min)`.
AFNI-88: `Argv[++Iarg]` read without a check by `-params`, `-maxite`, `-x_thresh`, `-rot_thresh`,
`-delta`, `-final`, `-twoblur`, `-zpad`, `-prefix`, `-dfile`, `-1Dfile`, `-base`, `-coarse`,
`-edging`, `-weight`, `-tshift`, `-maxdisp1D`; `-savedisp` tests `++Iarg > Argc` (one too late).
AFNI-89: `mri_3dalign_setup`'s `mri_startup_lsqfit` fails ("vectors are all 0"), its NULL basis is
used by `mri_3dalign_one`. AFNI-90: `VL_prefix`, `VL_dfile`, `VL_1Dfile` are `char[256]` filled by
`strcpy`, `-weight`'s name `memcpy`'d into `char dname[256]` (`_FORTIFY_SOURCE` aborts);
`MCW_strncpy(VL_dmaxfile, ..., 998)`. AFNI-92: `THD_automask_set_clipfrac(0.333f)` for `-maxdisp`
is never reset before `new_get_best_shiftrot`'s automask. AFNI-93: `voldif`'s and `new_voldif`'s
region (the voxels at least `(num+1)·del` from every face) is empty on a thin volume, every score
0, the first candidate kept. AFNI-94: `new_get_best_shiftrot` halves `del` for its subsampled
search (`nx`, `ny` and `nz` all at least 120): `del` 1 becomes 0 and the search loop never moves.
AFNI-95: the "two -base" test is `VL_imbase != NULL || VL_nbase > 0`. AFNI-96: `-rotparent`'s
`atr->fl[0..2]` read from `THD_find_float_atr` without a NULL or length test. AFNI-97:
`fft_shift2` (`thd_shift2.c`) zero-fills `f` and `g` when both shifts exceed the row, without the
`g != NULL` test of the other `*_shift2`; `apply_xshear`, `apply_yshear`, `apply_zshear`
(`thd_rot3d.c`) pass `g = NULL` and the previous pair's `a1` for the last of an odd count of rows
(gdb: `memset` in `fft_shift2` under `apply_3shear`). AFNI-98: the messages print `Argv[Iarg]`,
past the options after `-input`. AFNI-99: `VL_get_displacments` and the `-maxdisp` loop convert
`VOLREG_MATVEC` with `DBLE_mat_to_dicomm` (signed) but take the positions from
`THD_3dind_to_3dmm_no_wod` (DICOM-valued along each axis, unsigned). Cases: the replica's record
`afni-volreg-replica` (its `errors/`, `defects/`, `edge cases/`, `twopass/`, `datatypes/`,
`outputs/` and `fmriprep/` categories), the permanent random-testing cases
`validation/difftest/cases/afni-volreg/`, the unit tests of `larmorx-afni-replica` (`volreg`,
`shift`, `cli::volreg`) and the golden cases `3dvolreg.*`.

## Restricted: FSL mcflirt (source-derived)

> **Clean-room implementers: do not read this section.** Written from FSL 6.0.7.17's source
> (FSL Licence), through [fsl-mcflirt.md](fsl-mcflirt.md); file:line refer to `fsl-mcflirt`
> 2111.0, `fsl-newimage` 2203.12 and `fsl-miscmaths` 2203.2. The clean-room original's
> implementers work from `specs/mcflirt.md`, which describes the behaviours they need.

### FSL-01 † The last volume is not initialised from the previous one — (c)
- **What:** after volume `i`, the next volume's first stage starts from `finalmat` only if
  `i' < no_volumes - 1` (`mcflirt.cc:453-455`): an off-by-one that leaves the last volume of
  the series starting from the identity.
- **Evidence:** read; verified (six identical displaced volumes: matrices 0 and 5 identical,
  1-4 not; with `-fudge` all six identical); spec §5.4.
- **fMRIPrep:** every run's last volume (its first stage starts farther from the answer).
- **larmorx:** reproduces (`larmorx_mri::hmc::estimate::chains`).
- **D13 / gap:** initialise it from its predecessor like the others; warn; switch. **Gap.**

### FSL-02 † The correlation's weight count is inflated — (c)
- **What:** in `p_normcorr_smoothed` (`costfns.cc:1788-1902`, likewise the sinc variant) the
  weight count `num` is added to `numA` after each row and `numA` to `numB` after each slice,
  but neither is reset: the final count is a running sum of running sums, about 10⁴ times the
  true weight sum on a 4 mm grid. In `sumxy/(num-1.0) - (sumx*sumy)/(num*num)` (`:1894`) the
  mean terms vanish, so the "normalised correlation" is effectively uncentred. The unsmoothed
  `p_normcorr` counts correctly.
- **Evidence:** read; verified indirectly (a ramp shifted along x is realigned by default, not
  with `-smooth 0`); spec §6.4.
- **fMRIPrep:** every run (normcorr with smoothing is the default). The same function serves
  FLIRT's `-cost normcorr`.
- **larmorx:** reproduces (`larmorx_mri::hmc::cost`).
- **D13 / gap:** decided 2026-10-23 (decision log): rule C: mcflirt's behaviour kept by default, since correcting it was measured to bring no gain against the ground truth; the corrected count stays available (`normcorr_count="weights"`). Was: **decide** (Decisions, item 4): the fix changes the cost of every run.

### FSL-03 † In-plane mode pads the first stage twice — (c), (f)
- **What:** `main` applies `fix2D` to the 8 mm grid (`mcflirt.cc:693`) and `correct` applies it
  again to its copy (`:411-412`), so the stage-1 reference gets two replicated slices at each
  end, the others one. (f) The mode prints `Params:` and `Tolerances:` to stderr for every
  volume, unconditionally (`:238-244`).
- **Evidence:** read; verified on a 4-slice slab; spec §12.
- **fMRIPrep:** none (thin slabs only).
- **larmorx:** reproduces (`larmorx_mri::hmc::estimate`, `estimate.rs:336`).
- **D13 / gap:** pad once; switch. **Gap.**

### FSL-04 † `-gdt` is broken — (c), (a)
- **What:** test volumes are replaced by their gradient, but the reference's gradient is
  computed into a temporary and discarded (`mcflirt.cc:434-440,700-705,728-734`). The saved
  reference is named `grefvol_` glued to the whole `-out` string, so an absolute `-out` gives an
  invalid name and mcflirt aborts.
- **Evidence:** read; verified (`real/ds000005/opt-gdt`).
- **fMRIPrep:** none.
- **larmorx:** refused by default in both implementations (exit 1, the notice names FSL-04);
  the replica reproduces it with `reproduce` (the gradient images registered to the plain
  reference, `grefvol_` written), bit-identical to mcflirt on a relative `-out`
  (`edge/gdt` of the replica's record).
- **D13 / gap:** done (2026-10-24).

### FSL-05 † Options that do nothing — (e)
- **What:** `-scaling` sets a value nothing reads (`estimate_scaling`, `mcflirt.cc:286-294`, is
  never called); `-hist` sets an unused flag; `eval_costs` (`:556-566`, a hard-coded
  `/usr/people/prb/...` path) is unreachable. `-edge` is not an option at all
  (`Globaloptions.cc`), so the edge-detection branches (`:430-433`, `:695-699`) are dead.
- **Evidence:** read; verified (`-edge` rejected).
- **fMRIPrep:** none.
- **larmorx:** accepts `-scaling` and `-hist` silently; rejects `-edge`, as mcflirt does.
- **D13 / gap:** warn that `-scaling` and `-hist` have no effect; switch (exact silence).
  **Gap.**

### FSL-06 † An unknown `-cost` keeps normcorr — (e)
- **What:** an unknown cost name keeps NormCorr, with a message only when `-report` came earlier
  (`Globaloptions.cc:232-253`).
- **Evidence:** read; verified.
- **fMRIPrep:** none.
- **larmorx:** reproduces (`larmorx_mri::cli::hmc`).
- **D13 / gap:** refuse an unknown cost; switch. **Gap.**

### FSL-07 † Numbers read with `atoi`, `-help` alone exits 1 — (e)
- **What:** `-refvol`, `-stages`, `-dof`, `-bins` and `-fov` are read with `atoi` (`abc` is 0,
  `-fov 10.5` is 10; `Globaloptions.cc:228-231`), `-smooth` and `-rotation` with `atof`; fewer
  than 3 arguments print the usage and exit 1, so `mcflirt -help` exits 1; an unknown option in
  last position is reported as "Lacking argument" (checked first).
- **Evidence:** read: `Globaloptions.cc:77-284`; verified.
- **fMRIPrep:** none.
- **larmorx:** reproduces (`larmorx_mri::cli::hmc`).
- **D13 / gap:** refuse values that are not numbers; `-help` exits 0; switch. **Gap.**

### FSL-08 † `-stats`: end slices and names — (c), (e)
- **What:** (c) the mean, variance and sigma loops run `z = 1 … nz-2` (`mcflirt.cc:569-618`), so
  the first and last slices stay 0. (e) The names are the raw `-out` string plus `_meanvol`
  etc., with the image extension added by the writer: `x.nii.gz_meanvol.nii.gz`; nipype looks
  for `x_variance.nii.gz` (PIPE-15).
- **Evidence:** read; verified.
- **fMRIPrep:** none (not used).
- **larmorx:** corrected by default in both implementations: every slice, and the `-stats` and
  `-meanvol` images named after the stem of `-out` (`x_meanvol.nii.gz`, `x_mean_reg.nii.gz`);
  `reproduce` gives mcflirt's slices and names (`larmorx_mri::hmc::stats::temporal`,
  `larmorx_mri::cli::hmc::write_outputs`; the replica's notice for `-meanvol` alone since
  2026-10-25).
- **D13 / gap:** none.

### FSL-09 † Output types and conversion — (c), (a)
- **What:** the output type comes from `dtype(inputfname)` and `closestTemplatedType`
  (`generalio.cc:525-575`): int8 becomes uint8, so negative values are lost; float values are
  converted with a plain C cast (`newimage.h:884-892`): truncation toward zero, no clamping, so
  values beyond the type's range are undefined.
- **Evidence:** read; verified (int16 output = truncated float32).
- **fMRIPrep:** none (it reads only the matrices).
- **larmorx:** reproduces the types and the truncation, and saturates out-of-range values
  (`larmorx_mri::hmc::image::output_type` and the conversion after it).
- **D13 / gap:** int8 stays int8; values rounded to nearest and clamped (to confirm); switch.
  **Gap.**

### FSL-10 † Units forced to millimetres and seconds — (c)
- **What:** `set_fsl_hdr` (`newimageio.h:331-374`) writes `xyzt_units` mm and s whatever the
  input, while `pixdim[4]` is copied: a TR of 2000 in milliseconds comes out as 2000 s.
- **Evidence:** read; verified (ds003345, units 18).
- **fMRIPrep:** inputs with a TR in milliseconds (the corrected series only; fMRIPrep reads the
  matrices).
- **larmorx:** reproduces (`larmorx_mri::hmc::image`, `image.rs:315`).
- **D13 / gap:** keep the input's time unit; switch. **Gap.**

### FSL-11 † `FSLOUTPUTTYPE` is required — (e)
- **What:** without `FSLOUTPUTTYPE`, mcflirt fails (exit 1) at the first image it saves, after
  writing the `.mat` files (`generalio.cc:150-174`).
- **Evidence:** read; verified.
- **fMRIPrep:** none (nipype sets it).
- **larmorx:** writes `.nii.gz` (expected divergence `no-fsloutputtype`).
- **D13 / gap:** decided 2026-10-23 (decision log): larmorx's behaviour kept (the safer one). Was: **decide** (item 5: no switch proposed).

### FSL-12 † Impossible inputs abort late — (a)
- **What:** a reference with another voxel count aborts in the final resampling ("Attempted to
  copydata with non-matching sizes", `newimage.cc:362-369`) after the whole estimation, before
  any matrix is written; `-stages 0` with `-reffile` never reads the reference and aborts
  (`mcflirt.cc:655-660`); an out-of-range `-refvol` aborts ("Invalid t index").
- **Evidence:** verified.
- **fMRIPrep:** none.
- **larmorx:** refuses before any work (exit 1).
- **D13 / gap:** never reproduced. No gap.

### FSL-13 † `.mat` directory quirks without `-mats` — (e)
- **What:** the reference volume's identity is written whenever `-mats`, `-plots`, `-rmsrel`
  or `-rmsabs` is given; with `-rmsrel` or `-rmsabs` alone the `.mat` directory holds only that
  file; with `-plots` alone no directory exists and the write goes to `"/MAT_xxxx"`, failing
  silently (`mcflirt.cc:519-536`).
- **Evidence:** read; verified (`syn/cli/{rmsrel,plots}-only`).
- **fMRIPrep:** none.
- **larmorx:** reproduces the lone file; writes nothing for `-plots` alone
  (`larmorx_mri::cli::hmc::write_outputs`).
- **D13 / gap:** create the directory only with `-mats` (to confirm); switch. **Gap.**

### FSL-14 † One NaN voxel makes the matrix NaN — (c)
- **What:** the volume's centre of mass (`newimage.cc:1464-1477,1537-1594`) includes NaN
  voxels, so one NaN voxel makes the centre, the volume's matrix, its `.par` line and the `.rms`
  values involving it NaN, and its corrected volume the background value.
- **Evidence:** verified (spec §12).
- **fMRIPrep:** BOLD series with a NaN voxel (rare: most writers have none).
- **larmorx:** reproduces (`larmorx_mri::hmc::rigid` and the centre of mass).
- **D13 / gap:** leave non-finite voxels out of the centre and the cost (to confirm); warn;
  switch. **Gap.**

### FSL-15 † `-init` affects only the final resampling — (c)
- **What:** `initmat` is reset to the identity before the stages (`mcflirt.cc:707`); `-init` is
  read only for the final resampling (`:769-774,787-804`), so the matrices are the same with
  and without it.
- **Evidence:** read; verified.
- **fMRIPrep:** none.
- **larmorx:** reproduces, in both implementations.
- **D13 / gap:** decided 2026-10-24, rule C: mcflirt's help says "initial transform matrix to
  apply to all vols", which is what it does (the final resampling); a pipeline that passes
  `-init` gets the composed resampling it asked for. Kept and documented. Was: **decide**
  whether an "initial transform" should start the search.

### FSL-16 † Rotations are not quite orthogonal — (d)
- **What:** `make_rot` stores `theta = norm2(angl)` in a float while `axis = angl/theta` is
  double (`miscmaths.cc:899-939`), so the axis is not exactly unit length and rotations are
  orthogonal only to about 1e-8 (the in-plane mode's `.par` shows `tz ≈ 7e-6` where the matrix
  has none).
- **Evidence:** read; verified (`syn/motion/small/2d`).
- **fMRIPrep:** every run (negligible).
- **larmorx:** reproduces (to follow mcflirt's search path).
- **D13 / gap:** not D13; a D11 option.

### FSL-17 † The implementation differs from its paper and comments — (f)
- **What:** Jenkinson et al. (2002) blur both images at each scale and optimise with Powell's
  method; mcflirt resamples only the reference, without blurring, and runs one sweep of
  line searches in a function named `powell_opt` with no direction update
  (`mcflirt.cc:199-218`). The tolerance comment says "0.02 scale"; the code says 0.002
  (`:173-188`).
- **Evidence:** read; spec §15.
- **fMRIPrep:** every run (this is mcflirt's algorithm).
- **larmorx:** follows the implementation.
- **D13 / gap:** not D13; better algorithms are D11 options (`docs/api/mri-hmc.md`).

### FSL-18 † Woods' cost squares the bin counts — explained, not a defect
- **What:** the Woods cost sums `Sqr(num[b])*stdev/sum[b]` (`costfns.cc:1456-1561`). Since
  `sum[b]/num[b]` is the bin's mean, that is `n_b σ_b / μ_b`, Woods' criterion: not a defect
  (read while translating the replica, 2026-10-24).
- **Evidence:** read.
- **fMRIPrep:** none (Woods registers no BOLD run, for mcflirt or larmorx).
- **larmorx:** reproduces (both implementations; the replica bit for bit).
- **D13 / gap:** decided 2026-10-24, rule C: not a defect; kept. Was: **decide.**

### FSL-20 † An uncreatable `.mat` directory ends the run with status 0 — (e)
- **What:** `Log::establishDir` (`Log.cc`) makes `<out>.mat` (adding `+` while the name exists);
  `decompose_mats` (`mcflirt.cc:489-494`) prints "Error! Could not create directory ... No
  write permission" for a permission error and goes on, but for any other error (a missing
  parent directory: `-out missing/out -mats`) `establishDir` prints "Error!: Unknown Log
  directory return value" and calls `exit(0)`: no matrices, `.par`, `.rms` or corrected series,
  and success reported.
- **Evidence:** read; verified (`edge/out-dir-missing` of the replica's record).
- **fMRIPrep:** none (its `-out` is in an existing work directory).
- **larmorx:** the replica (2026-10-24): an error, exit 1, naming FSL-20 (rule B: the input
  cannot be honoured, and mcflirt reports success); `reproduce` gives mcflirt's message and exit
  0. The clean-room original: to be specified (`specs/mcflirt.md`, the spec writer).
- **D13 / gap:** done in the replica; the original's is open.

### FSL-21 † Histogram costs with fewer than 8 bins have none — (a)
- **What:** the histogram costs get `no_bins / scaling` bins at each stage (`usrsetscale`,
  `mcflirt.cc`; `Costfn::set_no_bins`, `costfns.cc:3622-3661`), so with `-bins` below 8 the
  first (8 mm) stage has none, and below 4 every stage. With no bins, `mutualinfo`, `normmi`
  and `woods` compute a degenerate cost and the search ends at arbitrary matrices (every
  volume the same, or tens of millimetres away; deterministic); `corratio` folds its last bin
  into index -1 (`numy[no_bins-1] += numy[no_bins]`, `costfns.cc:1269-1274`), before its arrays,
  and glibc aborts when they are freed ("double free or corruption (out)", signal 6) at the
  first cost evaluation.
- **Evidence:** read; verified (`edge/bins4-mutualinfo`, `edge/bins1-normmi`,
  `edge/bins2-corratio` of the replica's record).
- **fMRIPrep:** none (it runs normcorr).
- **larmorx:** the replica (2026-10-24): refused by default before any work (rule B: a
  histogram needs at least one bin; mcflirt silently returns arbitrary matrices or corrupts its
  heap), the notice names FSL-21; `reproduce` gives mcflirt's matrices bit for bit and, for
  `corratio`, its abort (when the out-of-bounds write is non-zero, as at every real
  evaluation). The clean-room original: to be specified.
- **D13 / gap:** done in the replica; the original's is open.

### FSL-65 † An output text file that cannot be opened: status 0, or silently missing — (e)
- **What:** mcflirt writes its text outputs through plain file streams after the estimation:
  `decompose_mats` (`mcflirt.cc:460-560`) opens `<out>.par` first (with `-plots`), makes the `.mat`
  directory (FSL-20), writes the `.rms` files without checking that they opened, then, volume by
  volume, the `MAT_` file and the `.par` line; at the first `.par` line it tests the stream and,
  when it failed to open, prints "error: unable to open output file!" and calls `exit(0)`
  (`mcflirt.cc:526-531`, `:542-547`). So an unopenable `.par` ends the run with status 0 after
  `MAT_0000` and the `.rms` files, without the corrected series; an unopenable `.rms` is silently
  not written.
- **Evidence:** read; verified (2026-10-30, `validation/investigations/specs-memory/mcflirt_fsl20_21.py`:
  a directory named `o.par` with `-mats -plots -rmsrel`, `-plots` alone and `-mats -plots -refvol 0`;
  directories named `o_rel.rms` and `o_abs_mean.rms`; `-plots` with a missing parent directory).
- **fMRIPrep:** none (it writes no `.par` through mcflirt into a blocked name; its `-out` is in an
  existing work directory).
- **larmorx:** the clean-room original (2026-10-30) and the replica (2026-10-30, the same day):
  an error by default (exit 1, the file and FSL-65 named, nothing of the step written; every text
  output opened, the `.mat` directory made, before any is written, what the step made removed; the
  replica keeps a file that existed until it writes it); mcflirt's behaviour with `reproduce` (the
  replica writes in mcflirt's order: the `.par` file opened first, the `.mat` directory, the `.rms`
  files line by line, then each volume's `MAT_` file and `.par` line; an unopenable `.par` ends at
  volume 0's line with mcflirt's message and status 0, after `MAT_0000` and the `.rms` files; an
  unopenable `.rms` not written) (`specs/mcflirt.md` §10.6; the 33 cases of §14.1 in both suites).
  The replica's earlier code wrote the `.par` file whole at the end, so an unopenable one went
  unnoticed and the run wrote everything else with status 0 in both modes.
- **D13 / gap:** none.
  clean-room original's (its spec).

### FSL-66 † A negative `-bins` crashes mcflirt, whatever the cost — (a)
- **What:** `-bins` is read with `atoi` (FSL-07) and each stage calls `set_no_bins(no_bins /
  scale)` (`mcflirt.cc:350`, integer division toward zero) for every cost function;
  `Costfn::set_no_bins` (`costfns.cc:3622-3661`) allocates `new int[(no_bins+1)*(no_bins+1)]` and
  `new int[no_bins+1]` and sizes a table with `10*N/(no_bins+1)`. With −1 bins the division by 0
  raises `SIGFPE`; with −2 or fewer `new int[no_bins+1]` of a negative length throws
  `std::bad_array_new_length`, uncaught (abort). So `-bins` −8 to −15 (stage 1 has −1), −4 to −7
  with two stages or more (stage 2 has −1), and −16 or less end the run with a signal before any
  output; −1 to −3 give 0 bins in every stage (FSL-21's case for the histogram costs, harmless for
  `normcorr` and `leastsquares`).
- **Evidence:** read; verified (2026-10-30, `mcflirt_fsl20_21.py`: `-bins -8` and `-bins -4 -stages
  2` killed by signal 8, `-bins -16` with `normcorr` and `mutualinfo` signal 6 with
  `bad_array_new_length`, `-bins -1` runs).
- **fMRIPrep:** none.
- **larmorx:** both implementations since 2026-10-30: refused by default before any work (rule B:
  a negative number of bins makes no sense, and mcflirt crashes on most of them), exit 1, every
  cost, `-stages` 1 or more; with `reproduce`, where mcflirt crashes (a stage with −1 bins: SIGFPE;
  −2 or fewer: `std::bad_array_new_length`, its two `terminate` lines printed) an error saying how
  mcflirt ends, exit 1, nothing written; mcflirt's run where it does not (−1 to −3 with `normcorr`
  and `leastsquares`, FSL-66 named) (`specs/mcflirt.md` §12.1). The replica checks the stage's bins
  where mcflirt prepares them (`Costfn::set_no_bins`, for every cost), so a one-volume series
  without `-reffile` (nothing registered) runs as mcflirt.
- **D13 / gap:** none.

### FSL-22 † The background value sorts NaNs: undefined order — (a)
- **What:** newimage's `calc_bval` (`sort(hist.begin(), hist.end()); return hist[numbins/10]`)
  sorts the 2-voxel border with `operator<`; with NaN voxels that is not a strict weak ordering,
  undefined behaviour in C++. libstdc++'s introsort then leaves a position-dependent order, so the
  pad value of mcflirt's output (and of `affine_transform`'s) is arbitrary.
- **Evidence:** the NaN matrix (`validation/probes/fsl-mcflirt-affine-trace/nan_matrix.py`):
  inputs with NaN background voxels in `reproduce`, 32 of 160 cases, the output images of
  volumes whose matrix is NaN padded with another value (2026-10-25); with libstdc++'s order
  reproduced, 160 of 160 give mcflirt's bytes (2026-10-26). The sort equals libstdc++'s
  `std::sort` on 768 seeded vectors with and without NaNs (GCC 11.4 and 14.3;
  `validation/probes/libstdcxx-sort/`).
- **fMRIPrep:** none (its inputs have no NaN).
- **larmorx:** NaNs sorted last by default (defined, the same on every platform; D13: undefined
  behaviour is never reproduced by default). `reproduce` exact (SGI STL's sort), 2026-10-26:
  `calc_bval` sorts as libstdc++'s `std::sort` does, move for move
  (`larmorx_nc_core::stdsort::sort_f32_checked`, written from the SGI STL's introsort, under its
  HP/SGI permission notice, with libstdc++'s pivot step and every index checked; where
  libstdc++'s loops would leave the vector, NaNs last, named). The decision of 2026-10-25 ("not
  emulated": libstdc++'s code is GPL-3.0) rested on copying libstdc++; the emulation copies none
  of it (orchestrator, 2026-10-26).
- **D13 / gap:** done (2026-10-26): both modes name FSL-22 where NaN border voxels make the
  order undefined (mcflirt's final resampling and `-meanvol`).

## Restricted: FSL BET, FLIRT, FAST, topup, fslmaths, fslstats and prelude (source-derived)

> **Clean-room implementers: do not read this section.** Written from FSL 6.0.7.17's source
> (FSL Licence) through [fsl-bet.md](fsl-bet.md), which has the `file:line` references
> (fsl-bet2 2111.8, fsl-meshclass 2111.0 and FSL's image libraries); clean-room implementers
> read `specs/bet.md` instead.

### FSL-40 † Names lose their first `.hdr` — (e)
- **What:** bet2 erases `.hdr` wherever it appears in the input and output names (a directory
  `x.hdr/` is read as `x/`), and for a name containing `.img` erases at `.hdr` again: with `.img`
  and no `.hdr` that throws `std::out_of_range`, uncaught.
- **Evidence:** read; verified (`defects/hdr-in-name`, `bet2/img-output`).
- **fMRIPrep:** none.
- **larmorx:** removes a trailing image extension only; `reproduce` erases as FSL does and,
  where FSL aborts, refuses with FSL's message.
- **D13 / gap:** rule A. No gap.

### FSL-41 † No voxel for the median intensity — (a)
- **What:** the median within-brain intensity is the largest of the lower half of the voxels
  strictly between `t2` and `t98` inside the initial sphere; with none (a constant or binary
  image) FSL dereferences an empty vector and crashes.
- **Evidence:** read; verified (`bet2/constant`: FSL ends by SIGSEGV).
- **fMRIPrep:** none.
- **larmorx:** refused by default, after FSL's messages; `reproduce` took the median as 0 (FSL's
  defined part: everything before and after the read), named FSL-41 and wrote bet2's outputs
  (D13's rule for failure cases, 2026-10-11; done 2026-10-25).
- **FSL 6.0.7.23** (2026-10-29): fixed upstream: fsl-bet2 2111.9 takes the robust maximum as the
  median of an empty list ("Safe option here is to set the median to the robust max"; it lets
  `--binaryMask` work on binary masks). The replica follows it in both modes and names FSL-41 no
  more. A constant image still crashes FSL 6.0.7.23, later, in the mask's fill from the surface's
  NaN centre (FSL-43): the default refuses there, naming FSL-43; `reproduce` does not fill.
- **D13 / gap:** done (fixed upstream).

### FSL-42 † Meaningless numeric options are used — (e)
- **What:** bet2 checks `-f` and `-g` against their ranges only (NaN passes); `-r`, `-w`, `-c`
  and `--parameter_d1/d2` not at all: NaN or infinite values, a negative radius or a smoothness
  of 0 or less are computed with (the surface diverges or FSL crashes).
- **Evidence:** read; verified (`defects/nan-f`, `defects/negative-r`, `defects/zero-w`).
- **fMRIPrep:** none.
- **larmorx:** refused by default, naming the value; `reproduce` computes as FSL does (where FSL
  then crashes in its fill: FSL-43's crash class).
- **D13 / gap:** rule B (decided 2026-10-24). No gap.

### FSL-43 † A mask's fill starts outside the image — (a)
- **What:** the fill of the brain mask (bet2) and of every surface's mask (betsurf) starts at the
  truncated centroid of the vertices, written without a bounds check; on a single slice the
  centroid lies one voxel below it and FSL writes and reads beside the volume's buffer (and goes
  on); far outside, or at a NaN centroid (a diverged surface), it writes far from the buffer and
  crashes.
- **Evidence:** read; verified (`defects/2d`: voxel `47 55 -1`, FSL's outputs written;
  `defects/nan-f`, `defects/zero-w`: FSL crashes);
  random testing of the version update (2026-10-29, cases 661, 1297, 1308,
  80): a real centroid several voxels outside does not make FSL crash as a rule; FSL's fill
  checks each neighbour's coordinate along its own axis only and reaches a point by `value`'s
  linear index, so a point outside the image is another voxel of the volume (the start `1 -4 0`
  before a 3 × 6 × 4 image reaches every voxel through its neighbour one slice up: FSL 6.0.7.17
  and 6.0.7.23 fill the whole image) or memory beyond it (case 80: 6.0.7.17 crashes, 6.0.7.23
  writes values that depend on that memory).
- **fMRIPrep:** none.
- **larmorx:** the fill starts at the nearest voxel inside the image (rule A), named where that
  changes FSL's mask; `reproduce` does FSL's fill point by point (FSL's stack and order, its
  per-axis bounds, its linear index): inside the volume exactly, beyond it no write, a place the
  fill wrote read back as its value and any other read as not part of the mask; it names FSL-43
  with the number of reads beyond the volume (FSL's outputs may depend on them, and the suite
  judges them undefined there). At a NaN centroid (`INT_MIN`), where FSL crashes, `reproduce`
  skips the fill (the mask holds the drawn surface only) and the default refuses. Inside the
  `bet` script the same (its `reproduce` had corrected the fill: case 1297). Permanent cases
  `bet2-fill-by-index`, `bet-fill-by-index`, `bet-robust-crash-filled`, `bet2-fill-memory-beyond`.
- **D13 / gap:** rule A (decided 2026-10-24); the failure case's fill 2026-10-25. No gap.

### FSL-44 † bet expands its arguments unquoted — (e)
- **What:** the `bet` script uses `$1`, `$2`, `$IN`, `$OUT` unquoted: a name with a blank becomes
  several words (an input is "not valid", an output name writes other files), and its option
  loop ends at an empty argument.
- **Evidence:** read; verified (`defects/blank-in-output`, `defects/empty-argument`).
- **fMRIPrep:** none (nipype's names have no blanks).
- **larmorx:** each argument is one word; `reproduce` splits as bash does.
- **D13 / gap:** rule A. No gap.

### FSL-45 † `bet -Z` crops with `imglob` from the PATH — (c)
- **What:** after padding, the script crops `for f in \`imglob ${OUT}*\``, calling `imglob`
  without `${FSLDIR}/bin`: with FSL's programs off the PATH, "imglob: command not found" and the
  outputs stay padded (26 slices for 18); with them on it, every image whose name starts with
  the output's is cropped, other images included.
- **Evidence:** read; verified (`bet/small-fov`, `bet/small-fov-verbose`, `bet/debug`).
- **fMRIPrep:** none (fMRIPrep's image lacks `dc`, so its `bet -Z` and `-R` stop before).
- **larmorx:** crops exactly its own outputs; `reproduce` looks for `imglob` on the PATH and
  does what FSL's script would (the Python API never puts FSL on the PATH).
- **D13 / gap:** rule A. No gap.

### FSL-46 † bet's cleanup removes other files — (c)
- **What:** `rm -f ${OUT}_tmp*` removes files the run did not create.
- **Evidence:** read; verified (`defects/cleanup`).
- **fMRIPrep:** none.
- **larmorx:** removes only the files the run created; `reproduce` the glob.
- **D13 / gap:** rule A. No gap.

### FSL-47 † `--t1only` fills the scalp mask from the wrong surface — (c)
- **What:** `t1only_main` fills the scalp mask from the outer skull mesh's centroid, still in the
  padded working grid, instead of the scalp mesh's (the T1+T2 path uses the scalp's).
- **Evidence:** read; the masks rarely differ (the centroid falls inside the scalp).
- **fMRIPrep:** none (`bet -A` is not used).
- **larmorx:** fills from the scalp surface's centre, named when the mask changes.
- **D13 / gap:** rule A. No gap.

### FSL-48 † A T2 on another grid — (e)
- **What:** betsurf samples the T2 at the T1's voxel coordinates without checking its grid.
- **Evidence:** read; verified (`defects/t2-other-grid`).
- **fMRIPrep:** none.
- **larmorx:** refused by default (other dimensions or voxel sizes); `reproduce` samples as FSL.
- **D13 / gap:** rule B (decided 2026-10-24). No gap.

### FSL-49 † The T1's scalp kept when the T2's lies further out — (c, decided: kept)
- **What:** when the T1's and T2's scalp estimates differ by more than 5 mm and the T2's lies
  further out, betsurf validates the T1's against a T2 search and keeps it; FSL's own source
  calls that line "very suspicious". The other branch replaces the T1's estimate.
- **Evidence:** read.
- **fMRIPrep:** none.
- **larmorx:** kept (rule C: keeping the nearer, validated estimate is sensible, possibly
  deliberate; nothing to measure a change against).
- **D13 / gap:** – (decided 2026-10-24).

### FSL-50 † One bad profile ends betsurf — (c)
- **What:** in the T1+T2 profile search, when the outer skull search range is empty FSL sets the
  profile aside and then calls `exit(-1)`: status 255, no message, no output, the run lost.
- **Evidence:** read.
- **fMRIPrep:** none.
- **larmorx:** the profile dropped (what the line before the exit intends), named.
- **D13 / gap:** rule A. No gap.

### FSL-51 † Profile searches read past their samples — (a)
- **What:** the profile class's forward searches dereference the end of its samples, and an empty
  region of interest at the profile's end reads one sample past it, from the vector's unused
  capacity (memory never set).
- **Evidence:** read.
- **fMRIPrep:** none.
- **larmorx:** such profiles dropped by default; `reproduce` reads "nothing there" (+∞, NaN) and
  warns that FSL's result depends on memory contents.
- **D13 / gap:** the memory never set is not reproduced; every defined part is. No gap.

### FSL-52 † Mesh files read without checks — (a)
- **What:** betsurf reads OFF, VTK and FreeSurfer meshes with unchecked `>>`: a number that does
  not read leaves later values never set; a face naming a missing vertex reads out of range; an
  empty mesh divides by 0.
- **Evidence:** read; verified (`defects/mesh-unread`, `defects/mesh-missing-vertex`,
  `defects/mesh-truncated`: FSL ends by SIGSEGV).
- **fMRIPrep:** none.
- **larmorx:** refused by default, naming the problem; `reproduce` takes 0 for the values FSL
  never sets, leaves out the faces that name missing vertices, names FSL-52 and writes betsurf's
  outputs (D13's failure case, 2026-10-25); an empty mesh is refused in both modes (nothing to
  fill: the mesh's size is FSL's divisor).
- **D13 / gap:** No gap.

### FSL-53 † A short matrix file — (e)
- **What:** betsurf reads 16 numbers unchecked into an uninitialised matrix; it uses 12.
- **Evidence:** read; verified (`defects/short-matrix`).
- **fMRIPrep:** none.
- **larmorx:** refused by default with fewer than 12 readable numbers; `reproduce` uses 0 for the
  missing ones and warns.
- **D13 / gap:** rule B (decided 2026-10-24). No gap.

### FSL-54 † `--t1only` exits 0 on failure — (e)
- **What:** `main` drops `t1only_main`'s status and exits 0 (a failure FSL's libraries end with
  `exit` themselves, such as an unknown `FSLOUTPUTTYPE`, still exits 1).
- **Evidence:** read; verified (`defects/too-few-t1only`, `defects/no-matrix-t1only`; random
  testing's `difftest/betsurf-t1only-output-type`).
- **fMRIPrep:** none.
- **larmorx:** exits with the failure's status (255); `reproduce` exits 0 where FSL does.
- **D13 / gap:** rule A. No gap.

### FSL-55 † NaN in the 98th percentile — (a)
- **What:** `nth_element` over values that include NaN has no strict weak order; libstdc++'s
  unguarded loops can run outside the vector.
- **Evidence:** read.
- **fMRIPrep:** none.
- **larmorx:** refused by default; `reproduce` runs libstdc++'s algorithm (the core's `stdsort`,
  written from the SGI STL's published introselect, not from libstdc++) with its loops stopped
  at the vector's ends, and warns.
- **D13 / gap:** rule B (decided 2026-10-24). No gap.

### FSL-56 † NewNifti's `vox_offset` with several extensions — (c)
- **What:** the data offset adds the first extension's size once per extension: with two or more
  of different sizes the data start inside the extensions or after a gap.
- **Evidence:** read; verified (`defects/extensions`: FSL's file cannot be read by nibabel).
- **fMRIPrep:** none (FSL drops extensions unless `FSL_LOAD_NIFTI_EXTENSIONS` is set).
- **larmorx:** the correct offset; `reproduce` FSL's. The switch is `larmorx-nc-core`'s
  (`SaveOptions::reproduce_offset`), so every FSL replica has it (mcflirt's outputs included).
- **D13 / gap:** rule A. No gap.

### FSL-57 † betsurf's smoothness weight set to 0 after its use — (c, decided: kept)
- **What:** where a mask applies, betsurf sets the smoothness weight to 0 after the smoothness term
  was computed: a dead store; the intent was probably to switch the term off there.
- **Evidence:** read.
- **fMRIPrep:** none.
- **larmorx:** kept (rule C: changing it would change every skull and scalp surface, with nothing
  to measure the change against).
- **D13 / gap:** – (decided 2026-10-24).

### FSL-58 † No voxel inside the brain surface — (a)
- **What:** betsurf's robust maximum is the 98th percentile of the T1's values inside the brain
  surface (`nth_element`, then `brain_hist[e98 - 1]`); with no voxel inside (a surface outside the
  image, a tiny image) the list is empty, `e98` is 0, and FSL reads the element before the list's
  start: it crashes (SIGSEGV on a one-voxel constant image) or uses memory it never wrote.
- **Evidence:** read; found by random testing (2026-10-26, `difftest/betsurf-empty-brain`: FSL
  ends by SIGSEGV; the replica had panicked).
- **fMRIPrep:** none.
- **larmorx:** refused by default, naming the entry; `reproduce` takes the percentile as 0 and goes
  on, naming it (D13's failure case).
- **D13 / gap:** No gap.

### FSL-59 † Final interpolation ignored (FSL 6.0.7.23) — (c)
- **What:** in FSL 6.0.7.23 `volume4D[t]` returns a ShadowVolume cached at its first access,
  with its own copy of the interpolation method (trilinear, during the registration); mcflirt's
  final loop sets the series' method to sinc or nearest neighbour, but `interpolate` reads the
  cached copy: `-sinc_final` and `-nn_final` resample trilinearly. `-spline_final` builds its own
  shadow from the series and is unaffected. FSL 6.0.7.17 made a fresh shadow at every access.
- **Evidence:** read (newimage 2601.0 `newimage.{h,cc}`); verified
  (`validation/investigations/version-fsl/final_interp_probe.sh`: every output of
  `-sinc_final` and `-nn_final` equals the default run's, byte for byte, in 6.0.7.23; the
  recordings' `opt-nn_final`, `small/nn_final`, `small/sinc_final`).
- **fMRIPrep:** none (its call uses the default interpolation).
- **larmorx:** corrected by default (the interpolation asked for, as FSL 6.0.7.17); `reproduce`
  resamples trilinearly; both name FSL-59 where the two series differ (rule A, 2026-10-29).
- **D13 / gap:** No gap.
- **See also:** FSL-132 (2026-11-03): applytopup touches the first volume of its first image
  before it sets the interpolation, so the same cached shadow resamples that volume trilinearly.
  Of the other FSL replicas only mcflirt meets the cache (this entry); FLIRT's `-applyxfm` on 4D
  resamples a fresh shadow built from the series, applyxfm4D sets the method before any volume is
  touched, and BET and FAST interpolate 3D volumes only (`docs/findings/fsl-topup.md`).

### FSL-60 † Image names holding `.img` (FSL 6.0.7.23) — (c)
- **What:** NewNifti 5.0.0 opens every image under `replaceSuffix(name, ".img", ".hdr")`, which
  replaces the last `.img` anywhere in the name: a directory (`a.img.d/in.nii.gz` →
  `a.hdr.d/in.nii.gz`) or the file's own stem (`sub.img2.nii.gz`). Another file is read or
  written, or FSL aborts with `Error: cant open file <renamed>`.
- **Evidence:** read (`NewNifti.cc`); verified (`path_suffix_probe.sh`: mcflirt `-out a.img.d/out`
  writes `a.hdr.d/out.nii.gz`; a pair into `x.hdr.y.img.d/` aborts); the replica's record's
  `edge/img-in-directory` and `edge/img-in-output-directory`.
- **fMRIPrep:** none (its names hold no `.img`).
- **larmorx:** corrected by default (the name given); `reproduce` renames as FSL 6.0.7.23
  does; the program names FSL-60 once (rule A, 2026-10-29). bet2's own name handling (FSL-40)
  aborts on such names before NewNifti is reached.
- **D13 / gap:** No gap.

### FSL-61 † `--binaryMask` on another grid (FSL 6.0.7.23) — (a)
- **What:** bet2's new `--binaryMask` finds the surface on the mask and makes the brain mask on
  the mask's grid, then applies it over the input's dimensions: with a mask of other dimensions
  FSL reads and writes outside the brain mask's memory.
- **Evidence:** read (`bet2.cpp`).
- **fMRIPrep:** none.
- **larmorx:** refused in both modes, naming FSL-61 (rule B: the input makes no sense, and what
  FSL computes depends on memory). Gap: where the input is smaller than the mask in every
  dimension FSL's reads stay inside the buffer and are defined; `reproduce` refuses them too.
- **D13 / gap:** the smaller-input case above.

### FSL-62 † `--ct --binaryMask` cuts the brain from the mask (FSL 6.0.7.23) — (c)
- **What:** with `--binaryMask` the mask is read first, so `--ct` converts the mask to Cormack
  units and keeps the unconverted mask as "the CT image": the brain image written is the mask,
  masked, instead of the CT input.
- **Evidence:** read (`bet2.cpp`); verified (the BET record's `defects/binary-mask-ct`:
  `reproduce` bit-identical to FSL; the default's brain image differs by up to 1e3, the CT
  values).
- **fMRIPrep:** none.
- **larmorx:** corrected by default (the brain cut from the CT input; rule A); `reproduce` gives
  FSL's; both name FSL-62.
- **D13 / gap:** No gap (the surface is still found on the converted mask, as FSL does).

### FSL-63 † `bet -R` loses a leading `-e` through `echo` — (a)
- **What:** under `-R` the script rebuilds bet2's options with ``bet2opts=`echo $bet2opts | sed
  's/-n//g'` `` (and `-B` with `-s`). bash's builtin `echo` takes the leading words made only of
  `-n`, `-e` and `-E` as its own options: with `bet <in> <out> -R -e` the mesh option is
  dropped and no `_mesh.vtk` is written (bet2's verbose lines are those without a mesh); after a
  leading `-e`, backslashes in the other options are read as escapes (`\c` ends the text). A
  leading `-n` is dropped too, as the `sed` meant.
- **Evidence:** read (`bet`, lines 246 and 388); verified (random testing of the version update,
  case 141: FSL 6.0.7.17 and 6.0.7.23 write no mesh; the permanent case `bet-robust-mesh-echo`).
- **fMRIPrep:** none (its calls do not combine `-R` with `-e`).
- **larmorx:** the options are passed as given (the mesh written); `reproduce` runs them through
  bash's `echo` as FSL does; both name FSL-63 where the two differ (rule A, 2026-10-29).
- **D13 / gap:** No gap.

### FSL-64 † FSL 6.0.7.23's matrix arithmetic depends on the CPU — (d)
- **What:** FSL 6.0.7.23's Armadillo 14.2.1 inverts, solves with and takes determinants of
  4 × 4 matrices through LAPACK (`dgetrf` + `dgetri`, `dtrtri`, `dgesv`), which is OpenBLAS
  0.3.33 (`liblapack.so.3` → `libopenblasp-r0.3.33.so`, conda-forge, `DYNAMIC_ARCH`). OpenBLAS
  picks its kernels by CPU at start-up: its Haswell and Zen cores compile the C kernels with
  `-mavx2` only, its SkylakeX, Cooperlake and Sapphire Rapids cores (AVX-512 CPUs) with
  `-march=skylake-avx512`, where GCC fuses `dgemv_n`'s tails, `daxpy` and the triangular solves
  into multiply-adds. On 100,000 seeded matrices per family, Cooperlake's `inv()` equals
  Haswell's for 6 % of random matrices, 19 % of affines, 18 % of rigid ones, every diagonal
  sampling, swap and translation matrix; its `inv(A)·B` for 0 to 2 %.
- **Evidence:** measured (`validation/investigations/version-numerics/lapack_probe.py --cores`,
  `lapack_probe_summary.json`, `openblas_kernels.py`); mcflirt's 137 recorded runs made again on
  the Haswell core (`oracles/fsl-6.0.7.23/mcflirt-haswell`) against the Cooperlake ones this CPU
  chose: 136 identical, 1 changed (`identical-copies/reffile-fudge`, its relative rms:
  `compare_cores.py`).
- **fMRIPrep:** its mcflirt and BET (FSL 6.0.7.23 and later, when it moves to them) give other
  last bits on an AVX-512 machine than on an AVX2 one.
- **larmorx:** the replicas follow the Haswell order on every platform (`larmorx-nc-core`,
  `lapack.rs`), as `larmorx_transform::openblas` does for numpy (NP-01); the harness runs FSL
  with `OPENBLAS_CORETYPE=Haswell` (`fsl_versions.OPENBLAS_CORE`, part of the oracle cache's key
  for FSL's programs).
- **D13 / gap:** not D13 (no defect of FSL's code: a property of its build).

### FSL-67 to FSL-74: FLIRT (FSL 6.0.7.23, fsl-flirt 2111.4) †

Found while translating FLIRT for the replica (2026-11-01; `docs/findings/fsl-flirt.md`, restricted,
has the source lines). FSL-68 has a switch: by default an error after the command line exits with
status 1 (FLIRT's message unchanged); `reproduce` exits 0 as FLIRT does; the notice names it. FSL-70
to FSL-73 are undefined behaviour and refused in both modes (`larmorx-nc: error: ... (FSL-7n)`).
FSL-67 (the BBR normals' voxel sizes) was measured in part 2 (rule D) and kept (rule C);
FSL-69 (the image pair's references) is kept (rule C). FSL-74 is a message only.

### FSL-75 to FSL-77: FLIRT's part 2 (FSL 6.0.7.23) †

Found in FLIRT's part 2 (2026-11-01; `docs/findings/fsl-flirt.md`, restricted, has the source
lines and the trace). FSL-75, the background value's heap overflow on volumes 3 voxels wide, was
first refused in both modes; the short trial then found an ordinary image (25 × 30 × 27 voxels at
0.5 × 1.2 × 1 mm, whose pyramid reaches a 3 × 3 × 3 level) where FLIRT survives it and writes its
matrix, so it is decided by rule A: the percentile of the whole border by default, the values that
fit FSL's buffer with `reproduce` (FSL's matrix where it survives), named in both modes; a 1 × 1 × 1
volume (an empty buffer) is refused in both modes (rule B). mcflirt meets the same routine; its
replica takes FSL's values without a notice yet (follow-up). FSL-76 (makerot's axis divided by the
square root of its length) is corrected by default (rule A); FSL-77 (an axis or centre of other
than three values) is refused by default (rule B); both keep `reproduce`.

### FSL-78 to FSL-81: FLIRT's part 3 (FSL 6.0.7.23) †

Found in FLIRT's part 3 (2026-11-01/02; `docs/findings/fsl-flirt.md`, restricted, has the source
lines). FSL-78 (midtrans exits 0 after an error) is refused with exit status 1 by default (rule B),
FSL's 0 with `reproduce`. FSL-79 (applyxfm4D's spline of an integer image kept in the integer type),
FSL-80 (`-3D` sinc given the cached default kernel instead of the one asked for) and FSL-81
(aff2rigid stopping under NumPy 2 before writing its matrix) are corrected by default (rule A),
FSL's behaviour with `reproduce`; FSL-79 and FSL-80 are named only where the written output changes.
### FSL-90 to FSL-93: FLIRT's spec answers (FSL 6.0.7.23) †

Found answering the questions of FLIRT's clean-room original (2026-11-02; `docs/findings/fsl-flirt.md`,
restricted, "The refusals and leads of 2026-11-02", has the source lines; FSL's runs and the
replica's in both modes in `validation/investigations/flirt-spec-answers/`). FSL-90 (`-anglerep
quaternion`'s search starting points composed as quaternions) is corrected by default (rule A),
FLIRT's composition with `reproduce`. FSL-91 (an empty weighting mask) and FSL-92 (an image of one
voxel) are refused by default (rule B: every cost constant, FLIRT's matrix an artefact of its
search), FLIRT's run with `reproduce`; FSL is deterministic on both (the replica's `reproduce`
identical on its seven runs). FSL-93 (a header voxel size of 0: a base scale of 0, FLIRT never
finishes) is corrected by default (the size counted as 1, as FLIRT's own reading counts it) and
refused with `reproduce`; `-basescale 0` is refused in both modes. Cases: `real/anglerep-quaternion`,
`real/weights-empty-refweight`, `real/weights-empty-inweight`, `edge/one-voxel-input`,
`edge/zero-voxel-size`, `edge/basescale-0`.

### FSL-96 to FSL-104: FAST (FSL 6.0.7.23, fsl-fast4 2111.3) †

Found while translating FAST for the replica (2026-11-02; `docs/findings/fsl-fast.md`, restricted,
"Defects (D13): FSL-96 to FSL-104", has the source lines and FSL's runs). FSL-96 and FSL-97 are
memory FAST never writes (`-p`'s maps outside the mask; the multi-channel `-N` bias field): both
modes write the defined value (0; no field) and name it, so the record compares FSL's files after
setting those voxels to the defined values (reported, never cached). FSL-98 (the multi-channel class
sort's inverse permutation) and FSL-103 (the mask's maximum at 2^24 and above) are corrected by
default (rule A), FAST's result with `reproduce`. FSL-99 (numeric options without meaning) is
refused by default (rule B), FAST's arithmetic with `reproduce`. FSL-100 (`FSLDIR` unset) and
FSL-101 (priors FLIRT could not register) end FAST with an abort or a crash: the default segments;
`reproduce` gives FAST's abort, its run on an empty mask and its exception with several channels,
and refuses where FAST writes through a null pointer (the trial's three kinds:
`validation/difftest/cases/fsl-fast/fsl101-*`). FSL-102 (FLIRT run through the shell with unquoted
names) passes names whole by default; `reproduce` splits them at blanks. FSL-104 (channels of
different sizes, read past their ends) is refused by default and, where FAST's reads stay inside
the images, aborts as FAST does with `reproduce`. Cases: the record's `err/`, `priors/`, `multi/` and
`difftest/` categories (`fsl-fast-replica`).

### FSL-116 to FSL-135, FSL-141 to FSL-143: topup and applytopup (FSL 6.0.7.23, fsl-topup 2203.5) †

Found while translating topup and applytopup and the FSL libraries they use for the replica
(2026-11-02 and 03; `docs/findings/fsl-topup.md`, restricted, has the source lines, the causes and
FSL's runs). FSL-116: the Hessians' sparse matrix-vector products split their rows over
`SpMat::_nt` threads (`--nthr`) and add the per-thread partial vectors; the matrices the
one-thread JtJ builders make take `NoOfThreads()`'s default, `FSL_NUM_THREADS`; the replica sums
in the one-thread order at any count (its own threads give the same bits), so FSL's result above
one thread is never reproduced. FSL-117: the membrane energy's Hessian divides each first
derivative by the voxel size where its cost and gradient do not (the replica's
`mem_energy_hess_in_voxels`; `validation/investigations/fsl-topup/membrane_hessian.py` measured the
final cost). FSL-118: the regridded size grows by the largest subsampling only. FSL-119: the
field maps' intent parameters copied with an offset of one. FSL-120: the mismatch message names
`--datain`'s value. FSL-121: `std::string(getenv("FSLDIR"))` on a null pointer. FSL-122: the
configuration reader's fixed 1024-character line buffer. FSL-123, FSL-125, FSL-126: no sign
checks. FSL-124: the knot spacing's ratio converted to `unsigned int`. FSL-127 to FSL-131
(fsl-warpfns, fsl-miscmaths' splinterpolator and SpMat): an exception in a `std::thread` worker
(`std::terminate`), argument-length exceptions constructed but not thrown, `validate_input`'s
empty-list check, `SpMat`'s member `operator-` declared unary, `SpMat(fname)`'s row-order check.
FSL-132: newimage 2601's series cache (`operator[]` returns a cached ShadowVolume whose properties
were copied at its creation; `interpolate()` reads the member `p_interpmethod`; the cache is
cleared only by `invalidateSplines()` while the owner is spline, and `setsplineorder(3)` of an
order already 3 does not call it); applytopup touches `scans[0][0]` for the mask's size before it
sets the interpolation (FSL-59's mechanism, mcflirt). FSL-133: `CircularArray::operator[]` computes
`i % _n` with `_n` unsigned. FSL-134: `volume_deffield_2_jacobian`'s path takes the x voxel size;
no grid check before newimage's `copydata` or the lines' reads. FSL-135: the method switch has no
default branch; `TopupFileReader::MoveMatrix` throws without movements, uncaught. FSL-141: `n*N/2`
and `m*N/2` in `int`. FSL-142: `n = 2*m` in vb3D and vb4D (vb2D: `NScans*m`). FSL-143: the prior
block `Lijk[1][0]` has off-diagonals `1*sf1` where AᵀA has `2*sf1`
(`validation/investigations/fsl-topup/vb_prior.py` measured the eigenvalues and the restorations).
Cases: the record's `opt/`, `cfg/`, `err/`, `thr/` and `at/` categories (`fsl-topup-replica`); the
library entries: the probes `validation/probes/fsl-warpfns/`, `fsl-miscmaths/`.

### FSL-151 to FSL-189: fslmaths and fslstats (FSL 6.0.7.23, fsl-avwutils 2209.6) †

Found while translating fslmaths and fslstats and the FSL libraries they use for the replica
(2026-11-03; `docs/findings/fsl-maths.md`, restricted, has the source lines, the causes and FSL's
runs). FSL-151: `(T) atof`, `-rem`'s `(int)` casts, `MISCMATHS::round` before an integer output
and the output's cast (x86-64's `cvttss2si` gives `INT_MIN`). FSL-152: the `max() + 1` and
`min() - 1` bounds of the thresholds and binarisations ("needed to binarise max() value + 1 due
to potential issue with exclusive binarise"). FSL-153: newimage's `calculateExtrema` starts from
the first value; `(int) NaN` is `INT_MIN`, clamped to bin 0. FSL-154: `volume<char>` is signed on
x86-64. FSL-155: no branch of `main` takes those datatypes. FSL-156: SIGFPE of integer `/` and
`%`. FSL-157: rounding only below `DT_FLOAT`; int8 in `char`'s files. FSL-158: `argv[argc]` and
beyond. FSL-159: `temp(x, y, z, t2)` and `value(x, y, z, t % tsize)` with the second image's
strides. FSL-160: `gaussian_kernel3D`'s `2 sigma^2` in float. FSL-161: kernels of no voxels used
as given. FSL-162 and FSL-168: Armadillo's `sort` (`detected NaN`) and `std::sort` with `<`.
FSL-163: newimage's `3D only method`. FSL-164: the volume-0 filter. FSL-165: `x % maxx`.
FSL-166: armawrap's index check. FSL-167: `variance()` without `variance(mask)`'s `Max(0, ...)`
and `n / Max(1, n - 1)`. FSL-169: `v0 <= NaN` and `MAX` with NaN. FSL-170: `ndtr(±inf)`. FSL-171:
`(int)(hp * 3)` of +inf and `new double[2m + 1]`. FSL-172: `ndtri(1 - p)`. FSL-173 to FSL-177:
`tfce`'s list reads and step loop, `tfce_support`'s `thrNum` and armawrap's `(i - 1) / Ncols()`.
FSL-178: `value(Xoi, Yoi, Zoi)` unchecked. FSL-179: `-roc`'s loops with the input's sizes.
FSL-180: `truecount` 0 and `SortAscending` of NaN. FSL-181 to FSL-189: fslstats' first-value
extremes, `calc_percentiles`' sort, `imageHistogram`'s clamp after `(int)`, `variance()` and
`nonzerostddev`'s float squares, `mask[timepoint]` and `image2[timepoint]` unused,
`calculateExtrema`'s early return, `hist(1)` of the unsized histogram, the unsized `-H`, `-w`'s
time fallback and `static_cast<float>(nvox)` ("to maintain types in list"); FSL-187 reaches
`find_thresholds` itself (the robust range of fslstats, fslmaths, bet2 and FLIRT), measured on 272
images first (`crates-nc/larmorx-nc-core/tests/robust_range_probe.rs`,
`validation/investigations/fsl-maths/robust_range_inputs.py`). Cases: the records' `d13/`
categories (`fsl-maths-replica`, `fsl-stats-replica`); the library checks: the probes
`validation/probes/fsl-avwutils-lib/` (Armadillo's max and min, fsl-cprob, the FFT),
`validation/probes/nlohmann-to-chars/`, `validation/probes/glibc-double-maths/`.

### FSL-201 to FSL-204, and the source of FSL-144 to FSL-146: the spec answers for topup, FAST and FLIRT (FSL 6.0.7.23) †

Found or explained answering the clean-room originals' questions (2026-11-03; the restricted
findings `docs/findings/fsl-topup.md`, `fsl-fast.md` and `fsl-flirt.md`, "The spec answers of
2026-11-03", have the source lines; the models and measurements are in
`validation/investigations/spec-answers-3/`). FSL-201: `TopupScan::GetMovementDerivative` takes
a forward difference of the sampling positions (`tiny` 1e-4 for the translations, 1e-5 for the
rotations) through `MovePar2Matrix` → `construct_rotmat_euler` → `make_rot`, whose `float theta
= norm2(angl)` makes the angle, its cosine and sine single-precision values and the axis entry
`q²` not 1; the rounding divided by the step is the defect, and `TopupCF::grad`,
`TopupCF::hess`'s interaction block and the movement Hessian all use it (`rotation_model.py`
gives the rotation entries of FSL's three gradients of `debug/movements` to 2e-5 to 1.5e-4;
`measure_fsl201.py` measured the final costs); the replica's default differentiates `Rᵀ(y − c −
t) + c` analytically with correctly rounded `sin` and `cos`. FSL-202: `MeansVariances`'
`m_mean[c]*m_mean[c]` is the float square of the float mean, subtracted from the double second
moment (`variance_measure.py`, `variance_reference.py`; the measurement hooks in
`crates-nc/larmorx-nc-fast/dev-patches/`); the replica's default stores `(s_mpm / s_p2 − μ·μ)`
with `μ = s_mp / s_p` in double. FSL-203: newimage's `calculateExtrema` seeds both extrema with
the first element (every FSL tool's `min()` and `max()` share it; whether a NaN first voxel
changes BET's, FLIRT's or fslmaths' results is not checked). FSL-204: pointflirt's count test
passes two 0 × 0 matrices and the later submatrix copies of the empty products crash. The source
of three black-box entries (their behaviour: the summary's rows): FSL-144, `jac_resample` leaves
the z displacement 0; FSL-145, `Spline1D::NCoef`'s loop test subtracts the unsigned
`KernelSize()/2` from the signed offset, so the loop does not run when `(nc − 1)·ksp <
KernelSize()/2` (one coefficient when the axis is shorter than one spacing, two when shorter than
two at spacings of 3 and more, at a spacing of 2 only an axis of one voxel), and a refit of a
single coefficient indexes the penalty's rows at −1 (Armadillo's `Mat::operator(): index out of
bounds`); FSL-146, `TopupCF::grad` tests `_sm.HasBeta(i)` (and `HasGamma(i)`) per scan where the
Hessian tests the manager's `HasBeta()` (any scan). FSL-125 and FSL-134 refined:
`gaussian_kernel1D` returns the identity for a width of at most 1e-6 (a negative `--fwhm`
smooths nothing); `jac_resample` assigns a field of another shape through a ShadowVolume in
storage order and writes its Jacobian at the field's own indices (writes outside the image go to
the zero-pad extrapolation value). Cases: the replicas' records `fsl-topup-replica` (the 37
cases that estimate the movements; `at/jac-z`, `opt/fsl145-short-axis`,
`opt/fsl145-one-coefficient`, `opt/fsl146-four-axes`), `fsl-fast-replica` (every single-channel
case; `opt/nan-first`) and `fsl-flirt-replica` (`programs/applyxfm4D-uint8`,
`programs/applyxfm4D-uint8-3d-spline`, `programs/pointflirt-no-points`).

### FSL-211 to FSL-217: standard_space_roi, fslroi and `bet -S`, `-B`, `-A`, `-A2` (FSL 6.0.7.23) †

Found while translating FSL 6.0.7.23's `standard_space_roi` (fsl-flirt 2111.4), `fslroi`
(fsl-avwutils 2209.6) and the `bet` script's variations (fsl-bet2 2111.9) for the replica
(2026-11-04; the restricted findings `docs/findings/fsl-flirt.md`, "standard_space_roi and
fslroi", and `docs/findings/fsl-bet.md`, "`bet -S`, `-B`, `-A`, `-A2`", have the lines and FSL's
runs). FSL-211: the script expands `$1`, `$2`, `$in`, `$out`, `$standard`, `$inapply`, the masks
and `$@` unquoted (`imtest` prints 0 for more than one word; `[` prints `too many arguments` and
the option loop ends; FLIRT's options are split again); an empty input makes `remove_ext` print
its usage, which becomes the input's name. FSL-212: `/bin/rm ${out}_tmp*` (line 248). FSL-213:
only `-b` sets `maskthr`, which line 226 applies (`fslmaths ... $maskthr ...`), so bash takes any
value from the environment. FSL-214: no `-e` and no status test: after a failed program the rest
runs on missing files and the exit status is the cleanup's (`rm`'s, or 0 with `-d`); bash reports
an aborted program at its line, or at the `fi` of the `if` block it runs in (229, 242). FSL-215:
fslroi's `main` catches newimage's exceptions, prints `what()` after the `Image Exception : #n ::
msg` line and falls off its end (exit 0) after `Invalid ROI dimensions` (#21), `Out of Bounds (time
index)` (#5) and `No image files match` (#63). FSL-216: ``thr=`echo "10 k 3.5 $SD * $Mean + p" |
dc` `` (`bet:290`) on what `fslstats -M` and `-S` print in `cout`'s default format (6 significant
digits): an exponent's `e` (GNU dc 1.4.1: `dc: ` on standard error, `'e' (0145) unimplemented` on
standard output, into `thr`), a minus sign (a subtraction), `nan` and `inf` (dc's `n`, `a`, `i`,
`f`). FSL-217: newimage's `closestTemplatedType` maps `DT_INT8` to `DT_UNSIGNED_CHAR`, so fslroi
and fslmerge (`bet -Z`'s slices, `bet -F`'s first volume) save an int8 image as uint8 with the same
bytes. FSL-63 has a second site, `bet:388` (`-B -s`). Cases: the replica's record
`fsl-bet-replica` (its `fslroi/`, `ssroi/` and `defects/` categories, `bet/fmri-int8`,
`bet/small-fov-int8`, `defects/eyes-threshold-exponent`, `defects/bias-skull-echo`); the unit
tests `bet::tests::eye_threshold_fsl_216` and `fslroi::tests::an_int8_input_keeps_its_type_by_default`.

### FSL-261 to FSL-273: prelude (fsl-fugue 2603.0) and applytopup's Jacobian (FSL 6.0.7.23) †

Found while translating FSL 6.0.7.23's `prelude` (fsl-fugue 2603.0: `prelude.cc`,
`unwarpfns.{h,cc}`, with newimage's complex reader and NewNifti) for the replica (2026-11-06; the
restricted findings [fsl-prelude.md](fsl-prelude.md) have the lines, FSL's runs and the replica
author's probes, `validation/investigations/fsl-prelude/`), and by the same part's spec writer
(FSL-272, FSL-273). FSL-261: `remove_ramps`, `find_ramps` and their restoration loop `x < maxx`,
`y < maxy`, `z < maxz` (newimage's maxima are the last indices). FSL-262: `main` saves `--savemask`
and `-l` inside the volume loop under the same name. FSL-263: `read_complexvolume` takes the
file's raw buffer as complex floats whatever its datatype. FSL-264: NewNifti swaps a complex64
value's eight bytes as one. FSL-265: NewNifti gives `DT_COMPLEX128` no width. FSL-266: `-v` with
ramps calls `save_volume(..., "grot")`. FSL-267: the range message's text and the second "Removed
linear ramps". FSL-268: newimage's `percentile` sorts every value with `std::sort` (a NaN breaks
its strict weak order) and `max()` starts at the first value. FSL-269: the phase's bin
`(int)((phase + pi) / binsize) + 1` is INT_MIN for NaN, clamped to 1; the NaN constraints' `K` and
`C` are NaN and the merge's `round` gives INT_MIN; `-s`'s slice joining sorts the differences.
FSL-270: the volume loop runs from `--start` to `--end` and nothing checks their order. FSL-271:
the magnitude and mask are read by the phase's indices through newimage's extrapolation.
FSL-272: `main`'s check takes `phasemaps[n].max()` and `.min()` (`calc_minmax` from the first
value). FSL-273: applytopup's `jac` divides the field's derivatives by the field's own voxel sizes
(a coefficient field's intent parameters, a field image's header) while `ShadowVolume::equals`
copies the data only, so the displacement is laid at the images' indices. Cases: the replica's
record `fsl-prelude-replica` (its `opt/`, `err/` and `panel/` categories), the topup replica's
`at/jac-coef-aniso` and `at/jac-field-aniso`; the unit tests of `larmorx-nc-fugue`
(`unwrap_matches_fsl_loops`, `notices_compare_what_the_run_writes_and_prints`,
`fsl272_extrema_pass_over_nan`); the probes `validation/investigations/fsl-prelude/`
(`nan_phase_region.py`, `nan_phase_effect.py`) and the measurements
`validation/investigations/prelude-spec/fsl272_measure.py` and
`validation/investigations/spec-answers-4/jac_scales.py`.

## Restricted: tedana t2smap (source-derived)

> **Clean-room implementers: do not read this section.** Written from tedana 26.0.3's source
> (LGPL-2.1), through [tedana-t2smap.md](tedana-t2smap.md). The clean-room original's implementer
> works from `specs/t2smap.md`.

### TED-01 to TED-18: t2smap (tedana 26.0.3) †

Found while translating tedana 26.0.3's `t2smap` (`tedana/workflows/t2smap.py`, `decay.py`,
`combine.py`, `utils.py`, `io.py`, `workflows/parser_utils.py` and the numpy, SciPy, nibabel and
nilearn routines they reach; the same paths in 25.0.1 but TED-05) for the replica (2026-11-08; the
restricted findings [tedana-t2smap.md](tedana-t2smap.md), "Defects" and "TED-05", have the
mechanisms, the rules' reasons and the measurements). TED-01: `utils.make_adaptive_mask`'s dropout
method takes the percentile of the first echo's temporal means with NaN among them. TED-02: the
exclusion check tests `>` where `>=` is meant. TED-04: the mask is used by index (the source's own
TODO notes the missing affine check). TED-05: `decay.modify_t2s_s0_maps` caps the limited map only;
pull request #1290 removed the workflow's cap of the full map with a restructuring that names "the
ceilings and floors" as moved, not dropped. TED-07: the curve fit's covariance diagonal is unpacked
in the wrong order. TED-08: the one-echo voxels' failures and variances are not carried into the
outputs. TED-09: one `numpy.linalg.lstsq` per adaptive-mask group. TED-17: `fit_loglinear` squeezes
its one-voxel mask column to a 0-dimensional array before indexing it. TED-18: the limited map's
cap is `scipy.stats.scoreatpercentile(..., 99.5, interpolation_method="lower")` of a map mostly 0.
TED-06 was measured with `validation/investigations/t2smap/defects/ted06_feasible_start.py`, TED-05
with `ted05_full_map_cap.py`. Cases: the record `tedana-t2smap-replica` (its `fail/` and `difftest/`
categories), `validation/investigations/t2smap/replica/check_failures.py`, the permanent
random-testing cases `validation/difftest/cases/tedana-t2smap/` (TED-16 to TED-18 among them), the
golden case `exclude.ted02` (`crates-gpl/larmorx-gpl-cli/tests/golden.rs`) and the unit tests of
`larmorx-gpl-tedana`.

### TED-31 and TED-46: t2smap (tedana 26.0.3), found by the clean-room part

Found by the clean-room original's black-box probe (TED-31, `validation/investigations/t2smap-original/mask_probe.py`)
and random testing (TED-46), described in the summary by behaviour; their mechanisms, read in tedana 26.0.3's source
by the replica-side relays (the restricted findings [tedana-t2smap.md](tedana-t2smap.md), "Defects"): TED-31:
`fit_loglinear`'s step for the voxels of one good echo indexes column 0 of an array without columns when no voxel
is left. TED-46: `fit_loglinear` solves each adaptive-mask group with one `numpy.linalg.lstsq` (TED-09's batch),
whose solution leaves rounding noise in the slope of a column of equal observations (spec writer 2: 2,587 such
voxels of the first trial, 1,881 negative and 706 positive, |β1| 5e-19 to 1e-16 per ms); the curve fit
(`fit_monoexponential`) starts from it. Measured: `validation/investigations/t2smap-spec/ted46_curvefit.py` (23
cases). Cases: `validation/investigations/t2smap/replica/check_failures.py` (TED-31 and TED-46, three each), the
golden cases `ted31` and `ted46.*` (`crates-gpl/larmorx-gpl-cli/tests/golden.rs`), the clean-room original's
`tests/run.rs` (`no_voxel_left_for_the_fit_is_ted31`, `equal_observations_take_the_slope_zero`,
`equal_samples_take_the_curve_fits_exact_solution`), its suite's `x-ted46-*` cases and its golden case
`tedana.t2smap.cleanroom.ted46`.
