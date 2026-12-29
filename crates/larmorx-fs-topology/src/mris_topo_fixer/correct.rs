// SPDX-License-Identifier: Apache-2.0
//! Each defect's loops cut one after the other, of many cuts the one that fits the image best (`specs/mris_topo_fixer.md` §5).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Environment, Process, Stop};
use larmorx_fs_surf::crossing::crossing_faces;
use larmorx_fs_surf::shape::{Four, Shape, columns};
use larmorx_fs_surf::threads::each;
use larmorx_fs_surf::{Mesh, Surface, write};

use super::Check;
use super::cut;
use super::known::{self, Known};
use super::loops::{self, Finder, Ground, Loop};
use super::options::Options;
use super::sheet::Sheet;
use super::volume::{Tissues, Volume};
use crate::mris_fix_topology::defects::Defect;
use crate::mris_fix_topology::options::text;
use crate::mris_fix_topology::statistics::{Around, nearest};

/// What the correction needs.
pub(crate) struct Work<'a> {
    pub o: &'a Options,
    pub all: &'a [(usize, Defect)],
    /// The one defect to be corrected, by its place from 1; below 1 all are.
    pub only: i32,
    pub brain: &'a Mri,
}

/// The surface as it is corrected.
struct Body {
    at: Vec<Four>,
    faces: Vec<[u32; 3]>,
    mesh: Mesh,
    /// What a look at all of it finds.
    check: Check,
}

fn euler(faces: impl Iterator<Item = [u32; 3]>) -> i64 {
    let (mut v, mut e) = (Vec::new(), Vec::new());
    let mut n = 0;
    for t in faces {
        n += 1;
        v.extend(t);
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            e.push([a.min(b), a.max(b)]);
        }
    }
    v.sort_unstable();
    v.dedup();
    e.sort_unstable();
    e.dedup();
    v.len() as i64 - e.len() as i64 + n
}

/// Where a patch belongs: its vertices' and its faces' numbers in the whole surface, and each vertex's number in the patch.
struct Places {
    vertices: Vec<u32>,
    faces: Vec<u32>,
    number: Vec<u32>,
}

impl Body {
    /// The faces whose corners are all in `inside`, as a surface of their own.
    fn patch(&self, inside: &[bool]) -> (Sheet, Places) {
        let mut places = Places {
            vertices: Vec::new(),
            faces: Vec::new(),
            number: vec![u32::MAX; self.at.len()],
        };
        for (v, _) in inside.iter().enumerate().filter(|(_, i)| **i) {
            places.number[v] = places.vertices.len() as u32;
            places.vertices.push(v as u32);
        }
        let mut faces = Vec::new();
        for (f, t) in self.faces.iter().enumerate() {
            if t.iter().all(|&v| inside[v as usize]) {
                faces.push(t.map(|v| places.number[v as usize]));
                places.faces.push(f as u32);
            }
        }
        let at = places.vertices.iter().map(|&v| self.at[v as usize]);
        (Sheet::new(at.collect(), faces), places)
    }

    /// A cut patch put in the place of the one it was made from. Of a surface that was whole the patch's vertices alone are looked at again.
    fn put_back(&mut self, q: &Sheet, places: &Places) {
        let before = self.mesh.neighbours();
        let ends: usize = places
            .vertices
            .iter()
            .map(|&v| before.of(v as usize).len())
            .sum();
        self.check.ends -= ends;
        let mut number = places.vertices.clone();
        for (k, at) in q.at.iter().enumerate() {
            if let Some(&v) = places.vertices.get(k) {
                self.at[v as usize] = *at;
            } else {
                number.push(self.at.len() as u32);
                self.at.push(*at);
            }
        }
        self.check.vertices = self.at.len();
        self.check.faces += q.faces.len() - places.faces.len();
        let (mut near, mut own, mut reached) = (Vec::new(), Vec::new(), Vec::new());
        for (k, &v) in number.iter().enumerate() {
            own.clear();
            own.extend(
                q.own[k]
                    .iter()
                    .map(|c| q.faces[c.face()].map(|w| number[w as usize])),
            );
            if k < places.vertices.len() {
                let faces = self.mesh.corners().of(v as usize).iter();
                let faces = faces.map(|c| self.faces[c.face()]);
                own.extend(
                    faces.filter(|t| t.iter().any(|&w| places.number[w as usize] == u32::MAX)),
                );
            }
            near.clear();
            for &w in own.iter().flatten() {
                if w != v && !near.contains(&w) {
                    near.push(w);
                }
            }
            self.check.look(v, &near, &own, &mut reached);
        }
        for (k, t) in q.faces.iter().enumerate() {
            let t = t.map(|v| number[v as usize]);
            match places.faces.get(k) {
                Some(&f) => self.faces[f as usize] = t,
                None => self.faces.push(t),
            }
        }
        self.mesh = Mesh::new(self.at.len(), self.faces.clone());
    }
}

