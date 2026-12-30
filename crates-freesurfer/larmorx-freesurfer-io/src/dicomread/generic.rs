// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A DICOM series of any maker as a volume (`utils/DICOMRead.cpp`): `DICOMRead2` (5655, "generic
//! dicom reader"), and `DICOMRead` (6790, the oldest, `mri_convert -dicomread0`), with what a file
//! says (`GetDICOMInfo` 4611), the order (`CompareDCMFileInfo` 6184), the frames (`DCMCountFrames`
//! 6277), the slices' direction (`DCMSliceDir` 6314), `SortFiles` (5335), `ReadDICOMImage2` (5215),
//! `RASFromOrientation` (6459), `DICOMInfo2MRI` (6723) and `PrintDICOMInfo` (4155).

use std::io::Write;
use std::path::Path;

use larmorx_core::cfmt;
use larmorx_core::cscan::{sscanf_f32, sscanf_f64};
use larmorx_core::defects::{
    FS_2019, FS_2125, FS_2126, FS_2134, FS_2139, FS_2140, FS_2141, FS_2142, FS_2143, FS_2144,
};
use larmorx_freesurfer_core::cname::CName;
use larmorx_freesurfer_core::cstd::{atof, atoi};
use larmorx_freesurfer_core::diag::BUILD_ROOT;
use larmorx_freesurfer_core::fsenv::{BVEC_SPACE_SCANNER, BVEC_SPACE_VOXEL, fsenv_getenv};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::pathsep;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::{deblank, resolve};
use larmorx_freesurfer_mri::mri::{
    MRI_FLOAT, MRI_SHORT, MRI_UCHAR, Mri, mri_alloc_header, mri_alloc_sequence,
};
use larmorx_freesurfer_mri::vol_geom::{p0_to_cras, reinit_cache};
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;

use super::detail;
use super::dwi::dwi_params;
use super::object::Reader;
use super::siemens::{self, JPEG, RUN_LENGTHS, text};
use crate::colortab::ctab_read_ascii;
use crate::dicom_probe;
use crate::dti::dti_bvec_change_space;
use crate::fio::{fio_dirname, fio_file_exists_readable};

/// `DICOMInfo`: what one file says; `present`: the elements it has (`IsTagPresent`).
#[derive(Clone, Debug, Default)]
struct Info {
    file: String,
    study_date: Vec<u8>,
    patient: Vec<u8>,
    manufacturer: Vec<u8>,
    study_time: Vec<u8>,
    series_time: Vec<u8>,
    acquisition_time: Vec<u8>,
    /// (0008,0032): the acquisition's own time (FS-2125).
    acquired: Option<f32>,
    transfer_syntax: Vec<u8>,
    slice_thickness: f64,
    xsize: f64,
    ysize: f64,
    field_of_view: f64,
    image: u16,
    rows: u16,
    columns: u16,
    bits: u16,
    n_frames: u16,
    series: u16,
    position: [f64; 3],
    orientation: [f64; 6],
    first_position: [f64; 3],
    last_position: [f64; 3],
    vc: [f64; 3],
    vr: [f64; 3],
    vs: [f64; 3],
    echo_time: f64,
    repetition_time: f64,
    inversion_time: f64,
    flip_angle: f64,
    field_strength: f64,
    echo: i16,
    ph_enc_dir: Option<Vec<u8>>,
    bval: f64,
    bvec: [f64; 3],
    rescale_intercept: f64,
    rescale_slope: f64,
    /// (0028,0103): 1 for signed pixels; (0028,0008): the images in the file.
    signed: bool,
    images: i32,
    present: Present,
}

/// `IsTagPresent`, by the names `PrintDICOMInfo` asks.
#[derive(Clone, Copy, Debug, Default)]
struct Present {
    study_date: bool,
    study_time: bool,
    series_time: bool,
    acquisition_time: bool,
    patient: bool,
    manufacturer: bool,
    rows: bool,
    columns: bool,
    xsize: bool,
    ysize: bool,
    thickness: bool,
    image: bool,
    syntax: bool,
    echo_time: bool,
    repetition_time: bool,
    inversion_time: bool,
    echo: bool,
    flip_angle: bool,
    bits: bool,
    position: bool,
    orientation: bool,
}

/// `GetMultiDoubleFromString`: the numbers between the backslashes, up to `to`'s; the others are
/// kept. Whether the element read.
fn numbers(r: &mut Reader, group: u16, element: u16, to: &mut [f64]) -> bool {
    let Some(v) = r.value(group, element) else {
        return false;
    };
    let whole = &v.bytes;
    if whole.is_empty() {
        return true;
    }
    let mut parts: Vec<&[u8]> = whole.split(|&c| c == b'\\').collect();
    if whole.last() == Some(&b'\\') {
        parts.pop();
    }
    for (x, s) in to.iter_mut().zip(parts) {
        *x = atof(super::object::c_text(s));
    }
    true
}

