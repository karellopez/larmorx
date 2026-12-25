# Joining the agents' branches

Up to nine branches end up in one batch, and most of them add to the same lists. These tools resolve such conflicts by what the
lines are, prove that nothing was lost, and stop where a person has to look. Run them in the repository's root during a merge
(`git merge --no-ff --no-commit <sha>`).

| Tool | For |
|---|---|
| `keep_both.py <files>` | module lists and other plain additions: ours, then theirs; refuses a name defined twice |
| `entries.py <files>` | `larmorx_core`'s `defects.rs` and lists of quoted words: no entry twice, the newer text of one that a side changed, a stop when both did |
| `rows.py <file.md> <sha>` | `PROVENANCE.md`'s tables and lists, by a row's first cell |
| `UNION_BASES="$(git merge-base --all HEAD <sha> \| tr '\\n' ' ')" union_py.py <file.py>` | Python files statement by statement (`tests/parity/test_memory_peak.py`), with the real merge bases when there are several |
| `golden_union.py <sha>` | `tests/golden/golden.json` as data, joined and written (its stamp stays HEAD's) |
| `lost.sh <sha>` | after resolving: the entries, tests, modules and rows of either side that the result does not hold (an older version of a changed row is named too). It prints rows of every crate: a clean-room implementer never runs it (nor `rows.py`), only `keep_both.py`, `union_py.py` and `golden_union.py` |
| `rounding_sites.py` | sites of FreeSurfer's replicas written before `--rounding` (2026-12-23), as `validation/tests/test_freesurfer_rounding.py` names them: rewritten to ask their run |
| `register_missing.py` | the defects of the code's table without a row in the register |
| `recordings_check.py [run ...]` | the recorded FreeSurfer subjects against their own lists (size and SHA-256): nothing may write into them |

`git merge-tree --write-tree` needs a newer git than Ubuntu 22.04's: a trial merge is a real one, in a throwaway worktree.
