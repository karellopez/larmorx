# SPDX-License-Identifier: Apache-2.0
"""The oracle-output cache (``larmorx_validation.oracle_cache``, docs/validation/oracle-cache.md):
the key (stable, sensitive to every part, blind to path names), the store (atomic, concurrent),
replays, the runs never cached, the modes, ``refresh`` and ``verify`` finding differences."""

from __future__ import annotations

import gzip
import json
import os
import signal
import stat
import subprocess
import sys
import tempfile
import textwrap
import time
from pathlib import Path

import pytest

oracle_cache = pytest.importorskip("larmorx_validation.oracle_cache")

from larmorx_validation import oracle_cache as oc  # noqa: E402
from larmorx_validation.oracle_cache import compare, core, hashing, key, store  # noqa: E402
from larmorx_validation.oracle_cache.selftest import Factory, env_for, fake_suite  # noqa: E402

if sys.platform != "linux":  # the cache runs where the originals are (fcntl, ldd, /proc)
    pytest.skip("the oracle cache runs on Linux", allow_module_level=True)

#: The fake original: ``fake IN OUT [options]`` writes OUT from IN (reversed) and prints both
#: paths; its options make it fail, crash, hang, vary, or write elsewhere.
FAKE = """\
    import os, random, signal, sys, time
    args = sys.argv[1:]
    def opt(name):
        return args[args.index(name) + 1] if name in args else None
    src, dst = args[0], args[1]
    data = open(src, "rb").read()
    extra = os.environ.get("FAKE_SEED", "").encode()
    if "--random" in args:
        extra += str(random.random()).encode()
    if (secret := os.environ.get("FAKE_SECRET")) is not None:
        extra += open(secret, "rb").read()
    if (s := opt("--sleep")) is not None:
        time.sleep(float(s))
    if "--crash" in args:
        os.kill(os.getpid(), signal.SIGSEGV)
    if (stray := opt("--stray")) is not None:
        open(stray, "wb").write(b"stray")
    if (also := opt("--also")) is not None:
        open(also, "wb").write(b"second output")
    if (tmpname := opt("--write-own-path")) is not None:
        extra += dst.encode()
    open(dst, "wb").write(data[::-1] + extra)
    print("read", src, "wrote", dst)
    print("note:", os.path.basename(src), file=sys.stderr)
    sys.exit(int(opt("--exit") or 0))
"""


def make_program(directory: Path, body: str = FAKE, name: str = "fake") -> Path:
    directory.mkdir(parents=True, exist_ok=True)
    path = directory / name
    path.write_text(f"#!{sys.executable}\n" + textwrap.dedent(body), encoding="utf-8")
    path.chmod(path.stat().st_mode | stat.S_IEXEC | stat.S_IXGRP)
    return path


@pytest.fixture
def cache(tmp_path, monkeypatch):
    """An empty oracle cache for the test, in ``use`` mode; the hash memo forgotten."""
    from larmorx_validation.oracle_cache import hashing

    root = tmp_path / "cache"
    monkeypatch.setenv(oracle_cache.ENV_LOCATION, str(root))
    monkeypatch.setenv(oracle_cache.ENV_MODE, "use")
    monkeypatch.delenv("FAKE_SEED", raising=False)
    monkeypatch.delenv("FAKE_SECRET", raising=False)
    hashing.clear_memo()
    oracle_cache.begin_case("test")
    yield oracle_cache.Store(root)
    oracle_cache.end_case()


@pytest.fixture
def fake(tmp_path_factory) -> Path:
    """The fake original program (in a directory of its own: a script's identity is its
    build's, every file beside it)."""
    return make_program(tmp_path_factory.mktemp("bin"))


@pytest.fixture
def workdir(tmp_path_factory):
    """A factory of fresh case directories (each in its own temporary directory, as the
    suites' cases are), with an input file written."""

    def make(content: bytes = b"hello world", name: str = "in.nii") -> tuple[Path, Path, Path]:
        d = tmp_path_factory.mktemp("lx-case-")
        (d / "out").mkdir()
        src = d / name
        src.write_bytes(content)
        return d, src, d / "out" / "result.nii"

    return make


ONE = oc.Policy(threads=1, family="itk")


def run(fake: Path, src: Path, dst: Path, *extra: str, policy=ONE, env=None, **kw):
    return oc.run([fake, src, dst, *extra], env=env or env_for(), policy=policy, **kw)


def entries(cache) -> list[dict]:
    return list(cache.entries())


def prepared(fake: Path, src: Path, dst: Path, *extra: str, env=None, **kw) -> key.Prepared:
    env = env or env_for()
    return key.prepare(
        key.program_identity(fake, env), [str(src), str(dst), *extra], env, family="itk", **kw
    )


# ------------------------------------------------------------------------------------------------
# The key


def test_key_is_stable_and_blind_to_path_names(cache, fake, workdir):
    d1, src1, dst1 = workdir(b"same bytes", "first.nii")
    d2, src2, dst2 = workdir(b"same bytes", "other-name.nii")
    assert d1 != d2
    k1, k2 = prepared(fake, src1, dst1), prepared(fake, src2, dst2)
    assert k1.key == k2.key
    assert k1.template == ["{in0}", "{d0}/out/result.nii"]
    assert k1.parts["directories"] == ["{d0}/out"]
    # the same again (another process would compute the same: no randomness in the key)
    assert prepared(fake, src1, dst1).key == k1.key


def test_inputs_of_one_name_have_one_placeholder(cache, fake, tmp_path):
    """Two subjects' ``orig.mgz``: a stream that holds the name is stored with the first one's
    placeholder in every run (a set's order made it either of them, and the entry looked changed:
    relay 84 of FreeSurfer's track A); an entry stored with the other one is still read."""
    from larmorx_validation.oracle_cache import core

    paths = [tmp_path / "s1" / "orig.mgz", tmp_path / "s2" / "orig.mgz"]
    for p in paths:
        p.parent.mkdir()
        p.write_bytes(p.parent.name.encode())
    prep = prepared(fake, *paths)
    assert [i.path.name for i in prep.inputs] == ["orig.mgz"] * 2
    assert core._to_placeholders(b"no orig.mgz here", prep) == b"no \0LX:in0name\0 here"
    for k in (0, 1):
        assert core._from_placeholders(b"no \0LX:in%dname\0" % k, prep) == b"no orig.mgz"


@pytest.mark.parametrize(
    "change",
    [
        "input content",
        "argument",
        "suffix",
        "seed",
        "threads",
        "preload",
        "program",
        "machine",
        "cwd",
        "companion",
        "output name",
    ],
)
def test_every_part_of_the_key_changes_it(cache, fake, workdir, tmp_path, monkeypatch, change):
    d, src, dst = workdir(b"0123456789", "image.hdr")
    (d / "image.img").write_bytes(b"companion")
    env = env_for(ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS="1", ANTS_RANDOM_SEED="42")
    base = prepared(fake, src, dst, "--opt", "1", env=env)
    args = [src, dst, "--opt", "1"]
    kw: dict = {}
    if change == "input content":
        src.write_bytes(b"9876543210")
    elif change == "argument":
        args[3] = "2"
    elif change == "suffix":
        src = src.rename(d / "image.nii")
        args[0] = src
    elif change == "seed":
        env = dict(env, ANTS_RANDOM_SEED="43")
    elif change == "threads":
        env = dict(env, ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS="2")
    elif change == "preload":
        lib = tmp_path / "libfake.so"
        lib.write_bytes(b"a library")
        env = dict(env, LD_PRELOAD=str(lib))
    elif change == "program":
        fake.write_text(fake.read_text() + "\n# changed\n")
        hashing.clear_memo()
    elif change == "machine":
        monkeypatch.setattr(key, "machine", lambda: {"arch": "x86_64", "cpu": "another"})
    elif change == "cwd":
        kw["cwd"] = d
    elif change == "companion":
        (d / "image.img").write_bytes(b"another companion")
    elif change == "output name":
        args[1] = dst.with_name("other.nii")
    hashing.clear_memo()
    other = key.prepare(
        key.program_identity(fake, env), [str(a) for a in args[:]], env, family="itk", **kw
    )
    assert other.key != base.key, change


def test_a_preloaded_library_counts_by_its_content(cache, fake, workdir, tmp_path):
    _d, src, dst = workdir()
    a, b = tmp_path / "a" / "libm.so", tmp_path / "b" / "libm.so"
    for lib in (a, b):
        lib.parent.mkdir()
        lib.write_bytes(b"the same library")
    ka = prepared(fake, src, dst, env=env_for(LD_PRELOAD=str(a)))
    kb = prepared(fake, src, dst, env=env_for(LD_PRELOAD=str(b)))
    assert ka.key == kb.key


def test_variables_outside_the_family_do_not_count(cache, fake, workdir):
    _d, src, dst = workdir()
    base = prepared(fake, src, dst)
    for name, value in (
        ("PATH", "/nowhere"),
        ("FSLDIR", "/opt/fsl"),
        ("AFNI_X", "YES"),
        ("FAKE_SEED", "1"),
        ("HOME", "/root"),
    ):
        assert prepared(fake, src, dst, env=env_for(**{name: value})).key == base.key, name
    # the family's own variables do
    assert prepared(fake, src, dst, env=env_for(NSLOTS="3")).key != base.key


#: The family ``freesurfer``'s variables before 2026-11-13, when the other variables FreeSurfer's
#: programs read joined its key (``key.FREESURFER_READS``).
FREESURFER_BEFORE = (
    *("FS*", "FREESURFER*", "SUBJECTS_DIR", "MNI_", "MINC_", "PERL5LIB", "FUNCTIONALS_DIR"),
    *("LOCAL_DIR", "FIX_VERTEX_AREA", "OMP_", "GOMP_", "ITK_", "PATH", "PYTHON*"),
)
#: Some of the names keyed since 2026-11-13, with a value each.
FREESURFER_NEW = {
    "DIAG": "0x10",
    "diag": "0x10",
    "DIAG_NO": "12",
    "DIAGX": "3",
    "DIAGVZ": "-4",
    "DIAG_VERBOSE": "",
    "PROFILE": "1",
    "IMAGE_SIZE": "256",
    "XDEBUG": "stderr",
    "TMPDIR": "/nowhere/tmp",
    "TMP": "/nowhere/tmp2",
    "TEMP": "/nowhere/tmp3",
    "TEMPDIR": "/nowhere/tmp4",
    "USE_AVERAGE305": "1",
    "DONT_COMPRESS": "1",
}


