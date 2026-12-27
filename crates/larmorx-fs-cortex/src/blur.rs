// SPDX-License-Identifier: Apache-2.0
//! Values of vertices averaged with their neighbours', again and again: FreeSurfer's smoothing on a surface
//! (`specs/mri_surf2surf.md` §5).
//!
//! The frames are smoothed sixteen side by side, so that a vertex's sum is one vector's: its neighbours lie anywhere in memory, their
//! sixteen numbers together.

use std::mem::swap;

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::Process;
use larmorx_fs_core::sse::{add32, div32};
use larmorx_fs_surf::shape::fours;
use larmorx_fs_surf::threads::{each, pieces};
use larmorx_fs_surf::{Mesh, Shape, Surface};

/// The vertices of a job.
const PIECE: usize = 4096;

/// How many passes are a Gaussian of a width (mm) on a surface: by the average area of its vertices.
pub fn times(p: &mut Process, s: &Surface, fwhm: f64) -> i32 {
    let mut shape = Shape::bare(s.mesh.clone(), fours(&s.position));
    shape.measure_normals_alone(p);
    let faces = shape.measure_face_areas();
    let total = faces.iter().fold(0.0f32, |t, &a| t + a);
    let mut area = f64::from(total) / s.position.len().max(1) as f64;
    if s.group_area > 0.0 {
        area = f64::from(s.group_area) / s.position.len().max(1) as f64;
    }
    let std = fwhm / larmorx_core::math::log(256.0).sqrt();
    (1.14 * (4.0 * std::f64::consts::PI * std * std) / (7.0 * area) + 0.5).floor() as i32
}

/// Every vertex's neighbours that count, one list after the other.
struct Near {
    start: Vec<u32>,
    list: Vec<u32>,
}

impl Near {
    fn new(mesh: &Mesh, mask: Option<&[bool]>) -> Near {
        let all = mesh.neighbours();
        let n = mesh.vertices();
        let mut near = Near {
            start: Vec::with_capacity(n + 1),
            list: Vec::with_capacity(all.items().len()),
        };
        near.start.push(0);
        let counts = |v: u32| mask.is_none_or(|m| m[v as usize]);
        for v in 0..n {
            if counts(v as u32) {
                near.list.extend(all.of(v).iter().filter(|&&u| counts(u)));
            }
            near.start.push(near.list.len() as u32);
        }
        near
    }

    #[inline(always)]
    fn of(&self, v: usize) -> &[u32] {
        &self.list[self.start[v] as usize..self.start[v + 1] as usize]
    }
}

/// One pass of `N` frames over some vertices.
struct Pass<'a, const N: usize> {
    near: &'a Near,
    first: usize,
    from: &'a [[f32; N]],
    to: &'a mut [[f32; N]],
}

impl<const N: usize> Kernel for Pass<'_, N> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for (k, to) in self.to.iter_mut().enumerate() {
            let mut sum = self.from[self.first + k];
            let near = self.near.of(self.first + k);
            for &j in near {
                let v = &self.from[j as usize];
                for i in 0..N {
                    sum[i] += v[i];
                }
            }
            let n = (near.len() + 1) as f32;
            for i in 0..N {
                to[i] = sum[i] / n;
            }
        }
    }
}

/// One pass where values are not numbers or infinite: what an x86-64 processor gives.
fn odd_pass<const N: usize>(near: &Near, first: usize, from: &[[f32; N]], to: &mut [[f32; N]]) {
    for (k, to) in to.iter_mut().enumerate() {
        let near = near.of(first + k);
        let n = (near.len() + 1) as f32;
        for (i, x) in to.iter_mut().enumerate() {
            let own = from[first + k][i];
            *x = div32(
                near.iter().fold(own, |s, &j| add32(s, from[j as usize][i])),
                n,
            );
        }
    }
}

/// `N` frames, all passes.
fn some<const N: usize>(near: &Near, frames: &mut [&mut [[u8; 4]]], passes: i32, threads: usize) {
    let n = near.start.len() - 1;
    let mut from = vec![[0f32; N]; n];
    for (i, f) in frames.iter().enumerate() {
        for (x, b) in from.iter_mut().zip(f.iter()) {
            x[i] = f32::from_le_bytes(*b);
        }
    }
    let odd = from.iter().flatten().any(|v| !v.is_finite());
    let mut to = vec![[0f32; N]; n];
    for _ in 0..passes {
        each(threads, pieces(&mut to, PIECE), |(first, to)| {
            if odd {
                odd_pass(near, first, &from, to);
            } else {
                wide::run(Pass {
                    near,
                    first,
                    from: &from,
                    to,
                });
            }
        });
        swap(&mut from, &mut to);
    }
    for (i, f) in frames.iter_mut().enumerate() {
        for (x, b) in from.iter().zip(f.iter_mut()) {
            *b = x[i].to_le_bytes();
        }
    }
}

/// `passes` times, every vertex's value the mean of its own and its neighbours': `values` holds a `float` a vertex, frame after frame.
pub fn average(mesh: &Mesh, values: &mut [u8], passes: i32, threads: usize) {
    average_within(mesh, values, None, passes, threads);
}

/// The same within a mask: the vertices outside are 0 and left out of the means.
pub fn average_within(
    mesh: &Mesh,
    values: &mut [u8],
    mask: Option<&[bool]>,
    passes: i32,
    threads: usize,
) {
    let n = mesh.vertices();
    if passes < 1 || n == 0 {
        return;
    }
    let near = Near::new(mesh, mask);
    let mut frames: Vec<&mut [[u8; 4]]> = values.as_chunks_mut::<4>().0.chunks_mut(n).collect();
    if let Some(mask) = mask {
        for f in &mut frames {
            for (x, k) in f.iter_mut().zip(mask) {
                if !k {
                    *x = [0; 4];
                }
            }
        }
    }
    for group in frames.chunks_mut(16) {
        match group.len() {
            1 => some::<1>(&near, group, passes, threads),
            2..=4 => some::<4>(&near, group, passes, threads),
            _ => some::<16>(&near, group, passes, threads),
        }
    }
}
