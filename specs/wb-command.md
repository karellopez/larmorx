# `wb_command` (Connectome Workbench 2.2.1): the command line, the files and the messages

Status: complete for the commands of `specs/wb-*.md`: metric and surface files, NIfTI headers, volumes
read with their values and written. Written by the replica's author (track W, relays 1 to 3) as the spec
writer: behaviour, formats, conventions and messages. Each command has a file of its own
(`specs/wb-metric-mask.md`, ...) that rests on this one.

A clean room works from these files, the GIFTI format's description (version 1.0), the NIfTI-1 and
NIfTI-2 headers, Workbench's own documentation and runs of the official program
(`oracles/workbench-2.2.1/official`, `scripts/build_workbench_oracle.sh --fetch-official`). It never
opens Workbench's or Qt's source, `crates-gpl/` or `docs/findings/workbench.md`.

Conventions: *status* is the exit status; 255 is every failure's. `float` is IEEE single precision,
`double` double precision, and every rounding is to nearest. A *vertex* and a *column* count from 0
here and from 1 on the command line.

## 1. A run

`wb_command [global options] -<command> <arguments>`; global options may stand anywhere.

1. The global options are looked for in the whole list, in the order of §2's table, and taken out
   with their arguments. So an argument of a command that is spelled like one is taken too.
2. The next argument is the command. No argument at all: the program's help, status 0.
3. A command without any argument prints its own help on standard output, status 0.
4. Otherwise: the arguments are parsed (§3), every input file is read, in the order the command
   declares them (parameters first, then those of the options that are given), the command runs, and
   the outputs are written in the order the command line names them. So a wrong argument is found
   before any file is opened, a missing third input after the first two were read, and an output that
   cannot be written after everything was computed.
5. A failure prints on standard error, and nothing else follows:

   ```
   <empty line>
   While running:
   <the command line, §5>
   <empty line>
   ERROR: <the text>
   <empty line>
   ```

   Files written before the failure stay.

A clean room's own help says the same things in its own words; the help texts are not compared.

## 2. Global options

| Option | Arguments | Meaning |
|---|---|---|
| `-disable-provenance` | | the outputs do not say how they were made (§5) |
| `-logging` | level | which messages are printed (§4) |
| `-simd` | `NAIVE`, `SSE2`, `AVX`, `AVXFMA`, `AVX512`, `AVX512FMA`, `AUTO` | how `-*-correlation` multiplies; checked, without effect on these commands; unknown: `unrecognized SIMD type: '<x>'` |
| `-nifti-output-datatype` | `INT8` ... `FLOAT128` | the type volumes are written in; unknown: `Unrecognized nifti datatype: '<x>'` |
| `-nifti-output-range` | two numbers | the range volumes are scaled to hold; not a number: `non-numeric option to -nifti-output-range: '<x>'` |
| `-cifti-output-datatype`, `-cifti-output-range`, `-cifti-read-memory` | as above | for CIFTI files; checked |

Given twice, the last one counts and a message of the level INFO says so. Without its arguments:
`missing argument #<n> to global option ` (the text ends there).

Instead of a command: `-help`, `-arguments-help`, `-global-options`, `-gifti-help`, `-volume-help`,
`-cifti-help`, `-parallel-help`, `-version`, `-list-commands`, `-all-commands-help`,
`-list-deprecated-commands` print a text, status 0. `-completion [-noextglob] <arguments so far>`
prints on one line what a shell may offer next, status 0: `wordlist` and the global options that are
not yet given (a backslash and a blank between two words), then `fileglob` and the pattern of the file
due (`*.surf.gii`; `*` for a text), then `wordlist` and the options that may stand here. A switch
that is no command: alone, the commands that begin with it are listed (status 0), or `the switch
'<x>' does not match any processing commands`; with arguments, `Command "<x>" not found.`

## 3. The arguments of a command

A command has parameters in a fixed order, inputs before outputs, and options, each with parameters
(and options) of its own.

- An option may stand before, between or after its level's parameters. Its own parameters follow it
  at once. The same option twice: `Option "<x>" specified more than once`.
- An argument that begins with `-` where a parameter is due is looked up among the level's options.
  When it is none, a text or a number takes it as its value (a negative number); a file does not:
  `Invalid option "<x>" while next required argument is <<name>>, option is either incorrect, or
  incorrectly placed`.
- A parameter that is not there: `<name> is missing (No more parameters).`
- After the last parameter only options may follow: anything else is `Unexpected parameter: <x>`.
- A number: C's syntax for a decimal number without blanks around it, `nan` and `inf` included; else
  `<name> needs a floating point, got "<x>".` or `<name> needs an integer, got "<x>".` A boolean:
  `true`, `t`, `false`, `f` in any case.
