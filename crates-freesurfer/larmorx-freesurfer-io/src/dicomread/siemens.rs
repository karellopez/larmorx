// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A Siemens DICOM series as a volume (`utils/DICOMRead.cpp`): `sdcmLoadVolume` (89), the files of
//! the series (`ScanSiemensSeries` 3205, `ReadSiemensSeries` 3119), what each file says
//! (`GetSDCMFileInfo` 2321, `sdcmIsMosaic` 2171, `sdcmSliceDirCos` 2110, `DumpSDCMFileInfo` 2664),
//! their order (`CompareSDCMFileInfo` 3353) and runs (`sdfiAssignRunNo2` 3439), the geometry
//! (`sdfiFixImagePosition` 3915, `sdfiVolCenter` 4002, `sdfiIsSliceOrderReversed` 4077), the
//! scanner's version (`sdcmExtractNumarisVer` 2890), the automatic alignment
//! (`sdcmAutoAlignMatrix` 1110) and the diffusion weighting (`dcmGetDWIParams` 7007,
//! `dcmGetDWIParamsSiemens` 7286, `dcmGetDWIParamsSiemensAlt` 7431, `dcmImageDirCosObject` 7568,
//! `ImageDirCos2Slice` 7639).
//!
//! Compressed pixel data (JPEG, run lengths) end the run (FS-2134): FreeSurfer's command for
//! dcmtk's programs is one that Ubuntu's `sh` refuses, so it never reads them either.

use std::io::Write;
use std::path::Path;

use larmorx_core::cfmt;
use larmorx_core::cscan::{sscanf_f32, sscanf_f64, sscanf_i32};
use larmorx_core::defects::{
    FS_2015, FS_2016, FS_2017, FS_2019, FS_2130, FS_2131, FS_2132, FS_2133, FS_2134,
};
use larmorx_freesurfer_core::diag::BUILD_ROOT;
use larmorx_freesurfer_core::fsenv::{BVEC_SPACE_SCANNER, BVEC_SPACE_VOXEL, fsenv_getenv};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply, matrix_multiply_d};
use larmorx_freesurfer_core::matrix_ops::{matrix_inverse, matrix_print, matrix_subtract};
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::utils::{deblank, resolve};
use larmorx_freesurfer_mri::mri::{
    MRI_FLOAT, MRI_SHORT, Mri, mri_alloc_header, mri_alloc_sequence, mri_copy_header,
};
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;

use super::object::{Reader, c_text, scan_floats};
use crate::colortab::ctab_read_ascii;
use crate::dti::{dti_bvec_change_space, dti_parse_pulse_seq_name};
use crate::fio::{fio_basename, fio_dirname};
use crate::mosaic::vol_ss2_mos_ss;

/// The transfer syntaxes of compressed pixel data, by their first 19 bytes.
const JPEG: &[u8] = b"1.2.840.10008.1.2.4";
const RUN_LENGTHS: &[u8] = b"1.2.840.10008.1.2.5";

/// `SDCMFILEINFO`: what one file says.
#[derive(Clone, Debug, Default)]
struct Info {
    file: String,
    patient: Vec<u8>,
    study_date: Vec<u8>,
    study_time: Vec<u8>,
    series_time: Vec<u8>,
    acquisition_time: Vec<u8>,
    pulse_sequence: Vec<u8>,
    protocol: Vec<u8>,
    ph_enc_dir: Vec<u8>,
    numaris_ver: Vec<u8>,
    scanner_model: Vec<u8>,
    transfer_syntax: Vec<u8>,
    echo_no: i32,
    flip_angle: f32,
    echo_time: f32,
    repetition_time: f32,
    inversion_time: f32,
    field_strength: f32,
    ph_enc_fov: f32,
    readout_fov: f32,
    series_no: i32,
    run_no: i32,
    image_no: i32,
    image_rows: i32,
    image_cols: i32,
    img_pos: [f32; 3],
    l_repetitions: i32,
    slice_array_size: i32,
    vc: [f32; 3],
    vr: [f32; 3],
    vs: [f32; 3],
    vol_res: [f32; 3],
    vol_dim: [i32; 3],
    vol_center: [f32; 3],
    is_mosaic: i32,
    n_frames: i32,
    error_flag: bool,
    slice_scale_factor: f64,
    use_slice_scale_factor: bool,
    bval: f64,
    bvec: [f64; 3],
    largest_value: f32,
    rescale_intercept: f64,
    rescale_slope: f64,
    bits: u16,
}

/// `%s` of a C string.
fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(c_text(b)).into_owned()
}

/// `sdcmLoadVolume(dcmfile, LoadVolume, nthonly)`: the Siemens series `file` belongs to (the files
/// of its folder with its series number, or `SDCMListFile`'s), or its header alone.
#[allow(clippy::too_many_arguments)]
pub fn load_volume(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    file: &str,
    load: bool,
    nthonly: i32,
) -> Result<Option<Mri>, Fatal> {
    let mut r = Reader::new(g, out, err, env, dir);
    let v = Loader {
        slice_dir_cos_present: false,
    }
    .load(&mut r, file, load, nthonly);
    r.close();
    v
}

struct Loader {
    /// `sliceDirCosPresent`: whether the last file read had a slice direction in its protocol.
    slice_dir_cos_present: bool,
}

