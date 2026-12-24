// SPDX-License-Identifier: Apache-2.0
//! `mri_vol2vol`'s options that are programs of their own (`specs/mri_vol2vol.md` §10.5 to §10.7): a
//! volume through a chain of transforms, a morph and a voxel shift map; SPM's warp; one point.

use std::time::Instant;

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_1184, FS_1188, FS_1189, FS_1190};
use larmorx_fs_core::io::cstream::CFile;
use larmorx_fs_core::io::transform::{Map, Transform};
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::names::interp_string;
use larmorx_fs_core::mri::{Lta, Mri, VolGeom, types};
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::sse::narrow;
use larmorx_fs_core::volume::ltachain::LtaInto;
use larmorx_fs_core::volume::sample::sample_type;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use super::morph::Sampler;
use super::options::Options;
use super::registration::read_array;
use super::{CRASHED, PROGRAM, error, peak, print, say, say_all, tell};
use crate::formats::AnyFormat;
use crate::input::Reader;
use crate::regrid::{self, Points};
use crate::text::floats;
use crate::transform::{inverse, product};

const NONE: &[u8] = b"0";

fn array(p: &mut Process, name: &[u8]) -> Result<Option<Lta>, Stop> {
    if name == NONE {
        return Ok(None);
    }
    say_all(p, &[b"Loading source LTA ", name]);
    Ok(Some(read_array(p, name)?.ok_or(Stop::Exit(1))?))
}

fn write(p: &mut Process, m: &mut Mri, name: &[u8]) -> Result<(), Stop> {
    say_all(p, &[b"Writing to ", name]);
    if p.write_named(m, name)? != 0 {
        return Err(Stop::Exit(1));
    }
    Ok(())
}

/// `--spm-warp mov movlta warp interp out`.
pub fn warp(p: &mut Process, words: &[Vec<u8>]) -> Result<i32, Stop> {
    let mut reader = Reader::default();
    let m = reader.read_named(p, &words[0])?.ok_or(Stop::Exit(1))?;
    let mut lta = array(p, &words[1])?;
    let warp = reader.read_named(p, &words[2])?.ok_or(Stop::Exit(1))?;
    let method = sscanf_i32(&words[3]).unwrap_or(sample_type::NEAREST);
    say(
        p,
        &format!("Running MRIapplySpmVbmWarp() interp = {method}"),
    );
    let made = p.mri_apply_spm_warp(&m, lta.as_mut(), &warp, false, method, Dst::New)?;
    let VolOut::New(mut out) = made else {
        return Ok(1);
    };
    write(p, &mut out, &words[4])?;
    say(p, &format!("{PROGRAM} spm-vbm done"));
    peak(p);
    Ok(0)
}

/// What stands in `reproduce` for a number that was never read (FS-1184).
fn read_number<T: Default>(p: &mut Process, word: &[u8], got: Option<T>) -> Result<T, Stop> {
    if let Some(v) = got {
        return Ok(v);
    }
    if tell(p, &FS_1184, "0", "an error") {
        return Ok(T::default());
    }
    let text = b"ERROR: --map-point: ";
    Err(error(p, &[text, word, b" is not a number"]))
}

/// `--map-point a b c incoords lta outcoords outfile`.
pub fn point(p: &mut Process, words: &[Vec<u8>], inverted: bool) -> Result<i32, Stop> {
    let mut at = Matrix::zeros(4, 1, larmorx_fs_core::maths::matrix::MATRIX_REAL);
    for (row, word) in (1..).zip(&words[..3]) {
        let v = read_number(p, word, sscanf_f64(word))?;
        at.set(row, 1, narrow(v));
    }
    at.set(4, 1, 1.0);
    let from = read_number(p, &words[3], sscanf_i32(&words[3]))?;
    let mut lta = read_array(p, &words[4])?.ok_or(Stop::Exit(1))?;
    if inverted {
        p.lta_invert(&mut lta, LtaInto::Itself)?;
    }
    let to = read_number(p, &words[5], sscanf_i32(&words[5]))?;
    let m = between(p, lta, from, to)?;
    let q = product(p, Some(&m), Some(&at))?;
    let mut line = floats("%8.4f %8.4f %8.4f ", &[1, 2, 3].map(|r| q.at(r, 1)));
    line.push(b'\n');
    p.put_out(&line);
    let file = &words[6];
    if file != b"nofile" {
        let Ok(mut out) = CFile::open(file, b"w") else {
            return Err(error(p, &[b"ERROR: could not open ", file]));
        };
        say_all(p, &[b"writing to ", file]);
        out.write_bytes(&line);
        let _ = out.close();
    }
    Ok(0)
}

