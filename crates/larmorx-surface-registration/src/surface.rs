// SPDX-License-Identifier: Apache-2.0
//! A person's or a template's surface: positions, triangles, and GIFTI files of them.

use std::path::Path;

use larmorx_core::cfmt::Silent;
use larmorx_core::defects::Notices;
use larmorx_io::gifti::{CoordSystem, DataArray, Gifti, GiftiImage, Gifticlib, NvPairs};

use crate::Error;
use crate::vec3::{V3, cross, dot, sub, unit};

const POINTSET: i32 = 1008;
const TRIANGLE: i32 = 1009;
const SHAPE: i32 = 2005;
const INT32: i32 = 8;
const FLOAT32: i32 = 16;
const FLOAT64: i32 = 64;
/// The name GIFTI files give the part of the brain under.
const PART: &str = "AnatomicalStructurePrimary";

/// A triangle mesh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Surface {
    pub points: Vec<V3>,
    pub faces: Vec<[u32; 3]>,
    /// The part of the brain it is, as GIFTI files name it (`CortexLeft`, `CortexRight`); empty
    /// when the file does not say.
    pub structure: String,
}

fn read(path: &Path) -> Result<GiftiImage, Error> {
    let bad = |m: &str| Error::File(path.display().to_string(), m.to_owned());
    if !path.is_file() {
        return Err(bad("no such file"));
    }
    Gifti::new()
        .read_image(path, true, &Gifticlib, &mut Silent, &mut Notices::default())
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
    if !v.len().is_multiple_of(per) {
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
        let positions = find(POINTSET, "positions")?;
        let xyz = values(path, positions, 3)?;
        let tri = values(path, find(TRIANGLE, "triangles")?, 3)?;
        let surface = Surface {
            points: xyz.as_chunks::<3>().0.to_vec(),
            faces: tri
                .as_chunks::<3>()
                .0
                .iter()
                .map(|f| f.map(|v| v as u32))
                .collect(),
            structure: structure(&[&positions.meta, &image.meta]),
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

    /// Writes the surface as a sphere's GIFTI file, in single precision.
    pub fn write_sphere(&self, path: &Path) -> Result<(), Error> {
        let pairs = |items: &[(&str, &str)]| NvPairs {
            name: items
                .iter()
                .map(|i| Some(i.0.as_bytes().to_vec()))
                .collect(),
            value: items
                .iter()
                .map(|i| Some(i.1.as_bytes().to_vec()))
                .collect(),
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
        let part = [(PART, self.structure.as_str())];
        let part = &part[..usize::from(!self.structure.is_empty())];
        points.meta = pairs(&[part, &[("GeometricType", "Spherical")]].concat());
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
        save(
            path,
            GiftiImage {
                num_da: 2,
                version: Some(b"1.0".to_vec()),
                meta: pairs(part),
                darray: vec![Some(points), Some(faces)],
                ..GiftiImage::default()
            },
        )
    }
}

/// Writes `values` as a GIFTI map of single-precision numbers, one a vertex.
pub fn write_map(path: &Path, values: &[f64]) -> Result<(), Error> {
    let array = DataArray {
        intent: SHAPE,
        datatype: FLOAT32,
        ind_ord: 1,
        num_dim: 1,
        dims: [values.len() as i32, 0, 0, 0, 0, 0],
        encoding: 3,
        endian: 2,
        nvals: values.len() as i64,
        nbyper: 4,
        data: Some(
            values
                .iter()
                .flat_map(|&v| (v as f32).to_le_bytes())
                .collect(),
        ),
        ..DataArray::default()
    };
    save(
        path,
        GiftiImage {
            num_da: 1,
            version: Some(b"1.0".to_vec()),
            darray: vec![Some(array)],
            ..GiftiImage::default()
        },
    )
}

fn save(path: &Path, mut image: GiftiImage) -> Result<(), Error> {
    let status =
        Gifti::new().write_image(&mut image, path, true, &mut Silent, &mut Notices::default());
    if status != 0 {
        return Err(Error::File(
            path.display().to_string(),
            "cannot be written".to_owned(),
        ));
    }
    Ok(())
}

/// What the first of these lists that says it names as the part of the brain.
fn structure(lists: &[&NvPairs]) -> String {
    let find = |list: &&NvPairs| {
        let at = list
            .name
            .iter()
            .position(|n| n.as_deref() == Some(PART.as_bytes()))?;
        let value = list.value.get(at)?.as_deref()?;
        Some(String::from_utf8_lossy(value).into_owned())
    };
    lists.iter().find_map(find).unwrap_or_default()
}

/// How far a movement of a mesh changed its triangles, each counted by its area before: the mean
/// and the value that 95 % of the surface stays below.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Change {
    /// Of the area: the absolute logarithm to base 2 of the ratio of a triangle's areas (1: doubled
    /// or halved).
    pub area_mean: f64,
    pub area_95: f64,
    /// Of the shape: the logarithm to base 2 of the larger of a triangle's two stretches over the
    /// smaller (0: every direction grew alike).
    pub shape_mean: f64,
    pub shape_95: f64,
}

/// [`Change`] of the triangles `faces` from the sphere `before` to the sphere `after` (each brought
/// to radius 1). Triangles without an area before, or turned over on either, are left out.
pub fn change(before: &[V3], after: &[V3], faces: &[[u32; 3]]) -> Change {
    use larmorx_core::math::log2;
    // each triangle's share, area change and shape change
    let mut each = vec![[0.0; 3]; faces.len()];
    crate::fill(&mut each, |f| {
        let corners = |p: &[V3]| faces[f].map(|v| unit(p[v as usize]));
        let (p, q) = (corners(before), corners(after));
        let edges = |p: [V3; 3]| [sub(p[2], p[1]), sub(p[0], p[2]), sub(p[1], p[0])];
        let area = |p: [V3; 3]| {
            let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            0.5 * dot(n, n).sqrt()
        };
        let side = |p: [V3; 3]| dot(p[0], cross(p[1], p[2]));
        let (a, b) = (area(p), area(q));
        if a.is_nan() || a <= 0.0 || b <= 0.0 || side(p) <= 0.0 || side(q) <= 0.0 {
            return [0.0; 3];
        }
        let (e, g) = (edges(p), edges(q));
        // the sum of the squared stretches, from the cotangents of the triangle before
        let s = (0..3).fold(0.0, |s, k| {
            let (u, v) = (e[(k + 1) % 3], e[(k + 2) % 3]);
            s - dot(u, v) / (4.0 * a * a) * dot(g[k], g[k])
        });
        let j = b / a;
        let r = (s * s - 4.0 * j * j).max(0.0).sqrt();
        let shape = if s > r {
            0.5 * log2((s + r) / (s - r))
        } else {
            0.0
        };
        [a, log2(j).abs(), shape]
    });
    each.retain(|v| v[0] > 0.0);
    let [whole, area, shape] = crate::sum(each.len(), |i| {
        let [w, a, s] = each[i];
        [w, w * a, w * s]
    });
    if each.is_empty() {
        return Change::default();
    }
    let mut below = |k: usize| {
        each.sort_unstable_by(|a, b| a[k].total_cmp(&b[k]).then(a[0].total_cmp(&b[0])));
        let mut left = 0.95 * whole;
        for v in &each {
            left -= v[0];
            if left <= 0.0 {
                return v[k];
            }
        }
        each[each.len() - 1][k]
    };
    Change {
        area_mean: area / whole,
        area_95: below(1),
        shape_mean: shape / whole,
        shape_95: below(2),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icosphere::Icosphere;

    #[test]
    fn a_sphere_is_written_and_read() {
        let ico = Icosphere::new(2);
        let surface = Surface {
            points: ico.points.iter().map(|p| p.map(|v| v * 100.0)).collect(),
            faces: ico.levels[2].faces.clone(),
            structure: "CortexLeft".to_owned(),
        };
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("sphere.surf.gii");
        surface.write_sphere(&path).unwrap();
        let back = Surface::read(&path).unwrap();
        assert_eq!(back.faces, surface.faces);
        assert_eq!(back.structure, "CortexLeft");
        for (a, b) in back.points.iter().zip(&surface.points) {
            // single precision in the file
            assert!((0..3).all(|k| a[k] == f64::from(b[k] as f32)));
        }
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("CortexLeft") && text.contains("Spherical"));
        // its first array taken as a map
        assert_eq!(read_map(&path).unwrap().len(), 3 * surface.points.len());
        // a file that does not say what it is
        let unsaid = Surface {
            structure: String::new(),
            ..surface
        };
        unsaid.write_sphere(&path).unwrap();
        assert_eq!(Surface::read(&path).unwrap().structure, "");
    }

    #[test]
    fn a_stretch_is_measured() {
        let ico = Icosphere::new(4);
        let faces = &ico.levels[4].faces;
        assert_eq!(change(&ico.points, &ico.points, faces).area_95, 0.0);
        // the sphere drawn out towards one pole: growing by s about it, area by s^2, and by 1/s
        // about the other; every shape stays (a conformal map)
        let s = 1.5;
        let after: Vec<V3> = ico
            .points
            .iter()
            .map(|&[x, y, z]| {
                let (z1, w) = (
                    (s * s - 1.0) + (s * s + 1.0) * z,
                    (s * s + 1.0) + (s * s - 1.0) * z,
                );
                [2.0 * s * x / w, 2.0 * s * y / w, z1 / w]
            })
            .collect();
        let c = change(&ico.points, &after, faces);
        assert!(c.shape_mean < 0.06 && c.shape_95 < 0.12, "{c:?}");
        assert!((0.5..0.7).contains(&c.area_mean), "{c:?}");
        assert!(c.area_95 > 1.0 && c.area_95 < 2.0 * 0.5850 + 0.01, "{c:?}");
    }

    #[test]
    fn a_wrong_file_is_named() {
        let folder = tempfile::tempdir().unwrap();
        let none = folder.path().join("none.surf.gii");
        let error = Surface::read(&none).unwrap_err().to_string();
        assert!(error.ends_with("none.surf.gii: no such file"), "{error}");
        let odd = folder.path().join("odd.surf.gii");
        std::fs::write(&odd, "not GIFTI").unwrap();
        let error = read_map(&odd).unwrap_err().to_string();
        assert!(error.ends_with("odd.surf.gii: not a GIFTI file"), "{error}");
        let bad = Surface {
            points: vec![[1.0, 0.0, 0.0]; 4],
            faces: vec![[0, 1, 9]],
            ..Surface::default()
        };
        assert_eq!(
            bad.check("x").unwrap_err().to_string(),
            "x: a triangle names a vertex the surface does not have"
        );
    }
}
