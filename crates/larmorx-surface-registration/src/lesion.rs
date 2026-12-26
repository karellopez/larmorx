// SPDX-License-Identifier: Apache-2.0
//! What a lesion hides: a mask drawn on the person's image, read where the cortex lies, becomes the
//! weight of each vertex: 0 where the maps say nothing, 1 elsewhere.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::path::Path;

use larmorx_core::{Affine, dispatch_real_dyn_array};
use larmorx_io::nifti::{ReadOptions, read};

use crate::surface::Surface;
use crate::vec3::{V3, add, dot, scale, sub};
use crate::{Error, fill};

/// The places between the two surfaces a vertex's cortex is looked at, from the inner one to the outer.
const DEPTHS: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

/// A lesion's mask: the voxels that hold a number other than 0.
pub struct Mask {
    shape: [usize; 3],
    /// The first index fastest.
    lesion: Vec<bool>,
    to_voxel: Affine,
}

impl Mask {
    /// `lesion` holds the voxels, the first index fastest; `affine` takes voxels to positions (mm, RAS).
    pub fn new(shape: [usize; 3], lesion: Vec<bool>, affine: &Affine) -> Result<Mask, Error> {
        let bad = |m: String| Error::Input(format!("the lesion's mask: {m}"));
        if lesion.len() != shape.iter().product::<usize>() {
            return Err(bad(format!("{} voxels for {shape:?}", lesion.len())));
        }
        if !lesion.contains(&true) {
            return Err(bad("every voxel is 0".to_owned()));
        }
        let to_voxel = affine.inverse().map_err(|e| bad(e.to_string()))?;
        Ok(Mask {
            shape,
            lesion,
            to_voxel,
        })
    }

    /// The mask of a NIfTI file.
    pub fn read(path: &Path) -> Result<Mask, Error> {
        let name = path.display().to_string();
        let bad = |m: String| Error::File(name.clone(), m);
        let image = read(path, &ReadOptions::default()).map_err(|e| bad(e.to_string()))?;
        let affine = image.affine().map_err(|e| bad(e.to_string()))?;
        let mut shape = [1; 3];
        for (k, &n) in image.data.shape().iter().enumerate() {
            match shape.get_mut(k) {
                Some(s) => *s = n,
                None if n == 1 => {}
                None => return Err(bad("more than one volume".to_owned())),
            }
        }
        // (the transposed view goes through the voxels with the first index fastest)
        let lesion = dispatch_real_dyn_array!(&image.data, a => {
            a.t().iter().map(|v| marked(*v)).collect()
        }, complex => return Err(bad("complex numbers are no mask".to_owned())));
        Mask::new(shape, lesion, &affine)
    }

    /// Whether the voxel at the position `p` is the lesion's.
    fn at(&self, p: V3) -> bool {
        let v = self.to_voxel.transform_point(p);
        let mut at = 0;
        for k in (0..3).rev() {
            let i = (v[k] + 0.5).floor();
            if !(i >= 0.0 && i < self.shape[k] as f64) {
                return false;
            }
            at = at * self.shape[k] + i as usize;
        }
        self.lesion[at]
    }
}

/// Whether a voxel's value marks the lesion: not 0, and a number (some programs write "not a number"
/// outside of the brain).
fn marked<T: Default + PartialOrd>(v: T) -> bool {
    v < T::default() || v > T::default()
}

/// Each vertex's weight: 0 where the cortex between `white` and `pial` (one half of the person's brain,
/// the same mesh, in the mask's own coordinates) meets the lesion, or lies within `margin` mm of such a place
/// along the surface half way between them; 1 elsewhere. `n_threads`: 0 for every logical CPU.
pub fn weight(
    mask: &Mask,
    white: &Surface,
    pial: &Surface,
    margin: f64,
    n_threads: usize,
) -> Result<Vec<f64>, Error> {
    if white.points.len() != pial.points.len() || white.faces != pial.faces {
        return Err(Error::Input(
            "the white and the pial surface are not on one mesh".to_owned(),
        ));
    }
    if !(margin >= 0.0 && margin.is_finite()) {
        return Err(Error::Input(format!(
            "the lesion's margin is a number of mm, 0 or more, not {margin}"
        )));
    }
    let n = white.points.len();
    let between = |v: usize, t: f64| {
        let (a, b) = (white.points[v], pial.points[v]);
        add(scale(a, 1.0 - t), scale(b, t))
    };
    let mut hidden = vec![false; n];
    larmorx_core::parallel::with_threads(n_threads, || {
        fill(&mut hidden, |v| {
            DEPTHS.iter().any(|&t| mask.at(between(v, t)))
        });
    })?;
    if margin > 0.0 {
        let middle: Vec<V3> = (0..n).map(|v| between(v, 0.5)).collect();
        grow(&middle, &white.faces, &mut hidden, margin);
    }
    Ok(hidden
        .into_iter()
        .map(|h| if h { 0.0 } else { 1.0 })
        .collect())
}