/// `GetDICOMInfo(file, info, FALSE, number)`: `info` filled from the file, what the file lacks as
/// FreeSurfer leaves it (a missing direction keeps the values `info` had). `Ok(false)`: it ended
/// before its end, after the messages of a diffusion weighting it does not find (FS-2139).
fn read_info(r: &mut Reader, file: &str, i: &mut Info, number: i32) -> Result<bool, Fatal> {
    if !r.open(file)? {
        r.say("not DICOM images, sorry...");
        return Err(Fatal::Exit(1));
    }
    let unknown = || b"UNKNOWN".to_vec();
    i.file = file.to_owned();
    i.present = Present::default();
    let (s, ok) = r.string(0x2, 0x10);
    i.transfer_syntax = if ok { s } else { unknown() };
    i.present.syntax = ok;
    if i.transfer_syntax.starts_with(RUN_LENGTHS) {
        r.say("ERROR: RLL-encoded image data not supported!");
        let uid = text(&i.transfer_syntax);
        r.say(&format!("       (Transfer Syntax UID: {uid})"));
        return Err(Fatal::Exit(1));
    }
    let (s, ok) = r.string(0x8, 0x70);
    i.manufacturer = if ok { s } else { unknown() };
    i.present.manufacturer = ok;
    let (s, ok) = r.string(0x10, 0x10);
    i.patient = if ok { s } else { unknown() };
    i.present.patient = ok;
    // (the acquisition time is asked under the series time's element)
    let times = [(0x20, 0), (0x30, 1), (0x31, 2), (0x31, 3)];
    for (element, k) in times {
        let (s, ok) = r.string(0x8, element);
        let ok = ok && s != b"00000000";
        let s = if ok { s } else { unknown() };
        match k {
            0 => (i.study_date, i.present.study_date) = (s, ok),
            1 => (i.study_time, i.present.study_time) = (s, ok),
            2 => (i.series_time, i.present.series_time) = (s, ok),
            _ => (i.acquisition_time, i.present.acquisition_time) = (s, ok),
        }
    }
    i.slice_thickness = 0.0;
    for element in [0x88, 0x50] {
        let v = r.double_from_string(0x18, element).unwrap_or(0.0);
        if v != 0.0 {
            i.slice_thickness = v;
            i.present.thickness = true;
            break;
        }
    }
    i.image = match r.us_from_string(0x20, 0x13) {
        Some(n) if n != 0 => {
            i.present.image = true;
            n
        }
        n if number == -1 => n.unwrap_or(i.image),
        _ => {
            r.say(&format!("WARNING: tag ImageNumber not found in {file}"));
            number as u16
        }
    };
    let n = r.us_from_string(0x20, 0x11);
    if n.is_none_or(|n| n == 0) {
        r.say(&format!("WARNING: tag SeriesNumber not found in {file}"));
    }
    i.series = n.unwrap_or(0);
    let us = |r: &mut Reader, element: u16| r.value(0x28, element).map(|v| v.us());
    let v = us(r, 0x10);
    (i.rows, i.present.rows) = (v.unwrap_or(0), v.is_some());
    let v = us(r, 0x11);
    (i.columns, i.present.columns) = (v.unwrap_or(0), v.is_some());
    let mut tmp = [0.0f64; 10];
    let ok = numbers(r, 0x28, 0x30, &mut tmp[..2]) && tmp[0] != 0.0 && tmp[1] != 0.0;
    (i.xsize, i.ysize) = if ok { (tmp[0], tmp[1]) } else { (0.0, 0.0) };
    (i.present.xsize, i.present.ysize) = (ok, ok);
    let v = us(r, 0x100);
    (i.bits, i.present.bits) = (v.unwrap_or(0), v.is_some());
    let v = r.double_from_string(0x18, 0x80);
    (i.repetition_time, i.present.repetition_time) = (v.unwrap_or(0.0), v.is_some());
    let v = r.double_from_string(0x18, 0x81);
    (i.echo_time, i.present.echo_time) = (v.unwrap_or(0.0), v.is_some());
    i.field_strength = r.double_from_string(0x18, 0x87).unwrap_or(0.0);
    let v = r.double_from_string(0x18, 0x1314);
    i.flip_angle = v.map_or(0.0, |v| std::f64::consts::PI * v / 180.0);
    i.present.flip_angle = v.is_some();
    let v = r.double_from_string(0x18, 0x82);
    (i.inversion_time, i.present.inversion_time) = (v.unwrap_or(0.0), v.is_some());
    let v = r.value(0x18, 0x86).map(|v| atoi(v.text()) as i16);
    (i.echo, i.present.echo) = (v.unwrap_or(0), v.is_some());
    i.present.position = numbers(r, 0x20, 0x32, &mut tmp[..3]);
    i.position = if i.present.position {
        [tmp[0], tmp[1], tmp[2]]
    } else {
        [0.0; 3]
    };
    i.present.orientation = numbers(r, 0x20, 0x37, &mut tmp[..6]);
    if i.present.orientation {
        i.orientation.copy_from_slice(&tmp[..6]);
        i.vc.copy_from_slice(&tmp[..3]);
        i.vr.copy_from_slice(&tmp[3..6]);
        i.vs = [0.0; 3];
    } else {
        i.orientation = [0.0; 6];
        if i.vc != [0.0; 3] || i.vr != [0.0; 3] {
            r.g.notices.add(
                &FS_2144,
                format!("GetDICOMInfo: {file} has no direction: FreeSurfer keeps another file's"),
            );
            if !r.g.notices.reproduce() {
                (i.vc, i.vr, i.vs) = ([0.0; 3], [0.0; 3], [0.0; 3]);
            }
        }
        r.say(&format!(
            "WARNING: tag image orientation not found in {file}"
        ));
    }
    let (s, ok) = r.string(0x18, 0x1312);
    i.ph_enc_dir = ok.then(|| deblank(&s));
    for (element, to, none) in [
        (0x1052, &mut i.rescale_intercept, 0.0),
        (0x1053, &mut i.rescale_slope, 1.0),
    ] {
        let (s, ok) = r.string(0x28, element);
        *to = if ok {
            sscanf_f64(&s).unwrap_or(none)
        } else {
            none
        };
    }
    // (larmorx's own questions: FS-2125, FS-2140, FS-2142)
    i.acquired = r.quiet(0x8, 0x32).and_then(|v| sscanf_f32(v.text()));
    i.signed = r.quiet(0x28, 0x103).is_some_and(|v| v.us() == 1);
    i.images = r.quiet(0x28, 0x8).map_or(1, |v| atoi(v.text()));
    if r.var("FS_LOAD_DWI").as_deref() == Some("0") {
        (i.bval, i.bvec) = (0.0, [0.0; 3]);
    } else {
        let mut out = Vec::new();
        let weighting = r.captured(&mut out, dwi_params)?;
        match weighting {
            Ok((b, v)) => {
                let _ = r.out.write_all(&out);
                (i.bval, i.bvec) = (b, v);
            }
            Err(e) => {
                // a GE file without diffusion weighting, or another maker's
                r.g.notices.add(
                    &FS_2139,
                    format!("GetDICOMInfo: {file} says nothing of diffusion weighting that FreeSurfer knows"),
                );
                if r.g.notices.reproduce() {
                    let _ = r.out.write_all(&out);
                    r.say(&format!(
                        "ERROR: GetDICOMInfo(): dcmGetDWIParams() {e}\nDICOM File: {file}\nbreak {BUILD_ROOT}/utils/DICOMRead.cpp:5054"
                    ));
                    return Ok(false);
                }
                (i.bval, i.bvec) = (0.0, [0.0; 3]);
            }
        }
    }
    i.field_of_view = i.xsize * f64::from(i.rows);
    Ok(true)
}

