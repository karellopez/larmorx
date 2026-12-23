# macOS's longest path, on Linux

macOS refuses a path of 1,024 bytes or more (`PATH_MAX`), Linux one of 4,096. FreeSurfer's and AFNI's defects with fixed buffers are tested with
long names, so a test can pass on Linux and Windows and stop on macOS only, which this project can test nowhere but in CI (batch 169, 2026-12-23:
two tests, the second hidden behind the first, as `cargo test` stops at the first failing program).

`macpath.c` is a small library loaded into the test programs that makes Linux answer such a path as macOS does (ENAMETOOLONG).

    validation/investigations/macos-paths/run.sh -p larmorx-fs-core          # in the repository's root
    ( cd crates-freesurfer && ../validation/investigations/macos-paths/run.sh -p larmorx-freesurfer-cortex )

`known.txt` lists the tests that fail here and are right; one that is not in it is new. A test that fails here leaves its long case out on macOS (`cfg(not(target_os = "macos"))`, with the reason); one compiled for Linux only fails here and
is right. It knows nothing else of macOS: file systems that ignore case, `/private/tmp`, the C library.
