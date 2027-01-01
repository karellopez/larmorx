# Changelog

The changes of each release of larmorx, larmorx-nc, larmorx-gpl and, from the next release,
larmorx-nc-tkregister2 (one version for all the packages). Versions are written as PyPI writes them ([PEP 440](https://peps.python.org/pep-0440/):
`0.1.0rc1`, `0.1.0`); each release's tag adds a `v` (`v0.1.0rc1`). The form follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). How a release is made:
[RELEASING.md](RELEASING.md).

## [Unreleased]

The changes on `main` since 0.1.0rc1, for the next release.

### Added

- **`larmorprepx` runs the anatomy and the functional images** (a preview: `larmorprepx BIDS_DIR OUTPUT_DIR participant`; it writes no report yet):
  fMRIPrep's words where the meaning is the same, a run started again goes on from its results, and one participant that fails does not stop the others. One T1w reference, the brain,
  its tissues and the registration to the output spaces; for every functional run its reference, head motion, slice timing, field map, registration to the T1w, several echoes combined, each volume interpolated
  once into every output space, and the confounds; the derivatives with fMRIPrep's names. It reconstructs the cortex as fMRIPrep does, by default: larmorx's own `recon-all` (FreeSurfer 8.2.0's classic stream, its clean room: two to three minutes a head on 3 threads, no FreeSurfer and no other package needed, its atlases fetched once)
  with larmorprepx's brain mask, a T2w or FLAIR image for the outer surface, kept in the output's `sourcedata/freesurfer`; a run that is stopped goes on where it was, finished reconstructions are used (`--fs-subjects-dir`), and `--fs-no-reconall` leaves them out. `--derivatives NAME=FOLDER` takes the anatomy of an earlier run, fMRIPrep's too, or a brain mask drawn by hand; `--config-file fmriprep.toml` the choices of a run of fMRIPrep's. With the surfaces also the registration on the
  cortex' boundary and CIFTI files on fsLR (`--cifti-output`), where the way to fsLR is refined by the folds with larmorx's own registration in the place of fMRIPrep's MSM (`--no-msm`: without it), and the functional images on
  FreeSurfer's surfaces and other templates' as GIFTI files (`--output-spaces fsnative fsaverage5 onavg:den-10k`, `--medial-surface-nan`). Participants and runs go side by side within `--n-threads` and `--mem`. `--releases fmriprep-25.2.6` follows the releases inside that fMRIPrep where the steps changed since
  ([docs/larmorprepx/design.md](docs/larmorprepx/design.md)), compared with recorded fMRIPrep runs step by step
  ([docs/larmorprepx/comparison.md](docs/larmorprepx/comparison.md)).

- **The files from outside, by one service** (`larmorx fetch`, `lx.fetch`, `lx.assets`; [docs/api/fetch.md](docs/api/fetch.md)): the atlases and
  standard images that programs need are fetched by each program at its first use, or all at once by `larmorx fetch all`; `larmorx
  fetch` lists them with their sizes, owners and licences, `--check` computes every checksum again. A stopped download goes on
  where it ended, several programs may ask at once, `LARMORX_OFFLINE=1` forbids downloads. The standalone program fetches too
  (until now the Python package alone did). FreeSurfer's 114 files of recon-all's classic stream are in it, and larmorprepx's 50
  template files, each in one version of TemplateFlow's for good (TemplateFlow changes files under the same names; `--templates` takes
  another folder's as they are). Where a server wants to be asked slowly, the first line says how long it takes.

- **The replica of `recon-all` on Windows and in less memory** (`larmorx-freesurfer`): a name as Windows writes it (`C:\folder\t1.mgz`,
  `\\server\share\t1.mgz`) is a whole one for every option and script; a whole head in one process reaches 1.9 GiB (6.7 before), less than FreeSurfer's
  largest single program; `-sbatch` hands the queue larmorx's own program.

- **The scripts that `recon-all` starts, each one program** (`larmorx freesurfer rca-surfreg`, `label-cortex`, `mri_mergelabels`, `pctsurfcon`,
  `vertexvol`, `seg2cc`, `mergeseg`, `fscalc`, `defect2seg`, `rca-base-init`, `rca-long-tp-init`, `longmc`, `make_upright`, `fslregister`, `mni152reg` and
  the small ones beside them; [docs/api/freesurfer-scripts.md](docs/api/freesurfer-scripts.md)): clean rooms (`crates/larmorx-fs-scripts`), every option,
  message and failure of FreeSurfer's scripts, no shell and no other program started. recon-all's calls on the recorded heads give FreeSurfer's files; by
  default the registration to the folding atlas goes a faster way of its own, as near to FreeSurfer's as its own runs lie to each other. The atlases come from
  larmorx's data cache where FreeSurfer is not installed. *Experimental*; on a quiet machine, one and eight threads: `rca-surfreg` 9.0 and 2.2 s (FreeSurfer
  686 and 299 s), `defect2seg` 0.7 and 0.6 s (13 s), `seg2cc` 0.7 and 0.6 s (15 s).

- **FreeSurfer's topology correction** (`larmorx freesurfer mris_fix_topology`, `lx.freesurfer.mris_fix_topology`
  ([docs/api/freesurfer-mris-fix-topology.md](docs/api/freesurfer-mris-fix-topology.md))): the holes and handles of the cortex's first
  surface found, cut out and closed. A clean room (`crates/larmorx-fs-topology`), every search and option of FreeSurfer's program.
  With `--upstream-defects reproduce` FreeSurfer's file bit for bit and every line of its log on the twelve recorded hemispheres; by
  default patches as fit as FreeSurfer's (an obtuse corner weighed by its own angle, FS-2207) and no faces that cross, on any number of
  threads. *Experimental*; first times: 4 to 25 s a hemisphere on four threads where FreeSurfer takes 96 to 1,925 s on one.

- **The small programs around the cortex's first surface** (`larmorx freesurfer mri_tessellate`, `mris_extract_main_component`,
  `mris_euler_number`, `mris_defects_pointset`; the same names in `lx.freesurfer`): the surface cut out of a volume, its largest part
  kept, its holes counted, its defects as points. Clean rooms (`crates/larmorx-fs-topology`), every option and format of FreeSurfer's
  programs. *Experimental*; first times: 0.02 to 0.08 s each where FreeSurfer takes 0.7 to 1.6 s.

- **Crossing faces drawn apart, and another way to close holes** (`larmorx freesurfer mris_remove_intersection`, `mris_topo_fixer`; the
  same names in `lx.freesurfer`): the faces of a surface that cut each other found and moved apart, a map of them, the notches and the
  sharp folds; and the handles of a cortex's first surface cut open along loops of its own faces (recon-all's `-use-new-fixer`). Clean
  rooms (`crates/larmorx-fs-topology`), every option of FreeSurfer's programs. With `--upstream-defects reproduce` recon-all's calls of
  the first give FreeSurfer's file; the second finds FreeSurfer's loops: on small surfaces and on eleven whole hemispheres of seven people every
  file and every line the same. *Experimental*; the first takes 0.1 to 2 s where FreeSurfer takes 2 to 57 (a busy machine), the second
  14.5, 6.9 and 5.5 s for a hemisphere on one, four and eight threads where it takes 90 (a quiet one).

