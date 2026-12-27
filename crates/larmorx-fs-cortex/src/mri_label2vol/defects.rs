// SPDX-License-Identifier: Apache-2.0
//! `--defects <surface> <numbers> <template> <offset> <merge> <out> [<label>]`: a surface's numbered defects painted into a volume
//! (spec §4), a program of its own.

use larmorx_core::cscan::sscanf_i32;
use larmorx_core::defects::{FS_1249, FS_1250, FS_1251, FS_1252, FS_1253};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{ColorTable, Mri, types};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::lanes::{Single, cross, unit};
use larmorx_fs_surf::{Surface, read};
use larmorx_fs_volumes::formats::AnyFormat;

use crate::files;
use crate::speech::{CRASHED, refuse, say, told};

type Place = [f32; 3];

/// How often FreeSurfer draws the colours again until no two are the same.
const TRIES: i32 = 10;

/// A number of the command line; what is none is an error, or 0 (FreeSurfer: what its memory held).
fn whole(p: &mut Process, word: &[u8], what: &str) -> Result<i32, Stop> {
    if let Some(v) = sscanf_i32(word) {
        return Ok(v);
    }
    if told(p, &FS_1252, "0 for a word that is no number", "an error") {
        return Ok(0);
    }
    let head = format!("ERROR: --defects: the {what} '");
    Err(refuse(p, &[head.as_bytes(), word, b"' is not a number"]))
}

/// The program: `words` follow `--defects`; its exit status.
pub(super) fn painted(p: &mut Process, words: &[Vec<u8>]) -> Result<i32, Stop> {
    let [file, numbers, template, offset, merge, out] = &words[..6] else {
        return Err(Stop::Exit(255));
    };
    let offset = whole(p, offset, "offset")?;
    let merge = whole(p, merge, "merge flag")?;
    // (FreeSurfer asks the surface's name whether the word after the output is an option)
    let next = words.get(6);
    let option = |w: &[u8]| w.starts_with(b"--");
    let mut label = next.filter(|w| !option(w));
    if let Some(w) = next.filter(|w| option(w) != option(file)) {
        let taken = "taken as FreeSurfer takes it";
        if told(p, &FS_1251, taken, "a word that is no option is the label") {
            label = if option(file) { None } else { Some(w) };
        }
    }
    let surface = read::mris_read(p, file, true)?.ok_or(Stop::Exit(1))?;
    let numbers = files::whole(p, numbers)?.ok_or(Stop::Exit(1))?;
    let mut to = files::whole(p, template)?.ok_or(Stop::Exit(1))?;
    let inside = match label {
        Some(name) => Some(masked(p, &surface, name)?),
        None => None,
    };
    if merge == 0 {
        if let Some(v) = &mut to.voxels {
            v.fill(0);
        }
        if to.kind != types::INT {
            let text = format!("Changing input type {} to MRI_INT", to.kind);
            say(p, &[text.as_bytes()]);
            to = p
                .mri_change_type(&to, types::INT, 0.0, 0.999, 1)?
                .ok_or(Stop::Exit(1))?;
        }
    }
    let text = format!("Converting defects to volume: offset={offset}, merge={merge}");
    say(p, &[text.as_bytes()]);
    paint(p, &surface, &numbers, inside.as_deref(), offset, &mut to)?;
    say(p, &[b"Writing to ", out]);
    Ok(i32::from(p.write_named(&mut to, out)? != 0))
}

/// Which vertices a label holds.
fn masked(p: &mut Process, surface: &Surface, name: &[u8]) -> Result<Vec<bool>, Stop> {
    say(p, &[b"Contraining to label ", name]);
    let label = files::label(p, None, name)?.ok_or(Stop::Exit(1))?;
    let n = surface.position.len();
    let mut inside = vec![false; n];
    for x in label.points() {
        let to = usize::try_from(x.vno).ok().and_then(|v| inside.get_mut(v));
        let Some(to) = to else {
            let v = x.vno;
            let text = format!("ERROR: MRISlabel2Mask(): label vertex {v} is >= nvertices {n}");
            say(p, &[text.as_bytes()]);
            p.flush();
            if told(p, &FS_1253, "FreeSurfer's crash", "an error") {
                return Err(CRASHED);
            }
            let text: [&[u8]; 3] = [
                b"ERROR: --defects: the label ",
                name,
                b" does not fit the surface",
            ];
            return Err(refuse(p, &text));
        };
        *to = true;
    }
    Ok(inside)
}

fn product(p: &mut Process, a: Option<&Matrix>, b: Option<&Matrix>) -> Result<Matrix, Stop> {
    match p.matrix_multiply(a, b, None)? {
        Returned::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    }
}

/// From a surface's coordinates to a volume's voxels (`specs/freesurfer-io.md` §87's last part).
fn to_voxels(p: &mut Process, s: &Surface, volume: &Mri) -> Result<Matrix, Stop> {
    let to_scanner = if s.geometry.valid != 0 {
        p.vg_tkreg_to_ras(&s.geometry)?
    } else {
        match p.tkreg_to_scanner(&volume.geom, None)? {
            Returned::New(m) => Some(m),
            _ => None,
        }
    };
    let to_ras = p.vox2ras_scanner(&volume.geom, 0, false)?;
    let to_voxels = p.inverse_of(&to_ras)?;
    product(p, to_voxels.as_ref(), to_scanner.as_ref())
}