/// Marks every vertex within `margin` of a marked one along the mesh's edges.
fn grow(points: &[V3], faces: &[[u32; 3]], marked: &mut [bool], margin: f64) {
    let mut near: Vec<Vec<u32>> = vec![Vec::new(); points.len()];
    for f in faces {
        for k in 0..3 {
            near[f[k] as usize].extend([f[(k + 1) % 3], f[(k + 2) % 3]]);
        }
    }
    let mut far = vec![f64::INFINITY; points.len()];
    // (distances of 0 or more sort as their bits do)
    let mut queue = BinaryHeap::new();
    for (v, _) in marked.iter().enumerate().filter(|m| *m.1) {
        far[v] = 0.0;
        queue.push(Reverse((0u64, v as u32)));
    }
    while let Some(Reverse((bits, v))) = queue.pop() {
        let (d, v) = (f64::from_bits(bits), v as usize);
        if d > far[v] {
            continue;
        }
        marked[v] = true;
        for &w in &near[v] {
            let e = sub(points[v], points[w as usize]);
            let to = d + dot(e, e).sqrt();
            if to <= margin && to < far[w as usize] {
                far[w as usize] = to;
                queue.push(Reverse((to.to_bits(), w)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icosphere::Icosphere;

    /// A ball's surface of 30 mm and one of 33 mm around it, and a mask of 1 mm voxels with one
    /// marked block around `(0, 0, 32)`.
    fn case() -> (Mask, Surface, Surface) {
        let ico = Icosphere::new(4);
        let ball = |r: f64| Surface {
            points: ico.points.iter().map(|&p| scale(p, r)).collect(),
            faces: ico.levels[4].faces.clone(),
            ..Surface::default()
        };
        let affine = Affine::from_zooms([1.0; 3], [-40.0; 3]);
        let mut lesion = vec![false; 81 * 81 * 81];
        for (i, l) in lesion.iter_mut().enumerate() {
            let p = [i % 81, i / 81 % 81, i / 6561].map(|v| v as f64 - 40.0);
            *l = p[0].abs() <= 6.0 && p[1].abs() <= 3.0 && (p[2] - 32.0).abs() <= 2.0;
        }
        let mask = Mask::new([81; 3], lesion, &affine).unwrap();
        (mask, ball(30.0), ball(33.0))
    }

    #[test]
    fn the_cortex_in_the_mask_is_hidden_and_a_margin_around_it() {
        let (mask, white, pial) = case();
        let bare = weight(&mask, &white, &pial, 0.0, 2).unwrap();
        let wide = weight(&mask, &white, &pial, 5.0, 2).unwrap();
        let mut counts = [0; 2];
        for (v, p) in white.points.iter().enumerate() {
            let inside = p[2] > 0.0 && p[0].abs() < 5.4 && p[1].abs() < 2.7;
            let outside = p[2] < 0.0 || p[0].abs() > 7.0 || p[1].abs() > 4.0;
            assert!(!inside || bare[v] == 0.0, "{p:?}");
            assert!(!outside || bare[v] == 1.0, "{p:?}");
            let far = p[2] < 0.0 || p[0].abs() > 12.0 || p[1].abs() > 9.0;
            assert!(!far || wide[v] == 1.0, "{p:?}");
            assert!(bare[v] >= wide[v]);
            counts[0] += usize::from(bare[v] == 0.0);
            counts[1] += usize::from(wide[v] == 0.0);
        }
        assert!(counts[0] >= 8 && counts[1] > 2 * counts[0], "{counts:?}");
    }

    #[test]
    fn what_does_not_fit_is_said() {
        let (mask, white, pial) = case();
        let says = |r: Result<Vec<f64>, Error>| r.unwrap_err().to_string();
        let mut other = pial.clone();
        other.points.pop();
        let mesh = "the white and the pial surface are not on one mesh";
        assert_eq!(says(weight(&mask, &white, &other, 0.0, 2)), mesh);
        assert_eq!(
            says(weight(&mask, &white, &pial, -1.0, 2)),
            "the lesion's margin is a number of mm, 0 or more, not -1"
        );
        let blank = Mask::new(
            [2; 3],
            vec![false; 8],
            &Affine::from_zooms([1.0; 3], [0.0; 3]),
        );
        assert_eq!(
            blank.err().unwrap().to_string(),
            "the lesion's mask: every voxel is 0"
        );
    }
}
