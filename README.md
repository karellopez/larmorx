# LARMORX

**Library of Algorithmic Reimplementations for MRI through Open Rust eXecution**

> **LARMORX — Bringing Neuroimaging Tools into Resonance.**
> Reimplemented in Rust. Accessible through Python. Built for FAIR research.

LARMORX is an open-source, cross-platform neuroimaging toolbox that reimplements established
neuroimaging algorithms and command-line tools in Rust. It aims to reproduce the functionality
and behaviour of tools from established neuroimaging ecosystems, including ANTs, AFNI,
FreeSurfer and others, without requiring users to install the original binaries or manage
complex system dependencies. Where a licence requires it, algorithms are reimplemented under
clean-room development practices, so that restrictively licensed source code is not
incorporated.

**Status: early development; the first release is 0.1.0rc1, a pre-release** (a release
candidate, [CHANGELOG](CHANGELOG.md)). The tools listed under [Supported tools](#supported-tools)
are implemented and compared case by case with the original programs; everything else is
planned. The preprocessing pipeline `larmorprepx` is a preview: it runs the anatomy without surfaces
(`--anat-only`). The package, module and commands are spelled `larmorx` (and `larmorprepx` for the
pipeline).

## Core features

- **Rust implementations.** Pure Rust, with no C, C++ or Fortran library dependencies.
  By design, results do not depend on the thread count, and transcendental functions come from
  correctly rounded [CORE-MATH](https://core-math.gitlabpages.inria.fr/) ports (or the
  deterministic pure-Rust `libm` where not yet ported), so a tool gives the same bits on every
  platform. Why Rust, with Python on top, and why the original tools have no Windows version:
  [Why Rust and Python](https://karellopez.github.io/larmorx_documentation/why-rust-and-python/)
  on the documentation site.
- **Command-line compatibility.** `larmorx <family> <program> <the original's arguments>`
  (short alias `lx`), e.g. `larmorx ants antsApplyTransforms ...` or `larmorx afni 3dTshift ...`,
  accepting the original's options; how far messages and exit statuses match is stated in each
  tool's validation record. larmorx's own three options (threads, implementation, defect mode)
  go before the family ([First steps](#first-steps)).
- **Python bindings.** `import larmorx as lx`: the same tools with typed options, on in-memory
  images.
- **Cross-platform.** Continuous integration builds the wheels and runs the test suites on
  Linux (x86-64, aarch64), macOS (Intel, Apple silicon) and Windows (x64, arm64); golden tests
  check that every tool reproduces its Linux x86-64 output bit for bit on each platform
  ([golden tests](docs/validation/golden.md)).
- **Two ways of reimplementing, kept apart by licence** ([licensing](docs/licensing.md)):
  - tools with permissive licences (ANTs and ITK, Apache-2.0) are ported from their source,
    with each Rust function's origin recorded in the crate's `PROVENANCE.md`;
  - where the licence is restrictive (FSL, tedana, Workbench), a **clean-room original** is
    written from a behavioural specification, documentation and runs of the original program,
    never from its source; an exact replica, where one exists, is a separate package under the
    upstream's licence (`larmorx-nc` for FSL, `larmorx-gpl` for tedana's `t2smap`) that runs as a separate program. AFNI's tools have
    both inside larmorx since AFNI 26.3.05 released its MCW code under CC BY 4.0. Tools with both
    take `implementation="auto" | "replica" | "clean-room"`.
- **Validated, with documented differences.** Every tool has a validation record comparing it
  case by case with the original program ([docs/validation](docs/validation/)). Defects found
  in the originals are recorded ([register](docs/findings/upstream-defects.md)) and corrected by
  default with a warning; `upstream_defects="reproduce"` (`--upstream-defects reproduce` on the
  command line) gives the original's behaviour, and the parity tests run in that mode
  ([upstream defects](docs/api/upstream-defects.md)).

## Philosophy

The name is inspired by the **Larmor frequency**, a fundamental concept in magnetic resonance
imaging: in a uniform magnetic field B₀, nuclear spins of the same species precess at the same
frequency, ω = γB₀. In the same way, LARMORX aims to bring neuroimaging tools developed in
different software ecosystems into a common computational framework, aligned toward a shared
objective: **FAIR** scientific research, research that is Findable, Accessible, Interoperable
and Reusable.

The project follows the FAIR Principles for Research Software
([FAIR4RS](https://doi.org/10.15497/RDA00068)):

- **Findable:** a public repository with versioned history, releases on PyPI and GitHub, and
  citation metadata ([CITATION.cff](CITATION.cff)).
- **Accessible:** open source under Apache-2.0; native wheels for six platforms that need no
  external neuroimaging installations, containers or administrator rights (container images
  are offered for those who prefer them).
- **Interoperable:** standard formats (NIfTI-1/2, ITK transform files including HDF5), the
  original tools' command-line arguments, and a Python API for pipelines.
- **Reusable:** a permissive licence, per-tool documentation, provenance records, case-by-case
  validation records and a register of the differences from the originals.

## Installation

```bash
pip install larmorx
```

installs the library and the commands `larmorx` and `lx` (Apache-2.0). Two extras add more:

- `pip install "larmorx[prep]"` adds what the `larmorprepx` pipeline needs (a preview: the anatomy
  without surfaces);
- `pip install "larmorx[all]"` adds `[prep]` and the replica packages `larmorx-nc` and
  `larmorx-gpl`.

The quotation marks keep the square brackets from being read by the shell.

The first release, 0.1.0rc1, is a pre-release: pip installs a pre-release by itself only while
no final release exists; `pip install "larmorx==0.1.0rc1"` (or `pip install --pre larmorx`) asks
for it. `[all]` installs the three packages at the same version. Step by step, with a virtual
environment, the standalone programs and how to check a download: the documentation site's
[installation page](https://karellopez.github.io/larmorx_documentation/installation/).

| Package | What it holds | Its licence, in plain words |
|---|---|---|
| `larmorx` | every tool below: the ports, the clean-room originals and the AFNI replicas | [Apache-2.0](LICENSE): any use, commercial use included; keep the licence and the notices. The works it includes and their licences, permissive ones and the Mozilla Public License 2.0 for routines translated from Eigen (whose source stays public), are listed in [NOTICE](NOTICE). |
| `larmorx-nc` | the exact replicas of FSL's tools | the [FSL Licence](crates-nc/LICENSE): **non-commercial use only**. Once it is installed, the FSL tools' default (`implementation="auto"`) runs these replicas, so FSL's terms then cover your default results; `implementation="clean-room"` (`--implementation clean-room` on the command line) runs larmorx's own clean-room originals instead. |
| `larmorx-gpl` | the exact replica of tedana's `t2smap` | the [GNU GPL version 3](crates-gpl/LICENSE): any use; whoever passes it on, changed or not, must pass on its source under the same licence. |
| `larmorx-nc-tkregister2` (from the next release) | one FreeSurfer program, `tkregister2_cmdl`, ported exactly | the [FreeSurfer/CorTechs agreement](crates-nc/larmorx-nc-tkregister2/LICENSE): **non-commercial internal research and education by not-for-profit entities only**. |

The replica packages are separate programs (`larmorx-nc`, `larmorx-gpl`, `larmorx-nc-tkregister2`) that
larmorx runs as separate processes, so their licences stay with them; each is installed only when asked
for by name or through `[all]`.

**Requirements.** Nothing else is needed: no ANTs, AFNI, FSL or tedana installation, no
compiler, no administrator rights. The wheels:

- **Python** 3.12 or newer (CPython; one wheel serves every version from 3.12 on; tested on 3.12
  on every platform, and on 3.13 and 3.14 on Linux); the free-threaded builds of Python are not
  supported.
- **Linux**, x86-64 and aarch64, with glibc 2.28 or newer (`manylinux_2_28`: for example RHEL 8,
  Debian 10, Ubuntu 20.04 and later); no wheels for musl-based systems such as Alpine Linux (use
  a container image).
- **macOS 11** or newer, Intel and Apple silicon; on Apple silicon `[prep]` and `[all]` need
  macOS 12, as SciPy's and scikit-learn's wheels do.
- **Windows** 10 and 11, x64 and arm64; Visual C++'s runtime is built in, nothing to install.

A build from the source distribution (where no wheel fits, or with `pip install --no-binary
larmorx larmorx`) needs a C compiler (gcc or clang; Microsoft's C++ build tools on Windows) and
Rust 1.99 or newer, which maturin downloads by itself when none is installed.

**Standalone programs.** Each release on [GitHub](https://github.com/karellopez/larmorx/releases)
also has `larmorx` (with `lx`), `larmorx-nc` and `larmorx-gpl` for each platform as archives
that need no Python (the tools written in Python, `larmorx sdcflows` and `larmorprepx`, need the
Python package), with every file's SHA-256 in `SHA256SUMS`.

**Container images** (linux/amd64 and linux/arm64, for Apptainer, Docker and Podman):
`ghcr.io/karellopez/larmorx:<version>` holds larmorx with `[prep]`, without the replica packages
(commercial use allowed); `ghcr.io/karellopez/larmorx:<version>-all` adds larmorx-gpl and
larmorx-nc (so non-commercial use only). `latest` and `latest-all` name the newest final release.

```bash
apptainer pull docker://ghcr.io/karellopez/larmorx:0.1.0rc1
apptainer exec larmorx_0.1.0rc1.sif larmorx --version
docker run --rm -v "$PWD:/data" -w /data ghcr.io/karellopez/larmorx:0.1.0rc1 \
    larmorx ants N4BiasFieldCorrection -d 3 -i t1w.nii.gz -o t1w_n4.nii.gz
```

Under Apptainer the image runs as you, with your home directory, where TemplateFlow keeps the
templates it downloads on first use (`$HOME/.cache/templateflow`); Docker runs it as root, so
mount a volume at `/root/.cache/templateflow` (or set `TEMPLATEFLOW_HOME` to a mounted folder) to
keep them. `/opt/larmorx/README.txt` in the image says what it holds and where its licences and
sources are.

## First steps

**Where pip puts the commands.** pip installs `larmorx`, `lx` and `larmorprepx` into the
Python environment's folder of programs: `bin` on Linux and macOS, `Scripts` on Windows. For a
virtual environment named `larmorx-env` that is `larmorx-env/bin` or `larmorx-env\Scripts`, and
activating the environment puts it on the `PATH`, so the commands work by their names. Without a
virtual environment, pip names the folder in a warning when it is not on the `PATH`; this prints
it (in PowerShell, with `python` for `python3`):

```bash
python3 -c "import sysconfig; print(sysconfig.get_path('scripts'))"
```

After `pip install --user`, the folder is `sysconfig.get_path('scripts',
sysconfig.get_preferred_scheme('user'))` instead. `python3 -m larmorx` (`python -m larmorx` on
Windows), followed by the same arguments, runs the same command without the folder on the `PATH`.

**larmorx's own options** (new since 0.1.0rc1, so in the next release; in 0.1.0rc1 the
environment variables of the table do the same, as the documentation site's
[installation page](https://karellopez.github.io/larmorx_documentation/installation/) shows):

```text
larmorx [--n-threads N] [--implementation auto|replica|clean-room] [--upstream-defects fix|reproduce] <family> <tool> <the original's arguments>
```

They stand between `larmorx` (or `lx`) and the family, so they never clash with the original
programs' options: everything after the family belongs to the tool. Each one takes the values of
the Python argument of the same name and of the environment variable it replaces, and wins over
that variable when both are set; `--n-threads 4` and `--n-threads=4` are the same.

| Command line | Python argument | Environment variable it replaces | Values |
|---|---|---|---|
| `--n-threads N` | `n_threads` | `OMP_NUM_THREADS`; for ANTs' tools `ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS` and `NSLOTS` | the number of threads; `0`, the command line's default, is every logical CPU (Python's default is 1) |
| `--implementation NAME` | `implementation` | `LARMORX_IMPLEMENTATION` | `auto` (the default): a tool's exact replica when it is built in or installed, otherwise its clean-room original; `replica`; `clean-room` |
| `--upstream-defects MODE` | `upstream_defects` | `LARMORX_UPSTREAM_DEFECTS` | `fix` (the default): the original program's known defects corrected, each with a notice (below); `reproduce`: the original program's result |

`clean-room` was spelled `original` in 0.1.0rc1: that spelling still works (Python adds a
`DeprecationWarning`). A tool whose original program has its own thread option uses it when it
is given, otherwise `--n-threads`: tedana's `t2smap --n-threads`, sdcflows' `--nprocs` and
`--omp-nthreads`, FSL's `topup --nthr`. The replica programs `larmorx-nc` and `larmorx-gpl` take
`--n-threads` and `--upstream-defects` in the same place; their `--implementation` takes only
`replica`, the one implementation they hold. `larmorx --help` lists the options.
FreeSurfer's exact replicas (`larmorx-freesurfer`, not released yet: built from `crates-freesurfer/`) are run by
`larmorx freesurfer <program>` where that program is found (`LARMORX_FREESURFER_BIN`, beside `larmorx`, the `PATH`), and
from Python by `lx.freesurfer`'s functions with `implementation="replica"`. They take one more option, `--rounding
auto|exact|original` (`rounding=`, `LARMORX_ROUNDING`): whose last bits the exponentials, sines and the like have
([architecture](docs/architecture.md)).
The ANTs programs take `--personal-details keep|remove` (`LARMORX_PERSONAL_DETAILS`): whether what identifies a person in a DICOM file goes
into the headers of the NRRD, MetaImage, HDF5 and MINC files made of it, as with ANTs (the default), or not
([image formats](docs/api/ants-image-formats.md)).

**An example, start to end**, on one participant of the public OpenNeuro dataset
[ds000005](https://openneuro.org/datasets/ds000005) (public domain, PDDL; 21 MB): a new virtual
environment, the two images downloaded, then ANTs' bias-field correction on four threads, FSL's
brain extraction, head-motion correction and registration, and AFNI's brain mask computed by the
replica (the default) and by the clean-room original. FSL's tools write `.nii.gz` files and say so
in one line each (`upstream defect FSL-11 ... corrected`, below): FSL's own programs need
`FSLOUTPUTTYPE` and stop without it, larmorx's do not (new since 0.1.0rc1, whose FSL tools other
than `flirt` and `mcflirt` need it as FSL's do). Set it to choose another type, as with FSL
(`export FSLOUTPUTTYPE=NIFTI` writes `.nii` files; `$env:FSLOUTPUTTYPE = "NIFTI"` in PowerShell).
The last command gives the original N4's result instead of the corrected one. On Linux and macOS
(bash or zsh), with Python 3.12 or newer as `python3` (macOS's own `python3` is older: install one
from [python.org](https://www.python.org) or Homebrew):

```bash
python3 -m venv larmorx-env
source larmorx-env/bin/activate
pip install larmorx
mkdir larmorx-demo
cd larmorx-demo
curl -L -o t1w.nii.gz https://s3.amazonaws.com/openneuro.org/ds000005/sub-01/anat/sub-01_T1w.nii.gz
curl -L -o bold.nii.gz https://s3.amazonaws.com/openneuro.org/ds000005/sub-01/func/sub-01_task-mixedgamblestask_run-01_bold.nii.gz
larmorx --n-threads 4 ants N4BiasFieldCorrection -d 3 -i t1w.nii.gz -o t1w_n4.nii.gz
larmorx fsl bet t1w_n4.nii.gz t1w_brain -R -m
larmorx fsl mcflirt -in bold.nii.gz -out bold_mcf -plots
larmorx fsl fslmaths bold_mcf -Tmean bold_mean
larmorx afni 3dAutomask -prefix bold_mask.nii.gz bold_mean.nii.gz
larmorx --implementation clean-room afni 3dAutomask -prefix bold_mask_clean_room.nii.gz bold_mean.nii.gz
larmorx fsl fslmaths bold_mean -mas bold_mask bold_brain
larmorx fsl flirt -in bold_brain -ref t1w_brain -dof 6 -omat bold2t1w.mat -out bold2t1w
larmorx --upstream-defects reproduce ants N4BiasFieldCorrection -d 3 -i t1w.nii.gz -o t1w_n4_ants.nii.gz
```

On Windows, in PowerShell, with Python 3.12 or newer as `python` (python.org's installer puts it
on the `PATH` when "Add python.exe to PATH" is ticked; otherwise write `py` for `python` in the
first line):

```powershell
python -m venv larmorx-env
larmorx-env\Scripts\Activate.ps1
pip install larmorx
mkdir larmorx-demo
cd larmorx-demo
curl.exe -L -o t1w.nii.gz https://s3.amazonaws.com/openneuro.org/ds000005/sub-01/anat/sub-01_T1w.nii.gz
curl.exe -L -o bold.nii.gz https://s3.amazonaws.com/openneuro.org/ds000005/sub-01/func/sub-01_task-mixedgamblestask_run-01_bold.nii.gz
larmorx --n-threads 4 ants N4BiasFieldCorrection -d 3 -i t1w.nii.gz -o t1w_n4.nii.gz
larmorx fsl bet t1w_n4.nii.gz t1w_brain -R -m
larmorx fsl mcflirt -in bold.nii.gz -out bold_mcf -plots
larmorx fsl fslmaths bold_mcf -Tmean bold_mean
larmorx afni 3dAutomask -prefix bold_mask.nii.gz bold_mean.nii.gz
larmorx --implementation clean-room afni 3dAutomask -prefix bold_mask_clean_room.nii.gz bold_mean.nii.gz
larmorx fsl fslmaths bold_mean -mas bold_mask bold_brain
larmorx fsl flirt -in bold_brain -ref t1w_brain -dof 6 -omat bold2t1w.mat -out bold2t1w
larmorx --upstream-defects reproduce ants N4BiasFieldCorrection -d 3 -i t1w.nii.gz -o t1w_n4_ants.nii.gz
```

If PowerShell refuses `Activate.ps1` because running scripts is disabled on the computer,
`Set-ExecutionPolicy -Scope Process RemoteSigned` allows it in that window only. Each command
writes its results into `larmorx-demo`; `deactivate` leaves the virtual environment.

**What the `upstream defect ... corrected` lines mean.** Some commands print a notice such as

```text
larmorx: upstream defect ANTS-40 (N4BiasFieldCorrection) corrected: 6208 of the 92160 voxels N4 uses have no logarithm (6208 are 0, 0 negative or NaN): they are left out of the histogram and the fit; ITK keeps them in its log image as they are (0 is the log of 1) [LARMORX_UPSTREAM_DEFECTS=reproduce gives N4BiasFieldCorrection's result]
```

It is not an error (the command still ends with exit status 0). It says that a known defect of
the original program (here ANTs' N4) would have changed this result, and that larmorx computed
the corrected result, as it does by default. The code (`ANTS-40`) is the defect's entry in the
[register](docs/findings/upstream-defects.md), and the [upstream defects](docs/api/upstream-defects.md)
page explains the rules. To get the original program's result, bit for bit, give
`--upstream-defects reproduce` before the family (the notice's `LARMORX_UPSTREAM_DEFECTS=reproduce`
is the same setting as an environment variable; `upstream_defects="reproduce"` in Python); the
notice then says `reproduced`. FSL-11's notice (`FSLOUTPUTTYPE` not set, the images written as
`.nii.gz`) is printed once per command that writes an image; with `--upstream-defects reproduce`
an FSL tool stops at its first image with FSL's message, as FSL's does (`standard_space_roi`'s
script goes on and exits 0 without an image, as FSL's: its notice says so). The replica programs' notices start with `larmorx-nc:` or
`larmorx-gpl:`, and AFNI's tools print theirs as AFNI's warnings (`*+ WARNING: upstream defect
AFNI-99 (3dvolreg) corrected: ...`).

## Usage

Command line, with the original programs' arguments:

```bash
larmorx ants N4BiasFieldCorrection -d 3 -i t1w.nii.gz -o t1w_n4.nii.gz
larmorx ants antsApplyTransforms -d 3 -i boldref.nii.gz -r t1w.nii.gz -t xfm.h5 -o boldref_t1w.nii.gz
larmorx afni 3dTshift -tpattern alt+z -TR 2 -prefix bold_stc.nii.gz bold.nii.gz
```

Python:

```python
import larmorx as lx

t1w = lx.load("t1w.nii.gz")
t1w_n4 = lx.ants.n4_bias_field_correction(t1w, n_threads=8)
boldref_t1w = lx.ants.apply_transforms(lx.load("boldref.nii.gz"), t1w, ["xfm.h5"])
bold_stc = lx.afni.tshift(lx.load("bold.nii.gz"), slice_times="alt+z", tr=2.0)
lx.save(t1w_n4, "t1w_n4.nii.gz")
```

## Supported tools

Implemented and validated against the original programs (ANTs 2.6.5, AFNI 26.3.05, FSL 6.0.7.23,
nibabel, fMRIPrep's resampler and field-map steps, sdcflows 2.17.1, niworkflows 1.15.4, SciPy 1.18.1,
scikit-image 0.26.0, tedana 26.0.3). Each line links to its validation record; API pages are in [docs/api](docs/api/),
benchmark reports in [docs/benchmarks](docs/benchmarks/).
The table is generated from [validation/tools.toml](validation/tools.toml) and the records
(`python -m larmorx_validation tables`). Beside the records, every tool is tested against its
original with random valid inputs and options, a night at a time
([random testing](docs/validation/difftest.md)).

<!-- BEGIN GENERATED: tools table (python -m larmorx_validation tables; edit validation/tools.toml) -->
| Tool | Command / Python | How | Validation (standard tier) |
|---|---|---|---|
| NIfTI-1/2 I/O | `lx.load`, `lx.save`, `lx.Image` | LARMORX's own | [257 files](docs/validation/nifti-io.md), data bit-identical to nibabel; [4–8× faster](docs/benchmarks/nifti-io.md) on compressed writes with threads |
| Surface registration (in MSM's place) | `larmorx surface register`, `lx.surface.register` | LARMORX's own | [measured beside FreeSurfer's registration and MSM](docs/validation/surface-register.md) on ninety people never used to choose its prices, fifty of them with parcels drawn by hand, on real tumours and on eight lesions whose right answer is known; random testing of what must hold for any input; `experimental` |
| dcm2niix (DICOM files to images with BIDS sidecars) | `larmorx dcm2niix`, `lx.dcm2niix` | replica (dcm2niix v1.0.20241211, the version in FreeSurfer 8.2.0), `experimental` (since 2026-12-24: every option, message and exit status, in every format it writes; since 2026-12-25 also Philips PAR/REC, ECAT 7, JPEG 2000 and JPEG-LS, the whole program; DCM-01 to DCM-128 corrected by default) | [139 of 139 cases](docs/validation/dcm2niix.md): the 49 public validation sets of its authors, folders of made series and random calls, every file and every line the program's with `reproduce`; by default the same, or the defect named; more in [the port's page](docs/dcm2niix.md) |
| antsApplyTransforms (2D, 3D and 4D; scalars, series, channels, vectors, tensors) | `larmorx ants antsApplyTransforms`, `lx.ants.apply_transforms` | replica (ANTs/ITK) | [550 cases](docs/validation/ants-apply-transforms.md): 305 of 320 compared bit-identical to ANTs, the rest differ only through glibc's maths; B-spline transforms included, vectors and tensors through a chain checked against ANTs' own collapsed transform; data panel: [329 of 425](docs/validation/ants-apply-transforms-panel.md) as built, all with correctly rounded maths (fMRIPrep's 421 calls in fMRIPrep's fourteen runs) |
| ITK transform files (`.mat`, `.txt`, `.h5`) | `lx.transforms` | replica (ITK, HDF5) | [149 cases](docs/validation/itk-hdf5.md), 0 failures; HDF5 read and written in pure Rust |
| N4BiasFieldCorrection | `larmorx ants N4BiasFieldCorrection`, `lx.ants.n4_bias_field_correction` | replica | [32 of 49](docs/validation/ants-n4.md) bit-identical to ANTs, 49 of 49 with correctly rounded maths; ANTS-40 corrected by default; data panel: [20 of 69](docs/validation/ants-n4-panel.md) as built, 69 of 69 with correctly rounded maths |
| DenoiseImage | `larmorx ants DenoiseImage`, `lx.ants.denoise_image` | replica | [8 of 44](docs/validation/ants-denoise.md) bit-identical to ANTs, 44 of 44 with correctly rounded maths; ANTS-43 and ANTS-44 corrected by default; data panel: [0 of 21](docs/validation/ants-denoise-panel.md) as built, 21 of 21 with correctly rounded maths |
| ImageMath (all its operations) | `larmorx ants ImageMath`, `lx.ants.image_math`, `lx.ants.image_math_outputs` | replica | [1210 cases](docs/validation/ants-image-math.md): values bit-identical in 856 of 860, headers in 860 of 860; ANTS-17, -22 and -23 corrected, checked against known results; ANTS-167, -169, -175, -180, -184, -196, -197, -199 to -203, -207 to -209, -212 and ITK-118 against NumPy, SciPy or known answers; data panel: [374 of 374](docs/validation/ants-image-math-panel.md) bit-identical |
| ThresholdImage, MultiplyImages, SmoothImage, ResampleImage, ResampleImageBySpacing | `larmorx ants ...` | replica | bit-identical in every compared case ([threshold](docs/validation/ants-threshold-image.md), [multiply](docs/validation/ants-multiply-images.md), [smooth](docs/validation/ants-smooth-image.md), [resample](docs/validation/ants-resample-image.md), [by spacing](docs/validation/ants-resample-image-by-spacing.md)); data panel: [threshold](docs/validation/ants-threshold-image-panel.md), [multiply](docs/validation/ants-multiply-images-panel.md), [smooth](docs/validation/ants-smooth-image-panel.md), [resample](docs/validation/ants-resample-image-panel.md), [by spacing](docs/validation/ants-resample-image-by-spacing-panel.md), every compared case bit-identical |
| antsRegistration (every stage: linear, SyN, B-spline SyN, B-spline, displacement-field, exponential and time-varying velocity-field; image and point-set metrics) | `larmorx ants antsRegistration`, `lx.ants.registration` | replica | [513 cases](docs/validation/ants-registration.md): 355 of 399 compared identical to ANTs (outputs and messages), 44 more with correctly rounded maths; [the corrections' effects](docs/validation/ants-registration-corrections.md); data panel: [71 compared](docs/validation/ants-registration-panel.md), 16 identical as built, 55 more with correctly rounded maths, and [the 14 whole template registrations](docs/validation/ants-registration-panel-template.md) at full size, 14 of 14 identical with correctly rounded maths |
| antsAI, antsAffineInitializer | `larmorx ants antsAI`, `larmorx ants antsAffineInitializer` | replica | [antsAI](docs/validation/ants-ai.md): 77 of 77 compared identical (76 as built, 1 with correctly rounded maths), the blob alignment (`-b`) included (its corrections, ANTS-116 among them, by default); [antsAffineInitializer](docs/validation/ants-affine-initializer.md): 26 of 26; data panel: [antsAI](docs/validation/ants-ai-panel.md) 40 of 40, [antsAffineInitializer](docs/validation/ants-affine-initializer-panel.md) 14 of 14 |
| Atropos (every initialization, likelihood model, MRF, outlier and partial-volume option) | `larmorx ants Atropos`, `lx.ants.atropos` | replica | [116 cases](docs/validation/ants-atropos.md): 33 of 68 compared bit-identical to ANTs, 68 of 68 with correctly rounded maths, sMRIPrep's call in five of fMRIPrep's runs included; partial-volume classes with the MRF corrected (ANTS-106); data panel: [3 of 17](docs/validation/ants-atropos-panel.md) as built, 17 of 17 with correctly rounded maths, the classes identical in all |
| fMRIPrep's one-shot BOLD resampler | `lx.transforms.resample_series` | replica (fMRIPrep, nitransforms, SciPy) | [139 cases](docs/validation/resample-series.md): 136 of 136 compared bit-identical |
| sdcflows' field-map estimation (the B-spline field fit, the field evaluated and applied, the phase-difference preparation) | `lx.sdcflows.bspline_approx`, `lx.sdcflows.B0FieldTransform`, `lx.sdcflows.apply_coeffs_field`, `lx.sdcflows.phdiff_workflow`, `lx.io.save_nibabel` | replica (sdcflows 2.17.1, with scikit-learn's, SciPy's, numpy's and nibabel's arithmetic) | [37 cases](docs/validation/sdcflows-fieldmap.md): 37 of 37 bit-identical to sdcflows 2.17.1 (every array, file, header, warning and message), fMRIPrep's seven phase-difference estimators and their B-spline fits included (also fMRIPrep's own files); SDC-01, -02 and -04 to -11 corrected by default or refused, each with `reproduce`; the fit [6.5 to 7.8 times faster](docs/benchmarks/sdcflows-fieldmap.md) than scikit-learn's at 14 threads, with 22 to 32 % of sdcflows' peak memory at one |
| sdcflows' PEPOLAR, direct and fieldmap-less estimation (the masks, the estimators of a BIDS dataset, the derivatives, the BIDS app; niworkflows' helpers; fMRIPrep's own field-map steps) | `larmorx sdcflows sdcflows`, `lx.sdcflows.topup_workflow`, `lx.sdcflows.fmap_workflow`, `lx.sdcflows.syn_sdc_workflow`, `lx.sdcflows.brain_masker`, `lx.sdcflows.run_app`, `lx.niworkflows`, `lx.bids`, `lx.ndimage`, `lx.skimage` | replica (sdcflows 2.17.1 with 2.15.2's estimator search, niworkflows 1.15.4, nipype 1.12.0's command lines, pybids 0.22.0's index, fMRIPrep 25.2.7's field-map steps; SciPy's, scikit-image's and numpy's arithmetic in Rust) | [19](docs/validation/sdcflows-estimation.md), [14](docs/validation/sdcflows-estimation-full.md) and [8](docs/validation/sdcflows-estimation-app-shared.md) cases of the estimation, [5](docs/validation/niworkflows-helpers.md) of niworkflows' helpers and [10](docs/validation/ndimage-skimage.md) and [1](docs/validation/ndimage-skimage-full.md) of SciPy's, scikit-image's and numpy's arithmetic, every one bit-identical to the originals (every array, file, header, warning, message and command line): sdcflows' BIDS app whole on the eight datasets of sdcflows' own runs in both library environments, fMRIPrep's own field-map derivatives from LARMORX's stage run as fMRIPrep ran it, the fieldmap-less (SyN) registration ANTs' one-thread warp byte for byte; SDC-12 to SDC-46, PIPE-18 to PIPE-40, SCI-06 to SCI-32 and SKI-01 to SKI-04: 42 corrected by default and 15 refused, 61 with `reproduce`; the BIDS app [1.2 to 5.3 times faster](docs/benchmarks/sdcflows-estimation.md) than sdcflows at one thread, with 16 to 72 % of the originals' peak memory |
| tedana's t2smap (the T2* and S0 maps of multi-echo fMRI and the echoes' optimal combination) | `larmorx tedana t2smap`, `larmorx-gpl tedana t2smap`, `lx.tedana.t2smap` | replica in `larmorx-gpl` (GNU GPL version 3, converted from tedana's LGPL-2.1 under its section 3), `experimental` (2026-11-08: every option, message, output and failure case of tedana 26.0.3, with numpy's, SciPy's, nibabel's and nilearn's arithmetic; TED-01 to TED-18, TED-31 and TED-46 corrected by default or refused, each with `reproduce`, but TED-06, kept; ANALYZE and MGH inputs since 2026-11-12); clean room, `experimental` (2026-11-12: every option, message, exit status and failure case of `specs/t2smap.md`, TED-01 to TED-18, TED-31 and TED-46 corrected by default or refused, each with `reproduce` (the fitted numbers its own solvers', within §17.3's thresholds), but TED-06, kept; the log-linear fit in closed form, the curve fit a trust-region solver on the echoes' means, deterministic threads: fMRIPrep's curve-fit calls 10 to 15 times tedana's speed at one thread and 19 to 30 at eight, with a quarter of its memory) | replica: [62 of 62](docs/validation/tedana-t2smap-replica.md) compared cases bit-identical to tedana 26.0.3 in both kept library environments (every file, message and exit status): fMRIPrep's 5 multi-echo calls in three of fMRIPrep's runs (also against fMRIPrep's own files), every option, data type and failure; 40 more rejected by both alike; 44 % of tedana's peak memory on fMRIPrep's calls, [3.0 to 4.2 times its speed](docs/benchmarks/tedana-t2smap.md) at 14 threads on fMRIPrep's curve-fit calls; clean room: [124 of 124](docs/validation/tedana-t2smap-original.md) compared cases within `specs/t2smap.md` §17.3's thresholds against tedana 26.0.3 (`reproduce`: exit status, messages and files tedana's) and the replica's default (by default): fMRIPrep's 6 multi-echo calls in three of fMRIPrep's runs, every option, data type, image format and failure, threads; 1 expected divergence (a chaotic curve fit of noise voxels); 25 % of tedana's peak memory |
| Connectome Workbench's wb_command (create-signed-distance-volume, metric-dilate, metric-fill-holes, metric-mask, metric-remove-islands, metric-resample, surface-affine-regression, surface-apply-affine, surface-apply-warpfield, surface-modify-sphere, surface-resample, surface-sphere-project-unproject, volume-to-surface-mapping) | `larmorx workbench wb_command`, `larmorx-gpl workbench wb_command`, `lx.workbench` | replica in `larmorx-gpl` (GNU GPL version 3), `experimental` (2026-12-24: Workbench 2.2.1's command line, help, messages and GIFTI files, NIfTI volumes read and written, and the thirteen commands fMRIPrep runs with every option and failure; WB-01 to WB-24 corrected by default, each with `reproduce`); clean room in `larmorx` (Apache-2.0), `experimental` (2026-12-25: all thirteen commands with every option and failure, `crates/larmorx-workbench`) | [18 of 18](docs/validation/workbench-create-signed-distance-volume.md), [17 of 17](docs/validation/workbench-metric-dilate.md), [10 of 10](docs/validation/workbench-metric-fill-holes.md), [17 of 17](docs/validation/workbench-metric-mask.md), [10 of 10](docs/validation/workbench-metric-remove-islands.md), [14 of 14](docs/validation/workbench-metric-resample.md), [9 of 9](docs/validation/workbench-surface-affine-regression.md), [11 of 11](docs/validation/workbench-surface-apply-affine.md), [6 of 6](docs/validation/workbench-surface-apply-warpfield.md), [9 of 9](docs/validation/workbench-surface-modify-sphere.md), [10 of 10](docs/validation/workbench-surface-resample.md), [13 of 13](docs/validation/workbench-surface-sphere-project-unproject.md) and [21 of 21](docs/validation/workbench-volume-to-surface-mapping.md) groups of command lines: the same exit status, messages and files, byte for byte, with `reproduce`; by default the same, or the defect named; fMRIPrep's calls on three recorded heads and three functional series; the clean room, judged by value: [16 of 16](docs/validation/workbench-create-signed-distance-volume-clean-room.md), [17 of 17](docs/validation/workbench-metric-dilate-clean-room.md), [10 of 10](docs/validation/workbench-metric-fill-holes-clean-room.md), [17 of 17](docs/validation/workbench-metric-mask-clean-room.md), [10 of 10](docs/validation/workbench-metric-remove-islands-clean-room.md), [13 of 13](docs/validation/workbench-metric-resample-clean-room.md), [9 of 9](docs/validation/workbench-surface-affine-regression-clean-room.md), [11 of 11](docs/validation/workbench-surface-apply-affine-clean-room.md), [6 of 6](docs/validation/workbench-surface-apply-warpfield-clean-room.md), [9 of 9](docs/validation/workbench-surface-modify-sphere-clean-room.md), [10 of 10](docs/validation/workbench-surface-resample-clean-room.md), [13 of 13](docs/validation/workbench-surface-sphere-project-unproject-clean-room.md), [20 of 20](docs/validation/workbench-volume-to-surface-mapping-clean-room.md) groups |
| fMRIPrep's confound estimation (CompCor, DVARS, framewise displacement, the motion parameters and RMS deviation, the masks and tissue signals, the confounds table and its JSON; nipype's confounds module and `nipypecli run`; numpy's and SciPy's linear algebra and FFTs under them) | `larmorx nipype run`, `lx.confounds`, `lx.niworkflows`, `lx.nipype.run`, `larmorx.pipelines.larmorprepx.confounds.bold_confounds` | port (fMRIPrep 25.2.7's confounds workflow and interfaces, with 25.2.6's for the step; nipype 1.12.0's `algorithms/confounds.py` and command line; niworkflows 1.15.4's confound interfaces; nitime 0.12.1, nipy 0.6.1, pandas 3.0.6 and 2.2.3; numpy 2.5.4, 2.3.5 and 2.2.6's and SciPy 1.18.1 and 1.15's linear algebra (OpenBLAS's level 1 to 3 kernels, LAPACK 3.12.1's and 3.12.0's SVD and least-squares paths) and single-precision FFTs, in Rust) | [32](docs/validation/confounds-linalg.md) and [12](docs/validation/confounds-linalg-full.md) cases of numpy's and SciPy's linear algebra, [25](docs/validation/confounds-nipype.md) and [3](docs/validation/confounds-nipype-full.md) of nipype's confounds module and command line, [16](docs/validation/confounds-fmriprep.md) of fMRIPrep's and niworkflows' steps and the workflow, every one bit-identical to the originals (every array, file, table cell, header, warning, message and exit status) in numpy 2.5.4, 2.3.5 and fMRIPrep 25.2.6's 2.2.6: fMRIPrep's 36 confounds files of 21 oracle runs column by column and their JSON byte for byte, from LARMORX's workflow run as fMRIPrep ran it; PIPE-41 to PIPE-83, PD-01 to PD-03, NP-09, NP-10 and SCI-41: 29 corrected by default (two undefined conversions clamped) and 12 refused, 41 with `reproduce`; the 26 Python nodes [1.1 to 1.4 times as fast](docs/benchmarks/confounds.md) as fMRIPrep's at one thread and 1.5 to 1.6 at eight on three oracle runs (numpy's SVD and least squares, ported, still slower: a speed item), at most 0.96 of the originals' peak memory |
| 3dTshift (slice timing) | `larmorx afni 3dTshift`, `lx.afni.tshift` | replica and clean room, both in larmorx (the replica with CC BY 4.0's attribution) | replica: [282 of 282](docs/validation/afni-tshift-replica.md) bit-identical; clean room: [282 of 282](docs/validation/afni-tshift.md) compared agree, 180 bit-identical, [2–6× faster](docs/benchmarks/afni-tshift.md) |
| 3dAutomask (brain mask) | `larmorx afni 3dAutomask`, `lx.afni.automask` | replica and clean room, both in larmorx (the replica with CC BY 4.0's attribution) | replica: [101 of 101](docs/validation/afni-automask-replica.md) compared cases that write outputs bit-identical; clean room: [130 cases](docs/validation/afni-automask.md), 92 of 106 compared cases that write outputs bit-identical to AFNI (the other 14: inputs carrying AFNI's own header extension, AFNI-10: the data bit-identical, the header and messages AFNI's for the input without it), fMRIPrep's call on the BOLD reference of every fMRIPrep run included, the data panel's too |
| 3dUnifize (intensity uniformization) | `larmorx afni 3dUnifize`, `lx.afni.unifize` | replica and clean room, both in larmorx (the replica with CC BY 4.0's attribution) | replica: [97 of 97](docs/validation/afni-unifize-replica.md) compared cases that write outputs bit-identical at 1, 2 and 6 threads; clean room: [129 cases](docs/validation/afni-unifize.md), none failing: 44 of 99 compared cases that write outputs bit-identical to AFNI, the other 55 within 1e-5 (at most 8.7e-8 of the largest value) and bit-identical to AFNI run with correctly rounded maths (glibc's `tanhf` in AFNI's squash), fMRIPrep's call in every fMRIPrep run included; 4 to 25 times faster than AFNI (informal timings) |
| 3dvolreg (rigid-body registration of a series) | `larmorx afni 3dvolreg`, `lx.afni.volreg` | replica in larmorx (with CC BY 4.0's attribution; 2026-11-07: every option, message and failure case; AFNI-86 to AFNI-99 corrected or refused by default, AFNI's behaviour with `reproduce` where it is defined); clean room, `experimental` (2026-11-08: every option, message and failure case of `specs/3dvolreg.md`, AFNI-86 to AFNI-99 handled as the replica handles them, each with `reproduce`; built for speed: fMRIPrep's calls 2.8 to 5.2 times AFNI's speed and 1.5 to 1.9 times the replica's on one thread, the same bits at any thread count) | replica: [137 of 137](docs/validation/afni-volreg-replica.md) compared cases that write outputs bit-identical to AFNI 26.3.05 (every file written, the messages, the exit status), fMRIPrep's RobustAverage calls on the BOLD references of six of fMRIPrep's runs and sdcflows' PEPOLAR reference averages on two included (their medians fMRIPrep's own outputs byte for byte); 30 more rejected by both alike; 2.2 to 3.1 times faster than AFNI (informal timings); clean room: [185 of 185](docs/validation/afni-volreg-original.md) compared cases within `specs/3dvolreg.md` §14.3's limits against AFNI 26.3.05, its default within them of the replica's default (exit statuses, messages, files written and headers exact; the numbers that the shear decomposition's ties decide within limits measured from AFNI's own spread under those ties): fMRIPrep's 10 RobustAverage and PEPOLAR calls (their medians at most 0.115 of their limits from fMRIPrep's own outputs), every option, data type, message and failure case; 63 more rejected by both alike; [2.8 to 5.2 times faster than AFNI](docs/benchmarks/afni-volreg.md) on one thread, 9 to 15 times on 14 |
| Head-motion correction (mcflirt) | `larmorx mri hmc`, `larmorx fsl mcflirt`, `lx.mri.hmc` | replica in `larmorx-nc` (FSL Licence, non-commercial); clean room, `experimental` (2026-11-07: the `normcorr` count's running total taking each point's weight as the point is visited, and `leastsquares` as FLIRT's `leastsq`, the spec answers of 2026-11-06) | replica: [205 of 205](docs/validation/fsl-mcflirt-replica.md) compared cases bit-identical to mcflirt as built, FSL 6.0.7.23 (the recorded runs, fMRIPrep's calls in every fMRIPrep run with BOLD runs, the data panel's included, and the edge cases; 32 more rejected by both, alike; [173 of 173](docs/validation/fsl-mcflirt-replica-full.md) in the full comparison against FSL 6.0.7.17), fMRIPrep's own matrices identical; clean room: [compared with FSL's mcflirt](docs/validation/mri-hmc.md): 145 of 145 compared cases within thresholds; [5–16× faster](docs/benchmarks/mri-hmc.md) with threads |
| BET (brain extraction; the skull and scalp surfaces) | `larmorx fsl bet`, `larmorx fsl bet2`, `larmorx fsl betsurf`, `larmorx fsl standard_space_roi`, `larmorx fsl fslroi`, `lx.fsl.bet`, `lx.fsl.betsurf`, `lx.fsl.standard_space_roi`, `lx.fsl.fslroi` | replica in `larmorx-nc` (FSL Licence, non-commercial), with `standard_space_roi` and `fslroi` (since 2026-11-04); clean room (`bet2`, the `bet` script with every variation (`-S`, `-B`, `-A`, `-A2` since 2026-11-05) and `betsurf`; `standard_space_roi` and `fslroi` since 2026-11-05, FSL's standard images found where the user has them or fetched once), `experimental` | replica: [201 of 201](docs/validation/fsl-bet-replica.md) compared cases bit-identical to FSL 6.0.7.23, every file, exit status and message ([129 of 129](docs/validation/fsl-bet-replica-full.md) in the full comparison against FSL 6.0.7.17, the data panel's T1w images included), fMRIPrep's 29 BET calls in every fMRIPrep run with BOLD runs included; 47 more rejected by both, alike; 13 where FSL crashes and `reproduce` fills what it leaves undefined; 1 where FSL's fill reads memory beyond the volume (FSL-43, undefined); `bet -S`, `-B`, `-A`, `-A2`, `standard_space_roi` and `fslroi` in the replica since 2026-11-04 (FSL's standard images shipped in `larmorx-nc`); the clean room's `standard_space_roi` and `fslroi` since 2026-11-05 (every case of the two FSL's bit for bit, the six real heads included), and its `-S`, `-B`, `-A`, `-A2` (`-S` and `-B` FSL's bit for bit on every case but a 3.5-year-old's `-B`, bet2's `-c` on a neurologically stored image; `-A` and `-A2` with betsurf's masks within its thresholds); clean room: [198 of 200](docs/validation/fsl-bet.md) compared cases within thresholds against FSL 6.0.7.23, fMRIPrep's 29 BET calls in every fMRIPrep run with BOLD runs bit-identical; bet2's and bet's brains, masks, outlines, meshes and skulls FSL's bit for bit, the surfaces that rerun after a self-intersecting first pass included; betsurf's profiles decided as FSL's, its masks within its thresholds on 4 of 5 real heads (Dice 0.9907 to 0.9997); [2.5 to 3.6 times faster than FSL on one thread, 6.5 to 13.5 times on 24, betsurf included](docs/benchmarks/fsl-bet.md) |
| FLIRT (affine registration, boundary-based registration; convert_xfm and FLIRT's other programs) | `larmorx fsl flirt`, `larmorx fsl convert_xfm`, `larmorx fsl avscale`, `larmorx fsl img2imgcoord`, `larmorx fsl std2imgcoord`, `larmorx fsl img2stdcoord`, `larmorx fsl rmsdiff`, `larmorx fsl makerot`, `larmorx fsl midtrans`, `larmorx fsl pointflirt`, `larmorx fsl applyxfm4D`, `larmorx fsl pairreg`, `larmorx fsl extracttxt`, `larmorx fsl aff2rigid`, `lx.fsl.flirt`, `lx.fsl.convert_xfm`, `lx.fsl.avscale`, `lx.fsl.img2imgcoord`, `lx.fsl.std2imgcoord`, `lx.fsl.img2stdcoord`, `lx.fsl.rmsdiff`, `lx.fsl.makerot`, `lx.fsl.midtrans`, `lx.fsl.pointflirt`, `lx.fsl.applyxfm4d`, `lx.fsl.pairreg`, `lx.fsl.extracttxt`, `lx.fsl.aff2rigid` | replica of every program in `larmorx-nc` (FSL Licence, non-commercial), `experimental` (parts 1 to 3); clean room of every program, `experimental` (parts 1 and 2: `flirt` with `-debug` and every verbose level, `convert_xfm`, avscale, the coordinate programs, rmsdiff, makerot, midtrans, pointflirt, applyxfm4D and the scripts pairreg, extracttxt, aff2rigid; 2026-11-05: the spec answers of 2026-11-03, FSL-204 and FSL-241 refused in both modes, NaN centres run as FSL runs them with `reproduce`; 2026-11-07: the weighted `normcorr`'s count per point, the spec answer of 2026-11-06; fMRIPrep's BBR call 12 to 14 times FSL's speed on 14 threads); both: every program and script of fsl-flirt but `-warp`, `flirt_average` and `epi_reg` (`standard_space_roi`: the replica's since 2026-11-04, the clean room's since 2026-11-05, its cases in BET's records) | replica: [211 of 211](docs/validation/fsl-flirt-replica.md) compared cases bit-identical to FSL 6.0.7.23 (matrices, images, printed results, exit status and messages): fMRIPrep's boundary-based calls in three of fMRIPrep's runs (their matrices also identical as text to fMRIPrep's own), every cost function, the search options, every shipped schedule and every schedule command (`alignpaxes`, any parameter-subset mask), `-anglerep quaternion`, `-debug`, `-applyxfm` 3D and 4D with every interpolation and data type, BBR with its types, coordinates and a field map, avscale, the coordinate programs, rmsdiff, makerot, midtrans, pointflirt, applyxfm4D in every data type and interpolation, pairreg, extracttxt and aff2rigid; 87 more rejected by both, alike; 7 where FLIRT crashes or never finishes (FSL-71, FSL-72, FSL-75, FSL-93); clean room: [239 of 240](docs/validation/fsl-flirt.md) compared cases within thresholds against FSL 6.0.7.23 (fMRIPrep's three boundary-based calls within 0.012 mm at the 95th percentile of the brain with `reproduce` (glibc's maths functions, as FSL is built), `-applyxfm` FSL's images bit for bit with trilinear and nearest neighbour, applyxfm4D's spline FSL's values, the other programs' printed results and files FSL's, every verbose level and `-debug`, the schedules' and the command line's messages FSL's), 89 more rejected by both alike, 10 where FLIRT crashes or never finishes, or writes results the spec cannot define (FSL-241, refused); the 1 it misses is in its record (the weighted `woods` registration, whose path parts at its cost's last bits; since 2026-11-05 the search orders its starting points of equal cost as FSL does, with libstdc++'s `std::sort`; since 2026-11-07 the weighted `normcorr`'s count takes each point's weight as the point is visited, its matrix FSL's as text) |
| FAST (tissue segmentation: classes, partial volumes, bias field) | `larmorx fsl fast`, `lx.fsl.fast` | replica in `larmorx-nc` (FSL Licence, non-commercial), `experimental`; clean room, `experimental` (2026-11-03: every option, message and failure case, one channel or any number of them, FSL's tissue priors registered by FLIRT's clean room in the same process; 2026-11-05: the spec answers of 2026-11-03, FSL-202 and FSL-203 in both modes, standard output as FAST buffers it at an abort; fMRIPrep's call 9 to 11 times FSL's speed on one thread, 47 to 67 times on 14, the same bits at any thread count) | replica: [59 of 59](docs/validation/fsl-fast-replica.md) compared cases bit-identical to FSL 6.0.7.23 (every image written, the printed messages, the exit status): fMRIPrep's call in 3 of its runs (an adult, a 3.5-year-old, a glioma), every option, one to eight channels, FSL's tissue priors registered by FLIRT's replica, the image types, 2D images; 27 more rejected by both alike; 1 where FSL reads and writes past the smaller of channels of different sizes (FSL-104, refused); clean room: [64 of 65](docs/validation/fsl-fast.md) compared cases within thresholds against FSL 6.0.7.23 (fMRIPrep's call in 3 of its runs and every single-channel case FSL's values bit for bit with `reproduce` (glibc's maths functions, as FSL is built), two to eight channels FSL's segmentations with their partial volumes FSL's or within 1.3e-7 on average; its default held to the replica's default, bit for bit with glibc's functions on every single-channel case), 35 more rejected by both alike, 2 expected divergences (FSL-104, refused; two channels' defaults that both correct FSL-98's cycle, the correctly rounded functions' band); the 1 it misses is in its record (five channels with nearly singular covariances, decided by the matrix arithmetic's last bits) |
| topup and applytopup (the susceptibility field from reversed phase encodings, and its correction) | `larmorx fsl topup`, `larmorx fsl applytopup`, `lx.fsl.topup`, `lx.fsl.applytopup` | replica in `larmorx-nc` (FSL Licence, non-commercial), `experimental` (2026-11-03: the same programs, options and methods; 2026-11-06: FSL-273, applytopup's Jacobian with a field of other voxel sizes, corrected by default); clean room, `experimental` (2026-11-03: every option, message and failure case of both programs, applytopup's undocumented vb2D, vb3D and vb4D included; 2026-11-04: the spec answers of 2026-11-03, FSL-133, FSL-134, FSL-145 and FSL-201 reproduced with `reproduce`; 2026-11-05: the scaled conjugate gradients' `--miter` count, FSL-242 corrected by default; 2026-11-07: FSL-273 with a coefficient field corrected by default (the Jacobian of the displacement applied), FSL's scales with `reproduce`; fMRIPrep's call 10 to 12 times FSL's speed on one thread, 39 to 41 times on 14, the same bits at any thread count) | replica: [107 of 107](docs/validation/fsl-topup-replica.md) compared cases bit-identical to FSL 6.0.7.23 (every file written, the printed messages, the exit status): fMRIPrep's call in 2 of its runs, every option, FSL's configurations, applytopup's five methods; 67 more rejected by both alike; 3 refused where FSL needs more memory than any machine holds (a negative --warpres, FSL-124) or reads a field on another grid past its lines (FSL-134); clean room: [106 of 106](docs/validation/fsl-topup.md) compared cases within thresholds against FSL 6.0.7.23 (fMRIPrep's call in 2 of its runs: ds001600 within FSL's own thread band in every metric, ds005040 in every one but the field's correlation, 0.999958 against FSL's own 0.999966), 67 more rejected by both alike, 14 expected divergences, each with its reason (estimated movements that do not converge, where FSL-201's forward differences make FSL's own path depend on its inputs' last bits, FSL's measured spread beside the clean room's; FSL-143's diverging iterations, reproduced; vb2D's transients; FSL-126; inputs refused for FSL-124 and FSL-134) |
| fslmaths (image arithmetic, thresholds, filters, reductions, statistics, TFCE) | `larmorx fsl fslmaths`, `lx.fsl.fslmaths`, `lx.fsl.smooth`, `lx.fsl.threshold` | replica in `larmorx-nc` (FSL Licence, non-commercial), `experimental` (2026-11-03: every operation, option, data type, message and failure case); clean room, `experimental` (2026-11-04: every operation, option, data type, message and failure case, FSL-191 to FSL-193 found by its black-box runs; 1.8 to 28 times FSL's speed on one thread, up to 268 times on 14, the same bits at any thread count) | replica: [360 of 360](docs/validation/fsl-maths-replica.md) compared cases bit-identical to FSL 6.0.7.23 (every file written, the printed messages, the exit status): fMRIPrep's 18 calls (combine_masks in three of fMRIPrep's runs, the goodvoxels mask's fourteen), every operation in every data type; 61 more rejected by both alike; 1 one unit in the last place where FSL's glibc 2.35 is not correctly rounded and the replica is (GLIBC-07: `-dt double -tan`; glibc's `sin`, `cos` and the FFT's `sincos` are the replica's `reproduce` bits since 2026-11-04); clean room: [386 of 386](docs/validation/fsl-maths.md) compared cases within thresholds against FSL 6.0.7.23, 370 of them FSL's values in every file (fMRIPrep's 18 calls included; the others: FSL's FFT path, `-subsamp2` under the floating types, the last bits of Φ, the eigenvectors' signs, GLIBC-07), 63 more rejected by both alike, 5 expected divergences (FSL's FFT convolution against the clean room's direct sum, `-subsamp2offc`'s means) |
| fslstats (image statistics: means, extremes, percentiles, histograms, per volume and label, JSON) | `larmorx fsl fslstats`, `lx.fsl.fslstats`, `lx.fsl.image_mean`, `lx.fsl.image_std` | replica in `larmorx-nc` (FSL Licence, non-commercial), `experimental` (2026-11-03: every option, `-t`, `-K` and `-json`, every message and failure case; BET's replica runs it); clean room, `experimental` (2026-11-04: every option, `-t`, `-K` and `-json`, every message and failure case) | replica: [172 of 172](docs/validation/fsl-stats-replica.md) compared cases printing FSL 6.0.7.23's text byte for byte (with its messages and exit status): fMRIPrep's 4 goodvoxels calls, BET's call, FSL's own tests, every option; 36 more rejected by both alike; clean room: [126 of 126](docs/validation/fsl-stats.md) compared cases within thresholds against FSL 6.0.7.23, 125 of them FSL's numbers (fMRIPrep's 4 goodvoxels calls included; BET's call within 6e-8 relative), 36 more rejected by both alike |
| prelude (phase unwrapping of field maps' phase differences and complex images) | `larmorx fsl prelude`, `larmorx-nc fsl prelude`, `lx.fsl.prelude` | replica in `larmorx-nc` (FSL Licence, non-commercial), `experimental` (2026-11-06: every option, message and failure case, FSL-261 to FSL-272 corrected by default or refused, each with `reproduce`); clean room, `experimental` (2026-11-06: every option, message and failure case of `specs/prelude.md`, FSL-261 to FSL-272 corrected by default or refused, each with `reproduce`; the regions merged through an indexed heap and a weighted union-find: fMRIPrep's two large calls 97 and 211 times FSL's speed and 2.5 to 2.8 times the replica's on one thread, the same bits at any thread count) | replica: [68 of 68](docs/validation/fsl-prelude-replica.md) compared cases bit-identical to FSL 6.0.7.23 (every file written, the printed messages, the exit status): fMRIPrep's 7 calls in four of fMRIPrep's runs, the data panel's two other phase-difference maps, every option, complex and phase-and-magnitude inputs, series, NaN values (in a complex128 image's case, FSL-265, the values FSL takes from memory it never wrote are reported, not compared); 20 more rejected by both alike; clean room: [138 of 138](docs/validation/fsl-prelude.md) compared cases within thresholds against FSL 6.0.7.23 (with `reproduce` every file bit-identical to FSL's; by default bit-identical to the replica's but the phases of complex images, GLIBC-07, which keep FSL's whole turns): the replica suite's cases with the clean room standing in, fMRIPrep's 7 calls (also against fMRIPrep's own outputs), every option, image type, NaN input, failure and output type; 28 more rejected by both alike |
| FreeSurfer's mri_ca_register (the nonlinear registration to a labelled atlas, from which recon-all labels the subcortical structures) | `larmorx freesurfer mri_ca_register`, `lx.freesurfer.mri_ca_register` | clean room, `experimental` (2026-12-22, its other options 2026-12-27: recon-all's calls, the longitudinal one included, atlases of several images and every option but `-bigventricles` and `-align` without `-no-re-init`, with every message, exit status and failure case; written from one specification of the whole program and black-box runs, judged on its outputs against FreeSurfer's own spread; FS-271, FS-280, FS-1483, FS-1486 and FS-2320 to FS-2328 corrected by default); the replica will be in `larmorx-freesurfer` | [120 of 120](docs/validation/freesurfer-mri-ca-register-clean-room.md) compared cases pass, 33 more are expected divergences: on six heads with seven versions of each, its morphs and the labels made from them are within FreeSurfer's own spread (how far FreeSurfer's move when the head's voxels change by one unit), by the rule decided before the trial; the same bytes at any thread count; FreeSurfer's peak memory |
| FreeSurfer's mri_em_register (the affine registration to a labelled atlas, which recon-all's skull stripping and subcortical steps start from) | `larmorx freesurfer mri_em_register`, `lx.freesurfer.mri_em_register` | clean room, `experimental` (2026-12-24: every option of the program, with its files, messages, exit statuses and failure cases; written from the specification of the whole program and that of its options; FreeSurfer's crashes and the results its defects change are corrected by default, FS-333 to FS-337 and FS-1374 to FS-1488 among them); the replica will be in `larmorx-freesurfer` | [229 of 229](docs/validation/freesurfer-mri-em-register-clean-room.md) compared cases pass, 56 more are expected divergences: FreeSurfer's transform to the last digit of the file on six heads with seven versions of each, for both of recon-all's calls, and its transform, log, output and every other file on 185 command lines that take every option; the same at any thread count |
| FreeSurfer's mri_ca_label (every voxel of a head labelled with its brain structure, recon-all's subcortical labels) | `larmorx freesurfer mri_ca_label`, `lx.freesurfer.mri_ca_label` | clean room, `experimental` (2026-12-25: every option, message, exit status and failure case of `specs/mri_ca_label.md`, atlases of several images included; written from one specification of the whole program; its page lists the defects corrected by default); the replica will be in `larmorx-freesurfer` | [220 of 220](docs/validation/freesurfer-mri-ca-label-clean-room.md) compared cases pass, 92 more are expected divergences: FreeSurfer's labels voxel for voxel on six heads with four versions of each, after every step of the method, with thirteen other morphs of each head, with its options on real heads changed by a seed, and on a small atlas; FreeSurfer's own labels change in one labelled voxel of a hundred when it visits the voxels in another order |
| FreeSurfer's mri_ca_normalize (a head's brightness evened with an atlas, recon-all's norm.mgz) | `larmorx freesurfer mri_ca_normalize`, `lx.freesurfer.mri_ca_normalize` | clean room, `experimental` (2026-12-24: every option, message, exit status and failure case of `specs/mri_ca_normalize.md`; written from one specification of the whole program; FS-338, FS-1461, FS-1465 to FS-1477 and FS-587 corrected by default); the replica will be in `larmorx-freesurfer` | [202 of 202](docs/validation/freesurfer-mri-ca-normalize-clean-room.md) compared cases pass, 14 more are expected divergences (FreeSurfer's result is what its memory held): recon-all's normalised head and control points voxel for voxel on six heads, its output line by line, every option on small heads and on real heads changed by a seed |
| FreeSurfer's mris_ca_label (every vertex of a cortical surface given its region, recon-all's three parcellations) | `larmorx freesurfer mris_ca_label`, `lx.freesurfer.mris_ca_label` | clean room, `experimental` (2026-12-25: every option, message, exit status and failure case of `specs/mris_ca_label.md`; written from one specification of the whole program; FS-1681 to FS-1689, FS-1691 to FS-1697 and FS-978 corrected by default); the replica is in `larmorx-freesurfer` | [55 of 55](docs/validation/freesurfer-mris-ca-label-clean-room.md) compared cases pass, 116 more are expected divergences (a defect of FreeSurfer's corrected): recon-all's 36 annotations of six heads vertex for vertex, its output line by line, other atlases and options on heads changed by a seed, every option and failure on a small surface, sixty atlases drawn at random |
| FreeSurfer's talairach_avi (the affine transform to MNI305, recon-all's Talairach step) | `larmorx freesurfer talairach_avi`, `lx.freesurfer.talairach_avi` | clean room only, `experimental` (2026-12-22: every option, message, exit status and failure case of `specs/freesurfer-talairach.md`; no replica: Washington University's 4dfp tools, which FreeSurfer's program runs, forbid reproducing their source; FreeSurfer's atlas downloaded once and checked; FS-1730 to FS-1732 and FS-1736 to FS-1739 corrected by default) | [25 of 25](docs/validation/freesurfer-talairach.md) compared cases within the limits decided before it was written, 10 more rejected by both alike, 8 expected divergences: 0.004 to 0.009 mm from FreeSurfer's transform on average over the brain on six heads (FreeSurfer's own change when the input's voxels move by one unit: 0.007 to 0.012 mm); 11 times less processor time at one thread, 59 % of FreeSurfer's peak memory |
| FreeSurfer's getfullpath and fs_temp_file (the file names its scripts ask for) | `larmorx freesurfer getfullpath`, `larmorx freesurfer fs_temp_file`, `lx.freesurfer.getfullpath`, `lx.freesurfer.fs_temp_file` | clean rooms, `experimental` (2026-12-22: every option, message, exit status and failure case of `specs/getfullpath.md` and `specs/fs_temp_file.md`; the replicas in `larmorx-freesurfer`, not released yet; FS-1171 and FS-1173 to FS-1176 corrected by default) | [140 of 140](docs/validation/freesurfer-file-names.md) cases, 6,777 calls of FreeSurfer's programs: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named |
| FreeSurfer's mri_info (what a volume's header says) | `larmorx freesurfer mri_info`, `lx.freesurfer.mri_info` | clean room, `experimental` (2026-12-22: every option, message, exit status and failure case of `specs/mri_info.md` on MGH, MGZ, NIfTI, ANALYZE, bshort, bfloat and COR volumes and GCA morphs; the other formats as the library's readers come; the replica in `larmorx-freesurfer`, not released yet; FS-1146 to FS-1153 corrected by default) | [33 of 33](docs/validation/freesurfer-mri-info.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's calls as in its own logs on 18 recordings |
| FreeSurfer's lta_convert (a transform from one program's file to another's) | `larmorx freesurfer lta_convert`, `lx.freesurfer.lta_convert` | clean room, `experimental` (2026-12-22: every option, format, message, exit status and failure case of `specs/lta_convert.md`; volumes in MGH, MGZ and NIfTI; the replica in `larmorx-freesurfer`, not released yet; FS-1159 to FS-1170 corrected by default) | [31 of 31](docs/validation/freesurfer-lta-convert.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's and fMRIPrep's calls on 18 recordings |
| FreeSurfer's mri_add_xform_to_header (a transform's name in a volume's header) | `larmorx freesurfer mri_add_xform_to_header`, `lx.freesurfer.mri_add_xform_to_header` | clean room, `experimental` (2026-12-22: every option, message, exit status and failure case of `specs/mri_add_xform_to_header.md`, but folders of COR slices as the input, which wait for the library's reader; the replica in `larmorx-freesurfer`, not released yet; FS-1154 to FS-1158 corrected by default) | [26 of 26](docs/validation/freesurfer-add-xform.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's two calls on 18 recordings |
| FreeSurfer's mri_make_uchar (a volume as bytes, white matter near 110) | `larmorx freesurfer mri_make_uchar`, `lx.freesurfer.mri_make_uchar` | clean room, `experimental` (2026-12-22: every option, message, exit status and failure case of `specs/mri_make_uchar.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1127 to FS-1131 corrected by default) | [25 of 25](docs/validation/freesurfer-make-uchar.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; `mri_nu_correct.mni`'s call on 18 recordings |
| FreeSurfer's mri_nu_correct.mni (a head without its slow variation of intensity) | `larmorx freesurfer mri_nu_correct.mni`, `lx.freesurfer.mri_nu_correct_mni` | clean room, `experimental` (2026-12-25: every option, message, exit status and failure case of `specs/mri_nu_correct.mni.md`; without `--ants-n4` it runs MNI's own `nu_correct`, which FreeSurfer 8.2.0 does not bring; the replica in `larmorx-freesurfer`, not released yet; FS-1343, FS-1344 and FS-2233 corrected by default) | [21 of 21](docs/validation/freesurfer-mri-nu-correct-clean-room.md) cases: the same exit status, output, messages, log and files with `reproduce`; by default the same, or the defect named; recon-all's calls on the recorded heads |
| FreeSurfer's mri_mask (a volume masked, or cropped to a mask) | `larmorx freesurfer mri_mask`, `lx.freesurfer.mri_mask` | clean room, `experimental` (2026-12-22: every option, message, exit status and failure case of `specs/mri_mask.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1132 to FS-1135 corrected by default) | [30 of 30](docs/validation/freesurfer-mask.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's calls on 18 recordings |
| FreeSurfer's AntsN4BiasFieldCorrectionFs (a volume without its slow variation of intensity) | `larmorx freesurfer AntsN4BiasFieldCorrectionFs`, `lx.freesurfer.ants_n4_bias_field_correction_fs` | clean room, `experimental` (2026-12-22: every option, message, exit status and failure case of `specs/AntsN4BiasFieldCorrectionFs.md`, around larmorx's own N4 filter; the replica in `larmorx-freesurfer`, not released yet; FS-1328 to FS-1331 corrected by default) | [16 of 16](docs/validation/freesurfer-ants-n4.md) cases: with `reproduce` the same exit status, output, messages (ITK's too) and files; by default the same, the defect named, or the C library's last bits (at most 1 of 255 in a head); recon-all's call on six heads |
| FreeSurfer's AntsDenoiseImageFs (a volume denoised) | `larmorx freesurfer AntsDenoiseImageFs`, `lx.freesurfer.ants_denoise_image_fs` | clean room, `experimental` (2026-12-22: every option, message, exit status and failure case of `specs/AntsDenoiseImageFs.md`, around larmorx's own filter; the replica in `larmorx-freesurfer`, not released yet; FS-1330, FS-1333, FS-1334 corrected by default) | [11 of 11](docs/validation/freesurfer-ants-denoise.md) cases: with `reproduce` the same exit status, output, messages and files; by default the same, the defect named, or the C library's last bits; recon-all's call on six heads the same in both modes |
| FreeSurfer's mri_binarize (a volume as a mask) | `larmorx freesurfer mri_binarize`, `lx.freesurfer.mri_binarize` | clean room, `experimental` (2026-12-22: every option, message, exit status and failure case of `specs/mri_binarize.md`; the replica in `larmorx-freesurfer`, not released yet; FS-982, FS-983 and FS-1019 to FS-1027 corrected by default) | [20 of 20](docs/validation/freesurfer-binarize.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; the calls of recon-all's scripts on six heads |
| FreeSurfer's mri_pretess (a segmentation whose voxels are joined by faces) | `larmorx freesurfer mri_pretess`, `lx.freesurfer.mri_pretess` | clean room, `experimental` (2026-12-22: every option, message, exit status and failure case of `specs/mri_pretess.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1281, FS-1282, FS-1285 corrected by default) | [19 of 19](docs/validation/freesurfer-pretess.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's three calls on 12 recordings |
| FreeSurfer's mris_inflate (a cortical surface inflated, and its sulcal depth) | `larmorx freesurfer mris_inflate`, `lx.freesurfer.mris_inflate` | clean room, `experimental` (2026-12-23: every option, message, exit status and failure case of `specs/mris_inflate.md` but the snapshots of the exploding form; the replica in `larmorx-freesurfer`, not released yet; FS-1303, FS-1305, FS-1307, FS-1308, FS-1310, FS-1883 corrected by default) | [32 of 32](docs/validation/freesurfer-inflate.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's four calls on the recorded heads, every coordinate and depth |
| FreeSurfer's mris_autodet_gwstats, clean room (the intensities of gray and white matter between which the surfaces are placed) | `larmorx freesurfer mris_autodet_gwstats` | clean room, `experimental` (2026-12-25: every option, message, exit status and failure case of `specs/mris_autodet_gwstats.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1600 to FS-1603 corrected by default) | [23 of 23](docs/validation/freesurfer-gwstats.md) cases: the same exit status, output, messages and file with `reproduce`; by default the same, or the defect named; recon-all's two calls on the recorded heads, every byte of the file and every line |
| FreeSurfer's mris_curvature, clean room (how a surface bends at every vertex: its Gaussian and mean curvature) | `larmorx freesurfer mris_curvature` | clean room, `experimental` (2026-12-26: every option of `specs/mris_curvature.md`, patches, maps on the sphere and the `-curvs` volumes included; recon-all's two calls to the last bit; the replica in `larmorx-freesurfer`, not released yet; FS-1604 to FS-1608, FS-2260 and FS-2261 corrected by default) | [31 of 31](docs/validation/freesurfer-curvature.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's four calls on the recorded heads, every byte of the maps and every line |
| FreeSurfer's mri_tessellate, mris_extract_main_component, mris_euler_number and mris_defects_pointset, clean rooms (the cortex's first surface cut out of a volume, its largest part kept, its holes counted, its defects as points) | `larmorx freesurfer mri_tessellate`, `larmorx freesurfer mris_extract_main_component`, `larmorx freesurfer mris_euler_number`, `larmorx freesurfer mris_defects_pointset` | clean room, `experimental` (2026-12-27: every option, format, message and failure case of the four programs' texts in `specs/`; the replicas in `larmorx-freesurfer`, not released yet; FS-1337 to FS-1340, FS-1395 to FS-1400, FS-1516 to FS-1519 and FS-2401 corrected by default) | [35 of 35](docs/validation/freesurfer-first-surface.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's calls on the recorded heads, every byte of the files but their dates |
| FreeSurfer's mris_anatomical_stats, clean room (the cortex measured region by region: vertices, area, volume, thickness, curvatures) | `larmorx freesurfer mris_anatomical_stats` | clean room, `experimental` (2026-12-27: every option, message, exit status and failure case of `specs/mris_anatomical_stats.md`, the brain's volumes of a subject without its cache too; the replica in `larmorx-freesurfer`, not released yet; FS-312, FS-355 and FS-1635 to FS-1642 corrected by default) | [44 of 44](docs/validation/freesurfer-anatomical-stats.md) cases: the same exit status, output, messages and files with `reproduce`, but for the times; by default the same, or the defect named; recon-all's calls on the recorded heads, every line of the tables but those of the time, the machine and the folder |
| FreeSurfer's mris_fix_topology, clean room (a surface of the cortex without holes and handles) | `larmorx freesurfer mris_fix_topology` | clean room, `experimental` (2026-12-27: every search, option, message, file and failure case of `specs/mris_fix_topology.md`; not there: the counts of FreeSurfer's own data structure, `FREESURFER_intersectDefectEdges_stats`; `-diag`, `-diagonly` and `-v` from the specification alone; the replica in `larmorx-freesurfer`, not released yet; FS-1756, FS-2206, FS-2208 and FS-2209 corrected by default) | [22 of 22](docs/validation/freesurfer-fix-topology.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's call on the recorded hemispheres, every vertex and face of the corrected surface |
| FreeSurfer's mris_topo_fixer, clean room (handles and holes cut open along loops of the surface's own faces) | `larmorx freesurfer mris_topo_fixer` | clean room, `experimental` (2026-12-28: every option, message and failure case of `specs/mris_topo_fixer.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1541, FS-1543, FS-1545, FS-1547, FS-1548 corrected by default) | [10 of 10](docs/validation/freesurfer-topo-fixer.md) cases: on made subjects the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; on three hemispheres of recorded heads the same faces, the vertices within two last digits |
| FreeSurfer's mris_remove_intersection, clean room (the faces of a surface that cut each other drawn apart) | `larmorx freesurfer mris_remove_intersection` | clean room, `experimental` (2026-12-28: every option, format, message and failure case of `specs/mris_remove_intersection.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1509 to FS-1515 corrected by default) | [29 of 29](docs/validation/freesurfer-remove-intersection.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's calls on the recorded heads, every byte of the surface but its date |
| FreeSurfer's mris_smooth, clean room (a surface's vertices averaged with their neighbours, with the curvature and area of what comes out) | `larmorx freesurfer mris_smooth` | clean room, `experimental` (2026-12-25: every option, message, exit status and failure case of `specs/mris_smooth.md`, but the lines about a vertex of `-v`; `-w`'s snapshots from the specification alone; the replica in `larmorx-freesurfer`, not released yet; FS-1136 to FS-1139 and FS-1884 corrected by default) | [24 of 24](docs/validation/freesurfer-smooth.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's four calls on the recorded heads, every byte of the surfaces but their dates and every line |
| FreeSurfer's mris_register (a cortical surface's sphere laid on the average brain's folds) | `larmorx freesurfer mris_register` | clean room, `experimental` (2026-12-25: recon-all's call on a way of its own, as near to FreeSurfer's registered spheres as FreeSurfer's own runs are to each other when a last bit of the input changes (84 runs, every condition of the judged trial), 7 to 46 s on one thread; with `reproduce` and for every other option operation by operation, FreeSurfer's own numbers; `-w`'s log and files from the specification alone; the replica in `larmorx-freesurfer`, not released yet; FS-1581 to FS-1590, FS-1752, FS-1760 to FS-1766, FS-1768, FS-2020 to FS-2022, FS-2197, FS-2335 to FS-2339 corrected by default) | [69 of 69](docs/validation/freesurfer-register.md) cases: every option it has with the same exit status, output (every energy), messages and sphere with `reproduce`, by default the same or the defect named; recon-all's call on the recorded heads bit for bit with `reproduce`, and near by default |
| FreeSurfer's mris_sphere (a cortical surface spread over a sphere) | `larmorx freesurfer mris_sphere` | clean room, `experimental` (2026-12-24: recon-all's two calls on a way of its own, as near to FreeSurfer's spheres as FreeSurfer's seeds are to each other; every other option operation by operation, FreeSurfer's own numbers; the replica in `larmorx-freesurfer`, not released yet; FS-1531 to FS-1540, FS-1751, FS-1882, FS-2197 corrected by default) | [76 of 76](docs/validation/freesurfer-sphere.md) cases: every option with the same exit status, output (every energy), messages and sphere with `reproduce`, by default the same or the defect named; recon-all's calls on the recorded heads bit for bit operation by operation, and near on the fast way |
| FreeSurfer's mris_place_surface, clean room (the white and pial surfaces placed on the image's edges, and their curvature, area and thickness maps) | `larmorx freesurfer mris_place_surface` | clean room, `experimental` (2026-12-25: every option, message, exit status and failure case of `specs/mris_place_surface.md`, without FreeSurfer's lines about a single vertex (`--debug-vertex`); recon-all's calls, version 8's stream, a T2 or a FLAIR volume and the longitudinal, lesion and high-myelin options among them; the replica in `larmorx-freesurfer`, not released yet) | [43 of 43](docs/validation/freesurfer-place.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's calls on the recorded heads, every coordinate, value and line |
| FreeSurfer's mri_edit_wm_with_aseg (the white matter edited by the subcortical labels) | `larmorx freesurfer mri_edit_wm_with_aseg`, `lx.freesurfer.mri_edit_wm_with_aseg` | clean room, `experimental` (2026-12-23: every option, message, exit status and failure case of `specs/mri_edit_wm_with_aseg.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1237 to FS-1240 corrected by default) | [20 of 20](docs/validation/freesurfer-edit-wm.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's calls on 12 recordings |
| FreeSurfer's mris_calc (arithmetic on volumes and curvature files) | `larmorx freesurfer mris_calc`, `lx.freesurfer.mris_calc` | clean room, `experimental` (2026-12-23: every option, action, message, exit status and failure case of `specs/mris_calc.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1119 to FS-1126 corrected by default) | [22 of 22](docs/validation/freesurfer-calc.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, the defect named, or the C library's last bit (GLIBC-07); the scripts' calls on 12 recordings |
| FreeSurfer's mri_segstats (the volumes of a segmentation's labels, an image's statistics within them) | `larmorx freesurfer mri_segstats`, `lx.freesurfer.mri_segstats` | clean room, `experimental` (2026-12-23: every option, message, exit status and failure case of `specs/mri_segstats.md` but `--annot`, `--slabel`, `--ctab-gca` and the brain's volumes without the subject's cache; the replica in `larmorx-freesurfer`, not released yet; FS-1101 to FS-1118 and FS-1741 corrected by default) | [27 of 27](docs/validation/freesurfer-segstats.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's `aseg.stats`, `wmparc.stats` and `vsinus.stats` of 12 recordings: every digit |
| FreeSurfer's mri_concat (volumes' frames in one, and what is made of each voxel's frames) | `larmorx freesurfer mri_concat`, `lx.freesurfer.mri_concat` | clean room, `experimental` (2026-12-23: every option, message, exit status and failure case of `specs/mri_concat.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1194 to FS-1200, FS-1241 to FS-1248 and FS-1742 corrected by default) | [12 of 12](docs/validation/freesurfer-concat.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; volumes of 3 recorded heads |
| FreeSurfer's mris_place_surface (the white and pial surfaces placed on the image's edges, and their curvature, area and thickness maps) | `larmorx-freesurfer freesurfer mris_place_surface` | replica in `larmorx-freesurfer`, `experimental` (2026-12-23: every option, message, exit status and failure case; recon-all's calls and its `-T2pial` and `-FLAIRpial`, which fMRIPrep asks for when a head has a T2w or FLAIR image; the defects its other options reach corrected by default, with their switches); the clean room later | [674 of 674](docs/validation/freesurfer-mris-place-surface.md) compared cases are FreeSurfer's to the last bit: every recorded call of recon-all on six heads in both streams, and on a seventh given its T2w image (`-T2pial`), with `reproduce` and by default, at one and four threads, every option on a small head, eight calls recon-all does not make on a real one |
| FreeSurfer's mri_normalize (a head whose white matter lies around 110 everywhere) | `larmorx freesurfer mri_normalize`, `lx.freesurfer.mri_normalize` | clean room, `experimental` (2026-12-23: every option, message, exit status and failure case of `specs/mri_normalize.md`, a T2-weighted image with the white surfaces among them; the replica in `larmorx-freesurfer`, not released yet; FS-590 to FS-600 and FS-1014 to FS-1017 corrected by default) | [28 of 28](docs/validation/freesurfer-normalize.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's `T1.mgz` and `brain.mgz` of 12 recordings: every byte |
| FreeSurfer's mri_segment (the white matter of a normalised head) | `larmorx freesurfer mri_segment`, `lx.freesurfer.mri_segment` | clean room, `experimental` (2026-12-23: every option, message, exit status and failure case of `specs/mri_segment.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1216 to FS-1231 corrected by default) | [22 of 22](docs/validation/freesurfer-segment.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's `wm.seg.mgz` of 12 recordings: every byte |
| FreeSurfer's mri_segreg (a volume registered by the contrast across the white surface) | `larmorx freesurfer mri_segreg`, `lx.freesurfer.mri_segreg` | clean room, `experimental` (2026-12-25: every option, message, exit status and failure case of `specs/mri_segreg.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1925 to FS-1939, FS-2024, FS-2050 to FS-2053, FS-2350 and FS-2351 corrected by default) | [14 of 14](docs/validation/freesurfer-segreg.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; `bbregister`'s calls on five real heads: every file and line |
| FreeSurfer's bbregister (a volume registered to a subject by its white surface) | `larmorx freesurfer bbregister`, `lx.freesurfer.bbregister` | clean room, `experimental` (2026-12-25: every option, message, exit status and failure case of `specs/bbregister.md` but the first registrations by `mri_robust_register`, FSL's and SPM's programs; the replica in `larmorx-freesurfer`, not released yet; FS-1274, FS-2023, FS-2054 to FS-2056 and FS-2352, and the defects of the programs it runs) | [14 of 14](docs/validation/freesurfer-bbr.md) cases: the same exit status, output, log and files with `reproduce`; by default the same, or the defect named; fMRIPrep's and sMRIPrep's calls on five real heads: every file and line |
| FreeSurfer's mri_label2vol (labels, an annotation or a segmentation on a volume's grid) | `larmorx freesurfer mri_label2vol`, `lx.freesurfer.mri_label2vol` | clean room, `experimental` (2026-12-27: every option, message, exit status and failure case of `specs/mri_label2vol.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1249 to FS-1273) | [16 of 16](docs/validation/freesurfer-label2vol.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; on three real heads the parcellated segmentation on a functional image's grid, a parcellation along the normals, the ribbon filled and recon-all's own calls: every file and line |
| FreeSurfer's mri_surf2surf (values of one surface on another's vertices) | `larmorx freesurfer mri_surf2surf`, `lx.freesurfer.mri_surf2surf` | clean room, `experimental` (2026-12-27: every option, message, exit status and failure case of `specs/mri_surf2surf.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1911 to FS-1924 and FS-2366 to FS-2372) | [15 of 15](docs/validation/freesurfer-surf2surf.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; on three real heads and `fsaverage` the thickness and the areas mapped, a parcellation, a surface moved, `recon-all -qcache`'s smoothing: every file and line |
| FreeSurfer's mri_vol2surf (a volume read at the vertices of a surface) | `larmorx freesurfer mri_vol2surf`, `lx.freesurfer.mri_vol2surf` | clean room, `experimental` (2026-12-25: every option, message, exit status and failure case of `specs/mri_vol2surf.md`, its programs of their own among them; the replica in `larmorx-freesurfer`, not released yet; FS-1978 to FS-1994 and FS-2355 to FS-2365) | [14 of 14](docs/validation/freesurfer-vol2surf.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; fMRIPrep's calls (a whole functional series among them) and `pctsurfcon`'s on three real heads: every file and line |
| FreeSurfer's tkregister2_cmdl (a registration read, made or turned into another form) | `larmorx freesurfer tkregister2_cmdl`, `lx.freesurfer.tkregister2_cmdl` | clean room, `experimental` (2026-12-25: every option, message, exit status and failure case of `specs/tkregister2_cmdl.md`; the replica in `larmorx-nc-tkregister2`, for non-commercial use, not released yet; FS-1770 to FS-1789 corrected by default) | [9 of 9](docs/validation/freesurfer-tkreg.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named |
| FreeSurfer's mri_fill (the white matter as two hemispheres) | `larmorx freesurfer mri_fill`, `lx.freesurfer.mri_fill` | clean room, `experimental` (2026-12-23: every option, message, exit status and failure case of `specs/mri_fill.md` but `-topofix` and `-atlas`'s ventricles; without a segmentation one seeded volume in about two thousand is cut elsewhere through the pons; the replica in `larmorx-freesurfer`, not released yet; FS-1291 to FS-1302 corrected by default) | [22 of 22](docs/validation/freesurfer-fill.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's `filled.mgz` and `ponscc.cut.log` of 12 recordings: every byte |
| FreeSurfer's mri_cc (the corpus callosum in a segmentation, in five parts) | `larmorx freesurfer mri_cc`, `lx.freesurfer.mri_cc` | clean room, `experimental` (2026-12-23: every option, message, exit status and failure case of `specs/mri_cc.md` but the volumes its diagnostic variables write; the replica in `larmorx-freesurfer`, not released yet; FS-1201 to FS-1215 corrected by default) | [19 of 19](docs/validation/freesurfer-cc.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's `aseg.auto.mgz` and `cc_up.lta` of 12 recordings: every byte |
| FreeSurfer's mri_convert (a volume in another format, on another grid, of another type) | `larmorx freesurfer mri_convert` | clean room, `experimental` (2026-12-24: every option, message, exit status and failure case of `specs/mri_convert.md` for the formats MGH, MGZ, NIfTI, ANALYZE, COR, bshort, bfloat, GIFTI, MINC 1, AFNI, NRRD, GDF, GE's ROI series, outlines and tables of numbers; not yet: DICOM, Siemens' and GE's volumes, `--first-dicom`; the replica in `larmorx-freesurfer`, not released yet; FS-1031 to FS-1053, FS-1141 to FS-1145 and FS-1743 to FS-1745 corrected by default) | [30 of 30](docs/validation/freesurfer-convert.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's `orig/001.mgz` and `orig.mgz` of 13 recordings, its calls for a T2 image, and fMRIPrep's conversions of their volumes: every byte |
| FreeSurfer's mri_vol2vol (a volume on another's grid by a registration or a morph) | `larmorx freesurfer mri_vol2vol` | clean room, `experimental` (2026-12-24: every option, message, exit status and failure case of `specs/mri_vol2vol.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1177 to FS-1193 and FS-1747 corrected by default) | [26 of 26](docs/validation/freesurfer-vol2vol.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; fMRIPrep's call and recon-all's on the recorded heads |
| FreeSurfer's mri_coreg (two volumes of a head registered by their joint histogram) | `larmorx freesurfer mri_coreg` | clean room, `experimental` (2026-12-24: every option, message, exit status and failure case of `specs/mri_coreg.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1313 to FS-1327 and FS-1749 corrected by default) | [15 of 15](docs/validation/freesurfer-coreg.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; fMRIPrep's call on three recorded heads and recon-all's on a T2-weighted image, every step of the search the same |
| FreeSurfer's mri_robust_register (two volumes of a head registered, what differs between them left out) | `larmorx freesurfer mri_robust_register` | clean room, `experimental` (2026-12-25: every option, message, exit status and failure case of `specs/mri_robust_register.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1062 to FS-1079 and FS-1842 to FS-1848 as the page says) | [17 of 17](docs/validation/freesurfer-robust-register.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; a head's T1 onto its scan on six recorded heads |
| FreeSurfer's mri_robust_template (one volume out of several of one head) | `larmorx freesurfer mri_robust_template` | clean room, `experimental` (2026-12-25: every option, message, exit status and failure case of `specs/mri_robust_template.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1062 to FS-1099, FS-1840, FS-1841 and FS-1844 to FS-1848 as the page says) | [15 of 15](docs/validation/freesurfer-robust-template.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; sMRIPrep's and recon-all's calls on the three scans of a person |
| FreeSurfer's mris_volmask (the cortical ribbon as a volume) | `larmorx freesurfer mris_volmask`, `lx.freesurfer.mris_volmask` | clean room, `experimental` (2026-12-25: every option, message, exit status and failure case of `specs/mris_volmask.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1698, FS-1699, FS-1900 to FS-1908 and FS-2430 corrected by default) | [27 of 27](docs/validation/freesurfer-volmask.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's call on the recorded heads, every voxel |
| FreeSurfer's rca-surfreg (both hemispheres' spheres registered to the folding atlas) | `larmorx freesurfer rca-surfreg`, `lx.freesurfer.rca_surfreg` | clean room, `experimental` (2026-12-27: every option, message, exit status and failure case of `specs/rca-surfreg.md` but the registration by a neural network, `--josa`; the replica in `larmorx-freesurfer`, not released yet; FS-2136 to FS-2138, FS-2510 to FS-2513 and FS-1274 corrected by default) | [28 of 28](docs/validation/freesurfer-rca-surfreg-clean-room.md) cases: the same exit status, output, log, links and files with `reproduce`; by default the same, or the defect named; recon-all's step on the recorded heads: FreeSurfer's spheres bit for bit with `reproduce`, as near as FreeSurfer's own to each other by default |
| FreeSurfer's label-cortex (the label of each hemisphere's cortex) | `larmorx freesurfer label-cortex`, `lx.freesurfer.label_cortex` | clean room, `experimental` (2026-12-27: every option, message, exit status and failure case of `specs/label-cortex.md`; `--fix-ga` waits for the clean rooms of `mris_convert` and `mri_cor2label`; the replica in `larmorx-freesurfer`, not released yet; FS-1995, FS-1996, FS-2514 and FS-1274 corrected by default) | [32 of 32](docs/validation/freesurfer-label-cortex-clean-room.md) cases: the same exit status, output, log and files with `reproduce`; by default the same, or the defect named; recon-all's labels on the recorded heads, every byte |
| FreeSurfer's mri_mergelabels (labels put together into one) | `larmorx freesurfer mri_mergelabels`, `lx.freesurfer.mri_mergelabels` | clean room, `experimental` (2026-12-27: every option, message, exit status and failure case of `specs/mri_mergelabels.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1972 to FS-1975 corrected by default) | [5 of 5](docs/validation/freesurfer-mri-mergelabels-clean-room.md) cases: the same exit status, output and label with `reproduce`; by default the same, or the defect named |
| FreeSurfer's mri_label2label (a label of one head on another) | `larmorx freesurfer mri_label2label`, `lx.freesurfer.mri_label2label` | clean room, `experimental` (2026-12-27: every option, message, exit status and failure case of `specs/mri_label2label.md`, the four programs under its name included; the replica in `larmorx-freesurfer`, not released yet; FS-1451 to FS-1460, FS-1491 to FS-1502 and FS-2432 corrected by default) | [43 of 43](docs/validation/freesurfer-label2label.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's 444 calls on the recorded heads |
| FreeSurfer's mri_surf2volseg (a segmentation completed by the surfaces and the regions of the cortex) | `larmorx freesurfer mri_surf2volseg`, `lx.freesurfer.mri_surf2volseg` | clean room, `experimental` (2026-12-27: every option, message, exit status and failure case of `specs/mri_surf2volseg.md`; `--debug` and `--crs-test` from the specification alone; the replica in `larmorx-freesurfer`, not released yet; FS-1947 to FS-1954, FS-2433 and FS-2434 corrected by default) | [13 of 13](docs/validation/freesurfer-surf2volseg.md) cases: the same exit status, output, messages and volume with `reproduce`; by default the same, or the defect named; recon-all's 30 calls on the recorded heads, every voxel |
| FreeSurfer's mris_label2annot (labels joined into an annotation) | `larmorx freesurfer mris_label2annot`, `lx.freesurfer.mris_label2annot` | clean room, `experimental` (2026-12-27: every option, message, exit status and failure case of `specs/mris_label2annot.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1648, FS-1649 and FS-1940 to FS-1946 corrected by default) | [11 of 11](docs/validation/freesurfer-label2annot.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same, or the defect named; recon-all's 36 calls on the recorded heads |
| FreeSurfer's mris_jacobian (how much a mapping stretches each vertex) | `larmorx freesurfer mris_jacobian`, `lx.freesurfer.mris_jacobian` | clean room, `experimental` (2026-12-27: every option, message, exit status and failure case of `specs/mris_jacobian.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1611 to FS-1613 corrected by default) | [10 of 10](docs/validation/freesurfer-jacobian.md) cases: the same exit status, output, messages and file with `reproduce`; by default the same, or the defect named; recon-all's 12 calls on the recorded heads |
| FreeSurfer's mri_brainvol_stats (the volumes of the brain and its large parts) | `larmorx freesurfer mri_brainvol_stats`, `lx.freesurfer.mri_brainvol_stats` | clean room, `experimental` (2026-12-27: every option, message, exit status and failure case of `specs/mri_brainvol_stats.md`; the replica in `larmorx-freesurfer`, not released yet) | [10 of 10](docs/validation/freesurfer-brainvol-stats.md) cases: the same exit status, output, messages and table with `reproduce`; by default the same, or the defect named; recon-all's 6 calls on the recorded heads |
| FreeSurfer's mrisp_paint (an atlas's map seen from a subject's vertices) | `larmorx freesurfer mrisp_paint`, `lx.freesurfer.mrisp_paint` | clean room, `experimental` (2026-12-27: every option, message, exit status and failure case of `specs/mrisp_paint.md`, maps in every kind of picture and volume; the replica in `larmorx-freesurfer`, not released yet; FS-1614 to FS-1621 corrected by default) | [16 of 16](docs/validation/freesurfer-paint.md) cases: the same exit status, output, messages and file with `reproduce`; by default the same but for last digits (the vertices' angles correctly rounded), or the defect named; recon-all's 12 calls on the recorded heads |
| FreeSurfer's mris_curvature_stats (how much a surface bends as a whole) | `larmorx freesurfer mris_curvature_stats`, `lx.freesurfer.mris_curvature_stats` | clean room, `experimental` (2026-12-27: every option, message, exit status and failure case of `specs/mris_curvature_stats.md`; the replica in `larmorx-freesurfer`, not released yet; FS-1623 to FS-1634, FS-375 and FS-2436 corrected by default) | [15 of 15](docs/validation/freesurfer-curvature-stats.md) cases: the same exit status, output, messages and files with `reproduce`; by default the same but for last digits (the faces' angles correctly rounded), or the defect named; recon-all's 12 calls on the recorded heads |
<!-- END GENERATED: tools table -->

## Roadmap

The ordered plan is in [docs/next-steps.md](docs/next-steps.md). In outline:

1. **AFNI:** 3dQwarp, 3dSkullStrip,
   3dcalc and an analysis track (3dTproject, 3dDespike, 3dReHo, 3dRSFC, 3dDeconvolve/3dREMLfit,
   3dFWHMx/3dClustSim, ...).
2. **FSL-compatible tools:** the clean-room originals' catch-up with their specifications'
   answers (topup, FAST, FLIRT, BET, the head-motion correction), with the clean-room originals of
   BET's `-S`, `-B`, `-A`, `-A2`, `standard_space_roi` and `fslroi`; then PRELUDE (FSL's phase
   unwrapping), a replica and a clean-room original (the mcflirt, BET with every option, FLIRT,
   FAST, topup, `fslmaths`, `fslstats`, `standard_space_roi` and `fslroi` replicas and the
   clean-room originals of BET, FLIRT, FAST, topup, `fslmaths` and `fslstats` are done).
3. **FreeSurfer** (`larmorx-freesurfer`) and Connectome Workbench- and MSM-compatible surface tools (the
   confounds are done: fMRIPrep's confound estimation, nipype's CompCor, DVARS and framewise displacement and
   `larmorx nipype run`, ported exactly; multi-echo is done: tedana's `t2smap`, an exact replica in `larmorx-gpl` and a clean-room
   original in the main package; sdcflows' field-map estimation, parts A and B, with niworkflows' helpers
   and fMRIPrep's own field-map steps, is done).
4. **larmorprepx:** an independent, fMRIPrep-compatible preprocessing pipeline (BIDS in,
   fMRIPrep-compatible derivatives and reports out), written in plain Python on the library,
   then compared with fMRIPrep end to end.
5. **Releases:** the first, 0.1.0rc1, for all six platforms (PyPI, the GitHub Release, the
   container images); 0.1.0 once it installs cleanly everywhere ([CHANGELOG](CHANGELOG.md),
   [RELEASING.md](RELEASING.md)).

| Document | Contents |
|---|---|
| [docs/overview.md](docs/overview.md) | the project in plain terms: replicas and clean-room originals, packages, installation, what is published |
| [CHANGELOG.md](CHANGELOG.md) | what each release holds, each tool's status, known limitations |
| [RELEASING.md](RELEASING.md) | how a release is made and checked |
| [docs/licensing.md](docs/licensing.md) | how each upstream's licence is handled |
| [docs/next-steps.md](docs/next-steps.md) | the plan of the next tasks |
| [PLAN.md](PLAN.md) | the overall plan |
| [docs/decision-log.md](docs/decision-log.md) | decisions so far |
| [docs/analysis/](docs/analysis/) | what fMRIPrep computes, in detail |
| [CLAUDE.md](CLAUDE.md) | project context and rules for contributors |

## Development

### Setting up a development workspace
The repo expects to live inside a workspace directory, next to read-only clones of the upstream projects it is based on:

```bash
mkdir -p ~/work/super_fmriprep && cd ~/work/super_fmriprep
git clone https://github.com/karellopez/larmorx.git
python3.12 -m venv .venv
larmorx/scripts/bootstrap_workspace.sh --venv .venv --install-rust
```

The script:
- shallow-clones every upstream listed in [upstream.tsv](upstream.tsv) at its pinned commit (about 2 GB; `--skip freesurfer,afni` saves about 1.1 GB)
- installs Rust with rustup (user-level)
- installs the evaluation packages into the venv

### Building and testing
You need Rust (stable, via rustup) and Python ≥ 3.12. From the repo, with the workspace venv active:

```bash
source ../.venv/bin/activate
pip install --group dev
maturin develop --release
cargo test --workspace
pytest tests/python tests/golden
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings
ruff check && ruff format --check
```

In order: the development tools (maturin, pytest, packaging, nibabel, ruff; pip 25.1 or newer
reads `--group`), the `larmorx._core` extension built into the virtual environment, the Rust
tests, the Python tests with the cross-platform golden tests, and the linters.

The FSL replicas are a separate Cargo workspace: `cd crates-nc && cargo test --workspace`; `crates-gpl` holds tedana's `t2smap` replica (`cd crates-gpl && cargo test -p larmorx-gpl-tedana -p larmorx-gpl-cli`) and verification tools (`crates-gpl/README.md`)
(build its wheel with `maturin build --release`).

Parity checks and benchmarks need the test data (`larmorx-testdata`, github.com/karellopez/larmorx-testdata, kept next to this one; its data panel, `docs/panel.md` there, is the fixed set every tool is validated on), the validation package and the original programs as oracles (`scripts/build_ants_oracle.sh`, `scripts/build_afni_oracle.sh`):

```bash
pip install -e ../larmorx-testdata -e "validation[oracles]"
pytest tests/parity
python -m larmorx_validation parity nifti-io --tier standard --out docs/validation
python -m larmorx_validation bench nifti-io --out docs/benchmarks
python -m larmorx_validation difftest --tools all --budget 6 --jobs 4
python -m larmorx_validation tables --check
```

In order: the test data and the validation package; the parity suites' smoke tier, which
compares larmorx with the reference programs; one tool's parity suite (its standard tier) and
benchmark, written into the repository's records; six hours of differential random testing on
four processes; and the check that the generated tables are current.

| Path | Contents |
|---|---|
| `crates/larmorx-core`, `crates/larmorx-io`, `crates/larmorx-hdf5` | shared foundation: images, grids, linear algebra, correctly rounded maths, NIfTI and transform files, HDF5 in pure Rust |
| `crates/larmorx-transform`, `crates/larmorx-interp`, `crates/larmorx-image` | ITK transforms, interpolators and image filters |
| `crates/larmorx-optim` | SciPy's optimizers: `curve_fit` with bounds (`least_squares`' trust-region reflective method) |
| `crates/larmorx-registration`, `crates/larmorx-ants` | ITK's v4 registration framework; the ANTs programs |
| `crates/larmorx-afni`, `crates/larmorx-mri` | clean-room originals: 3dTshift, 3dAutomask, 3dUnifize; head-motion correction |
| `crates-gpl/` | the GPL workspace (`larmorx-gpl`): tedana's `t2smap` replica (`larmorx-gpl-tedana`, GPL-3.0-only, and the `larmorx-gpl` program), and Connectome Workbench's `wb_command` (`larmorx-gpl-workbench`); the AFNI replicas' verification tools (`crates-gpl/README.md`) |
| `crates/larmorx-afni-replica` | the AFNI replicas (3dTshift, 3dAutomask, 3dUnifize), Apache-2.0 with CC BY 4.0's attribution |
| `crates-nc/` | the FSL replicas (`larmorx-nc`, FSL Licence, non-commercial: mcflirt, BET; the shared core `larmorx-nc-core`), a separate Cargo workspace with FSL's original source in `fsl-source/` |
| `crates/larmorx-cli` | the multicall CLI; standalone `larmorx` and `lx` binaries |
| `crates/larmorx-py` | the `larmorx._core` extension module (PyO3, abi3 for CPython ≥ 3.12) |
| `python/larmorx` | the Python package, including `pipelines/larmorprepx` |
| `tests/python`, `tests/golden`, `tests/parity` | Python tests; cross-platform golden tests; parity suites under pytest |
| `validation/` | parity suites and benchmarks against the reference tools |
| `specs/` | behavioural specifications, the input of clean-room originals |
| `docs/` | [architecture](docs/architecture.md), [API pages](docs/api/), validation records, benchmark reports, [findings](docs/findings/) about the tools reimplemented |
| `.github/workflows/ci.yml` | lint, plus wheel build and tests on the six target platforms |

## Licence

Apache-2.0 for LARMORX itself ([LICENSE](LICENSE)). The licence expression PyPI shows for each
package lists, beside its own licence, the licences of the works its files include (the ported
code's and the Rust crates' it is built with; their texts and notices in [NOTICE](NOTICE) and
`LICENSES/`). Replicas of restrictively licensed tools are separate packages under their
upstream's licence (`larmorx-nc`: the FSL Licence, non-commercial use only; `larmorx-gpl`: the GNU
GPL version 3). The AFNI replicas carry CC BY 4.0's attribution for the Medical College of
Wisconsin's code; see [docs/licensing.md](docs/licensing.md). How to cite LARMORX:
[CITATION.cff](CITATION.cff). LARMORX is an independent project, not affiliated with or endorsed
by the developers of ANTs, AFNI, FSL, FreeSurfer, tedana or fMRIPrep.

## Contributing
- Commit messages, PR descriptions and release notes must not contain AI co-author trailers (`Co-Authored-By: Claude …`) or "Generated with …" lines.
- Follow the rules in [CLAUDE.md](CLAUDE.md): clean-room policy, provenance records, and the per-tool contract.