/// The corrected surface: its faces and its vertices' places.
pub(crate) fn correct(p: &mut Process, w: &Work, mut s: Shape) -> Result<(Mesh, Vec<Four>), Stop> {
    let mut known = known::learn(p, w.o, &mut s, w.all, w.brain)?;
    let faces = s.mesh.faces().to_vec();
    let mesh = Mesh::new(s.vertices(), faces.clone());
    let mut b = Body {
        check: Check::of(&mesh),
        mesh,
        at: std::mem::take(&mut s.at),
        faces,
    };
    let mut run = Run {
        o: w.o,
        known: &mut known,
        threads: s.threads,
        saved: 0,
    };
    for ((_, d), n) in w.all.iter().zip(1..) {
        if w.only > 0 && n != w.only {
            continue;
        }
        run.defect(p, &mut b, d, n)?;
        run.look(p, &b, w.only)?;
    }
    Ok((b.mesh, b.at))
}

/// A weight below this is none.
const NOTHING: f32 = f32::EPSILON;

/// How well a patch fits: the whole, the volume's part and the curvatures'.
#[derive(Clone, Copy, Debug, Default)]
struct Fitness {
    whole: f64,
    volume: f64,
    bent: f64,
}

/// What a run keeps from one defect to the next.
struct Run<'a> {
    o: &'a Options,
    known: &'a mut Known,
    threads: usize,
    /// How many patches were written (`-write`).
    saved: usize,
}

/// One try at a loop: what is said of it, the patch, how it fits, and the same of the patch drawn to the image's border (which has no fitness
/// where it crosses itself).
#[derive(Default)]
struct Try {
    said: Vec<u8>,
    sheet: Option<Sheet>,
    crosses: bool,
    fits: Option<Fitness>,
    pulled: Option<(Sheet, Option<Fitness>)>,
    /// To be judged once more by the run's own process: there is something to say.
    again: bool,
}

/// A stream that only tells whether something was written.
struct Heard(Arc<AtomicBool>);

impl std::io::Write for Heard {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.store(true, Ordering::Relaxed);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// One defect's search.
struct Site<'a> {
    n: i32,
    /// The faces a loop may begin at.
    most: usize,
    volume: Option<Volume>,
    around: &'a Around,
}

/// The patches made and those that cut themselves.
#[derive(Clone, Copy, Debug, Default)]
struct Made {
    all: usize,
    crossed: usize,
}