- **A surface registration of LARMORX's own**, in MSM's place: `larmorx surface register`,
  `lx.surface.register` ([docs/api/surface-register.md](docs/api/surface-register.md)). It lays a person's
  cortex, drawn on a sphere, over a standard one (fsLR) until the folds agree, in seconds, and leaves no
  triangle turned over where the surface is a sphere. The sphere may arrive in any position; FreeSurfer's own
  files are read as they are; `--reference fsLR` fetches the standard once; a map or a half of the brain that
  does not fit is said (`--strict`: refused). A lesion's mask on the person's image takes the cortex it touches out of the fit
  (`lx.surface.lesion_weight`, `--lesion`). A surface that is no sphere, a map that says nothing and other wrong input are refused
  in words. *Experimental*; what was measured beside FreeSurfer's
  registration and MSM: [docs/validation/surface-register.md](docs/validation/surface-register.md).

- **DICOM to NIfTI: `larmorx dcm2niix`**, a port of the whole program dcm2niix (v1.0.20241211), every option, message and sidecar key, and
  `lx.dicom.dcm2niix` ([docs/api/dcm2niix.md](docs/api/dcm2niix.md)): DICOM of every maker it knows, compressed as JPEG, JPEG-LS and JPEG 2000 too, Philips
  PAR/REC and ECAT 7 files, also those larger than 2 GiB; NIfTI, NRRD, MGH and JNIfTI out. FreeSurfer's programs read DICOM through it, as FreeSurfer does.
- **`--personal-details remove`**: what a DICOM file says of its person, its study and the place stays out of the files' names, sidecars, headers and
  messages of `dcm2niix`, the ANTs programs and FreeSurfer's exact replicas, by one list for all. `keep`, as in the originals, is the default. It is no full
  anonymisation: a face stays in the image.

- **ANTs' programs on ITK's image formats**: every program reads and writes MetaImage, NRRD, HDF5, MINC, MGH, VTK, GIPL, MRC,
  Stimulate, TIFF, LSM, PNG, JPEG, BMP, BioRad and JPEG 2000 files as ANTs does, beside NIfTI, reads and writes DICOM (a slice or a volume as a
  secondary capture, for a DICOM viewer), and reads GE Signa and Bruker files ([docs/api/ants-image-formats.md](docs/api/ants-image-formats.md)). TIFF, JPEG and DICOM
  files are read in the forms ANTs reads: tiles, planes and fax codes, colours of any sampling, JPEG-LS and JPEG 2000. What a DICOM file says of a person goes
  into the headers of the files made of it, as with ANTs; `larmorx --personal-details remove ants ...` leaves it out.
- **ImageMath is complete**: every operation of ANTs 2.6.5's program, in every dimension: labels grown by fast marching, edges, diffusion,
  vectors and displacement fields, diffusion tensors, metrics between two images, tables, blobs and landmarks
  ([docs/api/ants-image-math.md](docs/api/ants-image-math.md)).

- **`larmorx-nc-tkregister2`, a fourth package**: FreeSurfer 8.2.0's `tkregister2_cmdl` ported exactly, one program
  under the FreeSurfer/CorTechs Software License Agreement (non-commercial internal research and education by
  not-for-profit entities only), apart from every other package because of that licence; `larmorx[all]`, the
  standalone archives and the `-all` container image include it.
- **FreeSurfer's exact replicas from `larmorx` and Python**: `larmorx freesurfer <program>` runs the program of the package
  `larmorx-freesurfer` (not released yet: built from `crates-freesurfer/`) where it is found, `recon-all` included, with
  larmorx's own options (`--rounding` too), and `lx.freesurfer`'s functions run it with `implementation="replica"`, or by
  default where it is found. The functions of its programs are written from one description a program, with their
  types, docstrings, results and pages: forty-nine so far, `recon_all` and nearly every program it runs, `bbregister`, `mri_segreg`,
  `mri_vol2vol`, `mri_vol2surf`, `mri_surf2surf`, `mri_robust_register`, `mri_robust_template`, `mris_expand`, `mri_fwhm` and others
  (each with its page in `docs/api/`). Surfaces, labels, annotations, values of vertices and tables of
  statistics are Python objects (`lx.freesurfer.Surface`, `Label`, `Annotation`, `read_surface`, `read_label`, ...); surfaces are read from GIFTI too. No FreeSurfer
  needs to be installed for a call that reads none of its files (FS-2023).
- **`lx.load` and `lx.save` read and write FreeSurfer's volumes**, `.mgz` and `.mgh` ([docs/api/io.md](docs/api/io.md)).
- **Connectome Workbench's `wb_command`** (2.2.1; `larmorx workbench wb_command`, `lx.workbench`), a
  replica in `larmorx-gpl`: its command line, messages, GIFTI files and volumes, and the thirteen
  commands fMRIPrep has interfaces for, byte for byte: `-create-signed-distance-volume`, `-metric-dilate`,
  `-metric-fill-holes`, `-metric-mask`, `-metric-remove-islands`, `-metric-resample`,
  `-surface-affine-regression`, `-surface-apply-affine`, `-surface-apply-warpfield`,
  `-surface-modify-sphere`, `-surface-resample`, `-surface-sphere-project-unproject` and
  `-volume-to-surface-mapping`
  ([docs/api/workbench.md](docs/api/workbench.md)).
- **larmorx's own command-line options**, between `larmorx` (or `lx`) and the family, so that
  they never clash with the original programs' options:
  `larmorx [--n-threads N] [--implementation auto|replica|clean-room] [--upstream-defects fix|reproduce] <family> <tool> ...`
  (`--opt value` or `--opt=value`). Each has the name and the values of the Python argument
  (`n_threads`, `implementation`, `upstream_defects`) and replaces an environment variable
  (`OMP_NUM_THREADS`, for ANTs' tools `ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS` and `NSLOTS`;
  `LARMORX_IMPLEMENTATION`; `LARMORX_UPSTREAM_DEFECTS`), which keeps working: an option given
  wins over its variable, with the same results. `--n-threads 0`, the command line's default, is
  every logical CPU. A tool whose original has its own thread option (tedana's
  `t2smap --n-threads`, sdcflows' `--nprocs` and `--omp-nthreads`, FSL's `topup --nthr`) uses it
  when it is given, else `--n-threads`. A wrong or missing value, or an option given twice, is a
  usage error (exit status 2); `larmorx --help` lists the options.
- **The companion programs** `larmorx-nc` and `larmorx-gpl` take the same options before the
  family: `--n-threads`, `--upstream-defects`, and `--implementation replica` (their one
  implementation; `auto`, `clean-room` and `original` are refused with exit status 2).
- **The tools' messages while they run**, in the console script pip installs (`larmorx`, `lx`) as
  in the standalone program: until now they appeared when the tool ended, so a long
  `antsRegistration -v` looked frozen.
- **First steps** in the README: where pip puts the commands (`<venv>/bin`, `<venv>\Scripts`,
  the `sysconfig` line, `python -m larmorx`), the three options with the variables they replace,
  an example from start to end for Linux and macOS and one for Windows PowerShell, and what the
  `upstream defect ... corrected` notices mean.
