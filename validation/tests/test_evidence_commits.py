# SPDX-License-Identifier: Apache-2.0
"""The commits the site and the records name are ones a reader can look up; the pages' budgets."""

import json
import subprocess

from larmorx_validation.evidence import commits, sizes


def git(repo, *args):
    who = ["-c", "user.name=t", "-c", "user.email=t@t"]
    return subprocess.run(
        ["git", "-C", str(repo), *who, *args], check=True, capture_output=True, text=True
    ).stdout.strip()


def commit(repo, text):
    (repo / "f").write_text(text, encoding="utf-8")
    git(repo, "add", "f")
    git(repo, "commit", "-q", "-m", text)
    return git(repo, "rev-parse", "HEAD")


def test_a_commit_of_an_abandoned_branch_is_named(tmp_path):
    repo, site = tmp_path / "repo", tmp_path / "site"
    repo.mkdir()
    git(repo, "init", "-q", "-b", "main")
    first = commit(repo, "one")
    git(repo, "update-ref", "refs/remotes/origin/main", first)
    git(repo, "checkout", "-q", "-b", "other")
    lost = commit(repo, "two")
    git(repo, "checkout", "-q", "main")
    mine = commit(repo, "three")
    page = site / "static" / "evidence" / "tool.json"
    page.parent.mkdir(parents=True)
    (site / "content").mkdir()
    (site / "site.yml").write_text("", encoding="utf-8")
    doc = {"a": f"built from commit `{first[:12]}`", "b": f"({mine[:9]})", "sha": "ab12" * 16, "blob": "0123abcd0123abcd0123abcd.bin"}  # fmt: skip
    page.write_text(json.dumps(doc), encoding="utf-8")
    assert commits.main(repo, site) == 0
    page.write_text(json.dumps({**doc, "note": f"its own branch ({lost[:9]})"}), encoding="utf-8")
    found = commits.private(repo, commits.names([page], site), ("origin/main", "HEAD"))
    assert found == {lost[:9]: {"static/evidence/tool.json"}}
    assert commits.main(repo, site) == 1


def test_a_new_page_has_a_smaller_budget():
    assert sizes.budget("ants-atropos") == sizes.PAGE_BUDGET
    assert sizes.budget("a-page-of-tomorrow") == sizes.NEW_PAGE_BUDGET < sizes.PAGE_BUDGET
    assert sizes.budget("ants-n4") == sizes.PAGE_BUDGETS["ants-n4"][0]
