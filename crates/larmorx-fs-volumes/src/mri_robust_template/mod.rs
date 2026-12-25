// SPDX-License-Identifier: Apache-2.0
//! `mri_robust_template` (`specs/mri_robust_template.md`): one image out of several of one head, each brought
//! onto it by the robust registration.
//!
//! [`options`] reads the command line; [`mean`] makes the space in the middle of the inputs ([`logm`] for
//! affine transforms); [`average`] the template's voxels; the registrations are [`crate::robust`]'s.

mod average;
mod logm;
mod mean;
mod options;

use std::time::Instant;

use larmorx_core::defects::{
    FS_1082, FS_1083, FS_1084, FS_1085, FS_1086, FS_1087, FS_1088, FS_1089, FS_1090, FS_1091,
    FS_1092, FS_1093, FS_1094, FS_1096, FS_1097, FS_1098, FS_1840, FS_1844, FS_1845, FS_1846,
};
use larmorx_core::glibc_random::GlibcRandom;
use larmorx_core::vnl_fixed::det4;
use larmorx_fs_core::bspline::BSpline;
use larmorx_fs_core::files::{has_folder, last_separator};
use larmorx_fs_core::io::cstream::CFile;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, Mri, VolGeom, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::volume::ltaread::FileSystem;
use larmorx_fs_core::volume::sample::sample_type;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use crate::formats::AnyFormat;
use crate::input::Reader;
use crate::mri_robust_register::{decomposed, first_number, turned};
use crate::regrid;
use crate::robust::functions;
use crate::robust::images::scale;
use crate::robust::matrices::{
    IDENTITY, M4, complain, inverse, of_matrix, product, say, short, to_matrix,
};
use crate::robust::models::Shape;
use crate::robust::registration::{
    self, Cost, Found, Images, Wanted, multiresolution, prepare, saturation, single,
    weights_on_target,
};
use crate::robust::words::{minutes, shorts};
use crate::spline;
use crate::voxels::like;
use options::Options;

const PROGRAM: &str = "mri_robust_template";

/// How far the grids of two images may lie apart and be one.
const TOLERANCE: f64 = 10e-4;

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let start = Instant::now();
    say(p, "8.2.0\n");
    let (versions, words) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && words.len() <= 1 {
        return Ok(0);
    }
    let args = words.get(1..).unwrap_or_default();
    if args.is_empty() {
        return Err(options::help(p));
    }
    let o = options::parse(p, args)?;
    let threads = match o.threads {
        Some(n) => n.max(1) as usize,
        None => thread_count(p.env.get("OMP_NUM_THREADS")),
    };
    if let Some((number, name)) = &o.test {
        return crate::robust::trial::run(p, *number, name, threads.min(128));
    }
    options::check(p, &o)?;
    let mut work = Work {
        o: &o,
        threads: threads.min(128),
        inputs: Vec::new(),
        maps: Vec::new(),
        ratios: Vec::new(),
        centroid: [0.0; 4],
        least: o.least_squares && !p.mode().reproduce(),
        mapped: Vec::new(),
        weights: Vec::new(),
    };
    let written = work.run(p)?;
    let text = format!(
        "registration took {}

 Thank you for using RobustTemplate! 
 If you find it useful and use it for a publication, please cite: 

 Within-Subject Template Estimation for Unbiased Longitudinal Image Analysis
 M. Reuter, N.J. Schmansky, H.D. Rosas, B. Fischl. NeuroImage 2012.
 http://dx.doi.org/10.1016/j.neuroimage.2012.02.084
 http://reuter.mit.edu/papers/reuter-long12.pdf
",
        minutes(start)
    );
    say(p, &text);
    if !written {
        let reproduce = p.mode().reproduce();
        p.note(&FS_1096, if reproduce { "status 0" } else { "status 1" });
        return Ok(i32::from(!reproduce));
    }
    Ok(0)
}

fn put(p: &mut Process, parts: &[&[u8]]) {
    p.put_out(&parts.concat());
}

/// An error of FreeSurfer's, and the end of the program.
fn fatal(p: &mut Process, code: i32, what: &[&[u8]]) -> Stop {
    p.error_exit(code, &what.concat())
        .err()
        .unwrap_or(Stop::Exit(1))
}

/// One of the images.
struct Input {
    name: Vec<u8>,
    image: Mri,
    spline: Option<BSpline>,
}

struct Work<'a> {
    o: &'a Options,
    threads: usize,
    inputs: Vec<Input>,
    /// Each input's transform into the template's space, between their voxels.
    maps: Vec<Lta>,
    ratios: Vec<f64>,
    /// The middle of the heads in the initial target's voxels, with the fourth coordinate that single precision
    /// leaves a little off 1.
    centroid: [f64; 4],
    /// The registrations by least squares.
    least: bool,
    /// The inputs in the template's space.
    mapped: Vec<Mri>,
    weights: Vec<Mri>,
}

