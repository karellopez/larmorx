# Findings: the classic stream's small programs (FreeSurfer 8.2.0, replicas, track G)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer's source:
`talairach_afd/talairach_afd.cpp`, `mri_matrix_multiply/mri_matrix_multiply.cpp`, `io/fs_temp_dir.cpp`,
`scripts/avi2talxfm`, `scripts/extract_talairach_avi_QA.awk`). The behaviour: `specs/freesurfer-classic-small.md`.
Relay 2 of track G, 2026-12-22.

- **FS-1672.** `Load_xfm` calls `LTAreadEx(fname)` in its declarations, before the `SUBJECTS_DIR` fallback
  replaces `fname`; the fallback finds the file, then `lta==NULL` ends with "could not parse". recon-all
  always gives `-xfm` with a path that exists.
- **FS-1673.** `atof(argv[2])` of a null pointer. The texts' options keep the null pointer (`-xfm` last: no
  transform); the argument count then falls to 0 and `if (argc < 1) usage(1)` prints the help.
- **FS-1674.** `char fsafd[1000], tmf[1000], cvf[1000], xfm[1000]` with `sprintf` and `strcpy` (checked in the
  official build: status 134); `snprintf` for the training files (`main: Truncation on line 151`).
- **FS-1675.** `read_mat` fills rows 1 to 3 of `in_mat` for a `.xfm`; `in_mat` comes zeroed from
  `MatrixAlloc` and is reused for every file. M1 M2 with M2's last row 0 loses M1's translation.
  `avi2talxfm` uses `-fsl` (four rows), so recon-all is not touched.
- **FS-1676.** `argv[in_names[i]]` with the negative index that marks `-iim`: what lies before `argv` (the
  official program printed an empty line for one place and crashed for another), then `exit(0)`.
- **FS-1677.** `in_names[n_in] = i+1` past the last argument (`argv[argc]` is null: `strlen` crashes);
  `int in_names[100]`.
- **FS-1678.** `fscanf`'s result is not looked at. A missing vox2vox file gives `avi2talxfm` an empty matrix
  file: V keeps the target's matrix, and a wrong `talairach.xfm` is written with status 0.
- **FS-1679.** The recorded recon-all logs of the reference runs (made with a Spanish locale) hold
  `TalAviQA: 0,00000` for every head: the system's `awk` reads `0.94124` up to its point and prints a
  comma. In the C locale the same logs give 0.955 to 0.978.
- **FS-1680.** `s->rptr[10][1]` for the 82nd number (a null row: status 139), `p[nth]` past `calloc(len)`
  (`malloc(): corrupted top size`, status 134), `v->rptr[1][10]` for the mean (inside the allocation's
  slack: the message follows).
- Kept (rule C): `mri_matrix_multiply`'s status 0 when an output cannot be written (an empty branch in the
  source: `if (write_mat(...) == -1) {}`); the header line of `TalairachingProbas.adf` that holds the count
  is the first that sorts after ` nrows`; `avi2talxfm` leaves its temporary folder when the product
  fails.
- A text file given to `mri_matrix_multiply` as a MATLAB file: the library reads header numbers from
  memory never written (FS-241, FS-245) and the official program ran for nine minutes without an end;
  not compared.

Checked by `validation/probes/fs-classic-small/check.py`: 83 cases on both sides (the six heads'
transforms and logs, `avi2talxfm` on the six heads byte for byte as recorded). `reproduce` the same in all but
two that depend on memory FreeSurfer does not own (FS-1676).