impl Loader {
    fn load(
        &mut self,
        r: &mut Reader,
        file: &str,
        load: bool,
        nthonly: i32,
    ) -> Result<Option<Mri>, Fatal> {
        r.say("Starting sdcmLoadVolume()");
        let files = match r.g.dicom.reader.list_file.clone() {
            Some(list) => read_series(r, &list, file)?,
            None => scan_series(r, file)?,
        };
        let Some(files) = files else {
            r.report("ERROR: could not find any files (SeriesList==NULL)");
            return Ok(None);
        };
        if files.is_empty() {
            r.report("ERROR: could not find any files (nlist==0)");
            return Ok(None);
        }
        r.say("INFO: loading series header info.");
        let infos = self.series_info(r, &files)?;
        let Some(mut list) = infos else {
            r.g.notices.add(
                &FS_2015,
                "sdcmLoadVolume: a file's header did not read: FreeSurfer crashes",
            );
            if r.g.notices.reproduce() {
                return Err(Fatal::Exit(139));
            }
            r.report("ERROR: could not read the series");
            return Ok(None);
        };
        r.say("INFO: sorting.");
        sort(r, &mut list);
        assign_run_no2(r, &mut list)?;

        let mut nlist = list.len();
        let first = usize::try_from(nthonly).unwrap_or(0);
        if first >= nlist {
            r.g.notices.add(
                &FS_2016,
                format!("sdcmLoadVolume: frame {nthonly} of a series of {nlist} files"),
            );
            if r.g.notices.reproduce() {
                return Err(Fatal::Exit(139));
            }
            r.say(&format!(
                "ERROR: only has {nlist} files (0 - {}) but called for {nthonly}",
                nlist - 1
            ));
            return Ok(None);
        }
        r.g.dicom.reader.first_file = list[first].file.clone();

        if !self.slice_dir_cos_present {
            r.say("");
            let name = list[0].file.clone();
            r.say(&format!("WARNING: file {name} does not contain a Siemens ASCII header\nhas this file been anonymized?"));
            if list[0].is_mosaic != 0 {
                r.say("ERROR: cannot unpack mosiacs without ASCII header");
                return Err(Fatal::Exit(1));
            }
            r.say("Proceeding as best as I can ... \n");
            slice_direction_from_ends(r, &mut list, first);
        }
        fix_image_position(r, &mut list[first])?;
        vol_center(&mut list[first]);

        let sdfi = list[first].clone();
        let [ncols, nrows, nslices] = sdfi.vol_dim;
        let nframes = sdfi.n_frames;
        let mosaic = sdfi.is_mosaic != 0;
        if nthonly >= 0 && nthonly > nframes - 1 {
            r.say(&format!(
                "ERROR: only has {nframes} frames (0 - {}) but called for {nthonly}",
                nframes - 1
            ));
            return Ok(None);
        }
        r.say(&format!(
            "INFO: ({ncols:>3} {nrows:>3} {nslices:>3}), nframes = {nframes}, ismosaic={}",
            sdfi.is_mosaic
        ));

        let (mtype, rescale) = output_type(r, &list, &sdfi);
        let frames = if load && nthonly >= 0 { 1 } else { nframes };
        let mut vol = if load {
            mri_alloc_sequence(r.g, r.out, r.err, ncols, nrows, nslices, mtype, frames)?
        } else {
            mri_alloc_header(r.g, r.out, r.err, ncols, nrows, nslices, mtype, frames)?
        };
        header(r, &sdfi, &mut vol);
        vol.auto_align = self.auto_align(r, file)?;
        if !load {
            return Ok(Some(vol));
        }

        let dump = dump_info(&sdfi);
        let _ = r.out.write_all(dump.as_bytes());
        let expected = i64::from(nslices) * i64::from(nframes);
        if nlist as i64 > expected {
            r.report(&format!(
                "ERROR: nlist ({nlist}) > nslices ({nslices}) x frames ({nframes})\nERROR: dump file list into fileinfo.txt.\nERROR: check for consistency"
            ));
            let all: String = list.iter().map(dump_info).collect();
            let _ = std::fs::write(resolve(r.dir, "./fileinfo.txt"), all);
            r.report("ERROR: set nlist = nslices*nframes.");
            nlist = expected.max(0) as usize;
        }
        r.say(&format!(
            "UseSliceScaleFactor {} (slice 0: {})",
            i32::from(list[0].use_slice_scale_factor),
            cfmt::g(list[0].slice_scale_factor, 6)
        ));
        let dwi = list[..nlist].iter().any(|i| i.bval > 0.0);
        r.say(&format!("IsDWI = {}", i32::from(dwi)));
        if dwi {
            vol.bvals = Some(Matrix::real(nframes, 1));
            vol.bvecs = Some(Matrix::real(nframes, 3));
            vol.bvec_space = if r.var("FS_dcmGetDWIParamsSiemens_VoxelSpace").is_none() {
                BVEC_SPACE_SCANNER
            } else {
                BVEC_SPACE_VOXEL
            };
        }
        let fsenv = fsenv_getenv(r.g, r.env, r.dir, &mut *r.out, |g, out, f| {
            ctab_read_ascii(g, out, &mut *r.err, r.dir, f)
        });

        let (mut slice, mut frame) = (0, 0);
        for (n, info) in list[..nlist].iter().enumerate() {
            let pixels = pixels(r, info, if mosaic { &sdfi } else { info })?;
            let Some(pixels) = pixels else {
                return Ok(None);
            };
            let value = |i: usize| -> f64 {
                let v = f64::from(pixels.get(i).copied().unwrap_or(0));
                let v = if info.use_slice_scale_factor {
                    v / info.slice_scale_factor
                } else {
                    v
                };
                if rescale {
                    v * info.rescale_slope + info.rescale_intercept
                } else {
                    v
                }
            };
            if mosaic {
                frame = n as i32;
            }
            let to = if nthonly < 0 {
                Some(frame)
            } else if frame == nthonly {
                Some(0)
            } else {
                None
            };
            if mosaic {
                if nthonly >= 0 && nlist > 1 && n == 0 {
                    r.g.notices.add(
                        &FS_2017,
                        format!("sdcmLoadVolume: frame {nthonly} of a mosaic series alone"),
                    );
                    if r.g.notices.reproduce() {
                        return Err(Fatal::Exit(139));
                    }
                }
                if let Some(f) = to {
                    untile(r, &sdfi, &mut vol, f, &value)?;
                }
            } else if let Some(f) = to {
                for row in 0..nrows {
                    for col in 0..ncols {
                        let i = row as usize * ncols as usize + col as usize;
                        let v = value(i) as f32;
                        mri_set_vox_val(r.g, r.err, &mut vol, col, row, slice, f, v, 0)?;
                    }
                }
            }
            if let (Some(b), Some(d)) = (vol.bvals.as_mut(), vol.bvecs.as_mut())
                && frame < nframes
            {
                b.set_relt(frame + 1, 1, info.bval as f32);
                for k in 0..3 {
                    d.set_relt(frame + 1, k as i32 + 1, info.bvec[k] as f32);
                }
            }
            if !mosaic {
                frame += 1;
                if frame >= nframes {
                    frame = 0;
                    slice += 1;
                }
            }
        }

        if self.slice_order_reversed(r, &list[0])? {
            r.say("INFO: detected a Siemens slice order reversal in mosaic, so\n      I'm going to reverse them back to their 'original' order.");
            vol = reversed(r, &vol)?;
        } else {
            r.say("INFO: no Siemens slice order reversal detected (good!). ");
        }
        if dwi {
            let space = fsenv.map_or(BVEC_SPACE_VOXEL, |f| f.desired_bvec_space);
            dti_bvec_change_space(r.g, r.out, r.err, &mut vol, space)?;
        }
        Ok(Some(vol))
    }

    /// `LoadSiemensSeriesInfo`: each file's [`Info`]; `None` when one does not read.
    fn series_info(
        &mut self,
        r: &mut Reader,
        files: &[String],
    ) -> Result<Option<Vec<Info>>, Fatal> {
        let mut list = Vec::with_capacity(files.len());
        for f in files {
            if !r.is_siemens(f)? {
                r.report(&format!("ERROR: {f} is not a Siemens DICOM File"));
                return Ok(None);
            }
            let Some(i) = self.file_info(r, f)? else {
                r.report(&format!("ERROR: reading {f} "));
                return Ok(None);
            };
            list.push(i);
        }
        r.report("");
        Ok(Some(list))
    }