- Dashes: every dash of Unicode (U+2010 to U+2015, U+2212, U+2E3A, U+2E3B, U+FE63, U+FF0D) counts as
  `-` in a switch or an option, with the message `replaced non-ascii hyphen/dash characters in
  argument '<x>' with ascii '-'` (WARNING; `in operation switch '<x>'` for the command, `in global
  option '<x>'` for one of §2). **WB-01**: Workbench does the same to file names and
  texts, and brings them to Unicode's form C, so a file with a long dash in its name is not found;
  corrected, they stay as given.

## 4. Messages

Standard error gets `<empty line><Level>: <text><empty line><empty line>`, that is a line feed, the level's word, the
text, two line feeds. Levels, from the most to the least serious: `SEVERE`, `WARNING`, `INFO`, `CONFIG`, `FINE`,
`FINER`, `FINEST`; the default prints the first three. The words printed are `SEVERE`, `WARNING`, `Info`, `Config`,
`Fine`, `Finer`, `Finest`. `-logging <level>` prints that level and the ones before it; `OFF` prints none, `ALL` all;
another word: `unrecognized logging level: '<x>'`. Errors are always printed.

An argument with a character that is neither ASCII nor a dash gives, for each such character, `non-ascii character code
<its UTF-16 code> not recognized as dash/hyphen/minus` (INFO) each time it is looked at: once for each of the eight
options of §2 as it is looked for (so not for those looked for after `-logging` has turned INFO off), and once when the
command's arguments are parsed. With an accent in a file's name that makes nine, with `-logging WARNING` two. A command
with such a character: `found non-ascii character in operation switch '<x>', but one that is not recognized as a
dash/hyphen/minus`.

## 5. Provenance

Unless `-disable-provenance` is given, each output's file metadata gets:

- `Provenance`: the command line: `wb_command` and the arguments as they were given, one blank
  between them. An argument that holds a blank or one of ``$();&<>"`*?{|`` stands in single quotes
  (a single quote inside as `'\''`); in any other, a single quote becomes `\'`.
- `ProgramProvenance`: six lines about the program. larmorx's name larmorx.
- `WorkingDirectory`: the working folder.
- `ParentProvenance`, when an input has a `Provenance`: for each such input, in the order of
  reading, `<its name as given>:` and its `Provenance`, each with a line feed, and an empty line.

## 6. File names

Checked before reading: an empty name (`Name of file for reading is empty.`), one that does not
exist, a folder, one without permission. Before writing: a folder, an existing file without
permission. Errors about a file have this form (`PATH TO FILE` only when the name has a folder):

```
NAME OF FILE: <the name without its folder>
PATH TO FILE: <the folder as given>
   <text>
```

with the texts `File does not exist.`, `Filename is a directory, not a file.`, `File is not readable
due its permissions.`, `File is not writable due its permissions.` and `Unable to open <name> for
writing.` Workbench also reads `http://` and `https://` addresses; larmorx refuses them.

A name that does not end as its kind should gets a WARNING before it is written and is written all
the same: `volume file '<name>' should be saved ending in .nii.gz or .nii, other formats are not
supported`; `metric file '<name>' should be saved ending in .func.gii or .shape.gii, see wb_command
-gifti-help`; `surface file '<name>' should be saved ending in .surf.gii, see wb_command
-gifti-help`.

**WB-07**: a GIFTI output whose name has characters that are not ASCII is written under another
name, with `_` for each of their bytes in UTF-8 and nothing after the last ASCII character; a file of
the given name is deleted. Corrected: the given name.

## 7. Reading a GIFTI file

Any well-formed XML file with the root `GIFTI`, in UTF-8, UTF-16, UTF-32, ISO-8859-1 or ISO-8859-15.
An error in the file is `File is not a valid GIFTI file: <text>` in §6's form. The texts of errors in
the XML itself (a missing end tag, a `&` without a name, ...) are the parser's own and are not compared:
only that the file is refused. What it lets pass (observed):

- line ends stay as they are, CR LF and CR too;
- no blank is needed between two attributes; of one given twice the first value counts;
- a reference to an entity that is not declared (`&nosuch;`), or to half a surrogate pair (`&#xD800;`), is left out; a
  reference to a number above U+10FFFF gives an arbitrary character;
- a text ends at its first zero character, one written as `&#0;` too; U+FFFE and U+FFFF as characters of the file
  end the document there.

