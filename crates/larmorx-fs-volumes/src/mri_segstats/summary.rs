// SPDX-License-Identifier: Apache-2.0
//! The files of `mri_segstats` (`specs/mri_segstats.md` §4, §5): the summary, its colour table and the
//! waveforms.

use larmorx_core::defects::FS_1106;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::sse::{add64, div64, mul64, narrow, sub64, widen};
use larmorx_fs_core::version::VERSION;
use larmorx_fs_core::volume::cma::BRAIN_VOLUME_MEASURES;
use larmorx_fs_core::{Process, Stop};

use super::options::Options;
use super::{About, Averages, Head, Row, noted, write_file};
use crate::text::{doubles, floats};

/// `# <what><value> `, a line.
fn named(to: &mut Vec<u8>, what: &str, value: &[u8]) {
    to.extend_from_slice(&[b"# ", what.as_bytes(), value, b" \n"].concat());
}

/// A file and when it was last written.
fn file(p: &mut Process, to: &mut Vec<u8>, what: &str, gap: &str, name: &[u8]) {
    named(to, &format!("{what}{gap}"), name);
    let time = p.file_time_stamp(name).unwrap_or(b"(null)".to_vec());
    named(to, &format!("{what}TimeStamp{gap}"), &time);
}

fn measure(to: &mut Vec<u8>, names: &str, about: &str, value: f64, unit: &str) {
    let head = format!("# Measure {names}, {about}, ");
    let value = doubles("%f", &[value]);
    to.extend_from_slice(&[head.as_bytes(), &value, b", ", unit.as_bytes(), b"\n"].concat());
}

/// §4.1: the measures.
fn measures(to: &mut Vec<u8>, o: &Options, head: &Head) {
    const VOLUME: &str = "mm^3";
    if let Some(brain) = &head.brain {
        let mut each = |on: bool, which: &[usize]| {
            for &k in which.iter().filter(|_| on) {
                let (names, about) = BRAIN_VOLUME_MEASURES[k];
                measure(to, names, about, brain[k], VOLUME);
            }
        };
        each(o.brain_volume, &[0, 1]);
        each(true, &[15]);
        each(o.cortex, &[5, 6, 7]);
        each(o.white, &[9, 10, 11]);
        each(o.grey, &[4]);
        each(o.total_grey, &[8]);
        each(o.above_tentorium, &[2, 3]);
        each(o.brain_mask.is_some(), &[12]);
        if let (Some(etiv), true, true) = (head.etiv, o.etiv, o.brain_volume) {
            for (name, what, k) in [
                ("BrainSegVol-to-eTIV", "BrainSegVol", 0),
                ("MaskVol-to-eTIV", "MaskVol", 12),
            ] {
                let about = format!("Ratio of {what} to eTIV");
                let ratio = super::over(brain[k], etiv);
                measure(to, &format!("{name}, {name}"), &about, ratio, "unitless");
            }
        }
    }
    if let Some([left, right]) = head.holes {
        let tail = "prior to fixing";
        for (name, about, n) in [
            (
                "lhSurfaceHoles",
                "Number of defect holes in lh surfaces",
                left,
            ),
            (
                "rhSurfaceHoles",
                "Number of defect holes in rh surfaces",
                right,
            ),
            (
                "SurfaceHoles",
                "Total number of defect holes in surfaces",
                left + right,
            ),
        ] {
            let line = format!("# Measure {name}, {name}, {about} {tail}, {n}, unitless\n");
            to.extend_from_slice(line.as_bytes());
        }
    }
    if let (Some(etiv), true) = (head.etiv, o.etiv) {
        let names = "EstimatedTotalIntraCranialVol, eTIV";
        measure(
            to,
            names,
            "Estimated Total Intracranial Volume",
            etiv,
            VOLUME,
        );
    }
    if let Some(stiv) = o.stiv {
        let names = "SegmentedTotalIntraCranialVol, sTIV";
        measure(
            to,
            names,
            "Segmented Total Intracranial Volume",
            stiv,
            VOLUME,
        );
    }
}

