// SPDX-License-Identifier: Apache-2.0
//! `-histo-norm` (`specs/mri_ca_label.md` §5.19): the atlas's intensities scaled by the histograms of the
//! subjects whose images are most like the input, out of those FreeSurfer ships (`label_scales.dat`).

use larmorx_core::defects::{FS_1354, FS_1355};
use larmorx_fs_core::Process;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::process::codes;
use rayon::prelude::*;

use crate::em::cli::f;
use crate::em::intensity;
use crate::em::program::{End, fatal, line};
use crate::gca::Atlas;
use crate::mgh::Place;
use crate::names::label_name;
use crate::renorm::{self, Scales, densities, linear_fit};

const FILE: &str = "label_scales.dat";
const BINS: usize = 256;
/// The labels the file of intensities lists.
const LABELS: usize = 5308;

/// A subject of the file.
struct Subject {
    name: String,
    kind: i32,
    whole: Vec<f32>,
    /// One histogram a label, in the file's order.
    labels: Vec<Vec<f32>>,
}

struct File {
    kinds: usize,
    labels: Vec<i32>,
    subjects: Vec<Subject>,
}

/// What stands after `=` in `<name> = <value>`.
fn value<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let rest = line.trim_start().strip_prefix(name)?;
    let rest = rest.trim_start().strip_prefix('=')?;
    rest.split_whitespace().next()
}

fn parse(text: &str) -> Option<File> {
    let mut lines = text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let count = |l: Option<&str>, name: &str| -> Option<usize> { value(l?, name)?.parse().ok() };
    let subjects = count(lines.next(), "nsubjects")?;
    let kinds = count(lines.next(), "ntypes")?;
    let labels = count(lines.next(), "nlabels")?;
    let numbers = |l: Option<&str>| -> Option<Vec<f32>> {
        l?.split_whitespace().map(|v| v.parse().ok()).collect()
    };
    let list: Vec<i32> = numbers(lines.next())?.iter().map(|&v| v as i32).collect();
    let histogram = |lines: &mut dyn Iterator<Item = &str>| -> Option<Vec<f32>> {
        let mut h = numbers(lines.next())?;
        h.resize(BINS, 0.0);
        Some(h)
    };
    let mut out = File {
        kinds,
        labels: list.into_iter().take(labels).collect(),
        subjects: Vec::with_capacity(subjects),
    };
    for _ in 0..subjects {
        let head = lines.next()?;
        let name = value(head, "subject")?.to_owned();
        let kind = value(&head[head.find("type")?..], "type")?.parse().ok()?;
        let whole = histogram(&mut lines)?;
        let mut of = Vec::with_capacity(labels);
        for _ in 0..labels {
            lines.next().filter(|l| value(l, "label").is_some())?;
            let mut h = histogram(&mut lines)?;
            densities(&mut h);
            of.push(h);
        }
        out.subjects.push(Subject {
            name,
            kind,
            whole,
            labels: of,
        });
    }
    Some(out)
}

