# Findings: FreeSurfer 8.2.0's `mri_watershed` (replica, track G)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer's source:
`mri_watershed/mri_watershed.cpp`). The behaviour is in `specs/mri_watershed.md`; the defects'
texts in `larmorx_core::defects` (FS-1650 to FS-1671); the unit checks in
`validation/probes/fs-watershed/`.

## 1. The port's state (relays 1 and 2, 2026-12-22)

Queue items 3.6-02 to 3.6-06: the whole program. Unit checks (`cmp_unit.sh`: FreeSurfer's own
program with hooks, its state hashed at six points of the watershed and nine of the template
deformation): recon-all's call on the six classic heads the same from the first line to
`brainmask.auto.mgz`; on ds005454-sub-16 twenty option calls the same (with and without the atlas:
`-less`, `-more`, `-wat+temp`, `-first_temp`, `-surf`, `-LABEL`, `-useSRAS`, `-brainsurf`,
`-shk_br_surf`, `-surf_debug`, `-man`, `-dark`, `-c`/`-r`, `-atlas`, nu and a dimmed volume), the surfaces'
bytes included. What FreeSurfer's program never reaches (FS-1664: a refused shape, `-atlas`'s
correction, `generateFinalMRI`) is checked against `ws_unit_own`, the same harness with
`SphereAverageVals` reading the sphere's own values: four calls the same.

## 2. The basin table