/// `ScanDir(folder)`: every name of the folder (`.` and `..` too), by its bytes, after the folder and a
/// slash.
fn scan_dir(r: &mut Reader, folder: &str) -> Option<Vec<String>> {
    let entries = std::fs::read_dir(resolve(r.dir, folder)).ok()?;
    let mut names = vec![".".to_owned(), "..".to_owned()];
    names.extend(
        entries
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned()),
    );
    names.sort_unstable();
    Some(names.iter().map(|n| format!("{folder}/{n}")).collect())
}

fn is_dicom(r: &mut Reader, file: &str) -> Result<bool, Fatal> {
    Ok(dicom_probe::is_dicom(r.g, r.dir, r.env, r.out, r.err, file)? != 0)
}

/// `CompareDCMFileInfo`.
fn compare(r: &mut Reader, a: &Info, b: &Info) -> i32 {
    fn by<T: PartialOrd>(x: T, y: T) -> i32 {
        i32::from(x > y) - i32::from(x < y)
    }
    let c = by(a.series, b.series);
    if c != 0 {
        return c;
    }
    let mut dv = [0.0f32; 3];
    let mut sum = 0.0f32;
    for (k, d) in dv.iter_mut().enumerate() {
        *d = (b.position[k] - a.position[k]) as f32;
        sum += *d * *d;
    }
    if sum > 0.0 {
        let length = sum.sqrt();
        let mut dot = 0.0f32;
        for (k, d) in dv.iter().enumerate() {
            dot = (f64::from(dot) + f64::from(d / length) * a.vs[k]) as f32;
        }
        if f64::from(dot) > 0.5 {
            return -1;
        }
        if f64::from(dot) < -0.5 {
            return 1;
        }
    }
    let c = by(a.image, b.image);
    if c != 0 {
        return c;
    }
    let c = by(a.echo, b.echo);
    if c != 0 {
        return c;
    }
    // FreeSurfer asks the acquisition's time under the series time's element, one for the whole series; where
    // that is no number it compares memory it never set (0 here).
    let time = |i: &Info| sscanf_f32(&i.acquisition_time);
    let theirs = time(a).zip(time(b)).map(|(a, b)| by(a, b));
    let own = by(a.acquired.unwrap_or(0.0), b.acquired.unwrap_or(0.0));
    if theirs != Some(own) {
        r.g.notices.add(
            &FS_2125,
            format!(
                "{} and {} differ in no more than their acquisition times",
                a.file, b.file
            ),
        );
    }
    let c = if r.g.notices.reproduce() {
        theirs.unwrap_or(0)
    } else {
        own
    };
    if c != 0 {
        return c;
    }
    r.say("WARNING: files are not found to be different and cannot be sorted");
    r.say(&format!("File1: {}", a.file));
    r.say(&format!("File2: {}", b.file));
    0
}

/// `DCMCountFrames`: how many of the first files share the first one's place.
fn count_frames(list: &[Info]) -> usize {
    let first = list[0].position;
    list.iter()
        .take_while(|i| same_place(&i.position, &first))
        .count()
}

fn same_place(a: &[f64; 3], b: &[f64; 3]) -> bool {
    a.iter()
        .zip(b)
        .all(|(x, y)| (x - y).abs() <= 0.0001 || (x - y).is_nan())
}

/// `DCMSliceDir`: the unit direction from the first file's place to the first other one, or the cross
/// product of the image's directions when there is none.
fn slice_direction(r: &mut Reader, list: &mut [Info]) {
    let first = list[0].position;
    let mut d = [0.0f64; 3];
    let mut found = false;
    for i in list.iter() {
        d = std::array::from_fn(|k| i.position[k] - first[k]);
        if !same_place(&i.position, &first) {
            found = true;
            break;
        }
    }
    if !found {
        r.say("\n\n WARNING: it appears that the image position for all slices is the same. \n This is a problem with the DICOM file. Using direction cosines from col and row\n to compute slice direction, but the output may be misoriented. \n");
        let (c, w) = (list[0].vc.map(|x| x as f32), list[0].vr.map(|x| x as f32));
        d = [
            f64::from(c[1] * w[2] - c[2] * w[1]),
            f64::from(c[2] * w[0] - c[0] * w[2]),
            f64::from(c[0] * w[1] - c[1] * w[0]),
        ];
    }
    let show = |r: &mut Reader, d: &[f64; 3]| {
        let g = d.map(|x| cfmt::g(x, 6));
        r.say(&format!("Vs: {} {} {}", g[0], g[1], g[2]));
    };
    show(r, &d);
    let mut length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if fzero(length) && r.env.get("FS_FIX_DICOMS").is_some() {
        d[0] = 1.0;
        r.report("!!!!!DICOMread: warning, direction cosines all zero!!!!!!!!");
        length = 1.0;
    }
    let d = d.map(|x| sse::div64(x, length));
    show(r, &d);
    for i in list {
        i.vs = d;
    }
}

