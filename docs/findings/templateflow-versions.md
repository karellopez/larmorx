# TemplateFlow's files change under the same names (2026-12-28)

TemplateFlow's server gives, under a file's name, the newest version it holds. On 10 and 15 December 2026 it replaced nine of the
eleven template files that larmorprepx's default run reads. The runs made here (fMRIPrep's and larmorprepx's) used the copies of
`<workspace>/oracles/templateflow`; a computer that downloads today gets others. Measured with
[`validation/investigations/templateflow-versions/compare.py`](../../validation/investigations/templateflow-versions/README.md):

| File | On the server since | What changed |
|---|---|---|
| OASIS30ANTs, all five (T1w, brain mask for the extraction, brain, white matter and brain stem) | 2026-12-10 | the bytes; every voxel is equal |
| MNI152NLin2009cAsym `res-02_desc-fMRIPrep_boldref` | 2026-12-15 | the bytes; every voxel is equal |
| MNI152NLin2009cAsym `res-02_desc-brain_mask` | 2026-12-15 | rounding (at most 6e-8) |
| MNI152NLin2009cAsym `res-01_T1w` | 2026-12-15 | rounding (at most 0.65 of 10,000) |
| MNI152NLin2009cAsym `res-02_T1w` | 2026-12-15 | **another image**: resampled anew ("B-spline at 2 mm" in its header, "FreeSurfer May 13 2013" before); 11 % of the voxels differ by more than 100 of 10,000, the farthest by 4,348; correlation 0.9974 |
| MNI152NLin2009cAsym `res-01_label-brain_probseg`, `res-01_desc-brain_mask` | 2025-11 | nothing |

What follows from it:

- A comparison between two computers is one between programs only when both have the same template files: compare their SHA-256 first.
- The grids have not changed, so outputs have the same shape and place with either file.
- The server keeps the older versions (of 2025-11-13), each under an address of its own: the file's with `?versionId=...`. All eleven
  were fetched so on 2026-12-28, and their bytes are those of the copies here. A table with SHA-256, as larmorx's for every other
  file from outside ([fetch.md](../api/fetch.md)), can therefore name one version for good; the plain address would fail its check
  after TemplateFlow's next change.
- Decided on 2026-12-28 and done on 2026-12-29: larmorprepx's templates are in that table (the set `templateflow-larmorprepx`, 50 files,
  105 MB), the volumes in the versions of 2025-11, which these comparisons used, the surfaces of fsaverage and fsLR in those of 2026-12
  (`validation/investigations/templateflow-versions/pin.py` finds each version and writes the table's rows). fsLR's files of the
  middle wall (`desc-nomedialwall_dparc`) changed on 2026-12-11: the same labels, stored as integers instead of fractions, with their names.
