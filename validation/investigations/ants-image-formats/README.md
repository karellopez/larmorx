# ITK's image formats beside ANTs, one file at a time

`compare.py` runs ANTs' ImageMath and larmorx's on a file, or into a format, and says how what they
write differs (compressed parts opened, HDF5 by content). It is the tool the readers and writers of
`crates/larmorx-io/src/itk_image/` were written with; the record is the parity suite
`ants-image-formats`, whose made files (`larmorx_validation.parity.ants_format_files`) it can read too:

```bash
source scripts/orchestration/env.sh
export PYTHONPATH=$PWD/python:$PWD/validation/src
F=$(python -c "from larmorx_validation.parity import ants_format_files as f; print(f.folder())")
python -P validation/investigations/ants-image-formats/compare.py --larmorx target/release/larmorx \
    read $F/*.nrrd
python -P validation/investigations/ants-image-formats/compare.py --larmorx target/release/larmorx \
    write .mha .vtk .png
```

"OTHER" is not always a mistake: files cut short and MGH files of 2 or 4 dimensions hold memory in ANTs
(ITK-131, ITK-136; `docs/findings/itk-image-formats.md`).

`random_pictures.py` makes TIFF and JPEG files at random (`tiff`, `jpeg`, `arithmetic`), or takes the files of a folder, and compares
the two programs' voxels with `reproduce`. In a memory box:

```bash
scripts/orchestration/boxed.sh 12 python -P validation/investigations/ants-image-formats/random_pictures.py \
    --larmorx target/release/larmorx tiff --files 2000 --seed 7
```

2026-12-25: 8,500 TIFF files, 82 different, all of 32-bit integers, which ANTs does not read (ITK-140: memory); 7,000 JPEG and 5,000
arithmetic-coded ones, none different. And 3,000 odd and damaged TIFF files of `larmorx_io::tiff::cases` (seed 1; the generator of
`validation/probes/fs-tiff`): 2,911 alike, 8 with voxels from ANTs' memory, 3 with other voxels (damaged CCITT codes, 32-bit integers), 7
that larmorx refuses for their pages of several sizes, and 71 that larmorx reads where ANTs' libtiff refuses the directory, or never leaves it.