- **tedana's `t2smap` in the main package** (`pip install larmorx` alone): a clean-room original
  (`crates/larmorx-tedana`, Apache-2.0, written from `specs/t2smap.md`, tedana's documentation and runs
  of tedana's program, never its source) with every option, message, exit status and failure case of
  tedana 26.0.3's `t2smap`, its corrections each with `--upstream-defects reproduce`; it runs with
  `implementation="clean-room"` (`--implementation clean-room`) and by default when `larmorx-gpl` is not
  installed. Its T2* and S0 fits keep within `specs/t2smap.md` §17.3's thresholds of tedana's (and, by
  default, of the replica's); on fMRIPrep's curve-fit calls it is 10 to 15 times tedana's speed at one
  thread and 19 to 30 times at eight, with a quarter of its memory, the same bytes at every thread count.
  Without its own `--n-threads` it takes the run's thread count, as the replica does.
- **topup's settings without FSL:** `larmorx fsl topup --config=b02b0` (and `b02b0_1`, `b02b0_2`,
  `b02b0_4`, `b02b0_7T`, `test_acqp`) finds the main package's own settings, written from
  `specs/topup.md`, when neither an FSL installation nor `larmorx-nc` has the file (an FSL installation's
  file of that name still comes first); `lx.sdcflows.topup_config_file` then gives the name, which topup
  finds, where it raised `FileNotFoundError`.
- **`t2smap` reads ANALYZE 7.5 and MGH/MGZ images** as tedana does through nibabel, in both
  implementations (`larmorx-gpl` 0.1.0rc1 refused them).
- **fMRIPrep's confound estimation** (`larmorx.pipelines.larmorprepx.confounds.bold_confounds`): a BOLD run's
  confounds as fMRIPrep computes them, its `desc-confounds_timeseries.tsv` and JSON (CompCor, DVARS, framewise
  displacement, the motion parameters and their expansion, the tissue signals, the spike and cosine regressors),
  every step ported exactly from fMRIPrep 25.2.7, nipype 1.12.0 and niworkflows 1.15.4 with numpy's, SciPy's,
  pandas', nitime's and nipy's arithmetic; fMRIPrep 25.2.6's releases on request. Its steps are the library
  `lx.confounds` and the confound steps of `lx.niworkflows`. fMRIPrep's own confounds files of 36 runs are
  reproduced column by column with `upstream_defects="reproduce"`; by default the original programs' defects
  that change a result are corrected and named (PIPE-41 to PIPE-82, PD-01 to PD-03, SCI-41).
- **`larmorx nipype run`** (`lx.nipype.run`): nipype's `nipypecli run` for the 37 interfaces of fMRIPrep's
  confound estimation, without nipype; its two defects corrected (PIPE-81, PIPE-82), `--upstream-defects
  reproduce` giving nipype's command line.
- **numpy's and SciPy's linear algebra in Rust**, bit for bit: OpenBLAS's level 1 to 3 routines on its Haswell
  kernels and LAPACK 3.12.1's and 3.12.0's QR, LQ, bidiagonal, divide-and-conquer SVD and least-squares paths, as
  numpy 2.5.4, 2.3.5 and 2.2.6 and SciPy 1.18.1 and 1.15 run them (`svd`, `pinv`, `lstsq`, SciPy's `gesvd`), and
  SciPy's single-precision FFTs.
- **FreeSurfer's Talairach step** (`larmorx freesurfer talairach_avi`, `lx.freesurfer.talairach_avi`), the first
  program of the new `freesurfer` family: the affine transform from a head to MNI305 space, as recon-all's classic
  stream computes it, without a FreeSurfer installation. A clean room (`crates/larmorx-fs-classic`, Apache-2.0); there
  is no replica, because the 4dfp tools that FreeSurfer's program runs forbid reproducing their source. On six heads its
  transforms are 0.004 to 0.009 mm from FreeSurfer's on average over the brain. It needs 1.0 s of processor time where
  FreeSurfer's program needs 11.7 s. FreeSurfer's atlas (two files of 67 MB) is downloaded once, at the first use, from
  FreeSurfer's public server into larmorx's data cache (`LARMORX_DATA_DIR`), and checked by its SHA-256;
  an installed FreeSurfer's copy is used where `FREESURFER_HOME` is set.
- **FreeSurfer's nonlinear registration to its atlas** (`larmorx freesurfer mri_ca_register`,
  `lx.freesurfer.mri_ca_register`), one of recon-all's slowest steps: the morph from which the subcortical structures
  are labelled. A clean room of the whole program (`crates/larmorx-fs-atlas`, Apache-2.0), built for speed, experimental.
  By default it goes a quick way of its own, 19 s for recon-all's call on eight threads, 24 s on four (a first estimate; FreeSurfer 54 and 64 minutes): on six heads with seven versions of each its morphs lie 0.32 to 0.55 mm from
  FreeSurfer's on average, FreeSurfer's own 0.42 to 0.66 mm from each other when the head's voxels change by one unit. With
  `--upstream-defects reproduce` it makes every number as FreeSurfer makes it, and 40 of 42 whole registrations give FreeSurfer's morph, every node to the last bit
  (`docs/validation/freesurfer-mri-ca-register-clean-room.md`). The same bytes at any thread count. The atlas is FreeSurfer's file,
  which larmorx does not ship; the replica will be in `larmorx-freesurfer`.
  Its other options are there too: recon-all's longitudinal call, which starts from the morph of the subject's template (19 s on four
  threads for one head; FreeSurfer 26 min), atlases of several images, the atlas matched in other ways, the terms recon-all leaves out, and
  the morph written as a volume (`.mgz`, NIfTI), and enlarged ventricles registered first (`-bigventricles`). Every option is there; on
  small heads they give FreeSurfer's files, the morph byte for byte in 120 of 130 calls and to a last digit in all but one of the others; on
  whole heads with `-bigventricles` larmorx's runs lie no further from FreeSurfer's than FreeSurfer's from each other.
- **FreeSurfer's affine registration to its atlas** (`larmorx freesurfer mri_em_register`,
  `lx.freesurfer.mri_em_register`): the transforms recon-all's skull stripping and subcortical steps start from. A clean
  room of the whole program (`crates/larmorx-fs-atlas`, Apache-2.0), experimental, that takes seconds where FreeSurfer's
  takes minutes. Its transforms are FreeSurfer's to the last digit of the file: on six heads with seven versions of each,
  for both of recon-all's calls, and on 46 sets of options (`docs/validation/freesurfer-mri-em-register-clean-room.md`).
  The atlas is FreeSurfer's file, which larmorx does not ship.
- **FreeSurfer's labels of the brain's structures** (`larmorx freesurfer mri_ca_label`, `lx.freesurfer.mri_ca_label`):
  every voxel of a head given its structure, recon-all's subcortical labels. A clean room of the whole program
  (`crates/larmorx-fs-atlas`, Apache-2.0), experimental, that takes seconds where FreeSurfer's takes half an hour. Its
  labels are FreeSurfer's voxel for voxel: on six heads with four versions of each, after every step of the method, and
  with its options on a small atlas (`docs/validation/freesurfer-mri-ca-label-clean-room.md`).
- **FreeSurfer's affine registration to its atlas, every option** (`larmorx freesurfer mri_em_register`): robust, variance and
  ex vivo criteria, several inputs, atlases of T1 and proton density, a T2 mask, the atlas's brightness changed by hand, by
  list or by example, the samples' volumes, the normalised image and the snapshots; 185 command lines give FreeSurfer's
  transform, log, output and files byte for byte. `mri_ca_label` gains the images of how likely its labels are, white matter
  from another segmentation, atlases of T1 and proton density, the ventricles' rules and the look for dysplasias.
