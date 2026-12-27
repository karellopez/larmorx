# The commands of the longitudinal scripts (clean rooms of `crates/larmorx-fs-scripts`)

`make_upright`, `longmc`, `rca-base-init` and `rca-long-tp-init` start programs that take minutes. `commands.py` runs FreeSurfer's scripts and larmorx's on some 150 lines with stand-ins in the programs' place
(the open probe's, `../freesurfer-small-scripts-probe/`) and compares everything they leave: the status, both streams, the commands given, every file. It asks what the probe's own calls
do not: logs that cannot be written, folders in a file's place, variables that are no numbers, relative names, empty names, runs in capitals.

```bash
cargo build --release -p larmorx-fs-scripts --example scripts_program
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
scripts/orchestration/boxed.sh 4 python -P validation/investigations/freesurfer-cleanroom-scripts/commands.py            # all four, a few minutes
scripts/orchestration/boxed.sh 4 python -P validation/investigations/freesurfer-cleanroom-scripts/commands.py longmc     # one
```

The probe's own calls are asked of the same program:

```bash
P=validation/investigations/freesurfer-small-scripts-probe
python -P $P/compare.py --program longmc --candidate 'env LARMORX_UPSTREAM_DEFECTS={mode} target/release/examples/scripts_program longmc' --modes reproduce,fix
```

(There `rca-base-init` differs in one file, the stand-ins' own list of calls: larmorx gives `mri_concatenate_lta` its files by their whole names, as its programs stay in the folder that the script starts in.)

FreeSurfer's scripts are text files: they are run, never opened, and never with an option of debugging. Open to clean-room implementers.
