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
| `mri_binarize` (`mri_binarize/`; its usage and help) | `specs/mri_binarize.md`; the disk around a vertex `specs/freesurfer-surfio.md` §112, §124, §142 | 7, 11, 12 |
| the islands and holes of a volume (`clusters.rs`) | `specs/freesurfer-filter.md` §19 | 7 |
| a volume's frame as an ITK image, ITK's exceptions (`itk_image.rs`) | `specs/AntsN4BiasFieldCorrectionFs.md` §4, §6 | 7 |
| `mri_edit_wm_with_aseg` (`mri_edit_wm_with_aseg/`; its help) | `specs/mri_edit_wm_with_aseg.md`; for its library functions `specs/freesurfer-volume.md` §50, §56, §60 | 8 |
| `mris_calc` (`mris_calc/`; its help) | `specs/mris_calc.md` | 8 |
| `mri_segstats` (`mri_segstats/`; its help), but the brain's volumes without the subject's cache | `specs/mri_segstats.md`; for its library functions `specs/freesurfer-volume.md` §37, §39, §41, §48, §50, §56 | 9 |
| `mri_concat` (`mri_concat/`; its usage and help) | `specs/mri_concat.md`; for its library functions `specs/freesurfer-filter.md` §17, `specs/freesurfer-volume.md` §38, §39 | 9 |
| `mri_normalize` (`mri_normalize/`; its help) | `specs/mri_normalize.md`; for its passes `specs/freesurfer-filter.md` §2 to §5, §9, §24, §26, §28, §30, `specs/freesurfer-volume.md` §18, §28, §52, and `larmorx_core::cubic_spline`; the way inwards from a T2-weighted edge from runs of FreeSurfer's program | 10, 13 |
| the inside of a surface and the distance from it (`interior.rs`), a surface moved by a transform (`surface_move.rs`) | `specs/freesurfer-surfio.md`, `specs/mri_normalize.md` §2.4, §2.7, with larmorx-fs-surf | 13 |
| `mri_segment` (`mri_segment/`; its help) | `specs/mri_segment.md`; for its library functions `specs/freesurfer-volume.md` §44, §48, §50, §52, §59 | 10 |
| `mri_fill` (`mri_fill/`; its help) | `specs/mri_fill.md`; for its library functions `specs/freesurfer-volume.md` §25, §50, §59, `specs/freesurfer-filter.md` §1; the pons' outline, the voxels that join a side to itself and the turn between the sides from runs of FreeSurfer's program on volumes made for them (`validation/investigations/freesurfer-cleanroom-volumes/planes.py`) | 11, 12 |
| `mri_cc` (`mri_cc/`; its help), but the volumes its diagnostic variables write | `specs/mri_cc.md`; for its library functions `specs/freesurfer-volume.md` §25, §48, §50, `specs/freesurfer-filter.md` §22 | 11 |
| `mri_convert` (`mri_convert/`; its help), but DICOM, Siemens' and GE's volumes and `--first-dicom` | `specs/mri_convert.md`; for its library functions `specs/freesurfer-volume.md` §9, §15, §18, §25, §29, §31, §39, §41, §49, §50, §63, `specs/freesurfer-filter.md` §9, §10, §12, §17, `specs/freesurfer-io.md` | 12 |
| the formats that larmorx's FreeSurfer library does not read (`formats/`): GIFTI, MINC 1, AFNI, NRRD and GDF volumes, GE's ROI series | `specs/freesurfer-io.md` §83, §107, §118, §126, §128, §130, §164; `larmorx-io`'s NetCDF and GIFTI readers and writers | 13 |
| surfaces as text and STL (`surface_text.rs`) | `specs/freesurfer-surfio.md` | 13 |
| `mri_vol2vol` (`mri_vol2vol/`; its usage and help) | `specs/mri_vol2vol.md`; for its library functions `specs/freesurfer-volume.md` §41, §55, §59, §63, `specs/freesurfer-io.md` §46, §157 | 13 |
| `mri_coreg` (`mri_coreg/`; its usage and help); the joint histogram, its filters and the random fields from any place of their stream on are larmorx's own | `specs/mri_coreg.md`; the generator `specs/ranlux.md`, in its form as a multiplication modulo `2^576 - 2^240 + 1` (Marsaglia and Zaman 1991, Lüscher 1994, Sibidanov 2017); for its library functions `specs/freesurfer-volume.md` §49, §50, §54, §64, `specs/freesurfer-maths.md` §13 | 14 |
| the robust registration (`robust/`): the space half-way, the pyramids, one step and its system, the robust solution, the search for the saturation, the other measures with Powell's method, the entropy images, the test mode | the method: Reuter, Rosas and Fischl 2010 (NeuroImage 53:1181-1196); `specs/freesurfer-robust.md`, `specs/mri_robust_register.md` §2; for its library functions `specs/freesurfer-maths.md` §13, `specs/freesurfer-volume.md`; the least squares by LINPACK's reflections (Dongarra et al. 1979), the medians by a window from a sample, the ring of smoothed slices and the way through the rows are larmorx's own; what the texts leave open (the last digits' order of the sums, the headers half-way) from runs of FreeSurfer's programs | 15 |
| `mri_robust_register` (`mri_robust_register/`; its help) | `specs/mri_robust_register.md` | 15 |
| `mri_robust_template` (`mri_robust_template/`; its help): the space in the middle, the rounds over all inputs, the averages, the matrix logarithm and exponential of the affine mean (Higham 2005, 2008) | the method: Reuter, Schmansky, Rosas and Fischl 2012 (NeuroImage 61:1402-1418); `specs/mri_robust_template.md`, `specs/glibc-random.md` | 15 |
| `mri_watershed` (`mri_watershed/`; its help): the flooding, the merging of basins, the balloon's fits, the shape beside a template, the surfaces, labels and drawings; the look ahead in the flooding, the rows of prior voxels and the 36 samples of a vertex at once are larmorx's own | the method: Ségonne, Dale, Busa, Glessner, Salat, Hahn and Fischl 2004 (NeuroImage 22:1060-1075); `specs/mri_watershed.md` (the arithmetic of its §5.4 to §5.8 found and checked by runs of FreeSurfer's program); for its library functions `specs/freesurfer-surfio.md` §40, §103, `specs/mris_register.md` §4 (sampling B), `specs/mrisp_paint.md` §3, `specs/freesurfer-volume.md` §18, §49 | 16, 17 |
| the cubic B-spline of a volume, its coefficients and its values many voxels at a time (`spline.rs`) | `specs/freesurfer-bspline.md`; the loops larmorx's own, on `larmorx_core::wide` | 15 |
| a volume resampled onto a grid, through an array of transforms or at any points, sixteen voxels at a time (`regrid.rs`) | `specs/freesurfer-volume.md` §9, §15, §18, §27, §31, §41; the loops larmorx's own, on `larmorx_core::wide` | 12, 13 |
| a volume resampled through a morph for `mri_mask` (`mri_mask/moved.rs`), a morph's report (`mri_info/`) | `specs/mri_mask.md`, `specs/mri_info.md` §3.6, `specs/freesurfer-io.md` §150 to §158, with larmorx-fs-core's morphs | 11 |
| the surface of a set of voxels: its corners, edges and faces counted, its triangles (`tessellation.rs`) | `specs/mri_binarize.md` §4, §5 | 11 |
| an atlas' labels (`atlas.rs`), with larmorx-fs-atlas | `specs/mri_segstats.md` §3.6, `specs/mri_normalize.md` §2.6 | 11 |
| work on each voxel's frames in blocks (`series.rs`) | larmorx's own | 9 |
| a segmentation's labels as small codes, FreeSurfer's order of a volume's voxels (`segmentation.rs`) | larmorx's own | 9 |
| a surface file's vertices, faces and edges (`surface.rs`) | `specs/freesurfer-surfio.md` §60, §73 to §75, §85, §86, §92 (at 36b186863) | 9 |
| `mri_nu_correct.mni` (`mri_nu_correct.rs`; its help as the script prints it), the script around this crate's programs, and what tcsh's scripts do around theirs (`script.rs`): lines, logs, the two streams in one pipe, `bc`'s quotient (written by the second FreeSurfer clean-room chain, relay 46) | `specs/mri_nu_correct.mni.md`, `specs/seg2cc.md` §2, `specs/mergeseg.md` §2 | 46 (chain 2) |
| sets of voxels, a bit each (`bits.rs`), and the fill of `mri_fill` on them (`mri_fill/flood.rs`) | larmorx's own | 7, 8, 10, 13 |
| a surface's annotation (`annotation.rs`) | `specs/freesurfer-surfio.md` §124.8 to §124.11, `specs/mri_segstats.md` | 16 |
| the configurations taken away (`removals.rs`), shared by `mri_pretess` and `mri_fill -topofix` | `specs/mri_pretess.md` §3, `specs/mri_fill.md` §6 | 7, 16 |
| `mri_watershed` (`mri_watershed/`; its help), in work: not in the list of programs yet | `specs/mri_watershed.md`; the order and precision of the surfaces' passes from runs of FreeSurfer's program with its surfaces far outside the image (`-c`, `-r`) | 16 |
| the parser's numbers and lists (`argparse.rs`) | `specs/freesurfer-argparse.md` §2, §3 | 7 |
| the small programs of linear transforms: `mri_concatenate_lta`, `mri_map_cpdat` (`mri_concatenate_lta.rs`, `mri_map_cpdat.rs`; their usage texts as the programs print them) | `specs/freesurfer-longitudinal.md` §1, §2, with `specs/freesurfer-volume.md` §54, §62 to §64 and `specs/freesurfer-io.md` §79 | the eighth chain's 5 |
| `mri_matrix_multiply`, `avi2talxfm`, `talairach_afd` (`mri_matrix_multiply.rs`, `avi2talxfm.rs`, `talairach_afd.rs`; the usage texts); the training set of `talairach_afd` is read in the user's FreeSurfer folder, never shipped | `specs/freesurfer-classic-small.md` §1, §2, §4; what a file's gaps keep after an inverse, how a MATLAB matrix of another size is taken, the bin of a probability: runs of FreeSurfer's programs | the eighth chain's 5 |
| `mri_diff` (`mri_diff/`: the headers, the log, the values, the colour tables, morphs; its usage and help) | `specs/freesurfer-longitudinal.md` §5 | the eighth chain's 5 |
| `mri_seg_diff`, `mri_compile_edits`, `mri_fuse_segmentations` (a file each; the usage texts) | `specs/freesurfer-small-scripts.md` §15; `specs/freesurfer-longitudinal.md` §3, §4 | the eighth chain's 5 |
| `mri_add_new_tp` (`mri_add_new_tp.rs`, on `script.rs`; its usage) | `specs/freesurfer-small-scripts.md` §1, §5 | the eighth chain's 5 |
| how a small program ends where the original crashes (`ends.rs`) | the spec's defects | the eighth chain's 5 |

The commands (`crates/larmorx-cli/src/freesurfer.rs`), their binding (`crates/larmorx-py/src/freesurfer.rs`) and the
Python functions (`python/larmorx/freesurfer/`) are larmorx's own code, by the same implementers.