def fs_prepared(fake: Path, src: Path, dst: Path, env: dict[str, str], **kw) -> key.Prepared:
    return key.prepare(
        key.program_identity(fake, env), [str(src), str(dst)], env, family="freesurfer", **kw
    )


def test_freesurfer_reads_keep_the_key_of_a_run_that_sets_none(cache, fake, workdir, monkeypatch):
    """A FreeSurfer run that sets none of the names keyed since 2026-11-13 has the key it had
    before (``validation/investigations/oracle-cache/freesurfer_env.py`` proves that no entry of
    the cache set one)."""
    _d, src, dst = workdir()
    env = env_for(FREESURFER_HOME="/opt/fs", OMP_NUM_THREADS="1", LC_ALL="C")
    for name in FREESURFER_NEW:
        env.pop(name, None)
    now = fs_prepared(fake, src, dst, env)
    monkeypatch.setitem(key.FAMILY_ONLY_ENV, "freesurfer", FREESURFER_BEFORE)
    assert fs_prepared(fake, src, dst, env).key == now.key
    assert set(key.FAMILY_ONLY_ENV["freesurfer"]) < set(FREESURFER_BEFORE + key.FREESURFER_READS)


def test_freesurfer_reads_count_by_their_value(cache, fake, workdir):
    d, src, dst = workdir()
    env = env_for(FREESURFER_HOME="/opt/fs")
    for name in FREESURFER_NEW:
        env.pop(name, None)
    base = fs_prepared(fake, src, dst, env)
    for name, value in FREESURFER_NEW.items():
        k = fs_prepared(fake, src, dst, dict(env, **{name: value}))
        assert k.key != base.key, name
        assert k.parts["env"][name] == value, name  # set but empty is not unset (DIAG_VERBOSE)
    one = fs_prepared(fake, src, dst, dict(env, DIAG_NO="1"))
    assert one.key != fs_prepared(fake, src, dst, dict(env, DIAG_NO="2")).key
    # a temporary directory inside the run's place counts by its role, not its path
    (d / "tmp").mkdir()
    inside = fs_prepared(fake, src, dst, dict(env, TMPDIR=str(d / "tmp")), cwd=d)
    assert inside.parts["env"]["TMPDIR"] == "{cwd}/tmp"
    assert inside.rerun_env["TMPDIR"] == "{cwd}/tmp"


def test_freesurfer_reads_join_no_other_familys_key(cache, fake, workdir):
    _d, src, dst = workdir()
    base = prepared(fake, src, dst)  # the family itk
    for name, value in FREESURFER_NEW.items():
        for family in (None, "itk", "afni", "fsl", "python"):
            assert not key.env_matters(name, family), (name, family)
        assert prepared(fake, src, dst, env=env_for(**{name: value})).key == base.key, name
    # what FreeSurfer reads and the key leaves out: the user's, the machine's, the network's
    for name in ("USER", "LOGNAME", "HOST", "HOSTNAME", "HOME", "PWD", "TERM", "http_proxy"):
        assert not key.env_matters(name, "freesurfer"), name


def test_home_is_named_like_a_place_and_its_logs_do_not_count(cache, tmp_path, workdir):
    """AFNI prints its HOME (where it appends its crash log): replayed with this run's; the
    files it writes there and never reads are not in the key."""
    prog = make_program(
        tmp_path / "bin",
        "import os, sys\n"
        "log = os.path.join(os.environ['HOME'], '.afni.crashlog')\n"
        "open(log, 'a').write('crash\\n')\n"
        "print('** Crash log is appended to file', log, file=sys.stderr)\n",
    )
    policy = oc.Policy(threads=1, family="afni")
    homes = []
    for i in range(2):
        home = tmp_path / f"lx-gen-{i}" / "home"
        home.mkdir(parents=True)
        homes.append(home)
        oc.begin_case(f"case {i}")
        r = oc.run([prog], env=env_for(HOME=str(home)), policy=policy)
        assert r.cached == (i == 1)
        assert r.stderr == f"** Crash log is appended to file {home}/.afni.crashlog\n"
    assert len(entries(cache)) == 1
    # the first run's crash log is in its HOME; the digest of the second's (empty) is the same
    assert (homes[0] / ".afni.crashlog").is_file()


def test_afni_family_reads_home_by_its_contents(cache, fake, workdir, tmp_path):
    _d, src, dst = workdir()
    home1, home2 = tmp_path / "h1", tmp_path / "h2"
    home1.mkdir()
    home2.mkdir()

    def k(home: Path, **extra: str) -> str:
        env = env_for(HOME=str(home), AFNI_DONT_LOGFILE="YES", **extra)
        return key.prepare(
            key.program_identity(fake, env), [str(src), str(dst)], env, family="afni"
        ).key

    assert k(home1) == k(home2)  # two empty homes
    # Intel's OpenMP variables (set by libraries the harness imports): not read by libgomp
    assert k(home1, KMP_DUPLICATE_LIB_OK="True", KMP_INIT_AT_FORK="FALSE") == k(home1)
    assert k(home1, OMP_NUM_THREADS="2") != k(home1)
    (home2 / ".afnirc").write_text("AFNI_X = YES\n")
    assert k(home1) != k(home2)


def test_gzip_inputs_count_by_their_decompressed_content(cache, fake, workdir):
    d1, _, dst1 = workdir()
    d2, _, dst2 = workdir()
    a, b = d1 / "x.nii.gz", d2 / "x.nii.gz"
    a.write_bytes(gzip.compress(b"voxels", mtime=1))
    b.write_bytes(gzip.compress(b"voxels", mtime=2, compresslevel=1))
    assert a.read_bytes() != b.read_bytes()
    assert prepared(fake, a, dst1).key == prepared(fake, b, dst2).key
    b.write_bytes(gzip.compress(b"other voxels", mtime=2))
    hashing.clear_memo()
    assert prepared(fake, a, dst1).key != prepared(fake, b, dst2).key


def test_gunzip_digest_of_odd_files(tmp_path):
    two = tmp_path / "two.gz"
    two.write_bytes(gzip.compress(b"ab") + gzip.compress(b"cd"))
    one = tmp_path / "one.gz"
    one.write_bytes(gzip.compress(b"abcd"))
    assert hashing.sha256_content(two) == hashing.sha256_content(one)
    truncated = tmp_path / "truncated.gz"
    truncated.write_bytes(gzip.compress(b"abcd" * 1000)[:-12])
    assert hashing.sha256_content(truncated) == hashing.sha256_file(truncated)
    plain = tmp_path / "plain.gz"
    plain.write_bytes(b"not gzip at all")
    assert hashing.sha256_content(plain) == hashing.sha256_file(plain)


def test_the_hash_memo_sees_a_changed_file(tmp_path):
    p = tmp_path / "f"
    p.write_bytes(b"one")
    first = hashing.sha256_file(p)
    st = p.stat()
    p.write_bytes(b"two")
    os.utime(p, ns=(st.st_atime_ns, st.st_mtime_ns + 1000))
    assert hashing.sha256_file(p) != first


def test_suffixes_and_companions(tmp_path):
    assert key.suffix("sub-01_T1w.nii.gz") == ".nii.gz"
    assert key.suffix("anat+orig.HEAD") == "+orig.HEAD"
    assert key.suffix("x.1D") == ".1D"
    assert key.suffix("transform0GenericAffine.mat") == ".mat"
    (tmp_path / "a.hdr").write_bytes(b"h")
    (tmp_path / "a.img").write_bytes(b"i")
    assert key.companions(tmp_path / "a.hdr") == [tmp_path / "a.img"]
    assert key.suffix("x.gipl.gz") == ".gipl.gz"
    # ITK's headers with their voxels apart: Stimulate by its name, the others name them inside.
    for name in ("s.spr", "s.sdt", "t.sdt", "m.mhd", "slice1.raw", "slice2.raw", "m.zraw"):
        (tmp_path / name).write_bytes(b"x")
    assert key.companions(tmp_path / "s.spr") == [tmp_path / "s.sdt"]
    raws = [tmp_path / n for n in ("m.zraw", "slice1.raw", "slice2.raw")]
    assert key.companions(tmp_path / "m.mhd") == raws


def test_hdf5_files_are_compared_by_content_whatever_their_name(tmp_path):
    h5py = pytest.importorskip("h5py")
    for name, value in (("a.hdf", 1), ("b.hdf", 1), ("c.hdf", 2)):
        with h5py.File(tmp_path / name, "w") as f:
            f.create_dataset("x", data=value, track_times=True)
    same, _ = compare.same_file(tmp_path / "a.hdf", tmp_path / "b.hdf")
    assert same
    same, _ = compare.same_file(tmp_path / "a.hdf", tmp_path / "c.hdf")
    assert not same


# ------------------------------------------------------------------------------------------------
# Storing and replaying


def test_a_run_is_stored_then_replayed_with_this_runs_paths(cache, fake, workdir):
    _d1, src1, dst1 = workdir(b"abc")
    first = run(fake, src1, dst1)
    assert not first.cached and first.returncode == 0
    (e,) = entries(cache)
    assert e["confirmations"] == 1 and e["required"] == 1
    _d2, src2, dst2 = workdir(b"abc", "renamed.nii")
    oc.begin_case("another case")  # a case that ran it already would run it again
    second = run(fake, src2, dst2)
    assert second.cached
    assert second.stdout == f"read {src2} wrote {dst2}\n"
    assert second.stderr == "note: renamed.nii\n"
    assert dst2.read_bytes() == b"cba"
    tally = oc.end_case()
    assert (tally.served, tally.ran) == (1, 0)


def test_stdout_bytes_are_what_subprocess_text_mode_gives(cache, tmp_path, workdir):
    prog = make_program(tmp_path / "bin", "import sys\nsys.stdout.write('a\\r\\nb\\rc\\xe9')\n")
    _d, _src, _dst = workdir()
    r = oc.run([prog], env=env_for(), policy=ONE)
    assert r.stdout == "a\nb\nc\xe9"
    oc.begin_case("another case")
    again = oc.run([prog], env=env_for(), policy=ONE)
    assert again.cached and again.stdout_bytes == r.stdout_bytes


