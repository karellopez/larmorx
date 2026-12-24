# getfullpath and fs_temp_file (file names for FreeSurfer's scripts)

`lx.freesurfer.getfullpath` and `lx.freesurfer.fs_temp_file` (command lines `larmorx freesurfer
getfullpath` and `larmorx freesurfer fs_temp_file`) are the two small programs that FreeSurfer
8.2.0's scripts call for file names. seg2cc asks `getfullpath` for the full name of its inputs, and
recon-all makes a temporary file with `fs_temp_file` before it checks its own version.

They are in `main` and come with the next release: 0.1.0rc1 does not have them.

## Ports

Both have **a clean room** (`crates/larmorx-fs-volumes`, Apache-2.0) in `pip install larmorx`, written from
[`specs/getfullpath.md`](../../specs/getfullpath.md), [`specs/fs_temp_file.md`](../../specs/fs_temp_file.md) and runs of
FreeSurfer's programs only ([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md)). `implementation="clean-room"`
run them. `"replica"` runs FreeSurfer's exact replicas, the program of a package of its own, `larmorx-freesurfer` (built
from `crates-freesurfer/` until its first release), and `"auto"` (the default) takes the replica where that program is
found. Without it `"replica"` raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

With `upstream_defects="reproduce"` they give FreeSurfer's exit status, output, messages and files on
every case compared ([the record](../validation/freesurfer-file-names.md)). By default they differ
only where a defect below is corrected.

## `getfullpath`

`getfullpath` prints the full name of a file: the physical path of its folder, with every link
resolved, then the name's last component.

### Python (`getfullpath`)

`lx.freesurfer.getfullpath(name, *, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

lx.freesurfer.getfullpath("mri/norm.mgz")   # '/data/subjects/sub-01/mri/norm.mgz'
```

The file need not exist, its folder must. A relative name starts in the current folder. The last
component is kept as it is: a link there is not followed. On Windows the answer has `/` between
folders. A folder that does not exist or cannot be entered raises `RuntimeError` with the program's
message.

### Options of `getfullpath`

| `getfullpath` | Python | Notes |
|---|---|---|
| `<filename>` | `name` | the first argument; the others are not read. None, or an empty one: `getfullpath filename`, exit status 1 |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

### Examples of `getfullpath`

```bash
larmorx freesurfer getfullpath mri/norm.mgz
```

### Defects of FreeSurfer's `getfullpath`

FreeSurfer's program is a tcsh script that puts no quotes around its variables, so the shell reads
the name again as words. The clean room takes the name as given. `reproduce` gives the script's
answer, and a warning names the defect whenever the two differ. On Windows both modes take the name as
given.

- **FS-1173**: a blank splits the name (`my file.mgz` ends with `set: Variable name must contain
  alphanumeric characters.`), a pattern (`*`, `?`, `[...]`, `{...}`) is matched against the files, a
  leading `~` or `=N` is a folder, and a folder named like an operator (`%`, `<`) is taken for one.
- **FS-1174**: a backslash in the name or in its folder's path is read by the script's `echo`: `a\tb` is
  printed with a tab.
- **FS-1175**: a name that starts with a dash is taken for an option of `dirname`.
- **FS-1176**: a folder whose path has several blanks in a row, a tab or a pattern is printed changed, or
  not at all.

A few names are read by the script in ways larmorx does not reproduce, a range in a pattern
(`[a-c]`) for one. `reproduce` then takes the name as given too, and its warning says so.

## `fs_temp_file`

`fs_temp_file` makes a new empty file in the temporary folder and prints its name,
`<folder>/tmp.XXXXXX<suffix>`, with six unpredictable letters or digits.

### Python (`fs_temp_file`)

`lx.freesurfer.fs_temp_file(suffix="", *, base=None, scratch=False, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

name = lx.freesurfer.fs_temp_file(".mgz")   # '/tmp/tmp.k3Zq9B.mgz'
```

The caller deletes the file. The folder is `base` when given. Otherwise it is the first of the
environment variables `FS_TMPDIR`, `TMPDIR`, `TMP`, `TEMP` and `TEMPDIR` that names a folder in which a
file can be made, and `/tmp` when none does. On Unix only its owner can read or write the file. A folder
that cannot be used raises `RuntimeError` with the program's message.

### Options of `fs_temp_file`

| `fs_temp_file` | Python | Notes |
|---|---|---|
| `-s`, `--suffix <str>` | `suffix` | the end of the name |
| `-b`, `--base <dir>` | `base` | the folder, before any variable |
| `--scratch` | `scratch` | `/scratch` when `FS_TMPDIR` is not set |
| `-h`, `--help` | (command line only) | FreeSurfer's help text |
| `--version`, `--all-info` | (command line only) | FreeSurfer's lines |
| `FS_TMPDIR`, `TMPDIR`, `TMP`, `TEMP`, `TEMPDIR` | (read from the environment) | the folder |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

### Examples of `fs_temp_file`

```bash
larmorx freesurfer fs_temp_file --suffix .mgz
larmorx freesurfer fs_temp_file --base work
```

### The defect of FreeSurfer's `fs_temp_file`

**FS-1171**: a `--base` folder that does not exist, cannot be written or is a file is not used, and
nothing says so: the file is made in another folder. The clean room ends with `Can not write to
temporary directory <dir>` and exit status 1.
