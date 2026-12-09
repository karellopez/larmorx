// SPDX-License-Identifier: Apache-2.0
//! Two helpers over gifticlib's image and data-array structures (`specs/freesurfer-io.md` §22),
//! on the main package's GIFTI port (`larmorx_io::gifti`): an empty data array added to an image
//! (`gifti_alloc_and_add_darray`) and one value of an array read as a double
//! (`gifti_get_DA_value_2D`), with FS-214 to FS-216. GIFTI's messages go to standard error. One
//! thread (§19).

use larmorx_core::cfmt::Streams;
use larmorx_core::defects::{FS_214, FS_215, FS_216};
use larmorx_io::gifti::{DataArray, Gifti, GiftiImage};

use crate::process::{Process, Stop};
use crate::sse;

/// gifticlib's data-type codes (the NIfTI codes) the value reader takes.
pub mod gii_types {
    pub const UINT8: i32 = 2;
    pub const INT16: i32 = 4;
    pub const INT32: i32 = 8;
    pub const FLOAT32: i32 = 16;
    pub const COMPLEX64: i32 = 32;
    pub const FLOAT64: i32 = 64;
    pub const INT8: i32 = 256;
    pub const UINT16: i32 = 512;
    pub const UINT32: i32 = 768;
}

/// A process's two streams as gifticlib's message streams.
struct ProcStreams<'a>(&'a mut Process);

impl Streams for ProcStreams<'_> {
    fn out(&mut self, text: &str) {
        self.0.put_out(text.as_bytes());
    }
    fn err(&mut self, text: &str) {
        self.0.put_err(text.as_bytes());
    }
}

/// The element's index (§22): `row x extent 1 + col` in row-major order (1), `row + col x
/// extent 0` in column-major order (2), in 64 bits (FS-216: FreeSurfer's product is 32 bits).
pub fn gii_element_index(ind_ord: i32, row: i32, col: i32, dim0: i32, dim1: i32) -> u64 {
    let (r, c) = (i64::from(row), i64::from(col));
    let i = if ind_ord == 1 {
        r * i64::from(dim1) + c
    } else {
        r + c * i64::from(dim0)
    };
    i as u64
}

