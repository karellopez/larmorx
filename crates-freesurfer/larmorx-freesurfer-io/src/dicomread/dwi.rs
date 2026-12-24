// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The diffusion weighting a DICOM file says (`utils/DICOMRead.cpp`): `dcmGetDWIParams` (7007) with
//! `dcmGetDWIParamsSiemens` (7286), `dcmGetDWIParamsSiemensAlt` (7431), `dcmGetDWIParamsPhilips`
//! (7078), `dcmGetDWIParamsGE` (7168), `dcmImageDirCosObject` (7568) and `ImageDirCos2Slice` (7639).

use larmorx_core::cfmt;
use larmorx_core::cscan::sscanf_f64;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply_d};
use larmorx_freesurfer_core::matrix_ops::matrix_inverse;
use larmorx_freesurfer_core::sse;

use super::object::{Reader, c_text};
use super::siemens::text;

/// A b-value and its direction in RAS, or FreeSurfer's error number.
type Weighting = Result<(f64, [f64; 3]), i32>;

/// `dcmGetDWIParams` of the open file: by its manufacturer (0008,0070).
pub fn dwi_params(r: &mut Reader) -> Result<Weighting, Fatal> {
    let Some(maker) = r.value(0x8, 0x70) else {
        return Ok(Err(10));
    };
    let element = maker;
    let maker = element.text().to_vec();
    let read = if maker.eq_ignore_ascii_case(b"SIEMENS") || maker.eq_ignore_ascii_case(b"SIEMENS ")
    {
        siemens_dwi(r)?
    } else if maker == b"GE MEDICAL SYSTEMS" {
        ge_dwi(r)
    } else if maker == b"Philips Medical Systems " {
        philips_dwi(r)
    } else {
        r.say(&format!(
            "ERROR: don't know how to get DWI parameters from --{}--",
            text(&maker)
        ));
        return Ok(Err(1));
    };
    let (mut b, mut v) = match read {
        Ok(x) => x,
        Err(e) => return Ok(Err(e)),
    };
    r.release(&element);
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
fn siemens_dwi(r: &mut Reader) -> Result<Weighting, Fatal> {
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
    for (k, x) in (1..).zip(v) {
        d.set_relt(k, 1, x as f32);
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
    for d in v.as_chunks_mut::<3>().0 {
        let rms = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        d[0] = sse::div64(d[0], -rms);
        d[1] = sse::div64(d[1], -rms);
        d[2] = sse::div64(d[2], rms);
    }
    show(r, "CON", &v);
    r.release(&x);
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

/// `dcmGetDWIParamsPhilips`: (0018,9087) and (0018,9089); a file without the first is not weighted,
/// unless `FS_LOAD_DWI` is set and not `0`.
fn philips_dwi(r: &mut Reader) -> Weighting {
    let forced = matches!(r.var("FS_LOAD_DWI").as_deref(), Some(s) if s != "0");
    let Some(b) = r.value(0x18, 0x9087) else {
        return if forced { Err(7) } else { Ok((0.0, [0.0; 3])) };
    };
    let Some(d) = r.value(0x18, 0x9089) else {
        return Err(9);
    };
    Ok((b.fd(0), [-d.fd(0), -d.fd(1), d.fd(2)]))
}

/// `dcmGetDWIParamsGE`: the first number of (0043,1039), and (0019,10bb), (0019,10bc), (0019,10bd).
fn ge_dwi(r: &mut Reader) -> Weighting {
    let number = |r: &mut Reader, group: u16, element: u16| {
        let v = r.value(group, element).ok_or(7)?;
        let s: Vec<u8> = v
            .text()
            .iter()
            .map(|&c| if c == b'\\' { b' ' } else { c })
            .collect();
        Ok::<f64, i32>(sscanf_f64(&s).unwrap_or(0.0))
    };
    let b = number(r, 0x43, 0x1039)?;
    let x = number(r, 0x19, 0x10bb)?;
    let y = number(r, 0x19, 0x10bc)?;
    let z = number(r, 0x19, 0x10bd)?;
    Ok((b, [-x, -y, z]))
}
