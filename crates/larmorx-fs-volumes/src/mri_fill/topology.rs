// SPDX-License-Identifier: Apache-2.0
//! `-topofix` (`specs/mri_fill.md` §6): each side without the configurations by which its surface touches itself.

use larmorx_core::defects::{FS_1287, FS_1288, FS_1289, FS_1290, FS_1850};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop};

use super::{PROGRAM, extents};
use crate::bits::Bits;
use crate::input::Reader;
use crate::removals::Removals;
use crate::text::doubles;

/// The fill's sides, right and left, corrected by the intensities of a volume.
pub(super) fn fix(
    p: &mut Process,
    reader: &mut Reader,
    filled: &mut Mri,
    values: [i32; 2],
    norm: Option<&[u8]>,
) -> Result<(), Stop> {
    let name = norm.unwrap_or(b"(null)");
    let Some(norm) = reader.read_named(p, name)? else {
        p.put_err(&[b"could not read volume ", name, b"\n"].concat());
        return Ok(());
    };
    let size = extents(filled);
    if extents(&norm) != size {
        p.note(&FS_1850, "an error in both modes");
        let [[a, b, c], [w, h, d]] = [extents(&norm), size];
        let text = format!(
            "{PROGRAM}: -topofix: the volume of {a} x {b} x {c} voxels does not lie on the fill's {w} x {h} x {d}\n"
        );
        p.put_err(text.as_bytes());
        return Err(Stop::Exit(1));
    }
    let count = filled.vox_per_vol as usize;
    let voxels = filled.voxels.as_deref().unwrap_or_default();
    let of = |value: i32| Bits::of(size, &voxels[..count], |v| i32::from(v) == value);
    let mut sides = values.map(of);
    let same = values[0] == values[1];
    let mut removals = Removals::of(p, &norm, Some(same))?;
    let [right, left] = &mut sides;
    correct(p, &mut removals, right, [true, same], size)?;
    correct(p, &mut removals, left, [same, true], size)?;
    drop(removals);
    // (the right's voxels are copied into the left's volume)
    let voxels = filled.voxels.as_deref_mut().unwrap_or_default();
    voxels[..count].fill(0);
    for (bits, value) in [(left, values[1]), (right, values[0])] {
        bits.places().for_each(|k| voxels[k] = value as u8);
    }
    Ok(())
}

/// `100 t / n` as FreeSurfer's processor gives it: 0 of 0 has its sign bit set.
fn share(t: i32, n: u64) -> f64 {
    let share = 100.0 * f64::from(t) / n as f64;
    if share.is_nan() {
        -f64::NAN.abs()
    } else {
        share
    }
}

/// One side's volume, gone through for the right's value and for the left's: `holds` says which of them it has.
fn correct(
    p: &mut Process,
    removals: &mut Removals,
    bits: &mut Bits,
    holds: [bool; 2],
    size: [i32; 3],
) -> Result<(), Stop> {
    let mut none = Bits::none(size);
    let mut problems = [0; 2];
    let mut before = 0;
    for (side, (name, title, blanks)) in [("right", "Right", 18), ("left", "Left", 17)]
        .into_iter()
        .enumerate()
    {
        let text = format!("correcting the topological correctness of the {name} hemisphere\n");
        p.put_err(text.as_bytes());
        let of = if holds[side] { &mut *bits } else { &mut none };
        let removed = removals.run(p, of);
        let mut total = removed.voxels;
        if side == 1 && before != 0 {
            if p.mode().reproduce() {
                p.note(&FS_1288, "the right's added");
                total += before;
            } else {
                p.note(&FS_1288, "the left's own");
            }
        }
        before = removed.voxels;
        let n = of.count();
        if n == 0 {
            p.note(&FS_1290, "of the side that the volume does not hold");
        }
        let text = format!(
            "\n{title} hemisphere: total Number of Modified Voxels = {total} (out of {n}: %f)\n{:blanks$}pbm: edges = 0 - corner = {} - background = 0\n{}",
            "",
            removed.flagged,
            ["\n", ""][side]
        );
        p.put_err(&doubles(&text, &[share(total, n)]));
        problems[side] = removed.flagged;
    }
    p.put_out(b"\n");
    p.note(&FS_1289, "the problems counted as FreeSurfer counts them");
    pieces(p, bits, size)?;
    let [r, l] = problems;
    let text = format!(
        "\nTopological correction completed with {} problems (r = {r}  l = {l})\n\n",
        r + l
    );
    p.put_err(text.as_bytes());
    Ok(())
}

/// The background's pieces but the largest: FreeSurfer says that it takes them away.
fn pieces(p: &mut Process, bits: &mut Bits, size: [i32; 3]) -> Result<(), Stop> {
    p.put_err(b"removing connected components...");
    let [w, h, d] = size;
    let mut m = p.mri_alloc_sequence(w, h, d, types::UCHAR, 1)?;
    let voxels = m.voxels.as_deref_mut().unwrap_or_default();
    bits.places().for_each(|k| voxels[k] = 1);
    let found = p.mri_segment(&m, 0.0, 0.0)?;
    drop(m);
    let pieces = &found.segments[..found.nsegments as usize];
    let mut largest = 0;
    for (k, piece) in pieces.iter().enumerate() {
        if piece.voxels.len() > pieces[largest].voxels.len() {
            largest = k;
        }
    }
    let mut removed = 0;
    for (k, piece) in pieces.iter().enumerate().filter(|(k, _)| *k != largest) {
        let head = format!("\n   removing component {k}, located in (%3.1f,%3.1f,%3.1f) with ");
        p.put_err(&doubles(&head, &piece.centroid.map(f64::from)));
        p.put_err(format!("{} voxels", piece.voxels.len()).as_bytes());
        removed += 1;
        if p.mode().fix() {
            for at in &piece.voxels {
                bits.set(at.map(i32::from));
            }
        }
    }
    if removed > 0 {
        p.note(
            &FS_1287,
            if p.mode().fix() {
                "the pieces filled"
            } else {
                "the pieces left as they are"
            },
        );
    }
    p.put_err(format!("\n{removed} connected components were removed\n").as_bytes());
    Ok(())
}
