// SPDX-License-Identifier: Apache-2.0
//! A volume read at many points (spec §18), for the callers that resample whole volumes: the samples of
//! `MRIsampleVolumeFrameType` for the types and kinds that need no message, on any thread, and the values stored as
//! `MRIsetVoxVal` stores them. The rest goes through the samplers of [`super::sample`], one point at a time.

use super::sample::{sample_type, whole3};
use crate::mri::{Mri, types};
use crate::sse::{self, narrow, widen};

/// A voxel type the samplers read.
pub(crate) trait Element: Sync {
    const BYTES: usize;
    fn value(b: &[u8]) -> f64;
}

macro_rules! element {
    ($name:ident, $t:ty, $n:expr, $value:expr) => {
        pub(crate) struct $name;
        impl Element for $name {
            const BYTES: usize = $n;
            #[inline(always)]
            fn value(b: &[u8]) -> f64 {
                let mut v = [0u8; $n];
                v.copy_from_slice(&b[..$n]);
                $value(<$t>::from_le_bytes(v))
            }
        }
    };
}
element!(Byte, u8, 1, f64::from);
element!(Short, i16, 2, f64::from);
element!(Word, u16, 2, f64::from);
element!(Int, i32, 4, f64::from);
element!(Float, f32, 4, widen);

/// How a point between the voxels is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Between {
    Linear,
    Nearest,
}

impl Between {
    /// The way of an interpolation's number, for the numbers that give a value at every point.
    pub(crate) fn of(kind: i32) -> Option<Between> {
        match kind {
            sample_type::TRILINEAR => Some(Between::Linear),
            sample_type::SINC | sample_type::CUBIC_BSPLINE => None,
            _ => Some(Between::Nearest),
        }
    }
}

/// One frame of a volume to be read at points.
#[derive(Clone, Copy)]
pub(crate) struct Points<'a> {
    voxels: &'a [u8],
    n: [i32; 3],
    outside: f64,
}

/// Whether [`Points`] reads the volume: every voxel there, of a type both samplers read alike in both modes.
pub(crate) fn readable(m: &Mri) -> bool {
    let size = match m.kind {
        types::UCHAR => 1,
        types::SHORT | types::USHRT => 2,
        types::INT | types::FLOAT => 4,
        _ => return false,
    };
    let g = &m.geom;
    g.width > 0
        && g.height > 0
        && g.depth > 0
        && m.nframes > 0
        && m.voxels.as_ref().is_some_and(|v| {
            v.len()
                == g.width as usize
                    * g.height as usize
                    * g.depth as usize
                    * m.nframes as usize
                    * size
        })
}