/// `LTA::GetMatrix`: from a kind of coordinates of the source to one of the destination: 1 tkregister's,
/// 2 the scanner's, 3 voxels.
fn between(p: &mut Process, mut lta: Lta, from: i32, to: i32) -> Result<Matrix, Stop> {
    if lta.num_xforms() > 1 {
        say(p, "ERROR: LTA::GetMatrix: num_xforms > 1");
        return Err(Stop::Exit(1));
    }
    let kind = match (from, to) {
        (2, 1..=3) | (3 | 1, 2) => lta_type::LINEAR_RAS_TO_RAS,
        (3, 3 | 1) | (1, 3) => lta_type::LINEAR_VOX_TO_VOX,
        (1, 1) => lta_type::REGISTER_DAT,
        _ => {
            let text = format!("ERROR: LTA::GetMatrix: intype={from}, outtype={to} not recognized");
            say(p, &text);
            return Err(Stop::Exit(1));
        }
    };
    p.lta_change_type(&mut lta, kind)?;
    let t = lta.xforms.first().ok_or(Stop::Exit(1))?;
    let m = t.m_l.clone();
    let scanner = |p: &mut Process, g: &VolGeom| p.vox2ras_scanner(g, 0, false);
    // (from voxels and tkregister's coordinates to the scanner's, and back)
    let made = match (from, to) {
        (2, 2) | (3, 3) => return m.ok_or(Stop::Exit(1)),
        (2, 3) => {
            let back = scanner(p, &t.dst)?;
            let back = inverse(p, Some(&back))?;
            print(p, back.as_ref());
            print(p, m.as_ref());
            product(p, back.as_ref(), m.as_ref())?
        }
        (2, 1) => {
            let to = scanner(p, &t.dst)?;
            let to = inverse(p, Some(&to))?;
            let tk = p.vox2ras_tkreg(&t.dst)?;
            let to = product(p, Some(&tk), to.as_ref())?;
            product(p, Some(&to), m.as_ref())?
        }
        (3, 2) => {
            let from = scanner(p, &t.src)?;
            product(p, m.as_ref(), Some(&from))?
        }
        (3, 1) => {
            let to = p.vox2ras_tkreg(&t.dst)?;
            product(p, Some(&to), m.as_ref())?
        }
        (1, 2) => {
            let from = p.vox2ras_tkreg(&t.src)?;
            let from = inverse(p, Some(&from))?;
            let ras = scanner(p, &t.src)?;
            let from = product(p, Some(&ras), from.as_ref())?;
            product(p, m.as_ref(), Some(&from))?
        }
        (1, 3) => {
            let from = p.vox2ras_tkreg(&t.src)?;
            let from = inverse(p, Some(&from))?;
            product(p, m.as_ref(), from.as_ref())?
        }
        _ => inverse(p, m.as_ref())?.ok_or(Stop::Exit(1))?,
    };
    Ok(made)
}

/// What `--gcam` reads.
struct Chain {
    volume: Mri,
    source: Option<Lta>,
    morph: Option<Transform>,
    destination: Option<Lta>,
    map: Option<Mri>,
    method: i32,
}