/// A face's unit normal at its first corner.
fn normal(face: [Place; 3]) -> Place {
    let [a, b, c] = face.map(|c| c.map(Single));
    let less = |a: [Single; 3], b: [Single; 3]| std::array::from_fn(|k| Single(a[k].0 - b[k].0));
    unit(cross(unit(less(a, c)), unit(less(b, a)))).map(|c| c.0)
}

/// The table of the volume: a colour for every defect, its own entries kept.
fn table(
    p: &mut Process,
    own: Option<&ColorTable>,
    most: i32,
    offset: i32,
) -> Result<ColorTable, Stop> {
    let size = own.map_or(0, |t| t.entries.len() as i32);
    let many = i64::from(most) + i64::from(offset) + 2;
    if i32::try_from(many - 2).is_err() || i32::try_from(many).is_err() {
        if told(p, &FS_1250, "FreeSurfer's crash", "an error") {
            return Err(CRASHED);
        }
        let text = format!(
            "ERROR: MRISdefects2Seg(): defect numbers up to {most} plus the offset {offset} pass 2147483647"
        );
        return Err(refuse(p, &[text.as_bytes()]));
    }
    if offset < 0 && !told(p, &FS_1249, "FreeSurfer's crash", "an error") {
        let text = format!(
            "ERROR: MRISdefects2Seg(): the offset {offset} is negative: the colour table has no entry {offset}"
        );
        return Err(refuse(p, &[text.as_bytes()]));
    }
    let mut to = p.ctab_alloc(size.max(many as i32))?.ok_or(Stop::Exit(1))?;
    p.ctab_unique(&mut to, TRIES)?;
    if offset < 0 {
        // (what it said of the seed is written out by then)
        p.flush();
        return Err(CRASHED);
    }
    let begin = offset as usize;
    for (k, e) in to.entries[begin..]
        .iter_mut()
        .take(most as usize + 1)
        .enumerate()
    {
        if let Some(e) = e {
            e.name = format!("Defect-{:03}", begin + k).into_bytes();
        }
    }
    if let Some(own) = own {
        p.ctab_merge(&mut to, own);
    }
    Ok(to)
}

/// `MRISdefects2Seg`: two points beside every face around a vertex with a number, the number in their voxels.
fn paint(
    p: &mut Process,
    surface: &Surface,
    numbers: &Mri,
    inside: Option<&[bool]>,
    offset: i32,
    to: &mut Mri,
) -> Result<(), Stop> {
    let m = to_voxels(p, surface, to)?;
    let m: [[f32; 4]; 3] =
        std::array::from_fn(|r| std::array::from_fn(|c| m.at(r as i32 + 1, c as i32 + 1)));
    let n = surface.position.len();
    if numbers.geom.width as usize != n {
        let w = numbers.geom.width;
        let text = format!("ERROR: MRISdefectNo2Vol(): dimension mismatch surf={n}, defects={w}");
        return Err(refuse(p, &[text.as_bytes()]));
    }
    let mut number: Vec<i32> = files::first_frame(numbers)
        .iter()
        .map(|&v| {
            if (-2_147_483_648.0..2_147_483_648.0).contains(&v) {
                v as i32
            } else {
                i32::MIN
            }
        })
        .collect();
    for (v, x) in number.iter_mut().enumerate() {
        if inside.is_some_and(|m| !m[v]) {
            *x = 0;
        }
    }
    let most = number.iter().copied().max().unwrap_or(0).max(0);
    to.ct = Some(table(p, to.ct.as_ref(), most, offset)?);
    let mesh = &surface.mesh;
    let far = f64::from(to.geom.xsize) / 5.0;
    let extent = [to.geom.width, to.geom.height, to.geom.depth];
    for (v, &number) in number.iter().enumerate() {
        if number == 0 {
            continue;
        }
        let value = number.wrapping_add(offset) as f32;
        for corner in mesh.corners().of(v) {
            let face = mesh.faces()[corner.face()].map(|v| surface.position.at(v as usize));
            let centre: [f64; 3] = std::array::from_fn(|k| {
                face.iter().fold(0.0, |sum, c| sum + f64::from(c[k])) / 3.0
            });
            let normal = normal(face);
            for side in [-1.0, 1.0] {
                let at: Place =
                    std::array::from_fn(|k| (centre[k] + side * far * f64::from(normal[k])) as f32);
                let voxel = m.map(|m| {
                    let x = f64::from(at[0] * m[0] + at[1] * m[1] + at[2] * m[2] + m[3]);
                    let x = if x < 0.0 { x - 0.5 } else { x + 0.5 };
                    // (what no `int` holds is outside)
                    if x.is_nan() { -1 } else { x as i64 }
                });
                if (0..3).all(|k| voxel[k] >= 0 && voxel[k] < i64::from(extent[k])) {
                    let [c, r, s] = voxel.map(|v| v as i32);
                    p.mri_set_vox_val(to, c, r, s, 0, value, 0)?;
                }
            }
        }
    }
    Ok(())
}