    /// `GetSDCMFileInfo(file)`.
    fn file_info(&mut self, r: &mut Reader, file: &str) -> Result<Option<Info>, Fatal> {
        if !r.is_siemens(file)? {
            return Ok(None);
        }
        if !r.open(file) {
            return Err(Fatal::Exit(1));
        }
        let mut i = Info {
            file: file.to_owned(),
            transfer_syntax: r.string(0x2, 0x10).0,
            patient: r.string(0x10, 0x10).0,
            study_date: r.string(0x8, 0x20).0,
            study_time: r.string(0x8, 0x30).0,
            series_time: r.string(0x8, 0x31).0,
            acquisition_time: r.string(0x8, 0x32).0,
            scanner_model: r.string(0x8, 0x1090).0,
            numaris_ver: r.string(0x18, 0x1020).0,
            pulse_sequence: r.string(0x18, 0x24).0,
            protocol: r.string(0x18, 0x1030).0,
            slice_scale_factor: 1.0,
            rescale_slope: 1.0,
            ..Info::default()
        };
        if i.protocol.is_empty() {
            i.protocol = b"PROTOCOL_UNKOWN".to_vec();
        }
        // (a number that is missing keeps the one read before it: `ustmp`, `dtmp`)
        let mut us = 0u16;
        for (tag, what) in [(0x11, "Series"), (0x13, "Image")] {
            match r.us_from_string(0x20, tag) {
                Some(v) => us = v,
                None => {
                    r.say(&format!(
                        "WARNING: No {what} Number (20,{tag:x}) found in {file}"
                    ));
                    i.error_flag = true;
                }
            }
            if tag == 0x11 {
                i.series_no = i32::from(us);
                i.run_no = i.series_no - 1;
            } else {
                i.image_no = i32::from(us);
            }
        }
        if r.env.get("FS_NO_SLICE_SCALE_FACTOR").is_none() {
            let (s, found) = r.string(0x20, 0x4000);
            if found && s.starts_with(b"Scale Factor") {
                let third = s
                    .split(u8::is_ascii_whitespace)
                    .filter(|w| !w.is_empty())
                    .nth(2);
                if let Some(v) = third.and_then(sscanf_f64) {
                    i.slice_scale_factor = v;
                }
                i.use_slice_scale_factor = true;
            }
        }
        for (tag, to) in [
            (0x1052, &mut i.rescale_intercept),
            (0x1053, &mut i.rescale_slope),
        ] {
            let (s, found) = r.string(0x28, tag);
            if found && let Some(v) = sscanf_f64(&s) {
                *to = v;
            }
        }
        i.echo_no = i32::from(kept(r, "echo number", (0x18, 0x86), &mut us, |r, a, b| {
            r.us_from_string(a, b)
        }));
        let mut d = 0.0f64;
        if let Some(v) = r.double_from_string(0x18, 0x1020) {
            d = v;
        }
        i.flip_angle = match r.double_from_string(0x18, 0x1314) {
            Some(v) => {
                d = v;
                (f64::from(std::f64::consts::PI as f32) * v / 180.0) as f32
            }
            None => 0.0,
        };
        let number = |r: &mut Reader, a: u16, b: u16| r.double_from_string(a, b);
        i.echo_time = kept(r, "echo time", (0x18, 0x81), &mut d, number) as f32;
        i.field_strength = kept(r, "field strength", (0x18, 0x87), &mut d, number) as f32;
        i.inversion_time = match r.double_from_string(0x18, 0x82) {
            Some(v) => {
                d = v;
                v as f32
            }
            None => -1.0,
        };
        i.largest_value = r
            .element(file, 0x28, 0x107)?
            .map_or(0.0, |v| f32::from(v.us()));
        i.ph_enc_dir = deblank(&r.string(0x18, 0x1312).0);
        i.repetition_time = kept(r, "repetition time", (0x18, 0x80), &mut d, number) as f32;
        self.repetitions(r, file, &mut i)?;
        i.n_frames = i.l_repetitions + 1;
        if let Some(v) = r.ascii_ex(file, "sSliceArray.lSize")? {
            i.slice_array_size = sscanf_i32(&v).unwrap_or(0);
        }
        for (tag, to) in [
            ("sSliceArray.asSlice[0].dPhaseFOV", &mut i.ph_enc_fov),
            ("sSliceArray.asSlice[0].dReadoutFOV", &mut i.readout_fov),
        ] {
            if let Some(v) = r.ascii_ex(file, tag)? {
                *to = sscanf_f32(&v).unwrap_or(0.0);
            }
        }
        for rows in [true, false] {
            let n = r.rows_and_columns(file, rows)?;
            if n < 0 {
                r.say(&format!(
                    "WARNING: Could not determine number of image {} in {file}",
                    if rows { "rows" } else { "cols" }
                ));
                i.error_flag = true;
            }
            *(if rows {
                &mut i.image_rows
            } else {
                &mut i.image_cols
            }) = n;
        }
        i.bits = r.element(file, 0x28, 0x100)?.map_or(16, |v| v.us());
        r.image_position(file, &mut i.img_pos)?;
        let mut v = [0.0f32; 6];
        r.image_dir_cos(file, &mut v)?;
        i.vc.copy_from_slice(&v[..3]);
        i.vr.copy_from_slice(&v[3..]);
        let direction = self.slice_dir_cos(r, file, &mut i.vs)?;
        i.is_mosaic = is_mosaic(r, file, None)?;
        if !direction && i.is_mosaic == 0 {
            i.vs = cross(i.vc, i.vr);
        }
        r.vol_res(file, &mut i.vol_res)?;
        if i.is_mosaic != 0 {
            let mut size = [i.vol_dim[0], i.vol_dim[1], i.vol_dim[2], i.n_frames];
            is_mosaic(r, file, Some(&mut size))?;
            i.vol_dim.copy_from_slice(&size[..3]);
            i.n_frames = size[3];
        } else {
            i.vol_dim[0] = i.image_cols;
            i.vol_dim[1] = i.image_rows;
        }
        if r.var("FS_LOAD_DWI").as_deref() != Some("0") {
            match dwi_params(r)? {
                Ok((b, v)) => (i.bval, i.bvec) = (b, v),
                Err(e) => {
                    r.say(&format!(
                        "ERROR: GetSDCMFileInfo(): dcmGetDWIParams() {e}\nDICOM File: {file}\nbreak {BUILD_ROOT}/utils/DICOMRead.cpp:2636"
                    ));
                    return Ok(None);
                }
            }
        }
        r.close();
        Ok(Some(i))
    }

    /// `lRepetitions`: the protocol's, or from the diffusion directions of an old sequence.
    fn repetitions(&mut self, r: &mut Reader, file: &str, i: &mut Info) -> Result<(), Fatal> {
        if let Some(v) = r.ascii_ex(file, "lRepetitions")? {
            i.l_repetitions = sscanf_i32(&v).unwrap_or(0);
            return Ok(());
        }
        let directions = r.ascii(file, "sDiffusion.lDiffDirections")?;
        let b0 = r.ascii(file, "sWiPMemBlock.alFree[8]")?;
        if let (Some(d), Some(b)) = (directions, b0) {
            let d = sscanf_i32(&d).unwrap_or(0);
            let b = sscanf_i32(&b).unwrap_or(0);
            if d != b {
                r.g.notices.add(
                    &FS_2131,
                    format!("GetSDCMFileInfo: {d} directions and {b} volumes without weighting: FreeSurfer expects {}", d + d),
                );
            }
            i.l_repetitions = if r.g.notices.reproduce() { d } else { b } + d - 1;
            // (what it reads from the sequence's name is used by nothing)
            dti_parse_pulse_seq_name(r.g, &i.pulse_sequence, &mut 0.0, &mut 0);
        }
        Ok(())
    }

    /// `sdcmSliceDirCos(file, ...)`: the slices' unit direction in RAS from the protocol; whether it
    /// is there.
    fn slice_dir_cos(
        &mut self,
        r: &mut Reader,
        file: &str,
        v: &mut [f32; 3],
    ) -> Result<bool, Fatal> {
        for (k, name) in ["dSag", "dCor", "dTra"].iter().enumerate() {
            let tag = format!("sSliceArray.asSlice[0].sNormal.{name}");
            if let Some(s) = r.ascii_ex(file, &tag)? {
                scan_floats(r.g, &s, &mut v[k..=k]);
            }
        }
        if *v == [0.0; 3] {
            self.slice_dir_cos_present = false;
            return Ok(false);
        }
        v[0] = -v[0];
        v[1] = -v[1];
        let rms = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        for x in v.iter_mut() {
            *x /= rms;
        }
        self.slice_dir_cos_present = true;
        Ok(true)
    }

    /// `sdcmAutoAlignMatrix(file)`: the protocol's `sAutoAlign.dAAMatrix`.
    fn auto_align(&mut self, r: &mut Reader, file: &str) -> Result<Option<Matrix>, Fatal> {
        if r.ascii_ex(file, "sAutoAlign.dAAMatrix[15]")?.is_none() {
            return Ok(None);
        }
        r.say("AutoAlign matrix detected ");
        let mut m = Matrix::real(4, 4);
        for n in 0..16 {
            let v = r.ascii_ex(file, &format!("sAutoAlign.dAAMatrix[{n}]"))?;
            let v = v.and_then(|v| sscanf_f64(&v)).unwrap_or(0.0);
            m.set_relt(n / 4 + 1, n % 4 + 1, v as f32);
        }
        r.say("AutoAlign Matrix --------------------- ");
        let mut t: Vec<u8> = Vec::new();
        matrix_print(
            r.g,
            Some(&mut t as &mut dyn Write),
            r.out,
            r.err,
            Some(&m),
            5,
        );
        let _ = r.out.write_all(&t);
        r.say("");
        Ok(Some(m))
    }

