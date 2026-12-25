// SPDX-License-Identifier: Apache-2.0
//! The command lines of the `surface` family (`larmorx surface <tool> ...`): larmorx's own methods on
//! cortical surfaces. They copy no program's arguments.

use std::io::Write;
use std::path::PathBuf;

use larmorx_core::cli::{Overrides, omp_num_threads};

use crate::energy::Price;
use crate::lesion::{self, Mask};
use crate::register::{AMBIGUOUS, Input, Options, Registration, register};
use crate::standard::{self, Hemisphere, NAMES, ToFetch};
use crate::surface::{Surface, change, is_freesurfer_map, read_map};

/// The tools on the command line.
pub const TOOLS: &[&str] = &["register"];

/// Exit status of a wrong command line.
const USAGE: u8 = 2;

const HELP: &str = "Usage: larmorx surface register --sphere FILE --map FILE --reference fsLR --out FILE
       larmorx surface register --sphere FILE --map FILE --reference-sphere FILE
                                --reference-map FILE --out FILE [options]

Lays a person's cortex, drawn on a sphere, over a standard one until the folds of both agree:
larmorx's own method, used where fMRIPrep runs MSM. Files are GIFTI or FreeSurfer's own.

  --sphere FILE            the person's sphere before any registration
  --map FILE               a map on it, the sulcal depth first; once more for each further map
  --reference NAME         the standard by its name: fsLR, the one of fMRIPrep's CIFTI files, with the
                           sulcal depth as its map (9 MB, fetched once by larmorx's Python package)
  --reference-sphere FILE  another standard's sphere
  --reference-map FILE     the same map of the standard, one for each --map, in the same order
  --out FILE               the person's sphere, moved onto the standard's (radius 100; GIFTI)

Options:
  --distortion NAME        moderate (default): the folds agree better than with FreeSurfer's
                           registration, at about half its distortion; gentle: about the distortion of
                           MSM with fMRIPrep's settings
  --hemisphere L|R         which half --reference is for, when the sphere's file does not say it
  --invert                 turn the sign of the person's maps: FreeSurfer's sulcal depth and curvature
                           grow into the sulci, fsLR's average maps onto the gyri. With --reference
                           FreeSurfer's own file (lh.sulc) is turned without being asked
  --lesion FILE            a mask of a lesion on the person's image (NIfTI, not 0 in the lesion): the
                           cortex it touches says nothing about the place of the folds. It needs
  --white FILE, --pial FILE  the person's white and pial surfaces of this half: FreeSurfer's own
                           files, or GIFTI in the image's (scanner) coordinates
  --lesion-margin MM       how far around it, along the cortex, nothing counts either (default 0)
  --weight FILE            how much each of the person's vertices counts, 0 to 1, in place of
                           --lesion or times it
  --importance A[,B...]    how much each map counts (default 1 each)
  --no-rotation            the spheres lie on each other already: no search for the best turn
  --prices SHAPE,AREA,STEEP  the distortion's prices themselves, in place of --distortion
                           (moderate is 0.5,0.5,2; gentle 0.45,0.8,50)
  --finest N               the finest mesh the movement is found on: 3 (642 points) to 7 (163,842);
                           default 6 (40,962)
  --strict                 write no file and end with status 1 where a warning would be given
  -h, --help               print this help

larmorx's own options go before the family: larmorx --n-threads 4 surface register ...
";

/// Runs tool `tool` with `args` (the arguments after the tool name). `None` if there is no such
/// tool.
pub fn run(tool: &str, args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> Option<u8> {
    run_given(tool, args, &Overrides::default(), out, err)
}

/// [`run`] with larmorx's own options; the thread count wins over `OMP_NUM_THREADS`.
pub fn run_given(
    tool: &str,
    args: &[String],
    given: &Overrides,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Option<u8> {
    if tool != "register" {
        return None;
    }
    let threads =
        given.n_threads_or(|| omp_num_threads(std::env::var("OMP_NUM_THREADS").ok().as_deref()));
    let (code, written) = match parse(args) {
        _ if args.is_empty() => (USAGE, err.write_all(HELP.as_bytes())),
        Ok(None) => (0, out.write_all(HELP.as_bytes())),
        Err(message) => (
            USAGE,
            writeln!(
                err,
                "error: {message}\n\nRun 'larmorx surface register --help' for usage."
            ),
        ),
        Ok(Some(request)) => match work(&request, threads) {
            Ok((text, warning)) => (
                0,
                err.write_all(warning.as_bytes())
                    .and_then(|()| out.write_all(text.as_bytes())),
            ),
            Err(e) => (1, writeln!(err, "error: {e}")),
        },
    };
    Some(if written.is_ok() { code } else { 1 })
}

/// A command line.
#[derive(Clone, Debug, Default, PartialEq)]
struct Request {
    sphere: PathBuf,
    maps: Vec<PathBuf>,
    reference: Option<String>,
    hemisphere: Option<Hemisphere>,
    reference_sphere: PathBuf,
    reference_maps: Vec<PathBuf>,
    out: PathBuf,
    options: Options,
    invert: bool,
    weight: Option<PathBuf>,
    /// The lesion's mask, the white and the pial surface.
    lesion: Option<[PathBuf; 3]>,
    margin: f64,
    strict: bool,
}

/// What `--finest` takes.
pub const FINEST: std::ops::RangeInclusive<usize> = 3..=7;

/// The prices of a named amount of distortion.
pub fn distortion(name: &str) -> Option<Options> {
    match name {
        "moderate" => Some(Options::default()),
        "gentle" => Some(Options::gentle()),
        _ => None,
    }
}

fn numbers(name: &str, text: &str) -> Result<Vec<f64>, String> {
    text.split(',')
        .map(|v| match v.trim().parse::<f64>() {
            Ok(v) if v.is_finite() && v >= 0.0 => Ok(v),
            _ => Err(format!("{name} takes numbers of 0 or more, not '{v}'")),
        })
        .collect()
}

/// `args` read; `None` when they ask for the help.
fn parse(args: &[String]) -> Result<Option<Request>, String> {
    let mut r = Request::default();
    let mut named = None;
    let mut prices = None;
    let mut finest = None;
    let mut lesion: [Option<PathBuf>; 3] = [None, None, None];
    let mut seen: Vec<&str> = Vec::new();
    let mut i = 0;
    while let Some(arg) = args.get(i) {
        let (name, inline) = match arg.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n, Some(v)),
            _ => (arg.as_str(), None),
        };
        i += 1;
        match name {
            "-h" | "--help" => return Ok(None),
            "--invert" | "--no-rotation" | "--strict" => {
                if inline.is_some() {
                    return Err(format!("{name} takes no value"));
                }
                match name {
                    "--invert" => r.invert = true,
                    "--strict" => r.strict = true,
                    _ => r.options.rotation = None,
                }
                continue;
            }
            "--sphere" | "--map" | "--reference" | "--hemisphere" | "--reference-sphere"
            | "--reference-map" | "--out" | "--distortion" | "--weight" | "--importance"
            | "--prices" | "--finest" | "--lesion" | "--white" | "--pial" | "--lesion-margin" => {}
            _ if name.starts_with('-') => return Err(format!("unknown option {name}")),
            _ => return Err(format!("'{arg}' belongs to no option")),
        }
        if !matches!(name, "--map" | "--reference-map") && seen.contains(&name) {
            return Err(format!("{name} is given twice"));
        }
        seen.push(name);
        let value = match inline {
            Some(v) => v,
            None => {
                i += 1;
                args.get(i - 1)
                    .ok_or_else(|| format!("{name} needs a value"))?
            }
        };
        match name {
            "--sphere" => r.sphere = value.into(),
            "--map" => r.maps.push(value.into()),
            "--reference" => {
                if !NAMES.contains(&value) {
                    return Err(format!(
                        "{name} must be {}, not '{value}'",
                        NAMES.join(", ")
                    ));
                }
                r.reference = Some(value.to_owned());
            }
            "--hemisphere" => {
                let half = Hemisphere::from_word(value);
                r.hemisphere =
                    Some(half.ok_or_else(|| format!("{name} is L or R, not '{value}'"))?);
            }
            "--reference-sphere" => r.reference_sphere = value.into(),
            "--reference-map" => r.reference_maps.push(value.into()),
            "--out" => r.out = value.into(),
            "--weight" => r.weight = Some(value.into()),
            "--lesion" => lesion[0] = Some(value.into()),
            "--white" => lesion[1] = Some(value.into()),
            "--pial" => lesion[2] = Some(value.into()),
            "--lesion-margin" => {
                let [margin] = numbers(name, value)?[..] else {
                    return Err(format!("{name} takes one number of mm"));
                };
                r.margin = margin;
            }
            "--importance" => r.options.importance = numbers(name, value)?,
            "--distortion" => {
                let o = distortion(value)
                    .ok_or_else(|| format!("{name} must be moderate or gentle, not '{value}'"))?;
                named = Some(o.stages);
            }
            "--finest" => {
                let level = value.parse().ok().filter(|v| FINEST.contains(v));
                finest = Some(level.ok_or_else(|| {
                    format!("{name} is a whole number from 3 to 7, not '{value}'")
                })?);
            }
            _ => {
                let [shape, area, steep] = numbers(name, value)?[..] else {
                    return Err(format!("{name} takes three numbers: SHAPE,AREA,STEEP"));
                };
                prices = Some(Price { shape, area, steep });
            }
        }
    }
    let files = ["--reference-sphere", "--reference-map"];
    if r.reference.is_some() {
        if let Some(name) = files.iter().find(|n| seen.contains(*n)) {
            return Err(format!("--reference and {name} exclude each other"));
        }
    } else if !files.iter().any(|n| seen.contains(n)) {
        return Err(
            "--reference (or --reference-sphere and --reference-map) is missing".to_owned(),
        );
    }
    for name in ["--sphere", "--map", "--out", files[0], files[1]] {
        let named = r.reference.is_some() && files.contains(&name);
        if !named && !seen.contains(&name) {
            return Err(format!("{name} is missing"));
        }
    }
    r.lesion = match lesion {
        [Some(mask), Some(white), Some(pial)] => Some([mask, white, pial]),
        [None, None, None] if !seen.contains(&"--lesion-margin") => None,
        _ => return Err("--lesion, --white and --pial belong together".to_owned()),
    };
    if r.reference.is_some() && r.maps.len() > 1 {
        return Err("--reference has one map, the sulcal depth: give one --map".to_owned());
    }
    if r.reference.is_none() && r.maps.len() != r.reference_maps.len() {
        return Err(format!(
            "{} --map and {} --reference-map: each map needs its own",
            r.maps.len(),
            r.reference_maps.len()
        ));
    }
    if r.options.importance.len() > r.maps.len() {
        return Err("--importance names more maps than there are".to_owned());
    }
    match (named, prices) {
        (Some(_), Some(_)) => return Err("--distortion and --prices exclude each other".to_owned()),
        (Some(stages), None) => r.options.stages = stages,
        (None, Some(p)) => r.options.stages.iter_mut().for_each(|s| s.price = p),
        (None, None) => {}
    }
    if let Some(level) = finest {
        r.options.finest(level);
    }
    Ok(Some(r))
}

/// Which half of the brain a named standard is taken for: what the user says and what the sphere's
/// file says.
pub fn half(
    given: Option<Hemisphere>,
    said: Option<Hemisphere>,
) -> Result<Hemisphere, crate::Error> {
    match (given, said) {
        (Some(a), Some(b)) if a != b => Err(crate::Error::Input(format!(
            "the person's sphere says it is {}, not {}",
            b.structure(),
            a.structure()
        ))),
        (a, b) => a.or(b).ok_or_else(|| {
            crate::Error::Input(
                "the person's sphere does not say which half of the brain it is: give it \
                 (--hemisphere, hemisphere=)"
                    .to_owned(),
            )
        }),
    }
}

/// The files that the command line `args` (after the tool's name) needs and does not find in
/// larmorx's data cache: the folder and the files.
pub fn to_fetch(args: &[String]) -> Option<(PathBuf, Vec<ToFetch>)> {
    parse(args).ok()??.reference?;
    let folder = standard::folder(&|n| std::env::var_os(n))?;
    let files = standard::missing(&folder);
    (!files.is_empty()).then_some((folder, files))
}

/// The registration of a command line: what it prints and what it warns of.
fn work(r: &Request, threads: usize) -> Result<(String, String), crate::Error> {
    let person = Surface::read(&r.sphere)?;
    let maps = |paths: &[PathBuf], sign: f64| {
        let map = |p: &PathBuf| -> Result<Vec<f64>, crate::Error> {
            Ok(read_map(p)?.into_iter().map(|v| v * sign).collect())
        };
        paths.iter().map(map).collect::<Result<Vec<_>, _>>()
    };
    let itself = r.reference.is_some() && r.maps.iter().all(|m| is_freesurfer_map(m));
    let own = maps(&r.maps, if r.invert || itself { -1.0 } else { 1.0 })?;
    let (reference, theirs) = match &r.reference {
        Some(name) => {
            let half = half(r.hemisphere, Hemisphere::of(&person))?;
            let folder = standard::folder(&|n| std::env::var_os(n));
            let (sphere, map) = standard::read(name, half, folder.as_deref())?;
            (sphere, vec![map])
        }
        None => (
            Surface::read(&r.reference_sphere)?,
            maps(&r.reference_maps, 1.0)?,
        ),
    };
    let mut weight = r.weight.as_ref().map(|p| read_map(p)).transpose()?;
    let mut hidden = String::new();
    if let Some([mask, white, pial]) = &r.lesion {
        let (white, pial) = (Surface::read_anatomy(white)?, Surface::read_anatomy(pial)?);
        let known = lesion::weight(&Mask::read(mask)?, &white, &pial, r.margin)?;
        if known.len() != person.points.len() {
            return Err(crate::Error::Input(format!(
                "the white surface has {} vertices, the person's sphere {}",
                known.len(),
                person.points.len()
            )));
        }
        let count = known.iter().filter(|&&v| v == 0.0).count();
        hidden = format!(
            "left out for the lesion:        {count} of {} vertices\n",
            known.len()
        );
        weight = Some(match weight {
            Some(w) => w.iter().zip(&known).map(|(a, b)| a * b).collect(),
            None => known,
        });
    }
    let options = Options {
        n_threads: threads,
        ..r.options.clone()
    };
    let mut done = register(
        &Input {
            sphere: &person,
            maps: own.iter().map(|m| &m[..]).collect(),
            weight: weight.as_deref(),
            measure: None,
        },
        &Input {
            sphere: &reference,
            maps: theirs.iter().map(|m| &m[..]).collect(),
            weight: None,
            measure: None,
        },
        &options,
    )?;
    if done.sphere.structure.is_empty() {
        done.sphere.structure.clone_from(&reference.structure);
    }
    let warnings = warnings(&done);
    if r.strict && !warnings.is_empty() {
        return Err(crate::Error::Input(format!(
            "no file is written (--strict):\n{}",
            warnings.trim_end()
        )));
    }
    done.sphere.write_sphere(&r.out)?;
    let turned =
        "sign of the map:                turned (FreeSurfer's sulcal depth grows into the sulci)\n";
    let turned = if itself { turned } else { "" };
    let text = format!("{turned}{hidden}{}", summary(&person, &done));
    Ok((text, warnings))
}

/// What a registration did, in words.
fn summary(person: &Surface, done: &Registration) -> String {
    let c = change(&person.points, &done.sphere.points, &person.faces);
    let list = |v: &[f64]| {
        let v: Vec<String> = v.iter().map(|v| format!("{v:.3}")).collect();
        v.join(", ")
    };
    let agree = done
        .reports
        .last()
        .map_or_else(String::new, |r| list(&r.after.correlations));
    let u = done.untangled;
    let mut text = String::new();
    if done.rotated.is_finite() {
        text += &format!("agreement after the best turn:  {:.3}\n", done.rotated);
    }
    if let Some(a) = done.ambiguity {
        text += &format!(
            "ambiguity of the place:         {a:.2} (0: nothing else comes close; 1: another place \
             fits as well)\n"
        );
    }
    text += &format!(
        "agreement after the movement:   {agree} (the maps' correlation)\n\
         area changed:                   {:.3} on average, 95 % of the surface below {:.3} \
         (1: doubled or halved)\n\
         shape changed:                  {:.3} on average, 95 % of the surface below {:.3} \
         (1: one side twice the other)\n\
         triangles turned over:          {} (found {}, vertices laid out anew {})\n",
        c.area_mean, c.area_95, c.shape_mean, c.shape_95, u.left, u.found, u.moved,
    );
    text
}

/// What the user should look at, one line each.
pub fn warnings(done: &Registration) -> String {
    let mut text = String::new();
    if let Some((given, turned)) = done.opposite {
        text += &format!(
            "warning: the person's first map fits the reference's better with its sign turned \
             ({turned:.2} against {given:.2} on a coarse mesh). FreeSurfer's sulcal depth grows \
             into the sulci, fsLR's average map onto the gyri: turn the sign (--invert, \
             invert=True)\n"
        );
    } else if let Some(a) = done.ambiguity
        && a > AMBIGUOUS
    {
        text += &format!(
            "warning: the person's maps find no clear place on the reference's: the best one \
             fits hardly better than another elsewhere on the sphere (ambiguity {a:.2}; below 0.71 \
             in every head measured that was laid rightly, above 0.8 where the map or the half of \
             the brain was the wrong one). Look at the result\n"
        );
    }
    if done.untangled.left > 0 {
        text += &format!(
            "warning: {} triangles stay turned over: the person's sphere has places that no \
             drawing on a sphere shows without folds (handles, a surface whose topology was not \
             corrected). Look at the surface\n",
            done.untangled.left
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icosphere::Icosphere;
    use crate::vec3::V3;

    fn call(args: &[&str]) -> (u8, String, String) {
        let args: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
        let given = Overrides {
            n_threads: Some(2),
            ..Overrides::default()
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run_given("register", &args, &given, &mut out, &mut err).unwrap();
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn the_help_and_the_wrong_command_lines() {
        let (code, out, err) = call(&["--help"]);
        assert!(code == 0 && out.starts_with("Usage: larmorx surface register") && err.is_empty());
        let (code, out, nothing) = call(&[]);
        assert!(code == 2 && out.is_empty() && nothing == HELP);
        let full = [
            "--sphere",
            "a",
            "--map",
            "b",
            "--reference-sphere",
            "c",
            "--reference-map",
            "d",
            "--out",
            "e",
        ];
        let with = |more: &[&str]| {
            let (code, out, err) = call(&[&full[..], more].concat());
            assert!(code == 2 && out.is_empty(), "{more:?}");
            err.lines().next().unwrap().to_owned()
        };
        assert_eq!(
            call(&full[..8]).2.lines().next(),
            Some("error: --out is missing")
        );
        assert_eq!(with(&["--sphere", "x"]), "error: --sphere is given twice");
        assert_eq!(
            with(&["--reference", "fsLR"]),
            "error: --reference and --reference-sphere exclude each other"
        );
        let named = |more: &[&str]| {
            let (code, _, err) = call(&[&full[..4], more].concat());
            (code, err.lines().next().unwrap().to_owned())
        };
        let usage = |text: &str| (2, text.to_owned());
        assert_eq!(
            named(&["--out", "e"]),
            usage("error: --reference (or --reference-sphere and --reference-map) is missing")
        );
        assert_eq!(
            named(&["--out", "e", "--reference-sphere", "s"]),
            usage("error: --reference-map is missing")
        );
        assert_eq!(
            named(&["--out", "e", "--reference", "fsaverage"]),
            usage("error: --reference must be fsLR, not 'fsaverage'")
        );
        assert_eq!(
            named(&["--reference", "fsLR"]),
            usage("error: --out is missing")
        );
        assert_eq!(
            named(&["--out", "e", "--reference", "fsLR", "--map", "f"]),
            usage("error: --reference has one map, the sulcal depth: give one --map")
        );
        assert_eq!(
            named(&["--out", "e", "--reference", "fsLR", "--hemisphere", "both"]),
            usage("error: --hemisphere is L or R, not 'both'")
        );
        assert_eq!(
            with(&["--map=x"]),
            "error: 2 --map and 1 --reference-map: each map needs its own"
        );
        assert_eq!(with(&["--weight"]), "error: --weight needs a value");
        let together = "error: --lesion, --white and --pial belong together";
        assert_eq!(with(&["--lesion", "l", "--white", "w"]), together);
        assert_eq!(with(&["--lesion-margin", "3"]), together);
        assert_eq!(
            with(&["--lesion-margin", "3,4"]),
            "error: --lesion-margin takes one number of mm"
        );
        assert_eq!(with(&["--invert=1"]), "error: --invert takes no value");
        assert_eq!(with(&["--strict=1"]), "error: --strict takes no value");
        assert_eq!(with(&["--speed", "3"]), "error: unknown option --speed");
        assert_eq!(with(&["f"]), "error: 'f' belongs to no option");
        assert_eq!(
            with(&["--distortion", "none"]),
            "error: --distortion must be moderate or gentle, not 'none'"
        );
        assert_eq!(
            with(&["--prices", "1,2"]),
            "error: --prices takes three numbers: SHAPE,AREA,STEEP"
        );
        assert_eq!(
            with(&["--prices", "1,-2,0"]),
            "error: --prices takes numbers of 0 or more, not '-2'"
        );
        assert_eq!(
            with(&["--prices", "1,2,0", "--distortion", "gentle"]),
            "error: --distortion and --prices exclude each other"
        );
        assert_eq!(
            with(&["--importance", "1,2"]),
            "error: --importance names more maps than there are"
        );
        // a file that is not there: no usage error
        let (code, _, err) = call(&full);
        assert_eq!((code, err.as_str()), (1, "error: a: no such file\n"));
        assert!(run("bet", &[], &mut Vec::new(), &mut Vec::new()).is_none());
    }

    /// A person whose map is wrong in one place: the mask of that place, given as a file, brings the
    /// rest back where the sound map lies.
    #[test]
    fn a_lesions_mask_hides_what_is_wrong() {
        use larmorx_core::{Affine, DataType, ndarray::ArrayD};
        use larmorx_io::nifti::{self, WriteOptions};
        let ico = Icosphere::new(5);
        let folder = tempfile::tempdir().unwrap();
        let path = |name: &str| folder.path().join(name).to_str().unwrap().to_owned();
        let ball = |r: f64| Surface {
            points: ico.points.iter().map(|p| p.map(|v| r * v)).collect(),
            faces: ico.levels[5].faces.clone(),
            structure: "CortexLeft".to_owned(),
        };
        for (name, r) in [("sphere", 100.0), ("white", 60.0), ("pial", 63.0)] {
            let file = path(&format!("{name}.surf.gii"));
            ball(r).write_sphere(file.as_ref()).unwrap();
        }
        let hills = |[x, y, z]: V3| {
            let a = 4.0 * x * x * x - 3.0 * x;
            let b = 8.0 * y * y * y * y - 8.0 * y * y + 1.0;
            let c = 16.0 * z * z * z * z * z - 20.0 * z * z * z + 5.0 * z;
            a * b + 0.7 * b * c + 0.5 * c * a + x * y - 0.6 * z
        };
        // the lesion: all voxels of 3 mm above z = 45 mm, where the map runs upside down
        let write = |name: &str, f: &dyn Fn(V3) -> f64| {
            let values: Vec<f64> = ico.points.iter().map(|&p| f(p)).collect();
            crate::surface::write_map(path(name).as_ref(), &values).unwrap();
        };
        write("sound.shape.gii", &hills);
        write("ill.shape.gii", &|p| {
            if p[2] > 0.75 {
                -3.0 * hills(p)
            } else {
                hills(p)
            }
        });
        let mask = ArrayD::from_shape_fn(vec![45, 45, 45], |i| {
            u8::from(3.0 * i[2] as f64 - 66.0 > 45.0)
        });
        let affine = Affine::from_zooms([3.0; 3], [-66.0; 3]);
        let header = nifti::header_for_image(None, None, &[45; 3], DataType::U8, &affine).unwrap();
        let options = WriteOptions::default();
        nifti::write(path("mask.nii.gz"), &header, mask.view(), &options).unwrap();
        let run = |more: &[&str]| {
            let (s, m, n) = (
                path("sphere.surf.gii"),
                path("ill.shape.gii"),
                path("sound.shape.gii"),
            );
            let o = path("o.surf.gii");
            let args = ["--sphere", &s, "--map", &m, "--reference-sphere", &s];
            let rest = ["--reference-map", &n, "--out", &o, "--finest", "4"];
            let (code, out, err) = call(&[&args[..], &rest, more].concat());
            // (with the wrong place in, the maps find no clear place: a warning)
            assert!(code == 0 && (more.is_empty() || err.is_empty()), "{err}");
            let moved = Surface::read(o.as_ref()).unwrap();
            let away = ico.points.iter().zip(&moved.points);
            let away = away.filter(|(p, _)| p[2] < 0.7).map(|(p, q)| {
                (0..3)
                    .map(|k| (100.0 * p[k] - q[k]) * (100.0 * p[k] - q[k]))
                    .sum::<f64>()
                    .sqrt()
            });
            (away.fold(0.0, f64::max), out)
        };
        let (white, pial, mask) = (
            path("white.surf.gii"),
            path("pial.surf.gii"),
            path("mask.nii.gz"),
        );
        let hole = ["--lesion", &mask, "--white", &white, "--pial", &pial];
        let (with, out) = run(&hole);
        let (without, _) = run(&[]);
        assert!(with < 0.5 && without > 5.0, "{with} {without}");
        assert!(out.starts_with("left out for the lesion:        "), "{out}");
        // (a surface of another mesh)
        let small = Surface {
            points: ico.points[..ico.levels[4].vertices].to_vec(),
            faces: ico.levels[4].faces.clone(),
            structure: String::new(),
        };
        small.write_sphere(path("small.surf.gii").as_ref()).unwrap();
        let (s, m) = (path("sphere.surf.gii"), path("ill.shape.gii"));
        let (small, o) = (path("small.surf.gii"), path("p.surf.gii"));
        let args = ["--sphere", &s, "--map", &m, "--reference-sphere", &s];
        let more = ["--reference-map", &m, "--out", &o, "--lesion", &mask];
        let odd = ["--white", &small, "--pial", &small, "--lesion-margin", "0"];
        let (code, _, err) = call(&[&args[..], &more, &odd].concat());
        assert!(code == 1 && err.starts_with("error: "), "{err}");
    }

    #[test]
    fn a_registration_from_files_and_a_wrong_sign() {
        let ico = Icosphere::new(4);
        let sphere = Surface {
            points: ico.points.iter().map(|p| p.map(|v| 100.0 * v)).collect(),
            faces: ico.levels[4].faces.clone(),
            structure: "CortexRight".to_owned(),
        };
        let folder = tempfile::tempdir().unwrap();
        let path = |name: &str| folder.path().join(name).to_str().unwrap().to_owned();
        sphere.write_sphere(path("s.surf.gii").as_ref()).unwrap();
        // a map written as the positions of a file whose first array is read as a map: one value a
        // vertex is what a shape file holds
        let write = |name: &str, f: &dyn Fn(V3) -> f64| {
            crate::surface::write_map(
                path(name).as_ref(),
                &ico.points.iter().map(|&p| f(p)).collect::<Vec<_>>(),
            )
            .unwrap();
        };
        // (its hills are steeper than its valleys: no turn makes one of the other)
        let bumps = |[x, y, z]: V3| {
            let b = x * y + 2.0 * z * z * x - y + 0.5 * z * y * y + z * z * z;
            b + 0.8 * b * b
        };
        write("m.shape.gii", &bumps);
        write("n.shape.gii", &|p| -bumps(p));
        let run = |map: &str, more: &[&str]| {
            let (s, m, n, o) = (
                path("s.surf.gii"),
                path(map),
                path("m.shape.gii"),
                path("o.surf.gii"),
            );
            let args = [
                "--sphere",
                &s,
                "--map",
                &m,
                "--reference-sphere",
                &s,
                "--reference-map",
                &n,
                "--out",
                &o,
            ];
            call(&[&args[..], &["--finest", "4"], more].concat())
        };
        let (code, out, err) = run("m.shape.gii", &["--distortion", "gentle", "--strict"]);
        assert_eq!((code, err.as_str()), (0, ""));
        assert!(
            out.contains("triangles turned over:          0 (found 0, vertices"),
            "{out}"
        );
        assert!(
            out.starts_with("agreement after the best turn:  1.000\n"),
            "{out}"
        );
        let moved = Surface::read(path("o.surf.gii").as_ref()).unwrap();
        assert_eq!(moved.structure, "CortexRight");
        for (a, b) in moved.points.iter().zip(&sphere.points) {
            assert!((0..3).all(|k| (a[k] - b[k]).abs() < 0.05));
        }
        let (code, _, err) = run("n.shape.gii", &[]);
        assert!(
            code == 0 && err.starts_with("warning: the person's first map fits"),
            "{err}"
        );
        assert_eq!(err.lines().count(), 1, "{err}");
        // --strict: the same line, no file, status 1
        let file = folder.path().join("o.surf.gii");
        std::fs::remove_file(&file).unwrap();
        let (code, none, strict) = run("n.shape.gii", &["--strict"]);
        assert!(code == 1 && none.is_empty() && strict.ends_with(&err));
        assert!(strict.starts_with("error: no file is written (--strict):\nwarning: "));
        assert!(!file.exists());
        // a named standard needs to know the half of the brain, and says when it hears two
        assert!(half(None, None).is_err());
        assert_eq!(
            half(None, Some(Hemisphere::Left)).unwrap(),
            Hemisphere::Left
        );
        let (s, m, o) = (path("s.surf.gii"), path("m.shape.gii"), path("o.surf.gii"));
        let args = [
            "--sphere",
            &s,
            "--map",
            &m,
            "--reference",
            "fsLR",
            "--out",
            &o,
        ];
        let (code, _, err) = call(&[&args[..], &["--hemisphere", "L"]].concat());
        assert_eq!(
            (code, err.as_str()),
            (
                1,
                "error: the person's sphere says it is CortexRight, not CortexLeft\n"
            )
        );
        // a map that is no map of this standard
        let mut z = 5u64;
        let odd: Vec<f64> = (0..ico.points.len())
            .map(|_| {
                z = z
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                (z >> 40) as f64
            })
            .collect();
        crate::surface::write_map(path("x.shape.gii").as_ref(), &odd).unwrap();
        let (code, _, err) = run("x.shape.gii", &[]);
        assert!(
            code == 0 && err.starts_with("warning: the person's maps find no clear place"),
            "{err}"
        );
        let (code, turned, err) = run("n.shape.gii", &["--invert", "--distortion=gentle"]);
        assert_eq!((code, err.as_str(), turned), (0, "", out));
    }
}
