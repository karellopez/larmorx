// SPDX-License-Identifier: Apache-2.0
//! The likelihood's energy (§4.4) and direction (§4.7 step 2) over the nodes that have one (FREE:
//! relay 38). They are about one node in nine on a head (the others are background within background),
//! so each slab keeps their list, each with its class's numbers beside it, and a slab's loop runs in
//! the copy compiled for the processor ([`larmorx_core::wide`]), where a coordinate's rounding is one
//! instruction.

use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

use crate::image::Image;
use crate::model::NO_CLASS;
use crate::quick::pull::Likely;
use crate::reg::{D3, Gaussians, P3, along, dot, is_unknown};

/// A node with a likelihood: its place in its slab, whether its label is unknown, its class's mean,
/// variance and `log det` (0, 4 and 0 for a node without a class: `v^2 / 4`).
#[derive(Clone, Copy)]
struct Node {
    at: u32,
    unknown: bool,
    mean: f32,
    var: f32,
    logdet: f64,
}

/// Each slab's nodes with a likelihood: all, and those left when the label term's nodes are taken
/// out.
#[derive(Default)]
pub struct Nodes {
    all: Vec<Vec<Node>>,
    used: Vec<Vec<Node>>,
    /// The slabs whose lists differ.
    less: Vec<bool>,
}

impl Nodes {
    /// The nodes that `skip` does not leave out, of slabs of `plane` nodes.
    pub fn new(
        plane: usize,
        skip: &[bool],
        label: &[u16],
        class: &[u32],
        gauss: &Gaussians,
    ) -> Nodes {
        let all: Vec<Vec<Node>> = (0..skip.len() / plane)
            .into_par_iter()
            .map(|x| {
                (0..plane)
                    .filter(|&at| !skip[x * plane + at])
                    .map(|at| {
                        let i = x * plane + at;
                        let (mean, var, logdet) = match class[i] {
                            NO_CLASS => (0.0, 4.0, 0.0),
                            c => {
                                let c = c as usize;
                                (gauss.mean[c], gauss.var[c], gauss.logdet[c])
                            }
                        };
                        Node {
                            at: at as u32,
                            unknown: is_unknown(label[i]),
                            mean,
                            var,
                            logdet,
                        }
                    })
                    .collect()
            })
            .collect();
        Nodes {
            less: vec![false; all.len()],
            used: all.clone(),
            all,
        }
    }

    /// Each slab's nodes, the label term's among them, for the quick way ([`crate::quick`]).
    pub(crate) fn lists(&self, nz: usize) -> Vec<Likely> {
        let of = |nodes: &Vec<Node>| Likely {
            at: nodes.iter().map(|n| n.at).collect(),
            to: (nodes.iter().map(|n| n.at + 2 * (n.at - n.at % nz as u32))).collect(),
            mean: nodes.iter().map(|n| n.mean).collect(),
            share: (nodes.iter().map(|n| (1.0 / f64::from(n.var)) as f32)).collect(),
            logdet: nodes.iter().map(|n| n.logdet).collect(),
            unknown: nodes.iter().map(|n| n.unknown).collect(),
        };
        self.all.par_iter().map(of).collect()
    }

    /// Leaves out the nodes `label_node` marks (all slabs' marks, in order).
    pub fn leave_out(&mut self, plane: usize, label_node: &[bool]) {
        self.used
            .par_iter_mut()
            .zip(&self.all)
            .zip(label_node.par_chunks(plane))
            .zip(&mut self.less)
            .for_each(|(((used, all), marks), less)| {
                // (few slabs have label nodes: the others' lists stay)
                let some = marks.iter().any(|&m| m);
                if some || *less {
                    used.clear();
                    used.extend(all.iter().filter(|n| !marks[n.at as usize]));
                }
                *less = some;
            });
    }

    /// Slab `x`'s energy: the sum of `(v - mean)^2 / variance + log det` of the image's samples `v` at
    /// the slab's positions `pos`, or `pos + dt g` with `line` `(g, dt)`; the squared distance in single
    /// precision, the sum in double.
    pub fn energy(&self, x: usize, image: &Image, pos: &[P3], line: Option<(&[D3], f64)>) -> f64 {
        wide::run(Energy {
            nodes: &self.used[x],
            image,
            pos,
            line,
        })
    }

    /// Adds `weight` times slab `x`'s directions at the positions `pos` to `out`.
    pub fn direction(
        &self,
        x: usize,
        [image, blurred]: [&Image; 2],
        pos: &[P3],
        weight: f64,
        out: &mut [P3],
    ) {
        wide::run(Direction {
            nodes: &self.used[x],
            image,
            blurred,
            pos,
            weight,
            out,
        });
    }
}

struct Energy<'a> {
    nodes: &'a [Node],
    image: &'a Image,
    pos: &'a [P3],
    line: Option<(&'a [D3], f64)>,
}

impl Kernel for Energy<'_> {
    type Out = f64;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> f64 {
        let mut sum = 0.0;
        for n in self.nodes {
            let i = n.at as usize;
            let mut p = self.pos[i];
            if let Some((g, dt)) = self.line {
                p = along(p, g[i], dt as f32);
            }
            let d = self.image.sample_single(p) - n.mean;
            sum += f64::from(d * d / n.var) + n.logdet;
        }
        sum
    }
}

struct Direction<'a> {
    nodes: &'a [Node],
    image: &'a Image,
    blurred: &'a Image,
    pos: &'a [P3],
    weight: f64,
    out: &'a mut [P3],
}

impl Kernel for Direction<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for n in self.nodes {
            let p = self.pos[n.at as usize];
            let v = self.image.sample_single(p);
            let mut e = (n.mean - v).clamp(-1000.0, 1000.0) * (1.0 / f64::from(n.var)) as f32;
            // (nothing there: below the least step of single precision, a brain mask's edge a hair away)
            if n.unknown && v.abs() < f32::EPSILON {
                e = e.min(0.5);
            }
            // the direction (relay 34): the gradient of the blurred input as §4.5 step 3 stores it
            // (bytes for recon-all's input), divided by its length when that is at least
            // FLT_EPSILON, else left as it is
            let g = self.blurred.gradient(p);
            let len = dot(g, g).sqrt();
            let k = if len >= f32::EPSILON as f64 { len } else { 1.0 };
            let out = &mut self.out[n.at as usize];
            for a in 0..3 {
                let along = (g[a] / k) as f32 * e;
                out[a] = f64::from((out[a] + self.weight * f64::from(along)) as f32);
            }
        }
    }
}