    /// `sdfiIsSliceOrderReversed`: whether the protocol says that a mosaic's slices were turned
    /// along their main direction.
    fn slice_order_reversed(&mut self, r: &mut Reader, i: &Info) -> Result<bool, Fatal> {
        if i.is_mosaic == 0 {
            return Ok(false);
        }
        let mut turned = [false; 3];
        for (k, name) in ["Sag", "Cor", "Tra"].iter().enumerate() {
            let tag = format!("sSliceArray.ucImageNumb{name}");
            turned[k] = r.ascii(&i.file, &tag)?.is_some();
        }
        let [s, c, t] = turned.map(i32::from);
        r.say(&format!("sagrev = {s}, correv ={c}, trarev = {t}"));
        r.say(&format!(
            "Vs = {} {} {}",
            g6(i.vs[0]),
            g6(i.vs[1]),
            g6(i.vs[2])
        ));
        let a = i.vs.map(f32::abs);
        Ok((0..3).any(|k| turned[k] && (0..3).all(|j| j == k || a[k] > a[j])))
    }
}

/// `%g` of a `float`.
fn g6(x: f32) -> String {
    cfmt::g(f64::from(x), 6)
}

/// A number of the file, or without its element the one read before it (`reproduce`), 0 by default
/// (FS-2132).
fn kept<T: Copy + Default + PartialEq + std::fmt::Display>(
    r: &mut Reader,
    what: &str,
    tag: (u16, u16),
    last: &mut T,
    read: impl Fn(&mut Reader, u16, u16) -> Option<T>,
) -> T {
    if let Some(v) = read(r, tag.0, tag.1) {
        *last = v;
        return v;
    }
    if *last == T::default() {
        return *last;
    }
    r.g.notices.add(
        &FS_2132,
        format!("GetSDCMFileInfo: no {what}: FreeSurfer takes {last}"),
    );
    if r.g.notices.reproduce() {
        *last
    } else {
        T::default()
    }
}

/// The slices' direction from the image's two, left-handed: minus their cross product.
fn cross(c: [f32; 3], r: [f32; 3]) -> [f32; 3] {
    let [c, r] = [c, r].map(|v| v.map(f64::from));
    let z = [
        c[1] * r[2] - c[2] * r[1],
        c[2] * r[0] - c[0] * r[2],
        c[0] * r[1] - c[1] * r[0],
    ];
    z.map(|x| -x as f32)
}

/// The names in the list file `list` in the folder of `file` (`ReadSiemensSeries`), `file` added
/// when it is not among them.
fn read_series(r: &mut Reader, list: &str, file: &str) -> Result<Option<Vec<String>>, Fatal> {
    if !r.is_siemens(file)? {
        r.report(&format!(
            "ERROR (ReadSiemensSeries): {file} is not a Siemens DICOM file"
        ));
        return Ok(None);
    }
    let folder = fio_dirname(r.g, Some(file)).unwrap_or_default();
    let base = fio_basename(Some(file), None);
    let Ok(b) = std::fs::read(resolve(r.dir, list)) else {
        r.report(&format!("ERROR: could not open {list} for reading"));
        return Ok(None);
    };
    let names: Vec<String> = b
        .split(|c| c.is_ascii_whitespace() || *c == 0x0b)
        .filter(|w| !w.is_empty())
        .map(|w| fio_basename(Some(&String::from_utf8_lossy(w)), None).unwrap_or_default())
        .collect();
    if names.is_empty() {
        r.report(&format!("ERROR: no files found in {list}"));
        return Ok(None);
    }
    let add = !names.iter().any(|n| Some(n) == base.as_ref());
    if add {
        r.report("INFO: adding dcmfile to list.");
    }
    r.report(&format!(
        "INFO: found {} files in list file",
        names.len() + usize::from(add)
    ));
    let mut files: Vec<String> = names.iter().map(|n| format!("{folder}/{n}")).collect();
    if add {
        files.push(file.to_owned());
    }
    Ok(Some(files))
}

/// The Siemens files in the folder of `file` with its series number, by name (`ScanSiemensSeries`).
fn scan_series(r: &mut Reader, file: &str) -> Result<Option<Vec<String>>, Fatal> {
    if !r.is_siemens(file)? {
        r.report(&format!(
            "ERROR (ScanSiemensSeries): {file} is not a Siemens DICOM file"
        ));
        return Ok(None);
    }
    r.say("Getting Series No ");
    let series = r.series_no(file)?;
    if series == -1 {
        r.report(&format!("ERROR: reading series number from {file}"));
        return Ok(None);
    }
    r.say("Scanning Directory ");
    let folder = fio_dirname(r.g, Some(file)).unwrap_or_default();
    let Ok(entries) = std::fs::read_dir(resolve(r.dir, &folder)) else {
        r.report(&format!("WARNING: No files found in {folder}"));
        return Ok(None);
    };
    // (`scandir`'s list holds `.` and `..`; `alphasort` in the C locale: by the names' bytes)
    let mut names = vec![".".to_owned(), "..".to_owned()];
    names.extend(
        entries
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned()),
    );
    names.sort_unstable();
    r.report(&format!("INFO: Found {} files in {folder}", names.len()));
    r.report(&format!("INFO: Scanning for Series Number {series}"));
    let mut files = Vec::new();
    for n in names {
        let f = format!("{folder}/{n}");
        r.is_siemens(&f)?;
        if r.is_siemens(&f)? && r.series_no(&f)? == series {
            files.push(f);
        }
    }
    r.report(&format!("INFO: found {} files in series", files.len()));
    Ok((!files.is_empty()).then_some(files))
}

/// `CompareSDCMFileInfo`: by series, place along the slices' direction (not between mosaics), image
/// number, echo.
fn compare(r: &mut Reader, a: &Info, b: &Info) -> i32 {
    if a.error_flag {
        return -1;
    }
    if b.error_flag {
        return 1;
    }
    let by = |x: i32, y: i32| match x.cmp(&y) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    };
    let c = by(a.series_no, b.series_no);
    if c != 0 {
        return c;
    }
    if a.is_mosaic == 0 || b.is_mosaic == 0 {
        let mut dv = [0.0f32; 3];
        let mut sum = 0.0f32;
        for (k, d) in dv.iter_mut().enumerate() {
            *d = b.img_pos[k] - a.img_pos[k];
            sum += *d * *d;
        }
        let length = sum.sqrt();
        let mut dot = 0.0f32;
        for (k, d) in dv.iter().enumerate() {
            dot += d / length * a.vs[k];
        }
        if f64::from(dot) > 0.5 {
            return -1;
        }
        if f64::from(dot) < -0.5 {
            return 1;
        }
    }
    let c = by(a.image_no, b.image_no);
    if c != 0 {
        return c;
    }
    let c = by(a.echo_no, b.echo_no);
    if c != 0 {
        return c;
    }
    r.say("WARNING: files are not found to be different and cannot be sorted");
    r.say(&format!("File1: {}", a.file));
    r.say(&format!("File2: {}", b.file));
    0
}