- **More of FreeSurfer's `mri_ca_label`**: the atlas's brightness matched under an affine transform (`-align` with an `.lta`),
  by the head's own histograms and by those of other subjects; the atlas smoothed; hypointensities found once more; the
  aqueduct. Its options are now compared on real heads too, with FreeSurfer's own atlas, where seven of them needed a
  correction: `-e`, `-expand`, `-n`, `-mri`, `-wm`, `-bigventricles` and `-regularize`.
- **FreeSurfer's `mri_ca_normalize`** (`larmorx freesurfer mri_ca_normalize`): the step of recon-all between its two registrations
  to the atlas, which evens a head's brightness; every option. recon-all's result voxel for voxel on six heads, in 3 to 5
  seconds where FreeSurfer takes half a minute.
- **FreeSurfer's `mris_ca_label`** (`larmorx freesurfer mris_ca_label`): every vertex of the cortex given its region, recon-all's
  three parcellations; every option. recon-all's 36 annotations of six heads vertex for vertex, in about a second where FreeSurfer
  takes twelve.
- `mri_ca_label` does `-bigventricles -align` with a linear transform, `-wmsa -surf` and `-tl` too, and `-align` with a linear transform is
  some twenty times faster than it was.
- `mri_ca_label`, `mri_ca_register` and `mri_em_register` say at their end which of FreeSurfer's defects they met, where it changed
  something.
- `mri_ca_label` takes atlases of several images (T1, T2, proton density, an image and its derivatives), with `-normpd`: with that every option
  of the program is there.
- **FreeSurfer's `mri_nu_correct.mni`** (`larmorx freesurfer mri_nu_correct.mni`): a head without its slow variation of intensity, the script
  around ANTs' N4 in one process. recon-all's two calls byte for byte with `--upstream-defects reproduce`, in about five seconds on one
  thread where FreeSurfer takes more than two minutes.
- **Wide vectors chosen at run time** (`larmorx_core::wide`): a loop can run in a copy compiled for AVX2 or AVX-512 when
  the processor has them, with the same bits as the ordinary one. `mri_ca_register` uses it; the exponentials of
  `larmorx_core::math::exp_in_place` (FAST's too) run eight at a time with AVX-512.
- **FreeSurfer's `getfullpath` and `fs_temp_file`** (`larmorx freesurfer ...`, `lx.freesurfer.getfullpath`,
  `lx.freesurfer.fs_temp_file`), the two small programs its scripts call for file names: clean rooms in the new crate
  `crates/larmorx-fs-volumes` (Apache-2.0), the first of FreeSurfer's volume programs. A name with a blank works, where
  FreeSurfer's script ends with an error; `--upstream-defects reproduce` gives the script's answer.
- **FreeSurfer's `mri_info`** (`larmorx freesurfer mri_info`, `lx.freesurfer.mri_info`): a clean room of the program
  that prints a volume's header, for `.mgz`, `.mgh` and NIfTI files; the Python function gives the header as numbers for any
  image. `--ysize`, `--zsize` and `-it` work, where FreeSurfer's do not.
- **FreeSurfer's `lta_convert`, `mri_mask`, `mri_make_uchar` and `mri_add_xform_to_header`**
  (`larmorx freesurfer <program>`, `lx.freesurfer.<program>`): clean rooms of the programs that convert a linear
  transform between six programs' files, mask or crop a volume, map it to bytes and name a transform in its header. The
  files they write hold what FreeSurfer's hold. An affine transform written by ANTs is read with its centre applied once:
  FreeSurfer applies it twice.
- **FreeSurfer's `AntsN4BiasFieldCorrectionFs`, `AntsDenoiseImageFs`, `mri_binarize` and `mri_pretess`**
  (`larmorx freesurfer <program>`, `lx.freesurfer.<program>`): clean rooms of the two filters recon-all takes from ANTs, of
  the program that makes masks and of the one that joins a segmentation's voxels by faces, with FreeSurfer's results.
  recon-all's N4 step takes about a fortieth of the processor's time.
- **`lx.ants.n4_bias_field_correction` is many times faster**: the B-spline fit, nearly all of its time in three
  dimensions, goes through the voxels in the memory's order. The results are the same, bit for bit.
- **FreeSurfer's `mri_edit_wm_with_aseg` and `mris_calc`** (`larmorx freesurfer <program>`, `lx.freesurfer.<program>`):
  clean rooms of the program that edits the white matter by the subcortical labels, and of the one that does arithmetic on
  volumes and curvature files, with FreeSurfer's results. recon-all's edit takes about a fiftieth of the processor's time.
- FreeSurfer's volume programs read and write COR folders, ANALYZE pairs, bshort and bfloat slices beside `.mgz` and NIfTI
  files.
- **FreeSurfer's `mri_segstats` and `mri_concat`** (`larmorx freesurfer <program>`, `lx.freesurfer.<program>`): clean rooms
  of the program that measures a segmentation (`aseg.stats`, `wmparc.stats`) and of the one that stacks volumes and
  reduces their frames, with FreeSurfer's results, every digit. recon-all's `wmparc.stats` takes a third of a second
  instead of minutes. Surfaces (`--annot`, `--slabel`) are not there yet.
- **FreeSurfer's `mri_segreg`** (`larmorx freesurfer mri_segreg`, `lx.freesurfer.mri_segreg`): a clean room of the program that registers
  a volume by the contrast across the white surface (`bbregister` runs it twice): FreeSurfer's numbers, about ten times faster on one thread.
- **FreeSurfer's `mri_fwhm`** (`larmorx freesurfer mri_fwhm`, `lx.freesurfer.mri_fwhm`): a clean room of the program that measures how smooth a functional series is and smooths a volume by
  a width or to one: its volumes, numbers, reports and lines are FreeSurfer's; a series of 240 volumes smoothed to 8 mm takes 2.4 s on one thread where FreeSurfer takes 129 s. By default a mask
  that was saved with another voxel size than the series no longer spoils the smoothing.
- **FreeSurfer's `mri_surfcluster`** (`larmorx freesurfer mri_surfcluster`, `lx.freesurfer.mri_surfcluster`): a clean room of the program that finds the clusters of a map on a surface and
  gives them their probabilities, by simulations or by random fields: its table, maps, labels and lines are FreeSurfer's, ten to thirty times faster on one thread. With `--fwhm` the maps
  have the table's numbers by default (FreeSurfer's keep another order).
