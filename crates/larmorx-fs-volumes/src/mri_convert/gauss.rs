// SPDX-License-Identifier: Apache-2.0
//! The Gaussian smoothing of a volume of whole numbers in its own voxels (`MRIgaussianSmoothNI`,
//! `specs/freesurfer-filter.md` §10): along each axis in turn, every line's sums rounded to the voxels'
//! type before the next axis takes them. A volume of floats is the library's.

use larmorx_core::wide::{self, Kernel};
use larmorx_core::x87::F80;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::sse::{div64, narrow, widen};
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use crate::segmentation::parallel;
use crate::voxels::{Values, encode_all};

/// The rows that go through the slices together.
const ROWS: usize = 8;

/// The weights of the voxels `-reach` to `reach` from a place; the voxels past the ends are 0.
struct Weights {
    all: Vec<f32>,
    reach: usize,
    /// The row in the middle of FreeSurfer's matrix, for the sum of its weights.
    middle: Vec<f32>,
}

/// The volume smoothed by a Gaussian of these deviations (mm), in place.
pub(super) fn smooth(
    p: &mut Process,
    m: &mut Mri,
    deviations: [f64; 3],
    threads: usize,
) -> Result<(), Stop> {
    let whole = matches!(
        m.kind,
        types::UCHAR | types::SHORT | types::USHRT | types::INT
    );
    let small = |v: &Values| {
        let mut most = 0f32;
        v.pieces(0..v.count(), |v| {
            most = v
                .iter()
                .fold(most, |a, v| if v.abs() > a { v.abs() } else { a });
        });
        most < 1e8
    };
    let plain = whole && p.gdiag_no <= 0 && Values::of(m).as_ref().is_some_and(small);
    let mut weights = None;
    if plain {
        weights = all_weights(p, m, deviations)?;
    }
    let Some(weights) = weights else {
        p.mri_gaussian_smooth_ni(m, deviations, Dst::Src, threads)?;
        return Ok(());
    };
    let g = &m.geom;
    let size = [g.width, g.height, g.depth].map(|n| n as usize);
    let (kind, each) = (m.kind, m.bytes_per_vox as usize);
    let frame = size.iter().product::<usize>() * each;
    let scale = scale_of(&weights);
    let bytes = m.voxels.as_deref_mut().unwrap_or_default();
    parallel(threads, || {
        for bytes in bytes.chunks_mut(frame) {
            in_slices(bytes, kind, each, size, &weights);
            if let Some(w) = &weights[2] {
                through_slices(bytes, kind, each, size, w);
            }
            let pieces = bytes.par_chunks_mut(size[0] * size[1] * each);
            pieces.for_each(|bytes| divide(bytes, kind, scale));
        }
    });
    Ok(())
}

/// Each axis' weights, none for an axis that is not smoothed; none at all where the library's
/// matrix is not one row of weights moved along.
fn all_weights(
    p: &mut Process,
    m: &Mri,
    deviations: [f64; 3],
) -> Result<Option<[Option<Weights>; 3]>, Stop> {
    let g = &m.geom;
    let axes = [(g.width, g.xsize), (g.height, g.ysize), (g.depth, g.zsize)];
    let mut out = [None, None, None];
    for (k, (n, size)) in axes.into_iter().enumerate() {
        let std = deviations[k];
        if std.is_nan() || std <= 0.0 {
            continue;
        }
        let s = narrow(div64(std, widen(size)));
        let Returned::New(matrix) = p.gaussian_matrix(n, s, 1, None)? else {
            return Ok(None);
        };
        let first: Vec<f32> = (1..=n).map(|c| matrix.at(1, c)).collect();
        let down = (1..=n).map(|r| matrix.at(r, 1).to_bits());
        let moves = first.iter().map(|v| v.to_bits()).eq(down);
        let reach = first.iter().rposition(|v| *v != 0.0);
        let (Some(reach), true) = (reach, moves && first.iter().all(|v| v.is_finite())) else {
            return Ok(None);
        };
        let middle = match n {
            1 => vec![1.0],
            _ => (1..=n).map(|c| matrix.at(n / 2, c)).collect(),
        };
        out[k] = Some(Weights {
            all: (0..=2 * reach).map(|i| first[i.abs_diff(reach)]).collect(),
            reach,
            middle,
        });
    }
    Ok(Some(out))
}

/// The sum of the kernel's products, in extended precision.
fn scale_of(weights: &[Option<Weights>; 3]) -> F80 {
    let one = [1f32];
    let [a, b, c] = [0, 1, 2].map(|k| weights[k].as_ref().map_or(&one[..], |w| &w.middle));
    let mut sum = F80::from_f64(0.0);
    for &a in a {
        for &b in b {
            let ab = widen(a) * widen(b);
            if ab == 0.0 {
                continue;
            }
            for &c in c {
                let v = ab * widen(c);
                if v != 0.0 {
                    sum += F80::from_f64(v);
                }
            }
        }
    }
    sum
}