/// §4.1: the header.
fn header(p: &mut Process, o: &Options, about: &About, head: &Head) -> Vec<u8> {
    let mut to = Vec::new();
    let mut line = |parts: &[&[u8]]| to.extend_from_slice(&[&parts.concat()[..], b"\n"].concat());
    line(&[b"# Title Segmentation Statistics "]);
    line(&[b"# "]);
    line(&[b"# generating_program ", &about.program]);
    line(&[b"# cvs_version ", VERSION.as_bytes()]);
    line(&[b"# cmdline ", &about.command]);
    line(&[b"# sysname  ", &about.system]);
    line(&[b"# hostname ", &about.host]);
    line(&[b"# machine  ", &about.machine]);
    line(&[b"# user     ", &about.user]);
    let what: &[u8] = if head.of_surface {
        b"surface"
    } else {
        b"volume"
    };
    line(&[b"# anatomy_type ", what]);
    line(&[b"# "]);
    if let Some(subject) = &o.subject {
        let folder = p.env.get("SUBJECTS_DIR").unwrap_or(b"(null)");
        line(&[b"# SUBJECTS_DIR ", folder]);
        line(&[b"# subjectname ", subject]);
    }
    if o.robust {
        let percent = widen(o.percent.unwrap_or(5.0));
        line(&[&doubles("# RobustPct %g", &[percent])]);
    }
    if head.brain.is_some() {
        line(&[if (widen(head.unit) - 1.0).abs() > 0.01 {
            b"# BrainVolStatsFixed see surfer.nmr.mgh.harvard.edu/fswiki/BrainVolStatsFixed"
        } else {
            b"# BrainVolStatsFixed-NotNeeded because voxelvolume=1mm3"
        }]);
    }
    measures(&mut to, o, head);
    if let Some(name) = &o.seg {
        named(&mut to, "SegVolFile ", name);
        let time = p.file_time_stamp(name).unwrap_or(b"(null)".to_vec());
        named(&mut to, "SegVolFileTimeStamp  ", &time);
    }
    let subject = o.subject.as_deref().unwrap_or(b"(null)");
    for (what, of) in [("Annot ", &o.annotation), ("Label ", &o.label)] {
        if let Some(name) = of {
            let side = &o.hemisphere[..];
            to.extend_from_slice(
                &[
                    b"# ",
                    what.as_bytes(),
                    subject,
                    b" ",
                    side,
                    b" ",
                    name,
                    b"\n",
                ]
                .concat(),
            );
        }
    }
    if let Some(name) = &o.colours {
        file(p, &mut to, "ColorTable", " ", name);
    }
    if let Some(name) = &o.atlas {
        named(&mut to, "ColorTableFromGCA ", name);
        let time = p.file_time_stamp(name).unwrap_or(b"(null)".to_vec());
        named(&mut to, "GCATimeStamp ", &time);
    }
    if let Some(name) = &o.mask {
        named(&mut to, "MaskVolFile  ", name);
        let time = p.file_time_stamp(name).unwrap_or(b"(null)".to_vec());
        named(&mut to, "  MaskVolFileTimeStamp  ", &time);
        let threshold = widen(o.mask_threshold.unwrap_or(0.5));
        named(&mut to, "  MaskThresh ", &doubles("%f", &[threshold]));
        named(
            &mut to,
            "  MaskSign   ",
            o.mask_sign.as_deref().unwrap_or(b"abs"),
        );
        named(
            &mut to,
            "  MaskFrame  ",
            o.mask_frame.to_string().as_bytes(),
        );
        let mut invert = i32::from(o.mask_invert);
        if invert != o.mask_frame {
            noted(
                p,
                &FS_1106,
                "whether the mask was inverted",
                "the mask's frame",
            );
            if p.mode().reproduce() {
                invert = o.mask_frame;
            }
        }
        named(&mut to, "  MaskInvert ", invert.to_string().as_bytes());
    }
    if let Some(name) = &o.input {
        file(p, &mut to, "InVolFile", "  ", name);
        named(&mut to, "InVolFrame ", o.frame.to_string().as_bytes());
    }
    if let Some(name) = &o.partial {
        file(p, &mut to, "PVVolFile", "  ", name);
    }
    if o.cortex_and_white_excluded {
        to.extend_from_slice(b"# Excluding Cortical Gray and White Matter\n");
    }
    let excluded = o.excluded.get();
    let none = o.label.is_some() && p.mode().reproduce();
    if !excluded.is_empty() || none {
        // (FS-1110: a line that names nothing)
        let ids: String = excluded.iter().map(|id| format!("{id} ")).collect();
        to.extend_from_slice(format!("# ExcludeSegId {ids}\n").as_bytes());
    }
    if !o.empty {
        to.extend_from_slice(b"# Only reporting non-empty segmentations\n");
    }
    named(
        &mut to,
        if head.of_surface {
            "VertexArea_mm2 "
        } else {
            "VoxelVolume_mm3 "
        },
        &doubles("%g", &[widen(head.unit)]),
    );
    to
}