- **FreeSurfer's `mris_preproc`** (`larmorx freesurfer mris_preproc`, `lx.freesurfer.mris_preproc`): a clean room of the script that prepares a group's surface maps for their
  statistics (`recon-all -qcache` runs it): every file and line FreeSurfer's, a group of 24 heads some forty times faster on one thread and a hundred times on four. A folder given with `--tmpdir` keeps
  what was in it (FreeSurfer's script removes it whole).
- **FreeSurfer's `mri_label2vol`** (`larmorx freesurfer mri_label2vol`, `lx.freesurfer.mri_label2vol`): a clean room of the program that puts labels, the regions of an
  annotation or a segmentation onto the grid of a volume, such as a functional one: FreeSurfer's volumes and lines, ten to thirty times faster on one thread, with a tenth to a half of its memory.
- **FreeSurfer's `mri_surf2surf`** (`larmorx freesurfer mri_surf2surf`, `lx.freesurfer.mri_surf2surf`): a clean room of the program that takes values from one person's
  cortex to another's or to `fsaverage` and smooths them there: FreeSurfer's values and lines, ten to thirty times faster on as many threads.
- **FreeSurfer's `mri_vol2surf`** (`larmorx freesurfer mri_vol2surf`, `lx.freesurfer.mri_vol2surf`): a clean room of the program fMRIPrep samples every
  functional series with: FreeSurfer's values and lines, a whole series five times faster on one thread and some twenty times on eight. A long series goes by as a stream on any number of
  threads: a tenth of FreeSurfer's memory for the largest one measured.
- **FreeSurfer's `bbregister`** (`larmorx freesurfer bbregister`, `lx.freesurfer.bbregister`): a clean room of the script fMRIPrep registers every
  functional series with: FreeSurfer's files, log and lines, the steps as functions of one program, about thirty times faster on one thread. `--init-fsl` begins with larmorx's own FLIRT,
  no FSL needed.
- **FreeSurfer's `tkregister2_cmdl`** (`larmorx freesurfer tkregister2_cmdl`, `lx.freesurfer.tkregister2_cmdl`): a clean room under Apache-2.0 (FreeSurfer's
  own is for non-commercial use): registrations read, made and written in FreeSurfer's, FSL's and MNI's forms.
- **FreeSurfer's `mris_inflate`** (`larmorx freesurfer mris_inflate`, `lx.freesurfer.mris_inflate`): the first clean room
  of a surface program: the inflated surface and the sulcal depth, every coordinate and depth FreeSurfer's, in about a
  second a hemisphere instead of half a minute on the same busy machine; every surface format FreeSurfer reads and writes
  (GIFTI, VTK, text, quadrangles, STL, ...), the lines about a vertex, the log and the snapshots.
- FreeSurfer's `mris_sphere` (a cortical surface spread over a sphere) in the main package, a clean room: recon-all's two calls in
  4 and 18 seconds a hemisphere on one thread (a busy machine) instead of one to six minutes and five to thirty, their spheres as
  near to FreeSurfer's as FreeSurfer's own seeds are to each other; every other option gives FreeSurfer's sphere bit for bit, and with
  `upstream_defects="reproduce"` recon-all's two calls do too, at FreeSurfer's pace.
- FreeSurfer's `mris_register` (a sphere laid on the average brain's folds) in the main package, a clean room: recon-all's call in 7 to
  46 seconds a hemisphere on one thread (a busy machine) instead of four to seventeen minutes, its spheres as near to FreeSurfer's as
  FreeSurfer's own are to each other when a last bit of the input changes (84 runs of six heads, every condition of its judged trial);
  FreeSurfer's own sphere bit for bit with `upstream_defects="reproduce"` and for every other option: several fields at once, the medial
  wall left out (`-annot`), labels a classifier holds in place (`-L`), FreeSurfer's older search for the first rotation; `-w`'s log and
  files from the specification.
- The clean rooms of FreeSurfer's `mris_sphere` and `mris_register` need 13 to 22 % less processor time on four and eight threads (a first
  estimate on a busy machine; on one thread no gain is shown), every surface the same bit for bit. `mris_register` with a template of too few frames ends with an
  error that says so (FS-2342; FreeSurfer reads memory past the map).
- **FreeSurfer's `mris_remesh`** (`larmorx freesurfer mris_remesh`, `lx.freesurfer.mris_remesh`): a clean room of the program that makes a
  surface's triangles even (recon-all's `?h.orig`), with every option. FreeSurfer's own surface, every coordinate and triangle, by default too,
  in about a tenth of its time on one thread (a first estimate on a busy machine).