- `Version` must be 1.
- Children of `GIFTI`: `MetaData`, `LabelTable`, `DataArray`; of `DataArray`: `MetaData`,
  `CoordinateSystemTransformMatrix` (read and forgotten), `Data`. Another element is an error.
  `NumberOfDataArrays` is not looked at: the arrays that are there count.
- `MetaData`: entries of `Name` and `Value`. One with an empty name or value is left out; of two with
  one name the last counts. Entries are kept, and written, in the order of their names (by UTF-16
  code). Blanks count.
- `LabelTable`: `Label` with `Key` (or `Index`), `Red`, `Green`, `Blue`, `Alpha` (each 1 when it is not there). It
  starts with key 0, `???`, all four 0. A name `unknown` or `Unknown` with `Alpha` 0 becomes `???` (the first of them;
  a further one, or one beside a label that the file itself calls `???`, gives the WARNING `found multiple label
  elements that should be interpreted as unlabeled`). A name that another key has already keeps that key, with the
  WARNING `merging keys for label '<name>' from key <the new one> to key <the one kept>`.
- `DataArray` attributes, each required and checked in this order: `Intent`, `DataType`, `Encoding`,
  `Endian`, `Dimensionality` and `Dim0`..., `ArrayIndexingOrder`. An array without a `Name` in its
  metadata gets `#<its number, from 1>`.
- `DataType`: `NIFTI_TYPE_FLOAT32`, `NIFTI_TYPE_INT32`, `NIFTI_TYPE_UINT8`; another one is refused:
  `DataType <x> not supported in GIFTI`. One dimension of n counts as n rows of 1.
- `Encoding`:
  - `ASCII`: numbers separated by white space, as C++'s streams read them (`1e2`, `.5`; not `nan`,
    not `0x10`); too few: `premature end of ascii-encoded gifti array`. More are ignored.
  - `Base64Binary`: exactly the array's bytes. **WB-05**: white space inside or around the text is
    refused (corrected: ignored). **WB-09**: Workbench decodes past the end of its memory when the
    size is no multiple of 3 or the text holds more; the result is the same when it survives.
  - `GZipBase64Binary`: a zlib stream of exactly the array's bytes, in base64. (The base64 is taken apart whole before anything is
    inflated: one wrong character behind the last byte refuses the file.)
  - `ExternalFileBinary`: the bytes at `ExternalFileOffset` (looked at for this encoding only) of `ExternalFileName`, from the GIFTI
    file's folder.
  - `Endian` says the byte order of the three binary forms.
- `ColumnMajorOrder` with two dimensions is brought to row order; with more it is refused.
- Values change type by intent: `NIFTI_INTENT_LABEL` and `NIFTI_INTENT_TRIANGLE` become 32-bit
  integers (a fraction is cut; **WB-06**: a number no 32-bit integer holds, NaN included, becomes
  -2147483648; corrected: the nearest one, NaN 0), `NIFTI_INTENT_POINTSET` stays, everything else
  becomes `float`.

- **A hierarchy of the labels.** The file's metadata entry `CaretHierarchy` holds, as XML text, a tree of
  label names: the root `CaretHierarchy` with `Version="1"`, in it `Item`s with a `Name` (each name once,
  none empty) that may hold `Item`s and one `Info` with `InfoItem`s (`Key`, `Value`; of two with one key
  the last value, at the first one's place). It is read after the file. One that is wrong gives a WARNING,
  `error parsing hierarchy metadata: Hierarchy XML error: <text>` (`Premature end of document.`, `Opening
  and ending tag mismatch.`, `unknown hierarchy version '2'`, `no Version attribute in hierarch XML`,
  `hierarchy XML is missing root element`, `failed to add item '<x>' to hierarchy, check for a duplicate,
  empty, or missing Name attribute`, `unexpected element '<x>' in hierarchy XML`, ...), and counts as none.
  A copied file without one loses the entry when it is written; with one, the label table is written before
  the metadata, and the entry as XML again: `<?xml version="1.0"?>`, elements indented by 4 blanks, empty
  ones as one tag, a line feed at the end.

### 7.1 Metric files

Either any number of arrays with one value a row, each a column, or a single array of two dimensions,
whose columns are then the metric's columns, named `#1`, `#2`, ...; its own metadata, its label table
and its palette are lost. All columns have the same number of rows, the vertices:

- `All data arrays (columns) in the file must have the same number of rows.  The first array (column)
  contains <n> rows.  Array <k> contains <m> rows.`
- `Data array <k> second dimension is <the number of dimensions>.  Minimum allowed is 0.  Maximum
  allowed is 0`: two or more arrays, one of them with several values a row.
- A negative number of rows: **WB-10**, `vector::_M_default_append`; corrected: `A data array has <n>
  rows.` in §6's form.
- An array of labels: read, with the WARNING `Metric File: <name> contains data array with
  NIFTI_INTENT_LABEL !!!`.

The structure is the file's metadata `AnatomicalStructurePrimary` (`CortexLeft`, `CortexRight`,
`Cerebellum`, ...; any other text, or none, is `Invalid`).

