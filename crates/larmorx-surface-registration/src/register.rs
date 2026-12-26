// SPDX-License-Identifier: Apache-2.0
//! The registration: the best rotation, then the movement from coarse meshes to fine ones.

use rayon::prelude::*;

use crate::energy::{Energy, Parts, Price, System};
use crate::icosphere::Icosphere;
use crate::locate::Mesh;
use crate::maps::{Field, LevelMap, moments, pyramid};
use crate::metric::{Measured, sides};
use crate::rotation::{self, Matrix, Search, around, matrix, nearest, search, turn, within};
use crate::solve::Solver;
use crate::surface::{Change, Surface, change};
use crate::untangle::{Untangled, untangle};
use crate::vec3::{V3, add, dot, scale, sub, unit};
use crate::{Error, fill, sum};

/// One mesh of the way from coarse to fine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    /// The mesh: 642 vertices at level 3, then about four times as many each.
    pub level: usize,
    /// The movement's prices.
    pub price: Price,
    /// At most this many steps.
    pub steps: usize,
}

/// How to register.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub stages: Vec<Stage>,
    /// A stage ends when a step lowers the energy by less than this share of it.
    pub enough: f64,
    /// The linear systems: the residual asked for, the most iterations.
    pub tolerance: f64,
    pub iterations: usize,
    /// The search for the rotation; none when the spheres already lie on each other.
    pub rotation: Option<Search>,
    /// With a search for the rotation, up to this level the movement is found from the best
    /// rotation and from others around it: after each mesh those with the lowest energies go on,
    /// `narrow` times fewer, and one from here on. (The folds have near neighbours: from one start
    /// alone a fold now and then settles beside its own.)
    pub together: usize,
    pub narrow: usize,
    /// How much each map counts (1 where the list ends before the maps do).
    pub importance: Vec<f64>,
    /// The coarsest mesh each map counts on (from the first one where the list ends before the maps do):
    /// a map of small folds may wait until the large ones lie on each other. The first map always counts.
    pub from: Vec<usize>,
    /// How much of its price a change of shape or area costs where the person's weight is 0, more than 0 to 1 (as much as
    /// elsewhere). A lesion's cortex is gone, and the sphere draws what is left of it too small: a soft
    /// patch lets the cortex around it go back to its place.
    pub slack: f64,
    /// Where both sides give a measure: how much the price begins from the cortex's own measure and
    /// not from the sphere's (0 to 1), and the mesh the measure is averaged on.
    pub cortex: (f64, usize),
    /// Takes away from both maps what changes slowly over the sphere: their averages at this level
    /// (2: over about 30 mm), read between its vertices. None: the maps as they are.
    pub flatten: Option<usize>,
    /// The threads (0: every logical CPU). The result does not depend on it.
    pub n_threads: usize,
}

impl Options {
    /// Every stage from 642 to 40,962 vertices at these prices.
    pub fn with_price(price: Price) -> Options {
        Options {
            stages: (3..=6)
                .map(|level| Stage {
                    level,
                    price,
                    steps: 30,
                })
                .collect(),
            enough: 1e-4,
            tolerance: 0.1,
            iterations: 100,
            rotation: Some(Search {
                within: 7.0,
                starts: 24,
                level: 2,
                steps: 30,
                around: vec![10.0, 20.0],
            }),
            together: 4,
            narrow: 4,
            importance: Vec::new(),
            from: Vec::new(),
            slack: 0.2,
            cortex: (1.0, 4),
            flatten: None,
            n_threads: 0,
        }
    }

    /// The movement's stages end at this level, or go on to it at the last one's prices.
    pub fn finest(&mut self, level: usize) {
        self.stages.retain(|s| s.level <= level);
        while let Some(&last) = self.stages.last()
            && last.level < level
        {
            self.stages.push(Stage {
                level: last.level + 1,
                ..last
            });
        }
    }

    /// Little distortion: about that of MSM with sMRIPrep's settings, on the six heads of the bench.
    pub fn gentle() -> Options {
        Options::with_price(Price {
            shape: 0.45,
            area: 0.8,
            steep: 50.0,
        })
    }
}

