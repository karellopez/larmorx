# The clean room of recon-all beside FreeSurfer's

recon-all is a script: what it does by itself is to choose steps, give each its command line, folder and files, and keep records. These tools compare
that work with FreeSurfer's official 8.2.0 script, run from outside. The script's text is never read here, nor the copies of it in a subject's `scripts`.

| File | What it does |
|---|---|
| `stand_in.rs` | A small program that stands in the place of every program that recon-all calls: it writes its call into a list, says one line on each stream, and writes its command line into the files the call names. A whole official run takes seconds. |
| `scenes.py`, `full.txt` | The made subjects: new, finished, with two runs, a base, a longitudinal subject, ... |
| `recon.py`, `ask.py` | One or more calls on a scene, FreeSurfer's or larmorx's: the status, both streams, every call, every file. FreeSurfer's answers are kept in a table, so they are asked once. Refuses every flag that could make an official program print its licence file. |
| `compare.py` | The kept answers beside larmorx's, call by call. What names the day, a process or the machine is masked. |
| `draw.py` | The same with calls drawn by chance (`--seed`, `--count`, `--long` for a base and its time points). |
| `recorded.py` | The command lists (`recon-all.cmd`) of the recorded real heads beside larmorx's for the same calls. |
| `chain.py` | Two finished subjects compared: which files each has, how far the volumes, surfaces, labels and tables lie apart; `--against` a third for FreeSurfer's own spread. |
| `peak.py` | The most memory a whole run holds, all its processes together, seen from outside. |
| `candidate/` | larmorx's recon-all with the programs of a folder (`LARMORX_RECON_ALL_PROGRAMS`): the stand-ins, or real ones. |

```
rustc -O --edition 2024 -o <stand-in> stand_in.rs
(cd candidate && cargo build --release)
python -P ask.py <stand-in> <calls.txt> <answers.json>
python -P compare.py <stand-in> <candidate> <answers.json> --show 5
python -P draw.py <stand-in> <candidate> --seed 1 --count 200
```

Everything runs in a memory box (`scripts/orchestration/boxed.sh`), each call with a limit of its own (3 GiB): a flag may start a real program that has no
stand-in (`-subfields` started the real segmentation scripts once, 2026-12-28; they have stand-ins since).

**Left out on purpose:** the flags of FreeSurfer 8's networks and its own stream, `-restart`, `-sbatch` and `-mail` (each refused, or without its effect,
with a message), the lines of `program versions used` in the log (larmorx's programs are not FreeSurfer's builds), `recon-all.local-copy`.
