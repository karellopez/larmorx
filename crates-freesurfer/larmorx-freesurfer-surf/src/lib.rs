// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! larmorx-freesurfer-surf: `fs.surfio` (wave 3.1), `fs.surf` (wave 3.4), `fs.mars` (later) of
//! FreeSurfer 8.2.0's replica (docs/freesurfer/waves.md section 4): the surface structure and its
//! I/O, with the metric properties every read computes (`fs.surfio`); the rest of the surface
//! library: topology, values, volume-surface sampling, projections, the surface hash, realms,
//! icosahedra, spherical maps, surface clusters, gcsa and the surface-gradient code (`fs.surf`).
//!
//! Translated from FreeSurfer's source under FreeSurfer's licence (`crates-freesurfer/LICENSE`);
//! larmorx (Apache-2.0) never links this crate: it runs the `larmorx-freesurfer` program as a
//! separate process (`docs/licensing.md`). Its queue items bring the code
//! (`docs/freesurfer/queue.md`); `PROVENANCE.md` lists what each item translates; the behaviour
//! is `specs/freesurfer-surfio.md`.
//!
//! - [`aaa`]: the primitive types and constants (`mrisurf_aaa.h`), `MRIS_Status` and its texts,
//!   the surface library's process-wide variables ([`aaa::SurfGlobals`]).
//! - [`mris`]: `FACE`, `VERTEX_TOPOLOGY`, `VERTEX`, `MRIS`.
//! - [`mris_mp`]: `MRIS_MP`, the metric-properties copy.
//! - [`views`]: the generated views' accessors ([`views::MetricSurface`] over `MRIS` and
//!   `MRIS_MP`), `MRISvertexCoord2XYZ_float`.
//! - [`topology`]: the neighbour counts (`modVnum` and its wrappers, `VERTEXvnum`,
//!   `mrisVertexNeighborIndex`, `vertexNeighbor`).
//! - [`base`]: `mrisurf_base.h`'s helpers and `Vec3`.
//! - [`surfbase`]: `mrisurf_base.cpp`'s borrowed temporaries, per-vertex floats and the
//!   integrator's file names (FS-111).
//! - [`mrisurf`]: `mrisurf.cpp`'s command lines (FS-112), the vertex hash, `MRISdiffSimple`.
//! - [`dist`]: the neighbour distances' storage (`mrisurf_base.cpp`).
//! - [`coords`]: the coordinate operations (`mrisurf_metricProperties.cpp`'s first part: setting,
//!   importing, copying, reversing, scaling (FS-113), moving, rotating, the bounding box).
//! - [`metric`]: averaging and smoothing the positions, the sphere's centre, the neighbour
//!   distances, the areas, the curvature operations, the saved coordinates; the original area,
//!   storing and restoring the metric properties.
//! - [`positions`]: the saved vertex positions and normals (FS-115), the canonical coordinates.
//! - [`facenorm`]: the face-normal cache (FS-116).
//! - [`lta`]: `MRIS::lta`'s type, fs.mri's `LTA` (with `LTAcopy` and `LTAfree`).
//! - [`alloc`]: a surface's life: allocation, reallocation (FS-117), the metadata copy,
//!   destruction, the dumps.
//! - [`basemisc`]: the rip flags, the arrays, the curvature names, the registration's scales, the
//!   extra gradients, the NaN check, the column printing (FS-119), the vector searches, the
//!   progress bar (FS-118), the sort comparisons.
//! - [`edges`]: whether two edges cross on the sphere.
//! - [`mp`]: `MRIScomputeMetricProperties` and its default computation on the `MRIS_MP` copy
//!   (FS-120..122), the reproducible sums.
//! - [`mp_slow`]: the computation on the surface itself (`MRIScomputeNormals`,
//!   `MRIScomputeTriangleProperties`, `MRIScomputeAvgInterVertexDist`, the orientations).
//! - [`mp_faster`]: the faster computation `FS_FASTER_MP` selects (FS-123, FS-124).
//! - [`sfile`]: `mrisurf_io.cpp`'s small file readers and writers (the read frame, the
//!   triangle-property files, the distance, area-error, angle-error and curvature w files, the
//!   backup and imaginary value readers, the marks, the ASCII and VTK formats; FS-126..FS-134).
//! - [`curvio`]: the per-vertex value files (the curvature as text and binary, the float and area
//!   files, the file names, the decimation files, `FS_GII`; FS-136..FS-140, FS-148, FS-149).
//! - [`formats`]: the VTK reader, the movie.byu and icosahedron writers, the Talairach matrix, the
//!   MATLAB plots (FS-141..FS-147).
//! - [`readwrite`]: a surface written in the format its name says, a patch in ASCII, a surface
//!   file's vertex positions only.
//! - [`scanf`]: one C `scanf` call (fs.core's `cscan::Scanf`, re-exported).
//! - [`stl`]: STL surfaces, read (binary or text) and written (FS-151, FS-152, FS-157..FS-160).
//! - [`surfread`]: the file-local surface readers (ASCII, movie.byu and its positions, the
//!   triangle file's positions) and the old writer's quadrangles (FS-147, FS-150..FS-156).
//! - [`names`]: a surface file's type from its name, the names of the curvature and annotation
//!   files (FS-148, FS-355, FS-356).
//! - [`trifile`]: the binary triangle and quadrangle surface files, read and written, with
//!   their tags (FS-346..FS-353).
//! - [`nbhd`] (fs.surf, taken for `MRISread`): the neighbour lists from the faces, the
//!   neighbourhood sizes, the 2- and 3-hop neighbour search with its distances, the vertex-vertex
//!   check (FS-357, FS-358).
//! - [`ico`] (fs.surf, taken for `MRISread`): the icosahedron files (FS-361, FS-362).
//! - [`gifti`]: the GIFTI surface reader (FS-381..FS-396); [`gifti_write`]: the GIFTI writers
//!   (FS-397..FS-400, FS-523, FS-524); GIFTI files as volumes (FS-521, FS-522) and the pieces of
//!   `gifti.cpp` they share with these: larmorx-freesurfer-io's `gifti_vol` and `gifti_common`.
//! - [`sras`] (fs.surf, taken for `mriflood.cpp`): a surface's tkregister RAS to a volume's voxels
//!   and back, the maps and the cached conversions (FS-604, FS-605).
//! - [`mriflood`] (fs.filter's `mriflood.cpp`, beside the surface): the shell, the ribbon, the
//!   bounding volume and the interior of a surface (FS-606, FS-607).
//! - [`labelsurf`] (fs.surf's piece of `label.cpp`, taken early): a label's vertices marked, measured,
//!   filled, eroded, dilated and inverted on a surface, its mask (FS-630..FS-632).
//! - [`sclust`] (fs.surf's `surfcluster.cpp`, taken early for `label.cpp`): a surface's clusters
//!   grown, summarised, sorted, pruned and listed (FS-901, FS-903..FS-907).
//! - [`valcopy`]: the copies between a surface's vertex fields and its vectors (FS-908).
//! - [`mht`] (fs.surf's `mrishash.cpp`, taken early for `mrisMarkIntersections`): the surface hash
//!   table of faces or vertices, the faces' self-intersection tests (FS-909..FS-913); [`tritri`]:
//!   the triangle-triangle and ray-triangle intersections; [`vals`]: the hole filling of a surface
//!   map (FS-914, FS-915).
//! - [`valmarks`] and [`valfilter`] (fs.surf's `mrisurf_vals.cpp`, taken early): the marks, the
//!   per-vertex settings, the rip flags and the face tests (FS-917); the averages, medians,
//!   Gaussian, mode and soap-bubble filters of the per-vertex values (FS-971..FS-973); [`sampdist`]:
//!   the long-range neighbours sampled with their distances (FS-974..FS-977).
//! - [`props11`]: a surface moved to Talairach space (FS-629), the vertex-to-voxel conversions, the
//!   normal-dot and principal-curvature distributions (FS-626..FS-628), Ashburner's triangle energy.
//! - [`patchread`] (relay 45 of track D): the patch readers `MRISreadPatchNoRemove` and
//!   `MRISreadPatch` (FS-1006..FS-1010); [`sampled`]: the surface deformation's sampled energies
//!   with `MRISsampleFaceCoordsCanonical` (FS-1011, FS-1012); [`overlap`]: the ray along a normal
//!   through the face table's faces and the faces overlapping a face.
//! - [`resample`], [`surfsmooth`] (relay 4 of track G, for `mri_surf2surf`): values taken to another surface by
//!   the registrations' nearest vertices; averages with the neighbours and a Gaussian on the sphere.
//! - [`x87pairs`]: the edges' and faces' `long double` numbers in pairs of `double`s (relays 80 and 81 of track D).
//! - [`geomtools`], [`distfield`], [`obbtree`], [`ribbonseg`] (relay 4 of track G, for `mris_volmask`): a point's
//!   distance to a triangle, a volume's distances to a surface, whether a point is inside it, a
//!   segmentation's cortex set from the surfaces.
//! - [`vol2surf`] (relay 4 of track F, for `mri_vol2surf`): a volume sampled at the vertices, or at steps
//!   along their normals; the vertex nearest a point.
//! - [`gcsa`] (relay 3 of track G, for `mris_ca_label`): the surface atlas of labels, its reading and the
//!   labelling of a surface with it (FS-1681..FS-1688).
//! - [`mrisp_val`] (relay 2 of track G, for `mri_watershed`): a map on the sphere ([`mrisp`]) sampled in
//!   a direction.
//! - [`vol2surf`] (relay 4 of track F, for `mri_vol2surf`): a volume sampled at the vertices, or at steps
//!   along their normals; the vertex nearest a point.
#![forbid(unsafe_code)]

