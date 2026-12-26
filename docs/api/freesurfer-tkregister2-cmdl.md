<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/tkregister2_cmdl.toml: edit that. -->
# tkregister2_cmdl (a registration read, made or turned into another program's form)

`lx.freesurfer.tkregister2_cmdl` (command line `larmorx freesurfer tkregister2_cmdl`) is FreeSurfer 8.2.0's `tkregister2_cmdl`. Reads the registration of a volume to a subject's anatomy, or makes one from the volumes' headers or another program's matrix, and writes it in the forms of FreeSurfer, FSL and MNI.

A registration leads from the anatomical volume (the target) to a moving one, a functional image for instance. It comes from one place: a
registration file, the scanner coordinates of the two headers, FSL's matrix, an MNI transform, an array of transforms, a matrix between
voxels, or a third volume that both are registered to. It can be turned and shifted, and is written in every form asked for. No voxel is
read: the two headers are enough. For a subject's own transform to MNI space there is the mode `fstal`.

`bbregister` runs it to begin with the scanner coordinates and to write its result as an LTA file and for FSL.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-tkregister2.md).

It has **a clean room** too (`crates/larmorx-fs-cortex`, Apache-2.0), in `pip install larmorx`, written from
[`specs/tkregister2_cmdl.md`](../../specs/tkregister2_cmdl.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-cortex/PROVENANCE.md); [the record](../validation/freesurfer-tkreg.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its files and lines are FreeSurfer's, every number of every form from every source among them; by default it differs only where a defect
below is corrected, most of them for targets that are not coronal volumes of 256 voxels a side of 1 mm. FreeSurfer's program is CorTechs
Labs' work under terms for non-commercial use, and so is the replica (`larmorx-nc-tkregister2`): this one is Apache-2.0.

## Python

`lx.freesurfer.tkregister2_cmdl(moving, output=None, *, target=None, fstarg=None, subject=None, voxel_lta=None, inverted=False, fsl_matrix=False, xfm_out=False, freeview=False, determinant=False, regheader=False, regheader_center=False, identity=False, fsl=None, xfm=None, ixfm=None, lta=None, lta_inv=None, vox2vox=None, intermediate=None, rotate=None, translate=None, nofix=False, targ_orientation=None, mov_orientation=None, conf_targ=False, fmov=None, gca=None, gca_skull=None, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.tkregister2_cmdl("boldref.nii.gz", subject="sub-01", regheader=True, subjects_dir="derivatives/freesurfer")
r.output.matrix                                                        # 4 x 4, by the scanner coordinates of the two
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `Tkregister2CmdlResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `LinearTransform` or `Path` | The registration, as an array of transforms or, by its ending, a `register.dat`. A file of this name that is there is read when nothing else gives a registration, and written again. |
| `fsl_matrix` | `str` or `Path` or `None` | The registration as FSL's matrix. |
| `xfm_out` | `str` or `Path` or `None` | The registration as an MNI transform. |
| `freeview` | `str` or `Path` or `None` | The registration for `freeview`. |
| `determinant` | `str` or `Path` or `None` | The determinant of the registration. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`tkregister2_cmdl [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `tkregister2_cmdl` | Python | Meaning |
|---|---|---|
| `--mov` | `moving` | The moving volume; its header is read. |
| `--targ` | `target` | The volume it is registered to; the subject's `orig` when there is none. |
| `--fstarg`; `--nofstarg` | `fstarg=True`; `False` | `target` is the name of one of the subject's volumes. |
| `--s`, `--subject` | `subject` | The subject, by the name of its folder; it goes into the files written. |
| `--reg` | `output` | The registration, as an array of transforms or, by its ending, a `register.dat`. A file of this name that is there is read when nothing else gives a registration, and written again. Without a name it comes back in memory. |
| `--ltaout` | `voxel_lta` | The registration as an array of transforms between the voxels, from the moving volume to the target, too. |
| `--ltaout-inv` | `inverted=True` | `voxel_lta` leads from the target to the moving volume. |
| `--fslregout` | `fsl_matrix` | The registration as FSL's matrix. `True`: in memory. |
| `--xfmout` | `xfm_out` | The registration as an MNI transform. `True`: in memory. |
| `--freeview` | `freeview` | The registration for `freeview`. `True`: in memory. |
| `--det` | `determinant` | The determinant of the registration. `True`: in memory. |
| `--regheader` | `regheader=True` | From the scanner coordinates of the two headers. |
| `--regheader-center` | `regheader_center=True` | The same with the two centres laid on each other. |
| `--identity` | `identity=True` | The identity. |
| `--fsl`, `--fslreg` | `fsl` | From FSL's matrix, which leads from the moving volume to the target. |
| `--xfm` | `xfm` | From an MNI transform between the scanner coordinates. |
| `--ixfm` | `ixfm` | From the inverse of one. |
| `--lta` | `lta` | From an array of transforms, which may name the subject. |
| `--lta-inv` | `lta_inv` | From the inverse of one. |
| `--vox2vox` | `vox2vox` | From a matrix that leads from the target's voxels to the moving volume's, as text. |
| `--int` | `intermediate` | Through a third volume and its registration. |
| `--rot` | `rotate` | Turns the registration by so many degrees about x, y and z. |
| `--trans` | `translate` | Shifts it by so many mm. |
| `--nofix` | `nofix=True` | A registration of the old kind (`tkregister`) is taken as it stands. |
| `--targ-orientation` | `targ_orientation` | Three letters for the target's orientation, in place of its header's. |
| `--mov-orientation` | `mov_orientation` | The same for the moving volume. |
| `--conf-targ` | `conf_targ=True` | Takes the target as a conformed volume at the same centre. |
| `--fmov`, `--movbright` | `fmov` | The brightness that the files keep for viewers. |
| `--gca` | `gca` | The registration of this subject to its atlas (`talairach.lta`). |
| `--gca-skull` | `gca_skull` | The same with the skull (`talairach_with_skull.lta`). |
| `--sd` | `subjects_dir` | |
| `--fstal`, `--fstal-targ`, `--fstal-avi`, `--talxfmname`, `--zero-cras`, `--no-zero-cras`, `--fixxfm`, `--nofixxfm` | | Read and write the subject's own `talairach.xfm` in its folder: use the command line. |
| `--fsl-targ`, `--fsl-targ-lr`, `--feat`, `--fsfeat` | | Name the volumes by FSL's folders: use the command line. |
| `--check-reg`, `--check`, `--junk` | | Leave the registration in a temporary file. |
| `--seg`, `--aseg`, `--aparc+aseg`, `--wmparc` | | Read a volume that nothing uses. |
| `--noedit`, `--fixonly`, `--inorm`, `--no-inorm`, `--fmov-targ`, `--tag`, `--notag`, `--mgz`, `--lh-only`, `--rh-only`, `--2`, `--size`, `--surf`, `--surfs`, `--plane`, `--volview`, `--float2int`, `--surf-rgb`, `--slice`, `--fov`, `--movscale`, `--movframe`, `--contrast`, `--midpoint`, `--title`, `--tcl` | | For a window that the program does not have. |
| `--gdiagno`, `--debug` | | FreeSurfer's own diagnostics. |
| `--help`, `--version` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `tkregister2_cmdl`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1770**: tkregister2_cmdl's --sd has no effect: the program keeps the SUBJECTS_DIR of its environment, and stops when that is not set even if --sd is given; larmorx uses --sd's folder by default (from the option on: before --gca and --gca-skull).
- **FS-1771**: tkregister2_cmdl's --rot and --trans work only with a registration read from the --reg file or --identity: with one computed from the headers, an .xfm, an .lta, an FSL matrix, a vox2vox matrix, an intermediate volume or --fstal the program stops with an error (status 1); larmorx applies them to the registration computed by default.
- **FS-1772**: tkregister2_cmdl ends with status 0 when a file it writes (--reg, --fslregout, --freeview, --ltaout, --xfmout, --fstal's talairach.xfm) cannot be created, after its message; larmorx ends with status 1 by default, after the same messages and the other files.
- **FS-1773**: tkregister2_cmdl --int with a target of another orientation than the coronal one of a conformed volume writes a registration that is wrong by the turn between the two; larmorx writes the right one by default.
- **FS-1774**: tkregister2_cmdl --vox2vox with a target that is not 256 x 256 x 256 voxels of 1 mm in the coronal orientation takes the matrix as one from the voxels of such a grid, not of the target as its help says; larmorx takes it as the target's by default.
- **FS-1775**: tkregister2_cmdl --targ-orientation with a target that is not 256 x 256 x 256 voxels of 1 mm in the coronal orientation: the geometry of the target written into --reg's .lta and --ltaout, and the matrices of --xfmout and --freeview, are the ones of the file's own orientation; larmorx uses the orientation given by default.
- **FS-1776**: tkregister2_cmdl --fstal with --ltaout, --xfmout, --freeview or a --reg .lta writes the target's centre as 0, and with a target or an atlas that is not in the conformed coronal orientation, or --no-zero-cras, writes the talairach.xfm's matrix (between scanner coordinates) as if it were a tkregister one into every other output; larmorx writes the registration the .xfm stands for, and the target's own centre, by default (reproduce: FreeSurfer's).
- **FS-1777**: tkregister2_cmdl --gca-skull, a check, writes over the subject's talairach_with_skull.lta at once (the program has no window to save from), and writes the inverse registration, from the atlas to the subject; larmorx keeps the file's direction by default.
- **FS-1778**: tkregister2_cmdl --gca-skull falls back, when the atlas the transform names is not there, on an atlas that FreeSurfer 8.2.0 no longer installs (RB_all_withskull_2008-03-26.gca), and stops; larmorx takes 8.2.0's (RB_all_withskull_2020_01_02.gca) when the older one is missing, by default.
- **FS-1779**: tkregister2_cmdl's --conf-targ (the registration is one to the conformed target) has no effect: this build never conforms the target; larmorx uses the conformed target's geometry by default.
- **FS-1780**: tkregister2_cmdl --ixfm, --lta-inv, --gca and --gca-skull with a matrix that has no inverse go on without it, writing the registration of the headers alone; larmorx stops with an error by default (status 1).
- **FS-1781**: tkregister2_cmdl crashes (status 139) for --size without its value, for a --det file that cannot be created and for --fstal's touch file when it cannot be created; larmorx gives a clear error by default (status 1, --size: 255).
- **FS-1782**: tkregister2_cmdl builds names in buffers of 1,000 and 2,000 bytes, which the official build checks: a subject's name or a path beyond them ends the program ('*** buffer overflow detected ***: terminated', status 134), and the target's and talairach.xfm's paths are cut (with a message) and then not found; larmorx uses the whole names by default.
- **FS-1783**: tkregister2_cmdl keeps an existing registration file as <name>~ with a command of the shell that holds the name as it is: a name with blanks or signs the shell reads is not kept (the shell reads another command); larmorx keeps every name by default, and never runs a shell (reproduce: such a name is not kept, and nothing is run).
- **FS-1784**: tkregister2_cmdl --fsl-targ and --fsl-targ-lr end with status 1 without a word when FSL's template is not under FSLDIR, and --feat goes on with a FreeSurfer subject's orig volume as the target; larmorx gives a clear error by default (status 1).
- **FS-1785**: tkregister2_cmdl --fstal with a transforms folder that cannot be written waits for a character of its standard input before it goes on; larmorx prints the same text and does not wait by default.
- **FS-1786**: tkregister2_cmdl --fslregout with a registration that has no inverse crashes (status 139); larmorx gives a clear error by default (status 1).
- **FS-1787**: tkregister2_cmdl --lta, --lta-inv, --gca and --gca-skull with a nonlinear morph, or with an .lta that holds no transform, read memory that is not a linear transform (garbage or a crash); larmorx gives a clear error in both modes.
- **FS-1788**: tkregister2_cmdl --freeview with --int writes 0 for the movable volume's voxel sizes in the file's second and third lines; larmorx writes the movable's by default.
- **FS-1789**: tkregister2_cmdl --reg with a name ending in .xfm writes an MNI transform without its matrix, and --ltaout with a name ending in .dat or .reg writes the matrix between voxels into a register.dat, where a tkregister one belongs; larmorx writes the registration in the file's own form by default.
- **FS-2354**: tkregister2_cmdl --fslregout and --fsl (and bbregister --fslmat, after all its work) end with an error where FSLOUTPUTTYPE is not set, that is without FSL; larmorx takes FSL's own default, NIFTI_GZ, noted; reproduce: FreeSurfer's error, status 1.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
