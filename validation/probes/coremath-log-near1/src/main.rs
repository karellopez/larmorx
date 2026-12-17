// SPDX-License-Identifier: Apache-2.0
//! `larmorx_core::math::log` next to 1 against CORE-MATH's C `cr_log`.
//!
//! Since 2026-12-17 larmorx's `log` answers an `x` within 1/16 of 1 with the correctly rounded
//! `log1p(x - 1)` (the subtraction is exact there) instead of CORE-MATH's 128-bit accurate path,
//! which its fast path's absolute error bound sends nearly every input within about 2^-14 of 1
//! to. Both are the binary64 value nearest to the exact ln x, so the bits must not move; this
//! probe checks it.
//!
//! `coremath-log-near1 <libcrlog.so> [log2n] [--threads T] [--wc <log.wc>]` compares the bits of
//! `larmorx_core::math::log` (the FMA copy on an FMA machine) and of the C's `cr_log` on: every
//! argument within `2^log2n` units in the last place of 1 on each side; every argument within
//! 4,096 units in the last place of the band's two edges (1 - 1/16, 1 + 1/16); `2^log2n`
//! arguments of each of four seeded families (a distance from 1 log-uniform on 2^-60..2^-4 with
//! a random significand, below or above 1; uniform on (15/16, 17/16); uniform on (1/2, 2), the
//! band and around it; random bit patterns of positive normal numbers); and, with `--wc`, every
//! hard-to-round case of CORE-MATH's `log.wc`. Prints the counts per family and `VERIFY-PASS`
//! (equal on every argument) or `VERIFY-FAIL` (exit status 1), with the first differences.

use std::sync::atomic::{AtomicU64, Ordering};

use larmorx_core::math;

unsafe extern "C" {
    fn dlopen(filename: *const std::ffi::c_char, flag: std::ffi::c_int) -> *mut std::ffi::c_void;
    fn dlsym(
        handle: *mut std::ffi::c_void,
        symbol: *const std::ffi::c_char,
    ) -> *mut std::ffi::c_void;
}

type Fn1 = extern "C" fn(f64) -> f64;

/// `cr_log` of the shared library compiled from CORE-MATH's C (`build.sh`).
fn core_math(lib: &str) -> Fn1 {
    let c = std::ffi::CString::new(lib).unwrap();
    // SAFETY: the dynamic loader's calls with NUL-terminated names; the symbol is the C function
    // `double cr_log(double)`.
    unsafe {
        let h = dlopen(c.as_ptr(), 2);
        assert!(!h.is_null(), "dlopen({lib})");
        let f = dlsym(h, c"cr_log".as_ptr());
        assert!(!f.is_null(), "dlsym(cr_log)");
        std::mem::transmute::<*mut std::ffi::c_void, Fn1>(f)
    }
}

