// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The NIfTI-1 header of an image, its 348 bytes as dcm2niix fills them (`nifti_1_header`).

pub const UINT8: i16 = 2;
pub const INT16: i16 = 4;
pub const INT32: i16 = 8;
pub const FLOAT32: i16 = 16;
pub const FLOAT64: i16 = 64;
pub const RGB24: i16 = 128;
pub const UINT16: i16 = 512;

/// `session_error` of an image whose directions make no sense (dcm2niix's own use of the field).
pub(crate) const BAD_MATRIX: i16 = 1;

macro_rules! nifti_header {
    ($($(#[$d:meta])* $f:ident: $t:ty = $v:expr;)*) => {
        /// A NIfTI-1 header, every field in the file's order.
        #[derive(Clone, Debug, PartialEq)]
        pub struct NiftiHeader { $($(#[$d])* pub $f: $t,)* }

        impl Default for NiftiHeader {
            fn default() -> NiftiHeader {
                NiftiHeader { $($f: $v,)* }
            }
        }

        impl NiftiHeader {
            /// The header as a little-endian file holds it.
            pub fn to_bytes(&self) -> [u8; 348] {
                let mut out = Vec::with_capacity(348);
                $(self.$f.put(&mut out, false);)*
                out.try_into().unwrap_or([0; 348])
            }

            /// The header with the highest byte of every number first.
            pub fn to_big_endian(&self) -> [u8; 348] {
                let mut out = Vec::with_capacity(348);
                $(self.$f.put(&mut out, true);)*
                out.try_into().unwrap_or([0; 348])
            }
        }
    };
}

trait Put {
    /// `big`: the highest byte first.
    fn put(&self, out: &mut Vec<u8>, big: bool);
}

macro_rules! put {
    ($($t:ty)*) => {$(
        impl Put for $t {
            fn put(&self, out: &mut Vec<u8>, big: bool) {
                out.extend(if big { self.to_be_bytes() } else { self.to_le_bytes() });
            }
        }
    )*};
}
put!(u8 i16 i32 f32);

impl<T: Put, const N: usize> Put for [T; N] {
    fn put(&self, out: &mut Vec<u8>, big: bool) {
        for v in self {
            v.put(out, big);
        }
    }
}

nifti_header! {
    sizeof_hdr: i32 = 348;
    data_type: [u8; 10] = [0; 10];
    db_name: [u8; 18] = [0; 18];
    extents: i32 = 0;
    session_error: i16 = 0;
    regular: u8 = b'r';
    dim_info: u8 = 0;
    dim: [i16; 8] = [3, 1, 1, 1, 1, 1, 1, 1];
    intent_p1: f32 = 0.0;
    intent_p2: f32 = 0.0;
    intent_p3: f32 = 0.0;
    intent_code: i16 = 0;
    datatype: i16 = 0;
    /// Bits of a voxel.
    bitpix: i16 = 0;
    slice_start: i16 = 0;
    pixdim: [f32; 8] = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    /// Where the voxels begin: in the DICOM file, until the image is written.
    vox_offset: f32 = 0.0;
    scl_slope: f32 = 1.0;
    scl_inter: f32 = 0.0;
    slice_end: i16 = 0;
    slice_code: u8 = 0;
    /// Millimetres and seconds.
    xyzt_units: u8 = 10;
    cal_max: f32 = 0.0;
    cal_min: f32 = 0.0;
    slice_duration: f32 = 0.0;
    toffset: f32 = 0.0;
    glmax: i32 = 0;
    glmin: i32 = 0;
    descrip: [u8; 80] = [0; 80];
    aux_file: [u8; 24] = [0; 24];
    qform_code: i16 = 0;
    sform_code: i16 = 0;
    quatern_b: f32 = 0.0;
    quatern_c: f32 = 0.0;
    quatern_d: f32 = 0.0;
    qoffset_x: f32 = 0.0;
    qoffset_y: f32 = 0.0;
    qoffset_z: f32 = 0.0;
    srow_x: [f32; 4] = [0.0; 4];
    srow_y: [f32; 4] = [0.0; 4];
    srow_z: [f32; 4] = [0.0; 4];
    intent_name: [u8; 16] = [0; 16];
    magic: [u8; 4] = *b"n+1\0";
}

impl NiftiHeader {
    fn count(&self, from: usize, to: usize) -> usize {
        let dims = self.dim[from..=to].iter().filter(|&&d| d > 1);
        dims.map(|&d| d as usize).product()
    }

    /// Bytes of a voxel.
    pub fn voxel_bytes(&self) -> usize {
        usize::try_from(self.bitpix / 8).unwrap_or(0)
    }

    /// Bytes of a slice (a dimension below 1 counts as 1).
    pub fn slice_bytes(&self) -> usize {
        self.voxel_bytes() * self.count(1, 2)
    }

    /// Slices of all volumes.
    pub fn slices(&self) -> usize {
        self.count(3, 7)
    }

    /// Volumes.
    pub fn volumes(&self) -> usize {
        self.count(4, 7)
    }

    /// Bytes of the image.
    pub fn image_bytes(&self) -> usize {
        self.slice_bytes() * self.slices()
    }

    /// The three rows of the voxel-to-world matrix, with `0 0 0 1` below.
    pub fn sform(&self) -> [[f32; 4]; 4] {
        [self.srow_x, self.srow_y, self.srow_z, [0.0, 0.0, 0.0, 1.0]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout() {
        let h = NiftiHeader {
            dim: [3, 64, 64, 30, 1, 1, 1, 1],
            datatype: INT16,
            bitpix: 16,
            srow_x: [1.5, 0.0, 0.0, 0.0],
            ..NiftiHeader::default()
        };
        let b = h.to_bytes();
        assert_eq!(b[0..4], 348i32.to_le_bytes());
        assert_eq!(b[38], b'r');
        assert_eq!(b[40..44], [3, 0, 64, 0]);
        assert_eq!(b[70..74], [4, 0, 16, 0]);
        assert_eq!(b[280..284], 1.5f32.to_le_bytes());
        assert_eq!(&b[344..], b"n+1\0");
        assert_eq!((h.slice_bytes(), h.image_bytes()), (8192, 245760));
        let b = h.to_big_endian();
        assert_eq!(b[0..4], 348i32.to_be_bytes());
        assert_eq!(b[38..44], [b'r', 0, 0, 3, 0, 64]);
        assert_eq!(b[280..284], 1.5f32.to_be_bytes());
        assert_eq!(&b[344..], b"n+1\0");
    }
}
