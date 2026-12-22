<!-- SPDX-License-Identifier: Apache-2.0 -->
# FreeSurfer 8.2.0's Talairach registration (`talairach_avi`): behaviour spec for the clean room

**A clean room only** (the user's decision of 2026-11-12: Washington University's 4dfp tools, which `talairach_avi`
runs, forbid reproduction without the university's written permission; "Can we make a clean room of the first one to
avoid the problems?"). There is no replica and no source-reading spec writer: this spec is written by the clean
room's own first relay **from black-box runs and public documents only** (the probes in
`validation/investigations/freesurfer-cleanroom-talairach/`, their README has every command). Nothing here comes from
FreeSurfer's source, its scripts (`talairach_avi`, `mpr2mni305`, `avi2talxfm` and the other scripts in its `bin/` were
run, never opened) or the 4dfp tools' source. What a run showed is marked **(observed)**; the documents used are named
where they are used (the programs' own usage texts, FreeSurfer's public description of the step, Buckner et al. 2004,
the Analyze 7.5 and MINC `.xfm` formats).

Each rule is marked:

- **MUST**: the behaviour the clean room keeps (the files it reads and writes, their forms, the model where a change
  would move the result beyond FreeSurfer's spread).
- **FREE**: how it is computed (the optimiser's mechanics, data layout, threads, precision beyond what the judging
  rule needs): the clean room chooses, and is judged by §6.

**Status (relay 1 of the Talairach clean room, 2026-12-22).**

| Part | State |
|---|---|
| §1 Where it runs | READY (**observed**: recon-all's log, `strace`) |
| §2 The command line | READY (**observed**: the usage texts, 20 cases) |
| §3 The files | READY (**observed**; the atlases' checksums) |
| §4 The method | READY as observed: the chain, the frames, the blur (checked against the documented filter), the stages and their cost (§4.5: what the logs and the files show; the optimiser is FREE) |
| §5 Messages and the log | READY (**observed**) |
| §6 The judging rule | **PROPOSED** (FreeSurfer's spread measured on the six heads); the orchestrator decides it before any implementation |
| §7 The speed plan | READY (FreeSurfer's time measured) |
| §8 Defects | candidates FS-1730.. (§8) |

## 1. Where it runs

recon-all's classic stream, step `#@# Talairach`, in the subject's `mri/` folder (**observed**, every recorded
head's `scripts/recon-all.log`):

```
mri_nu_correct.mni --no-rescale --i orig.mgz --o orig_nu.mgz --ants-n4 --n 1 --proto-iters 1000 --distance 50
talairach_avi --i orig_nu.mgz --xfm transforms/talairach.auto.xfm
cp transforms/talairach.auto.xfm transforms/talairach.xfm
lta_convert --src orig.mgz --trg $FREESURFER_HOME/average/mni305.cor.mgz --inxfm transforms/talairach.xfm
            --outlta transforms/talairach.xfm.lta --subject fsaverage --ltavox2vox
```

then the step `#@# Talairach Failure Detection`: `talairach_afd -T 0.005 -xfm transforms/talairach.xfm`,
`awk -f $FREESURFER_HOME/bin/extract_talairach_avi_QA.awk transforms/talairach_avi.log` (its output is
`transforms/talairach_avi_QA.log`) and `tal_QC_AZS transforms/talairach_avi.log`. This clean room is the second line
(`talairach_avi`); the N4 step is another program (`AntsN4BiasFieldCorrectionFs`), `lta_convert` and `talairach_afd`
are FreeSurfer programs of their own, ported elsewhere. The v8 stream does not run `talairach_avi`: its
`talairach.xfm` comes from `mri_synthmorph` (**observed**: the v8 recordings have no `talairach.auto.xfm`).

**What reads the result downstream (observed, recon-all.log):** `mri_add_xform_to_header -c transforms/talairach.xfm`
(orig.mgz, nu.mgz: the header's transform name); `mri_nu_correct.mni ... --uchar transforms/talairach.xfm`, whose
`mri_make_uchar nu.mgz transforms/talairach.xfm nu.mgz` maps intensities from statistics taken within 50 mm (`MAX_R`)
of the Talairach origin (its line `#mri_make_uchar# mapping 5 165 to 3 110 ...`); `mri_normalize`, which prints the
transform and sets its Talairach volume's centre from it; the stats' **eTIV**, which is `1948106 / det(L)` with `L` the
transform's 3 × 3 linear part (**observed** on the six heads' `stats/aseg.stats`: `eTIV × det(L)` = 1948105.7 to
1948106.2, the rest the `.xfm`'s six decimals; Buckner et al. 2004's atlas scaling factor).

**Inputs of the recorded heads (observed):** `orig_nu.mgz` is unsigned 8-bit, one frame, 256³ voxels of 1 mm,
conformed (FreeSurfer's coronal orientation: the voxel axes point left, inferior, anterior; `i_ras = (-1, 0, 0)`,
`j_ras = (0, 0, -1)`, `k_ras = (0, 1, 0)`); the classic recordings at 4 and at 1 thread hold the same voxels, so their
`talairach.auto.xfm` are byte-identical on all six heads.

## 2. The command line (MUST; **observed**)

### 2.1 The form

```
talairach_avi --i <invol> --xfm <outxfm> [--atlas <name>] [--log <file>] [--debug] [--version] [--help]
```

- `--i <invol>`: the input volume (any format FreeSurfer reads; recon-all gives `orig_nu.mgz`).
- `--xfm <outxfm>`: the output transform (MINC `.xfm` text, §3.4). Its folder is created when missing (`mkdir -p`,
  **observed**: the case `xfm_elsewhere`).
- `--atlas <name>`: another target atlas, a 4dfp image root in `$FREESURFER_HOME/average` (default
  `711-2C_as_mni_average_305`; the mask stays `711-2B_as_mni_average_305_mask`, §4.4). The help text: "alternate
  target atlas (in freesurfer/average dir)".
- `--log <file>`: the log (default `<folder of outxfm>/talairach_avi.log`).
- `--debug`: "turn on debugging". The clean room accepts it and may print its own diagnostics; it is not probed
  (FreeSurfer's would echo its script's lines, which this clean room never looks at).
- `--version`: prints the version and exits; `--help`: the help text (§2.3) and exit status 1.

### 2.2 Exit statuses and messages (**observed**, the probe's `cases`; the help runs)

TBD-CASES

### 2.3 The help text (**observed**: `talairach_avi --help`, and with no argument; exit status 1 both)

```
				Help

NAME
	talairach_avi

SYNOPSIS
	******************************************************************

DESCRIPTION
	Front-end for Avi Snyders image registration tool. Computes the 
	talairach transform that maps the input volume to the MNI average_305.
	This does not add the xfm to the header of the input file. When called
	by recon-all, the xfm is added to the header after the transform is 
	computed.

POSITIONAL ARGUMENTS
	*******************************************************************

REQUIRED FLAGGED ARGUMENTS
	--i invol
		input volume

	--xfm outxfm
		output xfm file

OPTIONAL FLAGGED ARGUMENTS
	--atlas
		alternate target atlas (in freesurfer/average dir)

	--log
		log file. default is outdir/talairach_avi.log

	--help
		print help and exit

	--debug
		turn on debugging

	--version
		print version and exit

REPORTING
	Report bugs to <freesurfer@nmr.mgh.harvard.edu>

SEE ALSO
	mri_add_xform_to_header

```

(Tabs as shown; trailing blanks after "the", "talairach transform that maps ... 305." and "transform is" as the
probe's `results/help/talairach_avi.help.txt` holds them.)

## 3. The files

### 3.1 The input

Read as FreeSurfer reads any volume (the clean room: `larmorx-fs-core`'s readers). The method works in the input's
**voxel grid** (§4.2): recon-all's input is conformed (§1); other grids and orientations: §2.2's cases.

### 3.2 The atlases (MUST: these files, fetched at first use, never shipped)

Read by a run (**observed**, `strace`, the probe's `results/trace.txt`), all in `$FREESURFER_HOME/average/`:

| File | Role | SHA-256 |
|---|---|---|
| `711-2C_as_mni_average_305.4dfp.img` | the target image: 256³ float32, little endian, 67,108,864 bytes | `c3b831fa24ac7962f32437ce52c44eb495dd3583fafb287ea1970b3d195eed5d` |
| `711-2C_as_mni_average_305.4dfp.ifh` | its Interfile header (text) | `225bae7975c59b129f96a051021ce9bc28e96deb61246f595b97de23725e60ba` |
| `711-2B_as_mni_average_305_mask.4dfp.img` | the target's mask: 256³ float32 | `07fd8fd7f95492b2aed699864b0524241ca661bbe92cb302f365a1a0700f4fe7` |
| `711-2B_as_mni_average_305_mask.4dfp.ifh` | its header | `af6c0f943dac4b14d265815f66da554c131e82cc183a286019a1a1bf42ed5c3e` |
| `mni305.cor.mgz` | the MNI305 space's grid (its vox2ras only, §4.6) | `5358b6adbf18d5c42b272b19bdcdda1a8f28b1d5ce4b719d539e86f35d1737e9` |

(The `.4dfp.hdr` files, Analyze headers beside the images, are not read by a run: `0667b8f8...8edc` and
`59c6b9de...32e2`.) The two `.ifh` headers say: `number format := float`, `number of bytes per pixel := 4`,
`imagedata byte order := littleendian`, `orientation := 2`, `matrix size [1..4] := 256 256 256 1`,
`scaling factor (mm/pixel) [1..3] := 1.000000`, `mmppix := 1.000000 -1.000000 -1.000000`,
`center := 128.0000 -129.0000 -129.0000`. The image's voxels are stored with the first index fastest.

TBD-ATLAS

### 3.3 The working files

FreeSurfer writes its intermediate files into the **current folder** (`talsrcimg.*`, `talsrcimg_g11.*`, the t4 file,
the voxel map) and a temporary folder under `/tmp`, and removes them at the end, except the voxel map, which it moves
next to the transform (**observed**: the trace's `rm -f` and `mv -f`). The clean room needs none of them (FREE); it
MUST leave the current folder as FreeSurfer does: no new file there.

### 3.4 The outputs (MUST)

Beside `<outxfm>` (**observed** on every run):

1. **`<outxfm>`**, the transform from the input's scanner coordinates (RAS, mm) to MNI305's, in MINC's `.xfm` text form,
   exactly:

   ```
   MNI Transform File
   % avi2talxfm

   Transform_Type = Linear;
   Linear_Transform = 
   1.094526 0.006521 -0.002784 2.863556
   -0.047696 1.017984 0.452201 14.215698
   0.004651 -0.422104 1.189865 3.431778;
   ```

   (ds000005-sub-01.) Three rows of four numbers, each `%f` (six decimals), one blank between numbers, the last row
   ending in `;`; `Linear_Transform = ` with a trailing blank; a final newline. TBD-XFMFORMAT

2. **`<folder>/talsrcimg_to_711-2C_as_mni_average_305_t4_vox2vox.txt`**, the voxel map (target voxel to source voxel,
   §4.6):

   ```
   # AZS
   # compute_vox2vox talsrcimg talsrcimg_to_711-2C_as_mni_average_305_t4 $FREESURFER_HOME/average/711-2C_as_mni_average_305
   # freesurfer compute_vox2vox.c
     0.913435  0.003767  0.004289   11.6168
     0.010031  0.726063 -0.300996   78.1067
    -0.038342  0.322350  0.848427  -23.0162
     0.000000  0.000000  0.000000    1.0000
   ```

   (`$FREESURFER_HOME` spelled out as the absolute folder.) Rows: three numbers `%10.6f` and one `%10.4f`. With
   `--atlas <name>` the file is `talsrcimg_to_<name>_t4_vox2vox.txt`.

3. **`<outxfm>.lta`**: `lta_convert --src <invol> --trg $FREESURFER_HOME/average/mni305.cor.mgz --inxfm <outxfm>
   --outlta <outxfm>.lta --subject fsaverage` (FreeSurfer's LTA text; the clean room writes it with
   `larmorx-fs-core`'s LTA writer, as `lta_convert` would).

4. **`<log>`** (default `<folder>/talairach_avi.log`): §5.

## 4. The method

### 4.1 Overview (**observed**: the trace's programs in order; recon-all's log)

```
mri_convert <invol> talsrcimg.img                          # Analyze 7.5, unsigned 8-bit (§4.2)
mpr2mni305 talsrcimg                                       # with MPR2MNI305_TARGET naming the atlas
    analyzeto4dfp talsrcimg -O0 -y ; ifh2hdr talsrcimg -r0to200     # 4dfp float image (§4.2)
    gauss_4dfp talsrcimg 1.1 ; ifh2hdr talsrcimg_g11                 # the blur (§4.3) -> talsrcimg_g11
    imgreg_4dfp <atlas> none   talsrcimg_g11 none <t4> 4355          # §4.5, stage 1
    imgreg_4dfp <atlas> <mask> talsrcimg_g11 none <t4> 4355          # stage 2
    imgreg_4dfp <atlas> <mask> talsrcimg_g11 none <t4> 1283          # stage 3
    imgreg_4dfp <atlas> <mask> talsrcimg_g11 none <t4> 3335          # stage 4
    imgreg_4dfp <atlas> <mask> talsrcimg_g11 none <t4> 2311          # stage 5
    imgreg_4dfp <atlas> <mask> talsrcimg_g11 none <t4> 2311          # stage 6
    compute_vox2vox talsrcimg <t4> <atlas>                           # the voxel map (§4.6)
avi2talxfm <invol> $FREESURFER_HOME/average/mni305.cor.mgz <voxel map> <outxfm>   # §4.6
lta_convert ... (§3.4 item 3); clean-up
```

`<atlas>` = `$FREESURFER_HOME/average/711-2C_as_mni_average_305`, `<mask>` =
`$FREESURFER_HOME/average/711-2B_as_mni_average_305_mask`, `<t4>` = `talsrcimg_to_711-2C_as_mni_average_305_t4`. The
chain run program by program (the probe's `steps`) gives `talairach_avi`'s transform byte for byte (**observed**,
ds000005-sub-01). Each stage reads the t4 file the previous one wrote; the first finds none and starts from the
identity (its message `t4_read: open error ... transform initialized to I4`).

### 4.2 The images in the registration's frame (MUST as the composite; **observed**)

TBD-FRAME

### 4.3 The blur (MUST)

`gauss_4dfp talsrcimg 1.1`: a 3-D Gaussian low-pass filter of the source image whose transfer function is 1/2 at the
half frequency `f_half` = 1.1 cycles/cm. The usage text documents it: "f_half is half frequency in 1/cm",
"FWHM*f_half = (2ln2/pi) = 0.4412712", so the FWHM is 0.4412712 / 1.1 cm = **4.0116 mm**, i.e. the transfer function
`H(f) = exp(-ln 2 · (f / f_half)²)` per axis (f in cycles/cm). FreeSurfer applies it in the frequency domain on a
padded grid ("image dimensions 256 256 256 padded to 288 288 288", **observed**). TBD-GAUSS. The atlas is not blurred.

### 4.4 The atlas, its mask and the intensity scale

TBD-ATLASMASK

### 4.5 The registration stages (MUST: the model; FREE: the optimiser)

TBD-STAGES

### 4.6 From the t4 to the `.xfm` (MUST)

TBD-XFM

### 4.7 Threads, determinism and time (**observed**)

- **Determinism**: two runs on the same input give byte-identical `talairach.auto.xfm`, `.lta` and voxel map on all six
  heads; the runs of 2026-12-22 equal the recordings of 2026-11-12 byte for byte (the probe's `heads --repeat 2`,
  `spread`'s `recorded_input_run_equals_recording`).
- **Threads**: the 4dfp programs link no thread library (`ldd`: `libm`, `libgcc_s`, `libquadmath`, `libc`); the step
  is single-threaded whatever `OMP_NUM_THREADS` says. The clean room may use threads (FREE) with one answer for any
  thread count (rule 5).
- **Time per head** (one thread, this machine shared with eight other agents): TBD-TIME. FreeSurfer's script also
  sleeps one second before each of the six registration stages (`sleep 1` in the trace): 6 s of every run.

## 5. Messages and the log (MUST: the forms)

TBD-LOG

## 6. The judging rule (**PROPOSED**; the orchestrator decides it before any implementation)

TBD-RULE

## 7. The speed plan

TBD-SPEED

## 8. Defects of the original (rules A to D; IDs FS-1730 to FS-1749)

TBD-DEFECTS

## 9. Open items

TBD-OPEN
