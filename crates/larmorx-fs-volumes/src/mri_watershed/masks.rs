// SPDX-License-Identifier: Apache-2.0
//! The volumes that take voxels away from the result (§2.7, §2.8 of `specs/mri_watershed.md`): `-xmask`,
//! `-sa-xmask`, `-xthresh`, `-keep`, `-mask`.

use larmorx_core::defects::{FS_1667, FS_1671};
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use super::CRASHED;
use crate::input::Reader;
use crate::text::doubles;
use crate::voxels::{Reading, change};

/// The most exclusion masks of FreeSurfer's table.
const TABLE: usize = 20;

fn size(m: &Mri) -> [i32; 4] {
    [m.geom.width, m.geom.height, m.geom.depth, m.nframes]
}

/// `-sa-xmask <in> <out> <mask>...`: a volume without the voxels of masks. The program ends with it.
pub fn alone(p: &mut Process, args: &[Vec<u8>]) -> Result<Stop, Stop> {
    let mut reader = Reader::default();
    let input = args.get(1).map_or(&b"(null)"[..], Vec::as_slice);
    let mut m = reader.read_named(p, input)?.ok_or(Stop::Exit(1))?;
    p.put_out(format!("argc {}\n", args.len() + 1).as_bytes());
    let mut masks = Vec::new();
    for (k, name) in args.iter().enumerate().skip(3) {
        p.put_out(&[format!("Reading {} ", k + 1).as_bytes(), name, b"\n"].concat());
        masks.push(reader.read_named(p, name)?.ok_or(Stop::Exit(1))?);
    }
    if !exclude(p, &mut m, &masks, 1)? {
        return Ok(Stop::Exit(1));
    }
    // (a new volume, as the header tells)
    let mut out = crate::voxels::like(p, &m, m.kind, m.nframes)?;
    out.voxels = m.voxels.take();
    let output = args.get(2).map_or(&b"(null)"[..], Vec::as_slice);
    p.put_out(&[b"writing to ", output, b"\n"].concat());
    let status = p.mri_write(&mut out, output, -1)?;
    p.put_out(b"done\n");
    Ok(Stop::Exit(status & 0xff))
}

/// `ApplyXMasks`: 0 where a mask is 0.5 or more; whether the masks lie on the volume's grid.
pub fn exclude(p: &mut Process, m: &mut Mri, masks: &[Mri], threads: usize) -> Result<bool, Stop> {
    if masks.len() > TABLE {
        let reproduce = p.mode().reproduce();
        p.note(
            &FS_1671,
            if reproduce {
                "FreeSurfer's crash"
            } else {
                "every mask applied"
            },
        );
        if reproduce {
            return Err(CRASHED);
        }
    }
    for (k, mask) in (1..).zip(masks) {
        if size(mask) != size(m) {
            let text =
                format!("ERROR: ApplyXMasks(): dimension mismatch bet input and xmask {k}\n");
            p.put_out(text.as_bytes());
            return Ok(false);
        }
    }
    let mut hits = 0u64;
    for f in 0..m.nframes {
        let masks: Vec<Reading> = masks
            .iter()
            .map(|mask| Reading::of(p, mask, f))
            .collect::<Result<_, _>>()?;
        let count = std::sync::atomic::AtomicU64::new(0);
        change(p, m, f, threads, |k, values| {
            let mut row = vec![0f32; values.len()];
            let mut out = vec![false; values.len()];
            for mask in &masks {
                mask.read(k, &mut row);
                out.iter_mut().zip(&row).for_each(|(o, v)| *o |= *v >= 0.5);
            }
            let mut n = 0;
            for (v, out) in values.iter_mut().zip(out) {
                if out {
                    *v = 0.0;
                    n += 1;
                }
            }
            count.fetch_add(n, std::sync::atomic::Ordering::Relaxed);
        })?;
        hits += count.into_inner();
    }
    p.put_out(format!("ApplyXMasks(): nhits = {hits}\n").as_bytes());
    Ok(true)
}