def test_off_mode_never_reads_nor_writes(cache, fake, workdir):
    with oc.using("off"):
        _d, src, dst = workdir()
        assert not run(fake, src, dst).cached
        assert not run(fake, src, dst).cached
    assert entries(cache) == []


def test_exit_status_and_failures_are_cached(cache, fake, workdir):
    _d, src, dst = workdir()
    r = run(fake, src, dst, "--exit", "3")
    assert r.returncode == 3
    _d2, src2, dst2 = workdir()
    oc.begin_case("another case")
    again = run(fake, src2, dst2, "--exit", "3")
    assert again.cached and again.returncode == 3


def test_a_command_not_found_is_never_stored_nor_served(cache, fake, workdir):
    _d, src, dst = workdir()
    assert run(fake, src, dst, "--exit", "127").returncode == 127
    assert entries(cache) == []  # PATH decides it, and the key leaves PATH out
    stored = run(fake, *workdir()[1:], "--exit", "3")
    assert stored.returncode == 3
    (e,) = entries(cache)
    e["result"]["returncode"] = 127  # an entry stored so before 2026-11-02
    cache.write(e)
    oc.begin_case("another case")
    assert not run(fake, *workdir()[1:], "--exit", "3").cached


needs_time = pytest.mark.skipif(not Path(oc.TIME).is_file(), reason="GNU time is not installed")


@needs_time
def test_a_peak_is_measured_kept_and_served(cache, fake, workdir):
    assert run(fake, *workdir(b"abc")[1:]).peak_mib is None  # stored without a peak
    oc.begin_case("a memory test")
    first = run(fake, *workdir(b"abc")[1:], peak=True)  # no peak in its entry: it runs, keeps one
    assert not first.cached and first.peak_mib > 0 and first.peaks_kept == 1
    assert first.stderr == "note: in.nii\n" and first.returncode == 0  # the program's own
    oc.begin_case("the memory test again")
    served = run(fake, *workdir(b"abc")[1:], peak=True)
    assert served.cached and served.peaks_kept == 1
    assert served.peak_mib == pytest.approx(first.peak_mib, abs=1e-3)
    (e,) = entries(cache)
    assert len(e["peaks"]) == 1 and len(e["peaks"][0]["machine"]) == 16


@needs_time
def test_a_refresh_keeps_the_newest_three_peaks(cache, fake, workdir):
    with oc.using("refresh"):
        kept = [run(fake, *workdir(b"abc")[1:], peak=True).peaks_kept for _ in range(4)]
    assert kept == [1, 2, 3, 3]
    (e,) = entries(cache)
    assert len(e["peaks"]) == 3


@needs_time
def test_a_peak_run_that_ends_by_a_signal_keeps_its_status(cache, tmp_path, workdir):
    prog = make_program(
        tmp_path / "bin", "import os, signal\nos.kill(os.getpid(), signal.SIGSEGV)\n", "crash"
    )
    r = oc.run([prog], env=env_for(), policy=ONE, peak=True)
    assert r.returncode == -signal.SIGSEGV and r.peak_mib > 0 and r.peaks_kept == 0
    assert entries(cache) == []  # a crash is never stored


def test_outputs_named_only_by_a_declared_place(cache, fake, workdir):
    d, src, dst = workdir()
    extra = d / "out" / "second.nii"
    r = run(fake, src, dst, "--also", extra)
    assert r.returncode == 0
    d2, src2, dst2 = workdir()
    extra2 = d2 / "out" / "second.nii"
    oc.begin_case("another case")
    again = run(fake, src2, dst2, "--also", extra2)
    assert again.cached and extra2.read_bytes() == b"second output"


def test_a_file_written_outside_the_places_is_never_stored(
    cache, fake, workdir, tmp_path, monkeypatch
):
    _d, src, dst = workdir()
    # (a current folder of its own: a file in the checkout's would be seen by every test that runs beside this one)
    here = tmp_path / "current"
    here.mkdir()
    monkeypatch.chdir(here)
    run(fake, src, dst, "--stray", ".lx-oracle-cache-stray-test")
    assert (here / ".lx-oracle-cache-stray-test").is_file()
    assert entries(cache) == []
    assert any("outside the places" in why for why in oc.end_case().fresh)


def test_outputs_that_hold_a_temporary_path_are_never_stored(cache, fake, workdir):
    _d, src, dst = workdir()
    run(fake, src, dst, "--write-own-path", "1")
    assert entries(cache) == []


def test_nifti_extensions_may_hold_paths_when_the_policy_says_so(cache, fake, workdir):
    _d, src, dst = workdir()
    nii = dst.with_name("out.nii")
    policy = oc.Policy(threads=1, family="afni", nifti_extensions="test: not compared")
    run(fake, src, nii, "--write-own-path", "1", policy=policy)
    assert len(entries(cache)) == 1


# ------------------------------------------------------------------------------------------------
# What is never cached


def test_a_never_policy_always_runs(cache, fake, workdir):
    _d, src, dst = workdir()
    for _ in range(2):
        r = run(fake, src, dst, policy=oc.Policy(threads=1, never="the test says so"))
        assert not r.cached
    assert entries(cache) == []
    assert oc.end_case().fresh == {"never cached: the test says so": 2}


def test_programs_that_vary_above_one_thread_are_never_cached(cache, tmp_path, workdir):
    prog = make_program(tmp_path / "bin", name="antsRegistration")
    _d, src, dst = workdir()
    run(prog, src, dst, policy=oc.Policy(threads=4))
    assert entries(cache) == []
    run(prog, src, dst, policy=oc.Policy(threads=1))
    assert len(entries(cache)) == 1


def test_above_one_thread_a_run_is_served_after_three_identical_runs(cache, fake, workdir):
    four = oc.Policy(threads=4, family="itk")
    served = []
    for _ in range(4):
        oc.begin_case("a case")
        _d, src, dst = workdir()
        served.append(run(fake, src, dst, policy=four).cached)
    assert served == [False, False, False, True]
    (e,) = entries(cache)
    assert e["confirmations"] == 3 == e["required"]


def test_an_unknown_thread_count_needs_confirmations_and_keys_the_cpus(cache, fake, workdir):
    _d, src, dst = workdir()
    run(fake, src, dst, policy=oc.Policy(threads=None))
    (e,) = entries(cache)
    assert e["required"] == oc.CONFIRMATIONS and "cpus" in e["parts"]["machine"]


def test_crashes_and_timeouts_are_never_stored(cache, fake, workdir):
    _d, src, dst = workdir()
    crash = run(fake, src, dst, "--crash")
    assert crash.returncode < 0
    hang = run(fake, src, dst, "--sleep", "30", timeout=0.5)
    assert hang.timed_out and hang.returncode is None
    assert entries(cache) == []
    fresh = oc.end_case().fresh
    assert any("signal" in w for w in fresh) and any("timed out" in w for w in fresh)


def test_a_case_that_runs_a_command_again_runs_it_and_compares(cache, fake, workdir):
    run(fake, *workdir()[1:])
    oc.end_case()
    oc.begin_case("measures its spread")
    first = run(fake, *workdir()[1:])  # each run in a directory of its own, as the suites do
    second = run(fake, *workdir()[1:])
    assert first.cached and not second.cached
    again = "the case runs it again (served once 3 runs agree)"
    assert oc.end_case().fresh == {again: 1}
    (e,) = entries(cache)
    assert [h["event"] for h in e["history"]] == ["same"]
    # once three runs agreed, a case that runs it again is served it too
    oc.begin_case("a later run of the case")
    assert run(fake, *workdir()[1:]).cached
    assert not run(fake, *workdir()[1:]).cached
    oc.begin_case("and the next")
    assert run(fake, *workdir()[1:]).cached
    assert run(fake, *workdir()[1:]).cached
    assert core.identical_runs(cache.read(e["key"])) == 3


def test_a_rewritten_input_is_replayed_onto_this_runs_input(cache, fake, workdir):
    """Two runs with the same key whose rewritten input has another name (the key names
    inputs by content): the replay writes this run's file, not the stored run's name."""
    _d, src, dst = workdir()
    first = dst.with_name("first-name.nii")
    first.write_bytes(b"there before")
    run(fake, src, first)
    (e,) = entries(cache)
    assert [(o["place"], o["path"]) for o in e["result"]["outputs"]] == [("in1", "")]
    oc.begin_case("another name")
    _d2, src2, dst2 = workdir()
    second = dst2.with_name("second-name.nii")
    second.write_bytes(b"there before")
    assert run(fake, src2, second).cached
    assert second.read_bytes() == b"dlrow olleh"
    assert not second.with_name("first-name.nii").exists()


def test_an_output_there_before_the_run_is_an_input(cache, fake, workdir):
    """A file the arguments name that exists is an input (its content is in the key), and the
    run may write it: its rewrite is captured and put back."""
    _d, src, dst = workdir()
    dst.write_bytes(b"there before")
    run(fake, src, dst)
    (e,) = entries(cache)
    assert len(e["parts"]["inputs"]) == 2
    assert [(o["place"], o["path"]) for o in e["result"]["outputs"]] == [("in1", "")]
    oc.begin_case("again")
    _d2, src2, dst2 = workdir()
    dst2.write_bytes(b"there before")
    assert run(fake, src2, dst2).cached
    assert dst2.read_bytes() == b"dlrow olleh"


def test_a_varying_original_run_twice_in_a_case_is_a_finding(cache, fake, workdir, capsys):
    run(fake, *workdir()[1:], "--random")
    run(fake, *workdir()[1:], "--random")  # the same command, again in the case: compared
    tally = oc.end_case()
    assert len(tally.differences) == 1
    (e,) = entries(cache)
    assert e["disputed"]
    assert "ORACLE CACHE" in capsys.readouterr().err
    oc.begin_case("later")
    assert not run(fake, *workdir()[1:], "--random").cached  # a disputed entry is never served


