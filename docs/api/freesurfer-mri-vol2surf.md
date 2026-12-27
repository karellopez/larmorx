<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_vol2surf.toml: edit that. -->
# mri_vol2surf (a volume read at the vertices of a surface)

`lx.freesurfer.mri_vol2surf` (command line `larmorx freesurfer mri_vol2surf`) is FreeSurfer 8.2.0's `mri_vol2surf`. Reads a volume at the vertices of a subject's surface, or along their normals, on that subject's surface or another's.

Each vertex, or points between the white and pial surfaces on its normal, is taken through the registration into the volume, and the
volume's value there is the vertex's; several points are averaged, or their largest value taken. The values may then move to the
vertices of another subject or of `fsaverage`.

fMRIPrep samples every functional series with it, recon-all the intensities on both sides of the white surface (inside
`pctsurfcon`).

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-vol2surf.md).

It has **a clean room** too (`crates/larmorx-fs-cortex`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_vol2surf.md`](../../specs/mri_vol2surf.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-cortex/PROVENANCE.md); [the record](../validation/freesurfer-vol2surf.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its files and lines are FreeSurfer's: on whole functional series of three real heads as fMRIPrep samples them (on the subject's own vertices, on
`fsaverage5`'s and on `fsaverage`'s) and on `pctsurfcon`'s calls every one is the same, to the last bit; by default it differs only where a defect below is
corrected. The files are the same for any number of threads.

**Speed.** fMRIPrep's call on a whole series, a first estimate on a busy machine (FreeSurfer's program works on one thread): 240 volumes of 64 x 64 x 34 voxels
in 3 s on one thread, 1.1 on four, 0.7 on eight, where FreeSurfer's takes 17; on `fsaverage`'s vertices 4.0, 1.3 and 1.0 s (23 s); 280 volumes of 160 x 160 x 96
voxels on `fsaverage5`'s 7.5, 3.3 and 1.8 s (25 to 33 s), most of it the unpacking of the 2.5 GB file. One volume takes 0.1 s (0.8 to 1 s).

**Memory.** On one thread a long series (`.nii`, `.nii.gz`; read nearest or between voxels, without a shift map or smoothing in the volume) goes by as a stream, and only the voxels
that the cortex touches are kept: 174 MiB for the first series (FreeSurfer 497), 233 to 277 for the last (2,980). On several threads the volume is read whole, as many times faster as there
are threads for it: 60 % of FreeSurfer's memory for the first series, as much for the last.

The programs of their own (`--closest-vertex`, `--norm-pointset`, `--profile`, `--vol2surf`, `--v2slabel`) and `--projopt` are there too, on the command line.

## Python

`lx.freesurfer.mri_vol2surf(volume, hemisphere, output=None, *, reg=None, regheader=None, ref=None, mni152reg=False, rot=None, trans=None, srcsubject=None, surf=None, inflated=False, projfrac=None, projdist=None, projfrac_avg=None, projfrac_max=None, projdist_avg=None, projdist_max=None, thickness=None, projopt=None, interp=None, float2int=None, fixtkreg=None, use_new=False, voxel_shift_map=None, vsm_pedir=None, vsm_reg=None, fwhm=None, surf_fwhm=None, trgsubject=None, icoorder=None, surfreg=None, mapmethod=None, hash=None, cortex=False, mask=None, frame=None, scale=None, out_type=None, src_type=None, default_type=None, reshape=None, reshape3d=False, rf=None, rft=None, voxel_hits=False, srchit_type=None, nvox=False, srchits=None, trghits=None, srcsynth=None, srcsynth_index=False, seedfile=None, copy_ctab=False, vg_thresh=None, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_vol2surf("bold.nii.gz", "lh", reg="boldref2fsnative.lta", interp="trilinear",
                               projfrac_avg=(0, 1, 0.2), srcsubject="sub-01", trgsubject="fsaverage",
                               subjects_dir="derivatives/freesurfer")
r.output.shape                                                         # (163842, time points)
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriVol2surfResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `np.ndarray` or `Path` | The values. |
| `voxel_hits` | `Image` or `Path` or `None` | How many vertices each voxel was read for. |
| `nvox` | `str` or `Path` or `None` | How many voxels were read, as text. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_vol2surf [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_vol2surf` | Python | Meaning |
|---|---|---|
| `--mov`, `--src`, `--srcvol` | `volume` | The volume. |
| `--hemi` | `hemisphere` | The hemisphere. |
| `--o`, `--out` | `output` | The values. Without a name it comes back in memory. |
| `--reg`, `--srcreg` | `reg` | The registration from the volume to the subject's anatomy: a `register.dat`, or a transform in either direction. This or `regheader` is needed. |
| `--regheader` | `regheader` | The subject, whose scanner coordinates and the volume's are taken as the same. |
| `--ref` | `ref` | That subject's volume (`orig.mgz`). |
| `--mni152reg` | `mni152reg=True` | The registration of MNI152's 2 mm template to `fsaverage`, from FreeSurfer's folder. |
| `--rot` | `rot` | Rotations applied after the registration, in degrees. |
| `--trans` | `trans` | Translations applied after it, in mm. |
| `--srcsubject` | `srcsubject` | The subject, instead of the one the registration names. |
| `--surf` | `surf` | The surface, by its name in the subject's folder (`white`). |
| `--inflated` | `inflated=True` | The inflated surface. |
| `--projfrac` | `projfrac` | Reads at this part of the thickness along the normal. |
| `--projdist` | `projdist` | Reads at this distance along the normal, in mm. |
| `--projfrac-avg` | `projfrac_avg` | Averages the points from the first to the second part of the thickness, in steps of the third. |
| `--projfrac-max` | `projfrac_max` | The largest value of those points. |
| `--projdist-avg` | `projdist_avg` | Averages the points from the first to the second distance, in steps of the third. |
| `--projdist-max` | `projdist_max` | The largest value of those. |
| `--thickness` | `thickness` | The thickness, by its name in the subject's folder (`thickness`). |
| `--projopt` | `projopt` | The gray matter's value by least squares from the voxels' parts of gray and white matter: the name's beginning of the volumes of those parts. |
| `--interp` | `interp` | How a value between voxels is made (`nearest`). |
| `--float2int` | `float2int` | How a point becomes a voxel (`round`). |
| `--fixtkreg`; `--nofixtkreg` | `fixtkreg=True`; `False` | Mends a registration made for `tkreg`'s way (it does). |
| `--use-new` | `use_new=True` | The second way to read the volume, which knows voxel-shift maps. |
| `--vsm` | `voxel_shift_map` | A voxel-shift map: the volume's distortion is corrected while it is read. |
| `--vsm-pedir` | `vsm_pedir` | The axis of that map: 1, 2 (it is) or 3, negative for the other direction. |
| `--vsm-reg` | `vsm_reg` | The registration of that map to the volume. |
| `--fwhm` | `fwhm` | The volume is smoothed first, by so many mm. |
| `--surf-fwhm` | `surf_fwhm` | The values are smoothed on the surface, by so many mm. |
| `--trgsubject` | `trgsubject` | The subject whose vertices get the values (`fsaverage`), or `ico` for an icosahedron. |
| `--icoorder` | `icoorder` | The order of that icosahedron (7: 163842 vertices). |
| `--surfreg` | `surfreg` | The registration of the two subjects' surfaces (`sphere.reg`). |
| `--mapmethod` | `mapmethod` | Whether every vertex of the source counts (`nnfr`, it does) or each target takes its nearest alone (`nnf`). |
| `--hash`, `--usehash`; `--nohash` | `hash=True`; `False` | Finds the nearest vertices with a table (it does). |
| `--cortex` | `cortex=True` | 0 outside the cortex. |
| `--mask` | `mask` | 0 outside this label. |
| `--frame` | `frame` | One frame of the volume alone. |
| `--scale` | `scale` | Every value times this number. |
| `--out_type`, `--ofmt` | `out_type` | The output's format, when its name does not say it (`paint`: a paint file). |
| `--src_type`, `--srcvol_type`, `--srcfmt` | `src_type` | The volume's format, when its name does not say it. |
| `--default_type` | `default_type` | The format of names that say nothing. |
| `--reshape`; `--noreshape` | `reshape=True`; `False` | Gives the output several columns and slices, for formats that hold no long rows. |
| `--reshape3d` | `reshape3d=True` | The shape 42 x 47 x 83, for the 163842 vertices of `fsaverage`. |
| `--rf` | `rf` | The slices of that shape. |
| `--rft` | `rft` | About so many slices (20). |
| `--srchit`, `--srchitvol` | `voxel_hits` | How many vertices each voxel was read for. `True`: in memory. |
| `--srchit_type`, `--srchitvol_type`, `--srchitfmt` | `srchit_type` | The format of that volume. |
| `--nvox` | `nvox` | How many voxels were read, as text. `True`: in memory. |
| `--srchits` | `srchits` | How many target vertices each source vertex gave its value to, as a paint file. |
| `--trghits` | `trghits` | How many source vertices each target vertex got a value from, as a paint file. |
| `--srcsynth` | `srcsynth` | Noise from this seed instead of the volume's values. |
| `--srcsynth-index` | `srcsynth_index=True` | The voxels' numbers instead of the volume's values. |
| `--seedfile` | `seedfile` | The seed is written to this file. |
| `--copy-ctab` | `copy_ctab=True` | The output gets the volume's colour table. |
| `--vg-thresh` | `vg_thresh` | How far two volumes' geometries may differ and count as the same (0.001). |
| `--sd` | `subjects_dir` | |
| `--projfrac-int`, `--projdist-int` | | `projfrac_avg` and `projdist_avg`, by an older name. |
| `--no-reshape`, `--dontusehash` | | `reshape=False` and `hash=False`. |
| `--v2slabel`, `--profile`, `--vol2surf`, `--norm-pointset`, `--closest-vertex` | | Programs of their own: use the command line. |
| `--srcoldreg`, `--srcwarp` | | Read, and without an effect. |
| `--v`, `--debug` | | What the program says of one vertex, and of its options. |
| `--help`, `--version` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_vol2surf`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-997**: the closest-vertex search of the surface hash table within one voxel (MHTfindClosestVertexNoXYZ: mri_surf2volseg, mri_vol2surf, mri_label2label, mris_ca_label, mris_place_surface, mris_register) returns no vertex (-1, at 1000 mm) for a point with no vertex within one voxel of the table, although its description promises a full search then; the programs take that answer as far from the surface, so it is kept.
- **FS-1978**: mri_vol2surf --interp sinc on a volume of several frames gives every frame the first one's values; corrected: each frame sampled.
- **FS-1979**: mri_vol2surf --interp cubic without --use-new writes 0 at every vertex; corrected: cubic B-splines, as with --use-new.
- **FS-1980**: mri_vol2surf --frame 0 writes every frame (a later frame alone is kept as asked); corrected: the first frame alone.
- **FS-1981**: mri_vol2surf with --use-new or --vsm takes --projfrac's values for millimetres and --projdist's for parts of the thickness (which it then has not read: the surface itself is sampled); corrected: each as its name says, as without these options.
- **FS-1982**: mri_vol2surf --nvox and --srchit count the voxels of the last sampled point of the normals only when several are averaged; corrected: of every point (without these options the count printed stays FreeSurfer's, the last point's).
- **FS-1983**: mri_vol2surf --trghits crashes (it reads a surface it does not have yet); corrected: the target's counts are written.
- **FS-1984**: mri_vol2surf --reshape3d without another target subject crashes; corrected: the subject's own vertices are reshaped when there are 163842.
- **FS-1985**: mri_vol2surf with a range along the normal whose step does not lead on (0 or below) never ends, one without a point (the first above the last) crashes; corrected: an error (status 1; the endless one in both modes).
- **FS-1986**: mri_vol2surf --v, --ref and --v2slabel without all their values read a missing argument: a crash, or a volume named (null); corrected: an error that names the option.
- **FS-1987**: mri_vol2surf ends with a buffer overflow (status 134) when a file's name made from the subjects folder reaches 2000 bytes; corrected: the whole name is used.
- **FS-1988**: mri_vol2surf --closest-vertex with a transform of another volume than the surface's says ERROR and goes on with the point as it is: a wrong vertex, status 0; corrected: an error (status 1).
- **FS-1989**: mri_vol2surf --norm-pointset with a vertex the surface does not have reads memory it does not own; an error in both modes, noted.
- **FS-1990**: mri_vol2surf --projopt notes the voxels it has taken in bytes: from the 255th vertex on a voxel counts once for each sampled point in it, which weighs the fit; corrected: once per vertex.
- **FS-1991**: mri_vol2surf --projopt cuts the volume's values to whole numbers before the fit; corrected: the values as they are.
- **FS-1992**: mri_vol2surf --projopt samples points outside the volume (the voxels it reads there are others, or memory it does not own: mostly a crash); corrected: they are left out.
- **FS-1993**: mri_vol2surf --mask with a label of another surface (a vertex number the surface does not have) stops marking there and sets the rest of the label's vertices to 0, status 0; corrected: an error (status 1).
- **FS-1994**: mri_vol2surf --v2slabel, --profile and --norm-pointset never end with a step that does not lead on (0 or below); an error in both modes, noted.
- **FS-2355**: mri_vol2surf keeps the first kind of points along the normal once another one follows: --projdist and then --projfrac takes the part of the thickness for millimetres, --projdist-max or --projfrac-max and then -avg or a single point gives the largest value; corrected: the last option's kind (reproduce: the first's).
- **FS-2356**: mri_vol2surf --projfrac-avg and its like add the step in single precision and stop once the sum passes the end: from 0 to 1 by 0.1 the point at 1 is left out (by 0.2 it is there); corrected: the last point is the end of the range where the steps lead to it (reproduce: left out).
- **FS-2357**: mri_vol2surf --projopt fits the first frame alone: a volume of several frames gives one, and --frame with a later one ends with an error after all the work; corrected: every frame, or the one asked for (reproduce: FreeSurfer's).
- **FS-2358**: mri_vol2surf --profile, --v2slabel, --vol2surf, --norm-pointset and --closest-vertex with a word that is no number where one must stand go on with what their memory held (a distance of 1e-310, a coordinate system of 32690); larmorx ends with an error in both modes, noted.
- **FS-2359**: mri_vol2surf --profile and --v2slabel with a range that holds no point (its first distance above its last) sample nothing and write a volume without frames, or 0 at every vertex, with status 0; corrected: an error (status 1).
- **FS-2360**: mri_vol2surf --vol2surf with a kind of projection other than 0 and 1 samples the surface itself, whatever distance is given, status 0; corrected: an error (status 1).
- **FS-2361**: mri_vol2surf --profile with a sigma of 0 or more takes the derivative per voxel along the normal and divides it by the columns' size: wrong per millimetre where the voxels are not cubes; corrected: by the length each normal has in voxels (the same where the voxels are cubes).
- **FS-2362**: mri_vol2surf --reg with a transform that lacks the geometry of one of its two volumes (an .xfm, an .lta without them) takes its matrix for a register.dat's, whatever kind and direction it has: wrong places, status 0; corrected: an error (status 1).
- **FS-2363**: mri_vol2surf --srchit, --nvox, --srchits and --trghits whose file cannot be written say so and end with status 0; corrected: status 1, once the output is written.
- **FS-2364**: mri_vol2surf --closest-vertex with a surface that holds no volume's geometry ends with the library's error (status 252) even for a point in the surface's own coordinates, which need none; corrected: the vertex is found (a point in scanner coordinates: an error, status 1).
- **FS-2365**: mri_vol2surf --mask or --cortex with a paint file on another subject's vertices looks the label up on the subject's own surface too and says ERROR when that one has fewer vertices (the values are right, status 0); corrected: nothing said.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
