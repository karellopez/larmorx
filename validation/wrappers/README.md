# The Python functions of FreeSurfer's programs, from one description a program

`freesurfer/<program>.toml` describes a program of FreeSurfer's; `python -m larmorx_validation wrappers` writes from it

- `python/larmorx/freesurfer/_programs/<function>.py`: the function, its docstring, its result, and what its arguments are on
  the command line (`larmorx/freesurfer/_engine.py` runs it);
- `python/larmorx/freesurfer/_programs/__init__.py`: every function, for `lx.freesurfer`;
- `docs/api/freesurfer-<program>.md`: the page, with the table of options;
- its entry of the site's Programs page (`python -m larmorx_validation reference programs`).

`--check` writes nothing and fails when a file differs; `validation/tests/test_wrappers.py` does the same and compares each
description with the program's specification. Never edit a written file: edit the description and run the command.
A description says behaviour in our own words (a clean-room implementer may read it), never how FreeSurfer's code works.

## A new program

1. `python -m larmorx_validation wrappers --draft <program>` begins `freesurfer/<program>.toml` (below) from the program's
   specification; write its texts anew, in our own words. Take the options from `specs/<program>.md`; every one of its table is an
   argument, or in `[left_out]` with the reason.
2. Add the program's name to `TOOLS` in `crates/larmorx-cli/src/freesurfer.rs` (the family's list, which the help and the
   pages use). `REPLICAS` in `crates/larmorx-cli/src/replica.rs` has a line for every program of `crates-freesurfer/`.
3. `python -m larmorx_validation wrappers`; `pytest validation/tests/test_wrappers.py tests/python/test_freesurfer_programs.py`;
   a call in `tests/parity/test_freesurfer_functions.py` when the program brings a kind of value the others do not have.

When the program gets its clean room, its entry in `CLEAN_ROOMS` is all the function needs.

## The fields

| Field | What it is |
|---|---|
| `program` | the program's own name, the file's too |
| `title` | a few words, for the page's title |
| `does` | one sentence: what it does, for the docstring, the page and the site |
| `about` | how, and where recon-all or fMRIPrep runs it |
| `spec`, `records` | its specification, and the records of its replica |
| `returns` | the result, in words |
| `subjects = true` | it reads the folder of the subjects: the function gets `subjects_dir` |
| `answers`, `status` | the exit statuses besides 0 that are an answer and no failure (that two volumes differ), and what the result's `status` then says |
| `example` | Python lines of the page |
| `[arguments]` | the arguments a program knows by their place, in its order |
| `[options]` | its options: the spellings, separated by `, ` (the first one is used and names the argument) |
| `[also]` | files it writes without an option that names them |
| `[left_out]` | the options the function does not have, and why |
| `[clean_room]` | once the program has its clean room: `crate`; `record`, its own; `about`: what it gives beside FreeSurfer's results, its speed, what it does not do yet |

An argument is `"<kind>: <text>."`, or a table with that as its `is` and

| | |
|---|---|
| `name` | the argument's name, where the option's says nothing (`-g`) or the rule asks for one: the input, `output` |
| `off` | the option that turns a flag off (`--no-bf`): the argument is `None`, `True` or `False` |
| `out = true` | the program writes it |
| `main = true` | an option the program does not run without; with `out`, the output that comes back in memory when it has no name |
| `place = true` | may be given by its place, and be left out |
| `optional = true` | an argument by its place that may be left out |
| `many = true` | the option may be given several times: a list |
| `instead = true` | the program then does this alone and makes no main output (`--thickness`) |
| `absent = true` | with `main`: a run may have nothing to write into it (no edits found), and the result is then `None` |
| `choices` | the values it takes |

A file of `[also]` has its `path`: `{folder}` is the folder of the main output, `{hemi}` the hemisphere, `{subjects_dir}` the
folder of the subjects, `{name}` or `{name|default}` an argument's value, and `{name:folder}` and `{name:file}` the folder and the
whole name of an input's file, for a program that writes beside its input: with its output in memory it gets a copy of that input, so
nothing is written beside the original; what it writes beside an input that was in memory comes back in memory.

The kinds: `flag`; `int`, `float`, `str`; `volume`, `surface`, `values` (one a vertex), `overlay` (one a vertex or
several, in a volume), `transform`,
`label`, `annotation`: files or in memory (a label or an annotation also by its name in the subject's folder);
`file`, `folder`; for outputs also `stats` (a table) and `text`. Several words are several values (`"volume float: ..."`), `int*`
as many as given. An output of several words (`"surface int values: ..."`, `out = true`) is a file made from the values before
it: the caller gives those, and the file's name as one more, or gets it back in memory.
