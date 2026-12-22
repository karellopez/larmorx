// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer's `.xfm` reader (§45): MINC 1.5.1's, the main package's `larmorx_io::xfm`, with
//! what FreeSurfer's copy of it changes: linear transforms only, its own messages, a token ended
//! by a NUL byte, `~user` read as `.`, and its own inverse of a 4 x 4 matrix.

use larmorx_core::cfmt::Streams;
use larmorx_core::defects::Notices;
use larmorx_io::xfm::{
    Dialect, GeneralTransform, Transform, TransformData, TransformFileRead, TransformType,
    input_transform_file_ex,
};

use crate::mri::xform::{MincTransform, TransformKind};
use crate::process::Process;
use crate::sse::{div64, mul64, sub64};

/// FreeSurfer's copy of MINC's reader.
struct FreeSurferXfm;

/// The inverse of a 4 x 4 matrix as FreeSurfer computes it (§45), or why it has none: Gaussian
/// elimination with scaled partial pivoting, then back substitution.
pub fn invert_4x4(t: &Transform) -> Result<Transform, &'static str> {
    let mut a = *t;
    let mut inv = [[0.0f64; 4]; 4];
    let mut scale = [0.0f64; 4];
    for (i, row) in a.iter().enumerate() {
        inv[i][i] = 1.0;
        let mut most = row[0].abs();
        for v in &row[1..] {
            if v.abs() > most {
                most = v.abs();
            }
        }
        if most == 0.0 {
            return Err("Some row is all zeros");
        }
        scale[i] = div64(1.0, most);
    }
    for n in 0..3 {
        // the first row's entry first: a NaN there stays the pivot
        let mut p = n;
        let mut most = mul64(a[n][n], scale[n]).abs();
        for (r, row) in a.iter().enumerate().skip(n + 1) {
            let v = mul64(row[n], scale[r]).abs();
            if v > most {
                most = v;
                p = r;
            }
        }
        if most == 0.0 {
            return Err("Some col is all zeros");
        }
        a.swap(n, p);
        inv.swap(n, p);
        scale.swap(n, p);
        let one = div64(1.0, a[n][n]);
        let (row, inv_row) = (a[n], inv[n]);
        for k in n + 1..4 {
            let m = mul64(a[k][n], one);
            for (v, x) in a[k].iter_mut().zip(row).skip(n + 1) {
                *v = sub64(*v, mul64(m, x));
            }
            for (v, x) in inv[k].iter_mut().zip(inv_row) {
                *v = sub64(*v, mul64(m, x));
            }
        }
    }
    if a[3][3] == 0.0 {
        return Err("last col all zeros");
    }
    for n in (0..4).rev() {
        let mut row = inv[n];
        for k in n + 1..4 {
            for (v, x) in row.iter_mut().zip(inv[k]) {
                *v = sub64(*v, mul64(a[n][k], x));
            }
        }
        let one = div64(1.0, a[n][n]);
        inv[n] = row.map(|v| mul64(v, one));
    }
    Ok(inv)
}

impl Dialect for FreeSurferXfm {
    fn keyword_mismatch(
        &self,
        keyword: &[u8],
        got: Option<&[u8]>,
        _print_error_message: bool,
        streams: &mut dyn Streams,
    ) {
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        self.print_error(
            &format!(
                "Expected \"{} =\" got str:{}\n",
                text(keyword),
                got.map_or_else(|| "(null)".to_owned(), text)
            ),
            streams,
        );
    }

    fn user_home_directory(&self, _user: &[u8]) -> Option<Vec<u8>> {
        Some(b".".to_vec())
    }

    fn nul_ends_token(&self) -> bool {
        true
    }

    fn invert(&self, t: &Transform, streams: &mut dyn Streams) -> Option<Transform> {
        match invert_4x4(t) {
            Ok(i) => Some(i),
            Err(why) => {
                streams.out(&format!("invert_4x4_matrix failed, {why}\n"));
                None
            }
        }
    }

    fn transform_type(&self, name: &[u8], streams: &mut dyn Streams) -> Option<TransformType> {
        if name == b"Linear" {
            return Some(TransformType::Linear);
        }
        self.print_error(
            &format!(
                "input_transform(): invalid transform type {}.\n",
                String::from_utf8_lossy(name)
            ),
            streams,
        );
        None
    }

    fn bad_real(&self, token: &[u8], streams: &mut dyn Streams) {
        self.print_error(
            &format!("{} is not a valid double\n", String::from_utf8_lossy(token)),
            streams,
        );
    }
}

/// The reader's messages on the process's streams.
struct Out<'a>(&'a mut Process);

impl Streams for Out<'_> {
    fn out(&mut self, text: &str) {
        self.0.put_out(text.as_bytes());
    }
    fn err(&mut self, text: &str) {
        self.0.put_err(text.as_bytes());
    }
}

/// A transform's two matrices in the volume's form (`None` for a concatenation).
pub fn minc_transform(g: &GeneralTransform) -> Option<MincTransform> {
    let TransformData::Linear { forward, inverse } = &g.data else {
        return None;
    };
    let flat = |t: &Transform| {
        let mut m = [0.0; 16];
        for (i, v) in t.iter().flatten().enumerate() {
            m[i] = *v;
        }
        m
    };
    Some(MincTransform {
        kind: TransformKind::Linear,
        inverse_flag: g.inverse_flag,
        linear: flat(forward),
        inverse: flat(inverse),
    })
}

impl Process {
    /// `input_transform_file(name, &transform)` (§45): the status, what the call leaves in the
    /// caller's transform (none: untouched) and `errno` as its own file operations leave it.
    pub fn input_transform_file(&mut self, name: &[u8]) -> TransformFileRead {
        let mut notices = Notices::new(self.mode());
        let r = input_transform_file_ex(name, &FreeSurferXfm, &mut Out(self), &mut notices);
        for n in notices.as_slice() {
            self.note(n.defect, n.detail.clone());
        }
        if let Some(e) = r.errno {
            self.errno = e;
        }
        r
    }
}
