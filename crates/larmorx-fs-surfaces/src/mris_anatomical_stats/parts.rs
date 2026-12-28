// SPDX-License-Identifier: Apache-2.0
//! What a run reads, and what it says of a structure (`specs/mris_anatomical_stats.md` §2).

use larmorx_core::defects::FS_1638;

use larmorx_fs_core::files::{file_exists, has_folder};

use super::*;

/// The file an annotation's name means (`specs/freesurfer-surfio.md` §81), once it is read: its time is told.
fn file_of(p: &Process, surface: &Surface, name: &[u8]) -> Vec<u8> {
    let mut file = name.to_vec();
    if !has_folder(name) {
        let side: &[u8] = if surface.hemisphere.code() == 0 {
            b"lh"
        } else {
            b"rh"
        };
        let last = names::last_part(name);
        // (FreeSurfer puts the side before a name that has it already: FS-355)
        let has = if p.mode().reproduce() {
            last.eq_ignore_ascii_case(side)
        } else {
            last.starts_with(b"lh") || last.starts_with(b"rh")
        };
        let folder = names::folder(&surface.name);
        file = [folder, b"/../label/", side, b".", last].concat();
        if has {
            file = [folder, b"/../label/", last].concat();
        }
    }
    for ending in [&b""[..], b".mgz", b".annot"] {
        let whole = [&file[..], ending].concat();
        if file_exists(&whole) {
            return whole;
        }
    }
    name.to_vec()
}

/// The volume's voxels are 1 mm³ but for this much.
const SAME: f64 = 0.01;

