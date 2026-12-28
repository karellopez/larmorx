# freesurfer-cleanroom-measures

The tools of the eighth FreeSurfer clean-room chain (`crates/larmorx-fs-measures`: `mris_volmask`, `mri_label2label`, ...; the small programs of volumes and transforms in
`crates/larmorx-fs-volumes`, which the candidate runs too: a suite of several programs is named `<module>:<program>`, as in `lines.py freesurfer_small_volumes:mri_diff`). FreeSurfer's programs run
as black boxes, through the oracle-output cache or beside the candidate; none is ever given an option of debugging or of a watched voxel or vertex, which
would print the licence file (`fs.refuse`).

| File | What it does |
|---|---|
| `candidate/` | the crate's programs as a program of its own: `fs-measures-candidate <program> <arguments>`, the defects' mode from `LARMORX_UPSTREAM_DEFECTS`, the threads from `OMP_NUM_THREADS`. Its own workspace; build it with `CARGO_TARGET_DIR=<worktree>/target cargo build --release` |
| `lines.py` | a parity suite's lines (`larmorx_validation/parity/freesurfer_volmask.py`, `freesurfer_label2label.py`) with the candidate in place of the installed package, group by group, and seeded ones |
| `replay.py` | recon-all's recorded calls of a program on every recorded head, run again by the candidate and compared with FreeSurfer's files |
| `fs.py` | the official programs through the oracle-output cache; refuses the words above |

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64 PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 8 python -P validation/investigations/freesurfer-cleanroom-measures/lines.py freesurfer_volmask --candidate <program> --seeded 40
scripts/orchestration/boxed.sh 8 python validation/investigations/freesurfer-cleanroom-measures/replay.py mris_volmask --candidate <program>
```

**What black-box runs told of `mris_volmask`** (not in its specification; 2026-12-25). The squared distance of a voxel from a face is Eberly's polynomial
(double precision, nothing below 0) on vertices kept as `float` in voxels: 3,255 of 3,255 voxels within 0.01 of a surface equal, where the nearest point's
own distance misses up to 57 of 100. A crossing is found by the unit normal, then in the two axes that the plane leans to least (Badouel 1990), a face
within 1e-6 of parallel left out: 19,043 of 19,043 voxels within 1e-5 of a surface have FreeSurfer's side. A face turned round has its first and last
corner changed. `--edit_aseg` rounds a voxel's own label and cuts its neighbours'. A limit of 2^31 voxels or more leaves every voxel at the limit; below it, a
limit of some hundred voxels takes FreeSurfer hours. A small surface with a face whose corners coincide mostly ends its run (up to 5,120 faces, not always).

**And of `mri_label2label`**: the registration spheres are scaled around the middle of the box around them, not around the origin; the inferior horns count as lateral
ventricles in `--label-cortex`, white-matter hypointensities (77) not as lesions; `--srcmask ... curv` looks under `(null)//surf/` (the subject's name is empty);
`--baryfill` with a step of 0 or less works as with 0.1.

**And of `mri_surf2volseg`** (2026-12-27): white matter farther than `--wmparc-dmax`, or without any vertex near, gets the hemisphere's unknown label (5001, 5002), not 0; a surface with no
vertex that has the voxel on its right side is left out of the choice (its look counts all the same); the angle's sign is that of the way divided by FreeSurfer's length first (`bisect.py`: at an angle of 0 the last
bit of that division decides whether a voxel gets a second look; the labels are the same). The table of vertices puts a vertex into its cube in single precision and the search ends when the nearest of the
first eight cubes is not farther than half a cube: with a cube of 2 mm a vertex some 0.0001 mm behind a wall is overlooked. `--ctab` is read where it stands among the options; FreeSurfer's own table right after the
segmentation, not at all with `--src`, whose volume keeps its own. With several threads and an annotation without a colour table, FreeSurfer's threads read the table at once and mostly crash.

**And of `mrisp_paint` and `mris_curvature_stats`** (2026-12-27): a TIFF file's pages are followed twice and the file is opened once more before the first page is read (a page with a field that the library does not know is warned of 3 + 3 `n` - 1 times for `n` pages); with
`reproduce`, a tile's rows are cut at the picture's edge, and the tiles are counted `width / tile + 1` in a row, so that they shift where the picture ends with a tile. The discrete curvatures leave each vertex's faces in their order around it: the vertices' areas, added up again after a filter, then have
other last bits. A share is `100 a / b` in single precision. A weight by the areas gives a map its extremes anew, beginning with the first vertex's number from before.

**And of `mris_convert`** (2026-12-27): FreeSurfer keeps things of a surface's earlier places. The normals it writes (`-n`, STL files) and the areas that order the edges of `--upsample` are those of the place where the surface was last
measured (not after `-t`, `--left-right-rev`, `--center`, `--cras_*`, `--to-surf`), its lists of neighbours those from before the faces were turned round; the surface of `--splitgifti` and the two of `--combinesurfs` are never measured. A change that measures
anew (`-s`, `--to-scanner`) also moves a vertex whose faces' normals cancel. A face cut on its side `p q` becomes `p m r`, the new one `m q r` (on `p r`: `p q m` and `q r m`). The angles of `--angle` come from corner normals weighted with the corner's sine; the last three
are multiplied by 180 in single precision. The angle between two faces is an extended sum of extended products: one of 160,000 vertices of a real head told it from the sum in double.

| File | What it does |
|---|---|
| `drawn.py` | a drawn line's folder made again from its seed, both programs' answers and files side by side |
| `convert_real.py` | sMRIPrep's calls and the options of `mris_convert` on a recorded head's surfaces, every file and every line, with the times |
| `both.py` | the official program's streams and files, and the candidate's, for lines of a suite's folder |
| `bisect_voxels.py` | the voxels at which two `mri_surf2volseg` runs part, found by halving the voxels asked for |
| `small_time.sh` | the times of the small volume programs on a recorded head, both programs, 1 to 8 threads |
| `page_times.py` | the times on the evidence pages (`page_times.json`): every call the pages show, both programs in turns at 1, 4 and 8 threads; `--quiet` for the final ones, on a machine with nothing else to do |
| `rounded_angles.c` | the C library's `atan2f`, `atanf`, `acosf` and `asinf` correctly rounded, put before CORE-MATH's library (`LD_PRELOAD`): with them FreeSurfer's own `mrisp_paint` and `mris_curvature_stats` write the clean rooms' default, bit for bit (2026-12-28), so the default differs from FreeSurfer's by the rounding of these angles alone |
| `again.sh` | one call many times on several threads against its answer on one |

**And of the small programs** (2026-12-27; the suites `freesurfer-small-transforms` and `freesurfer-small-volumes`). `mri_matrix_multiply` inverts in place: the fourth row that an `.xfm` leaves open is that of the inverse before it (9 of 600
drawn products told it by their last digit); a MATLAB matrix larger than 4 x 4 is passed over, a smaller one laid over the matrix before. `mri_diff` looks for its largest difference from the first voxel's on, without that one's sign.
`mri_fuse_segmentations` keeps the intensities between voxels as numbers whatever the volume's type: rounded to bytes, two time points that say 0 and 42 tie, and 7,864 voxels of recon-all's own `aseg.fused.mgz` were another label.
`talairach_afd`'s bin of a probability is the one whose middle is nearest. `mri_concatenate_lta` ends with 251 where a volume or a file is lacking.