/// The pixels of a file as numbers, `n` of them (FS-2019; signed ones by their sign unless
/// `reproduce`, FS-2140).
fn pixels(r: &mut Reader, i: &Info, bits: u16, n: usize) -> Result<Option<Vec<f64>>, Fatal> {
    let Some(v) = r.element(&i.file, 0x7fe0, 0x10)? else {
        return Ok(None);
    };
    let raw = &v.bytes;
    let mut signed = i.signed;
    if signed {
        let negative = if bits == 8 {
            raw.iter().take(n).any(|&b| b >= 0x80)
        } else {
            raw.as_chunks::<2>().0.iter().take(n).any(|b| b[1] >= 0x80)
        };
        if negative {
            r.g.notices.add(
                &FS_2140,
                format!("{}: signed pixels below 0 read as large numbers", i.file),
            );
        }
        signed = negative && !r.g.notices.reproduce();
    }
    let mut p: Vec<f64> = if bits == 8 {
        raw.iter()
            .take(n)
            .map(|&b| {
                if signed {
                    f64::from(b as i8)
                } else {
                    f64::from(b)
                }
            })
            .collect()
    } else {
        raw.as_chunks::<2>()
            .0
            .iter()
            .take(n)
            .map(|&b| {
                if signed {
                    f64::from(i16::from_le_bytes(b))
                } else {
                    f64::from(u16::from_le_bytes(b))
                }
            })
            .collect()
    };
    if p.len() < n {
        r.g.notices.add(
            &FS_2019,
            format!("{}: {} pixels of {n}: the others 0", i.file, p.len()),
        );
        p.resize(n, 0.0);
    }
    Ok(Some(p))
}

/// A volume of shorts made one of floats, its voxels kept (FS-2141).
fn as_floats(vol: &mut Mri) {
    let Some(chunk) = vol.chunk.take() else {
        return;
    };
    let mut f = Vec::with_capacity(chunk.len() * 2);
    for b in chunk.as_chunks::<2>().0 {
        f.extend_from_slice(&f32::from(i16::from_le_bytes(*b)).to_le_bytes());
    }
    vol.chunk = Some(f);
    vol.mtype = MRI_FLOAT;
    vol.bytes_per_vox = 4;
    vol.bytes_total *= 2;
}

/// Values above a short's: FreeSurfer cuts them (or turns them negative); floats by default
/// (FS-2141).
fn make_room(r: &mut Reader, vol: &mut Mri, p: &[f64]) {
    if vol.mtype != MRI_SHORT || p.iter().all(|&v| v <= 32767.0) {
        return;
    }
    r.g.notices
        .add(&FS_2141, "values above 32767 in a volume of 16-bit numbers");
    if !r.g.notices.reproduce() {
        as_floats(vol);
    }
}

/// The files of `names` in the series `number`, each read into `last` in turn; whether every DICOM
/// file said all that the loader needs.
fn series(
    r: &mut Reader,
    names: &[String],
    number: u16,
    last: &mut Info,
) -> Result<(Vec<Info>, bool), Fatal> {
    let (mut list, mut whole) = (Vec::new(), true);
    for n in names {
        if !is_dicom(r, n)? {
            continue;
        }
        whole &= read_info(r, n, last, 1)? && last.present.orientation;
        if last.series == number {
            list.push(last.clone());
        }
    }
    Ok((list, whole))
}

/// `DICOMRead2(dcmfile, LoadVolume)`: the series `file` belongs to: the files of its folder with its
/// series number.
#[allow(clippy::too_many_arguments)]
pub fn load_volume(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    file: &str,
    load: bool,
) -> Result<Option<Mri>, Fatal> {
    let mut r = Reader::new(g, out, err, env, dir);
    let v = read2(&mut r, file, load);
    r.close();
    v
}