/// `SortSDCMFileInfo`: glibc's `qsort` of the list (a merge sort: the halves first, then merged,
/// the left one's element on a tie).
fn sort(r: &mut Reader, list: &mut Vec<Info>) {
    fn merge(r: &mut Reader, list: &[Info], order: &mut [usize]) {
        let n = order.len();
        if n < 2 {
            return;
        }
        let n1 = n / 2;
        let (a, b) = order.split_at_mut(n1);
        merge(r, list, a);
        merge(r, list, b);
        let mut merged = Vec::with_capacity(n);
        let (mut i, mut j) = (0, n1);
        while i < n1 && j < n {
            if compare(r, &list[order[i]], &list[order[j]]) <= 0 {
                merged.push(order[i]);
                i += 1;
            } else {
                merged.push(order[j]);
                j += 1;
            }
        }
        merged.extend_from_slice(&order[i..n1]);
        merged.extend_from_slice(&order[j..]);
        order.copy_from_slice(&merged);
    }
    let mut order: Vec<usize> = (0..list.len()).collect();
    merge(r, list, &mut order);
    *list = order.iter().map(|&k| list[k].clone()).collect();
}

/// `sdfiSameSlicePos`: whether two files' places differ by no more than `FS_SAME_SLICE_THRESH`
/// (1e-6) in each coordinate.
fn same_slice(r: &mut Reader, a: &Info, b: &Info) -> bool {
    if r.g.dicom.reader.same_slice_eps == 0.0 {
        let eps = match r.var("FS_SAME_SLICE_THRESH") {
            None => 0.000001,
            Some(s) => sscanf_f32(s.as_bytes()).unwrap_or(0.0),
        };
        r.g.dicom.reader.same_slice_eps = eps;
        r.say(&format!(
            "sdfiSameSlicePos() eps = {}",
            cfmt::f(f64::from(eps), 6)
        ));
    }
    let eps = r.g.dicom.reader.same_slice_eps;
    (0..3).all(|k| {
        let d = (a.img_pos[k] - b.img_pos[k]).abs();
        d <= eps || d.is_nan() || eps.is_nan()
    })
}

/// `sdfiAssignRunNo2`: the slices and frames of each run (its files share their run number: the
/// series').
fn assign_run_no2(r: &mut Reader, list: &mut [Info]) -> Result<(), Fatal> {
    let mut runs: Vec<i32> = Vec::new();
    let mut last = -1;
    for i in list.iter() {
        if i.run_no != last {
            last = i.run_no;
            runs.push(last);
        }
    }
    for run in &runs {
        r.report(&format!("RunNo = {run}"));
    }
    for (nth, &run) in runs.iter().enumerate() {
        let files: Vec<usize> = (0..list.len()).filter(|&k| list[k].run_no == run).collect();
        let n = files.len();
        let first = files[0];
        if list[first].is_mosaic != 0 {
            list[first].n_frames = n as i32;
            let expected = list[first].l_repetitions + 1;
            if n as i32 != expected {
                r.report(&format!(
                    "WARNING: Run {} appears to be truncated\n  Files Found: {n}, Files Expected (lRep+1): {expected}",
                    nth + 1
                ));
                let t = dump_info(&list[first]);
                let _ = r.err.write_all(t.as_bytes());
                if (n as i32) < expected {
                    list[first].error_flag = true;
                }
            }
        } else {
            let (mut k, mut slices, mut frames) = (0, 0, None);
            while k < n {
                let start = k;
                loop {
                    let at = k.min(n - 1);
                    if !same_slice(r, &list[files[start]].clone(), &list[files[at]].clone()) {
                        break;
                    }
                    k += 1;
                    if k >= n {
                        break;
                    }
                }
                let here = k - start;
                if here == 0 {
                    // a place that is not a number, or a threshold below 0: FreeSurfer never ends
                    return Err(Fatal::Exit(1));
                }
                let expected = *frames.get_or_insert(here);
                if here != expected {
                    r.report(&format!(
                        "WARNING: Run {run} appears to be truncated\n  Slice = {slices}, nthframe = {here}, nframes = {expected}, 0"
                    ));
                    list[first].error_flag = true;
                    break;
                }
                slices += 1;
            }
            list[first].vol_dim[2] = slices;
            list[first].n_frames = frames.unwrap_or(0) as i32;
        }
        let (d, f, e) = (
            list[first].vol_dim[2],
            list[first].n_frames,
            list[first].error_flag,
        );
        for &k in &files {
            list[k].vol_dim[2] = d;
            list[k].n_frames = f;
            list[k].error_flag = e;
        }
    }
    Ok(())
}

/// The slices' direction from the first file's place to the last one's, without a protocol
/// (FS-2133 for one place).
fn slice_direction_from_ends(r: &mut Reader, list: &mut [Info], first: usize) {
    let s = list[0].img_pos.map(f64::from);
    let e = list[list.len() - 1].img_pos.map(f64::from);
    let v: [f64; 3] = std::array::from_fn(|k| e[k] - s[k]);
    let d = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if d == 0.0 {
        r.g.notices.add(
            &FS_2133,
            "sdcmLoadVolume: every file at one place: FreeSurfer's slice direction is 0 / 0",
        );
        if !r.g.notices.reproduce() {
            return;
        }
    }
    list[first].vs = v.map(|x| (x / d) as f32);
}

/// `sdfiFixImagePosition`: a mosaic's first voxel from its first slice's centre in the protocol
/// (`FS_MOSAIC_FIX_NOASCII`: from the tile's place in the image).
fn fix_image_position(r: &mut Reader, i: &mut Info) -> Result<(), Fatal> {
    if i.is_mosaic == 0 {
        return Ok(());
    }
    let mut m = Matrix::real(3, 3);
    for k in 0..3 {
        let row = k as i32 + 1;
        m.set_relt(row, 1, i.vc[k] * i.vol_res[0]);
        m.set_relt(row, 2, i.vr[k] * i.vol_res[1]);
        m.set_relt(row, 3, i.vs[k] * i.vol_res[2]);
    }
    if r.env.get("FS_MOSAIC_FIX_NOASCII").is_some() {
        r.say("INFO: fixing mosaic center without using ASCII header");
        let mut shift = Matrix::real(3, 1);
        shift.set_relt(1, 1, (f64::from(i.image_cols - i.vol_dim[0]) / 2.0) as f32);
        shift.set_relt(2, 1, (f64::from(i.image_rows - i.vol_dim[1]) / 2.0) as f32);
        let moved = matrix_multiply_d(r.g, r.out, r.err, Some(&m), Some(&shift), None)?;
        let moved = moved.unwrap_new();
        for k in 0..3 {
            i.img_pos[k] += moved.relt(k as i32 + 1, 1);
        }
        return Ok(());
    }
    let mut centre = Matrix::real(3, 1);
    for (k, name) in ["dSag", "dCor", "dTra"].iter().enumerate() {
        let tag = format!("sSliceArray.asSlice[0].sPosition.{name}");
        if let Some(s) = r.ascii(&i.file, &tag)? {
            let v = sscanf_f32(&s).unwrap_or(0.0);
            let v = if k < 2 { -v } else { v };
            centre.set_relt(k as i32 + 1, 1, v);
        }
    }
    let mut half = Matrix::real(3, 1);
    half.set_relt(1, 1, (f64::from(i.vol_dim[0]) / 2.0) as f32);
    half.set_relt(2, 1, (f64::from(i.vol_dim[1]) / 2.0) as f32);
    let from = matrix_multiply(r.g, r.out, r.err, Some(&m), Some(&half), None)?.unwrap_new();
    let first = matrix_subtract(r.g, r.out, r.err, &centre, &from, None)?.unwrap_new();
    for k in 0..3 {
        i.img_pos[k] = first.relt(k as i32 + 1, 1);
    }
    Ok(())
}

/// `sdfiVolCenter`: the place of the voxel at half the volume's size.
fn vol_center(i: &mut Info) {
    let axes = [i.vc, i.vr, i.vs];
    let fov: [f32; 3] = std::array::from_fn(|k| i.vol_res[k] * i.vol_dim[k] as f32);
    for k in 0..3 {
        i.vol_center[k] = i.img_pos[k];
        for (axis, size) in axes.iter().zip(fov) {
            let half = f64::from(axis[k] * size) / 2.0;
            i.vol_center[k] = (f64::from(i.vol_center[k]) + half) as f32;
        }
    }
}

