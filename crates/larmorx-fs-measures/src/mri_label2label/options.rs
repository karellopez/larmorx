// SPDX-License-Identifier: Apache-2.0
//! The command line (`specs/mri_label2label.md` §1).

use larmorx_core::cscan::{sscanf_f32, sscanf_f64, sscanf_i32};
use larmorx_fs_core::clib::atoi;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::{Process, Stop};

use super::{HELP, PROGRAM, USAGE, alone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Method {
    Surface,
    Volume,
}

/// A source mask (§3.4a).
#[derive(Clone, Debug)]
pub(crate) struct Mask {
    pub file: Vec<u8>,
    pub threshold: f32,
    pub format: Option<Vec<u8>>,
}

#[derive(Clone, Debug)]
pub(crate) struct Options {
    pub source_label: Option<Vec<u8>>,
    pub target_label: Option<Vec<u8>>,
    pub source: Option<Vec<u8>>,
    pub target: Option<Vec<u8>>,
    pub folder: Option<Vec<u8>>,
    pub method: Option<Method>,
    pub hemisphere: Option<Vec<u8>>,
    pub source_hemisphere: Option<Vec<u8>>,
    pub target_hemisphere: Option<Vec<u8>>,
    pub target_surface: Vec<u8>,
    pub registration: Vec<u8>,
    pub source_registration: Option<Vec<u8>>,
    pub target_registration: Option<Vec<u8>>,
    pub source_registration_file: Option<Vec<u8>>,
    pub target_registration_file: Option<Vec<u8>>,
    pub source_order: i32,
    pub target_order: i32,
    pub hash: bool,
    pub resolution: f32,
    pub reverse: bool,
    pub paths: bool,
    pub absolute: Option<f32>,
    pub fraction: Option<f32>,
    /// The number each projection option gave last, for the lines of the setup.
    pub projections: [f32; 2],
    pub dilate: i32,
    pub erode: i32,
    pub open: i32,
    pub close: i32,
    pub ring: i32,
    pub invert_source: bool,
    pub invert_target: bool,
    pub out_mask: Option<Vec<u8>>,
    pub out_statistic: bool,
    pub sample: Option<Vec<u8>>,
    /// `--paint`: the largest distance and the surface.
    pub paint: Option<(f64, Vec<u8>)>,
    pub nearest: Option<Vec<u8>>,
    pub transform: Option<Vec<u8>>,
    pub register: Option<Vec<u8>>,
    pub invert_transform: bool,
    pub scanner: bool,
    pub to_scanner: Option<VolGeom>,
    pub to_tkregister: Option<VolGeom>,
    pub direct: Option<[Vec<u8>; 2]>,
    pub mask: Option<Mask>,
    pub mask_sign: Vec<u8>,
    pub mask_frame: i32,
    pub debug: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            source_label: None,
            target_label: None,
            source: None,
            target: None,
            folder: None,
            method: None,
            hemisphere: None,
            source_hemisphere: None,
            target_hemisphere: None,
            target_surface: b"white".to_vec(),
            registration: b"sphere.reg".to_vec(),
            source_registration: None,
            target_registration: None,
            source_registration_file: None,
            target_registration_file: None,
            source_order: -1,
            target_order: -1,
            hash: true,
            resolution: 16.0,
            reverse: true,
            paths: false,
            absolute: None,
            fraction: None,
            projections: [0.0; 2],
            dilate: 0,
            erode: 0,
            open: 0,
            close: 0,
            ring: 0,
            invert_source: false,
            invert_target: false,
            out_mask: None,
            out_statistic: false,
            sample: None,
            paint: None,
            nearest: None,
            transform: None,
            register: None,
            invert_transform: false,
            scanner: false,
            to_scanner: None,
            to_tkregister: None,
            direct: None,
            mask: None,
            mask_sign: b"abs".to_vec(),
            mask_frame: 0,
            debug: false,
        }
    }
}

