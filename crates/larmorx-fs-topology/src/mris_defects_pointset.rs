// SPDX-License-Identifier: Apache-2.0
//! `mris_defects_pointset` (`specs/mris_defects_pointset.md`): the middle of each topological defect of a surface as a point.

use larmorx_core::defects::{FS_17, FS_1398, FS_1399, FS_1400};
use larmorx_fs_core::clib::strerror;
use larmorx_fs_core::io::errno::{EINVAL, ENOENT};
use larmorx_fs_core::labels::{Label, Point, PointSet};
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop, files};
use larmorx_fs_surf::{Surface, read};
use larmorx_fs_volumes::argparse::{Flag, Given, Kind, Parsed, Takes, parse};
use larmorx_fs_volumes::input::Reader;

use crate::stands_whole;

const PROGRAM: &str = "mris_defects_pointset";
const HELP: &[u8] = include_bytes!("mris_defects_pointset.help.txt");

const SURFACE: usize = 0;
const DEFECTS: usize = 1;
const OUT: usize = 2;
const LABEL: usize = 3;
const CONTROL: usize = 4;
const FLAGS: [Flag; 5] = [
    Flag::new(Some(b"-s"), b"--surf", Takes::One(Kind::Text)).required(),
    Flag::new(Some(b"-d"), b"--defects", Takes::One(Kind::Text)).required(),
    Flag::new(Some(b"-o"), b"--out", Takes::One(Kind::Text)).required(),
    Flag::new(Some(b"-l"), b"--label", Takes::One(Kind::Text)),
    Flag::new(Some(b"-c"), b"--control", Takes::No),
];

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    // (the messages of FreeSurfer's library do not know the program's name)
    p.progname = b"no name".to_vec();
    let Parsed::Run(given) = parse(p, argv, &FLAGS, HELP)? else {
        return Ok(0);
    };
    run(p, &given)
}

fn say(p: &mut Process, what: &str, name: &[u8]) {
    p.put_out(&[what.as_bytes(), name, b"\n"].concat());
    p.flush();
}

/// The program's own error.
fn fail(p: &mut Process, what: &[u8]) -> Stop {
    p.flush();
    p.put_err(&[b"error: ", what, b"\n"].concat());
    Stop::Exit(1)
}

fn run(p: &mut Process, given: &Given) -> Result<i32, Stop> {
    let text = |k: usize| given.text(k).unwrap_or_default();
    say(p, "Reading in surface ", text(SURFACE));
    let Some(s) = read::mris_read(p, text(SURFACE), true)? else {
        return Err(fail(p, b"could not read surface"));
    };
    stands_whole(p, &s)?;
    say(p, "Reading in defect segmentation ", text(DEFECTS));
    let Some(m) = Reader::default().read_named(p, text(DEFECTS))? else {
        return Err(fail(p, b"could not read defect segmentation"));
    };
    let (width, n) = (m.geom.width, s.position.len());
    if width as usize != n {
        let t =
            format!("error: defect overlay ({width} points) does not match surface ({n} vertices)");
        return Err(fail(p, t.as_bytes()));
    }
    let mut value = Vec::with_capacity(n);
    for v in 0..width {
        value.push(p.mri_get_vox_val(&m, v, 0, 0, 0, 0)?);
    }
    if let Some(name) = given.text(LABEL) {
        say(p, "Reading in label ", name);
        let label = read_label(p, name)?.ok_or(());
        let Ok(label) = label else {
            return Err(fail(p, b"could not read label"));
        };
        let mut inside = vec![false; n];
        for q in label.points() {
            if q.vno >= width {
                let t = format!(
                    "ERROR: MRISlabel2Mask(): label vertex {} is >= nvertices {n}\n",
                    q.vno
                );
                p.put_out(t.as_bytes());
                p.flush();
                p.note(&FS_1399, "a label with a vertex beyond the surface");
                if p.mode().reproduce() {
                    return Err(Stop::Exit(139));
                }
                let t = [
                    b"the label ",
                    name,
                    b" does not fit the surface ",
                    text(SURFACE),
                ]
                .concat();
                return Err(fail(p, &t));
            }
            if let Some(to) = usize::try_from(q.vno).ok().and_then(|v| inside.get_mut(v)) {
                *to = true;
            }
        }
        for (v, _) in value.iter_mut().zip(&inside).filter(|(_, i)| !**i) {
            *v = 0.0;
        }
    }
    let points = middles(p, &s, &value)?;
    let mut set = PointSet {
        vox2ras: if s.geometry.valid != 0 {
            b"scanner_ras".to_vec()
        } else {
            b"tkreg".to_vec()
        },
        ..PointSet::default()
    };
    for [x, y, z] in points {
        set.add(Point::new(x, y, z, 1.0));
    }
    let out = text(OUT);
    let written = if given.has(CONTROL) {
        set.save_as_ctrlpoint(out)
    } else {
        set.save(out)
    };
    if !written {
        p.note(&FS_1400, "a point set that could not be written");
        if p.mode().fix() {
            return Err(fail(p, &[b"could not write ", out].concat()));
        }
    }
    let peak = p.vm_peak();
    p.put_out(format!("#VMPC# {PROGRAM} {peak}\n{PROGRAM} done\n").as_bytes());
    Ok(0)
}

