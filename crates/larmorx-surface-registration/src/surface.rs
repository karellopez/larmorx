// SPDX-License-Identifier: Apache-2.0
//! A person's or a template's surface: positions, triangles, and their files: GIFTI, and FreeSurfer's
//! own (`?h.sphere`, `?h.sulc`), read by larmorx's clean room of them.

use std::path::Path;

use larmorx_core::cfmt::Silent;
use larmorx_core::defects::{Notices, UpstreamDefects};
use larmorx_fs_core::{Environment, Process};
use larmorx_io::gifti::{CoordSystem, DataArray, Gifti, GiftiImage, Gifticlib, NvPairs};

use crate::Error;
use crate::standard::Hemisphere;
use crate::vec3::{V3, cross, dot, sub, unit};

const POINTSET: i32 = 1008;
const TRIANGLE: i32 = 1009;
const SHAPE: i32 = 2005;
const INT32: i32 = 8;
const FLOAT32: i32 = 16;
const FLOAT64: i32 = 64;
/// How much farther from the origin than its nearest vertex a sphere's farthest may lie, as a share. (Of
/// 764 spheres of FreeSurfer's, 5.0 to 8.2.0, none reaches a millionth.)
const ROUND: f64 = 0.01;
/// The share of a sphere's triangles that may arrive turned over. (Of the same 764 the most is 0.04.)
const TANGLED: f64 = 0.25;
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

/// What a file is, by its first three bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// FreeSurfer's triangles or quadrangles.
    Surface,
    /// FreeSurfer's one value a vertex (`?h.sulc`, `?h.curv`, `?h.thickness`).
    Values,
    /// Anything else, taken for GIFTI.
    Other,
}

fn kind(path: &Path) -> Result<Kind, Error> {
    use std::io::Read;
    let bad = |m: &str| Error::File(path.display().to_string(), m.to_owned());
    if !path.is_file() {
        return Err(bad("no such file"));
    }
    let mut start = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(3).read_to_end(&mut start))
        .map_err(|e| bad(&e.to_string()))?;
    Ok(match start[..] {
        [0xff, 0xff, 0xfe | 0xfd] => Kind::Surface,
        [0xff, 0xff, 0xff] => Kind::Values,
        _ => Kind::Other,
    })
}

/// Whether the file is FreeSurfer's own value file: its sulcal depth and its curvature grow into the
/// sulci.
pub fn is_freesurfer_map(path: &Path) -> bool {
    matches!(kind(path), Ok(Kind::Values))
}

/// A run of FreeSurfer's readers that says nothing.
fn silent() -> Process {
    Process::silent(Environment::new(), UpstreamDefects::Fix)
}

