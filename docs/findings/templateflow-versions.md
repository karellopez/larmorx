# TemplateFlow's files change under the same names (2026-12-28)

TemplateFlow's server gives, under one name, whatever its archive holds today. On 10 and 15 December 2026 it replaced nine of the
eleven template files that larmorprepx's default run reads. The runs made here (fMRIPrep's and larmorprepx's) used the copies of
`<workspace>/oracles/templateflow`; a computer that downloads today gets others. Measured with
[`validation/investigations/templateflow-versions/compare.py`](../../validation/investigations/templateflow-versions/README.md):

| File | On the server since | What changed |
|---|---|---|
| OASIS30ANTs, all five (T1w, brain mask for the extraction, brain, white matter and brain stem) | 2026-12-10 | the bytes; every voxel is equal |
| MNI152NLin2009cAsym `res-02_desc-fMRIPrep_boldref` | 2026-12-15 | the bytes; every voxel is equal |
| MNI152NLin2009cAsym `res-02_desc-brain_mask` | 2026-12-15 | rounding (at most 6e-8) |
| MNI152NLin2009cAsym `res-01_T1w` | 2026-12-15 | rounding (at most 0.65 of 10,000) |
| MNI152NLin2009cAsym `res-02_T1w` | 2026-12-15 | **another image**: resampled anew ("B-spline at 2 mm" in its header, "FreeSurfer May 13 2013" before); 11 % of the voxels differ by more than 100 of 10,000, at the edges by up to 4,348; correlation 0.9974 |
| MNI152NLin2009cAsym `res-01_label-brain_probseg`, `res-01_desc-brain_mask` | 2025-11 | nothing |

What follows from it:

- A comparison between two computers is one between programs only when both have the same template files: compare their SHA-256 first.
- A run with the outputs at 2 mm (`MNI152NLin2009cAsym:res-2`) takes its grid from the new file too, which has not changed; the 2 mm T1w
  is used where a stage registers to it.
- The server keeps no older version under the name (its list of versions shows today's object only), so a table with SHA-256, as
  larmorx's for every other file from outside ([fetch.md](../api/fetch.md)), would refuse the file after TemplateFlow's next change.
  Which version larmorprepx pins, and from where, is to be decided with its track.
