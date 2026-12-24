// SPDX-License-Identifier: Apache-2.0
//! The search for the registration of the lowest cost (`specs/mri_coreg.md` §6): a grid over each
//! parameter in turn, then Powell's method.

use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use larmorx_core::defects::{FS_1319, FS_1321};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use super::cost::{Cost, Measure};
use super::failed;
use super::options::Options;
use super::samples::{Points, Way};
use crate::text::doubles;
use crate::transform::{inverse, product};

/// `ENOMEM`.
const NO_MEMORY: i32 = 12;

/// The matrices around a registration's: the moving volume's voxels from the scanner's coordinates,
/// and these from the reference's voxels.
pub struct Frames {
    pub to_moving: Matrix,
    pub from_reference: Matrix,
}

/// The parameters' matrix: the reference's scanner coordinates to the moving volume's.
pub fn matrix_of(p: &mut Process, parameters: &[f64; 12]) -> Result<Matrix, Stop> {
    match p.tranform_affine_params2_matrix(parameters, None)? {
        Returned::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    }
}

pub struct Search<'a> {
    pub measure: Measure<'a>,
    pub frames: Frames,
    /// The twelve parameters as the last evaluation set them.
    pub all: [f64; 12],
    /// The fitted ones, and which of the twelve they are.
    pub fitted: Vec<f64>,
    pub places: Vec<usize>,
    pub flat: bool,
    pub outside: bool,
    pub separation: i32,
    pub points: Points,
    pub evaluations: usize,
    pub log: Option<std::fs::File>,
    /// What the last evaluation found.
    pub last: Cost,
    /// The matrices of the last evaluation.
    pub matrices: Option<[Matrix; 2]>,
}

fn list(format: &str, values: &[f64]) -> Vec<u8> {
    values.iter().flat_map(|&v| doubles(format, &[v])).collect()
}

