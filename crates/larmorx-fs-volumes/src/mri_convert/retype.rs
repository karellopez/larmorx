// SPDX-License-Identifier: Apache-2.0
//! The voxels in another type (`MRISeqchangeType`, `specs/freesurfer-volume.md` §25), the ones that
//! are 0 kept so (`specs/mri_convert.md` §4.6), in the memory the volume already has wherever the new
//! voxels are not larger than the old ones.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::mri::{Frame, Mri, types};
use larmorx_fs_core::sse::{add32, div32, mul32, mul64, sub32, sub64, widen};
use larmorx_fs_core::{Process, Stop};

use super::{failed, say};
use crate::input::to_int;
use crate::text::floats;
use crate::voxels::{self, PIECE, Reading, Values, encode_all};

/// The part of the voxels that are not 0 below the new type's largest value.
const HIGH: f32 = 0.999;
const BINS: usize = 1000;

/// What becomes of a value.
#[derive(Clone, Copy)]
struct Scaling {
    low: f32,
    by: f32,
    to: f32,
}

/// The volume's voxels in the type `to`; `no_scale`: the values as they are, not the volume's range
/// put onto the type's.
pub(super) fn change(
    p: &mut Process,
    m: &mut Mri,
    to: i32,
    no_scale: i32,
    threads: usize,
) -> Result<(), Stop> {
    if in_place(p, m, to, no_scale)? {
        return Ok(());
    }
    let Some(mut out) = p.mri_seq_change_type(m, to, 0.0, HIGH, no_scale)? else {
        return Err(failed(p, &[b"ERROR: MRISeqchangeType"]));
    };
    for f in 0..m.nframes {
        let was = Reading::of(p, m, f)?;
        voxels::change(p, &mut out, f, threads, |k, values| {
            let mut before = [0f32; PIECE];
            let before = &mut before[..values.len()];
            was.read(k, before);
            let zeros = values.iter_mut().zip(before);
            zeros
                .filter(|(_, was)| **was == 0.0)
                .for_each(|(v, _)| *v = 0.0);
        })?;
    }
    *m = out;
    Ok(())
}

/// Finite plain voxels into bytes, shorts or floats no larger than they are; false (and nothing
/// done, nothing said) for anything else.
fn in_place(p: &mut Process, m: &mut Mri, to: i32, no_scale: i32) -> Result<bool, Stop> {
    let size = match to {
        types::UCHAR => 1,
        types::SHORT => 2,
        types::FLOAT => 4,
        _ => return Ok(false),
    };
    let forced = p.env.is_set("FS_FORCE_BIN_CHECK");
    if m.kind == to || size > m.bytes_per_vox || m.vox_per_vol == 0 || m.nframes < 1 || forced {
        return Ok(false);
    }
    let Some(values) = Values::of(m) else {
        return Ok(false);
    };
    let (mut low, mut high, mut finite) = (f32::INFINITY, f32::NEG_INFINITY, true);
    values.pieces(0..values.count(), |v| {
        for &v in v {
            finite &= v.is_finite();
            low = if v < low { v } else { low };
            high = if v > high { v } else { high };
        }
    });
    // (which of two zeros is the smallest shows in what is said)
    if !finite || low == 0.0 && low.is_sign_negative() || high == 0.0 && high.is_sign_negative() {
        return Ok(false);
    }
    let mut scaling = None;
    // whole numbers become floats as they are
    let as_they_are = to == types::FLOAT || no_scale > 1;
    if !as_they_are && no_scale == 1 {
        let range = if to == types::UCHAR {
            (0.0, 255.0)
        } else {
            (-32768.0, 32767.0)
        };
        if !(low >= range.0 && high <= range.1) {
            let line = "******* WARNING - forcing scaling of values to prevent cropping of input [%2.0f, %2.0f]\n";
            p.put_out(&floats(line, &[low, high]));
            say(p, "***** DISABLING forcing and not doing scaling ********");
        }
    } else if !as_they_are {
        let bin = div32(sub32(high, low), BINS as f32);
        if !(bin.is_normal() && bin.is_finite()) {
            return Ok(false);
        }
        let head = "MRIchangeType: Building histogram %g %g 1000, flo=%g, fhi=%g, ";
        p.put_out(&floats(head, &[low, high, 0.0, HIGH]));
        say(p, &format!("dest_type={to}"));
        let last = robust(p, &values, low, bin);
        let highest = add32(mul32(last as f32, bin), low);
        let (first, range) = match to {
            types::UCHAR => (0.0, 255.0),
            _ => (-32768.0, 65535.0),
        };
        let by = if highest == low {
            1.0
        } else {
            div32(range, sub32(highest, low))
        };
        scaling = Some(Scaling { low, by, to: first });
    }
    let g = &m.geom;
    let mut out = p.mri_alloc_header(g.width, g.height, g.depth, to, m.nframes)?;
    p.mri_copy_header(m, Some(&mut out))?;
    out.frames = Some(vec![Frame::default(); m.nframes as usize]);
    out.index = m.index;
    let kind = m.kind;
    let mut bytes = m.voxels.take().unwrap_or_default();
    let count = out.vox_total as usize;
    wide::run(Turned {
        kind,
        to,
        sizes: [m.bytes_per_vox as usize, size as usize],
        count,
        scaling,
        bytes: &mut bytes,
    });
    bytes.truncate(count * size as usize);
    bytes.shrink_to_fit();
    out.voxels = Some(bytes);
    *m = out;
    Ok(true)
}

/// The bin of the histogram below which the new type's range ends: from the last one down until
/// enough of the voxels that are not 0 lie above.
fn robust(p: &mut Process, values: &Values, low: f32, bin: f32) -> usize {
    let mut counts = [0i64; BINS];
    let mut some = 0i32;
    values.pieces(0..values.count(), |values| {
        for &v in values {
            some = some.wrapping_add(i32::from(f64::from(v.abs()) >= 1e-15));
            let at = ((v - low) / bin) as i32;
            counts[at.clamp(0, BINS as i32 - 1) as usize] += 1;
        }
    });
    let target = mul64(f64::from(some), sub64(1.0, widen(HIGH)));
    let target = i64::from(to_int(p, target));
    let (mut at, mut total) = (BINS - 1, 0);
    while total < target && at > 0 {
        total += counts[at];
        at -= 1;
    }
    at
}

/// The voxels read and written again, each before the place of the next one that is read.
struct Turned<'a> {
    kind: i32,
    to: i32,
    sizes: [usize; 2],
    count: usize,
    scaling: Option<Scaling>,
    bytes: &'a mut [u8],
}

impl Kernel for Turned<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        const EACH: usize = 1024;
        let [old, new] = self.sizes;
        let (mut values, mut written) = ([0f32; EACH], [0u8; 4 * EACH]);
        for start in (0..self.count).step_by(EACH) {
            let n = (self.count - start).min(EACH);
            let values = &mut values[..n];
            let from = &self.bytes[start * old..][..n * old];
            Values::from_bytes(self.kind, from).read(0, values);
            if let Some(Scaling { low, by, to }) = self.scaling {
                for v in values.iter_mut() {
                    *v = if *v == 0.0 { 0.0 } else { (*v - low) * by + to };
                }
            }
            let written = &mut written[..n * new];
            encode_all(self.to, values, written);
            self.bytes[start * new..][..n * new].copy_from_slice(written);
        }
    }
}
