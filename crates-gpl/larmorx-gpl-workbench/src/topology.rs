// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! How a surface's vertices are joined (`TopologyHelper`).

use crate::files::surface::SurfaceFile;

/// Every vertex's neighbours, each once and in ascending order.
fn neighbours(surface: &SurfaceFile) -> Vec<Vec<i32>> {
    let mut found = vec![Vec::with_capacity(12); surface.vertices()];
    for &[a, b, c] in surface.triangles() {
        for (v, two) in [(a, [b, c]), (b, [c, a]), (c, [a, b])] {
            found[v as usize].extend(two);
        }
    }
    for list in &mut found {
        list.sort_unstable();
        list.dedup();
    }
    found
}

/// Whether two surfaces have the same vertices joined in the same way (`hasNodeCorrespondence`):
/// the same triangles, or as many triangles and the same neighbours for every vertex.
pub fn same_mesh(a: &SurfaceFile, b: &SurfaceFile) -> bool {
    a.vertices() == b.vertices()
        && a.triangles().len() == b.triangles().len()
        && (a.triangles() == b.triangles() || neighbours(a) == neighbours(b))
}
