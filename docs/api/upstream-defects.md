# Upstream defects: corrected by default, reproduced on request

Some of the programs larmorx reproduces have deterministic defects that change their results:
AFNI's 3dTshift flips the sign of data with a negative `scl_slope`, mcflirt starts the last
volume of a series from the identity, fMRIPrep differentiates its field maps along the wrong
axis in standard space. larmorx corrects such defects by default and says so when a correction
changed a result; a compatibility switch reproduces the original bit for bit (decision D13,
[decision log](../decision-log.md), 2026-10-11). Every defect found is in the
[register](../findings/upstream-defects.md), with an ID (`FSL-01`, `PIPE-03`, ...), its
evidence and what it does to fMRIPrep users.

Crashes, out-of-bounds reads, races and nondeterminism are never reproduced: larmorx gives a
defined result or refuses with a message, whatever the switch says
([porting guide](../porting-guide.md) §8).

## Choosing

| Interface | Default | Reproduce the original |
|---|---|---|
| Python | `upstream_defects="fix"` | `upstream_defects="reproduce"` on the call |
| Command line | `--upstream-defects fix` before the family, or `LARMORX_UPSTREAM_DEFECTS` unset, empty or `fix` | `--upstream-defects reproduce` before the family (or `LARMORX_UPSTREAM_DEFECTS=reproduce`) |
| Rust | `UpstreamDefects::Fix` (`Default`) | `UpstreamDefects::Reproduce` in the tool's options |

```python
import larmorx as lx

img = lx.afni.tshift("bold.nii.gz", slice_times="alt+z")                    # corrected
afni = lx.afni.tshift("bold.nii.gz", slice_times="alt+z", upstream_defects="reproduce")
```

```bash
larmorx --upstream-defects reproduce mri hmc -in bold.nii.gz -reffile ref.nii.gz -mats
```

- **One switch per call.** It restores all of a tool's reproduced defects at once: comparing
  with the original needs all of them together.
- **The command line takes an option before the family** (`larmorx --upstream-defects reproduce
  <family> <tool> ...`), where no option of the original program stands, or the environment
  variable `LARMORX_UPSTREAM_DEFECTS`, as it takes `--implementation` or `LARMORX_IMPLEMENTATION`;
  the option wins over the variable. Any other value is an error (exit code 2). The Python API
  ignores the variable (no global configuration, CLAUDE.md rule 6); `larmorx.cli.run`, which runs
  the command line in process, reads it.
- **Replicas** receive the same choice: the replica programs (`larmorx-nc`, `larmorx-gpl`) take
  `--upstream-defects` before the family as `larmorx` does, and `larmorx` and the Python wrappers
  pass the choice to them as `LARMORX_UPSTREAM_DEFECTS`; the AFNI replicas, built in, get it in
  their settings table (their `++ upstream defects: fix (LARMORX_UPSTREAM_DEFECTS)` line names the
  variable however the choice was given: the option sets that variable's setting). Replicas share
  the corrected default, and with `reproduce` give exactly the original's result (decision log,
  "D13's details"): the 3dTshift replica corrects the same defects as the clean-room original by
  default (2026-10-12), and with `reproduce` writes AFNI's output bytes.
- **The last bits of the C library's functions** (GLIBC-07) follow this choice too: exactly rounded with
  `fix`, the original's with `reproduce`. FreeSurfer's exact replicas can choose them apart, with
  `--rounding auto|exact|original` before the family (`LARMORX_ROUNDING`): `auto`, the default, is the
  rule above but for `mri_watershed`, `mris_fix_topology` and `mris_register`, which take FreeSurfer's
  functions with `fix` too, because their searches end elsewhere for one last bit (the user, 2026-12-23).
  GLIBC-07 is named only where the choice follows the defects' mode.

## Warnings

A defect is named when it changed this result (`fix`), or when the correction would have
changed it (`reproduce`); nothing is said when the two would agree. Some of the originals' oddities
larmorx keeps with either choice: pipelines rely on them, or a correction was measured and brought
nothing. Where one touched the result, the notice says so and promises no other result:
`... kept: <what it did> [as the original]`.

- **Python:** `lx.UpstreamDefectWarning`, a `UserWarning` with the attributes `entry`
  (`"FSL-01"`), `tool`, `mode` (`"fix"`, `"reproduce"`, or `"kept"` for one that neither corrects) and `detail`:

  ```python
  import warnings
  warnings.filterwarnings("ignore", category=lx.UpstreamDefectWarning)   # silence them
  warnings.filterwarnings("error", category=lx.UpstreamDefectWarning)    # or make them errors
  ```

- **Command line:** one line on standard error per defect,

  ```
  larmorx: upstream defect FSL-01 (mcflirt) corrected: the last volume (239) starts the first
  stage from volume 238's result, like the others; mcflirt starts it from the identity
  [LARMORX_UPSTREAM_DEFECTS=reproduce gives mcflirt's result]
  ```

  (on one line; `larmorx afni 3dTshift` writes it as an AFNI warning, `*+ WARNING: upstream
  defect ...`). The Python wrappers turn such lines from a replica into
  `UpstreamDefectWarning`s.

## What is corrected