impl Work<'_> {
    fn run(&mut self, p: &mut Process) -> Result<bool, Stop> {
        let o = self.o;
        if o.intensity {
            say(p, "Setting iscale ...");
        }
        if o.intensity_only {
            say(p, "Setting iscaleonly ...");
        }
        if o.least_squares {
            let how = if self.least {
                "the registrations by least squares"
            } else {
                "robust registrations all the same"
            };
            p.note(&FS_1845, how);
        }
        if o.moving.len() > 1 {
            self.load(p)?;
        } else {
            self.load_frames(p)?;
        }
        let n = self.inputs.len();
        self.ratios = vec![1.0; n];
        let given = !o.first.is_empty();
        if given {
            self.load_transforms(p)?;
        }
        let mut target = o.target;
        if target < 0 && !given {
            target = self.drawn(p)?;
        }
        if !given && target > n as i32 {
            p.note(&FS_1092, "an error");
            let what = format!("mri_robust_template: --inittp {target}: there are {n} inputs");
            return Err(crate::robust::matrices::end(p, &what));
        }
        if !given && target > 0 {
            self.first_transforms(p, target as usize - 1)?;
        }
        let template = if o.once || n == 2 {
            if self.maps.is_empty() {
                p.note(&FS_1093, "an error");
                if p.mode().reproduce() {
                    return Err(Stop::Exit(139));
                }
                let what = "mri_robust_template: no transforms: --inittp 0 needs --ixforms, or more than two inputs without --noit";
                return Err(crate::robust::matrices::end(p, what));
            }
            self.template(p, o.nearest)?
        } else {
            let made = self.iterate(p)?;
            if o.nearest {
                let mut last = self.template(p, true)?;
                self.counted(&mut last, made.dof);
                last
            } else {
                made
            }
        };
        self.write(p, template)
    }

    /// Several names: a volume each (§2).
    fn load(&mut self, p: &mut Process) -> Result<(), Stop> {
        let o = self.o;
        for (i, name) in o.moving.iter().enumerate() {
            put(p, &[b"reading source '", name, b"'...\n"]);
            let Some(mut image) = Reader::default().read_named(p, name)? else {
                let what: &[&[u8]] = &[
                    b"MultiRegistration::loadMovables: could not open input volume ",
                    name,
                    b".\n",
                ];
                return Err(fatal(p, codes::NO_FILE, what));
            };
            if image.nframes != 1 {
                let what: &[&[u8]] = &[
                    b"MultiRegistration::loadMovables: only pass single frame MRI ",
                    name,
                    b".\n",
                ];
                return Err(fatal(p, codes::NO_FILE, what));
            }
            if !o.masks.is_empty() {
                say(p, &format!("masking source frame {i} ..."));
                let Some(mask) = o.masks.get(i) else {
                    p.note(&FS_1084, "an error");
                    let what = format!("mri_robust_template: no mask for input {}", i + 1);
                    return Err(crate::robust::matrices::end(p, &what));
                };
                let Some(m) = Reader::default().read_named(p, mask)? else {
                    let what: &[&[u8]] = &[
                        b"MultiRegistration::loadMovables: could not open mask volume ",
                        mask,
                        b".\n",
                    ];
                    return Err(fatal(p, codes::NO_FILE, what));
                };
                if m.nframes != 1 {
                    let what: &[&[u8]] = &[
                        b"MultiRegistration::loadMovables: only pass single frame mask ",
                        mask,
                        b".\n",
                    ];
                    return Err(fatal(p, codes::NO_FILE, what));
                }
                image = masked(p, image, m)?;
            }
            put(p, &[b"converting source '", name, b"' to bspline ...\n"]);
            self.take(p, name.clone(), image)?;
        }
        self.sizes(p)
    }

    /// An input with its spline.
    fn take(&mut self, p: &mut Process, name: Vec<u8>, image: Mri) -> Result<(), Stop> {
        let spline = spline::coefficients(p, &image, self.threads)?;
        self.inputs.push(Input {
            name,
            image,
            spline: Some(spline),
        });
        Ok(())
    }

    /// The inputs' voxel sizes against the first one's.
    fn sizes(&mut self, p: &mut Process) -> Result<(), Stop> {
        let o = self.o;
        let of = |i: &Input| [i.image.geom.xsize, i.image.geom.ysize, i.image.geom.zsize];
        let first = of(&self.inputs[0]);
        for i in 1..self.inputs.len() {
            let own = of(&self.inputs[i]);
            if (0..3).all(|k| (own[k] - first[k]).abs() <= o.size_threshold) {
                continue;
            }
            let text = |v: [f32; 3], between: &str| shorts(&v.map(f64::from), between);
            if o.any_size {
                say(
                    p,
                    "WARNING: MultiRegistration::loadMovables: images have different voxel sizes.",
                );
                let (a, b) = (text(first, ","), text(own, ","));
                say(p, &format!("  mov[0] = ({a}) mov[{i}] = ({b})"));
                say(p, "  BUT AllowDiffVoxSize set so continuing ...");
                continue;
            }
            complain(
                p,
                "ERROR: MultiRegistration::loadMovables: images have different voxel sizes.",
            );
            complain(p, "  Currently not supported, maybe first make conform?");
            let (a, b) = (text(own, ", "), text(first, ", "));
            complain(p, &format!("  Debug info: size({i}) = {a}   size(0) = {b}"));
            let what: &[&[u8]] = &[
                b"MultiRegistration::loadMovables: voxel size is different ",
                &self.inputs[i].name,
                b".\n",
            ];
            return Err(fatal(p, codes::BAD_FILE, what));
        }
        Ok(())
    }

    /// One name: a volume of several frames, each an input.
    fn load_frames(&mut self, p: &mut Process) -> Result<(), Stop> {
        let o = self.o;
        let name = &o.moving[0];
        put(p, &[b"trying to read 4D source '", name, b"'...\n"]);
        let read = |p: &mut Process, name: &[u8]| -> Result<Mri, Stop> {
            match Reader::default().read_named(p, name)? {
                Some(m) => Ok(m),
                None => {
                    let what: &[&[u8]] = &[
                        b"MultiRegistration::loadMovables: could not open input volume ",
                        name,
                        b".\n",
                    ];
                    Err(fatal(p, codes::NO_FILE, what))
                }
            }
        };
        let mut all = read(p, name)?;
        say(p, &format!(" Input has {} frames.", all.nframes));
        if all.nframes == 1 {
            complain(p, "ERROR: only single 3D volume passed!");
            complain(p, "    Pass several inputs, or 4D input volume");
            return Err(Stop::Exit(1));
        }
        let mut masks = None;
        if o.masks.len() > 1 {
            let reproduce = p.mode().reproduce();
            p.note(
                &FS_1086,
                if reproduce {
                    "FreeSurfer's crash"
                } else {
                    "an error"
                },
            );
            if reproduce {
                return Err(Stop::Exit(139));
            }
            let what = "mri_robust_template: one input of several frames takes one mask";
            return Err(crate::robust::matrices::end(p, what));
        }
        if let Some(mask) = o.masks.first() {
            let m = Reader::default().read_named(p, mask)?;
            if m.is_none() {
                let reproduce = p.mode().reproduce();
                p.note(
                    &FS_1085,
                    if reproduce {
                        "FreeSurfer's crash"
                    } else {
                        "an error"
                    },
                );
                if reproduce {
                    return Err(Stop::Exit(139));
                }
                let what: &[&[u8]] = &[
                    b"MultiRegistration::loadMovables: could not open mask volume ",
                    mask,
                    b".\n",
                ];
                return Err(fatal(p, codes::NO_FILE, what));
            }
            masks = m;
            if masks.as_ref().is_some_and(|m| m.nframes != all.nframes) {
                complain(
                    p,
                    "ERROR: frame count in mask does not agree with frames in mov!",
                );
                return Err(Stop::Exit(1));
            }
        }
        for f in 0..all.nframes {
            let mut image = one_frame(p, &mut all, f)?;
            if let Some(masks) = &mut masks {
                say(p, &format!("masking source frame {f} ..."));
                let mask = one_frame(p, masks, f)?;
                image = masked(p, image, mask)?;
            }
            say(p, &format!("converting source frame {f} to bspline ..."));
            self.take(p, format!("Frame_{f}").into_bytes(), image)?;
        }
        if masks.is_none() {
            p.error_printf(codes::BAD_PARM, b"MRIfree: null pointer\n");
        }
        Ok(())
    }

    /// `--ixforms` and `--iscalein`.
    fn load_transforms(&mut self, p: &mut Process) -> Result<(), Stop> {
        let o = self.o;
        for (i, name) in o.first.iter().enumerate() {
            if p.transform_file_name_type(name) == lta_type::MORPH_3D_TYPE {
                p.note(&FS_1088, "an error");
                let what = [
                    &name[..],
                    b" is not a linear transform (FreeSurfer reads the morph as one here)",
                ];
                complain(p, &String::from_utf8_lossy(&what.concat()));
                return Err(Stop::Exit(1));
            }
            let Some(mut lta) = p.lta_read_ex(name, &mut FileSystem)? else {
                let reproduce = p.mode().reproduce();
                p.note(
                    &FS_1087,
                    if reproduce {
                        "FreeSurfer's crash"
                    } else {
                        "an error"
                    },
                );
                if reproduce {
                    return Err(Stop::Exit(139));
                }
                let what: &[&[u8]] = &[
                    b"MultiRegistration::loadLTAs could not read transform file ",
                    name,
                    b"\n",
                ];
                return Err(fatal(p, codes::BAD_FILE, what));
            };
            let itself = larmorx_fs_core::strings::file_name_only(name) == b"identity.nofile";
            if let (true, Some(input), Some(one)) =
                (itself, self.inputs.get(i), lta.xforms.first_mut())
            {
                p.copy_vol_geom_from_mri(&input.image, &mut one.src);
                p.copy_vol_geom_from_mri(&input.image, &mut one.dst);
            }
            let valid = lta
                .xforms
                .first()
                .map_or([0, 0], |t| [t.src.valid, t.dst.valid]);
            for (valid, end) in valid.into_iter().zip(["source", "target"]) {
                if valid != 1 {
                    let what: &[&[u8]] = &[
                        b"MultiRegistration::loadLTAs no ",
                        end.as_bytes(),
                        b" geometry, use lta with valid geometry ( ",
                        name,
                        b" )",
                    ];
                    return Err(fatal(p, codes::BAD_FILE, what));
                }
            }
            p.lta_change_type(&mut lta, lta_type::LINEAR_VOX_TO_VOX)?;
            self.maps.push(lta);
        }
        if self.maps.len() < self.inputs.len() {
            let reproduce = p.mode().reproduce();
            p.note(
                &FS_1089,
                if reproduce {
                    "FreeSurfer's crash"
                } else {
                    "an error"
                },
            );
            if reproduce {
                return Err(Stop::Exit(139));
            }
            let what = format!(
                "mri_robust_template: {} transforms for {} frames",
                self.maps.len(),
                self.inputs.len()
            );
            return Err(crate::robust::matrices::end(p, &what));
        }
        for (name, ratio) in o.ratios_in.iter().zip(&mut self.ratios) {
            match crate::input::contents(name) {
                Ok(text) => *ratio = first_number(&text),
                Err(e) => {
                    p.errno = e;
                    let what: &[&[u8]] = &[
                        b"MultiRegistration::loadIntensities no such file ( ",
                        name,
                        b" )",
                    ];
                    return Err(fatal(p, codes::BAD_FILE, what));
                }
            }
        }
        Ok(())
    }

    /// The initial target drawn by the C library's random numbers (§3), from 1.
    fn drawn(&mut self, p: &mut Process) -> Result<i32, Stop> {
        let seed = match self.o.seed {
            // (0 is no seed)
            Some(seed) if seed != 0 => seed,
            _ => self.seed(p)?,
        };
        let mut random = GlibcRandom::new();
        random.seed(seed);
        let target = random.rand() % self.o.moving.len() as i32 + 1;
        if self.o.moving.len() == 1 {
            p.note(&FS_1097, "frame 1");
        }
        say(
            p,
            &format!("Will use TP {target} as random initial target (seed {seed} )."),
        );
        Ok(target)
    }

    /// A seed from the inputs' voxels around their middles.
    fn seed(&mut self, p: &mut Process) -> Result<u32, Stop> {
        let mut sum = 0f64;
        for input in &self.inputs {
            let g = &input.image.geom;
            let n = [g.width, g.height, g.depth];
            let middle = n.map(|n| n / 2);
            for step in 0..20 {
                for axis in 0..3 {
                    for sign in [-1, 1] {
                        let mut at = middle;
                        at[axis] += sign * step;
                        if (0..n[axis]).contains(&at[axis]) {
                            let [x, y, z] = at;
                            let v = p.mri_get_vox_val(&input.image, x, y, z, 0, 0)?;
                            sum += f64::from(v).abs();
                        }
                    }
                }
            }
        }
        if sum == 0.0 {
            say(
                p,
                "WARNING: image seed is zero, are images really empty at center?",
            );
            let reproduce = p.mode().reproduce();
            p.note(
                &FS_1083,
                if reproduce {
                    "the clock's seed"
                } else {
                    "seed 0"
                },
            );
            if reproduce {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
                return Ok(now.map_or(0, |t| t.as_secs() as u32));
            }
            return Ok(0);
        }
        while sum < 10.0 {
            sum *= 10.0;
        }
        if sum >= 4_294_967_296.0 {
            let reproduce = p.mode().reproduce();
            let what = if reproduce {
                "FreeSurfer's"
            } else {
                "the largest"
            };
            p.note(&FS_1082, what);
            // (the processor's conversion by a 64-bit integer)
            return Ok(if reproduce {
                sum as i64 as u32
            } else {
                u32::MAX
            });
        }
        Ok(sum as u32)
    }

    /// The settings of every registration.
    fn settings(&self) -> registration::Options {
        let o = self.o;
        registration::Options {
            shape: o.shape(),
            intensity: o.intensity,
            intensity_only: o.intensity_only,
            double: o.double,
            cost: if self.least {
                Cost::LeastSquares
            } else {
                Cost::Robust
            },
            saturation: o.saturation,
            subsample: if o.subsample > 0 { o.subsample } else { -1 },
            highest: o.highest,
            verbose: i32::from(o.debug),
            centres: !o.intensity_only,
            threads: self.threads,
            ..registration::Options::default()
        }
    }

    /// One registration: `finest` the finest level, `count` the iterations and their tolerance.
    fn register(
        &self,
        p: &mut Process,
        [source, target]: [&Mri; 2],
        known: (Option<&M4>, f64),
        (finest, count): (usize, (i32, f64)),
        said: impl FnOnce(&mut Process),
        wanted: Wanted,
    ) -> Result<(Images, Found, registration::Options), Stop> {
        let o = self.o;
        let mut s = self.settings();
        let mut images = prepare(p, [source, target], !o.floats, None, &s)?;
        if o.search {
            s.saturation = saturation(p, &mut images, known, &s)?;
        }
        said(p);
        let found = if o.whole_only || o.intensity_only {
            single(p, &mut images, known, count, &s, wanted)?
        } else {
            multiresolution(
                p,
                &mut images,
                known,
                (finest, count.0, count.1),
                &s,
                wanted,
            )?
        };
        Ok((images, found, s))
    }

    /// The other inputs registered onto the initial target (§4.2).
    fn first_transforms(&mut self, p: &mut Process, target: usize) -> Result<(), Stop> {
        let o = self.o;
        let n = self.inputs.len();
        say(
            p,
            &format!(
                "\nMultiRegistration::initializing Xforms (init {} , maxres 0 , iterate 5 , epsit 0.01 ) : ",
                target + 1
            ),
        );
        self.told(p)?;
        // (the target takes the first place, the first input the target's)
        let mut order: Vec<usize> = (0..n).collect();
        order.swap(0, target);
        let mut maps = vec![IDENTITY; n];
        let mut sum = [0f64; 4];
        let mut lost = Vec::new();
        for &j in &order[1..] {
            let (a, b) = (j + 1, target + 1);
            say(
                p,
                &format!(
                    "\n[init] ========================= TP {a} to TP {b} =============================="
                ),
            );
            let names = [&self.inputs[j].name[..], &self.inputs[target].name[..]];
            put(
                p,
                &[
                    format!("         Register TP {a} ( ").as_bytes(),
                    names[0],
                    b" )\n",
                ],
            );
            put(
                p,
                &[
                    format!("          to      TP {b} ( ").as_bytes(),
                    names[1],
                    b" )\n\n",
                ],
            );
            let pair = [&self.inputs[j].image, &self.inputs[target].image];
            let count = (0, (5, 0.01));
            let (images, found, _) =
                self.register(p, pair, (None, 1.0), count, |_| {}, Wanted::Transform)?;
            let m = images.result(p, &found.transform);
            // (which FreeSurfer works out again for the centroids, with its line)
            images.result(p, &found.transform);
            let [_, own, moved] = images.centroids(&m);
            if j == order[1] {
                (0..4).for_each(|k| sum[k] += own[k]);
            }
            if o.debug {
                for (name, at) in [("CentroidT", own), ("CentroidSinT", moved)] {
                    let [x, y, z, w] = at.map(short);
                    say(p, &format!("{name} : {x} {y} {z} {w}"));
                }
            }
            (0..4).for_each(|k| sum[k] += moved[k]);
            maps[j] = m;
            self.ratios[j] = found.ratio;
            if !found.converged {
                lost.push((a, b));
            }
        }
        self.centroid = sum.map(|v| v * (1.0 / n as f64));
        if o.debug {
            let [x, y, z, w] = self.centroid.map(short);
            say(p, &format!("Centroid : {x} {y} {z} {w}"));
        }
        for (a, b) in lost {
            say(p, &format!("* WARNING: TP {a} to {b} did not converge !! "));
        }
        let grid = header(p, &self.inputs[target].image)?;
        for (m, input) in maps.iter().zip(&self.inputs) {
            let map = array(p, m, &input.image, &grid)?;
            self.maps.push(map);
        }
        if o.fixed {
            return Ok(());
        }
        self.middle(p, &order, &maps)
    }

    /// Everything moved into the space in the middle of the inputs (§4.2, 6).
    fn middle(&mut self, p: &mut Process, order: &[usize], maps: &[M4]) -> Result<(), Stop> {
        let o = self.o;
        let n = self.inputs.len();
        let target = order[0];
        if o.intensity {
            let all = self.ratios.iter().fold(1.0, |a, b| a * b);
            let mean = functions().pow(all, 1.0 / n as f64);
            self.ratios.iter_mut().for_each(|v| *v /= mean);
        }
        let mut ras = Vec::with_capacity(n);
        let onto = header(p, &self.inputs[target].image)?;
        for (m, input) in maps.iter().zip(&self.inputs) {
            ras.push(mean::of_coordinates(p, m, &input.image, &onto)?);
        }
        let others: Vec<M4> = order[1..].iter().map(|&i| inverse(&ras[i])).collect();
        let affine = o.shape() == Shape::Affine;
        let mean = mean::mean_of(p, &others, affine, o.turn_threshold)?;
        if o.debug {
            let mut turn = mean;
            (0..3).for_each(|k| turn[k][3] = 0.0);
            let [x, y, z] = [0, 1, 2].map(|k: usize| short(mean[k][3]));
            say(p, &format!("meant : {x} {y} {z}"));
            p.put_out(crate::robust::matrices::long(&turn, "meanr").as_bytes());
            say(p, &format!(" Determinant : {}\n", short(det4(&turn))));
            decomposed(p, &turn)?;
        }
        let mut grid = mean::grid(p, &self.inputs)?;
        if !o.centres {
            // (its first voxel is 1: observed, the template lies one voxel further)
            let at = self.centroid;
            let c = mean::placed(p, &mean, &onto, at)?;
            grid.geom.c = c.map(|v| v as f32);
            p.reinit_cache(&mut grid.geom)?;
        }
        for &i in order {
            let text = format!("  computing mean coord of TP {} ( ", i + 1);
            put(p, &[text.as_bytes(), &self.inputs[i].name, b" ) \n"]);
            let mut m = if i == target {
                mean
            } else {
                product(&mean, &ras[i])
            };
            if !affine {
                m = mean::rigid(p, &m, i)?;
            }
            let kind = lta_type::LINEAR_RAS_TO_RAS;
            let mut map = array_of(p, &m, &self.inputs[i].image, &grid, kind)?;
            p.lta_change_type(&mut map, lta_type::LINEAR_VOX_TO_VOX)?;
            if o.debug {
                let name = self.beside(p, &format!("tp{}_to_mcoord", i + 1));
                self.maps[i] = map;
                let mut to = self.moved(p, i, false, None)?;
                p.write_named(&mut to, &[&name[..], b".mgz"].concat())?;
                self.kept(p, i, &name)?;
                continue;
            }
            self.maps[i] = map;
        }
        Ok(())
    }

    /// `--debug` (§6, from the text alone): the settings.
    fn told(&self, p: &mut Process) -> Result<(), Stop> {
        let o = self.o;
        if !o.debug {
            return Ok(());
        }
        say(p, " MultiRegistration Parameters \n");
        let folder = String::from_utf8_lossy(&self.folder(p)).into_owned();
        let flag = |b: bool| u8::from(b).to_string();
        let rows = [
            ("Outdir", folder),
            ("TransOnly", flag(o.translation)),
            ("Rigid", flag(o.shape() == Shape::Rigid)),
            ("Robust", flag(!self.least)),
            if o.search {
                ("Satit", flag(true))
            } else {
                ("Sat", short(o.saturation))
            },
            ("Iscale", flag(o.intensity)),
            ("IscaleOnly", flag(o.intensity_only)),
            ("NoMulti", flag(o.whole_only)),
            ("SubsampleSize", o.subsample.to_string()),
            ("HighIt", o.highest.to_string()),
            ("FixVoxel", flag(false)),
            ("KeepType", flag(!o.floats)),
            ("Average", o.average.to_string()),
            ("DoublePrec", flag(o.double)),
            ("BackupWeights", flag(!o.weights.is_empty())),
            ("SampleType", sample_type::CUBIC_BSPLINE.to_string()),
            ("CRASCenter", flag(o.centres)),
            ("Resthresh", short(o.size_threshold.into())),
            ("Frobnormthresh", short(o.turn_threshold)),
            ("Debug", flag(o.debug)),
        ];
        for (name, value) in rows {
            say(p, &format!(" {:<16}{value}", format!("{name}:")));
        }
        say(p, "");
        Ok(())
    }

    /// The name of a file beside the template.
    fn beside(&self, p: &mut Process, name: &str) -> Vec<u8> {
        if has_folder(&self.o.template) {
            let reproduce = p.mode().reproduce();
            let how = if reproduce {
                "FreeSurfer's shorter name"
            } else {
                "the template's folder"
            };
            p.note(&FS_1098, how);
        }
        let mut whole = self.folder(p);
        whole.extend_from_slice(name.as_bytes());
        whole
    }

    /// An input's transform and factor as the debug output keeps them.
    fn kept(&self, p: &mut Process, i: usize, name: &[u8]) -> Result<(), Stop> {
        let mut map = self.maps[i].clone();
        p.lta_change_type(&mut map, lta_type::LINEAR_RAS_TO_RAS)?;
        p.lta_write_ex(&map, &[name, b".lta"].concat())?;
        if self.o.intensity {
            let file = [name, b"-intensity.txt"].concat();
            if let Ok(mut file) = CFile::open(&file, b"w") {
                file.write_bytes(short(self.ratios[i]).as_bytes());
                let _ = file.close();
            }
        }
        Ok(())
    }

    /// The template from the transforms (§4.5).
    fn template(&mut self, p: &mut Process, nearest: bool) -> Result<Mri, Stop> {
        let o = self.o;
        if o.intensity_only {
            say(p, "creating intitial template (iscale only)");
        } else {
            say(p, "mapping movs and creating initial template...");
            if o.intensity {
                say(p, " allow intensity scaling");
            }
        }
        self.mapped.clear();
        let apart = o.intensity_only && self.apart(p);
        for i in 0..self.inputs.len() {
            let mut to = if o.intensity_only && !apart {
                self.inputs[i].image.clone()
            } else {
                self.moved(p, i, nearest, None)?
            };
            if o.intensity {
                scale(p, &mut to, self.ratios[i], 0.0, self.threads)?;
            }
            self.mapped.push(to);
        }
        let mapped = std::mem::take(&mut self.mapped);
        let to = self.averaged(p, &mapped)?;
        self.mapped = mapped;
        Ok(to)
    }

    /// An input in the space its transform leads to.
    /// `like`: the template whose header the image takes on (else its own).
    fn moved(
        &mut self,
        p: &mut Process,
        i: usize,
        nearest: bool,
        like: Option<&Mri>,
    ) -> Result<Mri, Stop> {
        let threads = self.threads;
        let input = &mut self.inputs[i];
        let map = &mut self.maps[i];
        let mut to = grid_of(p, map, &input.image, like.unwrap_or(&input.image))?;
        if nearest {
            regrid::by_array(
                p,
                &mut input.image,
                Some(&mut to),
                map,
                sample_type::NEAREST,
                threads,
            )?;
        } else if let Some(b) = &input.spline {
            let t = &map.xforms[0];
            let mut ras = t.m_l.clone();
            if map.kind == lta_type::LINEAR_VOX_TO_VOX {
                let out = p.extract_i_to_r(&t.dst)?;
                let into = p.extract_r_to_i(&t.src)?;
                let first = made(p.matrix_multiply(Some(&out), ras.as_ref(), None)?);
                ras = made(p.matrix_multiply(first.as_ref(), into.as_ref(), None)?);
            }
            let c = b.coeff.as_ref().ok_or(Stop::Exit(1))?;
            let by = p.mri_ras_xform_to_voxel_xform(c, Some(&to), ras.as_ref())?;
            spline::moved(p, b, &mut to, by.as_ref(), threads)?;
        }
        p.copy_pulse_parameters(&input.image, &mut to);
        Ok(to)
    }

    /// Whether inputs of which the intensities alone are compared lie on grids of their own, and have to be
    /// brought together (FreeSurfer averages them voxel by voxel, FS-1846).
    fn apart(&self, p: &mut Process) -> bool {
        let first = &self.inputs[0].image.geom;
        let other = self.inputs[1..].iter().any(|i| {
            let mut grids = [VolGeom::default(), VolGeom::default()];
            p.get_vol_geom(first, &mut grids[0]);
            p.get_vol_geom(&i.image.geom, &mut grids[1]);
            p.vg_is_not_equal_thresh(&grids[0], &grids[1], 1e-4) != 0
        });
        if other {
            let how = if p.mode().reproduce() {
                "voxel by voxel"
            } else {
                "the images where they lie"
            };
            p.note(&FS_1846, how);
        }
        other && !p.mode().reproduce()
    }

    /// An average of the inputs in the template's space.
    fn averaged(&self, p: &mut Process, images: &[Mri]) -> Result<Mri, Stop> {
        let o = self.o;
        let to = average::average(p, images, o.average, o.saturation, self.threads)?;
        let g = &to.geom;
        let sizes = shorts(&[g.xsize, g.ysize, g.zsize].map(f64::from), ", ");
        let (w, h, d) = (g.width, g.height, g.depth);
        say(
            p,
            &format!("       -- Template : ({sizes})mm and ({w}, {h}, {d}) voxels."),
        );
        Ok(to)
    }

    /// The mean counts its images on from the average before it.
    fn counted(&self, template: &mut Mri, before: i32) {
        if self.o.average == 0 {
            template.dof += before - self.mapped[0].dof;
        }
    }

    /// What the names of the files beside the template begin with.
    fn folder(&self, p: &mut Process) -> Vec<u8> {
        let name = &self.o.template;
        let Some(end) = last_separator(name) else {
            return b"./".to_vec();
        };
        let whole = name[..=end].to_vec();
        if p.mode().reproduce() {
            return whole[..end.saturating_sub(1)].to_vec();
        }
        whole
    }

    /// The transforms' space is the template's.
    fn onto(&mut self, p: &mut Process, template: &mut Mri) -> Result<(), Stop> {
        let mut name = self.folder(p);
        name.extend_from_slice(b"template-it0.mgz");
        template.geom.fname = name;
        for map in &mut self.maps {
            // (between the coordinates meanwhile: each change of a transform's type rounds it anew)
            p.lta_change_type(map, lta_type::LINEAR_RAS_TO_RAS)?;
            p.lta_modify_src_dst_geom(map, None, Some(template), TOLERANCE)?;
            p.lta_change_type(map, lta_type::LINEAR_VOX_TO_VOX)?;
        }
        Ok(())
    }

    /// The inputs registered onto their template, and the template made again (§4.3).
    fn iterate(&mut self, p: &mut Process) -> Result<Mri, Stop> {
        let o = self.o;
        let n = self.inputs.len();
        let most = if o.iterations == -1 { 6 } else { o.iterations };
        let tolerance = if o.tolerance < 0.0 { 0.03 } else { o.tolerance };
        say(p, "\nComputing first template");
        let without = self.maps.is_empty();
        if without {
            self.by_centres(p)?;
        }
        let mut template = self.template(p, false)?;
        if most == 0 {
            return Ok(template);
        }
        self.onto(p, &mut template)?;
        if o.debug {
            say(p, "debug: saving template-it0.mgz");
            let name = self.beside(p, "template-it0.mgz");
            p.write_named(&mut template, &name)?;
        }
        let wanted = if (o.weights.is_empty() && !o.debug) || o.least_squares {
            Wanted::Transform
        } else {
            Wanted::Weights
        };
        let mut count = 0;
        let mut change = 100.0;
        let rule = "=======================================================";
        let mut coarser = 0;
        // the transforms of the last iteration, as they were found
        let mut exact: Vec<M4> = Vec::new();
        let mut begun = 0;
        while count < most && change > tolerance {
            // (without first transforms the first iteration is made three times on the coarsest of four
            // levels, the second on the two coarsest)
            if coarser == 0 {
                begun += 1;
                coarser = [3, 1].get(begun - 1).copied().unwrap_or(0);
            }
            say(
                p,
                &format!("\n{rule}\n\nWorking on global iteration : {begun}\n\n{rule}"),
            );
            let mut finest = 0;
            if coarser > 0 {
                say(p, &format!("  noxformits = {coarser}"));
                if without {
                    finest = 4 - begun;
                    coarser -= 1;
                } else {
                    coarser = 0;
                }
            }
            if coarser == 0 {
                count += 1;
            }
            let mut distances = Vec::with_capacity(n);
            let mut found_now = Vec::with_capacity(n);
            self.weights.clear();
            for i in 0..n {
                say(p, &format!("\nWorking on TP {}\n", i + 1));
                let known = exact.get(i).copied();
                let known = known.unwrap_or_else(|| matrix_of(&self.maps[i]));
                let pair = [&self.inputs[i].image, &template];
                let way = if o.whole_only || o.intensity_only {
                    "high-res"
                } else {
                    "multi-resolutional"
                };
                let line = format!(" - running {way} registration on TP {}...", i + 1);
                let limits = (finest, (o.pair_iterations, o.pair_tolerance));
                let start = (Some(&known), self.ratios[i]);
                let (images, found, s) =
                    self.register(p, pair, start, limits, |p| say(p, &line), wanted)?;
                let m = images.result(p, &found.transform);
                if !found.converged {
                    say(
                        p,
                        &format!(
                            "   *** WARNING: TP {} to template did not converge ***",
                            i + 1
                        ),
                    );
                }
                self.ratios[i] = found.ratio;
                let image = &self.inputs[i].image;
                let mut old = array(p, &known, image, &template)?;
                let mut new = array(p, &m, image, &template)?;
                p.lta_change_type(&mut old, lta_type::LINEAR_RAS_TO_RAS)?;
                p.lta_change_type(&mut new, lta_type::LINEAR_RAS_TO_RAS)?;
                let ends = [&old, &new].map(matrix_of);
                let distance = apart(p, &ends)?;
                self.maps[i] = new;
                found_now.push(m);
                distances.push(distance);
                say(p, &format!("   tp {} distance: {}", i + 1, short(distance)));
                say(
                    p,
                    &format!(" - mapping tp {} to template (cubic bspline) ...", i + 1),
                );
                let mut to = self.moved(p, i, false, Some(&template))?;
                if o.intensity {
                    let ratio = self.ratios[i];
                    say(
                        p,
                        &format!(
                            " - adjusting intensity of mapped tp {} by {}",
                            i + 1,
                            short(ratio)
                        ),
                    );
                    scale(p, &mut to, ratio, 0.0, self.threads)?;
                }
                if o.debug {
                    let name = format!("tp{}_to_template-it{count}", i + 1);
                    let name = self.beside(p, &name);
                    p.write_named(&mut to, &[&name[..], b".mgz"].concat())?;
                    self.kept(p, i, &name)?;
                    if let Some((w, _)) = &found.weights {
                        let mut w = w.clone();
                        p.write_named(&mut w, &[&name[..], b"-www.mgz"].concat())?;
                        for (m, what) in found.halves.iter().flatten().zip(["movhw", "dsthw"]) {
                            p.put_out(crate::robust::matrices::long(m, what).as_bytes());
                        }
                    }
                    if let Some(mut w) = weights_on_target(p, &found, &s)? {
                        p.write_named(&mut w, &[&name[..], b"-weights.mgz"].concat())?;
                    }
                }
                self.mapped[i] = to;
                if !o.weights.is_empty() {
                    say(p, &format!(" - backup weights tp {} ...", i + 1));
                    match weights_on_target(p, &found, &s)? {
                        Some(w) => self.weights.push(w),
                        None => p.note(&FS_1094, "no weights"),
                    }
                }
                let line = "=====================================================";
                say(p, &format!("\nFinished TP : {}\n\n{line}", i + 1));
            }
            exact = found_now;
            say(p, &format!("\nGlobal Iteration {count} Distances: "));
            let line: String = distances.iter().map(|&d| short(d) + " ").collect();
            say(p, &line);
            change = distances
                .iter()
                .fold(0f64, |a, &b| if b > a { b } else { a });
            say(p, &format!("Maxchange: {}", short(change)));
            say(p, &format!("\nComputing new template {count}"));
            let before = template.dof;
            template = self.averaged(p, &self.mapped)?;
            self.counted(&mut template, before);
            if o.debug {
                let name = self.beside(p, &format!("template-it{count}.mgz"));
                put(p, &[b"debug: writing template to ", &name, b"\n"]);
                p.write_named(&mut template, &name)?;
            }
        }
        say(p, " DONE : computeTemplate ");
        Ok(template)
    }

    /// The first transforms from the inputs' centroids alone.
    fn by_centres(&mut self, p: &mut Process) -> Result<(), Stop> {
        let o = self.o;
        let n = self.inputs.len();
        say(p, " MultiRegistration::initialAverageSet ");
        if o.intensity_only {
            say(p, "    -- averaging without alignment (iscale only)");
            let grid = header(p, &self.inputs[0].image)?;
            for i in 0..n {
                let kind = lta_type::LINEAR_RAS_TO_RAS;
                let map = array_of(p, &IDENTITY, &self.inputs[i].image, &grid, kind)?;
                self.maps.push(map);
            }
            return Ok(());
        }
        say(p, "    -- aligning image centroids (translation)");
        let mut centres = Vec::with_capacity(n);
        let mut mean = [0f64; 3];
        for input in &self.inputs {
            let c = crate::robust::moments::centroid(p, &input.image)?;
            let c = mean::point(p, &IDENTITY, &input.image, c)?;
            (0..3).for_each(|k| mean[k] += c[k]);
            centres.push(c);
        }
        let mut mean = mean.map(|v| v / n as f64);
        let mut grid = header(p, &self.inputs[0].image)?;
        if p.mode().reproduce() {
            // (a place among the voxels is made of one that is among the coordinates already)
            p.note(&FS_1840, "the template far from the heads");
            mean = mean::point(p, &IDENTITY, &grid, mean)?;
        } else {
            p.note(&FS_1840, "the template where the heads are");
        }
        grid.geom.c = mean.map(|v| v as f32);
        p.reinit_cache(&mut grid.geom)?;
        for (i, c) in centres.iter().enumerate() {
            let mut m = IDENTITY;
            (0..3).for_each(|k| m[k][3] = mean[k] - c[k]);
            let kind = lta_type::LINEAR_RAS_TO_RAS;
            let map = array_of(p, &m, &self.inputs[i].image, &grid, kind)?;
            self.maps.push(map);
        }
        Ok(())
    }

    /// The outputs (§5); false where one could not be written.
    fn write(&mut self, p: &mut Process, mut template: Mri) -> Result<bool, Stop> {
        let o = self.o;
        let mut whole = true;
        put(p, &[b"Writing final template: ", &o.template, b"\n"]);
        template.geom.fname = o.template.clone();
        whole &= p.write_named(&mut template, &o.template)? == 0;
        if let Some(name) = &o.conform {
            p.note(&FS_1091, "the template in its own space");
            say(p, "warping movs and creating conform template...");
            for _ in &self.inputs {
                complain(
                    p,
                    " MultiRegistration::averageConformSet not implemented, yet !!!",
                );
            }
            let mut mapped = Vec::new();
            for i in 0..self.inputs.len() {
                let map = &mut self.maps[i];
                let mut to = {
                    let image = &self.inputs[i].image;
                    grid_of(p, map, image, image)?
                };
                let m = &mut self.inputs[i].image;
                regrid::by_array(
                    p,
                    m,
                    Some(&mut to),
                    map,
                    sample_type::TRILINEAR,
                    self.threads,
                )?;
                mapped.push(to);
            }
            let mut to = self.averaged(p, &mapped)?;
            whole &= p.write_named(&mut to, name)? == 0;
        }
        say(p, "Writing final transforms (warps etc.)...");
        for (i, name) in o.transforms.iter().enumerate() {
            if o.voxels
                && let Some(map) = self.maps.get_mut(i)
            {
                // (the array itself is changed; for the coordinates' matrix a copy is)
                p.lta_change_type(map, lta_type::LINEAR_VOX_TO_VOX)?;
            }
            let Some(map) = self.maps.get(i) else {
                break;
            };
            let map = &mut map.clone();
            if let Some(one) = map.xforms.first_mut() {
                one.src.fname.clone_from(&self.inputs[i].name);
                one.dst.fname.clone_from(&o.template);
            }
            let kind = if o.voxels {
                lta_type::LINEAR_VOX_TO_VOX
            } else {
                lta_type::LINEAR_RAS_TO_RAS
            };
            p.lta_change_type(map, kind)?;
            whole &= p.lta_write_ex(map, name)? == 0;
            p.lta_change_type(map, lta_type::LINEAR_VOX_TO_VOX)?;
            let m = matrix_of(map);
            say(
                p,
                &format!(" Determinant( lta[ {i} ]) : {}\n", short(det4(&m))),
            );
            if o.affine {
                decomposed(p, &m)?;
            }
        }
        if o.mapped.len() == 1 && self.mapped.len() > 1 {
            say(p, " Writing single output (4D volume) ...");
            let mut all = self.joined(p)?;
            whole &= p.write_named(&mut all, &o.mapped[0])? == 0;
        } else {
            for (name, m) in o.mapped.iter().zip(&mut self.mapped) {
                whole &= p.write_named(m, name)? == 0;
            }
        }
        for (i, name) in o.moved.iter().enumerate() {
            let mut to = self.inputs[i].image.clone();
            let mut map = self.maps[i].clone();
            p.lta_change_type(&mut map, lta_type::LINEAR_RAS_TO_RAS)?;
            let own = p.extract_i_to_r(&to.geom)?;
            let by = made(p.matrix_multiply(map.xforms[0].m_l.as_ref(), Some(&own), None)?);
            p.mri_set_voxel_to_ras_xform(&mut to, by.as_ref())?;
            if p.write_named(&mut to, name)? != 0 {
                put(p, &[b"ERROR: Can't write ", name, b"\n"]);
                whole = false;
                break;
            }
        }
        for (name, ratio) in o.ratios_out.iter().zip(&self.ratios) {
            match CFile::open(name, b"w") {
                Ok(mut file) => {
                    file.write_bytes(short(*ratio).as_bytes());
                    let _ = file.close();
                }
                Err(e) => {
                    p.errno = e;
                    whole = false;
                }
            }
        }
        if !o.weights.is_empty() && !o.least_squares {
            if self.weights.is_empty() {
                say(p, " No weights constructed, skipping output of weights");
            }
            for (name, w) in o.weights.iter().zip(&mut self.weights) {
                if !o.kept {
                    turned(p, w, self.threads)?;
                }
                whole &= p.write_named(w, name)? == 0;
            }
        }
        Ok(whole)
    }

    /// The mapped inputs as the frames of one volume.
    fn joined(&mut self, p: &mut Process) -> Result<Mri, Stop> {
        let first = &self.mapped[0];
        let g = &first.geom;
        let n = self.mapped.len() as i32;
        let mut all = p.mri_alloc_sequence(g.width, g.height, g.depth, first.kind, n)?;
        let reproduce = p.mode().reproduce();
        p.note(
            &FS_1090,
            if reproduce {
                "a default header"
            } else {
                "the template's header"
            },
        );
        if !reproduce {
            p.mri_copy_header(first, Some(&mut all))?;
        }
        for (f, m) in (0..).zip(&mut self.mapped) {
            p.mri_copy_frame(m, Dst::Given(&mut all), 0, f)?;
        }
        Ok(all)
    }
}

