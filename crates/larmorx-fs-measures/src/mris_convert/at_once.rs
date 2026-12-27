// SPDX-License-Identifier: Apache-2.0
//! The options of `mris_convert` that do their work where they stand and end the program (`specs/mris_convert.md` §1, §3).

use larmorx_core::defects::FS_1962;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::volume::VolOut;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::read::mris_read;
use larmorx_fs_surf::shape::fours;
use larmorx_fs_surf::values::write_values;
use larmorx_fs_surf::{Columns, Surface};
use larmorx_fs_volumes::formats::AnyFormat;

use super::options::lacking;
use crate::on_surface;

const OPTIONS: [(&[u8], usize, &str); 7] = [
    (b"--label2mask", 3, "a surface, a label and an output"),
    (b"--area", 2, "a surface and an output"),
    (
        b"--max-edge-stat",
        3,
        "a surface, a measure's number and an output",
    ),
    (b"--angle", 2, "a surface and an output"),
    (b"--volume", 3, "a subject, a hemisphere and an output"),
    (
        b"--volume2",
        4,
        "two surfaces, a label or nolabel, and an output",
    ),
    (b"--to-curv", 3, "a volume, a surface and an output"),
];

/// Whether an option is one of these.
pub(super) fn is(name: &[u8]) -> bool {
    OPTIONS.iter().any(|q| q.0 == name)
}

/// A number per vertex as a volume of one row.
fn row(p: &mut Process, v: &[f32]) -> Result<Mri, Stop> {
    let VolOut::New(mut m) = p.mri_const(v.len() as i32, 1, 1, 1, 0.0, None)? else {
        return Err(Stop::Exit(1));
    };
    m.voxels = Some(v.iter().flat_map(|v| v.to_le_bytes()).collect());
    Ok(m)
}

fn surface(p: &mut Process, name: &[u8]) -> Result<Surface, Stop> {
    mris_read(p, name, true)?.ok_or(Stop::Exit(1))
}

/// The option's work: the program's exit status.
pub(super) fn run(
    p: &mut Process,
    option: &[u8],
    name: &[u8],
    values: &[Vec<u8>],
) -> Result<i32, Stop> {
    let (_, needed, what) = OPTIONS
        .iter()
        .find(|q| q.0 == name)
        .expect("one of the options");
    if values.len() < *needed {
        if name == b"--volume" && values.len() < 2 && p.mode().reproduce() {
            // (what is missing is `(null)` in the names, or the environment's first variable: a surface that is not there)
            p.note(&FS_1962, "a surface that is not there");
            let null = b"(null)".to_vec();
            let first = p.env.iter().next().map(|(k, v)| [k, b"=", v].concat());
            let (subject, side) = match values.first() {
                Some(s) => (s.clone(), null),
                None => (null, first.unwrap_or_default()),
            };
            let folder = p.env.get("SUBJECTS_DIR").unwrap_or_default().to_vec();
            surface(
                p,
                &[&folder[..], b"/", &subject, b"/surf/", &side, b".white"].concat(),
            )?;
            return Ok(1);
        }
        return Err(lacking(p, option, what));
    }
    let v = values;
    match name {
        b"--label2mask" => {
            let s = surface(p, &v[0])?;
            let Some(label) = on_surface::label_of(p, &v[1])? else {
                return Ok(1);
            };
            let n = s.mesh.vertices();
            let Some(mut m) = on_surface::mask(p, &label, n, false)? else {
                return Ok(1);
            };
            p.write_named(&mut m, &v[2])
        }
        b"--area" => {
            let s = surface(p, &v[0])?;
            let shape = on_surface::measured(p, &s, p.io_threads())?;
            let mut area = shape.area.clone();
            if s.group_area > 0.0 {
                let scale = s.group_area / shape.totals.area;
                let t = [
                    b"group surface, scaling area by ",
                    &sprintf_f64(b"%g", scale.into())[..],
                    b"\n",
                ]
                .concat();
                p.put_out(&t);
                area.iter_mut().for_each(|a| *a *= scale);
            }
            let mut m = row(p, &area)?;
            p.put_out(&[b"Writing vertex area to ", &v[1][..], b"\n"].concat());
            p.write_named(&mut m, &v[1])
        }
        b"--to-curv" => {
            let Some(m) = p.read_volume(&v[0], ftype::UNKNOWN, true)? else {
                return Ok(1);
            };
            let s = surface(p, &v[1])?;
            let n = s.mesh.vertices();
            if m.geom.width != n as i32 {
                p.put_out(format!("ERROR: dim mismatch {n} {}\n", m.geom.width).as_bytes());
                return Ok(1);
            }
            let numbers = on_surface::first_frame(p, &m, n)?;
            write_values(p, &s, &numbers, &v[2])
        }
        b"--volume" => {
            let folder = p.env.get("SUBJECTS_DIR").unwrap_or_default().to_vec();
            let of = |part: &str, last: &str| {
                [
                    &folder[..],
                    b"/",
                    &v[0],
                    b"/",
                    part.as_bytes(),
                    b"/",
                    &v[1],
                    b".",
                    last.as_bytes(),
                ]
                .concat()
            };
            let white = surface(p, &of("surf", "white"))?;
            let pial = surface(p, &of("surf", "pial"))?;
            let cortex = of("label", "cortex.label");
            p.put_out(&[b"masking with ", &cortex[..], b"\n"].concat());
            let who = [&v[0][..], b" ", &v[1]].concat();
            between(p, &white, &pial, Some(&cortex), &who, &v[2], true)
        }
        b"--volume2" => {
            let white = surface(p, &v[0])?;
            let pial = surface(p, &v[1])?;
            let label = (v[2] != b"nolabel").then_some(&v[2][..]);
            if let Some(l) = label {
                p.put_out(&[b"Loading label ", l].concat());
            }
            between(
                p,
                &white,
                &pial,
                label,
                b"mris_convert totalvol",
                &v[3],
                false,
            )
        }
        _ => {
            p.put_err(&[b"larmorx does not have mris_convert's ", option, b" yet\n"].concat());
            Ok(1)
        }
    }
}

