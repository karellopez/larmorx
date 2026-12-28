// SPDX-License-Identifier: Apache-2.0
//! The volume mapping (`specs/mri_label2label.md` §4): the label's points through a transform of the two heads' volumes.

use larmorx_fs_core::labels::Label;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::volume::ltaread::{FileSystem, RegisterRead};
use larmorx_fs_core::{Process, Stop};

use super::options::Options;
use super::surface::crash_or;
use super::text;

fn product(p: &mut Process, a: &Matrix, b: &Matrix) -> Result<Matrix, Stop> {
    match p.matrix_multiply(Some(a), Some(b), None)? {
        Returned::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    }
}

/// The inverse; without one the first product ends the program.
fn inverse(p: &mut Process, m: &Matrix) -> Result<Matrix, Stop> {
    match p.inverse_of(m)? {
        Some(i) => Ok(i),
        None => {
            p.matrix_multiply(None, Some(m), None)?;
            Err(Stop::Exit(1))
        }
    }
}

/// A subject's Talairach transform from tkregister coordinates.
fn talairach(p: &mut Process, subject: &Option<Vec<u8>>) -> Result<Matrix, Stop> {
    let subject = subject.clone().unwrap_or_default();
    match p.devolve_xfm(&subject, None, None)? {
        Returned::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    }
}

pub(crate) fn show(p: &mut Process, m: &Matrix) {
    for r in 1..=4 {
        let mut line = String::new();
        for c in 1..=4 {
            line += &text("% 2.5f", m.at(r, c).into());
            if c < 4 {
                line += "  ";
            }
        }
        p.put_out(format!("{line};\n").as_bytes());
    }
}

pub(super) fn map(p: &mut Process, o: &Options, source: &Label) -> Result<Label, Stop> {
    p.put_out(format!("Starting volumetric mapping {} points\n", source.n_points).as_bytes());
    let mut out = p.label_alloc(source.n_points, o.target.as_deref(), None)?;
    out.n_points = source.n_points;
    let mut m = if let Some(file) = &o.transform {
        p.put_out(&[b"Reading in xmf file ", &file[..]].concat());
        let lta = p.lta_read_ex(file, &mut FileSystem)?;
        let m = lta.and_then(|l| l.xforms.into_iter().next().and_then(|x| x.m_l));
        match m {
            Some(m) => m,
            None => return Err(crash_or(p, "the transform cannot be read")),
        }
    } else if let Some(file) = &o.register {
        p.put_out(&[b"Reading reg file ", &file[..], b"\n"].concat());
        let mut got = RegisterRead::default();
        let code = p.read_register(file, &mut got)?;
        let Some(m) = got.matrix.filter(|_| code == 0) else {
            p.put_out(&[b"ERROR: reading registration ", &file[..], b"\n"].concat());
            return Err(Stop::Exit(1));
        };
        p.put_out(b"Inverting reg to make it Src2Trg\n");
        inverse(p, &m)?
    } else {
        let from = talairach(p, &o.source)?;
        let to = talairach(p, &o.target)?;
        let back = inverse(p, &to)?;
        product(p, &back, &from)?
    };
    p.put_out(b"Src2TrgVolReg: -----------------\n");
    show(p, &m);
    if o.invert_transform {
        p.put_out(b"Inverting \n");
        m = inverse(p, &m)?;
        p.put_out(b"Inverted Src2TrgVolReg: -----------------\n");
        show(p, &m);
    }
    let rows = [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c)));
    let count = source.points().len();
    for (n, (q, to)) in source
        .points()
        .iter()
        .zip(&mut out.places[..count])
        .enumerate()
    {
        let [x, y, z] = rows.map(|r| 0.0 + r[0] * q.x + r[1] * q.y + r[2] * q.z + r[3]);
        (to.x, to.y, to.z, to.vno, to.stat) = (x, y, z, q.vno, q.stat);
        if n < 5 {
            let f = |v: f32| text("%6.4f", v.into());
            p.put_out(
                format!(
                    "{n:3}  {} {} {}    {} {} {}\n",
                    f(q.x),
                    f(q.y),
                    f(q.z),
                    f(x),
                    f(y),
                    f(z)
                )
                .as_bytes(),
            );
        }
    }
    Ok(out)
}
