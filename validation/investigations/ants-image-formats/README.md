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
