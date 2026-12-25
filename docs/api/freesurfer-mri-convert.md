<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_convert.toml: edit that. -->
# mri_convert (a volume in another format, grid or type)

`lx.freesurfer.mri_convert` (command line `larmorx freesurfer mri_convert`) is FreeSurfer 8.2.0's `mri_convert`. Reads a volume in any format FreeSurfer knows, DICOM included, changes its grid, type, frames or header, and writes it in another.

The output's name says its format (`.mgz`, `.nii.gz`, ...). Without options the voxels stay as they are. `conform` makes recon-all's grid:
256 voxels of 1 mm a side in coronal slices, one byte a voxel; `reslice_like` takes the grid of another volume, `apply_transform` puts the
volume through a transform first.

recon-all starts with it, on every T1-weighted image, and runs it wherever a volume changes its format.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-convert.md).

It has **a clean room** too (`crates/larmorx-fs-volumes`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_convert.md`](../../specs/mri_convert.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md); [the record](../validation/freesurfer-convert.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its files are FreeSurfer's byte for byte, on every case compared: recon-all's `orig/001.mgz` and `orig.mgz` of thirteen recorded heads, fMRIPrep's
conversions of their volumes, and every option of `specs/mri_convert.md` for the formats below. By default it differs only where a defect below is
corrected. The files are the same for any number of threads.

**Speed.** A volume is read, changed and written in one piece: its type changes in place, a new grid's voxels are made sixteen at a time, and only
where they are asked for. First estimates on a busy machine, whole program, for a head of 256 voxels a side: recon-all's `orig.mgz` 0.5 s on one
thread and 0.2 on four (FreeSurfer: 2.0 on one; it uses no more), a volume in Talairach space 0.5 and 0.2 s (1.9), labels on another grid 0.35 and
0.24 s (2.7), smoothing by 3 mm 0.5 and 0.3 s (11), text 0.4 of the processor's time instead of 2.8. The cubic B-spline gains least: 3.8 s instead of 5.2.

**Formats.** Read and written: `.mgz`, `.mgh`, NIfTI-1 (`.nii`, `.nii.gz`, pairs), ANALYZE and SPM pairs, COR folders, bshort and bfloat slices; read:
outlines (`.otl`) and tables of numbers. Not in the clean room yet (one line says so, exit status 1): DICOM, Siemens' and GE's own files, MINC, GIFTI,
AFNI, NRRD and GDF volumes, `--roi`, `--first-dicom`, and `--downsample2` of a morph.

## Python

`lx.freesurfer.mri_convert(image, output=None, *, in_type=None, out_type=None, conform=False, conform_dc=False, conform_min=False, conform_size=None, cw256=False, reslice_like=None, like=None, template_type=None, apply_transform=None, apply_inverse_transform=None, devolvexfm=None, resample_type=None, out_data_type=None, no_scale=None, scale=None, out_scale=None, rescale=None, rescale_voxel=None, upper_thresh=None, invert_contrast=None, outside_val=None, fwhm=None, frames=None, mid_frame=False, nth_frame=None, nskip=None, ndrop=None, fsubsample=None, split=False, voxsize=None, downsample=None, downsample2=False, upsample=None, reduce=None, antialias=False, reorder=None, reorder4=None, shift=None, crop=None, cropsize=None, slice_crop=None, cutends=None, slice_reverse=False, slice_bias=None, left_right_reverse=False, left_right_reverse_pix=False, left_right_swap_label=False, left_right_swap_label_table=None, left_right_mirror=None, left_right_keep=None, flip_cols=False, in_orientation=None, out_orientation=None, in_i_size=None, in_j_size=None, in_k_size=None, in_i_direction=None, in_j_direction=None, in_k_direction=None, in_center=None, delta_in_center=None, out_i_size=None, out_j_size=None, out_k_size=None, out_i_direction=None, out_j_direction=None, out_k_direction=None, out_i_count=None, out_j_count=None, out_k_count=None, out_center=None, sphinx=False, autoalign=None, tr=None, te=None, ti=None, flip_angle=None, ctab=None, no_ctab=False, erode_seg=None, dil_seg=None, dil_seg_mask=None, delete_cmds=False, new_transform_fname=None, nochange=False, store_orig_ras2vox=False, force_ras_good=False, no_dwi=False, bvec_scanner=False, bvec_voxel=False, no_rescale_dicom=False, no_analyze_rescale=False, first_dicom=None, mra=False, dcm2niix=None, zgez=None, in_stats_table=False, out_stats_table=False, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

lx.freesurfer.mri_convert("sub-01_T1w.nii.gz", "001.mgz")
r = lx.freesurfer.mri_convert("sub-01_T1w.nii.gz", conform=True)       # recon-all's grid, in memory
r = lx.freesurfer.mri_convert("bold.nii.gz", "t1w-space.nii.gz", apply_transform="bold2t1w.lta", reslice_like="sub-01_T1w.nii.gz")
r = lx.freesurfer.mri_convert("dicom/IM-0001.dcm", "series.nii.gz")    # the series that this file is of
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriConvertResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Image` or `Path` | The volume that is written. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_convert [options] <image> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_convert` | Python | Meaning |
|---|---|---|
| `-it`, `--in_type` | `in_type` | The input's format, when its name does not say it. |
| `-ot`, `--out_type` | `out_type` | The output's format, when its name does not say it. |
| `-c`, `--conform` | `conform=True` | On recon-all's grid: 256 voxels of 1 mm a side, coronal slices, one byte a voxel. |
| `--conform-dc` | `conform_dc=True` | The same with the input's own axes. |
| `-cm`, `--conform_min` | `conform_min=True` | The same with voxels of the input's smallest side. |
| `-cs`, `--conform_size` | `conform_size` | The same with voxels of so many mm. |
| `--cw256` | `cw256=True` | 256 voxels a side with `conform_min` or `conform_size`, whatever the head's size. |
| `-rl`, `--reslice_like` | `reslice_like` | The output gets this volume's grid. |
| `--like` | `like` | The output gets this volume's grid and header, and one frame. |
| `-tt`, `--template_type` | `template_type` | That volume's format, when its name does not say it. |
| `-at`, `--apply_transform`, `-T` | `apply_transform` | Puts the volume through this transform. |
| `-ait`, `--apply_inverse_transform` | `apply_inverse_transform` | Puts it through the inverse of this one. |
| `--devolvexfm` | `devolvexfm` | Takes that transform for this subject's Talairach transform, and the centres of the volumes out of it. |
| `-rt`, `--resample_type` | `resample_type` | How a value between voxels is made (`interpolate`: trilinear). |
| `-odt`, `--out_data_type` | `out_data_type` | The output's type. |
| `-ns`, `--no_scale` | `no_scale` | 1: values are not scaled to fit the output's type. |
| `-sc`, `--scale` | `scale` | Every value times this number. |
| `-osc`, `--out-scale` | `out_scale` | The same, after everything else. |
| `--rescale` | `rescale` | Scales the values so that their mean is this number. |
| `--rescale-voxel` | `rescale_voxel` | Divides the output by the value of this voxel. |
| `-ut`, `--upper_thresh` | `upper_thresh` | Values above this are set to it. |
| `--invert_contrast` | `invert_contrast` | Exchanges bright and dark in the values above this, of a volume of one byte a voxel. |
| `-oval`, `--outside_val` | `outside_val` | The value of voxels that the input does not reach, above 0 (0). |
| `--fwhm` | `fwhm` | Smooths the volume, by so many mm. |
| `-f`, `--frame` | `frames` | These frames alone, from 0. |
| `--mid-frame` | `mid_frame=True` | The frame in the middle alone. |
| `-nth`, `--nth_frame` | `nth_frame` | Reads this frame alone. |
| `--nskip` | `nskip` | Leaves out so many frames at the start. |
| `--ndrop` | `ndrop` | Leaves out so many frames at the end. |
| `--fsubsample` | `fsubsample` | The frames from the first, in steps of the second, up to the third (-1: the last). |
| `--split` | `split=True` | Each frame into a file of its own (`<output>0000.<ending>` and on), and no `output`. |
| `-vs`, `--voxsize`, `-voxsize` | `voxsize` | The voxels' sides, in mm. |
| `-ds`, `--downsample`, `-downsample` | `downsample` | The voxels' sides times these numbers. |
| `-ds2`, `--downsample2` | `downsample2=True` | Joins two voxels along each axis into one. |
| `--upsample` | `upsample` | Cuts each voxel into so many along each axis. |
| `--reduce` | `reduce` | Halves the volume's sides so many times, smoothing first. |
| `--antialias` | `antialias=True` | Smooths first where `voxsize` makes voxels larger. |
| `-r`, `--reorder` | `reorder` | The axes in another order: 1, 2 and 3, negative for the other direction. |
| `-r4`, `--reorder4` | `reorder4` | The same with the frames as the fourth. |
| `--shift` | `shift` | Shifts the voxels along the axes. |
| `--crop` | `crop` | Cuts out a box around this voxel. |
| `--cropsize` | `cropsize` | The box's sides (256 each). |
| `--slice-crop` | `slice_crop` | The slices from the first to the second alone. |
| `--cutends` | `cutends` | Leaves out so many slices at both ends. |
| `--slice-reverse` | `slice_reverse=True` | The slices in the reverse order. |
| `--slice-bias` | `slice_bias` | A brightness that changes along the slices. |
| `--left-right-reverse` | `left_right_reverse=True` | Exchanges left and right in the header. |
| `--left-right-reverse-pix` | `left_right_reverse_pix=True` | Exchanges left and right in the voxels. |
| `--left-right-swap-label` | `left_right_swap_label=True` | Gives each label of a segmentation the other side's number. |
| `--left-right-swap-label-table` | `left_right_swap_label_table` | The same by tables of one's own: the left hemisphere's labels and the right's, as text. |
| `--left-right-mirror` | `left_right_mirror` | Makes the other half a mirror of this one. |
| `--left-right-keep` | `left_right_keep` | Keeps this half alone. |
| `--flip-cols` | `flip_cols=True` | The columns in the reverse order. |
| `-io`, `--in_orientation` | `in_orientation` | The input's orientation, in three letters (`RAS`: right, anterior, superior first), whatever its header says. |
| `-oo`, `--out_orientation` | `out_orientation` | The output's orientation. |
| `-iis`, `--in_i_size` | `in_i_size` | The input's voxels' side along the first axis, whatever its header says. |
| `-ijs`, `--in_j_size` | `in_j_size` | Along the second. |
| `-iks`, `--in_k_size` | `in_k_size` | Along the third. |
| `-iid`, `--in_i_direction` | `in_i_direction` | The direction of the input's first axis. |
| `-ijd`, `--in_j_direction` | `in_j_direction` | Of its second. |
| `-ikd`, `--in_k_direction` | `in_k_direction` | Of its third. |
| `-ic`, `--in_center` | `in_center` | The input's centre. |
| `-dic`, `--delta_in_center` | `delta_in_center` | Moves the input's centre by so much. |
| `-ois`, `--out_i_size` | `out_i_size` | The output's voxels' side along its first axis. |
| `-ojs`, `--out_j_size` | `out_j_size` | Along the second. |
| `-oks`, `--out_k_size` | `out_k_size` | Along the third. |
| `-oid`, `--out_i_direction` | `out_i_direction` | The direction of the output's first axis. |
| `-ojd`, `--out_j_direction` | `out_j_direction` | Of its second. |
| `-okd`, `--out_k_direction` | `out_k_direction` | Of its third. |
| `-oni`, `-oic`, `--out_i_count` | `out_i_count` | The output's number of voxels along its first axis. |
| `-onj`, `-ojc`, `--out_j_count` | `out_j_count` | Along the second. |
| `-onk`, `-okc`, `--out_k_count` | `out_k_count` | Along the third. |
| `-oc`, `--out_center` | `out_center` | The output's centre. |
| `--sphinx` | `sphinx=True` | The animal lay on its front: turns the header's axes. |
| `--autoalign` | `autoalign` | A matrix of the scanner's automatic alignment, as text, kept in the output's header. |
| `-tr` | `tr` | The repetition time in the output's header, in ms. |
| `-te` | `te` | The echo time, in ms. |
| `-TI` | `ti` | The inversion time, in ms. |
| `-flip_angle` | `flip_angle` | The flip angle. |
| `--ctab` | `ctab` | The output gets this table of names and colours. |
| `--no-ctab`, `--remove-ctab` | `no_ctab=True` | The output gets none. |
| `--erode-seg` | `erode_seg` | Takes so many layers of voxels off each region of a segmentation. |
| `--dil-seg` | `dil_seg` | Adds so many layers to each. |
| `--dil-seg-mask` | `dil_seg_mask` | Adds them only where this volume is not 0. |
| `--delete-cmds` | `delete_cmds=True` | Leaves the commands that made the volume out of the file. |
| `--new-transform-fname` | `new_transform_fname` | The name of the Talairach transform that the output's header holds. |
| `-nc`, `--nochange` | `nochange=True` | Keeps the input's type, whatever the grid it is put on has. |
| `-so`, `--store_orig_ras2vox` | `store_orig_ras2vox=True` | Keeps the input's own coordinates in the header. |
| `--force_ras_good` | `force_ras_good=True` | Goes on with FreeSurfer's standard orientation where the input says none. |
| `--no-dwi` | `no_dwi=True` | Does not read a diffusion series' directions. |
| `--bvec-scanner` | `bvec_scanner=True` | Those directions in scanner coordinates. |
| `--bvec-voxel` | `bvec_voxel=True` | Those directions along the voxels' axes. |
| `--no-rescale-dicom` | `no_rescale_dicom=True` | DICOM values without the header's slope and intercept. |
| `--no-analyze-rescale` | `no_analyze_rescale=True` | ANALYZE values without the header's scale. |
| `--first-dicom` | `first_dicom` | The name of the series' first file is written to this one. |
| `--mra`, `--auto-slice-res` | `mra=True` | The distance between slices from the DICOM header's slice thickness. |
| `-dcm2niix`, `-dicomread3`, `--dcm2niix`; `-no-dcm2niix` | `dcm2niix=True`; `False` | Reads DICOM by dcm2niix's way (it does). |
| `-zgez`, `--zero_ge_z_offset`; `-nozgez` | `zgez=True`; `False` | Sets the offset of a GE volume's slices to 0. |
| `--in_stats_table` | `in_stats_table=True` | The input is a table of statistics. |
| `--out_stats_table` | `out_stats_table=True` | The output is one. |
| `<image>` | `image` | The volume: a file, one file of a DICOM series, or an image in memory. |
| `<output>` | `output` | The volume that is written. Without a name it comes back in memory. |
| `-i`, `-o`, `--input_volume`, `--output_volume` | | `image` and `output`. |
| `--nthreads`, `--threads` | `n_threads` | |
| `-dsold`, `--downsampleold`, `-downsampleold` | | An older name of `downsample`. |
| `--no-dcm2niix`, `--no_zero_ge_z_offset` | | `dcm2niix=False` and `zgez=False`. |
| `-ini`, `-iic`, `--in_i_count`, `-inj`, `-ijc`, `--in_j_count`, `-ink`, `-ikc`, `--in_k_count` | | The extent of a file without a header of its own: use the command line. |
| `-il`, `--in_like`, `-roi`, `--roi`, `-fp`, `--fill_parcellation`, `-zo`, `--zero_outlines`, `-sp`, `--smooth_parcellation`, `-cf`, `--color_file`, `-nt`, `--no_translate`, `-sn`, `--subject_name`, `-gis`, `--gdf_image_stem`, `-cg`, `--crop_gdf` | | Read outlines drawn by hand (`.gdf`, `.otl`): use the command line. |
| `--ascii`, `--ascii+crsf`, `--ascii-fcol` | | Write the voxels as text: use the command line. |
| `-ii`, `-oi`, `-ti`, `-is`, `-os`, `-im`, `-om`, `--in_info`, `--out_info`, `--template_info`, `--in_stats`, `--out_stats`, `--in_matrix`, `--out_matrix`, `-po`, `--parse_only`, `-ro`, `--read_only`, `-nw`, `--no_write` | | Reports, and runs that write nothing: `mri_info` says what a volume is. |
| `-createBIDS`, `--createBIDS`, `-dcm2niix-createBIDS`, `--dcm2niix-createBIDS`, `-dcm2niix-no-ForceStackSameSeries`, `-dcm2niix-singlefile`, `-dcm2niix-outdir`, `-dcm2niix-info-dump`, `-dcm2niix-dicom-flist`, `-dcm2niix-opts` | | Dcm2niix's own settings: use the command line. |
| `-siemens-ascii-dump`, `-siemens-ascii-alt-dump`, `-dicomread2`, `-dicomread0`, `-siemensBVecsCross`, `-no-siemensBVecsCross`, `--status`, `--statusfile`, `--sdcmlist`, `--nslices-override`, `--ncols-override`, `--nrows-override`, `--mosaic-fix-noascii` | | Settings of the older DICOM readers: use the command line. |
| `--bfile-little-endian`, `--nspmzeropad`, `--out_nspmzeropad`, `--in_nspmzeropad`, `--no-strip-pound` | | Settings of formats and names of their own: use the command line. |
| `--debug`, `--diag`, `--diag-debug` | | What the program says while it runs. |
| `-version2`, `-u`, `--usage`, `--help`, `-h` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_convert`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-679**: a GDF crop box (MIN_CROP, MAX_CROP, with mri_convert's cropping) outside the integer range, or NaN, becomes the lowest integer.
- **FS-843**: reordering a volume's axes (MRIreorder, mri_convert -r): dimension numbers other than 1, 2 and 3 whose sizes' product and sum both come to 6 in 32-bit arithmetic pass FreeSurfer's check and crash the program.
- **FS-937**: reordering all four dimensions of a volume (mri_convert --reorder4) with an order value outside 1 to 4: FreeSurfer reads memory outside its arrays for the result's extents and the voxels' places (undefined behaviour: memory contents or a crash).
- **FS-938**: reordering all four dimensions of a volume (mri_convert --reorder4) with an order that repeats a dimension: FreeSurfer silently makes a volume with that dimension twice, each voxel at the place its repeated index gives (a place reached several times keeps the last value, the others stay 0).
- **FS-944**: reading a GE ROI series (mri_convert --roi): a named file that ends before the image's width or height (shorter than 16 bytes) gives a width or height from memory contents.
- **FS-949**: mri_convert --in_stats_table reads a .csv table twice, as CSV and then in FreeSurfer's own table format, and keeps the second: a CSV table fails to load or gives another table.
- **FS-950**: mri_convert --in_stats_table of a .tsv or .tac table writes the table's volume to junk.mgz in the working directory (replacing a file of that name).
- **FS-1031**: mri_convert --in_stats_table of a file name without an extension crashes.
- **FS-1035**: mri_convert --in_stats_table of an empty .csv table (no line) crashes.
- **FS-1036**: mri_convert --in_stats_table of a .csv table with a row of fewer fields than its first line reads past the row (a crash or memory contents read as numbers).
- **FS-1037**: mri_convert --in_stats_table of a .tac table of one column reads a second column's name from memory contents (a crash or a comparison of memory).
- **FS-1038**: mri_convert's --rescale, -sc (--scale), -osc (--out-scale), --rescale-voxel and -dcm2niix-opts crash when the command line ends before their arguments.
- **FS-1039**: mri_convert copies a name argument of 1,024 bytes or more (2,000 or more for --new-transform-fname) past the end of its buffer (a crash or corrupted memory).
- **FS-1040**: mri_convert --rescale-voxel with an index that is not a number uses memory contents for that index.
- **FS-1041**: mri_convert -f (--frame) with more than 2,000 frame numbers writes them past the end of its list (a crash or corrupted memory).
- **FS-1042**: mri_convert --debug crashes when debug.gdb cannot be created in the working directory.
- **FS-1043**: mri_convert --left-right-reverse crashes when no axis of the input volume points left or right.
- **FS-1044**: mri_convert --new-transform-fname with a name of 1,024 bytes or more writes it past the volume's transform-name field (corrupted memory or a crash).
- **FS-1045**: mri_convert's warning that a volume's axes are not orthogonal never checks the second against the third axis (it checks the first against the third twice): a volume whose only non-orthogonal pair is the second and third gets no warning.
- **FS-1046**: mri_convert --invert_transform of a linear transform without a source geometry and with a name of 505 bytes or more writes the name of the volume it then looks for past its buffer (corrupted memory or a crash).
- **FS-1047**: mri_convert --like (--out_like) crashes when the volume it names cannot be read, where the input is resampled into it (with or without a transform).
- **FS-1048**: mri_convert applying a nonlinear morph inverted (-ait) writes the result also to t.mgz in the working directory (replacing a file of that name).
- **FS-1049**: mri_convert --ascii, --ascii+crsf and --ascii-fcol crash when the output file cannot be created.
- **FS-1050**: mri_convert --out_stats_table crashes after creating the output file when no table can be made from the volume (its --like template cannot be read or does not fit the volume).
- **FS-1051**: mri_convert --split writes a frame's file name of 1,024 bytes or more past its buffer (corrupted memory or a crash).
- **FS-1052**: mri_convert crashes when a step gives no volume and the program goes on with it (an upper threshold, upsampling, a label swap, a reduction, a crop, a downsampled template, a morph that cannot be applied, a frame copy).
- **FS-1053**: mri_convert --upsample, --conform and --downsample (-ds, -dsold) print the new volume's geometry with a validity flag (valid) that FreeSurfer never sets: the printed value is memory contents.
- **FS-1054**: mri_convert reading an outline (.otl) series whose slice file does not start with GDF FILE VERSION (an empty file or a folder included) crashes while it prints its error message (a segmentation fault); corrected: the message otl slice <n> does not appear to be a GDF file and status 1.
- **FS-1055**: mri_convert reading an outline (.otl) series with an outline of the colour table's entry 5307 (rh-unc in FreeSurferColorLUT.txt): that entry's score is never reset from one voxel to the next, so it adds up over the slice (scanned column by column) and the label takes every voxel scanned after its sum passes their own scores; its value before the first voxel is memory never written (0 under reproduce); corrected: each voxel scored afresh.
- **FS-1056**: mri_convert reading an outline (.otl) series: an outline point of a known label with a coordinate outside 0 to 511 is written outside a 512 x 512 array of FreeSurfer's (undefined behaviour; the array is never read, and the official build leaves it and its writes out, so its results do not change); not written in larmorx.
- **FS-1057**: mri_convert reading an outline (.otl) series into a volume less than 171 voxels wide or high (its size from --in_like) reads the labels of the voxels whose place in the outlines' 512 x 512 space falls outside the outline field (twice the volume's width by twice its height) from memory FreeSurfer does not own (arbitrary labels or a crash); 0 there in larmorx.
- **FS-1058**: mri_convert reading an outline (.otl) series into a volume whose width (height) does not divide 512 samples the outlines' 512 x 512 space at whole steps of 512 divided by the width, rounded down: a width of 300 samples the first 300 columns only, and a width above 512 samples the first column for every voxel; kept until measured on real outline files (rule D).
- **FS-1059**: mri_convert reading an outline (.otl) series weighs a voxel's diagonal neighbours as its side neighbours (0.5) when it chooses the voxel's label from the outlines' claims, though FreeSurfer defines a diagonal weight of 0.707 for them; kept until measured on real outline files (rule D).
- **FS-1060**: mri_convert reading an outline (.otl) series checks for an exterior or cortex label that follows other labels with an inverted condition: its warning (label ... following non-exterior labels in slice <n>) is printed for a label that follows one holding all four words Exterior, exterior, Cortex and cortex, never where it is meant; corrected: printed when a label holding Exterior, exterior, Cortex or cortex follows another label.
- **FS-1141**: mri_convert reading an outline (.otl) series of ascii points: a point line that does not hold two numbers leaves the coordinates it lacks as memory never written; 0 in larmorx.
- **FS-1142**: mri_convert reading an outline (.otl) series with a slice count below 1 (--in_k_count 0) prints its error couldn't find any file between <first> and <last> with a first name never written (memory contents); printed empty in larmorx.
- **FS-1143**: mri_convert reading an outline (.otl) series keeps every slice file open: past the process's limit of open files (1,024 by default) the later slices are left empty, without a message; every slice read in larmorx.
- **FS-1144**: mri_convert reading an outline (.otl) series fills each outline's region with a recursion as deep as the region is large: a region of more than about 170,000 places of the outline field (twice the volume's width by twice its height; an outline whose seed lies outside it, or an outline of no points, in a volume 256 voxels wide or more) overflows a default 8 MiB stack and the program crashes; filled in larmorx.
- **FS-1145**: mri_convert reading an outline (.otl) series into a volume whose outline field (twice its width by twice its height, 75 bytes a place) passes the machine's memory: FreeSurfer's outcome depends on the machine (an error, or the program killed); refused in larmorx as by a machine without that memory (error allocating claim field).
- **FS-1829**: recon-all's error file names another command than the one that failed: mri_watershed for the mri_em_register before it (-skullstrip), the command before for bbregister, mri_convert, mri_normalize and mri_mask on a second image (-T2pial, -FLAIRpial); corrected: the command that failed.
- **FS-2082**: make_upright does not notice when mri_convert or mri_robust_register fails: it prints 'make_upright done' and ends with status 0, so recon-all -base goes on without the transform; corrected: the failed program's status.
- **FS-2103**: mri_convert of a DICOM series that gives several images (the echoes, phases or scales of one enhanced file, or --dcm2niix-no-ForceStackSameSeries) writes the images as they were read: the options that change an image reach the last one only, and one that makes a new volume (-c, --out_orientation, -odt, ...) ends in memory contents or a crash; larmorx applies the options to every image by default (reproduce: the images as read, and status 139 where FreeSurfer writes freed memory), noted.
- **FS-2104**: the names mri_convert gives the several images of a DICOM series: two images with the same ending are written into one file, the second over the first; a folder's name with .gz or a name without an extension gives a wrong name; larmorx numbers equal names and looks at the file's own name only (reproduce: FreeSurfer's names), noted.
- **FS-2105**: every program but mri_convert that reads a DICOM file whose series gives several images takes the last one without a word (of an enhanced file with magnitude and phase images, the phase); kept in both modes, noted: convert the series with mri_convert and choose the file.
- **FS-2108**: an option in mri_convert's --dcm2niix-opts without '=', or a comma in the folder of --dcm2niix-outdir, crashes the program (status 139); larmorx says which option has no value, status 1, and takes the folder's name whole (reproduce: status 139), noted.
- **FS-2109**: mri_convert --dcm2niix-singlefile ignores every other option of dcm2niix without a word (--dcm2niix-opts, --dcm2niix-outdir, -dcm2niix-createBIDS, --dcm2niix-no-ForceStackSameSeries, --dcm2niix-info-dump); larmorx follows them by default (reproduce: ignored), noted.
- **FS-2110**: a DICOM file whose series gives no image ends every program with status 1 and no error message (mri_convert --in_info -ro, where the converter ended well: a crash, status 139); larmorx says that no image could be made from it, status 1 (reproduce: FreeSurfer's end), noted.
- **FS-2111**: mri_convert --dcm2niix-info-dump of a DICOM series that gives no image crashes (status 139) and leaves an empty file; larmorx ends with an error, status 1 (reproduce: status 139), noted.
- **FS-2112**: mri_convert --first-dicom ends with 'ERROR: there is no first dicom file', status 1, for every DICOM file: the default reader never tells the first file; larmorx writes it by default (reproduce: the error), noted.
- **FS-2113**: mri_convert's options for FreeSurfer's older DICOM loaders (-dicomread0, -dicomread2, --sdcmlist, --auto-slice-res, --swap-slice-res, ...) do nothing without --no-dcm2niix, and nothing says so: with --sdcmlist the whole folder's series is read, not the files of the list; larmorx reads the files of the list by default (reproduce: the folder's), the other options are kept in both modes, noted.
- **FS-2114**: mri_convert --dcm2niix-dicom-flist with a list whose name does not end in .txt ends with 'Unable to find any DICOM images in <list>'; larmorx reads the list whatever its name by default (reproduce: FreeSurfer's message), noted.
- **FS-2116**: one of several images of a DICOM series that no FreeSurfer volume can hold (colour): mri_convert crashes (status 139) when it writes them, or writes none at all when it is the last; larmorx leaves that image out, with the reader's message (reproduce: FreeSurfer's end), noted.
- **FS-2117**: mri_convert --dcm2niix-info-dump says 'AcquisitionType unknown' for a series that tells it is 2D; larmorx says 2D by default (reproduce: unknown), noted.
- **FS-2120**: mri_convert --no-rescale-dicom (or FS_RESCALE_DICOM=0) does nothing for the default DICOM reader: the values come out scaled all the same, and only NII_RESCALE_OFF, which no text names, turns it off; larmorx leaves the values as they are by default (reproduce: scaled), noted.
- **FS-2121**: mri_convert --bvec-scanner (or FS_DESIRED_BVEC_SPACE=1) does nothing for the default DICOM reader: the gradient directions stay along the image's axes; larmorx gives scanner directions by default (reproduce: the image's), noted.
- **FS-2122**: mri_convert --dcm2niix-opts f=<pattern>: %f, the name of the folder of the files, gives nothing; larmorx gives the folder's name by default (reproduce: nothing), noted.
- **FS-2125**: FreeSurfer's own reading of a DICOM series (mri_convert --no-dcm2niix) sorts two files of one place and number by their acquisition time, but reads the series time (0008,0031) for it: the same for both, or, where the file has none, memory never set; corrected: the acquisition time (0008,0032).
- **FS-2126**: FreeSurfer's oldest reading of a DICOM series (mri_convert --no-dcm2niix -dicomread0) of a first file without its place (0020,0032), or with fewer than three numbers in it: the volume's centre is computed from memory never set; larmorx takes 0 for each number the file does not tell in both modes, noted.
- **FS-2193**: mri_convert --left-right-swap-label-table: a second table that cannot be read crashes the swap of the labels (status 139), a first one gives the built-in swap in place of the tables; larmorx names the table and ends with an error.
- **FS-1743**: mri_convert --like of a volume of several frames makes a volume of one frame on the other's grid and writes the later frames past its end (a crash); larmorx gives every frame.
- **FS-1744**: mri_convert --downsample with a factor that does not divide the volume's extent reads voxels past the volume's end (a crash, or nothing seen: the values are not used); larmorx does not read them.
- **FS-1745**: mri_convert --like without a transform puts the input where its file says it lies: what the command line says of the input's voxel sizes, directions and centre (-iis, -iid, -io, -ic, -dic, --left-right-reverse, ...) is not seen; larmorx uses it.
- **FS-2015**: FreeSurfer's own reading of a Siemens DICOM series (mri_convert --no-dcm2niix) with a file whose header does not read (its diffusion direction missing): FreeSurfer goes on without the list and crashes (status 139); by default an error, no volume.
- **FS-2016**: FreeSurfer's own reading of one frame (mri_convert -nth) of a Siemens DICOM series with fewer files than that number: FreeSurfer reads past its list and crashes; by default the error of a frame that is not there, no volume.
- **FS-2017**: FreeSurfer's own reading of one frame (mri_convert -nth) of a Siemens mosaic series: every frame is written, into a volume of one frame (memory it does not own from the second on); by default the frame asked for.
- **FS-2139**: FreeSurfer's own reading of a DICOM series (mri_convert --no-dcm2niix) of GE without diffusion elements, or of a maker it does not know: an error for every file (ERROR: GetDICOMInfo(): dcmGetDWIParams()), and the b-value and field of view are memory never written (or the last file's); corrected: no diffusion weighting.
- **FS-2143**: mri_convert -dicomread0 on a folder of several studies: the file asked for is never found among them (its name is compared with one that has two slashes), so the first study is always read; corrected: the file's own.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