impl<'a> Points<'a> {
    /// Frame `f` of a volume that is [`readable`].
    pub(crate) fn of(m: &'a Mri, f: usize) -> Points<'a> {
        let g = &m.geom;
        let v = m.voxels.as_deref().unwrap_or_default();
        let one = v.len() / m.nframes as usize;
        Points {
            voxels: &v[f * one..][..one],
            n: [g.width, g.height, g.depth],
            outside: m.outside_val,
        }
    }

    #[inline(always)]
    fn voxel<E: Element>(&self, i: usize) -> f64 {
        E::value(&self.voxels[i * E::BYTES..])
    }

    #[inline(always)]
    fn at(&self, p: [i32; 3]) -> usize {
        (p[2] as usize * self.n[1] as usize + p[1] as usize) * self.n[0] as usize + p[0] as usize
    }

    /// §15's `MRIindexNotInVolume` answer 1.
    #[inline(always)]
    fn beyond(&self, p: [f64; 3]) -> bool {
        let inside = (0..3).all(|k| p[k] >= 0.0 && p[k] <= f64::from(self.n[k] - 1));
        !inside
            && !(0..3).all(|k| {
                let q = p[k].round_ties_even() as f32;
                q >= 0.0 && q < self.n[k] as f32
            })
    }

    /// The nearest voxel's value.
    #[inline(always)]
    fn nearest<E: Element>(&self, p: [f64; 3]) -> f64 {
        if self.beyond(p) {
            return self.outside;
        }
        let q = [0, 1, 2].map(|k| {
            let v = if p[k] < 0.0 { p[k] - 0.5 } else { p[k] + 0.5 };
            (v as i32).max(0).min(self.n[k] - 1)
        });
        widen(narrow(self.voxel::<E>(self.at(q))))
    }

    /// The value at a point.
    #[inline(always)]
    pub(crate) fn sample<E: Element>(&self, p: [f64; 3], how: Between) -> f64 {
        if how == Between::Nearest || whole3(p[0], p[1], p[2]) {
            return self.nearest::<E>(p);
        }
        if self.beyond(p) {
            return self.outside;
        }
        let mut lo = [0usize; 3];
        let mut up = [0usize; 3];
        let mut over = [0f64; 3];
        let steps = [
            1,
            self.n[0] as usize,
            self.n[0] as usize * self.n[1] as usize,
        ];
        for k in 0..3 {
            // (never at the extent or past it: that is beyond)
            let c = if p[k] < 0.0 { 0.0 } else { p[k] };
            let i = c as i32;
            lo[k] = i as usize * steps[k];
            up[k] = if i + 1 < self.n[k] { steps[k] } else { 0 };
            over[k] = c - f64::from(i as f32);
        }
        let under = over.map(|v| 1.0 - v);
        let first = lo[0] + lo[1] + lo[2];
        let v: [f64; 8] = std::array::from_fn(|i| {
            self.voxel::<E>(
                first
                    + if i & 4 != 0 { up[0] } else { 0 }
                    + if i & 2 != 0 { up[1] } else { 0 }
                    + if i & 1 != 0 { up[2] } else { 0 },
            )
        });
        let w = |i: usize| {
            let x = if i & 4 != 0 { over[0] } else { under[0] };
            let y = if i & 2 != 0 { over[1] } else { under[1] };
            let z = if i & 1 != 0 { over[2] } else { under[2] };
            x * y * z
        };
        let t: [f64; 8] = std::array::from_fn(|i| w(i) * v[i]);
        let s = t[3] + (t[0] + t[1] + t[2]) + t[4];
        let s = t[6] + (t[5] + s) + t[7];
        if !s.is_nan() {
            return s;
        }
        // which NaN it is, in the original's order of operands
        let t: [f64; 8] = std::array::from_fn(|i| sse::mul64(w(i), v[i]));
        let s = sse::add64(sse::add64(t[0], t[1]), t[2]);
        let s = sse::add64(sse::add64(t[3], s), t[4]);
        sse::add64(sse::add64(t[6], sse::add64(t[5], s)), t[7])
    }
}

/// A value as `MRIsetVoxVal` stores it in a volume of type `kind`; `None` where the conversion needs a message.
#[inline(always)]
pub(crate) fn stored(kind: i32, v: f32) -> Option<([u8; 4], usize)> {
    let whole = |lo: f32, hi: f32| {
        // (a NaN stays, and has no whole number)
        let x = v.max(lo).min(hi);
        if v.is_nan() || x >= 2_147_483_648.0 {
            return None;
        }
        let x = f64::from(x);
        Some((if x < 0.0 { x - 0.5 } else { x + 0.5 }) as i32)
    };
    match kind {
        types::FLOAT => Some((v.to_le_bytes(), 4)),
        types::UCHAR => whole(0.0, 255.0).map(|i| ([i as u8, 0, 0, 0], 1)),
        types::SHORT => whole(-32768.0, 32767.0).map(|i| {
            let [a, b] = (i as i16).to_le_bytes();
            ([a, b, 0, 0], 2)
        }),
        types::USHRT => whole(0.0, 65535.0).map(|i| {
            let [a, b] = (i as u16).to_le_bytes();
            ([a, b, 0, 0], 2)
        }),
        types::INT => whole(-2_147_483_648.0, 2_147_483_648.0).map(|i| (i.to_le_bytes(), 4)),
        _ => None,
    }
}

/// `$run` with `$e` the voxels' type of a volume that is [`readable`].
macro_rules! by_type {
    ($kind:expr, $e:ident => $run:expr) => {
        match $kind {
            crate::mri::types::UCHAR => {
                type $e = crate::volume::points::Byte;
                $run
            }
            crate::mri::types::SHORT => {
                type $e = crate::volume::points::Short;
                $run
            }
            crate::mri::types::USHRT => {
                type $e = crate::volume::points::Word;
                $run
            }
            crate::mri::types::INT => {
                type $e = crate::volume::points::Int;
                $run
            }
            _ => {
                type $e = crate::volume::points::Float;
                $run
            }
        }
    };
}
pub(crate) use by_type;
