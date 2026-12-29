// SPDX-License-Identifier: Apache-2.0
//! The end of a row of the direction (§4.7 steps 3 to 5), in the copy compiled for the processor's
//! vectors ([`larmorx_core::wide`]; the same bits in every copy).

use larmorx_core::wide::{self, Kernel};

use crate::reg::{P3, dot};

/// Adds to a row of directions `g` the smoothness's sums over 26 neighbours and the barrier's
/// directions, each with its weight, and scales a direction longer than `max` to that length (§4.7
/// steps 3 to 5).
pub fn finish(
    g: &mut [P3],
    smooth: Option<([&[f64]; 3], f64)>,
    barrier: Option<([&[f32]; 3], f64)>,
    max: f64,
) {
    wide::run(Finish {
        g,
        smooth,
        barrier,
        max,
    });
}

struct Finish<'a> {
    g: &'a mut [P3],
    smooth: Option<([&'a [f64]; 3], f64)>,
    barrier: Option<([&'a [f32]; 3], f64)>,
    max: f64,
}

impl Kernel for Finish<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Finish {
            g,
            smooth,
            barrier,
            max,
        } = self;
        if let Some((s, w)) = smooth {
            add_smooth(g, s, w);
        }
        if let Some((b, w)) = barrier {
            add_barrier(g, b, w);
        }
        // (most rows have no direction near the limit: their nodes stay as they are)
        let mut longest = 0.0f64;
        for g in g.iter() {
            let l = dot(*g, *g);
            longest = if l > longest { l } else { longest };
        }
        if longest < max * max * (1.0 - 1e-9) {
            return;
        }
        for g in g.iter_mut() {
            let len = dot(*g, *g).sqrt();
            let k = if len > max { max / len } else { 1.0 };
            *g = [g[0] * k, g[1] * k, g[2] * k];
        }
    }
}

/// A direction's component as it is kept after each term, in single precision.
#[inline(always)]
fn single(v: f64) -> f64 {
    f64::from(v as f32)
}

#[inline(always)]
fn add_smooth(g: &mut [P3], [x, y, z]: [&[f64]; 3], w: f64) {
    let n = g.len();
    let (x, y, z) = (&x[..n], &y[..n], &z[..n]);
    for i in 0..n {
        g[i][0] = single(g[i][0] + w * x[i] / 26.0);
        g[i][1] = single(g[i][1] + w * y[i] / 26.0);
        g[i][2] = single(g[i][2] + w * z[i] / 26.0);
    }
}

#[inline(always)]
fn add_barrier(g: &mut [P3], [x, y, z]: [&[f32]; 3], w: f64) {
    let n = g.len();
    let (x, y, z) = (&x[..n], &y[..n], &z[..n]);
    for i in 0..n {
        g[i][0] = single(g[i][0] + w * f64::from(x[i]));
        g[i][1] = single(g[i][1] + w * f64::from(y[i]));
        g[i][2] = single(g[i][2] + w * f64::from(z[i]));
    }
}
