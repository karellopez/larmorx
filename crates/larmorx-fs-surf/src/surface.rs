// SPDX-License-Identifier: Apache-2.0
//! A surface: its mesh, its vertices' positions and what its file says about them (`specs/freesurfer-surfio.md` §2).

use std::sync::Arc;

use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{Lta, VolGeom};

use crate::columns::Columns;
use crate::mesh::Mesh;

/// The form of file a surface came from, which is the form it is written in (`type`).
pub mod kind {
    /// Quadrangles (`MRIS_BINARY_QUADRANGLE_FILE`).
    pub const QUADRANGLE: i32 = 0;
    /// Triangles (`MRIS_TRIANGULAR_SURFACE`).
    pub const TRIANGLE: i32 = 3;
}

/// A surface's side, by the first letter of its file's name (§86, step 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hemisphere {
    Left,
    Right,
    Neither,
    Both,
}

impl Hemisphere {
    /// FreeSurfer's number: 0 left, 1 right, 2 neither, 3 both.
    pub fn code(self) -> i32 {
        match self {
            Hemisphere::Left => 0,
            Hemisphere::Right => 1,
            Hemisphere::Neither => 2,
            Hemisphere::Both => 3,
        }
    }

    /// The side of FreeSurfer's number (any other than 0, 1 and 3: neither).
    pub fn of_code(code: i32) -> Hemisphere {
        match code {
            0 => Hemisphere::Left,
            1 => Hemisphere::Right,
            3 => Hemisphere::Both,
            _ => Hemisphere::Neither,
        }
    }

    /// The side a file's name says: the first letter of its last part, `L`, `R` or `B` in either case.
    pub fn of_name(name: &[u8]) -> Hemisphere {
        match crate::names::last_part(name)
            .first()
            .map(u8::to_ascii_uppercase)
        {
            Some(b'L') => Hemisphere::Left,
            Some(b'R') => Hemisphere::Right,
            Some(b'B') => Hemisphere::Both,
            _ => Hemisphere::Neither,
        }
    }

    /// The letters a file's name begins with (`lh.`), nothing for neither.
    pub fn prefix(self) -> &'static [u8] {
        match self {
            Hemisphere::Left => b"lh.",
            Hemisphere::Right => b"rh.",
            Hemisphere::Both => b"both.",
            Hemisphere::Neither => b"",
        }
    }
}

/// The Talairach transform a surface read found beside it (§92).
#[derive(Clone, Debug)]
pub struct Talairach {
    /// The transform, its source and destination completed.
    pub transform: Lta,
    /// From the surface's coordinates to Talairach space (`SRASToTalSRAS_`).
    pub to: Option<Matrix>,
    /// And back (`TalSRASToSRAS_`; absent for a matrix without an inverse).
    pub from: Option<Matrix>,
}

/// A surface.
#[derive(Clone, Debug)]
pub struct Surface {
    /// The faces, shared by the surfaces that have the same.
    pub mesh: Arc<Mesh>,
    /// The vertices' positions.
    pub position: Columns,
    /// The form of its file ([`kind`]).
    pub kind: i32,
    pub hemisphere: Hemisphere,
    /// The name of its file.
    pub name: Vec<u8>,
    /// Whether the positions are scanner coordinates (`useRealRAS`, the file's number; 0: tkregister's).
    pub real_ras: i32,
    /// That number as the file gave it (`orig_xyzspace`), kept when the positions change space.
    pub file_real_ras: i32,
    /// The geometry of the volume the surface was made from.
    pub geometry: VolGeom,
    /// The area of a group's average surface, 0 for one subject's (mm²).
    pub group_area: f32,
    /// The command lines that made it.
    pub commands: Vec<Vec<u8>>,
    /// Talairach space.
    pub talairach: Option<Talairach>,
    /// A group average's area per vertex (`<name>.avg.area.mgh`).
    pub group_vertex_area: Option<Vec<f32>>,
}

impl Surface {
    /// A surface over a mesh with every other thing as a new one has it (§30, §73): no name, no side, tkregister
    /// coordinates, a geometry of zeros, no command line.
    pub fn new(mesh: Arc<Mesh>, position: Columns) -> Surface {
        Surface {
            mesh,
            position,
            kind: kind::TRIANGLE,
            hemisphere: Hemisphere::Neither,
            name: Vec::new(),
            real_ras: 0,
            file_real_ras: 0,
            geometry: no_geometry(),
            group_area: 0.0,
            commands: Vec::new(),
            talairach: None,
            group_vertex_area: None,
        }
    }

    /// The matrix to Talairach space, when there is one.
    pub fn to_talairach(&self) -> Option<&Matrix> {
        self.talairach.as_ref().and_then(|t| t.to.as_ref())
    }
}

/// A new surface's geometry (§30): every number 0, no name.
pub fn no_geometry() -> VolGeom {
    VolGeom {
        xsize: 0.0,
        ysize: 0.0,
        zsize: 0.0,
        x: [0.0; 3],
        y: [0.0; 3],
        z: [0.0; 3],
        ..VolGeom::default()
    }
}