impl Search<'_> {
    /// The cost of the fitted parameters as they are.
    pub fn cost(&mut self, p: &mut Process) -> Result<f64, Stop> {
        for (&place, &v) in self.places.iter().zip(&self.fitted) {
            self.all[place] = v;
        }
        let m = matrix_of(p, &self.all)?;
        let half = product(p, Some(&self.frames.to_moving), Some(&m))?;
        let v2v = product(p, Some(&half), Some(&self.frames.from_reference))?;
        let known = (1..=3).all(|r| (1..=4).all(|c| v2v.at(r, c).is_finite()));
        if !known {
            p.note(&FS_1321, "an error");
            let what = "ERROR: a registration whose matrix is not finite";
            return Err(failed(p, what));
        }
        let way = Way::new(&v2v, self.outside, self.flat);
        self.last = self.measure.cost(&self.points, way);
        self.matrices = Some([m, v2v]);
        if let Some(log) = &mut self.log {
            let mut line = format!("{:2} {:4}  ", self.separation, self.evaluations).into_bytes();
            line.extend(list("%7.5f ", &self.fitted));
            line.extend(doubles("  %9.7f\n", &[self.last.cost]));
            let _ = log.write_all(&line);
        }
        self.evaluations += 1;
        Ok(self.last.cost)
    }

    /// The best of a row of values of each of the first six parameters.
    pub fn brute_force(&mut self, p: &mut Process, o: &Options) -> Result<(), Stop> {
        let (limit, n) = (o.limit, o.samples);
        let head = doubles("COREGoptBruteForce() %g 1 ", &[limit]);
        p.put_out(&[&head[..], format!("{n}\n").as_bytes()].concat());
        let before = self.outside;
        if !before {
            p.put_out(b"Turning on MovOOB for BruteForce Search\n");
            self.outside = true;
        }
        let mut least = 1e11;
        let mut step = 0.0;
        for k in 0..self.fitted.len().min(6) {
            let start = self.fitted[k];
            let mut best = start;
            let (from, to) = (start - limit, start + limit);
            step = (to - from) / f64::from(n);
            if o.debug {
                let mut line = format!("iter=0 n1d={n} pno={k} ").into_bytes();
                let format = "nom=%g min=%g max=%g delta=%g\n";
                line.extend(doubles(format, &[start, from, to, step]));
                p.put_out(&line);
            }
            let (mut v, mut count) = (from, 0);
            while v <= to {
                self.fitted[k] = v;
                let cost = self.cost(p)?;
                if cost < least {
                    (least, best) = (cost, v);
                }
                if o.debug {
                    let mut line = format!(" 0 {k:2} {count:3}").into_bytes();
                    line.extend(list("  %9.5f ", &self.fitted));
                    line.extend(doubles("  %9.7f %9.7f\n", &[cost, least]));
                    p.put_out(&line);
                }
                count += 1;
                if v + step <= v {
                    p.note(&FS_1319, "an error");
                    let what = "ERROR: --bf-lim and --bf-nsamp give a step that does not advance";
                    return Err(failed(p, what));
                }
                v += step;
            }
            self.fitted[k] = best;
        }
        let mut line = format!("#BF# sep={:2} iter=0 ", self.separation).into_bytes();
        line.extend(doubles("lim=%4.1f delta=%4.2f ", &[limit, step]));
        line.extend(list("%9.5f ", &self.fitted));
        line.extend(doubles("  %9.7f\n", &[least]));
        p.put_out(&line);
        if !before {
            self.outside = false;
            p.put_out(b"Turning  MovOOB back off after brute force search\n");
        }
        Ok(())
    }

    /// Powell's method from the parameters found so far.
    pub fn powell(&mut self, p: &mut Process, o: &Options) -> Result<(), Stop> {
        let start = Instant::now();
        let n = self.fitted.len();
        let line = format!("Init Powel Params dof = {}: ", o.count);
        p.put_out(b"\n\n---------------------------------\n");
        p.put_out(line.as_bytes());
        if o.count < 0 {
            // (a vector of fewer places than none: the end of FreeSurfer's program)
            p.errno = NO_MEMORY;
            let what = format!("could not allocate vector(1, {})", o.count);
            p.error_exit(codes::NO_MEMORY, what.as_bytes())?;
        }
        p.put_out(&list("%f ", &self.fitted));
        p.put_out(format!("\nStarting OpenPowel2(), sep = {}\n", self.separation).as_bytes());
        // (1 to n, as FreeSurfer counts them)
        let mut at = vec![0f32; n + 1];
        at.iter_mut()
            .skip(1)
            .zip(&self.fitted)
            .for_each(|(a, v)| *a = *v as f32);
        let (mut rounds, mut least) = (0, 0f32);
        // (the method's own lines stand between those of its evaluations)
        let said = Said::default();
        let quiet = Box::new(std::io::sink());
        let mut method = Process::new(p.env.clone(), p.mode(), Box::new(said.clone()), quiet);
        method.gdiag_no = p.gdiag_no;
        let mut work = Process::silent(p.env.clone(), p.mode());
        let mut stopped = None;
        let mut best: Option<(f32, Vec<f64>)> = None;
        let mut evaluate = |x: &[f32]| -> f32 {
            if stopped.is_some() {
                return f32::MAX;
            }
            let values = x.iter().skip(1).map(|&v| f64::from(v));
            self.fitted.iter_mut().zip(values).for_each(|(a, v)| *a = v);
            let cost = match self.cost(&mut work) {
                Ok(cost) => cost as f32,
                Err(stop) => {
                    stopped = Some(stop);
                    return f32::MAX;
                }
            };
            let first = best.is_none();
            if first {
                said.say(&doubles("InitialCost %20.10f \n", &[cost.into()]));
            }
            if first || best.as_ref().is_some_and(|(least, _)| cost < *least) {
                let head = format!("#@# {:2} {:4}  ", self.separation, self.evaluations);
                said.say(head.as_bytes());
                said.say(&list("%7.5f ", &self.fitted));
                said.say(&doubles("  %9.7f\n", &[cost.into()]));
                best = Some((cost, self.fitted.clone()));
            }
            cost
        };
        let _ = method.open_powell2(
            &mut at,
            None,
            n as i32,
            o.tolerance as f32,
            o.line_tolerance as f32,
            o.most_iterations,
            &mut rounds,
            &mut least,
            &mut evaluate,
            None,
        );
        p.put_out(&said.take());
        for n in work.take_notices().into_vec() {
            p.note(n.defect, n.detail);
        }
        if let Some(stop) = stopped {
            let what = "ERROR: a registration whose matrix is not finite";
            failed(p, what);
            return Err(stop);
        }
        let taken = start.elapsed().as_secs_f64();
        p.put_out(format!("Powell done niters total = {rounds}\n").as_bytes());
        p.put_out(&doubles("OptTimeSec %4.1f sec\n", &[taken]));
        p.put_out(&doubles("OptTimeMin %5.2f min\n", &[taken / 60.0]));
        p.put_out(format!("nEvals {}\n", self.evaluations).as_bytes());
        for (v, x) in self.fitted.iter_mut().zip(&at[1..]) {
            *v = f64::from(*x);
        }
        p.put_out(b"Final optimized parameters ");
        p.put_out(&list("%12.8f ", &self.fitted));
        p.put_out(b"\nFinal matrix parameters ");
        p.put_out(&list("%7.4f ", &self.all));
        p.put_out(b"\n");
        let cost = self.cost(p)?;
        p.put_out(&doubles("Final cost %20.15f\n ", &[cost]));
        p.put_out(b"\n\n---------------------------------\n");
        Ok(())
    }

    /// How many of the reference's samples fell into the moving volume.
    pub fn overlap(&self, voxels: i32) -> Vec<u8> {
        let sep = f64::from(self.separation);
        let percent = sep * sep * sep * 100.0 * self.last.hits as f64 / f64::from(voxels);
        let head = format!("nhits = {} out of {voxels}, ", self.last.hits);
        [
            head.as_bytes(),
            &doubles("Percent Overlap: %5.1f\n", &[percent]),
        ]
        .concat()
    }
}

/// The matrix of the moving volume's voxels from the scanner's coordinates.
pub fn frames(p: &mut Process, moving: &Matrix, reference: &Matrix) -> Result<Frames, Stop> {
    let to_moving = inverse(p, Some(moving))?.ok_or(Stop::Exit(1))?;
    Ok(Frames {
        to_moving,
        from_reference: reference.clone(),
    })
}

/// A stream that its writers share.
#[derive(Clone, Default)]
struct Said(Arc<Mutex<Vec<u8>>>);

impl Said {
    fn say(&self, text: &[u8]) {
        if let Ok(mut all) = self.0.lock() {
            all.extend_from_slice(text);
        }
    }

    fn take(&self) -> Vec<u8> {
        self.0
            .lock()
            .map(|mut all| std::mem::take(&mut *all))
            .unwrap_or_default()
    }
}

impl Write for Said {
    fn write(&mut self, text: &[u8]) -> std::io::Result<usize> {
        self.say(text);
        Ok(text.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
