# dcm2niix's voxels of one file: what the port found

dcm2niix v1.0.20241211, the version in FreeSurfer 8.2.0, read in its own release and run as built by `scripts/build_dcm2niix_oracle.sh`. The port: `crates/larmorx-dcm2niix` (`src/voxels/`, `orient.rs`, `matrix.rs`); the checks and their numbers: [`docs/dcm2niix.md`](../dcm2niix.md). The header reader's findings: [`dcm2niix-headers.md`](dcm2niix-headers.md).

## The defects

"Files" counts the files of the 49 public validation sets (36,989) whose image a correction changes; "newest" is v1.0.20261029's source.

| ID | What the program does | Where | Files | Newest | Rule |
|---|---|---|---:|---|---|
| DCM-25 | GE's internal sequence name (0019,109e) told more than once is joined to itself, past its room into the file's name | `nii_dicom.cpp` 6,163 | 0 | same | A |
| DCM-26 | of a compressed file of several frames only a part is decoded: a lossy JPEG file's first frame, a lossless one's first volume; run lengths go on through the next frame's bytes. The rest is unset memory, or the program crashes | 3,413, 3,518, 3,688 | 6 | corrected | A |
| DCM-27 | an image in Philips' run lengths whose compressed bytes happen to be as many as the image's is taken as it is | 3,581 | 0 | not looked at | A |
| DCM-28 | luminance and chrominance (YBR_FULL) are taken for red, green and blue; uncompressed 4:2:2 is refused as too short | 6,312 | 4 | corrected | A |
| DCM-29 | run-length and lossy JPEG colours of a file that calls them planar stay triplets and are then taken for planes | 3,801, 3,817 | 0 | run lengths corrected | A |
| DCM-30 | nobody looks whether a JPEG image has its header's size, colours and bits | 3,425, 3,801 | 0 | an error for the lossy ones' size | A for 8 bits in a file of 16, B for the rest |
| DCM-31 | a damaged lossless JPEG image is read past the program's memory: no end mark, more than four Huffman tables, a length below 0 (round for ever) | `jpg_0XC3.cpp` 301, `nii_dicom.cpp` 3,362 | 0 | another decoder | memory |
| DCM-32 | the point transform is asked for with `& 16` instead of `& 15`, so never found | `jpg_0XC3.cpp` 274 | 0 | corrected | A |
| DCM-33 | the Huffman tables are taken in the order they come, whatever the scan says; colours in scans of their own are read as interleaved | `jpg_0XC3.cpp` 337, 408 | 0 | the tables corrected | A, B for separate scans |
| DCM-34 | run lengths that end too soon are read past the program's memory; Philips' own are written past the image | `nii_dicom.cpp` 3,689, 3,591 | 0 (3 with DCM-26) | not looked at | memory |
| DCM-35 | twelve bits a voxel (0028,0100: 12): see below | 2,951 | 0 | same | D, then A |
| DCM-36 | more than 32,767 voxels in a direction become a negative size | 1,679 | 0 | same | B |
| DCM-37 | voxels of one byte stored as big-endian words are not turned: each two neighbours are exchanged | 3,842 | 0 | same | A |
| DCM-38 | the scales of a colour image are applied to unset memory, and the image called floats | 3,088 | 20 (a) | same | A |
| DCM-39 | of several mosaics in a file the first is kept, in an image with room for all; a mosaic with fewer pixels than tiles gives an image of none | 2,803 | 0 | an error for the first | A, B |
| DCM-40 | every lossy JPEG image's colours are turned from luminance and chrominance, also those that are red, green and blue | `ujpeg.cpp` 915 | 0 | same | A |

(a) Only where the scales of a series' files differ; these are the sets' colour files, read as if they did.

**DCM-35, measured on the one public image we know with twelve bits a voxel** (`MR-MONO2-12-angio-an1`, an ACR-NEMA angiogram of 256 x 256; GDCM's test data, SHA-256 `57e48e85...7082cd`; `validation/investigations/dcm2niix/twelve_bits.py`). DICOM (PS3.5 8.1.1) puts the first voxel's low eight bits in the first byte and its high four in the low half of the second. Read so, the image is smooth and reaches 266. dcm2niix gives up to 4,000: in 65,534 of the 65,536 voxels sixteen times the right value plus four bits of the voxel beside it, in the other two (above 255 at an even place) the high bits are lost. The program's source says of its own way "looks wrong". In a viewer the result looks right, because it is nearly a multiple of the image; its numbers are not. Corrected.

**DCM-26, checked against the truth.** The public set `dcm_qa_enh_compressed` has three multi-frame files uncompressed, in lossless JPEG and in run lengths. The program crashes on the three lossless ones and, as its memory happens to be, on one of the run-length ones; of the other two images it gives one right slice of 48 and none of 212. Corrected, all three images are the same in every form.

**DCM-28 and the colours, checked against the truth.** The public set `dcm_qa_rgb` is made from one known picture. Corrected, the eleven forms of FreeSurfer's codecs give it: exactly where the form is lossless, within 1 where the colours were rounded, within its authors' own bounds for the lossy ones (4:2:2 by pairs: largest 3, mean 0.90; lossy JPEG: 81 and 4.72, the figures they give for dcm2niix). The twelfth, `private_sq`, holds images inside private sequences: this version of the header reader refuses it with its own error; the newest reads it.

## Behaviours kept (rule C)

- A compressed frame split over several fragments is refused by the header reader with the program's own error ("decompress with gdcmconv, ..."). The newest release joins them; that comes with the step to it.
- Lossless JPEG with restart intervals, and every other kind of JPEG (progressive, arithmetic, 12-bit lossy), is refused with the program's own message.
- A palette's colours are not applied: the image holds the indices (the program says so).
- NanoJPEG reads the last three chrominance values of a line from the blocks' own edge, not the picture's (`ujpeg.cpp` 806): where a halved line does not fill its blocks, up to three of its last pixels follow colours beyond the edge, which encoders fill with the edge's own.
- Where a multi-frame file tells no order the program can use (no dimension index, a maker it does not list), the frames stay in the disk's order.

## FreeSurfer's build

FreeSurfer links its own copy of nifticlib instead of dcm2niix's C++ copy of the same functions. Its `fabs` of a `float` is a `double` there, so the norms in the search for the nearest rotation are summed in another precision, and the quaternion can differ in its last bits. The header's rows (the sform) are the same.

## Speed and memory

Headers and voxels read, nothing printed, one thread on both sides, three rounds in turn, medians; load 45 to 55, a first estimate (`header_dump --only-read 1`, `header_fields --only-read 1`):

| Files | The program | larmorx | Memory, MB |
|---|---:|---:|---|
| 12,000 single images (GE, Philips) | 2.25 s | 0.64 s | 11.0 / 2.8 |
| 253 mosaics and multi-frame files (Siemens, United Imaging) | 0.20 s | 0.09 s | 16.7 / 14.8 |
| 754 multi-frame files in lossless JPEG (Siemens XA) | 1.97 s | 0.67 s | 17.1 / 11.9 |
| 120 multi-frame files in run lengths (Philips) | 0.61 s | 0.28 s | 11.8 / 8.8 |
| 4,000 small lossy JPEG images | 0.88 s | 0.25 s | 11.2 / 2.3 |

The program reads a compressed file whole for each frame and copies an image to order it; larmorx reads each frame once, into its place.