pub mod aaa;
pub mod alloc;
pub mod annot;
pub mod base;
pub mod basemisc;
pub mod binarize;
pub mod brainvol;
pub mod cols;
pub mod coords;
pub mod cortexlabel;
pub mod curvfile;
pub mod curvio;
pub mod defects2seg;
pub mod discrete;
pub mod dist;
pub mod distfield;
pub mod edges;
pub mod facenorm;
pub mod field_code;
pub mod formats;
pub mod gcsa;
pub mod geomtools;
pub mod gifti;

pub mod gifti_write;
pub mod ico;
pub mod labelmap;
pub mod labelsurf;
pub mod look;
pub mod lta;
pub mod ltamul;
pub mod metric;
pub(crate) mod metricfast;
pub mod mht;
pub mod mhtfind;
pub mod mp;
pub mod mp_faster;
pub mod mp_slow;
pub mod mriflood;
pub mod mris;
pub mod mris_mp;
pub mod mrisp;
pub mod mrisp_fields;
pub mod mrisp_make;
pub mod mrisp_val;
pub mod mrisurf;
pub mod names;
pub mod nbhd;
pub mod nearest;
pub mod nearfaces;
pub mod obbtree;
pub mod overlap;
pub mod overlay;
pub mod par;
pub mod patchread;
pub mod positions;
pub mod project;
pub mod props;
pub mod props10;
pub mod props11;
pub mod props2;
pub mod props3;
pub mod props4;
pub mod props5;
pub mod props6;
pub mod props7;
pub mod props8;
pub mod props9;
pub(crate) mod readfast;
pub mod readwrite;
pub mod resample;
pub mod ribbonseg;
pub(crate) mod rings;
pub mod ripmidline;
pub mod sampdist;
pub(crate) mod sampfast;
pub mod sampled;
pub mod scanf;
pub mod sclust;
pub mod sfile;
pub mod soap;
pub mod sras;
pub mod stl;
pub mod surfbase;
pub mod surfmri;
pub mod surfread;
pub mod surfsmooth;
pub mod surfvals;
pub mod surfvol;
pub mod thickness;
pub mod topology;
pub mod toprest;
pub mod trifile;
pub mod tritri;
pub mod upsample;
pub mod valcopy;
pub mod valfile;
pub mod valfilter;
pub mod valmarks;
pub mod valrest;
pub mod vals;
pub mod views;
pub mod vol2surf;
pub mod vpos;
pub mod x87pairs;