/// `--gcam mov srclta gcam dstlta vsm interp out`, and `--gcam0`'s older form.
pub fn morph(p: &mut Process, o: &Options, words: &[Vec<u8>], older: bool) -> Result<i32, Stop> {
    const KEEP: &str = "MY_MORPHS_DO_NOT_CONFORM_DEAL_WITH_IT";
    let mut reader = Reader::default();
    say_all(p, &[b"Loading mov ", &words[0]]);
    let volume = reader.read_named(p, &words[0])?.ok_or(Stop::Exit(1))?;
    let source = array(p, &words[1])?;
    let mut morph = None;
    if words[2] != NONE {
        say_all(p, &[b"Loading GCAM ", &words[2]]);
        morph = Some(Transform::of_morph(
            p.gcam_read(&words[2])?.ok_or(Stop::Exit(1))?,
        ));
    }
    let mut destination = None;
    if words[3] != NONE {
        say_all(p, &[b"Loading destination LTA ", &words[3]]);
        destination = read_array(p, &words[3])?;
    }
    let mut map = None;
    if words[4] != NONE {
        map = Some(reader.read_named(p, &words[4])?.ok_or(Stop::Exit(1))?);
    }
    let chain = Chain {
        volume,
        source,
        morph,
        destination,
        map,
        method: sscanf_i32(&words[5]).unwrap_or(sample_type::NEAREST),
    };
    let mut out = if older || p.env.is_set(KEEP) {
        chain.older(p, o)?
    } else {
        chain.newer(p, o)?
    };
    write(p, &mut out, &words[6])?;
    say(p, &format!("{PROGRAM} gcam done"));
    peak(p);
    Ok(0)
}

const WHO: &str = "MRIvol2volGCAM()";
const TITLE: &str = " ======================";

/// A geometry marked valid (`getVolGeom`).
fn geometry(p: &mut Process, m: &Mri) -> VolGeom {
    let mut g = VolGeom::default();
    p.get_vol_geom(&m.geom, &mut g);
    g
}

/// The end of the program where two geometries do not match.
fn mismatch(
    p: &mut Process,
    text: &str,
    (name, g): (&str, &VolGeom),
    (lta_name, lta): (&str, &Lta),
) -> Result<Stop, Stop> {
    let line = format!("ERROR: {WHO}: {text}");
    say(p, &line);
    say(p, &format!("{name}{TITLE}"));
    p.vg_print(g, false);
    say(p, &format!("{lta_name}{TITLE}"));
    p.lta_print(lta)?;
    say(p, &line);
    Ok(Stop::Exit(1))
}

fn to_voxels(p: &mut Process, lta: &mut Lta, name: &str) -> Result<(), Stop> {
    if lta.kind != lta_type::LINEAR_VOX_TO_VOX {
        say(p, &format!("{WHO}: Chaning {name} LTA type to vox2vox"));
        p.lta_change_type(lta, lta_type::LINEAR_VOX_TO_VOX)?;
    }
    Ok(())
}

/// The chain's matrices: from the output's voxels to the morph's atlas, from its image to the volume.
struct Route {
    first: Option<Matrix>,
    last: Option<Matrix>,
    /// The axis along which the map shifts, and its sign.
    shift: Option<(usize, f32)>,
}

impl Chain {
    fn said(&self, p: &mut Process) -> Result<(), Stop> {
        for (is, name) in [
            (self.map.is_some(), "VSM"),
            (self.morph.is_some(), "GCAM"),
            (self.source.is_some(), "Source LTA"),
        ] {
            if !is {
                say(p, &format!("{WHO}: {name} not used"));
            }
        }
        let name = interp_string(self.method).unwrap_or("(null)");
        let text = format!("{WHO}: interpolation type is {} {name}", self.method);
        say(p, &text);
        if let Some(map) = &self.map {
            let size = |m: &Mri| [m.geom.width, m.geom.height, m.geom.depth];
            if size(map) != size(&self.volume) {
                say(p, &format!("ERROR: {WHO}: src-vsm dim mismatch"));
                return Err(Stop::Exit(1));
            }
        }
        Ok(())
    }