/// The volume's type and whether the rescaling (0028,1052), (0028,1053) is applied, with their
/// messages.
fn output_type(r: &mut Reader, list: &[Info], first: &Info) -> (i32, bool) {
    let mut mtype = if first.use_slice_scale_factor {
        MRI_FLOAT
    } else {
        MRI_SHORT
    };
    r.say(&format!(
        "sdfi->UseSliceScaleFactor {}",
        i32::from(first.use_slice_scale_factor)
    ));
    let mut rescale = true;
    let needed = list
        .iter()
        .any(|i| i.rescale_slope != 1.0 || i.rescale_intercept != 0.0);
    if !needed {
        rescale = false;
        r.say("INFO: rescale not needed");
    } else if r.var("FS_RESCALE_DICOM").as_deref() == Some("0") {
        r.say("INFO: nontrivial rescale factors are present but will not be applied because\nthe FS_RESCALE_DICOM environment variable is set to 0.\nIf you want to apply rescaling (intercept and slope), then unset that \nenvironment variable (or set it to non-zero) and re-run\n");
        rescale = false;
    }
    if rescale {
        r.say("INFO: applying rescale intercept and slope based on (0028,1052) (0028,1053).\n  If you do not want this, then set FS_RESCALE_DICOM to 0 and rerun.");
        mtype = MRI_FLOAT;
    }
    if list.iter().any(|i| i.largest_value >= 32768.0) {
        mtype = MRI_FLOAT;
    }
    r.say(&format!(
        "datatype = {mtype}, short={MRI_SHORT}, float={MRI_FLOAT}"
    ));
    (mtype, rescale)
}

/// The volume's header from the first file's.
fn header(r: &mut Reader, i: &Info, vol: &mut Mri) {
    [vol.vg.xsize, vol.vg.ysize, vol.vg.zsize] = i.vol_res;
    [vol.vg.x_r, vol.vg.x_a, vol.vg.x_s] = i.vc;
    [vol.vg.y_r, vol.vg.y_a, vol.vg.y_s] = i.vr;
    [vol.vg.z_r, vol.vg.z_a, vol.vg.z_s] = i.vs;
    [vol.vg.c_r, vol.vg.c_a, vol.vg.c_s] = i.vol_center;
    vol.vg.ras_good_flag = 1;
    vol.te = i.echo_time;
    vol.ti = i.inversion_time;
    vol.flip_angle = f64::from(i.flip_angle);
    vol.field_strength = i.field_strength;
    vol.tr = i.repetition_time;
    if i.is_mosaic != 0 {
        if let Some((maj, min, minmin)) = numaris_version(r, &i.numaris_ver) {
            r.say(&format!(
                "Numaris Version: {} Maj = {maj}, Min={min}, MinMin = {minmin} ",
                text(&i.numaris_ver)
            ));
            if min == 1 && minmin <= 6 && maj < 4 {
                r.say("Computing TR with number of slices");
                vol.tr = i.repetition_time * i.vol_dim[2] as f32;
            }
        }
        r.say(&format!(
            "Repetition Time = {}, TR = {} ms",
            g6(i.repetition_time),
            g6(vol.tr)
        ));
    }
    let pedir = c_text(&i.ph_enc_dir).to_ascii_uppercase();
    r.say(&format!("PE Dir {} {}", text(&i.ph_enc_dir), text(&pedir)));
    vol.pedir = Some(pedir);
}

/// `sdcmExtractNumarisVer`: the major, minor and next digit of a version like `4VA12B`, the last
/// word of (0018,1020); `None` after its message.
fn numaris_version(r: &mut Reader, s: &[u8]) -> Option<(i32, i32, i32)> {
    let whole = text(s);
    let s = c_text(s);
    let refuse = |r: &mut Reader, how: &str, why: &str| {
        r.say(&format!(
            "{how} parse NUMARIS version string {whole}\nfound in dicom tag 18,1020 ({why})"
        ));
        None
    };
    if s.len() < 6 {
        return refuse(r, "Cannot", "string len < 6");
    }
    let end = s.iter().rposition(|&c| c != b' ').map_or(0, |k| k + 1);
    if end == 0 {
        return refuse(r, "Could not", "all blanks");
    }
    let start = s[..end]
        .iter()
        .rposition(|&c| c == b' ')
        .map_or(0, |k| k + 1);
    let v = &s[start..end];
    if v.len() != 6 {
        return refuse(r, "Could not", &format!("len = {} != 6", v.len()));
    }
    if v[1] != b'V' || !matches!(v[2], b'A' | b'B') {
        return refuse(r, "Could not", "VA or VB not in 2nd and 3rd");
    }
    let digit = |k: usize| i32::from(v[k] as i8) - 48;
    Some((digit(0), digit(3), digit(4)))
}

