#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# timed_copy.sh <folder> <name>: builds a copy of the surfaces' programs that tells where their time goes, as <folder>/<name>. The checkout stays as it is.
#   // T:<name>        in the placement's or the expansion's source ends a part: its time is told at the end (TICK)
#   // R:<name>        the cycles since the last such line, one thread only (RD); // N:<name>:<number> adds up a number
# Two clocks: "wall", and that of a machine with nothing else to do: the processor's time of what one thread does, and of every loop on threads its
# jobs' times dealt out in their order to that many threads. The second can be compared whatever else the machine does.
set -euo pipefail
R=$(cd "$(dirname "$0")" && git rev-parse --show-toplevel); T=$(realpath -m "$1"); N=$2; F=$R; PY=${PYO3_PYTHON:-python3}
mkdir -p $T/crates $T/validation/investigations/freesurfer-cleanroom-surfaces
for c in core fs-atlas fs-core fs-volumes hdf5 image interp io transform; do [ -d $T/crates/larmorx-$c ] || cp -r $F/crates/larmorx-$c $T/crates/; done
mkdir -p $T/new; rsync -a --delete $F/crates/larmorx-fs-surf $F/crates/larmorx-fs-surfaces $T/new/
rsync -a --delete $F/validation/investigations/freesurfer-cleanroom-surfaces/candidate $T/validation/investigations/freesurfer-cleanroom-surfaces/
$PY - $F $T <<'P'
import sys,re,glob,os
F,T=sys.argv[1:]
r=open(F+"/Cargo.toml").read(); r=re.sub(r"members = \[.*?\]",'members = ["crates/*"]',r,flags=re.S); r=re.sub(r"exclude = \[.*?\]","",r,flags=re.S); r=re.sub(r"default-members = \[.*?\]","",r,flags=re.S)
open(T+"/Cargo.toml","w").write(r)
D=T+"/new/larmorx-fs-surfaces/src/mris_place_surface/"
names=["-"]
def rd(m):
    if m[2] not in names: names.append(m[2])
    return f'{m[1]}larmorx_fs_surf::tick::rd({names.index(m[2])});'

for f in glob.glob(D+"**/*.rs",recursive=True)+glob.glob(D.replace("mris_place_surface","mris_expand")+"*.rs"):
    s=open(f).read(); s2=re.sub(r"^(\s*)// T:(\S+)$",lambda m:f'{m[1]}larmorx_fs_surf::tick::tick("{m[2]}");',s,flags=re.M)
    s2=re.sub(r"^(\s*)// R:(\S+)$",rd,s2,flags=re.M)
    def nn(m):
        if m[2] not in names: names.append(m[2])
        return f'{m[1]}larmorx_fs_surf::tick::count({names.index(m[2])}, {m[3]});'
    s2=re.sub(r"^(\s*)// N:([^:\s]+):(.*)$",nn,s2,flags=re.M)
    if f.endswith("mris_place_surface/mod.rs"):
        s2=s2.replace('mris_place_surface done\\n").as_bytes(),\n    );','mris_place_surface done\\n").as_bytes(),\n    );\n    larmorx_fs_surf::tick::tell();',1) if 'turns::tell' not in s2 else s2.replace('moves::turns::tell();','moves::turns::tell(); larmorx_fs_surf::tick::tell();'); assert "tick::tell" in s2
    if f.endswith("mris_expand/mod.rs"):
        s2=s2.replace("    // T-TELL\n","    larmorx_fs_surf::tick::tell();\n"); assert "tick::tell" in s2
    if s2!=s: open(f,"w").write(s2)
L=T+"/new/larmorx-fs-surf/src/"
for f in glob.glob(L+"*.rs"):
    s=open(f).read(); s2=re.sub(r"^(\s*)// R:(\S+)$",rd,s,flags=re.M).replace("larmorx_fs_surf::tick","crate::tick")
    if s2!=s: open(f,"w").write(s2)
s=open(L+"lib.rs").read(); s=re.sub(r"#!\[forbid\(unsafe_code\)\]","",s); s=re.sub(r"^pub mod threads;","pub mod threads;\n#[allow(missing_docs)]\npub mod tick;",s,flags=re.M); assert "pub mod tick" in s; open(L+"lib.rs","w").write(s)
c=T+"/new/larmorx-fs-surf/Cargo.toml"; s=open(c).read(); s=re.sub(r"\[lints\]\nworkspace = true\n","",s); open(c,"w").write(s)
s=open(L+"threads.rs").read()
s=s.replace("""        jobs.into_par_iter().with_max_len(1).for_each(&work);
        return;""","""        let many = threads.min(rayon::current_num_threads());
        let n = jobs.len();
        let times: Vec<std::sync::atomic::AtomicU64> = (0..n).map(|_| std::sync::atomic::AtomicU64::new(0)).collect();
        let began = crate::tick::enter();
        jobs.into_par_iter().enumerate().with_max_len(1).for_each(|(k, j)| {
            let a = crate::tick::cpu();
            crate::tick::inside(true);
            work(j);
            crate::tick::inside(false);
            times[k].store(crate::tick::cpu() - a, std::sync::atomic::Ordering::Relaxed);
        });
        crate::tick::leave(began, many, times.into_iter().map(|t| t.into_inner()).collect());
        return;""",1); assert "tick::enter" in s