| ID | Original | larmorx | The original's defect | larmorx's default |
|---|---|---|---|---|
| PIPE-03 | fMRIPrep `ResampleSeries` | `lx.transforms.resample_series` | the field map's Jacobian is the gradient along the *target* axis with the source's phase-encoding index, in target voxels: right only when the target's axes are the source's (the native boldref) | `1 + ∇vsm · ∂t/∂s_pe`: the derivative along the phase-encoding direction mapped into the target grid; on the source's own grid, fMRIPrep's value bit for bit ([resample-series.md](resample-series.md)) |
| PIPE-04 | nitransforms | `lx.transforms.load_itk_composite`, `load_transforms`, `resample_series` | a composite `.h5` file's transforms are read in name order (`"10"` before `"2"`) | numeric order |
| PIPE-17 | nitransforms | `lx.transforms.load_itk_composite`, `load_transforms` | the first group of an `.h5` file is skipped as if it were the composite: a file of one transform fails, one of several without a composite loses its first, an empty composite fails | the first group read when it is not a composite; an empty composite is the identity |
| PIPE-18 | niworkflows `IntraModalMerge` | `lx.niworkflows.intra_modal_merge` | `grand_mean_scaling` indexes the series with a mask of the wrong shape: numpy's `IndexError` for every series of two or more volumes | rule A: each volume scaled by the largest median over its own in the mask, with a warning |
| PIPE-19 | niworkflows `IntraModalMerge` | `lx.niworkflows.intra_modal_merge` | a 6- or 7-dimensional image passes the check for more than four dimensions and is averaged over its fourth axis | rule B: niworkflows' own error |
| PIPE-20 | fMRIPrep `DistortionParameters` | `lx.transforms.distortion_parameters`; larmorprepx's `bold_fit_fieldmap`, `resampling_fieldmap` | a missing readout time or phase-encoding direction becomes undefined outputs: the run is resampled without its field map, the report still names the correction | the interface: rule C (its documented design) with a warning; larmorprepx's pipeline: rule B, fMRIPrep's own "Missing readout time information" error |
| PIPE-21 | fMRIPrep `ReconstructFieldmap` | `lx.transforms.reconstruct_fieldmap` | the field on the target projected into the field map's space and made positive (a LAS target's voxels reversed), while the resampler reads it on the target's grid: up to 159 Hz on a synthetic LAS target | rule A: the values on the target's grid |
| PIPE-23 | nipype `is_outlier` (`NonsteadyStatesDetector`) | `lx.niworkflows.is_outlier`, `nonsteady_states_detector` | a median absolute deviation of 0 makes the values at the median 0/0, NaN outliers: every leading volume non-steady | rule A: a z-score of 0 at the median |
| PIPE-24 | niworkflows `ValidateImage` | `lx.niworkflows.validate_image` | nibabel's `get_xyzt_units` raises `KeyError` for a spatial unit code 4 to 7 | rule A: the translation reported in mm |
| PIPE-25 | fMRIPrep `get_estimator` | larmorprepx's `map_fieldmap_estimation` | with several `B0FieldIdentifier` values on the sources, the estimator is named after one in a set's order; a run whose `B0FieldSource` is another gets none | rule A: the alias reaches its estimator, with a warning |
| PIPE-26 | niworkflows `DerivativesDataSink` | `lx.niworkflows.derivatives_data_sink` | with two or more list-valued entity inputs the files are matched to the names in a Python `set`'s order | the entities' sorted order, with a warning (nondeterminism is never reproduced) |
| PIPE-27 | niworkflows `DerivativesDataSink` | `lx.niworkflows.derivatives_data_sink` | "from float32 to float32": the original type named twice | rule A (a message): the new type |
| PIPE-28 | niworkflows `DerivativesDataSink` | `lx.niworkflows.derivatives_data_sink` | fewer `compress` values than files (but more than one): Python's `IndexError` | rule B: a `ValueError` |
| PIPE-29 | niworkflows `DerivativesDataSink` | `lx.niworkflows.derivatives_data_sink` | values out of the integer type's range and NaN cast with numpy's cast (undefined in C) | D13's rule: clamped (NaN to 0) with a warning |
| PIPE-30 | niworkflows `DerivativesDataSink` | `lx.niworkflows.derivatives_data_sink` | the header fix sets four voxel sizes on an image that is not 4-D: nibabel's `HeaderDataError` | rule A: the fourth size only on a 4-D image, the sidecar with the value |
| PIPE-31 | fMRIPrep `init_single_subject_wf` | larmorprepx's `split_precomputed`, `plan_fieldmap_estimation` | derivatives lacking the field map, reference or coefficients file stop the graph's construction with a bare `KeyError` | rule B: a `ValueError` naming the identifier and the files |
| PIPE-32 | fMRIPrep `map_fieldmap_estimation` | larmorprepx's `map_fieldmap_estimation` | every participant of a run goes into sdcflows' one registry: a second participant with a `B0FieldIdentifier` an earlier one used stops it with `KeyError: "'<id>' is already  in mapping"` | rule A: each participant searched in its own registry (automatic names kept), entries added to the shared one where free, with a warning |
| PIPE-33 | niworkflows `IntensityClip` | `lx.niworkflows.intensity_clip` (and the workflows that call it) | an image constant between its percentiles divided by its maximum, 0: NaN, cast to `int16`/`uint8` by an undefined conversion (0 on x86-64) | rule B: a `ValueError` |
| PIPE-34 | niworkflows `RobustAverage` | `lx.niworkflows.robust_average` | a gathered volume whose mean is 0 after the clipping is divided by it: NaN or infinite voxels, registered and averaged | rule B: a `ValueError` naming the volumes |
| PIPE-37 | pybids `BIDSLayout` (`BIDSLayoutIndexer`) | `lx.bids.BIDSLayout` (and every layout larmorx builds: larmorprepx's `fmriprep_layout`, `collect_fieldmaps`, the BIDS app) | the index matches the entity patterns against each file's absolute path (`Entity.match_file`): below a folder named `func`, `sub-pilot` or `run-2` every file gets `datatype` `func`, `subject` `pilot` (its own label lost) or `run` 2; with the derivatives configuration (unanchored `den-`, `res-`, `desc-`, ...) below `golden-x` or `andres-lab` every file gets `den` or `res` | rule A: the patterns matched against the path below the root (`/`-rooted, as the ignore patterns), with a warning when that changed an entity |
| PIPE-40 | niworkflows `IntraModalMerge` | `lx.niworkflows.intra_modal_merge` | with `to_ras` the inputs are reoriented to RAS but `in_mask` is not, so `grand_mean_scaling` indexes the RAS series with the mask on the input's grid: numpy's `IndexError` when the shapes differ, a mirrored or permuted mask when they agree (its indexing fails anyway for two or more volumes: PIPE-18) | rule A: the mask reoriented with the series, with a notice |
| PIPE-41 | fMRIPrep `init_bold_confs_wf` | `larmorx.pipelines.larmorprepx.confounds.bold_confounds` | `merge_confound_metadata`'s third input is set to the tissue signals' metadata (`{"Method": "Mean"}` for `global_signal`, `csf`, `white_matter`, `csf_wm` and `tcompcor`) and then connected to the crown's metadata, which replaces it: the confounds' JSON never describes those five columns | rule A: the tissue signals' metadata kept beside the crown's |
| PIPE-43 | niworkflows `parse_formula` (`ExpandModel`) | `lx.niworkflows.parse_formula`, `expand_model` | the variables of each group of a model formula, and the columns `others` stands for, are ordered as a Python `set` of strings, whose order follows the process's hash seed: `ExpandModel` writes a variable's expansion columns in another order from one run to the next (`x_power2` before `x_derivative1_power2` in 169 groups of the 36 oracle files, after it in 155); the values do not depend on it | the first occurrence's order in both modes (never reproduced), with a notice where another set order would change the result |
| PIPE-44 | nipype `compute_noise_components` | `lx.confounds.compute_noise_components`, `compcor`, `acompcor`, `tcompcor`; `lx.niworkflows.robust_acompcor`, `robust_tcompcor` | a mask that gives no component (an empty mask with `components_criterion='all'`) ends the loop over the masks (`break`): the masks after it are skipped, their components and metadata lost, and when no component was found `failure_mode='NaN'` stops with `ValueError: need at least one array to concatenate` instead of returning | rule A: the loop goes on with the next mask |
| PIPE-45 | nipype `compute_noise_components` | `lx.confounds.compute_noise_components`, `compcor`, `acompcor`, `tcompcor`; `lx.niworkflows.robust_acompcor`, `robust_tcompcor` | only the voxels whose float sum over time is NaN are zeroed: a voxel holding an infinity (and no NaN) reaches the pre-filter and the SVD, which then fails (every component of the mask NaN with `failure_mode='NaN'`, or `ValueError: array must not contain infs or NaNs`), while a finite voxel whose float32 sum overflows both ways is zeroed | rule A: exactly the voxels holding a non-finite value are zeroed |
| PIPE-46 | nipype `compute_dvars` | `lx.confounds.compute_dvars`, `compute_dvars_node` | the voxel-wise standardisation, which runs whatever DVARS the caller asked for, turns numpy's floating-point warnings into errors: a voxel whose predicted difference SD is 0 (every series of two volumes; a robust SD of 0 kept by `remove_zerovariance=False`; an AR(1) estimate of exactly 1) stops the whole computation with `RuntimeWarning: divide by zero encountered in divide` (or `invalid value`), and every DVARS series is lost | rule A: the voxels whose predicted SD is 0 left out of the voxel-wise mean |
| PIPE-47 | nipype `compute_dvars` | `lx.confounds.compute_dvars`, `compute_dvars_node` | an AR(1) estimate above 1, which the float32 FFT's rounding gives for a series whose lag-1 autocorrelation is just below 1 (the exact Yule-Walker estimate of the biased autocorrelation is below 1), makes the predicted difference SD the square root of a negative number: every standardised and voxel-wise DVARS value is NaN, without an error | rule A (measured first): the AR(1) estimate clamped at 1 |
| PIPE-50 | nipype `compute_dvars` | `lx.confounds.compute_dvars`, `compute_dvars_node` | a voxel whose demeaned series is all zeros (an all-zero voxel, or a constant one whose `regress_poly(0)` residual rounds to exactly 0, kept by `remove_zerovariance=False`, nipype's function default) has the Yule-Walker equation `0 · a = 0`: with SciPy 1.15 nitime's solve returns NaN, which makes every standardised and voxel-wise DVARS value NaN without an error; with SciPy 1.18 it stops with `LinAlgError: A singular matrix detected.` | rule A: the minimum-norm solution 0, then PIPE-46's exclusion |
| PIPE-51 | nipype `TSNR` | `lx.confounds.tsnr` | the maps of a series stored as integers (tSNR, mean, standard deviation, the detrended series) are written in that integer type, quantized by nibabel's scaling (256 levels for uint8, 65,536 for int16): the check meant to switch the header to float32 for integer data never fires, as the data are float32 by then | rule A: the maps written as float32 |
| PIPE-52 | nipype `regress_poly` | `lx.confounds.regress_poly`, `compcor`, `acompcor`, `tcompcor` | the non-constant regressors it returns (CompCor's Legendre pre-filter file) are `X[:, :-1]`, the constant and every polynomial but the highest, not the polynomials of degree 1 to `d` | rule A: the polynomials of degree 1 to `d` |
| PIPE-53 | nipype `regress_poly`, `cosine_filter` | `lx.confounds.regress_poly`, `cosine_filter` | an `axis` other than the last takes that axis' length as the series' length but reshapes the data in memory order to rows of that length, so the series regressed are runs of consecutive values across voxels and volumes, without an error | rule B: a `ValueError` |
| PIPE-54 | nipype `compute_noise_components` | `lx.confounds.compute_noise_components`, `compcor`, `acompcor`, `tcompcor`; `lx.niworkflows.robust_acompcor`, `robust_tcompcor` | a `components_criterion` of 0 ends the loop over the masks at the first one, and a negative one other than -1 (`'all'`) slices columns off the end of each mask's components (`u[:, :-2]`) while marking none retained in the metadata; a count given as a float (6.0) stops with `TypeError` when an SVD fails with `failure_mode='NaN'` | rule B: 0 and negative criteria other than -1 refused; rule A: a float count by its integer part |
| PIPE-55 | nipype `compute_noise_components` | `lx.confounds.compute_noise_components`, `compcor`, `acompcor`, `tcompcor`; `lx.niworkflows.robust_acompcor`, `robust_tcompcor` | an empty mask with a `failure_mode` other than `'error'` returns an empty pre-filter basis, so when it is the last mask the cosine or polynomial basis is lost (CompCor's pre-filter file then holds no basis column) | rule A: the basis kept |
| PIPE-56 | nipype `CompCor` | `lx.confounds.compcor`, `acompcor`, `tcompcor` | the repetition time read from the header is converted from milliseconds but not from microseconds (`xyzt_units` usec): it is taken as that many seconds, which gives a cosine basis of millions of columns | rule A: microseconds converted |
| PIPE-57 | nipype `compute_noise_components` | `lx.confounds.compute_noise_components`, `compcor`, `acompcor`, `tcompcor`; `lx.niworkflows.robust_acompcor`, `robust_tcompcor` | a `filter_type` other than `'cosine'`, `'polynomial'` and `False` silently filters nothing, not even the mean, and a float32 series is then decomposed in single precision | rule B: a `ValueError` (`reproduce` of a float32 series refused: `sgesdd` not ported) |
| PIPE-58 | nipype `compute_noise_components` | `lx.confounds.compute_noise_components`, `compcor`, `acompcor`, `tcompcor`; `lx.niworkflows.robust_acompcor`, `robust_tcompcor` | `mask_names` shorter than the masks silently drops the masks without a name (`zip`): their components and metadata are not computed | rule B: a `ValueError` |
| PIPE-59 | nipype `compute_noise_components` | `lx.confounds.compute_noise_components`, `compcor`, `acompcor`, `tcompcor`; `lx.niworkflows.robust_acompcor`, `robust_tcompcor` | an SVD that fails with `failure_mode='NaN'` is replaced by `T` NaN singular values whatever the decomposition's size `min(T, N)`, and with `components_criterion='all'` by one NaN component while all `T` values are marked retained (CompCor's metadata then names every one after the first component) | rule A: `min(T, N)` NaN values |
| PIPE-60 | nipy `rotation_vec2mat` (nipype `normalize_mc_params(..., 'NIPY')`) | `lx.confounds.normalize_mc_params`, `framewise_displacement` (`parameter_source="NIPY"`) | the angle of a rotation vector given as integers is the square root of its sum of squares computed in the vector's own type, which wraps around silently (a component of an int8 vector from 12, int16 from 182, int32 from 46,341; an int64 vector when the sum passes 2^63), so `normalize_mc_params(params, 'NIPY')` of such a row is another rotation or numpy's `LinAlgError` | rule A: the angle from the exact sum of squares |
| PIPE-61 | niworkflows `AddTSVHeader` | `lx.niworkflows.add_tsv_header` | numpy's `loadtxt` squeezes a table of one row to a vector, which `savetxt` writes as one column (the row's values one under the other), and a table of one value to a scalar, which `savetxt` refuses (`ValueError: Expected 1D or 2D array, got 0D array instead`) | rule A: the table's shape kept |
| PIPE-62 | niworkflows `AddTSVHeader` | `lx.niworkflows.add_tsv_header` | a header with another number of names than the table's columns is written as given, so the file's header and rows disagree | rule B: a `ValueError` |
| PIPE-63 | fMRIPrep `GatherConfounds` | `lx.confounds.gather_confounds` | a shorter table is aligned with the last rows (its missing rows first), but pandas' `concat(axis=1)` joins the row labels without sorting them: when an earlier table is the shorter one (no `signals` table, a DVARS table of `T - 1` rows first), the first volume's row is written last and every other row one volume early | rule A: the rows in volume order |
| PIPE-64 | niworkflows `parse_formula` | `lx.niworkflows.parse_formula`, `expand_model` | the shorthands (`wm`, `gsr`, `rps`, `fd`, `acc`, `tcc`, `dv`, `dvall`, `nss`, `spikes`, `others`) are replaced as text, anywhere and again inside every group: a name that holds one is rewritten (`std_dvars` becomes `std_std_dvarsars`, `csf_wm` becomes `csf_white_matter`), `dvall` becomes `std_dvarsall` (`dv` is replaced first), a shorthand that matches no column leaves an empty term (`IndexError: string index out of range`), and the names `others` leaves out lose every `d<digits>` and `^<digits>` in them | rule A: the shorthands replaced as whole words, once |
| PIPE-65 | niworkflows `parse_formula` | `lx.niworkflows.parse_formula`, `expand_model` | a term's operators are read with regular expressions over the whole term: text around a group other than a derivative before it and an exponent after it is ignored (`foo(a)`, `(a)b` and `d1x(a)` give `a`'s columns), an exponent after a group that holds another single-caret exponent fails with `TypeError` (`((a)^2)^3`), and a name that starts like a derivative or ends like an exponent (`d1a`, `a^2`) is taken for an operator without its group (`TypeError`) | rule B for ignored text (a `ValueError`), rule A for the rest |
| PIPE-66 | niworkflows `parse_formula`, `ExpandModel` | `lx.niworkflows.parse_formula`, `expand_model` | a variable reached by two terms of the formula (`a + (a)^^2`) is repeated: twice in `parse_formula`'s table and four times in `ExpandModel`'s file (pandas selects every column of a repeated name each time it is named), and a group that repeats one fails with pandas' `ValueError` (`Shape of passed values ...`) | rule A: each name once |
| PIPE-67 | niworkflows `spike_regressors` | `lx.niworkflows.spike_regressors`, `spike_regressors_node` | each lag is added to the volumes the earlier lags flagged, so lags `[1, 2]` (or `[0, 1, 2]`) flag the third volume after a spike too | rule A: each lag added to the flagged volumes only |
| PIPE-68 | niworkflows `spike_regressors` | `lx.niworkflows.spike_regressors`, `spike_regressors_node` | `minimum_contiguous` counts the last run of unflagged volumes one volume longer than it is (its end is taken one past the table), so a final run one volume shorter than the minimum is not flagged | rule A: the last run's true length |
| PIPE-69 | niworkflows `spike_regressors` | `lx.niworkflows.spike_regressors` | a criterion other than `'<'` and `'>'` is skipped without an error (when every criterion is: `TypeError: reduce() of empty iterable with no initial value`) | rule B: a `ValueError` |
| PIPE-70 | niworkflows `NormalizeMotionParams` | `lx.niworkflows.normalize_motion_params` | numpy's `loadtxt` squeezes a table of one row to a vector, which numpy's `apply_along_axis` refuses (`AxisError: axis 1 is out of bounds for array of dimension 1`) | rule A: the row kept |
| PIPE-71 | nitransforms `linear.load` (fMRIPrep `FSLMotionParams`, `FSLRMSDeviation`) | `lx.confounds.fsl_motion_params`, `fsl_rms_deviation`; `lx.niworkflows.fsl_motion_params`, `fsl_rms_deviation` | a transform file of one transform is loaded as one `Affine`, whose 4 × 4 matrix fMRIPrep's `FSLMotionParams` and `FSLRMSDeviation` then take as a series of four (its rows): a one-volume series stops with numpy's `AxisError` | rule A: a series of one |
| PIPE-72 | fMRIPrep `FSLMotionParams` | `lx.confounds.fsl_motion_params` | a reference image whose centre of gravity is undefined (under 25.2.7 a constant image, whose weights `value - min` are all zero; under 25.2.6 a sum of zero; in either a NaN or infinite voxel) gives NaN or infinite translations in every row without an error, which `FramewiseDisplacement` turns into `n/a` everywhere | rule B: a `ValueError` |
| PIPE-73 | nitransforms `ITKLinearTransform` | `lx.confounds.fsl_motion_params`, `fsl_rms_deviation` | every ITK text transform is read in single precision (numpy's `genfromtxt` with `dtype="f4"`), the double-precision ones (`AffineTransform_double_3_3`) too, so their parameters are rounded to float32 | rule A: `_double_` transforms in float64 |
| PIPE-74 | fMRIPrep `_binary_union` | `lx.confounds.binary_union` | the masks are cast to int64 with numpy's cast, undefined in C for NaN, infinities and values beyond int64's range: on x86-64 they become the most negative int64, so a voxel of +inf or 1e19 (or a uint64 value from 2^63) is outside the union | clamped (D13's rule for undefined conversions) |
| PIPE-75 | fMRIPrep `_binary_union` | `lx.confounds.binary_union` | masks of different shapes are broadcast without an error (a mask of shape `(X, Y, 1)` is taken for every slice of an `(X, Y, Z)` one) | rule B: a `ValueError` |
| PIPE-76 | fMRIPrep `acompcor_masks` | `lx.confounds.acompcor_masks`, `acompcor_masks_node` | with `is_aseg` the grey-matter map is cast to uint8 with numpy's cast before the test `> 0`: integers wrap (-1 is 255, inside; 256 is 0, outside), and floats out of int32's range or NaN are undefined in C (on x86-64 0, outside; a float in range keeps its truncated int32's low byte: 300.0 is 44) | clamped to [0, 255] first (D13's rule; rule A for the wrap) |
| PIPE-77 | niworkflows `BinaryDilation` | `lx.niworkflows.binary_dilation`, `image_binary_dilation` | a negative radius (`traits.Int` takes it) dilates with scikit-image's ball of that radius, an arbitrary footprint: -1 is one false element, so the dilated mask is empty; -2 the cross of radius 1 | rule B: a `ValueError` |
| PIPE-78 | niworkflows `SignalExtraction` | `lx.niworkflows.signal_extraction` | a class label holding a tab or a line break is written as it is, which breaks the table's columns or rows | rule B: a `ValueError` |
| PIPE-80 | nipype `CommandLine` (ANTs, FSL, AFNI interfaces) | `larmorx._nipype` (every program larmorx runs through nipype's command lines: larmorprepx's confounds and field-map stages, `lx.sdcflows`, `lx.niworkflows`) | some file names are written into the command line unquoted (the files inside ANTs' bracketed arguments: `ApplyTransforms`' `--transform [ f, 1 ]` and `--output`, `Registration`'s `--metric`, `--masks`, `--initial-moving-transform` and `--output`, `N4BiasFieldCorrection`'s and `DenoiseImage`'s `[ out, extra ]`; `ApplyTransforms`' `--transform f`, `MultiImageMaths`' operands, `TOPUP`'s `--datain` file), and the line runs through the shell, so a file name with a blank is split into several words (one with a quote breaks the line); `BET` makes its input's name relative after quoting it: the program gets other file names and fails | rule A: the file names quoted |
| PIPE-81 | nipype `nipypecli run` | `larmorx nipype run`, `lx.nipype.run` | `nipypecli run` gives an input of a compound trait (`traits.Either`) the argparse type of the input before it in name order, a variable left from the loop's previous iteration (CompCor's `num_components` reads text, so a number of components is refused; `save_pre_filter` and `save_metadata` read a float, so a file name or `True` is refused), and cannot build the parser of an interface whose first input is compound (`UnboundLocalError`: niworkflows' `TSV2JSON`) or that has a list of compound items (`AttributeError`: niworkflows' `DictMerge`, fMRIPrep's `FMRISummary`) | rule A: a compound input read by its trait |
| PIPE-82 | nipype `nipypecli run` | `larmorx nipype run`, `lx.nipype.run` | `nipypecli run` reads an input's text by the type of its default value, not by its trait: a float input whose default is an integer reads only integers (CompCor's `high_pass_cutoff`, so fMRIPrep's own `128.0` is refused; `FramewiseDisplacement`'s `radius`), and the texts of a tuple (`aCompCorMasks`' `bold_zooms`, `RegridToZooms`' `zooms`, the plots' `figsize`), an optional dictionary or an enumeration's values that are not text (CompCor's `pre_filter False`, `GenerateSamplingReference`'s `xform_code`) reach the trait unconverted and are refused whatever is given; a list of booleans reads every text but the empty one as true | rule A: each text read by its trait |
| PIPE-91 | niworkflows `create_cfm` | larmorprepx's `normalize` | a lesion mask in an unsigned type marked with a value above 1 (255, or a label) wraps when it is subtracted from ones, and the registration to the template uses the lesion it was told to leave out | rule A: every voxel that is not 0 is lesion |
| PIPE-92 | niworkflows `Conform` | larmorprepx's `conform` | when the matrix grows, the image's origin is moved by whole millimetres in proportion to its scanner coordinates: the image is interpolated for nothing, may lose its first slices or lie outside its new grid | rule A: centred by whole voxels, copied |
| PIPE-93 | niworkflows `init_n4_only_wf` | larmorprepx's `mask_stripped_brain` | the brain of an image without its skull is every voxel above 2, whatever the image's units: an empty mask for an image scaled to 0-1 | rule A: a threshold in the image's own units |
| PIPE-94 | sMRIPrep `_bids_relative` | larmorprepx's `Derivatives.anatomy` | `RawSources` holds the raw images' absolute paths on the computer that ran the pipeline | rule A: relative to the dataset |
| HDF-01 | HDF5 1.12 | `lx.transforms.read`, `-t x.h5` (non-native floating-point parameters) | conversion state carried from one element to the next (denormals) | each element converted on its own ([transforms-hdf5.md](transforms-hdf5.md)) |
| SCI-03 | SciPy `ndimage` | `lx.ndimage.*`, `resample_series(mode=...)` | SciPy up to 1.17: the spline prefilter's reflect boundary (modes `reflect`, `grid-mirror`, `nearest`) read a coefficient it had already updated, so its splines missed the samples on short axes | SciPy 1.18's exact half-sample-symmetric initialisation, in both modes (no notice since 2026-10-29) |
| SCI-09 | SciPy `rank_filter`, `median_filter`, `percentile_filter` | `lx.ndimage.rank_filter`, `median_filter`, `percentile_filter` | on a 1-D input the running rank takes the footprint's whole window, its false elements included | rule A: the n-dimensional filter, with a warning |
| SCI-10 | SciPy binary morphology | `lx.ndimage.binary_erosion`, `binary_dilation`, `binary_opening`, `binary_closing`, `binary_propagation` | more than one pass: the first reads the mask's truth, the later ones the mask cast to `int8` (0.5, 256 false) | rule A: the truth in every pass, with a warning |
| SCI-13 | SciPy `watershed_ift` | `lx.ndimage.watershed_ift`, `lx.sdcflows.epi_mask` | neighbours by C-order offsets checked only against the size: the last element of a row neighbours the first of the next | rule A, measured (rule D): corrected by default, `reproduce` SciPy's; `epi_mask`'s masks better on 3 of 4 oracle references against fMRIPrep's own BOLD masks, the same on 1 |
| SCI-14 | SciPy `watershed_ift` | the same | an element alone in its queue is not taken out when its cost drops: queues join, elements are never processed or processed at the wrong level | rule A (with SCI-13's measurement): corrected by default, `reproduce` SciPy's |
| SCI-15 | SciPy `watershed_ift` | `lx.ndimage.watershed_ift` | markers and labels read as C `int`s: `2**32 + 5` is 5 | rule A: 64 bits |
| SCI-16 | SciPy `watershed_ift` | `lx.ndimage.watershed_ift` | above 2 GiB of input or output it reads and writes outside its arrays | 64-bit offsets in both modes, with a warning (never reproduced) |
| SCI-18 | SciPy 1.18.1 `scipy.linalg.inv` | `larmorx.transforms._linalg.scipy_inv` (nilearn's `resample_img` in `lx.niworkflows.resample_img_nearest`, `generate_sampling_reference`) | for a general matrix whose norm (SciPy's `norm1_`) overflows, LAPACK `dgecon` returns `info = -5` without an estimate, `getri` is skipped and SciPy returns the LU factors as the inverse, with no error or warning | rule A: the inverse (`getri`, SciPy 1.15's result), with a notice |
| SCI-21 | SciPy `rank_filter`, `median_filter`, `percentile_filter` (`_rank_filter_1d`) | `lx.ndimage.rank_filter`, `median_filter`, `percentile_filter` | for a float32, float64 or int64 1-D input SciPy hands its C++ the output array itself, which writes the input's type into it: an output of another type or byte order gets the bytes reinterpreted (`output=np.float32` of a float64 input, `">f8"`, an int16 array), past its end when its items are smaller (the heap corrupted: a crash at exit, or a hang) | rule A: the values cast into the output (SciPy's own handling of every other input type), with a notice |
| SCI-22 | SciPy `rank_filter`, `median_filter`, `percentile_filter` (`_rank_filter_1d`) | the same | the type dispatch compares dtypes by equality with native ones: `>f4`/`>f8` inputs raise `RuntimeError("Unsupported array type")`, numpy's `longlong` (another type number than `int64` on Linux and macOS) and, where it has 8 bytes (Windows, macOS on Apple silicon), numpy's long double (equal to float64, another type number) the C++'s `TypeError("Unsupported array type")`; the n-dimensional filters take both | rule A: filtered (the native copy's result), with a notice |
| SCI-23 | SciPy `rank_filter`, `median_filter`, `percentile_filter` (`_rank_filter_1d`) | the same | into a non-contiguous output of the input's type the C++ writes into numpy's `WRITEBACKIFCOPY` copy and drops it without resolving it: numpy writes it back and warns (`RuntimeWarning: WRITEBACKIFCOPY detected in clearing of array. ...`; numpy 2.3: `in array_dealloc.`) | rule A (the values are right; the warning reports SciPy's mistake): no warning by default |
| SCI-25 | SciPy `binary_erosion`, `binary_closing` (`NI_BinaryErosion2`) | `lx.ndimage.binary_erosion`, `binary_closing` | for more than one pass with the structure's centre true and no `brute_force`, the later passes mark each element outside the mask by the first byte of its output element (restored at the end), which is 0 for both 0.0 and 1.0 in a float32 or float64 output array: those elements are eroded (`binary_erosion(ones(5), iterations=4, mask=[1, 1, 1, 0, 0], output=zeros(5))` gives `[0, 0, 0, 0, 1]`, a bool output `[0, 0, 0, 1, 1]`) | rule A: the outside elements kept (every other output type's result), with a notice when SciPy's differs |
| SCI-26 | SciPy `binary_erosion`, `binary_dilation`, `binary_opening`, `binary_closing`, `binary_propagation`, `binary_fill_holes` (`Py_BinaryErosion2`) | `lx.ndimage.binary_erosion`, `binary_dilation`, `binary_opening`, `binary_closing`, `binary_propagation`, `binary_fill_holes` | the propagation strategy's second C call takes the output through `NI_ObjectToInputOutputArray` and never resolves its write-back copy: into a byte-swapped or misaligned output array numpy warns when the copy is freed (`RuntimeWarning: WRITEBACKIFCOPY detected in clearing of array. ...`; numpy 2.3: `in array_dealloc.`) and writes it back | rule A (the values are right): no warning by default |
| SCI-27 | SciPy `label` (`_ni_label._label`) | `lx.ndimage.label` | Cython's typed buffers refuse a byte-swapped input or output (`ValueError: Big-endian buffer not supported on little-endian compiler`, also for `output=">i4"`), which every other function of `ndimage` takes (a big-endian NIfTI file's data are such an array) | rule A: labelled as the native copy (the labels written into a big-endian output), with a notice |
| SCI-28 | SciPy `label` (`_ni_label._label`) | `lx.ndimage.label` | the labels are written through the output's data pointer whatever its flags | rule B: `ValueError("output array is read-only. ...")` (SciPy's message for its other functions) |
| SCI-29 | SciPy `label` (`_ni_label._label`) | `lx.ndimage.label` | a bool output is viewed as `uint8` and its overflow check passes up to 255, so labels above 1 are written as their bytes: a `bool` array holding 2, 3, ... (beyond 255 working labels SciPy retries and refuses, as for any type the labels do not fit) | rule A: labels above 1 refused as labels that do not fit (`insufficient bit-depth in requested output type`), with a notice |
| SCI-30 | SciPy `sum_labels`, `sum`, `center_of_mass` (`_stats`) | `lx.ndimage.sum_labels`, `sum`, `center_of_mass` | with a 0-d index array SciPy indexes its sums with it (a numpy scalar) and assigns into it (`TypeError: 'numpy.int64' object does not support item assignment`); an empty input with a sequence index fails in `labels.min()` (`ValueError: zero-size array to reduction operation minimum which has no identity`) or, for `uint64` labels, in numpy's `IndexError` | rule A: the 0-d index's one sum as a scalar, the empty input's zero counts and sums of the index's shape, with a notice (one per `center_of_mass` call) |
| SCI-31 | SciPy `binary_erosion`, `binary_dilation`, `binary_opening`, `binary_closing`, `binary_propagation` (`NI_BinaryErosion2`) | `lx.ndimage.binary_erosion`, `binary_dilation`, `binary_opening`, `binary_closing`, `binary_propagation` | the propagation strategy (iterations other than 1, the structure's centre true, no `brute_force`) casts the mask with `np.asarray(mask, dtype=np.int8)`, which returns the caller's own `int8` array, and uses it as its scratch: the mask is left `-1` where it was true and the first pass's output (its first byte) where it was false; `binary_closing`'s erosion then reads the overwritten mask, so its result differs (456 of 589 closings with an `int8` mask and more than one pass) | rule A: the caller's mask left as given, with a notice |
| SCI-41 | SciPy `linalg.solve` (nitime's AR(1) in nipype's DVARS) | `lx.confounds.compute_dvars` | SciPy 1.15 solves a diagonal system (every 1 × 1 one) by dividing, so a singular one gives inf or NaN with `RuntimeWarning`s only (its general path raises `LinAlgError: Matrix is singular.`), and checks only the matrix for infinities and NaNs, not the right-hand side; SciPy 1.18 raises `LinAlgError: A singular matrix detected.` and checks both | rule B: SciPy 1.18's checks with every release |
| SDC-01 | sdcflows `grid_bspline_weights` | `lx.sdcflows.grid_bspline_weights`, `collocation_matrix`, `B0FieldTransform`, `apply_coeffs_field`, `bspline_approx` | a sampling position beyond the first or the last control point gets SciPy's extrapolated end polynomial (−3.27 instead of 0.0208 at 1.5 spacings beyond) | the cubic B-spline's weight (the same bits inside the grid), named where a weight changes |
| SDC-02 | sdcflows `grid_bspline_weights` | the same | a sampling grid rotated relative to the control grid gets per-axis weights, each from one index of the voxel (with a warning): up to the field's own size wrong | the weights at every voxel's own position (up to 64 control points), named |
| SDC-04 | sdcflows `PhaseMap2rads` | `lx.sdcflows.au2rads`, `phdiff_workflow` | a constant phase map becomes NaN everywhere | a `ValueError` |
| SDC-05 | sdcflows `B0FieldTransform.apply` | `lx.sdcflows.B0FieldTransform.apply`, `apply_coeffs_field` | an integer or numpy float32 readout time fails (`TypeError`) | accepted as the float, named |
| SDC-06 | sdcflows `bspline_grid`, `BSplineApprox` | `lx.sdcflows.bspline_grid`, `bspline_approx` | a 4D field map of one volume fails (numpy's broadcasting `ValueError`) | the first three zooms, named (several volumes: a clear error) |
| SDC-07 | sdcflows `TOPUPCoeffReorient` | `lx.sdcflows.topup_coeff_reorient` | TOPUP's coefficients are negated for a BIDS `i` direction, which inverts the field | never negated, named |
| SDC-08 | sdcflows `B0FieldTransform.apply`, `ApplyCoeffsField` | `lx.sdcflows.B0FieldTransform.apply`, `apply_coeffs_field` | a series read from a file whose axes already run to R, A, S fails (`AttributeError`) | unwarped, named |
| SDC-09 | sdcflows `SubtractPhases` | `lx.sdcflows.subtract_phases`, `phdiff_workflow` | no `EchoTime`: Python's `TypeError` of a comparison with None | a `ValueError` naming the metadata |
| SDC-10 | sdcflows `B0FieldTransform.fit` | `lx.sdcflows.B0FieldTransform.fit`/`apply`, `apply_coeffs_field` | with `approx` on a target not aligned with the coefficients, the data-to-field-map transform is ignored (the field taken where the target lies before the registration) | the approximation built and sampled where the transform puts the target, named |
| SDC-11 | sdcflows `resample_to_zooms` (`BSplineApprox`) | `lx.sdcflows.resample_to_zooms`, `bspline_approx` | a resize onto a grid of a single voxel fails with nitransforms' bare `AssertionError` | the voxel resampled and the fit made, named |
| SDC-12 | sdcflows `ReorientImageAndMetadata` | `lx.sdcflows.reorient_image_and_metadata` | checks the upper-cased orientation code but reorients to the code as given: a lower-case one (`las`) fails in nibabel | rule A: the upper-cased code |
| SDC-14 | sdcflows `_norm_lap` | `lx.sdcflows.norm_lap`, `syn_sdc_workflow` | an image with no positive (or no negative) value after the median's subtraction fails with numpy's `IndexError` (the percentile of nothing) | rule B: a `ValueError` saying so |
| SDC-16 | sdcflows `_warp_dir` | `lx.sdcflows.warp_dir`, `syn_sdc_workflow` | the restriction's 1.0 at the phase-encoding axis's position among the fixed image's voxel axes, while ANTs weighs the physical axes: a sagittal or coronal grid frees another axis | rule A: the phase encoding's world axis |
| SDC-17 | sdcflows `find_estimators` (2.17.1) | `lx.sdcflows.find_estimators`, larmorprepx's `map_fieldmap_estimation` | `bids_filters` also restrict the fieldmap-less anatomy and targets, no sessionless T1w serves sessioned runs, the `acquisition`/`ceagent` filters never reach the EPI heuristics (`acquisitions`) | rule A (the upstream's own correction): 2.15.2's search |
| SDC-20 | sdcflows `get_identifier` | `lx.sdcflows.get_identifier` | the `KeyError` for an unknown index table is the raw string `'{by}'` | rule A (a message): the table's name |
| SDC-21 | sdcflows `find_estimators` | `lx.sdcflows.find_estimators` | case-insensitive regex filters: subject `01` matches `010`, `part-mag` matches `part-imag`, `pe` matches `PE`: other subjects' or identifiers' files join the estimator | rule A: exact filters and list membership |
| SDC-22 | sdcflows `get_workflow`, `init_fmap_preproc_wf` | `lx.sdcflows.estimator_workflow`, `fmap_preproc_workflow` | every keyword argument goes to the estimator's `init_*_wf`, which ignores the ones it does not take: a misspelt option is ignored | rule B: a `TypeError` for an argument no estimator workflow takes |
| SDC-24 | sdcflows `_qwarp2ants` | `lx.sdcflows.qwarp2ants` | `np.squeeze` drops every axis of length one before the vector axis: a one-slice warp loses a spatial axis and ANTs does not read it as a displacement field | rule A: only the axes after the third dropped |
| SDC-26 | sdcflows `init_unwarp_wf`, `ApplyCoeffsField` | `lx.sdcflows.unwarp_workflow` | `fmap2data_xfm` and `data2fmap_xfm`, declared exclusive, are both set by the graph and `data2fmap_xfm` wins without a word | rule B: a `ValueError` |
| SDC-27 | sdcflows `match_histogram` | `lx.sdcflows.match_histogram` | matched float values assigned into an integer image with numpy's cast: values its type cannot hold and NaN convert undefined (x86-64: wrapped) | D13's rule: clamped (NaN to 0) with a warning |
| SDC-28 | sdcflows `epi_mask` | `lx.sdcflows.epi_mask` | `np.round(1e3 * wshed / wshed.max())` cast to `uint16`: a flat residual, NaN, infinity or overflow converts undefined (x86-64: 0) | D13's rule: clamped (NaN 0, infinity 65,535) with a warning |
| SDC-29 | sdcflows' BIDS app | `larmorx sdcflows sdcflows`, `lx.sdcflows.sdcflows_workflow` | a participant without field maps gets SyN estimators without their anatomical inputs: they fail when run, after the other estimators' work | rule B: the run stops before any work naming them and `--no-fmapless` |
| SDC-30 | sdcflows' BIDS app | `larmorx sdcflows sdcflows` | recorded and never used: every session is estimated | rule A: the sessions given |
| SDC-31 | sdcflows' BIDS app | `larmorx sdcflows sdcflows` | read and never used | rule A: its `fmap` entry restricts the field maps (fMRIPrep's convention) |
| SDC-32 | sdcflows' BIDS app | `larmorx sdcflows sdcflows` | recorded, and every estimator built with `sloppy=False, debug=False` | rule A: they reach the workflows |
| SDC-33 | sdcflows' BIDS app | `larmorx sdcflows sdcflows` | a `--mem-gb` unit `_to_gb` cannot look up, a missing or non-JSON `--bids-filter-file`, a missing `--use-plugin` file: a traceback, exit 1 | rule B: argparse's error (exit 2) |
| SDC-35 | sdcflows' BIDS app | `larmorx sdcflows sdcflows` | the file is read with PyYAML's `load` without the `Loader` PyYAML 6 requires (`TypeError`) | rule A: accepted (it must exist; no effect) |
| SDC-36 | sdcflows' BIDS app | `larmorx sdcflows sdcflows`, `lx.sdcflows.sdcflows_workflow` | one registry for every participant: two participants with the same `B0FieldIdentifier` (unique only within a participant in BIDS) stop it with `KeyError` | rule A: a registry per participant (the automatic names kept) |
| SDC-37 | sdcflows `brain_masker` | `lx.sdcflows.brain_masker`, `brain_extraction`, `brainextraction_workflow` | the rough mask's largest component is the background (size 0): the whole image is the brain; a constant image divides 0 by 0 | rule B: a `ValueError` |
| SDC-38 | sdcflows `brain_masker` | the same | with no seed left after the rough mask's erosion by `ball(5)` the random walker renumbers label 2 as 1 and the background's probability is taken as the brain's | rule B: a `ValueError` |
| SDC-45 | sdcflows `FieldmapFile`, `find_anatomical_estimators` | `lx.sdcflows.FieldmapFile`, `FieldmapEstimation`, `find_estimators`, `find_anatomical_estimators`, `larmorx sdcflows sdcflows` | `FieldmapFile` parses its entities from the file's absolute path, where pybids' derivatives patterns (`den-`, `res-`, `desc-`, `label-`, ...) have no separator before them, and the fieldmap-less search queries the raw layout with every entity of its targets: a dataset below a folder such as `golden-clone` or `andres-lab` stops it with `ValueError: 'den' is not a recognized entity` | rule A: the entities of the path from the participant's `sub-*` folder (niworkflows' `relative_to_root`; a file below none keeps sdcflows' parse), with a warning when they changed |
| SDC-46 | sdcflows `brain_masker` | `lx.sdcflows.brain_masker`, `brain_extraction` | the random walker's probabilities are cropped with `[..., padding:-padding, ...]`, an empty slice for `padding=0`: the probability and the mask are written as 0 x 0 x 0 images and the brain unmasked (an empty boolean index changes nothing) | rule A: the whole image's probability and mask, with a notice |
| SKI-01 | scikit-image `random_walker` | `lx.skimage.random_walker` | with a mask, nodes numbered by the remaining edges' ends but labels by the mask: a mask pixel without neighbours shifts every later node (probabilities off by up to 0.59) | rule A: both numbered by the mask, with a warning |
| SKI-02 | scikit-image `match_histograms` | `lx.skimage.match_histograms`, `lx.sdcflows.match_histogram` | an unsigned image's reference counted with `bincount`: a float or negative reference, or a `uint64` image, refused | rule A: counted with `unique`, scikit-image's result wherever it gives one |
| SKI-03 | scikit-image `random_walker` | `lx.skimage.random_walker` | labels that are not consecutive come back as their consecutive renumbering (3 and 7 as 1 and 2) | rule A: the labels given, with a warning |
| SKI-04 | scikit-image `random_walker` | `lx.skimage.random_walker` | `return_full_prob` with no pixel to segment returns the seeds' boolean masks along the last axis, not `(nlabels, ...)` probabilities | rule A: the documented probabilities, with a warning |
| PD-01 | pandas `read_csv` (3.0.6 and 2.2.3) | the table steps of `lx.confounds` and `lx.niworkflows` (`gather_confounds`, `fmriprep_framewise_displacement`, `expand_model`, `spike_regressors_node`, `tsv2json`, ...), larmorprepx's confounds workflow | the default float parser (`precise_xstrtod`) keeps at most 17 digit characters, the leading zeros of `0.00...` included, accumulates them in a double and divides by one power of ten, so most values `to_csv` writes (their shortest `repr`, up to 17 significant digits) are read back as another double, one or more units in the last place off (186,107 of 200,000 motion-like values) | rule A: correctly rounded reads |
| PD-02 | pandas `to_json` (ujson) | `lx.niworkflows.tsv2json` | the 10-decimal formatting of doubles (ujson's `Buffer_AppendDoubleUnchecked`) multiplies the fraction by 1e10 in floating point, truncates it and rounds the remainder, ties of an even last digit down and of a last digit 0 up, so some values are written with another 10th decimal than the correctly rounded one (1,642 of 200,028) | rule A: correctly rounded 10-decimal values |
| PD-03 | pandas `read_csv` | the table steps (as PD-01) | an integer column with missing values marks them with int64's minimum before turning them into NaN, so a value equal to -9223372036854775808 in it is read as NaN | rule A: the value kept |
| TED-01 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | a NaN among the first echo's temporal means (a NaN sample, or no volume left) makes the dropout mask's 33rd percentile NaN: `ValueError: attempt to get argmax of an empty sequence` | the percentile and the reference voxels from the means that are not NaN (an infinite mean is kept, as tedana keeps it); none left: a clear error |
| TED-02 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | `--exclude` accepts an index equal to the number of volumes, then fails with numpy's IndexError | refused with the check's own message, as a larger index is |
| TED-03 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | without `--mask`, an empty mask from nilearn (or too few voxels for its threshold) fails later with IndexError or ValueError | refused with a clear error |
| TED-04 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | a user mask's affine is never compared with the data's | refused with nilearn's message when they differ |
| TED-05 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | only the limited T2* map is capped; the full map (fMRIPrep's T2* map, the combination's weights) keeps values of up to days (up to 239,794 s on fMRIPrep's calls), where tedana 25.0.1, fMRIPrep's own, capped it | the full map gets the limited map's cap |
| TED-07 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | `--verbose`'s T2* and S0 variance maps are swapped | each written under its own name |
| TED-08 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | a voxel with one good echo is fitted with two, but its curve-fit failure and variances are not reported | its failure marked, its variances written |
| TED-09 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | one infinite sample makes the T2* and S0 of every voxel with the same number of good echoes NaN | that voxel NaN, the others solved without it |
| TED-10 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | an infinite echo time fails in numpy's least squares (LinAlgError) | refused with a clear error |
| TED-11 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | `--n-independent-echos 0` fails with ZeroDivisionError | refused with a clear error |
| TED-12 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | a single echo fails later with an unrelated numpy error | refused with a clear error |
| TED-13 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | `--dummy-scans` that removes every volume fails after numpy's warnings; a negative count shifts `--exclude`'s indices | refused with a clear error |
| TED-14 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | `--debug`'s message on the T2* floor counts echoes times voxels as voxels | the voxels counted |
| TED-15 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | `--combmode paid` with a voxel whose good echoes are constant (every voxel of a one-volume series) fails with `ZeroDivisionError: Weights sum to zero` | those voxels weighted equally; a one-volume series refused with a clear error |
| TED-16 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | `--exclude` that removes every volume: nothing is fitted, and every voxel's T2* (500 ms) and S0 (1) are written with exit status 0 | refused with a clear error |
| TED-17 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | a single voxel left for the fit fails with `IndexError: too many indices for array` | fitted |
| TED-18 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | when more than 99.5 % of the limited T2* map's values are 0 (voxels of one good echo), its cap is 0 and every limited T2* is set to 0 | no cap of 0 or less, on either map |
| TED-31 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | no voxel left for the fit (the adaptive mask removed every voxel of the mask) fails with `IndexError: index 0 is out of bounds for axis 1 with size 0` | refused with a clear error |
| TED-46 | tedana `t2smap` | `larmorx tedana t2smap`, `lx.tedana.t2smap` (both implementations: the clean-room original and the replica, `larmorx-gpl`) | a voxel whose log-linear observations are all equal (saturated samples: no decay) gets the least squares' rounding noise as its slope: T2* 1 ms, or 1e16 ms and more, never the 500 ms of no decay | the slope 0 (T2* 500 ms after the floor); in the curve fit its exact solution (S0 the samples' value, not a failure) |
| WB-01 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | a dash of Unicode or an accent of two characters in a file's name becomes another one: the file is not found | the name as given |
| WB-02 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | characters that are not ASCII are dropped from names and metadata | written |
| WB-03 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | a name with `]]>` makes a file no program can read | a readable file |
| WB-04 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | a surface read as big-endian text is written with that label and little-endian bytes | the label of the bytes |
| WB-05 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | base64 with line breaks is refused | read |
| WB-06 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | a vertex number or label that no 32-bit integer holds becomes -2147483648 | the nearest one, NaN 0 |
| WB-07 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | an output whose name is not ASCII gets another name, and a file of the given name is deleted | the given name |
| WB-08 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | `-metric-mask` crashes on a mask without columns | an error, status 255 |
| WB-09 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | base64 is decoded past the end of its memory, which can crash the program | read safely |
| WB-10 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | a file with a negative number of rows gives an error in the C++ library's words | a readable error |
| WB-11 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | a triangle whose first two vertices are at one place catches points far from it: spheres, distances and resampled values are wrong there or NaN | the triangle counts as its edges |
| WB-12 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | NaN in a volume of whole numbers of 32 or 64 bits becomes the type's smallest number | 0 |
| WB-13 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | a sheared volume's header can say it is not sheared (its qform) | no qform |
| WB-14 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | with `-winding NORMALS`, voxels nearest to triangles without area get the distance 0 | a positive distance |
| WB-15 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | with `-winding NORMALS`, voxels nearest to the border of an open surface make the program crash or get a wrong sign | the border triangle's own normal |
| WB-16 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | an empty folder with the name of an affine's output is deleted | an error; the folder stays |
| WB-17 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | an affine computed from a flat surface is made of unrelated numbers | an error |
| WB-18 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | resampled values are NaN near vertices whose area is 0 | these vertices count 0 |
| WB-19 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | a surface with 50 or more triangles at one place crashes the program | the answer |
| WB-20 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | a smaller part of a region is taken for the largest when the two differ by less than 1 mm2 | the largest |
| WB-21 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | `-metric-dilate -match-maps` crashes without `-column` | each column gets the region of its number |
| WB-22 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | `-metric-dilate -match-maps` takes a region with too few or too many maps | an error |
| WB-23 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | a vertex with a neighbour, or a thickness, billions of voxels away gets 0 | the value from the voxels there are |
| WB-24 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | `-myelin-style` takes a thickness metric of another surface and reads memory for the missing vertices | an error |
| WB-25 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | a triangle whose corners lie on one line can count as a half-plane, and points far from it are taken for near | its edges count |
| WB-26 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | the distance across an edge from a vertex on the edge's own line counts only its part along the edge | the whole way |
| WB-27 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | with `-metric-dilate -linear` one vertex without a place, or one corrected area below 0, leaves to chance which vertices hide others everywhere | such edges are left out |
| WB-40 | Connectome Workbench 2.2.1 `wb_command` | `larmorx workbench wb_command`, `lx.workbench` (the replica, `larmorx-gpl`) | `-create-signed-distance-volume` leaves numbers without a meaning in voxels it counts as not computed, when the two limits are close | the fill value |
| NP-03 | numpy's float32 `log` (tedana's log-linear fit) | `larmorx tedana t2smap`, `lx.tedana.t2smap` (the replica, `larmorx-gpl`) | numpy's own kernel on x86-64 CPUs with AVX2/FMA3 or AVX-512, not correctly rounded (about 5 % of the values one or more units in the last place away); the C library's `logf` elsewhere | correctly rounded; `reproduce` numpy's kernel, named exactly where a written value changes |
| AFNI-01 | 3dTshift | `lx.afni.tshift`, `larmorx afni 3dTshift` (both implementations) | a negative `scl_slope` is applied on output only: shifted slices come out sign-flipped and scaled | the factor is applied on input too |
| AFNI-02 | 3dTshift, 3dAutomask, 3dUnifize | same | float32 data with a slope and an intercept are scaled, and the slope is kept as a scale factor: scaled twice | scaled once, no factor |
| AFNI-03 | 3dTshift | `larmorx afni 3dTshift` (header slice timing); 3dAutomask's `-apply_prefix` and 3dUnifize `-EPI` keep the slice fields (both implementations) | AFNI 25.2.09: header slice code 2 (sequential decreasing) gives every slice time 0: nothing is shifted. **Fixed in AFNI 26.3.05** (both implementations follow it in both modes and name it no more) | slices `slice_end` down to `slice_start`, as NIfTI defines the code |
| AFNI-05 | 3dTshift | `lx.afni.tshift(detrend=False)`, `-no_detrend` | AFNI 25.2.09: only the first voxel of each pair has its mean removed and restored; the second is shifted raw (its edges fall toward 0). **Fixed in AFNI 26.3.05** (both implementations follow it in both modes and name it no more) | every voxel has its mean removed and restored |
| AFNI-07 | 3dTshift, 3dAutomask, 3dUnifize | both | metre and micron units: the voxel sizes are converted to millimetres, the origin is not, and an oblique sform not at all | the whole matrix is converted |
| AFNI-08 | 3dTshift | `larmorx afni 3dTshift` | a copy of the input whose kept slice times are all within 3 ms of 0 is written with `slice_end` 0 | the defaults: no slice code, `slice_end` = nz − 1 (with the slice fields AFNI derives from the times otherwise) |
| AFNI-11 | 3dTshift, 3dAutomask, 3dUnifize | `larmorx afni 3dTshift`, `3dAutomask`, `3dUnifize` | an existing output is not written, exit 0 | an error, exit 1 (`reproduce` writes nothing and exits 0) |
| AFNI-12 | 3dTshift, 3dAutomask, 3dUnifize | `larmorx afni 3dTshift`, `3dAutomask`, `3dUnifize` | a `-prefix` with blanks, shell metacharacters or non-ASCII characters is refused; one that passes only through AFNI's exception for names beginning with `3dcalc` is refused when written (nothing written, exit 0) | any name is written, with a warning when AFNI would refuse it (`reproduce` refuses it at both checks) |
| AFNI-16 | 3dTshift, 3dAutomask, 3dUnifize | both | a grid within about 0.01° to 0.024° of plumb (a single-precision test) is written exactly plumb, its tilt discarded | the input's matrix is kept, sform and qform (decided 2026-10-12; `reproduce` writes AFNI's plumb matrix, byte for byte) |
| AFNI-18 | 3dTshift, 3dAutomask, 3dUnifize | `larmorx afni 3dTshift`, `3dAutomask`, `3dUnifize` | an input name with a blank is read as a list of datasets to join in time (unless `AFNI_PATH_SPACES_OK` is yes), so an input in a directory whose name has a blank cannot be opened | the name is one file (`reproduce` reads AFNI's list) |
| AFNI-19 | 3dTshift | `larmorx afni 3dTshift` | with `AFNI_ALLOW_MILLISECONDS` yes and `-TR` in milliseconds, `toffset` is written in milliseconds, labelled seconds | `toffset` in seconds, with the TR |
| AFNI-20 | 3dTshift | `larmorx afni 3dTshift` | a dataset of one row (one voxel along y and z) is written as a 1D text file under the NIfTI name, unless `AFNI_WRITE_1D_AS_PREFIX` is yes | NIfTI, in both modes: AFNI's file holds a random identifier, so it is not reproduced; the warning says what AFNI would do |
| AFNI-22 | 3dTshift | `larmorx afni 3dTshift` | `-Dname=value` with blanks in the value or around `=` sets another value (`-DX=a b` sets `X` to `a=b`) | the value as written, after the first `=` |
| AFNI-23 | 3dTshift, 3dAutomask, 3dUnifize | both, with `AFNI_NIFTI_SCALE=NO` (command line, or `lx.afni.tshift(afni_settings=...)`) | uint8 and int16 data with a slope and an intercept stay integers with the slope as their scale factor, and the intercept is dropped: the values are off by it | AFNI's integers and `scl_slope` kept, the intercept written as `scl_inter`; with `-rlt -ignore`, the data read as without the variable (decided 2026-10-12) |
| AFNI-26 | 3dTshift, 3dAutomask, 3dUnifize | `larmorx afni 3dTshift`, `3dAutomask`, `3dUnifize` | an output that cannot be written (its directory is missing or cannot be written, the file is read-only, or a directory has its name) is not written, and the exit status is 0 | an error, exit 1 (`reproduce` prints AFNI's message, writes nothing and exits 0: both implementations, since 2026-10-12) |
| AFNI-43 | 3dAutomask | `lx.afni.automask(peels=0)`, `larmorx afni 3dAutomask -peels 0` (a value read as 0; a negative one peels once, as in AFNI) | peels once | no peeling, as the help says |
| AFNI-41 | 3dAutomask | `larmorx afni 3dAutomask -nbhrs n`, `lx.afni.automask(neighbours=n)` with n outside 6..26 | 17 used silently | an error (exit 1, `ValueError`); `reproduce` uses 17 (decided 2026-10-23) |
| AFNI-48 | 3dUnifize | `larmorx afni 3dUnifize -T2 -T2 -T2` | neither the inversion back nor the edge clipping: the output stays inverted | an error (exit 1); `reproduce` gives AFNI's output (decided 2026-10-23); `lx.afni.unifize` accepts `t2` 0 to 2 only |
| AFNI-45 | 3dUnifize | `lx.afni.unifize(t2=True, t2_percentile=100)`, `-T2up` near 100 | the percentile is read one past the sorted values (memory never written; AFNI read 0 and wrote zeros) | the largest value (the 100th percentile); `reproduce` uses 0 |
| AFNI-47 | 3dUnifize | inputs of more than a million voxels with an axis of 2 or 3 | the half-size scale image is read past its end | brought back to the input's grid; `reproduce` reads AFNI's image, 0 past its end |
| AFNI-01 | 3dAutomask, 3dUnifize `-EPI` | a series with a negative `scl_slope` | the factor dropped when the series is averaged (3dAutomask) or its median taken (3dUnifize `-EPI`: all zeros) | the factor applied |
| AFNI-75 | 3dUnifize `-EPI` | `larmorx afni 3dUnifize -EPI` (both implementations) | the ball of neighbours is sized from the voxel size, unbounded: beyond any machine's memory on micrometre voxels | the same computation; by default both implementations stop before building the ball when it exceeds the limit (a limit given to the computation, `LARMORX_MEMORY_LIMIT`, above 4 GiB the machine's memory), naming AFNI-75, the GiB needed and the radius (the same words in both); `reproduce` attempts it |
| AFNI-86 | 3dvolreg `-nocoarserot` | `larmorx afni 3dvolreg`, `lx.afni.volreg(coarse_rotation=False)` (both implementations; the clean-room original since 2026-11-08) | read as `-noclip`: the clipping goes off, the coarse rotation search stays on | the coarse rotation search off, the clipping kept, as the help says |
| AFNI-87 | 3dvolreg | a byte dataset (both implementations) | each registered volume stretched from its own range to 0..255 and truncated | rounded and clamped bytes |
| AFNI-90 | 3dvolreg `-prefix`, `-dfile`, `-1Dfile`, `-weight`, `-maxdisp1D` | `larmorx afni 3dvolreg` (both implementations) | names of 256 bytes or more abort the program (a fixed buffer); `-maxdisp1D`'s name cut to 997 bytes | every name kept whole; `reproduce` refuses the long names and cuts `-maxdisp1D`'s |
| AFNI-92 | 3dvolreg `-nomaxdisp` | `larmorx afni 3dvolreg -nomaxdisp -twopass`, `lx.afni.volreg(maxdisp=False, twopass=True)` (both implementations) | changes `-twopass`'s coarse rotation search (its automask's clip fraction) | the same search with and without |
| AFNI-93 | 3dvolreg `-twopass` | volumes too thin for the coarse search's edge (both implementations) | every candidate scores 0 and the first wins: a start 2 steps along z and rotated by −9°, −18°, −9° | such candidates not taken |
| AFNI-95 | 3dvolreg `-base` | `larmorx afni 3dvolreg -base 0 -base 3` (both implementations) | accepted, the last wins | refused (exit status 1); `reproduce` AFNI's |
| AFNI-97 | 3dvolreg `-Fourier` | rotations far beyond a head's motion (both implementations) | a crash (a row cleared through a null pointer) | the row cleared alone, as AFNI clears a pair; `reproduce` stops where AFNI crashes |
| AFNI-98 | 3dvolreg `-input` | `larmorx afni 3dvolreg -input` (both implementations) | two messages name `(null)` or a stray argument instead of the dataset | the dataset's name |
| AFNI-99 | 3dvolreg `-maxdisp`, `-maxdisp1D`, `-savedisp` | `larmorx afni 3dvolreg`, `lx.afni.volreg` (both implementations), inputs stored with an axis L2R, P2A or S2I (RAS and LAS among them) | the displacements of the positions mirrored along those axes (the same data stored RAS and LPS: 1.718 against 1.672 mm) | the displacements of the voxels themselves, named where a value printed or written changes |
| GLIBC-05 | glibc 2.35's `cbrtf` (AFNI's 3dUnifize `-EPI`) | `larmorx afni 3dUnifize -EPI`, `lx.afni.unifize(epi=True)` (both implementations since 2026-10-30) | the cube root of the voxel volume is one unit in the last place from the exact one on 10.6 % of floats; on some voxel sizes that changes the radius's ball of neighbours (11.969702 mm³: 8 voxels instead of 7.9999995) or the radius printed (18.1 instead of 18.0) | the correctly rounded cube root; GLIBC-05 named with both radii where the ball within the grid or the printed radius changes; `reproduce` takes glibc 2.35's bits (a clean-room function proved on all 2^32 inputs) and gives AFNI's bytes |
| GLIBC-06 | glibc 2.35's `tanh` (FSL's BET) | `larmorx fsl bet2`, `bet`, `lx.fsl.bet` (the clean-room original, since 2026-10-30) | the double-precision hyperbolic tangent is one unit in the last place from the exact one on about one argument in five; BET's smoothness weight uses it, and where a surface self-intersects and is rerun those last bits grow into a different surface | glibc's bits by default and with `reproduce` (a Rust function written from fdlibm, proved equal to glibc 2.35's on 12.9 billion arguments), so BET's surfaces are FSL's (decided 2026-10-31: the more precise function gives another, equally valid surface, not a better one); the correctly rounded `tanh` on request |
| GLIBC-07 | glibc 2.35's double `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `exp`, `log`, `pow` and `sincos`, and the single-precision `sinf`, `cosf`, `atan2f`, `expf`, `logf`, `powf` (FSL's and AFNI's programs) | `larmorx fsl fslmaths` with `-dt double`, its kernels, `-bptf`, `-tfce`, `-roc` and its FFT convolution (the replica, `larmorx-nc`); `fslstats -e`/`-E`; FLIRT and its programs, mcflirt's mutual information, FAST, topup, `bet2`, `betsurf`; `3dTshift -wsinc5`/`-wsinc9`; `larmorx tedana t2smap` (the replica, `larmorx-gpl`: numpy's float64 `exp` and `log`, SciPy's `pow`); `lx.confounds`' CompCor cosine basis (numpy's `cos`), its `NIPY` motion source (nipy's `sin`, `cos`, `exp`), `lx.niworkflows.exponential_terms` (`pow`) and larmorprepx's confounds workflow (the confounds' part, 2026-11-12) | one unit in the last place on 0.02 to 0.21 % of image intensities (float results never differ); the iterative programs take another path; `sincos` gives the FFT's twiddle factors | correctly rounded by default; `reproduce` gives glibc's bits (the FMA build's) in every clean-room original (since 2026-11-04: `sin`, `cos`, `sincos` written from a behaviour spec of glibc's method, the others from the permissive code glibc carries), named exactly where a value differs (fslmaths' voxelwise functions, fslstats, avscale, makerot, `convert_xfm -fixscaleskew`, 3dTshift), never by the iterative programs or the filters; the replicas likewise (`exp`, `log`, `pow` since 2026-11-03; `sin`, `cos`, `sincos` since 2026-11-04: fslmaths' `-sin`, `-cos` and FFT convolution, the sinc kernels' windows, avscale, the AFNI replicas' FFT), named where a pointwise value changes; `tan`, `asin`, `acos` and `atan` correctly rounded in both modes (decided 2026-11-04: glibc's own tables for them cannot be reproduced without copying its LGPL data), an expected divergence |
| FSL-01 | mcflirt | `lx.mri.hmc`, `larmorx mri hmc` | the last volume of the series starts the first stage from the identity instead of its predecessor's result (every fMRIPrep run's last volume) | it continues its chain like every other volume |
| FSL-03 | mcflirt | both | the in-plane mode pads the first stage's reference grid twice | once, like the other stages |
| FSL-14 | mcflirt | both | one NaN or infinite voxel makes the volume's centre of mass, and so its matrix, NaN | non-finite voxels are left out of the centre of mass and the cost |
| FSL-05 | mcflirt | `larmorx mri hmc` | `-scaling` and `-hist` are accepted and ignored | still ignored (mcflirt gives them no meaning), with a warning |
| FSL-06 | mcflirt | `larmorx mri hmc` | an unknown `-cost` silently uses normcorr | an error (exit 255) |
| FSL-07 | mcflirt | `larmorx mri hmc` | numbers are read with C's `atoi`/`atof` (`abc` is 0, `1.5` is 1 for integers); `-help` alone exits 1 | anything but a number is an error (exit 255); `-help` alone exits 0 |
| FSL-08 | mcflirt | `larmorx mri hmc -stats`, `-meanvol` | the `-stats` images leave the first and last slices at 0, and `-stats`/`-meanvol` images are named after `-out` with its extension inside (`x.nii.gz_meanvol.nii.gz`) | every slice computed; `x_meanvol.nii.gz` (the names nipype expects) |
| FSL-09 | mcflirt, flirt, applyxfm4D, applytopup | `larmorx mri hmc`, `larmorx fsl flirt`, `applyxfm4D`, `applytopup --datatype` | int8 input is written as uint8; integer outputs are truncated toward zero, and values beyond the type's range wrap around (x86-64; C++ leaves it undefined) | int8 stays int8; values are rounded to the nearest (half to even) and clamped; the notice names the program that wrote the output |
| FSL-10 | mcflirt | `larmorx mri hmc` | the output's units are always millimetres and seconds, so a TR in milliseconds is labelled seconds | the input's units are kept |
| FSL-11 | every FSL program that writes an image | the command line of every FSL tool (`larmorx fsl <tool>`, `larmorx mri hmc`; the Python functions set the type themselves) | `FSLOUTPUTTYPE` unset: the program stops with an error at its first image (exit 1; `standard_space_roi`'s script goes on and exits 0 without an image) | the images written as `NIFTI_GZ` (`.nii.gz`), FSL-11 named on one line per command, by both implementations in the same words (the replica's line starts `larmorx-nc:`), saying what FSL's program does instead; `reproduce` FSL's message where FSL stops |
| FSL-13 | mcflirt | `larmorx mri hmc` | `-rmsrel` and `-rmsabs` create the `.mat` directory without `-mats` | no `.mat` directory without `-mats` |
| FSL-04 | mcflirt | `larmorx fsl mcflirt` (the replica; the original refuses `-gdt` in both modes) | `-gdt` registers each volume's gradient image to the reference's plain image | refused (exit 1); `reproduce` registers the gradient images as mcflirt does |
| FSL-20 | mcflirt | `larmorx fsl mcflirt` (the replica), `larmorx mri hmc` | when the `.mat` directory cannot be created for another reason than its permissions, mcflirt prints "Error!: Unknown Log directory return value" and exits with status 0, writing nothing more | an error (exit 1), nothing written |
| FSL-21 | mcflirt | `larmorx fsl mcflirt` (the replica), `larmorx mri hmc`, `lx.mri.hmc` | with a histogram cost and `-bins` below 8, the first stage's histogram has no bins: arbitrary matrices, and `corratio` aborts | an error before any work (exit 1) |
| FSL-65 | mcflirt | `larmorx mri hmc` and the replica `larmorx-nc fsl mcflirt` | an output text file (`.par`, `.rms`) that cannot be opened: mcflirt exits with status 0 after part of its outputs (`.par`), or silently skips the file (`.rms`) | an error (exit 1), nothing written; `reproduce` mcflirt's behaviour |
| FSL-66 | mcflirt | `larmorx mri hmc`, `lx.mri.hmc` and the replica `larmorx-nc fsl mcflirt` | a negative `-bins` crashes mcflirt (signal 8 or 6) for every cost | refused before any work (exit 1); `reproduce` an error where mcflirt crashes |
| FSL-68 | flirt | both: the replica `larmorx-nc fsl flirt` and the clean-room original (`larmorx fsl flirt`, `lx.fsl.flirt`; `convert_xfm` too) | an error after the command line (an unreadable image or matrix, an unknown `-bbrtype`) ends with exit status 0 | exit status 1 with FLIRT's message; `reproduce` exits 0 |
| FSL-75 | flirt | the replica `larmorx-nc fsl flirt` (`larmorx fsl flirt`, `lx.fsl.flirt`) and `larmorx-nc fsl applyxfm4D`, mcflirt's replica (`larmorx-nc fsl mcflirt`) too; FLIRT's clean-room original (`flirt`, `applyxfm4D`) the same | the background value of a volume 3 voxels wide (a pyramid level, the input's padding) comes from a buffer too small for its border: FLIRT corrupts its heap and takes the percentile of the values that fit; a single voxel reads an empty buffer | the percentile of the whole border, named; `reproduce` FLIRT's values (FLIRT itself may abort there); a single voxel refused in both modes; fslmaths' replica (`-subsamp2`, `-subsamp2offc` of an image 3 voxels wide): named in both modes, the result the same (the value is never used) |
| FSL-76 | makerot | both: the replica `larmorx-nc fsl makerot` and the clean-room original (`larmorx fsl makerot`, `lx.fsl.makerot`) | the axis is divided by the square root of its length: a rotation by the angle times √length | the axis divided by its length, named; `reproduce` FSL's matrix |
| FSL-77 | makerot | the same | an axis or centre of other than three values: past the values, what the vector's buffer holds | an error naming FSL-77; `reproduce` FSL's reading, named |
| FSL-78 | midtrans | both: the replica `larmorx-nc fsl midtrans` and the clean-room original (`larmorx fsl midtrans`, `lx.fsl.midtrans`) | an error of the computation (a singular matrix, a matrix that is not 4 × 4) prints its message and exits with status 0, nothing written | exit status 1 with the message, named; `reproduce` exits 0 |
| FSL-79 | applyxfm4D | both: the replica `larmorx-nc fsl applyxfm4D` and the clean-room original (`larmorx fsl applyxfm4D`, `lx.fsl.applyxfm4d`) | spline interpolation of an integer image keeps the spline coefficients and each value in the image's integer type (a coarser, shifted spline) | computed as for a float image, named where the output changes; `reproduce` FSL's values |
| FSL-80 | applyxfm4D | the same | `-3D` with sinc uses the default blackman kernel of width 7 instead of the rectangular one of width 9 it asks for | the rectangular width-9 kernel, named where the output changes; `reproduce` FSL's kernel |
| FSL-81 | aff2rigid | both: the replica `larmorx-nc fsl aff2rigid` and the clean-room original (`larmorx fsl aff2rigid`, `lx.fsl.aff2rigid`) | FSL 6.0.7.23's script stops with a Python error under NumPy 2 before writing its matrix | the matrix computed and written, named; `reproduce` FSL's error and exit status 1 |
| FSL-90 | flirt | both: the replica `larmorx-nc fsl flirt` and the clean-room original (`larmorx fsl flirt`, `lx.fsl.flirt`) | with `-anglerep quaternion` the search's starting points (Euler angles) are read as a quaternion's vector part: most lose their rotation | composed as Euler angles, named; `reproduce` FLIRT's composition and its messages |
| FSL-91 | flirt | the same | a `-refweight` or `-inweight` with no voxel of at least 0.01 (an empty mask): every cost constant, the matrix an artefact of the search | an error (exit status 1), named; `reproduce` FLIRT's registration |
| FSL-92 | flirt | the same | an input or reference of one voxel (1 × 1 × 1) is registered: the matrix an artefact of the search | an error (exit status 1), named; `reproduce` FLIRT's registration |
| FSL-93 | flirt | the same | a header voxel size of 0 makes the base scale 0: FLIRT never finishes (`-basescale 0` the same) | the size counted as 1 for the base scale, as reading the image counts it, named; `reproduce` and `-basescale 0`: an error (FLIRT never finishes) |
| FSL-96 | fast | both: the replica `larmorx-nc fsl fast` and the clean-room original (`larmorx fsl fast`, `lx.fsl.fast`; `implementation="clean-room"` (0.1.0rc1's spelling `"original"` still works) or `--implementation clean-room`, and `"auto"` without `larmorx-nc`), each in its own way where noted | `-p`'s probability maps outside the brain mask (and everywhere with `--nopve` and priors or `-W 0 -O 0`) are memory FAST never writes | 0, named in both modes |
| FSL-97 | fast | the same | several channels with `-N` and `-b` or `-B`: FAST saves a bias field it never computed | no bias field (1, and each channel's image), named in both modes |
| FSL-98 | fast | the same | several channels: the class sort gives a class another class's covariance and posteriors when the classes move in a cycle | each class its own statistics, named; `reproduce` FAST's |
| FSL-99 | fast | the same | a smoothness (`-H`, `-f`, `-R`) that is not a finite number, `-l` of 0 or less or not finite, `-n` below 1: used as given | an error (exit status 1), named; `reproduce` FAST's arithmetic |
| FSL-100 | fast | the same | `FSLDIR` unset: FAST aborts, even without priors | segments (with `-a` and no `-A`: an error asking for the priors' names), named; `reproduce` FAST's abort |
| FSL-101 | fast | the same | priors FLIRT could not register: FAST says they are not used, then crashes on priors it never allocated | segments without priors, named; `reproduce` FAST's messages and abort (an error where FAST crashes) |
| FSL-102 | fast | the same | `-a` runs FLIRT through the shell with the names unquoted | each name whole, FLIRT's replica (the clean-room original: FLIRT's clean-room original) in the same process, named; `reproduce` splits the names at blanks |
| FSL-103 | fast | the same | the mask leaves out the voxels of the image's maximum at 2^24 and above | every finite voxel above 0, named; `reproduce` FAST's mask |
| FSL-104 | fast | the same | channels of different sizes are read and written past their ends | an error in both modes (`reproduce`: FAST's abort where its reads stay inside the images) |
| FSL-111 | applyxfm4D | both: the replica `larmorx-nc fsl applyxfm4D` and the clean-room original (`larmorx fsl applyxfm4D`, `lx.fsl.applyxfm4d`; the replica names it in its default mode only) | a uint8 image's values 128 to 255 are read as v − 256 (signed bytes): the interpolation, the background value and the spline's coefficients of the negative values | read as stored, named where a written value changes; `reproduce` FSL's reading |
| FSL-116 | topup | the replica `larmorx-nc fsl topup` (`larmorx fsl topup`, `lx.fsl.topup`) | above one thread (`--nthr`, `FSL_NUM_THREADS`) the result changes with the thread count | FSL's one-thread result at any thread count (no switch: never reproduced) |
| FSL-117 | topup | the same | membrane energy with Levenberg-Marquardt: the regulariser's Hessian in other units than its cost and gradient | the Hessian in the cost's units, named; `reproduce` FSL's |
| FSL-118 | topup | the same | `--regrid=1` with subsampling factors whose largest does not divide the others: topup stops at the first level ("invalid subsampling factor") | the grid grows by their least common multiple, named; `reproduce` FSL's error |
| FSL-119 | topup | the same | `--fout` and `--featout` shift the input's intent parameters by one place | the parameters in place, named when they differ; `reproduce` FSL's |
| FSL-120 | topup | the same | an `--acqp` row-count mismatch names the empty `--datain` value | the message names the `--acqp` file; `reproduce` FSL's |
| FSL-121 | topup | the same | `FSLDIR` unset and a configuration name not found: a C++ library message | an error naming the configuration and `FSLDIR`; `reproduce` FSL's message |
| FSL-122 | topup | the same | a configuration line longer than 1023 characters after its first word ends the reading silently | lines of any length, named when a setting followed; `reproduce` FSL's |
| FSL-123, FSL-125, FSL-126 | topup | the same | a negative `--miter`, `--fwhm` or `--lambda` is used as given | an error (exit status 1), named; `reproduce` FSL's arithmetic |
| FSL-124 | topup | the same | a negative `--warpres`: the knot spacing wraps and FSL exhausts the memory | an error in both modes |
| FSL-132 | applytopup | the replica `larmorx-nc fsl applytopup` (`larmorx fsl applytopup`, `lx.fsl.applytopup`) | the first volume of the first image resampled trilinearly whatever `--interp` asks | the method asked for on every volume, named; `reproduce` FSL's |
| FSL-133 | applytopup | both: the replica and the clean-room original (`larmorx fsl applytopup`, `lx.fsl.applytopup`; the original's `reproduce` since 2026-11-04) | `lsr` and the `vb` methods wrap a negative index along a line by 2^32 modulo its length | wrapped around the line, named; `reproduce` FSL's |
| FSL-134 | applytopup | both, as FSL-133 | `jac` with a field image scales the y displacement by the x voxel size; a field on another grid is not refused | the y voxel size, named; another grid refused (in both modes where FSL reads past its lines); `reproduce` FSL's |
| FSL-135 | applytopup | the same | an unknown `--method` writes nothing (exit status 0); `lsr` and `vb` without movements abort | an error with the reason, named; `reproduce` FSL's |
| FSL-141 | applytopup | the same | the `vb` methods' counts of values in 32-bit integers wrap on very large inputs | 64-bit counts, named when they differ; `reproduce` the wrapped counts |
| FSL-142 | applytopup | the same | `vb3D` and `vb4D` count two data points per line whatever the images | every image's points, named; `reproduce` FSL's |
| FSL-143 | applytopup | the same | `vb3D` and `vb4D` build their prior with half the weight between slices: it is indefinite and the iterations diverge | the full weight, named; `reproduce` FSL's |
| FSL-144 | applytopup | both: the replica `larmorx-nc fsl applytopup` and the clean-room original (`larmorx fsl applytopup`, `lx.fsl.applytopup`) | `--method=jac` with a phase encoding along z (which topup does not estimate) leaves the image uncorrected, silently | refused, named; `reproduce` FSL's output |
| FSL-145 | topup | both: the replica `larmorx-nc fsl topup` and the clean-room original (`larmorx fsl topup`, `lx.fsl.topup`) | `--splineorder=2` lays two coefficients on an axis shorter than two knot spacings (one when shorter than one spacing): the field is forced towards 0 at its far end | the general count, named; `reproduce` FSL's count exactly, with FSL's error when a level or the outputs refit a single coefficient (the clean-room original since 2026-11-04) |
| FSL-146 | topup | both, as FSL-145 | with volumes encoded along different axes (AP, PA, LR, RL) the gradient is not the cost's | the cost's own gradient, named; `reproduce` FSL's |
| FSL-151 | fslmaths | the replica `larmorx-nc fsl fslmaths` (`larmorx fsl fslmaths`, `lx.fsl.fslmaths` and its typed wrappers) | a value converted to an integer type outside its range, or NaN, wraps around | clamped, NaN as 0, named; `reproduce` FSL's |
| FSL-152 | fslmaths | the same | the thresholds, `-bin`, `-binv` and `-mas` bound their other side by the maximum plus 1, which wraps or rounds back: the largest voxels zeroed | that side bounds nothing, named; `reproduce` FSL's |
| FSL-153 | fslmaths | the same | a NaN first voxel makes the extremes NaN (thresholds, `-range`, the reductions' maxima and minima, `-tfce`, `-roc`); NaN in the robust range | NaN values left out, named; `reproduce` FSL's |
| FSL-154 | fslmaths | the same | `-dt char` and `-dt input` read a uint8 image's 128 to 255 as negative | unsigned bytes, named; `reproduce` FSL's |
| FSL-155 | fslmaths | the same | `-dt input` of int8, uint16, uint32, int64, uint64 or float128 writes nothing (exit status 0) | computed in the closest type, named; `reproduce` FSL's |
| FSL-156 | fslmaths | the same | integer divisions by zero crash | refused in both modes |
| FSL-157 | fslmaths | the same | `-odt input` on int8 and uint16 truncates, and writes int8 as uint8 | rounded, int8 as int8, named; `reproduce` FSL's |
| FSL-158 | fslmaths | the same | an operation reads past the end of the command line | refused in both modes (FSL's defined abort reproduced) |
| FSL-159 | fslmaths | the same | `-div`, `-rem`, `-max`, `-min` with an image of another size read misplaced values | an error, named; `reproduce` FSL's where it reads inside the image |
| FSL-160 | fslmaths | the same | a Gaussian of zero width makes `-s`, `-fmean`, `-fmeanu` NaN | the image unchanged, named; `reproduce` FSL's |
| FSL-161 | fslmaths | the same | a kernel without voxels (or of an unknown type) is used anyway | an error, named; `reproduce` FSL's |
| FSL-162 | fslmaths | the same | `-fmedian`, `-dilD`, `-rank`, `-ranknorm` stop at a NaN | NaN values left out, named; `reproduce` FSL's exception |
| FSL-163, FSL-164 | fslmaths | the same | `-subsamp2`, `-subsamp2offc` and `-dog_edge` of a 4D image fail or treat its first volume only | every volume, named; `reproduce` FSL's |
| FSL-165 | fslmaths | the same | `-fillh` of a single slice crashes | filled in its plane, named; `reproduce` refused |
| FSL-166 | fslmaths | the same | `-tensor_decomp` stops at a non-finite tensor | that voxel 0, named; `reproduce` FSL's exception |
| FSL-167 | fslmaths | the same | `-Tstd` (X, Y, Z) and `-ranknorm` take an unclamped variance: NaN | the masked form, named; `reproduce` FSL's |
| FSL-168 | fslmaths | the same | `-Tmedian`, `-Tperc` of values holding NaN are arbitrary | NaN values left out, named; `reproduce` FSL's (refused where its sort leaves the values) |
| FSL-169 | fslmaths | the same | `-pval`, `-pval0`, `-cpval` with NaN statistics | NaN p-values, NaN permutations left out, named; `reproduce` FSL's |
| FSL-170 | fslmaths | the same | `-ztop` of an infinite z is NaN | 0 or 1, named; `reproduce` FSL's |
| FSL-171 | fslmaths | the same | `-bptf` with a sigma beyond `int` crashes | an error, named; `reproduce` FSL's (refused where FSL crashes) |
| FSL-172 | fslmaths | the same | `-ptoz` of p below about 1.1e-16 gives infinity and a domain error | the z of p, named; `reproduce` FSL's |
| FSL-174 to FSL-178 | fslmaths | the same | `-tfce` and `-tfceS`: a step that cannot advance, an image without positive values, other connectivities, the support's arrays, a voxel outside the image | corrected or refused, named; `reproduce` FSL's where defined (FSL-173: no effect, never named) |
| FSL-179, FSL-180 | fslmaths | the same | `-roc` with a noise image of another size, or without true or noise voxels | an error, named; `reproduce` FSL's where defined |
| FSL-181 | fslstats | the replica `larmorx-nc fsl fslstats` (`larmorx fsl fslstats`, `lx.fsl.fslstats` and its typed wrappers; BET's replica runs it) | NaN values in the order statistics, percentiles, histograms and robust range | NaN values left out, named; `reproduce` FSL's |
| FSL-182 | fslstats | the same | `-s` and `-S` without a mask: an unclamped variance, `-S`'s squares in single precision | the masked forms, named; `reproduce` FSL's |
| FSL-183 | fslstats | the same | `-t` with a 4D `-k` or `-d` image fails | the time point's volume, named; `reproduce` FSL's errors |
| FSL-184 | fslstats | the same | `-x`, `-X` of an empty mask crash | refused in both modes |
| FSL-185 | fslstats | the same | `-e`, `-E` of a constant image crash | entropy 0, named; `reproduce` refused |
| FSL-186 | fslstats | the same | `-H` with a maximum not above its minimum prints nothing | an error, named; `reproduce` FSL's |
| FSL-187 | fslstats, fslmaths, bet2, flirt | the fslstats and fslmaths replicas, BET's and FLIRT's replicas; the clean-room originals of fslmaths, fslstats, BET and FLIRT | a value far above a histogram's range counts in its first bin (`-H`, `-e`, `-E`, the robust range) | the last bin, named; `reproduce` FSL's |
| FSL-188 | fslstats | the same as FSL-181 | `-w` of a 4D image without nonzero voxels: a negative time range | the whole range, named; `reproduce` FSL's |
| FSL-189 | fslstats | the same as FSL-181 | `-json` writes voxel counts in single precision | exact, named; `reproduce` FSL's |
| FSL-191 | fslmaths | the clean-room original `larmorx fsl fslmaths` (`lx.fsl.fslmaths`, `implementation="clean-room"`); the replica gives FSL's NaN volume in both modes | with a kernel large enough for FSL's FFT, one NaN or infinite voxel makes `-fmean`'s and `-fmeanu`'s whole volume NaN | NaN only within the kernel's reach, named; `reproduce` FSL's NaN volume |
| FSL-192 | fslmaths | the clean-room original; the replica mirrors in both modes | with a kernel large enough for FSL's FFT, `-fmean` and `-fmeanu` apply the kernel mirrored, where smaller kernels apply it as stored | the direct sum's orientation at every size, named; `reproduce` FSL's mirroring |
| FSL-193 | fslmaths | the clean-room original; the replica skips silently (not run) | `-roc` with a curve file that cannot be written writes no curve and says nothing | an error naming the file; `reproduce` FSL's silent skip |
| FSL-201 | topup | both: the replica `larmorx-nc fsl topup` and the clean-room original (`larmorx fsl topup`, `lx.fsl.topup`; the original's `reproduce` since 2026-11-04) | with `--estmov=1`, the rotation derivatives of the movements are not the cost's (forward differences of single-precision rotation matrices): the minimisers end elsewhere than the cost's minimum | the exact derivatives, named; `reproduce` FSL's |
| FSL-202 | fast | both: the replica `larmorx-nc fsl fast` and the clean-room original (`larmorx fsl fast`, `lx.fsl.fast`; the original since 2026-11-05) | one channel: each class's variance loses most of its digits (the square of a single-precision mean); fMRIPrep's call's outputs move with it | the mean's square in double precision, named; `reproduce` FSL's |
| FSL-203 | fast | the same | an input whose first voxel is NaN: the mask is empty and FAST stops (exit status 255) | the extrema over the values that are numbers, named; `reproduce` FSL's stop |
| FSL-204 | pointflirt | both: the replica `larmorx-nc fsl pointflirt` and the clean-room original (`larmorx fsl pointflirt`, `lx.fsl.pointflirt`) | two coordinate files without points: pointflirt crashes | an error in both modes (exit status 1) |
| FSL-211 | standard_space_roi | both: the replica `larmorx-nc fsl standard_space_roi` and the clean-room original (`larmorx fsl standard_space_roi`, `lx.fsl.standard_space_roi`) | names with blanks split into words: an input, reference or mask reported not valid, an output writing and removing other files, an option ending the options with the shell's `[` message, FLIRT's options split again | each argument one word; `reproduce` bash's splitting and `[`'s messages |
| FSL-212 | standard_space_roi | the same | the cleanup removes every `<output>_tmp*` file, also files the run did not create | only the run's own (the others named); `reproduce` FSL's glob |
| FSL-213 | standard_space_roi | the same | a variable `maskthr` in the environment is applied, as fslmaths options, to the transformed mask | ignored (named when set); `reproduce` applies it |
| FSL-214 | standard_space_roi | the same | no step's status is checked: after a program fails the script goes on and mostly exits 0 without an output | stops at the first failure (exit 1); `reproduce` goes on |
| FSL-215 | fslroi | both: the replica `larmorx-nc fsl fslroi` and the clean-room original (`larmorx fsl fslroi`, `lx.fsl.fslroi`) | exits 0 after the errors it reports (an unreadable image, `Invalid ROI dimensions`, a time index outside the series) | exit 1, the messages unchanged; `reproduce` exit 0 |
| FSL-216 | bet `-S` | both: the replica `larmorx-nc fsl bet -S` and the clean-room original (`larmorx fsl bet -S`, `lx.fsl.bet(variation="eyes")`) | the eye threshold is computed by `dc` from the mean and deviation fslstats prints: an exponent, a minus sign, `nan` or `inf` are read as dc's commands, the threshold garbage | the numbers read as numbers; a mean or deviation that is not a number refused (exit 1); `reproduce` GNU dc's result and messages |
| FSL-217 | fslroi, fslmerge (`bet -F`, `-Z`) | the replica `larmorx-nc fsl fslroi`, `bet -F`, `bet -Z` (`lx.fsl.fslroi`, `lx.fsl.bet(variation="fmri")`, `variation="small_fov"`); the clean-room original's `fslroi`, `bet -F` and `bet -Z` (since 2026-11-05) | an int8 image is written as uint8 with the same bytes: negative values become 128 to 255 (inside `bet -F` and `-Z`, bet2 runs on them) | int8 kept with its values (fslroi's output int8, named); `reproduce` FSL's uint8 |
| FSL-241 | midtrans | the clean-room original (`larmorx fsl midtrans`, `lx.fsl.midtrans`); the replica writes FSL's result | transforms whose averages reach beyond double precision: rows of NaN, or a size error, with exit status 0 | an error in both modes (exit status 1) |
| FSL-242 | topup | the clean-room original (`larmorx fsl topup`, `lx.fsl.topup`); the replica: its author to check | with `--minmet=1`, a level whose last iteration is rejected ends at that rejected, worse point | the lowest cost the level found, named; `reproduce` FSL's point |
| FSL-261 | prelude `--removeramps` | both: the replica `larmorx-nc fsl prelude` and the clean-room original (`larmorx fsl prelude`, `lx.fsl.prelude`; the original since 2026-11-06) | the ramps are estimated, removed and restored over every column, row and slice but the last; an image of one slice keeps its ramp | every column, row and slice; `reproduce` FSL's |
| FSL-262 | prelude `--savemask`, `-l` | the same | with several volumes only the last volume's mask and labels are kept | one series of every volume's; `reproduce` FSL's |
| FSL-263 | prelude `-c` | the same | an image that is not complex is read as complex (its bytes as floats, the imaginary parts from memory never written) | refused (exit status 1); `reproduce` FSL's reading, the undefined values filled with zeros |
| FSL-264 | prelude `-c` | the same | a big-endian complex64 image has its real and imaginary parts swapped | each part read in its own byte order; `reproduce` FSL's |
| FSL-265 | prelude `-c` | the same | a complex128 image is read from memory past an empty buffer | read as complex128; `reproduce` zeros, named |
| FSL-266 | prelude `-v --removeramps` | the same | writes `grot` into the working directory | not written; `reproduce` writes it |
| FSL-268 | prelude | the same | NaN magnitudes enter the threshold's sort; a NaN first voxel empties the mask | NaN left out of the threshold and the maximum; `reproduce` FSL's (a sort outside the values refused) |
| FSL-269 | prelude | the same | NaN phases inside the mask move a region by about 2^31 cycles | NaN voxels left out of the mask, NaN in the output; `reproduce` FSL's (`-s`'s sort outside the values refused) |
| FSL-270 | prelude `--start`, `--end` | the same | `--end` before `--start`: nothing written, exit status 0 | refused (exit status 1); `reproduce` FSL's |
| FSL-271 | prelude `-a`, `-m` | the same | a magnitude or mask of another size is read by the phase's indices | refused (exit status 1); `reproduce` FSL's |
| FSL-272 | prelude | the same | a NaN first phase value skips the phase range check and the rewrap to [−π, π] | the extrema of the other values: rewrapped, or FSL's range error (exit 255), as without the NaN; `reproduce` FSL's |
| FSL-273 | applytopup | both: the replica `larmorx-nc fsl applytopup` and the clean-room original (`larmorx fsl applytopup`, `lx.fsl.applytopup`; a field image as it was, a coefficient field since 2026-11-07) | `--method=jac`'s Jacobian scaled by the field's own voxel sizes when they differ from the images' | the Jacobian of the displacement applied; `reproduce` FSL's |
| FSL-40 | bet2 | `larmorx fsl bet2`, `bet`, `lx.fsl.bet` | the first `.hdr` of a name is removed wherever it stands; a name with `.img` and no `.hdr` aborts | a trailing image extension removed |
| FSL-41 | bet2 | `larmorx fsl bet2`, `bet`, `lx.fsl.bet` | FSL 6.0.7.17: a constant or binary image crashed reading the median of an empty list. **Fixed in FSL 6.0.7.23** (the robust maximum; the replica follows it in both modes) | the robust maximum, as FSL 6.0.7.23 |
| FSL-42 | bet2 | `larmorx fsl bet2`, `bet`, `lx.fsl.bet` | NaN `-f`/`-g`, a negative, NaN or infinite `-r`, `-w` ≤ 0, a non-finite `-c` or search depth used as given | an error naming the value (exit 1; decided 2026-10-24, rule B) |
| FSL-43 | bet2, betsurf | both programs | a mask's fill starts at the surface's centroid unchecked: one voxel outside the image (a single slice) FSL writes and reads outside the volume; further out it crashes | the fill from the nearest voxel inside; `reproduce` FSL's fill by the image's linear index (memory beyond the volume read as not part of the mask), and skips a fill FSL crashes |
| FSL-44 | bet | `larmorx fsl bet` | names with blanks split into words; an empty argument ends the options | each argument one word |
| FSL-45 | bet `-Z` | `larmorx fsl bet -Z`, `lx.fsl.bet(variation="small_fov")` | the outputs cropped back by `imglob` from the PATH: left padded when FSL is not on it | exactly its outputs cropped |
| FSL-46 | bet | `larmorx fsl bet` | every `<output>_tmp*` file removed | only the run's own |
| FSL-47 | betsurf `--t1only` | `larmorx fsl betsurf -1 -m`, `lx.fsl.betsurf(masks=True)` | the scalp mask filled from the outer skull surface's centre in the padded grid | from the scalp surface's |
| FSL-48 | betsurf | `larmorx fsl betsurf`, `lx.fsl.betsurf(t2=...)` | a T2 on another grid sampled at the T1's voxel coordinates | an error (decided 2026-10-24, rule B) |
| FSL-50 | betsurf | both | one profile with an empty search range ends the program (255, no message, no output) | the profile dropped (the clean-room original since 2026-11-05: its scalp counted in both modes, as FSL 6.0.7.23 was observed to do on 43 images; the stop not reproduced) |
| FSL-51 | betsurf | both | profile searches read past the samples, into memory never set | the profile dropped; `reproduce` reads "nothing there" and warns |
| FSL-52 | betsurf | both | a mesh file read without checks: FSL crashes on values it never set or faces naming missing vertices | an error naming the problem; `reproduce` takes 0 for the values never set, leaves out those faces and writes the outputs |
| FSL-53 | betsurf | both | a matrix with fewer than 12 readable numbers: entries never set | an error (decided 2026-10-24, rule B); `reproduce` uses 0 |
| FSL-54 | betsurf `--t1only` | `larmorx fsl betsurf -1` | exit status 0 after a failure | the failure's status (255) |
| FSL-55 | betsurf | both | NaN inside the brain surface: the 98th percentile undefined | an error (decided 2026-10-24, rule B) |
| FSL-56 | FSL's NIfTI writer | every FSL replica (`larmorx fsl bet2`, `bet`, `betsurf`, `mcflirt`) with `FSL_LOAD_NIFTI_EXTENSIONS` | several extensions of different sizes: a wrong `vox_offset` | the correct offset |
| FSL-58 | betsurf | both | no voxel of the T1 inside the brain surface: FSL reads the 98th percentile of an empty list and crashes | an error naming FSL-58; `reproduce` takes it as 0 |
| FSL-59 | mcflirt | `larmorx mri hmc -sinc_final`, `-nn_final`, `lx.mri.hmc(final="sinc"|"nearest")`, either implementation | FSL 6.0.7.23 resamples trilinearly whatever the option | the interpolation asked for; `reproduce` trilinear; named where the two series differ |
| FSL-60 | FSL's NIfTI layer | every image name of `larmorx fsl ...` and `larmorx mri hmc` holding `.img` before its extension | FSL 6.0.7.23 opens the name with its last `.img` made `.hdr` (a pair's data file keeps its name) | the name given; `reproduce` FSL's renamed name |
| FSL-61 | bet2 | `larmorx fsl bet2 --binaryMask=<mask>` with a mask on another grid | FSL reads and writes outside the mask | an error in both modes |
| FSL-62 | bet2 | `larmorx fsl bet2 --ct --binaryMask=<mask>` | FSL writes the mask, masked, as the brain image | the CT input masked; `reproduce` FSL's |
| FSL-63 | bet | `larmorx fsl bet <in> <out> -R -e ...`, `lx.fsl.bet(..., variation="robust", mesh=True)` | with `-R`, and with `-B -s` (2026-11-04), a leading `-e` is dropped: no mesh | the options as given (the mesh written); `reproduce` FSL's |
| FSL-64 | mcflirt, bet (FSL 6.0.7.23) | `larmorx-nc fsl mcflirt`, `larmorx-nc fsl bet`, `lx.mri.hmc(implementation="replica")`, `lx.fsl.bet` | the last bits of results computed from 4 × 4 inverses and solves depend on the CPU FSL runs on | the order of FSL's library on CPUs without AVX-512, on every platform |
| SCI-02 | SciPy `ndimage` | `lx.ndimage.*` | NaN results written to a signed integer output, and a `cval` an integer input cannot hold, are converted as x86-64 converts them (C leaves it undefined) | NaN is 0, `cval` clamped |
| FS-1730 | FreeSurfer `talairach_avi` | `lx.freesurfer.talairach_avi` | a head stored in another voxel order than the conformed one (RAS order, for example) gives a mirrored transform, exit status 0 | the axes' order taken from the header ([freesurfer-talairach.md](freesurfer-talairach.md)) |
| FS-1731 | FreeSurfer `talairach_avi` | `lx.freesurfer.talairach_avi` | an input that cannot be read ends with exit status 1 and nothing on standard output | the reason printed |
| FS-1736 | FreeSurfer `talairach_avi` | `lx.freesurfer.talairach_avi` | `--atlas` with an atlas on another grid than MNI305's gives a transform scaled by the ratio of the voxel sizes, exit status 0 | the atlas's own grid |
| FS-271 | FreeSurfer `mri_ca_register` | `larmorx freesurfer mri_ca_register` | an option without its number or file: FreeSurfer reads past the arguments (a crash, or `(null)` as the name) | a message that names the option, exit status 1 ([freesurfer-mri-ca-register.md](freesurfer-mri-ca-register.md)) |
| FS-273 | FreeSurfer `mri_ca_register` | `larmorx freesurfer mri_ca_register` | more than 100 `-ri` files written past a table of 100 | an error, in both modes |
| FS-280 | FreeSurfer `mri_ca_register` | `larmorx freesurfer mri_ca_register`, `lx.freesurfer.mri_ca_register` | `-VF` with a file that cannot be made crashes before the morph is written | an error, in both modes |
| FS-1483 | FreeSurfer `mri_ca_register` | `larmorx freesurfer mri_ca_register`, `lx.freesurfer.mri_ca_register` | a line of a `-ri` file that does not read keeps the previous line's numbers | an error that names the line |
| FS-1486 | FreeSurfer `mri_ca_register` | `larmorx freesurfer mri_ca_register`, `lx.freesurfer.mri_ca_register` | an unsigned 16-bit head is never blurred | blurred as the other types |
| FS-1375 | FreeSurfer `mri_em_register` | `larmorx freesurfer mri_em_register` | an option without its value: FreeSurfer reads past the arguments (a crash, or `(null)` as the name) | a message, exit status 1 |
| FS-1381 | FreeSurfer `mri_em_register` | `larmorx freesurfer mri_em_register` | `-t` with a transform that is not from voxels to voxels: its kind printed as part of a memory address | the kind, in both modes |
| FS-1488 | FreeSurfer `mri_em_register` | `larmorx freesurfer mri_em_register`, `lx.freesurfer.mri_em_register` | an output that cannot be written: a message and exit status 0 | the same message, exit status 1 |
| FS-1385 | FreeSurfer `mri_em_register` | `larmorx freesurfer mri_em_register` | `-rh` prints a white matter mean that was never set | the right hemisphere's mean; the transform is the same |
| FS-333 | FreeSurfer `mri_em_register` | `larmorx freesurfer mri_em_register` | `-example`: a label of 1 to 10 voxels gets the sum of their intensities as its brightness | such a label is left as the atlas has it |
| FS-334 | FreeSurfer's T2 mask | `larmorx freesurfer mri_em_register` | `-t2mask`, `-amask` with a T2 image that is not of bytes: voxels far from any erased one are erased | the neighbours themselves are tested |
| FS-335 | FreeSurfer `mri_em_register` | `larmorx freesurfer mri_em_register` | samples nearer to one another than the atlas's points (`-spacing 1`, `-scales 4`): a crash | every point of the atlas is sampled |
| FS-336 | FreeSurfer `mri_em_register` | `larmorx freesurfer mri_em_register` | `-baby`, `-exvivo` with an atlas of several contrasts: the program is stopped (status 134) | the mode over all contrasts |
| FS-337 | FreeSurfer `mri_em_register` | `larmorx freesurfer mri_em_register` | `-d`, `-r` with several inputs: all but the first become empty | every input is moved |
| FS-271 | FreeSurfer `mri_ca_label` | `larmorx freesurfer mri_ca_label` | an option without its value: FreeSurfer reads past the arguments | a message, exit status 1 |
| FS-332 | FreeSurfer `mri_ca_label` | `larmorx freesurfer mri_ca_label` | `-insert-wm-bet-putctx`: the output loses its colour table and its command lines after an error | both kept |
| FS-1426 | FreeSurfer `mri_ca_label` | `larmorx freesurfer mri_ca_label` | `-wm`, `-fwm` with a segmentation that is not of bytes: its values are read from other places | read by the file's own type |
| FS-1427 | FreeSurfer `mri_ca_label` | `larmorx freesurfer mri_ca_label` | `-fcd`: every white matter hypointensity gets the left side's label | each keeps its side |
| FS-1428 | FreeSurfer `mri_ca_label` | `larmorx freesurfer mri_ca_label` | `-fcd`: white matter is searched only where the atlas has no left cortex | compared with its own side's cortex and white matter |
| FS-1431 | FreeSurfer `mri_ca_label` | `larmorx freesurfer mri_ca_label` | `-e`: a voxel is compared with the class of a neighbour's label in place of its own; white matter that stays white matter is counted as changed | compared with its own label's class, the changes counted |
| FS-1432 | FreeSurfer `mri_ca_label` | `larmorx freesurfer mri_ca_label` | `-e`: an unknown voxel away from any cortex or white matter counts as the left side's | it stays unknown |
| FS-1435 | FreeSurfer `mri_ca_label` | `larmorx freesurfer mri_ca_label` | `-wmsa`: the white matter gets the caudate's covariance | its own |
| FS-1436 | FreeSurfer `mri_ca_label` | `larmorx freesurfer mri_ca_label` | `-wmsa`: a voxel outside the atlas surrounded by white matter: a crash | it keeps its label |
| FS-2191 | FreeSurfer `mri_ca_label` | `larmorx freesurfer mri_ca_label` | `-wmsa_probs`: the prior of one hypointensity label alone | the sum over all of them |
| FS-2190 | FreeSurfer `mri_ca_label` | `larmorx freesurfer mri_ca_label` | `-gsmooth`: the atlas's prior points lose their training counts | kept |
| FS-2192 | FreeSurfer `mri_ca_label` | `larmorx freesurfer mri_ca_label` | `-mri`: the head's own intensity where the atlas has no class of the likeliest label | 0 |
| FS-1352 | FreeSurfer `mri_ca_label` | `larmorx freesurfer mri_ca_label` | `-renormalize_iter`, `-cross-sequence` with an atlas without a label above 100 (recon-all's): a crash | every label is looked at |
| FS-1354 | FreeSurfer `mri_ca_label` | `larmorx freesurfer mri_ca_label` | `-histo-norm`: labels the list has not are scaled by memory contents | they keep their intensities |
| FS-1355 | FreeSurfer `mri_ca_label` | `larmorx freesurfer mri_ca_label` | `-histo-norm`: the first subject is left out of its acquisition's average | every subject counts |
| FS-1438 | FreeSurfer `mri_ca_label` | `larmorx freesurfer mri_ca_label` | `-sa-aqueduct` without a third or a fourth ventricle: a crash | the aqueduct is not continued |
| FS-1439 | FreeSurfer `mri_ca_label` | `larmorx freesurfer mri_ca_label` | `-sa-aqueduct`: the aqueduct's entry written past a short colour table | the table made longer |
| FS-291 | FreeSurfer `mri_ca_label` | `larmorx freesurfer mri_ca_label` | `-f` with an image that is not of bytes: read as bytes | refused with a message |
| FS-338 | FreeSurfer `mri_ca_normalize`, `mri_em_register` | `larmorx freesurfer mri_ca_normalize`, `larmorx freesurfer mri_em_register` | a mask opened in place (`-seg`, `-aseg`, `-amask`) keeps what lies far from its eroded voxels | a real opening |
| FS-1461 | FreeSurfer `mri_ca_normalize` | `larmorx freesurfer mri_ca_normalize` | a control point moved to an even voxel beside it lands on another voxel than the one found | it lands on the one found |
| FS-1465, FS-1474 | FreeSurfer `mri_ca_normalize` | `larmorx freesurfer mri_ca_normalize` | an option without its value: FreeSurfer reads past the arguments | a message, exit status 1 |
| FS-1466, FS-1475 | FreeSurfer `mri_ca_normalize` | `larmorx freesurfer mri_ca_normalize` | a head of odd extent: the last plane becomes 0 and its neighbours darker; with `-seg` a crash | the field's last plane repeated |
| FS-1470 | FreeSurfer `mri_ca_normalize` | `larmorx freesurfer mri_ca_normalize` | a T2 image that cannot be read: the message names the mask | the T2 image named |
| FS-1471, FS-1477 | FreeSurfer `mri_ca_normalize` | `larmorx freesurfer mri_ca_normalize` | `-renorm`: a line without a label and an intensity takes the numbers of the line before | a message, exit status 1 |
| FS-1473 | FreeSurfer `mri_ca_normalize` | `larmorx freesurfer mri_ca_normalize` | one output fewer than inputs: a crash after the first outputs | a message at once, exit status 1 |
| FS-1476 | FreeSurfer `mri_ca_normalize` | `larmorx freesurfer mri_ca_normalize` | `-seg`, `-aseg` with a head of 32-bit integers: a crash | a message, exit status 1 |
| FS-1737 | FreeSurfer `talairach_avi` | `lx.freesurfer.talairach_avi` | a volume of 32-bit or unsigned 16-bit integers is refused, exit status 1 | registered |
| FS-1738 | FreeSurfer `talairach_avi` | `larmorx freesurfer talairach_avi` | a transform in the current folder loses its voxel map | the voxel map left beside it |
| FS-1739 | FreeSurfer `talairach_avi` | `lx.freesurfer.talairach_avi` | a blank in a name ends the run with exit status 0 and nothing done | the names as given |
| FS-1171 | FreeSurfer `fs_temp_file` | `lx.freesurfer.fs_temp_file` | a base folder that cannot be used: the file made in another folder, without a message | an error ([freesurfer-file-names.md](freesurfer-file-names.md)) |
| FS-1173 | FreeSurfer `getfullpath` | `lx.freesurfer.getfullpath` | the name read again as shell words: blanks, patterns, braces, `~`, `=N` | the name as given |
| FS-1174 | FreeSurfer `getfullpath` | `lx.freesurfer.getfullpath` | backslash sequences in the answer read by `echo` | the path as it is |
| FS-1175 | FreeSurfer `getfullpath` | `lx.freesurfer.getfullpath` | a name that starts with a dash taken for an option | the name as given |
| FS-1176 | FreeSurfer `getfullpath` | `lx.freesurfer.getfullpath` | several blanks, a tab or a pattern in the folder's path changed or lost | the path as it is |
| FS-1146 | FreeSurfer `mri_info` | `larmorx freesurfer mri_info` | `--ysize` and `--zsize` print the column size | the row and the slice size ([freesurfer-mri-info.md](freesurfer-mri-info.md)) |
| FS-1147 | FreeSurfer `mri_info` | `larmorx freesurfer mri_info` | `-it` has no effect | the volume read as the type given; an unknown type an error |
| FS-1148 | FreeSurfer `mri_info` | `larmorx freesurfer mri_info` | a morph whose extension mixes cases crashes it | taken for a morph (whose reader is not built yet) |
| FS-1149 | FreeSurfer `mri_info` | `larmorx freesurfer mri_info` | more than 100 volumes write over its settings | every volume reported |
| FS-1150 | FreeSurfer `mri_info` | `larmorx freesurfer mri_info` | `-it` or `--otags` without a value crashes it | an error, exit status 1 |
| FS-1151 | FreeSurfer `mri_info` | `larmorx freesurfer mri_info` | `--otags` with a file that cannot be made says nothing | an error, exit status 1 |
| FS-1152 | FreeSurfer `mri_info` | `larmorx freesurfer mri_info` | `--ras2vox` of a matrix without an inverse crashes it | an error, exit status 1 |
| FS-1153 | FreeSurfer `mri_info` | `larmorx freesurfer mri_info` | `--stats` counts a frame's voxels in 32 bits | counted in 64 bits |
| FS-1127 | FreeSurfer `mri_make_uchar` | `larmorx freesurfer mri_make_uchar` | without an output's name everything is computed, then a crash | the usage, exit status 1 ([freesurfer-mri-make-uchar.md](freesurfer-mri-make-uchar.md)) |
| FS-1128 | FreeSurfer `mri_make_uchar` | `larmorx freesurfer mri_make_uchar` | `-f`, `-w` or `-r` without a value crashes it | the usage, exit status 1 |
| FS-1129 | FreeSurfer `mri_make_uchar` | `lx.freesurfer.mri_make_uchar` | a file that cannot be written: exit status 0 | exit status 1 |
| FS-1130 | FreeSurfer `mri_make_uchar` | `lx.freesurfer.mri_make_uchar` | an error message for every voxel of a volume that is not coronal | no message |
| FS-1131 | FreeSurfer `mri_make_uchar` | `lx.freesurfer.mri_make_uchar` | a volume that gives no line becomes 0 everywhere | an error, nothing written |
| FS-1132 | FreeSurfer `mri_mask` | `larmorx freesurfer mri_mask` | an option without all its values crashes it | an error and the help ([freesurfer-mri-mask.md](freesurfer-mri-mask.md)) |
| FS-1133 | FreeSurfer `mri_mask` | `lx.freesurfer.mri_mask` | `-BBEQ` crashes when there is no such box | an error, exit status 1 |
| FS-1134 | FreeSurfer `mri_mask` | `lx.freesurfer.mri_mask` | transforms that do not follow one another crash it | an error, exit status 1 |
| FS-1135 | FreeSurfer `mri_mask` | `lx.freesurfer.mri_mask` | a transform without an inverse between the grids: no mask, then a crash | an error, exit status 1 |
| FS-1154 | FreeSurfer `mri_add_xform_to_header` | `lx.freesurfer.mri_add_xform_to_header` | a transform's name of 1,024 letters or more stops it | the whole name written ([freesurfer-mri-add-xform-to-header.md](freesurfer-mri-add-xform-to-header.md)) |
| FS-1155 | FreeSurfer `mri_add_xform_to_header` | `lx.freesurfer.mri_add_xform_to_header` | an output that cannot be written: exit status 0 | exit status 1 |
| FS-1156 | FreeSurfer `mri_add_xform_to_header` | `larmorx freesurfer mri_add_xform_to_header` | a folder's name of 1,014 letters or more stops it | the file written |
| FS-1157 | FreeSurfer `mri_add_xform_to_header` | `larmorx freesurfer mri_add_xform_to_header` | `COR-.info` gives the pixel's size as the slices' thickness | the thickness |
| FS-1158 | FreeSurfer `mri_add_xform_to_header` | `larmorx freesurfer mri_add_xform_to_header` | with `-c`, `COR-.info` has no line for the transform | the line written |
| FS-1159 | FreeSurfer `lta_convert` | `larmorx freesurfer lta_convert` | an option without its value aborts or crashes it | an error, exit status 1 ([freesurfer-lta-convert.md](freesurfer-lta-convert.md)) |
| FS-1160 | FreeSurfer `lta_convert` | `lx.freesurfer.lta_convert` | the options after `--srcconform-size` or `--trgconform-size` are ignored | read |
| FS-1161 | FreeSurfer `lta_convert` | `lx.freesurfer.lta_convert` | the last section of ITK's text is read twice when the file ends with a new line: its centre applied twice | read once |
| FS-1162 | FreeSurfer `lta_convert` | `lx.freesurfer.lta_convert` | a word for a number in ITK's text: it never ends | an error in both modes |
| FS-1163 | FreeSurfer `lta_convert` | `lx.freesurfer.lta_convert` | a missing number takes the value of the row before | an error, exit status 1 |
| FS-1164 | FreeSurfer `lta_convert` | `lx.freesurfer.lta_convert` | a matrix without an inverse: it goes on, and crashes or writes nothing | an error, exit status 1 |
| FS-1165 | FreeSurfer `lta_convert` | `lx.freesurfer.lta_convert` | an FSL matrix or `register.dat` that cannot be read crashes it | an error, exit status 1 |
| FS-1166 | FreeSurfer `lta_convert` | `larmorx freesurfer lta_convert` | sampling factors of 0 or below, or that do not divide the sizes: a crash, sizes below 0, or ignored | an error, exit status 1 |
| FS-1167 | FreeSurfer `lta_convert` | `lx.freesurfer.lta_convert` | `--srcconform-dc` of axes without a main direction each reads outside its arrays | an error, exit status 1 |
| FS-1168 | FreeSurfer `lta_convert` | `lx.freesurfer.lta_convert` | a subject of 1,024 letters or more writes over other memory | the whole name kept |
| FS-1169 | FreeSurfer `lta_convert` | `larmorx freesurfer lta_convert` | after `--sqrt` the outputs hold a factor of the matrix | the matrix |
| FS-1170 | FreeSurfer `lta_convert` | `larmorx freesurfer lta_convert` | a word that is not an option ends the options without a message | an error, exit status 1 |
| FS-268 | FreeSurfer `mri_binarize` | `larmorx freesurfer mri_binarize` | `--crop-around-ras` gives the axes of some orientations each other's sizes | each axis its own ([freesurfer-mri-binarize.md](freesurfer-mri-binarize.md)) |
| FS-1018 | FreeSurfer `mri_binarize` | `lx.freesurfer.mri_binarize` | on several threads `--match` can miss voxels | matched as on one thread, in both modes |
| FS-1019 | FreeSurfer `mri_binarize` | `larmorx freesurfer mri_binarize` | `--rmax` prints the minimum as the maximum it sets | the maximum |
| FS-1020 | FreeSurfer `mri_binarize` | `larmorx freesurfer mri_binarize` | a false discovery rate that gives no threshold: memory contents are the threshold | an error, exit status 1 |
| FS-1023 | FreeSurfer `mri_binarize` | `lx.freesurfer.mri_binarize` | more than 1,000 labels write over other settings | all kept, in both modes |
| FS-1024 | FreeSurfer `mri_binarize` | `larmorx freesurfer mri_binarize` | `--dilate-vertex` with too few values prints another option's usage | its own |
| FS-1025 | FreeSurfer `mri_binarize` | `lx.freesurfer.mri_binarize` | islands or holes removed with the value 0: a crash | an error, exit status 1 |
| FS-1026 | FreeSurfer `mri_binarize` | `larmorx freesurfer mri_binarize` | a word that is no number in `--crop-around-ras` or `--match-ctab`: memory contents | an error, exit status 1 |
| FS-1281 | FreeSurfer `mri_pretess` | `larmorx freesurfer mri_pretess` | `-debug_voxel` without its three numbers crashes it | an error and the help ([freesurfer-mri-pretess.md](freesurfer-mri-pretess.md)) |
| FS-1282 | FreeSurfer `mri_pretess` | `lx.freesurfer.mri_pretess` | a label that no byte can be is looked for and never found | an error, exit status 1 |
| FS-1285 | FreeSurfer `mri_pretess` | `lx.freesurfer.mri_pretess` | an output that cannot be written: exit status 0 | exit status 1 |
| FS-1328 | FreeSurfer `AntsN4BiasFieldCorrectionFs` | `lx.freesurfer.ants_n4_bias_field_correction_fs` | a volume or mask that cannot be read crashes it | an error, exit status 1 ([freesurfer-ants-n4.md](freesurfer-ants-n4.md)) |
| FS-1329 | FreeSurfer `AntsN4BiasFieldCorrectionFs` | `lx.freesurfer.ants_n4_bias_field_correction_fs` | with a mask, `--rescale` gives the voxels outside it a value | they stay 0 |
| FS-1330 | FreeSurfer `AntsN4BiasFieldCorrectionFs`, `AntsDenoiseImageFs` | `lx.freesurfer.ants_n4_bias_field_correction_fs`, `lx.freesurfer.ants_denoise_image_fs` | what ITK refuses ends it with an abort | ITK's message, exit status 1 |
| FS-1331 | FreeSurfer `AntsN4BiasFieldCorrectionFs` | `lx.freesurfer.ants_n4_bias_field_correction_fs` | a negative number of iterations is about 4.3 billion | an error, exit status 1 |
| FS-1332 | FreeSurfer `AntsN4BiasFieldCorrectionFs` | `lx.freesurfer.ants_n4_bias_field_correction_fs` | the output changes with the number of threads | the output of one thread, in both modes |
| FS-1333 | FreeSurfer `AntsDenoiseImageFs` | `lx.freesurfer.ants_denoise_image_fs` | a volume that cannot be read crashes it | an error, exit status 1 ([freesurfer-ants-denoise.md](freesurfer-ants-denoise.md)) |
| FS-1334 | FreeSurfer `AntsDenoiseImageFs` | `lx.freesurfer.ants_denoise_image_fs` | an output that cannot be written: exit status 0 | the writer's exit status |
| FS-1335 | FreeSurfer `AntsN4BiasFieldCorrectionFs` | `lx.freesurfer.ants_n4_bias_field_correction_fs` | voxels of 0 or less stay in the logarithm of the image as they are | kept, in both modes, until its effect on recon-all is measured |
| FS-1119 | FreeSurfer `mris_calc` | `lx.freesurfer.mris_calc` | names longer than 65,535 bytes abort it | the name is used whole ([freesurfer-mris-calc.md](freesurfer-mris-calc.md)) |
| FS-1120 | FreeSurfer `mris_calc` | `lx.freesurfer.mris_calc` | an output that cannot be written: exit status 0 | an error, exit status 252 |
| FS-1121 | FreeSurfer `mris_calc` | `lx.freesurfer.mris_calc` | two volumes of other dimensions with as many values are combined | an error, exit status 10 |
| FS-1122 | FreeSurfer `mris_calc` | `lx.freesurfer.mris_calc` | an action of two values without a second input crashes it | an error, exit status 10 |
| FS-1123 | FreeSurfer `mris_calc` | `larmorx freesurfer mris_calc` | an option without its value crashes it | an error, exit status 1 |
| FS-1124 | FreeSurfer `mris_calc` | `larmorx freesurfer mris_calc` | `-threads` with a word prints memory contents | `nthreads 0`, in both modes |
| FS-1125 | FreeSurfer `mris_calc` | `lx.freesurfer.mris_calc` | a label's vertex outside the values is written outside the program's mask | an error, exit status 10 |
| FS-1126 | FreeSurfer `mris_calc` | `lx.freesurfer.mris_calc_stats` | past 16,777,216 values an index and the counts are rounded | exact |
| FS-1236 | FreeSurfer `mri_edit_wm_with_aseg` | `lx.freesurfer.mri_edit_wm_with_aseg` | structures at the volume's border: it reads and writes outside the volume | 0 is read there, nothing written ([freesurfer-mri-edit-wm-with-aseg.md](freesurfer-mri-edit-wm-with-aseg.md)) |
| FS-1237 | FreeSurfer `mri_edit_wm_with_aseg` | `lx.freesurfer.mri_edit_wm_with_aseg` | under the hippocampus one of four neighbours is mistaken for the one on the other side | the neighbour itself (1 to 10 voxels of a head) |
| FS-1238 | FreeSurfer `mri_edit_wm_with_aseg` | `lx.freesurfer.mri_edit_wm_with_aseg` | `-keep-hailvcp` does not take its two values from the command line | taken |
| FS-1239 | FreeSurfer `mri_edit_wm_with_aseg` | `larmorx freesurfer mri_edit_wm_with_aseg` | an option without all its values crashes it | an error and the help, exit status 1 |
| FS-1240 | FreeSurfer `mri_edit_wm_with_aseg` | `lx.freesurfer.mri_edit_wm_with_aseg` | an output that cannot be written: exit status 0 | exit status 1 |
| FS-1740 | FreeSurfer `mri_edit_wm_with_aseg` | `lx.freesurfer.mri_edit_wm_with_aseg` | with labels that are not bytes, the search for paths to the cortex never ends on some volumes | it ends without a path, in both modes |
| FS-1101 | FreeSurfer `mri_segstats` | `lx.freesurfer.mri_segstats` | names of 1,000 bytes or more are cut | used whole ([freesurfer-mri-segstats.md](freesurfer-mri-segstats.md)) |
| FS-1102 | FreeSurfer `mri_segstats` | `lx.freesurfer.mri_segstats` | names of 1,000 bytes or more are written over other memory | used whole |
| FS-1103 | FreeSurfer `mri_segstats` | `larmorx freesurfer mri_segstats` | `--mul`, `--div`, `--rescale-by-seg` with a word that is no number: memory contents | an error, exit status 1 |
| FS-1104 | FreeSurfer `mri_segstats` | `larmorx freesurfer mri_segstats` | `--vox` with too few numbers crashes it | an error, exit status 255 |
| FS-1105 | FreeSurfer `mri_segstats` | `larmorx freesurfer mri_segstats` | messages that name a wrong count of arguments | the right one |
| FS-1106 | FreeSurfer `mri_segstats` | `larmorx freesurfer mri_segstats` | the summary's `MaskInvert` holds the mask's frame | whether the mask was inverted |
| FS-1107 | FreeSurfer `mri_segstats` | `larmorx freesurfer mri_segstats` | `--gtm-default-seg-merge-choroid` leaves labels 62 and 80 unmerged | merged |
| FS-1108 | FreeSurfer `mri_segstats` | `larmorx freesurfer mri_segstats` | `--replace-file` counts the replacements before it twice | once |
| FS-1109 | FreeSurfer `mri_segstats` | `lx.freesurfer.mri_segstats` | more than 1,000 labels write over other settings | all kept, in both modes |
| FS-1111 | FreeSurfer `mri_segstats` | `lx.freesurfer.mri_segstats` | a file that cannot be written crashes it | an error, exit status 1 |
| FS-1112 | FreeSurfer `mri_segstats` | `larmorx freesurfer mri_segstats` | `--qa-stats` without the subject's volumes crashes it | an error, exit status 1 |
| FS-1113 | FreeSurfer `mri_segstats` | `larmorx freesurfer mri_segstats` | the brain's volumes without a subject: an abort | an error, exit status 1 |
| FS-1115 | FreeSurfer `mri_segstats` | `larmorx freesurfer mri_segstats` | `--seg-from-input` with an input that cannot be read crashes it | an error, exit status 1 |
| FS-1116 | FreeSurfer `mri_segstats` | `lx.freesurfer.mri_segstats` | a label outside the colour table given first: memory contents decide | refused |
| FS-1118 | FreeSurfer `mri_segstats` | `lx.freesurfer.mri_segstats` | a label outside the colour table is taken as the one before it was | refused |
| FS-1741 | FreeSurfer `mri_segstats` | `larmorx freesurfer mri_segstats` | `--reg` and `--regheader` put the image into a volume of the segmentation's type: rounded, with bytes also cut at 0 and 255 | the image's values as they are |
| FS-1194 | FreeSurfer `mri_concat` | `larmorx freesurfer mri_concat` | a word of 2,000 bytes in a `--f` list runs on into the next ([freesurfer-mri-concat.md](freesurfer-mri-concat.md)) | each word an input |
| FS-1195 | FreeSurfer `mri_concat` | `larmorx freesurfer mri_concat` | `--f` opens the first word of a name with blanks | the whole name |
| FS-1196 | FreeSurfer `mri_concat` | `larmorx freesurfer mri_concat` | `--f` with an empty name: memory contents | the empty name: an error, in both modes |
| FS-1197 | FreeSurfer `mri_concat` | `larmorx freesurfer mri_concat` | `--f` with a name of 2,009 bytes or more aborts it | the whole name |
| FS-1198 | FreeSurfer `mri_concat` | `larmorx freesurfer mri_concat` | lists of more than 400,000 inputs crash it | an error, exit status 1 |
| FS-1200 | FreeSurfer `mri_concat` | `lx.freesurfer.mri_concat` | `--rms` of a file cut short crashes it | an error, exit status 1 |
| FS-1241 | FreeSurfer `mri_concat` | `larmorx freesurfer mri_concat` | `--no-check` with inputs that do not fit reads and writes past the volumes | an error, exit status 1 |
| FS-1242 | FreeSurfer `mri_concat` | `lx.freesurfer.mri_concat` | counts of frames past 2,147,483,647 wrap | an error, exit status 1 |
| FS-1243 | FreeSurfer `mri_concat` | `larmorx freesurfer mri_concat` | `--no-check` with too few weights: memory contents | FS-1241's error |
| FS-1244 | FreeSurfer `mri_concat` | `larmorx freesurfer mri_concat` | `--pca` with a very long output name aborts it | the whole name |
| FS-1245 | FreeSurfer `mri_concat` | `larmorx freesurfer mri_concat` | `--pca` with an output name without a known ending: its files are named `(null)` | the output's name |
| FS-1246 | FreeSurfer `mri_concat` | `lx.freesurfer.mri_concat` | a message names the matrix's rows for its columns | its columns |
| FS-1247 | FreeSurfer `mri_concat` | `larmorx freesurfer mri_concat` | `--zconcat` with a word for the slices to skip: memory contents | an error, exit status 1 |
| FS-1248 | FreeSurfer `mri_concat` | `lx.freesurfer.mri_concat` | a mask of other dimensions is read at the volume's voxels | an error, exit status 1 |
| FS-1742 | FreeSurfer `mri_concat` | `lx.freesurfer.mri_concat` | `--paired-*` where an earlier step left an odd number of frames crashes it | an error, exit status 1 |
| FS-590 | FreeSurfer `mri_normalize` | `lx.freesurfer.mri_normalize` | the start of the search for the white matter's peaks lies past the peaks found: memory contents ([freesurfer-mri-normalize.md](freesurfer-mri-normalize.md)) | the last peak found |
| FS-592 | FreeSurfer `mri_normalize` | `larmorx freesurfer mri_normalize` | a gentle search's limits outside 0 to 255 (`-a`, `-b`) wrap within a byte | the limits themselves |
| FS-597 | FreeSurfer `mri_normalize` | `lx.freesurfer.mri_normalize` | intensities of the tissues' peaks and valleys taken from memory outside the histogram (a line of the output; at times a crash) | 0, in both modes |
| FS-598 | FreeSurfer `mri_normalize` | `lx.freesurfer.mri_normalize` | a head in which fewer than 10 voxels can be white matter: the search never ends | an error, exit status 252 |
| FS-599 | FreeSurfer `mri_normalize` | `lx.freesurfer.mri_normalize` | the search for control points gives up on its eleventh pass even when that one finds enough | that pass is kept |
| FS-600 | FreeSurfer `mri_normalize` | `lx.freesurfer.mri_normalize` | peaks never written are memory contents | 0, in both modes |
| FS-1014 | FreeSurfer `mri_normalize` | `lx.freesurfer.mri_normalize` | a segmentation without white matter: the threshold is memory contents | 0, in both modes |
| FS-1016 | FreeSurfer `mri_normalize` | `larmorx freesurfer mri_normalize` | an option without its last number crashes it | an error, exit status 1, in both modes |
| FS-1017 | FreeSurfer `mri_normalize` | `larmorx freesurfer mri_normalize` | a step that gives no volume crashes it, or the run goes on without it | an error, exit status 1 |
| FS-1201 | FreeSurfer `mri_cc` | `lx.freesurfer.mri_cc` | more than 500 columns between the hemispheres: written past a table ([freesurfer-mri-cc.md](freesurfer-mri-cc.md)) | an error, exit status 252, in both modes |
| FS-1202 | FreeSurfer `mri_cc` | `lx.freesurfer.mri_cc` | a slice without a fornix can lose voxels of the callosum's front | none is lost |
| FS-1203 | FreeSurfer `mri_cc` | `larmorx freesurfer mri_cc` | an option without its value crashes it | an error and the help, exit status 1 |
| FS-1204 | FreeSurfer `mri_cc` | `lx.freesurfer.mri_cc` | exit status 0 when a file cannot be written | exit status 1 |
| FS-1205 | FreeSurfer `mri_cc` | `larmorx freesurfer mri_cc` | `-a 0` without a readable `mri/wm` crashes it | an error, exit status 255 |
| FS-1206 | FreeSurfer `mri_cc` | `larmorx freesurfer mri_cc` | `-a 0` with voxels below 0.5 mm: written past its tables | an error, exit status 252, in both modes |
| FS-1207 | FreeSurfer `mri_cc` | `larmorx freesurfer mri_cc` | `-a 0` with voxels above 1.31 mm reads areas never made | 0, in both modes |
| FS-1208 | FreeSurfer `mri_cc` | `larmorx freesurfer mri_cc` | `-a 0`: the row before a table's first | 0, in both modes |
| FS-1209 | FreeSurfer `mri_cc` | `larmorx freesurfer mri_cc` | `-a 0` never ends on slices of more than 257 columns | an error, exit status 1, in both modes |
| FS-1210 | FreeSurfer `mri_cc` | `larmorx freesurfer mri_cc` | `-a 0` where no callosum is found takes millimetres for voxels | the point's voxel |
| FS-1211 | FreeSurfer `mri_cc` | `lx.freesurfer.mri_cc` | more than 50 divisions crash it | an error, exit status 253 |
| FS-1212 | FreeSurfer `mri_cc` | `larmorx freesurfer mri_cc` | a name of 1,024 bytes or more ends it | the name kept whole |
| FS-1213 | FreeSurfer `mri_cc` | `lx.freesurfer.mri_cc` | `-d` below 1 counts outside its table | an error, exit status 252 |
| FS-1214 | FreeSurfer `mri_cc` | `larmorx freesurfer mri_cc` | the measurement file (diagnostics only) prints five counts whatever the number of parts | 0 for the others |
| FS-1215 | FreeSurfer `mri_cc` | `lx.freesurfer.mri_cc` | `-t` past the volume's last column reads other voxels | an error, exit status 252 |
| FS-1021 | FreeSurfer `mri_binarize` | `lx.freesurfer.mri_binarize` | `--fix-vol-topo` crashes on a mask that is one sphere already | the mask as it is |
| FS-1022 | FreeSurfer `mri_binarize` | `lx.freesurfer.mri_binarize` | `--fix-vol-topo` can lose the mask's first voxel | kept |
| FS-1027 | FreeSurfer `mri_binarize` | `lx.freesurfer.mri_binarize` | `--fix-vol-topo` holds on to 1.25 GB of address space a step: no file, exit status 0, or a crash when there is no more | it holds nothing |
| FS-1117 | FreeSurfer `mri_segstats` | `larmorx freesurfer mri_segstats` | `--ctab-gca` with a label that the colour table lacks crashes it | an error, exit status 1 |
| FS-1291 | FreeSurfer `mri_fill` | `lx.freesurfer.mri_fill` | a segmentation of another size: other voxels of the memory, or a crash ([freesurfer-mri-fill.md](freesurfer-mri-fill.md)) | an error, exit status 1 |
| FS-1292 | FreeSurfer `mri_fill` | `larmorx freesurfer mri_fill` | an option without its values crashes it, or it goes on without them | an error, exit status 1 |
| FS-1293 | FreeSurfer `mri_fill` | `lx.freesurfer.mri_fill` | voxels below 0.5 mm, or of 15 mm and more, without a segmentation: memory that is not its own | an error, in both modes |
| FS-1295 | FreeSurfer `mri_fill` | `larmorx freesurfer mri_fill` | `-D` whose file cannot be opened crashes it | an error, exit status 1 |
| FS-1296 | FreeSurfer `mri_fill` | `larmorx freesurfer mri_fill` | settings on which it never ends | an error, in both modes |
| FS-1298 | FreeSurfer `mri_fill` | `lx.freesurfer.mri_fill` | a step that gives no volume crashes it | an error, exit status 1 |
| FS-1299 | FreeSurfer `mri_fill` | `lx.freesurfer.mri_fill` | exit status 0 when the output cannot be written | exit status 1 |
| FS-1300 | FreeSurfer `mri_fill` | `lx.freesurfer.mri_fill` | volumes that are no cubes, or whose sides go on to the edge: voxels past the ends of rows, or a crash | the volume's own voxels alone |
| FS-1301 | FreeSurfer `mri_fill` | `lx.freesurfer.mri_fill` | `-lhonly` and `-rhonly` without a segmentation always crash | the other side is filled |
| FS-1302 | FreeSurfer `mri_fill` | `larmorx freesurfer mri_fill` | a fill from a seed outside the volume: another voxel's, or a crash | an error, exit status 1 |
| FS-982 | FreeSurfer `mri_binarize` | `larmorx freesurfer mri_binarize` | `--dilate-vertex-sum` counts the vertices of all its passes, and gives up too early on a small surface ([freesurfer-mri-binarize.md](freesurfer-mri-binarize.md)) | the last disk's alone |
| FS-983 | FreeSurfer `mri_binarize` | `larmorx freesurfer mri_binarize` | `--dilate-vertex-sum` with a sum of 0 or below crashes it | an error, exit status 1 |
| FS-60 | FreeSurfer `mri_fill` | `lx.freesurfer.mri_fill` | a segmentation that names a transform and white matter that names none (a `wm.mgz` written by other software): `free(): double free detected`, exit status 134 ([freesurfer-mri-fill.md](freesurfer-mri-fill.md)) | the fill goes on, in both modes |
| FS-1031 | FreeSurfer `mri_convert` | `larmorx freesurfer mri_convert` | `--in_stats_table` of a name without an extension crashes it | an error, exit status 1 |
| FS-1038 | FreeSurfer `mri_convert` | `larmorx freesurfer mri_convert` | `--rescale`, `-sc`, `-osc`, `--rescale-voxel` without their values crash it | an error and the help, exit status 1 |
| FS-1040 | FreeSurfer `mri_convert` | `larmorx freesurfer mri_convert` | `--rescale-voxel` with a word that is no number: memory contents | 0, in both modes |
| FS-1041 | FreeSurfer `mri_convert` | `larmorx freesurfer mri_convert` | more than 2,000 frames after `-f` are written past its list | all are kept, in both modes |
| FS-1043 | FreeSurfer `mri_convert` | `larmorx freesurfer mri_convert` | `--left-right-reverse` without an axis to the left or right crashes it | an error, exit status 1 |
| FS-1045 | FreeSurfer `mri_convert` | `lx.freesurfer.mri_convert` | its warning about axes that are not orthogonal never looks at the second and the third | it looks at all three pairs |
| FS-1047 | FreeSurfer `mri_convert` | `lx.freesurfer.mri_convert` | `--like` a volume that cannot be read crashes it | an error, exit status 1 |
| FS-1048 | FreeSurfer `mri_convert` | `lx.freesurfer.mri_convert` | a morph applied inverted (`-ait`) is written to `t.mgz` in the working folder too | nothing is written there |
| FS-1049 | FreeSurfer `mri_convert` | `larmorx freesurfer mri_convert` | `--ascii` to a file that cannot be made crashes it | an error, exit status 1 |
| FS-1050 | FreeSurfer `mri_convert` | `larmorx freesurfer mri_convert` | `--out_stats_table` crashes when no table can be made | an error, exit status 1 |
| FS-1051 | FreeSurfer `mri_convert` | `larmorx freesurfer mri_convert` | `--split` names of 1,024 bytes or more are written past their place | the names kept whole |
| FS-1052 | FreeSurfer `mri_convert` | `lx.freesurfer.mri_convert` | a step that gives no volume crashes it | an error, exit status 1 |
| FS-1743 | FreeSurfer `mri_convert` | `lx.freesurfer.mri_convert` | `--like` of a volume of several frames crashes it | every frame |
| FS-1744 | FreeSurfer `mri_convert` | `lx.freesurfer.mri_convert` | `--downsample` by a factor that does not divide the size reads past the volume's end | not read, in both modes |
| FS-1745 | FreeSurfer `mri_convert` | `lx.freesurfer.mri_convert` | `--like` without a transform does not see what the command line says of the input's place (`-iis`, `-iid`, `-ic`, `--left-right-reverse`, ...) | it is used |
| FS-1297 | FreeSurfer `mri_fill` | `lx.freesurfer.mri_fill` | without a segmentation, a side that touches itself by an edge or a corner is mended along the columns and the rows, never along the slices ([freesurfer-mri-fill.md](freesurfer-mri-fill.md)) | along the slices too, after the other two |
| FS-1746 | FreeSurfer `mri_normalize` | `larmorx freesurfer mri_normalize` | `-surface` with `-r` writes its own control points and field over the two files that `-r` names to be read ([freesurfer-mri-normalize.md](freesurfer-mri-normalize.md)) | they stay as they are |
| FS-1747 | FreeSurfer `mri_vol2vol` | `larmorx freesurfer mri_vol2vol` | `--crop` or `--soap` with `--disp` and no `--o` crashes it after its work | an error, exit status 1 |
| FS-1177 | FreeSurfer `mri_vol2vol` | `larmorx freesurfer mri_vol2vol` | `--crop`, which makes its own target, is refused without one | the crop is made |
| FS-1179 | FreeSurfer `mri_vol2vol` | `larmorx freesurfer mri_vol2vol` | `--downsample` with a second or third factor of 0 crashes it; with a first factor of 0 it is not seen | an error, exit status 1 |
| FS-1180 | FreeSurfer `mri_vol2vol` | `larmorx freesurfer mri_vol2vol` | `--inv` with a transform and no `--mov` crashes it where it needs that volume's header | an error, exit status 1 |
| FS-1181 | FreeSurfer `mri_vol2vol` | `larmorx freesurfer mri_vol2vol` | `--crop` cuts one voxel more than the box along each axis, and crashes at the volume's end | the box itself |
| FS-1183 | FreeSurfer `mri_vol2vol` | `larmorx freesurfer mri_vol2vol` | `--reg` with a `register.dat` and a target always stops | its matrix is the registration |
| FS-1188 | FreeSurfer `mri_vol2vol` | `larmorx freesurfer mri_vol2vol` | `--gcam` with two transforms and no morph refuses the second one where it fits | it is used |
| FS-1189 | FreeSurfer `mri_vol2vol` | `larmorx freesurfer mri_vol2vol` | `--gcam` with a voxel shift map along a negative direction crashes it | minus the map along that axis |
| FS-1190, FS-1193 | FreeSurfer `mri_vol2vol` | `larmorx freesurfer mri_vol2vol` | `--gcam0` without a destination, `--cost` without a segmentation: crashes | an error, exit status 1 |
| GIFTI-01 | gifticlib, in FreeSurfer, AFNI and others | everything that reads GIFTI files | a file with its numbers as text: a number may be lost where a piece of the file ends behind a minus sign, and every later one stands one place too early | every number in its own place |
| FS-2024 | FreeSurfer `mri_segreg` | `lx.freesurfer.mri_segreg` | `--out-reg` with an `.lta` names the two volumes the wrong way round: the image is mirrored by whatever reads it | the right way round |
| FS-575 | FreeSurfer `mri_segment` | `larmorx freesurfer mri_segment` | `-seg` with a dilation below 1 crashes it ([freesurfer-mri-segment.md](freesurfer-mri-segment.md)) | an error, exit status 252 |
| FS-1216 | FreeSurfer `mri_segment` | `larmorx freesurfer mri_segment` | `-polvlen` above 24.75 writes over memory it does not own | an error, exit status 252 |
| FS-1217 | FreeSurfer `mri_segment` | `larmorx freesurfer mri_segment` | `-polvwsize` with an even or negative number: memory contents | an error, exit status 252 |
| FS-1218 | FreeSurfer `mri_segment` | `larmorx freesurfer mri_segment` | `-polvwsize` of 17 or more writes over memory it does not own | an error, exit status 252 |
| FS-1219 | FreeSurfer `mri_segment` | `larmorx freesurfer mri_segment` | an option without its values crashes it | an error and the help, exit status 1 |
| FS-1220 | FreeSurfer `mri_segment` | `larmorx freesurfer mri_segment` | `-b <sigma>` reads its number from the option's own name: 0 | the number given |
| FS-1221 | FreeSurfer `mri_segment` | `larmorx freesurfer mri_segment` | `-seg` reads `aseg.presurf.mgz` of the working folder whatever it names | the file named |
| FS-1222 | FreeSurfer `mri_segment` | `larmorx freesurfer mri_segment` | `-seg` with a volume of other dimensions reads past it | an error, exit status 252, in both modes |
| FS-1223 | FreeSurfer `mri_segment` | `larmorx freesurfer mri_segment` | `-min-wm-mask` with a volume of other dimensions reads past it | an error, exit status 252, in both modes |
| FS-1225 | FreeSurfer `mri_segment` | `larmorx freesurfer mri_segment` | `-min-wm-mask` with a mask that is not of bytes: other voxels' bytes | the mask has no effect, as with one of bytes |
| FS-1226 | FreeSurfer `mri_segment` | `lx.freesurfer.mri_segment` | exit status 0 when the output cannot be written | exit status 1 |
| FS-1227 | FreeSurfer `mri_segment` | `lx.freesurfer.mri_segment` | `-fillv` where there is no ventricle crashes it | nothing is added |
| FS-1228 | FreeSurfer `mri_segment` | `lx.freesurfer.mri_segment` | `-fillbg` and `-fillv` on slices that are not coronal use points never computed | an error, exit status 253 |
| FS-1231 | FreeSurfer `mri_segment` | `larmorx freesurfer mri_segment` | `-seg` whose segmentation keeps no white matter: memory contents | an error, exit status 252 |

Rows naming `larmorx fsl mcflirt` are the replica's (`larmorx-nc`, `lx.mri.hmc(implementation="replica")`); it shares the clean-room original's corrections of FSL-01, -03, -05 to -10, -13 and -14. Rows FSL-40 to FSL-58 are BET's replica's (`larmorx-nc`: `larmorx fsl bet`, `bet2`, `betsurf`, `lx.fsl.bet`, `lx.fsl.betsurf`; there "both" means the command line and the Python function); BET's clean-room original (`crates/larmorx-fsl`; `larmorx fsl bet`, `bet2`, `betsurf`, and `lx.fsl.bet`, `lx.fsl.betsurf` with `implementation="clean-room"`, or `"auto"` without `larmorx-nc`) shares these corrections and their `reproduce` switches: `bet2` and `bet` since 2026-10-30, `betsurf` (FSL-43, -47, -48, -50 to -55, -58) since 2026-10-31. FSL-49 and FSL-57 are kept as FSL's (rule C). Rows FSL-96 to FSL-104 are FAST's replica's (`larmorx-nc fsl fast`; `larmorx fsl fast` and `lx.fsl.fast` run it); inside `-a` FAST also meets FLIRT's FSL-09 and FSL-68 (FLIRT's replica, in the same process). Rows FSL-116 to FSL-143 are topup's and applytopup's replicas' (`larmorx-nc fsl topup` and `fsl applytopup`; `larmorx fsl topup|applytopup`, `lx.fsl.topup` and `lx.fsl.applytopup` run them when `larmorx-nc` is installed); topup's and applytopup's clean-room original (`crates/larmorx-fsl`; `implementation="clean-room"`, or `"auto"` without `larmorx-nc`; 2026-11-03) shares these corrections and their `reproduce` switches where FSL's behaviour is defined and known from black-box runs (FSL-133's wrap of lines whose length does not divide 2^32 and FSL-134's field in another shape are not: it restores those lines circularly and refuses that field in both modes), and adds FSL-144 to FSL-146; applytopup with `--datatype` also meets FSL-09 (the integer output's rounding). FSL-127 to FSL-131 are defects of FSL's libraries no tool reaches (the register). Rows FSL-151 to FSL-189 are fslmaths' and fslstats' replicas' (`larmorx-nc fsl fslmaths` and `fsl fslstats`; `larmorx fsl fslmaths|fslstats`, `lx.fsl.fslmaths`, `lx.fsl.fslstats` and their typed wrappers run them until the clean-room originals); fslmaths' `-subsamp2` also meets FLIRT's FSL-75 (named in both modes, the result the same), FSL-187 is shared with BET's and FLIRT's replicas, and GLIBC-07 is fslmaths' `-dt double` functions and FFT convolution.

**ANTs and ITK** (2026-10-12; the tables of each tool's page say which apply to it:
[ImageMath](ants-image-math.md#upstream-defects-d13),
[ThresholdImage](ants-threshold-image.md#upstream-defects-d13),
[MultiplyImages](ants-multiply-images.md#upstream-defects-d13),
[SmoothImage](ants-smooth-image.md#upstream-defects-d13),
[ResampleImageBySpacing](ants-resample-image-by-spacing.md#upstream-defects-d13),
[ResampleImage](ants-resample-image.md#upstream-defects-d13),
[N4BiasFieldCorrection](ants-n4.md#upstream-defects-d13),
[DenoiseImage](ants-denoise.md#upstream-defects-d13),
[antsApplyTransforms](ants-apply-transforms.md#upstream-defects-d13)):

| ID | Original | The original's defect | larmorx's default |
|---|---|---|---|
| ANTS-03 | ANTs I/O | file names of fewer than 3 characters are neither read nor written, silently | read and written like any other |
| ANTS-04 | ImageMath | exit 0 after an operation that failed and wrote nothing | exit 1 |
| ANTS-05 | ImageMath | `1e` and `-` are the number 0, `1e40` is `FLT_MAX`, no operand is 1 | an error (no operand allowed where 1 means the image alone) |
| ANTS-06 | ANTs programs | values out of an integer type's range, and NaN, wrap around (x86-64's answer; C++ leaves it undefined) | clamped, NaN to 0, with a warning |
| ANTS-07 | ImageMath, MultiplyImages | a smaller second image is read past its voxels | an error (`reproduce`: read as ANTs where it stays inside the buffer, 0 beyond) |
| ANTS-08 | ImageMath `/` | divides only where the divisor is positive; other voxels keep the previous result | divides wherever the divisor is not 0, 0 where it is |
| ANTS-09 | ImageMath `total`, `mean` | the image holds running sums | every voxel holds the printed value |
| ANTS-10 | ImageMath `vtotal` | an image of zeros | an error |
| ANTS-11, ANTS-12, ANTS-13 | ImageMath `Neg`, `TruncateImageIntensity`, `Normalize` | ranges found with `else if` or from fixed starts | the true ranges |
| ANTS-14 | ImageMath `G` | NaN everywhere above a variance of about 709 voxels² | a finite kernel (scaled Bessel functions) |
| ANTS-15 | ImageMath `G`, SmoothImage | a sigma list of the wrong length is not an error | an error |
| ANTS-16 | ImageMath `Laplacian` | the normalize flag read from the sigma's argument | from its own argument |
| ANTS-17 | ImageMath `ME`, `MO` | `ME r v` on a label map keeps every other label as 1; `MO r 0` is a dilation of the zeros | the eroded mask of `v`; the zeros opened |
| ANTS-19 | ImageMath `FillHoles` | `p ≤ 1` counts neighbours outside the image (memory beyond it on the end slices) | outside neighbours not counted |
| ANTS-20 | ImageMath `GetLargestComponent` | nothing kept: every voxel 1 | every voxel 0 |
| ANTS-22 | ImageMath `PadImage` | a fractional pad grows by ⌊2p⌋ and shifts by ⌊p⌋ (a negative one also misplaces the data by a voxel) | `trunc(p)` voxels on each side |
| ANTS-23 | ImageMath `ExtractContours` | labels are the truncated values (1.2 and 1.7 one label, 0.6 background) | every value its own label |
| ANTS-24 | ThresholdImage | an unknown mode is the lower bound `atof(mode)` | an error |
| ANTS-25 | ThresholdImage Otsu with a mask | range from `FLT_MIN` with `else if` | the true range |
| ANTS-27 | MultiplyImages | an unreadable second file multiplies by 0 | an error |
| ANTS-28 | ResampleImageBySpacing, SmoothImage | uninitialised memory reaches the output | ITK's error (`reproduce`: the buffer as zeros) |
| ANTS-29 | ResampleImage | size 1: an image of zeros, infinite spacing, NaN origin | an error (`reproduce`: ANTs' file byte for byte) |
| ANTS-30 | ResampleImage | the seventh argument is both the pixel type and the interpolator's parameter | parameters after the interpolator, the pixel type after them ([design](ants-resample-image.md#the-seventh-argument)) |
| ANTS-31 | ResampleImageBySpacing | `nn` read from the `addvox` argument; other dimensions do nothing | each from its own argument; other dimensions an error |
| ANTS-32 | ResampleImageBySpacing | the smoothing sigma `out/in − 1` taken in millimetres; points beyond the input get the value at index 1 | the sigma in input voxels; those points 0 |
| ANTS-33 | antsApplyTransforms | unknown `-u` kept as default; `MultiLabel`'s alpha and `GenericLabel`'s interpolator ignored | an error; honoured |
| ANTS-35 | N4BiasFieldCorrection | `-c`, `-b`, `-t` without brackets set nothing | the value is the first parameter |
| ANTS-36 | N4BiasFieldCorrection | an unreadable mask becomes ones | an error |
| ANTS-38 | N4 (ITK) | a first-voxel minimum is left out of the histogram | the true range |
| ANTS-39 | N4 (ITK) | 64, 128 or 256 bins padded to twice the FFT size needed | the exact size |
| ANTS-40 | N4 (ITK) | zero and negative voxels kept in the log image, inside the histogram and the fit | left out (as a mask of the positive voxels would) |
| ANTS-43 | DenoiseImage (ITK) | the Rician correction is NaN, and the bias 0, at a high SNR | a finite factor |
| ANTS-44 | DenoiseImage (ITK) | outside the mask the Rician bias stays the raw noise estimate of a centre | the smoothed and corrected bias wherever a patch of the mask reaches |
| ANTS-47 | DenoiseImage | an unreadable mask is no mask | an error |
| ANTS-49 | antsRegistration | a linear stage that throws is dropped, exit 0 | an error |
| ANTS-50 | antsRegistration | `--save-state` after linear stages: exit 1, nothing written | the state is written |
| ANTS-51 | antsRegistration | `-z 0`: files misnamed, then a read past the end of the names (crash) | every computed transform under its stage's name (`reproduce`: ANTs' files up to the crash, then an error) |
| ANTS-52 | antsAI | the translation grid does not move `Rigid`/`Similarity` start points in 2D, nor `Similarity` ones in 3D | translated as the 3D rigid ones |
| ANTS-53 | antsAI | `AlignGeometricCenters`/`AlignCentersOfMass` with iterations write an empty `.mat` | the alignment, as with 0 iterations |
| ANTS-54 | antsAffineInitializer | the eighth argument (the local search's iterations) is never read: 20 iterations whatever it says | the argument's iterations (0: no local search; text or a negative value: an error) |
| ANTS-55 | antsAI | a translation grid with fewer extents than dimensions read past its end | an error (`reproduce`: the missing extents read as 0) |
| ANTS-56 | antsAffineInitializer | a dimension other than 2, 3 or 4 runs as 2D | an error |
| ANTS-61 | antsRegistration | IGDM with ICP, PSE or JHCT in a stage, or after an image metric: only one kind of point set reaches ITK (an exception, the stage dropped; or a crash) | every metric gets its inputs (`reproduce`: ITK's exception, or a stop where ANTs crashes) |
| ANTS-62 | antsRegistration | a text point set ending with a newline gets one more record (uninitialised; a copy of the last one in the oracle's build) | no extra record (`reproduce`: the copy of the last record) |
| ANTS-63 | antsRegistration | a binary VTK point set's labels read only as far as one point's components | every label read (`reproduce`: ANTs' bytes, the unread labels 0) |
| ANTS-65 | antsRegistration | IGDM's estimated intensity sigma: the minima never updated, the moving maximum subtracted | the range of both point sets' intensities |
| ANTS-66 | antsRegistration | IGDM's value reads before its intensity arrays for neighbourhoods of more than one voxel | the centre intensity, as the derivative reads it (`reproduce`: the two intensities taken as equal) |
| ANTS-67 | antsRegistration | IGDM's `kNeighborhood` and `gradientSigma` are ignored (one neighbour, central differences) | the mean over the k nearest points, Gaussian gradients of that sigma |
| ANTS-68 | antsRegistration | IGDM's derivative lacks the Gaussians' `1/σ²`: not the value's gradient | the value's gradient |
| ANTS-70 | antsRegistration | IGDM's estimated distance sigma can be 0 (NaN parameters, the stage dropped) | at least one voxel |
| ANTS-71 | antsRegistration SyN | `--print-similarity-measure-interval` crashes without some transforms or with several metrics | the missing transforms are the identity, the first metric's images used |
| ANTS-73 | antsRegistration | an initial transform image that is not a field is read as one | refused |
| ANTS-74 | antsRegistration | `--save-state` after linear stages that follow SyN saves the SyN state alone | every transform |
| ANTS-75 | antsRegistration | the full-scale similarity and interval volumes fail with a field or a B-spline transform | the transforms used as they are |
| ANTS-76 | antsRegistration | the collapse loses transforms around B-spline transforms | every transform kept |
| ANTS-78 | antsRegistration | `BSplineDisplacementField`'s and `BSplineExponential`'s base-level meshes doubled at the base level | the mesh as given (twice it gives ANTs' result) |
| ANTS-79 | antsRegistration | the time-varying stages read their time indices and mesh from the last `-t` | each stage's own |
| ANTS-80 | antsRegistration | the exponential stages take their sigmas as millimetres | the units given |
| ANTS-81 | antsRegistration | `Exp` (the short name) writes no `InverseWarp` with `-z 0` | written |
| ANTS-90 | Atropos | `KMeans` with several images: the second k-means seeded from the mask's statistics, its labels never read | the second k-means from each class's means, its labels kept |
| ANTS-91 | Atropos | `Otsu`'s range from `FLT_MIN` with `else if` | the image's range in the mask |
| ANTS-92 | Atropos | `Random` labels voxels outside the mask, which enter the first estimates | only the mask's voxels labelled |
| ANTS-93 | Atropos | several `-a` options: the adaptive smoothing weights in reverse order | each image its own weight |
| ANTS-94 | Atropos | the outlier filters keep their previous output | each call filters its own input |
| ANTS-95 | Atropos | `ManifoldParzenWindows` ignores the posterior weights | weighted |
| ANTS-96 | Atropos | partial-volume classes never re-estimated | re-estimated from their two classes |
| ANTS-97 | Atropos | `-u 1`: the priors' voxel numbers stored in `float` | exact |
| ANTS-98 | Atropos | `KMeans`' range from the mask's label 1 only | the mask's non-zero voxels |
| ANTS-99 | Atropos, N4BiasFieldCorrection, DenoiseImage | without `-d`, every image read as 3D | the image's dimension (N4BiasFieldCorrection and DenoiseImage since 2026-10-25) |
| ANTS-100 | Atropos | vector priors: every class the last component | each class its component |
| ANTS-101 | Atropos | an unknown `-p` runs Socrates silently | an error |
| ANTS-102 | Atropos | `--icm [1,2]` (the documented form) aborts | read as documented (`reproduce`: ANTs' message, exit 1) |
| ANTS-103 | Atropos | the joint shape and orientation model at the raw components and an unset coordinate | at the tensor's eigenvalues and direction (`reproduce`: the unset coordinate 0) |
| ANTS-104 | Atropos | `ManifoldParzenWindows`' local covariances double their running sums | the local covariance |
| ANTS-105 | Atropos | `-u 1` with priors and a mask crashes | runs (`reproduce`: exit 1 where ANTs crashes) |
| ANTS-106 | Atropos | partial-volume classes with an MRF hardly win a voxel (Atropos stops) | a partial-volume label is a member of its own set in the MRF |
| ANTS-107 | Atropos | Grubbs-Rosner's grown sample weighed with uninitialized memory | not met (ANTS-94 corrected; `reproduce`: those weights 0) |
| ANTS-110 | antsAI `-b` | landmarks kept by the lengths of the pairs' displacements | by their preserved distances to three other pairs |
| ANTS-111 | antsAI `-b` | after the correlations run out, the first blobs paired again and again | the pairing stops |
| ANTS-112 | antsAI `-b` | the blob detector does not keep the N strongest maxima | the N strongest |
| ANTS-114 | antsAI `-b` | no landmark: a rigid transform of NaNs, exit 0 | an error |
| ANTS-116 | antsAI `-b` | blob patches compared in the orientation the eigenvectors' signs give, reflected or not | proper rotations, every sign combination, the best correlation |
| ANTS-160 | ResampleImage | fewer Gaussian sigmas than dimensions: read past the list (heap-dependent result) | an error in both modes |
| ANTS-161 | ResampleImage | a Gaussian sigma or alpha ≤ 0: NaN weights, an image of NaN or zeros | an error in both modes, named (`reproduce` not yet ANTs' NaN image) |
| ANTS-162 | N4BiasFieldCorrection, ResampleImage, ResampleImageBySpacing | lattice, padding or grid sized from the physical extent with no check: beyond any machine's memory for a header in metres or micrometres | the same computation; by default stopped before allocating when it exceeds the machine's memory (`LARMORX_MEMORY_LIMIT`), with the GiB needed and the likely cause |
| ANTS-163 | ImageMath `Normalize`, `TruncateImageIntensity` | a mask of another size read outside its buffer | an error in both modes |
| ANTS-164 | ImageMath `MinMaxMean`, `Where`, `nvols`, `SetOrGetPixel ... Get` | they read their images and print nothing: their output lines are commented out; exit 0 | they print their answer (minimum, maximum and mean; the indices and their number; the number of volumes; the value) |
| ANTS-165 | ImageMath `SetOrGetPixel` | a position outside the image writes nothing, silently, exit 0 | an error |
| ANTS-166 | ImageMath `Finite` | the replacement value is read from `argv[4]`, the image's own name (0, or the number the name begins with); the value given is ignored | the value given |
| ANTS-167 | ImageMath `PValueImage` | a t value between 0 and 1 gets one minus its p-value (0.5 to 0.84): the upper tail is taken from t = 1 on | the upper tail for every positive t |
| ANTS-168 | ImageMath `MajorityVoting` with a fraction | the second image's name is made from the last of the characters `.`, `n`, `i` in the output's name: right for `.nii.gz` only (`out.nii` gives `ou_Maskt.nii`), an abort for short names of other formats | `_Mask` before the extension |
| ANTS-169 | ImageMath `AverageLabels` | the output images are made in a loop and never stored: the first label above 0 is written through an empty vector (a crash) | one image per label with the share of the inputs that have it; `reproduce`: refused |
| ANTS-170 | ImageMath `AverageLabels`, `STAPLE`, `TimeSeriesSubset`, `SplitAlternatingTimeSeries` | the numbered outputs are named by splitting the whole path at its first dot: a dot in a folder's name puts them in another folder | the file's name is split |
| ANTS-171 | ImageMath `PValueImage` | 0 or fewer degrees of freedom are accepted: a step (0), or nearly the normal distribution (a negative number wraps to about 4.3 billion) | an error |
| ANTS-172 | ImageMath `PearsonCorrelation`, `CountVoxelDifference` | the sums are kept in single precision: on a T1w of 5.9 million voxels and its grey-matter map ANTs prints 0.413976 for 0.413052 | sums in double |
| ANTS-173 | ImageMath `WindowImage` | a window whose minimum is not below its maximum is accepted: NaN at the window's value (an empty window), or every voxel at one end | an error |
| ANTS-174 | ImageMath `ClosestSimplifiedHeaderMatrix` | a negative origin is rounded towards zero at the second decimal (0.5 added, then truncated) | rounded to the nearest |
| ANTS-175 | ImageMath `ShiftImageSlicesInTime` | a negative shift is read as an unsigned number: -1 shifts by 4294967295 modulo the axis' length, right only for a power of two | shifted backwards |
| ANTS-176 | ImageMath `mresample` | a number in place of the second image writes an image of zeros, exit 0 | an error |
| ANTS-177 | ImageMath `ConvertImageToFile` | a crash without the mask its help calls optional | every voxel; `reproduce`: refused |
| ANTS-178 | ImageMath `TileImages` | the tiles are placed by the size of the last image, not the largest: tiles of different sizes overlap | by the largest |
| ANTS-179 | ImageMath `Project` | a projection other than 0, 1 and 2 writes nothing, silently, exit 0 | an error |
| ANTS-180 | ImageMath `AverageOverDimension`, `TimeSeriesSimpleSubtraction` with a mean | the mean along an axis is the sum of n values over n + 1 (`itkAverageOverDimensionImageFilter.hxx`: `nValues - offset + 1`): a mean of 40 pairs is 2.4 % too small | over n |
| ANTS-181 | ImageMath `TimeSeriesAssemble` | volumes are copied by their voxels' indices without comparing sizes: a smaller one leaves zeros, a larger one lands in other voxels or outside the memory | an error (a larger one in both modes) |
| ANTS-182 | ImageMath `PCASLQuantifyCBF` | the dispatch table names it and its call is commented out: nothing happens, exit 0 | an error that names `pCASL` |
| ANTS-183 | ImageMath `TimeSeriesSubset` | 0 volumes asked for: nothing is written, silently, exit 0 | an error |
| ANTS-184 | ImageMath `SplitAlternatingTimeSeries` | aborts for every series: `itkSplitAlternatingTimeSeriesImageFilter` has no method for ITK 5's threading; as written it would also leave both halves' repetition time at the series' own | the two halves, each with twice the repetition time; `reproduce`: refused |
| ANTS-185 | ImageMath `ClosestSimplifiedHeaderMatrix` | each element of the direction is rounded by itself: turned by 30 to 60 degrees, two elements of a row become 1 and the header holds no direction (ITK refuses to read the image again) | the nearest axes (the signed permutation closest to the direction) |
| ANTS-186 | ImageMath `MajorityVoting` | a negative label's votes are counted at an index near 2^64 of the array: before it, in memory ANTs does not own (a crash for labels near -10^9, exit 0 and a result that depends on the memory for small ones) | a label like any other; `reproduce`: refused |
| ANTS-187 | antsApplyTransforms `-e 1`, `-e 6` | the vectors of an image are turned by a chain's rotations in the opposite order of the mapping: a chain and the one affine ANTs collapses it to map every point alike and turn the vectors differently (two rotations of about 35 degrees: a median error of 17 degrees) | the order of the mapping; a chain and its collapsed transform agree to 4e-15 |
| ANTS-188 | antsApplyTransforms `-e 5` | of a five-dimensional image only the last volume along the fourth axis is kept; with `-d 2` and `-d 4` it crashes (a fourth index written into arrays of three, a fifth never set) | every volume; refused in 2D and 4D in both modes |
| ANTS-189 | antsApplyTransforms `-e 2 -u` | the output type is ignored for a tensor image | the type asked for |
| ANTS-190 | antsApplyTransforms `-e` | only `-e scalar` compares the file's axes and components with what is asked for: with another `-e`, a scalar image given as vectors, or a series given as channels, has its first block read as if it were the kind asked for | an error that says what the file holds |
| ANTS-191 | antsApplyTransforms `-d 4 -e 2`, `-e 3` | not implemented: nothing is written and the exit status is 0 (the reason is printed with `--verbose 1` only) | an error |
| ANTS-192 | antsApplyTransforms `-d 2 --time-index` | the index is compared with memory after the image's size (the size of a fourth axis is read from a three-dimensional image): a valid index can be refused ("out of range [0, 18446744073709551615]") | compared with the series, in both modes |
| ANTS-193 | antsApplyTransforms without `-o` | all the work is done, nothing is written, and the exit status is 0 | an error |
| ANTS-194 | ImageMath `TimeSeriesToMatrix` | the output's extension is taken from the name's first dot: `run-1.bold.csv` writes nothing, silently, exit 0 | the last extension |
| ANTS-195 | ImageMath `STAPLE` | a label nobody drew (one skipped between 1 and the largest), or that everybody drew everywhere, makes 0/0 of a rater's sensitivity or specificity and NaN of the whole image | 0, or 1 |
| ANTS-196 | ImageMath `ComputeTimeSeriesLeverage` | the last of the k neighbours of each volume is left out (`k < hi`), and a volume left without any gives NaN | k/2 volumes on both sides; 0 without one |
| ANTS-197 | ImageMath `TimeSeriesInterpolationSubtraction` | the label volumes are placed one repetition time too late (the origin moves by the doubled spacing), so label values of another time are subtracted | at their own times |
| ANTS-198 | ImageMath `TimeSeriesInterpolationSubtraction` | the last volume of an odd number is written outside the control's memory (a crash); asked for the control series without the label's, it aborts after writing it | the last volume is the control's; the control alone is written; `reproduce`: refused |
| ANTS-199 | ImageMath `SliceTimingCorrection` | writes nothing for any series, exit 0: `itkSliceTimingCorrectionImageFilter` has no method for ITK 5's threading and the exception is swallowed (ANTs' own `antsNeuroimagingBattery` calls it) | the corrected series: each slice interpolated in time (linear, B-spline, or sinc of the radius asked for) at its volume's start |
| ANTS-200 | ImageMath `PASL`, `pCASL` | the values of the M0 image they are given are not used: 2800 stands for every voxel where it is not 0 | its values |
| ANTS-201 | ImageMath `PASL`, `pCASL` | `PASL` takes the slice's delay from the number of the volume, so the decay grows along the series (12 times over 100 volumes); `pCASL` computes another formula than the model its help and comments state, and takes the second volume of each pair for the control whatever the flag says | the delay of the slice; the stated model, with the control where the flag says |
| ANTS-202 | ImageMath `PASL`, `pCASL`, `MTR` | NaN where nothing is computed: M0 is 0, a series without a pair, both images 0 | 0 |
| ANTS-203 | ImageMath `PASLQuantifyCBF` | aborts for every image: `itkPulsedArterialSpinLabeledCerebralBloodFlowImageFilter` has no method for ITK 5's threading; as written it would also take TI2 - TI1 for the decay's time, give the first slice a negative delay and count lambda twice | the QUIPSS II model (Wong et al. 1998) in ml/100 g/min, with the parameters of ANTs' help; `reproduce`: refused |
| ANTS-204 | ImageMath `CompCorrAuto` | voxels of other labels than 1 are written outside its memory; voxels (and regressors) that never change become random numbers seeded by the clock | left out; 0 (in both modes) |
| ANTS-205 | ImageMath `SliceTimingCorrection`, `TimeSeriesInterpolationSubtraction`, `PASLQuantifyCBF`, `PASL`, `pCASL` | an unknown interpolation or parameter is ignored without a word, `PASL`'s parameter list too, which its help names | an error |
| ANTS-206 | ImageMath `LabelStats`, `DiceAndMinDistSum` | voxels are counted in single precision, up to 2^24, and `LabelStats` sums the values in it: a large label's mass loses digits | double precision |
| ANTS-207 | ImageMath `LabelThickness` | a border voxel is counted for the difference of its label and its smallest neighbour's, so for another label where two touch at the border; the voxel's size is its volume to the power 0.3333 in every dimension | each label's own border; the root for the image's dimensions |
| ANTS-208 | ImageMath `RemoveLabelInterfaces` | the image changes while it is read: only the side of an interface met first is removed | both sides |
| ANTS-209 | ImageMath `CorrelationVoting` | the product of the neighbourhood's first voxel is left out of the correlations, which can decide the wrong label; a constant image divides by 0 and its label wins | the correlation; a constant image counts nothing |
| ANTS-210 | ImageMath `ClusterThresholdVariate` | clusters of exactly the smallest size asked for are removed too | they stay |
| ANTS-211 | ImageMath `EnumerateLabelInterfaces` | `face` is put before the whole path of the output: an output in another folder aborts it after its first image | before the file's name |
| ANTS-212 | ImageMath `Check3TissueLabeling` | when all three labels change, one posterior is written in the place of another; when the first label stays, the labels are not renamed though the posteriors are | all renamed |
| ANTS-213 | ImageMath `ROIStatistics` | the values are read at positions in single precision: each voxel takes about a millionth of its neighbours' values, so voxels of value 0 count as voxels with a value | at the voxels |
| ANTS-214 | MultiplyImages (a vector or tensor image and a scalar one) | of four components the last is multiplied by ITK's default alpha (the largest value of an integer type), of six or seven all are multiplied by 0: the second image cannot be read into that type and its name is taken for a number | every component is multiplied by the scalar image; another number of components than the first image's is an error |
| ITK-118 | ITK `ProjectionImageFilter` (ImageMath `Project`) | the origin moves along the projected coordinate by (axis number - 1) half voxels, an unsigned number: 2^31 voxels for the first axis, nothing for the second | the middle of the projected range, along the image's direction |
| ITK-119 | ITK `TileImageFilter` (ImageMath `stack2`) | the output keeps the first input's spacing and origin and not its direction (the identity) | the first input's direction |
| ITK-120 | ITK `CompositeTransform::TransformDiffusionTensor3D` (antsApplyTransforms `-e 2`) | a chain's rotations turn a tensor in the opposite order of the mapping | the order of the mapping |
| ITK-121 | ITK `NiftiImageIO` (a scaled image of several components) | the scale (`scl_slope`, `scl_inter`) is applied to the first part of the voxels only: the count of values leaves the components out; an integer file is read and written outside its memory (an abort) | applied to every value; `reproduce`: ITK's for float files, refused for integer ones |
| ITK-122 | ITK `ScaleTransform::GetInverse` | the inverse has the inverse scales and the identity as its matrix: right for points, wrong for all that uses the matrix (a collapsed affine, tensors, vectors in a chain) | the inverse's own matrix |
| ITK-123 | ITK `TransformFactoryBase` | a `Rigid3DTransform` file, which ITK writes, cannot be read: the class is not in its list | read as the affine it is |
| ITK-124 | ITK `ImageFileReader` (a vector or tensor image read as a scalar one) | one gray value of the first three or four components, without a word | an error in every ANTs program |
| ITK-125 | ITK `AzimuthElevationToCartesianTransform` | read from a file it maps through a default spherical grid: its geometry is not among its parameters | refused in both modes |
| ITK-126 | ITK `MetaImageIO` (MetaIO) | a MetaImage whose voxels are text with several channels gets one value per voxel, the rest of its memory unwritten; with `BinaryDataByteOrderMSB = True` the bytes of the values read from the text are swapped; read in another dimension than the file's it crashes | every value as it stands |
| ITK-127 | ITK `VTKImageIO` | a VTK file whose `SCALARS` line stands without a `LOOKUP_TABLE` line, which the format allows, is refused when its binary data hold no end of a line | read |
| ITK-128 | ITK `StimulateImageIO` | the 32-bit integers (`LWORD`) of a Stimulate file are read as 16-bit ones: other values | 32 bits |
| ITK-129 | ITK `StimulateImageIO` | an image of an unsigned type is written with an empty `dataType`: nothing can read it back | an error |
| ITK-130 | ITK `StimulateImageIO` | a header named without a folder looks for its voxels in the root folder, so a file written in the current folder cannot be read there | beside the header |
| ITK-131 | ITK `MGHImageIO` | a 4D image is written with a header of one frame, its first volume and then the computer's memory; a 2D one with a depth of 0 and memory instead of its voxels | every frame; the slice |
| ITK-132 | ITK `MGHImageIO` | the frames of an MGH file are read as channels of one 3D image: a scalar program gets one gray value of the first three or four volumes of a series | the volumes of a series |
| ITK-133 | ITK `MGHImageIO` | a file name with another dot before `.mgh` (`sub-01.mean.mgh`) is not written: the program aborts | written |
| ITK-134 | ITK `GiplImageIO` | images of 32-bit integers can be neither written nor read, though the format has the types: the program aborts after the header | written and read |
| ITK-135 | ITK's writers of VTK, GIPL, MRC, Stimulate, TIFF, PNG, JPEG, BMP and BioRad files | the direction is lost without a word: read back, the image lies elsewhere | kept (rule C, the formats' nature), with a notice |
| ITK-136 | ITK's readers of VTK, GIPL, MRC and MGH files | a file that ends before its last voxel is read without a word: the missing voxels are what the memory holds | an error |
| ITK-137 | ITK `MRCImageIO` | a big-endian file read into an image of fewer dimensions swaps bytes beyond the image: the program crashes | read |
| ITK-138 | ITK `JPEGImageIO` | the spacing written as dots per centimetre is marked as without a unit: read back, it is 1 | its unit |
| ITK-139 | ITK `BMPImageIO` | the palette of a file with the old header of 12 bytes is read with four bytes an entry instead of three: other colours | three bytes |
| ITK-140 | ITK `TIFFImageIO` | pages of 32-bit integers are never read: the image holds what was in the memory | read |
| ITK-141 | ITK `TIFFImageIO` | in a file with thumbnails or masks among its pages, each page after one is placed a page too far, the last ones outside the image: memory is overwritten | the pages one after the other |
| ITK-142 | ITK `TIFFImageIO` | a gray image with an alpha channel gives the first half of each row, gray and alpha values in turn | the gray values |
| ITK-143 | ITK `LSMImageIO` | a 2D image lacks the block of its format, and with it the spacing: read back, it is 1 | written |
| ITK-144 | ITK `BioRadImageIO` | 16-bit voxels are written with their bytes swapped: read back, by ITK too, they are other numbers | in the format's order |
| ITK-145 | ITK `BioRadImageIO` | the voxel sizes in the notes of a stack are looked for after its first slice, inside the voxels, and dropped when the note of another variable follows them | read |
| ITK-146 | ITK `PNGImageIO`, `LSMImageIO` | a volume written as PNG keeps its first slice, a series written as LSM its first volume, and nothing says so | an error (rule B) |
| ITK-147 | ITK `JPEG2000ImageIO` (OpenJPEG of 2008) | JPEG 2000 files laid out otherwise than ITK's own are misread or refused: one whose image does not start at the first point of its grid, or has fewer samples than points, is read as large as the grid, the other pixels from the memory; tiles in several parts end the program; a precinct without code-blocks, or packet headers in the main header, is refused; and writing one row or column of pixels ends the program | read; written |
| ITK-148 | ITK `GDCMImageIO` (GDCM 3.0) | a DICOM file whose voxels end early, or are fewer than its header says, is read without a word: the missing ones are what the memory holds | an error |
| ITK-149 | ITK `GDCMImageIO` | integers with a positive rescale intercept are refused: `Pixel type larger than output type` | read |
| ITK-150 | ITK `GDCMImageIO` (GDCM's `Bitmap`) | values of 32 bits under MONOCHROME1 are inverted in a buffer that was never filled: memory | inverted |
| ITK-151 | ITK `GDCMImageIO` (GDCM's `Unpacker12Bits`) | signed values packed in 12 bits lose their sign | signed |
| ITK-152 | ITK `GDCMImageIO` | the single bits after the last whole byte of a mask are taken from the memory | the file's bits |
| ITK-153 | ITK `GDCMImageIO` | values of 24 bits in words of 32, and of 12 bits in padded words, are refused | read |
| ITK-154 | ITK `GDCMImageIO` (GDCM's `RLECodec`) | colours of 16 bits a sample in run lengths have their bytes mixed | in their order |
| ITK-155 | ITK `GDCMImageIO` (GDCM's `JPEGCodec`) | a JPEG frame that stands in several fragments, as the standard allows, is refused | read |
| ITK-156 | ITK `MINCImageIO` | the time points of a MINC file are read as channels of one 3D image: a scalar program gets one gray value of the first three or four volumes; a file with a single time point (or component) is refused after a read past the end of an array | the volumes of a series |
| ITK-157 | ITK `MINCImageIO` (libminc 2.4.06) | a MINC file in the format of HDF5 1.10 or later is refused: `Could not open file` | read |
| ITK-158 | ITK `Bruker2dseqImageIO`, `MetaImageIO` | any file beside one named `visu_pars`, a NIfTI image too, is read as the raw voxels of Bruker's `2dseq`; a Bruker image of one dimension is read without its slope and offset; and a Bruker image written as MetaImage ends the program, at an empty list among its parameters | the file's own format; scaled; written |
| ITK-159 | ITK `JPEG2000ImageIO` | signed samples of a JPEG 2000 file are read as unsigned ones, and the bytes of colours of 16 bits are mixed; an image of any other type than unsigned 8-bit or 16-bit integers, and a picture of a few pixels whose code is longer than the room it gets (1.3 times its bytes and nine), are written as files without a picture | their values; an error; written |
| ITK-01 | ITK `Math::Floor` | 0 instead of −1 just below 0 (x86-64) | the exact floor |
| ITK-02 | ITK reader | extra dimensions read with an identity direction | the file's direction, where it applies |
| ITK-03 | ITK relabelling | float labels stop at 2^24 | integer labels |
| ITK-08 | nifti_clib | asked for `x.nii.gz`, the voxels of `x.nii` | the named file (`reproduce`: nifti_clib's) |
| ITK-10 | ITK `Versor<float>` | `--float 1` refuses some valid versors | they load |
| ITK-12 | ITK HDF5 reader | a fixed-length `TransformType` string is refused | read |
| ITK-13 | ITK HDF5 reader | messages that name `TransformType` for any dataset and miss a blank | the dataset named |
| ITK-14 | ITK HDF5 reader | parameters wider than 8 bytes read through float | read in the reader's precision |
| ITK-15 | ITK HDF5 writer | a transform without parameters cannot be written with compression; a file ITK cannot read is left | its empty parameters stored uncompressed (`reproduce`: ITK's error and file) |
| ITK-18 | ITK joint-histogram MI (`MI2`) | the marginal densities swapped | each image's own marginal |
| ITK-19 | ITK `MultiStartOptimizerv4` (antsAI, antsAffineInitializer) | a start point that throws keeps the previous one's value (0 for the first) and can be the best | it takes no part in the search for the best |
| ITK-21 | ITK `MultiStartOptimizerv4` without a scales estimator (antsAffineInitializer) | each start point's local search begins at the learning rate the previous one's line search left | each at the configured rate (0.1); named where the result changes |
| ITK-22 | ITK labelled point-set metrics (`ICP`, `PSE`, `JHCT`) | a fixed point whose label the moving set lacks throws: the stage is dropped | those points take no part (no label in common: an error) |
| ITK-23 | ITK `GaussianMembershipFunction` (`JHCT`) | an identity covariance keeps the univariate prefactor `1/√(2π)` | the `D`-dimensional prefactor |
| ITK-25 | ITK manifold Parzen windows (`JHCT`) | fewer points than the covariance neighbourhood: a read past the list of neighbours | the neighbours there are (in both modes) |
| ITK-26 | ITK manifold Parzen windows (`JHCT`) | anisotropic covariances count each diagonal product twice | once |
| ITK-28 | ITK `JHCT` | an alpha within 4 ulps of 1 takes the logarithm and divides by `alpha − 1` | both tests treat it as 1 |
| ITK-24 | ITK `JHCT` | the total number of points leaves out the fixed ones | fixed and moving points |
| ITK-29 | ITK manifold Parzen windows (`JHCT`) | the kernel sigma used as a variance | as a sigma (`σ²·I`) |
| ITK-30 | ITK `GC` with a displacement field | every point's derivative in the first voxel | each voxel its own |
| ITK-31 | ITK SyN | a stage with one of its two masks keeps a stale resampled mask | the current one |
| ITK-32 | ITK labelled point-set metrics | SyN evaluations use the first `Initialize`'s per-label metrics | the current ones |
| ITK-33 | ITK SyN | point-set metrics among several metrics get identity transforms | their composites |
| ITK-35 | ITK B-spline transforms | no Jacobian with respect to position: later linear, field and `BSpline` stages fail | the derivative of the B-spline sum |
| ITK-36 | ITK time-varying B-spline method | every metric evaluated with the last metric's transforms | each its own |
| ITK-37 | ITK time-varying B-spline method | stale inverse fields at the first and last time samples | zeroed |
| ITK-38 | ITK time-varying B-spline method | a single point-set metric's points fitted at physical positions in the parametric domain (throws on oblique and RAS grids) | mapped into the parametric domain |
| ITK-39 | ITK time-varying method | `-q` ignored | applied |
| ITK-40 | ITK time-varying methods | masks not moved with the resampled images | moved |
| ITK-41 | ITK velocity-field transforms | a transform that never integrated crashes or has no inverse | integrated |
| ITK-42 | ITK scales estimator | scales all below epsilon (a vanished probe) refused | ones (equal scales cancel) |
| ITK-50 | ITK `KdTreeBasedKmeansEstimator` (Atropos `KMeans`) | the point each divided k-d tree node is split at is left out of the new centres | every point counted |
| ITK-51 | ITK `TDistribution` (Atropos' Grubbs-Rosner) | NaN above about 340 degrees of freedom: no outlier is ever found in an image | the Gamma ratio through its logarithm where it would overflow |
| ITK-60 | ITK `LandmarkBasedTransformInitializer` (antsAI `-b`, 2D) | −90° whenever the dot product is near 0 | `atan2` |
| ITK-95 | ITK grayscale morphology (ImageMath `GO`, `GC`, `GD`, `GE`) | a first axis of one voxel: voxels at ±FLT_MAX at radius 0, values from outside the structuring element above | the true result (`reproduce` not yet ITK's values) |
| ITK-96 | ITK HDF5 transform writer (antsRegistration's inverse composite) | a transform without parameters: HDF5's error, a part-written file (ITK-15, met there) | not written, named |
| ITK-97 | ITK sampled metrics (displacement-field stages) | a sample point outside the shrunk virtual region: its derivative added to another voxel's parameters | dropped; `reproduce` adds it as ITK does |
| ITK-98 | ITK B-spline interpolation | an axis too short for one mirror: coefficients read outside their buffer | the mirror repeated; `reproduce` reads them as 0 |
| ITK-99 | ITK sampled metrics | a derivative written past its array | dropped in both modes |
| ITK-100 | ITK Mattes metric | a later level's bin size of 0 used silently (the metric 0) where the first level refuses | an error by default; `reproduce` as ITK |

**Not the default yet:**

- **FSL-02** (mcflirt's correlation count). mcflirt's normalised correlation divides by a count
  many orders of magnitude larger than the number of points, which makes it effectively
  uncentred. The corrected count, the sum of the weights, is available as
  `lx.mri.hmc(..., normcorr_count="weights")`; whether it becomes the default is decided with
  the user once its effect is measured ([mri-hmc.md](mri-hmc.md), "The correlation count").
Both 3dTshift implementations have the switch for every AFNI entry above since 2026-10-12:
the clean-room original followed the replica that day (completing 3dTshift, part 2b, from
`specs/3dTshift.md` §6.1 to §6.5 and §7.1), and with `reproduce` gives AFNI's output, its
values within the original's thresholds (the last bits of its own numerics) and everything
else byte for byte.

The 3dAutomask and 3dUnifize replicas (`larmorx-gpl`, 2026-10-23) have the switch for every
AFNI entry that applies to them; they have no clean-room original yet. AFNI-40 and AFNI-46
(crashes) are refused in both modes.
The 3dvolreg replica (2026-11-06 and 07, in `larmorx`) has the switch for AFNI-86, -87, -90, -92,
-93, -95, -97, -98 and -99 and for the AFNI entries it shares with 3dTshift (AFNI-01 on `-tshift`'s
path, -11, -12, -18, -21, -26); AFNI-88, -89, -94 and -96 (crashes, an endless loop, a null
pointer) are refused in both modes. Its clean-room original (2026-11-08, `crates/larmorx-afni`)
has the same switch and the same defaults, with AFNI-97's stop in `reproduce` where AFNI crashes;
its record's fix pass shows each correction where it applies
([afni-volreg-original.md](../validation/afni-volreg-original.md)).
`lx.sdcflows` (the port of sdcflows 2.17.1, 2026-11-08) has the switch for SDC-01, -02 and -04 to
-11: by default the corrections above, with `upstream_defects="reproduce"` sdcflows' result bit for
bit (its warnings and errors included; [sdcflows-fieldmap.md](sdcflows-fieldmap.md#upstream-defects-d13)).
SDC-03 (`CheckRegister`'s signed translation test) has no switch yet: its branch runs FreeSurfer's
`mri_robust_register`, which `lx.sdcflows.check_register` refuses until the FreeSurfer part.
tedana's `t2smap` replica (2026-11-08, the `larmorx-gpl` program; `lx.tedana.t2smap`,
`larmorx tedana t2smap`) has the switch for TED-01 to TED-05, TED-07 to TED-18, NP-03 and GLIBC-07:
by default the corrections above, with `upstream_defects="reproduce"`
(`LARMORX_UPSTREAM_DEFECTS=reproduce`) tedana 26.0.3's files, messages and exit status bit for bit
([tedana-t2smap.md](tedana-t2smap.md#upstream-defects)). TED-06 (a curve fit started outside its
bounds reported as failed, the log-linear estimate kept) is kept in both modes (rule D measured,
then C); NP-04 (numpy's AVX-512 kernels) is not reproduced: the non-AVX-512 path is the reference.
Its clean-room original (2026-11-12, `crates/larmorx-tedana` in the main package;
`implementation="clean-room"`, `--implementation clean-room`, and `auto` without `larmorx-gpl`) has the
same switch with the same notices, and both implementations correct TED-31 and TED-46 (2026-11-12): with
`reproduce` the original gives tedana's files, messages and exit status, its fitted numbers within
`specs/t2smap.md` §17.3's thresholds (tedana's bits at TED-46's voxels;
[tedana-t2smap.md](tedana-t2smap.md)).
The field maps' part B (2026-11-09 and 10: `lx.sdcflows`' PEPOLAR, direct and fieldmap-less
estimation, masks, estimators, workflows and BIDS app, `lx.niworkflows`, `lx.ndimage`'s filters,
morphology and measurements, `lx.skimage`, `lx.bids`, larmorprepx's field-map stages) has the switch
for the 61 rows above of SDC-12 to SDC-46, PIPE-18 to PIPE-40, SCI-06 to SCI-32 and SKI-01 to SKI-04:
by default the corrections, with `upstream_defects="reproduce"` (`LARMORX_UPSTREAM_DEFECTS=reproduce`)
sdcflows', niworkflows', nipype's, pybids', fMRIPrep's, SciPy's and scikit-image's results, messages
and exit statuses bit for bit ([ndimage-filters.md](ndimage-filters.md),
[niworkflows-helpers.md](niworkflows-helpers.md), [skimage.md](skimage.md), [bids.md](bids.md),
[sdcflows-fieldmap.md](sdcflows-fieldmap.md)). Crashes, reads and writes outside an array and
nondeterminism are not reproduced (SDC-19, SDC-34, PIPE-26, PIPE-39, SCI-07, SCI-08, SCI-16, SCI-32);
SDC-23 (`init_3dQwarp_wf`) waits for AFNI's `3dQwarp`, SDC-42 for larmorprepx's reports, PIPE-36
for larmorprepx's BOLD stages.
The confounds' part (2026-11-11 to 13: `lx.confounds`, the confound steps of `lx.niworkflows`, `lx.nipype` and `larmorx nipype run`, larmorprepx's `bold_confounds`) has the switch for the 42 rows above of PIPE-41 to PIPE-82, PD-01 to PD-03 and SCI-41: by default the corrections, with `upstream_defects="reproduce"` (`LARMORX_UPSTREAM_DEFECTS=reproduce`) nipype's, niworkflows', nipy's, pandas', SciPy's and fMRIPrep's results, files, messages and exit statuses bit for bit ([confounds.md](confounds.md), [nipype-run.md](nipype-run.md), [niworkflows-helpers.md](niworkflows-helpers.md)), the whole workflow fMRIPrep 25.2.6's or 25.2.7's confounds files and JSON. PIPE-43 (the expansion's column order) is one order in both modes, never reproduced; PIPE-48, PIPE-49 and PIPE-83 are kept (rule C), PIPE-79 waits for its measurement on fMRIPrep runs with FreeSurfer, PIPE-42 for larmorprepx's reports, PIPE-57's `reproduce` of a float32 series for numpy's single-precision SVD; NP-09 (numpy 2.5.4's crash on AMD Zen 4/5) and NP-10 (numpy 2.3.5's hang on an infinite matrix) are never reproduced. GLIBC-07 covers numpy's `cos` in nipype's cosine basis (the default flips the sign of some CompCor columns, the regressors equivalent), nipy's `sin` and `cos` and niworkflows' powers; SciPy's `atan2` stays correctly rounded in both modes until a clean-room `atan2_glibc` exists.
- **ITK-06** (nifti_clib reads NaN and ±inf as 0) is kept in both modes, by measurement
  (2026-10-23, rule C): no fMRIPrep input has such a value, and keeping them would spread one NaN
  through every smoothing step ([investigation](../../validation/investigations/itk-06-nonfinite/README.md)).
Their clean-room originals (2026-10-23) have the same switch and the same defaults; their parity
records' fix passes show each correction where it applies.

## How the switch is validated

- **Parity** compares larmorx with the original in `reproduce` mode, where bit-identity held
  before D13 (`LARMORX_UPSTREAM_DEFECTS=reproduce` for the command lines,
  `upstream_defects="reproduce"` for the Python API; the stage-by-stage comparison with
  fMRIPrep too, since it compares with fMRIPrep as it ran). A second pass runs the default and
  reports, case by case, which defects were named and what the corrections changed. It also
  checks the rule above: a defect is named exactly when the two passes differ (`D13 fix pass`
  in the records: [afni-tshift.md](../validation/afni-tshift.md), [afni-automask.md](../validation/afni-automask.md) and [afni-automask-replica.md](../validation/afni-automask-replica.md), [afni-unifize.md](../validation/afni-unifize.md) and [afni-unifize-replica.md](../validation/afni-unifize-replica.md),
  [mri-hmc.md](../validation/mri-hmc.md), [resample-series.md](../validation/resample-series.md),
  and every ANTs record, such as [ants-image-math.md](../validation/ants-image-math.md)).
  Where the original's output depends on memory it never wrote, the comparison covers
  everything else (exit code, header, printed text) and the record says so.
- **Golden cases** record the default outputs, and a small `*.reproduce` case per affected
  tool records the reproduced ones ([validation/golden.md](../validation/golden.md)). The
  reproduced outputs equal the checksums recorded before D13.

## For tool authors

- Take `larmorx_core::defects::UpstreamDefects` in the tool's options (a field named
  `upstream_defects`) and return `Vec<larmorx_core::defects::Notice>` with the result.
- Add the defect to `larmorx_core::defects` (`defects!` table: ID, tool, the original's
  behaviour in a few words, whether `fix` corrects it). For AFNI and FSL entries describe
  observable behaviour only: the clean-room originals use the table.
- Detect the triggering condition and emit a notice only when the result differs, in both
  modes; print `Notice::line()` on standard error from the command line; in Python, raise the
  notices with `larmorx._defects.warn` and take `upstream_defects: UpstreamDefectsName = "fix"`.
- The command line reads the mode with `UpstreamDefects::from_env()`; an invalid value exits
  with `larmorx_core::defects::EXIT_BAD_MODE` (2).
- Parity: reproduce for the comparison, a fix pass with
  `larmorx_validation.parity.defects.add_fix_check`; golden: a `*.reproduce` case.
- Document it in the tool's API page and update the entry's "larmorx" line in the register.