    fn newer(mut self, p: &mut Process, o: &Options) -> Result<Mri, Stop> {
        let same =
            |p: &mut Process, a: &VolGeom, b: &VolGeom| p.vg_is_equal(a, b, o.tolerance) != 0;
        say(
            p,
            &format!("{WHO}: ---------+++++++++++++++++++----------------------"),
        );
        self.said(p)?;
        let ends = match &self.morph {
            Some(m) => Some((p.transform_src_geometry(m)?, p.transform_dst_geometry(m)?)),
            None => None,
        };
        let mut destination = self.destination.take();
        if destination.is_none() {
            let Some((_, atlas)) = &ends else {
                say(p, &format!("ERROR: {WHO}: both dstlta and gcam are NULL"));
                return Err(Stop::Exit(1));
            };
            say(
                p,
                "Dst LTA is null, so just using gcam atas as output target",
            );
            let [w, h, d] = [atlas.width, atlas.height, atlas.depth];
            let mut m = p.mri_alloc_header(w, h, d, types::UCHAR, 1)?;
            p.use_vol_geom(atlas, &mut m)?;
            destination = Some(p.transform_regdat2lta(&m, &m, None)?);
        }
        let moving = geometry(p, &self.volume);
        if let Some(lta) = &mut self.source {
            let t = lta.xforms.first().ok_or(Stop::Exit(1))?;
            let (src, dst) = (t.src.clone(), t.dst.clone());
            if same(p, &moving, &src) {
                say(p, &format!("{WHO}: Inverting Source LTA"));
                p.lta_invert(lta, LtaInto::Itself)?;
            } else if !same(p, &moving, &dst) {
                let text = "neither src nor dst of Source LTA matches the mov vol geom";
                let of = ("mov vol geom", &self.volume.geom);
                return Err(mismatch(p, text, of, ("Source LTA", lta))?);
            }
            let src = lta.xforms.first().map(|t| t.src.clone());
            let src = src.ok_or(Stop::Exit(1))?;
            if let Some((image, _)) = &ends
                && !same(p, image, &src)
            {
                let text = "gcam image vol geom does not match Source LTA src vol geom";
                let of = ("gcam image vol geom", image);
                return Err(mismatch(p, text, of, ("Source LTA", lta))?);
            }
            to_voxels(p, lta, "Source")?;
        }
        let mut lta = destination.ok_or(Stop::Exit(1))?;
        let t = lta.xforms.first().ok_or(Stop::Exit(1))?;
        let (src, dst) = (t.src.clone(), t.dst.clone());
        let source = self.source.as_ref().and_then(|l| l.xforms.first());
        let source = source.map(|t| t.src.clone());
        let head = "neither src nor dst of Dest LTA matches the ";
        let inverted = if let Some((_, atlas)) = &ends {
            if same(p, atlas, &dst) {
                false
            } else if same(p, atlas, &src) {
                true
            } else {
                let text = format!("{head}atlas vol geom in the GCAM");
                let of = ("gcam atlas vol geom", atlas);
                return Err(mismatch(p, &text, of, ("Dest LTA", &lta))?);
            }
        } else if let Some(source) = &source {
            if same(p, source, &src) {
                true
            } else if same(p, source, &dst) && !tell(p, &FS_1188, "refused", "used as it is") {
                false
            } else {
                let text = format!("{head}src vol geom of the Source LTA");
                let of = ("Source LTA src vol geom", source);
                return Err(mismatch(p, &text, of, ("Dest LTA", &lta))?);
            }
        } else if same(p, &moving, &dst) {
            false
        } else if same(p, &moving, &src) {
            true
        } else {
            let text = format!("{head}mov/src vol geom");
            let of = ("mov vol geom", &self.volume.geom);
            return Err(mismatch(p, &text, of, ("Dest LTA", &lta))?);
        };
        if inverted {
            say(p, &format!("{WHO}: Inverting Dest LTA"));
            p.lta_invert(&mut lta, LtaInto::Itself)?;
        }
        to_voxels(p, &mut lta, "Destination")?;
        let t = lta.xforms.first().ok_or(Stop::Exit(1))?;
        let mut out = self.output(p, &t.src)?;
        let shift = self.shift(p, o.direction)?;
        let route = Route {
            first: t.m_l.clone(),
            last: self.last(),
            shift,
        };
        self.fill(p, &mut out, &route, o.direction)?;
        Ok(out)
    }

    fn last(&self) -> Option<Matrix> {
        let t = self.source.as_ref().and_then(|l| l.xforms.first());
        t.and_then(|t| t.m_l.clone())
    }