impl Run<'_> {
    fn defect(&mut self, p: &mut Process, b: &mut Body, d: &Defect, n: i32) -> Result<(), Stop> {
        let o = self.o;
        let mut inside = vec![false; b.at.len()];
        for &v in d.vertices.iter().chain(&d.border) {
            inside[v as usize] = true;
        }
        let (mut q, places) = b.patch(&inside);
        let x = euler(q.faces.iter().copied());
        let line = "X".repeat(48);
        let t = format!(
            "\n{line}\nCorrecting Topology of defect {n} with euler number {x} ({} loops) \n",
            (1 - x) / 2
        );
        p.put_err(t.as_bytes());
        if x == 1 {
            p.put_err(format!("   Nothing to correct for defect {n}!!\n").as_bytes());
            return Ok(());
        }
        let around = self.known.around(p, &places.vertices, &b.mesh)?;
        if o.verbose != 0 {
            let t = self.known.told(n, &places.vertices, &b.at, &around);
            p.put_err(t.as_bytes());
        }
        let normals = {
            let mut whole = Shape::bare(Arc::new(b.mesh.clone()), std::mem::take(&mut b.at));
            whole.measure_face_areas();
            b.at = std::mem::take(&mut whole.at);
            whole.face
        };
        let mut site = Site {
            n,
            most: q.faces.len(),
            volume: None,
            around: &around,
        };
        if o.volume.abs() >= f64::from(NOTHING) {
            let v = Volume::new(
                &b.mesh,
                &b.at,
                &normals,
                &places.vertices,
                &places.number,
                &self.known.image,
                Tissues {
                    white: around.means[0],
                    gray: around.means[1],
                    contrast: self.known.contrast,
                },
            );
            if o.verbose >= 4 {
                let [w, h, d] = v.size;
                p.put_err(
                    format!("      defect volume : {w} by {h} by {d} (scale = 3)\n").as_bytes(),
                );
            }
            site.volume = Some(v);
        }
        if x % 2 == 0 {
            p.put_err(format!("\n\n Surface non Valid {x}\n\n\n").as_bytes());
            return Ok(());
        }
        q.measure(p);
        if let Some(v) = &mut site.volume {
            v.begin(&q);
        }
        let loops = (1 - x) / 2;
        let faces = site.most as f32;
        let tries = i64::from(nearest((o.part * faces + 1.0).into())).min(2000 / loops);
        let seeds = nearest((o.loop_part * faces + o.least as f32).into());
        let mut made = Made::default();
        let mut best = Fitness::default();
        for k in 1..=loops {
            if o.verbose >= 3 {
                p.put_err(format!("      max face = {}({}) - loop = {k} ({loops})  - ntries = [{tries},{seeds}]\n", site.most, q.faces.len()).as_bytes());
            }
            let Some((s, f)) = self.cut_loop(p, &site, &q, tries, seeds, &mut made)? else {
                p.put_err(format!("PBM : Could Not Increase Euler Number for defect {n}\nPBM : Could not correct topology\n").as_bytes());
                return Ok(());
            };
            (q, best) = (s, f);
            if euler(q.faces.iter().copied()) == 1 {
                self.saved = 0;
            }
        }
        b.put_back(&q, &places);
        if o.verbose != 0 {
            let f = text("%3.5f", f64::from(best.whole as f32));
            p.put_err(format!("INITIAL FITNESS :  0.00000 \nFINAL FITNESS   :  {f} \n# generated patches : {} ({} self-intersecting)\n", made.all, made.crossed).as_bytes());
        }
        Ok(())
    }

    /// The whole surface looked at after a defect.
    fn look(&self, p: &mut Process, b: &Body, only: i32) -> Result<(), Stop> {
        let check = &b.check;
        p.put_err(format!("AFTER CORRECTION, EULER IS {} \n", check.euler()).as_bytes());
        if self.o.verbose >= 3 {
            p.put_err(check.told().as_bytes());
        }
        if check.is_whole() {
            return Ok(());
        }
        if self.o.verbose < 3 {
            p.put_err(check.told().as_bytes());
        }
        p.put_out(b"The original surface is not a valid tessellated manifold anymore!!!\\n");
        p.put_err(b"\nAbort !!!\n");
        let t = format!("Defect #{only}: The topology correction generated an invalid surface");
        Err(super::refuse(p, codes::NO_FILE, &[t.as_bytes()]))
    }

    /// The best of the patches with one loop less.
    fn cut_loop(
        &mut self,
        p: &mut Process,
        site: &Site,
        q: &Sheet,
        mut tries: i64,
        seeds: i32,
        made: &mut Made,
    ) -> Result<Option<(Sheet, Fitness)>, Stop> {
        let o = self.o;
        let loud = o.verbose >= 4;
        let cloth = q.cloth();
        let ground = Ground::new(&cloth);
        let mode = p.mode();
        let mut finders = vec![Finder::new(&ground, mode.fix())];
        let mut best: Option<(Sheet, Fitness)> = None;
        let mut here = Made::default();
        let mut t = 0;
        while t < tries {
            // The loops are drawn and cut one after the other: how many numbers a try draws hangs on whether its first cut crosses itself.
            // Then all of a batch are judged, on as many threads as there are, and told and kept in their order. (A batch is one try until
            // something is kept: in the minimal mode the number of tries hangs on that.)
            let many = if best.is_none() && o.minimal {
                1
            } else {
                (4 * self.threads as i64).min(tries - t)
            };
            let mut batch = Vec::new();
            for _ in 0..many {
                let mut said = Vec::new();
                if loud {
                    let part = text("%3.2f", f64::from(100.0 * t as f32 / tries as f32));
                    said.extend(format!("\r      {part}% [{t:5},{tries:5}]").bytes());
                }
                let first = t == 0;
                t += 1;
                let mut cut = |p: &mut Process, small: bool, said: &mut Vec<u8>| {
                    finders[0].forget();
                    let c = if first {
                        shortest(p, &mut finders, self.threads, seeds, site.most)?
                    } else {
                        drawn(p, &mut finders[0], site.most)?
                    };
                    let c = c.and_then(|l| cut::along(p, &cloth, &l, small));
                    let Some(c) = c.filter(|c| c.euler() == cloth.euler() + 2) else {
                        said.extend(
                            format!(
                                "\r      PBM: Euler Number incorrect for surface (defect {})\n",
                                site.n
                            )
                            .bytes(),
                        );
                        return Ok(None);
                    };
                    // (measured first: a vertex without a normal moves)
                    let mut s = Sheet::of(&c);
                    s.measure(p);
                    Ok::<_, Stop>(Some(s))
                };
                let mut one = cut(p, true, &mut said)?;
                // (one that failed counts too: observed)
                here.all += 1;
                let mut crosses = o.uncrossed && one.as_ref().is_some_and(crosses_itself);
                if crosses {
                    here.crossed += 1;
                    said.extend(self.crossed());
                    one = cut(p, false, &mut said)?;
                    here.all += 1;
                    crosses = one.as_ref().is_some_and(crosses_itself);
                }
                if crosses {
                    here.crossed += 1;
                    said.extend(self.crossed());
                    if o.minimal && best.is_none() {
                        tries = tries.max(50);
                    }
                }
                batch.push(Try {
                    said,
                    sheet: one,
                    crosses,
                    ..Try::default()
                });
            }
            each(self.threads, batch.iter_mut().collect(), |t: &mut Try| {
                let spoke = Arc::new(AtomicBool::new(false));
                let [out, err] = [(); 2].map(|()| Box::new(Heard(spoke.clone())));
                let mut own = Process::new(Environment::default(), mode, out, err);
                let done = self.judge(&mut own, t, site, q.at.len());
                t.again = done.is_err()
                    || !own.take_notices().is_empty()
                    || spoke.load(Ordering::Relaxed);
            });
            for mut t in batch {
                p.put_err(&t.said);
                if t.again {
                    // (something to say: once more, with our own voice)
                    self.judge(p, &mut t, site, q.at.len())?;
                }
                let Some(s) = t.sheet else {
                    continue;
                };
                if let Some(f) = t.fits {
                    self.keep(p, site, s, f, &mut best, "(o)is")?;
                }
                let Some((s, f)) = t.pulled else {
                    continue;
                };
                here.all += 1;
                match f {
                    Some(f) => self.keep(p, site, s, f, &mut best, "(M) is")?,
                    None => {
                        here.crossed += 1;
                        p.put_err(&self.crossed());
                    }
                }
            }
        }
        if loud {
            p.put_err(b"\r                             \r");
        }
        if o.verbose >= 3 {
            p.put_err(
                format!(
                    "      {} patches have been generated - {} self-intersected\n",
                    here.all, here.crossed
                )
                .as_bytes(),
            );
        }
        made.all += here.all;
        made.crossed += here.crossed;
        Ok(best)
    }

    /// What is said of a patch that crosses itself.
    fn crossed(&self) -> Vec<u8> {
        if self.o.verbose >= 4 {
            b"\r      SELF-INTERSECTING PATCH\n".to_vec()
        } else {
            Vec::new()
        }
    }

    /// A try's patch judged, as it was cut and once more after it was drawn to the image's border.
    fn judge(&self, p: &mut Process, t: &mut Try, site: &Site, given: usize) -> Result<(), Stop> {
        let Some(s) = &t.sheet else {
            return Ok(());
        };
        t.fits = if t.crosses {
            None
        } else {
            Some(self.fitness(p, site, s)?)
        };
        if self.o.smooth == 0 && !self.o.fit {
            return Ok(());
        }
        let mut s = s.clone();
        self.pull(&mut s, given, site);
        t.pulled = Some(if self.o.uncrossed && crosses_itself(&s) {
            (s, None)
        } else {
            s.measure(p);
            let f = self.fitness(p, site, &s)?;
            (s, Some(f))
        });
        Ok(())
    }

    fn fitness(&self, p: &mut Process, site: &Site, s: &Sheet) -> Result<Fitness, Stop> {
        let mut f = Fitness::default();
        if let Some(v) = site
            .volume
            .as_ref()
            .filter(|v| v.size.iter().all(|n| *n >= 5))
        {
            f.volume = v.term(s);
            f.whole = self.o.volume * f.volume;
        }
        if self.o.curvature != 0.0 {
            f.bent = -s.bent(p)?;
            f.whole += self.o.curvature * f.bent;
        }
        Ok(f)
    }

    /// A patch kept where it is the first or fitter than the best.
    fn keep(
        &mut self,
        p: &mut Process,
        site: &Site,
        s: Sheet,
        f: Fitness,
        best: &mut Option<(Sheet, Fitness)>,
        how: &str,
    ) -> Result<(), Stop> {
        if best.as_ref().is_some_and(|(_, b)| {
            f.whole.partial_cmp(&b.whole) != Some(std::cmp::Ordering::Greater)
        }) {
            return Ok(());
        }
        let (s, _) = best.insert((s, f));
        if self.o.verbose >= 3 {
            let (v, c) = (-f.volume as f32, -f.bent as f32);
            let q = (-2.0 * f.bent) as f32;
            let [curv, unmri] = [f64::from(q + c) / 3.0, v.into()].map(|x: f64| text("%3.3f", x));
            let [c, q] = [c, q].map(|x| text("%2.2f", x.into()));
            let whole = text("%3.5f", f.whole);
            let t = format!(
                "\r      BEST FITNESS {how} {whole} \n         mri =0.000   curv = {curv} unmri = {unmri}\n         ( f=0.00 , v=0.00 , c={c} , q= {q}  ) \n         ( f=0.00 , v=0.00 , c={c} , q= {q} ) \n"
            );
            p.put_err(t.as_bytes());
        }
        if self.o.write {
            let name = format!("./defect_{}_{}.asc", site.n, self.saved);
            self.saved += 1;
            let mesh = Arc::new(Mesh::new(s.at.len(), s.faces.clone()));
            let patch = Surface::new(mesh, columns(&s.at));
            write::mris_write(p, &patch, name.as_bytes())?;
        }
        Ok(())
    }

    /// The new vertices and those around them moved to where the image has the tissues' border.
    fn pull(&self, s: &mut Sheet, given: usize, site: &Site) {
        let n = s.at.len();
        let mut mark: Vec<bool> = (0..n).map(|v| v >= given).collect();
        for _ in 0..3 {
            let before = mark.clone();
            for v in (0..n).filter(|&v| before[v]) {
                s.near[v].iter().for_each(|&w| mark[w as usize] = true);
            }
        }
        let list: Vec<usize> = (0..n).filter(|&v| mark[v] && s.is_inner(v)).collect();
        let faces: Vec<u32> = (0..s.faces.len() as u32).collect();
        let every: Vec<u32> = (0..n as u32).collect();
        let mean = f64::from((site.around.means[0] + site.around.means[1]) / 2.0);
        let image = &self.known.image;
        let mut next = vec![[0f32; 4]; list.len()];
        for _ in 0..40 {
            for (to, &v) in next.iter_mut().zip(&list) {
                let (q, n) = (s.at[v].map(f64::from), s.normal[v].map(f64::from));
                let mut m = [0f64; 3];
                for &w in &s.near[v] {
                    let o = s.at[w as usize];
                    (0..3).for_each(|k| m[k] += f64::from(o[k]));
                }
                let m = m.map(|c| c / s.near[v].len() as f64);
                let at = |by: f64| image.at(std::array::from_fn(|k| q[k] + by * n[k]));
                let (white, mid, gray) = (at(-0.5), at(0.0), at(0.5));
                let mut g = (white - gray) * (mid - mean);
                if g.abs() > 0.1 {
                    g = 0.1 * g / g.abs();
                }
                *to = std::array::from_fn(|k| {
                    if k == 3 {
                        0.0
                    } else {
                        (q[k] + 0.5 * (0.5 * (m[k] - q[k]) + g * n[k])) as f32
                    }
                });
            }
            for (&v, q) in list.iter().zip(&next) {
                s.at[v] = *q;
            }
            s.measure_around(&faces, &every);
        }
    }
}