impl Default for Options {
    /// The balance between the folds' agreement and the distortion chosen on the bench's heads
    /// (`validation/investigations/surface-registration/`): less distortion than FreeSurfer's
    /// registration, more agreement.
    fn default() -> Options {
        Options::with_price(Price {
            shape: 0.5,
            area: 0.5,
            steep: 2.0,
        })
    }
}

/// A sphere and the maps on it, the same ones in the same order for the person and the reference.
/// The sphere's radius does not matter.
pub struct Input<'a> {
    pub sphere: &'a Surface,
    /// Each map: a value for each vertex.
    pub maps: Vec<&'a [f64]>,
    /// Each vertex's weight, 0 to 1 (0: the maps are not known there). The reference's says how
    /// much its places count: a vertex of the person takes the weight of where it lies as each
    /// mesh begins, times its own.
    pub weight: Option<&'a [f64]>,
    /// The cortex's own measure at each vertex ([`crate::metric::measure`]): the person's, the average person's.
    pub measure: Option<&'a [[f64; 6]]>,
}

/// What a stage did.
#[derive(Clone, Debug)]
pub struct Report {
    pub level: usize,
    pub before: Parts,
    pub after: Parts,
    pub steps: usize,
    pub iterations: usize,
    pub seconds: f64,
}

/// How many degrees away another place of the sphere begins ([`Registration::ambiguity`]).
pub const ELSEWHERE: f64 = 40.0;

/// Above this [`Registration::ambiguity`] a registration does not look like one. Of 92 hemispheres
/// (46 people, both distortions) laid rightly the highest is 0.70 and all but five are below 0.45;
/// laid on the other half's standard, with the map's sign turned, or with noise for a map the lowest
/// is 0.81 (`validation/investigations/surface-registration/arriving.py`).
pub const AMBIGUOUS: f64 = 0.75;

/// A rotation the search tried in full.
#[derive(Clone, Debug)]
pub struct Tried {
    /// The maps' correlation with it.
    pub correlation: f64,
    /// The movement from it on the search's own mesh: the rotation nearest to where it came to,
    /// and its energy there.
    pub rotation: Matrix,
    pub energy: f64,
}

/// What the search for the rotation found.
#[derive(Clone, Debug, Default)]
pub struct Searched {
    /// The lowest energy first.
    pub tried: Vec<Tried>,
    /// Of the best one and those around it, the energies after each of the coarse stages they went
    /// through.
    pub around: Vec<Vec<f64>>,
    pub seconds: f64,
}

/// A finished registration.
pub struct Registration {
    /// The person's sphere on the reference's, its own vertices and triangles, radius 100.
    pub sphere: Surface,
    pub rotation: Matrix,
    /// The maps' correlation after the rotation alone.
    pub rotated: f64,
    /// When the person's first map lies on the reference's better with its sign turned (FreeSurfer's
    /// sulcal depth grows into the sulci, fsLR's average map onto the gyri): the best correlation
    /// of the coarse search as the maps are, and with the sign turned.
    pub opposite: Option<(f64, f64)>,
    pub searched: Searched,
    /// How little the place found stands out: the energy a movement on the search's mesh comes to
    /// there, over the lowest one of the places tried elsewhere (more than [`ELSEWHERE`] degrees
    /// away), or, where every start came to this one place, over that of maps that do not agree at
    /// all. Near 0 nothing else comes close; near 1 the maps say no more for this place than for
    /// another. `None` without a search.
    pub ambiguity: Option<f64>,
    pub reports: Vec<Report>,
    /// The last pass on the person's own mesh: the triangles it found turned over (a sphere may
    /// arrive with some) and laid out anew.
    pub untangled: Untangled,
    /// How far the person's triangles changed, from the sphere as it arrived.
    pub change: Change,
}

fn check(input: &Input, name: &str) -> Result<(), Error> {
    let n = input.sphere.points.len();
    let bad = |m: String| Err(Error::Input(format!("{name}: {m}")));
    if input.maps.is_empty() {
        return bad("no map".to_owned());
    }
    for map in &input.maps {
        if map.len() != n {
            return bad(format!("{} values for {n} vertices", map.len()));
        }
        if map.iter().any(|v| !v.is_finite()) {
            return bad("a value of the map is not a number".to_owned());
        }
    }
    if let Some(w) = input.weight
        && (w.len() != n || w.iter().any(|v| !(0.0..=1.0).contains(v)))
    {
        return bad("the weights are not one number from 0 to 1 for each vertex".to_owned());
    }
    Ok(())
}