/// What the command line asks for.
pub(crate) enum Asked {
    /// A label mapped.
    Mapping(Box<Options>),
    /// A stand-alone option's end.
    Done(i32),
}

/// C's `sscanf` of one number into a variable: unchanged when there is none.
fn scan(word: &[u8], v: &mut f32) {
    *v = sscanf_f32(word).unwrap_or(*v);
}

fn scan_whole(word: &[u8], v: &mut i32) {
    *v = sscanf_i32(word).unwrap_or(*v);
}

/// The volume whose header `--to-scanner` and `--to-tkr` take.
fn header(p: &mut Process, name: &[u8]) -> Result<VolGeom, Stop> {
    let m = p.mri_read_header(name, ftype::UNKNOWN)?;
    m.map(|m| m.geom).ok_or(Stop::Exit(1))
}

pub(crate) fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Asked, Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first() {
        if o.debug {
            p.put_out(format!("{} ", rest.len()).as_bytes());
            p.put_out(&[&arg[..], b"\n"].concat());
        }
        rest = after;
        // these are known in any case of letters
        let lower = arg.to_ascii_lowercase();
        let either = matches!(
            &lower[..],
            b"--help"
                | b"--version"
                | b"--debug"
                | b"--hash"
                | b"--nohash"
                | b"--norevmap"
                | b"--revmap"
                | b"--usepathfiles"
        );
        let name = if either { &lower[..] } else { &arg[..] };
        // an option's `n` values; `said` in the message
        let mut take = |p: &mut Process, n: usize, said: usize| -> Result<Vec<Vec<u8>>, Stop> {
            if rest.len() < n {
                let s = if said == 1 { "argument" } else { "arguments" };
                p.put_err(
                    &[
                        b"ERROR: ",
                        &arg[..],
                        format!(" flag needs {said} {s}\n").as_bytes(),
                    ]
                    .concat(),
                );
                return Err(Stop::Exit(255));
            }
            let (v, more) = rest.split_at(n);
            rest = more;
            Ok(v.to_vec())
        };
        let mut one = |p: &mut Process| take(p, 1, 1).map(|v| v[0].clone());
        match name {
            b"--help" => {
                p.put_out(USAGE);
                p.put_out(HELP);
                return Err(Stop::Exit(1));
            }
            b"--version" => {
                let line = Process::version_line(PROGRAM);
                p.put_err(&[&line[..], b"\n"].concat());
                return Err(Stop::Exit(1));
            }
            b"--debug" => o.debug = true,
            b"--hash" => o.hash = true,
            b"--nohash" => o.hash = false,
            b"--norevmap" => o.reverse = false,
            b"--revmap" => o.reverse = true,
            b"--usepathfiles" => o.paths = true,
            b"--srclabel" => o.source_label = Some(one(p)?),
            b"--trglabel" => o.target_label = Some(one(p)?),
            b"--srcsubject" => o.source = Some(one(p)?),
            b"--trgsubject" => o.target = Some(one(p)?),
            b"--s" => {
                let v = one(p)?;
                o.source = Some(v.clone());
                o.target = Some(v);
            }
            b"--sd" => o.folder = Some(one(p)?),
            b"--regmethod" => {
                o.method = Some(match &one(p)?[..] {
                    b"surface" | b"surf" => Method::Surface,
                    b"volume" | b"vol" => Method::Volume,
                    _ => {
                        p.put_err(b"ERROR: regmethod must be surface or volume\n");
                        return Err(Stop::Exit(1));
                    }
                });
            }
            b"--hemi" => o.hemisphere = Some(one(p)?),
            b"--srchemi" => o.source_hemisphere = Some(one(p)?),
            b"--trghemi" => o.target_hemisphere = Some(one(p)?),
            b"--trgsurface" | b"--trgsurf" => o.target_surface = one(p)?,
            b"--surfreg" => o.registration = one(p)?,
            b"--srcsurfreg" => o.source_registration = Some(one(p)?),
            b"--trgsurfreg" => o.target_registration = Some(one(p)?),
            b"--srcsurfreg-file" => o.source_registration_file = Some(one(p)?),
            b"--trgsurfreg-file" => o.target_registration_file = Some(one(p)?),
            b"--srcicoorder" => scan_whole(&one(p)?, &mut o.source_order),
            b"--trgicoorder" => scan_whole(&one(p)?, &mut o.target_order),
            b"--hashres" => scan(&one(p)?, &mut o.resolution),
            b"--projabs" => {
                scan(&one(p)?, &mut o.projections[0]);
                o.absolute = Some(o.projections[0]);
            }
            b"--projfrac" => {
                scan(&one(p)?, &mut o.projections[1]);
                o.fraction = Some(o.projections[1]);
            }
            b"--dilate" => o.dilate = atoi(&one(p)?),
            b"--erode" => o.erode = atoi(&one(p)?),
            b"--open" => o.open = atoi(&one(p)?),
            b"--close" => o.close = atoi(&one(p)?),
            b"--ring" => o.ring = atoi(&one(p)?),
            b"--src-invert" => o.invert_source = true,
            b"--trg-invert" => o.invert_target = true,
            b"--outmask" => {
                o.out_mask = Some(one(p)?);
                o.out_statistic = false;
            }
            b"--outstat" => {
                o.out_mask = Some(one(p)?);
                o.out_statistic = true;
            }
            b"--sample" => o.sample = Some(one(p)?),
            b"--paint" => {
                let v = take(p, 2, 2)?;
                let most = sscanf_f64(&v[0]).unwrap_or(o.paint.as_ref().map_or(2.0, |v| v.0));
                o.paint = Some((most, v[1].clone()));
                o.method = Some(Method::Surface);
                o.reverse = false;
            }
            b"--dminmin" => o.nearest = Some(one(p)?),
            b"--xfm" => o.transform = Some(one(p)?),
            b"--reg" => {
                o.register = Some(one(p)?);
                o.method = Some(Method::Volume);
            }
            b"--xfm-invert" => o.invert_transform = true,
            b"--scanner" => o.scanner = true,
            b"--to-scanner" => {
                let v = one(p)?;
                o.to_scanner = Some(header(p, &v)?);
            }
            b"--to-tkr" => {
                let v = one(p)?;
                o.to_tkregister = Some(header(p, &v)?);
            }
            b"--direct" => {
                let v = take(p, 2, 1)?;
                o.direct = Some([v[0].clone(), v[1].clone()]);
            }
            b"--srcmask" => {
                let v = take(p, 2, 2)?;
                let mut threshold = o.mask.as_ref().map_or(0.0, |m| m.threshold);
                scan(&v[1], &mut threshold);
                let format = rest.first().filter(|w| !w.starts_with(b"--")).cloned();
                if format.is_some() {
                    rest = &rest[1..];
                }
                o.mask = Some(Mask {
                    file: v[0].clone(),
                    threshold,
                    format,
                });
            }
            b"--srcmasksign" => {
                let v = one(p)?;
                if !matches!(&v[..], b"abs" | b"pos" | b"neg") {
                    p.put_out(
                        &[
                            b"ERROR: srcmasksign = ",
                            &v[..],
                            b", must be either abs, pos, or neg\n",
                        ]
                        .concat(),
                    );
                    return Err(Stop::Exit(1));
                }
                o.mask_sign = v;
            }
            b"--srcmaskframe" => scan_whole(&one(p)?, &mut o.mask_frame),
            b"--Gdiag_no" => {
                p.gdiag_no = atoi(&one(p)?);
                let t = format!("Gdiag_no set to {}\n", p.gdiag_no);
                p.put_out(t.as_bytes());
            }
            b"--surf-label2mask" => return alone::label_to_mask(p, rest).map(Asked::Done),
            b"--label-cortex" => return alone::label_cortex(p, rest).map(Asked::Done),
            b"--baryfill" => {
                let v = take(p, 4, 4)?;
                return alone::fill_faces(p, &v).map(Asked::Done);
            }
            b"--annot-fill-holes" => {
                let v = take(p, 3, 3)?;
                return alone::fill_holes(p, &v).map(Asked::Done);
            }
            _ => {
                p.put_err(&[b"ERROR: Option ", &arg[..], b" unknown\n"].concat());
                if arg.len() >= 2 && arg[0] == b'-' && arg[1] != b'-' {
                    p.put_err(&[b"       Did you really mean -", &arg[..], b" ?\n"].concat());
                }
                return Err(Stop::Exit(255));
            }
        }
    }
    check(p, &mut o)?;
    Ok(Asked::Mapping(Box::new(o)))
}

