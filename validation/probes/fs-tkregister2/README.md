# fs-tkregister2: FreeSurfer's `tkregister2_cmdl` against the port

**Closed to FreeSurfer clean-room implementers** (it runs the replica, and its lists name the replica's defect handling).
The port is `crates-nc/larmorx-nc-tkregister2`, a program of its own under CorTechs' non-commercial agreement
(`docs/freesurfer/third-party.md`, P-11).

| File | What it shows |
|---|---|
| `check.py` | the official program against the port on the cases of `crates-nc/larmorx-nc-tkregister2/tests/tkregister2/cases.rs`: every option, message and failure, then thirteen ways to give a registration with every output on twelve pairs of volumes (header-only files). `--golden`: the golden test's cases and their official SHA-256 |
| `real.py` | the calls of `bbregister` (fMRIPrep's) and of FreeSurfer's other scripts on the six recorded heads with fMRIPrep's BOLD references; `--time N`: both programs in turns |
| `verify_fix.py` | the default's corrected registrations (FS-1773 to FS-1776) against ones composed here in double precision from the volumes' geometry, from `check.py --dump`'s file |
| `record.py` | the validation record `docs/validation/freesurfer-tkregister2.{json,md}` from the three |

The oracle cache's key holds `LD_LIBRARY_PATH`, so it is set first:

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
scripts/orchestration/boxed.sh 8 python -P validation/probes/fs-tkregister2/check.py --jobs 4 --dump out.jsonl
python -P validation/probes/fs-tkregister2/verify_fix.py out.jsonl
scripts/orchestration/boxed.sh 8 python -P validation/probes/fs-tkregister2/real.py --json real.json --time 7
```

A name the shell reads otherwise, and a long one, are run each time: the oracle cache names an input by its content, so its key does not
hold such a name as given.
