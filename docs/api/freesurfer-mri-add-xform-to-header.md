# mri_add_xform_to_header (a transform's name in a volume's header)

`lx.freesurfer.mri_add_xform_to_header` (command line `larmorx freesurfer mri_add_xform_to_header`) is FreeSurfer 8.2.0's
`mri_add_xform_to_header`: it writes the name of a Talairach transform into the header of an `.mgz` or `.mgh` volume.
FreeSurfer's programs load the transform from there. recon-all does it for `orig.mgz` and `nu.mgz`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-volumes`, Apache-2.0) in `pip install larmorx`, written from
[`specs/mri_add_xform_to_header.md`](../../specs/mri_add_xform_to_header.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md)). `implementation="clean-room"` runs it. `"replica"` runs
FreeSurfer's exact replica, the program of a package of its own, `larmorx-freesurfer` (built from `crates-freesurfer/`
until its first release), and `"auto"` (the default) takes the replica where that program is found. Without it
`"replica"` raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

With `upstream_defects="reproduce"` it gives FreeSurfer's exit status, output, messages and files on every case compared
([the record](../validation/freesurfer-add-xform.md)). By default it differs only where a defect below is corrected.

**Inputs.** `.mgz` and `.mgh` files, and a folder of COR slices, of which FreeSurfer reads the header alone: only a folder can
then be the output (it crashes on a file, FS-58; larmorx ends with an error). A folder as the *output* gets its `COR-.info`
file, as FreeSurfer writes it.

## Python

`lx.freesurfer.mri_add_xform_to_header(transform, volume, output=None, *, name_only=False, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

lx.freesurfer.mri_add_xform_to_header("mri/transforms/talairach.xfm", "mri/orig.mgz", name_only=True)
lx.freesurfer.mri_info("mri/orig.mgz").talairach_xfm   # 'mri/transforms/talairach.xfm'
```

The name goes into the header as it is given; without `output` the volume itself is rewritten. It returns the file's path.

## Options

`mri_add_xform_to_header [options] <transform> <volume> [<output>]`; only an option's first letter counts, in either case.

| `mri_add_xform_to_header` | Python | Meaning |
|---|---|---|
| `-c` | `name_only` | write the name without reading the transform, which need not exist |
| `-v` | | say what is read and written |
| `-n <word>` | | nothing |
| `--help`, `--usage`, `-h`, `-u`, `-?`, `--version`, `--all-info` | | FreeSurfer's texts |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

A transform that cannot be read is reported, and its name written all the same.

## Defects of FreeSurfer's `mri_add_xform_to_header`

- **FS-1154**: a transform's name of 1,024 letters or more stops it. The whole name is written.
- **FS-1155**: an output that cannot be written: exit status 0. Exit status 1.
- **FS-1156**: a folder's name of 1,014 letters or more stops it. The file is written.
- **FS-1157**: `COR-.info` gives the pixel's size as the slices' thickness. The thickness.
- **FS-1158**: with `-c`, `COR-.info` has no line for the transform. The line is there.
