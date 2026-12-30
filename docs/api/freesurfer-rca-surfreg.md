<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/rca-surfreg.toml: edit that. -->
# rca-surfreg (both hemispheres' spheres registered to the folding atlas)

`lx.freesurfer.rca_surfreg` (command line `larmorx freesurfer rca-surfreg`) is FreeSurfer 8.2.0's `rca-surfreg`. Registers the sphere of each of a subject's hemispheres to the average folding pattern of the cortex.

A script of FreeSurfer's around `mris_register`: it finds the hemispheres whose registered sphere is missing or older than the surfaces it is
made from, registers each to the folding atlas, and gives the result its second name, `?h.fsaverage.sphere.reg`. recon-all runs it once, for
both hemispheres; everything that compares cortices between people, atlas labels included, goes through the spheres it makes.

The atlas is FreeSurfer's (`average/?h.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif` in its folder), unless `atlases` names another folder.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-rca-surfreg.md).

It has **a clean room** too (`crates/larmorx-fs-scripts`, Apache-2.0), in `pip install larmorx`, written from
[`specs/rca-surfreg.md`](../../specs/rca-surfreg.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-scripts/PROVENANCE.md); [the record](../validation/freesurfer-rca-surfreg-clean-room.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

The script is a function here: no shell and no other program is started, and `mris_register` is larmorx's own clean room of it. By default its
spheres lie as near to FreeSurfer's as FreeSurfer's own do to each other when a last bit of the input changes (the page of `mris_register` says how
that was judged); with `upstream_defects="reproduce"` they are FreeSurfer's, bit for bit. The log's lines are FreeSurfer's in both. The spheres are the
same for any number of threads.

**Speed**: both hemispheres of a recorded head in 9.0, 3.4 and 2.2 s on one, four and eight threads (FreeSurfer: 686, 350 and 299 s on the same quiet
machine). First estimates on a busy one: A longitudinal time point, whose spheres are worked out operation by operation, takes 46 s on four (206 s), and a head with
`upstream_defects="reproduce"` 131 s (422 s). It holds 110 to 160 MiB (FreeSurfer's `mris_register` 170).

Without FreeSurfer installed (`FREESURFER_HOME` not set, no `atlases`) the two atlases come from larmorx's data cache, which fetches them from FreeSurfer's
server at the first use (`larmorx fetch`); with `upstream_defects="reproduce"` the script ends, as FreeSurfer's does.

Outside recon-all FreeSurfer's script ends with `FREESURFER: Undefined variable.`, as only recon-all sets that variable; here it works. The
registration by a neural network (`--josa`) is not there: the script says so.

## Python

`lx.freesurfer.rca_surfreg(subject, *, left=False, right=False, base=None, remove_negative=False, atlases=None, atlas=None, expert_options=None, force=None, log=None, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.rca_surfreg("sub-01", subjects_dir="derivatives/freesurfer", n_threads=4)          # recon-all's call
lx.freesurfer.read_surface(r.lh).vertices
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `RcaSurfregResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `lh` | `Surface` or `Path` or `None` | The left hemisphere's registered sphere. |
| `rh` | `Surface` or `Path` or `None` | The right hemisphere's registered sphere. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`rca-surfreg [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `rca-surfreg` | Python | Meaning |
|---|---|---|
| `--s`, `-s` | `subject` | The subject's name in the folder of the subjects. |
| `--lh`, `-lh` | `left=True` | The left hemisphere alone (both without this and `right`). |
| `--rh`, `-rh` | `right=True` | The right hemisphere alone. |
| `--long`, `-long` | `base` | The subject is a time point of this base (a longitudinal study): its registration begins at the base's registered sphere. |
| `--usenoneg`, `-usenoneg` | `remove_negative=True` | Unfolds the faces that the registration left folded (`mris_register`'s `remove_negative`). |
| `--tif-path`, `-tif-path` | `atlases` | The folder of the atlases. |
| `--tif-name`, `-tif-name` | `atlas` | The atlas's file in that folder, without its hemisphere (`lh.`, `rh.`). |
| `-expert` | `expert_options` | Lines of a program's name and options: those of `mris_register` are given to it. |
| `--force`; `--no-force` | `force=True`; `False` | Registers again even where the result is newer than what it is made from. |
| `--log` | `log` | The log's file. |
| `--sd`, `-sd`, `--sdir` | `subjects_dir` | |
| `--threads`, `-threads` | `n_threads` | |
| `--josa`, `-josa` | | A registration by a neural network, which larmorx does not have. |
| `--dontrun`, `-dontrun`, `--nolog`, `--no-log`, `--debug` | | For looking at its work. |
| `--o`, `--i`, `--tmp`, `--tmpdir`, `--cleanup`, `--nocleanup` | | Used by nothing. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `rca-surfreg`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1834**: recon-all -surfreg (-all, -autorecon3) with an expert-options file stops with 'if: Expression Syntax.', without its error exit, before the surface registration; corrected: rca-surfreg gets the file.
- **FS-2136**: rca-surfreg outside recon-all takes the v8 options (FS_V8_XOPTS not set counts as 1) and then ends with 'FREESURFER: Undefined variable.' (status 1), as only recon-all sets FREESURFER; corrected: FREESURFER_HOME taken for it.
- **FS-2137**: rca-surfreg with the v8 options and their file missing gives the message 'ERROR: cannot find ...' to mris_register as its next arguments, which then fails on a surface or an atlas named so; corrected: the message, status 1.
- **FS-2138**: rca-surfreg puts the options an expert-options file gives mris_register after the sphere's name, where mris_register takes the first for the atlas (could not open template file -..., status 1): no such file has ever an effect; corrected: before the names.
- **FS-2458**: recon-all -surfreg gives rca-surfreg the expert-options file as --expert, which that script does not know (it takes -expert: 'ERROR: Flag --expert unrecognized.', status 1), so that a run which gets past FS-1834 ends there; corrected: -expert (reproduce: FS-1834's end comes first).
- **FS-2510**: rca-surfreg --threads with anything but a number above 0: mris_register's thread library takes it for a count of billions and ends the program ('libgomp: Out of memory allocating ...', then ERROR:, status 1) after the log was begun; larmorx says so before anything is written, in both modes (rule B).
- **FS-2511**: rca-surfreg -expert with a file that is there and cannot be read (a folder, no permission): messages of grep and cat, and the registration is made without the file's options, status 0; corrected: an error, status 1 (rule B).
- **FS-2512**: rca-surfreg --long with a base that is not there ends with 'ERROR: cannot find <subject>', the name of the subject, which is there; corrected: the base's name.
- **FS-2513**: rca-surfreg with a relative SUBJECTS_DIR (or --sd) or a relative --log reads the log's name again from the subject's surf folder, where it makes the link: with the first it ends there with ERROR: (status 1) after the first hemisphere, the second never registered; with the second some of the log's lines go to a file of that name in surf; corrected: the log's name from the folder the script starts in.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
