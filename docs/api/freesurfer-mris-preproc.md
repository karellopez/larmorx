<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_preproc.toml: edit that. -->
# mris_preproc (a group's maps on one surface, for its statistics)

`lx.freesurfer.mris_preproc` (command line `larmorx freesurfer mris_preproc`) is FreeSurfer 8.2.0's `mris_preproc`. Takes a map of each subject of a group, such as the thickness of the cortex, to a common surface and puts them together in one file, a frame a subject.

Each subject's values are taken to the common subject's vertices by the registered spheres (`mri_surf2surf`), a volume's after it was read at
the subject's own surface (`mri_vol2surf`); the maps are put one behind the other, or their mean, their spread or the differences of pairs is
taken (`mri_concat`), and the result is smoothed on the common surface. Vertices outside the cortex are 0 and stay out of the smoothing.

It prepares a group for `mri_glmfit`. `recon-all -qcache` runs it once for each hemisphere and measure.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-cortex`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_preproc.md`](../../specs/mris_preproc.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-cortex/PROVENANCE.md); [the record](../validation/freesurfer-preproc.md)).
A replica, FreeSurfer's program translated to Rust, is to be written for the package `larmorx-freesurfer`.

The script's steps are functions here: no shell, no other program is started. The common subject's sphere, its search structure and its labels are read once,
and the subjects are taken on as many threads as there are; their lines come in their order. The files, the log and every line are FreeSurfer's, also on real
heads; by default it differs only where a defect of the script is corrected: `area` and `tal_xyz` work alone, `projfrac_avg` and `projfrac_max` do what they say,
a folder given as `tmpdir` keeps what was in it, `cache_out_update` finds the maps that are there, a list of subjects may be a Windows text file.

