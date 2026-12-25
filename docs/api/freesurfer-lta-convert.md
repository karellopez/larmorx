# lta_convert (a linear transform from one program's file to another's)

`lx.freesurfer.lta_convert` (command line `larmorx freesurfer lta_convert`) is FreeSurfer 8.2.0's `lta_convert`: it reads
a linear transform written by FreeSurfer, FSL, MINC, NiftyReg, ITK (ANTs) or tkregister and writes it for any of them.
recon-all uses it for `rawavg2orig.lta` and `talairach.xfm.lta`, fMRIPrep to hand FreeSurfer's transforms on.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-volumes`, Apache-2.0) in `pip install larmorx`, written from
[`specs/lta_convert.md`](../../specs/lta_convert.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md)). `implementation="clean-room"` runs it. `"replica"` runs
FreeSurfer's exact replica, the program of a package of its own, `larmorx-freesurfer` (built from `crates-freesurfer/`
until its first release), and `"auto"` (the default) takes the replica where that program is found. Without it
`"replica"` raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

With `upstream_defects="reproduce"` it gives FreeSurfer's exit status, output, messages and files on every case compared
([the record](../validation/freesurfer-lta-convert.md)). By default it differs only where a defect below is corrected.

**Volumes** (`--src`, `--trg`): `.mgz`, `.mgh` and NIfTI files, ANALYZE pairs, bshort and bfloat slices, COR folders ([the
comparison](../validation/freesurfer-formats.md)). For a name of another format it ends with a line that says so.

## Python

`lx.freesurfer.lta_convert(transform, outputs=None, *, kind="lta", src=None, trg=None, invert=False, lta_type="ras2ras", subject=None, src_grid=None, trg_grid=None, fsl_output_type="NIFTI_GZ", implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

t = lx.freesurfer.lta_convert(
    "mri/transforms/talairach.xfm",
    {"itk": "talairach.txt", "fsl": "talairach.mat"},
    kind="mni",
    src="mri/orig.mgz",
    trg="mni305.cor.mgz",
)
t.matrix              # 4 x 4, from the source's scanner coordinates to the target's
t.outputs["itk"]      # the file written
```

`transform` is a file, `"identity"`, or a 4 × 4 matrix between scanner coordinates. `src` and `trg` are files or images.
It returns a `LinearTransform`. Failures raise `RuntimeError` with FreeSurfer's message.

## Options

| `lta_convert` | Python | Meaning |
|---|---|---|
| `--inlta <f>`; `--regheader` | `kind="lta"`; `transform="identity"` | FreeSurfer's transform, or what the name's ending says; the identity |
| `--infsl <f>` | `kind="fsl"` | FSL's matrix |
| `--inmni`, `--inxfm <f>` | `kind="mni"` | MINC's `.xfm` |
| `--inreg <f>` | `kind="register.dat"` | tkregister's file |
| `--inniftyreg`, `--inras <f>`; `--inniftyreg2d` | `kind="niftyreg"` | NiftyReg's matrix (target to source); of a plane (command only) |
| `--initk`, `--inlps <f>` | `kind="itk"` | ITK's text (ANTs; target to source, LPS) |
| `--invox <f>` | `kind="vox"` | a matrix between the source's voxels |
| `--outlta`, `--outfsl`, `--outmni`, `--outreg`, `--outniftyreg`, `--outitk`, `--outvox <f>` | `outputs={"lta": ..., ...}` | the files to write; `--outras` and `--outlps` name NiftyReg's and ITK's too |
| `--src <f>`, `--trg <f>` | `src`, `trg` | the volumes at the two ends |
| `--invert` | `invert` | the transform the other way |
| `--ltavox2vox`, `--ltatkreg` | `lta_type` | what the `.lta`'s matrix is between |
| `--subject <s>` | `subject` | the subject's name |
| `--srcconform`, `--srcconform-size <mm>`, `--srcconform-min`, `--srcconform-dc`; the same with `trg` | `src_grid`, `trg_grid` | the volume's grid as recon-all's: 256³ voxels of 1 mm, of a size, of its smallest size, or along its own axes |
| `--srcupsample <n>`, `--srcdownsample <n>`; the same with `trg` | | the grid with voxels n times smaller or larger |
| `--sqrt` | | prints the matrix's singular value decomposition |
| `--help`, `--version`, `--all-info` | | FreeSurfer's texts |
| `FSLOUTPUTTYPE` | `fsl_output_type` | FSL's variable, needed with FSL's matrices |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

Options are taken in upper or lower case, with one dash or two.

## Defects of FreeSurfer's `lta_convert`

- **FS-1159**: an option without its value aborts or crashes it. An error, exit status 1.
- **FS-1160**: after `--srcconform-size` or `--trgconform-size` every other option is ignored. They are read.
- **FS-1161**: ITK's text with a new line at its end (every file ANTs writes) has its last section read twice: a centre
  that is not 0 is then applied twice, and a file whose last section is `Parameters:` is refused. Each section is read
  once, and a last comment is a comment.
- **FS-1162**: a word for a number in ITK's text: it never ends. An error in both modes.
- **FS-1490**: ITK's text with several transforms: FreeSurfer takes the last one's numbers and says nothing. An error, exit status 1.
- **FS-1163**: a file with a number missing: FreeSurfer uses the number of the row before. An error.
- **FS-1164**: a matrix without an inverse: it goes on, and crashes or writes nothing. An error.
- **FS-1165**: an FSL matrix or a `register.dat` that cannot be read crashes it. An error.
- **FS-1166**: a sampling factor of 0 crashes it, a negative one gives sizes below 0, one that does not divide the sizes
  is ignored. An error.
- **FS-1167**: `--srcconform-dc` of a volume whose axes have no main direction each reads memory outside its arrays. An
  error.
- **FS-1168**: a subject of 1,024 letters or more writes over other memory. The whole name is kept.
- **FS-1169**: after `--sqrt` the other outputs hold a factor of the matrix in its place. They hold the matrix.
- **FS-1170**: a word that is not an option ends the reading of the command line without a message. An error.
