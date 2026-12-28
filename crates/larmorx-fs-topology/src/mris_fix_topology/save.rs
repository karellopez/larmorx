// SPDX-License-Identifier: Apache-2.0
//! The files a search leaves on request (`-save <folder> <defect>`; `specs/mris_fix_topology.md` §4g).

use std::sync::Arc;

use larmorx_fs_core::mri::types;
use larmorx_fs_core::{Process, Stop, files};
use larmorx_fs_surf::shape::{Four, columns};
use larmorx_fs_surf::{Mesh, Surface, values, write};

use super::bench::Bench;
use super::corrected::Corrected;
use super::defects::Defect;
use super::distance::Volume;
use super::fitness::{Judge, Room};
use super::moves::tell_flat;
use super::table::Edge;

/// Where a defect's files go, and what a patch's surface is made of besides the patch.
pub(crate) struct Saver<'a> {
    pub folder: &'a [u8],
    pub defect: usize,
    pub given: &'a Surface,
    pub c: &'a Corrected,
    pub all: &'a [Defect],
    /// Whether each saved patch's counts are told (`-verbose_low`).
    pub tell: bool,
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
        if self.tell {
            let (v, e, f) = (
                room.patch.inside.len(),
                room.patch.taken.len(),
                room.patch.faces.len(),
            );
            let left = gone.iter().filter(|g| !**g).count() - v;
            let t = format!("({v} , {e} , {f} ) - {left} vertices were discarded \n");
            p.put_err(t.as_bytes());
        }
        let here = |v: u32| b.global[v as usize];
        let mut faces = self.c.faces.clone();
        faces.extend(room.patch.faces.iter().map(|t| t.map(here)));
        let mesh = Arc::new(Mesh::new(self.c.original.len(), faces));
        room.lay.start(b, &judge.pull);
        for (step, end) in ["", "s", "sm"].iter().enumerate() {
            match step {
                1 => room.lay.soften(b, &room.patch, &judge.pull),
                2 => room.lay.sharpen(b, &room.patch, &judge.pull, judge.image),
                _ => {}
            }
            tell_flat(p, b, &std::mem::take(&mut room.lay.flat));
            let mut at: Vec<Four> = self.c.original.clone();
            for (v, q) in room.lay.at[..b.kept].iter().enumerate() {
                at[b.global[v] as usize] = *q;
            }
            let mut s = self.given.clone();
            s.mesh = mesh.clone();
            s.position = columns(&at);
            s.commands.clear();
            let to = self.name(&format!("{name}{end}"));
            // (a file that cannot be written: its message, and on)
            let _ = write::mris_write(p, &s, &to);
        }
        if judge.pull.smooth == 3 {
            // (a vertex that is out of use has its defect's number, from 1)
            let mut map = vec![0f32; self.c.original.len()];
            for (i, d) in self.all.iter().enumerate() {
                for &v in &d.vertices {
                    let v = self.c.place_of[v as usize] as usize;
                    if self.c.ripped[v] {
                        map[v] = (i + 1) as f32;
                    }
                }
            }
            for &v in room.patch.inside.iter() {
                let chosen = room.lay.chosen.contains(&v);
                map[b.global[v as usize] as usize] = f32::from(u8::from(chosen));
            }
            let mut s = self.given.clone();
            s.mesh = mesh;
            let _ = values::write_values(p, &s, &map, &self.name(&format!("{name}sm_c")));
        }
        Ok(())
    }

    /// The clusters of the given surface's edges as colours of its vertices.
    pub fn clusters(&self, p: &mut Process, b: &Bench, groups: &[Vec<u32>]) -> Result<(), Stop> {
        const COLOURS: [[i32; 3]; 10] = [
            [0, 225, 225],
            [205, 62, 78],
            [120, 62, 78],
            [196, 58, 250],
            [0, 148, 0],
            [220, 248, 164],
            [230, 148, 34],
            [0, 118, 14],
            [12, 48, 255],
            [122, 186, 220],
        ];
        let mut cluster = vec![usize::MAX; b.edges.len()];
        for (k, group) in groups.iter().enumerate() {
            group.iter().for_each(|&e| cluster[e as usize] = k);
        }
        let mut colour = vec![0i32; b.patch];
        // (the last edge of a vertex decides: those inside the defect first)
        let inner = |e: &Edge| e.ends.iter().all(|&v| (v as usize) < b.kept);
        let own = b.edges.iter().zip(&cluster);
        for (e, &k) in own
            .clone()
            .filter(|(e, _)| inner(e))
            .chain(own.filter(|(e, _)| !inner(e)))
        {
            if k != usize::MAX {
                // (the last byte holds the sign of the third: FreeSurfer's)
                let [r, g, u] = COLOURS[k % 10];
                e.ends
                    .iter()
                    .for_each(|&v| colour[v as usize] = r | g << 8 | (u as i8 as i32) << 16);
            }
        }
        let d = self.defect;
        let t =
            format!("writting annotation file for edge clustering segmentation of defect {d}\n");
        p.put_err(t.as_bytes());
        let place: std::collections::HashMap<u32, i32> =
            b.global[..b.patch].iter().copied().zip(colour).collect();
        let n = self.given.mesh.vertices();
        let mut file = (n as i32).to_be_bytes().to_vec();
        for v in 0..n {
            let own = place.get(&self.c.place_of[v]).copied().unwrap_or(0);
            file.extend((v as i32).to_be_bytes());
            file.extend(own.to_be_bytes());
        }
        let name = self.name(&format!("rh.annotation{d}.annot"));
        if std::fs::write(files::path_of(&name), &file).is_err() {
            let t = [b"could not write annot file ", &name[..]].concat();
            p.errno = 2;
            let _ = p.error_exit(larmorx_fs_core::process::codes::NO_FILE, &t);
        }
        Ok(())
    }

    /// The eliminations that took the defect's vertices out (1 for those that were never used), a number per vertex of the given surface.
    pub fn eliminated(&self, p: &mut Process, map: &[f32]) -> Result<(), Stop> {
        let name = self.name(&format!("rh.eliminated_{}", self.defect));
        let _ = values::write_values(p, self.given, map, &name);
        Ok(())
    }

    /// The vertices' running fitness, a number per vertex of the given surface.
    pub fn fitness(&self, p: &mut Process, map: &[f32]) -> Result<(), Stop> {
        let name = self.name(&format!("rh.rp_fitness_{}", self.defect));
        let _ = values::write_values(p, self.given, map, &name);
        Ok(())
    }

    /// The defect's volumes of how usual each voxel is as white and as gray.
    pub fn volumes(&self, p: &mut Process, v: &Volume) -> Result<(), Stop> {
        let d = self.defect;
        for (name, of) in ["white", "gray"].into_iter().zip(v.logs()) {
            let [x, y, z] = v.size().map(|n| n as i32);
            let mut m = p.mri_alloc_sequence(x, y, z, types::FLOAT, 1)?;
            m.voxels = Some(of.iter().flat_map(|v| v.to_le_bytes()).collect());
            let _ = p.mri_write(&mut m, &self.name(&format!("{name}_{d}.mgh")), -1);
        }
        Ok(())
    }
}