    fn output(&self, p: &mut Process, g: &VolGeom) -> Result<Mri, Stop> {
        let frames = self.volume.nframes;
        let mut out = p.mri_alloc_sequence(g.width, g.height, g.depth, types::FLOAT, frames)?;
        p.use_vol_geom(g, &mut out)?;
        p.copy_pulse_parameters(&self.volume, &mut out);
        Ok(out)
    }

    /// The map's direction (FS-1189).
    fn shift(&self, p: &mut Process, direction: i32) -> Result<Option<(usize, f32)>, Stop> {
        if self.map.is_none() {
            return Ok(None);
        }
        let axis = direction.unsigned_abs() as usize;
        if (1..=3).contains(&direction) {
            return Ok(Some((axis - 1, 1.0)));
        }
        let what = "FreeSurfer's crash at the first shifted voxel (no shift for 4)";
        if tell(
            p,
            &FS_1189,
            what,
            "minus the map along the axis, or an error",
        ) {
            return Ok(None);
        }
        if (1..=3).contains(&axis) {
            return Ok(Some((axis - 1, -1.0)));
        }
        let text = format!("ERROR: MRIvol2volGCAM: pedir={direction}, must be +/-1, +/-2, +/-3");
        Err(error(p, &[text.as_bytes()]))
    }

    fn older(mut self, p: &mut Process, o: &Options) -> Result<Mri, Stop> {
        let who = "MRIvol2volGCAM0()";
        say(
            p,
            &format!("{who}: ==========================================================="),
        );
        let keep = p.env.is_set("MY_MORPHS_DO_NOT_CONFORM_DEAL_WITH_IT");
        let is = if keep { "is set" } else { "is NOT set" };
        say(p, &format!("MY_MORPHS_DO_NOT_CONFORM_DEAL_WITH_IT {is}"));
        self.said(p)?;
        let moving = geometry(p, &self.volume);
        let mut last = None;
        if let Some(lta) = &mut self.source {
            to_voxels(p, lta, "Source")?;
            let t = lta.xforms.first().ok_or(Stop::Exit(1))?;
            let (src, matrix) = (t.src.clone(), t.m_l.clone());
            last = matrix;
            if p.vg_is_equal(&moving, &src, o.tolerance) != 0 {
                say(p, &format!("{WHO}: Inverting Source LTA"));
                last = inverse(p, last.as_ref())?;
            }
        }
        let Some(mut lta) = self.destination.take() else {
            if tell(p, &FS_1190, "FreeSurfer's crash", "an error") {
                return Err(CRASHED);
            }
            let text = b"ERROR: MRIvol2volGCAM0(): a destination LTA is needed";
            return Err(error(p, &[text]));
        };
        let t = lta.xforms.first().ok_or(Stop::Exit(1))?;
        if conformed(&t.src) {
            say(p, &format!("{WHO}: NOT inverting Destination LTA"));
        } else if conformed(&t.dst) {
            say(p, &format!("{WHO}: Inverting Destination LTA"));
            p.lta_invert(&mut lta, LtaInto::Itself)?;
        } else {
            let head = if keep { "WARN" } else { "ERROR" };
            let text = format!("{head}: {WHO}: neither src nor dst VG of Dest LTA is conformed");
            say(p, &text);
            if !keep {
                return Err(Stop::Exit(1));
            }
        }
        to_voxels(p, &mut lta, "Destination")?;
        let t = lta.xforms.first().ok_or(Stop::Exit(1))?;
        let first = inverse(p, t.m_l.as_ref())?;
        let mut out = self.output(p, &t.dst)?;
        let route = Route {
            first,
            last,
            shift: self.map.as_ref().map(|_| (1, 1.0)),
        };
        self.fill(p, &mut out, &route, 2)?;
        Ok(out)
    }

