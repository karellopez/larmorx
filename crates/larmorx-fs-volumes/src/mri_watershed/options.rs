// SPDX-License-Identifier: Apache-2.0
//! The command line of `mri_watershed` (`specs/mri_watershed.md` §1). An option acts where it stands: it says what it
//! does, reads its files, and ends the program where it cannot.

use larmorx_core::cscan::sscanf_f64;
use larmorx_core::defects::{FS_1652, FS_1654, FS_1655, FS_1659};
use larmorx_fs_atlas::gca::Atlas;
use larmorx_fs_core::clib::{atof, atoi};
use larmorx_fs_core::files::file_exists;
use larmorx_fs_core::io::transform::Transform;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};

use super::{CRASHED, HELP, error, masks};
use crate::input::Reader;
use crate::text::doubles;

/// The most volumes of `-mask`, and seeds of `-s`.
const MASKS: usize = 50;
const SEEDS: usize = 30;

/// How the surface follows the skull (`-less`, `-more`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hold {
    Less,
    #[default]
    Usual,
    More,
}

/// How far the strip goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Template {
    /// `-wat`: the watershed only.
    None,
    #[default]
    Whole,
    /// `-wat+temp`: the first fit only.
    First,
    /// `-first_temp`: the second fit a plain smoothing.
    Smoothed,
}

pub struct Options {
    pub t1: bool,
    pub no_t1: bool,
    pub surface_ras: bool,
    /// Whether the input had to be conformed first (no option).
    pub conformed: bool,
    pub hold: Hold,
    pub copy: bool,
    pub template: Template,
    pub masks: Vec<[Vec<u8>; 2]>,
    pub exclude: Vec<Mri>,
    pub usage: Option<Vec<u8>>,
    pub labels: bool,
    pub drawn: bool,
    /// The surfaces to write, and their files' name.
    pub brain_surface: bool,
    pub surfaces: bool,
    pub shrunk: Option<f32>,
    pub name: Option<Vec<u8>>,
    pub dark: i32,
    /// `-atlas`: the shape turned onto the template and pulled to it.
    pub shape: bool,
    pub manual: Option<[i32; 3]>,
    pub threshold: Option<f64>,
    pub keep: Option<[Vec<u8>; 3]>,
    pub analysis: bool,
    pub seeds: Vec<[i32; 3]>,
    pub centre: Option<[i32; 3]>,
    pub radius: Option<i32>,
    pub basin_prior: Option<f32>,
    pub weight: Option<f32>,
    pub height: u8,
    pub share: i32,
    pub atlas: Option<(Atlas, Transform)>,
    /// What an atlas is used for besides: its regions' own values, its seeds, the template's weighting.
    pub regions: bool,
    pub atlas_seeds: bool,
    pub weighted: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            t1: false,
            no_t1: false,
            surface_ras: false,
            conformed: false,
            hold: Hold::Usual,
            copy: false,
            template: Template::Whole,
            masks: Vec::new(),
            exclude: Vec::new(),
            usage: None,
            labels: false,
            drawn: false,
            brain_surface: false,
            surfaces: false,
            shrunk: None,
            name: None,
            dark: 10,
            shape: false,
            manual: None,
            threshold: None,
            keep: None,
            analysis: true,
            seeds: Vec::new(),
            centre: None,
            radius: None,
            basin_prior: None,
            weight: None,
            height: 25,
            share: 100,
            atlas: None,
            regions: true,
            atlas_seeds: true,
            weighted: true,
        }
    }
}

fn mode(p: &mut Process, what: &str) {
    p.put_out(format!("Mode:          {what}\n").as_bytes());
}

fn help(p: &mut Process, status: i32) -> Stop {
    p.put_out(HELP);
    Stop::Exit(status)
}