fn read2(r: &mut Reader, file: &str, load: bool) -> Result<Option<Mri>, Fatal> {
    r.say("Starting DICOMRead2()");
    if fio_file_exists_readable(r.g, r.dir, file) == 0 {
        r.say(&format!("ERROR: file {file} does not exist."));
        return Err(Fatal::Exit(1));
    }
    let folder = fio_dirname(r.g, Some(file)).unwrap_or_default();
    r.say(&format!("dcmfile = {file}\ndcmdir = {folder}"));
    if !is_dicom(r, file)? {
        let mut env = r.env.clone();
        env.set("FS_DICOM_DEBUG", "1");
        dicom_probe::is_dicom(r.g, r.dir, &env, r.out, r.err, file)?;
        r.say(&format!(
            "ERROR: {file} is not a dicom file or some other problem"
        ));
        return Err(Fatal::Exit(1));
    }
    let mut reference = Info::default();
    read_info(r, file, &mut reference, 1)?;
    r.say(&format!("Ref Series No = {}", reference.series));
    if reference.bits != 16 && reference.bits != 8 {
        r.say(&format!("ERROR: bits = {} not supported.", reference.bits));
        r.say("Send email to freesurfer@nmr.mgh.harvard.edu");
        return Ok(None);
    }
    let Some(names) = scan_dir(r, &folder) else {
        return Err(Fatal::Exit(1));
    };
    r.say(&format!("Found {} files, checking for dicoms", names.len()));
    // (each file is read twice, with the same messages; what a file lacks is the last one's read)
    let mut last = Info::default();
    let mut said = Vec::new();
    let (mut list, whole) = r.captured(&mut said, |r| {
        series(r, &names, reference.series, &mut last)
    })?;
    let _ = r.out.write_all(&said);
    r.say(&format!("Found {} dicom files in series.", list.len()));
    if whole || !r.g.notices.reproduce() {
        let _ = r.out.write_all(&said);
    } else {
        (list, _) = series(r, &names, reference.series, &mut last)?;
    }

    r.say("First Sorting");
    siemens::sort_by(r, &mut list, compare);
    r.say("Computing Slice Direction");
    slice_direction(r, &mut list);
    r.say("Second Sorting");
    siemens::sort_by(r, &mut list, compare);
    r.g.dicom.reader.first_file = list[0].file.clone();

    let dwi = list.iter().any(|i| i.bval > 0.0);
    let philips = dwi && list[0].manufacturer == b"Philips Medical Systems ";
    r.say(&format!(
        "IsDWI = {}, IsPhilipsDWI = {}",
        i32::from(dwi),
        i32::from(philips)
    ));
    r.say("Counting frames");
    let mut nframes = count_frames(&list);
    let nfiles = list.len();
    let nslices = nfiles / nframes;
    r.say(&format!(
        "nframes = {nframes}\nnslices = {nslices}\nndcmfiles = {nfiles}"
    ));
    if nslices * nframes != nfiles {
        if r.env.get("IGNORE_FRAME_COUNT_CHECK").is_none() {
            r.say("ERROR: the number of frames * number of slices does\nnot equal the number of dicom files.");
            return Ok(None);
        }
        r.say("WARNING: the number of frames * number of slices is less than\nthe number of dicom files.");
    }
    let reference = list[0].clone();
    if philips {
        nframes -= 1;
        r.say(&format!(
            "This is a philips DWI, so ignorning the last frame, nframes = {nframes}"
        ));
    }
    if let Some(i) = list.iter().find(|i| i.images > 1) {
        r.g.notices.add(
            &FS_2142,
            format!(
                "{} holds {} images: FreeSurfer reads the first",
                i.file, i.images
            ),
        );
        if !r.g.notices.reproduce() {
            r.say(&format!(
                "ERROR: {} holds {} images (only files of one image are read)",
                i.file, i.images
            ));
            return Ok(None);
        }
    }
    let rescale = rescaling(r, &list);
    let mtype = if rescale { MRI_FLOAT } else { MRI_SHORT };
    let (w, h) = (i32::from(reference.columns), i32::from(reference.rows));
    let (d, f) = (nslices as i32, nframes as i32);
    let mut vol = if load {
        mri_alloc_sequence(r.g, r.out, r.err, w, h, d, mtype, f)?
    } else {
        mri_alloc_header(r.g, r.out, r.err, w, h, d, mtype, f)?
    };
    vol.nframes = f;
    vol.tr = reference.repetition_time as f32;
    vol.te = reference.echo_time as f32;
    vol.ti = reference.inversion_time as f32;
    vol.flip_angle = reference.flip_angle;
    vol.field_strength = reference.field_strength as f32;
    vol.fov = reference.field_of_view as f32;
    vol.thick = reference.slice_thickness as f32;
    vol.vg.xsize = reference.xsize as f32;
    vol.vg.ysize = reference.ysize as f32;
    vol.vg.zsize = reference.slice_thickness as f32;
    if dwi {
        vol.bvals = Some(Matrix::real(f, 1));
        vol.bvecs = Some(Matrix::real(f, 3));
        vol.bvec_space = if philips || r.var("FS_dcmGetDWIParamsSiemens_VoxelSpace").is_none() {
            BVEC_SPACE_SCANNER
        } else {
            BVEC_SPACE_VOXEL
        };
    }
    let fixing = r.env.get("FS_FIX_DICOMS").is_some();
    if fixing {
        for (name, x) in [
            ("xsize", &mut vol.vg.xsize),
            ("ysize", &mut vol.vg.ysize),
            ("zsize", &mut vol.vg.zsize),
        ] {
            if fzero(f64::from(*x)) {
                *x = 1.0;
                let _ = writeln!(
                    r.err,
                    "!!!!!!! DICOMread: mri->{name} == 0 - setting to 1 !!!!!!!"
                );
            }
        }
    }
    let ras = |v: [f64; 3]| [-v[0] as f32, -v[1] as f32, v[2] as f32];
    [vol.vg.x_r, vol.vg.x_a, vol.vg.x_s] = ras(reference.vc);
    [vol.vg.y_r, vol.vg.y_a, vol.vg.y_s] = ras(reference.vr);
    [vol.vg.z_r, vol.vg.z_a, vol.vg.z_s] = ras(reference.vs);
    if fixing {
        reinit_cache(r.g, r.out, r.err, &mut vol.vg)?;
        if vol.vg.r_to_i.is_none() {
            r.report("!!!!!DICOMread: vox2ras not invertible!!!!!!");
            [vol.vg.x_r, vol.vg.x_a, vol.vg.x_s] = [-1.0, 0.0, 0.0];
            [vol.vg.y_r, vol.vg.y_a, vol.vg.y_s] = [0.0, -1.0, 0.0];
            [vol.vg.z_r, vol.vg.z_a, vol.vg.z_s] = [0.0, 0.0, -1.0];
            reinit_cache(r.g, r.out, r.err, &mut vol.vg)?;
        }
    }
    let pedir = reference
        .ph_enc_dir
        .map_or(b"UNKNOWN".to_vec(), |p| p.to_ascii_uppercase());
    r.say(&format!("PE Dir = {} (dicom read)", text(&pedir)));
    vol.pedir = Some(pedir);
    let p = list[0].position;
    p0_to_cras(r.g, r.out, r.err, &mut vol.vg, -p[0], -p[1], p[2])?;
    if !load {
        return Ok(Some(vol));
    }
    let fsenv = fsenv_getenv(r.g, r.env, r.dir, &mut *r.out, |g, out, f| {
        ctab_read_ascii(g, out, &mut *r.err, r.dir, f)
    });
    r.say("Loading pixel data");
    let n = usize::from(reference.columns) * usize::from(reference.rows);
    let mut files = list.iter();
    for s in 0..d {
        for f in 0..f {
            let i = files.next().expect("a file for each image");
            if i.transfer_syntax.starts_with(JPEG) {
                return Err(compressed(r, i));
            }
            let Some(mut p) = pixels(r, i, reference.bits, n)? else {
                r.say(&format!("ERROR: reading pixel data from {}", i.file));
                return Err(Fatal::Exit(1));
            };
            if rescale {
                for v in &mut p {
                    *v = *v * i.rescale_slope + i.rescale_intercept;
                }
            }
            make_room(r, &mut vol, &p);
            let mut p = p.iter();
            for row in 0..h {
                for col in 0..w {
                    let v = *p.next().expect("a pixel") as f32;
                    mri_set_vox_val(r.g, r.err, &mut vol, col, row, s, f, v, 0)?;
                }
            }
            if let (Some(b), Some(v)) = (vol.bvals.as_mut(), vol.bvecs.as_mut()) {
                b.set_relt(f + 1, 1, i.bval as f32);
                for k in 0..3 {
                    v.set_relt(f + 1, k as i32 + 1, i.bvec[k] as f32);
                }
            }
        }
        if philips {
            files.next();
        }
    }
    r.say(&format!("IsDWI {} ===", i32::from(dwi)));
    if dwi {
        let space = fsenv.map_or(BVEC_SPACE_VOXEL, |f| f.desired_bvec_space);
        dti_bvec_change_space(r.g, r.out, r.err, &mut vol, space)?;
    }
    Ok(Some(vol))
}

