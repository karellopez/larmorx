# Validation: FreeSurfer's `mri_convert` (replica)

Status `experimental`. Generated 2026-12-23 on Linux x86_64 from commit `f2b7b33b5437` with `validation/probes/fs-cortex/record.py` (queue item 3.7-14 and 3.7-15; FreeSurfer's own DICOM loaders, `--no-dcm2niix`; FreeSurfer reads DICOM with dcm2niix otherwise: docs/validation/freesurfer-dicom-series.md).

- **Replica:** crates-freesurfer/larmorx-freesurfer-io (src/dicomread/: the elements, the Siemens protocol, the Siemens loader, the general one, the oldest one) on larmorx_io::dicom, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_convert ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_convert) and the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/dicomread_golden.rs`: 123 cases on made-up series of a few small images: Siemens slices, frames, mosaics and diffusion weighting, GE's, Philips' and another maker's, in every byte order, with elements missing, scaled, signed; the options and variables of the loaders, the failures; on every platform: `reproduce` `6790ea3831372e7f184a9e5c99b390a0bb2f7fa62dd835ff2315416fc7868a80`; the official program's value on the same inputs (one thread): `6790ea3831372e7f184a9e5c99b390a0bb2f7fa62dd835ff2315416fc7868a80` (the same); case by case: 123 of 123 the same. The default (with the cases FreeSurfer cannot be compared on) `92feac5953c7420b538b96b16a7170e5380bdb72270b324a918744ab5c5ddec7`.

## Linux-only cases

The official program against the port in both modes:

- not-dicom: `reproduce` the same; the default is the same.
- dwi-a0: `reproduce` the same; the default is the same.
- dwi-a1: `reproduce` the same; the default is the same.
- one-0: `reproduce` the same; the default is the same.
- one-1: `reproduce` the same; the default is the same.
- philips-p: `reproduce` the same; the default differs.
- frames-f: `reproduce` the same; the default differs.
- rescale-r: `reproduce` the same; the default differs.
- mixed-a: `reproduce` the same; the default differs.
- mixed-b: `reproduce` the same; the default differs.
- mixed-c: `reproduce` the same; the default differs.
- dwi-siemens: `reproduce` the same; the default is the same.
- dwi-dicom: `reproduce` the same; the default is the same.
- one-oldest: `reproduce` the same; the default is the same.
