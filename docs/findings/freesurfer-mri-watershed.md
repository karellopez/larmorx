# Findings: FreeSurfer 8.2.0's `mri_watershed` (replica, track G)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer's source:
`mri_watershed/mri_watershed.cpp`). The behaviour is in `specs/mri_watershed.md`; the defects'
texts in `larmorx_core::defects` (FS-1650, FS-1652 to FS-1659); the unit checks in
`validation/probes/fs-watershed/`.

## 1. The port's state (relay 1, 2026-12-22)

Queue items 3.6-02 and most of 3.6-03: `main`, `get_option`, the atlas's maps, `MRI_weight_atlas`,
the watershed (`Watershed`: `AnalyzeT1Volume`, `Allocation`, `Pre_CharSorting`, `CharSorting`,
`Analyze`, `PostAnalyze`) and `-wat`'s `Save`. `Template_Deformation` and what it reaches (the rest
of 3.6-03 to 3.6-06) stop with "is not ported yet"; so does a transform that is not voxel to voxel
(`GCAreinit`, fs.gca, not in main or the running tracks on 2026-12-22).

Unit checks (`cmp_unit.sh`, FreeSurfer's own program with a hook in place of `Watershed`, its
state hashed at six points): recon-all's call on the six classic heads the same through
`PostAnalyze`; `-wat` the same end to end, output volume included, on 8 cases (T1, nu, orig, a
dimmed nu that `Decision` rescales, the atlas, `-n`, `-t`/`-h`, `-xthresh`); the no-atlas, `-s`,
`-c`/`-r` cases the same up to the port's stop. `-no_seedpt` with the atlas: the same in
`reproduce`, different by design in `fix` (FS-1659).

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
- Not yet decided (relay 2): `seed_coord[30][4]` gains the atlas's seeds after the user's
  (`FindSeedPrior` adds up to 20 past `-s`'s up to 30: `seed_coord[30]` overlaps `nb_seed_points`,
  FS-1651 reserved); a `-s` seed in the two-voxel border (counted in `tabdim` but not sorted by
  `CharSorting`: a `Table` row one short, out of bounds when `tabdim` is a perfect square); `-keep`'s
  slice loop bounded by `PreEditVol->height` (wrong only for non-cubic volumes); the 21st
  `-xmask` (`xmasks[20]`); `mask_in_fnames[n]` of `STRLEN` bytes (a name of 1,024 bytes or more:
  `strcpy` into a static array; the official build's fortify check to be measured).

## 4. Other facts

- `MRImaxsegment` prints `heap usage = <n> Kbytes.` (the process's `VmData`): FreeSurfer's number
  and the port's differ by design; masked.
- The official x86-64 build compiles `FAST_GCAsourceVoxelToPrior` (affine.hpp's SSE products); an
  ARM64 build would call `GCAsourceVoxelToPrior` instead (other numbers possible). The port follows
  the x86-64 build.
- No OpenMP in the program's own file; the threads are the library's (to time with the template
  deformation).
- `Gdiag` stays 0 (the program never calls `DiagInit`): `Analyze`'s progress lines never print.