def test_policy_rules():
    assert oc.ants_seed_never("antsRegistration", ["-d", "3"], {}) != ""
    assert oc.ants_seed_never("antsRegistration", ["-d", "3"], {"ANTS_RANDOM_SEED": "1"}) == ""
    assert oc.ants_seed_never("antsRegistration", ["--random-seed", "5"], {}) == ""
    assert oc.ants_seed_never("antsAI", ["-m", "Mattes[f,m,32,Regular,0.25]"], {}) == ""
    assert "ANTS-58" in oc.ants_seed_never("antsAI", ["-m", "Mattes[f,m,32,Random,0.25]"], {})
    assert "ANTS-58" in oc.ants_seed_never("antsAI", ["--random-seed", "0"], {})
    assert oc.ants_seed_never("Atropos", ["-d", "3"], {}) != ""
    assert oc.ants_seed_never("Atropos", ["-r", "0"], {}) == ""
    assert oc.ants_seed_never("Atropos", ["--use-random-seed", "1"], {}) != ""
    assert oc.never_for("an expected divergence (ANTS-72): two runs differ").startswith("ANTS-72")
    assert oc.never_for("ANTS-32 corrected", "no defect") == ""
    assert oc.itk_threads({"ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": "4", "NSLOTS": "8"}) == 4
    assert oc.itk_threads({"NSLOTS": "8"}) == 8
    assert oc.itk_threads({}) is None
    assert oc.decide(oc.Policy(threads=4), "DenoiseImage").cache is False
    assert oc.decide(oc.Policy(threads=1), "DenoiseImage").cache is True


def test_the_suites_case_rules():
    """Each runner's per-case rule (docs/validation/oracle-cache.md, the table of rules)."""
    pytest.importorskip("larmorx_testdata")
    from larmorx_validation.parity import afni_replica, ants_atropos, ants_programs
    from larmorx_validation.parity import ants_registration as reg

    c = ants_programs.AntsCase("x", "c", "d", "ImageMath", ())
    assert ants_programs.case_never(c) == ""
    assert "never wrote" in ants_programs.case_never(
        ants_programs.AntsCase("x", "c", "d", "ImageMath", (), undefined_values="ANTS-28")
    )
    r = reg.RegCase("x", "c", "SyN then Affine (ANTS-72)", ())
    assert reg.case_never(r).startswith("ANTS-72")
    assert reg.case_never(reg.RegCase("x", "c", "d", (), expect="hang")) != ""
    assert reg.case_never(reg.RegCase("x", "c", "d", ())) == ""
    a = ants_atropos.AtroposCase("x", "c", "d", (), expect="random")
    assert ants_atropos.case_never(a) != ""
    s = afni_replica.Scenario(("{0}",), ("in",), ("out.nii",), undefined="AFNI-45")
    assert "never wrote" in afni_replica.case_never(s)
    assert afni_replica.case_never(afni_replica.Scenario(("{0}",), ("in",), ("o",))) == ""


# ------------------------------------------------------------------------------------------------
# refresh and verify


def test_refresh_reports_a_difference_and_keeps_both(cache, fake, workdir, monkeypatch, capsys):
    run(fake, *workdir()[1:])
    oc.end_case()
    oc.begin_case("refresh")
    with oc.using("refresh"):
        r = run(fake, *workdir()[1:])
        assert not r.cached
        oc.begin_case("refresh, later")
        # FAKE_SEED is not in the key: what refresh is there to catch
        run(fake, *workdir()[1:], env=env_for(FAKE_SEED="drift"))
    tally = oc.end_case()
    assert len(tally.differences) == 1
    (e,) = entries(cache)
    assert e["disputed"] and [h["event"] for h in e["history"]] == ["refreshed", "differs"]
    disputes = list((cache.root / "disputes").glob("*/*.json"))
    assert len(disputes) == 1
    record = json.loads(disputes[0].read_text())
    assert record["stored"]["outputs"][0]["sha256"] != record["fresh"]["outputs"][0]["sha256"]
    assert cache.has_blob(record["stored"]["outputs"][0]["sha256"])
    assert cache.has_blob(record["fresh"]["outputs"][0]["sha256"])
    findings = (cache.root / "findings.jsonl").read_text().splitlines()
    assert len(findings) == 1 and json.loads(findings[0])["key"] == e["key"]
    assert "ORACLE CACHE" in capsys.readouterr().err


def test_verify_finds_drift_the_key_misses(cache, fake, workdir, tmp_path, monkeypatch):
    from larmorx_validation.oracle_cache import rerun

    secret = tmp_path / "secret"
    secret.write_bytes(b"one")
    _d, src, dst = workdir()
    run(fake, src, dst, env=env_for(FAKE_SECRET=str(secret)))
    (e,) = entries(cache)
    monkeypatch.setenv("FAKE_SECRET", str(secret))
    assert rerun.rerun(cache, e).status == "same"
    secret.write_bytes(b"two")  # read by the program, not part of the key
    outcome = rerun.rerun(cache, cache.read(e["key"]))
    assert outcome.status == "differs"
    assert cache.read(e["key"])["disputed"]


def test_verify_puts_inputs_back_where_they_were(cache, fake, workdir):
    """A run in its working directory, naming its files relative to it, one of them there
    already (AFNI's ``-prefix`` over an existing file): ``verify`` makes the same layout."""
    from larmorx_validation.oracle_cache import rerun

    d, _src, _dst = workdir()
    (d / "out.nii").write_bytes(b"there before")
    r = oc.run([fake, "in.nii", "out.nii"], env=env_for(), cwd=d, policy=ONE)
    assert r.returncode == 0 and r.stdout == "read in.nii wrote out.nii\n"
    (e,) = entries(cache)
    assert [i["relative"] for i in e["inputs"]] == ["in.nii", "out.nii"]
    assert [i["at"] for i in e["inputs"]] == ["{cwd}/in.nii", "{cwd}/out.nii"]
    assert rerun.rerun(cache, e).status == "same"
    oc.begin_case("served")
    d2, _s, _d = workdir()
    (d2 / "out.nii").write_bytes(b"there before")
    again = oc.run([fake, "in.nii", "out.nii"], env=env_for(), cwd=d2, policy=ONE)
    assert again.cached and (d2 / "out.nii").read_bytes() == b"dlrow olleh"


#: An original that finds its input by a stem, as FSL's programs do (``bet in out`` reads
#: ``in.nii.gz``): ``stem STEM OUT`` writes OUT from STEM.nii.
STEM = """\
    import sys
    data = open(sys.argv[1] + ".nii", "rb").read()
    open(sys.argv[2], "wb").write(data[::-1])
"""


def test_inputs_the_arguments_do_not_name_count_by_their_content(cache, tmp_path, workdir):
    """A file the program reads that its arguments do not name (``inputs=``) is in the key by
    its content, is served only for the same content, and ``verify`` puts it back."""
    from larmorx_validation.oracle_cache import rerun

    prog = make_program(tmp_path / "stem-bin", STEM, "stem")

    def go(content: bytes, case: str):
        oc.begin_case(case)
        d, src, _dst = workdir(content, "in.nii")
        r = oc.run([prog, "in", "out.nii"], env=env_for(), cwd=d, policy=ONE, inputs=[src])
        return r, (d / "out.nii").read_bytes()

    first, out1 = go(b"first", "a")
    assert not first.cached and out1 == b"tsrif"
    second, out2 = go(b"second", "b")
    assert not second.cached and out2 == b"dnoces"
    third, out3 = go(b"first", "c")
    assert third.cached and out3 == b"tsrif"
    assert len(entries(cache)) == 2
    for e in entries(cache):
        assert [i["at"] for i in e["inputs"]] == ["{cwd}/in.nii"]
        assert rerun.rerun(cache, e).status == "same"
    with pytest.raises(key.Uncacheable):
        key.prepare({}, ["x"], env_for(), cwd=tmp_path, inputs=[tmp_path / "missing.nii"])


def test_resolve_serves_a_false_alarm_again_and_logs_it(cache, fake, workdir, capsys):
    from larmorx_validation.__main__ import main

    run(fake, *workdir()[1:], "--random")
    run(fake, *workdir()[1:], "--random")  # differs: disputed
    (e,) = entries(cache)
    assert e["disputed"]
    assert main(["oracle-cache", "resolve", e["key"][:12], "--reason", "a test"]) == 0
    resolved = cache.read(e["key"])
    assert "disputed" not in resolved and resolved["history"][-1]["event"] == "resolved"
    lines = (cache.root / "findings.jsonl").read_text().splitlines()
    assert len(lines) == 2 and json.loads(lines[-1])["event"] == "resolved"
    assert list((cache.root / "disputes").glob("*/*.json"))  # the dispute's record stays
    assert main(["oracle-cache", "resolve", "ffff", "--reason", "none"]) == 1


def test_verify_names_an_input_as_it_was_written(cache, fake, workdir):
    """An input named by a path that is not normal (``a/sub/../x``), as AFNI's suite does: the
    program prints it so, and ``verify`` writes it so again."""
    from larmorx_validation.oracle_cache import rerun

    d, src, dst = workdir()
    (d / "sub").mkdir()
    odd = f"{d}/sub/../{src.name}"
    r = oc.run([fake, odd, dst], env=env_for(), policy=ONE)
    assert r.stdout == f"read {odd} wrote {dst}\n"
    (e,) = entries(cache)
    assert e["inputs"][0]["written"].endswith("/sub/../in.nii")
    assert rerun.rerun(cache, e).status == "same"
    # the same file named normally is another key (the program prints another path)
    d2, src2, dst2 = workdir()
    (d2 / "sub").mkdir()
    assert prepared(fake, Path(f"{d2}/sub/../{src2.name}"), dst2).key == e["key"]
    assert prepared(fake, src2, dst2).key != e["key"]


def test_verify_lays_the_folders_of_a_run_as_they_stood(cache, fake, workdir):
    """Inputs in a folder of the working directory, or beside it, named from there (``w/a.ae``,
    ``../batch/x``): each folder is a place of its own, and ``verify`` puts it where the name
    leads (until 2026-12-24 it stood elsewhere: a good entry was disputed)."""
    from larmorx_validation.oracle_cache import rerun

    d, _src, _dst = workdir()
    for folder, name in (("w", "w/in.nii"), ("sub/deep", "sub/deep/in.nii"), ("../beside", None)):
        (d / folder).mkdir(parents=True)
        (d / folder / "in.nii").write_bytes(folder.encode())
        name = name or f"{folder}/in.nii"
        r = oc.run([fake, name, "out.nii"], env=env_for(), cwd=d, policy=ONE)
        assert r.returncode == 0 and r.stdout == f"read {name} wrote out.nii\n"
    (d / "made").mkdir()  # a folder without inputs: found by its name
    oc.run(
        [fake, "w/in.nii", "made/out.nii"], env=env_for(), cwd=d, outputs=[d / "made"], policy=ONE
    )
    stored = entries(cache)
    assert len(stored) == 4
    for e in stored:
        assert rerun.rerun(cache, e).status == "same", e["command"]
        for p in e["places"]:  # as an entry of before: without the places' own word for it
            p.pop("inside", None)
        assert rerun.rerun(cache, e).status == "same", e["command"]


