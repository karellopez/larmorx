// SPDX-License-Identifier: Apache-2.0
//! A person's or a template's surface: positions, triangles, and GIFTI files of them.

use std::path::Path;

use larmorx_core::cfmt::Silent;
use larmorx_core::defects::Notices;
use larmorx_io::gifti::{CoordSystem, DataArray, Gifti, Gifticlib, GiftiImage, NvPairs};

use crate::Error;
use crate::vec3::V3;

const POINTSET: i32 = 1008;
const TRIANGLE: i32 = 1009;
const INT32: i32 = 8;
const FLOAT32: i32 = 16;
const FLOAT64: i32 = 64;

/// A triangle mesh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Surface {
    pub points: Vec<V3>,
    pub faces: Vec<[u32; 3]>,
}

fn read(path: &Path) -> Result<GiftiImage, Error> {
    let bad = |m: &str| Error::File(path.display().to_string(), m.to_owned());
    if !path.is_file() {
        return Err(bad("no such file"));
    }
    Gifti::new()
        .read_image(
            path,
            true,
            &Gifticlib,
            &mut Silent,
            &mut Notices::default(),
        )
        .ok_or_else(|| bad("not a GIFTI file"))
}

/// An array's values, whatever it stores them as (`per` numbers for each item).
fn values(path: &Path, a: &DataArray, per: usize) -> Result<Vec<f64>, Error> {
    let bad = |m: String| Error::File(path.display().to_string(), m);
    let data = a.data.as_deref().unwrap_or_default();
    let v: Vec<f64> = match a.datatype {
        FLOAT32 => data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f64::from(f32::from_le_bytes(*b)))
            .collect(),
        FLOAT64 => data
            .as_chunks::<8>()
            .0
            .iter()
            .map(|b| f64::from_le_bytes(*b))
            .collect(),
        INT32 => data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f64::from(i32::from_le_bytes(*b)))
            .collect(),
        t => return Err(bad(format!("data type {t} is not read"))),
    };
    if v.len() % per != 0 {
        return Err(bad(format!("{} values, not groups of {per}", v.len())));
    }
    // column by column (GIFTI's ColumnMajorOrder, 2) to row by row
    if per > 1 && a.ind_ord == 2 {
        let n = v.len() / per;
        return Ok((0..v.len()).map(|i| v[i / per + (i % per) * n]).collect());
    }
    Ok(v)
}

impl Surface {
    /// The surface of a GIFTI file.
    pub fn read(path: &Path) -> Result<Surface, Error> {
        let image = read(path)?;
        let find = |intent: i32, what: &str| {
            image
                .darray
                .iter()
                .flatten()
                .find(|a| a.intent == intent)
                .ok_or_else(|| Error::File(path.display().to_string(), format!("no {what}")))
        };
        let xyz = values(path, find(POINTSET, "positions")?, 3)?;
        let tri = values(path, find(TRIANGLE, "triangles")?, 3)?;
        let surface = Surface {
            points: xyz.as_chunks::<3>().0.to_vec(),
            faces: tri
                .as_chunks::<3>()
                .0
                .iter()
                .map(|f| f.map(|v| v as u32))
                .collect(),
        };
        surface.check(&path.display().to_string())?;
        Ok(surface)
    }

    /// That every triangle names vertices the surface has, and every position is a number.
    pub fn check(&self, name: &str) -> Result<(), Error> {
        let n = self.points.len();
        let bad = |m: &str| Err(Error::Input(format!("{name}: {m}")));
        if n < 4 || self.faces.is_empty() {
            return bad("no surface in it");
        }
        if self.faces.iter().flatten().any(|&v| v as usize >= n) {
            return bad("a triangle names a vertex the surface does not have");
        }
        if self.points.iter().flatten().any(|v| !v.is_finite()) {
            return bad("a position is not a number");
        }
        Ok(())
    }

    /// Writes the surface as a sphere's GIFTI file; `structure` is `CortexLeft` or `CortexRight`.
    pub fn write_sphere(&self, path: &Path, structure: &str) -> Result<(), Error> {
        let pairs = |items: &[(&str, &str)]| NvPairs {
            name: items.iter().map(|i| Some(i.0.as_bytes().to_vec())).collect(),
            value: items.iter().map(|i| Some(i.1.as_bytes().to_vec())).collect(),
        };
        let array = |intent, datatype, rows: usize, data: Vec<u8>| DataArray {
            intent,
            datatype,
            ind_ord: 1,
            num_dim: 2,
            dims: [rows as i32, 3, 0, 0, 0, 0],
            // GZipBase64Binary, little-endian
            encoding: 3,
            endian: 2,
            nvals: rows as i64 * 3,
            nbyper: 4,
            data: Some(data),
            ..DataArray::default()
        };
        let mut identity = [[0.0; 4]; 4];
        (0..4).for_each(|i| identity[i][i] = 1.0);
        let xyz = self.points.iter().flatten();
        let mut points = array(
            POINTSET,
            FLOAT32,
            self.points.len(),
            xyz.flat_map(|&v| (v as f32).to_le_bytes()).collect(),
        );
        points.meta = pairs(&[
            ("AnatomicalStructurePrimary", structure),
            ("GeometricType", "Spherical"),
        ]);
        points.coordsys = vec![Some(CoordSystem {
            dataspace: Some(b"NIFTI_XFORM_UNKNOWN".to_vec()),
            xformspace: Some(b"NIFTI_XFORM_UNKNOWN".to_vec()),
            xform: identity,
        })];
        let tri = self.faces.iter().flatten();
        let faces = array(
            TRIANGLE,
            INT32,
            self.faces.len(),
            tri.flat_map(|&v| (v as i32).to_le_bytes()).collect(),
        );
        let mut image = GiftiImage {
            num_da: 2,
            version: Some(b"1.0".to_vec()),
            meta: pairs(&[("AnatomicalStructurePrimary", structure)]),
            darray: vec![Some(points), Some(faces)],
            ..GiftiImage::default()
        };
        let status = Gifti::new().write_image(
            &mut image,
            path,
            true,
            &mut Silent,
            &mut Notices::default(),
        );
        if status != 0 {
            return Err(Error::File(
                path.display().to_string(),
                "cannot be written".to_owned(),
            ));
        }
        Ok(())
    }
}

/// The values of a GIFTI map (its first array).
pub fn read_map(path: &Path) -> Result<Vec<f64>, Error> {
    let image = read(path)?;
    match image.darray.first() {
        Some(Some(a)) => values(path, a, 1),
        _ => Err(Error::File(path.display().to_string(), "no map".to_owned())),
    }
}
