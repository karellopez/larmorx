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

**Status (relays 1 to 3 of the Talairach clean room, 2026-12-22).**

| Part | State |
|---|---|
| §1 Where it runs | READY (**observed**: recon-all's log, `strace`) |
| §2 The command line | READY (**observed**: the usage texts, 20 cases) |
| §3 The files | READY (**observed**; the atlases' checksums and their download location) |
| §4 The method | READY: the chain, the frame (exact, any grid, odd sizes included), the blur (the documented Gaussian and what it meets beyond the grid's faces, to single precision for any grid), the similarity and the intensity ratio **exactly** (the lattices of 5, 9 and 12 mm, the cosine, the grid's rank; relay 2), the local search **exactly** (every iteration of a head's four stages within 0.02 of the printed parameters, the schedule on every one of 3,360 logged iterations, the points each profile keeps on 324 printed profiles; relay 2), the `.xfm` (exact) |
| §5 Messages and the log | READY (**observed**) |
| §6 The judging rule | **DECIDED** by the orchestrator on 2026-12-22, as proposed (FreeSurfer's spread measured on the six heads; the downstream effect of a floor-sized change measured in relay 2) |
| §7 The speed plan | READY (FreeSurfer's time measured; the clean room's §7.1) |
| §8 Defects | FS-1730 to FS-1734 and FS-1736 (§8); rows for the register through the orchestrator |
| §9 Open items | none for the behaviour |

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
  target atlas (in freesurfer/average dir)". An atlas on another grid: §4.4.
- `--log <file>`: the log (default `<folder of outxfm>/talairach_avi.log`).
- `--debug`: "turn on debugging". The clean room accepts it and may print its own diagnostics; it is not probed
  (FreeSurfer's would echo its script's lines, which this clean room never looks at).
- `--version`: prints the version and exits; `--help`: the help text (§2.3) and exit status 1.

### 2.2 Exit statuses and messages (**observed**, the probe's `cases`; the help runs)

Standard output of a run that succeeds (exit status 0; recon-all's own line `talairach_avi log file is ...` is not
`talairach_avi`'s):

```
mv -f <cwd>/talsrcimg_to_711-2C_as_mni_average_305_t4_vox2vox.txt <xfm folder, absolute>/talsrcimg_to_711-2C_as_mni_average_305_t4_vox2vox.txt
Started at <date>
Ended   at <date>
talairach_avi done
```

(`<date>` as `date` prints it in the run's locale: `Tue Dec 22 09:39:25 CET 2026` in `C`, `jue 12 nov 2026 20:00:39
CET` in the recordings' `es_ES`; `Ended` followed by three blanks.) Standard error stays empty in every case below.

| Case (the probe's `cases`) | Exit | Standard output | Files left |
|---|---|---|---|
| `--i absent.mgz --xfm ...` | 1 | `ERROR: input volume absent.mgz does not exist` | none |
| `--i in.mgz` (no `--xfm`) | 1 | `ERROR: must specify an output transform file` | none new |
| `--xfm ...` (no `--i`) | 1 | `ERROR: must specify an input volume` | none |
| `... --frobnicate` | 1 | `ERROR: flag --frobnicate not recognized` | none new |
| `--help`, `-h`, no argument | 1 | the help text (§2.3) | none |
| `--version` | 0 | `talairach_avi 8.2.0`, `mri_convert --version `, `mri_convert freesurfer 8.2.0` (three lines, `mri_convert --version ` with its trailing blank; the clean room prints the same three) | none |
| input not an image (a text file named `.mgz`) | 1 | nothing; the log ends `error: Cannot allocate memory`, `error: MRIalloc: could not allocate 174155621 frame`, ` `, `ERROR: converting to Analyze` (§8 FS-1731) | the log |
| all-zero input | 1 | `ERROR: mpr2mni305 failed, see transforms/talairach_avi.log` (the log: stage 3's `eta,q     NaN Infinity`, `imgrege: no voxels in register`, `ERROR: 'imgreg_4dfp ...' failed`-style lines, `ERROR: mpr2mni305 execution aborted`) | the log and **every intermediate file** in the current folder (§8 FS-1732) |
| `--log my.log` | 0 | as a success | `my.log` (relative to the current folder) instead of `<folder>/talairach_avi.log` |
| `--xfm deep/er/out.xfm` | 0 | as a success | `deep/er/` created; `out.xfm`, `out.xfm.lta`, its log and voxel map there |
| `--atlas 711-2B_as_mni_average_305` | 0 | as a success | the voxel map named `talsrcimg_to_711-2B_as_mni_average_305_t4_vox2vox.txt` |
| float32 voxels (same values); 16-bit voxels; two frames (the same volume twice) | 0 | as a success | the transform byte-identical to the 8-bit input's |
| float32 voxels × 10 + 0.5 | 0 | as a success | 0.009 mm from the 8-bit input's (mean in the brain) |
| the header moved (30, −20, 25) mm; rotated 15° about the scanner's x axis | 0 | as a success | the transform follows the head: 0.000 and 0.001 mm from the recorded one moved alike (§4.2) |
| 2 mm voxels (every second voxel, 128³) | 0 | as a success | 0.129 mm from the 1 mm input's |
| cropped to 256 × 256 × 200 (the same world) | 0 | as a success | 0.353 mm from the full input's |
| the same volume stored in RAS voxel order (`nibabel`'s closest canonical; the same world) | 0 | as a success | **a mirrored transform**: 61.2 mm from the conformed input's, its first row `-1.0999 0.0027 -0.0085 -2.1887` (§8 FS-1730) |
| a 32³ volume of random bytes, 4 mm voxels | 0 | as a success | a meaningless transform (first row `-0.811930 0.194352 0.199995 0.013863`), no warning (§8 FS-1733) |

Messages FreeSurfer prints before its usage checks come from its script; the clean room keeps the `ERROR:` lines'
text and their exit status 1 (MUST) for the first four rows.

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

The atlas's voxel array is in `mni305.cor.mgz`'s voxel order (**observed**: their correlation is 0.838 as stored,
0.774 and 0.626 with the second or third axis reversed; §4.6 identifies the grids index for index). Its values run
from 0 to 3476.84; the mask's are 0 outside and about 15.000 inside (15.000348 to 15.008...), **2,306,576** nonzero
voxels (`Reading mask: ... (2306576 pixels)`, the probe's count alike): the mask is used as "nonzero = in" (its values do not weight: §4.5).

**Where the clean room fetches them** (MUST; the decisions of 2026-11-12 and of the orchestrator, 2026-12-22: fetched
at first use from FreeSurfer's official distribution, each checked against the SHA-256 above, never shipped).
FreeSurfer's public folder for 8.2.0, `https://surfer.nmr.mgh.harvard.edu/pub/dist/freesurfer/8.2.0/`, serves only
whole packages (8.3 to 10 GB: `.deb`, `.rpm`, `.pkg`); the Ubuntu package's data is one compressed stream
(`data.tar.zst`), so five files cannot be taken from it without downloading all of it. The same public server holds
FreeSurfer's **content store of data files** (listed at `https://surfer.nmr.mgh.harvard.edu/pub/dist/freesurfer/repo/`
as `annex.git/`), in git-annex's documented layout: a file of `S` bytes with SHA-256 `H` and extensions `E` is the
key `K = SHA256E-s<S>--<H><E>`, served at `<store>/annex/objects/<md5(K)[0:3]>/<md5(K)[3:6]>/<K>/<K>`. The three
binary files are served there singly (**observed** 2026-12-22: each downloaded whole and its SHA-256 equal to the
table's):

| File | Under `https://surfer.nmr.mgh.harvard.edu/pub/dist/freesurfer/repo/annex.git/annex/objects/` |
|---|---|
| `711-2C_as_mni_average_305.4dfp.img` | `6f3/e34/SHA256E-s67108864--c3b831fa24ac7962f32437ce52c44eb495dd3583fafb287ea1970b3d195eed5d.4dfp.img/` + the same key |
| `711-2B_as_mni_average_305_mask.4dfp.img` | `10c/52c/SHA256E-s67108864--07fd8fd7f95492b2aed699864b0524241ca661bbe92cb302f365a1a0700f4fe7.4dfp.img/` + the same key |
| `mni305.cor.mgz` | `cdf/a5a/SHA256E-s3285041--5358b6adbf18d5c42b272b19bdcdda1a8f28b1d5ce4b719d539e86f35d1737e9.cor.mgz/` + the same key |

The two `.ifh` headers (549 and 554 bytes of text) are not in the store (404): the clean room does not need them,
since this section states all they say (256³ float32 little endian, 1 mm, the frame of §4.2); it reads the two
`.img` files as raw arrays; `mni305.cor.mgz` is not needed either (its grid is §4.6's constant). The clean room (the
source confirmed and the place decided by the orchestrator, 2026-12-22) looks in an existing FreeSurfer installation's
`$FREESURFER_HOME/average/`, then in larmorx's data cache, `$LARMORX_DATA_DIR` (else the platform's user cache folder)
`/freesurfer-8.2.0/average/`, and checks the SHA-256 of both files at every use, refusing a mismatch with an error that
names the file and the URL. **The download is larmorx's Python package's** (`lx.freesurfer.talairach_avi` and the `larmorx`
command it installs): at the first use, into that cache folder, each file under a temporary name and checked before it
gets its own; the standalone Rust program downloads nothing and says which files are missing, their addresses and the
folder. If the store ever moves, the fallback is the whole package (one download, the files taken out).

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
   ending in `;`; `Linear_Transform = ` with a trailing blank; a final newline. The numbers are the matrix of §4.6 printed with C's `%f` (no `-0.000000` met in 79 files).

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

FreeSurfer converts the input to Analyze 7.5 (`talsrcimg.hdr/.img`: unsigned 8-bit, the same voxel order as the
input's array, first index fastest; `pixdim` 1, `orient` −1, `originator` (128, 128, 134)) and then to 4dfp
(`talsrcimg.4dfp.img`: float32 little endian, **the same voxel order again**: the 4dfp array equals the input's array
value for value, ds000005-sub-01; its `.ifh` says `orientation := 2`, matrix 256³, 1 mm). The `-y` flip of
`analyzeto4dfp` and the Analyze file's own axis convention cancel: no voxel moves. So the registration sees **the
input's voxel array as stored, whatever its header says** (§8 FS-1730), with float values equal to the input's.

**The frame.** The t4 matrices act in millimetres of a frame tied to the voxel grids: the voxel `v = (v1, v2, v3)`
(0-based, the array's index order) of the source and of the atlas sits at

```
x = A v + b,   A = diag(−1, −1, 1),   b = (128, 128, −127) mm      (256³ grids of 1 mm)
```

and the t4 `T` maps atlas points to source points: `x_source = T x_atlas` (**observed**: `compute_vox2vox` on the
recorded t4, within its file's four decimals (4.7e−5), and on synthetic t4 files: a translation, rotations of 0.3 rad
about two axes and a scaling, each within 5.2e−5 of `F⁻¹ T F`). For a grid of `n1 × n2 × n3`
voxels of `d1 × d2 × d3` mm (**observed**: `compute_vox2vox` with source headers of 128³ at 2 mm, 256 × 256 × 200 at
1 mm and 176 × 240 × 256 at 1.2 mm and the identity t4):

```
A = diag(−d1, −d2, d3),   b = (d1 · n1 / 2,  d2 · n2 / 2,  −d3 · (n3 / 2 − 1))
```

i.e. `x1 = d1 (n1/2 − v1)`, `x2 = d2 (n2/2 − v2)`, `x3 = d3 (v3 − n3/2 + 1)`; the atlas (256³, 1 mm) gives the values
above. For **odd** dimensions (**observed**, `imgreg.py frame`: 255³, 175 × 241 × 257 at 1 mm, 127 × 129 × 131 at 2 mm,
exact): `x1 = d1 (⌊n1/2⌋ − v1)`, `x2 = d2 (⌊n2/2⌋ − v2)`, `x3 = d3 (v3 − ⌈n3/2⌉ + 1)`, which is the even formula
for even sizes.

The frame's origin is near the grid's centre, so the rotations and scalings the registration tries turn about the
middle of the field of view, not about the head: the result depends a little on where the head sits in the field of
view (§6.2's field-of-view band).

### 4.3 The blur (MUST)

`gauss_4dfp talsrcimg 1.1`: a 3-D Gaussian low-pass filter of the source image whose transfer function is 1/2 at the
half frequency `f_half` = 1.1 cycles/cm. The usage text documents it: "f_half is half frequency in 1/cm",
"FWHM*f_half = (2ln2/pi) = 0.4412712", so the FWHM is 0.4412712 / 1.1 cm = **4.0116 mm**, i.e. the transfer function
`H(f) = exp(-ln 2 · (f / f_half)²)` per axis (f in cycles/cm). FreeSurfer applies it in the frequency domain on a
padded grid ("image dimensions 256 256 256 padded to 288 288 288", **observed**). What it meets beyond the grid's faces
(**observed**, `borders.py`: `gauss` on random images of five grids and voxel sizes, every voxel within 5e−5 of values
up to 199; `lengths`, 145 grids without an exception):

- each axis of `n` voxels of `d` mm is a **ring** of `L` voxels, `L` the smallest of `{8, 9, 10, 12} · 2^k` that is at
  least `n + M`; the margin `M` is `2 · round(2σ / d)` voxels along the first two axes and `2 · round(4σ / d)` along
  the third, `σ = 1.7036 mm` (at 1 mm 6 and 14: 256 becomes 288, 200 becomes 256, 32 becomes 40 or 48);
- the `L − n` voxels added are **zeros** along the first two axes; along the **third axis** the last plane goes on,
  fading out, and the first plane fades in before it: with `P = ⌊(L − n) / 2⌋` and `w(m) = (1 + cos(π m / P)) / 2`, the
  plane `m` places before the first one holds `w(m)` × the first plane (`m = 1..P`), the plane `m` places after the
  last one `w(m)` × the last plane when `L − n` is even and `w(m − 1)` × it (`m = 1..P + 1`) when it is odd;
- the transfer function is taken at the ring's frequencies `j / (L d)` up to the highest the voxels hold: at 1 mm that
  is the sampled Gaussian; at 4 mm `H` is still 0.4 at the highest frequency, and the filter's kernel is its rippled
  inverse transform, going round the ring.

MUST: the Gaussian and the third axis's fading planes (a head cut by the field of view at the back or front of its
grid is blurred beside itself, not beside zeros); FREE: an FFT or a direct separable kernel. The atlas is not blurred.

### 4.4 The atlas, its mask and the intensity scale

The atlas image (§3.2) is the target as stored: not blurred, not rescaled. Stage 1 uses no mask; stages 2 to 6
use the mask (nonzero voxels).

**An atlas on another grid** (`--atlas <name>` with another size or voxel size in its `.4dfp.ifh`; **observed**,
`atlasgrid.py sampling`: images of 8 and 4 mm voxels, every printed digit of `eta` and `q`): the lattices are the same
points of the frame, now between the image's voxels (kept while inside `[0, n − 1]`). The target is sampled there
**trilinearly**; the mask is read at **one voxel**, `(⌈u1⌉, ⌊u2⌋, ⌈u3⌉)` of the 0-based position `u`. (On FreeSurfer's 1 mm grid
every lattice point is a voxel, so both rules give the voxel's value.) The mask must be on the atlas's own grid: with
the standard mask and an atlas of 32³ voxels of 8 mm, `imgreg_4dfp` prints `<atlas> <mask> mismatch` and
`talairach_avi` ends with exit status 1 and `ERROR: mpr2mni305 failed, see <log>` (`atlasgrid.py run`). With a mask on the
same grid it succeeds, and the transform is wrong (§8 FS-1736).

The intensity scale between the two images is free: every stage estimates a ratio
`q` (§4.5) and the result hardly changes when the source is rescaled (**observed**: the input × 10 + 0.5 in float32
moves the transform by 0.009 mm, the offset included; 8-bit, 16-bit and float32 copies of the same values give
byte-identical transforms).

### 4.5 The registration stages (MUST: the model; FREE: the optimiser)

The registration finds the affine `T` (the t4, §4.2's frame, target mm to source mm) that makes the blurred source
sampled at `T x` look most like the atlas at `x`, over the atlas's mask (§4.4), in six stages, each starting from the
previous one's `T` (**observed**: the t4 file after each stage, the probe's `steps`; every stage's start in the log).
What each stage does, as the logs and files show:

| Stage | Mode | Mask | Degrees of freedom | What it does (observed) |
|---|---|---|---|---|
| 1 | 4355 (`1103` hex) | none | 3 (translation) | a grid of 3 × 13 × 13 = 507 translations around the current one: x offsets −7.5, 0, 7.5 mm; y and z offsets −45 to 45 mm in steps of 7.5; each printed as `x y z <rank> <q>` (five `%10.4f`, the absolute translation; `<rank>` = `n · eta` on the 9 mm lattice, below); the t4 becomes the translation with the **largest rank** |
| 2 | 4355 | yes | 3 | the same grid, centred on stage 1's translation (ds005003-sub-RS001: stage 1 picked (0, 0, 7.5), stage 2's z rows run from −37.5 to 52.5) |
| 3 | 1283 (`503`) | yes | 6 (rigid): 3 translations (mm) and 3 rotations (degrees) | an iterated local search ("niter,ni,del,rscale" lines: del 12.0, rscale 1.2) on a 12 mm lattice |
| 4 | 3335 (`D07`) | yes | 12 (affine) | the same with 12 parameters (del 5.0, rscale 1.2) |
| 5, 6 | 2311 (`907`) | yes | 12 | the same, finer (del 5.0, rscale growing 0.4 to 0.8 within a stage); stage 6 repeats stage 5 from its end |

The parameters as the log prints them (**observed**: each stage's `parameters` rows against the t4 written):

- rigid (6): `tx ty tz` = the t4's translation column (mm), then `rx ry rz` in degrees, with the t4's 3 × 3 part the
  product of rotations about the frame's axes (ds000005-sub-01, stage 3's end: `-1.6423 -3.9022 -5.3899 -21.0670
  1.3184 -0.1557`, the t4's (2,3) element 0.359516 = −sin(−21.067°));
- affine (12): `tx ty tz`, then `100 (a11 − 1)`, `100 (a22 − 1)`, `100 (a33 − 1)`, then `100 a12`, `100 a13`,
  `100 a21`, `100 a23`, `100 a31`, `100 a32` (the t4's 3 × 3 elements as percentages; stage 4's start is stage 3's t4
  written so: `-0.0268 -6.6865 -6.7086 / 1.0807 -2.0494 -0.2717 35.9516 2.3009 -35.9364`);
- the rigid t4's 3 × 3 part (**observed**, `imgreg.py`'s `other_rot`, to 1.3e−6): `Rz(rz) · Ry(−ry) · Rx(rx)`, `Ra(θ)`
  the right-handed rotation by `θ` degrees about the frame's axis `a`.

**The similarity** (MUST; **observed exactly**: `imgreg.py`'s synthetic cases and its `model` command on ds000005-sub-01,
`results/imgreg.json`, `results/imgreg-model.json`). The sums run over a **lattice of target points**: the frame's
points (§4.2) whose three coordinates are whole multiples of **5 mm** (the first `eta,q` line of every local stage and
the affine stages 4 to 6, whose log says `del 5.0`: 18,440 points in the atlas's mask), of **12 mm** (the rigid stage
3's search and last `eta,q`, `del 12.0`: 1,334 points) or of **9 mm** (the translation grids of stages 1 and 2:
24,389 = 29³ points in the atlas's grid, 3,192 in its mask), kept where the point is a voxel of the target's grid and, with a mask, where the mask is nonzero.
For a t4 `T` each kept point `x` maps to the source position `T x` (in the source's voxels by §4.2's frame), where the
blurred source is sampled **trilinearly**; a point whose source position lies outside `[0, n − 1]` on any axis is
**left out**. Two more rules matter only where the source's field of view is smaller than the atlas's or cuts the head.
**The lattice's extent comes from the source's grid** (**observed exactly**, relay 3, `atlasgrid.py reach`: 24 grids of 20
to 178 voxels of 1 to 12 mm, odd and even; every one of 14,040 grid rows within 0.2 of the printed rank and 6e−5 of
`q`, and the 5 mm lattice's `eta,q` at two shifted t4 within the printed digits): along an axis of `n` voxels of `d` mm it
has `⌊n d / h⌋ + 1` steps of `h`, the first at `−⌊c / h⌋`, where `c` is the size of the 4dfp header's `center` along
that axis: `d ⌈n / 2⌉` for the first axis, `d (⌊n / 2⌋ + 1)` for the second and the third. (Relay 2 had it as
`round(n d / (2 h))` steps to each side, which is the same for the heads' 256³ grid.) And (`borders.py points`: all
324 profiles printed for a 32³ volume of 4 mm voxels and for the head cropped to 200 planes, to the printed four
decimals) a local search's profiles (below) keep, through a whole
iteration, only the points that are inside the source's grid **at the iteration's start** (less those a trial takes
outside). With `t` the target's value at the point (a voxel: no interpolation) and `s` the sample, over the `n`
points kept:

```
eta  = Σ t s / √(Σ t² · Σ s²)          the cosine; printed "eta,q <eta> <q>" (%.5f), the stages' cost is 1 − eta
q    = Σ t / Σ s                        the intensity ratio; the t4 file's "scale:" line
rank = n · eta                          the translation grids' fourth column (their fifth is q)
```

The mask's values do not weight (masks of 1, of 15, of 1 and 3 give the same numbers). The evidence: eleven synthetic
pairs (an image against itself, × 2, + 50, another smooth image, white noise, masks of other values, a sub-voxel
translation, a rotation of 7°, a translation taking 9 % of the points out of the source, no mask): the first `eta,q`
line equals the model to its printed digits in every case; the white-noise source singles the lattice out (the
cosine over every mask voxel is 0.943467, the program prints 0.94329, the 5 mm lattice aligned with the frame gives
0.943288, and `q` 1.003983 against the printed 1.00398); seven grid cases: all 507 rows' fourth column equal
`n · eta` within 0.04 (`n` exact on every row; float32 sums) and the fifth `q` within 5e−5. On ds000005-sub-01: both
grids' 1,014 rows (rank within 0.12 of about 10,000, `q` within 1.6e−4), each local stage's first `eta,q` at the t4
it read and its last `eta,q` at the t4 it wrote (the rigid stage's on its 12 mm lattice: 0.945740 and 13.498184
against the printed 0.94574 and 13.49819), within 1e−5 (`eta`) and 5e−5 (`q`).

**The local search** (**observed exactly**: `imgreg.py`'s `search` and `schedule` commands, `results/imgreg-search.json`,
`results/imgreg-schedule.json`; FREE to replace, but the clean room uses it: it lands where FreeSurfer lands). Each
iteration takes the parameters **one after the other** in their order; for parameter `i` with search radius `r_i`:

0. (once per iteration) the points inside the source's grid at the current transform are found; the iteration's
   profiles use these only, less the ones a trial takes outside; the `eta,q` line at the iteration's end is again over
   every point inside at the new transform;
1. the cost `C_k = 1 − eta` at seven values, the current one plus `k · r_i / 3` for `k = −3..3`, all other parameters
   at their current values (the log's 7-row table, one column per parameter: its middle row falls along the columns
   because each column starts from the previous parameters' moves);
2. the least-squares parabola through the seven costs: with `b = Σ k C_k / 28` and `c = Σ (k² − 4) C_k / 84`, its
   vertex in units of the radius is `v = −b / (2 c) / 3`;
3. if `|v| > 1/2`, or the parabola has no minimum (`c ≤ 0`): the radius grows, `r_i ← 1.15 r_i` (kept to the stage's
   end), and `v` becomes `1/2` in the direction where the parabola falls at its middle (`−b`'s sign). The log's line is
   `parameter <i> <−v> -> <−(± 1/2)> qaram <1.15^m>` (`(i3, f10.6)`, …): it prints the move's **negative**
   (**observed**: `-1.253614 -> -0.500000` moved the parameter by +3.45; of 1,380 such lines the 245 whose two numbers
   have opposite signs, some with `|v| < 1/2`, are the parabolas without a minimum);
4. the parameter moves **at once** by `v · r_i`.

The radius is `r_i = base · rscale · 1.15^m`, `m` that parameter's cuts so far in the stage, with `base` 5 mm and 5
degrees in the rigid stage, 2 mm and 6 percent in the affine ones. `rscale` is 1.2 in stages 3 and 4; in stages 5 and 6
it is `0.3 + 0.1 · niter` (0.8, 0.7, 0.6, 0.5, 0.4 for `niter` 5 to 1). `niter` counts the iterations left: a stage
starts at 5; after an iteration with `m` cuts it becomes `min(niter + m, 8) − 1`; the stage ends when it reaches 0, or
early after an iteration in which **no parameter moved by 1 % of its radius** (`max |v| < 0.01`). On all 136 logs of
this folder's probes (516 local stages, 3,360 iterations) `niter`, `rscale`, the growths and the ends follow these
rules without an exception (the largest `max |v|` of an early end 0.00988, the smallest going on 0.01008). Run from
each stage's own t4 file, the search gives ds000005-sub-01's printed parameters of every iteration within 0.0006
(rigid) and 0.023 (affine; the largest always `100 a31`, the flattest direction, where FreeSurfer's single-precision
sums show), the same cuts and the same number of iterations, and its t4 files within 1.3e−3.

**The final report** (`registration optimization eta report`; MUST in form and meaning, §5.1): `parameter search
radius` = each parameter's radius at the end; `100000*second partial in parameter space` = for each parameter the
quadratic coefficient `c` of the least-squares parabola `a + b u + c u²` through the seven costs at `u = k · r / 3`
(`u` in the parameter's units: mm, degrees, percent), × 100,000, printed as a whole number (`F10.0`). With the seven
costs `C_k`: `c = Σ_k (k² − 4) C_k / (84 (r / 3)²)` (**observed**: the model's profiles at ds000005-sub-01's final t4
give `76 73 36 6 12 9 10 11 8 8 2 4` against the logged `75 73 35 6 12 8 10 11 7 8 2 4`, the differences from the t4
file's six decimals). The last stage's twelve are what recon-all's QA reads (§5.1).

**MUST**: the model (the images of §4.2 to §4.4, the similarity, the sequence translation grid → rigid → affine with
the translation grids' extents) — a different similarity or a different start would move the optimum by more than
§6 allows. **FREE**: the local optimiser (FreeSurfer's iterated parameter-wise search above, or Gauss-Newton, or
Powell's method), its stopping rules and the sampling it uses on the way, as long as the result is within §6. (Relay 2
read stage 3's last `eta`, 0.94574, against its t4's 0.94437 on the 5 mm lattice as a defect, FS-1735, and withdrew
it: the rigid stage prints it on its own 12 mm lattice, where the t4 gives 0.945740. The ID is retired.)

### 4.6 From the t4 to the `.xfm` (MUST)

Three matrices (**observed**: the trace's commands; the probe's `analyse` recomputes FreeSurfer's files from them):

1. **The voxel map** `V` (`compute_vox2vox`): target voxel → source voxel (0-based, both in their arrays' index
   order), from the final t4 `T` and §4.2's frame: `V = F⁻¹ · T · F`, `F` = the 4 × 4 matrix of `x = A v + b`.
   It is written (§3.4 item 2) with its 3 × 3 part to six decimals and its translation to four.
2. **The `.xfm`** (`avi2talxfm <invol> mni305.cor.mgz <voxel map> <outxfm>`): `X = S_t · V⁻¹ · S_i⁻¹`, with `S_i` the
   input's vox2ras (FreeSurfer's `mri_info --vox2ras`, the scanner coordinates of the voxel centres) and `S_t`
   `mni305.cor.mgz`'s vox2ras (256³ voxels of 1 mm, conformed, centred at the origin; the clean room holds these
   constants, which the recorded `.lta` files show, and does not read the file): input scanner mm → input voxel → atlas voxel → MNI305 mm. FreeSurfer computes it from
   the voxel map as written (six and four decimals: about 1e−4 mm at the brain's edge), the clean room from its own `V`
   (FREE: the difference is far below §6's limits). **Observed**: FreeSurfer's `.xfm` equals `S_t · V⁻¹ · S_i⁻¹` from the written voxel map to 6.4e−6
   (its six printed decimals).
3. **The `.lta`** (§3.4 item 3): the same transform in FreeSurfer's LTA form.

So the atlas's voxel grid **is** `mni305.cor.mgz`'s (index for index): MNI305 coordinates of an atlas voxel `u` are
`S_t u`. The header of the input enters only through `S_i` at the end: moving the input's header moves the
`.xfm` exactly with it (§2.2: 0.000 mm for a 30 mm shift, 0.001 mm for a 15° rotation; MUST).

### 4.7 Threads, determinism and time (**observed**)

- **Determinism**: two runs on the same input give byte-identical `talairach.auto.xfm`, `.lta` and voxel map on all six
  heads; the runs of 2026-12-22 equal the recordings of 2026-11-12 byte for byte (the probe's `heads --repeat 2`,
  `spread`'s `recorded_input_run_equals_recording`).
- **Threads**: the 4dfp programs link no thread library (`ldd`: `libm`, `libgcc_s`, `libquadmath`, `libc`); the step
  is single-threaded whatever `OMP_NUM_THREADS` says. The clean room may use threads (FREE) with one answer for any
  thread count (rule 5).
- **Time per head** (the recordings' `@#@FSTIME` lines, classic stream at one thread, 2026-11-12): elapsed 14.81 to
  16.65 s, user 7.71 to 9.54 s, system 1.02 to 1.10 s, largest resident set 249 MiB (ds000005-sub-01 14.81 / 7.71 /
  1.08; ds000228-sub-pixar008 16.65 / 9.54 / 1.06; ds002422-sub-02 15.08 / 8.06 / 1.02; ds004173-sub-603309 14.86 /
  7.76 / 1.03; ds005003-sub-RS001 15.27 / 8.15 / 1.10; ds005454-sub-16 15.21 / 8.18 / 1.03). Of the elapsed time, 6 s
  are FreeSurfer's script sleeping one second before each of the six registration stages (`sleep 1`, the trace). The
  probe's runs of 2026-12-22 took 18 to 65 s elapsed, 12 to 25 s of CPU, with eight other agents on the machine:
  timings for the speed comparison are made in turns, as §7 says. Per stage (the probe's `steps`, ds000005-sub-01,
  loaded machine): conversion 2.0 s, 4dfp 0.3 s, blur 3.9 s, stages 1 to 6: 3.1, 1.9, 1.2, 5.2, 3.2, 3.0 s, the voxel
  map and the `.xfm` 0.1 s.

## 5. Messages and the log

Standard output: §2.2. The log (`<folder>/talairach_avi.log`, or `--log`) is a text file of about 1,700 lines on the
recorded heads (**observed**), created empty first (`touch`), then:

1. **MUST** (its first lines, as FreeSurfer's scripts start every log):

   ```
   <current folder, absolute>
   <the program's absolute path>
   <the arguments as given>
   talairach_avi 8.2.0
   <uname -a>
   <date>
   ```

2. **SHOULD** (FREE in content, kept in form so a reader finds the same landmarks): one block per program of §4.1,
   each an empty line, a line of 69 `-`, the command line, a line of 69 `-`, an empty line and the program's
   messages; among them `mri_convert <invol> talsrcimg.img ` (trailing blank), `mpr2mni305 talsrcimg`, `<date>`,
   `<path>/mpr2mni305 talsrcimg`, `mpr2mni305 8.2.0`, `target=711-2C_as_mni_average_305`, and for each stage `image
   alignment mode <m> decimal <hex> hex`, its `parameters` rows and `eta,q <eta> <q>` lines; after the stages
   `start time <date>`, `end<TAB><TAB>time <date>`, an empty line, `mpr2mni305 success`, an empty line,
   `avi2talxfm <invol> <mni305.cor.mgz> <voxel map> <outxfm>`, `avi2talxfm done`, the `mv -f` line of §2.2, the
   `lta_convert` block (its command and messages, §3.4 item 3). The clean room writes its own stages' lines in the
   same forms (§4.5); the 4dfp programs' other messages (headers read, the translation grids' 507 lines) are FREE.

3. **MUST** (read by recon-all's QA, §5.1): the final registration report, the **last** block

   ```
   registration optimization eta report
   parameter search radius
   <six numbers %10.4f>
   <six numbers %10.4f>
   100000*second partial in parameter space
   <six whole numbers, each in 10 characters ending in a point>
   <six whole numbers, likewise>
   ```

   (ds000005-sub-01's last block: `75. 73. 35. 6. 12. 8.` / `10. 11. 7. 8. 2. 4.`; each number right-aligned in 10
   characters with its point, `       75.`, Fortran's `F10.0`.)

4. **MUST** (its end): two lines holding one blank each, `Started at <date>`, `Ended   at <date>`, `talairach_avi
   done`.

### 5.1 What recon-all's QA reads from the log (**observed**, the probe's `qa`)

recon-all runs `awk -f $FREESURFER_HOME/bin/extract_talairach_avi_QA.awk <log>` (its output is
`talairach_avi_QA.log`) and `tal_QC_AZS <log>`; both were run on ds000005-sub-01's log and on cut-down copies, in the
`C` locale:

| Log given | the awk prints | `tal_QC_AZS` prints |
|---|---|---|
| the whole log | `75   73   35    6   12    8   10   11    7    8    2    4   0.97565`, `TalAviQA:    0.97565` | `logfile=talairach_avi.log`, `eta = 0.97565  atlas_transform_error = 7.3699` |
| the last report block only | the same twelve numbers, `0.00000` | `eta = 0.00000  atlas_transform_error = 7.3699` |
| the first (stage 3's) block only | its six numbers and six zeros, `0.00000` | `atlas_transform_error = 30.6579` |
| both blocks | the last block's numbers | `atlas_transform_error = 7.3699` |
| the last block's numbers doubled | the doubled numbers | `atlas_transform_error = -38.6051` |
| an empty log | twelve zeros, `0.00000` | `atlas_transform_error = 53.3449` |

So the QA reads **the twelve numbers of the last `100000*second partial in parameter space` block** (the two lines
after its last header line) and **the `eta` of the last `eta,q` line**, and `tal_QC_AZS` turns the twelve into an
`atlas_transform_error` score of its own. **MUST**: the clean room's log carries both, computed as FreeSurfer's are
(§4.5, exact: the least-squares parabola's quadratic coefficient of `1 − eta` along each of the twelve affine
parameters over ± its final search radius, 0.8 mm and 2.4 %, × 100,000, whole numbers; and `eta` itself), so the
QA's numbers keep their meaning; they are reported, not judged (§6.3 item 9). In
the recordings' `es_ES` locale the same log gives `TalAviQA: 0,00000` and an empty `z-score:` (§8 FS-1734).

## 6. The judging rule (**DECIDED** by the orchestrator, 2026-12-22, as proposed)

The clean room is written from behaviour (§4), not from FreeSurfer's code: its transform will not equal FreeSurfer's
bit for bit. It is judged on what the step produces, against FreeSurfer's run **on the same input**, by PLAN.md's
rule (G4, §11.3): within FreeSurfer's own variability, with §11.3's registration row as the floor. Relay 1 proposed
the rule before any implementation (the brief's stage 2); **the orchestrator decided it on 2026-12-22 as proposed**
(and tells the user). It never changes after a result.

### 6.1 The measures

For a transform `C` (the candidate's `.xfm`) against FreeSurfer's `F` on the same input, both from the head's scanner
mm to MNI305 mm (the probe's `measures`):

- **displacement in the brain**: `|C p − F p|` in MNI305 mm for `p` every nonzero voxel of the head's recorded
  `brainmask.mgz` (1.28 to 2.41 million voxels; their scanner coordinates, moved alike when the input was moved): the
  **mean**, the **95th percentile** and the largest;
- **eTIV**: `|det L_F / det L_C − 1|` (recon-all's eTIV is `1948106 / det L`, §1): the relative change of the
  head's estimated intracranial volume;
- **recon-all's failure check**: `talairach_afd -T 0.005 -xfm <C>`: its verdict (OK or not) and its `p`;
- **the forms**: §3.4's files (their text forms), §2.2's messages and exit statuses, §5's log (its MUST lines);
- **the QA numbers** (§5.1): the twelve curvatures and `eta` the clean room's log gives, and `tal_QC_AZS`'s
  `atlas_transform_error` from them, beside FreeSurfer's.

### 6.2 FreeSurfer's spread, measured (**observed**, the probe's `heads` and `spread`, 2026-12-22)

FreeSurfer is deterministic (§4.7): its variability is measured on realisations of the input that should not change
the result, each run against its run on the head's recorded input (six realisations per band per head, 108 runs):

- **input band** (`p1`..`p6`, seeds 1 to 6): every nonzero voxel of `orig_nu.mgz` moved by +1 or −1 with probability
  1/8 each (the mri_ca_register trial's design);
- **header band** (`m1`..`m6`): the header moved by a rigid motion (rotations up to ±3° about each axis, ±3 mm),
  voxels unchanged: the transform should follow the head exactly;
- **field-of-view band** (`s1`..`s6`): the voxels shifted by −8 to 8 whole voxels per axis inside the same grid
  (zero filled; the header compensating, so the head stays in the same place): the same head seen through a shifted
  field of view.

Per head, the band's average over its six runs (mean / 95th percentile, mm), its largest single displacement and its
largest eTIV change:

| Head | input | header | field of view | largest displacement, any band | largest eTIV change | v8 vs classic (another method) |
|---|---|---|---|---|---|---|
| ds000005-sub-01 | 0.0122 / 0.0240 | 0.0012 / 0.0016 | 0.0072 / 0.0121 | 0.0565 | 0.0144 % | 4.54 / 7.41 mm, eTIV +19.2 % |
| ds000228-sub-pixar008 | 0.0079 / 0.0133 | 0.0012 / 0.0015 | 0.0078 / 0.0134 | 0.0254 | 0.0248 % | 2.20 / 3.24, +3.5 % |
| ds002422-sub-02 | 0.0075 / 0.0137 | 0.0010 / 0.0014 | 0.0060 / 0.0097 | 0.0239 | 0.0203 % | 3.16 / 5.39, −5.0 % |
| ds004173-sub-603309 | 0.0075 / 0.0133 | 0.0012 / 0.0015 | 0.0064 / 0.0112 | 0.0248 | 0.0121 % | 2.18 / 3.85, +6.9 % |
| ds005003-sub-RS001 | 0.0072 / 0.0145 | 0.0011 / 0.0014 | 0.0070 / 0.0140 | 0.0273 | 0.0098 % | 2.28 / 3.83, +2.1 % |
| ds005454-sub-16 | 0.0102 / 0.0209 | 0.0015 / 0.0021 | 0.0055 / 0.0119 | 0.0318 | 0.0112 % | 3.34 / 6.04, +6.8 % |

The mri_ca_register trial's rule B on these bands (average + `t(0.95, 5) × √(1/6 + 1/7) × sd` = average + 1.1210 ×
sd) gives at most **0.0178 mm** (mean) and **0.0369 mm** (95th percentile), ds000005-sub-01's input band. Every one of
the 114 transforms (the bands and the recorded runs) passes `talairach_afd` (`p` 0.36 to 0.79; the v8 stream's
transforms too, 0.42 to 0.75). The input's grid itself matters more (§2.2): 2 mm voxels move the transform 0.129 mm,
a crop to 200 slices 0.353 mm, the RAS voxel order mirrors it (§8 FS-1730).

So FreeSurfer's own variability is **16 to 50 times smaller** than PLAN.md's registration row (0.2 / 0.5 mm) and
**200 to 400 times smaller** than the difference between FreeSurfer's two streams. A program written from behaviour (its
own interpolation, sampling of the mask, optimiser and stopping rules: §4.5's FREE parts) cannot be expected to land
within 0.02 mm of FreeSurfer's optimum; the floor decides.

### 6.3 The rule (**DECIDED**, the orchestrator, 2026-12-22)

1. **The runs**: on each of the six recorded heads, seven: the recorded `orig_nu.mgz` and the input band's `p1`..`p6`
   (the same files FreeSurfer's band ran on: the probe makes them from the seeds), with recon-all's arguments (§1), at
   one thread. Each run is compared with **FreeSurfer's run on the same input** (§6.2's band runs; FreeSurfer is
   deterministic, so no other reference is needed). Seven runs as the mri_ca_register trial has, so a verdict does
   not rest on one optimum.
2. **The statistic**: per head, the mean over the seven runs of the mean displacement in the brain, of the 95th
   percentile displacement and of the eTIV change.
3. **The limits** (per head): displacement **0.2 mm** (mean) and **0.5 mm** (95th percentile): PLAN.md §11.3's
   registration row, which is wider than FreeSurfer's band (§6.2's rule B, at most 0.018 / 0.037 mm) on every head;
   eTIV **0.5 %** (§6.5 item 2: no row of §11.3 covers it).
4. **Every run on its own**: the 95th-percentile displacement at most **1.0 mm** and the eTIV change at most **1 %**
   (twice the limits: one run may land at another optimum, but not far); a positive determinant (never a mirror);
   `talairach_afd`'s verdict the same as FreeSurfer's (OK on all 42 inputs); the outputs' forms (§3.4) exact; the
   log's MUST lines present (§5).
5. **The first steps** (they catch a wrong model early, as the mri_ca_register trial's first-steps check does): the
   clean room's blurred image (§4.3) against `gauss_4dfp`'s on each head's recorded input, at least 16 voxels from the
   grid's faces: largest difference at most 1e−4 of the image's largest value; its voxel map from FreeSurfer's final
   t4 (§4.6) against `compute_vox2vox`'s: within 1e−4; its frame (§4.2) for the grids of §2.2 and the probe's
   `analyse` exactly.
6. **The header and the voxel order**: on each head the six header-band inputs (`m1`..`m6`) give the recorded
   input's transform moved alike (displacement at most 0.01 mm: §4.6's MUST); the same input in RAS voxel order
   gives the conformed input's transform within 0.01 mm (§8 FS-1730's correction) and, with `reproduce`, FreeSurfer's
   mirrored one within the limits of item 3.
7. **Threads** (rule 5): byte-identical outputs at 1, 2, 3 and 8 threads on one head.
8. **The verdict**: the trial passes when every head passes items 3 and 4 and items 5 to 7 hold. No head may fail:
   FreeSurfer's spread is so far inside the limits that the chance argument of the mri_ca_register trial (a program
   exactly as good as FreeSurfer failing a head by chance) does not arise here.
9. **Reported, not judged**: the QA numbers (§5.1; their definition exact since relay 2, §4.5) beside FreeSurfer's, the
   largest displacement, the `talairach_afd` `p`, and the time at 1, 4 and 8 threads beside FreeSurfer's (§7).

### 6.4 The tool and the trial

`validation/investigations/freesurfer-cleanroom-talairach/probe.py` measures FreeSurfer (its README);
`candidate.py` runs the clean room (`crates/larmorx-fs-classic`, through the program in `candidate/`) on the same inputs
and prints §6.1's measures, §6.3's items and the verdict (`trial`), the cases of §2.2 (`cases`) and the time (`time`);
FreeSurfer's runs are in the oracle-output cache and its blurred images and last t4 files made once (`reference`).

**The trial of relay 2 (2026-12-22): PASS on all six heads** (`results/candidate.json`; the seven runs' means):

| Head | displacement, mean / 95th percentile (mm) | eTIV | largest displacement (mm) | header band, largest (mm) |
|---|---|---|---|---|
| ds000005-sub-01 | 0.0085 / 0.0162 | 0.0041 % | 0.0401 | 0.0002 |
| ds000228-sub-pixar008 | 0.0068 / 0.0131 | 0.0074 % | 0.0246 | 0.0002 |
| ds002422-sub-02 | 0.0055 / 0.0092 | 0.0045 % | 0.0151 | 0.0002 |
| ds004173-sub-603309 | 0.0059 / 0.0107 | 0.0032 % | 0.0170 | 0.0001 |
| ds005003-sub-RS001 | 0.0043 / 0.0081 | 0.0054 % | 0.0168 | 0.0001 |
| ds005454-sub-16 | 0.0068 / 0.0132 | 0.0043 % | 0.0200 | 0.0002 |

So the clean room differs from FreeSurfer less than FreeSurfer's own input band does (§6.2), 20 times and more inside
the decided limits. Item 5: the blur within 1.3e−6 of the largest value, the voxel map within 5.9e−5. Item 6: the RAS
voxel order gives the conformed input's transform within 1e−5 mm and, reproduced, FreeSurfer's mirrored one within
0.006 mm. Item 7: the same bytes at 1, 2, 3 and 8 threads. The QA's twelve numbers are within 1 of FreeSurfer's. All 26
cases of §2.2 behave as FreeSurfer's but for §8's corrections.

### 6.5 What the orchestrator decided (2026-12-22)

1. The floor in place of FreeSurfer's band: PLAN.md §11.3's row says "≤ 0.2 / 0.5 mm, or within band", so the rules
   settle it; applied as the mri_ca_register trial did (where its band was wider, the band ruled). **As proposed.**
2. **The eTIV limit** (no §11.3 row): 0.5 % on the seven-run mean and 1 % per run. **As proposed.** For scale: a
   uniform scaling that moves the brain's voxels 0.2 mm on average changes eTIV by 0.72 to 1.04 % on these heads, a
   translation of 0.2 mm not at all (relay 2, `downstream.py uchar`, `results/uchar.json`); so 0.5 % is the binding
   limit where the difference is a scaling. FreeSurfer's own spread is 0.025 % at most, its v8 stream 2 to 19 % away.
   **recon-all's next consumer does not see a floor-sized change** (**observed**, relay 2): `mri_make_uchar` (the nu
   step's intensity mapping from statistics near the Talairach origin) run on each head's `orig_nu.mgz` with the
   recorded transform and with eight copies moved by the floor (0.2 mm translations along ± x, y, z; uniform scalings
   of ± 0.2 mm mean about the brain's centre) gives the same mapping line and **byte-identical voxels** on all six
   heads (48 runs).
3. The QA numbers (§5.1): **reported, not judged** (item 9 of §6.3). Their definition is exact since relay 2 (§4.5),
   so the clean room's numbers carry the same meaning as FreeSurfer's.

## 7. The speed plan

FreeSurfer's step is single-threaded: about 15 s per head, 9 s of it computing and 6 s sleeping (§4.7). The clean
room's target (the porting guide's "Clean-room originals: the same behaviour, built for speed"; the user, 2026-12-10:
a clean room considerably faster than FreeSurfer): **under 1 s per head at 8 threads and under 3 s at 1 thread**, its
result within §6's rule. Where FreeSurfer spends its time and what the clean room may do instead (FREE):

- the conversions (§4.2): FreeSurfer writes the volume three times (Analyze, 4dfp, the blurred 4dfp: 150 MB) and the
  registration reads the atlas and mask (128 MB of float32) six times; the clean room reads the input once and the
  atlas once per process (kept in memory, or a compact copy cached beside the fetched atlas);
- the blur (§4.3): separable, so three 1-D passes (FFT or a direct kernel of about ±3 FWHM, 25 taps) on the 256³ grid,
  threaded by lines;
- the stages (§4.5): the cost is a sum over a lattice of 1,334 to 24,389 points, each a trilinear sample of the blurred
  source; a head needs about 1,000 grid positions and 2,300 line-search positions, some 60 million samples in all. The
  grid searches parallelise over positions and the line searches over the seven values, each value's sum taken in one
  fixed order (rule 5: one answer at any thread count);
- no sleeping.

Timings follow the porting guide: FreeSurfer and the clean room in turns on the same head, at 1, 4 and 8 threads
(FreeSurfer's at any count is its 1-thread time), medians of five, naming what else ran.

### 7.1 The clean room's time (relay 2, 2026-12-22)

ds000005-sub-01, both programs in turns, medians of five (`candidate.py time`, `results/candidate-time.json`; eight
other agents' jobs on the machine, load 25 to 30 of 32 threads):

| Program | Elapsed | CPU |
|---|---|---|
| FreeSurfer (`talairach_avi`; one thread at any setting, six seconds of it asleep) | 17.76 s | 11.70 s |
| the clean room, 1 thread | 1.07 s | 1.04 s |
| the clean room, 4 threads | 0.51 s | 1.10 s |
| the clean room, 8 threads | 0.29 s | 1.13 s |

At one thread the clean room is 17 times faster by the clock and 11 times by the processor's time; its peak memory is
135 MB (FreeSurfer 249 MiB). A quiet machine's figures: when the speed comparison is made for the site.

## 8. Defects of the original (rules A to D; IDs FS-1730 to FS-1749)

Decided by CLAUDE.md's rules A to D, each with a `reproduce` switch where FreeSurfer's behaviour is deterministic
(`--upstream-defects reproduce`); proposed rows for the register (the orchestrator integrates them):

| ID | Behaviour (**observed**) | Rule | The clean room |
|---|---|---|---|
| FS-1730 | An input stored in another voxel order than FreeSurfer's conformed one (the same head in the same place, e.g. RAS order) gives a **mirrored, wrong** transform with exit status 0 and no warning (§2.2: 61.2 mm from the conformed input's; first row `-1.0999 0.0027 -0.0085 -2.1887`): the registration takes the voxel array as if its axes were the conformed ones (§4.2) and only the final `.xfm` uses the header. recon-all always passes a conformed volume, so its runs are not affected. | A (the input makes sense, the result is wrong) | registers the volume in the conformed axis order: the header's directions decide which array axis is which (the nearest signed permutation, as FreeSurfer's conforming picks the closest orientation; a permutation and flips of the voxels, no resampling; an oblique header's remainder stays in `S_i`, §4.6), so the transform follows the head whatever the storage order; `reproduce`: the array as stored |
| FS-1731 | An unreadable input (a text file named `.mgz`) ends with exit status 1 and **nothing on standard output**; the reason is only in the log (`error: Cannot allocate memory`, `ERROR: converting to Analyze`) | A | prints `ERROR: converting to Analyze` with the reader's message on standard output too, exit 1; `reproduce`: the log only |
| FS-1732 | A run that fails in the registration (an all-zero input: `imgrege: no voxels in register`) leaves its 13 intermediate files (Analyze, 4dfp images, the t4) in the current folder | A | writes no intermediate file in the current folder in any case; no `reproduce` switch: FreeSurfer's leftovers are its own intermediate formats, which the clean room never makes (the failure itself, exit 1 and its message, is kept) |
| FS-1733 | A 32³ volume of random bytes gives exit status 0 and a meaningless transform without a warning (§2.2) | C (recon-all's next step, `talairach_afd`, is the designed check of a transform: §6.1's downstream verdict) | the same: no check of its own beyond §2.2's errors |
| FS-1734 | In a locale with a decimal comma (the recordings' `es_ES`), recon-all's QA of the log prints `TalAviQA: 0,00000` and an empty `z-score:` (`talairach_avi_QA.log`: `... 4 0,00000`), where the `C` locale gives `TalAviQA: 0.97565` and `eta = 0.97565  atlas_transform_error = 7.3699` (§5.1): the QA reads the log's numbers through the locale | A (the QA's numbers are wrong) | not this program's: recon-all's QA step (`extract_talairach_avi_QA.awk`, `tal_QC_AZS`). The clean room's log is the same in every locale (numbers always with a point). For a clean room of the QA step, when one is made: read the numbers in the `C` locale; `reproduce`: the locale's |

| FS-1736 | `--atlas` with an atlas (and a mask) on another grid than MNI305's 256³ voxels of 1 mm ends with exit status 0 and a transform **scaled and shifted by the grids' ratio**: `avi2talxfm` takes the atlas's voxels as `mni305.cor.mgz`'s (a 32³ atlas of 8 mm: the first row `0.118960 0.001563 -0.002433 111.159218`, one eighth of the head's size). The default atlas and `711-2B_as_mni_average_305` are on MNI305's grid, so recon-all's runs are not affected. | A (the input makes sense, the result is wrong) | the transform to MNI305 through the atlas's own grid, a conformed volume centred at the origin as `mni305.cor.mgz` is; `reproduce`: FreeSurfer's |
| FS-1737 | A volume of 32-bit integers or of unsigned 16-bit integers ends with exit status 1, `ERROR: mpr2mni305 failed, see <log>`; the log: `analyzeto4dfp: unrecognized data type talsrcimg.hdr`. The same head as 8-bit, signed 16-bit or float voxels is registered. | A (the input makes sense) | registered like any other; `reproduce`: FreeSurfer's message, log lines and status |
| FS-1738 | `--xfm` with the transform in the current folder (`t.xfm`, `./t.xfm`): no voxel map is left and no `mv -f` line is printed, in the log or on standard output: the map is made in the current folder and deleted there with the intermediate files | A (a file the program leaves everywhere else is lost) | the voxel map left beside the transform; no `mv -f` line in either mode; `reproduce`: no map |
| FS-1739 | A blank in the value of `--i`, `--xfm` or `--log` ends the run with **exit status 0**, `set: Variable name must contain alphanumeric characters.` on standard error and nothing made; a pattern is matched against the files (`set: No match.`, status 1) | A | the names as given; `reproduce`: that line and status 0 when what follows a blank is more than a plain word; the other forms (a plain word after a blank, patterns) are not reproduced, and noted |

Found by random testing (2026-12-22, relay 4; `validation/src/larmorx_validation/difftest/tools/freesurfer_talairach.py`):
FS-1737 to FS-1739. A blank in the current folder's own path ends FreeSurfer's run after the registration
(`if: Expression Syntax.`, status 1, its intermediate files left): the clean room runs there as anywhere, without a
notice. When the log's or the transform's folder cannot be made or written both end with status 1; the messages are each
program's own (FreeSurfer's: `mkdir`'s and `touch`'s).

(FS-1735, relay 2's, was withdrawn: a misreading; the ID is retired.)

Not defects (rule C, kept and documented): the result depends on where the head sits in the field of view (§6.2's
field-of-view band: at most 0.008 mm on average; cropping the grid to 200 slices moved it 0.353 mm, §2.2), because the registration works in the voxel grid with its frame tied to the grid
(§4.2); the six one-second sleeps (§4.7: no result depends on them; the clean room does not sleep).

## 9. Open items

Relay 2 closed the behaviour's open items: `eta`, `q`, the lattices, the mask's values and the translation grids'
rank (§4.5), the local search and its schedule and the QA curvatures (§4.5, §5.1), odd grid sizes in the frame (§4.2), the
downstream effect of a floor-sized change (§6.5), the atlases' download location (§3.2). What remains belongs to the
clean room itself:

1. (Done, relay 2.) The clean room's own checks (§6.3 items 5 to 7): its blur against `gauss_4dfp`'s (every voxel, the
   faces included, within 1.3e−6 of the largest value), its similarity against `imgreg.py model`'s numbers (the same lattice and sampling: equal to float precision), its
   search against the logs' printed parameters,
   its voxel map against `compute_vox2vox`'s.
2. (Done, relay 3.) The program is `larmorx freesurfer talairach_avi` and `lx.freesurfer.talairach_avi`, with the
   atlases' download at the first use (§3.2).