**Speed.** A first estimate on a busy machine, both programs on 1, 4 and 8 threads (FreeSurfer's work on one): the thickness of 24 heads on `fsaverage` 2.6, 0.8 and 0.5 s
(FreeSurfer: 107, 92 and 76 s), of one head 0.14 s (3 s), three functional images by their registrations 0.5, 0.2 and 0.2 s (14, 12 and 12 s). It holds 60 to 220 MiB, more with
more subjects at once (FreeSurfer: 390).

It does not write a result as `.gii` yet (`mri_concat`'s writer).

## Python

`lx.freesurfer.mris_preproc(subjects=(), output=None, *, hemisphere=None, meas=None, target=None, subjects_file=None, fsgd=None, qdec=None, qdec_long=None, measdir=None, surfdir=None, label=None, area=None, tal_xyz=None, surface_values=(), srcfmt=None, volumes=(), projfrac=None, projfrac_max=None, projfrac_avg=None, no_mask_non_cortex=False, session_file=None, session_folders=None, analysis=None, contrast=None, map=None, cvar=False, offset=False, cache_in=None, cache_out=None, cache_out_only=None, cache_out_update=None, srchemi=None, trghemi=None, dual_hemi=False, xhemi=False, xhemi_only=False, surfreg=None, srcsurfreg=None, trgsurfreg=None, jac=None, etiv=False, fwhm=None, smoothing_steps=None, fwhm_src=None, source_smoothing_steps=None, cortex_only=None, mean=False, std=False, paired_diff=False, paired_diff_norm=False, paired_diff_norm1=False, paired_diff_norm2=False, no_prune=False, mgz=False, reshape=False, synth=False, no_hash=False, tmpdir=None, keep_temporary=False, log_file=None, nolog=False, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_preproc(["sub-01", "sub-02", "sub-03"], hemisphere="lh", meas="thickness", fwhm=10,
                               subjects_dir="derivatives/freesurfer")
r.output.shape                                                         # (163842, 3): fsaverage's vertices, the subjects
lx.freesurfer.mris_preproc(["sub-01", "sub-02"], hemisphere="rh", meas="area", target="fsaverage5", mean=True,
                           output="rh.area.mean.mgh", subjects_dir="derivatives/freesurfer")
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisPreprocResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `np.ndarray` or `Path` | The group's map. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_preproc [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_preproc` | Python | Meaning |
|---|---|---|
| `--s`, `--subject` | `subjects` | The subjects, by the names of their folders, in the order of the frames. As many as wanted. |
| `--hemi` | `hemisphere` | The hemisphere. |
| `--meas` | `meas` | The measure: a file of the subject's `surf` folder without the hemisphere (`thickness`, `area`, `volume`, `sulc`). |
| `--out`, `--o` | `output` | The group's map. Without a name it comes back in memory. |
| `--target` | `target` | The common subject (`fsaverage`). For one whose name does not begin so, the subjects' spheres are those registered to it (`<target>.sphere.reg`). |
| `--f` | `subjects_file` | A file that names the subjects, as many as it has words. |
| `--fsgd` | `fsgd` | A group's descriptor file: the subjects of its lines `Input`. |
| `--qdec` | `qdec` | A table with the subjects in its first column. |
| `--qdec-long` | `qdec_long` | The same with a time point and its base in the first two columns: `<time point>.long.<base>`. |
| `--measdir` | `measdir` | The folder of the measure in the subject's, when it is not `surf`. |
| `--surfdir` | `surfdir` | The folder of the measure and of the maps kept (`surf`). |
| `--label` | `label` | Takes a file of the subject's `label` folder, an annotation or a volume of codes: each vertex gets the nearest vertex's. |
| `--area` | `area` | Takes the area at each vertex of this surface (`white`); the total area stays the same. |
| `--tal-xyz` | `tal_xyz` | Takes the vertices' positions on this surface in MNI305 space, three frames a subject. |
| `--is`, `--isp` | `surface_values` | A file of values for each subject, in the subjects' order. As many as wanted. |
| `--srcfmt` | `srcfmt` | The format of those files, when their names do not say it (`curv`, `w`). |
| `--iv`, `--ivp` | `volumes` | A volume for each subject, and the registration that names the subject. As many as wanted. |
| `--projfrac` | `projfrac` | Reads the volumes at this part of the thickness (0, the white surface). |
| `--projfrac-max` | `projfrac_max` | Takes the largest value along the thickness: from, to, step. |
| `--projfrac-avg` | `projfrac_avg` | Takes the mean along the thickness: from, to, step. |
| `--no-mask-non-cortex` | `no_mask_non_cortex=True` | Reads the volumes outside the cortex too. |
| `--sf` | `session_file` | FS-FAST's sessions: a file with their names. |
| `--df`, `--sd` | `session_folders` | The folders the sessions are in. |
| `--analysis`, `--a` | `analysis` | FS-FAST's analysis. |
| `--contrast`, `--c` | `contrast` | The contrast of that analysis. |
| `--map` | `map` | The map of that contrast (`ces`). |
| `--cvar` | `cvar=True` | Takes the contrast's variance (`cesvar`). |
| `--offset` | `offset=True` | Takes the analysis' mean offset (`h-offset`). |
| `--cache-in` | `cache_in` | Takes maps that an earlier run kept on the common surface, by the name it gave them. |
| `--cache-out` | `cache_out` | Keeps each subject's map in its `surf` folder under this name, smoothed. |
| `--cache-out-only` | `cache_out_only` | Only that; this folder holds the files on the way. |
| `--cache-out-update` | `cache_out_update` | Only the maps that are missing. |
| `--srchemi` | `srchemi` | The subjects' hemisphere, when it is another. |
| `--trghemi` | `trghemi` | The common subject's hemisphere. |
| `--dual-hemi` | `dual_hemi=True` | The subjects' spheres are those registered across the hemispheres (`lh.rh.sphere.reg`). |
| `--xhemi` | `xhemi=True` | Each subject and its mirrored self (`<subject>/xhemi`), one after the other. |
| `--xhemi-only` | `xhemi_only=True` | The mirrored ones alone. |
| `--surfreg` | `surfreg` | The registered spheres' name (`sphere.reg`). |
| `--srcsurfreg` | `srcsurfreg` | The subjects', when it is another. |
| `--trgsurfreg` | `trgsurfreg` | The common subject's. |
| `--jac`; `--no-jac` | `jac=True`; `False` | Keeps the total of the values, not their mean (it does for `area`, `area.mid`, `area.pial` and `volume`). |
| `--etiv` | `etiv=True` | Divides each subject's values by its intracranial volume. |
| `--fwhm`, `--fwhm-targ` | `fwhm` | Smooths the result on the common surface, by so many mm. |
| `--niters`, `--niters-targ` | `smoothing_steps` | Smooths it by so many averages with the neighbours instead. |
| `--fwhm-src` | `fwhm_src` | Smooths each subject's values on its own surface first, by so many mm. |
| `--niters-src` | `source_smoothing_steps` | The same by so many averages. |
| `--cortex-only`, `--smooth-cortex-only`; `--no-cortex-only` | `cortex_only=True`; `False` | Only the cortex counts (it does). |
| `--mean` | `mean=True` | The mean of the subjects. |
| `--std` | `std=True` | Their standard deviation. |
| `--paired-diff` | `paired_diff=True` | The first subject less the second, the third less the fourth, and so on. |
| `--paired-diff-norm` | `paired_diff_norm=True` | Those differences over the pair's mean. |
| `--paired-diff-norm1` | `paired_diff_norm1=True` | Over the pair's first. |
| `--paired-diff-norm2` | `paired_diff_norm2=True` | Over its second. |
| `--no-prune` | `no_prune=True` | A vertex that is 0 in one subject keeps the others' values. |
| `--mgz` | `mgz=True` | The files between, and the maps kept, are compressed. |
| `--reshape` | `reshape=True` | The result's vertices are spread over three dimensions. |
| `--synth` | `synth=True` | Noise instead of the values. |
| `--no-hash` | `no_hash=True` | Every vertex compared with every other: slow, the same. |
| `--tmpdir` | `tmpdir` | The folder for the files on the way. |
| `--nocleanup` | `keep_temporary=True` | Keeps that folder. |
| `--log` | `log_file` | The log's name. |
| `--nolog` | `nolog=True` | No log beside the result. |
| `--SUBJECTS_DIR` | `subjects_dir` | |
| `--no-smooth-cortex-only` | `cortex_only=False` | |
| `--mgh` | | What it does without a word. |
| `--cleanup` | | What it does without a word. |
| `--dontrun` | | Prints the calls it would make. |
| `--debug` | | The shell's trace. |
| `--help`, `--version` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_preproc`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-2373**: mris_preproc --f and --fsgd with a file whose lines end in carriage returns (a file written on Windows): the names keep them and no subject is found; larmorx lets a carriage return end a line by default, as FreeSurfer does for --qdec's tables, noted.
- **FS-2374**: mris_preproc with a registration .lta whose first line names the subject: FreeSurfer's reader crashes, and the words of that line are taken for subjects; larmorx takes the subject named by default, noted.
- **FS-2375**: mris_preproc --xhemi with volumes (--iv, --sf) or files (--is): the mirrored subjects are counted, but nothing is asked for them, so files are taken for the wrong ones until the shell ends with 'Subscript out of range.', after the first subjects' work; larmorx ends with an error before it by default (rule B), noted.
- **FS-2394**: mris_preproc --area and --tal-xyz alone always end with an error: a measure without a name is looked for; larmorx measures the surface by default, as the usage says, noted.
- **FS-2395**: mris_preproc --projfrac-avg has no effect (the volume is read on the white surface), and --projfrac-max always ends with an error of the program that reads the volume: an option too much is passed on; larmorx passes both on as they are asked for by default, noted.
- **FS-2396**: mris_preproc removes the folder of --tmpdir and of --cache-out-only at its end with everything it held before, although the usage says that --tmpdir implies --nocleanup; larmorx removes the run's own files by default and keeps a folder that was there, noted.
- **FS-2397**: mris_preproc --cache-out-update looks for a subject's kept map without its ending: every map is made again, or none where a file of that bare name is there; larmorx looks for the map itself by default, noted.
- **FS-2398**: mris_preproc --label with a name whose file ends in .annot or .mgz: not found, although the usage promises both; larmorx finds it by default, noted.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
