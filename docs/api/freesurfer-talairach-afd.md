<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/talairach_afd.toml: edit that. -->
# talairach_afd (whether a Talairach transform is an outlier)

`lx.freesurfer.talairach_afd` (command line `larmorx freesurfer talairach_afd`) is FreeSurfer 8.2.0's `talairach_afd`. Checks a Talairach transform against FreeSurfer's training set of 591 good ones, and fails for an outlier.

It says how likely the transform's scales, shears and turns are among those of the set (its translation does not count). A transform below `threshold` is a failure, as every other:
`RuntimeError`, whose message holds the two numbers. recon-all's step "Talairach Failure Detection" runs it with 0.005. The training set stands in FreeSurfer's own
folder (`$FREESURFER_HOME/fsafd`): `afd` names another.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-classic-small.md).

It has **a clean room** too (`crates/larmorx-fs-volumes`, Apache-2.0), in `pip install larmorx`, written from
[`specs/freesurfer-classic-small.md`](../../specs/freesurfer-classic-small.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md); [the record](../validation/freesurfer-small-transforms.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its numbers are FreeSurfer's to the four decimals it prints.

## Python

`lx.freesurfer.talairach_afd(*, xfm=None, subj=None, threshold=None, afd=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

print(lx.freesurfer.talairach_afd(xfm="transforms/talairach.xfm", threshold=0.005).log)
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `TalairachAfdResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`talairach_afd [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `talairach_afd` | Python | Meaning |
|---|---|---|
| `-xfm` | `xfm` | The transform. |
| `-subj` | `subj` | A subject's folder instead, whose `mri/transforms/talairach.xfm` it is. |
| `-T`, `-threshold` | `threshold` | The probability below which it fails (0.01). |
| `-afd` | `afd` | A training set's folder: its mean, its covariances and its probabilities. |
| `-V` | | Lists the training set and the transform. |
| `-version`, `--help`, `--usage` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `talairach_afd`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1672**: talairach_afd with a transform that is only found under SUBJECTS_DIR (-subj with a subject's name from another folder): FreeSurfer looks for it there after it has failed to read it, so it always ends with could not parse; larmorx reads it there by default (rule A), noted; reproduce: the failure.
- **FS-1673**: talairach_afd with -T (or -threshold) as its last argument: the missing number is read past the arguments and the program crashes; larmorx ends with an error by default, noted; reproduce: the crash's status, 139.
- **FS-1674**: talairach_afd with a transform's or a training folder's name of 1,000 bytes or more: FreeSurfer is stopped (buffer overflow detected, status 134), or cuts a training file's name and does not find it; larmorx uses the whole name by default, noted; reproduce: FreeSurfer's ends.
- **FS-1680**: talairach_afd with a training file (-afd) that holds more numbers than it should: FreeSurfer writes the extra ones past its tables and crashes or aborts for the covariance's and the probabilities' file; larmorx ends with the message FreeSurfer has for a wrong count by default, noted; reproduce: the crash's or the abort's status.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
