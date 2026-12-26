# GDCM's tables

The generated parts of `crates/larmorx-io/src/itk_image/gdcm/`, from GDCM 3.0 as ITK v5.4.5 bundles it (BSD-3-Clause):

```bash
T=<workspace>/tags/ITK-v5.4.5
python validation/investigations/itk-dicom/public_dictionary.py $T > crates/larmorx-io/src/itk_image/gdcm/dictionary.rs
python validation/investigations/itk-dicom/storage_classes.py $T | rustfmt --edition 2024 \
    > crates/larmorx-io/src/itk_image/gdcm/storage.rs
```

- `public_dictionary.py`: the public dictionary's rows (`gdcmDefaultDicts.cxx`): the value representation of each tag or group of
  tags, which gives the text ITK keeps of an element, and those of implicit files.
- `storage_classes.py`: the storage classes with their identifiers, modalities and dimensions (`gdcmMediaStorage`).

Run again they give the files as they are. What ITK makes of a DICOM file: `docs/findings/itk-dicom-study.md`.