/// The atlas scaled by the subjects of the acquisition most like `input`'s; `base`: what the scales' file is
/// named after.
pub fn normalize(
    p: &mut Process,
    atlas: &mut Atlas,
    input: &Mri,
    priors: &[f32],
    (base, place): (&[u8], &Place),
) -> Result<(), End> {
    let shipped = p.env.get("FREESURFER_HOME").map(|home| {
        let mut name = home.to_vec();
        name.extend_from_slice(b"/average/");
        name.extend_from_slice(FILE.as_bytes());
        name
    });
    let names = [Some(FILE.as_bytes().to_vec()), shipped];
    let mut text = None;
    let mut missing = (Vec::new(), 2);
    for name in names.into_iter().flatten() {
        match std::fs::read(place.path(&name)) {
            Ok(b) => {
                text = Some(String::from_utf8_lossy(&b).into_owned());
                break;
            }
            Err(e) => missing = (name, e.raw_os_error().unwrap_or(2)),
        }
    }
    if text.is_none() {
        p.errno = missing.1;
        let text = [b"lhRead: could not open file ", missing.0.as_slice()].concat();
        return Err(fatal(p, codes::NO_FILE, &text));
    }
    let Some(file) = text.as_deref().and_then(parse) else {
        p.errno = 0;
        let text = format!("-histo-norm: could not read {FILE}");
        return Err(fatal(p, codes::NO_FILE, text.as_bytes()));
    };
    line(
        p,
        format!(
            "reading label histos for {} subjects with {} labels each",
            file.subjects.len(),
            file.labels.len()
        ),
    );
    let kind = most_like(p, &file, input)?;
    line(p, "renormalizing by  histogram matching....");
    let alike: Vec<&Subject> = file.subjects.iter().filter(|s| s.kind == kind).collect();
    // the atlas's own histograms
    let slot = |l: i32| file.labels.iter().position(|&v| v == l);
    let mut own = vec![vec![0.0f32; BINS]; file.labels.len()];
    let mut known = vec![false; file.labels.len()];
    let [nx, ny, nz] = atlas.node_dims;
    for k in 0..nz {
        for n in (0..ny).flat_map(|j| (0..nx).map(move |i| (i * ny + j) * nz + k)) {
            for c in atlas.class_start[n] as usize..atlas.class_start[n + 1] as usize {
                let Some(at) = slot(i32::from(atlas.class_label[c])) else {
                    continue;
                };
                let mean = atlas.class_mean[c * atlas.ninputs];
                own[at][mean.round().clamp(0.0, 255.0) as usize] += priors[c];
                known[at] = true;
            }
        }
    }
    let mut sc = Scales::ones(LABELS);
    p.note(
        &FS_1354,
        "-histo-norm: a label the file does not list keeps its means",
    );
    if p.mode().reproduce() {
        // (FreeSurfer sets as many first scales as the file lists labels; the others are memory, 0)
        sc.scale[file.labels.len().min(LABELS)..].fill(0.0);
    }
    // (every one of several inputs gets the scales of the first one's means: the subjects are of one image each)
    let mut told = Vec::new();
    for (k, &label) in file.labels.iter().enumerate() {
        let h = &mut own[k];
        densities(h);
        let scales: Vec<f32> = alike
            .par_iter()
            .map(|s| linear_fit(h, &s.labels[k]) as f32)
            .collect();
        let scale = scales.iter().sum::<f32>() / scales.len() as f32;
        let peak = (0..BINS).fold(0, |best, b| if h[b] > h[best] { b } else { best });
        let at = usize::try_from(label).ok().filter(|&l| l < LABELS);
        if let Some(l) = at {
            sc.scale[l] = f64::from(scale);
            sc.peak[l] = peak as f64;
        }
        if known[k] {
            told.push(format!(
                "{}: gca peak = {} ({}), scaling to {}",
                label_name(label),
                f("%2.5f", f64::from(h[peak])),
                f("%2.0f", peak as f64),
                f("%2.1f", f64::from(peak as f32 * scale))
            ));
        }
    }
    for f in 0..atlas.ninputs {
        line(p, format!("renormalizing input #{f}"));
        for t in &told {
            line(p, t);
        }
    }
    sc.computed.fill(true);
    let name = renorm::intensities_name(base);
    let mut told = b"saving intensity scales to ".to_vec();
    told.extend_from_slice(&name);
    line(p, told);
    renorm::write_intensities(p, &sc, &name, place).map_err(End::Status)?;
    for f in 0..atlas.ninputs {
        atlas.with_input(f, |atlas| renorm::apply_scales(atlas, &sc));
    }
    Ok(())
}

/// The kind of acquisition whose subjects' histograms are the most like the input's.
fn most_like(p: &mut Process, file: &File, input: &Mri) -> Result<i32, End> {
    let g = &input.geom;
    let frames = input.nframes.max(1);
    let mut inside = p.mri_alloc_sequence(g.width, g.height, g.depth, types::UCHAR, frames)?;
    inside.voxels = Some(
        (0..frames as usize)
            .flat_map(|f| intensity::frame_values(input, f))
            .map(|v| u8::from(v >= 1.0))
            .collect(),
    );
    let h = p.mri_histogram_label(input, &inside, 1, BINS as i32)?;
    let alike = |s: &Subject| -> f64 {
        let (mut both, mut a2, mut c2) = (0.0f64, 0.0f64, 0.0f64);
        for (&at, &a) in h.bins.iter().zip(&h.counts) {
            let c = s.whole.get(at as usize).copied().unwrap_or(0.0);
            let (a, c) = (f64::from(a), f64::from(c));
            both += a * c;
            a2 += a * a;
            c2 += c * c;
        }
        let size = a2.sqrt() * c2.sqrt();
        // (values that no subject has are like none)
        if size == 0.0 { 0.0 } else { both / size }
    };
    p.note(
        &FS_1355,
        "-histo-norm: every subject counts in its acquisition's average",
    );
    let skipped = usize::from(p.mode().reproduce());
    let mut sums = vec![(0.0f64, 0usize); file.kinds];
    for (k, s) in file.subjects.iter().enumerate() {
        let sim = alike(s);
        let sim_text = f("%f", sim);
        line(
            p,
            if k == 0 {
                format!("subject {} ({k}): sim = {sim_text}", s.name)
            } else {
                format!(
                    "type {}, subject {}, ({k}): sim = {sim_text}",
                    s.kind, s.name
                )
            },
        );
        if let Some(of) = sums.get_mut(s.kind as usize).filter(|_| k >= skipped) {
            *of = (of.0 + sim, of.1 + 1);
        }
    }
    let mut best = (0.0, 0);
    for (k, &(sum, n)) in sums.iter().enumerate() {
        let mean = if n > 0 { sum / n as f64 } else { 0.0 };
        line(
            p,
            format!("type {k} ({n} subjects): avg corr = {}", f("%2.3f", mean)),
        );
        if mean > best.0 {
            best = (mean, k as i32);
        }
    }
    line(p, format!("best matching acquisition = {}", best.1));
    Ok(best.1)
}
