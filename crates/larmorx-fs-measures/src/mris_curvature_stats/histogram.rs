// SPDX-License-Identifier: Apache-2.0
//! A map's histogram (`specs/mris_curvature_stats.md` §5).

use larmorx_core::defects::{FS_1624, FS_1628, FS_1634};
use larmorx_core::glibc_qsort::merge_order;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use super::options::Bins;
use super::table::text;
use super::{PROGRAM, Run};

/// A double cut to a whole number as x86-64's instruction does.
fn cut(v: f64) -> i64 {
    if v.is_nan() || v >= 9_223_372_036_854_775_808.0 || v < -9_223_372_036_854_775_808.0 {
        i64::MIN
    } else {
        v as i64
    }
}

/// How many floats lie between two (their bits as whole numbers in their order).
fn steps(a: f32, b: f32) -> i32 {
    let line = |v: f32| {
        let i = v.to_bits() as i32;
        if i < 0 { i32::MIN.wrapping_sub(i) } else { i }
    };
    line(a).wrapping_sub(line(b)).wrapping_abs()
}

impl Run<'_> {
    /// The bins of the map at hand between `range`'s ends or the ends asked for.
    pub(super) fn histogram(
        &mut self,
        p: &mut Process,
        bins: Bins,
        map: &str,
        suffix: &str,
        range: [f32; 2],
    ) -> Result<(), Stop> {
        let [mut low, mut high] = range;
        if let Some(v) = self.o.start.filter(|&v| v > low && v < range[1]) {
            low = v;
        }
        if let Some(v) = self.o.end.filter(|&v| v < high && v > range[0]) {
            high = v;
        }
        let (min, max) = (f64::from(low), f64::from(high));
        if max <= min {
            let t = format!(
                ": f_maxCurv ({}) < f_minCurv ({})",
                text("%f", max),
                text("%f", min)
            );
            p.error_exit(codes::SIZE, &[PROGRAM, t.as_bytes()].concat())?;
            return Err(Stop::Exit(1));
        }
        let n = bins.count.max(0);
        let mut size = (max - min) / f64::from(bins.count);
        let theirs = p.mode().reproduce();
        let mut refused = cut((min + f64::from(n) * size) * 1e10) > cut(max * 1e10);
        if let Some(own) = self.o.bin_size {
            if theirs {
                p.note(&FS_1624, "the range over the number");
            } else {
                p.note(&FS_1624, "the size given");
                size = own.into();
            }
        }
        if !theirs {
            let end = min + f64::from(n) * size;
            let own = self.o.bin_size.is_some();
            let beyond = own
                && (size.is_nan()
                    || size <= 0.0
                    || end - max > 1e-10 && end - max > 1e-9 * (max - min));
            if refused && !own {
                p.note(&FS_1634, "the bins");
            }
            refused = beyond;
        } else if refused {
            p.note(&FS_1634, "FreeSurfer's refusal");
        }
        if refused {
            let t = [PROGRAM, b": Invalid <binSize> and <bins> combination"].concat();
            p.error_exit(codes::SIZE, &t)?;
            return Err(Stop::Exit(1));
        }
        // (FreeSurfer counts the vertices that were left out too)
        let whole = self.there().count() == self.vertices();
        if !whole {
            p.note(&FS_1628, "the vertices of the histogram");
        }
        let mut sorted: Vec<f32> = if theirs {
            self.values.clone()
        } else {
            self.there().map(|v| self.values[v]).collect()
        };
        // (the C library's sort: what is no number equals every other and stays where the merges leave it)
        merge_order(&mut sorted, |a, b| i32::from(a > b) - i32::from(a < b));
        let mut head = format!("\n{map:>10} bin size = {}\n", text("%f", size));
        head.push_str(&format!("{map:>10} surface vertices = {}\n", sorted.len()));
        let ulps = self.o.steps;
        let near = |a: f32, b: f64| ulps.is_some_and(|n| steps(a, b as f32) <= n);
        let mut counts = vec![0u32; n as usize];
        let (mut begin, mut total) = (0, 0);
        'bins: for (i, count) in counts.iter_mut().enumerate() {
            let from = i as f64 * size + min;
            let to = (i + 1) as f64 * size + min;
            for (k, &v) in sorted.iter().enumerate().skip(begin) {
                let c = f64::from(v);
                if c >= from && c <= to || near(v, from) || near(v, to) {
                    *count += 1;
                    total += 1;
                } else if c > to {
                    begin = k;
                    break;
                }
                if total == sorted.len() {
                    break 'bins;
                }
            }
        }
        head.push_str(&format!("{map:>10} sorted vertices = {total}\n"));
        let ratio = f64::from(total as f32 / sorted.len() as f32);
        head.push_str(&format!("{map:>10} ratio = {}\n", text("%f", ratio)));
        self.out.log(p, head.as_bytes());
        let mut shown = format!("{:<22}{:<22}\tcount\n", "\tbin start", "\tbin end");
        let mut kept = String::new();
        for (i, &c) in counts.iter().enumerate() {
            let from = i as f64 * size + min;
            let to = (i + 1) as f64 * size + min;
            let c = if bins.fraction {
                f64::from(c as f32 / sorted.len() as f32)
            } else {
                c.into()
            };
            let three = |f: &str| [from, to, c].map(|v| text(f, v));
            let [a, b, d] = three("%20.4f");
            shown.push_str(&format!("{a}{b}{d} \n"));
            let [a, b, d] = three("%f");
            kept.push_str(&format!("{a}\t{b}\t{d}\n"));
        }
        p.put_out(shown.as_bytes());
        self.out.histogram(p, suffix, kept.as_bytes());
        Ok(())
    }
}