fn made<T>(m: Returned<T>) -> Option<T> {
    match m {
        Returned::New(m) => Some(m),
        _ => None,
    }
}

/// A volume's header alone.
fn header(p: &mut Process, m: &Mri) -> Result<Mri, Stop> {
    made(p.mri_copy_header(m, None)?).ok_or(Stop::Exit(1))
}

/// An image where its mask is above 0. A mask on another grid is laid where its voxels are; FreeSurfer takes it
/// by its voxels' numbers (FS-1844).
fn masked(p: &mut Process, mut m: Mri, mask: Mri) -> Result<Mri, Stop> {
    let (g, own) = (&m.geom, &mask.geom);
    let size = [g.width, g.height, g.depth];
    let same = size == [own.width, own.height, own.depth];
    let mut grids = [VolGeom::default(), VolGeom::default()];
    p.get_vol_geom(&m.geom, &mut grids[0]);
    p.get_vol_geom(&mask.geom, &mut grids[1]);
    let other = p.vg_is_not_equal_thresh(&grids[0], &grids[1], 1e-4) != 0;
    if other {
        let how = if p.mode().reproduce() {
            "by its voxels' numbers"
        } else {
            "where its voxels are"
        };
        p.note(&FS_1844, how);
    }
    if other && !p.mode().reproduce() {
        let mut on = like(p, &mask, types::UCHAR, 1)?;
        on.geom = mask.geom.clone();
        for z in 0..own_size(&mask)[2] {
            for y in 0..own_size(&mask)[1] {
                for x in 0..own_size(&mask)[0] {
                    let v = p.mri_get_vox_val(&mask, x, y, z, 0, 0)?;
                    p.mri_set_vox_val(&mut on, x, y, z, 0, f32::from(u8::from(v > 0.0)), 0)?;
                }
            }
        }
        return match p.mri_mask(&mut m, &mut on, Dst::New, 0, 0.0)? {
            VolOut::New(m) => Ok(m),
            _ => Ok(m),
        };
    }
    let [w, h, d] = own_size(&mask);
    for z in 0..size[2] {
        for y in 0..size[1] {
            for x in 0..size[0] {
                let at = if same {
                    Some([x, y, z])
                } else {
                    // (past its end FreeSurfer reads whatever is there: nothing of the image stays)
                    let at = x + w * (y + h * z);
                    (at < w * h * d).then(|| [at % w, at / w % h, at / w / h])
                };
                let v = match at {
                    Some([x, y, z]) => p.mri_get_vox_val(&mask, x, y, z, 0, 0)?,
                    None => 0.0,
                };
                if v <= 0.0 {
                    p.mri_set_vox_val(&mut m, x, y, z, 0, 0.0, 0)?;
                }
            }
        }
    }
    Ok(m)
}