/// Each voxel by the sum of the weights.
fn divide(bytes: &mut [u8], kind: i32, scale: F80) {
    let by = |v: f32| (F80::from_f64(widen(v)) / scale).to_f32();
    if kind == types::UCHAR {
        let table: [u8; 256] = std::array::from_fn(|v| crate::voxels::to_byte(by(v as f32)));
        bytes.iter_mut().for_each(|b| *b = table[*b as usize]);
        return;
    }
    let size = if kind == types::INT { 4 } else { 2 };
    let mut values = [0f32; 1024];
    // (the last quotient is most often asked for again)
    let mut last = (0f32, 0f32);
    for bytes in bytes.chunks_mut(1024 * size) {
        let values = &mut values[..bytes.len() / size];
        Values::from_bytes(kind, bytes).read(0, values);
        for v in values.iter_mut() {
            if *v != last.0 {
                last = (*v, by(*v));
            }
            *v = last.1;
        }
        encode_all(kind, values, bytes);
    }
}

/// `out[i]` the sum of `weights[r] * rows[r][i]`, the rows in their order.
struct Sums<'a, 'b> {
    rows: &'a [&'b [f32]],
    weights: &'a [f32],
    out: &'a mut [f32],
}

impl Kernel for Sums<'_, '_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        const LANES: usize = 64;
        let n = self.out.len();
        let mut at = 0;
        while at + LANES <= n {
            let mut sum = [0f32; LANES];
            for (row, w) in self.rows.iter().zip(self.weights) {
                let row: &[f32; LANES] = row[at..at + LANES].try_into().expect("the lanes");
                for (s, v) in sum.iter_mut().zip(row) {
                    *s += w * v;
                }
            }
            self.out[at..at + LANES].copy_from_slice(&sum);
            at += LANES;
        }
        for (i, out) in self.out.iter_mut().enumerate().skip(at) {
            let of = self.rows.iter().zip(self.weights);
            *out = of.fold(0.0, |s, (row, w)| s + w * row[i]);
        }
    }
}

/// Along the columns, then along the rows, of every slice.
fn in_slices(
    bytes: &mut [u8],
    kind: i32,
    each: usize,
    [w, h, _]: [usize; 3],
    weights: &[Option<Weights>; 3],
) {
    let [along, down, _] = weights;
    if along.is_none() && down.is_none() {
        return;
    }
    bytes.par_chunks_mut(w * h * each).for_each(|slice| {
        let mut out = vec![0f32; w];
        if let Some(k) = along {
            let mut pad = vec![0f32; w + 2 * k.reach];
            for row in slice.chunks_mut(w * each) {
                Values::from_bytes(kind, row).read(0, &mut pad[k.reach..k.reach + w]);
                let rows: Vec<&[f32]> = (0..k.all.len()).map(|i| &pad[i..i + w]).collect();
                wide::run(Sums {
                    rows: &rows,
                    weights: &k.all,
                    out: &mut out,
                });
                encode_all(kind, &out, row);
            }
        }
        if let Some(k) = down {
            let mut old = vec![0f32; w * h];
            Values::from_bytes(kind, slice).read(0, &mut old);
            for (y, row) in slice.chunks_mut(w * each).enumerate() {
                across(k, &old, w, y, h, &mut out);
                encode_all(kind, &out, row);
            }
        }
    });
}

/// The sums at place `at` of an axis of `n`, whose `n` lines of `w` voxels are `old`.
fn across(k: &Weights, old: &[f32], w: usize, at: usize, n: usize, out: &mut [f32]) {
    let from = at.saturating_sub(k.reach);
    let to = (at + k.reach + 1).min(n);
    let rows: Vec<&[f32]> = (from..to).map(|i| &old[i * w..][..w]).collect();
    wide::run(Sums {
        rows: &rows,
        weights: &k.all[k.reach + from - at..],
        out,
    });
}

/// Along the slices.
fn through_slices(bytes: &mut [u8], kind: i32, each: usize, [w, h, d]: [usize; 3], k: &Weights) {
    let mut tiles: Vec<Vec<&mut [u8]>> = Vec::new();
    tiles.resize_with(h.div_ceil(ROWS), || Vec::with_capacity(d));
    for slice in bytes.chunks_mut(w * h * each) {
        for (tile, rows) in tiles.iter_mut().zip(slice.chunks_mut(ROWS * w * each)) {
            tile.push(rows);
        }
    }
    tiles.into_par_iter().for_each(|mut tile| {
        let n = tile[0].len() / each;
        let mut old = vec![0f32; n * d];
        for (old, rows) in old.chunks_mut(n).zip(&tile) {
            Values::from_bytes(kind, rows).read(0, old);
        }
        let mut out = vec![0f32; n];
        for (z, rows) in tile.iter_mut().enumerate() {
            across(k, &old, n, z, d, &mut out);
            encode_all(kind, &out, rows);
        }
    });
}