/// A column of the table: its header, field and units.
struct Column(String, String, String);

/// §4.2: the table.
fn table(p: &mut Process, o: &Options, head: &Head, coloured: bool, rows: &[Row]) -> Vec<u8> {
    let column = |h: &str, f: &str, u: &str| Column(h.into(), f.into(), u.into());
    let mut columns = vec![
        column("Index ", "Index ", "NA "),
        column("SegId ", "Segmentation Id", "NA"),
        column("NVoxels ", "Number of Voxels", "unitless"),
        column("Volume_mm3", "Volume", "mm^3"),
    ];
    if head.of_surface {
        columns[2] = column("NVertices ", "Number of Vertices", "unitless");
        columns[3] = column("Area_mm2", "Area", "mm^2");
    }
    if coloured || !o.old_table {
        columns.push(column("StructName", "Structure Name", "NA"));
    }
    let name = String::from_utf8_lossy(o.intensity.as_deref().unwrap_or(b"")).into_owned();
    let units = String::from_utf8_lossy(o.units.as_deref().unwrap_or(b"unknown")).into_owned();
    if o.input.is_some() {
        for what in ["Mean", "StdDev", "Min", "Max", "Range"] {
            let blank = if what == "Mean" { " " } else { "" };
            let header = format!("{name}{what}{blank}");
            columns.push(Column(
                header,
                format!("Intensity {name}{what}"),
                units.clone(),
            ));
        }
    }
    if o.snr && !o.old_table {
        columns.push(column("SNR", "Intensity SNR", "none"));
    }
    let mut to = String::new();
    for (k, Column(header, field, units)) in (1..).zip(&columns) {
        to += &format!("# TableCol {k:>2} ColHeader {header}\n");
        to += &format!("# TableCol {k:>2} FieldName {field}\n");
        to += &format!("# TableCol {k:>2} Units     {units}\n");
    }
    to += &format!(
        "# NRows {} \n# NTableCols {} \n# ColHeaders  ",
        rows.len(),
        columns.len()
    );
    if o.old_table {
        to += if head.of_surface {
            "Index SegId NVertices Area_mm2 StructName "
        } else {
            "Index SegId NVoxels Volume_mm3 StructName "
        };
        if o.input.is_some() {
            for what in ["Mean", "StdDev", "Min", "Max", "Range"] {
                to += &format!("{name}{what} ");
            }
            to += " ";
            if o.snr {
                to += &format!("{name}SNR ");
            }
        }
        to += "\n";
        p.put_out(b"Not using PrintSegStat\n");
    } else {
        for Column(header, ..) in &columns {
            to += &format!("{} ", header.trim_end());
        }
        to += " \n";
        p.put_out(b"Using PrintSegStat\n");
    }
    let mut to = to.into_bytes();
    for (k, r) in (1..).zip(rows) {
        let head = format!("{k:>3} {:>3}  {:>8} ", r.id, r.count);
        to.extend_from_slice(head.as_bytes());
        to.extend_from_slice(&floats("%10.1f  ", &[r.volume]));
        if coloured {
            padded(&mut to, &r.name, 30);
            to.push(b' ');
        } else {
            to.extend_from_slice(&segment(r.id));
        }
        if o.input.is_some() {
            let s = &r.of_input;
            for v in [s.mean, s.std, s.min, s.max, s.range] {
                to.extend_from_slice(&floats("%10.4f ", &[v]));
            }
            if o.snr {
                to.extend_from_slice(&floats("%10.4f ", &[r.snr]));
            }
        }
        to.push(b'\n');
    }
    to
}

/// `Seg%04d `.
fn segment(id: i32) -> Vec<u8> {
    format!("Seg{id:04} ").into_bytes()
}

/// `%-<width>s`.
fn padded(to: &mut Vec<u8>, name: &[u8], width: usize) {
    to.extend_from_slice(name);
    to.resize(to.len() + width.saturating_sub(name.len()), b' ');
}

/// The summary.
pub(super) fn write(
    p: &mut Process,
    o: &Options,
    about: &About,
    head: &Head,
    coloured: bool,
    rows: &[Row],
    name: &[u8],
) -> Result<(), Stop> {
    let header = header(p, o, about, head);
    let table = table(p, o, head, coloured, rows);
    write_file(p, name, &[header, table].concat())
}

