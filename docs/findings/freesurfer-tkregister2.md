# FreeSurfer 8.2.0's `tkregister2_cmdl`: findings of the replica (queue items 3.5-26 and 3.5-27)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer's source: `tkregister2/tkregister2.cpp`, under the
FreeSurfer/CorTechs agreement; the behaviour is `specs/tkregister2_cmdl.md`). Track C, relay 80, 2026-12-23. The replica:
`crates-nc/larmorx-nc-tkregister2`, a program of its own (P-11); the probe: `validation/probes/fs-tkregister2/`.

## 1. What the official program is

- `tkregister2/CMakeLists.txt` compiles the file with `NO_GUI`, so `HAVE_TCL_TK_GL` is undefined and the file-scope `int noedit = 1;
  // true by default, if without gui` holds. `check_options` then sets `LoadVol = 0`, and `Register` ends with `if (noedit) {
  write_reg(regfname); exit(0); }`: every line after it (the surfaces, the drawing, the event loop) is unreachable. Of the file's 5,392
  lines about 1,100 (texts apart) are reached.
- With `LoadVol` 0 both volumes are read by `MRIreadHeader`, twice each (`mritmp` to see that they read, then `targ_vol`, `mov_vol`), the
  target a third time when it is not conformed (`targ_vol0`). So a reader's message appears two or three times. For a compressed volume
  each time inflates the whole file (the tags stand behind the voxels), which is nearly all the program's time: the port reads each
  file once and prints its messages again where the original reads it again.
