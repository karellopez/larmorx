// SPDX-License-Identifier: Apache-2.0
//! The registration: the best rotation, then the movement from coarse meshes to fine ones.

use crate::energy::{Energy, Parts, Price, System};
use crate::icosphere::Icosphere;
use crate::locate::Mesh;
use crate::maps::{Field, LevelMap, moments, pyramid};
use crate::rotation::{Matrix, search, turn};
use crate::solve::Solver;
use crate::surface::Surface;
use crate::vec3::{V3, add, scale, unit};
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
    /// The search for the rotation: angles up to the first, the second between them (degrees);
    /// none when the spheres already lie on each other.
    pub rotation: Option<(f64, f64)>,
    /// The threads (0: every logical CPU). The result does not depend on it.
    pub n_threads: usize,
}

impl Default for Options {
    fn default() -> Options {
        let stage = |level, price: f64| Stage {
            level,
            price: Price {
                shape: price,
                area: price,
                steep: 0.0,
            },
            steps: 30,
        };
        Options {
            stages: vec![stage(3, 0.2), stage(4, 0.2), stage(5, 0.2), stage(6, 0.2)],
            enough: 1e-4,
            tolerance: 1e-2,
            iterations: 100,
            rotation: Some((48.0, 12.0)),
            n_threads: 0,
        }
    }
}

/// A sphere and a map on it. The sphere's radius does not matter.
pub struct Input<'a> {
    pub sphere: &'a Surface,
    pub map: &'a [f64],
    /// Each vertex's weight, 0 to 1 (0: the map is not known there).
    pub weight: Option<&'a [f64]>,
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

/// A finished registration.
pub struct Registration {
    /// The person's sphere on the reference's, its own vertices and triangles, radius 100.
    pub sphere: Surface,
    pub rotation: Matrix,
    /// The maps' correlation after the rotation alone.
    pub rotated: f64,
    pub reports: Vec<Report>,
}

fn check(input: &Input, name: &str) -> Result<(), Error> {
    let n = input.sphere.points.len();
    let bad = |m: String| Err(Error::Input(format!("{name}: {m}")));
    if input.map.len() != n {
        return bad(format!("{} values for {n} vertices", input.map.len()));
    }
    if input.map.iter().any(|v| !v.is_finite()) {
        return bad("a value of the map is not a number".to_owned());
    }
    if let Some(w) = input.weight {
        if w.len() != n || w.iter().any(|v| !(0.0..=1.0).contains(v)) {
            return bad("the weights are not one number from 0 to 1 for each vertex".to_owned());
        }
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
    if options.stages.is_empty() || options.stages.iter().any(|s| !(1..=8).contains(&s.level)) {
        return Err(Error::Input("a stage's level is from 1 to 8".to_owned()));
    }
    if !options.stages.is_sorted_by(|a, b| a.level <= b.level) {
        return Err(Error::Input("the stages go from coarse to fine".to_owned()));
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

fn run(person: &Input, reference: &Input, options: &Options) -> Result<Registration, Error> {
    let last = options.stages[options.stages.len() - 1].level;
    // the maps are taken over one level finer than the last mesh, and averaged down from there
    let ico = Icosphere::new((last + 1).max(5));
    let mesh = Mesh::new(person.sphere, "the person's sphere")?;
    let maps = pyramid(&mesh, person.map, person.weight, &ico);
    let target = Mesh::new(reference.sphere, "the reference's sphere")?;
    let targets = pyramid(&target, reference.map, reference.weight, &ico);
    let field = |level: usize| Field::new(&ico, level, &standard(&targets[level]).value);

    let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let (rotation, rotated) = match options.rotation {
        Some((reach, apart)) => search(&ico, &standard(&maps[4]), &field(4), reach, apart),
        None => (identity, f64::NAN),
    };

    let first = options.stages[0].level;
    let mut y: Vec<V3> = vec![[0.0; 3]; ico.levels[first].vertices];
    fill(&mut y, |i| unit(turn(&rotation, ico.points[i])));
    let mut reports = Vec::new();
    let mut system = System::default();
    let mut solver = Solver::default();
    for stage in &options.stages {
        for l in &ico.levels[first..=stage.level] {
            if l.vertices > y.len() {
                refine(&mut y, &l.parents);
            }
        }
        let field = field(stage.level);
        let energy = Energy::new(&ico, stage.level, &maps[stage.level], &field, stage.price);
        reports.push(descend(
            &energy,
            stage,
            options,
            &ico,
            &mut y,
            &mut system,
            &mut solver,
        ));
    }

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
    Ok(Registration {
        sphere: Surface {
            points,
            faces: person.sphere.faces.clone(),
        },
        rotation,
        rotated,
        reports,
    })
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
    system: &mut System,
    solver: &mut Solver,
) -> Report {
    let clock = std::time::Instant::now();
    let n = energy.vertices();
    let ring = &ico.levels[stage.level].ring;
    let mut read = vec![[0.0; 4]; n];
    let mut next_read = vec![[0.0; 4]; n];
    let mut next = vec![[0.0; 3]; n];
    let before = energy.at(y, &mut read);
    let mut now = before;
    let (mut steps, mut iterations) = (0, 0);
    while steps < stage.steps {
        energy.system(y, &read, system);
        let solved = solver.solve(system, ring, 1e-3, options.tolerance, options.iterations);
        iterations += solved.iterations;
        // how fast the energy falls along the step
        let [fall] = sum(n, |i| {
            let (g, s) = (system.slope[i], solver.step[i]);
            [g[0] * s[0] + g[1] * s[1]]
        });
        if fall >= 0.0 {
            break;
        }
        let total = now.maps + now.price;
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
            if parts.maps + parts.price <= total + 1e-4 * length * fall {
                found = Some(parts);
                break;
            }
            length *= 0.5;
        }
        let Some(parts) = found else { break };
        std::mem::swap(y, &mut next);
        std::mem::swap(&mut read, &mut next_read);
        let lower = total - (parts.maps + parts.price);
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
