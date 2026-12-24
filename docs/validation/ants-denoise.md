# Parity: DenoiseImage

**All cases agree.** 60 cases on the `standard` tier: 48 pass, 12 rejected by both, 0 expected divergences, 0 failures.

- **Validated:** `larmorx ants DenoiseImage` / `lx.ants.denoise_image` (crates larmorx-image, larmorx-ants)
- **Reference:** DenoiseImage from ANTs v2.6.5 (fdce4d2f84) on ITK v5.4.5 (f51594ad88), x86_64-conda-linux-gnu-g++ (conda-forge gcc 14.3.0-20) 14.3.0, the binary built by `scripts/build_ants_oracle.sh` (with ITK's remote module AdaptiveDenoising at `24825c8d`), run with one thread
- **Test data:** larmorx-testdata `c9e326c56e38`, tier `standard`
- **Generated:** 2026-12-24 on Linux x86_64, with `python -m larmorx_validation parity ants-denoise --tier standard`
- **Original programs:** 212 runs: 102 from the oracle cache, 110 run (108 never cached: the original varies); cache `<workspace>/oracles/cache`, mode `use`

**Bit-identical to the unmodified ANTs program (glibc's math, one thread): 8 of 44 compared cases.** The others differ where glibc's `expf` (or `exp`) is not correctly rounded for a value the run meets; the table compares each difference with ANTs' own difference between one thread and 2, 4 and 12 threads (a ratio below 1 is inside ANTs' thread band).
**The cause, confirmed: with those glibc functions replaced by correctly rounded ones (CORE-MATH preloaded into the same ANTs program, one thread), 44 of 44 are bit-identical.**
- **D13 fix pass** (larmorx's default, `upstream_defects="fix"`; the comparison above runs `reproduce`): the corrections met
  - ANTS-06: 1 case(s) named it, 1 with changed values (largest difference 39.8): `options/mask-values`
  - ANTS-43: 25 case(s) named it, 25 with changed values (largest difference 173): `fmriprep/smriprep-t1w`, `fmriprep/smriprep-t1w-ds000210`, `fmriprep/t1w-preproc-mask`, `fmriprep/mni-t1w`, `fmriprep/boldref`, `fmriprep/magnitude`, `options/rician`, `options/model-case` …
  - ANTS-44: 6 case(s) named it, 6 with changed values (largest difference 173): `fmriprep/t1w-preproc-mask`, `options/mask-rician`, `options/mask-fractional`, `options/mask-values`, `options/mask-larger`, `options/shrink-2-mask`
  - ANTS-47: 1 case(s) named it, 0 with changed values (largest difference 0), 1 with other changes (exit N -> N; outputs not written): `options/missing-mask`
  - ANTS-99: 1 case(s) named it, 1 with changed values (largest difference inf), 1 with other changes (header dim, srow_x, srow_y): `difftest/no-dimension-2d-image`
  - ITK-01: 1 case(s) named it, 1 with changed values (largest difference 3.81e-06): `inputs/dim4`
  - ITK-02: 1 case(s) named it, 1 with changed values (largest difference 0.000122), 1 with other changes (header quatern_b, quatern_c, quatern_d, srow_x, srow_y, srow_z): `inputs/dim3-of-4d`

| Case | Output | Difference from ANTs as built | max |diff| / band | (1 - NCC) / band |
|---|---|---|---|---|
| `fmriprep/smriprep-t1w` | denoised | 5522 of 5898240 differ; max \|diff\| 0.000198, max rel 8.3e-05, 1 - NCC 6.4e-18 | 7.3e-07 | 4.1e-14 |
| `fmriprep/smriprep-t1w-ds000210` | denoised | 5389 of 11534336 differ; max \|diff\| 0.00214, max rel 0.00079, 1 - NCC 7.3e-18 | 3.6e-06 | 1.1e-13 |
| `fmriprep/smriprep-t1w-ds000210` | noise | 5389 of 11534336 differ; max \|diff\| 0.00214, max rel 0.011, 1 - NCC 8.8e-16 | 3.6e-06 | 1.1e-13 |
| `fmriprep/t1w-preproc-mask` | denoised | 495 of 5898240 differ; max \|diff\| 0.000122, max rel 7.1e-07, 1 - NCC 2.3e-18 | 8.1e-07 | 8.2e-13 |
| `fmriprep/t1w-preproc-mask` | noise | 495 of 5898240 differ; max \|diff\| 0.000122, max rel 0.00056, 1 - NCC 1.2e-15 | 8.1e-07 | 8.1e-13 |
| `fmriprep/mni-t1w` | denoised | 766 of 1082035 differ; max \|diff\| 0.000977, max rel 5.9e-07, 1 - NCC 5e-18 | 9.7e-07 | 3.6e-13 |
| `fmriprep/boldref` | denoised | 44 of 139264 differ; max \|diff\| 0.000122, max rel 1.6e-06, 1 - NCC 6.6e-18 | 6.9e-07 | 1e-14 |
| `fmriprep/boldref` | noise | 44 of 139264 differ; max \|diff\| 0.000122, max rel 3.7e-05, 1 - NCC 4.4e-16 | 6.9e-07 | 1e-14 |
| `fmriprep/magnitude` | denoised | 112 of 147456 differ; max \|diff\| 0.00016, max rel 2e-06, 1 - NCC 6.5e-18 | 3.9e-07 | 1.5e-14 |
| `options/defaults` | denoised | 44 of 35840 differ; max \|diff\| 3.05e-05, max rel 2.2e-07, 1 - NCC 1.3e-17 | 4.8e-06 | 5.9e-11 |
| `options/rician` | denoised | 25 of 35840 differ; max \|diff\| 3.05e-05, max rel 6.6e-07, 1 - NCC 1.4e-17 | 4e-07 | 1.6e-15 |
| `options/rician` | noise | 25 of 35840 differ; max \|diff\| 3.05e-05, max rel 0.00014, 1 - NCC 1.9e-16 | 4e-07 | 1.6e-15 |
| `options/gaussian` | denoised | 44 of 35840 differ; max \|diff\| 3.05e-05, max rel 2.2e-07, 1 - NCC 1.3e-17 | 1.2e-05 | 4e-10 |
| `options/gaussian` | noise | 45 of 35840 differ; max \|diff\| 3.05e-05, max rel 3.1e-05, 1 - NCC 4.3e-16 | 1.2e-05 | 3.9e-10 |
| `options/model-case` | denoised | 25 of 35840 differ; max \|diff\| 3.05e-05, max rel 6.6e-07, 1 - NCC 1.4e-17 | 4.2e-07 | 1.9e-15 |
| `options/mask-rician` | denoised | 10 of 35840 differ; max \|diff\| 2.29e-05, max rel 5.2e-07, 1 - NCC 4.9e-18 | 4.2e-07 | 2.6e-15 |
| `options/mask-rician` | noise | 10 of 35840 differ; max \|diff\| 2.29e-05, max rel 7.2e-06, 1 - NCC 2.8e-16 | 4.2e-07 | 2.5e-15 |
| `options/mask-gaussian` | denoised | 10 of 35840 differ; max \|diff\| 1.53e-05, max rel 1.4e-07, 1 - NCC 2.7e-18 | 2.1e-06 | 1.1e-12 |
| `options/mask-fractional` | denoised | 2 of 35840 differ; max \|diff\| 7.63e-06, max rel 6.8e-08, 1 - NCC 4.6e-19 | 1.9e-07 | 3.5e-16 |
| `options/mask-values` | denoised | 1 of 35840 differ; max \|diff\| 1.53e-05, max rel 9.6e-08, 1 - NCC 9.3e-19 | 3e-07 | 9.2e-16 |
| `options/mask-larger` | denoised | 10 of 35840 differ; max \|diff\| 2.29e-05, max rel 5.2e-07, 1 - NCC 4.9e-18 | 5.7e-07 | 4.3e-15 |
| `options/missing-mask` | denoised | 25 of 35840 differ; max \|diff\| 3.05e-05, max rel 6.6e-07, 1 - NCC 1.4e-17 | 4.2e-07 | 1.5e-15 |
| `options/shrink-2` | denoised | 93 of 35840 differ; max \|diff\| 1.91e-05, max rel 2.7e-06, 1 - NCC 2.2e-17 | 3e-07 | 1.6e-15 |
| `options/shrink-2` | noise | 160 of 35840 differ; max \|diff\| 1.72e-05, max rel 4.4e-06, 1 - NCC 1.7e-16 | 2.7e-07 | 1.1e-15 |
| `options/shrink-0` | denoised | 44 of 35840 differ; max \|diff\| 3.05e-05, max rel 2.2e-07, 1 - NCC 1.3e-17 | 1.8e-05 | 8.9e-10 |
| `options/patch-2` | denoised | 25 of 35840 differ; max \|diff\| 3.05e-05, max rel 8.2e-07, 1 - NCC 1.6e-17 | 4e-07 | 6.2e-16 |
| `options/patch-0` | denoised | 11 of 35840 differ; max \|diff\| 3.05e-05, max rel 8.8e-07, 1 - NCC 9.4e-18 | inf | inf |
| `options/search-1` | denoised | 27 of 35840 differ; max \|diff\| 2.29e-05, max rel 2.2e-07, 1 - NCC 8.5e-18 | 4.9e-07 | 8.1e-13 |
| `options/search-3` | denoised | 23 of 35840 differ; max \|diff\| 7.44e-05, max rel 3e-06, 1 - NCC 3.7e-17 | 9.3e-07 | 5.7e-15 |
| `options/radii-per-axis` | denoised | 29 of 35840 differ; max \|diff\| 4.2e-05, max rel 1.5e-06, 1 - NCC 2.7e-17 | 5.5e-07 | 2.9e-15 |
| `options/output-one-parameter` | denoised | 44 of 35840 differ; max \|diff\| 3.05e-05, max rel 2.2e-07, 1 - NCC 1.3e-17 | 8.2e-05 | 1.9e-08 |
| `options/verbose` | denoised | 44 of 35840 differ; max \|diff\| 3.05e-05, max rel 2.2e-07, 1 - NCC 1.3e-17 | 0.00092 | 1.4e-06 |
| `inputs/int16-scaled` | denoised | 21 of 35840 differ; max \|diff\| 3.05e-05, max rel 2.6e-07, 1 - NCC 1.3e-17 | 4.2e-07 | 1.2e-15 |
| `inputs/outliers` | denoised | 21 of 35840 differ; max \|diff\| 0.0117, max rel 9.1e-07, 1 - NCC 4e-17 | 1.1e-07 | 2.2e-16 |
| `inputs/outliers` | noise | 21 of 35840 differ; max \|diff\| 0.0117, max rel 4.6e-06, 1 - NCC 8.8e-18 | 1.1e-07 | 2.2e-16 |
| `inputs/outliers-gaussian` | denoised | 37 of 35840 differ; max \|diff\| 0.000977, max rel 2.7e-07, 1 - NCC 1.2e-18 | 0.00011 | 1.9e-08 |
| `inputs/negative-pixdim` | denoised | 22 of 35840 differ; max \|diff\| 9.16e-05, max rel 5.6e-06, 1 - NCC 4.6e-17 | 1.3e-06 | 4.5e-15 |
| `inputs/dim2` | denoised | 1 of 1280 differ; max \|diff\| 1.53e-05, max rel 1.1e-07, 1 - NCC 3e-17 | 3.1e-07 | 8e-15 |
| `inputs/dim2` | noise | 1 of 1280 differ; max \|diff\| 1.53e-05, max rel 8.8e-07, 1 - NCC 5.5e-16 | 3.1e-07 | 8e-15 |
| `inputs/dim4` | denoised | 43 of 22400 differ; max \|diff\| 1.91e-05, max rel 7e-07, 1 - NCC 1.3e-15 | 1.1e-06 | 1.8e-13 |
| `inputs/dim4` | noise | 46 of 22400 differ; max \|diff\| 1.91e-05, max rel 2.9e-06, 1 - NCC 1.2e-16 | 1.1e-06 | 1.9e-13 |
| `inputs/dim3-of-4d` | denoised | 6 of 4480 differ; max \|diff\| 1.14e-05, max rel 3.3e-07, 1 - NCC 1.4e-16 | 5.9e-07 | 2.4e-14 |
| `inputs/dimension-from-file` | denoised | 25 of 35840 differ; max \|diff\| 3.05e-05, max rel 6.6e-07, 1 - NCC 1.4e-17 | 4e-07 | 1.5e-15 |
| `options/radii-one-number` | denoised | 44 of 35840 differ; max \|diff\| 3.05e-05, max rel 2.2e-07, 1 - NCC 1.3e-17 | 6.4e-06 | 1.2e-10 |
| `options/quiet` | denoised | 44 of 35840 differ; max \|diff\| 3.05e-05, max rel 2.2e-07, 1 - NCC 1.3e-17 | 1.1e-05 | 3.5e-10 |
| `options/from-jpeg` | denoised | 2 of 7623 differ; max \|diff\| 7.63e-06, max rel 9.4e-08, 1 - NCC 2.4e-18 | 0.17 | 0.00039 |

## Thresholds

| Quantity | Requirement |
|---|---|
| Exit status | both produce their outputs, or neither does |
| Header | every field of the 348-byte header identical |
| Data type, shape, affine | identical (affine within 1e-06 mm) |
| larmorx's threads | 4 threads and 1 thread give the same bits |
| Values | with ANTs as built (glibc's math), bit-identity reported and NCC > 0.995 where they differ; bit-identical to ANTs at one thread with correctly rounded math (CORE-MATH preloaded) |
| Reported | the difference from ANTs as built next to ANTs' thread band (ANTs at 2, 4, 12 threads vs 1 thread) |

## Results by category

| Category | Cases | Pass | Both reject | Expected divergence | Fail |
|---|---|---|---|---|---|
| difftest | 1 | 1 | 0 | 0 | 0 |
| errors | 15 | 3 | 12 | 0 | 0 |
| fmriprep | 6 | 6 | 0 | 0 | 0 |
| inputs | 13 | 13 | 0 | 0 | 0 |
| options | 25 | 25 | 0 | 0 | 0 |

## Rejected by both

| Case | What it tests | Errors |
|---|---|---|
| `errors/shrink-not-integer` | -s 1.5: the parser's Convert<int> throws (ANTs aborts) | ANTs exit -6: "s/antsCommandLineParser.h:133:\nITK ERROR: CommandLineParser(0x5cbbc1abbdb0): ERROR: Parse error occured during command line argument processing… |
| `errors/dimension-5` | -d 5: 'Unsupported dimension' | ANTs exit 1: 'Unsupported dimension'; larmorx exit 1: 'Unsupported dimension' |
| `errors/missing-input` | an input that does not exist (ANTs crashes) | ANTs exit -11: 'file <tmp>/none.nii.gz does not exist .'; larmorx exit 1: 'file <tmp>/none.nii.gz does not exist . \nlarmorx: DenoiseImage: cannot read the inp… |
| `errors/unknown-model` | -n Poisson: exit 1 | ANTs exit 1: ''; larmorx exit 1: '' |
| `errors/patch-wrong-length` | -p 1x1 in 3D: exit 1 | ANTs exit 1: ''; larmorx exit 1: '' |
| `errors/search-bracketed` | -r [2]: the option's name is empty, so no radius is read: exit 1 | ANTs exit 1: ''; larmorx exit 1: '' |
| `errors/mask-other-grid` | a mask on another grid: ITK throws, exit 1 | ANTs exit 1: ''; larmorx exit 1: '' |
| `errors/mask-full-resolution-shrink-2` | -s 2 with a full-resolution mask: not on the shrunk grid, ITK throws, exit 1 | ANTs exit 1: ''; larmorx exit 1: '' |
| `errors/mask-smaller` | a mask that does not cover the image: ITK's requested region is outside it, exit 1 | ANTs exit 1: ''; larmorx exit 1: '' |
| `errors/no-arguments` | no arguments: the menu, exit 1 | ANTs exit 1: 'version \n Get Version Information. \n\n -v, --verbose (0)/1\n Verbose output. \n\n -h \n Print the help menu (short version). \n\n --help \n Pri… |
| `errors/help-0` | --help 0 is no help | ANTs exit 1: 'No input images were specified. Specify an input image with the -i option'; larmorx exit 1: 'No input images were specified. Specify an input ima… |
| `errors/unknown-flags` | options ANTs does not know | ANTs exit 1: 'ERROR: Invalid command line flags found! Aborting execution.'; larmorx exit 1: 'ERROR: Invalid command line flags found! Aborting execution.' |

## Environment

| Component | Version |
|---|---|
| larmorx | 0.1.0rc1 (293e76772508) |
| larmorx-testdata | c9e326c56e38 |
| Python | 3.12.16 |
| Platform | Linux x86_64 (Linux-6.8.0-138-generic-x86_64-with-glibc2.35) |
| CPU | AMD Ryzen 9 7945HX with Radeon Graphics, 32 logical CPUs |
| numpy | 2.3.5 |
| nibabel | 5.4.2 |

## Notes

ANTs runs as its own binary, larmorx in-process through its Python console entry point. Outputs are read with nibabel (values as stored) and the headers from their raw bytes. Inputs named `gen:<name>` are built by `larmorx_validation.parity.ants_inputs` and this suite's builders; real images come from `larmorx-testdata`.

## All cases

| Case | Status | Checks passed | What it tests |
|---|---|---|---|
| `fmriprep/smriprep-t1w` | pass | 12/12 | sMRIPrep's denoising of each T1w (anatomical.py:1461), as nipype writes it: -i <T1w> -n Rician -o <out> -s 1, no -d; ds… |
| `fmriprep/smriprep-t1w-ds000210` | pass | 20/20 | the same command on ds000210's T1w (256 x 256 x 176, float64 on disk), the noise saved as nipype writes it with save_no… |
| `fmriprep/t1w-preproc-mask` | pass | 20/20 | fMRIPrep's preprocessed T1w (ds000005) with -n Rician and its brain mask |
| `fmriprep/mni-t1w` | pass | 12/12 | sMRIPrep's options on MNI152NLin2009cAsym's T1w template (res-02, 97 x 115 x 97) |
| `fmriprep/boldref` | pass | 20/20 | sMRIPrep's options on ds000005's BOLD reference (64 x 64 x 34, int16) |
| `fmriprep/magnitude` | pass | 12/12 | sMRIPrep's options on ds003012's fieldmap magnitude (64 x 64 x 36, int32) |
| `options/defaults` | pass | 12/12 | no option but input and output: the Gaussian noise model |
| `options/rician` | pass | 20/20 | -n Rician, with the noise image |
| `options/gaussian` | pass | 20/20 | -n Gaussian, with the noise image |
| `options/model-case` | pass | 12/12 | -n RICIAN: the model name is case-insensitive |
| `options/mask-rician` | pass | 20/20 | -x a binary mask (uint8), Rician: only voxels in the mask are centres; the bias correction only in the mask |
| `options/mask-gaussian` | pass | 12/12 | -x a binary mask, Gaussian |
| `options/mask-fractional` | pass | 12/12 | a float mask (0, 0.3, 0.6, 0.999, 1, 1.7, 2) read as unsigned char: below 1 is 0 |
| `options/mask-values` | pass | 12/12 | a float mask with 0.4, 255, 256, 300.5 and -1: the C++ casts to unsigned char (256 is 0, -1 is 255) |
| `options/mask-larger` | pass | 12/12 | a mask larger than the image on the same grid: read by the image's indices |
| `options/missing-mask` | pass | 12/12 | a mask that does not exist: ANTs prints a message and denoises without a mask |
| `options/shrink-2` | pass | 20/20 | -s 2: the filter runs on every other voxel; the noise is resampled linearly (float coordinates) onto the full grid |
| `options/shrink-3` | pass | 14/14 | -s 3, Gaussian |
| `options/shrink-0` | pass | 12/12 | -s 0: ITK makes it 1 |
| `options/shrink-2-mask` | pass | 9/9 | -s 2 with a mask on the shrunk grid |
| `options/patch-2` | pass | 12/12 | -p 2: patches of 5 x 5 x 5 |
| `options/patch-0` | pass | 12/12 | -p 0: patches of one voxel |
| `options/search-1` | pass | 12/12 | -r 1 |
| `options/search-3` | pass | 12/12 | -r 3, Rician |
| `options/radii-per-axis` | pass | 12/12 | -p 1x2x1 -r 2x1x3: one radius per axis |
| `options/output-one-parameter` | pass | 12/12 | -o [out]: one bracketed name |
| `options/no-output` | pass | 1/1 | no -o: the filter runs, nothing is written, exit 0 |
| `options/verbose` | pass | 12/12 | -v 1 (stdout is not compared: it holds timings and ITK's object dump) |
| `inputs/int16-scaled` | pass | 12/12 | scaled int16 input |
| `inputs/outliers` | pass | 20/20 | hot, negative and zero voxels, a NaN and -inf: they spread to their patches |
| `inputs/outliers-gaussian` | pass | 12/12 | the same, Gaussian |
| `inputs/constant` | pass | 9/9 | a constant image (every local variance 0: no centre takes part) |
| `inputs/las-sform-only` | pass | 9/9 | an sform-only LAS image, -s 2 (the noise resampled through the oblique grid) |
| `inputs/negative-pixdim` | pass | 12/12 | a qform-only image with a negative pixdim |
| `inputs/dim2` | pass | 20/20 | -d 2 on a 2D image, with the noise |
| `inputs/dim2-mask-shrink` | pass | 9/9 | -d 2 with a 2D mask and -p 2, Gaussian |
| `inputs/dim2-shrink-2` | pass | 9/9 | -d 2 with -s 2 |
| `inputs/dim4` | pass | 20/20 | -d 4: 4D patches and search boxes (time is an axis like the others) |
| `inputs/dim4-shrink-2` | pass | 14/14 | -d 4 -s 2: time is shrunk too; the noise resampled in 4D |
| `inputs/dim3-of-4d` | pass | 12/12 | -d 3 on a 4D file: its first volume, with an identity direction |
| `inputs/dimension-from-file` | pass | 12/12 | no -d: the dimension is the file's |
| `errors/shrink-not-integer` | both-error | 1/1 | -s 1.5: the parser's Convert<int> throws (ANTs aborts) |
| `errors/dimension-5` | both-error | 1/1 | -d 5: 'Unsupported dimension' |
| `errors/missing-input` | both-error | 1/1 | an input that does not exist (ANTs crashes) |
| `errors/unknown-model` | both-error | 1/1 | -n Poisson: exit 1 |
| `errors/patch-wrong-length` | both-error | 1/1 | -p 1x1 in 3D: exit 1 |
| `errors/search-bracketed` | both-error | 1/1 | -r [2]: the option's name is empty, so no radius is read: exit 1 |
| `errors/mask-other-grid` | both-error | 1/1 | a mask on another grid: ITK throws, exit 1 |
| `errors/mask-full-resolution-shrink-2` | both-error | 1/1 | -s 2 with a full-resolution mask: not on the shrunk grid, ITK throws, exit 1 |
| `errors/mask-smaller` | both-error | 1/1 | a mask that does not cover the image: ITK's requested region is outside it, exit 1 |
| `options/radii-one-number` | pass | 12/12 | -p 1 and -r 2: one number for all axes |
| `options/quiet` | pass | 12/12 | -v 0 |
| `errors/no-arguments` | both-error | 1/1 | no arguments: the menu, exit 1 |
| `errors/long-help` | pass | 1/1 | --help: ANTs' menu, exit 0 |
| `errors/short-help` | pass | 1/1 | -h: the short menu, exit 0 |
| `errors/help-0` | both-error | 1/1 | --help 0 is no help |
| `errors/version` | pass | 1/1 | --version: each program's own |
| `errors/unknown-flags` | both-error | 1/1 | options ANTs does not know |
| `options/from-jpeg` | pass | 12/12 | a JPEG picture, one of ITK's other image formats (ants-image-formats has them all) |
| `difftest/no-dimension-2d-image` | pass | 9/9 | DenoiseImage without -d on a 2D image: ANTs takes it as 3D (ANTS-99, reproduced), larmorx used the file's dimension in … |