fn splitmix64(i: u64) -> u64 {
    let mut z = i.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// A uniform double in [0, 1) from 53 random bits.
fn unit(r: u64) -> f64 {
    (r >> 11) as f64 / (1u64 << 53) as f64
}

/// The `i`-th argument of seeded family `fam`.
fn arg(fam: usize, i: u64) -> f64 {
    let a = splitmix64(i.wrapping_mul(8).wrapping_add(fam as u64));
    let b = splitmix64(a ^ 0x5851_f42d_4c95_7f2d);
    match fam {
        0 => {
            // 2^p times a significand in [1, 2), p from -60 to -4 (exact), below or above 1
            let p = -60 + (b % 57) as i64;
            let t = f64::from_bits((((0x3ff + p) as u64) << 52) | (a & 0x000f_ffff_ffff_ffff));
            if b >> 63 == 0 { 1.0 + t } else { 1.0 - t }
        }
        1 => 15.0 / 16.0 + unit(a) / 8.0,
        2 => 0.5 + unit(a) * 1.5,
        _ => f64::from_bits(((1 + b % 2046) << 52) | (a & 0x000f_ffff_ffff_ffff)),
    }
}

const FAMILIES: [&str; 4] = [
    "distance 2^-60..2^-4 from 1, both sides",
    "uniform on (15/16, 17/16)",
    "uniform on (1/2, 2)",
    "random positive normal numbers",
];

/// Compares `n` arguments `f(i)` on `threads` threads: (compared, different, first difference).
fn run(cr: Fn1, n: u64, threads: u64, f: &(dyn Fn(u64) -> f64 + Sync)) -> (u64, u64, Option<f64>) {
    let bad = AtomicU64::new(0);
    let first = AtomicU64::new(u64::MAX);
    std::thread::scope(|s| {
        for t in 0..threads {
            let (bad, first) = (&bad, &first);
            s.spawn(move || {
                let mut i = t;
                while i < n {
                    let x = f(i);
                    if math::log(x).to_bits() != cr(x).to_bits() {
                        bad.fetch_add(1, Ordering::Relaxed);
                        first.fetch_min(x.to_bits(), Ordering::Relaxed);
                    }
                    i += threads;
                }
            });
        }
    });
    let f0 = first.load(Ordering::Relaxed);
    (
        n,
        bad.load(Ordering::Relaxed),
        (f0 != u64::MAX).then(|| f64::from_bits(f0)),
    )
}

/// A hexadecimal floating-point literal of a `.wc` file (significands of 53 bits at most).
fn parse_hex_float(s: &str) -> Option<f64> {
    let s = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"))?;
    let (mant, exp) = s.split_once(['p', 'P'])?;
    let exp: i32 = exp.parse().ok()?;
    let (int, frac) = mant.split_once('.').unwrap_or((mant, ""));
    let digits = format!("{int}{frac}");
    if digits.len() > 15 {
        return None;
    }
    let m = u64::from_str_radix(&digits, 16).ok()?;
    let e = exp - 4 * frac.len() as i32;
    // two exact scalings by powers of two (each within the normal range for log.wc's cases)
    let p = |k: i32| f64::from_bits(((k + 1023) as u64) << 52);
    Some(m as f64 * p(e / 2) * p(e - e / 2))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let lib = args
        .get(1)
        .expect("usage: coremath-log-near1 <libcrlog.so> [log2n] [--threads T] [--wc <log.wc>]");
    let log2n: u32 = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(24);
    let opt = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let threads: u64 = opt("--threads").and_then(|v| v.parse().ok()).unwrap_or(1);
    let cr = core_math(lib);
    let mut fail = false;
    let mut report = |name: &str, (n, bad, first): (u64, u64, Option<f64>)| {
        println!(
            "{name}: {n} arguments, {bad} different{}",
            match first {
                Some(x) => format!(" (first {x:e}, bits {:#018x})", x.to_bits()),
                None => String::new(),
            }
        );
        fail |= bad > 0;
    };
    let n = 1u64 << log2n;
    let one = 1.0f64.to_bits();
    report(
        &format!("1 + k ulp, k = 1..2^{log2n}"),
        run(cr, n, threads, &|i| f64::from_bits(one + 1 + i)),
    );
    report(
        &format!("1 - k ulp, k = 1..2^{log2n}"),
        run(cr, n, threads, &|i| f64::from_bits(one - 1 - i)),
    );
    for edge in [1.0f64 - 1.0 / 16.0, 1.0 + 1.0 / 16.0] {
        let e = edge.to_bits();
        report(
            &format!("{edge} +- 4,096 ulp"),
            run(cr, 8193, threads, &|i| f64::from_bits(e - 4096 + i)),
        );
    }
    for (fam, name) in FAMILIES.iter().enumerate() {
        report(name, run(cr, n, threads, &|i| arg(fam, i)));
    }
    if let Some(path) = opt("--wc") {
        let text = std::fs::read_to_string(&path).expect("read the .wc file");
        let xs: Vec<f64> = text
            .lines()
            .map(str::trim)
            .filter(|t| !t.is_empty() && !t.starts_with('#'))
            .filter_map(parse_hex_float)
            .collect();
        report(
            &format!("log.wc ({} cases)", xs.len()),
            run(cr, xs.len() as u64, threads, &|i| xs[i as usize]),
        );
    }
    if fail {
        println!("VERIFY-FAIL");
        std::process::exit(1);
    }
    println!("VERIFY-PASS");
}