fn own_size(m: &Mri) -> [i32; 3] {
    [m.geom.width, m.geom.height, m.geom.depth]
}

fn one_frame(p: &mut Process, m: &mut Mri, f: i32) -> Result<Mri, Stop> {
    match p.mri_copy_frame(m, Dst::New, f, 0)? {
        VolOut::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    }
}

/// How far a transform moves the points of a ball of 100 mm from where another puts them, the root of the mean
/// square: of matrices in single precision, their products too.
fn apart(p: &mut Process, [a, b]: &[M4; 2]) -> Result<f64, Stop> {
    let mut d: M4 = std::array::from_fn(|r| {
        std::array::from_fn(|c| f64::from(a[r][c] as f32 - b[r][c] as f32))
    });
    let mut moved = 0f64;
    for row in d.iter_mut().take(3) {
        let by = row[3] as f32;
        moved += f64::from(by * by);
        row[3] = 0.0;
    }
    d[3] = [0.0; 4];
    let across: M4 = std::array::from_fn(|r| std::array::from_fn(|c| d[c][r]));
    let square = p.matrix_multiply(Some(&to_matrix(&across)), Some(&to_matrix(&d)), None)?;
    let turned = made(square).map_or(0.0, |m| {
        let m = of_matrix(&m);
        m[0][0] + m[1][1] + m[2][2]
    });
    Ok((0.2 * 100.0 * 100.0 * turned + moved).sqrt())
}