def test_verify_starts_a_program_by_the_name_the_suite_used(cache, tmp_path, workdir, monkeypatch):
    """An original that prints its command line prints the name it was started by."""
    from larmorx_validation.oracle_cache import rerun

    name = Path(sys.executable).name
    monkeypatch.setenv("PATH", f"{Path(sys.executable).parent}:{os.environ['PATH']}")
    d, _src, _dst = workdir()
    words = ["-c", "import sys; print(sys.orig_argv[0]); open(sys.argv[1], 'w')", "out.txt"]
    r = oc.run([name, *words], env=env_for(), cwd=d, policy=ONE)
    assert r.stdout == f"{name}\n"
    (e,) = entries(cache)
    assert rerun.rerun(cache, e).status == "same"
    e["command"] = e["command"].replace(name, "another", 1)  # not its name: by its path
    assert rerun.rerun(cache, e).status == "differs"


def test_folders_closed_or_empty_count_and_are_made_again(cache, tmp_path, workdir):
    """A folder the run may not write into is in the key (until 2026-12-24 the run that fails
    there shared the key of the one that does not); an empty folder no input names is made again;
    ``/dev/stdout`` is no input, whatever the harness's own output goes to."""
    from larmorx_validation.oracle_cache import rerun

    prog = make_program(
        tmp_path / "bin",
        """\
        import sys
        try:
            open("sub/made/out.txt", "w").write("x")
        except OSError as e:
            print(e.strerror)
            sys.exit(3)
        """,
        "writes",
    )

    def go(mode: int):
        d, _src, _dst = workdir()
        (d / "sub" / "made").mkdir(parents=True)
        (d / "sub" / "made").chmod(mode)
        try:
            return oc.run([prog, "sub", "/dev/stdout"], env=env_for(), cwd=d, policy=ONE)
        finally:
            (d / "sub" / "made").chmod(0o755)

    assert go(0o755).returncode == 0
    if os.geteuid() == 0:
        pytest.skip("root writes into any folder")
    closed = go(0o555)
    assert closed.returncode == 3 and not closed.cached
    stored = entries(cache)
    assert len(stored) == 2
    assert sorted(e["parts"].get("closed", []) for e in stored) == [[], ["{cwd}/sub/made"]]
    for e in stored:
        assert e["empty"] == ["{cwd}/out", "{cwd}/sub/made"]
        assert e["template"] == ["sub", "/dev/stdout"]
        assert rerun.rerun(cache, e).status == "same"


#: An original that prints FreeSurfer's lines about its run, and a result.
RUN_REPORT = """\
    import os, sys
    n = os.environ["FAKE_N"]
    print("result", os.environ.get("FAKE_RESULT", "1"))
    print(f"mri_x utimesec    {n}.5\\nru_maxrss {n}\\n#VMPC# mri_x VmPeak  {n}")
    print(f"FSRUNTIME@ mri_x  0.0{n} hours 1 threads\\nx took 1.{n} minutes")
"""


def test_a_freesurfer_runs_clock_and_memory_are_no_dispute(cache, tmp_path, workdir):
    """The lines about the run are masked for every FreeSurfer entry, whether or not the suite
    that stored it named them; a result is not. A dispute can be judged again from its two kept
    results, and one that stands is explained: it stays unserved."""
    from larmorx_validation.__main__ import main
    from larmorx_validation.oracle_cache import compare, rerun

    prog = make_program(tmp_path / "bin", RUN_REPORT, "mri_x")
    policy = oc.Policy(threads=1, family="itk", formats="freesurfer")

    def go(**extra):
        return oc.run([prog, workdir()[1]], env=env_for(**extra), policy=policy)

    oc.begin_case("a")
    go(FAKE_N="1")
    go(FAKE_N="2")  # the case asks again: run and compared
    (e,) = entries(cache)
    assert not e.get("disputed") and e["history"][-1]["event"] == "same"
    go(FAKE_N="3", FAKE_RESULT="2")
    (e,) = entries(cache)
    assert e["disputed"]["differences"] == ["stdout: line 1: stored 'result 1', now 'result 2'"]
    assert rerun.recorded_differences(cache, e) == e["disputed"]["differences"]
    key12 = e["key"][:12]
    assert main(["oracle-cache", "resolve", key12, "--recorded", "--reason", "no"]) == 1
    assert main(["oracle-cache", "explain", key12, "--reason", "it varies"]) == 0
    e = cache.read(e["key"])
    assert e["disputed"]["reason"] == "it varies" and e["history"][-1]["event"] == "explained"
    assert main(["oracle-cache", "explain", "ffff", "--reason", "none"]) == 1
    # a difference the comparison leaves out since: judged from the record, nothing run
    e["policy"]["volatile"] = ["(?<=result )\\d"]
    cache.write(e)
    assert rerun.recorded_differences(cache, e) == []
    assert main(["oracle-cache", "resolve", key12, "--recorded", "--reason", "masked"]) == 0
    assert "disputed" not in cache.read(e["key"])
    assert compare.run_lines("") == ()


def test_verify_skips_an_entry_whose_program_changed(cache, fake, workdir):
    from larmorx_validation.oracle_cache import rerun

    _d, src, dst = workdir()
    run(fake, src, dst)
    (e,) = entries(cache)
    fake.write_text(fake.read_text() + "\n# rebuilt\n")
    hashing.clear_memo()
    assert rerun.rerun(cache, e).status == "skipped"


def test_verify_command(cache, fake, workdir, capsys):
    from larmorx_validation.__main__ import main

    for content in (b"a", b"b", b"c"):
        _d, src, dst = workdir(content)
        run(fake, src, dst)
    assert main(["oracle-cache", "verify", "--sample", "2", "--seed", "1"]) == 0
    out = capsys.readouterr().out
    assert "2 same" in out
    assert main(["oracle-cache", "stats"]) == 0
    assert "3 entries: 3 served" in capsys.readouterr().out


def test_confirm_command_serves_runs_above_one_thread(cache, fake, workdir, capsys):
    from larmorx_validation.__main__ import main

    _d, src, dst = workdir()
    run(fake, src, dst, policy=oc.Policy(threads=2, family="itk"))
    assert main(["oracle-cache", "confirm"]) == 0
    (e,) = entries(cache)
    assert e["confirmations"] == e["required"] == oc.CONFIRMATIONS
    oc.begin_case("served")
    _d2, src2, dst2 = workdir()
    assert run(fake, src2, dst2, policy=oc.Policy(threads=2, family="itk")).cached


# ------------------------------------------------------------------------------------------------
# Atomic writes and concurrent workers


def test_atomic_write_leaves_nothing_on_failure(tmp_path, monkeypatch):
    target = tmp_path / "x" / "entry.json"
    store.write_atomic(target, b"first")

    def boom(*a, **k):
        raise OSError("disk full")

    monkeypatch.setattr(store.os, "replace", boom)
    with pytest.raises(OSError):
        store.write_atomic(target, b"second")
    assert target.read_bytes() == b"first"
    assert [p.name for p in target.parent.iterdir()] == ["entry.json"]


#: One worker: the fake program through the cache (``python -c``, another process).
WORKER = """
import sys
from larmorx_validation import oracle_cache as oc
from larmorx_validation.oracle_cache.selftest import env_for
oc.begin_case("worker")
r = oc.run(sys.argv[1:4], env=env_for(), policy=oc.Policy(threads=int(sys.argv[4]), family="itk"))
print("served" if r.cached else "ran", r.returncode)
"""


def test_concurrent_workers_store_one_entry(cache, fake, workdir):
    """Six processes run the same command at once (as ``--jobs`` workers can): one entry, never
    a torn file, and every run that ran either wrote it or confirmed it."""
    procs = []
    for _ in range(6):
        _d, src, dst = workdir(b"shared input")
        procs.append(
            subprocess.Popen(
                [sys.executable, "-c", WORKER, str(fake), str(src), str(dst), "2"],
                stdout=subprocess.PIPE,
                text=True,
                env={**os.environ, "PYTHONPATH": os.pathsep.join(sys.path)},
            )
        )
    outs = [p.communicate(timeout=120)[0].split() for p in procs]
    assert all(p.returncode == 0 for p in procs) and all(o[1] == "0" for o in outs)
    (e,) = entries(cache)
    assert not e.get("disputed")
    ran = sum(o[0] == "ran" for o in outs)
    assert ran >= 1
    assert e["confirmations"] == min(ran, e["required"])
    assert not [p for p in cache.root.rglob("*") if p.name.endswith(".tmp")]


def test_jobs_workers_through_the_harness(cache, fake):
    """``parity --jobs``: the cases in spawned workers, their tallies summed in the parent."""
    from larmorx_validation.__main__ import oracle_summary
    from larmorx_validation.parity import harness

    suite = fake_suite(str(fake))
    factory = Factory(str(fake), str(cache.root))
    first = harness.run(suite, "smoke", jobs=3, factory=factory)
    assert [r.status for r in first] == ["pass"] * 4
    second = harness.run(suite, "smoke", jobs=3, factory=factory)
    assert [r.status for r in second] == ["pass"] * 4
    assert (oracle_summary(first, "use")["ran"], oracle_summary(first, "use")["served"]) == (4, 0)
    summary = oracle_summary(second, "use")
    assert (summary["served"], summary["ran"]) == (4, 0)
    assert summary["location"]  # named in the record's header


# ------------------------------------------------------------------------------------------------
# Comparing runs, and the records


def test_same_file_ignores_compression_and_optionally_nifti_extensions(tmp_path):
    a, b = tmp_path / "a.nii.gz", tmp_path / "b.nii.gz"
    a.write_bytes(gzip.compress(b"data", mtime=1))
    b.write_bytes(gzip.compress(b"data", mtime=2))
    assert compare.same_file(a, b)[0]
    import numpy as np

    header = bytearray(348)
    header[:4] = (348).to_bytes(4, "little")
    header[344:348] = b"n+1\x00"

    def nifti(ext: bytes) -> bytes:
        h = bytearray(header)
        h[108:112] = np.array([352 + len(ext)], "<f4").tobytes()
        return bytes(h) + b"\x00" * 4 + ext + b"VOXELS"

    x, y = tmp_path / "x.nii", tmp_path / "y.nii"
    x.write_bytes(nifti(b"ext one"))
    y.write_bytes(nifti(b"another extension"))
    assert not compare.same_file(x, y)[0]
    assert compare.same_file(x, y, nifti_extensions=False)[0]


