# Provenance: larmorx-fs-cortex

**Clean-room implementation. No FreeSurfer code was used.**

Clean rooms of FreeSurfer 8.2.0's programs that carry values between images and the cortex, each written from its behaviour spec in
[`specs/`](../../specs/) and from black-box runs of the official program, by the sixth FreeSurfer clean-room chain (from relay 1,
2026-12-25), on the libraries of the other chains ([`larmorx-fs-core`](../larmorx-fs-core/PROVENANCE.md),
[`larmorx-fs-surf`](../larmorx-fs-surf/PROVENANCE.md)). The specs were written by the replicas' authors as spec writers
(`docs/porting-guide.md` §1): behaviour, conventions and messages, never code. The implementers never opened FreeSurfer's source
(`<workspace>/tags/freesurfer-8.2.0`, `<workspace>/freesurfer/`, GitHub's repository), the installed package's scripts, Python or
libraries, the unit oracle's build tree, the replica crates (`crates-freesurfer/`, `crates-gpl/`, `crates-nc/`,
`crates/larmorx-afni-replica`), the documents and tools written from those sources (`docs/freesurfer/`, `docs/findings/freesurfer-*.md`,
`docs/completeness/freesurfer*`, `docs/parts/`, `validation/probes/fs-*`, the preparation's tools, the spec writers' models), nor other
agents' scratch folders. The inputs were:

| Input | What it gave |
|---|---|
| The specs named below | each program's command line, messages, order, arithmetic, files, exit statuses and defects |
| Black-box runs of FreeSurfer 8.2.0's programs, through the open comparison tools (`validation/investigations/freesurfer-mri-segreg-probe/`: run, its README read) and beside the clean room | everything marked **(observed)** |
| larmorx's own Apache-2.0 code: `larmorx_core` (`defects`, `wide`, `math`), `larmorx-fs-core` and `larmorx-fs-surf` (clean rooms), `larmorx-fs-volumes` (clean room: the readers of transforms and volumes, the programs `bbregister` runs) | the process, its messages and files; the surfaces |

## Pieces

