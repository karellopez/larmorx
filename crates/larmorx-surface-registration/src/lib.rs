// SPDX-License-Identifier: Apache-2.0
//! larmorx's own registration of cortical surfaces on the sphere, used where fMRIPrep runs MSM.
//!
//! A person's cortex, mapped to a sphere, is moved over a reference sphere (fsLR's) until its
//! folding pattern lies on the reference's. The movement is a mesh: the vertices of a regular
//! mesh of the sphere (an icosahedron whose triangles are split in four, level by level) are the
//! unknowns, and what lies between them moves with their triangles. The energy that is lowered is
//! continuous in the vertices' positions and has two parts ([`energy`]):
//!
//! - the squared difference between the person's map and the reference's, after the straight line
//!   (a gain and an offset) that fits the one to the other best: lowering it raises their
//!   correlation (Fischl, Sereno, Tootell and Dale, Human Brain Mapping 8, 1999, align folding
//!   patterns on the sphere by a squared difference and a price on distortion);
//! - a price on each triangle's change of shape and of area that is the same for a stretch and for
//!   its reverse, and grows without limit as a triangle's area goes to nothing: the MIPS energy of
//!   Hormann and Greiner (2000) with an area term in the manner of Degener, Meseth and Klein
//!   (2003). A step that turns a triangle over has an infinite energy and is never taken, so the
//!   movement cannot fold.
//!
//! It is lowered by its derivatives: Gauss-Newton steps, each a sparse linear system solved by
//! conjugate gradients ([`solve`]), from coarse meshes to fine ones ([`register`]), after a search
//! for the best rotation ([`rotation`]). Nothing is labelled and nothing is drawn at random; sums
//! run over fixed pieces, so every thread count gives the same bits.
//!
//! [`PROVENANCE.md`](../PROVENANCE.md) names each idea's published source and what was never read.
#![forbid(unsafe_code)]

pub mod cli;
pub mod energy;
pub mod icosphere;
pub mod lesion;
pub mod locate;
pub mod maps;
pub mod metric;
pub mod register;
pub mod rotation;
pub mod solve;
pub mod standard;
pub mod surface;
pub mod untangle;
mod vec3;

pub use register::{Input, Options, Registration, register};
pub use surface::Surface;

/// What can be wrong with a registration's input.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Input(String),
    #[error("{0}: {1}")]
    File(String, String),
    #[error(transparent)]
    Threads(#[from] larmorx_core::parallel::ThreadPoolError),
}

/// The pieces work is cut into: fixed, so that sums do not depend on the thread count.
pub(crate) const PIECE: usize = 1024;

/// The sum of `f(i)` for `i` in `0..n`, `K` sums at once: each piece's sums on its own, then the
/// pieces' in order.
pub(crate) fn sum<const K: usize>(n: usize, f: impl Fn(usize) -> [f64; K] + Sync) -> [f64; K] {
    use rayon::prelude::*;
    let pieces: Vec<[f64; K]> = (0..n.div_ceil(PIECE))
        .into_par_iter()
        .map(|p| {
            let mut s = [0.0; K];
            for i in p * PIECE..((p + 1) * PIECE).min(n) {
                let v = f(i);
                for k in 0..K {
                    s[k] += v[k];
                }
            }
            s
        })
        .collect();
    let mut s = [0.0; K];
    for p in pieces {
        for k in 0..K {
            s[k] += p[k];
        }
    }
    s
}

/// `out[i] = f(i)`, in pieces.
pub(crate) fn fill<T: Send>(out: &mut [T], f: impl Fn(usize) -> T + Sync) {
    use rayon::prelude::*;
    out.par_chunks_mut(PIECE).enumerate().for_each(|(p, o)| {
        for (k, v) in o.iter_mut().enumerate() {
            *v = f(p * PIECE + k);
        }
    });
}
