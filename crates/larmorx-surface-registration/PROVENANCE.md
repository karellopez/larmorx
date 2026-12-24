# Provenance: larmorx-surface-registration

**Clean-room implementation of a method of larmorx's own, written from published papers and measurements. No
MSM code was used.** It stands in the place of MSM (fMRIPrep's `msm`) and is no copy or rewrite of it, nor of any
other program. The reasons, with the two patents in force:
[docs/msm-patents.md](../../docs/msm-patents.md).

## What was never read

Its author never opened the source of MSM_HOCR or newMSM, of FastPD, ELC or QPBO, FreeSurfer's source, larmorx's
FreeSurfer, FSL and GPL replicas (`crates-freesurfer/`, `crates-nc/`, `crates-gpl/`), the findings written from those
sources, or Connectome Workbench's source, and did not read the patents' texts beyond `docs/msm-patents.md`. MSM and
Workbench were run as programs, from fMRIPrep 25.2.6's image, with sMRIPrep's (Apache-2.0) own calls and settings, and
only what they wrote was measured. Nothing in the method labels displacements, uses a Markov random field or a
primal-dual solver.

## Where each idea was published

| Part of the crate | Idea | Published |
|---|---|---|
| `register`, `energy` | a person's folds aligned to a standard's on the sphere by a squared difference and a price on distortion, from coarse to fine, by derivatives | Fischl, Sereno, Tootell and Dale, *High-resolution intersubject averaging and a coordinate system for the cortical surface*, Human Brain Mapping 8:272-284, 1999 |
| `energy` | the price of a change of shape: `Q / 2J`, the sum of the squared stretches over the area ratio (MIPS), the same for a map and its inverse, infinite at a fold | Hormann and Greiner, *MIPS: an efficient global parametrization method*, Curve and Surface Design: Saint-Malo 1999, 2000 |
| `energy` | with it a price on the area ratio, `J + 1/J` | Degener, Meseth and Klein, *An adaptable surface parameterization method*, 12th International Meshing Roundtable, 2003 |
| `energy` | an elastic energy that is infinite at a fold, to keep an image registration one to one | Droske and Rumpf, *A variational approach to nonrigid morphological image registration*, SIAM Journal on Applied Mathematics 64:668-687, 2004 |
| `energy` | the sum of the squared stretches from the edges' squares and the cotangents of the opposite angles | Pinkall and Polthier, *Computing discrete minimal surfaces and their conjugates*, Experimental Mathematics 2:15-36, 1993 |
| `energy`, `register` | Gauss-Newton steps, halved until the energy falls enough | textbook; Armijo, Pacific Journal of Mathematics 16, 1966 |
| `lesion` | what a lesion hides counts nothing in the fit: cost-function masking | Brett, Leff, Rorden and Ashburner, *Spatial normalization of brain images with focal lesions using cost function masking*, NeuroImage 14:486-500, 2001 |
| `metric` (an experiment) | the price begins from the cortex's own distances, not from the sphere's | Fischl, Sereno, Tootell and Dale, 1999 (above) |
| `metric` | a deformation measured by its metric tensor, a person's against the average person's | Thompson, Woods, Mega and Toga, *Mathematical/computational challenges in creating deformable and probabilistic atlases of the human brain*, Human Brain Mapping 9:81-92, 2000 |
| `register` | the standard's folds weighed by how alike they are between people (`Input::weight` of the reference) | Fischl, Sereno, Tootell and Dale, 1999 (above) |
| `solve` | conjugate gradients with a block-diagonal preconditioner, stopped early | Hestenes and Stiefel, 1952; Dembo, Eisenstat and Steihaug, SIAM Journal on Numerical Analysis 19, 1982 |
| `icosphere` | nested meshes of the sphere from an icosahedron | Baumgardner and Frederickson, SIAM Journal on Numerical Analysis 22:1107-1115, 1985 |
| `locate` | the walk to the triangle that holds a point | Devillers, Pion and Teillaud, *Walking in a triangulation*, International Journal of Foundations of Computer Science 13:181-199, 2002 |
| `rotation` | a grid of rotations, the best improved by Gauss-Newton steps; the rotation from the tangent of a quarter of its angle (modified Rodrigues parameters) | textbook |
| `rotation` | the grid on a body-centred cubic lattice, the one that leaves the least uncovered for its number of points | Conway and Sloane, *Sphere Packings, Lattices and Groups*, 1988 |
| `rotation`, `icosphere` | the sixty rotations of the icosahedron, which lay the nested meshes on themselves, so that one reading of the standard's map serves sixty rotations | the group: textbook (Klein, 1884); its use here is this crate's own |
| `rotation` | the rotation nearest to a movement: the polar decomposition by Newton's steps | Higham, *Computing the polar decomposition with applications*, SIAM Journal on Scientific and Statistical Computing 7:1160-1174, 1986 |
| `untangle` | a patch with a fixed border drawn without folds, each vertex inside in the middle of its neighbours | Tutte, *How to draw a graph*, Proceedings of the London Mathematical Society 13:743-767, 1963 |
| `untangle` | triangles that lie turned over opened and evened out together, by the price above with a positive number near the area in its denominator | Escobar, Rodriguez, Montenegro, Montero and Gonzalez-Yuste, *Simultaneous untangling and smoothing of tetrahedral meshes*, Computer Methods in Applied Mechanics and Engineering 192:2775-2787, 2003 |
| `untangle` | the number of a surface's handles from its vertices, edges and triangles | Euler; textbook |

All of it was public before 16 July 2007, the first date of the patents named above. The combination (this energy with
the maps' gain and offset fitted anew at each step, on nested meshes, several rotations carried through the coarse
stages) is this crate's; no patent on it was met in a short search (2026-12-23: Google Patents and the literature's own
references; the one patent on the sphere it brought up, US 6,633,686 of Washington University, large-deformation
diffeomorphisms by a velocity field, is another method and is listed there as expired since 2019-05-24). That is a
reading by the author, not legal advice.

## FreeSurfer's files

`surface` reads FreeSurfer's own surfaces and value files through larmorx's clean rooms of them (`larmorx-fs-surf`,
`larmorx-fs-core`), written from this repository's specifications; none of FreeSurfer's code is in either.

## Data

The crate holds no data. `standard` names four files of the HCP pipelines (version 5.0.0; Washington University,
the University of Minnesota, Oxford University and the Human Connectome Project; a licence of the BSD kind), which LARMORX's Python package
fetches from their repository at the first use, with their SHA-256. The reference map used on the bench (`{L,R}.refsulc.164k_fs_LR.shape.gii`, the HCP pipelines'
average sulcal depth) and fsLR's sphere come from sMRIPrep's package; they are not copied here.
