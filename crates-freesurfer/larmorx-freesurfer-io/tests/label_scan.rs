// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `label_scan::scan_point_fast` against the general scanner (`label::scan_point_scanf`, glibc's
//! `sscanf(cp, "%d %f %f %f %f", ...)`): on every line the fast reader answers, the same values
//! bit for bit and the same `errno`; lines of every form (plain, signs, white space, long
//! fractions, exponents, hexadecimal, `inf`/`nan`, junk after a field, too few fields), and a
//! sweep of LabelWrite's own formats (`%.3f` coordinates, `%.10f` statistics) over a seeded range.

use larmorx_freesurfer_io::label::scan_point_scanf;
use larmorx_freesurfer_io::label_scan::scan_point_fast;

fn check(line: &str) -> bool {
    let fast = scan_point_fast(line.as_bytes());
    for start in [0, 2, 22] {
        let mut e = start;
        let (n, vno, v) = scan_point_scanf(&mut e, line.as_bytes());
        if let Some((fvno, fv)) = fast {
            assert_eq!(n, 5, "{line:?}: the scanner reads {n} fields");
            assert_eq!(fvno, vno, "{line:?}");
            for k in 0..4 {
                assert_eq!(fv[k].to_bits(), v[k].to_bits(), "{line:?} field {k}");
            }
            assert_eq!(e, start, "{line:?}: errno changed by the scanner");
        }
    }
    fast.is_some()
}

#[test]
fn the_forms_agree_or_go_to_the_scanner() {
    let plain = [
        "0  -8.500  -95.500  -27.500 0.0000000000",
        "110817  12.250  -3.000  44.125 1.0000000000",
        "5 1 2 3 4",
        "+5 +1.5 -0 -0.000 .5",
        "7\t1.\t2.25\r3.125 4",
        "  12 0.001 0.010 0.100 16777216",
        "999999999 16777.216 -16777.215 0.0000000001 1e0",
        "3 0.1 0.2 0.3 0.6152345678",
        "3 1.5 2.5 3.5 4.5 trailing words",
    ];
    let general = [
        "1 1e3 2 3 4",
        "1 0x10 2 3 4",
        "1 inf 2 3 4",
        "1 nan 2 3 4",
        "1 1.5x 2 3 4",
        "1 2 3",
        "",
        "1234567890 1 2 3 4",
        "1 16777217 2 3 4",
        "1 . 2 3 4",
        "1 1.2.3 2 3 4",
        "1 123456789012345678901234 2 3 4",
        "- 1 2 3 4",
        "1a 1 2 3 4",
    ];
    let mut fast = 0;
    for l in plain.iter().chain(general.iter()) {
        fast += usize::from(check(l));
    }
    assert!(fast >= 7, "the plain lines take the fast path ({fast})");
    for l in general {
        if l != "1 1e3 2 3 4" {
            assert!(scan_point_fast(l.as_bytes()).is_none(), "{l:?}");
        }
    }
}

#[test]
fn label_write_formats_agree_over_a_sweep() {
    // a seeded linear congruential sequence (no transcendental functions)
    let mut s: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = || {
        s = s
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        s >> 11
    };
    let mut fast = 0usize;
    for k in 0..100_000u64 {
        let x = (next() % 40_000_001) as i64 - 20_000_000; // thousandths: -20000.000 to 20000.000
        let y = (next() % 2_000_001) as i64 - 1_000_000;
        let stat = next() % 20_000_000_001; // ten-billionths: 0 to 2
        let stat = if k % 3 == 0 {
            stat / 10_000_000_000 * 10_000_000_000
        } else {
            stat
        };
        let line = format!(
            "{}  {}{}.{:03}  {}{}.{:03}  {}.{:03} {}.{:010}",
            k,
            if x < 0 { "-" } else { "" },
            x.abs() / 1000,
            x.abs() % 1000,
            if y < 0 { "-" } else { "" },
            y.abs() / 1000,
            y.abs() % 1000,
            k % 300,
            k % 1000,
            stat / 10_000_000_000,
            stat % 10_000_000_000
        );
        fast += usize::from(check(&line));
    }
    assert!(
        fast > 20_000,
        "the fast path takes a third of the lines ({fast})"
    );
}
