# `specs/recon-all-steps.md` against the official script

`check.py` reads the command lines and the titles that §5 and §6 of the text write (as patterns: `[words]` may stand, `<name>` is a word, `<x>` the expert options, nothing in a call without any), runs FreeSurfer 8.2.0's own `recon-all -dontrun` on made subjects (folders, 8 x 8 x 8 volumes, empty files), and asks of every command in the subject's `recon-all.log` (behind the dry run's two lines) whether the text has it, and whether its step
comes in its turn. No program of a step starts; a call takes a few seconds.

    OFFICIAL_FREESURFER=<the official installation> WORK=<a scratch folder> scripts/orchestration/boxed.sh 6 python -P validation/investigations/recon-all-steps-check/check.py [a word of the calls' names]

The calls stand in `CALLS`. What it does not see: the commands the script runs without showing them (the text marks them `silent`), what stands on standard output and in the log around the commands, the conditions of the words in brackets (each call tries some), a run that is no dry one.

Behaviour only: the script is run, never read; open to the clean rooms.

**2026-12-29** (relay 60 of the specifications' author): 34 calls, 3,375 commands, 1,525 heads: every one is in the text, none before its turn. `check.py never` lists the text's lines that no call has met: messages, and the commands a dry run does not show. (Before, the text said "the same with ..." in some places, which the check cannot read: they are written out now.)

`refusals.py` makes 21 calls that `recon-all` refuses and writes what it says, word for word: the text's §9 is its output (`refusals.py check` compares them).