/// The volume between two triangles, by three tetrahedra with the outer one's first corner in common.
fn prism(white: [[f32; 4]; 3], pial: [[f32; 4]; 3]) -> f64 {
    let o = pial[0];
    let from = |q: [f32; 4]| -> [f32; 3] { std::array::from_fn(|k| q[k] - o[k]) };
    let six = |a: [f32; 3], b: [f32; 3], c: [f32; 3]| {
        let n = [
            b[1] * c[2] - b[2] * c[1],
            b[2] * c[0] - b[0] * c[2],
            b[0] * c[1] - b[1] * c[0],
        ];
        f64::from((a[0] * n[0] + a[1] * n[1] + a[2] * n[2]).abs())
    };
    let [aw, bw, cw] = white.map(from);
    let (bp, cp) = (from(pial[1]), from(pial[2]));
    (six(aw, bw, cw) + six(bp, cp, bw) + six(cp, cw, bw)) / 6.0
}

/// The volume of each vertex between two surfaces, inside a label.
fn between(
    p: &mut Process,
    white: &Surface,
    pial: &Surface,
    label: Option<&[u8]>,
    who: &[u8],
    out: &[u8],
    volume: bool,
) -> Result<i32, Stop> {
    let n = white.mesh.vertices();
    let mut inside = vec![label.is_none(); n];
    if let Some(name) = label {
        let Some(l) = on_surface::label_of(p, name)? else {
            return Ok(1);
        };
        for q in l.points() {
            if let Some(i) = usize::try_from(q.vno).ok().and_then(|v| inside.get_mut(v)) {
                *i = true;
            }
        }
    }
    if pial.mesh.vertices() != n {
        p.put_err(b"larmorx does not have mris_convert's answer to surfaces of two sizes yet\n");
        return Ok(1);
    }
    let at = |c: &Columns| fours(c);
    let (inner, outer) = (at(&white.position), at(&pial.position));
    let mut sums = vec![0f64; n];
    let mut all = 0f64;
    for f in white.mesh.faces() {
        let v = prism(f.map(|v| inner[v as usize]), f.map(|v| outer[v as usize]));
        all += v;
        // (kept as a float, and a third of it added at each corner)
        for &corner in f {
            sums[corner as usize] += f64::from(v as f32) / 3.0;
        }
    }
    let own: Vec<f32> = sums
        .iter()
        .zip(&inside)
        .map(|(&s, &inside)| if inside { s as f32 } else { 0.0 })
        .collect();
    let whole: f64 = own.iter().map(|&v| f64::from(v)).sum();
    let g = |v: f64| String::from_utf8_lossy(&sprintf_f64(b"%g", v)).into_owned();
    let t = format!(
        "Total face volume {}\nTotal vertex volume {} (mask={})\n",
        g(all),
        g(whole),
        i32::from(label.is_none())
    );
    p.put_out(t.as_bytes());
    p.put_out(&[b"#@# ", who, format!(" {}\n", g(whole)).as_bytes()].concat());
    let named = [&b".mgh"[..], b".mgz", b".nii", b".nii.gz"];
    if volume && named.iter().any(|e| out.ends_with(e)) {
        let mut m = row(p, &own)?;
        return p.write_named(&mut m, out);
    }
    write_values(p, white, &own, out)
}