/// Compressed pixels (FS-2134).
fn compressed(r: &mut Reader, i: &Info) -> Fatal {
    r.say("JPEG compressed, decompressing");
    r.g.notices.add(
        &FS_2134,
        format!("DICOMRead2: {} holds compressed pixel data", i.file),
    );
    r.report(&format!(
        "ERROR: {} holds compressed pixel data, which is not read",
        i.file
    ));
    Fatal::Exit(1)
}

/// Whether the rescaling is applied, with its messages.
fn rescaling(r: &mut Reader, list: &[Info]) -> bool {
    if !list
        .iter()
        .any(|i| i.rescale_slope != 1.0 || i.rescale_intercept != 0.0)
    {
        r.say("INFO: rescale not needed");
        return false;
    }
    if r.var("FS_RESCALE_DICOM").as_deref() == Some("0") {
        r.say(siemens::NOT_RESCALED);
        return false;
    }
    r.say(siemens::RESCALED);
    true
}

/// `DICOMRead(FileName, &mri, ReadImage)` (`-dicomread0`): the DICOM files of the folder of `file`, in
/// the order of their series times and image numbers, one image a slice; of several times ("studies")
/// the one of `file` (FreeSurfer: always the first, FS-2143). A Siemens file is read by the Siemens
/// loader first, for nothing.
#[allow(clippy::too_many_arguments)]
pub fn load_volume_oldest(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    file: &str,
) -> Result<Option<Mri>, Fatal> {
    if dicom_probe::is_siemens_dicom(g, dir, env, out, err, file)? != 0 {
        siemens::load_volume(g, out, err, env, dir, file, true, -1)?;
    }
    let mut r = Reader::new(g, out, err, env, dir);
    let v = read0(&mut r, file);
    r.close();
    v
}

