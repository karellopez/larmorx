# Connectome Workbench 2.0.1 (fMRIPrep 25.2.6's) against 2.2.1 (larmorx's)

Open to clean-room implementers: it is written from runs of the two official programs and their help texts, nothing else.
Track W, 2026-12-24.

**Why.** larmorx's `wb_command` follows Workbench 2.2.1, the newest release. fMRIPrep 25.2.6's image has 2.0.1
(conda-forge's build). The final comparisons with fMRIPrep need to know what of a difference is Workbench's own.

**The answer: nothing in the numbers.** On fMRIPrep's calls every number of every file is the same in both versions,
bit for bit. What differs is how the files are described, and options that fMRIPrep does not use.

## fMRIPrep's calls on real data

`validation/investigations/workbench/versions.py` runs fMRIPrep's chain (16 calls a hemisphere: sMRIPrep's on the
surfaces, then those on the functional series; `-metric-dilate ... 10 ... -nearest` among them) on both hemispheres,
2.0.1 inside fMRIPrep's image. Every call twice: 2.0.1 on the files that 2.2.1 wrote, and each version's whole chain
on its own files. Four calls that fMRIPrep does not make were added: the dilation by weights, along the steepest slope
and with a region of bad vertices, and the ribbon with weights and `-bad-vertices-out`.

| Head | Series | Files compared | Files with another number |
|---|---|---|---|
| adult (`ds000005`, 3 x 3 x 4 mm) | 20 volumes | 42, each twice | 0 |
| child (`ds000228`) | 20 volumes | 42, each twice | 0 |
| multiband (`ds005454`, 1.4 mm) | 20 volumes | 42, each twice | 0 |

So the dilation that was written anew between the two versions changes nothing of fMRIPrep's result, and a difference
that the final comparisons find on a surface is not Workbench's version.

## The suites' lines

`versions_lines.py` runs the 3,879 chosen lines of the thirteen suites (small files of every kind, wrong ones too) by
both programs:

| Command | Lines | The same answer | Another one |
|---|---|---|---|
| `-metric-mask` | 321 | 291 | 18 with `CaretHierarchy`, 5 with WB-09, 4 help texts and completions, 3 others below |
| `-surface-apply-affine` | 156 | 133 | 21 with `CaretHierarchy`, 2 with a header's warning |
| `-surface-sphere-project-unproject` | 114 | 112 | 2 help texts |
| `-surface-affine-regression` | 67 | 67 | |
| `-surface-modify-sphere` | 88 | 88 | |
| `-create-signed-distance-volume` | 613 | 609 | 2 with WB-15, 2 with another warning |
| `-metric-resample` | 213 | 211 | 2 help texts |
| `-surface-resample` | 116 | 114 | 2 help texts |
| `-metric-fill-holes`, `-metric-remove-islands` | 134 each | 134 each | |
| `-metric-dilate` | 728 | 674 | 51 with `-match-maps`, 3 help texts and completions |
| `-volume-to-surface-mapping` | 1,011 | 909 | 69 with Caret's extension or a header's warnings, 28 with `-dilate-missing`, 3 help texts, 2 with WB-24 |
| `-surface-apply-warpfield` | 184 | 172 | 12 with Caret's extension or a header's warnings |

"The same answer": exit status, messages, and every file, but for the points about palettes, the label `???` and empty
metadata below. **No line has other numbers**, but for WB-24's two, which print what lies in memory.

What differs, all of it:

- **`-metric-dilate -match-maps`** is new in 2.2.1; so are **`-volume-to-surface-mapping -ribbon-constrained
  -dilate-missing`** and its `-nearest`. 2.0.1 refuses them as unexpected parameters.
- **Palettes that a file does not have.** Where a column comes without colour settings, 2.0.1 writes `ThresholdTest`
  `THRESHOLD_TEST_SHOW_OUTSIDE`, `ThresholdRangeMode` `PALETTE_THRESHOLD_RANGE_MODE_FILE` and `ThresholdNormalValues`
  -1 1; 2.2.1 `..._SHOW_INSIDE`, `..._MODE_MAP` and the column's least and greatest value.
- **The label `???`** of every metric file's label table has the colour 1 1 1 0 in 2.0.1 and 0 0 0 0 in 2.2.1.
- **A file without metadata** has an empty `MetaData` element in 2.0.1, none in 2.2.1.
- **`CaretHierarchy`**, a tree of the labels in a file's metadata, is read and checked by 2.2.1 only; 2.0.1 copies the text.
- **Caret's extension in a volume.** 2.0.1 reads it to the end of its zero bytes and stumbles over them (`Failed to
  parse caret volume extension: unexpected character`): the maps' names, types and label tables of such a volume are
  lost. fMRIPrep's volumes have no such extension.
- **Structures**: 2.2.1 knows more names for `AnatomicalStructurePrimary` (`HippocampusDentateRight`); 2.0.1 calls
  them `Invalid`.
- `descrip` in a volume and `ProgramProvenance` name the version. The help texts of `-surface-resample`,
  `-metric-resample` and `-surface-sphere-project-unproject` explain more.
- **A header that contradicts itself**: 2.2.1 warns about qforms and sforms with other voxel sizes (`nontrivial
  mismatch between qform and sform voxel sizes`), 2.0.1 does not.
- An output whose name is not ASCII (WB-07): 2.0.1 leaves only the file under the changed name.
- An array in base64 without compression (WB-09): 2.2.1's official build crashes where the conda-forge build of 2.0.1
  survives. The memory allocators differ, not the program.

A comparison with fMRIPrep's own surface files should therefore look at the arrays, and leave palettes, label tables and
provenance aside.

## Again

```bash
# the older program, copied out of fMRIPrep's image (43 libraries, 316 MB); get.sh, in <folder>:
#   E=/app/.pixi/envs/fmriprep; mkdir -p bin lib; cp $E/bin/wb_command bin/
#   ldd $E/bin/wb_command | awk '$3 ~ /fmriprep/ {print $3}' | xargs -I{} cp -L {} lib/
apptainer exec --cleanenv --containall -B <folder> --pwd <folder> \
    <workspace>/oracles/images/fmriprep-25.2.6.sif sh get.sh
scripts/orchestration/boxed.sh 10 python validation/investigations/workbench/versions.py adult --volumes 20
LARMORX_WORKBENCH_OLD=<folder>/bin/wb_command scripts/orchestration/boxed.sh 8 \
    python validation/investigations/workbench/versions_lines.py
```