fn crosses_itself(s: &Sheet) -> bool {
    let mesh = Mesh::new(s.at.len(), s.faces.clone());
    crossing_faces(&mesh, &s.at, 1).contains(&true)
}

/// A face a loop is looked for from.
fn seed(p: &mut Process, most: usize) -> Result<u32, Stop> {
    loop {
        let s = nearest(p.random_number(0.0, most as f64 - 1.0)?);
        if (s as usize) < most {
            return Ok(s as u32);
        }
    }
}

/// The shortest of the loops from some seeds.
fn shortest(
    p: &mut Process,
    finders: &mut Vec<Finder>,
    threads: usize,
    tries: i32,
    most: usize,
) -> Result<Option<Loop>, Stop> {
    // (one is drawn before: observed)
    seed(p, most)?;
    let seeds: Result<Vec<u32>, Stop> = (0..tries.max(1)).map(|_| seed(p, most)).collect();
    Ok(loops::shortest(p, finders, threads, &seeds?))
}

/// A loop from a seed, one of two by chance; ten seeds until one has a loop.
fn drawn(p: &mut Process, finder: &mut Finder, most: usize) -> Result<Option<Loop>, Stop> {
    for _ in 0..10 {
        let from = seed(p, most)?;
        let mut all = finder.told(p, from);
        if all.len() == 2 {
            let second = nearest(p.random_number(0.0, 1.0)?) == 1;
            all.swap_remove(usize::from(!second));
        }
        if let Some(l) = all.pop() {
            return Ok(Some(l));
        }
    }
    Ok(None)
}
