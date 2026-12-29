# templateflow-versions: TemplateFlow's files change under the same names

`compare.py <templates folder>` fetches the template files that larmorprepx's default run reads from TemplateFlow's server and
compares each with the folder's copy (57 MB travel; nothing is kept):

    python -P validation/investigations/templateflow-versions/compare.py <workspace>/oracles/templateflow

What it showed on 2026-12-28: [docs/findings/templateflow-versions.md](../../../docs/findings/templateflow-versions.md).

`pin.py <templates folder> [<file.rs>]` finds, for each file of larmorx's set `templateflow-larmorprepx`, the version on TemplateFlow's
server that the folder holds (or, for a file it lacks, the one of a given day), and writes the rows of larmorx's table (105 MB travel,
a minute; nothing is kept):

    python -P validation/investigations/templateflow-versions/pin.py <workspace>/oracles/templateflow crates/larmorx-core/src/assets/templateflow.rs
    rustfmt --edition 2024 crates/larmorx-core/src/assets/templateflow.rs