def test_volatile_text_is_masked():
    a = b"ITK ERROR: Filter(0x55d1aa)\nElapsed time (stage 0): 1.234\nElapsed = 0.5 sec\n"
    b = b"ITK ERROR: Filter(0x7f00bb)\nElapsed time (stage 0): 9.87\nElapsed = 1.25 sec\n"
    assert compare.mask(a) == compare.mask(b)
    assert compare.mask(b"value 1.0") != compare.mask(b"value 2.0")
    # antsRegistration's DIAGNOSTIC lines: the times masked, the metric and convergence kept
    d1 = b" 2DIAGNOSTIC,     1, -1.154460330281e+00, 1.797693134862e+308, 1.6401e-03, 1.6401e-03, "
    d2 = b" 2DIAGNOSTIC,     1, -1.154460330281e+00, 1.797693134862e+308, 1.1749e-03, 1.1749e-03, "
    d3 = b" 2DIAGNOSTIC,     1, -1.154460330299e+00, 1.797693134862e+308, 1.6401e-03, 1.6401e-03, "
    assert compare.mask(d1) == compare.mask(d2)
    assert compare.mask(d1) != compare.mask(d3)


def test_a_minc_files_stamp_is_no_part_of_it(tmp_path):
    h5py = pytest.importorskip("h5py")
    for name, group, stamp, value in (
        ("a.mnc", "minc-2.0", b"me:here:2026.01.01", 1),
        ("b.mnc", "minc-2.0", b"me:here:2026.01.02", 1),
        ("c.mnc", "minc-2.0", b"me:here:2026.01.01", 2),
        ("a.h5", "x", b"me:here:2026.01.01", 1),
        ("b.h5", "x", b"me:here:2026.01.02", 1),
    ):
        with h5py.File(tmp_path / name, "w") as f:
            f.create_group(group).attrs["ident"] = stamp
            f[group].create_dataset("image", data=value)
    assert compare.same_file(tmp_path / "a.mnc", tmp_path / "b.mnc")[0]
    assert not compare.same_file(tmp_path / "a.mnc", tmp_path / "c.mnc")[0]
    assert not compare.same_file(tmp_path / "a.h5", tmp_path / "b.h5")[0]


def test_hdf5_strings_compare_by_their_contents(tmp_path):
    """Variable-length strings: their array's bytes are object pointers, never compared."""
    h5py = pytest.importorskip("h5py")
    paths = []
    for name in ("a.h5", "b.h5"):
        path = tmp_path / name
        with h5py.File(path, "w") as f:
            f.create_dataset("TransformGroup/0/TransformType", data=["AffineTransform_double_3_3"])
            f.attrs["note"] = ["x", "y"]
        paths.append(path)
    assert compare.same_file(*paths)[0]


def test_hdf5_outputs_compare_by_their_datasets(tmp_path):
    h5py = pytest.importorskip("h5py")
    a, b = tmp_path / "a.h5", tmp_path / "b.h5"
    for path, track in ((a, True), (b, False)):
        with h5py.File(path, "w", track_order=False) as f:
            f.create_dataset("TransformGroup/0/Parameters", data=[1.0, 2.0], track_times=track)
    assert a.read_bytes() != b.read_bytes()
    assert compare.same_file(a, b)[0]


def test_the_record_names_the_original_runs():
    from larmorx_validation.parity.render import oracle_line

    line = oracle_line(
        {
            "served": 7,
            "ran": 3,
            "fresh": {"never cached: x": 2, "refresh": 1},
            "location": "<workspace>/oracles/cache",
            "mode": "use",
        }
    )
    assert line == (
        "- **Original programs:** 10 runs: 7 from the oracle cache, 3 run (2 never cached: the "
        "original varies); cache `<workspace>/oracles/cache`, mode `use`"
    )


def test_store_refuses_another_format(tmp_path):
    s = store.Store(tmp_path / "c")
    s.ensure()
    (tmp_path / "c" / "FORMAT").write_text("999\n")
    with pytest.raises(RuntimeError):
        s.ensure()


def test_location_defaults_to_the_workspace(monkeypatch):
    monkeypatch.delenv(oc.ENV_LOCATION, raising=False)
    ws = store.workspace()
    if ws is None:
        pytest.skip("no workspace with oracles/ above this checkout")
    assert oc.location() == ws / "oracles" / "cache"


def test_mode_must_be_known(monkeypatch):
    monkeypatch.setenv(oc.ENV_MODE, "sometimes")
    with pytest.raises(ValueError):
        core.mode()


# ------------------------------------------------------------------------------------------------
# No duplicate runs: the golden recording reuses a passing smoke tier