- **FreeSurfer's `mris_anatomical_stats`** (`larmorx freesurfer mris_anatomical_stats`, `lx.freesurfer.mris_anatomical_stats`): a clean room of
  the program that measures the cortex region by region (recon-all's `?h.aparc.stats` and their like). Every line of FreeSurfer's tables
  but the time's, the machine's and the folder's, in about an eighth of its time (first estimates on a busy machine).
- `mris_sphere`'s clean room has every option: the log and snapshots (`-W`), a watched vertex (`-V`), `-debug`, `-expand`. `mris_inflate`
  ends with status 1 when a file cannot be written.
- **FreeSurfer's `mri_normalize` and `mri_segment`** (`larmorx freesurfer <program>`, `lx.freesurfer.<program>`): clean
  rooms of the programs that make a head's white matter even (`T1.mgz`, `brain.mgz`) and find it (`wm.seg.mgz`), with
  FreeSurfer's results, every byte. recon-all's calls take some three seconds each instead of 40 to 80, on one thread.
- **FreeSurfer's `mri_fill`** (`larmorx freesurfer mri_fill`, `lx.freesurfer.mri_fill`): a clean room of the program that
  fills the white matter's two hemispheres (`filled.mgz`), with FreeSurfer's results, every byte, for recon-all's call: some
  two seconds instead of 35 to 50, on one thread.
- **FreeSurfer's `mri_cc`** (`larmorx freesurfer mri_cc`, `lx.freesurfer.mri_cc`): a clean room of the program that labels
  the corpus callosum in a segmentation (`aseg.auto.mgz`), with FreeSurfer's results, every byte: one to two seconds instead
  of 18 to 40, on one thread.
- **The FreeSurfer volume programs do more**: `mri_mask` moves a mask by a morph (`.m3z`, both ways) and `mri_info` reports
  one; `mri_binarize` makes a mask one sphere (`--fix-vol-topo`, `fix_topology`) and writes its surface (`--surf`);
  `mri_segstats` takes an atlas's labels (`--ctab-gca`), `mri_normalize` an atlas's brain (`-atlas`).
- **FreeSurfer's `mri_convert`** (`larmorx freesurfer mri_convert`): a clean room of the program that recon-all and
  fMRIPrep call for every change of format, grid or type, with FreeSurfer's results, every byte, for MGZ, NIfTI, ANALYZE and
  COR volumes (DICOM and the rarer formats follow). recon-all's `orig.mgz` in 0.5 seconds instead of 2 on one thread, 0.2 on
  four; a volume smoothed in 0.5 instead of 11.
- **`mri_fill` without a segmentation** gives FreeSurfer's fill (one seeded volume in about two thousand differs), and goes on
  where FreeSurfer's program crashes on a `wm.mgz` that other software wrote. **`mri_binarize`** has all of FreeSurfer's options.
- **FreeSurfer's `mri_vol2vol`** (`larmorx freesurfer mri_vol2vol`): a clean room of the program with which fMRIPrep puts
  FreeSurfer's segmentation on the T1-weighted image, with FreeSurfer's results, every byte: registrations of every kind,
  nearest, trilinear, cubic and sinc sampling, fills, voxel shift maps, morphs and their inverses.
- **`mri_normalize -surface`**: the step that recon-all's `-T2pial` and `-FLAIRpial` need for the second image. **`mri_fill`
  without a segmentation** takes about a twentieth of FreeSurfer's time. The volume programs read and write **GIFTI, MINC 1 and
  GDF** volumes and read AFNI's, NRRD's and GE's ROI series.
- **`mri_segstats --annot` and `--slabel`** (the areas of a surface's regions or of one label), **`mri_fill -topofix` and `-atlas`** (the
  ventricles by an atlas): every option of `mri_fill` is there now. A subsampled robust registration (`--subsample`, sMRIPrep's and
  recon-all's call for several T1-weighted images) takes each voxel's own place, which FreeSurfer halves (FS-1062).
- **FreeSurfer's `mri_watershed`** (`larmorx freesurfer mri_watershed`, `lx.freesurfer.mri_watershed`): a clean room of recon-all's skull strip,
  with FreeSurfer's brain, voxel for voxel, its surfaces of the skull and the scalp and its tissue labels, five to seven times faster and in a third of
  its memory. A scanner's own file is stripped with its atlas in the right place (FS-1853).
- **FreeSurfer's `mri_segstats`** works out a subject's brain volumes from its surfaces where `stats/brainvol.stats` is not there; **`mri_fill`** without a
  segmentation cuts the pons where FreeSurfer does in every volume tried; **`mri_robust_register --cost NMI`** (`bbregister --init-rr`) takes a third of the time it
  took, and `mri_mask -xform` a sixth.
- **FreeSurfer's `mri_coreg`** (`larmorx freesurfer mri_coreg`): a clean room of the program that starts fMRIPrep's
  registration of a functional run to the anatomy, with FreeSurfer's registration, every number, in about a twenty-fifth of
  its time on the same count of threads. `mri_binarize --surf` writes GIFTI surfaces.
- **FreeSurfer's `mri_robust_template` and `mri_robust_register`** (`larmorx freesurfer mri_robust_template`): clean rooms of the programs
  that make one T1-weighted image out of several and register the scans of one head, with FreeSurfer's results, every number and every
  voxel, in a quarter to a third of its time and two thirds of its memory. The cubic B-spline of `mri_convert` and `mri_vol2vol` is
  faster too.

### Changed

- **`larmorx_core::math::log` is faster next to 1, with the same bits** (2026-12-17): an argument
  within 1/16 of 1 is answered by the correctly rounded `log1p(x - 1)` instead of CORE-MATH's 128-bit
  accurate path (about 195 ns to 3 ns a call within 2^-14 of 1); checked against CORE-MATH's C `cr_log` on
  1.6 billion arguments and its hard cases (`validation/probes/coremath-log-near1`).
- **The clean-room originals are called `clean-room`**, as "the original" means FSL's or AFNI's
  own program: `implementation="clean-room"` in Python, `--implementation clean-room` and
  `LARMORX_IMPLEMENTATION=clean-room` on the command line, `Implementation(kind='clean-room', ...)`
  in a result, and `++ implementation: clean-room (larmorx ...)` in AFNI's `-verbose` line.
- **topup's replica without `--nthr`, and `t2smap` without its own `--n-threads`**, run on the
  thread count given (`--n-threads`, else `OMP_NUM_THREADS`, else every logical CPU) instead of
  one thread; their results are the same bytes at every thread count.
- **PyPI's author** of the three packages: Karel Mauricio López Vilaret, with the e-mail address
  `CITATION.cff` gives.
- **FSL's tools without `FSLOUTPUTTYPE`** (FSL-11): every FSL tool, its clean-room original and
  its `larmorx-nc` replica alike, writes its images as `.nii.gz` (`NIFTI_GZ`) when the variable is
  unset, as `flirt` and `mcflirt` already did, and names FSL-11 on one line per command, in the same
  words; FSL's own programs stop at their first image (exit 1; `standard_space_roi`'s script goes
  on and exits 0 without an image, which its notice says), which `--upstream-defects reproduce`
  gives. Setting the variable is optional.
- **Two new corrections in `t2smap`, in both implementations** (`larmorx-gpl`'s replica included):
  TED-31, no voxel left for the fit (tedana fails with `IndexError: index 0 is out of bounds ...`), is
  a clear error; TED-46, a voxel whose log-linear observations are all equal (saturated samples: no
  decay), takes the slope 0 (T2* 500 ms after tedana's floor) where tedana keeps its least squares'
  rounding noise (T2* 1 ms, or 1e16 ms and more), and in the curve fit its exact solution (S0 the
  samples' value, not a failure). TED-01 leaves out only NaN first-echo means (an infinite mean is kept,
  as tedana keeps it). Each is named on one line, and `--upstream-defects reproduce` gives tedana's
  result.
- **File names with a blank** (PIPE-80): the programs larmorx runs through nipype's command lines (the field
  maps' and the confounds' ANTs, TOPUP and BET steps) get each file name whole, so a dataset, working directory
  or output folder whose path holds a blank works; `--upstream-defects reproduce` keeps nipype's line and its
  failure. The command lines `command.txt` records are nipype's, unchanged.
- **`n_threads` on every program's Python call**: FLIRT's other programs and scripts
  (`lx.fsl.convert_xfm`, `avscale`, `img2imgcoord`, `img2stdcoord`, `std2imgcoord`, `applyxfm4d`,
  `makerot`, `midtrans`, `rmsdiff`, `pointflirt`, `aff2rigid`, `extracttxt`, `pairreg`),
  `lx.fsl.fslroi`, `lx.fsl.standard_space_roi`, `lx.ants.distance_map` and
  `lx.ants.apply_transforms_to_points` take `n_threads=1` (0 = all) as every other call does; the
  results do not depend on it, and a negative count is a `ValueError`.

### Deprecated

- `original` as an implementation's name, the spelling of 0.1.0rc1: it still works, with a
  `DeprecationWarning` in Python and silently on the command line and in
  `LARMORX_IMPLEMENTATION`.

### Fixed

- The copyable shell blocks of the README, the PyPI descriptions and the API pages hold no
  comments: zsh, macOS's default shell, does not take a `#` typed at its prompt as a comment, so
  `pip install larmorx  # the library ...` also asked pip for packages named `#`, `the`, ... A
  test keeps comments out of them.
- The FSL-09 notice (an integer output rounded instead of truncated) of `flirt`, `applyxfm4D`
  and `applytopup` names the program that wrote it; it named `mcflirt`.
- `scripts/release/check_install.py` keeps pip's temporary files and cache in its work folder:
  inside Apptainer's `--containall`, `/tmp` and the home folder are a 64 MiB space that pip
  filled ("No space left on device").
- `larmorx-gpl`'s `t2smap` prints tedana's chained tracebacks (a 3D echo, a mask of another grid: two
  errors, "During handling of the above exception, another exception occurred"), the two Python warnings
  it left out (`overflow encountered in cast` for a value beyond float32's range, the temporal means'
  `invalid value encountered in reduce`) and numpy's own digits in the dropout thresholds' line.
- `lx.skimage.ball` of a negative radius gives scikit-image's footprint (it gave an empty one below -0.5).
- LAPACK's `DBDSQR` tolerance in `larmorx_transform::numpy_linalg` (numpy's SVD and least squares, the 3 × 3 SVD
  of nibabel's header arithmetic, tedana's fits): the constant `TOLMUL` is now 2^6.625, correctly rounded, as
  LAPACK computes it; a superdiagonal between the two values converged one sweep later. No record or golden
  checksum changed.
- The text files numpy's `savetxt` writes (CompCor's and DVARS' outputs, nipype's FD, `AddTSVHeader`,
  `NormalizeMotionParams`) end their lines with `\n` on Windows too, as on Linux.

## [0.1.0rc1] - 2026-11-11

The first release, as a **release candidate**: a pre-release, published to check that the
packages install and work on every platform before 0.1.0. LARMORX is in early development: the
tools below are complete and compared case by case with the original programs, the pipeline
`larmorprepx` is not ready yet, and FreeSurfer's tools are still to come.

