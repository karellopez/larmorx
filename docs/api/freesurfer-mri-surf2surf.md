<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_surf2surf.toml: edit that. -->
# mri_surf2surf (values of one surface on another's vertices)

`lx.freesurfer.mri_surf2surf` (command line `larmorx freesurfer mri_surf2surf`) is FreeSurfer 8.2.0's `mri_surf2surf`. Takes values that belong to the vertices of one subject's surface to the vertices of another's, by the two spheres that recon-all registered.

Each target vertex gets the value of the source vertex nearest to it on the registered spheres; source vertices that are nearest to none
are averaged in (`nnfr`). The values can be smoothed or masked on the way. They may also be what a surface itself holds: its
positions, its normals, or an annotation.

`bbregister` measures with it how far two registrations move the white surface apart.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-surf2surf.md).

It has **a clean room** too (`crates/larmorx-fs-cortex`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_surf2surf.md`](../../specs/mri_surf2surf.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-cortex/PROVENANCE.md); [the record](../validation/freesurfer-surf2surf.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its files and lines are FreeSurfer's: on three real heads the thickness and the areas on `fsaverage`, its parcellation on a head, the white surface in a functional
image's space and a whole functional series on the cortex mapped and smoothed, and `recon-all -qcache`'s smoothing on `fsaverage`: every one is the same, to the last bit; by default
it differs only where a defect below is corrected. The files are the same for any number of threads.

**Speed.** First estimates on a busy machine, both programs on one thread, on four and on eight: a thickness map onto `fsaverage` 5.6, 5.0 and 3.8 s for FreeSurfer's program, 0.20, 0.12
and 0.12 s here; a series of 240 time points onto `fsaverage` 7.2, 6.0 and 6.2 s against 0.5; the same series smoothed by 6 mm on the subject's own surface 21, 14 and 12 s against 1.4, 0.7 and
0.7; `-qcache`'s smoothing by 25 mm 4.0, 2.2 and 2.3 s against 0.8, 0.3 and 0.3. It holds an eighth to a half of FreeSurfer's memory.

The reports of the mapping (`srchits`, `srcdist`, `trghits`, `trgdist`, `vtxmap`) are written with `new=True` too. The smoothing by a Gaussian on the sphere (`--conv`), the
distances of a registration (`--rms`), patches and the two programs of their own are there on the command line.

## Python

`lx.freesurfer.mri_surf2surf(srcsubject=None, trgsubject=None, hemisphere=None, output=None, *, sval=None, sfmt=None, sval_xyz=None, sval_tal_xyz=None, sval_nxyz=None, sval_area=None, sval_rip=None, sval_annot=None, tval_xyz=None, subject=None, srchemi=None, trghemi=None, srcicoorder=None, trgicoorder=None, surfreg=None, srcsurfreg=None, trgsurfreg=None, dual_hemi=False, projfrac=None, projabs=None, reg=None, reg_inv=None, reg_inv_lrrev=None, mul=None, div=None, synth=False, seed=None, ones=False, norm_var=False, fwhm_src=None, fwhm=None, nsmooth_in=None, nsmooth_out=None, label_src=None, label_trg=None, label_invert=False, cortex=None, prune=None, prune_thr=None, mapmethod=None, jac=False, hash=None, new=None, srchits=None, srcdist=None, trghits=None, trgdist=False, vtxmap=False, tfmt=None, frame=None, reshape=None, reshape_factor=None, reshape3d=False, split=False, no_rev_face_order=False, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_surf2surf(srcsubject="sub-01", trgsubject="fsaverage", hemisphere="lh",
                                sval="lh.thickness.mgh", fwhm=10, cortex=True, subjects_dir="derivatives/freesurfer")
r.output                                                               # the thickness on fsaverage's vertices
lx.freesurfer.mri_surf2surf(srcsubject="fsaverage", trgsubject="sub-01", hemisphere="lh", sval_annot="aparc.annot",
                            output="lh.from-fsaverage.annot", subjects_dir="derivatives/freesurfer")
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriSurf2surfResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `np.ndarray` or `Path` | The values on the target. |
| `trgdist` | `np.ndarray` or `Path` or `None` | How far the nearest vertex was, for the target's vertices; with `new=False`. |
| `vtxmap` | `str` or `Path` or `None` | Each target vertex and the source vertex it got its value from, as text; with `new=False`. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_surf2surf [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_surf2surf` | Python | Meaning |
|---|---|---|
| `--srcsubject` | `srcsubject` | The subject the values are of, or `ico` for an icosahedron. |
| `--trgsubject` | `trgsubject` | The subject whose vertices get them, or `ico`. |
| `--hemi` | `hemisphere` | The hemisphere. |
| `--tval`, `--trgsurfval`, `--trgval`, `--o` | `output` | The values on the target. Without a name it comes back in memory. |
| `--sval`, `--srcsurfval` | `sval` | The values: a volume with a voxel a vertex, a file of one value a vertex with `sfmt`, or an array. |
| `--sfmt`, `--srcfmt`, `--src_type` | `sfmt` | That file's format, when its name does not say it: `curv` for `lh.thickness` and its like, which is then looked for in the subject's folder too. |
| `--sval-xyz` | `sval_xyz` | Takes the positions of this surface of the source subject (`white`). |
| `--sval-tal-xyz` | `sval_tal_xyz` | The same in Talairach space. |
| `--sval-nxyz` | `sval_nxyz` | Takes that surface's normals. |
| `--sval-area` | `sval_area` | Takes the area at each vertex. |
| `--sval-rip` | `sval_rip` | Takes the marks of vertices that are cut away. |
| `--sval-annot` | `sval_annot` | Takes an annotation, by its name in the subject's folder (`aparc.annot`) or as a file: the nearest vertex's region. |
| `--tval-xyz` | `tval_xyz` | Writes the positions as a surface, with this volume's geometry. |
| `--s` | `subject` | One subject for both. |
| `--srchemi` | `srchemi` | The source's hemisphere, when it is another. |
| `--trghemi` | `trghemi` | The target's. |
| `--srcicoorder` | `srcicoorder` | The order of the source's icosahedron. |
| `--trgicoorder` | `trgicoorder` | The order of the target's. |
| `--surfreg` | `surfreg` | The registered spheres' name (`sphere.reg`). |
| `--srcsurfreg` | `srcsurfreg` | The source's, when it is another. |
| `--trgsurfreg` | `trgsurfreg` | The target's. |
| `--dual-hemi` | `dual_hemi=True` | The source's sphere is the one registered across the hemispheres (`lh.rh.sphere.reg`). |
| `--projfrac` | `projfrac` | Moves the positions along the normals by a part of the thickness: its name, and the part. |
| `--projabs` | `projabs` | Moves them by a distance: a name that is not read, and mm. |
| `--reg` | `reg` | A registration that the positions are taken through, and the volume it is of where the file does not name it. |
| `--reg-inv` | `reg_inv` | The same, the other way round. |
| `--reg-inv-lrrev` | `reg_inv_lrrev` | The same with left and right exchanged. |
| `--mul` | `mul` | Every value times this number. |
| `--div` | `div` | Every value divided by it. |
| `--synth` | `synth=True` | Noise instead of the values. |
| `--seed` | `seed` | The seed of that noise. |
| `--ones` | `ones=True` | 1 instead of every value. |
| `--norm-var` | `norm_var=True` | Divides the noise by its standard deviation after the smoothing. |
| `--fwhm-src` | `fwhm_src` | Smooths on the source's surface, by so many mm. |
| `--fwhm`, `--fwhm-trg` | `fwhm` | Smooths on the target's surface, by so many mm. |
| `--nsmooth-in` | `nsmooth_in` | Smooths on the source's surface by averaging neighbours so many times. |
| `--nsmooth-out`, `--nsmooth` | `nsmooth_out` | The same on the target's. |
| `--label-src` | `label_src` | Only the vertices of this label of the source count. |
| `--label-trg` | `label_trg` | 0 outside this label of the target. |
| `--label-invert` | `label_invert=True` | The vertices outside those labels instead. |
| `--cortex`; `--no-cortex` | `cortex=True`; `False` | The labels of the cortex, for both. |
| `--prune`; `--no-prune` | `prune=True`; `False` | Leaves vertices that are 0 in the source out of the smoothing. |
| `--prune_thr` | `prune_thr` | What counts as 0 for that. |
| `--mapmethod` | `mapmethod` | Whether every vertex of the source counts (`nnfr`, it does) or each target takes its nearest alone (`nnf`). |
| `--jac` | `jac=True` | Shares each value over the vertices it goes to, so that the sum stays (for areas and volumes). |
| `--hash`, `--usehash`; `--nohash` | `hash=True`; `False` | Finds the nearest vertices with a table (it does). |
| `--new`; `--old` | `new=True`; `False` | The newer program for the mapping (it is). |
| `--srchits` | `srchits` | How many target vertices each source vertex gave its value to, as a paint file; with `new=False`. |
| `--srcdist` | `srcdist` | How far the nearest vertex was, for the source's vertices, as a paint file; with `new=False`. |
| `--trghits` | `trghits` | How many source vertices each target vertex got a value from, as a paint file; with `new=False`. |
| `--trgdist` | `trgdist` | How far the nearest vertex was, for the target's vertices; with `new=False`. `True`: in memory. |
| `--vtxmap` | `vtxmap` | Each target vertex and the source vertex it got its value from, as text; with `new=False`. `True`: in memory. |
| `--tfmt`, `--trgfmt`, `--trg_type` | `tfmt` | The output's format, when its name does not say it (`curv`: one value a vertex, into the subject's folder). |
| `--frame` | `frame` | One frame of the values alone. |
| `--reshape`; `--noreshape` | `reshape=True`; `False` | Gives the output several columns and slices, for formats that hold no long rows. |
| `--reshape-factor` | `reshape_factor` | About so many slices (6). |
| `--reshape3d` | `reshape3d=True` | The shape 42 x 47 x 83, for the 163842 vertices of `fsaverage`. |
| `--split` | `split=True` | Each frame into a file of its own (`<output>0000.<ending>` and on), and no `output`. |
| `--no-rev-face-order` | `no_rev_face_order=True` | Does not turn the triangles when positions go through a transform that exchanges left and right. |
| `--sd` | `subjects_dir` | |
| `--h` | `hemisphere` | |
| `--dontusehash` | `hash=False` | |
| `--conv` | | Another way to smooth, by the program that nothing calls: use the command line. |
| `--rms`, `--rms-mask`, `--reg-diff` | | Measure how far a registration moves a surface, another use of the program: `bbregister` has the number, the command line the rest. |
| `--patch` | | A patch cut out of a surface, another use of the program: use the command line. |
| `--proj-norm`, `--proj-surf` | | Programs of their own: use the command line. |
| `--srcdump`, `--trgdump`, `--cavtx` | | Text for the program's authors. |
| `--usediff`, `--nousediff` | | Read, and without an effect. |
| `--help`, `--version` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_surf2surf`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-986**: removing a surface's ripped vertices from its lists (MRISremoveRipped: MRISreadPatch, mris_flatten, the label rips of mri_surf2surf and others) never updates the neighbour lists of the vertices that are kept: they keep the ripped vertices, and their distances, among their neighbours.
- **FS-1006**: reading a patch from a GIFTI file name (MRISreadPatch, MRISreadPatchNoRemove: mris_convert, mri_surf2surf, mris_curvature and other programs given a patch) reads the file as a new surface that it never returns: the program's surface is left whole (not a patch) and the read reports success; a GIFTI file that cannot be read crashes the program.
- **FS-2023**: FreeSurfer's scripts (bbregister, mri_nu_correct.mni, vertexvol, pctsurfcon, seg2cc and others) and mri_vol2vol, mri_surf2surf and mri_label2label end at once where FREESURFER_HOME is not set (mri_vol2vol and mri_label2vol also without SUBJECTS_DIR), or the folder holds no sources.csh, although most calls read nothing there; larmorx asks for a folder only where it reads one of its files by default, without a notice (reproduce: FreeSurfer's messages and status 1).
- **FS-1911**: mri_surf2surf --reg with an LTA that cannot be read: FreeSurfer stops reading its options there and goes on without the registration; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's way on.
- **FS-1912**: mri_surf2surf --sval with a volume that cannot be read: FreeSurfer crashes before its own message; larmorx ends with that message by default, noted; reproduce: the crash's status, 139.
- **FS-1913**: mri_surf2surf --srchemi without --trghemi: FreeSurfer crashes; larmorx says that the target's hemisphere is missing by default, noted; reproduce: the crash's status, 139.
- **FS-1915**: mri_surf2surf --proj-surf without the output's name: FreeSurfer crashes when it writes the surface; larmorx says that the option needs 4 arguments by default, noted; reproduce: the crash's status, 139.
- **FS-1916**: mri_surf2surf with a source .w file that cannot be read: FreeSurfer goes on with zeros; larmorx ends with an error by default (rule B), noted; reproduce: the zeros.
- **FS-1917**: mri_surf2surf: an output (a .w or curvature file, a surface, an annotation, a patch, the RMS) that cannot be written: FreeSurfer ends with status 0, or crashes (the RMS); larmorx ends with an error by default, noted; reproduce: FreeSurfer's status.
- **FS-1918**: mri_surf2surf with the source subject ico and no order given: without a values file FreeSurfer crashes, and with an empty or cut .w file it reads outside its table; larmorx ends with an error by default, noted; reproduce: the crash's status for the first, for an empty file the memory filled with 0, for a cut one an error.
- **FS-1919**: mri_surf2surf --rms-mask with a mask without vertices: FreeSurfer writes a value that is not a number; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's value.
- **FS-1920**: mri_surf2surf with a label that names vertices the surface does not have, or --frame with a frame the values do not have: FreeSurfer says so and goes on without the mask, or writes other values; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's result.
- **FS-1921**: mri_surf2surf --prune with smoothing of the output on another surface: FreeSurfer prunes the output's mask with the source's values (another surface's vertices), or does not smooth when the counts differ; larmorx takes the output's values by default (rule A), noted; reproduce: FreeSurfer's result.
- **FS-1922**: mri_surf2surf --prune_thr: FreeSurfer prints the threshold and prunes the values of 0 only; larmorx uses it by default (rule A), noted; reproduce: the values of 0.
- **FS-1923**: mri_surf2surf --conv with a number of averages instead of a width: FreeSurfer's Gaussian has no width and its values are not numbers; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's values.
- **FS-1924**: mri_surf2surf --rms without a registration of a surface's positions and without --tval: FreeSurfer computes no RMS and ends with a message about a file type; larmorx says what is missing by default, noted; reproduce: FreeSurfer's messages.
- **FS-2366**: mri_surf2surf --sval-tal-xyz with --reg, --reg-inv or --reg-inv-lrrev: the registration given is not used, the Talairach transform is applied twice; corrected: the registration after the Talairach transform.
- **FS-2367**: mri_surf2surf with a file <values>.dat beside the values that is no header of their selective average (a registration, for example): FreeSurfer ends with an error about the number of frames, or crashes with a .w or curvature file; larmorx leaves that file alone by default, noted; reproduce: FreeSurfer's end.
- **FS-2368**: mri_surf2surf --cavtx: with a vertex the surface does not have FreeSurfer prints memory (larmorx ends with an error in both modes), and with a registration surface that cannot be read it crashes before its message; larmorx ends with that message by default, noted; reproduce: the crash's status, 139.
- **FS-2369**: mri_surf2surf --frame below 0 with a .w or curvature file as output: FreeSurfer writes memory that lies before its values; larmorx ends with an error in both modes, noted.
- **FS-2370**: mri_surf2surf leaves out files that were asked for, without a word: every report of the mapping (--srchits, --srcdist, --trghits, --trgdist, --vtxmap) with --new, and --vtxmap with --jac; corrected: written.
- **FS-2371**: mri_surf2surf --patch with another choice of values (--sval-xyz, --sval-area, --projabs, ...): FreeSurfer takes them of the registration surface that the patch cuts, whatever surface was named, and may write them as a patch; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's output.
- **FS-2372**: mri_surf2surf --jac with --trgdist: FreeSurfer writes the sum of a target vertex' distances to the source vertices it was mapped with, not their mean as without --jac; corrected: the mean.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