/// A transform's matrix.
fn matrix_of(lta: &Lta) -> M4 {
    let m = lta.xforms.first().and_then(|t| t.m_l.as_ref());
    m.map_or(IDENTITY, of_matrix)
}

/// A transform between two images as FreeSurfer's array, between their voxels or their coordinates
/// (`kind`).
fn array_of(p: &mut Process, m: &M4, from: &Mri, to: &Mri, kind: i32) -> Result<Lta, Stop> {
    let mut lta = p.lta_alloc(1, Some(from))?;
    lta.kind = kind;
    if let Some(one) = lta.xforms.first_mut() {
        one.m_l = Some(to_matrix(m));
        one.kind = kind;
        p.copy_vol_geom_from_mri(from, &mut one.src);
        p.copy_vol_geom_from_mri(to, &mut one.dst);
    }
    Ok(lta)
}

fn array(p: &mut Process, m: &M4, from: &Mri, to: &Mri) -> Result<Lta, Stop> {
    array_of(p, m, from, to, lta_type::LINEAR_VOX_TO_VOX)
}

/// An empty volume of an image's type on the grid that a transform leads to.
fn grid_of(p: &mut Process, map: &Lta, image: &Mri, like: &Mri) -> Result<Mri, Stop> {
    let g = map.xforms[0].dst.clone();
    let mut to = p.mri_alloc_sequence(g.width, g.height, g.depth, image.kind, image.nframes)?;
    p.mri_copy_header(like, Some(&mut to))?;
    p.use_vol_geom(&g, &mut to)?;
    Ok(to)
}