/// `--debug`'s rows on standard output.
pub(super) fn say_rows(p: &mut Process, o: &Options, coloured: bool, rows: &[Row]) {
    for r in rows {
        let mut line = format!("{:>3}  {:>8} ", r.id, r.count).into_bytes();
        line.extend_from_slice(&floats("%10.1f  ", &[r.volume]));
        if coloured {
            padded(&mut line, &r.name, 30);
            line.push(b' ');
        }
        if o.input.is_some() {
            let s = &r.of_input;
            for v in [s.min, s.max, s.range, s.mean, s.std] {
                line.extend_from_slice(&floats("%10.4f ", &[v]));
            }
            if o.snr {
                line.extend_from_slice(&floats("%10.4f ", &[r.snr]));
            }
        }
        line.push(b'\n');
        p.put_out(&line);
    }
}

/// `--ctab-out`.
pub(super) fn write_colours(p: &mut Process, name: &[u8], rows: &[Row]) -> Result<(), Stop> {
    let mut text = Vec::new();
    for r in rows {
        text.extend_from_slice(format!("{} ", r.id).as_bytes());
        padded(&mut text, &r.name, 30);
        let [red, green, blue] = r.colour;
        text.extend_from_slice(format!(" {red:>3} {green:>3} {blue:>3} 0\n").as_bytes());
    }
    write_file(p, name, &text)
}

/// §5: the waveforms of the rows' labels.
pub(super) fn waves(
    p: &mut Process,
    o: &Options,
    input: &Mri,
    rows: &[Row],
    averages: &Averages,
) -> Result<(), Stop> {
    p.put_out(b"Computing spatial average of each frame\n");
    let frames = averages.len();
    let mut waves: Vec<Vec<f64>> = Vec::with_capacity(rows.len());
    let mut means = Vec::with_capacity(rows.len());
    for (k, r) in rows.iter().enumerate() {
        if o.debug {
            p.put_out(format!("{k:>3}").as_bytes());
            if k % 20 == 19 {
                p.put_out(b"\n");
            }
        }
        let times = if o.sums { f64::from(r.count) } else { 1.0 };
        let mut wave: Vec<f64> = averages.iter().map(|f| f[r.place]).collect();
        if o.sums {
            wave.iter_mut().for_each(|v| *v = mul64(*v, times));
        }
        let sum = wave.iter().fold(0.0, |s, &v| add64(s, v));
        let mean = div64(sum, frames as f64);
        if o.remove_mean {
            wave.iter_mut().for_each(|v| *v = sub64(*v, mean));
        }
        if let Some(norm) = o.norm_mean.filter(|&n| n != 0.0) {
            let by = div64(norm, mean);
            wave.iter_mut().for_each(|v| *v = mul64(*v, by));
        }
        means.push(mean);
        waves.push(wave);
    }
    p.put_out(b"\n");
    if let Some(name) = &o.means {
        p.put_out(&[b"Writing to ", &name[..], b"\n"].concat());
        let lines = means.iter().map(|&m| doubles("%g\n", &[m]));
        write_file(p, name, &lines.collect::<Vec<_>>().concat())?;
        for (k, &m) in means.iter().enumerate() {
            let head = format!("{k} ");
            p.put_out(&[head.as_bytes(), &doubles("%g\n", &[m])].concat());
        }
    }
    if let Some(name) = &o.table {
        p.put_out(&[b"Writing to ", &name[..], b"\n"].concat());
        let mut text = Vec::new();
        for f in 0..frames {
            for wave in &waves {
                text.extend_from_slice(&doubles("%11.5f ", &[wave[f]]));
            }
            text.push(b'\n');
        }
        write_file(p, name, &text)?;
    }
    if let Some(name) = &o.waves {
        if rows.is_empty() {
            p.put_out(b"ERROR: no voxels found in segmentation\n");
            return Err(Stop::Exit(1));
        }
        p.put_out(&[b"Writing to ", &name[..], b"\n"].concat());
        let count = rows.len() as i32;
        let mut m = p.mri_alloc_sequence(count, 1, 1, types::FLOAT, input.nframes)?;
        p.mri_copy_header(input, Some(&mut m))?;
        for (c, wave) in (0..).zip(&waves) {
            for (f, &v) in (0..).zip(wave) {
                p.mri_set_vox_val(&mut m, c, 0, 0, f, narrow(v), 0)?;
            }
        }
        p.mri_write(&mut m, name, -1)?;
    }
    Ok(())
}
