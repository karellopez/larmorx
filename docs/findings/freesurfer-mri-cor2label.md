# FreeSurfer 8.2.0 `mri_cor2label`: findings of the replica (track F)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's internals; the behaviour is in
`specs/mri_cor2label.md`).

The program is `mri_cor2label/mri_cor2label.cpp` (673 lines); the replica is
`crates-freesurfer/larmorx-freesurfer-cortex/src/mri_cor2label/`.

- **FS-1955**: the branch of `--surf-path` does not set `nargs`, a local of `parse_commandline` that starts at 0 and keeps the last option's
  value. `label-cortex` puts it after `--l <label>` and `make_average_surface` after `--thresh 0.5`, both of 2: right by chance.
- **FS-1956**: `--surf` asks for 2 arguments (`nargc < 2`) and says 3; `hemi = pargv[2]` is then the `NULL` after the arguments, the surface's
  path stays empty and `MRISread("")` fails. `--surf-path` asks for `nargc < 1`, which cannot be: `strcpy(surfpath, NULL)`.
- **FS-1958**: `mri->width` with no test of `MRIread`'s answer.
- **FS-1959**: `for (thresh = delta; thresh < 1; thresh += delta)`; a `delta` that is not a number (`sscanf` leaves it 0) is the same case.
- **FS-1960**: `LabelWrite`'s and `MRIwrite`'s answers are not read.
- **FS-1957**, **FS-1961**: `label_ring > 0 && surf`, `maskfile && surf`; `surfpath[2000]`, checked.
- `lb = LabelAlloc(nv, ...)` makes and fills a point for every voxel of the input; the port makes the points it finds. Measured on a structure
  of ds000005 sub-01's segmentation (256^3 voxels): FreeSurfer's peak 664 MB, the port's 73 MB.
- `c = (int)voxval`: `--id 2` takes the values from 2 up to 3 of an overlay (kept, rule C; the help says "equal").
- `xsum` and the others are `float` sums of up to a million coordinates: the centroid's last printed digit can be off (kept; printed only).
- The help's example lines end in `\\n`: a backslash and an `n` are printed and the lines run together (kept).

Validation: `docs/validation/freesurfer-mri-cor2label.md`.