open(L+"threads.rs","w").write(s)
open(L+"tick.rs","w").write("const NAMES: &[&str] = &["+",".join(f'"{n}"' for n in names)+"];\n"+'''use std::cell::Cell;
use std::sync::Mutex;
use std::time::Instant;
/// This thread's processor time, ns.
pub fn cpu() -> u64 {
    let mut t = [0u64; 2];
    // clock_gettime(CLOCK_THREAD_CPUTIME_ID)
    unsafe { core::arch::asm!("syscall", inlateout("rax") 228u64 => _, in("rdi") 3u64, in("rsi") t.as_mut_ptr(), out("rcx") _, out("r11") _) };
    t[0] * 1_000_000_000 + t[1]
}
thread_local! { static INSIDE: Cell<u32> = const { Cell::new(0) }; }
struct State { last: Option<(Instant, u64)>, off: i64, parts: Vec<(&'static str, f64, f64, u32, u32)>, loops: u32 }
static S: Mutex<State> = Mutex::new(State { last: None, off: 0, parts: Vec::new(), loops: 0 });
/// A loop on threads begins: this thread's time, or none inside another.
pub fn enter() -> Option<u64> {
    let i = INSIDE.with(|c| { c.set(c.get() + 1); c.get() });
    (i == 1).then(cpu)
}
pub fn leave(began: Option<u64>, many: usize, times: Vec<u64>) {
    INSIDE.with(|c| c.set(c.get() - 1));
    if let Some(b) = began {
        let own = cpu() - b;
        let mut free = vec![0u64; many.max(1)];
        for t in times { let k = (0..free.len()).min_by_key(|&k| free[k]).unwrap(); free[k] += t; }
        let long = *free.iter().max().unwrap();
        let mut s = S.lock().unwrap();
        s.off += long as i64 - own as i64;
        s.loops += 1;
    }
}
/// A job of a loop on threads begins or ends: no part ends in it.
pub fn inside(is: bool) { INSIDE.with(|c| c.set(if is { c.get() + 1 } else { c.get() - 1 })); }
pub fn tick(name: &'static str) {
    if INSIDE.with(|c| c.get()) > 0 { return; }
    let (w, c) = (Instant::now(), cpu());
    let mut s = S.lock().unwrap();
    let (off, loops) = (s.off, s.loops); s.off = 0; s.loops = 0;
    if let Some((w0, c0)) = s.last {
        let wall = (w - w0).as_secs_f64() * 1e3; let own = (c as i64 - c0 as i64 + off) as f64 * 1e-6;
        match s.parts.iter_mut().find(|p| p.0 == name) { Some(p) => { p.1 += wall; p.2 += own; p.3 += 1; p.4 += loops; } None => s.parts.push((name, wall, own, 1, loops)) }
    }
    s.last = Some((Instant::now(), cpu()));
}
static R: [std::sync::atomic::AtomicU64; 32] = [const { std::sync::atomic::AtomicU64::new(0) }; 32];
static RN: [std::sync::atomic::AtomicU64; 32] = [const { std::sync::atomic::AtomicU64::new(0) }; 32];
static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
#[inline(always)]
pub fn rd(k: usize) {
    use std::sync::atomic::Ordering::Relaxed;
    let t = unsafe { core::arch::x86_64::_rdtsc() };
    R[k].store(R[k].load(Relaxed) + (t - LAST.load(Relaxed)), Relaxed); RN[k].store(RN[k].load(Relaxed) + 1, Relaxed);
    LAST.store(unsafe { core::arch::x86_64::_rdtsc() }, Relaxed);
}
/// Something counted.
pub fn count(k: usize, n: u64) { RN[k].fetch_add(n, std::sync::atomic::Ordering::Relaxed); }
pub fn tell() {
    for (k, n) in NAMES.iter().enumerate().skip(1) { let l = |a: &[std::sync::atomic::AtomicU64; 32]| a[k].load(std::sync::atomic::Ordering::Relaxed) as f64; eprintln!("RD {n:<14} {:9.1} ms of 2.5 GHz {:12} times {:8.1} ticks each", l(&R) / 2.5e6, l(&RN), l(&R) / l(&RN).max(1.0)); }
    for (n, w, c, k, l) in &S.lock().unwrap().parts { eprintln!("TICK {n:<14} {c:9.1} ms  wall {w:9.1}  {k:5} times {l:6} loops"); }
}
''')
P
for c in fs-surf fs-surfaces; do rsync -rc --delete $T/new/larmorx-$c $T/crates/; done
cp $F/Cargo.lock $T/ 2>/dev/null
export CARGO_TARGET_DIR=$T/target
cd "$T/validation/investigations/freesurfer-cleanroom-surfaces/candidate"
"$R/scripts/orchestration/boxed.sh" 4 cargo build --release --offline -j "${JOBS:-3}" > "$T/build.log" 2>&1 || { grep -E '^error' -A9 "$T/build.log" | head -60; exit 1; }
cp -f "$T/target/release/fs-surfaces-candidate" "$T/$N" && echo "built $T/$N"