fn read0(r: &mut Reader, file: &str) -> Result<Option<Mri>, Fatal> {
    // (the folder keeps its slash, the names get another)
    let folder = pathsep::rfind_sep_str(file).map_or("", |k| &file[..=k]);
    let names = scan_dir(r, folder).unwrap_or_else(|| {
        r.report("ScanDir encountered an error");
        Vec::new()
    });
    let mut files: Vec<String> = Vec::new();
    for n in names {
        if is_dicom(r, &n)? {
            files.push(n);
        }
    }
    let n = files.len();
    if n == 0 {
        r.report("no DICOM files found. Exit");
        return Err(Fatal::Exit(1));
    }
    r.say(&format!("{n} DICOM 3.0 files in list"));
    r.say(&format!("Found {n} DICOM Files"));
    r.say("sorting");
    let mut present = Present::default();
    let mut list = Vec::with_capacity(n);
    for f in &files {
        let mut i = Info::default();
        read_info(r, f, &mut i, 1)?;
        present = present.or(i.present);
        list.push(i);
    }
    // (two bubble sorts: by time, then by image number within a time)
    list.sort_by(|a, b| a.acquisition_time.cmp(&b.acquisition_time));
    list.sort_by(|a, b| {
        a.acquisition_time
            .cmp(&b.acquisition_time)
            .then(a.image.cmp(&b.image))
    });
    let starts: Vec<usize> = (0..n)
        .filter(|&k| k == 0 || list[k].acquisition_time != list[k - 1].acquisition_time)
        .collect();
    if starts.len() > 1 {
        r.say(&format!(
            "WARNING: DICOM conversion, {} different acquisition times have been identified",
            starts.len()
        ));
    }
    r.say("postsort: nframes = 0");
    let (mut first, mut end) = (0, n);
    if starts.len() > 1 {
        r.say("Generating log file dicom.log");
        let log: String = list
            .iter()
            .map(|i| format!("{}\t{}\n", i.file, i.image))
            .collect();
        let _ = std::fs::write(resolve(r.dir, "dicom.log"), log);
        r.say("Starting filenames for the studies");
        for &k in &starts {
            r.say(&format!(" {}", list[k].file));
        }
        let mut at = 0;
        let asked = list
            .iter()
            .position(|i| i.file.replacen("//", "/", 1) == file || i.file == file)
            .unwrap_or(0);
        if starts.iter().any(|&k| k > 0 && k <= asked) {
            r.g.notices.add(
                &FS_2143,
                format!(
                    "DICOMRead: {file} is not in the first of {} studies, which FreeSurfer reads",
                    starts.len()
                ),
            );
            if !r.g.notices.reproduce() {
                at = asked;
            }
        }
        first = starts.iter().copied().rfind(|&k| k <= at).unwrap_or(0);
        end = starts.iter().copied().find(|&k| k > at).unwrap_or(n);
        r.say(&format!(
            "Use {} as the starting filename for this extraction.",
            list[first].file
        ));
        r.say("If like to use the different one, please pick one of the files listed above.");
    }
    let count = end - first;
    r.say(&format!(
        "WARNING: NumberOfFrames 0 != Found Count of slices {count}."
    ));
    if i64::from(list[end - 1].image) - i64::from(list[first].image) > count as i64 {
        r.report("Currently non-Siemens mosaic image cannot be handled.  Exit");
        return Err(Fatal::Exit(1));
    }
    r.say("about to read in image");
    let mut i = list[first].clone();
    let bits = i.bits;
    let mut made = None;
    if bits == 8 || bits == 16 {
        r.say(&format!("ReadDICOMImage2 {bits} bit"));
        r.say("reading DICOM image...");
        i.n_frames = count as u16;
        let mtype = if bits == 8 { MRI_UCHAR } else { MRI_SHORT };
        let (w, h) = (i32::from(i.columns), i32::from(i.rows));
        let size = usize::from(i.columns) * usize::from(i.rows);
        let mut images = Vec::with_capacity(count);
        for (k, f) in list[first..end].iter().enumerate() {
            let mut again = Info::default();
            if !read_info(r, &f.file, &mut again, k as i32)? {
                // (`reproduce`: the pixels were never read, FreeSurfer frees a pointer it never set)
                return Err(Fatal::Exit(134));
            }
            present = present.or(again.present);
            if k == 0 {
                i.first_position = again.position;
            }
            if k + 1 == count {
                i.last_position = again.position;
            }
            // (no pixels: FreeSurfer reads through a NULL)
            let Some(p) = pixels(r, f, bits, size)? else {
                return Err(Fatal::Exit(139));
            };
            images.push(p);
        }
        let mut vol = mri_alloc_sequence(r.g, r.out, r.err, w, h, count as i32, mtype, 1)?;
        for p in &images {
            make_room(r, &mut vol, p);
        }
        for (s, p) in images.iter().enumerate() {
            let mut p = p.iter();
            for row in 0..h {
                for col in 0..w {
                    let v = *p.next().expect("a pixel");
                    // (`MRISvox = data16[n]`: the low 16 bits)
                    let v = if vol.mtype == MRI_SHORT {
                        f64::from(v as i64 as i16)
                    } else {
                        v
                    };
                    mri_set_vox_val(r.g, r.err, &mut vol, col, row, s as i32, 0, v as f32, 0)?;
                }
            }
        }
        header0(r, &i, &mut vol)?;
        made = Some(vol);
    }
    r.say(&format!("postread: nframes = {}", i.n_frames));
    let details = r.g.personal_details;
    for (text, element) in [
        (&mut i.patient, (0x0010, 0x0010)),
        (&mut i.study_date, (0x0008, 0x0020)),
        (&mut i.study_time, (0x0008, 0x0030)),
        (&mut i.series_time, (0x0008, 0x0031)),
        (&mut i.acquisition_time, (0x0008, 0x0032)),
    ] {
        *text = detail(text, element, details);
    }
    let t = report(&i, &present);
    let _ = r.out.write_all(t.as_bytes());
    Ok(made)
}