/// The label of a file, or none after its message.
fn read_label(p: &mut Process, name: &[u8]) -> Result<Option<Label>, Stop> {
    let whole = if name.windows(6).any(|w| w == b".label") {
        name.to_vec()
    } else {
        [name, b".label"].concat()
    };
    if files::file_exists(&whole) || files::file_exists(name) {
        return p.label_read(None, name);
    }
    // (FreeSurfer has lost the system's reason by the time it tells it a second time: observed)
    p.flush();
    p.put_err(format!("{}\n", strerror(ENOENT)).as_bytes());
    p.errno = EINVAL;
    let t = [b"no name: could not open label file ", &whole[..]].concat();
    p.error_printf(codes::NO_FILE, &t);
    Ok(None)
}

/// A value as the number of a defect.
fn whole(p: &mut Process, v: f32) -> i32 {
    // (2^31 is the first number an int does not hold)
    let fits = (-2_147_483_648.0..2_147_483_648.0).contains(&v);
    if !fits {
        p.note(&FS_17, "a defect's number that is no int");
        if p.mode().reproduce() {
            return i32::MIN;
        }
    }
    v as i32
}

/// The middle of each defect that has vertices, by its number.
fn middles(p: &mut Process, s: &Surface, value: &[f32]) -> Result<Vec<[f64; 3]>, Stop> {
    let mut count = 0;
    let mut of = Vec::with_capacity(value.len());
    let mut moved = false;
    for &v in value {
        let k = whole(p, v);
        count = count.max(k);
        // (FreeSurfer takes one away before it cuts the number, and adds it afterwards: FS-1398)
        let place = whole(p, v - 1.0).wrapping_add(1);
        moved |= place.max(0) != k.max(0);
        of.push(if p.mode().reproduce() { place } else { k });
    }
    if moved {
        p.note(
            &FS_1398,
            "a defect's number that is no whole one, or above 2^24: by its whole part",
        );
        if p.mode().reproduce() && count == 0 && of.iter().any(|&k| k > 0) {
            return Err(Stop::Exit(139));
        }
    }
    let mut all = std::collections::BTreeMap::new();
    for (&k, q) in of.iter().zip(s.position.triples()) {
        if k > 0 && k <= count {
            let (sum, n) = all.entry(k).or_insert(([0f64; 3], 0u32));
            for (s, c) in sum.iter_mut().zip(q) {
                *s += f64::from(c);
            }
            *n += 1;
        }
    }
    let mut to = None;
    let mut out = Vec::with_capacity(all.len());
    for (sum, n) in all.into_values() {
        let c = sum.map(|c| c / f64::from(n));
        if s.geometry.valid == 0 {
            out.push(c);
            continue;
        }
        let m = match &to {
            Some(m) => m,
            None => to.insert(p.vg_tkreg_to_ras(&s.geometry)?.ok_or(Stop::Exit(252))?),
        };
        let mut v = Matrix::zeros(4, 1, MATRIX_REAL);
        for (r, c) in c.iter().enumerate() {
            v.set(r as i32 + 1, 1, *c as f32);
        }
        v.set(4, 1, 1.0);
        let larmorx_fs_core::maths::Returned::New(q) =
            p.matrix_multiply(Some(m), Some(&v), None)?
        else {
            return Err(Stop::Exit(252));
        };
        out.push([1, 2, 3].map(|r| f64::from(q.at(r, 1))));
    }
    Ok(out)
}
