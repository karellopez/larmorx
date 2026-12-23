# Findings: FreeSurfer 8.2.0's `mri_surf2surf` (replica, track G)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer's source: `mri_surf2surf/mri_surf2surf.cpp`,
`utils/resample.cpp`, `utils/mrisurf_mri.cpp`, `utils/mrisurf_deform.cpp`, `utils/mrisutils.cpp`). The behaviour is in
`specs/mri_surf2surf.md`; the defects' texts in `larmorx_core::defects` (FS-1911 to FS-1924).

## 1. The mapping

`surf2surf_nnfr` and `surf2surf_nnfr_jac` ("use MRISapplyReg instead!") are the default (`UseOldSurf2Surf = 1`); `--new` calls `MRISapplyReg`. The probe finds
the same values from both. The Jacobian form searches every target vertex's source twice; the port once. The forward searches depend on
nothing but the two surfaces, so they run on the threads; the hits, distances and values are summed afterwards in the vertices' order:
FreeSurfer's bits.

- With `--nohash` the port prints the progress (a number every 100 vertices) at once instead of along the way.
- `MRISapplyReg` skips ripped vertices, the old functions do not. No registration surface read by this program has any.
- The hash table's search looks at most one 16 mm voxel away (`max_mhts` 1); a vertex it finds nothing for is compared with every vertex, which
  the old functions do silently.

## 2. Float and double

- `d = sqrt(x*x + y*y + z*z)` with `float` arguments is C++'s `float` square root: the RMS of `bbregister`'s call is a mean of `float`s.
- `MRISsmoothMRIFast` sums in `float` in the neighbour list's order, the vertex first. The slow form (`USE_FAST_SURF_SMOOTHER` 0) gives the same
  values (probe case `slow-smoother`), so the port has one.
- `MRISgaussianSmooth`: weights in `double`, each product rounded to `float` before it is added. `exp`, `cos`, `pow`, `acos` and `log` are the C library's; with `reproduce` the
  port takes glibc's `exp`, `cos`, `pow` and `log`; its `acos` is the correctly rounded one in both modes (no difference seen).

## 3. The defects

- **FS-1911.** `parse_commandline` does `if (lta == NULL) return(1);`; `main` does not look at the answer.
- **FS-1912.** `if (SrcVals->ct) srcctab = ...` stands before `if (SrcVals == NULL)`.
- **FS-1913.** `check_options` looks at `srchemi` only; `strcmp(srchemi, trghemi)` follows.
- **FS-1914.** `MRISfindClosestVertex` starts from a distance of 10000 and answers -1.
- **FS-1915.** `if (nargc < 3) argnerr(option,3)`, then `pargv[3]`.
- **FS-1916.** `MRISreadValues`' answer is not looked at.
- **FS-1917.** Nor those of `MRISwriteValues`, `MRISwriteCurvature`, `MRISwrite`, `MRISwriteAnnotation`, `MRISwritePatch`; `fopen(RMSDatFile, "w")` is not tested.
- **FS-1918.** `fopen(NULL)`; `vtxnum[num-1]` with `num` 0.
- **FS-1919.** `dsum/f` with `f` 0.
- **FS-1920.** `MRISlabel2Mask` gives NULL after its message, `outmask` stays NULL; `MRIScopyMRI`'s answer is not looked at, so a `.w` file holds the
  registration surface's `val` (0) and a curvature file its `curv` (its own mean curvature or 0).
- **FS-1921.** `outmask = MRIframeBinarize(SrcVals, FLT_MIN, outmask)`: `TrgVals` meant. With other counts `MRISsmoothMRIFast` refuses the mask and the
  output stays unsmoothed.
- **FS-1922.** `prune_thr` is printed; `FLT_MIN` is passed.
- **FS-1923.** `gstd` is set by `--fwhm` only.
- **FS-1924.** `RMSDatFile` lifts the check for `--tval`, but the RMS is only computed inside `if (ApplyReg)` of the positions' branch; `MRIwriteType(TrgVals, NULL,
  MRI_VOLUME_TYPE_UNKNOWN)` prints `MRIwriteType(): code inconsistency (file type recognized but not caught)`.
- `printf("NOT Copying ctab from source\n")` stands outside its `else`: printed always. Kept.
- `--proj-norm` says it needs 2 arguments (it needs 3). Kept.

## 4. Dead code not translated

`MRISdiffusionSmooth`, `MRISdiffusionWeights`, `MRISdiffusionEdgeWeight`, `MRIShksmooth`, `MRISheatkernel`, `MRISareNeighbors`, `MRIScommonNeighbors`,
`MRISsumVertexFaceArea`, `MRISdumpVertexNeighborhood`, `MRISareaTriangle`, `MRIStriangleAngles` (their calls are comments or behind `&& 0`).
