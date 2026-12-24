# Provenance: larmorx-fs-volumes

**Clean-room implementation. No FreeSurfer code was used.**

Clean rooms of FreeSurfer 8.2.0's volume programs and of the small helpers its scripts call, each written from its
behaviour spec in [`specs/`](../../specs/) and from black-box runs of the official program, by the fourth FreeSurfer
clean-room chain (from 2026-12-22). The specs were written by the replicas' authors as spec writers
(`docs/porting-guide.md` §1): behaviour, conventions and messages, never code. The implementers never opened
FreeSurfer's source (`<workspace>/tags/freesurfer-8.2.0`, `<workspace>/freesurfer/`, GitHub's repository), the
installed package's scripts, Python or libraries (`getfullpath` is a script: run, never opened), the unit oracle's
build tree, the replica crates (`crates-freesurfer/`, `crates-gpl/`, `crates-nc/`, `crates/larmorx-afni-replica`), the
documents and tools written from those sources (`docs/freesurfer/`, `docs/findings/freesurfer-*.md`, `docs/parts/`,
`validation/probes/fs-*`, the preparation's tools), tcsh's or the GNU coreutils' source, nor other agents' scratch
folders. The inputs were:

| Input | What it gave |
|---|---|
| The specs named below | each program's command line, messages, order, formats, exit statuses and defects |
| Black-box runs of FreeSurfer 8.2.0's programs, through the parity suites and [`validation/investigations/freesurfer-cleanroom-volumes/`](../../validation/investigations/freesurfer-cleanroom-volumes/README.md) | the help texts, everything marked **(observed)**, the rules of tcsh's words beyond the spec (the README lists them) |
| larmorx's own Apache-2.0 code: `larmorx_core::defects`; `larmorx-fs-core` (another clean room of FreeSurfer: the process, its messages, the version options, the temporary folder, volumes and files) | the services every FreeSurfer program shares, the defect switches |
| `larmorx-image` (larmorx's port of ITK's filters, Apache-2.0): `n4`, `bspline`, `shrink`, `adaptive_denoising` | the N4 and non-local means filters of the two ANTs programs |

## Pieces

| Piece | Spec | Relay |
|---|---|---|
| the parser of FreeSurfer's newer programs, as far as this crate's programs use it (`argparse.rs`) | `specs/freesurfer-argparse.md` §1, §2, §5 | 4 |
| `fs_temp_file` (`fs_temp_file.rs`; its help text as the program prints it, `fs_temp_file.help.txt`) | `specs/fs_temp_file.md` | 4 |
| `getfullpath`: the name as given (`getfullpath/mod.rs`); the name as FreeSurfer's tcsh script reads it, for `reproduce` (`getfullpath/tcsh.rs`, `getfullpath/pattern.rs`) | `specs/getfullpath.md` | 4 |
| `mri_info` (`mri_info/`; its usage and help as the program prints them, `usage.txt`, `help.txt`) | `specs/mri_info.md` | 5 |
| C's `printf` of numbers, `%Lf` included (`text.rs`) | `specs/mri_info.md`'s conventions | 5 |
| `MRIread` with its removal of the voxels that are not finite, the conformed grid (`input.rs`) | `specs/freesurfer-io.md` §134, §136 | 5 |
| the names of FreeSurfer's structure labels (`labels.rs`, `label_names.txt`) | the official `mri_info`'s reports of volumes whose frames hold the labels -200 to 20,000 | 5 |

| `lta_convert` (`lta_convert/`; its help as the program prints it) | `specs/lta_convert.md` | 6 |
| `mri_add_xform_to_header` (`mri_add_xform_to_header.rs`; its help) | `specs/mri_add_xform_to_header.md` | 6 |
| `mri_make_uchar` (`mri_make_uchar.rs`) | `specs/mri_make_uchar.md` | 6 |
| `mri_mask` (`mri_mask/`; its help) | `specs/mri_mask.md` | 6 |
| C++'s reading of numbers and words (`cxx.rs`) | `specs/lta_convert.md` §7 | 6 |
| a transform file read as the kind a program names, a call's text kept apart (`transform.rs`) | `specs/freesurfer-volume.md` §21, `specs/lta_convert.md` §2 | 6 |
| the voxels of a volume many at a time (`voxels.rs`) | `specs/freesurfer-mri.md` §5 | 5, 6 |
| the conformed sizes (`input.rs`) | `specs/freesurfer-io.md` §136 | 6 |
| `AntsN4BiasFieldCorrectionFs` (`ants_n4.rs`; its help as the program prints it) | `specs/AntsN4BiasFieldCorrectionFs.md` | 7 |
| `AntsDenoiseImageFs` (`ants_denoise.rs`; its help) | `specs/AntsDenoiseImageFs.md` | 7 |
| `mri_pretess` (`mri_pretess.rs`; its help) | `specs/mri_pretess.md` | 7 |
| `mri_binarize` (`mri_binarize/`; its usage and help), but `--surf`, `--fix-vol-topo` and `--dilate-vertex` | `specs/mri_binarize.md` | 7 |
| the islands and holes of a volume (`clusters.rs`) | `specs/freesurfer-filter.md` §19 | 7 |
| a volume's frame as an ITK image, ITK's exceptions (`itk_image.rs`) | `specs/AntsN4BiasFieldCorrectionFs.md` §4, §6 | 7 |
| `mri_edit_wm_with_aseg` (`mri_edit_wm_with_aseg/`; its help) | `specs/mri_edit_wm_with_aseg.md`; for its library functions `specs/freesurfer-volume.md` §50, §56, §60 | 8 |
| `mris_calc` (`mris_calc/`; its help) | `specs/mris_calc.md` | 8 |
| `mri_segstats` (`mri_segstats/`; its help), but `--annot`, `--slabel`, `--ctab-gca` and the brain's volumes without the subject's cache | `specs/mri_segstats.md`; for its library functions `specs/freesurfer-volume.md` §37, §39, §41, §48, §50, §56 | 9 |
| `mri_concat` (`mri_concat/`; its usage and help) | `specs/mri_concat.md`; for its library functions `specs/freesurfer-filter.md` §17, `specs/freesurfer-volume.md` §38, §39 | 9 |
| `mri_normalize` (`mri_normalize/`; its help), but `-surface`, `-interior` and `-atlas` | `specs/mri_normalize.md`; for its passes `specs/freesurfer-filter.md` §2 to §5, §9, §24, §26, §28, §30, `specs/freesurfer-volume.md` §18, §28, §52, and `larmorx_core::cubic_spline` | 10 |
| `mri_segment` (`mri_segment/`; its help) | `specs/mri_segment.md`; for its library functions `specs/freesurfer-volume.md` §44, §48, §50, §52, §59 | 10 |
| work on each voxel's frames in blocks (`series.rs`) | larmorx's own | 9 |
| a segmentation's labels as small codes, FreeSurfer's order of a volume's voxels (`segmentation.rs`) | larmorx's own | 9 |
| a surface file's vertices, faces and edges (`surface.rs`) | `specs/freesurfer-surfio.md` §60, §73 to §75, §85, §86, §92 (at 36b186863) | 9 |
| sets of voxels, a bit each (`bits.rs`) | larmorx's own | 7, 8, 10 |
| the parser's numbers and lists (`argparse.rs`) | `specs/freesurfer-argparse.md` §2, §3 | 7 |

The commands (`crates/larmorx-cli/src/freesurfer.rs`), their binding (`crates/larmorx-py/src/freesurfer.rs`) and the
Python functions (`python/larmorx/freesurfer/`) are larmorx's own code, by the same implementers.
