// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! Surface files (`SurfaceFile` over `GiftiTypeFile`): the vertices' coordinates and the triangles.

use std::path::Path;

use super::array::{DataArray, POINTSET, TRIANGLE, Values};
use super::gifti::GiftiFile;
use super::structure::{PRIMARY, structure};
use crate::Error;
use crate::log::Events;
use crate::maths::Vec3;

const GEOMETRIC_TYPE: &str = "GeometricType";
const SECONDARY: &str = "AnatomicalStructureSecondary";
/// The names a `GeometricType` may have; any other counts as the first.
const TYPES: &[&str] = &[
    "Unknown",
    "Reconstruction",
    "Anatomical",
    "Inflated",
    "VeryInflated",
    "Spherical",
    "SemiSpherical",
    "Ellipsoid",
    "Flat",
    "Hull",
];
/// The names an `AnatomicalStructureSecondary` may have.
const SECONDARY_TYPES: &[&str] = &[
    "Invalid",
    "GrayWhite",
    "MidThickness",
    "Pial",
    "Inner",
    "Outer",
];

/// A surface file: two arrays, one of coordinates and one of triangles, in either order.
#[derive(Clone, Debug)]
pub struct SurfaceFile {
    /// The GIFTI file.
    pub gifti: GiftiFile,
    coordinates: usize,
    triangles: usize,
}

impl SurfaceFile {
    /// Reads a surface file and checks its triangles.
    pub fn read(dir: &Path, name: &str, events: &mut Events) -> Result<SurfaceFile, Error> {
        SurfaceFile::from_gifti(GiftiFile::read(dir, name, events)?, name)
    }

    /// `validateDataArraysAfterReading`.
    pub(crate) fn from_gifti(gifti: GiftiFile, name: &str) -> Result<SurfaceFile, Error> {
        if gifti.arrays.len() != 2 {
            return Err(Error::data_file(
                name,
                "Number of data arrays MUST be two in a SurfaceFile.",
            ));
        }
        let is_table = |a: &DataArray| a.dims.len() == 2 && a.dims[0] > 0 && a.dims[1] == 3;
        let last = |test: &dyn Fn(&DataArray) -> bool| gifti.arrays.iter().rposition(test);
        let coordinates = last(&|a| a.intent == POINTSET && a.f32().is_some() && is_table(a));
        let triangles = last(&|a| a.intent == TRIANGLE && a.i32().is_some() && is_table(a));
        let coordinates = coordinates.ok_or_else(|| {
            Error::data_file(
                name,
                "Unable to find coordinate data array which  contains data type FLOAT32, Intent \
                 POINTSET, and two  dimensions with the second dimension set to three.  ",
            )
        })?;
        let triangles = triangles.ok_or_else(|| {
            Error::data_file(
                name,
                "Unable to find topology data array which  contains data type INT32, Intent \
                 TRIANGLE, and two  dimensions with the second dimension set to three.",
            )
        })?;
        let surface = SurfaceFile {
            gifti,
            coordinates,
            triangles,
        };
        let count = surface.vertices();
        for (i, t) in surface.triangles().iter().enumerate() {
            for (j, &v) in t.iter().enumerate() {
                if usize::try_from(v).is_ok_and(|v| v < count) && !t[j + 1..].contains(&v) {
                    continue;
                }
                let what = if usize::try_from(v).is_ok_and(|v| v < count) {
                    "Vertex used twice in one triangle"
                } else {
                    "Invalid vertex in triangle array"
                };
                return Err(Error::data_file(
                    name,
                    &format!("{what}: triangle {i}, vertex {v}"),
                ));
            }
        }
        Ok(surface)
    }

    /// The number of vertices.
    pub fn vertices(&self) -> usize {
        self.gifti.arrays[self.coordinates].rows() as usize
    }

    /// The coordinates, three numbers a vertex.
    pub fn coordinates(&self) -> &[f32] {
        self.gifti.arrays[self.coordinates].f32().unwrap_or(&[])
    }

    /// The coordinates, to change them.
    pub fn coordinates_mut(&mut self) -> &mut [f32] {
        match &mut self.gifti.arrays[self.coordinates].values {
            Values::F32(v) => v,
            _ => &mut [],
        }
    }

    /// The lowest and the highest coordinates of the triangles' vertices (`getBoundingBox`).
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let points = self.coordinates().as_chunks::<3>().0;
        let (mut low, mut high) = ([f32::MAX; 3], [-f32::MAX; 3]);
        for &v in self.triangle_list() {
            let p = points[v as usize];
            for i in 0..3 {
                if p[i] < low[i] {
                    low[i] = p[i];
                }
                if p[i] > high[i] {
                    high[i] = p[i];
                }
            }
        }
        (low, high)
    }

    /// The triangles' vertices, three numbers a triangle.
    pub fn triangle_list(&self) -> &[i32] {
        self.gifti.arrays[self.triangles].i32().unwrap_or(&[])
    }

    /// The triangles, three vertices each.
    pub fn triangles(&self) -> &[[i32; 3]] {
        self.triangle_list().as_chunks().0
    }

    /// The structure the surface is of, from its coordinates' metadata.
    pub fn structure(&self) -> &'static str {
        structure(self.gifti.arrays[self.coordinates].metadata.get(PRIMARY))
    }

    /// Says which structure the surface is of.
    pub fn set_structure(&mut self, structure: &str) {
        self.gifti.arrays[self.coordinates]
            .metadata
            .set(PRIMARY, structure);
    }

    /// The type and the secondary type of the surface (`getSurfaceType`, `getSecondaryType`).
    pub fn types(&self) -> [&'static str; 2] {
        let metadata = &self.gifti.arrays[self.coordinates].metadata;
        let known = |names: &'static [&'static str], key: &str| {
            let given = metadata.get(key);
            names
                .iter()
                .find(|n| **n == given)
                .copied()
                .unwrap_or(names[0])
        };
        [
            known(TYPES, GEOMETRIC_TYPE),
            known(SECONDARY_TYPES, SECONDARY),
        ]
    }

    /// Says which type and secondary type the surface has.
    pub fn set_types(&mut self, [first, second]: [&str; 2]) {
        let metadata = &mut self.gifti.arrays[self.coordinates].metadata;
        metadata.set(GEOMETRIC_TYPE, first);
        metadata.set(SECONDARY, second);
    }

    /// Writes the file.
    pub fn write(
        &mut self,
        dir: &Path,
        name: &str,
        threads: usize,
        events: &mut Events,
    ) -> Result<(), Error> {
        if !name.ends_with(".surf.gii") {
            events.warning(format!(
                "surface file '{name}' should be saved ending in .surf.gii, see wb_command \
                 -gifti-help"
            ));
        }
        self.gifti.write(dir, name, threads, events)
    }
}