### 7.2 Surface files

Exactly two arrays (`Number of data arrays MUST be two in a SurfaceFile.`), in any order: `float`
coordinates with the intent `NIFTI_INTENT_POINTSET` and integer triangles with
`NIFTI_INTENT_TRIANGLE`, both n x 3 with n at least 1. Each triangle's vertices must exist (`Invalid
vertex in triangle array: triangle <t>, vertex <v>`) and differ (`Vertex used twice in one triangle:
triangle <t>, vertex <v>`). The structure is the coordinates' metadata `AnatomicalStructurePrimary`.
A surface that is copied keeps all its metadata, the triangles' and the file's too, and its label
table.

*A surface's areas* (every command that asks for them), bit for bit: with the squared lengths of a triangle's sides, each in `float`, a = |1 - 2|²,
b = |3 - 1|², c = |2 - 3|² (Heron's formula): the root of |4 a b - (a + b - c)²| in `double`, a quarter of it rounded to `float`; a third of that
(`float`) goes to each corner, added in `float` in the triangles' order.

### 7.3 Palettes

Each metric column has colour settings, `PaletteColorMapping` in its metadata: an XML text. They are read, and written
again with every setting, those that were missing with their default. A text that cannot be read is SEVERE (`Failed to
parse Palette XML: ...` with a `Method:` and a `Location:` line, not compared) and gives the defaults. A text that
merely ends early is not wrong: the elements that were closed count. A list of numbers ends at the first word that is
no number (`nan` is none), which itself still counts as a 0: so the last of the four or two may be any word, a word
before it makes a list of four too short, which is an error, and a list of two is then passed over. Written, one
element a line, indented by 3 blanks, in this order (default in brackets; four numbers are the most and least
negative, the least and most positive):

`ScaleMode` (`MODE_AUTO_SCALE_ABSOLUTE_PERCENTAGE`; `MODE_AUTO_SCALE`, `MODE_AUTO_SCALE_PERCENTAGE`,
`MODE_USER_SCALE`), `AutoScalePercentageValues` (98 2 2 98), `AutoScaleAbsolutePercentageValues` (2
98), `UserScaleValues` (-100 0 0 100), `PaletteName` (`ROY-BIG-BL`), `InterpolatePalette` (true),
`InvertPalette` (`OFF`; `POSITIVE_WITH_NEGATIVE`, `POSITIVE_NEGATIVE_SEPARATE`),
`DisplayPositiveData` (true), `DisplayZeroData` (false), `DisplayNegativeData` (true),
`ThresholdTest` (`THRESHOLD_TEST_SHOW_INSIDE`; `..._OUTSIDE`), `ThresholdType` (`THRESHOLD_TYPE_OFF`;
`..._NORMAL`, `..._FILE`), `ThresholdFailureInGreen` (false, whatever the file says),
`ThresholdNormalValues`, `ThresholdMappedValues`, `ThresholdMappedAvgAreaValues` (-1 1 each),
`ThresholdDataName` (empty), `ThresholdRangeMode` (`PALETTE_THRESHOLD_RANGE_MODE_MAP`; `..._FILE`,
`..._UNLIMITED`; always `..._FILE` for a palette that was read with `ThresholdType` off),
`ThresholdLowHighLinked` (false), `ThresholdOutlineDrawingMode` (`OFF`; `OUTLINE`,
`OUTLINE_AND_DATA`), `ThresholdOutlineDrawingColor` (`WHITE`), `HistogramRangeMode`
(`PALETTE_HISTOGRAM_RANGE_ALL`; `..._MATCH_PALETTE`), `HistogramBarsVisible` (true),
`HistogramEnvelopeVisible` (false), `HistogramBarsColor` (`CUSTOM`), `HistogramEnvelopeColor`
(`RED`), `HistogramEnvelopeLineWidthPercentage` (0.5), `HistogramNumberOfBuckets` (100),
`NumericFormatMode` (`AUTO`; `DECIMAL`, `SCIENTIFIC`), `PrecisionDigits` (2), `NumericSubivisions`
(0; so spelled), `ColorBarValuesMode` (`DATA`; `NONE`, `PERCENTILE`, `SIGN_ONLY`),
`ShowTickMarksSelected` (false).

A column that came without a palette has its map's least and greatest finite value (0 0 without one)
as `ThresholdNormalValues`. Older spellings are understood: `THRESHOLD_TEST_SHOW_ABOVE` and
`..._BELOW` (outside, inside), `InvertPalette` `true` and `false`, `HistogramColor`. Another word where
one of a list is due is an error of the palette (for `InvertPalette` and the outline's two a WARNING).
An element of another name is ignored. Numbers in the four- and two-number lists have 6 decimals
(`98.000000`); the line width has 6 significant digits.

## 8. Writing a GIFTI file

UTF-8, line feeds, each element on a line of its own indented by 3 blanks a level, attributes one a
line below the first one. The root has `Version="1"`, `NumberOfDataArrays`, and the attributes
`xmlns:xsi` and `xsi:noNamespaceSchemaLocation`; then the file's metadata (nothing when there is
none), the label table (always), and the arrays (§7's order). An array:

- attributes `Intent`, `DataType`, `ArrayIndexingOrder` (`RowMajorOrder`), `Dimensionality` and the
  dimensions (trailing ones of 1 left out), `Encoding` (`GZipBase64Binary`), `Endian`
  (`LittleEndian`), `ExternalFileName` (empty), `ExternalFileOffset` (0). **WB-04**: a surface's array
  that was read as `ASCII` with `Endian="BigEndian"` is written with that word and little-endian
  bytes, so every reader misreads it; corrected.
- its metadata, as an element `MetaData` also when there is none; for coordinates, a `CoordinateSystemTransformMatrix`
  with the identity and `NIFTI_XFORM_TALAIRACH` twice, whatever the file had; `Data`: the zlib stream of the values
  (level 6) in base64 without line breaks. The compressed bytes of a clean room may differ: the values are compared.

Texts stand in CDATA. **WB-03**: a text that holds `]]>` ends its CDATA early, and the file is no XML
any more; corrected: split between two sections. **WB-02**: characters that are not ASCII are left
out, each of their bytes with the WARNING `Unicode value of character not written: <the byte as a
signed number>`; corrected: written. Other control characters than tab, line feed and carriage return
are left out with that message by both. A label's colours have 6 significant digits.

An array without rows is counted in `NumberOfDataArrays` and not written.

## 9. NIfTI headers

A volume is a NIfTI-1 (`n+1`) or NIfTI-2 (`n+2`) single file of either byte order; `.gz` in its name: through zlib,
which reads uncompressed files too. Extensions are read over; one with an impossible size ends them. What is refused,
in this order (`<x>` the name as given; *in form* means after `error reading NIfTI file <x>: ` and in §6's form):

| What | Text |
|---|---|
| no such file | `failed to open file '<x>', file does not exist, or folder permissions prevent seeing it` (`compressed file` for a name in `.gz`) |
| a folder | `failed to open file '<x>'` |
| shorter than a header | `premature end of file in '<x>'` (`in compressed file`) |
| neither 348 nor 540 as its size, in either byte order | `error reading NIfTI file <x>: <x> is not a valid NIfTI file` |
| another magic | in form: `incorrect magic` |
| `dim[0]` outside 1 to 7 | in form: `incorrect dim[0]` |
| a dimension below 1, the first one | in form: `dim[<i>] < 1` |
| `vox_offset` below 348 (NIfTI-2: 544) | in form: `invalid vox_offset: <n>` (NIfTI-2: `incorrect vox_offset`) |
| an unknown data type | `error reading NIfTI file <x>: incorrect nifti datatype code` |
| the binary data type | `file uses the binary datatype, which is unsupported: <x>` |
| not compressed, and shorter than its data say | `nifti file is truncated: <x>` |

WARNINGs, before the last two: `datatype disagrees with bitpix in file '<x>'` (the type counts), and for a NIfTI-1
file whose `vox_offset` is below 352, which has no extensions then: `in file '<x>', vox_offset is <n>, nifti standard
specifies that it should be at least 352, assuming malformed file with no extender`.

**The matrix from indices to millimetres** (`float`): the sform's rows when its code is not 0; else the qform (NIfTI's
quaternion with a, b, c, d in `float`: a is the root of 1 - (b² + c² + d²), 0 when that sum is between 1 and 1.01;
above 1.01 there is no qform, with the WARNING `found quaternion with length greater than 1 in file '<x>'` before any
other. The rotation is that of the four divided by their length, worked out in `double` with the factor 2 / (a² + b² +
c² + d²), that sum in `float`; each row times the three voxel sizes, the third column's sign turned when `pixdim[0]`
is negative); else the voxel sizes on the diagonal, with the WARNING `no sform or qform code found, using ANALYZE
coordinates for file '<x>'`. Then by the spatial unit: metres times 1000, micrometres times 0.001 (every element but
the last one), millimetres or none as they are, another one with the WARNING `unrecognized spatial unit in file
'<x>'`.

WARNINGs about headers that contradict themselves, in this order: `sform and qform are flipped in file
'<x>'` (a qform is there, and the sign of the determinant's handedness is not `pixdim[0]`'s);
for each axis, the length of the matrix's column (`float`) beside the header's voxel size (`double`), whichever of the
three the matrix came from: `nontrivial mismatch between qform and sform voxel sizes in '<x>', recommend examining and
copying the valid spacing info to the other` (a ratio above 1.0001 either way), or, for a matrix along the axes,
`recomputed pixdim doesn't exactly match the original header in file '<x>', FSL may complain about output file(s)` when
they are not the same number (then no further axis is looked at): so for a negative size, and in a NIfTI-2 header
for any size that no `float` holds (1.1), with an sform, a qform or neither (observed).