fn read(path: &Path) -> Result<GiftiImage, Error> {
    let bad = |m: &str| Error::File(path.display().to_string(), m.to_owned());
    let mut library = Gifti::new();
    // The whole file in one piece. gifticlib reads it in pieces, and where one of a text-encoded file ends
    // right behind the minus sign at the beginning of a line, it writes that line's first number over the number
    // before it: every later one then stands one place too early.
    let size = std::fs::metadata(path).map_or(0, |m| m.len());
    if let Ok(size) = i32::try_from(size + 16) {
        library.set_xml_buf_size(size);
    }
    library
        .read_image(path, true, &Gifticlib, &mut Silent, &mut Notices::default())
        .ok_or_else(|| bad("neither a GIFTI file nor one of FreeSurfer's"))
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
    /// The surface of a GIFTI file or of one of FreeSurfer's. Where the file does not say which
    /// part of the brain it is, its name may (`lh.sphere`).
    pub fn read(path: &Path) -> Result<Surface, Error> {
        Surface::read_as(path, false)
    }

    /// [`Surface::read`] with the positions in the scanner's coordinates (mm, RAS), those of the person's
    /// image: FreeSurfer's own files count from the middle of its volume and hold where that lies. A
    /// GIFTI file's positions are taken as they are.
    pub fn read_anatomy(path: &Path) -> Result<Surface, Error> {
        Surface::read_as(path, true)
    }

    fn read_as(path: &Path, scanner: bool) -> Result<Surface, Error> {
        let mut surface = match kind(path)? {
            Kind::Surface => Surface::read_freesurfer(path, scanner)?,
            Kind::Values => {
                return Err(Error::File(
                    path.display().to_string(),
                    "one value a vertex, not a surface".to_owned(),
                ));
            }
            Kind::Other => Surface::read_gifti(path)?,
        };
        if surface.structure.is_empty()
            && let Some(half) = Hemisphere::of_name(path)
        {
            surface.structure = half.structure().to_owned();
        }
        surface.check(&path.display().to_string())?;
        Ok(surface)
    }

    fn read_freesurfer(path: &Path, scanner: bool) -> Result<Surface, Error> {
        let name = path.to_string_lossy();
        let bad = |m: &str| Error::File(path.display().to_string(), m.to_owned());
        let read = larmorx_fs_surf::read::read_contents(&mut silent(), name.as_bytes());
        let Ok(Some(s)) = read else {
            return Err(bad("FreeSurfer's surface in it cannot be read"));
        };
        let mut points: Vec<V3> = s.position.triples().map(|p| p.map(f64::from)).collect();
        if scanner && s.real_ras == 0 {
            let g = &s.geometry;
            if g.valid == 0 {
                return Err(bad(
                    "the file does not say where in the scanner its volume lies",
                ));
            }
            // tkregister's coordinates run against the volume's columns, along its slices and against
            // its rows
            let [x, y, z, c] = [g.x, g.y, g.z, g.c].map(|v| v.map(f64::from));
            for p in &mut points {
                let [r, a, s] = *p;
                *p = std::array::from_fn(|k| c[k] - r * x[k] + a * z[k] - s * y[k]);
            }
        }
        Ok(Surface {
            points,
            faces: s.mesh.faces().to_vec(),
            structure: String::new(),
        })
    }

    fn read_gifti(path: &Path) -> Result<Surface, Error> {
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
        Ok(Surface {
            points: xyz.as_chunks::<3>().0.to_vec(),
            faces: tri
                .as_chunks::<3>()
                .0
                .iter()
                .map(|f| f.map(|v| v as u32))
                .collect(),
            structure: structure(&[&positions.meta, &image.meta]),
        })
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

    /// That it is a sphere around the origin, as every registration needs it: any other surface has a
    /// place on the sphere for each vertex too, and would be moved without a word.
    pub fn check_sphere(&self, name: &str) -> Result<(), Error> {
        self.check(name)?;
        let bad = |m: String| Err(Error::Input(format!("{name}: {m}")));
        if self
            .faces
            .iter()
            .any(|[a, b, c]| a == b || b == c || c == a)
        {
            return bad("a triangle names the same vertex twice".to_owned());
        }
        let far = |p: &V3| dot(*p, *p).sqrt();
        let (low, high) = self
            .points
            .iter()
            .map(far)
            .fold((f64::INFINITY, 0.0f64), |(low, high), r| {
                (low.min(r), high.max(r))
            });
        if low <= 0.0 || high / low > 1.0 + ROUND {
            return bad(format!(
                "not a sphere around the origin: its vertices lie between {low:.1} and {high:.1} mm \
                 from it. The sphere before any registration is needed (FreeSurfer's ?h.sphere)"
            ));
        }
        let [over] = crate::sum(self.faces.len(), |f| {
            let [a, b, c] = self.faces[f].map(|v| unit(self.points[v as usize]));
            [f64::from(u8::from(dot(a, cross(b, c)) <= 0.0))]
        });
        let all = self.faces.len() as f64;
        if over > 0.75 * all {
            return bad(
                "its triangles face inwards: the sphere is mirrored, or the order of each triangle's \
                 vertices is"
                    .to_owned(),
            );
        }
        if over > TANGLED * all {
            return bad(format!(
                "{over} of {all} triangles lie turned over: the positions and the triangles are not one \
                 sphere's"
            ));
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

/// The values of a map, one a vertex: of a GIFTI file (its first array) or of FreeSurfer's own.
pub fn read_map(path: &Path) -> Result<Vec<f64>, Error> {
    match kind(path)? {
        Kind::Values => {
            let name = path.to_string_lossy();
            let image = silent().curv_read(name.as_bytes(), true).ok().flatten();
            let Some(bytes) = image.and_then(|m| m.voxels) else {
                return Err(Error::File(
                    path.display().to_string(),
                    "FreeSurfer's values in it cannot be read".to_owned(),
                ));
            };
            let values = bytes.as_chunks::<4>().0.iter();
            return Ok(values.map(|b| f64::from(f32::from_le_bytes(*b))).collect());
        }
        Kind::Surface => {
            return Err(Error::File(
                path.display().to_string(),
                "a surface, not a map".to_owned(),
            ));
        }
        Kind::Other => {}
    }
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

    /// A text-encoded file whose lines begin with a minus sign, its header longer byte by byte: gifticlib's pieces
    /// end behind such a sign in some of them.
    #[test]
    fn no_number_of_a_text_file_is_lost() {
        let mut points = String::new();
        for i in 0..1200 {
            points += &format!("-{i}.500000 {i}.250000 -{i}.125000\n");
        }
        let file = |blanks: usize| {
            let array = |intent: &str, kind: &str, rows: usize, data: &str| {
                format!(
                    "<DataArray Intent=\"{intent}\" DataType=\"{kind}\" \
                     ArrayIndexingOrder=\"RowMajorOrder\" Dimensionality=\"2\" Dim0=\"{rows}\" \
                     Dim1=\"3\" Encoding=\"ASCII\" Endian=\"LittleEndian\" \
                     ExternalFileName=\"\" ExternalFileOffset=\"\">\n<Data>{data}</Data>\n</DataArray>\n"
                )
            };
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>{}\n<GIFTI Version=\"1.0\" \
                 NumberOfDataArrays=\"2\">\n{}{}</GIFTI>\n",
                " ".repeat(blanks),
                array("NIFTI_INTENT_POINTSET", "NIFTI_TYPE_FLOAT32", 1200, &points),
                array("NIFTI_INTENT_TRIANGLE", "NIFTI_TYPE_INT32", 1, "0 1 2\n"),
            )
        };
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("text.surf.gii");
        for blanks in 0..40 {
            std::fs::write(&path, file(blanks)).unwrap();
            let read = Surface::read(&path).unwrap();
            for (i, p) in read.points.iter().enumerate() {
                let i = i as f64;
                assert_eq!(*p, [-(i + 0.5), i + 0.25, -(i + 0.125)], "{blanks} blanks");
            }
        }
    }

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
    fn freesurfers_own_files_are_read() {
        let folder = tempfile::tempdir().unwrap();
        // a tetrahedron, as `?h.sphere` holds one: big-endian, after two lines of text
        let path = folder.path().join("rh.sphere");
        let mut bytes = b"\xff\xff\xfecreated by nobody\n\n".to_vec();
        for n in [4i32, 4] {
            bytes.extend(n.to_be_bytes());
        }
        let points = [
            [1.0f32, 1.0, 1.0],
            [1.0, -1.0, -1.0],
            [-1.0, 1.0, -1.0],
            [-1.0, -1.0, 1.5],
        ];
        let faces = [[0i32, 1, 2], [0, 3, 1], [0, 2, 3], [1, 3, 2]];
        bytes.extend(points.iter().flatten().flat_map(|v| v.to_be_bytes()));
        bytes.extend(faces.iter().flatten().flat_map(|v| v.to_be_bytes()));
        std::fs::write(&path, &bytes).unwrap();
        let s = Surface::read(&path).unwrap();
        assert_eq!(s.structure, "CortexRight");
        assert_eq!(s.points, points.map(|p| p.map(f64::from)));
        assert_eq!(s.faces, faces.map(|f| f.map(|v| v as u32)));
        // the scanner's coordinates need to know where the volume lies
        let error = Surface::read_anatomy(&path).unwrap_err().to_string();
        assert!(error.ends_with("its volume lies"), "{error}");
        for n in [2i32, 0, 20] {
            bytes.extend(n.to_be_bytes());
        }
        let place = "valid = 1  # volume info valid\nfilename = ../mri/orig.mgz\nvolume = 256 256 256\n\
             voxelsize = 1.000000000000000e+00 1.000000000000000e+00 1.000000000000000e+00\n\
             xras   = -1.000000000000000e+00 0.000000000000000e+00 0.000000000000000e+00\n\
             yras   = 0.000000000000000e+00 0.600000000000000e+00 -0.800000000000000e+00\n\
             zras   = 0.000000000000000e+00 0.800000000000000e+00 0.600000000000000e+00\n\
             cras   = 5.000000000000000e+00 -1.000000000000000e+01 2.000000000000000e+01\n";
        bytes.extend(place.as_bytes());
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(Surface::read(&path).unwrap().points, s.points);
        // slices along (0, 0.8, 0.6), rows against (0, 0.6, -0.8)
        let there = Surface::read_anatomy(&path).unwrap().points;
        for (p, &[r, a, s]) in there.iter().zip(&s.points) {
            let want = [5.0 + r, -10.0 + 0.8 * a - 0.6 * s, 20.0 + 0.6 * a + 0.8 * s];
            assert!(
                (0..3).all(|k| (p[k] - want[k]).abs() < 1e-6),
                "{p:?} {want:?}"
            );
        }
        let map = folder.path().join("rh.sulc");
        let mut bytes = b"\xff\xff\xff".to_vec();
        for n in [4i32, 4, 1] {
            bytes.extend(n.to_be_bytes());
        }
        let values = [0.5f32, -1.25, 3.0, -0.0];
        bytes.extend(values.iter().flat_map(|v| v.to_be_bytes()));
        std::fs::write(&map, &bytes).unwrap();
        assert_eq!(read_map(&map).unwrap(), values.map(f64::from));
        assert!(is_freesurfer_map(&map) && !is_freesurfer_map(&path));
        // one for the other, and a file cut short
        let error = read_map(&path).unwrap_err().to_string();
        assert!(
            error.ends_with("rh.sphere: a surface, not a map"),
            "{error}"
        );
        let error = Surface::read(&map).unwrap_err().to_string();
        assert!(
            error.ends_with("one value a vertex, not a surface"),
            "{error}"
        );
        std::fs::write(&path, &b"\xff\xff\xfecreated"[..]).unwrap();
        assert!(Surface::read(&path).is_err());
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
        assert!(
            error.ends_with("odd.surf.gii: neither a GIFTI file nor one of FreeSurfer's"),
            "{error}"
        );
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