/// Moves `person`'s sphere over `reference`'s until its map lies on the reference's.
pub fn register(
    person: &Input,
    reference: &Input,
    options: &Options,
) -> Result<Registration, Error> {
    check(person, "the person's sphere")?;
    check(reference, "the reference's sphere")?;
    if person.maps.len() != reference.maps.len() {
        return Err(Error::Input(format!(
            "{} maps of the person and {} of the reference",
            person.maps.len(),
            reference.maps.len()
        )));
    }
    if options.stages.is_empty() || options.stages.iter().any(|s| !(1..=8).contains(&s.level)) {
        return Err(Error::Input("a stage's level is from 1 to 8".to_owned()));
    }
    if !options.stages.is_sorted_by(|a, b| a.level <= b.level) {
        return Err(Error::Input("the stages go from coarse to fine".to_owned()));
    }
    let priced = |p: &Price| {
        [p.shape, p.area, p.steep]
            .iter()
            .all(|v| (0.0..=1e9).contains(v))
    };
    if !options.stages.iter().all(|s| priced(&s.price)) {
        return Err(Error::Input("a price is a number from 0 to 1e9".to_owned()));
    }
    let much = |m: usize| options.importance.get(m).copied().unwrap_or(1.0);
    let mut each = (0..person.maps.len()).map(much);
    if !each.clone().all(|v| (0.0..=1e9).contains(&v)) || !each.any(|v| v > 0.0) {
        return Err(Error::Input(
            "a map's importance is a number from 0 to 1e9, and one of them is more than 0"
                .to_owned(),
        ));
    }
    larmorx_core::parallel::with_threads(options.n_threads, || run(person, reference, options))?
}

/// One level's maps, brought to mean 0 and spread 1.
fn standard(m: &LevelMap) -> LevelMap {
    let (mean, spread) = moments(m);
    LevelMap {
        value: m
            .value
            .iter()
            .map(|v| (v - mean) / spread.max(1e-300))
            .collect(),
        weight: m.weight.clone(),
    }
}

/// That each map says something at every level it is asked at: its values differ where the weight is not 0.
fn telling(maps: &[Vec<LevelMap>], coarsest: usize, name: &str) -> Result<(), Error> {
    let says = |m: &LevelMap| {
        let (mean, spread) = moments(m);
        spread.is_finite() && spread > 1e-9 * mean.abs() && spread > 1e-100
    };
    match maps.iter().position(|m| !m[coarsest..].iter().all(says)) {
        Some(m) => Err(Error::Input(format!(
            "{name}: map {} says nothing: where its weight is not 0 its values are all alike (or too \
             large or too small to compare)",
            m + 1
        ))),
        None => Ok(()),
    }
}

/// `maps` less their averages at `level`.
fn flatten(ico: &Icosphere, maps: Vec<LevelMap>, level: usize) -> Vec<LevelMap> {
    let slow = Field::new(ico, level, &maps[level].value);
    maps.into_iter()
        .map(|m| {
            let mut value = vec![0.0; m.value.len()];
            fill(&mut value, |i| m.value[i] - slow.at(ico, ico.points[i]).0);
            LevelMap { value, ..m }
        })
        .collect()
}

