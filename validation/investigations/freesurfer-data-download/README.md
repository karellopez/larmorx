# recon-all's data files, downloaded from FreeSurfer

**Closed to FreeSurfer clean-room implementers** (it reads `docs/freesurfer/data-files.toml`).

Does recon-all work on a computer without FreeSurfer, with its atlases fetched on first use from FreeSurfer's own server (decision D6)?
Asked by the user and measured on 2026-12-27:

- **The download** (`download.py`): 109 files of the classic stream (every atlas, `fsaverage`, colour tables, the meshes of `lib/bem`), 923 MB on
  the disk; every checksum right and every file byte for byte the installed FreeSurfer's; the 14 atlas files (282 MB) in 95 s, `fsaverage`
  (320 MB) in 73 s; never refused. One file is only in the package: `build-stamp.txt`, 56 bytes, the version's name.
- **The steps** (`replay.sh`): the 192 recorded steps of a whole classic recon-all (`ds000005-sub-01-classic-1thread`) by the clean rooms of
  batch 178, `reproduce`, once with the installed FreeSurfer's folder and once with the downloaded files alone (a call that names the
  installed folder is refused): 173 steps with the values FreeSurfer recorded both ways, no value other with the download; 18 of them name
  the other folder in a file (a transform's or a colour table's source). The 19 others are OTHER both ways: 17 of programs that build did
  not have, `talairach_avi` (a transform's numbers by at most 0.0006) and `mri_ca_register` (judged by FreeSurfer's own spread:
  `docs/validation/freesurfer-mri-ca-register-clean-room.md`).
- **With batch 180's programs** (the same evening): 182 of the 192 steps, again no value other with the download; left are eight steps of the
  five programs that have no clean room yet (`mri_watershed`, `defect2seg`, `mris_remove_intersection`, `vertexvol`, `pctsurfcon`) and the
  two above.
- **What the list lacked** (`opened.sh`, FreeSurfer's own programs under `strace`): the meshes `lib/bem/ic0.tri` to `ic7.tri`, left out
  with the package's code; listed since.

    python -P validation/investigations/freesurfer-data-download/download.py <folder> --against <FREESURFER_HOME>
    scripts/orchestration/boxed.sh 14 validation/investigations/freesurfer-data-download/replay.sh <workspace> <output> <folder> <larmorx>
    scripts/orchestration/boxed.sh 14 validation/investigations/freesurfer-data-download/opened.sh <workspace> <output>

To repeat when a clean room of recon-all's steps is added, and before a release: FreeSurfer may move or change a file.