`Cell` is `{unsigned char type; void *next}`; `next` points at another voxel's `Cell` (type 1:
joined), at a `BasinCell` (types 2 and 3, later 6 and 8: a basin's own voxel), or, from
`PostAnalyze` on, at `MRI_var->intbasin + value` (types 0 and 4). FreeSurfer reads `next` by the
type the cell has at the time and compares links as pointers (`TRY`, `TRYMERGE`). The port tags
each link (`Next::Cell`, `Next::Basin`, `Next::Value`); distinct objects have distinct tags, so the
comparisons give the same answers. A basin record freed by FreeSurfer stays in the port's vector:
no freed record is read again on the paths ported (a type-9 cell's record is never read; the
`PostAnalyze` final switch reads only live records).

`MergeRoutine` copies the cell (`Cell cell = MRI_var->Basin[k][j][i];`) and changes the copy: the
voxel is never marked, so the border list can hold a voxel more than once, and the type-1 branch
writes into the padding byte of the cell its copy points at (`((Bound*)cell.next)->val`, byte 3 of
a 16-byte `Cell`): no visible effect, and no type-1 cell is left when `-wat` reaches it.

## 3. The defects

- **FS-1656.** `Analyze` adds `((BasinCell*)Basin[seed].next)->size` for each seed; a seed joined
  to the global minimum's basin (`Pre_CharSorting`) has type 1 and points at the global minimum's
  `Cell`, whose bytes 8 to 15 (`next`, the global `BasinCell`'s address) are read as the size. The
  recorded log of ds000005-sub-01-classic shows `main basin size=1754190687112044 voxels`: 18
  seeds times about 9.7 x 10^13 plus the size. The number varies with the address (ASLR). Its only
  use besides the message is `PostAnalyze`'s test `main_basin_size < estimated_size/5`, which a
  seed thus makes false. `reproduce` adds 0x555555559000 per such seed (a deterministic stand-in);
  `fix` counts the global basin once (rule A). The unit checks mask the two printed lines.
- **FS-1657.** `PostAnalyze`'s complement search reads `cell = (Cell*) Basin[k][j][i].next`: for a
  joined voxel that is the cell it joined (the intended walk), for a basin's own voxel it is the
  `BasinCell`, read as a `Cell` (`type` = the basin's depth, `next` = its size as an address): a
  depth of 1 makes `TypeVoxel` dereference the size, a depth of 2 makes the size test dereference
  it (crash); other depths pass the basin's own voxel over. Reached only when the main basin is
  under a fifth of the estimate, which a seed point prevents (FS-1656): without the atlas and
  without `-s`.
- **FS-1650, FS-1652, FS-1658.** Reads and writes outside the volume: the white matter cube
  (`xmin = xmax - 2r` below 0), a `-s` seed beyond the volume (only `< 0` is checked; the seed's
  voxel and `Basin` cell written), the complement search's box and `AroundCell`/`Merge`'s byte
  coordinates (`unsigned char` parameters: 256 wraps to 0, 0 - 1 to 255).
- **FS-1653.** `analyseWM`'s low-side fit starts at `3 WM_MIN / 2 - WM_intensity / 2`, which can be
  negative: `tab[k]` read below the 256-entry stack array.
- **FS-1654, FS-1655.** `get_option` reads `argv[2..4]` without a count (but for the single-letter
  options); the 51st `-mask`'s `ErrorExit` has `%s` for `MAX_MASK_VOLUMES` (an `int`).
- **FS-1659.** `main`'s atlas block toggles `Tregion`, `seedprior` and `preweightemp` (`if (x==0)
  x=1; else x=0;`); the options only ever set them to 0.
- **FS-1660.** `local_params` counts into `int n[6]`, never set. The recorded runs print counts whose
  regions add up to the whole brain's: the stack held zeros.
- **FS-1661.** `MRIScomputeCloserLabel` accepts any label below 5, so `AtlasToRegion`'s -1 (outside the
  prior grid, or a prior without labels) becomes the vertex's `annotation`. Reached in recon-all's
  recorded run of ds005454-sub-16-classic, whose Talairach registration is wrong (13,608 of 39,306
  counts have no region there). In the official build (the disassembly of `local_params`; frame
  offsets from `%rsp`): `CSF_percent` is at 0x100, `int_percent` at 0x3100, `n` at 0xb0, `n2` at 0xa4,
  `tab` at 0xd0. So `CSF_percent[-1][v]` lies 0x700 below the stack pointer (values below 224: lost;
  224 and more, never met: other locals), `n[-1]++` adds one unit in the last place to `n2[2]`, which
  the loop reads again at the next point, and `int_percent[-1]` is `CSF_percent[5]`: the grey matter
  counts of these vertices go into OTHER's fluid histogram, which OTHER's grey matter analysis then
  reads. In `MRI_variables`, `CSF_HALF_MAX[-1]` is `CSF_intens[5]`, `CSF_MAX[-1]` `CSF_HALF_MAX[5]`,
  `TRANSITION_intensity[-1]` `GM_intensity[5]`, `GM_intensity[-1]` `GM_MIN[5]`. `reproduce` does all of
  this and gives the recorded bytes.
- **FS-1662.** `CSF_intensity + k`, k from -2, with a CSF value of 0 or 1: `int_percent[i][-1]` and
  `[-2]` are the table before (entries 255 and 254); `CSF_percent[0][-2]` is `tab[3][5..8]` (the last
  tuple `FindWM` saw) and four bytes never written, `[-1]` eight bytes never written; `gmnumber[-1]`
  is `CSF_intensity` with its padding, `[-2]` `TRANSITION_intensity[4]` and `[5]`. The golden head reaches it
  (its recorded value depends on it).
- **FS-1663.** `tmp CSF / buff` with `buff` 0: 0/0, and `MAX(0, NaN)` is the NaN (`0 >= NaN` is false),
  converted to 2^63. Reached on ds004173-sub-603309-classic (one region).
- **FS-1664.** `SphereAverageVals` adds `sphere->mris->vertices[..].val`: `sphere->mris` is the surface the
  `Sphere` was copied from, whose `val` nothing sets. The function was `MRISaverageVals(sphere)` before
  the sphere got a class of its own. `mrisLocalizeErrors` therefore always answers 1:
  `MRISCorrectSurface`, `generateFinalMRI`, `computeCOG` and `MRISFineSegmentation`'s second validation
  never run. With the marks averaged: 6.82, 13.06, 3.51, 0.00, 0.00 and 61.18 % of wrong vertices on
  the six heads (FreeSurfer prints 0.00 for all): the shape is refused on ds005454-sub-16 only, whose
  strip is wrong anyway; on the five others the output has the same bytes. Kept in both modes (rule C):
  the correction brings no gain (section 5). The reads are inside the surface's tables.
- **FS-1665.** `writeSurface` sets `useRealRAS`, `MRISwrite` stores scanner coordinates, and `MRISread`
  (8.2.0: `dotkrRasConvert`) turns them into tkregister ones; `label_voxels` then calls
  `MRISpeelBrain` with `myWorldToVoxel = MRIworldToVoxel`.
- **FS-1666.** `char fname[512]` with `sprintf` and `strcat` (checked copies in the official build).
- **FS-1667.** `for (s=0; s < PreEditVol->height; s++)`.
- **FS-1668.** `mri_buf->c_r = lta->xforms[0].dst.c_r; ... MRIcopyHeader(mri_with_skull, mri_buf);`: the
  copy undoes the three lines before it.
- **FS-1669.** `LTA *lta = (LTA *) (parms->transform->xform)` whatever the type.
- **FS-1670.** `for (iter=0; niter; iter++) { ... niter--; }` from a negative `dark_iter`.
- **FS-1651.** `seed_coord[30][4]` gains the atlas's seeds after `-s`'s: from 11 seeds of the user's on
  the table can overflow into `nb_seed_points` itself. The port's table grows, in both modes, noted.
- Kept and documented (rule C): `found_wm` is tested before the loop that sets it, so every run widens
  the white matter's bounds by 10, counts the fluid twice and prints `couldn't find WM with original
  limits - expanding` (the bounds every later step is tuned with); `analyseGM` smooths and clears
  `gmnumber` again for each region; `brain_params`' second z extent uses the same end as the first;
  `shrinkstep`'s bounds start from the volume's dimensions and 0; `MRISscaleFields`' variance sum starts
  from the last variance (`field=var==0;`): one part in 10,242; `MRISFineSegmentation` asks for its last
  ten passes towards the image's gradient in the pass that ends it (`graditer = 1`): never run.
- **FS-1671.** The exclusion masks' table holds 20 (`xmasks[20]`) and neither `-xmask` nor `-sa-xmask`
  checks its count: the official program ends with status 139 when it applies a 21st.
- **FS-1853** (2026-12-30, track A's relay 89, from chain 4's black-box runs): for an input that is conformed first the
  script of `main` makes the LTA's matrix `MatrixMultiply(m_conform, m_L)`, where `m_conform` takes a conformed voxel to the
  input's and `m_L` an input's voxel to the atlas's: the product must be `m_L x m_conform`. The atlas then lies elsewhere (Dice
  of the brain with the right one 0.32 to 0.90 on three heads put on their scanner's grid). By default the right product.
- **FS-1851** (the same day): `MRIconform` gives a volume whose cached map (`i_to_r__`) is that of the empty volume
  `MRIallocHeader` made, whose centre is the scanner's origin; the template is fitted, and the surfaces are written, by it (5 to 34 mm
  off). By default the map is made again after the conforming (`conformed_map`).
  Both: `validation/investigations/freesurfer-watershed-conformed/`: three heads, two calls each; `reproduce` gives FreeSurfer's volumes
  and surfaces, the default gives the clean room's in every voxel and vertex (it was written without the source).
- Same answer, not a defect: a `-s` seed in the two-voxel border (counted, never sorted: the official
  program's output is the port's).
- Not `mri_watershed`'s own: a `-mask` name of 1,100 bytes ends in the library's name handling (FS-249,
  `buffer overflow detected`, status 134, undefined before it); the open probe has no such case.

## 4. Other facts

- `MRImaxsegment` prints `heap usage = <n> Kbytes.` (the process's `VmData`): FreeSurfer's number
  and the port's differ by design; masked.
- The official x86-64 build compiles `FAST_GCAsourceVoxelToPrior` (affine.hpp's SSE products); an
  ARM64 build would call `GCAsourceVoxelToPrior` instead (other numbers possible). The port follows
  the x86-64 build.
- No OpenMP in the program's own file; the threads are the library's (to time with the template
  deformation).
- `Gdiag` stays 0 (the program never calls `DiagInit`): `Analyze`'s progress lines never print.

## 5. The template deformation's sensitivity (measured, relay 2)

`FitShape`'s and `MRISFineSegmentation`'s forces compare bytes with thresholds at every pass, so a
change in one function's last bit grows. FreeSurfer calls glibc's `tanh` (a `double`, `calcForce2`) and
`tanhf` (`MRISFineSegmentation`), and so does the port by default (the user's decision of 2026-12-23;
`--rounding exact` takes the exactly rounded ones, the default until then). Measured with
`validation/probes/fs-watershed/tanh_spread.sh`: the default gives FreeSurfer's recorded brain on
these four heads exactly (0 voxels), so what `--rounding exact` changes is the last bit of `tanh` alone:

| head (classic) | voxels that differ | Dice |
|---|---|---|
| ds000005-sub-01 | 10,878 of 1,484,280 | 0.9963 |
| ds000228-sub-pixar008 | 21 of 1,280,441 | 1.0000 |
| ds002422-sub-02 | 10,507 of 1,768,789 | 0.9970 |
| ds005003-sub-RS001 | 14,675 of 2,111,985 | 0.9965 |

(ds004173-sub-603309: 21,674 of 1,654,724, 0.9934, of which FS-1663's correction alone 21,243.) So
0.996 is the numerical spread of FreeSurfer's own result on recon-all's call, and an equivalence test of a
clean room cannot be stricter. With `-atlas` a third function counts: the template is aligned with the
surface on the sphere through `atan2f` (`MRISPfunctionVal`, `MRISfromParameterization`), and its last bit
alone moves the brain to Dice 0.9929 (`atlas-alone` of the open probe, ds000005, no defect corrected; the
default gives FreeSurfer's bytes). The validation record gives every case with both roundings. Against
fMRIPrep's masks of the same heads
(`validation/probes/fs-watershed/against_fmriprep.py`) FreeSurfer's and the exactly rounded functions' have the same Dice
to 0.001 (0.944, 0.957, 0.954, 0.936 to 0.937, 0.940); on ds005454-sub-16, where the strip fails (0.52),
FS-1664's correction alone gives 0.514 and the default of relay 2, which had it, 0.492: neither is a brain.

**How far FreeSurfer's own brain moves when its input changes by nothing that matters** (relay 3,
`validation/probes/fs-watershed/input_spread.py`; the table in the validation record): the official
program on `T1.mgz` with some voxels inside the head one unit higher or lower. One voxel changes
nothing, on any head and at any of the 36 places tried (also within three voxels of the brain's edge):
its byte would have to cross a threshold where a vertex looks. A hundred voxels move the
brain on 13 of 18 draws, to Dice 0.9950 to 0.9962 on ds000005-sub-01, where the exactly rounded functions
are at 0.9963; one voxel in a thousand, or in a hundred, moves it further than they do on the five
heads whose strip works (Dice 0.9846 to 0.9979). On ds005454-sub-16 it moves to 0.946 to 0.962; the
exactly rounded functions, with FS-1661 corrected there, are at 0.9495 (0.9283 while FS-1664 was corrected too).
So on those five heads the exact rounding is outside the spread of one voxel and inside that of rounding
noise. **Decided by the user (2026-12-23): the C library's functions by default, `--rounding exact` for the
others**; the default's brain is then FreeSurfer's own on the four heads where no defect is corrected.

**Each correction alone** (`validation/probes/fs-watershed/corrections.py`), against the v8 stream's
brain mask of the same head (another method):

- FS-1663 reaches ds004173-sub-603309 only: Dice 0.9556 without it, 0.9560 with it, a change below the
  noise above: no loss, and the correction stays.
- FS-1661 reaches ds005454-sub-16 only, whose strip fails in FreeSurfer too: 0.5282 without it, 0.5154
  with it. No gain, but FreeSurfer reads and writes outside its tables there, which the default never
  does (D13): the correction stays.
- FS-1664 reaches ds005454-sub-16 only: 0.5282 without it, 0.5215 with it (and, among the open probe's option
  cases, the native volume with the atlas: Dice 0.9876 with FreeSurfer's brain, 0.9901 without it). No gain on
  any head: rule C, the
  default keeps FreeSurfer's behaviour (the orchestrator, 2026-12-22; until then it was corrected).

## 6. Speed

FreeSurfer's program runs one thread but for the library's loops. Times and memory: the validation
record.
