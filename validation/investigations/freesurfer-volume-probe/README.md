# FreeSurfer 8.2.0's volume functions and B-splines, as a black box (fs.volume parts 1 to 11c and §54 to §57, fs.bspline)

The probe behind the **(observed)** marks and the validation plan (§69) of
[`specs/freesurfer-volume.md`](../../../specs/freesurfer-volume.md) for its parts 1 to 8 (§1 to §35, §37 to §39, and §54's changes of a transform array between the voxel, RAS-to-RAS and physical-voxel types:
the volume-geometry text block, its copies, matrices, comparison and printer; the voxel
arithmetic; coordinates, orientation, the Talairach point, centre of mass, principal components,
the running average, the header comparison, determinant and dump; the samplers, the moves, the
head's box and the transform reader; the CMA label tests and the segmentation functions; resolution,
planes, fills, resampling by whole factors and changes of type; the frame-range samplers, the trilinear
kernel and splatting, derivatives, gradients, neighbour counts, linear transforms; resampling onto a
template and replacing a value; statistics, orientation strings and voxel-to-RAS matrices; slices as 2-D
images; neighbourhoods and labels; the partial-volume count of a label, random and constant volumes, frames,
orders, fractions, difference lists and voxelwise operations; and the parts after it that the spec's §69 lists, to
part 11c: §41 to §57, §59 to §65 and §67), and of
[`specs/freesurfer-bspline.md`](../../../specs/freesurfer-bspline.md) (§9: the B-spline coefficients,
their sampling, the transforms through them and the factor-of-two pyramids). **Open to the clean-room
implementer of that spec**: the files here hold only calls of FreeSurfer's functions (and of the C
library's) by name, the reading and printing of their arguments, results and the structures'
fields, and a comparison loop; no FreeSurfer code, nothing written from its source. The implementer
runs the prebuilt probe (below) and the comparison loop; building the probe reads the unit oracle's
build tree, which is closed to FreeSurfer's clean-room implementers, so they never build it.