| Piece | Spec | Relay |
|---|---|---|
| `mri_segreg` (`mri_segreg/`; its help as the program prints it, `help.txt`): the options (`options.rs`), the vertices' points (`points.rs`), the volume and its reading (`image.rs`), the cost sixteen vertices at a time (`cost.rs`, larmorx's own design), the registration of a set of parameters (`evaluate.rs`), the searches (`search.rs`), what is written (`report.rs`) | `specs/mri_segreg.md`; `specs/freesurfer-volume.md` §27, §41, §64; `specs/freesurfer-maths.md` §8, §13; `specs/freesurfer-mri.md` §9; `specs/freesurfer-core.md` §9, §13; `specs/freesurfer-io.md` §46, §75; `specs/freesurfer-surfio.md` §58, §60, §122, §124.8, §124.9 | 1 |
| `mri_segreg/tanh.rs`: glibc's `tanh` of sixteen numbers side by side | fdlibm's method and constants (Sun's notice, in the file) as larmorx's own port has them (`larmorx_core::math::tanh_glibc`), compared with it over every form | 1 |
| `streams.rs` (a program's streams as the C library holds them), `files.rs` (a number per vertex and labels by name) | `specs/freesurfer-io.md` §46 (`errno` after the first `perror`); `specs/freesurfer-surfio.md` §122; black-box runs | 1 |
| `tkregister2_cmdl` (`tkregister2/`; its usage and help as the program prints them, `usage.txt`, `help.txt`): the options and the registrations they read (`options.rs`), the registration and its two grids (`mod.rs`), the files (`outputs.rs`) | `specs/tkregister2_cmdl.md`; black-box runs for the order of the matrices' products | 2 |
| `bbregister` (`bbregister/`; its help as the script prints it, `help.txt`): the options (`options.rs`), the steps in the script's order (`mod.rs`), FreeSurfer's programs as functions with streams of their own (`steps.rs`, larmorx's own design) | `specs/bbregister.md`; the order of the lines from black-box runs | 2 |
| `parts.rs`: what `bbregister` asks of `mri_fwhm` | `specs/mri_fwhm.md` §2, §3.1 | 2 |
| `mri_vol2surf` (`mri_vol2surf/`; its usage and help as the program prints them, `usage.txt`, `help.txt`): the options (`options.rs`), the steps (`mod.rs`), one reading of a volume (`reading.rs`), the places of the points and every frame at them (`sample.rs`, larmorx's own design), a long series read as a stream (`stream.rs`, larmorx's own design), sinc and B-splines (`slow.rs`), `--projopt`'s fit (`optimal.rs`), the programs of their own (`alone.rs`) | `specs/mri_vol2surf.md`, `specs/mri_vol2vol.md`; `specs/freesurfer-io.md` §87, `specs/freesurfer-volume.md` §18, §28; the order of the products of matrices, the direction and scale of `--profile`'s derivative and the formats from black-box runs | 3 |
| `mri_surf2surf` (`mri_surf2surf/`; its usage and help as the program prints them, `usage.txt`, `help.txt`): the options and checks (`options.rs`), the steps (`mod.rs`), the values (`values.rs`), selective averages (`averaged.rs`), the Gaussian on a sphere (`gaussian.rs`, larmorx's own design; its arithmetic and order by black box, `validation/investigations/freesurfer-cleanroom-cortex/gaussian.py`), what is told of the mapping (`report.rs`), the outputs (`output.rs`), `--proj-norm` and `--proj-surf` (`alone.rs`) | `specs/mri_surf2surf.md`; `specs/freesurfer-io.md` §139; `specs/freesurfer-surfio.md` §73, §148; black-box runs for the messages' order, the formats and the arithmetic | 4 |
| `mri_label2vol` (`mri_label2vol/`; its usage and help as the program prints them, `usage.txt`, `help.txt`): the options and checks (`options.rs`), the steps (`mod.rs`), the points counted by voxel and label (`hits.rs`, larmorx's own design), a segmentation by the most voxels (`onto.rs`, larmorx's own design) and by the parts its labels fill (`shares.rs`, larmorx's own design), the ribbon filled (`ribbon.rs`), a surface's defects painted (`defects.rs`) | `specs/mri_label2vol.md`; `specs/freesurfer-volume.md` §41, §55; `specs/freesurfer-surfio.md` §118, §148; `specs/freesurfer-io.md` §87; black-box runs for the order of the steps, a threshold that is no number and the colours' draws | 5 |
| `mris_preproc` (`mris_preproc/`; its usage and help as the script prints them, `usage.txt`, `help.txt`): the options (`options.rs`), FS-FAST's sessions (`sessions.rs`), the steps, the subjects side by side (`mod.rs`, larmorx's own design) | `specs/mris_preproc.md`; black-box runs of the script and of `getsesspath` and `reg2subject` for the lines' order, the empty lines, which of two options wins, how sessions, maps and a registration's subject are found, `ls -l`'s line | 6 |
| `script.rs` (what scripts do beside their programs: folders, the date, the system's line, `ls -l`, a log as `tee` writes it), `steps.rs` (FreeSurfer's programs as functions, once `bbregister/steps.rs`), `shared.rs` (what the steps read of the same subject, larmorx's own design) | `specs/bbregister.md`, `specs/mris_preproc.md`; black-box runs | 2, 6 |
| `annotation.rs` (parcellations read and written, once `mri_segreg/annotation.rs`), `patch.rs`, `speech.rs`, `blur.rs`'s mask, `mapping.rs`'s shares | `specs/freesurfer-surfio.md` §81, §83, §124.1, §124.8 to §124.11, §156; an annotation as a volume: `specs/freesurfer-io.md` §119 | 4, 6 |
| `nearest.rs` (the nearest vertex by a grid, larmorx's own design; of several equally near FreeSurfer's), `mapping.rs` (values from one registered sphere to another), `blur.rs` (smoothing on a surface, sixteen frames side by side) | `specs/freesurfer-surfio.md` §148; `specs/mri_surf2surf.md` §4, §5; the single precision of the averages from black-box runs | 3 |
| `paint.rs` (paint files), `gifti.rs` (a series as a GIFTI file, its frames compressed side by side; the text by larmorx's port of gifticlib), `apart.rs` (work on several threads that calls the library) | `specs/freesurfer-surfio.md` §130.2, §110 | 3 |
