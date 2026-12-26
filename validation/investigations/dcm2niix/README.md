# dcm2niix: the port's oracle, data and checks

The tools behind `docs/dcm2niix.md` and `crates/larmorx-dcm2niix/`. Nothing here holds dcm2niix's code: the harness is written from its header file by a script, into the oracle's folder. Paths are the workspace's; every command from the repository's root, in a memory box.

| File | What it does |
|---|---|
| `../../../scripts/build_dcm2niix_oracle.sh` | builds the program from its own release and the harness four times (the release's build and FreeSurfer's; unset memory as zeros and as a pattern), and once on FreeSurfer 8.2.0's own library, into `oracles/dcm2niix-1.0.20241211/` |
| `../../../scripts/build_dcm2niix_codecs_oracle.sh` | builds the program with JPEG 2000 and JPEG-LS, as its own releases are (`oracles/dcm2niix-1.0.20241211-codecs`): the program every comparison of whole folders and calls uses; and `encode`, pictures as such codestreams (`encode.cpp`) |
| `make_header_dump.py` | writes the harness: every field of `TDICOMdata`, `TCSAdata` and `TDTI4D`, read from `nii_dicom.h`, so none is forgotten; with `--image 1` also each file's NIfTI header and voxels |
| `fetch_dcm_qa.py`, `dcm_qa.tsv` | the 49 public validation sets at fixed commits, with their licences and checksums, into `oracles/inputs/dcm2niix/qa` (4 GB); `--unpack`: the files seven of them keep compressed, into `oracles/inputs/dcm2niix/unpacked` (1.8 GB) |
| `made_up.py` | files made from nothing, and real headers with faults |
| `compare_headers.py` | the port against the harness, field by field and message by message, with `--image` the NIfTI headers and voxels too; what the program never set is counted apart; `--fix` counts what each correction changes |
| `made_voxels.py` | small images in every form the program decodes, whole or damaged, and what their voxels are |
| `check_corrected.py` | larmorx's corrected images against voxels that are known: the made ones, and two public sets that hold one image in many forms |
| `twelve_bits.py` | how twelve bits a voxel lie in their bytes, measured on a real image (DCM-35) |
| `made_series.py`, `made_told.py` | folders of small series: every order, several volumes, tilts, scales, contradictions; `--clean` without contradictions, `--keys` one folder for each key, `--told` with everything scanners tell beside an image (for the sidecars) |
| `compare_series.py` | whole folders through the program and the port, every file made and every line printed; `--freesurfer` what FreeSurfer gets (`series_dump.cpp`, the harness), also from its own library; `--command "larmorx dcm2niix"` the command as it is installed; `--fix --listed` the default on files in the order of their names; the outputs in memory, at most 4 GB at a time |
| `made_foreign.py` | folders of made Philips PAR/REC and ECAT 7 files, every version, order, count and contradiction; `--clean` what a scanner writes, `--damaged` |
| `check_foreign.py` | every slice of PAR/REC files at the place, and with the values, its own line tells (nibabel's formula), every frame of ECAT files as nibabel reads it; `--program` the same of dcm2niix |
| `philips_centre.py` | which voxel Philips' software calls an image's centre, release by release (its DICOM files tell both), and one scan as PAR/REC, DICOM and NIfTI |
| `large_ecat.py` | ECAT files whose last frames lie behind 2 GiB (DCM-129): dcm2niix, larmorx in both modes, nibabel |
| `made_codecs.py` | small series in JPEG 2000 and JPEG-LS whose voxels are known; `--check`; `--fixtures` the codestreams of `crates/larmorx-dcm2niix/tests/codecs.rs` |
| `compare_command.py` | the command, call by call: random arguments, right and wrong ones, with and without a settings file, in a folder of their own; the status, every line, every file left |
| `check_python.py` | `lx.dcm2niix` against the command: the images in memory as `lx.load` and nibabel read the command's files, headers, gradients, sidecars; its own files byte for byte |
| `check_formats.py` | whether the NRRD, MGH and JNIfTI files are the NIfTI image for readers others wrote (ITK, pynrrd, nibabel, jdata, `gzip -t`): values, place, gradients; `--program` the same of dcm2niix's files |
| `check_series.py` | every slice of a series at the place its own file gives it, for the program and for larmorx corrected |
| `check_sidecars.py` | larmorx's sidecars against those the authors keep with their sets, key by key; `--made`: whether sidecars are JSON at all |
| `check_anonymous.py` | what of a person comes out in an anonymous sidecar and in a whole one, both programs |
| `compare_deflate.py` | larmorx's port of miniz's compressor against miniz itself, byte for byte; `--large --threads N`: its parser on several threads |
| `disk_order.py` | how much of the program's answer hangs on the order in which the disk lists the files (DCM-44) |
| `keys_table.py` | which key of the header separates a series: the table of `docs/findings/dcm2niix-series.md` |
| `panics.py` | damaged series through a debug build of the port: overflows, panics, runs without end |
| `nan_date.py` | files whose study date reads as `nan`: the program crashes (DCM-62) |
| `golden.py` | the program's own hashes for the golden tests |
| `options.py`, `options.toml` | every option of the program with the port's state: the table of `docs/dcm2niix.md` |

```bash
scripts/build_dcm2niix_oracle.sh
python -P validation/investigations/dcm2niix/fetch_dcm_qa.py <workspace>/oracles/inputs/dcm2niix/qa
python -P validation/investigations/dcm2niix/fetch_dcm_qa.py <workspace>/oracles/inputs/dcm2niix/qa --unpack <workspace>/oracles/inputs/dcm2niix/unpacked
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
cargo build --release -p larmorx-dcm2niix --examples; mkdir -p /dev/shm/<mine>     # the outputs go into memory, not to the disk
python -P validation/investigations/dcm2niix/compare_series.py --scratch /dev/shm/<mine>                     # the 49 sets, half a minute
python -P validation/investigations/dcm2niix/compare_series.py --scratch /dev/shm/<mine> --options="-v 2 -m y -y n -f %f_%d_%s" --options="-z 3 -a y -f %s_%e"
python -P validation/investigations/dcm2niix/compare_series.py --scratch /dev/shm/<mine> --freesurfer --options="" --options="m=n,v=1"
python -P validation/investigations/dcm2niix/compare_series.py --scratch /dev/shm/<mine> --freesurfer \
    --theirs <workspace>/oracles/dcm2niix-1.0.20241211/bin/series_dump_fs82            # FreeSurfer's own library
python -P validation/investigations/dcm2niix/made_series.py <series> --count 1200 --seed 11
python -P validation/investigations/dcm2niix/compare_series.py --scratch /dev/shm/<mine> --data <series>/0*
python -P validation/investigations/dcm2niix/made_series.py <damaged series> --count 1500 --seed 32 --damaged
python -P validation/investigations/dcm2niix/panics.py target/debug/examples/convert <damaged series> /dev/shm/<mine> --reproduce y -x y
python -P validation/investigations/dcm2niix/made_series.py <clean> --count 1500 --seed 21 --clean
python -P validation/investigations/dcm2niix/check_series.py --scratch /dev/shm/<mine> --data <clean>/0*
python -P validation/investigations/dcm2niix/check_series.py --scratch /dev/shm/<mine> --per-folder 40        # the public sets
```

```bash
python -P validation/investigations/dcm2niix/compare_series.py --scratch /dev/shm/<mine> --options="-b y -ba n -f %s_%r" --options="-z i -6"
python -P validation/investigations/dcm2niix/made_series.py <told> --count 1000 --seed 201 --told
python -P validation/investigations/dcm2niix/compare_series.py --scratch /dev/shm/<mine> --data <told>/0* --options="-b o -ba n -f %s_%r"
python -P validation/investigations/dcm2niix/check_sidecars.py --scratch /dev/shm/<mine>                     # the authors' own, a minute
python -P validation/investigations/dcm2niix/check_sidecars.py --scratch /dev/shm/<mine> --made <told>/0*
python -P validation/investigations/dcm2niix/check_anonymous.py --scratch /dev/shm/<mine>
cargo build --release -p larmorx-core --example miniz_deflate
python -P validation/investigations/dcm2niix/compare_deflate.py --count 6000 --seed 11
python -P validation/investigations/dcm2niix/compare_deflate.py --count 900 --seed 22 --large --threads 4
python -P validation/investigations/dcm2niix/compare_series.py --scratch /dev/shm/<mine> --options="-e y -z y -f %s_%r" --options="-e o" --options="-e j -z y -9" --options="-e b" --options="--big-endian y" --options="-r y -v 1"
python -P validation/investigations/dcm2niix/compare_command.py --scratch /dev/shm/<mine> --data <told>/00[0-3]* <series>/00[0-3]* --count 9000 --seed 4
python -P validation/investigations/dcm2niix/made_foreign.py <foreign> --count 1200 --seed 21
python -P validation/investigations/dcm2niix/compare_series.py --scratch /dev/shm/<mine> --patience 10 --data <foreign>/0* --options="-b y -ba n -v 1 -f %p_%s_%t"   # (some files keep the program going for ever)
python -P validation/investigations/dcm2niix/made_foreign.py <pars> --clean --kind par --count 1500 --seed 71
python -P validation/investigations/dcm2niix/check_foreign.py --scratch /dev/shm/<mine> <pars>/0*
python -P validation/investigations/dcm2niix/made_codecs.py <codecs> --count 900 --seed 2
python -P validation/investigations/dcm2niix/made_codecs.py <codecs> --check --scratch /dev/shm/<mine>
python -P validation/investigations/dcm2niix/compare_series.py --scratch /dev/shm/<mine> --data <codecs>/0???? --options="-v 1 -b y"
pip install --target <readers> --no-deps jdata bjdata pynrrd
PYTHONPATH=<readers> python -P validation/investigations/dcm2niix/check_formats.py --scratch /dev/shm/<mine>    # half an hour
PYTHONPATH=<readers> python -P validation/investigations/dcm2niix/check_formats.py --scratch /dev/shm/<mine> --options "-y n"
```

```bash
python -m larmorx_validation parity dcm2niix --tier standard --jobs 3 --out docs/validation      # the record: these tools on the installed command
python -m larmorx_validation difftest --tools dcm2niix --budget 0.5 --jobs 3                     # random testing
python -P validation/investigations/dcm2niix/check_python.py --scratch /dev/shm/<mine> --data <workspace>/oracles/inputs/dcm2niix/qa/*
```

The address sanitizer named the places where the program leaves its memory (DCM-13, 17, 19 and 22): the harness compiled with `-O1 -g -fsanitize=address -fsanitize-recover=address`, `ASAN_OPTIONS=halt_on_error=0:detect_leaks=0`, on the made files and on three files of each real folder.