/// `DumpSDCMFileInfo`.
fn dump_info(i: &Info) -> String {
    let s = |b: &[u8]| text(b);
    let v = |x: &[f32; 3]| {
        x.iter()
            .map(|&x| cfmt::pad(&cfmt::f(f64::from(x), 4), 8))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let degrees = f64::from(i.flip_angle) * 180.0 / std::f64::consts::PI;
    let [a, b, c] = i.vol_dim;
    let mut t = format!("FileName \t\t{}\nIdentification\n", i.file);
    for (name, x) in [
        ("NumarisVer        ", &i.numaris_ver),
        ("ScannerModel      ", &i.scanner_model),
        ("PatientName       ", &i.patient),
    ] {
        t += &format!("\t{name}{}\n", s(x));
    }
    t += "Date and time\n";
    for (name, x) in [
        ("StudyDate         ", &i.study_date),
        ("StudyTime         ", &i.study_time),
        ("SeriesTime        ", &i.series_time),
        ("AcqTime           ", &i.acquisition_time),
    ] {
        t += &format!("\t{name}{}\n", s(x));
    }
    t += "Acquisition parameters\n";
    for (name, x) in [
        ("PulseSeq          ", &i.pulse_sequence),
        ("Protocol          ", &i.protocol),
        ("PhEncDir          ", &i.ph_enc_dir),
    ] {
        t += &format!("\t{name}{}\n", s(x));
    }
    t += &format!("\tEchoNo            {}\n", i.echo_no);
    t += &format!("\tFlipAngle         {}\n", cfmt::g(degrees, 6));
    for (name, x) in [
        ("EchoTime          ", i.echo_time),
        ("InversionTime     ", i.inversion_time),
        ("RepetitionTime    ", i.repetition_time),
        ("PhEncFOV          ", i.ph_enc_fov),
        ("ReadoutFOV        ", i.readout_fov),
    ] {
        t += &format!("\t{name}{}\n", g6(x));
    }
    t += "Image information\n";
    for (name, x) in [
        ("RunNo             ", i.run_no),
        ("SeriesNo          ", i.series_no),
        ("ImageNo           ", i.image_no),
        ("NImageRows        ", i.image_rows),
        ("NImageCols        ", i.image_cols),
        ("NFrames           ", i.n_frames),
        ("SliceArraylSize   ", i.slice_array_size),
        ("IsMosaic          ", i.is_mosaic),
    ] {
        t += &format!("\t{name}{x}\n");
    }
    t += &format!("\tImgPos            {} \n", v(&i.img_pos));
    t += &format!("\tVolRes            {} \n", v(&i.vol_res));
    t += &format!("\tVolDim            {a:>3}      {b:>3}      {c:>3} \n");
    t += &format!("\tVc                {} \n", v(&i.vc));
    t += &format!("\tVr                {} \n", v(&i.vr));
    t += &format!("\tVs                {} \n", v(&i.vs));
    t += &format!("\tVolCenter         {} \n", v(&i.vol_center));
    t += &format!("\tTransferSyntaxUID {}\n", s(&i.transfer_syntax));
    t
}

/// `sdcmIsMosaic(file, ...)`: 1 for a mosaic (the images' number (0019,100a), or an image larger than
/// the field of view and the pixels' size say), 0, or -1; its columns, rows, slices and frames in
/// `size` (each kept where FreeSurfer returns before it).
fn is_mosaic(r: &mut Reader, file: &str, size: Option<&mut [i32; 4]>) -> Result<i32, Fatal> {
    if let Some(s) = r.var("SDCM_ISMOSAIC_OVERRIDE") {
        let v = sscanf_i32(s.as_bytes()).unwrap_or(0);
        r.say(&format!("Env Override: IsMosaic = {v}"));
        return Ok(v);
    }
    let Some(ped) = r.element(file, 0x18, 0x1312)? else {
        return Ok(0);
    };
    let ped = deblank(ped.text());
    let rows = r.rows_and_columns(file, true)?;
    if rows == -1 {
        return Ok(0);
    }
    let cols = r.rows_and_columns(file, false)?;
    if cols == -1 {
        return Ok(0);
    }
    let mut mosaic = 0;
    let mut images = 0;
    let (rows_expected, cols_expected);
    if let Some(v) = r.element(file, 0x19, 0x100a)? {
        mosaic = 1;
        images = i32::from(v.us());
        let side = f64::from(images).sqrt().ceil() as i32;
        if side == 0 {
            // (FreeSurfer divides by it: SIGFPE)
            return Err(Fatal::Exit(136));
        }
        (rows_expected, cols_expected) = (rows / side, cols / side);
    } else {
        let mut fov = [0.0f32; 2];
        for (k, name) in ["dPhaseFOV", "dReadoutFOV"].iter().enumerate() {
            let tag = format!("sSliceArray.asSlice[0].{name}");
            let Some(v) = r.ascii_ex(file, &tag)? else {
                return Ok(0);
            };
            fov[k] = sscanf_f32(&v).unwrap_or(0.0);
        }
        let mut res = [0.0f32; 3];
        if !r.vol_res(file, &mut res)? {
            return Ok(-1);
        }
        let [phase, readout] = fov;
        let (along_rows, along_cols) = if ped.starts_with(b"COL") {
            (phase, readout)
        } else {
            (readout, phase)
        };
        let count = |f: f32, d: f32| {
            larmorx_freesurfer_core::cstd::double_to_int_x86(f64::from((f / d).round_ties_even()))
        };
        (rows_expected, cols_expected) = (count(along_rows, res[1]), count(along_cols, res[0]));
    }
    if rows_expected != rows || cols_expected != cols {
        mosaic = 1;
        if let Some(size) = size {
            for (k, name, what, n) in [
                (1, "NROWS_OVERRIDE", "rows", rows_expected),
                (0, "NCOLS_OVERRIDE", "columns", cols_expected),
            ] {
                size[k] = overridden(r, name, what, size[k]).unwrap_or(n);
            }
            size[2] = match overridden(r, "NSLICES_OVERRIDE", "slices", size[2]) {
                Some(n) => n,
                None if images > 0 => images,
                None => match r.ascii_ex(file, "sSliceArray.lSize")? {
                    Some(v) => sscanf_i32(&v).unwrap_or(size[2]),
                    None => return Ok(0),
                },
            };
            let Some(v) = r.ascii_ex(file, "lRepetitions")? else {
                return Ok(0);
            };
            size[3] = sscanf_i32(&v).unwrap_or(size[3]).wrapping_add(1);
        }
    }
    Ok(mosaic)
}

/// The number of an environment variable that replaces a mosaic's, with its message.
fn overridden(r: &mut Reader, name: &str, what: &str, was: i32) -> Option<i32> {
    let v = r.var(name)?;
    let n = sscanf_i32(v.as_bytes()).unwrap_or(was);
    r.say(&format!("Overriding number of {what} with {n}"));
    Some(n)
}

/// The pixels of a file (7FE0,0010) as unsigned 16-bit numbers, enough for the image of `size`
/// (FS-2019, FS-2130); `None` when they are refused.
fn pixels(r: &mut Reader, i: &Info, size: &Info) -> Result<Option<Vec<u16>>, Fatal> {
    let syntax = c_text(&i.transfer_syntax);
    if syntax.starts_with(JPEG) || syntax.starts_with(RUN_LENGTHS) {
        r.say(if syntax.starts_with(JPEG) {
            "JPEG compressed, decompressing"
        } else {
            "RLE compressed, decompressing"
        });
        r.g.notices.add(
            &FS_2134,
            format!("sdcmLoadVolume: {} holds compressed pixel data", i.file),
        );
        r.report(&format!(
            "ERROR: {} holds compressed pixel data, which is not read",
            i.file
        ));
        return Err(Fatal::Exit(1));
    }
    if i.bits != 16 {
        r.g.notices.add(
            &FS_2130,
            format!(
                "sdcmLoadVolume: pixels of {} bits read as 16-bit numbers",
                i.bits
            ),
        );
        if !r.g.notices.reproduce() {
            r.say(&format!(
                "ERROR: {} has pixels of {} bits (only 16 are read)",
                i.file, i.bits
            ));
            return Ok(None);
        }
    }
    let Some(v) = r.element(&i.file, 0x7fe0, 0x10)? else {
        r.say(&format!("ERROR: reading pixel data from {}", i.file));
        return Err(Fatal::Exit(1));
    };
    r.close();
    let p: Vec<u16> = v
        .bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes(*b))
        .collect();
    let n = if size.is_mosaic != 0 {
        i64::from(size.image_cols) * i64::from(size.image_rows)
    } else {
        i64::from(i.image_cols) * i64::from(i.image_rows)
    };
    if (p.len() as i64) < n {
        r.g.notices.add(
            &FS_2019,
            format!("sdcmLoadVolume: {} pixels of {n}: the others 0", p.len()),
        );
    }
    Ok(Some(p))
}

/// A mosaic's tiles as the slices of frame `f`.
fn untile(
    r: &mut Reader,
    i: &Info,
    vol: &mut Mri,
    f: i32,
    value: &dyn Fn(usize) -> f64,
) -> Result<(), Fatal> {
    let [ncols, nrows, nslices] = i.vol_dim;
    for row in 0..nrows {
        for col in 0..ncols {
            for slice in 0..nslices {
                let (mut c, mut y, mut outside) = (0, 0, 0);
                let bad = vol_ss2_mos_ss(
                    r.g,
                    r.err,
                    col,
                    row,
                    slice,
                    ncols,
                    nrows,
                    i.image_cols,
                    i.image_rows,
                    &mut c,
                    &mut y,
                    Some(&mut outside),
                );
                if bad != 0 || outside != 0 {
                    return Err(Fatal::Exit(1));
                }
                let at = c as usize + y as usize * i.image_cols as usize;
                mri_set_vox_val(r.g, r.err, vol, col, row, slice, f, value(at) as f32, 0)?;
            }
        }
    }
    Ok(())
}

/// `MRIreverseSliceOrder(vol, NULL)`: the slices of every frame in the other order, the header and
/// the diffusion weighting kept.
fn reversed(r: &mut Reader, vol: &Mri) -> Result<Mri, Fatal> {
    let v = &vol.vg;
    let mut m = mri_alloc_sequence(
        r.g,
        r.out,
        r.err,
        v.width,
        v.height,
        v.depth,
        vol.mtype,
        vol.nframes,
    )?;
    mri_copy_header(r.g, r.out, r.err, vol, Some(&mut m))?;
    m.bvals = vol.bvals.clone();
    m.bvecs = vol.bvecs.clone();
    m.bvec_space = vol.bvec_space;
    let slice = v.width.max(0) as usize * v.height.max(0) as usize * vol.bytes_per_vox;
    let depth = v.depth.max(0) as usize;
    if let (Some(a), Some(b)) = (vol.chunk.as_ref(), m.chunk.as_mut())
        && slice > 0
        && depth > 0
    {
        for (a, b) in a
            .chunks_exact(slice * depth)
            .zip(b.chunks_exact_mut(slice * depth))
        {
            for (x, y) in a.chunks_exact(slice).zip(b.chunks_exact_mut(slice).rev()) {
                y.copy_from_slice(x);
            }
        }
    }
    Ok(m)
}

