# Findings: FreeSurfer 8.2.0's `mris_volmask` (replica, track G)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer's source: `mris_volmask/mris_volmask.cpp`,
`mris_volmask/cmd_line_interface.cpp`, `include/MRISOBBTree.h`, `include/MRISdistancefield.h`, `include/utilsmath.h`,
`utils/cma.cpp`). The behaviour is in `specs/mris_volmask.md`; the defects' texts in `larmorx_core::defects`
(FS-1698, FS-1699, FS-1900 to FS-1910).

## 1. Where FreeSurfer's time goes, and what the port does instead

recon-all's call took 90 to 180 s of wall time on four threads on the recorded heads (440 s of processor time on
ds000005). Per surface: every voxel of every face's box measured (150 million point-triangle distances), and 40,000 to
50,000 inside tests, each of which walks every box of the tree the segment meets, across the whole brain, and
keeps every crossing before it takes the nearest.

- **The distances** (`fs.surf`'s `distfield`): a voxel's final value is the smallest of its faces' distances rounded to
  `float`, whatever their order (rounding keeps the order of two numbers), so the slices are shared among the
  threads, and a face farther (by its box) than a voxel's present value is not measured. The computed square can be
  below the true one only by its sums' rounding, which the comparison leaves room for.
- **The inside test** (`obbtree`): the nearest crossing decides, so the boxes are visited nearest first and those that
  begin beyond the best crossing are left out; in a leaf, each eight faces have a box of their own. The faces tested,
  their arithmetic and the boxes' own test (`DoesOBBoverlapLine`) are FreeSurfer's, so a crossing it loses by a
  rounding is lost here too. Two crossings at the same place: the first of FreeSurfer's list wins (each leaf face keeps
  its place in that list). A crossing at the voxel itself (`t` 0) falls back on the whole list, whose order its removal
  changes.
- **The spreading**: `ComputeSurfaceDistanceFunction`'s queue allocates a point per step. A group of voxels above 1 takes the
  side of its first voxel in the scan's order (x slowest), found from the rows' runs; a voxel within 1 takes the
  side of the earliest group beside it when that group starts before it, else its own test.

The unit tests compare each of the three with FreeSurfer's loop as it is written, at several thread counts.

## 2. Threads

`--parallel` calls `omp_set_num_threads(nSurfDists)`: 4 threads (2 with one hemisphere), whatever `OMP_NUM_THREADS` says; without
it `omp_set_num_threads(1)`. `omp_set_nested(1)` lets `CreateHemiMask`'s loops start threads of their own. The port
shares each surface's work among the run's threads (`--n-threads`) with or without `--parallel` and prints FreeSurfer's
line with 4 (or 2) in it. FreeSurfer's threads print their lines in any order; the port in the surfaces' order. The results
do not depend on the count on either side. (An earlier
version's race is told of in recon-all; the recorded runs' masks, all made with `--parallel`, show none.)

## 3. The defects

- **FS-1698.** The masks' loop runs `for (n = 0; n < nSurfDists/2; n++)` with `if (n == 1 && params.DoRH)`: with one hemisphere `n` is
  0 only, so `maskRightHemi` stays NULL and `finalMask->ct` crashes.
- **FS-1699.** `if (bLHOnly) {DoLH=1; DoRH=0;} if (bRHOnly) {DoLH=0; DoRH=1;}`, and with `--edit_aseg` both insertions are skipped.
- **FS-1900.** `MRIgetVoxVal(finalMask,0,0,0,0) != 0` whatever `labelBackground` is.
- **FS-1901.** No `MRIwrite` is checked.
- **FS-1902.** `(unsigned char)(iLeftWhite)` of `atoi`'s number.
- **FS-1903.** `capValue` 0: every distance 0, no voxel inside; below 0: the limit times -1 outside is above 0, so everything
  outside the box is white matter.
- **FS-1904.** `atoi(NULL)`, `atof(NULL)`; `string strBuf = argv[2+i]` with NULL throws `std::logic_error`.
- **FS-1905.** `class IoError : public std::exception` declares `virtual const char* what()` without `const`: a new function, not an
  override; the handler's `e.what()` is the base's.
- **FS-1906.** `char ribbon_mgz[256]`, `sprintf` (checked by glibc: `*** buffer overflow detected ***`). With recon-all's call the folder's path
  may have 241 bytes at most (one replay here failed on it: the work folder was too deep).
- **FS-1907.** `Parse`'s answer is not looked at.
- **FS-1908.** `DoesLineIntersectOBBTree` finds no crossing when the first face is so thin that the segment through its centre
  fails the inside test by rounding: 0, and the voxel's distance is multiplied by it. A group of voxels above 1 then has
  distance 0 everywhere, and each of its voxels is tested again.
- **FS-1909.** `IoParams::IoParams()` sets every member but `bVerbose`. On the recorded runs and in every probe run it was 0. The lines and volumes of `--verbose` are written from the source and
  not compared with the official program (no official program is given a diagnostic setting).
- **FS-1910.** `face->v[0], face->v[2], face->v[2]`.
- `MRISDistanceField::Generate`: `if (bbox.minc[1] < 0) bbox.minc[0] = 0;` (and for `minc[2]`). No effect: `MRIgetVoxVal` gives
  `outside_val`, 0, for a negative place, and no distance is below it; the columns added are farther than the limit. No ID.
- The help says the default labels are 10, 100, 20 and 200 in its description, and 20, 10, 120 and 110 (the true ones) in
  its options.

## 4. The default and FreeSurfer's results

Nothing in the default changes a voxel of recon-all's calls: every correction is of a failure or a refused input.