impl Run<'_> {
    /// Every vertex's own volume (`-th3`); none after a reader's message.
    pub(super) fn volumes(&self, p: &mut Process, s: &Shape) -> Result<Option<Vec<f32>>, Stop> {
        p.put_out(b"Using TH3 vertex volume calc\n");
        let mut both: Vec<Vec<Four>> = Vec::new();
        for (name, line) in [("white", 229), ("pial", 235)] {
            let name = self.named(p, "surf", name.as_bytes(), line);
            let Some(other) = read::mris_read(p, &name, true)? else {
                return Ok(None);
            };
            both.push(fours(&other.position));
        }
        let name = self.named(p, "label", b"cortex.label", 241);
        let Some(label) = p.label_read(None, &name)? else {
            return Ok(None);
        };
        let n = s.vertices();
        if both.iter().any(|b| b.len() != n) {
            if !p.mode().reproduce() {
                p.note(&FS_1639, "an error (FreeSurfer reads outside its memory)");
                let sizes: Vec<usize> = both.iter().map(Vec::len).collect();
                let t = format!(
                    "{PROGRAM}: the white and pial surfaces do not have the same vertices ({} and {}, the surface measured {n})\n",
                    sizes[0], sizes[1]
                );
                p.put_err(t.as_bytes());
                return Ok(None);
            }
            p.note(&FS_1639, "the origin for vertices that do not exist");
            for b in &mut both {
                b.resize(n, [0.0; 4]);
            }
        }
        let mut inside = vec![false; n];
        for q in label.points() {
            if let Some(i) = usize::try_from(q.vno).ok().and_then(|v| inside.get_mut(v)) {
                *i = true;
            }
        }
        let (own, prisms, vertices) = measures::volumes(s, &both[0], &both[1], &inside);
        let t = format!(
            "Total face volume {}\nTotal vertex volume {} (mask=0)\n",
            text("%g", prisms),
            text("%g", vertices)
        );
        p.put_out(t.as_bytes());
        Ok(Some(own))
    }

    /// The thickness of the cortex at each vertex, smoothed when that is asked for.
    pub(super) fn thickness(
        &self,
        p: &mut Process,
        surface: &Surface,
        s: &Shape,
    ) -> Result<Vec<f32>, Stop> {
        let mut v = Values::none(surface.mesh.vertices());
        let name = shown(&self.o.thickness);
        if values::read_values(p, surface, name, &mut v)? != 0 {
            if !p.mode().reproduce() {
                p.note(&FS_1636, "an error (FreeSurfer goes on with zeros)");
                return Err(end(
                    p,
                    codes::NO_FILE,
                    &[b"could not read thickness file ", name],
                ));
            }
            p.note(&FS_1636, "a thickness of 0 everywhere");
        }
        let mut v = v.curvature;
        let n = self.o.smooth;
        if n > 0 {
            p.put_out(
                format!("Smooth thickness and area map with {n} iterations on surface\n")
                    .as_bytes(),
            );
            average(s, &mut v, n, self.threads);
        }
        Ok(v)
    }

    /// The regions of an annotation, and whether their colours could not be written.
    pub(super) fn annotation(
        &self,
        p: &mut Process,
        surface: &Surface,
        name: &[u8],
    ) -> Result<(Structures, bool), Stop> {
        let (a, status) = Annotation::read(p, surface, name)?;
        if status != 0 {
            let parts = [b" could  not read annotation file ", name];
            return Err(end(p, codes::NO_FILE, &parts));
        }
        let mut late = false;
        if let Some(file) = &self.o.colours {
            p.put_out(&[b"Saving annotation colortable ", &file[..], b"\n"].concat());
            if let Some(t) = &a.table {
                late = p.ctab_write_file_ascii(t, file) != 0;
            }
        }
        let Some(t) = &a.table else {
            if p.mode().reproduce() {
                p.note(&FS_1641, "FreeSurfer's crash");
                p.error_printf(codes::BAD_PARM, b"CTABfindAnnotation: ct was NULL");
                return Err(Stop::Exit(139));
            }
            p.note(&FS_1641, "FreeSurfer's own message, which it never reaches");
            let what = b"no color table loaded - cannot translate annot  file";
            return Err(end(p, codes::BAD_FILE, &[what]));
        };
        let names = t.entries.iter().map(|e| {
            let name = &e.as_ref()?.name;
            (!LEFT_OUT.contains(&&name[..])).then(|| name.clone())
        });
        // (a region's colour looked for once)
        let mut known = std::collections::HashMap::new();
        let mut place = |a: i32| *known.entry(a).or_insert_with(|| find_annotation(t, a));
        Ok((
            Structures {
                of: a.of.iter().map(|&a| place(a)).collect(),
                names: names.collect(),
                named: Some(a.of.iter().map(|&a| a > 0).collect()),
                found: Some(file_of(p, surface, name)),
            },
            late,
        ))
    }

    /// `-h`: the volume read, which nobody looks at.
    pub(super) fn histogram(&self, p: &mut Process) -> Result<(), Stop> {
        let o = self.o;
        if o.histogram.is_none() {
            return Ok(());
        }
        let ending: &[u8] = if o.compressed { b".mgz" } else { b"" };
        let name = [&self.folder[..], b"/mri/", shown(&o.volume), ending].concat();
        let long = name.len() >= options::ROOM;
        let name = names::cut(p, name, "main", 377);
        if long && p.mode().reproduce() {
            // (observed: the cut name overruns the next one made of it)
            p.put_err(b"*** buffer overflow detected ***: terminated\n");
            return Err(Stop::Exit(134));
        }
        p.put_err(&[b"reading volume ", &name[..], b"...\n"].concat());
        if p.mri_read(&name, ftype::UNKNOWN, true)?.is_none() {
            let parts = [b"could not read input volume ", &name[..]];
            return Err(end(p, codes::NO_FILE, &parts));
        }
        Ok(())
    }

    /// The vertices of a label as the only structure; none after a message. `named`: what an annotation says of the vertices.
    pub(super) fn label(
        &self,
        p: &mut Process,
        name: &[u8],
        vertices: usize,
        named: Option<Vec<bool>>,
    ) -> Result<Option<Structures>, Stop> {
        let mut file = [&self.folder[..], b"/label/", name].concat();
        file = names::cut(p, file, "main", 421);
        if CFile::open(&file, b"r").is_err() {
            file = names::cut(p, name.to_vec(), "main", 428);
        }
        let Some(label) = p.label_read(None, &file)? else {
            // (the subject's name stands where the program's would)
            let t = [self.subject, b": could not read label file ", &file, b"\n"].concat();
            p.error_exit(codes::NO_FILE, &t)?;
            return Ok(None);
        };
        let mut of = vec![-1; vertices];
        for (k, q) in label.points().iter().enumerate() {
            if q.vno >= vertices as i32 {
                let t = format!(
                    "ERROR: label point {k} has vertex number = {}, but surface only has {vertices} vertices\nMake sure that the label and surface come from the same hemisphere of the same subject.\nMake sure that the label was created after the surface.\n",
                    q.vno
                );
                p.put_out(t.as_bytes());
                return Ok(None);
            }
            if let Ok(v) = usize::try_from(q.vno) {
                of[v] = 1;
            }
        }
        Ok(Some(Structures {
            of,
            names: vec![None, Some(name.to_vec())],
            named,
            found: Some(file),
        }))
    }

    /// The thicknesses that count.
    pub(super) fn range(&self, p: &mut Process) -> Option<[f32; 2]> {
        let range = self.o.range?;
        if p.mode().reproduce() {
            p.note(&FS_1638, "every thickness counts, as in FreeSurfer");
            return None;
        }
        p.note(
            &FS_1638,
            "the thicknesses in the range alone (the option does nothing in FreeSurfer)",
        );
        Some(range)
    }

    /// The table begun: its file, and the cortex's vertices and its area, which its head tells. `name`: the table's, `file`: the surface's.
    pub(super) fn begin(
        &self,
        p: &mut Process,
        [name, file]: [&[u8]; 2],
        surface: &Surface,
        s: &Shape,
        thickness: &[f32],
        structures: &Structures,
    ) -> Result<(std::fs::File, usize, f32), Stop> {
        let Ok(mut to) = std::fs::File::create(path_of(name)) else {
            return Err(end(p, codes::NO_FILE, &[b"couldn't open file ", name]));
        };
        let o = self.o;
        let (mut vertices, mut area, mut mean) = (s.vertices(), s.totals.area, None);
        if let Some(label) = &o.cortex {
            (vertices, area, mean) = self.cortex(s, label, thickness, structures);
        }
        let decided = o.annotation.as_deref().or(o.label.as_deref());
        let about = table::About {
            argv: self.argv,
            subjects: &self.subjects,
            subject: self.subject,
            side: self.side,
            surface: self.surface,
            file: decided.unwrap_or(file),
            dated: structures.found.as_deref().unwrap_or(file),
            vertices,
            area,
            thickness: mean,
        };
        // (what stands in the file already stays there when the brain's volumes end the program)
        let _ = to.write_all(&table::head(p, &about));
        let mut head = Vec::new();
        if o.global {
            p.put_out(b"Global\n");
            let transform = [&self.folder[..], b"/mri/transforms/talairach.xfm"].concat();
            let mut det = 0f64;
            let intracranial =
                p.mri_estimate_tiv(&transform, INTRACRANIAL, Some(&mut det), &mut FileSystem)?;
            let t = format!(
                "atlas_icv (eTIV) = {} mm^3    (det: {} )\n",
                intracranial as i32,
                text("%3f", det)
            );
            p.put_out(t.as_bytes());
            let g = &surface.geometry;
            let other_voxels = (f64::from(g.xsize * g.ysize * g.zsize) - 1.0).abs() > SAME;
            let mut compute = |p: &mut Process| brain::volumes(p, &self.folder, self.threads);
            let volumes =
                p.read_cached_brain_volume_stats(self.subject, &self.subjects, &mut compute)?;
            table::brain(
                &mut head,
                &table::Brain {
                    volumes,
                    intracranial,
                    other_voxels,
                },
            );
        }
        table::columns(&mut head);
        let _ = to.write_all(&head);
        Ok((to, vertices, area))
    }

    /// The vertices, the area and the mean thickness of the cortex a label names (with an annotation: of its regions).
    fn cortex(
        &self,
        s: &Shape,
        label: &Label,
        thickness: &[f32],
        structures: &Structures,
    ) -> (usize, f32, Option<f32>) {
        let mut there = vec![false; s.vertices()];
        for q in label.points() {
            if let Some(t) = usize::try_from(q.vno).ok().and_then(|v| there.get_mut(v)) {
                *t = true;
            }
        }
        let corners = s.mesh.corners();
        let (mut n, mut area, mut sum) = (0, 0f32, 0f32);
        for v in (0..there.len()).filter(|&v| there[v]) {
            if structures.named.as_ref().is_some_and(|n| !n[v]) {
                continue;
            }
            n += 1;
            // (a third of each face, a float, added up around the vertex first)
            let own = (corners.of(v).iter()).fold(0f32, |a, c| a + s.face[c.face()][3] / 3.0);
            area += own;
            sum += thickness[v];
        }
        (n, area, Some(sum / n as f32))
    }

    /// What is printed of a structure.
    pub(super) fn tell(&self, p: &mut Process, m: &Measures, name: &[u8]) {
        if self.o.tabular {
            p.put_out(&[table::row(m).as_bytes(), b"  ", name, b"\n"].concat());
        } else {
            p.put_out(&table::paragraph(name, m));
        }
    }

    /// What the log gets of a structure.
    pub(super) fn logged(&self, m: &Measures) -> Vec<u8> {
        let mut to = Vec::new();
        if !self.o.headless {
            to.extend_from_slice(&[b"% ", self.subject, b": <surf area> <gray vol> <thick mean> <thick var> <integ rect. mean curv> <integ rect. Gauss curv> <fold index> <intr curv ind>\n"].concat());
        }
        to.extend_from_slice(table::logged(m).as_bytes());
        to
    }
}