fn run(person: &Input, reference: &Input, options: &Options) -> Result<Registration, Error> {
    let last = options.stages[options.stages.len() - 1].level;
    // the maps are taken over one level finer than the last mesh, and averaged down from there
    let ico = Icosphere::new((last + 1).max(5));
    let mesh = Mesh::new(person.sphere, "the person's sphere")?;
    let flat = |maps: Vec<LevelMap>| match options.flatten {
        Some(level) => flatten(&ico, maps, level),
        None => maps,
    };
    let all = |mesh: &Mesh, input: &Input| -> Vec<Vec<LevelMap>> {
        let maps = input.maps.iter();
        maps.map(|map| flat(pyramid(mesh, map, input.weight, &ico)))
            .collect()
    };
    let maps = all(&mesh, person);
    let target = Mesh::new(reference.sphere, "the reference's sphere")?;
    let targets = all(&target, reference);
    let coarsest = options
        .rotation
        .as_ref()
        .map_or(options.stages[0].level, |how| how.level);
    telling(
        &maps,
        coarsest.min(options.stages[0].level),
        "the person's sphere",
    )?;
    telling(
        &targets,
        coarsest.min(options.stages[0].level),
        "the reference's sphere",
    )?;
    let field = |m: usize, level: usize| {
        let map: &LevelMap = &targets[m][level];
        Field::new(&ico, level, &standard(map).value)
    };

    let measured = |mesh: &Mesh, input: &Input| {
        let weight = input.weight;
        let read = |m| Measured::new(&ico, mesh, m, weight, options.cortex.1);
        input.measure.map(read).transpose()
    };
    let measures = (measured(&mesh, person)?, measured(&target, reference)?);

    let step = |stage: &Stage, way: &mut Way| {
        while way.y.len() < ico.levels[stage.level].vertices {
            let next = ico.levels.iter().find(|l| l.vertices > way.y.len());
            refine(&mut way.y, &next.expect("a finer level").parents);
        }
        let fields: Vec<Field> = (0..maps.len()).map(|m| field(m, stage.level)).collect();
        // where the standard's own map counts less, the person's vertices that lie there do
        let weighted: Vec<LevelMap> = match reference.weight {
            Some(_) => (0..maps.len())
                .map(|m| {
                    let much = Field::new(&ico, stage.level, &targets[m][stage.level].weight);
                    let mut map = maps[m][stage.level].clone();
                    let own = &maps[m][stage.level].weight;
                    fill(&mut map.weight, |i| {
                        own[i] * much.value(&ico, way.y[i]).clamp(0.0, 1.0)
                    });
                    map
                })
                .collect(),
            None => Vec::new(),
        };
        let pairs: Vec<(&LevelMap, &Field, f64)> = fields
            .iter()
            .enumerate()
            .filter(|&(m, _)| m == 0 || options.from.get(m).is_none_or(|&l| l <= stage.level))
            .map(|(m, f)| {
                let much = options.importance.get(m).copied().unwrap_or(1.0);
                (weighted.get(m).unwrap_or(&maps[m][stage.level]), f, much)
            })
            .collect();
        let known = &maps[0][stage.level].weight;
        let slack = person.weight.map(|_| (&known[..], options.slack));
        let sides = match &measures {
            (Some(own), Some(theirs)) if options.cortex.0 > 0.0 => {
                let much = options.cortex.0;
                Some(sides(&ico, stage.level, &way.y, own, theirs, much))
            }
            _ => None,
        };
        let energy = Energy::new(
            &ico,
            stage.level,
            &pairs,
            stage.price,
            slack,
            sides.as_deref(),
        );
        let report = descend(&energy, stage, options, &ico, &mut way.y);
        way.reports.push(report);
    };
    let begin = |rotation: &Matrix, level: usize| {
        let mut y: Vec<V3> = vec![[0.0; 3]; ico.levels[level].vertices];
        fill(&mut y, |i| unit(turn(rotation, ico.points[i])));
        Way {
            y,
            reports: Vec::new(),
        }
    };

    let first = options.stages[0].level;
    let mut searched = Searched::default();
    let mut opposite = None;
    let mut ambiguity = None;
    let mut rotation = matrix([0.0; 3]);
    let mut rotated = f64::NAN;
    let mut ways = vec![begin(&rotation, first)];
    if let Some(how) = &options.rotation {
        let clock = std::time::Instant::now();
        // (by the first map alone)
        let level = |l: usize| (standard(&maps[0][l]), field(0, l));
        let ((a, b), (c, d)) = (level(3), level(4));
        let found = if how.starts > 0 {
            let found = search(&ico, (&a, &b), (&c, &d), how);
            let (as_given, turned) = found.grid;
            opposite = (turned > as_given + 0.1).then_some(found.grid);
            found.starts
        } else {
            vec![rotation::refine(&ico, &c, &d, rotation, 0)]
        };
        // each is judged by where a movement on a coarse mesh comes to from it: the wrong ones
        // stay at two or three times the right one's energy
        let stage = Stage {
            level: how.level,
            steps: how.steps,
            ..options.stages[0]
        };
        searched.tried = found
            .par_iter()
            .map(|&(start, correlation)| {
                let mut way = begin(&start, how.level);
                step(&stage, &mut way);
                // (the movement tells the rotation better than the maps' correlation did)
                let to = nearest(&ico.points[..way.y.len()], &way.y);
                Tried {
                    correlation,
                    rotation: to.unwrap_or(start),
                    energy: way.energy(),
                }
            })
            .collect();
        searched.tried.sort_by(|a, b| a.energy.total_cmp(&b.energy));
        rotation = searched.tried[0].rotation;
        let elsewhere = |t: &&Tried| !within(&t.rotation, &rotation, ELSEWHERE);
        // (where every start came to one place: against maps that do not agree at all)
        let asked = |&m: &usize| m == 0 || options.from.get(m).is_none_or(|&l| l <= how.level);
        let much = |m: usize| options.importance.get(m).copied().unwrap_or(1.0);
        let nothing = 0.5 * (0..maps.len()).filter(asked).map(much).sum::<f64>();
        let other = searched
            .tried
            .iter()
            .find(elsewhere)
            .map_or(nothing, |t| t.energy);
        ambiguity = Some((searched.tried[0].energy / other.max(1e-300)).max(0.0));
        rotated = rotation::refine(&ico, &c, &d, rotation, 0).1;
        ways = around(&ico, &rotation, &how.around)
            .iter()
            .map(|m| begin(m, first))
            .collect();
        searched.seconds = clock.elapsed().as_secs_f64();
    }
    for stage in &options.stages {
        ways.par_iter_mut().for_each(|w| step(stage, w));
        if ways.len() == 1 {
            continue;
        }
        let mut order: Vec<usize> = (0..ways.len()).collect();
        let energies: Vec<f64> = ways.iter().map(Way::energy).collect();
        order.sort_by(|&a, &b| energies[a].total_cmp(&energies[b]));
        searched
            .around
            .push(order.iter().map(|&i| energies[i]).collect());
        let go_on = if stage.level < options.together {
            ways.len().div_ceil(options.narrow.max(1))
        } else {
            1
        };
        let mut kept: Vec<usize> = Vec::new();
        for i in order {
            let new = |&k: &usize| !ways[k].is_at(&ways[i], stage.level);
            if kept.len() < go_on && kept.iter().all(new) {
                kept.push(i);
            }
        }
        ways = kept.iter().map(|&i| std::mem::take(&mut ways[i])).collect();
    }
    let Way { y, reports } = ways.swap_remove(0);

    // the person's own vertices move with the triangles of the last mesh
    let faces = &ico.levels[last].faces;
    let mut points = vec![[0.0; 3]; mesh.points.len()];
    fill(&mut points, |v| {
        let s = ico.find(mesh.points[v], last);
        let [a, b, c] = faces[s.face as usize].map(|v| y[v as usize]);
        let p = add(
            add(scale(a, s.weight[0]), scale(b, s.weight[1])),
            scale(c, s.weight[2]),
        );
        scale(unit(p), 100.0)
    });
    let untangled = untangle(&mut points, &mesh.faces);
    let change = change(&person.sphere.points, &points, &person.sphere.faces);
    Ok(Registration {
        change,
        sphere: Surface {
            points,
            faces: person.sphere.faces.clone(),
            structure: person.sphere.structure.clone(),
        },
        rotation,
        rotated,
        opposite,
        searched,
        ambiguity,
        reports,
        untangled,
    })
}