### What is in it

- **Three packages on PyPI, at one version:**
  - `larmorx` (Apache-2.0): the Python library (`import larmorx as lx`), the commands `larmorx`
    and `lx`, which take the original programs' arguments (`larmorx ants antsRegistration ...`),
    and `larmorprepx` (a preview, below). It holds the ports of ANTs 2.6.5 and ITK 5.4.5, of
    sdcflows 2.17.1 with niworkflows' helpers and fMRIPrep's resampler and field-map steps; its own
    NIfTI-1/2 reading and writing (compared with nibabel's); the clean-room originals of AFNI's
    and FSL's tools; and the exact replicas of AFNI 26.3.05's tools (with CC BY 4.0's
    attribution).
  - `larmorx-nc` (the FSL Licence: **non-commercial use only**): exact replicas of FSL
    6.0.7.23's `mcflirt`, BET (`bet`, `bet2`, `betsurf`, `standard_space_roi`, `fslroi`), FLIRT
    and its programs, FAST, `topup` and `applytopup`, `fslmaths`, `fslstats` and `prelude`, with
    the FSL files they read (three standard images, topup's settings files).
  - `larmorx-gpl` (the GNU GPL version 3): the exact replica of tedana 26.0.3's `t2smap`.
  - The extras: `larmorx[prep]` adds what `larmorprepx` will need (templateflow, matplotlib,
    nilearn, pandas, jinja2); `larmorx[all]` adds `[prep]` and the two companions at the same
    version.
- **Wheels for six platforms:** Linux x86-64 and aarch64 (glibc 2.28 or newer), macOS 11 or
  newer (Intel and Apple silicon) and Windows 10 and 11 (x64 and arm64; the C runtime is built
  in, no Visual C++ installation needed). One wheel per platform serves Python 3.12 and every
  newer version (CPython's stable ABI); tested on 3.12 on every platform, and on 3.13 and 3.14 on
  Linux. The source distributions of the three packages build on other systems with Rust and a C
  compiler.
- **Standalone programs** on the GitHub Release, for each platform: `larmorx` (with `lx`),
  `larmorx-nc` and `larmorx-gpl` as archives that need no Python, each with its licences
  (`larmorx-nc`'s with FSL's original and amended source, as its licence requires).
- **Two container images** for linux/amd64 and linux/arm64, usable by Apptainer, Docker and
  Podman: `ghcr.io/karellopez/larmorx:0.1.0rc1` (larmorx with `[prep]`, without the replica
  packages: commercial use allowed) and `ghcr.io/karellopez/larmorx:0.1.0rc1-all` (also
  larmorx-gpl and larmorx-nc: non-commercial use only).
- **Checks for every file:** its SHA-256 in the release's `SHA256SUMS`, and its build
  provenance (GitHub's attestations, PyPI's for its uploads).
- `larmorx --version`, `larmorx-nc --version` and `larmorx-gpl --version` print the version as
  PyPI writes it (`0.1.0rc1`).

### The tools and their status

Every tool has a validation record that compares it with the original program, case by case
(the [validation index](docs/validation/README.md); the numbers are in the README's
[tool table](README.md#supported-tools)). A record's status means:

- `validated`: every case of its comparison is within its thresholds (bit-identical, for an
  exact replica);
- `experimental`: the tool runs and is compared with the original, but not every case is within
  its thresholds yet, or its comparison is not complete. A tool can be `experimental` although
  every compared case agrees: its record says what it has been compared on. The final validation
  phase (the fixed data panel, the full test tiers, long random-testing runs), still to come,
  settles the rest.

A record's name ending in `-replica` is the exact replica's (in larmorx itself for AFNI's tools,
in `larmorx-nc` for FSL's, in `larmorx-gpl` for tedana's); `-full` is a record's full tier; the
other records are the port's or the clean-room original's.

<!-- BEGIN statuses: validation/tools.toml (scripts/release/changelog.py VERSION --write-statuses) -->
| Tool | Validation records and their status |
|---|---|
| NIfTI-1/2 I/O | [nifti-io](docs/validation/nifti-io.md): `validated` |
| antsApplyTransforms | [ants-apply-transforms](docs/validation/ants-apply-transforms.md): `validated` |
| ITK transform files (`.mat`, `.txt`, `.h5`) | [itk-hdf5](docs/validation/itk-hdf5.md): `validated` |
| N4BiasFieldCorrection | [ants-n4](docs/validation/ants-n4.md): `validated` |
| DenoiseImage | [ants-denoise](docs/validation/ants-denoise.md): `validated` |
| ImageMath (every operation fMRIPrep, sMRIPrep and sdcflows call) | [ants-image-math](docs/validation/ants-image-math.md): `validated` |
| ThresholdImage, MultiplyImages, SmoothImage, ResampleImage, ResampleImageBySpacing | [ants-threshold-image](docs/validation/ants-threshold-image.md): `validated`; [ants-multiply-images](docs/validation/ants-multiply-images.md): `validated`; [ants-smooth-image](docs/validation/ants-smooth-image.md): `validated`; [ants-resample-image](docs/validation/ants-resample-image.md): `validated`; [ants-resample-image-by-spacing](docs/validation/ants-resample-image-by-spacing.md): `validated` |
| antsRegistration (every stage: linear, SyN, B-spline SyN, B-spline, displacement-field, exponential and time-varying velocity-field; image and point-set metrics) | [ants-registration](docs/validation/ants-registration.md): `validated`; [ants-registration-corrections](docs/validation/ants-registration-corrections.md): `validated` |
| antsAI, antsAffineInitializer | [ants-ai](docs/validation/ants-ai.md): `validated`; [ants-affine-initializer](docs/validation/ants-affine-initializer.md): `validated` |
| Atropos (every initialization, likelihood model, MRF, outlier and partial-volume option) | [ants-atropos](docs/validation/ants-atropos.md): `validated` |
| fMRIPrep's one-shot BOLD resampler | [resample-series](docs/validation/resample-series.md): `validated` |
| sdcflows' field-map estimation (the B-spline field fit, the field evaluated and applied, the phase-difference preparation) | [sdcflows-fieldmap](docs/validation/sdcflows-fieldmap.md): `validated` |
| sdcflows' PEPOLAR, direct and fieldmap-less estimation (the masks, the estimators of a BIDS dataset, the derivatives, the BIDS app; niworkflows' helpers; fMRIPrep's own field-map steps) | [sdcflows-estimation](docs/validation/sdcflows-estimation.md): `validated`; [sdcflows-estimation-full](docs/validation/sdcflows-estimation-full.md): `validated`; [sdcflows-estimation-app-shared](docs/validation/sdcflows-estimation-app-shared.md): `validated`; [niworkflows-helpers](docs/validation/niworkflows-helpers.md): `validated`; [ndimage-skimage](docs/validation/ndimage-skimage.md): `validated`; [ndimage-skimage-full](docs/validation/ndimage-skimage-full.md): `validated` |
| tedana's t2smap (the T2* and S0 maps of multi-echo fMRI and the echoes' optimal combination) | [tedana-t2smap-replica](docs/validation/tedana-t2smap-replica.md): `experimental` |
| 3dTshift (slice timing) | [afni-tshift](docs/validation/afni-tshift.md): `validated`; [afni-tshift-replica](docs/validation/afni-tshift-replica.md): `validated` |
| 3dAutomask (brain mask) | [afni-automask](docs/validation/afni-automask.md): `validated`; [afni-automask-replica](docs/validation/afni-automask-replica.md): `validated` |
| 3dUnifize (intensity uniformization) | [afni-unifize](docs/validation/afni-unifize.md): `validated`; [afni-unifize-replica](docs/validation/afni-unifize-replica.md): `validated` |
| 3dvolreg (rigid-body registration of a series) | [afni-volreg-original](docs/validation/afni-volreg-original.md): `experimental`; [afni-volreg-replica](docs/validation/afni-volreg-replica.md): `validated` |
| Head-motion correction (mcflirt) | [mri-hmc](docs/validation/mri-hmc.md): `experimental`; [fsl-mcflirt-replica](docs/validation/fsl-mcflirt-replica.md): `validated`; [fsl-mcflirt-replica-full](docs/validation/fsl-mcflirt-replica-full.md): `validated` |
| BET (brain extraction; the skull and scalp surfaces) | [fsl-bet](docs/validation/fsl-bet.md): `experimental`; [fsl-bet-replica](docs/validation/fsl-bet-replica.md): `validated`; [fsl-bet-replica-full](docs/validation/fsl-bet-replica-full.md): `validated` |
| FLIRT (affine registration, boundary-based registration; convert_xfm and FLIRT's other programs) | [fsl-flirt](docs/validation/fsl-flirt.md): `experimental`; [fsl-flirt-replica](docs/validation/fsl-flirt-replica.md): `experimental` |
| FAST (tissue segmentation: classes, partial volumes, bias field) | [fsl-fast](docs/validation/fsl-fast.md): `experimental`; [fsl-fast-replica](docs/validation/fsl-fast-replica.md): `experimental` |
| topup and applytopup (the susceptibility field from reversed phase encodings, and its correction) | [fsl-topup](docs/validation/fsl-topup.md): `experimental`; [fsl-topup-replica](docs/validation/fsl-topup-replica.md): `experimental` |
| fslmaths (image arithmetic, thresholds, filters, reductions, statistics, TFCE) | [fsl-maths](docs/validation/fsl-maths.md): `experimental`; [fsl-maths-replica](docs/validation/fsl-maths-replica.md): `experimental` |
| fslstats (image statistics: means, extremes, percentiles, histograms, per volume and label, JSON) | [fsl-stats](docs/validation/fsl-stats.md): `experimental`; [fsl-stats-replica](docs/validation/fsl-stats-replica.md): `experimental` |
| prelude (phase unwrapping of field maps' phase differences and complex images) | [fsl-prelude](docs/validation/fsl-prelude.md): `experimental`; [fsl-prelude-replica](docs/validation/fsl-prelude-replica.md): `experimental` |
<!-- END statuses -->

### Known limitations

- **`larmorprepx` is not ready yet.** The command exists and says so: its field-map stages exist
  as Python functions, but the anatomical (FreeSurfer) and BOLD stages, the confounds and the
  final validation come in later releases ([the plan](docs/next-steps.md)).
- **Not yet ported:** FreeSurfer (the planned `larmorx-freesurfer`), Connectome Workbench- and
  MSM-like surface tools, AFNI's other tools (3dQwarp, 3dSkullStrip, ...), the confounds.
- **tedana's `t2smap` needs `larmorx-gpl`:** its clean-room original is not written yet, so
  without `larmorx-gpl` `lx.tedana.t2smap` says how to install it.
- **Installing `larmorx-nc` changes what the FSL tools run by default.** With it installed,
  `implementation="auto"` (the default) runs the FSL replicas, so FSL's non-commercial terms then
  cover the default results; `implementation="original"` (`LARMORX_IMPLEMENTATION=original` on the
  command line) runs the clean-room originals instead.
- **Python:** CPython 3.12 or newer; the free-threaded builds of Python are not supported.
- **Linux:** no wheels for musl-based systems (such as Alpine Linux) or for glibc older than 2.28;
  the container images run anywhere Apptainer, Docker or Podman does.
- **macOS:** larmorx and its companions run on macOS 11 or newer; on Apple silicon `[prep]` and
  `[all]` need macOS 12 or newer, because SciPy's and scikit-learn's wheels do.
- **Python 3.13 and newer with `[prep]`:** pip installs a pre-release of wrapt (2.6.0.dev1 at the
  time of writing), because formulaic, which pybids needs, asks for `wrapt>=1.17.0rc1` there;
  every test passes with it.
- **Builds from source** (the sdists) need Rust 1.99 or newer, which maturin downloads by itself
  when none is installed, and a C compiler (gcc or clang; Microsoft's C++ build tools on
  Windows). On Windows such a build links Visual C++'s runtime dynamically, where the published
  wheels and programs have it built in.
- **Two messages still show the version in Cargo's form**, `0.1.0-rc.1`: the `++ implementation:`
  line of the AFNI programs, and the `"Python"` field of the `dataset_description.json` that
  `t2smap` writes. From 0.1.0 on both forms are the same.

[Unreleased]: https://github.com/karellopez/larmorx/compare/v0.1.0rc1...HEAD
[0.1.0rc1]: https://github.com/karellopez/larmorx/releases/tag/v0.1.0rc1

<!-- the eighth clean-room chain, relay 7: into "Unreleased" -->
- `larmorx freesurfer recon-all` and `lx.freesurfer.recon_all` have a clean room of the script itself (`crates/larmorx-fs-recon`): the classic stream (`-no-v8`) of a whole head on larmorx's own programs with one command, a base and its time points, the second image, the expert options and the records of FreeSurfer's script. FreeSurfer 8's own stream and its networks are refused with a message that names the replica.

<!-- the eighth clean-room chain, relay 8: into "Unreleased", after relay 7's line -->
- recon-all's clean room runs a head's steps side by side: every step waits only for the files that it reads, the call's threads (`-openmp`) are shared by all that runs at once, and what is printed and logged keeps FreeSurfer's order. It needs no FreeSurfer on the computer: the files that it reads are fetched once into larmorx's data cache.

<!-- the eighth clean-room chain, relay 9: into "Unreleased", after relay 8's line on recon-all -->
- recon-all's clean room gives a call to a cluster's queue (`-sbatch <partition>`, SLURM), keeps the state after the atlas' labels in a file and begins from it (`-restart <file>`), and knows every flag of FreeSurfer's classic stream; new control points (`tmp/control.dat`) make `brain.mgz` again, which they did not.

<!-- the eighth clean-room chain, relay 10: into "Unreleased", after relay 9's line on recon-all -->
- recon-all's clean room finishes with a file of expert options (`-expert`, which larmorprepx gives for voxels below 1 mm): it ended at the registration of the surfaces. `larmorx --n-threads` counts for `recon-all` where neither `-openmp` nor `-parallel` is given, and a job given to a queue says it itself.

<!-- the eighth clean-room chain, relay 11: into "Unreleased", after relay 10's line on recon-all -->
- recon-all's clean room, whole heads: with `--upstream-defects reproduce` nine heads from their images alone end at FreeSurfer 8.2.0's numbers in every volume, surface, map, annotation and label (in the tables one value is LARMORX's own, the estimated intracranial volume). By default a head takes 197, 81 and 66 s on 1, 4 and 8 threads of a laptop with nothing else to do. Its evidence page is on the site.
