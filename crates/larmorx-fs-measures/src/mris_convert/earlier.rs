// SPDX-License-Identifier: Apache-2.0
//! What FreeSurfer still has of a surface's earlier places while `mris_convert` changes it: its lists of neighbours, and the normals of the
//! place where it last measured them. A move as a whole leaves the normals right; another makes them another surface's (FS-2448).

use std::sync::Arc;

use larmorx_core::defects::{FS_2447, FS_2448};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::{Columns, Mesh, Surface};

#[derive(Default)]
pub(super) struct Earlier {
    /// The mesh whose lists of neighbours are in use, when the faces were turned round since.
    pub lists: Option<Arc<Mesh>>,
    /// Where the normals were last measured, when the surface was moved since; and whether the move was another than one as a whole.
    measured: Option<(Arc<Mesh>, Columns)>,
    bent: bool,
    /// Nothing was measured at all (a surface that came with its overlays).
    pub never: bool,
    /// It was measured again where it is now, which is not where its file has it.
    anew: bool,
}

/// The normals to be written.
pub(super) enum Normals {
    /// Those of this surface.
    Of(Surface),
    /// Zeros.
    None,
}

impl Earlier {
    /// The surface is about to be moved, as a whole or not.
    pub fn moves(&mut self, s: &Surface, as_a_whole: bool) {
        if self.measured.is_none() {
            self.measured = Some((s.mesh.clone(), s.position.clone()));
        }
        self.bent |= !as_a_whole;
    }

    /// The surface where it was last measured, when it was moved since.
    pub fn place(&self) -> Option<Surface> {
        let (mesh, position) = self.measured.as_ref()?;
        Some(Surface::new(mesh.clone(), position.clone()))
    }

    /// The surface is measured anew where it is; one that was never measured ends FreeSurfer.
    pub fn measures(&mut self, p: &mut Process) -> Result<(), Stop> {
        if self.never {
            let how = if p.mode().reproduce() {
                "FreeSurfer's crash"
            } else {
                "measured"
            };
            p.note(&FS_2447, how);
            if p.mode().reproduce() {
                return Err(Stop::Exit(139));
            }
        }
        *self = Earlier {
            lists: self.lists.take(),
            anew: true,
            ..Earlier::default()
        };
        Ok(())
    }

    /// The surface whose normals are written for `s`.
    pub fn normals(&self, p: &mut Process, s: &Surface) -> Normals {
        let reproduce = p.mode().reproduce();
        if self.never {
            p.note(&FS_2447, if reproduce { "zeros" } else { "the normals" });
            if reproduce {
                return Normals::None;
            }
        }
        // (without its name the surface is measured where it is, not where its file has it)
        let own = |s: &Surface| {
            let mut s = s.clone();
            s.name.clear();
            Normals::Of(s)
        };
        let Some(place) = self.place() else {
            return if self.anew {
                own(s)
            } else {
                Normals::Of(s.clone())
            };
        };
        if self.bent {
            let how = if reproduce {
                "those of the place before"
            } else {
                "the surface's own"
            };
            p.note(&FS_2448, how);
            if !reproduce {
                return own(s);
            }
        }
        Normals::Of(place)
    }
}