impl Process {
    /// `gifti_alloc_and_add_darray(image)` (§22): the new last array of the image (every field
    /// 0, no data, no metadata), `None` for no image or a failed addition, after its message.
    pub fn gifti_alloc_and_add_darray<'a>(
        &mut self,
        g: &Gifti,
        image: Option<&'a mut GiftiImage>,
    ) -> Option<&'a mut DataArray> {
        self.gifti_alloc_and_add_darray_by(g, image, |g, im, out| g.add_empty_darray(im, 1, out))
    }

    /// [`Process::gifti_alloc_and_add_darray`] with gifticlib's addition given (its status: 0 when
    /// it added the array), so that an addition that fails for want of memory can be shown.
    pub fn gifti_alloc_and_add_darray_by<'a>(
        &mut self,
        g: &Gifti,
        image: Option<&'a mut GiftiImage>,
        add: impl FnOnce(&Gifti, &mut GiftiImage, &mut dyn Streams) -> i32,
    ) -> Option<&'a mut DataArray> {
        let Some(im) = image else {
            self.put_err(b"** gifti_alloc_and_add_darray: NULL image\n");
            return None;
        };
        if add(g, im, &mut ProcStreams(self)) != 0 {
            self.put_err(b"** gifti_alloc_and_add_darray: gifti_add_empty_darray failed\n");
            return None;
        }
        let n = usize::try_from(im.num_da).ok()?.checked_sub(1)?;
        im.darray.get_mut(n)?.as_mut()
    }

    /// `gifti_get_DA_value_2D(array, row, col)` (§22): the value as a double; each failure ends
    /// the program (status 1) after its message. FS-214, FS-215, FS-216.
    pub fn gifti_get_da_value_2d(
        &mut self,
        da: Option<&DataArray>,
        row: i32,
        col: i32,
    ) -> Result<f64, Stop> {
        let fail = |p: &mut Process, msg: String| -> Result<f64, Stop> {
            p.put_err(msg.as_bytes());
            Err(Stop::Exit(1))
        };
        let Some(da) = da else {
            return fail(
                self,
                "** gifti_get_DA_value_2D, invalid params: data=(nil)\n".to_owned(),
            );
        };
        let Some(data) = da.data.as_deref() else {
            self.note(
                &FS_214,
                "an array without data reported as data=(nil) (FreeSurfer prints the array's memory address)",
            );
            return fail(
                self,
                "** gifti_get_DA_value_2D, invalid params: data=(nil)\n".to_owned(),
            );
        };
        let dim0 = da.dims[0];
        let dim1 = match da.num_dim {
            1 => {
                if col != 0 {
                    return fail(
                        self,
                        format!(
                            "** gifti_get_DA_value_2D, array dim is 1 but trying to access 2D data element (col={col})\n"
                        ),
                    );
                }
                1
            }
            2 => da.dims[1],
            n => {
                return fail(
                    self,
                    format!("** gifti_get_DA_value_2D, array dim is {n}\n"),
                );
            }
        };
        if da.ind_ord != 1 && da.ind_ord != 2 {
            return fail(
                self,
                format!(
                    "** gifti_get_DA_value_2D, unknown ind_ord: {}\n",
                    da.ind_ord
                ),
            );
        }
        if row < 0 || row >= dim0 || col < 0 || col >= dim1 {
            return fail(
                self,
                format!(
                    "** gifti_get_DA_value_2D, invalid params: dim0_index={row} (max={dim0}), dim1_index={col} (max={dim1})\n"
                ),
            );
        }
        let idx = gii_element_index(da.ind_ord, row, col, dim0, dim1);
        if idx >= 1 << 31 {
            self.note(
                &FS_216,
                format!(
                    "element {idx} addressed in 64 bits (FreeSurfer's 32-bit index reads another place)"
                ),
            );
        }
        let read = |size: u64| -> [u8; 8] {
            let mut b = [0u8; 8];
            let from = idx.saturating_mul(size);
            for (k, slot) in b.iter_mut().enumerate().take(size as usize) {
                if let Some(&x) = usize::try_from(from + k as u64)
                    .ok()
                    .and_then(|i| data.get(i))
                {
                    *slot = x;
                }
            }
            b
        };
        use gii_types as t;
        let v = match da.datatype {
            t::UINT8 => f64::from(read(1)[0]),
            t::INT16 => {
                let b = read(2);
                f64::from(i16::from_le_bytes([b[0], b[1]]))
            }
            t::INT32 => {
                let b = read(4);
                f64::from(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            }
            t::FLOAT32 => {
                let b = read(4);
                sse::widen(f32::from_bits(u32::from_le_bytes([b[0], b[1], b[2], b[3]])))
            }
            t::FLOAT64 => f64::from_bits(u64::from_le_bytes(read(8))),
            t::INT8 => f64::from(read(1)[0] as i8),
            t::UINT16 => {
                let b = read(2);
                f64::from(u16::from_le_bytes([b[0], b[1]]))
            }
            t::UINT32 => {
                let b = read(4);
                f64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            }
            t::COMPLEX64 if self.mode().reproduce() => {
                self.note(
                    &FS_215,
                    "a COMPLEX64 value read as an 8-byte double, as in FreeSurfer",
                );
                f64::from_bits(u64::from_le_bytes(read(8)))
            }
            other => {
                if other == t::COMPLEX64 {
                    self.note(
                        &FS_215,
                        "a COMPLEX64 value refused as a type it cannot convert (FreeSurfer reads it as an 8-byte double)",
                    );
                }
                return fail(
                    self,
                    format!(
                        "** gifti_get_DA_value_2D, unsupported type {other}-unknown, or can't convert to double\n"
                    ),
                );
            }
        };
        Ok(v)
    }
}
