# The Rust tests on a system without `/tmp`

GitHub's Windows machines have no `\tmp` on their drives. FreeSurfer's programs keep temporary files
in the first of `FS_TMPDIR`, `TMPDIR`, `TMP`, `TEMP` and `TEMPDIR` that is set and writable, else in
`/tmp`; a user's Windows always sets `TMP` and `TEMP`, but a test that gives a program an environment
of its own may leave them all out. Then it passes on Linux, on macOS and on any Windows machine that
happens to have a `C:\tmp`, and fails on GitHub (2026-12-23, batch 171: `pctsurfcon` through
`mri_segstats --annot`; the laptop used for Windows checks had such a folder, so the check before the
push did not show it).

`run.sh` builds a workspace's tests and runs every test program in a small box
([bubblewrap](https://github.com/containers/bubblewrap), no administrator rights) that has the
system's folders and no `/tmp`; each program gets a temporary folder of its own in `TMPDIR`. It
checks the box first. Without `/tmp`, `pctsurfcon`'s test gave on Linux the very two digests that
GitHub's two Windows machines gave.

```
scripts/orchestration/boxed.sh 16 validation/investigations/no-tmp-folder/run.sh crates-freesurfer <a folder outside /tmp> 4
```

`known.txt` names the test programs that fail here for a known reason; the last line names any
other, and the exit status is 1 when there is one. A test that fails gets `TMPDIR` in the
environment it gives the program (`<case>`: the case's own folder).
