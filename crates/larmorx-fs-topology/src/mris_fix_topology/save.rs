// SPDX-License-Identifier: Apache-2.0
//! The files a search leaves on request (`-save <folder> <defect>`; `specs/mris_fix_topology.md` §4g).

use std::sync::Arc;

use larmorx_fs_core::mri::types;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, columns};
use larmorx_fs_surf::{Mesh, Surface, values, write};

use super::bench::Bench;
use super::corrected::Corrected;
use super::distance::Volume;
use super::fitness::{Judge, Room};

/// Where a defect's files go, and what a patch's surface is made of besides the patch.
pub(crate) struct Saver<'a> {
    pub folder: &'a [u8],
    pub defect: usize,
    pub given: &'a Surface,
    pub c: &'a Corrected,
}

impl Saver<'_> {
    fn name(&self, name: &str) -> Vec<u8> {
        [self.folder, b"/", name.as_bytes()].concat()
    }

    /// The patch of an order as three surfaces: as it is made, smoothed, and drawn to the image's edge besides.
    pub fn patch(
        &self,
        p: &mut Process,
        b: &Bench,
        judge: &Judge,
        room: &mut Room,
        (order, gone): (&[u32], &[bool]),
        name: &str,
    ) -> Result<(), Stop> {
        room.patch.make(b, order, gone);
        let here = |v: u32| b.global[v as usize];
        let mut faces = self.c.faces.clone();
        faces.extend(room.patch.faces.iter().map(|t| t.map(here)));
        let mesh = Arc::new(Mesh::new(self.c.original.len(), faces));
        room.lay.at[..b.kept].copy_from_slice(&b.at[..b.kept]);
        for (step, end) in ["", "s", "sm"].iter().enumerate() {
            match step {
                1 => room.lay.soften(b, &room.patch, &judge.pull),
                2 => room.lay.sharpen(b, &room.patch, &judge.pull, judge.image),
                _ => {}
            }
            let mut at: Vec<Four> = self.c.original.clone();
            for (v, q) in room.lay.at[..b.kept].iter().enumerate() {
                at[b.global[v] as usize] = *q;
            }
            let mut s = self.given.clone();
            s.mesh = mesh.clone();
            s.position = columns(&at);
            s.commands.clear();
            write::mris_write(p, &s, &self.name(&format!("{name}{end}")))?;
        }
        Ok(())
    }

    /// The vertices' running fitness, a number per vertex of the given surface.
    pub fn fitness(&self, p: &mut Process, map: &[f32]) -> Result<(), Stop> {
        let name = self.name(&format!("rh.rp_fitness_{}", self.defect));
        values::write_values(p, self.given, map, &name)?;
        Ok(())
    }

    /// The defect's volumes of how usual each voxel is as white and as gray.
    pub fn volumes(&self, p: &mut Process, v: &Volume) -> Result<(), Stop> {
        let d = self.defect;
        for (name, of) in [("white", v.white()), ("gray", v.gray())] {
            let [x, y, z] = v.size().map(|n| n as i32);
            let mut m = p.mri_alloc_sequence(x, y, z, types::FLOAT, 1)?;
            m.voxels = Some(of.iter().flat_map(|v| v.to_le_bytes()).collect());
            p.mri_write(&mut m, &self.name(&format!("{name}_{d}.mgh")), -1)?;
        }
        Ok(())
    }
}