| File | What it is |
|---|---|
| `fs_volume_probe.cpp` | the probe: a batch of calls from a file, each in a child process of its own; its commands below |
| `build.sh` | builds it with the unit oracle's compiler (Ubuntu's GCC 8.4.0) and FreeSurfer's flags against `<workspace>/oracles/freesurfer-8.2.0-unit` (queue item 3.1-02): `build.sh <workspace> <output>` (the spec writer's or the orchestrator's step, not the implementer's) |
| `licence_reach.py` | which of a prebuilt probe's commands can reach FreeSurfer's licence check ("The licence check" below): `licence_reach.py <probe> <source.cpp> [--expect a,b]` (the same step after each build, not the implementer's: it reads the probe binary) |
| `compare.py` | the comparison loop of the volume spec's §69 and the B-spline spec's §9: 59 groups of seeded cases and 26 of fixed cases (`vrules`, `vrules4` to `vrules27`, `vbsrules`; 24,462 calls), run on the probe (four times: plainly, plainly again in another process and in two guard runs, through the oracle-output cache) and on a candidate program that takes the same commands; `list`, `refs`, `compare` |
| `models.py` | statements of the spec checked as models of the probe's printed results (`region`, `cov` and `bright` also a candidate's, in both modes): `fs291` (§9's byte walk of FS-291 under `reproduce`, a tensor volume's rows all at its first voxel: every `invc` and `sam` line of `vscale`, `vtwo` and `vrules`), `skull` (§20's walks: every `vskull` line), `cma` (§23's label tables: every `cmalab` line of `vcma`), `view` (§34's `MRItoImageView`: the `toimgv` lines of `vimage` and `vrules9` without a given image), `smooth` (§35's `MRIsmoothParcellation`: every `smpar` line on shorts), `nearest` (§35's `MRIfindNearestNonzeroLocation`: every `nearnz` line of `vnbhd`), `physvox` (§54's change from physical-voxel to RAS-to-RAS under `reproduce`: 60 seeded arrays, with the probe's own `vgi2r` and `vgr2i`), `ltatypes` (§54's six changes between the voxel, RAS-to-RAS and physical-voxel types, their validity checks and ends: every `ltachg` line of `vltapv` and `vrules10` and 180 seeded arrays, with the probe's own `vgi2r` and `vgr2i`), `region` (§43's boxes, FS-269 as decided: every `rgbb` line of `vregion`, `vrules17`, `vrules18` and `vrules20`, on the probe and, with `--candidate`, a candidate's lines in both modes), `cov` (§42's `MRIcovarianceMatrix`, FS-483's count as decided: every `cov` line of `vcov` and `vrules19` whose mask has the volume's extent), `bright` (§59's FS-1233: every `fbnwm` line of `vbright` and `vrules24`, the default's result from the probe's own `fbnwm` of the byte volumes §59 names and its `clone` of the T1) |

The prebuilt probe: `<workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_volume_probe`; its guard
runs use the fs.maths probe's guard allocator, `guard_malloc.so` beside it
([`../freesurfer-maths-probe/`](../freesurfer-maths-probe/README.md)). Their builds (the larmorx
commit, the `build.sh`, the SHA-256s) are recorded in that folder's `BUILD_INFO.txt` for the
orchestrator's check; the implementer only runs them (every other access to the unit oracle's
folder, reading or hashing a file in it included, counts as opening FreeSurfer's build tree).
Run it from that path when checking the hashes the spec records: they were recorded there, and a copy under a
path of another length places the program's stack elsewhere, so a line whose value FreeSurfer takes from memory it
never wrote can come out otherwise (the fs.io probe's finding, its relay 32: `../freesurfer-io-probe/dump_diff.py`
compares two runs' lines).

## Running it

```sh
fs_volume_probe batch <file>      # or - for standard input
```

Each line of the file is one call: `[@<seconds>] [+gdiag=<hex>] <command> <arguments>`, run as the
fs.mri probe runs its lines ([`../freesurfer-mri-probe/README.md`](../freesurfer-mri-probe/README.md),
"Running it": a child process each, an alarm of 2 seconds unless `@` sets another, the line
`<result> | <standard output> <standard error>`, `EXIT <status>`, `CRASH <signal>`, `TIMEOUT`). From the
build of relay 8 (commit `9319981f`) each child orients its standard error before the call, as a program
that has written to it (the C library's `perror` then leaves `errno` alone: the spec's §21). From the build of
relay 14, two more prefixes before the command: `+gdiagno=<n>` sets `Gdiag_no` to n and points the diagnostic
stream `Gstdout` at standard output (as a program's diagnostic set-up does), `+env=<NAME>=<value>` sets an
environment variable for that call (`+env=FSLOUTPUTTYPE=NIFTI_GZ`; `+env=NAME=` sets it empty; the comparison
loop's runs start from an environment of `PATH`, `LC_ALL=C` and `OMP_NUM_THREADS=1` only). From the build of
relay 21, `+gxyz=<x>,<y>,<z>` sets FreeSurfer's debugging voxel (`Gx`, `Gy`, `Gz`; each call starts with -1, -1, -1,
as a program does without `DIAGX`, `DIAGY`, `DIAGZ`). The
commands that write or read a file use `vg.out` and `vg.in` in the working directory (`ltaread` and
`ltareads` their own names, `bvc` and `bvr` the folder `subj`).

## Encodings

Integers, floats, doubles, strings, **M** (a matrix), **G** (a geometry), **V** (a volume's shape),
the fill seed, **CT** (a colour table), **X** (a MINC transform) and the printed volume are the
fs.mri probe's (its README, "Encodings"). Added here:

| Kind | Form |
|---|---|
| W, a working volume | V; a fill: a seed (the fs.mri probe's fill seed: byte i is (seed + 101 i) mod 256; -1 leaves the voxels as allocated, zeros), `t<seed>` (for a float volume: float i of the buffer, frames included, is the table's entry (7 i + seed) mod 34; for another type the seed's bytes) or `i<a>,<b>,...` (the buffer's 32-bit words from the list in order, repeated: integers that a float cannot hold); the geometry's fields but `valid`, the extent and the name: `xsize ysize zsize ras_good_flag x_r x_a x_s y_r y_a y_s z_r z_a z_s c_r c_a c_s s_r s_a s_s`; the header fields `imnr0 imnr1` (integers) `xstart xend ystart yend zstart zend thick ps tr te ti` (floats) `flip_angle` (a double) `dof` (an integer) `fov location` (floats) `ptype`; the cache: 0 the cached matrices as the allocation left them, 1 recomputed from the fields (`MRIreInitCache`), 2 none; the registration matrix (M); the colour table (CT) |
| the table | the floats `00000000 80000000 3f000000 bf000000 3f800000 bf800000 40200000 437f8000 437e8000 43800000 bfc00000 501502f9 d01502f9 7f7fffff ff7fffff 00000001 7f800000 ff800000 7fc00000 ffc00000 7fc12345 7f800001 40500000 42c80000 1e3ce508 477fff80 46ffff00 c7000080 4f000000 4f800000 41200000 c1200000 3dcccccd 40490fdb` (entry 0 first): zeros, halves, ones, 2.5, 255.5, 254.5, 256, -1.5, ±1e10, the largest floats, the smallest subnormal, infinities, NaNs (both signs, a payload, a signalling one), 3.25, 100, 1e-20, 65535.5, 32767.5, -32768.5, 2^31, 2^32, ±10, 0.1, π |
| D, a destination | `new` (none: the function makes one), `self` (the first source), `other` (the second source), or a W |
| R, a region | `null`, or `x y z dx dy dz` |
| H, a histogram | `null`, or `<alloc> <nbins> <bin_size> <min> <max>` then `nbins` bin values and `nbins` counts (floats but the first two; the fs.maths probe's histogram argument): `HISTOalloc(alloc)`, then `nbins` and those fields written over it (`nbins` at most `alloc`) |
| a histogram (printed) | `null`, or `nbins max_bins bin_size min max`, then the values and then the counts of its first `min(nbins, max_bins)` bins (none when that is 0 or below) |
| a histogram result (printed) | `given` when the returned histogram is the given one, else the histogram (printed); then, when one was given, the given histogram's state |
| a volume (printed) | `null`, or the fs.mri probe's header (its "volume (printed)" without the index tables and frames), the colour table (CT, each entry with its count), the voxels |
| a result (printed) | `self`, `other` or `given` when the returned volume is that one, then the volume; then, when a given destination is not the result, the destination's state |
| unset | an output the call may leave is 7.0 before the call (`40e00000`, `401c000000000000`) |
| P, a painting | n, then n times `x y z value` (integers and a float): frame 0's voxels set with `MRIsetVoxVal` after the volume is made |
| M, a volume or none | `null`, or W P |
| BF, a `BinarizeMRI`'s fields | `BinType thmin thmax n` then n integers (the match list) `maskthmin maskthmax ZeroColEdges ZeroRowEdges ZeroSliceEdges OnVal OffVal fstart fend invert mritype DoAbs m_debug` (the six limits and values doubles, the rest integers); `nhits` starts at 0 and the debugging stream is standard output |
| DF, a `DEMorphBinVol`'s fields | `morphtype topo nnbrsthresh nmorph frame mm_mritype mm_debug` (integers); `nchangestot` starts at 0, the debugging stream is standard output |
| VL, a voxel list | `null`, or `<alloc> <nvox>`: `VLSTalloc(alloc)`, voxel i of its arrays set to `xi` 1000 + i, `yi` 2000 + i, `zi` 3000 + i, `fi` 4000 + i, `xd` i + 0.5, `yd` i + 0.25, `zd` i + 0.125, `vsrc` -1 - i, `vdst` -2 - i, then `nvox` set |
| a voxel list (printed) | `null`, or `max_vox nvox type`, then `self` when its volume is the call's volume (`other`, `none`), then for each voxel `xi yi zi fi` (integers) `xd yd zd vsrc vdst` (floats): the first `nvox`, or, when a given list's allocation is larger, all of its allocation |
| VF, a voxel list with its fields | VL, or `f <alloc> <nvox> <type> <mask> <k>` and k times `xi yi zi fi xd yd zd vsrc vdst` (integers and floats): `VLSTalloc(alloc)`, VL's patterns, the first k voxels' fields as given (fields past the allocation read and dropped), the spline arrays of the mask (1 `mx`, 2 `my`, 4 `mz`, 8 `t`; `alloc` floats each, entry i: i + 0.75), then `nvox` and `type` set |
| a voxel list (printed, with its spline arrays) | the voxel list (printed), then for each of `mx`, `my`, `mz`, `t` `null`, or `given` and the entries of its allocation when it is the array the list was given with, else `new` and the entries the call allocated (`num` for `vlcopy`); the commands without a volume print `self` when the list has none |
| I, an image | `null`, or `<rows> <cols> <format> <frames>` (`ImageAlloc`: the format's code, 0 `PFBYTE`, 1 `PFSHORT`, 2 `PFINT`, 3 `PFFLOAT`, 4 `PFCOMPLEX`, 6 `PFDOUBLE`, 35 `PFRGB`, 36 `PFRGBZ`), `<xsize> <ysize>` (floats), a fill (a seed: byte i of the pixels is (seed + 101 i) mod 256; -1 as allocated, zeros; `t<seed>`: float i is the table's entry (7 i + seed) mod 34), then `<orows> <ocols> <rows> <cols> <num_frame>` written over the header after the fill (-1 keeps the allocation's). Printed: `orows ocols rows cols format num_frame xsize ysize`, then the pixels (a string of the buffer's bytes as allocated, `null` without a buffer). A result is `given` (the given image itself, still marked as the probe's), `new` or `null` |

## Commands

The spec's sections in brackets.

| Command | Calls | Prints |
|---|---|---|
| `vgwrite G` | `writeVolGeom` to `vg.out` [§2] | the file's bytes (a string) |
| `vgread <string> G` | the string written to `vg.in`; `readVolGeom` of it opened for reading into the geometry G, `errno` set to 0 first [§3] | the geometry (printed G), `ftell`, end-of-file and error flags (1/0), `errno`, the next 64 bytes of the stream (a string) |
| `vgprint G` | `vg_print` [§4] | nothing (standard error) |
| `getvg G G`, `copyvg G G` | `getVolGeom`, `copyVolGeom` (the first into the second) | the second (G) |
| `vgi2r G`, `vgr2i G`, `tkrv2r G` | `vg_i_to_r`, `vg_r_to_i`, `TkrVox2RASfromVolGeom` | M |
| `vgeq G G d` | `vg_isNotEqualThresh` (the threshold), then `vg_isEqual` | two integers |
| `clone W D` | `MRIclone` [§7] | the result |
| `clonesp W i i` | `MRIcloneBySpace` (type, frames) | the volume |
| `clear W` | `MRIclear` | its value, the volume |
| `match W W` | `MRImatch`, `MRImatchDimensions` | two integers |
| `chsize W W\|null i i i` | `MRIcheckSize` (the width, height, depth) | its value |
| `cpframe W D i i` | `MRIcopyFrame` (source frame, destination frame) | the result |
| `cpframes W D i i i` | `MRIcopyFrames` (first, last, first destination frame) | the result |
| `vrange W`, `vrangef W i`, `vrangereg W R` | `MRIvalRange`, `MRIvalRangeFrame`, `MRIvalRangeRegion` [§8] | its value, the minimum, the maximum (floats) |
| `lrange W W i` | `MRIlabelValRange` (the labelled volume, the label) | its value, the minimum, the maximum |
| `linscale W D f f i` | `MRIlinearScale` (scale, offset, only non-zero) [§9] | the result |
| `smul W D f`, `smulf W D f i` | `MRIscalarMul`, `MRIscalarMulFrame` (the frame) | the result |
| `thresh`, `uthresh`, `invc` `W D f` | `MRIthreshold`, `MRIupperthresholdAllFrames`, `MRIinvertContrast` | the result |
| `binz W D f f f` | `MRIbinarize` (threshold, low, high) | the result |
| `abs`, `pos`, `neg` `W D` | `MRIabs`, `MRIpos`, `MRIneg` | the result |
| `mul2`, `sub2`, `add2`, `div2` `W W D` | `MRImultiply`, `MRIsubtract`, `MRIadd`, `MRIdivide` [§10] | the result |
| `sam W f W D` | `MRIscaleAndMultiply` | the result |
| `extract W D i×6` | `MRIextract` (x0 y0 z0 dx dy dz) [§11] | the result |
| `extinto W D i×9` | `MRIextractInto` (and x1 y1 z1) | the result |
| `extreg W D R` | `MRIextractRegion` | the result |
| `cras W W i×6` | `MRIcalcCRASforExtractedVolume` (x0 y0 z0 x1 y1 z1) | the three doubles, then the source's geometry (printed) |
| `sras W k` | k 0 `surfaceRASFromVoxel_`, 1 `voxelFromSurfaceRAS_`, 2 `GetSurfaceRASToVoxelMatrix`, 3 `surfaceRASFromRAS_` of the volume [§13] | M, then the volume's geometry (printed) |
| `spt W k d d d` | k 0 `MRIRASToSurfaceRAS`, 1 `MRIvoxelToSurfaceRAS`, 2 `MRIsurfaceRASToVoxel` | its value, the three doubles, the geometry (printed) |
| `ostr G` | `MRIdircosToOrientationString` into 8 bytes of `Z`, `MRIsliceDirectionName`, `getSliceDirection` [§14] | its value, the first 5 bytes (a string), the name, the direction |
| `vtal W X d d d` | `MRIvoxelToTalairach` of the volume with the MINC transform X | its value, the three doubles, the geometry (printed) |
| `inidx W d d d` | `MRIindexNotInVolume` [§15] | its value |
| `snear W d d d d` | `MRIsampleVolumeType(..., SAMPLE_NEAREST)` with the volume's `outside_val` set to the last double | its value, the sample |
| `com W i` | `MRIcenterOfMass` (the threshold, a byte) | its value, the three means |
| `pca W i` | `MRIprincipleComponents` into a new 3 x 3 matrix | its value, the vectors (M), the three values (floats), the means |
| `avg W i D` | `MRIaverage` (dof) [§15b] | the result |
| `cmph W\|null W\|null\|self` | `MRIcompareHeaders` [§16] | its value |
| `vdet W` | `MRIvolumeDeterminant` | a float |
| `dump W` | `MRIdump` to standard output | its value |
| `dsign d` | `MRIsetSampleVolumeDerivativeSign` | the double returned |
| `samp k W d n (d d d i i)×n` | with the volume's `outside_val` set to the first double, n points `x y z frame aux`, each with the sampler k: `tri` `MRIsampleVolume`, `typ` `MRIsampleVolumeType` (aux the interpolation code), `frm` `MRIsampleVolumeFrame`, `fty` `MRIsampleVolumeFrameType` (aux the code), `cub` `MRIcubicSampleVolume`, `cubf` `MRIcubicSampleVolumeFrame`, `sinc` `MRIsincSampleVolume` (aux the half-width), `sincf` `MRIsincSampleVolumeFrame` (aux the half-width) [§18] | per point its value and the sample (a double, unset 7.0) |
| `coef n (d i)×n`, `hsinc n (d d)×n` | `MRIcubicCoeff(x, i)`, `ham_sinc(x, fullwidth)` | the doubles |
| `trans W D d d d` | `MRItranslate` (dx dy dz) [§19] | the result |
| `rot W D M M` | `MRIrotate_I` (the rotation matrix, the centre: a matrix or `null`) | the result |
| `rotx`, `roty`, `rotz` `W D f` | `MRIrotateX_I`, `MRIrotateY_I`, `MRIrotateZ_I` (the angle) | the result |
| `skull W i n (i×6 f)×n` | n boxes `x0 y0 z0 x1 y1 z1 value` written into frame 0 (`MRIsetVoxVal`, every voxel from the first corner to the second), then `MRIfindApproximateSkullBoundingBox` (the threshold) into a box set to -7 [§20] | its value, the box's six integers |
| `tftype n x×n` | `TransformFileNameType` of each name [§21] | the integers |
| `ltaread x x\|nofile i` | the second string written to a file named by the first in the working directory (`nofile`: no file, any old one removed), `USE_AVERAGE305` unset (0), set to `true` (1) or set empty (2), `errno` set to 0, `LTAreadEx` of the name, the file removed | `errno`, then the array (the fs.mri probe's LTA, or `null`) |
| `ltareads n (x x\|nofile)×n i` | as `ltaread`, n files read one after the other in one process (`USE_AVERAGE305` as the last integer says) | per file `errno` and the array |
| `cmalab n (i f)×n` | per pair: §23's label tests (`IS_FUTURE_WMSA`, `IS_LH_LAYER`, `IS_CC`, `IS_RH_LAYER`, `IS_LAYER`, `IS_UNKNOWN`, `IS_BRAIN`, `IS_WM`, `IS_CEREBRAL_WM`, `IS_HYPO`, `IS_WMSA`, `IS_WMH`, `IS_THALAMUS`, `IS_GM`, `IS_VENTRAL_DC`, `IS_CEREBELLAR_WM`, `IS_CEREBELLAR_GM`, `IS_CEREBELLUM`, `IS_CHOROID`, `IS_HIPPO`, `IS_AMYGDALA`, `IS_MTL`, `IS_CORTEX`, `IS_LAT_VENT`, `IS_CSF`, `IS_INF_LAT_VENT`, `IS_VENTRICLE`, `IS_CAUDATE`, `IS_PUTAMEN`, `IS_CLAUSTRUM`, `IS_ACCUMBENS`, `IS_PALLIDUM`, `LABEL_WITH_NO_TOPOLOGY_CONSTRAINT`, `IS_FIMBRIA`, `IS_GRAY_MATTER`, `IS_WHITE_MATTER`, `IS_FLUID`, `IS_LH_CLASS`, `IS_RH_CLASS`, `IS_GRAY_CLASS`, `IS_WHITE_CLASS`, `IS_CSF_CLASS`, then `IS_CLASS` with the classes 0, 1, 2, 7) of the integer, of the float and of the float as a double; `IsSubCorticalGray` and `MRIasegContraLatLabel` of the integer [§23] | three strings of 46 digits 0/1, then the two integers |
| `cmavol W P W P i` | `SupraTentorialVolCorrection`, `CorticalGMVolCorrection` (the segmentation, the ribbon, `hemi`) | two doubles |
| `lrswap W P` | `MRIlrswapAseg` | the volume |
| `fixrib W P W P D` | `MRIfixAsegWithRibbon` (the segmentation, the ribbon, the destination) | the result |
| `lrseg W P M M` | `MRIlrswapSeg` (the segmentation, the `lh` and `rh` lists) | the volume or `null` |
| `ohe W P n i×n i` | `MRIoneHotEncode` (the segmentation, the list, `force1`) | the volume |
| `bvc i d×16` | the folder `subj/stats` in the working directory made (1) or not (0), `CacheBrainVolumeStats` of the 16 values for `subj` in `.` | the file's bytes (a string), or `null` |
| `bvr i x` | the folder made (1, the string written to `subj/stats/brainvol.stats`) or not (0), `ReadCachedBrainVolumeStats` of `subj` in `.` | the count, then the doubles |
| `setres W f f f` | `MRIsetResolution` (x, y, z) [§25] | its value, the volume |
| `vfill W f` | `MRIvalueFill` | its value, the volume |
| `fillfg W D i i i i i` | `MRIfillFG` (the seed x y z, the threshold, the fill value) into `npix` set to -7 | `npix`, the result |
| `explane W D i i` | `MRIextractPlane` (the orientation, the plane) | the result |
| `fillplane W W i i i` | `MRIfillPlane` (the mask, the destination, the orientation, the plane, the fill value) | the result |
| `ups k W D i` | k 0 `MRIupsampleN`, 1 `MRIupsample2` (the integer unused), 2 `MRIupsampleNConserve` (N) | the result |
| `dns2 W D` | `MRIdownsample2` | the result |
| `dnsn W D f f f i` | `MRIdownsampleN` (Fc Fr Fs, KeepType) | the result |
| `mft W i f` | `MRImeanFrameThresh` (the frame, the threshold) | the double |
| `lim W` | `MRIlimits` into min and max set to 7.0 | its value, the two floats |
| `chtype k W i f f i i` | k 0 `MRIchangeType`, 1 `MRISeqchangeType` (the type, `f_low`, `f_high`, `no_scale`), the environment's `FS_FORCE_BIN_CHECK` set to `1` (last integer 1) or unset (0) | the result (`self` when it is the source), then the source when it is not |
| `splat W n (k d d d i d)×n` | per point (x y z, the frame, the value): k 0 `MRIinterpolateIntoVolume` (the frame unused), 1 `MRIinterpolateIntoVolumeFrame` [§27] | per point its value, then the volume |
| `sseq W d n (d d d i i i)×n` | with the volume's `outside_val` set to the double, per point x y z, the first and last frame and the code: -1 `MRIsampleSeqVolume`, else `MRIsampleSeqVolumeType` with that code, into an array of floats set to 7.0 (8 unset slots before index 0 and after the last frame) | per point its value and the floats at the frames first to last |
| `sxyz W d n (i i i i i i)×n` | with `outside_val` set, per point x y z, the frames begin and end (excluded) and k: 0 `MRIsampleVolumeFrameType_xyzInt_nRange_SAMPLE_NEAREST_floats`, 1 `MRIsampleVolumeFrame_xyzInt_nRange_floats` (the array as above) | per point its value and the `end - begin` floats |
| `tkern W n (d d d i)×n` | `MRItrilinKernel` at each point, into an array of 8 doubles set to 7.0 (last integer 0) or none (1) | `given` or `new`, then the 8 doubles |
| `deriv W d n (i d d d d d d d)×n` | `MRIsetSampleVolumeDerivativeSign` of the first double, then per point k 0 `MRIsampleVolumeDerivative`, 1 `MRIsampleVolumeDerivativeScale` (x y z, dx dy dz, sigma) into a magnitude set to 7.0 [§28] | per point its value and the magnitude |
| `grad W n (i d d d i)×n` | k 0 `MRIsampleVolumeGradient`, 1 `MRIsampleVolumeGradientFrame` (x y z, the frame) into three doubles set to 7.0 | per point its value and the three doubles |
| `nbrs W n (i i i i i i f f)×n` | per point the count k (0 `MRIneighborsOn`, 1 `MRIneighborsOn3x3`, 2 `MRIneighborsInWindow`, 3 `MRIneighbors`, 4 `MRIneighborsInRange`, 5 `MRIneighbors3x3`, 6 `MRIneighborsOff`, 7 `MRIneighborsOff3x3`), x y z, then p and q (the minimum or value p; for 2 the window size p and the value q; for 4 the frame p) and the floats low and high (4 only) | the counts |
| `setvals W f` | `MRIsetValues` [§29] | its value, the volume |
| `rasvox W W\|null M` | `MRIrasXformToVoxelXform` (the source, the destination, the RAS matrix or `null`, no voxel matrix given) | M |
| `lxf k W d D M i` | with the source's `outside_val` set to the double, k 0 `MRIlinearTransformInterp`, 1 `MRIlinearTransform`, 2 `MRIinverseLinearTransform`, 3 `MRIapplyRASlinearTransformInterp`, 4 `MRIapplyRASlinearTransform`, 5 `MRIapplyRASinverseLinearTransform` (the destination, the matrix or `null`, the method for 0 and 3) | the result |
| `rsmat W W` | `MRIgetResampleMatrix` (the source, the template; the diagnostic bits through `+gdiag=`) | M |
| `rsfill W W i f i` | `MRIresampleFill` (the source, the template, the type, the fill), or `MRIresample` when the last integer is 1 [§31] | the result |
| `repval W D k ...` | k 1: `MRIreplaceValuesUchar` with two integers (as bytes); k 0: `MRIreplaceValues` with two floats | the result |
| `stats W`, `pstats W` | `MRIstats` into outputs set to 7.0 (the count -7), resp. `MRIprintStats` to standard output [§33] | its value, then for `stats` min, max (floats), the count, mean, std (floats) |
| `type2s n i×n` | `MRItype2str` of each integer | the strings |
| `cropbb W i×6` | `MRIcropBoundingBox` of the box `x y z dx dy dz` | its value, the box's six integers |
| `crass W W` | `MRIcalcCRASforSampledVolume` (the source, the sampled volume) into doubles set to 7.0 | the three doubles, then the source's geometry (printed: its cached matrices kept or made) |
| `chkostr x`, `o2dc W x` | the string (its bytes, NUL included, in an allocation of its own length and a terminator), `MRIcheckOrientationString`, resp. `MRIorientationStringToDircos` of the volume | the returned text (a string) or `null`; resp. its value and the nine direction cosines (floats) |
| `s44 k [i i] f×16` | `stuff_four_by_four` into k 0 no matrix, 1 a real 4 x 4, 2 a real one of the two sizes, 3 a complex 4 x 4 | its value, then the matrix (M; a complex one as its 32 floats of storage) |
| `vx2rx W W\|null M M\|null`, `v2v W W` | `MRIvoxelXformToRasXform` (source, destination or none, the voxel matrix, the RAS matrix given or none), resp. `MRIgetVoxelToVoxelXform` (source, destination) | the matrix (`given` when it is the given one) |
| `setv2r W M x\|unset` | `FS_SetVoxToRasXform_Change_VoxSize` set to the string or unset, then `MRIsetVoxelToRasXform` of the volume with the matrix | its value, then the volume's geometry (printed) |
| `bsp k W i [W]` | `MRItoBSpline` of the volume with the degree, the B-spline k 0 none, 1 `MRIallocBSpline` of the volume's extent and frames, 2 one whose coefficients are the second volume, 3 one without coefficients [fs.bspline §3] | `given` or `new`, the degree, the source type, `srcneg`, the coefficients (the volume printed in full: header, index tables, frames, voxels) |
| `bsamp i W d n (d d d i)×n` | with the volume's `outside_val` set to the double, `MRItoBSpline` with the degree, then n points `x y z frame` sampled by `MRIsampleBSpline` [§4.1] | per point its value and the sample (a double, unset 7.0) |
| `bsraw i i W d n (d d d i)×n` | a B-spline from `MRIallocBSpline` of the volume's extent and frames with the degree and `srcneg` given (no `MRItoBSpline`), the source type the volume's, its coefficients the volume's floats (a float volume; else zeros), their `outside_val` the double; n points sampled as `bsamp` [§4.1, FS-964] | as `bsamp` |
| `bsseq i W d n (d d d i i)×n` | as `bsamp`, each point `x y z first last` sampled by `MRIsampleSeqBSpline` into floats set to 7.0 (first at least 0) [§4.2] | per point its value, then the floats of frames first to last |
| `bslxf i W D M`, `bsras i W D M` | `MRItoBSpline` with the degree, then `MRIlinearTransformBSpline` (voxel to voxel), resp. `MRIapplyRASlinearTransformBSpline` (RAS to RAS), into the destination with the matrix or `null` [§5.1, §5.2] | the result |
| `bslta i W D LTA i` | `USE_AVERAGE305` unset (0), set to `true` (1) or set empty (2), `MRItoBSpline` with the degree, then `LTAtransformBSpline` into the destination with the array [§5.3] | the result |
| `bsdown W D`, `bsup W D` | `MRIdownsample2BSpline`, resp. `MRIupsample2BSpline` [§6.3, §6.4] | the result |
| `bsfree k` | `MRIfreeBSpline` of k 0 none, 1 a B-spline without coefficients, 2 one of 1 x 1 x 1 [§2] | its value, then `none` or `kept` |
| `toimgv W P I i i i` | `MRItoImageView` of the painted volume into the image (the slice, the view, the frame) [§34] | the result (I) |
| `toimg W P I i` | `MRItoImage` (the slice) | the result (I) |
| `img2mri I` | `ImageToMRI` | the image's `xsize`, `ysize` after the call, then the volume |
| `smpar W P i` | `MRIsmoothParcellation` (the count) [§35] | the result |
| `erasebp W i` | `MRIeraseBorderPlanes` (the border) | its value, the volume |
| `nbhd W P n (k i i i i i f)×n` | per point k 0 `MRImaxInNbhd` (wsize x y z frame), 1 `MRIcountNonzeroInNbhd`, 2 `MRIcountThreshInNbhd` (the threshold, the float), 3 `MRIareNonzeroInNbhd` | the integers |
| `nearnz W P n (i d d d i)×n` | per point `MRIfindNearestNonzeroLocation` (wsize, xr yr zr; the place asked for: 1, or not: 0) into a place set to -7 | per point the float and the place's three integers |
| `lmeans k W W P i i i i i i` | the source, the label volume painted, then label, x0 y0 z0 whalf and whether the spread is asked for: k 0 `MRImeanInLabelMultispectral`, 1 `MRImeanInLabel`, 2 `MRImeanAndStdInLabel`, 3 `MRImeanInLabelInRegion`, 4 `MRImaxInLabelInRegion` | k 0 the vector (M); 1, 4 the double; 2, 3 the double and the spread (unset 7.0) |
| `mkpos W D` | `MRImakePositive` | the result |
| `mlbv W P D i i i` | `MRImarkLabelBorderVoxels` (label, mark, six) | the result |
| `lnbhd W P W\|null i i i i i i` | `MRIcomputeLabelNbhd` of the painted label volume and the values (x y z, whalf, max_labels, the means given: 1, or none: 0) into arrays of exactly max_labels entries set to -7 and 7.0 | its value, the counts, then the means when given |
| `linbhd W P n (k i i i i i i)×n` | per point k 0 `MRIlabelsInNbhd` (x y z whalf label), 1 `MRIlabelsInPlanarNbhd` (and the plane) | the counts |
| `lbbox W P i` | `MRIlabelBoundingBox` (the label) into a box set to -7 | its value, the box's six integers |
| `fillbox W R f` | `MRIfillBox` (the box, the value) | its value, the volume |
| `mskz W W P D` | `MRImaskZero` (the source, the painted mask, the destination) | the result |
| `clipwm W W P` | `MRIclipBrightWM` (the T1 volume, the painted white-matter volume) | its value, the T1 volume |
| `ltachg LTA i` | `LTAchangeType` (the type) [§54] | `self` when it returns the array, then the array (LTA) |
| `ltainv k LTA [LTA]` | `LTAinvert` of the array into k 0 none, 1 the second array, 2 the array itself [§54] | `null`, `self`, `given` or `new`, then the result (LTA or `null`), the given array when it is not the result (k 1), the first array when it is not the result (k 0, 1) |
| `ltacat n LTA×n i`, `ltacat2 LTA LTA i` | `LTAconcat` of the n arrays, resp. `LTAconcat2` of the two, with the reduction (1) or not (0) | the result (LTA or `null`), then each given array as the call left it |
| `ltared LTA` | `LTAreduce` | the result (LTA or `null`), then the array |
| `ltasrc LTA W` | `LTAmriIsSource`, then `LTAmriIsTarget` of the volume | the two integers |
| `ltaprt LTA` | `LTAprint` to standard output | its value |
| `pvlab W P W\|null P i i W\|null W\|null W\|null P` | the label volume painted, the values (painted) or none, label, maxlabels, the mixing and neighbour-label volumes or none, the border volume (painted) or none: `MRIvoxelsInLabelWithPartialVolumeEffects` [§37] | the float, then the mixing and the neighbour volumes (`null` when none) |
| `randn i i i i f f i W\|null` | `srand48` of the seed, then `MRIrandn` (columns, rows, slices, frames, avg, stddev) into the given volume or none [§38] | the result (`given` when it is the given one) |
| `const i i i i f W\|null` | `MRIconst` (columns, rows, slices, frames, the value) | the result |
| `nseq W P i f`, `nfr W P k f` | `MRInormalizeSequence` (the target); k 0 `MRInormalizeFrames`, 1 `MRInormalizeFramesMean`, 2 `MRInormalizeFramesFirst` (the integer and the float are read and not used where the call takes none) | its value, the volume |
| `sort W P W\|null P D` | `MRIsort` (the mask painted, or none) | the result |
| `revsl W P M\|null M\|null i D` | the b-value and b-vector tables and the b-vector space set on the volume, then `MRIreverseSliceOrder` | the result, then its two tables (M) and b-vector space |
| `cdtype W i` | `MRIcloneDifferentType` (the type) | the volume |
| `ordidx W P i`, `vperm W P i` | `MRIorderIndices`; `setRandomSeed` of the integer, then `MRIcomputeVoxelPermutation`, into three `short` arrays of one entry per voxel set to -7 | its value, then the x, the y and the z entries |
| `nonmax W P D f i` | `MRInonMaxSuppress` (thresh, dir) | the result |
| `xrpad W P R i` | `MRIextractRegionAndPad` (the region or `null`, pad; no destination) | the volume |
| `rms W P W` | `MRIrms` into the second | the second volume |
| `vfrac W M W P W` | `MRIcomputeVolumeFractions` (the source, the vox2vox matrix, the segmentation painted, the fractions) | its value, the fractions |
| `cdt W P W P D` | `MRIcombineDistanceTransforms` | the result |
| `diffv W P W P W\|null P d` | `MRIdiff2Vect` (the mask painted or none, the threshold) | `null`, or the row count and each row's five doubles |
| `applyv W P W\|null P n (d×5)×n D` | `MRIapplyDiffVect` of the n rows (the mask painted or none) into D | the count applied (unset -7), then the result |
| `tiv x x\|nofile i d i` | `USE_AVERAGE305` as in `ltaread`; any old file of the first string's name removed, the second string written to it (`nofile`: none), then `MRIestimateTIV` (the scale; the determinant asked for: 1, or not: 0), the file removed after a call that returns. Unlike `ltaread`, `errno` is not set to 0 first: when no old file was there, its removal leaves `ENOENT` (2), which the transform reader's error lines then print first (`error: No such file or directory`); a call that ends the program leaves its file in the working directory, so a later line of the batch that names it removes it without setting `errno` | the double, the determinant (unset 7.0) |
| `dimmis W W i` | `MRIdimMismatch` (frames compared: 1) | its value |
| `fpow W P n f×n` | `mri_framepower` with an array of exactly n powers [§39] | its value, the volume |
| `mbin W P D f x\|null i` | `mri_binarize` (thresh, the tail or none, invert) | the count (unset -7), the result |
| `reshape W P i i i i` | `mri_reshape` (columns, rows, slices, frames) | the volume, then the source's frame count |
| `msq k W P W\|null P D` | k 0 `MRIsquare`, 1 `MRIsquareRoot` (the mask painted or none), 2 `MRIsqrt` (the mask read and not used) | the result |
| `mmax W P W P D` | `MRImax` | the result |
| `mconst W P d i D` | 1 `MRImultiplyConst`, 0 `MRIaddConst` (the constant) | the result |
| `fbin W P d W\|null P` | `MRIframeBinarize` (thresh; the mask painted, or none) | the result (`given` when it is the given mask) |
| `vote W P W\|null P D i` | `MRIvote` (the mask painted or none; exclude0) | the result, then the source (sorted in place) |
| `crop W P i×6` | `MRIcrop` (c1 r1 s1 c2 r2 s2) | the volume |
| `revs W P D` | `MRIreverseSlices` | the result |
| `cutend W P i` | `MRIcutEndSlices` (n) | the volume |
| `segids W P i i` | the frame, then 1 `MRIsegIdListNot0` or 0 `MRIsegIdList` | the count, then the list |
| `hcos W P d D` | `MRIhalfCosBias` (alpha) | the result |
| `a2v W P M W2 d CT` | `MRIaseg2vol` (the segmentation, the registration or `null`, the template, the threshold, the colour table) [§55] | the label volume, then the hit volume (`null` when the label volume is) |
| `a2vmu W P LTA d n CT` | `MRIaseg2volMU` (the threshold, the upsampling factor) [§55] | the label volume, the hit volume, then the array |
| `spmw W P LTA W2 P2 lr interp D` | `MRIapplySpmWarp` (the volume, the source array or `null`, the warp, left-right reversal, the sample type; D `new` or a W) [§55] | the result, then the array (`null` without one) |
| `icode s` | `interpolation_code` and `float2int_code` of the name [§55] | the two codes |
| `sbound W P` | `MRIsegBoundary` [§56] | the volume |
| `sborder W P topo` | `MRIsegBorder` [§56] | the largest label (unset -7 before), then the volume |
| `idxno W P D` | `MRIindexNo` [§56] | the result |
| `ssrob W P W2 P2 id f pct` | `MRIsegStatsRobust` (the segment, the frame, the percentage, a float) [§56] | the count, then minimum, maximum, range, mean, standard deviation (floats, -7 before) |
| `sfavg W P W2 P2 id` | `MRIsegFrameAvg` [§56] | the count, then each frame's mean (doubles, -7 before) |
| `zcat W P W2 P2 nskip D` | `MRIzconcat` (D `new`, `self`, `other` or a W) [§56] | the result |
| `aedit W P W2 P2 W3 P3 D` | `MRIapplyEdits` (new, old and edited volumes; D `new`, `self` the first, `other` the second, or a W) [§56] | the result |
| `shdim W P dim n wrap` | `MRIshiftDim` [§56] | the volume |
| `fento W P W2 P2 level lh rh acj` | `MRIfixEntoWM` (doubles lh, rh) [§56] | the count, then the first volume |
| `lacj W P topo D` | `LabelAmygalaCortalJunction` (D `new` or a W; the random seed set to 1 first) [§56] | the result (a new one with its colour table of 7,032 places) |
| `cfov W P c r s d` | `MRIcropToFoV` (the fields of view, the threshold) [§57] | the region's x y z dx dy dz |
| `ccrs W P c r s fc fr fs n k×n` | `MRIcropAroundCRS` (the centre, doubles; the fields of view; the labels kept) [§57] | the volume |
| `crras W P valid c r s fc fr fs n k×n LTA` | `MRIcropAroundRAS` (the volume's `valid` flag set first; the RAS centre; the array or `null`) [§57] | the volume, then the array when one was given |
| `vv W P od W2 P2 M interp param` | `MRIvol2Vol` (the source, its outside value (a double) set first; the target; the target-to-source voxel matrix or `null`; the sample type; the parameter, a float) [§41] | the status, then the target |
| `vvsm W P od W2 P2 M interp param VSM LTA pedir` | `MRIvol2VolVSM` (as `vv`; VSM `null` or `W P od`, the voxel-shift map and its outside value; the map's array or `null`; the direction) [§41] | the status, the target, then the array (`null` without one) |
| `vvtk W P od W2 P2 M interp param VSM LTA pedir` | `MRIvol2VolTkRegVSM` (as `vvsm`, M the tkregister registration or `null`) [§56] | as `vvsm` |
| `vvk W P W2 P2 M` | `MRIvol2VolTLKernel` [§41] | 1 when it returned none, then the target |
| `vvd W P W2 P2 M` | `MRIvol2VolDelta` (the moving volume, the target, the registration or `null`) [§41] | the volume |
| `rd2lta W W2 M` | `TransformRegDat2LTA` (the target, the moving volume, the registration or `null`) [§41] | the array |
| `maskup W P MASK up npad cons` | `MRImaskAndUpsample` (MASK `null` or `W P`; the factor, the pad, conserving) [§41] | the volume, then the array (`null` without a volume) |
| `cov W P MASK` | `MRIcovarianceMatrix` (MASK `null` or `W P`) [§42] | the matrix |
| `mpca W P MASK` | `MRIpca` [§42] | the status, `U`, `S`, then `V` |
| `pcast n f×n mode` | the singular values (a row vector); mode 0 `PrintPCAStats` to standard output, 1 `WritePCAStats` into `pca.dat` (in the working folder), 2 into `no-such-folder/pca.dat` [§42] | the status, then `pca.dat`'s bytes after the program flushed it (empty without one) |
| `fdr n (W P f MASK OUT)×n d sign lg dbg pm po` | `MRIfdr2vwth` (each input with its frame, a mask `null` or `W P`, an output `new` (none), `self` (the input) or a W; the rate (a double), the sign, log10, debug, whether masks and outputs are passed) [§42] | the status, the threshold (a double, 7 before), then each output passed |
| `rgbb W P kind pads` | kind 0 `REGIONgetBoundingBox` (one pad), 1 `REGIONgetBoundingBoxM` (six pads), 2 `REGIONgetBoundingBoxEqOdd` (one pad) [§43] | the region's x y z dx dy dz, or `null` |
| `rgprt x y z dx dy dz` | `REGIONprint` to standard output, then `REGIONcopy` into a new region and `REGIONclear` of the copy [§43] | the copy's six fields, then the cleared copy's |
| `vxn W P n (x y z w f)×n` | for each point `MRIvoxelDx`, `MRIvoxelDy`, `MRIvoxelDz`, `MRIvoxelMean` (the window, the frame), `MRIvoxelDirection` and `MRIvoxelGradientDir2ndDerivative` (the window) [§44] | six floats per point |
| `talcras W P LTA` | `ModifyTalairachCRAS` of the volume with the array (`null`: none) [§46] | the status, then the volume |
| `talmat k W P LTA` | k 0 `MtalairachFromVoxel`, 1 `MtalVoxelFromVoxel`, 2 `MvoxelFromTalairach`, 3 `MvoxelFromTalVoxel` of the volume and the array (`null`: none) [§46] | the matrix (M, `null` for none) |
| `talpt k W P LTA n (x y z)×n`, `talpt 4 M n (x y z)×n` | for each point (doubles) k 0 `MRIvoxelToTalairachEx`, 1 `MRIvoxelToTalairachVoxelEx`, 2 `MRItalairachToVoxelEx`, 3 `MRItalairachVoxelToVoxelEx` (the volume, the array or `null`), 4 `TransformWithMatrix` of the matrix [§46] | per point the status (0 for k 4) and the three doubles (unset: 7) |
| `talvol k W P (new\|W P) LTA [i]` | k 0 `MRItoTalairachExInterp` (the sampling type i), 1 `MRItoTalairachEx`, 2 `MRIfromTalairachEx` of the volume into the second volume (`new`: none) with the array or `null` [§46] | the result (`self` or `given` when it is that volume) |
| `dilate W P D`, `dilu W P D` | `MRIdilate`, resp. `MRIdilateUchar` [§48] | the result |
| `msegs W P D n i×n i` | `MRImatchSegs` (the label list, the mask's value) into D [§48] | the result |
| `sstat W P W P i i` | `MRIsegStats` (the segmentation, the volume, the segment, the frame) [§48] | the count, then the five floats `min max range mean std` (unset: 7) |
| `hseg W P W P i d d d` | `HISTOseg` (the segmentation, the volume, the segment, `bmin`, `bmax`, `bdelta`) [§48] | the histogram: `max_bins nbins`, `bin_size min max` (floats), then each bin's value and count (floats) |
| `dilo W P d D` | `MRIdilate` with the source's `outside_val` set to the double first [§48] | the result |
| `conform k W P [i d i]` | k 0 `MRIconform`, 1 `MRIgetConformMatrix`, 2 `MRIconformedTemplate` (the width, the size (a double), `KeepDC`) of the volume [§49] | k 0 and 2 the result, k 1 the matrix (M, `null` for none); then the input after the call; each volume printed as `a volume (printed)` but its voxels as `h` and a 64-bit FNV-1a hash of their bytes (16 hexadecimal digits; `novox` without voxels): the start state 1469598103934665603 (decimal; not FNV's usual offset basis 14695981039346656037, of which it lacks the last digit), then for each byte of the voxel buffer in memory order (columns fastest, then rows, slices and frames; the type's bytes of each voxel little-endian, every frame) the state XOR the byte, times the usual prime 1099511628211, modulo 2^64 |
| `union W P W P D`, `isect W P W P D`, `mand W P W P D i`, `mxor W P W P D i i` | `MRIunion`, `MRIintersect`, `MRIand` (the threshold), `MRIxor` (`t1`, `t2`) of the two volumes into D (`other`: the second) [§50] | the result (`other` when it is the second volume) |
| `compl W P D`, `erode W P D`, `erode2d W P D`, `dil6 W P D`, `mnot W P D`, `b2c W P D` | `MRIcomplement`, `MRIerode`, `MRIerode2D`, `MRIdilate6`, `MRInot`, `MRIbinMaskToCol` [§50] | the result |
| `edges W P d D` | `MRIsetEdges` (the value) [§50] | the result |
| `erodenn W P D i i`, `erodeseg W P D i i` | `MRIerodeNN` (`NNDef`, `ErodeEdges`), `MRIerodeSegmentation` (the count, the threshold) [§50] | the result |
| `dilseg W P D i (null\|W P) i d` | `MRIdilateSegmentation` (the count; the mask or `null`, its frame and threshold) [§50] | the result, then `nchanges` (7 before) |
| `dtl k W P W P D i i i` | k 0 `MRIdilateThreshLabel`, 1 `MRIdilateInvThreshLabel` (the source, the value volume, D (`other`: the value volume); the label, the steps, the threshold) [§50] | the result |
| `dlab k W P D i i` | k 0 `MRIdilateLabel`, 1 `MRIdilateLabelUchar` (the label, the steps) [§50] | the result |
| `openn k W P D [i]` | k 0 `MRIopenN` (the order), 1 `MRIopen`, 2 `MRIclose` [§50] | the result |
| `rlist W P n (i i)×n (null\|W P) D` | `MRIreplaceList` (the source and target of each pair, the mask or `null`, the output: D, `other` the mask) [§50] | the result |
| `rvonly W P D f f` | `MRIreplaceValuesOnly` (the value to replace, its replacement) [§50] | the result |
| `mmask k W P W P D i f`, `tmask W P W P D f f` | k 0 `MRImask`, 1 `MRImaskDifferentGeometry` (the source, the mask, D (`other`: the mask), the mask value, the replacement); `MRIthresholdMask` (the threshold, the replacement) [§50] | the result |
| `grow W P W P i i`, `onfg W P W P W P`, `offbg W P W P` | `MRIgrowLabel` (the volume, the filled volume, `in`, `out`), `MRIturnOnFG` (the volume, the foreground, the background), `MRIturnOffBG` (the volume, the background) [§50] | the status, then every volume after the call |
| `cplab W P D i`, `cplv W P W P D i` | `MRIcopyLabel` (the source, D: `self` or a W, the label); `MRIcopyLabeledVoxels` (the source, the labels, D: `self`, `other` or a W, the label) [§50] | the count, then the destination |
| `slv W P W P D i f` | `MRIsetLabelValues` (the source, the labels, D (`other`: the labels), the label, the value) [§50] | the result |
| `cntv k W P [i]` | k 0 `MRItotalVoxelsOn`, 1 `MRIvoxelsInLabel`, 2 `MRIlabelInVolume` (an integer each), 3 `MRInMask` [§50] | the count |
| `cent W P` | `MRIcomputeCentroid` [§50] | the status and the three doubles (unset: 7) |
| `pthr W P (null\|W P) i d` | `MRIpercentThresh` (the mask or `null`, the frame, the percentage) [§50] | the threshold (a double) |
| `cnbhd W P n (i i i i i)×n` | for each `w x y z val`, `MRIcountValInNbhd` [§50] | the count per point |
| `hreg W P H i R` | `MRIhistogramRegion` (the given histogram, the bin count, the region) [§52] | a histogram result |
| `hvox W P H i i i i i (null\|W P) f` | `MRIhistogramVoxel` (the given histogram, the bin count, `x0 y0 z0`, the window, the threshold volume or `null`, the threshold) [§52] | a histogram result |
| `hthr W P H i R W P f i` | `MRIhistogramRegionWithThreshold` (the given histogram, the bin count, the region, the threshold volume, the threshold, the frame) [§52] | a histogram result |
| `hist W P i` | `MRIhistogram` (the bin count) [§52] | the histogram |
| `geq W P H i i i` | `MRIgetEqualizeHisto` (the given result, `low`, `high`, `norm`) [§52] | a histogram result |
| `heq W P W P D i i` | `MRIhistoEqualize` (the source, the template, D (`other`: the template), `low`, `high`) [§52] | the result |
| `hlr W P (self\|W P) R i i`, `hlab W P (self\|W P) i i` | `MRIhistogramLabelRegion` (the labelled volume, `self` the volume itself; the region; the label, the bin count), `MRIhistogramLabel` (the labelled volume; the label, the bin count) [§52] | the histogram |
| `hsegm W P D i i i i f` | `MRIhistoSegment` (D, the labelled volume: `new`, `self` or a W; `wm_low wm_hi gray_hi wsize`, `sigma`) [§52] | the result |
| `vvfill W P M LTA i i (new\|W)` | `MRIvol2VolFill` (the source, the mask, the array, `UpsampleFactor`, `DoConserve`, the output) [§59] | the result, then the array |
| `fbnwm W P W P` | `MRIfindBrightNonWM` (the T1, the white-matter volume) [§59] | the result |
| `qecc W P M i i i` | `QuadEulerCharChange` (the volume, the mask, `c r s`) [§59] | its value |
| `vtero W P M`, `vtdil W P i` | `MRIvolTopoErodeOne` (the keep mask), `MRIvolTopoDilateOne` (the on value) [§59] | its value, then the volume |
| `fscm W P W P i` | `FixSubCortMassHA`'s `FixSCM` with `subcorticalmass` the first volume, `aseg` the second, `nDilate` [§60] | its value, the subcortical mass, the mask it made |
| `binmri BF k (M M D)×k` | a `BinarizeMRI` of the fields, `binarize` called k times (the input M, the mask M, D: `new`, `self` or a W) [§60] | per call the result, then the fields `fstart fend nhits` (integers) `OnVal OffVal` (doubles) |
| `binq BF W P M i i i i` | `qualifies` (the volume, the mask, `c r s f`) [§60] | its value |
| `bindump BF M` | `dump` (no input, the mask, no output) [§60] | its value |
| `demchk DF M M M` | a `DEMorphBinVol` of the fields: `check` (the input, the mask, the output) [§60] | its value |
| `demdump DF` | `dump` [§60] | its value |
| `demcf DF W P i` | `copyFrame` (the frame) [§60] | the result |
| `demm DF W P`, `demt DF W P d d M M`, `deml DF W P n i×n M M` | `morph` of a binary volume; `morph` with the thresholds `thmin thmax`; `morph` with the match list (then the mask and the output, each `null` or W P) [§60] | the result (and the given output's state), then `nchangestot` |
| `trns k M M` | k 0 `Trns_ExtractScaleMatrix`, 1 `Trns_ExtractRotationMatrix` (the transform, the output matrix; `null` for none) [§64] | the error code, the output matrix, the transform |
| `vlcir W P f f VL i i R` | `VLSTcreateInRegion` (the low and high values, the list, `skip`, `border_only`, the box) [§65] | `given` or `new`, then the list (printed) |
| `ltawr k n x×n LTA x` | k 0 `LTAwriteEx`, 1 `LTAwrite`: the n folders (strings) made first (mode 0700, in order), the array, the file's name (a string; any file of that name removed first) [§62] | the result, then the file's bytes (a string) or `nofile`; the file and the folders removed after |
| `ltadvg G` | `LTAdumpVolGeom` on standard output [§62] | its value |
| `ltapt LTA f f f m e` | `LTAtransformAtPoint` (the point; m a matrix, the fs.mri probe's M, `null` for none), `errno` set to e first [§63] | the matrix (`given` when it is the given one), `errno` after |
| `ltaxf W P (new\|W) LTA i` | `LTAtransformInterp` (the source, the destination, the array, the sampling method; -1 `LTAtransform`) [§63] | the result, then the array |
| `ltacor LTA` | `LTAvoxelTransformToCoronalRasTransform` [§63] | its value, the array |
| `fixmni f f f` | `FixMNITal` [§63] | its value, the three floats |
| `ltamod LTA M M d` | `LTAmodifySrcDstGeom` (the array, the source and destination volumes or `null`) with `vg_isEqual_Threshold` set to d first [§63] | its value, the array |
| `devxfm k x (null\|x) (null\|x) o (nofile\|x) m` | `DevolveXFMWithSubjectsDir` (the subject, the subjects' folder, the transform's name, the matrix m or `null`), after the folder `subjects` in the working directory is made: k 0 none, 1 `subjects/<subject>`, 2 also its `mri/transforms`, the original volume o (0 none, `1 x` the bytes of `mri/orig.mgz`, `2 x` of `mri/orig.mgh`, 3 an empty folder `mri/orig`) and the transform's bytes at `mri/transforms/<name>` (`talairach.xfm` without a name); `errno` 0 before the call [§63] | the matrix (`given` when it is the given one); the folder removed after |
| `angrm d d d` | `MRIangles2RotMat` [§64] | the matrix |
| `affp2m d×12 m` | `TranformAffineParams2Matrix` (m a matrix or `null`) [§64] | the matrix (`given` when it is the given one) |
| `affm2p m` | `TranformExtractAffineParams` (m a matrix or `null`) into twelve doubles of 7.0 [§64] | `null`, `given` (the array returned) or `other`, then the twelve doubles |
| `ltarot LTA` | `LTAmat2RotMat` [§64] | its value, the array |
| `rmsmj m m d` | `RMSregDiffMJ` (two matrices, the radius) [§64] | the double |
| `vlcre W P f f VF i i` | `VLSTcreate` (the low and high values, the list, `skip`, `border_only`) [§65] | `given` or `new`, then the list (printed, with its spline arrays): its count, or a given list's allocation when larger |
| `vlsort VF (null\|VF)` | `VLSTsort` (the source, the destination) [§65] | `given` or `new`, the result (a given one's allocation, else its count), the source (its allocation) |
| `vlfree null\|VF` | `VLSTfree` [§65] | its value, `null` or `set` (the pointer after) |
| `vlstat VF M` | `VLSTcomputeStats` with the list's volume set to M (`null` for none) [§65] | the mean and the deviation (doubles) |
| `vlcopy k VF (null\|VF) i i` | k 0 `VLSTcopy`, 1 `VLSTcopyInto` (the source, the destination, the start, the count) [§65] | `given` or `new`, the result (printed, with its spline arrays: a given one's allocation, else the new list's length), the source |
| `vladd k VF i i i f f f f f` | k 0 `VLSTadd`, 1 `VLSTaddUnique`, 2 `VLSTaddWithValue`, 3 `VLSTinList` (x y z, xd yd zd, vsrc vdst; the ones a function does not take are read and dropped) [§65] | its value, the list (its allocation) |
| `ltaixf W P (new\|W) LTA i` | `LTAinverseTransformInterp` [§67] | the result, then the array |
| `ltav2r LTA M M`, `ltar2v LTA M M` | `LTAvoxelToRasXform`, `LTArasToVoxelXform` (the source and destination volumes or `null`) [§67] | its value, the array |
| `ltacmp LTA m m k [LTA]` | `LTAcompose` (the left and right matrices or `null`; the destination: k 0 none, 1 the array given after, 2 the source itself) [§67] | `new`, `self`, `given` or `null`, the result, then a given destination when it is not the result, then the source when it is not |
| `ltacre M M m i` | `LTAcreate` (the source and destination volumes or `null`, the matrix or `null`, the type) [§54] (from the build of relay 24) | `same` when the array's matrix is the given matrix itself, else `other` (`null` for no array), then the array |

## The models

```sh
PYTHONPATH=validation/src scripts/orchestration/boxed.sh 4 python -P \
  validation/investigations/freesurfer-volume-probe/models.py fs291 \
  --probe <workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_volume_probe --scratch <scratch>/models
```

(`fs291`; `skull` and `cma` the same way.) Prints how many lines match the model (by the types met: `uchar` only, a tensor, other types), how
many it leaves out (FreeSurfer crashed or read memory it does not own) and how many differ; exit
status 1 when one differs.

`region`, `cov` and `bright` also take the clean room's program. `region`: `models.py region --probe <the probe> --candidate <the candidate>
--scratch <scratch>/models` checks every `rgbb` line of `vregion`, `vrules17`, `vrules18` and `vrules20` on the probe (FreeSurfer's
box, §43), on the candidate with `reproduce` (FreeSurfer's box) and with `fix` (the box FS-269's decision gives:
the loop allows those lines with their notice but does not check their values). The probe as its own candidate gives
"differ" on exactly the lines where the decided box differs from FreeSurfer's (77), its own `fix` lines being
FreeSurfer's. `cov`: every `cov` line of `vcov` and `vrules19` whose types it decodes and whose mask has the
volume's extent, with `reproduce` against FreeSurfer's count and with `fix` against FS-483's decided count (the
voxels the sums take); a NaN's payload is outside the model. `bright`: every `fbnwm` line of `vbright` and
`vrules24`; on the candidate with `reproduce` the probe's line, and with `fix` §59's FS-1233 default where the T1 or the
white matter is not of bytes: the probe's `fbnwm` of the byte volumes (the T1's values as FS-802's default takes them,
the white matter's truncated and clamped to 0 to 255; whole words in the `i` fill, the voxels past the last whole word
painted), its labels written by value into the probe's `clone` of the T1 when the T1 is not of bytes; lines of two
byte volumes the probe's in both modes. The probe as its own candidate gives "differ" on exactly the lines whose
default result differs from FreeSurfer's (87 of the 92 lines with FS-1233, **(observed)**).

## The licence check

FreeSurfer's licence check prints the licence file's lines at any diagnostic level above 0 once it finds
the file (`FREESURFER_HOME` or `FS_LICENSE` naming it). Six commands can reach it, `bvr`, `devxfm`, `ltaread`,
`ltareads`, `pvlab` and `tiv` (`licence_reach.py <probe> fs_volume_probe.cpp`, the spec writer's or the
orchestrator's step after a build, as `build.sh`: from the prebuilt probe's own code, exact because no
function on the way is reached otherwise than by a direct call; it prints those commands). The loop
(`compare.py`, `models.py`) refuses a batch where a line sets a diagnostic level above 0 (`+gdiagno=`, read
as the probe reads it) on one of them (`LICENCE_COMMANDS`), or where a line (`+env=`) or the batch sets
`FREESURFER_HOME`, `FS_LICENSE` or `DIAG_NO` (the probe's runs start from `PATH`, `LC_ALL` and
`OMP_NUM_THREADS` only, so the check never finds a licence file and ends with `FREESURFER_HOME is not
defined`: the `bvr` line without a cache). The `devxfm` lines set FreeSurfer's own variable `SURFER_SIDEDOOR`
(`+env=SURFER_SIDEDOOR=1`), which makes the check return at once, before any file is read, so that the original
volume's header is read as with a licence (a candidate needs none: LARMORX makes no licence check,
`specs/freesurfer-core.md` §19).

## The comparison loop

```sh
python -P compare.py list --scratch <scratch>/volume
PYTHONPATH=validation/src scripts/orchestration/boxed.sh 8 python -P \
  validation/investigations/freesurfer-volume-probe/compare.py refs \
  --probe <workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_volume_probe --scratch <scratch>/volume
PYTHONPATH=validation/src scripts/orchestration/boxed.sh 8 python -P \
  validation/investigations/freesurfer-volume-probe/compare.py compare \
  --probe <workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_volume_probe \
  --candidate <the candidate> --scratch <scratch>/volume --mode reproduce   # then --mode fix
```

The candidate, the guard runs, the memory lines and what may differ are as in the fs.mri probe's
loop (its README, "The comparison loop"), without its `FS-264` batches: a difference is allowed on a
line where FreeSurfer did not finish (`TIMEOUT`, `CRASH`) and the candidate did, on a **memory**
line, in `--mode fix` on a line where the candidate noted a defect, and in both modes on a line where
the candidate noted a defect whose value in FreeSurfer is memory on the stack it never wrote, on which
the probe's four runs agree only because the program's own earlier steps leave the same bytes there:
FS-300 in `vsample` and `vresamp` (the cubic frame sampler's window points outside the volume), FS-322 in
`vderiv` (a gradient's sample never written) and FS-325 in `vlinear` (a linear transform's samples before
the first that succeeds), FS-469 in `vpvlab` (a label's mean read outside the table, from the stack
beside it, which every run fills the same way), FS-198, FS-504 and FS-508 in `vlta54` and `vrules14` (a freed
matrix, or a transform the array does not hold, read: the same bytes in every run), FS-509 in `vrules15`, FS-517 in
`vrules15` and `vrules16`, FS-504 in part 11b's and 11c's transform groups (`vltawr`, `vltaxf`, `vltamisc`, `vrot`,
`vrules25`, `vltaixf`, `vltacv`, `vltacmp`, `vrules26`: a transform the array does not hold, read or written) and
FS-890 in `vlst` and `vrules25` (a voxel list's arrays written past); in both modes on single lines the loop names (`both_lines` in `compare.py`), where
FreeSurfer reads or writes memory it does not own and the four runs still agree (a write in the allocator's slack,
bytes every run leaves the same), when the candidate noted the line's defect: FS-163 on `vrules22`'s threshold
dilation into a destination too small, FS-496 on three of its `pthr` lines, FS-53 on the seven `vset` `pthr` lines
that read a frame past the volume's; and in both modes on the
`bvr` line without a cache that FreeSurfer ends at its licence check (`EXIT 255`, `FREESURFER_HOME is
not defined`: LARMORX performs no licence check). Under `reproduce` a line where FreeSurfer aborted
with the C++ runtime's lines (`CRASH 6`, standard error starting `terminate called after throwing`:
FS-314) and that is not a memory line must end the same in the candidate (`EXIT 134` or `CRASH 6`,
the same standard output and error); the loop prints how many such aborts it checked. Every call gets 10 seconds
(`@10`) but `pca`'s (2: FreeSurfer's eigensystem never returns on some covariances) and the two
`ltaread` calls of FS-307 (3: FreeSurfer never returns). The groups:
`vgblock` (§2-3: 60 writes; 500 reads of generated blocks: well-formed, with lines missing,
repeated, reordered or blank, lines of white space or other keys, first words of 63 to 200 bytes,
odd second words, numbers in glibc's other forms, lines longer than 1,039 bytes, NUL bytes, CRLF
endings, no final newline, data after the block, an empty file), `vgcopy` (§4), `vmake` (§7),
`vrange` (§8), `vscale` (§9), `vtwo` (§10), `vextract` (§11), `vcoords` (§13-14), `vstats` (§15,
§15b), `vheader` (§16), and the fixed cases of `vrules` (§6-15: FS-291 with tensor volumes, the
clear of a bitmap and of volumes without voxels, `MRIlinearScale` with `only_nonzero`, sums and
differences of types without direct access, the frame copies' messages, `MRIvalRangeRegion` without
a region, `MRIsampleVolumeType`'s order of checks), and part 4's `vsample` (§18: the eight samplers at
points inside, at and past the edges, whole and within `FLT_EPSILON` of whole, NaN, infinite and
beyond the int range, frames past the volume's, interpolation codes 0 to 7 and -1, half-widths 0 to
6, 70 and -1; the cubic weights and the sinc kernel), `vmove` (§19: translations, rotations by
matrices (rotations, random, singular, NaN, of other sizes) about given or default centres, rotations
about an axis by NaN, infinite and ordinary angles), `vskull` (§20: volumes of 4 to 64 voxels a side,
with a bright head and dark margins of 6 to 15 voxels, a dark inside, painted boxes, thresholds -5 to
300) and `vltaread` (§21: names with `.`, `@`, `#`, `nii.gz` and 500-byte names classified; `.lta`
texts with comments, odd separators and numbers, 0 to 3 transforms, matrices of other sizes, the
geometry blocks, subject and intensity lines, cut files; `.xfm` texts in the information lines'
forms, cut; `.fslmat`, `register.dat` texts; `identity.nofile`; missing files; `USE_AVERAGE305`
unset, `true` and empty), the fixed cases of `vrules4` (relay 8, §18-21: the cubic weights outside 0
to 3, the sinc kernel's NaNs, `MRIrotate_I` with matrices and centres of other sizes, the `.xfm`
reader's buffer at the end of the file, its three forms of information lines, several `.xfm` files
in one process for `minctracc`'s count, the FSL, `register.dat` and `identity.nofile` readers' fields,
`TransformFileNameType`'s `#` and `@` rules) and part 5's `vcma` (§23: every label from -3 to 1005
and the ranges above 1000 as an integer, a float and a double; segmentations and ribbons of up to 4
x 4 x 4 voxels of six types with painted labels, NaN and odd values, `hemi` 0 to 3; the swaps, the
ribbon fix, the one-hot encoding; the statistics cache's lines in their forms), and the fixed cases of
`vrules5` (relay 9, §21 and §23: `.xfm` texts whose line 2 is neither an information line nor a
`Transform_Type` line, `%Generated by` lines with words holding both `src` and `dst`; label lists of 0
columns (FS-315), of no rows and ordinary ones, on three segmentation types; cache lines without a
number ending in each kind of white space or none, FS-314's two exceptions), and part 6a's `vres` (§25:
voxel sizes with NaNs, infinities, 0 and negatives; fills from the float table; flood fills of mostly
byte volumes from seeds -1 to the extent, thresholds and fill values outside 0 to 255; planes of every
orientation, unknown ones, planes -1 to 5; up- and downsampling of every type by N -1 to 3 and factors
0.5 to 4, -1 and NaN (no factor 0: §26), into no destination, one of the result's extent, of the
source's shape, of another type, or the source; the frame mean with frames -1 to 3; the limits; changes
of every type to every type with `f_low`, `f_high` 0 to 1, -0.5 and NaN, `no_scale` 0 to 2, with and
without `FS_FORCE_BIN_CHECK`), the fixed cases of `vrules6` (relay 10, §25: the clean room's questions
on part 6a: `MRIchangeType`'s histogram ends, `MRIdownsample2` into the source, `MRIfillFG` from seeds
past the depth and the height, `MRIextractPlane` into the source), part 6b's `vframes` (§27: splatting
into every type with values with NaNs, infinities, 1e10, 70000, frames past the volume's on lines of
their own; the frame-range samplers with codes -1 to 7, frame ranges empty, inside and past; the
trilinear kernel), `vderiv` (§28: the derivatives with sigmas 0, tiny, negative, ±1e300, NaN, FS-324's
two on lines of their own; the gradients; the eight neighbour counts up to three voxels outside) and
`vlinear` (§29: `MRIsetValues`, `MRIrasXformToVoxelXform`, the six linear transform functions with
methods 0 to 4 and 7, `MRIgetResampleMatrix`), and part 6c's `vresamp` (§31: resampling onto templates
on the source's grid scaled and moved, or random ones, types 0 to 4, 6, 7, the vote of 8 x 8 x 8 sources;
`MRIreplaceValues` and `MRIreplaceValuesUchar`), the fixed cases of `vrules7` (relay 11, §15 and §31:
`MRIindexNotInVolume` at rows whose rounding as a double and as a float differ; the vote of 513 x 3 x 1 and
511 x 3 x 1 byte sources of 100 to 130 frames onto one 512 mm voxel, 202 to 262 votes a label: FS-326),
`vstat7` (§33: the statistics and their print of every type, headers only, special floats; the type
names; box crops with starts and extents up to the `int` range; the centre of a sampled volume with the
diagnostic bits; orientation strings of 2 to 5 characters, valid ones in both cases and invalid
characters, NUL and 0x80; the 4 x 4 filler into none, 4 x 4, other sizes, complex; the voxel-to-RAS
and voxel-to-voxel matrices; `MRIsetVoxelToRasXform` with scaled, odd and NaN matrices and the variable
unset, a number, a word, empty), the fixed cases of `vrules8` (§33: statistics of one voxel, a NaN first
voxel, 64-bit integers, types not read, no voxels; orientation strings of 0 to 4 characters, every case,
NUL and 0x80; centres with factors that do not divide and of 0), `vbsvol` (§29, §31: the linear transforms with method 5 and `MRIresampleFill` with type 5, the cubic
B-spline), part 7b's `vimage` (§34: `MRItoImageView` of volumes with direction cosines that are mostly
signed permutations, every slice direction and view, slices negative, inside and past, frames -1 to one
past, no, a fitting or another given image; `MRItoImage` of bytes, ints, floats and other types into no or
a given image of every format and size; `ImageToMRI` of every pixel format, 0 to 3 frames, sizes 0, tiny
and NaN, headers that count other rows, columns or frames) and `vnbhd` (§35: the parcellation smoothing
on shorts with small labels and on other types, counts 0 to 27; the border planes; the window counts and
maxima with window sizes -2 to 7 and points up to two voxels outside; the nearest non-zero voxel at points
that round inside; the label means with label volumes of the source's or another extent; the positive
shift; the label borders; the label counts of a window, in it and in a plane; the label's box; boxes
filled across the edges; the masks; the clipping of bright white matter), §54's `vltapv` (transform arrays
changed from physical-voxel to RAS-to-RAS or to the same type, 0 to 2 transforms, geometries valid in most
cases, voxel sizes 0 and NaN, matrices of every kind, inverses without a matrix; fs.bspline's
`LTAtransformBSpline` with such arrays), the fixed cases of `vrules9` (§34, §35: the image view of 32-bit
integers that a float cannot hold, RGB images of 1 to 3 frames, headers that count more than their pixels,
the formats `ImageToMRI` refuses, a given image too small or too narrow for `MRItoImage`, negative labels
in the smoothing, bright white matter of values outside 0 to 255, windows more than 500 voxels outside and
the nearest non-zero voxel at points outside, on lines of their own, planes not supported), the fixed cases of
`vrules10` (§54: `LTAchangeType`'s six changes between the voxel, RAS-to-RAS and physical-voxel types with two
transforms and with none, singular geometries as source and destination, voxel sizes 0 and NaN, the validity
checks, the targets the three types do not support, arrays of other types, a diagnostic level), the fixed
cases of `vrules11` (§35: the label sums' NaN order, volumes of chosen NaN payloads), part 8's `vpvlab` (§37:
partial-volume counts of label volumes in blocks, intensity volumes of chosen values, border volumes given),
`vfr8` (§38: random and constant volumes, the normalisations, sorts, slice reversals, orders and permutations,
non-maximum suppression, padded extractions, root mean squares, volume fractions, distance-transform combinations,
difference lists, TIV estimates), `vmri2` (§39: frame powers, binarisations, reshapes, squares and roots, maxima,
constants, frame binarisations, votes, crops, slice reversals, end cuts, label lists, half-cosine weightings) and
the fixed cases of `vrules12` (§37 to §39: the NaN orders of the normalisations', the root mean square's and the
random draw's sums, the zero test, the integer stores past their range, the vote's runs, the defects' cases on
lines of their own) and of `vrules13` (§37: FS-471's negative label limits off and on the border), §54's `vlta54`
(arrays of 0 to 3 transforms between a pool of six geometries: type changes to and from REGISTER_DAT, FSL and coronal
RAS with each `FSLOUTPUTTYPE` and a diagnostic level, inversions, concatenations, reductions, source and target tests,
prints) and the fixed cases of `vrules14` (§54: FS-504, FS-507, FS-508 and its place, FS-198's copies, the unsupported
targets, the diagnostic print, the edges of every operation, the reductions' comparison after an inverted
transform, transforms without a matrix), §55 to §57's `vaseg` (segmentations onto another grid,
the colour tables' tissue-type vote, the upsampling factor -1, SPM warps, the codes' names), `vsegs`
(segment boundaries and borders, index volumes, robust statistics, frame averages, concatenations,
edits, shifts, the entorhinal fix, the amygdala-cortex junction), `vcrops` (crops to a field of view,
around a voxel and around an RAS point) and the fixed cases of `vrules15`, and fs.bspline's `vbspline` (the coefficients of volumes of the six numeric types, degrees 2
to 9 and 0, 1, 10, -1, given B-splines with fitting, other or no coefficients; sampling at points inside,
at and past the edges, NaN and infinite, frames -1 to one past; the frame-range sampler; coefficients
sampled as given with degrees -2 to 12; the linear, RAS and transform-array transforms; the pyramids into
new, fitting, other and source destinations) and `vbsrules` (lines of 80 and 20 samples for every degree,
degree 6 on 5 samples, NaN payloads, -0 only, a step of bytes, one-voxel axes, FS-962, FS-963, FS-964's
degrees 10 and 11, `MRIfreeBSpline`'s three cases, destinations of another extent): volumes of up to 4 x 4 x 4 voxels (5 for
`vextract` and `vres`, 6 for `vcoords`) and 0 to 3 frames of every type (the types without a voxel size
header-only), headers only too, destinations new, of the same shape, of another shape or a source,
cached matrices as allocated, recomputed or dropped.

## The fixed lines of other seeds (2026-12-23)

`vseeds`: the 54 lines of `seed_lines.txt`, which the clean room answered otherwise than FreeSurfer when the groups first ran with the seeds 13 and
101, and hand lines about the same rules; the same at every seed (`../freesurfer-cleanroom-seeds/`). The older groups' lines and hashes do not change. `vbspline` allows FS-964 and `vtopo` FS-53 in both modes (memory FreeSurfer does not own that can read the same in the four runs).

## Results (the reference machine: glibc 2.35, Linux 6.8, x86-64)

- Relay 6 (2026-11-16): `refs`, seed 7, the prebuilt probe from commit `77392db5`: the hashes of
  the spec's §69.2, the same through the oracle-output cache cold, warm and without it; the probe
  as its own candidate: no unexplained difference in either mode.
- Relay 7 (2026-11-17): the fixed group `vrules` (84 calls), the same hash from the cache and
  without it, the other groups' hashes unchanged, the probe as its own candidate identical in both
  modes (log `oracles/logs/fs-volume-probe-r7-refs-2026-11-17.log`); `models.py fs291`: 127 lines as
  the model, none different, 50 memory or crash.
- Relay 7, part 4: the prebuilt probe rebuilt from commit `420314bb` (part 4's commands; its build
  in `BUILD_INFO.txt`, the same bytes twice): every earlier group's hash unchanged; part 4's groups
  `vsample`, `vmove`, `vskull`, `vltaread` (1,309 calls) the same through the cache cold, warm and
  without it; the probe as its own candidate: no unexplained difference in either mode;
  `models.py skull`: 160 of 160 lines as the model (log
  `oracles/logs/fs-volume-probe-r7-final-2026-11-17.log`).
- Relay 8 (2026-11-17): the prebuilt probe rebuilt from commit `9319981f` (part 5's commands,
  `ltareads`, standard error oriented before each call; its build in `BUILD_INFO.txt`, the same bytes
  twice; the 420314bb build kept in `<workspace>/archive/2026-11-17-fs-volume-probe-420314bb/`): every
  earlier group's hash unchanged but `vltaread`'s, whose only changed lines are its six missing
  `register.dat` cases (`errno` 2 and `No such file or directory` instead of 22 and `Invalid argument`,
  the 420314bb build's lines compared one by one); the new groups `vrules4` (94 calls) and `vcma`
  (377) the same cold, warm and without the cache (`vcma` twice without it); the probe as its own
  candidate: no unexplained difference in either mode; `models.py fs291` 127, `skull` 160 and `cma`
  95 lines as their models (logs `oracles/logs/fs-volume-probe-r8-final-2026-11-17.log`,
  `fs-volume-probe-r8-vcma-2026-11-17.log`). The loop lets a `vsample` line noting FS-300 differ in
  both modes (its window points FreeSurfer never reads).
- Relay 9 (2026-11-18): the fixed group `vrules5` (46 calls; the prebuilt probe from 9319981f
  unchanged) the same cold, warm and twice without the cache, every other hash unchanged; the probe as
  its own candidate identical in both modes (`vcma`, `vrules5`); two stand-in candidates (the probe's
  lines with FreeSurfer's aborts as `EXIT 134`, then as `EXIT 1`) tested the abort check: none and 9
  unexplained lines under `reproduce`, none with `fix` (log
  `oracles/logs/fs-volume-probe-r9-vrules5-2026-11-18.log`).
- Relay 9, part 6a: the prebuilt probe rebuilt from commit `53b6d7dc` (part 6a's commands; its build in
  `BUILD_INFO.txt`, the same bytes twice; the 9319981f build kept in
  `<workspace>/archive/2026-11-18-fs-volume-probe-9319981f/`): every earlier group's hash unchanged; the
  new group `vres` (830 calls) the same cold, warm and twice without the cache; the probe as its own
  candidate: no unexplained difference in either mode; `models.py fs291` 127, `skull` 160, `cma` 95
  lines as their models (logs `oracles/logs/fs-volume-probe-r9-final-2026-11-18.log`,
  `fs-volume-probe-r9-vres-2026-11-18.log`). The downsampler's cases use positive factors only: a
  negative or NaN factor makes FreeSurfer allocate index arrays of a size whose failure differs between
  processes (the hash would not be stable), and a factor of 0 would make the default ask for a volume
  2^31 - 1 voxels wide (spec §26).
- Relay 10 (2026-11-18): the prebuilt probe rebuilt from commit `20578b55` (part 6b's and 6c's commands;
  its build in `BUILD_INFO.txt`, the same bytes twice; the 53b6d7dc build kept in
  `<workspace>/archive/2026-11-18-fs-volume-probe-53b6d7dc/`): every earlier group's hash unchanged; the
  new groups `vrules6` (16 calls), `vframes` (404), `vderiv` (382), `vlinear` (360) and `vresamp` (272) the
  same cold, warm and twice without the cache; the probe as its own candidate: no unexplained
  difference in either mode; `models.py fs291` 127, `skull` 160, `cma` 95 lines as their models (logs
  `oracles/logs/fs-volume-probe-r10-final-2026-11-18.log` and, for `vresamp` once its sources mostly had a
  good RAS (an oblique source without one is refused before any sampling),
  `fs-volume-probe-r10-vresamp-2026-11-18.log`). Points that read memory the program does not
  own (frames past the volume's, `MRIneighborsOff` at a row or slice outside) and FS-324's two sigmas
  are on lines of their own: a crash or a time-out hides every point of its line.
- Relay 11 (2026-11-18): the fixed group `vrules7` (12 calls; the prebuilt probe from 20578b55) the same
  cold, warm and twice without the cache (log `oracles/logs/fs-volume-probe-r11-vrules7-2026-11-18.log`);
  then the prebuilt probe rebuilt from commit `d4b27c43` (fs.bspline's commands) and from `5d35ae1f` (part
  7a's commands; each build in `BUILD_INFO.txt`, the same bytes twice; the 20578b55 and d4b27c43 builds
  kept in `<workspace>/archive/2026-11-18-fs-volume-probe-20578b55/` and `-d4b27c43/`): every earlier
  group's hash unchanged; the new groups `vbspline` (410 calls), `vbsrules` (71), `vbsvol` (70), `vstat7`
  (481) and `vrules8` (32) the same cold, warm and twice without the cache; the probe as its own
  candidate: no unexplained difference in either mode; `models.py fs291` 127, `skull` 160, `cma` 95 lines
  as their models (logs `oracles/logs/fs-volume-probe-r11-final-2026-11-18.log`,
  `fs-volume-probe-r11-final2-2026-11-18.log`). The loop's both-modes allowance now names FS-300 in
  `vsample` and `vresamp`, FS-322 in `vderiv` and FS-325 in `vlinear`. A negative B-spline degree on a
  volume of one voxel (FS-964) is left out: its indices are stack contents whose detection changed in one
  of four reference runs.
- Relay 12 (2026-11-20): the prebuilt probe rebuilt from commit `0b5c7bb6` (part 7b's commands, `ltachg`,
  the image encoding and the integer fill; its build in `BUILD_INFO.txt`, the same bytes twice; the
  5d35ae1f build kept in `<workspace>/archive/2026-11-20-fs-volume-probe-5d35ae1f/`): every earlier group's
  hash unchanged; the new groups `vimage` (290 calls), `vnbhd` (441), `vltapv` (135) and `vrules9` (34) the
  same cold, warm and twice without the cache; the probe as its own candidate: no unexplained difference
  in either mode; `models.py fs291` 127, `skull` 160, `cma` 95 lines as their models (log
  `oracles/logs/fs-volume-probe-r12-final-2026-11-20.log`), `view` 76, `smooth` 22, `nearest` 40 and
  `physvox` 60 as theirs, none different (log `oracles/logs/fs-volume-probe-r12-models-2026-11-20.log`).
  Label volumes are zeros with small labels painted (a seeded fill would make nearly every point's own
  voxel non-zero); the nearest non-zero voxel's points round inside the volume (its direct read of the
  point itself outside is on lines of their own, `vrules9`).
- Relay 13 (2026-11-22): the prebuilt probe from `0b5c7bb6` unchanged; the new fixed group `vrules10` (65
  calls: §54's `LTAchangeType` between the voxel, RAS-to-RAS and physical-voxel types) the same cold, warm and
  twice without the cache, the probe as its own candidate identical in both modes (log
  `oracles/logs/fs-volume-probe-r13-vrules10-2026-11-22.log`); `models.py ltatypes`: 282 changed arrays as the
  model bit for bit, 19 ends of the program as the model, 17 at the inverses' fill, none different, from the
  cache and without it (log `oracles/logs/fs-volume-probe-r13-ltatypes-2026-11-22.log`). The new fixed group
  `vrules11` (28 calls: §35's NaN order of the label sums) the same cold, warm and twice without the cache,
  identical in both modes as its own candidate (log `oracles/logs/fs-volume-probe-r13-vrules11-2026-11-22.log`).
- Relay 13 (2026-11-22, later): the prebuilt probe rebuilt from commit `1536bbbb` (part 8's commands; its build
  in `BUILD_INFO.txt`, the same bytes twice; the 0b5c7bb6 build kept in
  `<workspace>/archive/2026-11-22-fs-volume-probe-0b5c7bb6/`): every earlier group's hash unchanged; the new groups
  `vpvlab` (90 calls), `vfr8` (490), `vmri2` (390) and `vrules12` (112) the same cold, warm and twice without the
  cache; the probe as its own candidate: no unexplained difference in either mode; every model as before, none
  different (log `oracles/logs/fs-volume-probe-r13-final-2026-11-22.log`). Part 8's generators keep every volume's
  cached matrices (FS-252 would end the line; `vrules12` holds it once).
- Relay 14 (2026-11-22): the prebuilt probe from `1536bbbb` unchanged; the new fixed group `vrules13` (13 calls: §37's
  FS-471 with negative label limits) the same cold, warm and twice without the cache, the probe as its own candidate
  identical in both modes (log `oracles/logs/fs-volume-probe-r14-vrules13-2026-11-22.log`). The loop lets a `vpvlab`
  line noting FS-469 differ in both modes (a label's mean read beside the table, the same in all four runs).
- Relay 14, §54: the prebuilt probe rebuilt from commit `84fda65e` (§54's commands `ltainv`, `ltacat`, `ltacat2`,
  `ltared`, `ltasrc`, `ltaprt` and the line prefixes `+gdiagno=` and `+env=`; its build in `BUILD_INFO.txt`, the same
  bytes twice; the 1536bbbb build kept in `<workspace>/archive/2026-11-22-fs-volume-probe-1536bbbb/`): every earlier
  group's hash unchanged; the new groups `vlta54` (225 calls) and `vrules14` (94) the same cold, warm and twice without
  the cache; the probe as its own candidate: no unexplained difference in either mode; every model as before, none
  different (log `oracles/logs/fs-volume-probe-r14-final-2026-11-22.log`). The arrays' transforms carry `m_dL` and
  `m_last_dL` as 4 x 4 zeros, as a new array holds them: without them the fs.mri copy frees the destination's
  (FS-198), and every reduction then fails glibc's heap checks; FS-198 has a line of its own.
- Relay 15 (2026-11-22): the prebuilt probe from `84fda65e` unchanged; `vrules14` gains 15 fixed calls at its end
  (109: two reductions after a transform taken inverted, five places of FS-508, eight changes of transforms
  without a matrix); its new hash the same cold, warm and twice without the cache, the probe as its own candidate:
  no unexplained difference in either mode (log `oracles/logs/fs-volume-probe-r15-vrules14-2026-11-22.log`).
- Relay 15, §55 to §57: the prebuilt probe rebuilt from commit `2c4d9f97` (the commands `a2v`, `a2vmu`, `spmw`,
  `icode`, `sbound`, `sborder`, `idxno`, `ssrob`, `sfavg`, `zcat`, `aedit`, `shdim`, `fento`, `lacj`, `cfov`, `ccrs`,
  `crras`; its build in `BUILD_INFO.txt`, the same bytes twice; the 84fda65e build kept in
  `<workspace>/archive/2026-11-22-fs-volume-probe-84fda65e/`): every earlier group's hash unchanged; the new groups
  `vaseg` (219 calls), `vsegs` (270), `vcrops` (95) and `vrules15` (70, FS-509 allowed in both modes) the same cold,
  warm and twice without the cache; the probe as its own candidate: no unexplained difference in either mode; every
  model as before, none different (logs `oracles/logs/fs-volume-probe-r15-final-2026-11-22.log`,
  `-r15-vrules15-2026-11-22.log`: `vrules15` gained its FS-515 case after the first cold run).
- Relay 16 (2026-11-22): the prebuilt probe from `2c4d9f97` first: the new fixed group `vrules16` (68 calls: the fs.volume
  clean room's items 84 to 88 and FS-517 on each axis; FS-517 allowed in both modes) the same cold, warm and twice
  without the cache, the probe as its own candidate identical in both modes (log
  `oracles/logs/fs-volume-probe-r16-vrules16b-2026-11-22.log`). Then part 9: the prebuilt probe rebuilt from commit
  `39264dfc` (the commands `vv`, `vvsm`, `vvtk`, `vvk`, `vvd`, `rd2lta`, `maskup`, `cov`, `mpca`, `pcast`, `fdr`, `rgbb`,
  `rgprt`, `vxn`; its build in `BUILD_INFO.txt`, the same bytes twice; the 2c4d9f97 build kept in
  `<workspace>/archive/2026-11-22-fs-volume-probe-2c4d9f97/`): every earlier group's hash unchanged; the new groups
  `vv2v` (415 calls), `vregion` (160) and `vrules17` (45) and `vrules16` the same cold, warm and twice without the
  cache (log `oracles/logs/fs-volume-probe-r16-final-2026-11-22.log`). `cov`, `mpca`, `pcast`, `fdr` and `vxn` (§42,
  §44) have no group yet. The probe as its own candidate: no unexplained difference in either mode; every model as
  before, none different. The arrays of Gen15's groups carry every matrix (`arr1z`): a transform without `m_dL`
  makes the concatenation's copies crash (FS-198), which would hide `MRIaseg2volMU`'s own paths.
- Relay 17 (2026-11-23): the prebuilt probe from `39264dfc` unchanged. The new fixed group `vrules18` (29 calls: FS-269
  as decided, §43's boxes and §41's cuts) and `models.py region` (every `rgbb` line of `vregion`, `vrules17` and
  `vrules18`: 184 as the model; `--candidate` checks a candidate's boxes in both modes, the decided ones with `fix`;
  log `oracles/logs/fs-volume-probe-r17-region-2026-11-23.log`); then part 9's second half: `vcov` (410 calls, §42),
  `vvoxel` (420, §44, one point per line) and `vrules19` (49, their fixed cases), and `models.py cov` (§42's
  covariance, FS-483's count as decided with `--candidate`: 111 lines as the model). Every earlier group's hash
  unchanged; the new groups the same cold, warm and in five runs without the cache; the probe as its own candidate:
  no unexplained difference in either mode; every model as before, none different (log
  `oracles/logs/fs-volume-probe-r17-final-2026-11-23.log`). FS-485's windows past the far faces are not in the probe:
  their entries never written change from process to process in ways the four runs do not always show (the two
  earlier forms of the groups: logs `-r17-final-first-vvoxel-2026-11-23.log`, `-r17-final-second-vrules19-2026-11-23.log`).
- Relay 18 (2026-11-23): the licence-check guard (`licence_reach.py`, "The licence check"); `vrules15` allows FS-517 in
  both modes (no hash changes: the allowance is not in the digest). Then part 10a: the prebuilt probe rebuilt from
  commit `2a612716` (the commands `talcras`, `talmat`, `talpt`, `talvol`, `dilate`, `dilu`, `msegs`, `sstat`,
  `hseg`; its build in `BUILD_INFO.txt`, the same bytes twice; the 39264dfc build kept in
  `<workspace>/archive/2026-11-23-fs-volume-probe-39264dfc/`): every earlier group's hash unchanged (55); the new
  groups `vtal` (240 calls, §46), `vdil` (270, §48) and `vrules20` (111, their fixed cases and the fs.volume clean
  room's items 95 and 101) the same cold, warm and twice without the cache; the probe as its own candidate: no
  unexplained difference in either mode; every model as before, none different; `models.py region` takes
  `vrules20`'s `rgbb` line too (185 lines, the decided box differing on 78) (logs
  `oracles/logs/fs-volume-probe-r18-final-2026-11-23.log`, `-r18-region-2026-11-23.log`).
- Relay 19 (2026-11-23): the fs.volume clean room's items 107 to 111 (`vrules21`, 71 calls: the array's own type, the
  matrices computed from the geometry, `MRIsegStats`' NaNs, `dilo`: `MRIdilate`'s neighbours clamped, longs refused).
  Then part 10b: the prebuilt probe rebuilt from commit `4d00c36e` (the commands `dilo`, `conform` and §50's
  `union` to `tmask` above; its build in `BUILD_INFO.txt`, the same bytes twice; the dccc2ff0 build kept in
  `<workspace>/archive/2026-11-23-fs-volume-probe-dccc2ff0/`; `licence_reach.py`: still the five commands): every
  earlier group's hash unchanged (58); the new groups `vrules21`, `vconf` (71 calls, §49), `vset` (500, §50), `vmorph`
  (340), `vmask` (110) and `vrules22` (134, their fixed cases; its 6 lines that never end in a batch without the guard
  runs) the same cold, warm and twice without the cache; the probe as its own candidate: no unexplained difference
  in either mode; every model as before (logs `oracles/logs/fs-volume-probe-r19-final-2026-11-23.log`,
  `-r19-vrules22-2026-11-23.log`).
- Relay 20 (2026-11-24): the fs.volume clean room's items 119 to 123 (`vrules23`'s first 34 calls: the dilations' box
  when nothing is found, the erosions' destination checks, the segmentation dilation's writes, the label dilations'
  boxes, `MRImaskDifferentGeometry`'s extent; the `conform` hash's start state named above; `compare.py`'s
  `both_lines`, "The comparison loop"). Then part 10c: the prebuilt probe rebuilt from commit `fa3837bc` (the
  commands `hreg` to `hsegm` above and the histogram encoding H; its build in `BUILD_INFO.txt`, the same bytes twice;
  the 980099f6 build kept in `<workspace>/archive/2026-11-24-fs-volume-probe-980099f6/`; `licence_reach.py`: still the
  five commands): every earlier group's hash unchanged (64); the new groups `vhist` (605 calls, §52) and `vrules23`
  (130, its fixed cases; FS-502's line in the batch `vrules23-hang` without the guard runs) the same cold, warm and
  twice without the cache; the probe as its own candidate: no unexplained difference in either mode; every model as
  before (log `oracles/logs/fs-volume-probe-r20-final-2026-11-24.log`).
- Relay 21 (2026-11-24): the fs.volume clean room's items 128 to 131 (§52's thresholded histogram, its readings, §8's
  wrapping end, fs.maths §5.2; the cases of items 129 and 130 in `vrules24`). Then part 11a: the prebuilt probe
  rebuilt from commit `c62bbdb6` (the commands `vvfill` to `deml` above, `trns` and `vlcir` for §64's and §65's
  functions of `mri_cc`, the encodings M, BF, DF and VL, the prefix `+gxyz=`; its build in `BUILD_INFO.txt`, the same
  bytes twice; the a0b6a120 build kept in `<workspace>/archive/2026-11-24-fs-volume-probe-a0b6a120/`;
  `licence_reach.py`: still the five commands): every earlier group's hash unchanged (66); the new groups `vfill`
  (140 calls, §59), `vbright` (100), `vtopo` (380), `vbin` (340, §60), `vdem` (355), `vcc` (200, §64, §65) and
  `vrules24` (123, their fixed cases; FS-889's line in the batch `vrules24-hang` without the guard runs) the same cold,
  warm and twice without the cache; the probe as its own candidate: no unexplained difference in either mode; every
  model as before (log `oracles/logs/fs-volume-probe-r21-final-2026-11-24.log`).
- Relay 22 (2026-11-24): §59's FS-1233 (a T1 or white matter not of bytes, decided by track D's relay 57): `models.py
  bright` on the prebuilt probe built from `c62bbdb6`: 117 `fbnwm` lines (`vbright` 100, `vrules24` 17), 92 with a T1
  or white matter not of bytes (75 and 17), whose default result differs from FreeSurfer's on 87 (73 and 14); the
  probe as its own candidate: `reproduce` 117 as the model, `fix` 30 as the model and "differ" on exactly those 87.
  Then part 11b: the prebuilt probe rebuilt from commit `ca062ad1` (the commands `ltawr` to `vladd` above and §67's
  `ltaixf`, `ltav2r`, `ltar2v` and `ltacmp`, the encoding VF; its build in `BUILD_INFO.txt`, the same bytes twice; the
  381a670f build kept in `<workspace>/archive/2026-11-24-fs-volume-probe-381a670f/`; `licence_reach.py`: the five
  commands and `devxfm`): every earlier group's hash unchanged (73); the new groups `vltawr` (180 calls, §62),
  `vltaxf` (200, §63), `vltamisc` (270, §63), `vrot` (240, §64), `vlst` (322, §65) and `vrules25` (145, their fixed
  cases; FS-889's two lines in the batch `vrules25-hang` without the guard runs) the same cold, warm and twice without
  the cache; the probe as its own candidate: no unexplained difference in either mode; every model as before, `bright`
  as above (log `oracles/logs/fs-volume-probe-r22-final-2026-11-24.log`).
- Relay 23 (2026-11-25): the fs.volume clean room's items 137 to 139 (§59's `QuadEulerCharChange` with the debugging
  voxel on its two `vtopo` lines; §60's second dump and FS-808's copy type on `vdem`'s lines). Then part 11c, §67 and
  §68, on the prebuilt probe from `ca062ad1` unchanged (its commands `ltaixf`, `ltav2r`, `ltar2v` and `ltacmp`): every
  earlier group's cases byte for byte (`compare.py list`) and hash unchanged (79); the new groups `vltaixf` (200 calls),
  `vltacv` (240), `vltacmp` (200) and `vrules26` (77, their fixed cases) the same cold, warm and twice without the
  cache; the probe as its own candidate: no unexplained difference in either mode; every model as before (logs
  `oracles/logs/fs-volume-probe-r23-final-2026-11-25.log` and, for `vrules26` grown by four cases,
  `fs-volume-probe-r23-vrules26-2026-11-25.log`). Every section of the volume spec is now in the open probe's groups.
- Relay 24 (2026-11-29): the fs.volume clean room's items 146 and 147 (§54's check of a geometry's `valid`, §65's
  allocation line) and §54's `LTAcreate`, on the prebuilt probe rebuilt from `ced4af38` (the command `ltacre`; the
  build from `ca062ad1` archived): every earlier group's cases byte for byte (`compare.py list`) and hash unchanged
  (83); the new groups `vltacre` (120 calls) and `vrules27` (30, their fixed cases) the same cold, warm and twice
  without the cache; the probe as its own candidate identical in every line in both modes; every model as before (log
  `oracles/logs/fs-volume-probe-r24-final-2026-11-29.log`).