/// `dcmGetDWIParams` of the open Siemens file: the b-value and the direction in RAS, or FreeSurfer's
/// error number.
fn dwi_params(r: &mut Reader) -> Result<Result<(f64, [f64; 3]), i32>, Fatal> {
    let (mut b, mut v) = match siemens_dwi(r)? {
        Ok(x) => x,
        Err(e) => return Ok(Err(e)),
    };
    let rms = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let f6 = |x: f64| cfmt::f(x, 6);
    if b != 0.0
        && (v.iter().any(|x| x.abs() > 1.0) || (rms - 1.0).abs() > 0.001)
        && rms.abs() > 0.001
    {
        r.say(&format!(
            "{} {} {} {} {} ",
            f6(b),
            f6(v[0]),
            f6(v[1]),
            f6(v[2]),
            f6(rms)
        ));
        r.say("WARNING: These don't look like reasonable DWI params.");
    }
    if b == 0.0 {
        v = [0.0; 3];
        b = 0.0;
    }
    Ok(Ok((b, v)))
}

/// `dcmGetDWIParamsSiemens`: (0019,100c) and (0019,100e), else the words of (0029,1010).
fn siemens_dwi(r: &mut Reader) -> Result<Result<(f64, [f64; 3]), i32>, Fatal> {
    let (b, mut v) = match r.value(0x19, 0x100c) {
        None => siemens_dwi_alt(r),
        Some(x) => {
            let b = sscanf_f64(x.text()).unwrap_or(0.0);
            if b > 0.0 {
                let Some(d) = r.value(0x19, 0x100e) else {
                    return Ok(Err(7));
                };
                (b, [-d.fd(0), -d.fd(1), d.fd(2)])
            } else {
                (b, [0.0; 3])
            }
        }
    };
    if r.env.get("FS_dcmGetDWIParamsSiemens_VoxelSpace").is_none() {
        return Ok(Ok((b, v)));
    }
    r.say("dcmGetDWIParamsSiemens() attempting to convert to VoxelSpace");
    let Some(m) = direction_matrix(r)? else {
        return Ok(Err(9));
    };
    if b == 0.0 {
        v = [0.0; 3];
    }
    let inverse = matrix_inverse(r.g, r.out, r.err, Some(&m), None)?.into_new();
    let mut d = Matrix::real(3, 1);
    for k in 0..3 {
        d.set_relt(k as i32 + 1, 1, v[k] as f32);
    }
    let t = matrix_multiply_d(r.g, r.out, r.err, inverse.as_ref(), Some(&d), None)?;
    if let Some(t) = t.into_new() {
        v = [1, 2, 3].map(|k| f64::from(t.relt(k, 1)));
    }
    Ok(Ok((b, v)))
}

/// `dcmImageDirCosObject` and `ImageDirCos2Slice`: the image's directions and their cross product as
/// the columns of a matrix; `None` without them.
fn direction_matrix(r: &mut Reader) -> Result<Option<Matrix>, Fatal> {
    let Some(x) = r.value(0x20, 0x37) else {
        return Ok(None);
    };
    let s: Vec<u8> = x
        .text()
        .iter()
        .map(|&c| if c == b'\\' { b' ' } else { c })
        .collect();
    if x.text().iter().filter(|&&c| c == b'\\').count() != 5 {
        return Ok(None);
    }
    let mut v = [0.0f64; 6];
    for (k, w) in s
        .split(u8::is_ascii_whitespace)
        .filter(|w| !w.is_empty())
        .take(6)
        .enumerate()
    {
        v[k] = sscanf_f64(w).unwrap_or(0.0);
    }
    let show = |r: &mut Reader, name: &str, v: &[f64; 6]| {
        let f = v.map(|x| cfmt::f(x, 6));
        r.say(&format!(
            "{name}: {} {} {} : {} {} {}",
            f[0], f[1], f[2], f[3], f[4], f[5]
        ));
    };
    show(r, "RAW", &v);
    for d in v.chunks_exact_mut(3) {
        let rms = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        d[0] /= -rms;
        d[1] /= -rms;
        d[2] /= rms;
    }
    show(r, "CON", &v);
    let f = v.map(|x| x as f32);
    let (c, y) = ([f[0], f[1], f[2]], [f[3], f[4], f[5]]);
    let s = [
        c[1] * y[2] - c[2] * y[1],
        c[2] * y[0] - c[0] * y[2],
        c[0] * y[1] - c[1] * y[0],
    ];
    let mut m = Matrix::real(3, 3);
    for k in 0..3 {
        let row = k as i32 + 1;
        m.set_relt(row, 1, c[k]);
        m.set_relt(row, 2, y[k]);
        m.set_relt(row, 3, s[k]);
    }
    Ok(Some(m))
}

/// `dcmGetDWIParamsSiemensAlt` (only with `FS_ALLOW_DWI_SIEMENS_ALT`, not `0`): the numbers after the
/// words `B_value` and `DiffusionGradientDirection` in (0029,1010), when they are reasonable.
fn siemens_dwi_alt(r: &mut Reader) -> (f64, [f64; 3]) {
    let none = (0.0, [0.0; 3]);
    if !matches!(r.var("FS_ALLOW_DWI_SIEMENS_ALT").as_deref(), Some(s) if s != "0") {
        return none;
    }
    let Some(x) = r.value(0x29, 0x1010) else {
        return none;
    };
    let s = &x.bytes;
    let len = s.len();
    let at = |k: usize| s.get(k).copied().unwrap_or(0);
    let word_is = |k: usize, w: &[u8]| {
        c_text(&s[k..])
            .split(u8::is_ascii_whitespace)
            .next()
            .is_some_and(|x| x == w)
    };
    let (mut b, mut v) = (0.0f64, [0.0f64; 3]);
    let (mut has_b, mut directions) = (false, 0);
    let mut n = 0;
    while n < len {
        let mut c = at(n);
        if c == b'B' && word_is(n, b"B_value") {
            let mut m = n;
            while m < len {
                c = at(m);
                if c.is_ascii_digit() {
                    b = sscanf_f64(c_text(&s[m..])).unwrap_or(b);
                    has_b = true;
                    break;
                }
                m += 1;
            }
            while c.is_ascii_digit() || c == b'.' {
                if m >= len {
                    break;
                }
                m += 1;
                c = at(m);
            }
            n = m;
        }
        if c == b'D' && n < len && word_is(n, b"DiffusionGradientDirection") {
            let numeric = |c: u8| c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.');
            let mut val = 0.0;
            for (k, x) in v.iter_mut().enumerate() {
                let mut m = n;
                while m < len {
                    c = at(m);
                    if numeric(c) {
                        val = sscanf_f64(c_text(&s[m..])).unwrap_or(val);
                        *x = if k < 2 { -val } else { val };
                        directions += 1;
                        break;
                    }
                    m += 1;
                }
                while numeric(c) {
                    if m >= len {
                        break;
                    }
                    m += 1;
                    c = at(m);
                }
                n = m;
            }
        }
        n += 1;
    }
    let rms = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if !has_b
        || directions != 3
        || b == 0.0
        || v.iter().any(|x| x.abs() > 1.0)
        || (rms - 1.0).abs() > 0.001
    {
        return none;
    }
    (b, v)
}