A compressed file whose stream is cut within what was unpacked of it (for a header alone the first 16 KiB of the
stream) gives, when it is closed, the message `error closing compressed file '<x>'` of the level SEVERE, after the
messages above (which FLIRT's coordinates give twice) and before the command goes on. A file that holds fewer voxels
than its header says, but whose stream is whole, gives none.

**The inverse of a matrix** is an elimination in `float` on the matrix with the identity beside it: column by column the
element of the largest size among the rows that have no pivot yet, the first of equal ones; its row changes places with
the first of those, is divided by the pivot, and is subtracted from the rows below, times their element in the column.
Then, from the last pivot up, each row is subtracted from the rows above in the same way. A matrix that has no inverse
gives what this leaves, without a message. A place goes to voxels, and a voxel to its place, by the three products and
the offset added from left to right.

**FLIRT's coordinates**: the voxel sizes on the diagonal; when the determinant of the matrix above is
positive, the first one negative with the offset (n - 1) times the size, n the first dimension; brought
to millimetres in the same way. Fewer than 3 dimensions: `NiftiHeaderIO has less than 3 dimensions,
can't generate the FSL space for it`.

An empty name where a volume is due: `QFSFileEngine::open: No file name specified` alone on the first line
of standard error (Qt's own), then `failed to open file '', file does not exist, or folder permissions
prevent seeing it`.

### 9.1 A volume read with its values

Its name is checked as §6 says, then the header is read as above. Then, in this order: an extension of
code 32 is refused (`Cifti files cannot be used as volume files`, §6's form); more than 10,000 maps of 1 x 1
x 1 voxel too (`volume FOV is 1x1x1 voxel, with over 10,000 frames, which suggests a broken cifti file (no
header extension)`); the matrix with its WARNINGs; the values (`error while reading from nifti file '<x>'`
when they end early); Caret's extension.

- Fewer than three dimensions: the others are 1. All dimensions beyond the third count as one, the *maps*
  (their product, the fourth fastest).
- A voxel of `RGB24` has 3 *components*, one of the complex types 2; each is a value of its own.
- Every value becomes a `float`. With a slope and an intercept (none when the slope is 0, when they are 1 and
  0, when either is no number in `float`, or for `RGB24`): intercept + slope * value in 80 bits, rounded
  once to `float`. Without: the nearest `float`.

**Caret's extension**, the first one of code 30, is XML up to its first zero byte: `CaretExtension` with
`Comment`, `Date`, `MetaData` (the file's: its `Provenance` counts for §5) and `VolumeInformation` with the
attribute `Index` (0 without it), one for each map: `GuiLabel` (the map's name; empty without it),
`VolumeType`, `LabelTable`, `PaletteColorMapping`, `MetaData`, `StudyMetaDataLinkSet` (its content is
skipped), `Comment`. A map given twice: the second counts. The *type* of map 0 is every map's; `Label` makes a
volume of labels, whose value for "nothing here" is, for each map, the key of its label `???` (key 0 in a
table without a label; when the file gives key 0 another name and no `???`, the smallest free key above 0, but
one more than the greatest key when that is below the number of labels).

An error in it (a wrong tag, a palette that cannot be read, a negative `Index`) is a WARNING, `Failed to parse caret
volume extension: <text>`; what was read before it counts. A text that merely ends early is no error. Another element
than these is a WARNING, `encountered XML warning in CaretVolumeExtension: Unexpected XML ignored:` and the element as
XML from the next line on, and is skipped. A volume of labels whose map has a `CaretHierarchy` (§7) that is wrong:
`failed to parse hierarchy XML, discarding hierarchy: Hierarchy XML error: <text>`.

**A map by its number or name** (`-subvol-select`): a text that is a whole number is one, from 1; any other
text is the first map of that name.

**Whether two volumes have one grid**: the same three dimensions, and each of the twelve numbers of the
matrix equal, or neither 0 and their ratio at least 0.999 both ways.

### 9.2 The value at a place

A place in millimetres goes to voxels by the inverse of the matrix, in `float`. A volume with one voxel along
any axis has the enclosing voxel's value whatever the method.

- *enclosing*: the voxel whose number along each axis is the place's plus 0.5, rounded down.
- *trilinear*: between the eight voxels around the place, along x, then y, then z.
- *cubic*: uniform cubic B-splines through the voxels. Along each axis the coefficients c solve (c[i-1] + 4 c[i] +
  c[i+1]) / 6 = v[i] with c[-1] = c[0] and c[n] = c[n-1]; the value is the sum over the 4 x 4 x 4 coefficients around
  the place, those outside again the nearest one's (the four shares are the expanded polynomials in t, highest power first, by 6; at an end the share of the coefficient that is not there is added to its neighbour's first). NaN and infinite voxels count as 0 with a WARNING for each map (or
  component) that has one: `ignored non-numeric input value when calculating cubic splines in volume '<file>', frame
  #<map, from 1>`. The coefficients are worked out in `float`, along the first axis, then the second, then the third,
  each time by elimination from the first voxel to the last and back: with s = 1/6 and m = 2/3, d[0] = m + s and u[0]
  = s / d[0], then d[i] = m - s u[i-1], for the last one m + s - s u[i-1], and u[i] = s / (m - s u[i-1]); forwards
  c[0] = v[0] / d[0], c[i] = (v[i] - s c[i-1]) / d[i]; backwards c[i] = c[i] - u[i] c[i+1]. An axis makes a single
  large voxel up to 1.73 times larger: from about 6.5e37 on (a fifth of the largest `float`) one can become infinite
  on the way, and every place that its line, and then the plane and the volume, reach is no number.

Outside: an *enclosing* voxel that is not there; for the other two a place more than 0.01 voxels beyond the
first or last voxel's centre along any axis (up to there the nearest cell's formula goes on). The value there is
0, for a volume of labels its key for "nothing here".

### 9.3 Writing a volume

NIfTI-1, or NIfTI-2 when a dimension is above 32,767; compressed when the name ends in `.gz` (another
ending than `.nii.gz` or `.nii`: §6's WARNING). A new header: little-endian, `dim` and `pixdim` 1
beyond the volume's own, `xyzt_units` 10 (millimetres, seconds), `descrip` `Connectome Workbench, version
2.2.1`, everything else 0 but:

- the sform is the volume's matrix, code 4; the qform with code 4 its rotation, when the three columns,
  divided by their lengths, are at right angles (each product at most 1e-4; the third one is turned before the products are looked at
  when they are left-handed, and `pixdim[0]` is then -1) and the determinant of the three unit columns is not below 0.9; else, and when a column has no length, the qform's code is 0.
  The quaternion comes from the trace t when that is not negative (a = r / 2 with r the root of 1 + t, the others the
  differences of the elements across the diagonal over 2 r), else from the largest element of the diagonal, the first of
  equal ones (r the root of 1 + that one - the two others; its own part r / 2, the others sums and the difference over 2 r;
  the four turned when a is negative): `double`, the sums of two elements `float`. The offsets are
  written either way. **WB-13**: only a product above 1e-4 is seen, not one below -1e-4, so a sheared
  volume with an obtuse angle gets a qform that contradicts its sform; corrected: no qform.
- `-nifti-output-datatype` is the type (`FLOAT32` without it). `FLOAT128` is x86's 80-bit number in 16
  bytes. Without a range the values are stored as they are, for a whole-number type as the nearest one
  (halves up), cut to its range.
- `-nifti-output-range <low> <high>` (as `float`): `scl_slope` and `scl_inter` map the type's whole range, least to
  greatest, to low to high (both `double`), and the values are stored so (computed in 80 bits, rounded to `double`
  before the nearest whole number is taken, which is held in the type's range exactly). When slope or intercept are no
  numbers in `float`, as for `FLOAT128`, none (nor for `FLOAT64`, whose slope is 0: its intercept, *low*, is then in
  the header without effect); for a floating point type a WARNING: `writing nifti file with scaling factor and
  floating point datatype`.
- **WB-12**: NaN as a whole number is 0 for the types up to 16 bits and `UINT32`, and the type's -2^31,
  -2^63 or, for `UINT64`, 2^63. A value of exactly 2^63 in `INT64` gives -2^63, 2^64 in `UINT64` 0.
  Corrected: NaN is 0, the others the greatest number.

One extension of code 30, Caret's: an XML text in the style of §8, a zero byte, zeros up to a multiple of 16.
`CaretExtension` holds `Date` (the local time as `2026-12-23T20:31:59`), the file's metadata (§5's
provenance; nothing when there is none), and for each map `VolumeInformation` with the attribute
`Index`: an empty `StudyMetaDataLinkSet`, the palette (§7.3's elements, `PaletteName`
`Gray_Interp_Positive` for a single anatomical map), `VolumeType` (`Anatomy`).

What cannot be made: `failed to open file '<name>', unable to create file` (`compressed file` for `.gz`).

## 10. Validation and judging a clean room

The suites `workbench-*` (`larmorx_validation.parity.workbench*`, open to the implementer) run about
3,900 chosen lines, lines drawn with files made for them, and recorded heads, and compare exit
status, both streams and every file (a volume decompressed, without its date). They judge the replica
byte for byte (the default of a command that uses `exp` or `pow` may differ from Workbench in their last
bit, GLIBC-07).

**Decided (2026-12-24).** A clean room is judged by value, by the same suites' second mode (`workbench.compare(...,
by_value=True)`; `validation/investigations/workbench/lines.py <suite> --by-value`; the rules in
`parity/workbench_values.py`, the proofs of ties in `parity/workbench_ties.py`), on the chosen lines, drawn lines,
the recorded heads and the chain below:

1. **Equality first.** It aims at Workbench's values. A threshold is there for the places where another order of
   computing cannot give the last bit; it is no room for another method. Without any threshold: the exit status;
   the messages, each by its level and its first line (of an error about a file: the file and the first line of the text);
   which files are written; in a GIFTI file its metadata, label table, palettes, matrices, attributes and triangles, in a
   volume its header and Caret's extension, all as content (numbers in texts to six digits); `-metric-mask`,
   `-metric-fill-holes`, `-metric-remove-islands`, `-enclosing`; and every list of vertices or voxels with or without data
   (`-valid-roi-out`, `-bad-vertices-out`, `-roi-out`).
2. **Numbers** by the threshold in each command's file. A share is one of the range of the column's finite values (and
   at least a millionth of the largest one). Millimetres are meant for a surface of a head's size, whose largest
   coordinate is between 10 and 100 mm; smaller and larger ones have thresholds in proportion. NaN and infinity stand
   where Workbench's do.
3. **A tie** is a place where Workbench's answer rests on a choice between equal things: two distances equal within
   1e-5 mm, two slopes or two weights equal within 1e-5 of their size; so also a point that stands within 1e-5 mm of a
   face, or so near its plane that single precision cannot tell on which side (half a last place, 2^-24, of the
   numbers that its coordinates are added up from). A vertex beyond the threshold counts as a tie only when the
   checker proves it: both answers are among those that the choice allows, which are worked out one by one, or bounded
   where they are very many. On a real surface at most 1 vertex in 1,000 may be one. Every other difference fails.
4. **The chain.** fMRIPrep's calls one after the other, with the clean room's commands alone, each reading what the
   one before wrote, on three heads (`validation/investigations/workbench/chain.py <head> --by-value`): the last files
   within 1e-3 of each column's range but for vertices that get data from a proven tie, the same vertices without
   data, and the same voxels in the ribbon between the two surfaces (but for voxels whose middle lies on one, within
   1e-5 mm).

Not compared: the words of the help (that there is one is); the texts of what is no valid GIFTI file, palette or extension
after `File is not a valid GIFTI file:`, `Failed to parse Palette XML:` and `Failed to parse caret volume extension:`;
the compressed bytes; the values of `ProgramProvenance` and `WorkingDirectory`, and the date.

**Where it lives** (decided 2026-12-24): the crate `crates/larmorx-workbench` (Apache-2.0) in the main package;
`implementation="clean-room"` in `lx.workbench` and in `larmorx workbench wb_command`; `auto` takes the replica where
its program is found and the clean room elsewhere, as for the other families. In memory first: a metric, a surface or
a volume goes in and the same come out, and the command line is a thin layer over that, because the surface
registration and larmorprepx call it so. It can build on `larmorx-io` (GIFTI, NIfTI) and `larmorx-core` (zlib, exact
and correctly rounded functions, loops in the processor's widest vectors, threads).

Speed: Workbench's compute one file at a time and compress on one core: a file with many columns
leaves much to gain (decompression, base64 and compression are most of the time).