def _record_golden():
    import importlib.util

    root = Path(__file__).resolve().parents[2]
    spec = importlib.util.spec_from_file_location(
        "lx_record_golden", root / "scripts" / "record_golden.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_record_golden_reuses_the_smoke_marker_of_this_commit_and_build(cache):
    pytest.importorskip("larmorx._core")
    import hashlib

    import larmorx._core as core

    rg = _record_golden()
    commit = rg.git("rev-parse", "HEAD")
    assert rg.smoke_marker() is None  # none written yet
    built = hashlib.sha256(Path(core.__file__).read_bytes()).hexdigest()
    path = cache.root / "markers" / f"parity-smoke-{commit}.json"
    marker = {
        "commit": commit,
        "time": "2026-10-24T12:00:00+00:00",
        "result": "passed",
        "extension_sha256": built,
    }
    store.write_atomic(path, store.dumps(marker))
    found = rg.smoke_marker()
    assert found is not None and found[1] == path
    store.write_atomic(path, store.dumps(marker | {"extension_sha256": "another build"}))
    assert rg.smoke_marker() is None
    store.write_atomic(path, store.dumps(marker | {"result": "failed"}))
    assert rg.smoke_marker() is None


# ------------------------------------------------------------------------------------------------
# The corrections of 2026-10-28 (docs/findings/machine-move-proof.md, "Fixed")

#: bet2's one-argument rule (``bet2.cpp:811-818``): an argument holding ``-h`` prints the usage
#: and exits 0, any other single argument is an error.
BET2 = """\
    import sys
    args = sys.argv[1:]
    if len(args) < 2:
        if "-h" in args[0] or "--help" in args[0]:
            print("usage")
            sys.exit(0)
        print("error: not enough arguments", file=sys.stderr)
        sys.exit(255)
    open(args[1], "wb").write(open(args[0], "rb").read())
"""


def test_the_key_keeps_a_paths_text_where_the_program_reads_it(cache, tmp_path_factory, fake):
    """bet2 with one argument reads its text (``-h`` anywhere prints the usage): the key keeps
    what it reads where a path holds it, so the run whose temporary folder held ``-h`` is not
    served the other's result (``bet2/one-argument`` failed at random). Every other run keeps
    its key."""
    bet2 = make_program(tmp_path_factory.mktemp("bin"), BET2, "bet2")
    plain = tmp_path_factory.mktemp("lx-gen_") / "head.nii"
    dashed = tmp_path_factory.mktemp("lx-gen-h") / "head.nii"
    for p in (plain, dashed):
        p.write_bytes(b"the same head")
    oc.begin_case("plain")
    first = oc.run([bet2, plain], env=env_for(), policy=ONE)
    oc.begin_case("dashed")
    second = oc.run([bet2, dashed], env=env_for(), policy=ONE)
    assert (first.returncode, second.returncode) == (255, 0)
    assert not second.cached and second.stdout == "usage\n"
    texts = sorted(str(e["parts"].get("text")) for e in entries(cache))
    assert texts == ["None", "{'0': ['-h']}"]
    oc.begin_case("served")
    again = oc.run([bet2, plain], env=env_for(), policy=ONE)
    assert again.cached and again.returncode == 255
    # two arguments: bet2 parses them whole, the text is not read and not in the key
    d = tmp_path_factory.mktemp("two")

    def two(src: Path) -> key.Prepared:
        args = [str(src), str(d / "o")]
        text = oc.policy.path_text("bet2", args)
        return key.prepare(key.program_identity(bet2, env_for()), args, env_for(), text=text)

    assert two(plain).key == two(dashed).key and "text" not in two(dashed).parts
    # a program that does not read it: the same key whatever the folder's name
    e1, e2 = (prepared(fake, p, d / "out.nii") for p in (plain, dashed))
    assert e1.key == e2.key and "text" not in e1.parts


def test_the_key_keeps_a_whole_paths_extension_for_freesurfers_readers(tmp_path_factory):
    """FreeSurfer's readers take a format from the whole name's last dot (``a.b/c``: ``b/c``) and a
    gzipped name's ``.mgh.gz`` / ``.nii.gz`` anywhere in it: inputs of the same content under names
    whose own suffix does not tell them apart have keys of their own; names the suffix decides
    (``in.mgz``, ``x.nii.gz``, ``noext``) keep the key they had (relay 50 of FreeSurfer's track A:
    ``a.b/c`` was served the run of ``trail.``)."""
    texts = oc.policy.whole_path_texts
    assert texts(["in.mgz", "x.nii.gz", "noext", "--o", "a.b/c.mgz", "-c", "2.5"]) == []
    assert texts(["a.b/c"]) == [".b/c"] and texts(["trail."]) == ["."]
    assert texts([".mgz"]) == [".mgz"] and texts(["--in=a.b/c"]) == [".b/c"]
    assert texts(["x.mgh.gz"]) == [".mgh.gz"] and texts(["xnii.gz"]) == ["nii.gz"]
    assert texts(["a.nii.gz/b.gz"]) == [".nii.gz", "nii.gz"]
    assert "lta_convert" in oc.policy.EXTENSION_FROM_WHOLE_PATH
    assert oc.policy.path_text("bet2", ["a.b/c", "o"]) == oc.policy.WHITESPACE
    d = tmp_path_factory.mktemp("whole")
    prog = make_program(tmp_path_factory.mktemp("bin"), BET2, "mri_info")
    env = env_for()

    def k(name: str) -> str:
        p = d / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(b"the same volume")
        args = [name, "o"]
        text = oc.policy.path_text("mri_info", args)
        return key.prepare(key.program_identity(prog, env), args, env, cwd=d, text=text).key

    names = ["a.b/c", "trail.", "noext", ".mgz", "x.mgh.gz", "y.gz"]
    keys = [k(n) for n in names]
    assert len(set(keys)) == len(names)
    plain = key.prepare(key.program_identity(prog, env), ["noext", "o"], env, cwd=d)
    assert plain.key == keys[2] and "text" not in plain.parts


def larmorx_freesurfer_programs() -> list[str]:
    """The programs larmorx-freesurfer registers: the ``PROGRAMS`` of each crate its registry joins
    (``TABLES`` in ``larmorx-freesurfer-recon/src/registry.rs``), each entry's ``name`` a
    literal or a module's ``NAME`` constant, read from the Rust sources."""
    import re

    root = Path(__file__).resolve().parents[2] / "crates-freesurfer"
    recon = root / "larmorx-freesurfer-recon" / "src" / "registry.rs"
    tables = re.search(r"const TABLES[^=]*=\s*&\[(.*?)\];", recon.read_text(encoding="utf-8"), re.S)
    assert tables, "TABLES not found in larmorx-freesurfer-recon/src/registry.rs"
    crates = re.findall(r"(crate|larmorx_freesurfer_\w+)::PROGRAMS", tables.group(1))
    crates = ["larmorx_freesurfer_recon" if c == "crate" else c for c in crates]
    assert len(crates) > 1, "no crate in TABLES"
    names = []
    for crate in crates:
        src = root / crate.replace("_", "-") / "src"
        lib = (src / "lib.rs").read_text(encoding="utf-8")
        block = re.search(r"pub const PROGRAMS: &\[Program\] = &\[(.*?)\];", lib, re.S)
        assert block, f"{crate}: no PROGRAMS"
        for value in re.findall(r"\bname:\s*([^,]+),", block.group(1)):
            value = value.strip()
            if value.startswith('"'):
                names.append(value.strip('"'))
                continue
            module, _, const = value.rpartition("::")
            assert const == "NAME", f"{crate}: a program's name {value!r} is not a NAME constant"
            parts = module.split("::")
            files = [src.joinpath(*parts).with_suffix(".rs"), src.joinpath(*parts, "mod.rs")]
            text = next(f.read_text(encoding="utf-8") for f in files if f.is_file())
            found = re.search(r'pub const NAME: &str = "([^"]+)";', text)
            assert found, f"{crate}: no NAME in {module}"
            names.append(found.group(1))
    return names


def test_every_larmorx_freesurfer_program_reads_formats_from_the_whole_path():
    """Every program larmorx-freesurfer registers reads its files through FreeSurfer's readers
    (``MRIread``, ``LTAread``), which take a format from the whole name's last dot: each must be in
    ``policy.EXTENSION_FROM_WHOLE_PATH``, or the cache may serve one name's run for another (relay
    52 of FreeSurfer's track A: ``mri_robust_register`` and ``mri_mask`` had been left out)."""
    programs = larmorx_freesurfer_programs()
    assert "mri_convert" in programs and "lta_convert" in programs
    missing = sorted(set(programs) - set(oc.policy.EXTENSION_FROM_WHOLE_PATH))
    assert not missing, f"add to policy.EXTENSION_FROM_WHOLE_PATH: {missing}"


def test_bet_temporary_folders_hold_no_option_text(tmp_path):
    pytest.importorskip("larmorx_testdata")
    from larmorx_validation.parity import fsl_bet

    folders = [fsl_bet.temporary_dir("lx-fsl-gen_") for _ in range(300)]
    assert not [f for f in folders if any(t in str(f) for t in fsl_bet.BET2_HELP_TEXT)]
    assert all(f.name.startswith("lx-fsl-gen_") for f in folders)
    for f in folders:
        f.rmdir()
    with pytest.raises(ValueError):
        fsl_bet.temporary_dir("lx-fsl-gen-")
    with pytest.raises(RuntimeError, match="-h"):
        fsl_bet.option_free(tmp_path / "my-home" / "x")
    assert fsl_bet.generated_dir().name.startswith("lx-fsl-gen_")


def test_a_path_with_a_blank_is_one_input_and_verify_replays_it(cache, fake, tmp_path_factory):
    """``/tmp/x/with blank/in.nii`` was taken apart at its blank: the file it names was not an
    input (its content not in the key), and ``verify`` could not make it again."""
    from larmorx_validation.oracle_cache import rerun

    d = tmp_path_factory.mktemp("lx-blank_")
    (d / "with blank").mkdir()
    src = d / "with blank" / "in.nii"
    src.write_bytes(b"blank content")
    r = run(fake, src, d / "out.nii")
    assert r.returncode == 0
    (e,) = entries(cache)
    assert e["template"][0] == "{in0}" and e["parts"]["text"] == {"0": [" "]}
    assert e["inputs"][0]["at"] == "{d0}/in.nii" and e["rules"] == core.RULES
    place = {"name": "d0", "kind": "directory", "basename": "with blank"}
    assert place | {"inside": "{d1}/with blank"} in e["places"]
    assert rerun.rerun(cache, e).status == "same"
    # verify makes the folder with its blank again
    with tempfile.TemporaryDirectory() as t:
        _prep, values = rerun._layout(cache, e, Path(t))
        assert values["d0"].endswith("/with blank") and "/d1/" in values["d0"]
        assert " " in values["in0"]
    for p in e["places"]:  # an entry of before 2026-12-24 does not say where its folder stood
        p.pop("inside", None)
    with tempfile.TemporaryDirectory() as t:
        _prep, values = rerun._layout(cache, e, Path(t))
        assert values["d0"].endswith("/d0/with blank") and " " in values["in0"]
    src.write_bytes(b"other content")  # the content counts now
    assert prepared(fake, src, d / "out.nii").key != e["key"]
    # an output named with a blank, in an existing folder: one path, its text kept
    plain = tmp_path_factory.mktemp("lx-plain_") / "in.nii"
    plain.write_bytes(b"plain")
    p = prepared(fake, plain, d / "with blank" / "out.nii", text=(" ",))
    assert p.template == ["{in0}", "{d1}/out.nii"] and p.parts["text"] == {"1": [" "]}
    assert "text" not in prepared(fake, plain, d / "out.nii", text=(" ",)).parts
    # an entry keyed before: skipped by verify, with its reason
    old = dict(e, template=["{d0}/with blank/in.nii", "{d0}/out.nii"], inputs=[], rules=1)
    old["parts"] = {k: v for k, v in e["parts"].items() if k != "text"}
    assert "a path with a blank" in rerun.stale(old)


#: An original that reads files named by a pattern, as Atropos reads its priors
#: (``PriorProbabilityImages[3,prior%02d.nii.gz,0.5]``): ``priors PATTERN N OUT``.
PRIORS = """\
    import sys
    pattern, n, out = sys.argv[1], int(sys.argv[2]), sys.argv[3]
    data = b"".join(open(pattern % i, "rb").read() for i in range(1, n + 1))
    open(out, "wb").write(data[::-1])
"""


def test_files_named_by_a_pattern_are_inputs_and_verify_restores_them(cache, tmp_path_factory):
    from larmorx_validation.oracle_cache import rerun

    prog = make_program(tmp_path_factory.mktemp("bin"), PRIORS, "priors")

    def go(contents: list[bytes]):
        d = tmp_path_factory.mktemp("lx-priors_")
        for i, c in enumerate(contents, 1):
            (d / f"prior{i:02d}.nii").write_bytes(c)
        (d / "out").mkdir()
        oc.begin_case(f"case-{len(entries(cache))}")
        argv = [prog, f"{d}/prior%02d.nii", str(len(contents)), d / "out" / "o.nii"]
        return oc.run(argv, env=env_for(), policy=ONE)

    assert go([b"a", b"b", b"c"]).returncode == 0
    (e,) = entries(cache)
    assert [i.get("series") for i in e["parts"]["inputs"]] == [1, 2, 3]
    assert [i["at"] for i in e["inputs"]] == [f"{{d0}}/prior{i:02d}.nii" for i in (1, 2, 3)]
    assert rerun.rerun(cache, e).status == "same"  # the priors made again
    assert go([b"a", b"b", b"c"]).cached
    assert not go([b"a", b"B", b"c"]).cached  # a prior's content is in the key
    assert key.series(Path("/nonexistent/prior%02d.nii")) == []
    assert key.series(tmp_path_factory.mktemp("none") / "plain.nii") == []
    old = dict(e, rules=1)
    old["parts"] = dict(e["parts"], inputs=[{"content": "x", "suffix": ".nii"}])
    assert "named by a pattern" in rerun.stale(old)
    # a pattern the run writes (Atropos' posteriors) is not one it reads
    written = dict(old, template=["{d0}/post%02d.nii"])
    written["result"] = dict(e["result"], outputs=[{"place": "d0", "path": "post01.nii"}])
    assert rerun.stale(written) == ""


def test_verify_skips_what_the_rules_now_never_cache():
    from larmorx_validation.oracle_cache import rerun

    entry = {"policy": {"family": "itk"}, "parts": {"oracle": {"program": "antsRegistration"}}}
    stage = ["-t", "Exponential[0.25,3,0.5]", "-m", "MeanSquares[f,m,1,0,Regular,0.3]"]
    assert "ANTS-82" in rerun.never_now(entry, stage, {"ANTS_RANDOM_SEED": "42"})
    assert rerun.never_now(entry, ["-t", "SyN[0.1]", *stage[2:]], {"ANTS_RANDOM_SEED": "1"}) == ""
    assert rerun.never_now({**entry, "policy": {"family": "fsl"}}, stage, {}) == ""
    superseded = next(iter(rerun.SUPERSEDED))
    assert "out.mat" in rerun.stale({"key": superseded})


def _nifti(path: Path, shape: tuple[int, ...]) -> str:
    import nibabel as nib
    import numpy as np

    nib.save(nib.Nifti1Image(np.zeros(shape, "f4"), np.eye(4)), path)
    return str(path)


def test_ants_rules_of_the_clock_and_of_memory_never_written(tmp_path):
    p = oc.policy
    seed = {"ANTS_RANDOM_SEED": "42"}
    stages = (
        "Exponential[0.25,3,0.5]",
        "BSplineExponential[0.5,4x4x4,0,0,3]",
        "TimeVaryingVelocityField[0.5,2,3,0,0.5,0]",
    )
    for stage in stages:
        for sampling in ("Regular", "Random"):
            args = ["-t", stage, "-m", f"Mattes[f,m,1,16,{sampling},0.1]"]
            assert p.ants_seed_never("antsRegistration", args, seed).startswith("ANTS-82")
        assert p.ants_seed_never("antsRegistration", ["-t", stage, "-m", "CC[f,m,1,4]"], seed) == ""
    tvb = ["-t", "TimeVaryingBSplineVelocityField[0.5,8,1]", "-m", "Mattes[f,m,1,16,Random,0.1]"]
    assert p.ants_seed_never("antsRegistration", tvb, seed) == ""  # it reseeds (ANTS-82)
    later = ["-t", "Rigid[0.1]", "-m", "Mattes[f,m,1,32,Regular,0.25]"]
    later += ["-t", "Exponential[0.25,3,0.5]", "-m", "CC[f,m,1,4]"]
    assert p.ants_seed_never("antsRegistration", later, seed) == ""
    big = _nifti(tmp_path / "big.nii.gz", (3, 1, 1))
    small = _nifti(tmp_path / "small.nii.gz", (1, 1, 1))
    wide = _nifti(tmp_path / "wide.nii.gz", (5, 2, 1))
    assert p.ants_memory_never("ImageMath", ["3", "o.nii", "+", big, small]).startswith("ANTS-07")
    assert p.ants_memory_never("ImageMath", ["3", "o.nii", "+", small, big]) == ""
    assert p.ants_memory_never("ImageMath", ["3", "o.nii", "+", big, big]) == ""
    assert p.ants_memory_never("ImageMath", ["3", "o.nii", "MD", big, "1"]) == ""
    assert p.ants_memory_never("MultiplyImages", ["3", big, small, "o.nii"]).startswith("ANTS-07")
    assert p.ants_memory_never("MultiplyImages", ["3", big, "2.5", "o.nii"]) == ""
    # a smaller second image read inside its buffer (its rows wrap) is no read past its end
    assert not p.read_past_end((3, 1), (2, 2)) and p.read_past_end((2, 2), (4, 1))
    thin = ["3", wide, "o.nii", "2", "2", "2"]
    assert p.ants_memory_never("ResampleImageBySpacing", thin).startswith("ANTS-28")
    assert p.ants_memory_never("ResampleImageBySpacing", [*thin, "0"]) == ""  # no smoothing
    # a thin axis whose sigma, out / in - 1, is 0 is not smoothed (spacing/thin-unsmoothed-axis)
    assert p.ants_memory_never("ResampleImageBySpacing", ["3", wide, "o.nii", "1", "1", "1"]) == ""
    assert p.ants_never("ResampleImageBySpacing", thin, {}).startswith("ANTS-28")


def test_the_itk_rules_apply_to_every_run_through_the_cache(cache, tmp_path_factory, workdir):
    """Whichever suite runs an ANTs program, the cache applies ANTs' program-level rules."""
    reg = make_program(tmp_path_factory.mktemp("bin"), FAKE, "antsRegistration")
    _d, src, dst = workdir()
    stage = ["-t", "Exponential[0.25,3,0.5]", "-m", "Mattes[f,m,1,16,Regular,0.1]"]
    oc.run([reg, src, dst, *stage], env=env_for(ANTS_RANDOM_SEED="42"), policy=ONE)
    tally = oc.end_case()
    assert entries(cache) == [] and "ANTS-82" in next(iter(tally.fresh))


def test_verify_runs_a_container_with_the_suites_variables():
    """Apptainer warns about ``--env HOME=...``: ``verify`` starts the container with every
    variable the suite set inside, not only those of the key (the 38 fMRIPrep ``bet`` runs)."""
    from larmorx_validation.oracle_cache import rerun

    new = {"launcher": {"kind": "apptainer", "env": {"HOME": "{home}", "FSLDIR": "/app"}}}
    assert rerun._container_env(new) == {"HOME": "{home}", "FSLDIR": "/app"}
    old = {
        "launcher": {"kind": "apptainer"},
        "rerun_env": {"FSLDIR": "/app", "FSLOUTPUTTYPE": "{cwd}/x"},
        "command": "apptainer exec --cleanenv --no-home --pwd /tmp/a --bind /tmp/a:/tmp/a "
        "--env HOME=/tmp/g/home --env FSLDIR=/app --env FSLOUTPUTTYPE=/tmp/a/x "
        "--env PATH=/usr/bin:/bin img.sif /app/bin/bet '{in0}' out -m",
    }
    assert rerun._container_env(old) == {
        "FSLDIR": "/app",
        "FSLOUTPUTTYPE": "{cwd}/x",
        "HOME": "{home}",
        "PATH": "/usr/bin:/bin",
    }
    prep = key.Prepared({}, [("cwd", Path("/tmp/a"))], [], [])
    env = {"HOME": "/tmp/g/home", "X": "/tmp/a/y", "P": "/tmp/ab"}
    launcher = {"kind": "apptainer", "env": env}
    roles = core._launcher_roles(prep, launcher)["env"]
    assert roles == {"HOME": "{home}", "X": "{cwd}/y", "P": "/tmp/ab"}


def test_nifti2_extensions_are_left_out_when_the_policy_says_so(tmp_path):
    """AFNI's history note holds the run's paths: its length follows them (NIfTI-2 too)."""
    import numpy as np

    def nifti2(ext: bytes, voxels: bytes = b"VOXELS") -> bytes:
        h = bytearray(540)
        h[:4] = (540).to_bytes(4, "little")
        h[4:12] = b"n+2\x00\r\n\x1a\n"
        h[168:176] = np.array([544 + len(ext)], "<i8").tobytes()
        return bytes(h) + b"\x01\x00\x00\x00" + ext + voxels

    x, y, z = tmp_path / "x.nii", tmp_path / "y.nii", tmp_path / "z.nii"
    x.write_bytes(nifti2(b"/tmp/short/path\x00"))
    y.write_bytes(nifti2(b"/tmp/a-much-longer-path/than/that" + b"\x00" * 15))
    z.write_bytes(nifti2(b"/tmp/short/path\x00", b"VOXELZ"))
    assert not compare.same_file(x, y)[0]
    assert compare.same_file(x, y, nifti_extensions=False)[0]
    assert not compare.same_file(x, z, nifti_extensions=False)[0]


def test_a_shells_report_of_a_signal_masks_its_process_id():
    line = b"/home/u/fsl/bin/bet: line %d: %d Segmentation fault      ${FSLDIR}/bin/bet2 $IN\n"
    a, b, c = line % (399, 1915072), line % (399, 2186484), line % (400, 2186484)
    assert compare.mask(a) == compare.mask(b) != compare.mask(c)
    # the ID is right-aligned in five columns: a 4- or 5-digit one brings spaces before it
    padded = b"/home/u/fsl/bin/bet: line 229: %5d Aborted                 (core dumped) flirt\n"
    assert len({compare.mask(padded % pid) for pid in (4321, 12345, 1915072)}) == 1


def test_verify_named_entries_disputed_ones_too(cache, fake, workdir, capsys):
    from larmorx_validation.__main__ import main

    run(fake, *workdir()[1:])
    (e,) = entries(cache)
    cache.write(dict(e, disputed={"date": "then", "differences": ["a false alarm"]}))
    assert main(["oracle-cache", "verify", "--sample", "5"]) == 0
    assert "re-running 0" in capsys.readouterr().out  # a sample leaves disputed entries out
    listing = cache.root / "keys.txt"
    listing.write_text(f"DIFFERS  {e['key'][:16]}  0.0 s  why\n")
    assert main(["oracle-cache", "verify", "--keys", f"@{listing}"]) == 0
    out = capsys.readouterr().out
    assert "re-running 1" in out and "1 same" in out
    assert cache.read(e["key"])["disputed"]  # resolving it stays `resolve`'s


# (a number of this process's own: two checkouts' tests run at once on one machine)
LONG = [f"471{k}.{os.getpid()}" for k in (1, 2)]


def _sleepers(seconds: str) -> int:
    """How many processes sleep that long."""
    found = subprocess.run(["ps", "-eo", "args"], capture_output=True, text=True, check=True)
    return found.stdout.splitlines().count(f"sleep {seconds}")


def _gone(seconds: str) -> bool:
    end = time.monotonic() + 20
    while _sleepers(seconds) and time.monotonic() < end:
        time.sleep(0.1)
    return not _sleepers(seconds)


@pytest.mark.skipif(sys.platform != "linux", reason="the originals run on Linux only")
def test_a_time_limit_ends_the_program_and_what_it_started():
    env = {"PATH": "/usr/bin:/bin"}
    script = f"echo said; sleep {LONG[0]} & sleep {LONG[0]}"
    start = time.monotonic()
    done = core._execute(["sh", "-c", script], env, None, 1.0)
    assert done.returncode is None and done.stdout_bytes == b"said\n"
    assert time.monotonic() - start < 60
    assert _gone(LONG[0])
    # within its limit: the status and the streams as without one
    script = "echo out; echo err >&2; exit 3"
    done = core._execute(["sh", "-c", script], env, None, 60)
    assert (done.returncode, done.stdout_bytes, done.stderr_bytes) == (3, b"out\n", b"err\n")
    assert core._execute(["sh", "-c", "kill -11 $$"], env, None, 60).returncode == -11
    with pytest.raises(FileNotFoundError):
        core._execute(["no-such-program"], env, None, 60)


@pytest.mark.skipif(sys.platform != "linux", reason="the originals run on Linux only")
def test_a_program_with_a_time_limit_ends_with_the_harness():
    code = (
        "from larmorx_validation.oracle_cache import core; "
        f"core._execute(['sleep', '{LONG[1]}'], {{'PATH': '/usr/bin:/bin'}}, None, 600)"
    )
    harness = subprocess.Popen([sys.executable, "-c", code])
    end = time.monotonic() + 60
    while not _sleepers(LONG[1]) and time.monotonic() < end:
        time.sleep(0.1)
    found = _sleepers(LONG[1])
    harness.kill()
    harness.wait()
    assert found == 1
    assert _gone(LONG[1])