    /// Every voxel of the output through the chain (§10.5, item 5).
    fn fill(
        &mut self,
        p: &mut Process,
        out: &mut Mri,
        route: &Route,
        direction: i32,
    ) -> Result<(), Stop> {
        let start = Instant::now();
        let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
        let m = &self.volume;
        let size = [m.geom.width, m.geom.height, m.geom.depth];
        let rows = |m: &Matrix| [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c)));
        let first = route.first.as_ref().map(rows).ok_or(Stop::Exit(1))?;
        let last = route.last.as_ref().map(rows);
        let spline = if self.method == sample_type::CUBIC_BSPLINE {
            Some(p.mri_to_bspline(m, None, 3)?)
        } else {
            None
        };
        if self.map.is_none() {
            let points = Chained::new(first, self.morph.as_ref(), last);
            if points.whole() && regrid::by_points(m, out, &points, (self.method, false), threads) {
                told(p, start);
                return Ok(());
            }
        }
        let mut values = vec![0f32; m.nframes.max(0) as usize];
        let mut sampler = Sampler::default();
        let mut shift = 0f32;
        for x in 0..out.geom.width {
            for y in 0..out.geom.height {
                for z in 0..out.geom.depth {
                    let v = [x, y, z].map(f64::from);
                    let mut at = first.map(|[a, b, c, d]| {
                        let sum = f64::from(a) * v[0] + f64::from(b) * v[1];
                        ((sum + f64::from(c) * v[2]) + f64::from(d)) as f32
                    });
                    if let Some(morph) = &mut self.morph {
                        match p.transform_sample_inverse_float(morph, at)? {
                            (0, Some(q)) => at = q,
                            _ => continue,
                        }
                    }
                    if let Some(last) = &last {
                        let [x, y, z] = at;
                        at = last.map(|[a, b, c, d]| ((a * x + b * y) + c * z) + d);
                    }
                    if let Some(map) = &self.map {
                        let Some(by) = shifted(p, map, at, size, &mut shift)? else {
                            continue;
                        };
                        match route.shift {
                            Some((axis, sign)) => at[axis] += sign * by,
                            None if direction == 4 => {}
                            None => return Err(CRASHED),
                        }
                    }
                    let inside = |k: usize| at[k] >= 0.0 && at[k] < size[k] as f32;
                    if !(0..3).all(inside) {
                        continue;
                    }
                    let [a, b, c] = at.map(f64::from);
                    if self.method == sample_type::TRILINEAR {
                        let to = &mut values;
                        p.mri_sample_seq_volume(m, a, b, c, 0, m.nframes - 1, &mut |f, v| {
                            to[f as usize] = v;
                        })?;
                    }
                    for (f, value) in (0..).zip(&mut values) {
                        if let Some(spline) = &spline {
                            if let (_, Some(v)) = p.mri_sample_bspline(spline, a, b, c, f)? {
                                *value = v as f32;
                            }
                        } else if self.method != sample_type::TRILINEAR {
                            *value = sampler.sample(p, m, [a, b, c], f, self.method)?;
                        }
                        p.mri_set_vox_val(out, x, y, z, f, *value, 0)?;
                    }
                }
            }
        }
        told(p, start);
        Ok(())
    }
}

fn told(p: &mut Process, start: Instant) {
    let seconds = start.elapsed().as_secs_f32();
    p.put_out(&floats("MRIvol2volGCAM: t=%6.4f\n", &[seconds]));
}

/// The chain's points without a shift map: through a matrix, the morph's nodes and another matrix.
struct Chained {
    first: [[f32; 4]; 3],
    nodes: Option<Nodes>,
    last: Option<[[f32; 4]; 3]>,
}

/// A morph's nodes: their places in the image, NaN for one that has none.
struct Nodes {
    at: Vec<[f64; 3]>,
    size: [usize; 3],
    spacing: f32,
    whole: bool,
}