- `MatrixPrint` ends with `fflush`: what a crash keeps of the standard output ends with the last matrix printed (measured: the
  `--det` crash keeps the registration matrix and loses the determinant's line).
- It does not call `FSinit`, but the volumes' readers call the licence check, so the rule on diagnostic levels holds here too.
- One thread. Time: about a tenth of a second (§4); `--gca` and `--gca-skull` read the atlas whole, twice (its header is read by
  `GCAread`).

## 2. `C` (the file's `Mtc`), and what it hides

A target that `MRIisConformant` refuses is replaced by a header of 256^3 voxels of 1 mm (`mritmp`) and the registration kept on that grid
until `write_reg` multiplies it by `Mtc = Ttargcor inv(Dtargcor) Dtarg inv(Ttarg)`. The branches for the headers (`MRItkRegMtx(targ_vol, ...)`
on the new grid) and for FSL's matrix and the file's (`RegMat = RegMat invMtc`) are consistent with it. Two are not:

- **FS-1773** (`--int`): `RegMat = MatrixMultiply(Int2MovRegMat, IntRegMat, NULL)` is a matrix from the target's own coordinates and
  is not multiplied by `invMtc`; `write_reg` then multiplies it by `Mtc`. `Mtc` is the identity (but for rounding) for every volume
  in the coronal orientation, `orig.mgz` of any resolution included (`bbregister`'s intermediate volume is right there), and a turn
  for any other target (measured on the probe's targets that are not coronal: the corners of a 160 mm cube up to 226 mm away).
- **FS-1774** (`--vox2vox`): `MRItkRegMtxFromVox2Vox(targ_vol, mov_vol, Vox2Vox)` with the new grid as its reference: `Vox2Vox` is taken from
  that grid's indices, where the help says "maps target indices". Wrong for every target that is not conformed, coronal ones included
  (`verify_fix.py`).

Rule A for both. Where FreeSurfer's matrix is right (the same within 0.001) its own bits are kept, so the correction never moves a
last digit.

## 3. The other defects

- **FS-2023** (relay 84): the program ends where `FREESURFER_HOME` is not set, although only `--fstal`, `--gca-skull` (its fallback atlas) and the colour table
  of `--aseg`, `--seg` ... (read, never used without the window) come from there. By default the first two name the file they need; every other call runs.
- **FS-1770** (`Register`, `parse_commandline`): `subjectsdir = getenv("SUBJECTS_DIR")` (and `exit(1)` when it is not set) before the options
  are read; `--sd` calls `setenv` only, and every later `if (subjectsdir == NULL) subjectsdir = getenv(...)` finds it set. The file's
  own message says "Use setenv or -sd". Rule A. (The other programs of FreeSurfer read `--sd` this way too, but then read the variable
  again.)
- **FS-1771**: the `if(Mrot)` and `if(Mtrans)` blocks come right after `read_reg` and `--identity`; with any other source `RegMat` is still
  `NULL`: `MatrixPrint: mat = NULL!`, then `MatrixMultiply: m2 is null` ends the program (status 252); with `--identity` and another source the identity is turned and then replaced, without a word. Rule A: applied when the registration
  exists, before it is printed. For the talairach mode this turns the `.xfm`'s matrix itself.
- **FS-1772** (`write_reg` and its helpers): each prints its message and returns; `exit(0)` follows. Rule A (as FS-1396, FS-1488).
- **FS-1775**: `targ_vol0 = MRIreadHeader(targ_vol_path, ...)` for a target that is not conformed forgets `MRIorientationStringToDircos`.
  `Mtc` was made with it, so the registration is right; `getVolGeom(targ_vol0, ...)` (the arrays' destination), `MRItkReg2Native` and
  the FreeView matrix are not. Rule A.
- **FS-1776**: in the talairach mode `RegMat` is `talairach.xfm`'s matrix times `Mcras0`. For a coronal target with its centre at 0 and an atlas
  like `mni305.cor.mgz` (coronal, centred at 0) `K` and `T` are equal, so the matrix is the tkregister one: `reg-mni305.2mm`'s
  `--fstal --reg` is right, bit for bit kept. The geometry is not (`targ_vol->c_r = 0`: `--ltaout`'s destination, `--xfmout`, `--freeview`), nor the
  matrix for another target or atlas or with `--no-zero-cras`. `--talxfmname` sets the mode without `ZeroCRAS`: its other outputs are
  wrong whenever the target's centre is not 0. Rule A.
- **FS-1777** (`--gca-skull`): `ltaoutfname = strcpyalloc(tmpstr)`, the subject's own transform, meant for "save" in the window; this build writes at
  once. `XFM` is the transform's inverse (atlas to subject, the movable is the atlas), and `write_lta` writes movable to target: the file
  then maps the atlas to the subject, where `mri_em_register` had written the subject to the atlas, and every later reader takes it the
  wrong way. No backup. Rule A: the direction kept (the numbers go through the tkregister form and back: 1e-5).
- **FS-1778**: `RB_all_withskull_2008-03-26.gca` is not in 8.2.0's `average/`. The recordings' transforms name the atlas by its path in the
  container they were made in, so the fallback is reached whenever a subject moves to another installation. Rule A.
- **FS-1779** (`--conf-targ`): `MRIconform` is inside `if(LoadVol)`. Rule A: the conformed geometry (`MRIconformedTemplate`, 256, 1 mm).
- **FS-1780**: `XFM = MatrixInverse(XFM, XFM)` gives `NULL` for a matrix without an inverse, and `MRItkRegMtx(targ, mov, NULL)` means "no matrix":
  the headers' registration, status 0. Rule B (an error).
- **FS-1781**: `sscanf(pargv[0], ...)` for `--size` without the test every other option has (`pargv[0]` is `argv`'s end, a null pointer);
  `fp = fopen(DetFile, "w"); fprintf(fp, ...)`; the same for the touch file. Status 139.
- **FS-1782**: `char subjectid[1000]`, `targ_vol_path[1000]`, `tmpstr[2000]`, `touchfile[1000]`, `calloc`'s 2,000 and 1,000 bytes of `mov_vol_id` and
  `ctabfile`: the official build is fortified (status 134). `memmove(targ_vol_path, targ_vol_id, strlen(targ_vol_id))` copies no end: a
  name of exactly 1,000 bytes fills the buffer and what lies behind it is read as part of the name (measured: a few bytes of
  garbage in the message). The three `snprintf` calls say `Register: Truncation on line 567`, `571`, `612`, `618`.
- **FS-1783** (`make_backup`): `sprintf(command, "cp %s %s~", fname, fname); system(command);`. Measured with names holding a blank, `;`, `$`, `'`, `&`,
  `(`: `cp`'s or `sh`'s message, no backup; `a;b.dat` also runs `b.dat` as a command. The port never runs a shell.
- **FS-1784**: `IDnameFromStem` gives `NULL`; `--fsl-targ` then calls `exit(1)`; `--feat` leaves `targ_vol_id` `NULL`, which `check_options` reads as "no target
  given" (the subject's `orig`). `getenv("FSLDIR")` unset prints `(null)`.
- **FS-1785**: `getc(stdin)` after `Hit Enter to continue: `. With a closed standard input it returns at once.
- **FS-1786** (`write_fslreg`): `Mfsl->rptr` of a `NULL` `Mfsl`. (`--ltaout-inv` of the same matrix ends with the library's error, status 252; kept.)
- **FS-1787**: `lta = (LTA*) FSXform->xform` whatever `TransformRead` read. Both modes: an error.
- **FS-1788**: `ps_2`, `st_2` are set by the file's reader, the talairach mode and the "computed" block, not by the `--int` branch.
- **FS-1789**: `LTAwrite` by the name's ending: `ltaMNIwrite` writes no rows for a `REGISTER_DAT` array; `register.dat`'s writer writes `m_L` whatever
  the array's type.

Kept without an ID (rule C): `--feat` writes `example_func2standard.mat` back (the same registration at 8 decimals) and `--fstal` alone writes
`talairach.xfm` back (the same matrix but for single-precision rounding, with a backup): the help says so, and a pipeline may wait for the touch
file; `--check-reg` leaves its temporary file; `--fsl` with `--int` uses FSL's matrix without a word; `--int` does not look at the intermediate
file's rounding method; `--float2int`'s value is checked and never used (`float2int_use`).

## 4. Numbers

`validation/probes/fs-tkregister2/`: `check.py` (synthetic headers), `real.py` (six heads); the record is
`docs/validation/freesurfer-tkregister2.md`.
