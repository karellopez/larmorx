# talairach_avi (the Talairach transform)

`lx.freesurfer.talairach_avi` (command line `larmorx freesurfer talairach_avi`) finds the affine
transform from a head's scanner coordinates to MNI305 space, as FreeSurfer 8.2.0's `talairach_avi`
does. recon-all's classic stream runs it once per subject, on the head corrected for intensity
non-uniformity (`orig_nu.mgz`), and takes from its transform the estimated total intracranial volume
and the place of the Talairach origin.

The program blurs the head and registers it to the 711-2C atlas, the average of 305 heads in MNI305
space (Buckner et al. 2004, "A unified approach for morphometric and functional data analysis in
young, old, and demented adults using automated atlas-based head size normalization", NeuroImage
23:724-738). It compares the two images by their cosine over the atlas's brain mask: two grids of
translations find where to start, a rigid search follows, then three affine ones.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

`talairach_avi` has one port, **the clean room** (`crates/larmorx-fs-classic`, Apache-2.0), in
`pip install larmorx`. FreeSurfer's program is a script that runs Washington University's 4dfp tools,
whose terms forbid reproducing their source, so there is no replica and none is planned
([licensing](../licensing.md)). The clean room was written from
[`specs/freesurfer-talairach.md`](../../specs/freesurfer-talairach.md), itself written from runs of
FreeSurfer's programs and public documents only
([PROVENANCE](../../crates/larmorx-fs-classic/PROVENANCE.md)).

`implementation="auto"` (the default) and `"clean-room"` run it. `"replica"` raises
`NotImplementedError` in Python and ends the command with exit status 127, both saying why.

Its transforms are not FreeSurfer's bit for bit. On six heads, with seven versions of each, they are
0.004 to 0.009 mm from FreeSurfer's on average over the brain's voxels, and the estimated
intracranial volume differs by less than 0.01 %. FreeSurfer's own transform moves by 0.007 to
0.012 mm when the input's voxels change by one unit
([the record](../validation/freesurfer-talairach.md)). The result is the same bytes at any thread
count.

## The atlas

The atlas and its mask are FreeSurfer's data: two files of 67 MB each, which larmorx does not ship.
They are looked for in this order:

1. `atlas_dir` (Python only);
2. `$FREESURFER_HOME/average`, where FreeSurfer is installed;
3. larmorx's data cache: `freesurfer-8.2.0/average` in the folder that `LARMORX_DATA_DIR` names, else
   in the user's cache folder (`$XDG_CACHE_HOME/larmorx` or `~/.cache/larmorx` on Linux,
   `~/Library/Caches/larmorx` on macOS, `%LOCALAPPDATA%\larmorx\cache` on Windows).

When they are nowhere, the Python package downloads them once into the data cache, from FreeSurfer's
public server at the Martinos Center: at the first use of `lx.freesurfer.talairach_avi`, or of the
`larmorx` command that `pip install larmorx` installs. The command says so on standard error; the
function on the `larmorx` logger (level `INFO`). A file gets its name only when it is whole and its
SHA-256 is the expected one, so an interrupted download leaves nothing that a later run would take for
the atlas. Without a network the message gives the two addresses and the folder, for a download by
hand; `download=False` never downloads. The standalone `larmorx` program (the one in each GitHub
Release) downloads nothing: it prints the same addresses and folder.

Every run checks the SHA-256 of both files, wherever they come from.

## `talairach_avi`

`talairach_avi` finds the affine transform from a head's scanner coordinates to MNI305 space.

### Python (`talairach_avi`)

`lx.freesurfer.talairach_avi(image, xfm=None, *, atlas="711-2C_as_mni_average_305", log=None, atlas_dir=None, download=True, implementation="auto", upstream_defects="fix", n_threads=1)`

```python
import larmorx as lx

# recon-all's call, from the subject's mri folder: the transform and FreeSurfer's other files
r = lx.freesurfer.talairach_avi("orig_nu.mgz", "transforms/talairach.auto.xfm")
r.xfm      # 4 x 4, scanner mm to MNI305 mm
r.etiv     # the estimated total intracranial volume, mm3
r.eta      # the final similarity of the head and the atlas (about 0.97 for a good match)
r.files    # {"xfm": ..., "lta": ..., "voxel_map": ..., "log": ...}

# an image in memory, nothing written
r = lx.freesurfer.talairach_avi(lx.load("sub-01_desc-preproc_T1w.nii.gz"), n_threads=4)
```

`image` is a path or an in-memory image (an `lx.Image`, a nibabel image, an `(array, affine)` pair).
`.mgh` and `.mgz` files are read as they are. Any other file is loaded with `lx.load` and its first
volume used.

With `xfm`, the call writes FreeSurfer's four files: the transform (MINC's `.xfm` text), the same as
an LTA (`<xfm>.lta`), and beside them the voxel map
(`talsrcimg_to_711-2C_as_mni_average_305_t4_vox2vox.txt`) and the log (`talairach_avi.log`), which
recon-all's quality check reads. The folder is created. Without `xfm` nothing is written.

The result is a `TalairachResult`:

| Field | What |
|---|---|
| `xfm` | the transform, 4 × 4, scanner mm to MNI305 mm, with the file's six decimals |
| `voxel_map` | the atlas's voxels to the image's voxels as stored, 4 × 4 |
| `eta` | the final cosine of the two images over the atlas's mask |
| `curvatures` | twelve whole numbers: how sharply the similarity falls off along each affine parameter. recon-all's quality check reads them, and `eta`, from the log |
| `etiv` | the estimated total intracranial volume in mm³, as recon-all computes it: 1,948,106 over the determinant of the transform |
| `log`, `lta` | the texts of the log and of the LTA |
| `files` | the files written, by what they hold; empty without `xfm` |
| `implementation` | what computed the result (the clean room) |

A run that fails raises `RuntimeError` with the program's messages: an image of zeros, a file that is
not a volume, an atlas that is not found. A download that fails is a `RuntimeError` too, and a missing
input a `FileNotFoundError`.

### Options of `talairach_avi`

| `talairach_avi` | Python | Notes |
|---|---|---|
| `--i <invol>` | `image` | the head. The command line reads `.mgh`, `.mgh.gz` and `.mgz`; FreeSurfer's also reads its other formats (the Python function takes NIfTI and in-memory images) |
| `--xfm <outxfm>` | `xfm` | the transform; required on the command line |
| `--atlas <name>` | `atlas` | another target: the 4dfp image `<name>.4dfp.img` with its header `<name>.4dfp.ifh`, in the atlas's folder. The mask stays `711-2B_as_mni_average_305_mask`, on the same grid |
| `--log <file>` | `log` | the log instead of `talairach_avi.log` beside the transform |
| `--debug` | (command line only) | accepted, with no effect (FreeSurfer's echoes its script) |
| `--help`, `-h`, no argument | (command line only) | FreeSurfer's help text, exit status 1 as FreeSurfer's |
| `--version` | (command line only) | FreeSurfer's three lines |
| `$FREESURFER_HOME/average` | `atlas_dir` | the atlas's folder |
| `LARMORX_DATA_DIR` | (read from the environment) | larmorx's data cache |
| | `download` | whether a missing atlas is downloaded |
| `OMP_NUM_THREADS`, `--n-threads` | `n_threads` | FreeSurfer's runs on one thread; the result does not depend on it |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto` or `clean-room` |

### Examples of `talairach_avi`

```bash
larmorx freesurfer talairach_avi --i orig_nu.mgz --xfm transforms/talairach.auto.xfm
larmorx --n-threads 8 freesurfer talairach_avi --i orig_nu.mgz --xfm transforms/talairach.auto.xfm --log talairach.log
```

### Defects of FreeSurfer's program

Each is corrected by default. `upstream_defects="reproduce"` (`--upstream-defects reproduce`) gives
FreeSurfer's behaviour, and a warning names the defect where it changes a result
([the register](upstream-defects.md)).

- **FS-1730**: a head stored in another voxel order than FreeSurfer's conformed one (RAS order, for
  example) gets a mirrored transform, 61 mm away on one head, with exit status 0. The clean room takes
  the axes' order from the header. recon-all always passes a conformed volume, so its runs are not
  affected.
- **FS-1731**: an input that cannot be read ends with exit status 1 and nothing on standard output.
  The clean room prints the reason.
- **FS-1732**: a run that fails leaves its 13 intermediate files in the current folder. The clean room
  never writes them, in either mode.
- **FS-1736**: with `--atlas`, an atlas on another grid than MNI305's 256³ voxels of 1 mm gives a
  transform scaled by the ratio of the voxel sizes, with exit status 0. The clean room uses the atlas's
  own grid.
- **FS-1737**: a volume of 32-bit integers or of unsigned 16-bit integers is refused
  (`ERROR: mpr2mni305 failed`, exit status 1). The clean room registers it.
- **FS-1738**: with the transform in the current folder (`--xfm t.xfm`), the voxel map is deleted with
  the intermediate files. The clean room leaves it beside the transform. The Python function always
  returns it.
- **FS-1739**: a blank in the name of the image, the transform or the log ends the run with exit
  status 0 and nothing done. The clean room takes the names as given.

A head's place is its header's. When the header says that the head is turned by more than 45 degrees
in the scanner, its axes are taken in the order nearest to the conformed one (FS-1730), so a header that
is wrong by a quarter turn gives a wrong transform, where FreeSurfer's program, which does not look at
the header, registers the voxels as they are stored.

Two behaviours are kept. A volume that is not a head gives a meaningless transform without a warning
(FS-1733): recon-all's next step, `talairach_afd`, is the check of a transform. And the result depends
a little on where the head sits in its field of view, by 0.008 mm on average for a shift of up to 8
voxels.

## Speed and memory

On one head and one thread, FreeSurfer's program needs 11.7 s of processor time and the clean room
1.0 s ([the benchmark](../benchmarks/freesurfer-talairach.md)). By the clock FreeSurfer's takes 17.8 s, because its script also waits one second before each of
its six registration stages; the waiting is left out of the comparison. FreeSurfer's runs on one thread
at any setting. The clean room takes 1.07 s by the clock on one thread, 0.51 s on four and 0.29 s on
eight. The times are medians of five runs in turns on a machine that other jobs were using.

The clean room's peak memory is 147 MiB through the Python command, FreeSurfer's 249 MiB.