/// §1.1: what does not go together.
fn check(p: &mut Process, o: &mut Options) -> Result<(), Stop> {
    let refuse = |p: &mut Process, t: &str| {
        p.put_err(format!("ERROR: {t}\n").as_bytes());
        Err(Stop::Exit(1))
    };
    let say = |p: &mut Process, t: &str| {
        p.put_out(format!("ERROR: {t}\n").as_bytes());
        Err(Stop::Exit(1))
    };
    let is = |s: &Option<Vec<u8>>, name: &[u8]| s.as_deref() == Some(name);
    if o.source.is_none() {
        return refuse(p, "no source subject specified");
    }
    if o.source_label.is_none() && o.direct.is_none() {
        return refuse(p, "A source label path must be supplied");
    }
    if o.target.is_none() {
        return refuse(p, "no target subject specified");
    }
    if o.target_label.is_none() && o.direct.is_none() {
        return refuse(p, "A target label path must be supplied");
    }
    let Some(method) = o.method else {
        return refuse(p, "Must specify a registration method");
    };
    if method == Method::Surface {
        match (&o.source_hemisphere, &o.target_hemisphere, &o.hemisphere) {
            (None, None, None) => return refuse(p, "no hemisphere specified"),
            (Some(_), None, None) | (None, Some(_), None) => {
                return refuse(
                    p,
                    "must specify either --hemi or both --srchemi and --trghemi",
                );
            }
            _ => {}
        }
        for h in [&mut o.source_hemisphere, &mut o.target_hemisphere] {
            if h.is_none() {
                h.clone_from(&o.hemisphere);
            }
        }
    } else {
        if is(&o.source, b"ico") || is(&o.target, b"ico") {
            return refuse(p, "cannot use volume registration method with subject ico");
        }
        if o.hemisphere.is_some() {
            return refuse(p, "cannot specify hemisphere with vol reg method");
        }
        if o.out_mask.is_some() {
            return say(p, "cannot specify outmask with vol reg method");
        }
        if o.invert_source {
            return say(p, "cannot specify src-invert with vol reg method");
        }
        if o.invert_target {
            return say(p, "cannot specify trg-invert with vol reg method");
        }
    }
    if is(&o.source, b"ico") && o.source_order < 0 {
        return refuse(p, "must specify src ico order with srcsubject=ico");
    }
    if is(&o.target, b"ico") && o.target_order < 0 {
        return refuse(p, "must specify trg ico order with trgsubject=ico");
    }
    if method == Method::Surface && (is(&o.source, b"talairach") || is(&o.target, b"talairach")) {
        return refuse(p, "cannot use talairach with surface mapping");
    }
    if o.absolute.is_some() && o.fraction.is_some() {
        return refuse(p, "cannot use absolute and fractional projection");
    }
    if (o.absolute.is_some() || o.fraction.is_some()) && method != Method::Surface {
        return refuse(
            p,
            "must use surface regmethod with absolute or fractional projection",
        );
    }
    if o.transform.is_some() && o.register.is_some() {
        return say(p, "cannot --xfm and --reg");
    }
    Ok(())
}