/// The options, and the two files' names.
pub fn parse<'a>(p: &mut Process, args: &'a [Vec<u8>]) -> Result<(Options, [&'a [u8]; 2]), Stop> {
    let mut o = Options::default();
    let mut at = 0;
    while at < args.len() && args[at].first() == Some(&b'-') {
        at += 1 + option(p, &mut o, &args[at..])?;
    }
    let [.., input, output] = &args[at.min(args.len())..] else {
        return Err(help(p, 1));
    };
    p.put_out(b"\n*********************************************************\n");
    let names = [
        &b"The input file is "[..],
        input,
        b"\nThe output file is ",
        output,
        b"\n",
    ];
    p.put_out(&names.concat());
    Ok((o, [input, output]))
}

/// How many arguments an option needs from itself on, and what FreeSurfer says where there are fewer.
const COUNTED: &[(u8, usize, &str)] = &[
    (
        b'S',
        6,
        "\n-s option needs 3 seed points, input, output argument\n",
    ),
    (
        b'C',
        6,
        "\n-c option needs 3 coordinate of the brain center, input, and output argument\n",
    ),
    (b'B', 3, "\n-b option needs the value of the parameter \n"),
    (
        b'W',
        4,
        "\n-w option needs the value of the parameter pre-weight\n",
    ),
    (b'R', 4, "\n-r needs radius, input, and output argument.\n"),
    (
        b'H',
        4,
        "\n-h needs preflooding height, input, and output argument.\n",
    ),
    (
        b'T',
        4,
        "\n-t needs threshold, input, and output argument.\n",
    ),
];

/// One option: how many arguments after it are its values.
fn option(p: &mut Process, o: &mut Options, args: &[Vec<u8>]) -> Result<usize, Stop> {
    let word = &args[0];
    let name = &word[1..];
    if let [letter] = name {
        let letter = letter.to_ascii_uppercase();
        if letter == b'N' {
            o.analysis = false;
            mode(p, "No watershed analyze");
            return Ok(0);
        }
        if let Some((_, least, short)) = COUNTED.iter().find(|c| c.0 == letter) {
            return counted(p, o, letter, args, args.len() + 1 < *least + 1, short);
        }
        return Err(unknown(p, word));
    }
    // the values, where FreeSurfer goes on without them: `(null)`
    let shown = |k: usize| args.get(k).cloned().unwrap_or(b"(null)".to_vec());
    match name {
        b"-help" | b"-usage" => return Err(help(p, 0)),
        b"brain_atlas" => {
            mode(
                p,
                "Use the information of atlas (default parms, --help for details)",
            );
            // (the atlas is read before the transform's name is looked at)
            let [name] = values(p, &args[..args.len().min(2)])?;
            let atlas = crate::atlas::read(p, name);
            let Some(atlas) = atlas else {
                return Err(error(p, "Cannot read the atlas\n"));
            };
            let [_, transform] = values(p, args)?;
            let Some(transform) = p.transform_read(transform)? else {
                return Err(error(p, "Cannot read the transform\n"));
            };
            o.atlas = Some((atlas, transform));
            return Ok(2);
        }
        b"more" => {
            o.hold = Hold::More;
            p.put_out(b"Mode:          surface expanded");
        }
        b"less" => {
            o.hold = Hold::Less;
            mode(p, "surface shrunk");
        }
        b"debug_voxel" => {
            let [x, y, z] = values(p, args)?.map(atoi);
            p.put_out(format!("debugging voxel ({x}, {y}, {z})\n").as_bytes());
            return Ok(3);
        }
        b"T1" => {
            o.t1 = true;
            mode(p, "T1 normalized volume");
        }
        b"noT1" => {
            o.no_t1 = true;
            mode(p, "no T1-segment-analysis is done");
        }
        b"useSRAS" => {
            o.surface_ras = true;
            mode(p, "use surfaceRAS to save surface vertex positions");
        }
        b"copy" => {
            o.copy = true;
            p.put_out(b"Simply copying input to output\n");
        }
        b"wat+temp" => {
            o.template = Template::First;
            mode(p, "watershed algorithm + first template smoothing");
        }
        b"first_temp" => {
            o.template = Template::Smoothed;
            mode(
                p,
                "watershed algorithm + first template smoothing + local matching",
            );
        }
        b"wat" => {
            o.template = Template::None;
            mode(p, "Watershed algorithm only");
        }
        b"mask" => {
            let [from, to] = values(p, args)?.map(<[u8]>::to_vec);
            if o.masks.len() >= MASKS {
                let reproduce = p.mode().reproduce();
                p.note(
                    &FS_1655,
                    if reproduce {
                        "FreeSurfer's crash"
                    } else {
                        "an error"
                    },
                );
                if reproduce {
                    return Err(CRASHED);
                }
                p.put_err(b"mri_watershed: too many mask volumes specified (max=50)\n");
                return Err(Stop::Exit(1));
            }
            let head = b"Mode:          masking volume ";
            let middle = b" with brain mask and writing it to ";
            p.put_out(&[&head[..], &from, middle, &to, b"...\n"].concat());
            o.masks.push([from, to]);
            return Ok(2);
        }
        b"xmask" => {
            let [name] = values(p, args)?;
            p.put_out(&[b"Reading ", name, b"\n"].concat());
            let read = Reader::default().read_named(p, name)?;
            o.exclude.push(read.ok_or(Stop::Exit(1))?);
            return Ok(1);
        }
        b"sa-xmask" => {
            let [_, _] = values(p, args)?;
            return Err(masks::alone(p, args)?);
        }
        b"rusage" => {
            o.usage = Some(shown(1));
            return Ok(1);
        }
        b"LABEL" => {
            o.labels = true;
            o.surfaces = true;
            o.name.get_or_insert(b"./".to_vec());
            mode(p, "Writing out tissue label into output volume");
            let blanks = " ".repeat(23);
            for what in [
                "Assumption : no bias field and FGM",
                "0 -> exterior",
                "1 -> scalp",
                "2 -> skull",
                "3 -> csf",
                "4 -> gray",
                "5 -> white",
                "6 -> fat tissue",
            ] {
                p.put_out(format!("{blanks}{what}\n").as_bytes());
            }
        }
        b"surf_debug" => {
            o.drawn = true;
            mode(p, "Writing out surfaces into output volume");
        }
        b"brainsurf" => {
            mode(p, "Saving brain surface");
            (o.brain_surface, o.name) = (true, Some(shown(1)));
            return Ok(1);
        }
        b"surf" => {
            mode(p, "Saving out BEM surfaces");
            (o.surfaces, o.name) = (true, Some(shown(1)));
            return Ok(1);
        }
        b"shk_br_surf" => {
            let [by] = values(p, args)?;
            mode(p, "Saving shrank brain surface");
            (o.shrunk, o.name) = (Some(atof(by) as f32), Some(shown(2)));
            return Ok(2);
        }
        b"dark" => {
            let [n] = values(p, args)?;
            o.dark = atoi(n);
            mode(
                p,
                &format!(
                    "moving to closest darkest points during {} iterations",
                    o.dark
                ),
            );
            return Ok(1);
        }
        b"no_ta" | b"no_seedpt" | b"no_wta" => {
            let (what, on) = match name {
                b"no_ta" => ("no (Template deformation region params)", &mut o.regions),
                b"no_seedpt" => ("no (Seed points with atlas (2 in cbm))", &mut o.atlas_seeds),
                _ => ("preweight in template deformation", &mut o.weighted),
            };
            *on = p.mode().reproduce();
            p.note(&FS_1659, if *on { "no effect" } else { "turned off" });
            mode(p, what);
        }
        b"atlas" => {
            o.shape = true;
            mode(p, "Atlas analysis");
        }
        b"man" => {
            let given = values::<3>(p, args)?.map(atoi);
            o.manual = Some(given);
            mode(p, "Modification of the local parameters");
            return Ok(3);
        }
        b"xthresh" => {
            let [t] = values(p, args)?;
            let t = sscanf_f64(t).or(o.threshold).unwrap_or(0.0);
            o.threshold = Some(t);
            p.put_out(&doubles(
                "Removing voxels above threshold of %g from final mask\n",
                &[t],
            ));
            return Ok(1);
        }
        b"keep" => {
            let names = [1, 2, 3].map(shown);
            for name in &names[..2] {
                if !file_exists(name) {
                    let tail = b" does not exist or is not readable\n";
                    p.put_out(&[b"ERROR: volume ", &name[..], tail].concat());
                    return Err(Stop::Exit(1));
                }
            }
            p.put_out(
                &[
                    b"Keeping brain edits ",
                    &names[0][..],
                    b" ",
                    &names[1],
                    b"\n",
                ]
                .concat(),
            );
            o.keep = Some(names);
            return Ok(3);
        }
        _ => return Err(unknown(p, word)),
    }
    Ok(0)
}

fn unknown(p: &mut Process, word: &[u8]) -> Stop {
    p.put_out(&[b"Mode:          unknown option ", word, b"\n"].concat());
    help(p, 1)
}

/// The options of one letter with values.
fn counted(
    p: &mut Process,
    o: &mut Options,
    letter: u8,
    args: &[Vec<u8>],
    few: bool,
    short: &str,
) -> Result<usize, Stop> {
    let number = |k: usize| args.get(k).map_or(0, |w| atoi(w));
    match letter {
        b'C' => mode(p, "Brain Center manually specified"),
        b'R' => mode(p, "Brain Radius manually specified"),
        b'H' => mode(p, "Preflooding height manually specified"),
        b'S' if o.seeds.len() >= SEEDS => return Err(error(p, "\ntoo many seed points\n")),
        _ => {}
    }
    if few {
        return Err(error(p, short));
    }
    match letter {
        b'S' => {
            let seed = [1, 2, 3].map(number);
            for (axis, v) in "ijk".chars().zip(seed) {
                if v < 0 {
                    let text = format!("\nseed value '{axis}' out of range 0-255 \n");
                    return Err(error(p, &text));
                }
            }
            o.seeds.push(seed);
            return Ok(3);
        }
        b'C' => {
            o.centre = Some([1, 2, 3].map(number));
            return Ok(3);
        }
        b'B' => {
            let v = atof(&args[1]);
            o.basin_prior = Some(v as f32);
            p.put_out(&doubles(
                "Mode:          Basin Prior  %f\n",
                &[f64::from(v as f32)],
            ));
        }
        b'W' => {
            if o.weight.is_some_and(|w| w != 0.0) {
                return Err(error(p, "Double definition of the preweight\n"));
            }
            let v = atof(&args[1]);
            o.weight = Some(v as f32);
            p.put_out(&doubles(
                "Mode:          Pre-Weight %f \n",
                &[f64::from(v as f32)],
            ));
        }
        b'R' => o.radius = Some(number(1)),
        b'H' => o.height = number(1) as u8,
        _ => {
            o.share = number(1);
            mode(p, &format!("Threshold changed to {}", o.share));
        }
    }
    Ok(1)
}

/// An option's values, or the end of the program where FreeSurfer reads past its arguments (FS-1654).
fn values<'a, const N: usize>(p: &mut Process, args: &'a [Vec<u8>]) -> Result<[&'a [u8]; N], Stop> {
    if let Some(values) = args.get(1..=N) {
        return Ok(std::array::from_fn(|k| values[k].as_slice()));
    }
    if p.mode().reproduce() {
        p.note(&FS_1654, "FreeSurfer's crash");
        return Err(CRASHED);
    }
    p.note(&FS_1654, "an error");
    let text = format!(
        "mri_watershed: option {} needs {N} value{}\n",
        String::from_utf8_lossy(&args[0]),
        if N == 1 { "" } else { "s" }
    );
    p.put_err(text.as_bytes());
    Err(help(p, 1))
}

/// The seeds of `-s` lie in the volume (FS-1652).
pub fn seeds_inside(p: &mut Process, o: &Options, size: [i32; 3]) -> Result<(), Stop> {
    if o.seeds.iter().all(|s| (0..3).all(|k| s[k] < size[k])) {
        return Ok(());
    }
    p.note(&FS_1652, "an error in both modes");
    Err(error(p, "seed point outside the volume\n"))
}
