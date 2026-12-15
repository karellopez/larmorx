// SPDX-License-Identifier: Apache-2.0
//! `larmorx_core::math::cos` (the port of CORE-MATH's newer `cr_cos`, since 2026-12-15) against
//! CORE-MATH's C, newer and older (commit 040ee482a8ca, which the port followed before); how
//! often the C library's `cos` (glibc 2.35's, a black box here) differs from the correctly
//! rounded result; and the time per call of each.
//!
//! `coremath-cos <libcrcos-new.so> <libcrcos-old.so> [log2n] [--threads T] [--wc <cos.wc>]...
//! [--time <log2n>]`: on special values, on every hard-to-round case of each `--wc` file at `x`
//! and `-x`, and on `2^log2n` arguments of each family (random bit patterns; uniform on
//! (-pi, pi), the arguments of FreeSurfer's Hamming-windowed sinc; uniform on (-1000, 1000);
//! log-uniform magnitudes from 2^-30 to 2^31, the moderate path and the tiny one; next to the
//! multiples of pi/2 up to 2^22 pi, the accurate path; huge arguments from 2^31 to 2^1024, the
//! large paths; integers and dyadic fractions; the moderate path's boundaries 2^-27 and 2^31
//! moved by up to 2^16 units in the last place), the bits of `larmorx_core::math::cos` (the
//! FMA copy on this machine; the portable one is checked against it by `larmorx-core`'s
//! `fma_copies_are_bit_identical`), of the two C versions and of glibc's `cos`. NaN results
//! equal any NaN for the C (its `cos(-inf)` sets the quiet bit of `-inf`, the older one gives
//! the processor's default NaN; larmorx keeps `0x7ff8...`, counted apart). `--time` measures
//! nanoseconds per call on `2^log2n` arguments uniform on (-pi, pi) and log-uniform, one thread,
//! five rounds alternating the four functions, medians. Prints the counts and `VERIFY-PASS`
//! (larmorx equals both C versions on every argument, NaN aside) or `VERIFY-FAIL` (exit status
//! 1). Meaningful on x86-64 Linux with glibc 2.35 (the oracle machine).

use std::sync::atomic::{AtomicU64, Ordering};

use larmorx_core::math;

unsafe extern "C" {
    // The C library's cos (libm), a black box.
    fn cos(x: f64) -> f64;
    fn dlopen(filename: *const std::ffi::c_char, flag: std::ffi::c_int) -> *mut std::ffi::c_void;
    fn dlsym(
        handle: *mut std::ffi::c_void,
        symbol: *const std::ffi::c_char,
    ) -> *mut std::ffi::c_void;
}

type Fn1 = extern "C" fn(f64) -> f64;

fn glibc_cos(x: f64) -> f64 {
    // SAFETY: libm's `double cos(double)`.
    unsafe { cos(x) }
}