/// A movement on its way through the meshes.
#[derive(Default)]
struct Way {
    y: Vec<V3>,
    reports: Vec<Report>,
}

impl Way {
    fn energy(&self) -> f64 {
        self.reports.last().map_or(0.0, |r| r.after.total())
    }

    /// Whether both have come to the same place: a tenth of the mesh's edges apart, or less.
    fn is_at(&self, other: &Way, level: usize) -> bool {
        // (an edge of the icosahedron is 1.1 long)
        let near = 0.11 / f64::from(1u32 << level);
        let [far] = sum(self.y.len(), |i| {
            let d = sub(self.y[i], other.y[i]);
            [dot(d, d)]
        });
        far < near * near * self.y.len() as f64
    }
}

/// The next level's positions: each new vertex half way between the ends of its edge.
fn refine(y: &mut Vec<V3>, parents: &[[u32; 2]]) {
    let mut new = vec![[0.0; 3]; parents.len()];
    fill(&mut new, |i| {
        let [a, b] = parents[i];
        unit(add(y[a as usize], y[b as usize]))
    });
    y.extend(new);
}

/// Lowers one level's energy from `y` on.
fn descend(
    energy: &Energy,
    stage: &Stage,
    options: &Options,
    ico: &Icosphere,
    y: &mut Vec<V3>,
) -> Report {
    let (mut system, mut solver) = (System::default(), Solver::default());
    let clock = std::time::Instant::now();
    let n = energy.vertices();
    let ring = &ico.levels[stage.level].ring;
    let mut read = Vec::new();
    let mut next_read = Vec::new();
    let mut next = vec![[0.0; 3]; n];
    let before = energy.at(y, &mut read);
    let mut now = before.clone();
    let (mut steps, mut iterations) = (0, 0);
    while steps < stage.steps {
        energy.system(y, &read, &mut system);
        let solved = solver.solve(&system, ring, 1e-3, options.tolerance, options.iterations);
        iterations += solved.iterations;
        // how fast the energy falls along the step
        let [fall] = sum(n, |i| {
            let (g, s) = (system.slope[i], solver.step[i]);
            [g[0] * s[0] + g[1] * s[1]]
        });
        if fall >= 0.0 {
            break;
        }
        let total = now.total();
        let mut length = 1.0;
        let mut found = None;
        for _ in 0..20 {
            fill(&mut next, |i| {
                let ([t0, t1], s) = (system.frames[i], solver.step[i]);
                unit(add(
                    y[i],
                    add(scale(t0, length * s[0]), scale(t1, length * s[1])),
                ))
            });
            let parts = energy.at(&next, &mut next_read);
            if parts.total() <= total + 1e-4 * length * fall {
                found = Some(parts);
                break;
            }
            length *= 0.5;
        }
        let Some(parts) = found else { break };
        std::mem::swap(y, &mut next);
        std::mem::swap(&mut read, &mut next_read);
        let lower = total - parts.total();
        now = parts;
        steps += 1;
        if lower < options.enough * total {
            break;
        }
    }
    Report {
        level: stage.level,
        before,
        after: now,
        steps,
        iterations,
        seconds: clock.elapsed().as_secs_f64(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rotation::matrix;
    use crate::vec3::cross;
    use larmorx_core::fnv::{FNV64_OFFSET, fnv1a_64};

    /// A bumpy map: polynomials of the position, so that every platform makes the same numbers.
    fn bumps(p: V3) -> f64 {
        let [x, y, z] = p;
        let a = 4.0 * x * x * x - 3.0 * x;
        let b = 8.0 * y * y * y * y - 8.0 * y * y + 1.0;
        let c = 16.0 * z * z * z * z * z - 20.0 * z * z * z + 5.0 * z;
        a * b + 0.7 * b * c + 0.5 * c * a + x * y - 0.6 * z
    }

    /// The movement the test's person differs from the reference by.
    fn bend(p: V3) -> V3 {
        let [x, y, z] = p;
        unit([x + 0.09 * y * z, y - 0.08 * x * x, z + 0.07 * x * y])
    }

    struct Heads {
        person: Surface,
        map: Vec<f64>,
        reference: Surface,
        target: Vec<f64>,
        truth: Vec<V3>,
    }

    /// A person whose map is the reference's bent and turned.
    fn heads() -> Heads {
        let ico = Icosphere::new(5);
        let reference = Surface {
            points: ico.points.iter().map(|&p| scale(p, 100.0)).collect(),
            faces: ico.levels[5].faces.clone(),
            ..Surface::default()
        };
        let coarse = ico.levels[4].vertices;
        let person = Surface {
            points: ico.points[..coarse]
                .iter()
                .map(|&p| scale(p, 37.0))
                .collect(),
            faces: ico.levels[4].faces.clone(),
            ..Surface::default()
        };
        let turned = matrix([0.05, -0.04, 0.06]);
        let truth: Vec<V3> = ico.points[..coarse]
            .iter()
            .map(|&p| bend(turn(&turned, p)))
            .collect();
        Heads {
            map: truth.iter().map(|&p| 3.0 * bumps(p) + 10.0).collect(),
            target: ico.points.iter().map(|&p| bumps(p)).collect(),
            person,
            reference,
            truth,
        }
    }

    fn run_on(h: &Heads, options: &Options) -> Registration {
        register(
            &Input {
                sphere: &h.person,
                maps: vec![&h.map],
                weight: None,
                measure: None,
            },
            &Input {
                sphere: &h.reference,
                maps: vec![&h.target],
                weight: None,
                measure: None,
            },
            options,
        )
        .unwrap()
    }

    fn quick(price: f64) -> Options {
        let mut o = Options::with_price(Price {
            shape: price,
            area: price,
            steep: 0.0,
        });
        o.stages.truncate(4);
        o.n_threads = 2;
        o
    }

    #[test]
    fn a_bent_map_is_laid_back() {
        let h = heads();
        let done = run_on(&h, &quick(0.02));
        let apart = |points: &[V3]| {
            let far = points
                .iter()
                .zip(&h.truth)
                .map(|(&p, &t)| (2.0 - 2.0 * dot(unit(p), t)).max(0.0).sqrt() * 100.0);
            far.sum::<f64>() / h.truth.len() as f64
        };
        let turned: Vec<V3> = h
            .person
            .points
            .iter()
            .map(|&p| turn(&done.rotation, p))
            .collect();
        assert!(done.reports[3].after.correlations[0] > 0.995);
        // from about 4 mm after the rotation to well under one
        assert!(apart(&turned) > 2.5, "{}", apart(&turned));
        assert!(
            apart(&done.sphere.points) < 0.9,
            "{}",
            apart(&done.sphere.points)
        );
        for f in &done.sphere.faces {
            let [a, b, c] = f.map(|v| done.sphere.points[v as usize]);
            assert!(dot(a, cross(b, c)) > 0.0, "nothing is turned over");
        }
        assert_eq!(done.untangled, Untangled::default());
        // a higher price: less movement, less agreement
        let stiff = run_on(&h, &quick(2.0));
        let (a, b) = (&done.reports[3].after, &stiff.reports[3].after);
        assert!(b.correlations[0] < a.correlations[0] && b.price / 2.0 < a.price / 0.02);
    }

    #[test]
    fn a_place_of_the_reference_with_no_weight_says_nothing() {
        let h = heads();
        let hole = |p: V3| p[2] > 60.0;
        let known = |&p: &V3| f64::from(u8::from(!hole(p)));
        let weight: Vec<f64> = h.reference.points.iter().map(known).collect();
        let run = |fill: f64| {
            let target: Vec<f64> = h
                .target
                .iter()
                .zip(&h.reference.points)
                .map(|(&v, &p)| if hole(p) { fill } else { v })
                .collect();
            let input = |sphere, map, weight| Input {
                sphere,
                maps: vec![map],
                weight,
                measure: None,
            };
            let person = input(&h.person, &h.map[..], None);
            let reference = input(&h.reference, &target[..], Some(&weight[..]));
            register(&person, &reference, &quick(0.1))
                .unwrap()
                .sphere
                .points
        };
        assert_eq!(run(0.0), run(50.0));
    }

    #[test]
    fn a_sphere_may_arrive_in_any_position() {
        let h = heads();
        let straight = run_on(&h, &quick(0.1));
        for v in [[0.0, 0.0, 1.0], [0.6, -0.3, 0.2], [-0.2, 0.9, -0.35]] {
            let m = matrix(v);
            let mut other = heads();
            for p in &mut other.person.points {
                *p = turn(&m, *p);
            }
            let done = run_on(&other, &quick(0.1));
            let far = done.sphere.points.iter().zip(&straight.sphere.points);
            let far = far.map(|(&p, &q)| dot(sub(p, q), sub(p, q)).sqrt());
            let far = far.sum::<f64>() / other.person.points.len() as f64;
            assert!(far < 0.2, "{v:?}: {far} mm");
            assert!((done.rotated - straight.rotated).abs() < 1e-3);
        }
    }

    #[test]
    fn every_thread_count_gives_the_same_bits() {
        let h = heads();
        let bits = |n: usize| {
            let mut o = quick(0.3);
            o.n_threads = n;
            run_on(&h, &o).sphere.points
        };
        let one = bits(1);
        for n in [2, 3, 8] {
            assert!(
                one.iter()
                    .flatten()
                    .zip(bits(n).iter().flatten())
                    .all(|(a, b)| a.to_bits() == b.to_bits()),
                "{n} threads"
            );
        }
        // the same bits on every platform: a check sum recorded on Linux x86-64
        let bytes: Vec<u8> = one.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(
            fnv1a_64(FNV64_OFFSET, &bytes),
            0xc361_ec11_0402_14a3,
            "the result changed"
        );
    }

    #[test]
    fn wrong_input_is_named() {
        let h = heads();
        let error = |map: &[f64], weight: Option<&[f64]>, o: &Options| {
            let input = Input {
                sphere: &h.person,
                maps: vec![map],
                weight,
                measure: None,
            };
            let reference = Input {
                sphere: &h.reference,
                maps: vec![&h.target],
                weight: None,
                measure: None,
            };
            register(&input, &reference, o).err().unwrap().to_string()
        };
        let o = quick(1.0);
        assert_eq!(
            error(&h.map[1..], None, &o),
            "the person's sphere: 2561 values for 2562 vertices"
        );
        let mut odd = h.map.clone();
        odd[5] = f64::NAN;
        assert_eq!(
            error(&odd, None, &o),
            "the person's sphere: a value of the map is not a number"
        );
        assert_eq!(
            error(&h.map, Some(&vec![2.0; h.map.len()]), &o),
            "the person's sphere: the weights are not one number from 0 to 1 for each vertex"
        );
        let mut none = o.clone();
        none.stages.clear();
        assert_eq!(error(&h.map, None, &none), "a stage's level is from 1 to 8");
        let mut back = o.clone();
        back.stages.reverse();
        assert_eq!(
            error(&h.map, None, &back),
            "the stages go from coarse to fine"
        );
        assert_eq!(
            error(&h.map, None, &quick(1e300)),
            "a price is a number from 0 to 1e9"
        );
        let mut nothing = o.clone();
        nothing.importance = vec![0.0];
        assert!(error(&h.map, None, &nothing).ends_with("one of them is more than 0"));
        // maps that say nothing: everywhere the same, nowhere of weight, beyond what can be squared
        let n = h.map.len();
        let mut one = vec![0.0; n];
        one[7] = 1.0;
        let huge: Vec<f64> = h.map.iter().map(|v| v * 1e200).collect();
        for (map, weight) in [
            (&vec![3.0; n], None),
            (&h.map, Some(&vec![0.0; n])),
            (&h.map, Some(&one)),
            (&huge, None),
        ] {
            let said = error(map, weight.map(|w| &w[..]), &o);
            assert!(
                said.starts_with("the person's sphere: map 1 says nothing"),
                "{said}"
            );
        }
    }

    #[test]
    fn what_is_no_sphere_is_refused() {
        let h = heads();
        let error = |change: &dyn Fn(&mut Surface)| {
            let mut odd = h.person.clone();
            change(&mut odd);
            let input = |sphere, map| Input {
                sphere,
                maps: vec![map],
                weight: None,
                measure: None,
            };
            let (person, reference) = (input(&odd, &h.map), input(&h.reference, &h.target));
            register(&person, &reference, &quick(1.0))
                .err()
                .map(|e| e.to_string())
        };
        let says = |change: &dyn Fn(&mut Surface), what: &str| {
            let said = error(change).expect(what);
            assert!(said.contains(what), "{said}");
        };
        assert!(error(&|_| ()).is_none());
        // a white surface given for the sphere, or a sphere that lies beside its centre
        says(
            &|s| s.points.iter_mut().for_each(|p| p[1] *= 1.4),
            "not a sphere around the origin: its vertices lie between 37.0 and 51.8 mm",
        );
        says(
            &|s| s.points.iter_mut().for_each(|p| p[0] += 5.0),
            "not a sphere around the origin",
        );
        // a hundredth of the radius does not matter
        assert!(error(&|s| s.points[3] = scale(s.points[3], 1.009)).is_none());
        says(
            &|s| s.points[0] = [0.0; 3],
            "not a sphere around the origin",
        );
        says(
            &|s| s.faces.iter_mut().for_each(|f| f.swap(0, 1)),
            "face inwards",
        );
        says(
            &|s| s.points.iter_mut().for_each(|p| p[0] = -p[0]),
            "the sphere is mirrored",
        );
        // another surface's positions
        says(&|s| s.points.reverse(), "are not one sphere's");
        says(&|s| s.faces.truncate(5000), "not a closed surface");
        says(&|s| s.faces[4][1] = s.faces[4][0], "the same vertex twice");
    }
}