impl Chained {
    fn new(
        first: [[f32; 4]; 3],
        morph: Option<&Transform>,
        last: Option<[[f32; 4]; 3]>,
    ) -> Chained {
        const LOST: u8 = 2;
        let nodes = morph.and_then(|t| match &t.map {
            Map::Morph(g) => Some(Nodes {
                whole: (0..g.len()).all(|i| {
                    let node = g.node(i);
                    node.invalid == LOST || node.now.iter().all(|v| v.is_finite())
                }),
                at: (0..g.len())
                    .map(|i| {
                        let node = g.node(i);
                        let lost = node.invalid == LOST;
                        if lost { [f64::NAN; 3] } else { node.now }
                    })
                    .collect(),
                size: g.grid().map(|n| n.max(0) as usize),
                spacing: g.spacing as f32,
            }),
            Map::Array(_) => None,
        });
        Chained { first, nodes, last }
    }

    /// Whether every node that has a place has one of finite numbers.
    fn whole(&self) -> bool {
        self.nodes.as_ref().is_none_or(|n| n.whole)
    }
}

impl Nodes {
    /// The image's place of a voxel of the atlas between its eight nodes; NaN where it has none.
    fn place(&self, q: [f32; 3]) -> [f32; 3] {
        let [_, h, d] = self.size;
        let mut low = [0usize; 3];
        let mut high = [0usize; 3];
        let mut over = [0f32; 3];
        for k in 0..3 {
            let c = q[k] / self.spacing;
            if !(c >= 0.0 && c < self.size[k] as f32) {
                return [f32::NAN; 3];
            }
            low[k] = c as usize;
            high[k] = (low[k] + 1).min(self.size[k] - 1);
            over[k] = c - low[k] as f32;
        }
        let under = over.map(|v| 1.0 - v);
        let mut sum = [0f64; 3];
        for i in 0..8 {
            let up = [i & 4 != 0, i & 2 != 0, i & 1 != 0];
            let [x, y, z] = [0, 1, 2].map(|k| if up[k] { high[k] } else { low[k] });
            let [a, b, c] = [0, 1, 2].map(|k| if up[k] { over[k] } else { under[k] });
            let weight = f64::from(a * b * c);
            let node = &self.at[(x * h + y) * d + z];
            for (sum, v) in sum.iter_mut().zip(node) {
                *sum += v * weight;
            }
        }
        sum.map(|v| v as f32)
    }
}

impl Points for Chained {
    fn row(&self, y: usize, z: usize, to: &mut [[f32; 3]]) {
        let (y, z) = (y as f64, z as f64);
        for (x, to) in to.iter_mut().enumerate() {
            let x = x as f64;
            *to = self.first.map(|[a, b, c, d]| {
                let sum = f64::from(a) * x + f64::from(b) * y;
                ((sum + f64::from(c) * z) + f64::from(d)) as f32
            });
        }
        if let Some(nodes) = &self.nodes {
            to.iter_mut().for_each(|q| *q = nodes.place(*q));
        }
        if let Some(last) = &self.last {
            for q in to {
                let [x, y, z] = *q;
                *q = last.map(|[a, b, c, d]| ((a * x + b * y) + c * z) + d);
            }
        }
    }
}

/// The map's shift at a point: none where it has none.
fn shifted(
    p: &mut Process,
    map: &Mri,
    [x, y, z]: [f32; 3],
    [w, h, d]: [i32; 3],
    kept: &mut f32,
) -> Result<Option<f32>, Stop> {
    let (c, r) = (x.floor() as i32, y.floor() as i32);
    let s = p.nint(f64::from(z));
    if c < 0 || r < 0 || s < 0 || c + 1 >= w || r + 1 >= h || s + 1 >= d {
        return Ok(None);
    }
    for (c, r) in [(c, r), (c + 1, r), (c, r + 1), (c + 1, r + 1)] {
        let v = p.mri_get_vox_val(map, c, r, s, 0, 0)?;
        if v.abs() < f32::MIN_POSITIVE {
            return Ok(None);
        }
    }
    let at = [x, y, z].map(f64::from);
    p.mri_sample_seq_volume(map, at[0], at[1], at[2], 0, 0, &mut |_, v| *kept = v)?;
    Ok((*kept != 0.0).then_some(*kept))
}

/// FreeSurfer's cube of 256 voxels of 1 mm.
fn conformed(g: &VolGeom) -> bool {
    [g.width, g.height, g.depth] == [256; 3] && [g.xsize, g.ysize, g.zsize] == [1.0; 3]
}