/// `cr_cos` of a shared library compiled from CORE-MATH's C (`build.sh`); each library is
/// opened on its own (`RTLD_NOW | RTLD_LOCAL`), so the two `cr_cos` stay apart.
fn core_math(lib: &str) -> Fn1 {
    let c = std::ffi::CString::new(lib).unwrap();
    // SAFETY: the dynamic loader's calls with NUL-terminated names; the symbol is the C function
    // `double cr_cos(double)`.
    unsafe {
        let h = dlopen(c.as_ptr(), 2);
        assert!(!h.is_null(), "dlopen({lib})");
        let f = dlsym(h, c"cr_cos".as_ptr());
        assert!(!f.is_null(), "dlsym(cr_cos)");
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

/// `v` moved by `d` units in the last place (bit-pattern arithmetic within its sign).
fn bump(v: f64, d: i64) -> f64 {
    f64::from_bits((v.to_bits() as i64 + d) as u64)
}

/// The `i`-th argument of family `fam`.
fn arg(fam: usize, i: u64) -> f64 {
    let a = splitmix64(i.wrapping_mul(16).wrapping_add(fam as u64));
    let b = splitmix64(a ^ 0x5851_f42d_4c95_7f2d);
    let sign = a & 0x8000_0000_0000_0000;
    match fam {
        0 => f64::from_bits(a),
        1 => (unit(a) * 2.0 - 1.0) * std::f64::consts::PI,
        2 => (unit(a) * 2.0 - 1.0) * 1e3,
        3 => f64::from_bits(sign | ((993 + b % 62) << 52) | (a & 0x000f_ffff_ffff_ffff)),
        4 => {
            let k = (b % (1u64 << 23)) as f64 * std::f64::consts::FRAC_PI_2;
            let v = bump(k, (a % 65) as i64 - 32);
            f64::from_bits(v.to_bits() | sign)
        }
        5 => f64::from_bits(sign | ((1054 + b % 993) << 52) | (a & 0x000f_ffff_ffff_ffff)),
        6 => {
            let n = (a % (1u64 << 40)) as f64;
            let v = n * f64::from_bits((1023 - (b % 64)) << 52);
            f64::from_bits(v.to_bits() | sign)
        }
        _ => {
            let edge = if b & 1 == 0 {
                0x3e40_0000_0000_0000u64
            } else {
                0x41e0_0000_0000_0000
            };
            let d = (a % (1u64 << 17)) as i64 - (1i64 << 16);
            f64::from_bits(sign | (edge as i64 + d) as u64)
        }
    }
}

const FAMILIES: [&str; 8] = [
    "random bit patterns",
    "uniform on (-pi, pi)",
    "uniform on (-1000, 1000)",
    "log-uniform 2^-30 to 2^31",
    "next to k pi/2 (k < 2^23, +-32 ulp)",
    "huge (2^31 to 2^1024)",
    "integers and dyadic fractions",
    "2^-27 and 2^31 +-2^16 ulp",
];

/// Counts of one comparison.
#[derive(Default)]
struct Counts {
    n: u64,
    /// larmorx's `cos` differs from the newer C (NaN equals NaN).
    bad_new: u64,
    /// larmorx's `cos` differs from the older C (NaN equals NaN).
    bad_old: u64,
    /// NaN results whose bits differ between larmorx and the newer C.
    nan_bits: u64,
    /// glibc's `cos` differs from the correctly rounded C (NaN equals NaN).
    glibc_not_cr: u64,
}

fn same(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
}

fn compare(cn: Fn1, co: Fn1, x: f64, c: &mut Counts, label: &str) {
    let (l, n, o, g) = (math::cos(x), cn(x), co(x), glibc_cos(x));
    c.n += 1;
    if !same(l, n) {
        if c.bad_new < 4 {
            println!(
                "  DIFF {label} {:#018x}: larmorx {:#018x}, newer C {:#018x}",
                x.to_bits(),
                l.to_bits(),
                n.to_bits()
            );
        }
        c.bad_new += 1;
    } else if l.to_bits() != n.to_bits() {
        c.nan_bits += 1;
    }
    if !same(l, o) {
        if c.bad_old < 4 {
            println!(
                "  DIFF {label} {:#018x}: larmorx {:#018x}, older C {:#018x}",
                x.to_bits(),
                l.to_bits(),
                o.to_bits()
            );
        }
        c.bad_old += 1;
    }
    c.glibc_not_cr += u64::from(!same(g, n));
}

fn report(name: &str, c: &Counts) {
    println!(
        "{name}: {} arguments, larmorx differs from the newer C on {} ({} NaN-bit only), from the older C on {}; glibc's cos is not correctly rounded on {} ({:.4} %)",
        c.n,
        c.bad_new,
        c.nan_bits,
        c.bad_old,
        c.glibc_not_cr,
        100.0 * c.glibc_not_cr as f64 / c.n.max(1) as f64
    );
}

/// Nanoseconds per call of each function on `xs`: five rounds alternating the functions,
/// medians; the sum of the results keeps the calls alive.
fn time(name: &str, xs: &[f64], cn: Fn1, co: Fn1) {
    let fs: [(&str, &dyn Fn(f64) -> f64); 5] = [
        ("larmorx cos", &|x| math::cos(x)),
        ("newer C cr_cos", &|x| cn(x)),
        ("older C cr_cos", &|x| co(x)),
        ("glibc cos", &|x| glibc_cos(x)),
        ("larmorx sin", &|x| math::sin(x)),
    ];
    let mut ns = vec![Vec::new(); fs.len()];
    let mut sink = 0.0;
    for _ in 0..5 {
        for (k, (_, f)) in fs.iter().enumerate() {
            let t0 = std::time::Instant::now();
            let mut s = 0.0;
            for &x in xs {
                s += f(std::hint::black_box(x));
            }
            ns[k].push(t0.elapsed().as_nanos() as f64 / xs.len() as f64);
            sink += s;
        }
    }
    for (k, (label, _)) in fs.iter().enumerate() {
        let mut v = ns[k].clone();
        v.sort_by(f64::total_cmp);
        println!(
            "time {name}: {label} {:.2} ns/call (median of 5; min {:.2}, max {:.2})",
            v[2], v[0], v[4]
        );
    }
    std::hint::black_box(sink);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let usage = "usage: coremath-cos <libcrcos-new.so> <libcrcos-old.so> [log2n] [--threads T] [--wc <cos.wc>]... [--time <log2n>]";
    let cn = core_math(args.get(1).expect(usage));
    let co = core_math(args.get(2).expect(usage));
    let log2n: u32 = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(24);
    let opt = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let threads: u64 = opt("--threads").and_then(|v| v.parse().ok()).unwrap_or(1);
    let mut fail = false;

    if let Some(t) = opt("--time").and_then(|v| v.parse::<u32>().ok()) {
        let n = 1u64 << t;
        let xs: Vec<f64> = (0..n).map(|i| arg(1, i)).collect();
        time("uniform on (-pi, pi)", &xs, cn, co);
        let xs: Vec<f64> = (0..n).map(|i| arg(3, i)).collect();
        time("log-uniform 2^-30 to 2^31", &xs, cn, co);
        let xs: Vec<f64> = (0..n).map(|i| arg(5, i)).collect();
        time("huge (2^31 to 2^1024)", &xs, cn, co);
        return;
    }

    let specials = [
        0.0,
        -0.0,
        f64::from_bits(1),
        f64::from_bits(0x8000_0000_0000_0001),
        f64::from_bits(0x000f_ffff_ffff_ffff),
        f64::MIN_POSITIVE,
        1.0,
        -1.0,
        std::f64::consts::FRAC_PI_2,
        std::f64::consts::PI,
        -std::f64::consts::PI,
        1e22,
        f64::MAX,
        -f64::MAX,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        -f64::NAN,
        f64::from_bits(0x7ff0_0000_0000_0001), // signalling NaNs
        f64::from_bits(0xfff0_0000_0000_0123),
        f64::from_bits(0x3e3f_ffff_ffff_ffff), // below 2^-27
        f64::from_bits(0x3e40_0000_0000_0000), // 2^-27
        f64::from_bits(0x3e46_a09e_667f_3bcc),
        f64::from_bits(0x3e46_a09e_667f_3bcd),
        f64::from_bits(0x41df_ffff_ffff_ffff), // below 2^31
        f64::from_bits(0x41e0_0000_0000_0000), // 2^31
        f64::from_bits(0x3e88_0000_0000_0009), // the accurate path's exceptions
        f64::from_bits(0x3e98_0000_0000_0024),
        f64::from_bits(0x3ea8_0000_0000_0090),
        f64::from_bits(0x3eb2_0000_0000_00f3),
    ];
    let mut c = Counts::default();
    for &x in &specials {
        compare(cn, co, x, &mut c, "special");
    }
    report("special values", &c);
    fail |= c.bad_new > 0 || c.bad_old > 0;

    // every --wc file
    let mut k = 0;
    while k < args.len() {
        if args[k] == "--wc" {
            let path = &args[k + 1];
            let text = std::fs::read_to_string(path).expect("read the .wc file");
            let mut c = Counts::default();
            let mut parsed = 0u64;
            for line in text.lines() {
                let t = line.trim();
                if t.is_empty() || t.starts_with('#') {
                    continue;
                }
                let Some(x) = parse_hex_float(t) else {
                    continue;
                };
                parsed += 1;
                compare(cn, co, x, &mut c, "wc");
                compare(cn, co, -x, &mut c, "wc-neg");
            }
            report(&format!("{path} ({parsed} cases, at x and -x)"), &c);
            fail |= c.bad_new > 0 || c.bad_old > 0;
            k += 1;
        }
        k += 1;
    }

    let total = 1u64 << log2n;
    for (fam, name) in FAMILIES.iter().enumerate() {
        let sums: [AtomicU64; 5] = Default::default();
        let chunk = total.div_ceil(threads);
        std::thread::scope(|sc| {
            for t in 0..threads {
                let sums = &sums;
                sc.spawn(move || {
                    let mut c = Counts::default();
                    for i in t * chunk..((t + 1) * chunk).min(total) {
                        compare(cn, co, arg(fam, i), &mut c, name);
                    }
                    for (s, v) in
                        sums.iter()
                            .zip([c.n, c.bad_new, c.bad_old, c.nan_bits, c.glibc_not_cr])
                    {
                        s.fetch_add(v, Ordering::Relaxed);
                    }
                });
            }
        });
        let v: Vec<u64> = sums.iter().map(|s| s.load(Ordering::Relaxed)).collect();
        let c = Counts {
            n: v[0],
            bad_new: v[1],
            bad_old: v[2],
            nan_bits: v[3],
            glibc_not_cr: v[4],
        };
        report(name, &c);
        fail |= c.bad_new > 0 || c.bad_old > 0;
    }

    println!("{}", if fail { "VERIFY-FAIL" } else { "VERIFY-PASS" });
    if fail {
        std::process::exit(1);
    }
}

/// 2^k exactly, for -1022 <= k <= 1023.
fn pow2(k: i32) -> f64 {
    assert!((-1022..=1023).contains(&k), "{k}");
    f64::from_bits(((k + 1023) as u64) << 52)
}

/// A C hexadecimal floating literal (`0x1.8p-3`, `-0x1p0`, an optional sign), exactly.
fn parse_hex_float(s: &str) -> Option<f64> {
    let (neg, s) = match s.as_bytes().first()? {
        b'-' => (true, &s[1..]),
        b'+' => (false, &s[1..]),
        _ => (false, s),
    };
    let s = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"))?;
    let (mant, exp) = s.split_once(['p', 'P'])?;
    let exp: i32 = exp.trim().parse().ok()?;
    let (int, frac) = mant.split_once('.').unwrap_or((mant, ""));
    let digits = format!("{int}{frac}");
    if digits.len() > 15 {
        return None;
    }
    let m = u64::from_str_radix(&digits, 16).ok()?;
    // m * 2^(exp - 4*len(frac)): the cases' significands fit in 53 bits, so `m as f64` is exact,
    // and the two scalings by powers of two are exact (the literal is a double)
    let e = exp - 4 * frac.len() as i32;
    let v = m as f64 * pow2(e / 2) * pow2(e - e / 2);
    Some(if neg { -v } else { v })
}
