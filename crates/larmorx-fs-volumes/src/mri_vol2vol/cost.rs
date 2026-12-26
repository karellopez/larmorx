// SPDX-License-Identifier: Apache-2.0
//! `--cost`: how well the resampled volume separates the segmentation's white matter from its cortex
//! (`specs/mri_vol2vol.md` §10.4).

use larmorx_core::defects::{FS_1185, FS_1186, FS_1187, FS_1193};
use larmorx_fs_core::io::cstream::CFile;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::numbers::sum2stddev;
use larmorx_fs_core::sse::{add64, div64, mul64, sqrt64, sub64, widen};
use larmorx_fs_core::{Process, Stop};

use super::options::Options;
use super::registration::subject_folder;
use super::{CRASHED, checked_path, error, say, tell};
use crate::input::Reader;
use crate::text::doubles;

/// The endings a volume's stem is tried with.
const ENDINGS: [&[u8]; 9] = [
    b".nii",
    b".nii.gz",
    b".mgh",
    b".mgz",
    b".img",
    b".bhdr",
    b"_000.bfloat",
    b"_000.bshort",
    b".w",
];

/// The voxels of a tissue.
#[derive(Default)]
struct Tissue {
    count: i32,
    sum: f64,
    squares: f64,
}

impl Tissue {
    fn add(&mut self, v: f64) {
        self.count += 1;
        self.sum = add64(self.sum, v);
        self.squares = add64(self.squares, mul64(v, v));
    }

    /// Its mean and its deviation.
    fn of(&self) -> [f64; 2] {
        let mean = div64(self.sum, f64::from(self.count));
        [mean, sum2stddev(self.sum, self.squares, self.count)]
    }
}

pub fn write(p: &mut Process, o: &Options, m: &Mri, file: &[u8]) -> Result<(), Stop> {
    let folder = subject_folder(p, o)?;
    let stem = checked_path(p, &[&folder, b"/mri/regseg"])?;
    let names = ENDINGS.iter().map(|end| [&stem[..], end].concat());
    let opens = |name: &Vec<u8>| std::fs::File::open(larmorx_fs_core::files::path_of(name)).is_ok();
    let Some(name) = names.into_iter().find(opens) else {
        if tell(p, &FS_1193, "FreeSurfer's crash", "an error") {
            return Err(CRASHED);
        }
        let text = b"ERROR: --cost: cannot find the segmentation ";
        let end = b" (.nii, .nii.gz, .mgh, .mgz, ...)";
        return Err(error(p, &[text, &stem, end]));
    };
    let labels = Reader::default().read_named(p, &name)?;
    let labels = labels.ok_or(Stop::Exit(1))?;
    let numbers = if let Some(numbers) = numbers(p, &labels, m)? {
        numbers
    } else {
        if !tell(p, &FS_1187, "a line of zeros", "no line") {
            return Err(Stop::Exit(1));
        }
        (0, 0, [0.0; 6])
    };
    let Ok(mut out) = CFile::open(file, b"a") else {
        if tell(p, &FS_1186, "FreeSurfer's crash", "an error") {
            return Err(CRASHED);
        }
        return Err(error(p, &[b"ERROR: could not open ", file]));
    };
    let mut line = doubles("%7.3f %7.3f %7.3f ", &o.shift.numbers);
    let degrees = o
        .rotation
        .numbers
        .map(|a| div64(mul64(a, 180.0), std::f64::consts::PI));
    line.extend(doubles("%5.1f %5.1f %5.1f ", &degrees));
    let (white, cortex, v) = numbers;
    for (count, v) in [(white, &v[..2]), (cortex, &v[2..4])] {
        line.extend_from_slice(format!("{count:>7} ").as_bytes());
        line.extend(doubles("%10.4f %8.4f ", v));
    }
    line.extend(doubles("%8.4f %8.4f ", &v[4..]));
    line.push(b'\n');
    out.write_bytes(&line);
    let _ = out.close();
    Ok(())
}

/// The counts of the white matter's and the cortex's voxels, their means and deviations, how far apart they
/// are and the cost; none for a type the cost does not take.
type Numbers = (i32, i32, [f64; 6]);

fn numbers(p: &mut Process, labels: &Mri, m: &Mri) -> Result<Option<Numbers>, Stop> {
    if ![types::INT, types::UCHAR, types::FLOAT].contains(&labels.kind) {
        let text = "ERROR: SegRegCost(): regseg type must be int, uchar, or float";
        say(p, text);
        return Ok(None);
    }
    if m.kind != types::FLOAT {
        say(p, "ERROR: SegRegCost(): f type must be float");
        return Ok(None);
    }
    let [w, h, d] = [m.geom.width, m.geom.height, m.geom.depth];
    let l = [labels.geom.width, labels.geom.height, labels.geom.depth];
    let smaller = l[0] < w || l[1] < h || l[2] < d;
    if smaller && !tell(p, &FS_1185, "0 past the segmentation", "an error") {
        say(p, "ERROR: SegRegCost(): regseg and f differ in size");
        return Ok(None);
    }
    let (mut white, mut cortex) = (Tissue::default(), Tissue::default());
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let v = p.mri_get_vox_val(m, x, y, z, 0, 0)?;
                if v == 0.0 || x >= l[0] || y >= l[1] || z >= l[2] {
                    continue;
                }
                let label = p.mri_get_vox_val(labels, x, y, z, 0, 0)? as i32;
                match label {
                    2 | 41 => white.add(widen(v)),
                    3 | 42 => cortex.add(widen(v)),
                    _ => {}
                }
            }
        }
    }
    let ([wm, ws], [cm, cs]) = (white.of(), cortex.of());
    let spread = sqrt64(add64(mul64(cs, cs), mul64(ws, ws)));
    let t = div64(sub64(cm, wm).abs(), spread);
    Ok(Some((
        white.count,
        cortex.count,
        [wm, ws, cm, cs, t, div64(1.0, t)],
    )))
}
