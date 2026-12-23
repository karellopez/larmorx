# dcm2niix: the port's oracle, data and checks

The tools behind `docs/dcm2niix.md` and `crates/larmorx-dcm2niix/`. Nothing here holds dcm2niix's code: the harness is written from its header file by a script, into the oracle's folder. Paths are the workspace's; every command from the repository's root, in a memory box.

| File | What it does |
|---|---|
| `../../../scripts/build_dcm2niix_oracle.sh` | builds the program from its own release and the harness four times (the release's build and FreeSurfer's; unset memory as zeros and as a pattern), and once on FreeSurfer 8.2.0's own library, into `oracles/dcm2niix-1.0.20241211/` |
| `make_header_dump.py` | writes the harness: every field of `TDICOMdata`, `TCSAdata` and `TDTI4D`, read from `nii_dicom.h`, so none is forgotten; with `--image 1` also each file's NIfTI header and voxels |
| `fetch_dcm_qa.py`, `dcm_qa.tsv` | the 49 public validation sets at fixed commits, with their licences and checksums, into `oracles/inputs/dcm2niix/qa` (4 GB) |
| `made_up.py` | files made from nothing, and real headers with faults |
| `compare_headers.py` | the port against the harness, field by field and message by message, with `--image` the NIfTI headers and voxels too; what the program never set is counted apart; `--fix` counts what each correction changes |
| `made_voxels.py` | small images in every form the program decodes, whole or damaged, and what their voxels are |
| `check_corrected.py` | larmorx's corrected images against voxels that are known: the made ones, and two public sets that hold one image in many forms |
| `twelve_bits.py` | how twelve bits a voxel lie in their bytes, measured on a real image (DCM-35) |
| `golden.py` | the program's own hashes for the golden tests |
| `options.py`, `options.toml` | every option of the program with the port's state: the table of `docs/dcm2niix.md` |

```bash
scripts/build_dcm2niix_oracle.sh
python -P validation/investigations/dcm2niix/fetch_dcm_qa.py <workspace>/oracles/inputs/dcm2niix/qa
cargo build --release -p larmorx-dcm2niix --example header_fields
python -P validation/investigations/dcm2niix/compare_headers.py                    # every file, 5 minutes
python -P validation/investigations/dcm2niix/compare_headers.py --per-folder 5 --verbose 2
python -P validation/investigations/dcm2niix/compare_headers.py --per-folder 12 --freesurfer --verbose 1
python -P validation/investigations/dcm2niix/compare_headers.py --per-folder 12 --freesurfer --verbose 1 \
    --theirs <workspace>/oracles/dcm2niix-1.0.20241211/bin/header_dump_fs82        # FreeSurfer's own library
python -P validation/investigations/dcm2niix/made_up.py <folder> --count 6000 --seed 2
python -P validation/investigations/dcm2niix/made_up.py <other> --count 3000 --changed <workspace>/oracles/inputs/dcm2niix/qa
python -P validation/investigations/dcm2niix/compare_headers.py --data <folder> <other> --verbose 1
python -P validation/investigations/dcm2niix/compare_headers.py --image            # the voxels of every file, 4 minutes
python -P validation/investigations/dcm2niix/made_voxels.py <voxels> --count 3000 --seed 2
python -P validation/investigations/dcm2niix/made_voxels.py <damaged> --count 3000 --seed 3 --damaged
python -P validation/investigations/dcm2niix/compare_headers.py --image --data <voxels> <damaged>
python -P validation/investigations/dcm2niix/check_corrected.py --made <voxels> --qa <workspace>/oracles/inputs/dcm2niix/qa
```

The address sanitizer named the places where the program leaves its memory (DCM-13, 17, 19 and 22): the harness compiled with `-O1 -g -fsanitize=address -fsanitize-recover=address`, `ASAN_OPTIONS=halt_on_error=0:detect_leaks=0`, on the made files and on three files of each real folder.