/// `DICOMInfo2MRI`'s header and `RASFromOrientation`.
fn header0(r: &mut Reader, i: &Info, vol: &mut Mri) -> Result<(), Fatal> {
    vol.vg.fname = CName::new(i.file.as_bytes());
    vol.fov = i.field_of_view as f32;
    vol.thick = i.slice_thickness as f32;
    vol.vg.xsize = i.xsize as f32;
    vol.vg.ysize = i.ysize as f32;
    vol.vg.zsize = i.slice_thickness as f32;
    vol.tr = i.repetition_time as f32;
    vol.te = i.echo_time as f32;
    vol.ti = i.inversion_time as f32;
    vol.flip_angle = i.flip_angle;
    vol.imnr0 = 1;
    vol.imnr1 = i32::from(i.n_frames);
    let mut v = [0.0f32; 6];
    if r.image_dir_cos(&i.file, &mut v)? < v.len() {
        r.g.notices.add(
            &FS_2144,
            format!("RASFromOrientation: {} has no direction: 0", i.file),
        );
    }
    let (c, w) = ([v[0], v[1], v[2]], [v[3], v[4], v[5]]);
    let s = if i.n_frames > 1 {
        let (a, b) = (i.first_position, i.last_position);
        let s = [
            (a[0] - b[0]) as f32,
            (a[1] - b[1]) as f32,
            (b[2] - a[2]) as f32,
        ];
        let mut rms = 0.0f32;
        for x in s {
            rms += x * x;
        }
        let rms = rms.sqrt();
        s.map(|x| sse::div(x, rms))
    } else {
        [
            c[1] * w[2] - c[2] * w[1],
            c[2] * w[0] - c[0] * w[2],
            c[0] * w[1] - c[1] * w[0],
        ]
    };
    let axes = [c, w, s];
    let mut size = [0.0f32; 3];
    r.vol_res(&i.file, &mut size)?;
    let n = [i.columns, i.rows, i.n_frames].map(|x| i32::from(x) - 1);
    let mut centre = [0.0f32; 3];
    if r.image_position(&i.file, &mut centre)? < centre.len() {
        r.g.notices.add(
            &FS_2126,
            format!("RASFromOrientation: {} does not tell its place: 0", i.file),
        );
    }
    for (k, x) in centre.iter_mut().enumerate() {
        for j in 0..3 {
            let step = axes[j][k] * size[j];
            *x = (f64::from(*x) + f64::from(step * n[j] as f32) / 2.0) as f32;
        }
    }
    [vol.vg.x_r, vol.vg.x_a, vol.vg.x_s] = c;
    [vol.vg.y_r, vol.vg.y_a, vol.vg.y_s] = w;
    [vol.vg.z_r, vol.vg.z_a, vol.vg.z_s] = s;
    [vol.vg.c_r, vol.vg.c_a, vol.vg.c_s] = centre;
    vol.vg.ras_good_flag = 1;
    Ok(())
}

impl Present {
    /// What either file has.
    fn or(self, o: Present) -> Present {
        Present {
            study_date: self.study_date || o.study_date,
            study_time: self.study_time || o.study_time,
            series_time: self.series_time || o.series_time,
            acquisition_time: self.acquisition_time || o.acquisition_time,
            patient: self.patient || o.patient,
            manufacturer: self.manufacturer || o.manufacturer,
            rows: self.rows || o.rows,
            columns: self.columns || o.columns,
            xsize: self.xsize || o.xsize,
            ysize: self.ysize || o.ysize,
            thickness: self.thickness || o.thickness,
            image: self.image || o.image,
            syntax: self.syntax || o.syntax,
            echo_time: self.echo_time || o.echo_time,
            repetition_time: self.repetition_time || o.repetition_time,
            inversion_time: self.inversion_time || o.inversion_time,
            echo: self.echo || o.echo,
            flip_angle: self.flip_angle || o.flip_angle,
            bits: self.bits || o.bits,
            position: self.position || o.position,
            orientation: self.orientation || o.orientation,
        }
    }
}

/// `PrintDICOMInfo`.
fn report(i: &Info, p: &Present) -> String {
    let g = |x: f64| cfmt::g(x, 6);
    let or = |has: bool, s: String| if has { s } else { "not found".to_owned() };
    let list = |has: bool, v: &[f64]| {
        if has {
            v.iter().map(|&x| format!("{} ", g(x))).collect()
        } else {
            "notfound".to_owned()
        }
    };
    let mut t =
        "-------------------------------------------------\nDICOM meta-header\n\n".to_owned();
    let mut line = |name: &str, value: String| t += &format!("{name}{value}\n");
    line("file name\t\t\t", i.file.clone());
    line("Date and time", String::new());
    line("\tstudy date\t\t", or(p.study_date, text(&i.study_date)));
    line("\tstudy time\t\t", or(p.study_time, text(&i.study_time)));
    line("\tseries time\t\t", or(p.series_time, text(&i.series_time)));
    line(
        "\tacquisition time\t",
        or(p.acquisition_time, text(&i.acquisition_time)),
    );
    line("Identification", String::new());
    line("\tpatient name\t\t", or(p.patient, text(&i.patient)));
    line(
        "\tmanufacturer\t\t",
        or(p.manufacturer, text(&i.manufacturer)),
    );
    line("Dimensions", String::new());
    line("\tnumber of rows\t\t", or(p.rows, i.rows.to_string()));
    line(
        "\tnumber of columns\t",
        or(p.columns, i.columns.to_string()),
    );
    line("\tnumber of frames\t", i.n_frames.to_string());
    line("\tpixel width\t\t", or(p.xsize, g(i.xsize)));
    line("\tpixel height\t\t", or(p.ysize, g(i.ysize)));
    line(
        "\tslice thickness\t\t",
        or(p.thickness, g(i.slice_thickness)),
    );
    line("\tfield of view\t\t", g(i.field_of_view));
    line(
        "\timage number\t\t",
        or(p.image, i.image.to_string()) + " (might be not reliable)",
    );
    if p.syntax {
        line("\ttransfer syntax UID\t", text(&i.transfer_syntax));
    }
    line("Acquisition parameters", String::new());
    line("\techo time\t\t", or(p.echo_time, g(i.echo_time)));
    line(
        "\trepetition time\t\t",
        or(p.repetition_time, g(i.repetition_time)),
    );
    line(
        "\tinversion time\t\t",
        or(p.inversion_time, g(i.inversion_time)),
    );
    line("\techo number\t\t", or(p.echo, i.echo.to_string()));
    line("\tflip angle\t\t", or(p.flip_angle, g(i.flip_angle)));
    line("\tbits allocated\t\t", or(p.bits, i.bits.to_string()));
    line("Spatial information", String::new());
    line(
        "\tfirst image position\t",
        list(p.position, &i.first_position),
    );
    line(
        "\tlast image position\t",
        list(p.position, &i.last_position),
    );
    line("\timage orientation\t", list(p.orientation, &i.orientation));
    t + "-------------------------------------------------\n\n"
}
