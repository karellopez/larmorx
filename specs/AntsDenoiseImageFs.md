# `AntsDenoiseImageFs` (FreeSurfer 8.2.0): behaviour spec

Status: queue item 3.2-30 (track C relay 53): the whole program. Written by the replica's author as
the spec writer: behaviour, conventions and messages, for the clean room (`larmorx-fs-volumes`,
C3.2-23), which works from this file, the library modules' specs (`specs/freesurfer-core.md` for
FreeSurfer's argument parser of its newer programs and its help renderer; `freesurfer-io.md` for
the volumes read and written; `freesurfer-mri.md` for `MRIgetVoxVal` and `MRIsetVoxVal`), the
published filter (Manjón et al., *Adaptive non-local means denoising of MR images with spatially
varying noise levels*, JMRI 31:192-203, 2010; Tustison and Avants' Insight Journal description,
publication 979) and the behaviour spec of the filter as larmorx's ITK clean room will have it
(queue CP-12), and black-box runs of the official program only.

Conventions: numbers are IEEE binary32 (`float`) unless named `double`. `expf` and `exp` are the C
library's: glibc 2.35's bits with `reproduce`, correctly rounded by default (GLIBC-07, no notice).

## 1. The command line

FreeSurfer's argument parser of its newer programs (`freesurfer-core.md`): `-i`/`--input` (1 text,
required), `-o`/`--output` (1 text, required), `--rician` (no value); its messages and statuses
(a missing required input: the help, then `missing required input '<name>'`, status 2);
`-h`/`--help` prints the help (name `AntsDenoiseImageFs`, synopsis `AntsDenoiseImageFs [options] -i
<invol> -o <outvol>`, the official program's texts), status 0.

## 2. What it does

1. The input is read (FS-1333 when it cannot be).
2. For each frame in turn: the frame as a `float` image (`MRIgetVoxVal`; index `(x, y, z)`, x
   fastest; spacing the voxel sizes, origin 0, identity direction; a voxel size of 0: ITK's
   exception, FS-1330, as `AntsN4BiasFieldCorrectionFs`' spec says, class `Image`), denoised by the
   adaptive non-local means filter, and stored back into the volume (`MRIsetVoxVal`: the input's
   type, its clipping and rounding). Each frame is read before it is overwritten, so later frames
   see the original values.
3. The volume is written; the program ends with status 0 (FS-1334). It prints nothing of its own.

The filter's settings: patch radius 1, search radius 2, local mean and variance radius 1 (each
axis), ε = 1e-5, mean threshold 0.95, variance threshold 0.5, smoothing variance 2 (physical units,
the voxel sizes), Gaussian noise (Rician with `--rician`), no mask; ITKAdaptiveDenoising's filter
(the copy in FreeSurfer computes as its commit 24825c8 does on these settings), including its
defect ANTS-43 (`--rician` at high signal-to-noise: corrected by default, as larmorx's ANTs port
does); the one-thread result (FreeSurfer runs it on one thread).

## 3. Defects

- **FS-1333** (an unreadable input): FreeSurfer goes on without it and crashes (status 139) after
  the reader's message. Default: status 1 after the message. `reproduce`: status 139.
- **FS-1334** (an output that cannot be written): FreeSurfer ends with status 0 after the writer's
  message. Default: the writer's status, noted. `reproduce`: 0.
- **FS-1330**: see `AntsN4BiasFieldCorrectionFs.md` §6.
- ANTS-43 (§2).

## 4. Validation plan (black box)

- The command lines (missing values, the help, unknown arguments).
- Small volumes of every type, one and two frames, zero backgrounds, constant, negative, NaN and
  infinite values, both noise models: every byte of the output against the official program with
  `reproduce` (identical), and with the default (only where ANTS-43 or the C library's last bits
  change it).
- The recorded heads: recon-all's `-i brain.mgz -o antsdn.brain.mgz` against the official program
  and the recorded steps.