/// `-xthresh`: 0 at a threshold or above.
pub fn below(p: &mut Process, m: &mut Mri, t: f64, threads: usize) -> Result<(), Stop> {
    p.put_out(&doubles("Removing voxels over %g\n", &[t]));
    let count = std::sync::atomic::AtomicU64::new(0);
    for f in 0..m.nframes {
        change(p, m, f, threads, |_, values| {
            let mut n = 0;
            for v in values {
                if f64::from(*v) >= t {
                    *v = 0.0;
                    n += 1;
                }
            }
            count.fetch_add(n, std::sync::atomic::Ordering::Relaxed);
        })?;
    }
    p.put_out(format!("Removed {} voxels\n", count.into_inner()).as_bytes());
    Ok(())
}

/// `-keep`: the result with the changes that a person had made between two volumes, written.
pub fn keep(
    p: &mut Process,
    result: &Mri,
    input: &Mri,
    [before, after]: [&Mri; 2],
    name: &[u8],
) -> Result<(), Stop> {
    p.put_out(b"Keeping edits ...\n");
    let mut kept = result.clone();
    let [w, h, d, _] = size(before);
    let mut slices = d;
    if h != d {
        let reproduce = p.mode().reproduce();
        p.note(
            &FS_1667,
            if reproduce {
                "as many slices as rows"
            } else {
                "every slice"
            },
        );
        if reproduce {
            slices = h.min(d);
        }
    }
    let [old, new, own] = [before, after, input].map(|m| Reading::of(p, m, 0));
    let (old, new, own) = (old?, new?, own?);
    let place = |[_, _, _]: [i32; 3], m: &Mri, at: [i32; 3]| {
        let g = &m.geom;
        (at[0] < g.width && at[1] < g.height && at[2] < g.depth)
            .then(|| (at[0] + g.width * (at[1] + g.height * at[2])) as usize)
    };
    for z in 0..slices {
        for y in 0..h {
            for x in 0..w {
                let at = [x, y, z];
                let from = |r: &Reading, m: &Mri| place(at, m, at).map_or(0.0, |k| r.at(k));
                let (a, b) = (from(&old, before), from(&new, after));
                if a != b {
                    let v = if b < 2.0 { b } else { from(&own, input) };
                    if place(at, &kept, at).is_some() {
                        p.mri_set_vox_val(&mut kept, x, y, z, 0, v, 0)?;
                    }
                }
            }
        }
    }
    p.put_out(&[b"Saving kept edits to ", name, b" .....\n"].concat());
    p.mri_write(&mut kept, name, -1)?;
    Ok(())
}

/// `-mask <in> <out>`: other volumes without what the strip took away.
pub fn others(p: &mut Process, result: &mut Mri, masks: &[[Vec<u8>; 2]]) -> Result<(), Stop> {
    let mut reader = Reader::default();
    for [from, to] in masks {
        let Some(mut m) = reader.read_named(p, from)? else {
            let text = [b"mri_watershed: could not read volume ", &from[..]].concat();
            p.error_exit(codes::NO_FILE, &text)?;
            return Err(Stop::Exit(1));
        };
        let mut m = masked(p, &mut m, result)?;
        let head = b"writing skull stripped volume to ";
        p.put_out(&[&head[..], to, b"...\n"].concat());
        p.mri_write(&mut m, to, -1)?;
    }
    Ok(())
}

/// `MRImask(m, mask, NULL, 0, 0)`.
pub fn masked(p: &mut Process, m: &mut Mri, mask: &mut Mri) -> Result<Mri, Stop> {
    use larmorx_fs_core::volume::{Dst, VolOut};
    match p.mri_mask(m, mask, Dst::New, 0, 0.0)? {
        VolOut::New(m) => Ok(m),
        _ => Err(CRASHED),
    }
}
