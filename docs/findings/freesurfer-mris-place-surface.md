# FreeSurfer 8.2.0's `mris_place_surface`: findings (track D, from relay 78)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's functions and code). The behaviour is in
`specs/mris_place_surface.md`; this file holds the mechanisms behind it and the port's decisions.

## 1. What runs, and what is ported (relay 78)

`mris_make_surfaces/mris_place_surface.cpp`: five modes in one program. recon-all runs it eight times per hemisphere:
three placements (`white.preaparc`, `white`, `pial.T1`) and five short calls (`--curv-map` and `--area-map` of the white
and pial surfaces, `--thickness`), each of the latter run by the option parser itself (`exit(0)` inside
`parse_commandline`).

Ported in relay 78 (queue items 3.5-07 and 3.5-09, and the parts of 3.5-08 and 3.5-10 that move no vertex): the
parser and the checks, the three map modes, `AutoDetGWStats::Read`, the intensity preprocessing, `RIP_MNGR` with
`MRISripMidline`, `MRISripBasalGanglia` and `MRISripSegs`, `MRIScomputeBorderValues_new`, `MRISfindExpansionRegions`,
`mrisRmsValError`, `MRISshrinkFaces`, `MRIScoverSeg`, `CBVplaceConst`. Not ported yet: `MRISpositionSurface` with its
terms, time step and errors; the multimodal targets (`--mmvol`, `--mm-refine`); `--tps`; `--fit`. The program ends with
`... is not ported yet (larmorx)` and status 1 where it would need them.

`MRIScomputeBorderValues` calls `..._new` behind `if (1)`: `..._old` (800 lines) is never reached and not ported.

## 2. The target intensities (`MRIScomputeBorderValues_new`)

- **Types.** `dist` is a `float` everywhere; `x = v->x + v->nx * dist` is computed in `float` and stored in a `double`;
  `v->x + v->nx * (dist - STEP_SIZE)` is computed in `double` (`STEP_SIZE` is the `double` 0.1); `dist += STEP_SIZE` goes
  through `double`. The point then passes `MRIS_useRAS2VoxelMap`, which stores it in a `float` vector. The normal in voxels
  is the difference of two such products, in `float`.
- `next_val` lives through a vertex's whole loop: the test `next_val > val` of the first-peak options compares with a
  value an earlier distance left (0 at the first).
- The means (`mean_dist`, ...) are OpenMP reductions in a thread-dependent order, printed only; `mean_dist` is divided
  by `total_vertices - nmissing` although `total_vertices` never counted the missing ones (printed only: kept, rule C).
- **FS-1552**: with `--first-peak-d2` the test `sample_mri[i1]` can read one sample past the last. The array is one
  thread's stack, so the value is what an earlier vertex of the same thread left there, else what the previous call left,
  else memory never written. The port's `reproduce` rebuilds the array as one thread leaves it, over the calls too, and
  takes 0 where nothing was written. Measured on three synthetic cases that reach it (866 vertices):
  - two have one answer in 20 identical runs on one thread, and the port gives it;
  - the third (`--i lh.cube --first-peak-d2 --stopmask`) has **two answers in 20 identical runs on one thread** (15 and
    5): vertex 123 at the first scale, where no vertex has written that place yet. The port gives the more frequent one,
    which proves nothing: the case is not compared with FreeSurfer (it was at first, and passed by chance). At its later
    scales the 20 runs agree with the port, which is what supports the array kept between the calls;
  - with 4 threads the first two change as well, the same way in 5 runs of 5 (not with 2): one vertex's own target, and 83
    of the 866 vertices' targets after the five averages.
- **FS-1551**: `sample_dists` and `sample_mri` hold `MAX_SAMPLES` (1,000) values, one per 0.1 mm.
- The derivative's weights depend on the scale alone; the port makes them once per scale
  (`larmorx_freesurfer_volume::linederiv`) and keeps the last four points' values from step to step: most of a step's
  three points are the next step's bit for bit.

## 3. The ripping

- `MRISripMidline`'s colour table lookups: `CTABfindName` gives -1 for a name the table lacks and `CTABfindAnnotation`
  -1 for a colour it lacks, so with a table without `entorhinal` every vertex with such a colour is skipped as entorhinal
  (**FS-1549**; the same in `MRISripBasalGanglia` with its four regions). `CTABannotationAtIndex(-1)` leaves its result
  unset (**FS-1550**).
- The first call of `MRIcomputeLabelNormal` (the vertex's own label is the putamen) computes a normal nobody reads: left
  out (it has no side effect but the diagnostic vertex's line).
- `RIP_MNGR::RipVertices` adds its segmentation numbers to `RipSegNo[100]` at every call, and the white surface's loop
  calls it at every scale (**FS-1480**; the repeated numbers show in the log's `segnos:`).
- The midline's `else` branch (a lesion inside the white surface) marks `marked2`, which no later step of this program
  reads.

## 4. The white surface's lowest border intensity (**FS-1555**)

`border_low` starts at 0 and is set only from `white_border_low_factor` when that is above -9. The factor's initial value
is 1 and the statistics file does not hold it, so with `--adgws-in` (recon-all's call) it is `gray_mean`; the file's
`white_border_low` and the value `--white_border_low` sets are never used. Without `--adgws-in` the program sets the
factor to -10 after detecting the statistics (a given `--white_border_low_factor` included), and `border_low` stays 0.
recon-all's calls are not affected.

## 5. The preprocessing

- `FillLatVents` never passes its `topo` to `DEMorphBinVol` (**FS-1464**), and writes `bin0.mgz` and `bin.mgz` into the
  current folder (**FS-1557**). It runs on `invol` after the pial surface's two volumes were copied from it: for `--pial`
  it changes `--outvol` only (kept: rule C, the option is meant for the white surface).
- `check_options`' tests of `--mmvol` look at `mmvol`, a volume read later: they never run (kept).

## 6. Checks (relay 78)

`validation/probes/fs-place-surface/` (its README has the commands):

- the three map modes on the recorded calls: 120 of 120 reproduced (six heads, both streams, both hemispheres);
- the state before each positioning on the recorded placements (24 vertex fields at every scale, both streams):
  FreeSurfer's program built from the tag with `MRISpositionSurface` replaced, against the port's twin;
- 76 synthetic runs of the official program (statuses, streams, files); 36 synthetic cases of the state before each
  positioning, FreeSurfer's side run 20 times each with one answer; 18 calls that crash FreeSurfer or make it use unset
  memory.

**First timing estimates** (the machine busy, load 40 to 50): `--thickness` 36 s in FreeSurfer (it has no threads there)
and 7 to 10, 4.4 and 3.4 s in the port at 1, 4 and 8 threads; everything before the positioning about half FreeSurfer's
time at one thread (45 against 20 s on ds000005's left hemisphere).
