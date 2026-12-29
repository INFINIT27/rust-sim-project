//! How coils that are bent every way are held: each in a steel case, and the cases joined to each other by a shell between them.
//!
//! A tokamak's coil lies in a plane and may be shaped so that its own pull does not bend it. One that is bent every way is pushed every way, and is bent and twisted by it. What is between it and its neighbours has to take that.
//!
//! [`cage`] is that sum: every case a closed chain of straight beams, every stretch of shell a short beam from the face of one case to the next, three ways of moving and three of turning at each joint. It is the matrix method for a
//! frame in space as any textbook has it, with the shear of a beam counted too (Timoshenko's), as a shell is about as thick as it is wide between two coils.
//!
//! Only the coils of one part of the ring are reckoned. The first is joined to its own likeness across the line `y = 0`, and the last to its across `x = 0`: half a turn about the one line or the other, which moves as it does, turned
//! ([`Likeness`]). So there is nothing it can move as a whole without straining, and nothing else has to hold it.
//!
//! # What is left out
//!
//! The winding is taken to bear nothing, and to press evenly on its case. The case's own walls are not bent by it here. Weight, the cold, and bolts and welds.

use super::bent::{BentCoil, Place};
use super::constants::{STEEL_POISSON, STEEL_YOUNGS_PA};
use super::sideways::twists;

/// A beam's section: what it bears a pull, a bend and a twist with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    /// Its steel, in square metres.
    pub area_m2: f64,
    /// Against being bent within the second and the third of its ways, `I` in `m⁴`: about the third, and about the second.
    pub bends_m4: [f64; 2],
    /// Against being twisted, in `m⁴`.
    pub twists_m4: f64,
    /// From its middle to its faces along the second and third.
    pub out_m: [f64; 2],
    /// Its twist over the shear that makes where that is most, in cubic metres.
    pub shears_m3: f64,
    /// The share of its area that bears shear.
    pub sheared: f64,
}

impl Bar {
    /// A case round a square winding `inside_m` across: its walls towards the plasma and away from it `walls_m.0` thick, those towards its neighbours `walls_m.1`. The second of its ways is towards the plasma.
    pub fn case(inside_m: f64, walls_m: (f64, f64)) -> Self {
        let (deep_m, wide_m) = (inside_m + 2.0 * walls_m.0, inside_m + 2.0 * walls_m.1);
        let hole = inside_m.powi(4);
        // Bredt's for a closed tube: `J = 4 A²/∮ ds/t` and `τ = T/2At`, `A` within its walls' middle.
        let (deep, wide) = (inside_m + walls_m.0, inside_m + walls_m.1);
        let within = deep * wide;
        Self {
            area_m2: deep_m * wide_m - inside_m * inside_m,
            bends_m4: [
                (wide_m * deep_m.powi(3) - hole) / 12.0,
                (deep_m * wide_m.powi(3) - hole) / 12.0,
            ],
            twists_m4: 4.0 * within * within / (2.0 * wide / walls_m.0 + 2.0 * deep / walls_m.1),
            out_m: [0.5 * deep_m, 0.5 * wide_m],
            shears_m3: 2.0 * within * walls_m.0.min(walls_m.1),
            sheared: 0.5,
        }
    }

    /// A stretch `wide_m` wide of a plate `thick_m` thick that goes on to both sides. The stretches beside it keep it from bending in the plate's own plane, where it only shears.
    pub fn plate(wide_m: f64, thick_m: f64) -> Self {
        let solid = Self::solid(wide_m, thick_m);
        Self {
            bends_m4: [1.0e3 * solid.bends_m4[0], solid.bends_m4[1]],
            out_m: [0.0, solid.out_m[1]],
            ..solid
        }
    }

    /// A solid one, `a` metres along the second of its ways and `b` along the third.
    pub fn solid(a: f64, b: f64) -> Self {
        let (long, short) = (a.max(b), a.min(b));
        let (stiff, strong) = twists(long, short);
        Self {
            area_m2: a * b,
            bends_m4: [b * a.powi(3) / 12.0, a * b.powi(3) / 12.0],
            twists_m4: stiff * long * short.powi(3),
            out_m: [0.5 * a, 0.5 * b],
            shears_m3: strong * long * short * short,
            sheared: 5.0 / 6.0,
        }
    }

    /// One that is only pulled or pushed along.
    pub fn rod(area_m2: f64) -> Self {
        Self {
            area_m2,
            // As good as nothing, so that its ends turn as they like.
            bends_m4: [1.0e-9; 2],
            twists_m4: 1.0e-9,
            out_m: [0.0; 2],
            shears_m3: 1.0,
            sheared: 1.0,
        }
    }

    /// The most strain in it of `forces` across a cut (a pull and two shears) and `turns` (a twist and two bends), in pascals: at its corners, von Mises's.
    pub fn strained_pa(&self, forces: [f64; 3], turns: [f64; 3]) -> f64 {
        let along = forces[0].abs() / self.area_m2
            + turns[2].abs() * self.out_m[0] / self.bends_m4[0]
            + turns[1].abs() * self.out_m[1] / self.bends_m4[1];
        let shear = turns[0].abs() / self.shears_m3
            + forces[1].hypot(forces[2]) / (self.sheared * self.area_m2);
        (along * along + 3.0 * shear * shear).sqrt()
    }

    /// The strain of its pull alone.
    pub fn pulled_pa(&self, pull_n: f64) -> f64 {
        pull_n.abs() / self.area_m2
    }
}

/// How the likeness of a coil at one end of the part that is reckoned moves: as the coil does, turned half way about the line `x` or `y`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Likeness {
    /// About the line `y = z = 0`.
    X,
    /// About `x = z = 0`.
    Y,
}

impl Likeness {
    fn signs(self) -> [f64; 3] {
        match self {
            Self::X => [1.0, -1.0, -1.0],
            Self::Y => [-1.0, 1.0, -1.0],
        }
    }
}

/// Openings through the shell on the coils' outer side, for what has to get in and out: one row of them round the ring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ports {
    /// How far over the middle their own middles are, in metres. As many are as far under it, as the coils are alike both ways up.
    pub up_m: f64,
    /// How high each is, in metres.
    pub high_m: f64,
    /// One in how many of the gaps between coils has one.
    pub every: usize,
    /// The first that has, the one before the first coil being `0`.
    pub from: usize,
}

impl Ports {
    /// Whether the gap before coil `gap` has one.
    pub fn is_in(&self, gap: usize) -> bool {
        gap % self.every.max(1) == self.from
    }

    /// Whether there is one in gap `gap` at `up_m`.
    pub fn is_at(&self, gap: usize, up_m: f64) -> bool {
        self.is_in(gap) && (up_m.abs() - self.up_m).abs() < 0.5 * self.high_m
    }
}

/// How the coils are held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Holding {
    /// How thick the walls of their cases are, in metres: towards the plasma and away from it, and towards their neighbours.
    pub walls_m: (f64, f64),
    /// How thick the shell between them is.
    pub shell_m: f64,
    /// The share of the way across a coil, from its innermost place to its outermost, over which there is none, for what has to get in: from the outside.
    pub open: f64,
    /// Openings in some gaps alone, instead or as well.
    pub ports: &'static [Ports],
    /// The hub the coils' inner sides lean on: the share of the way across a coil over which they do, from the inside, and how thick it is there, up and down and along the ring taken together as a share of the face it leans on.
    pub hub: (f64, f64),
}

impl Holding {
    /// Whether there is shell in gap `gap` at `up_m`, `out` of the way across a coil from its innermost place to its outermost.
    pub fn has_shell(&self, gap: usize, out: f64, up_m: f64) -> bool {
        out <= 1.0 - self.open && !(out > 0.5 && self.ports.iter().any(|p| p.is_at(gap, up_m)))
    }
}

/// What a beam bears where it is strained most.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bears {
    /// All told, in pascals.
    pub most_pa: f64,
    /// Pulled alone.
    pub pulled_pa: f64,
}

/// How a cage bears its coils' pushes.
#[derive(Clone, Debug, PartialEq)]
pub struct Cage {
    /// For each coil, each piece of its case.
    pub cases: Vec<Vec<Bears>>,
    /// For each coil and each of its corners, the shell from there to the next, if there is any. The last coil's is to its likeness; before the first there is one more, from its own.
    pub shells: Vec<Vec<Option<Bears>>>,
    /// For each coil and each of its corners, what is between it and the axis, if there is any.
    pub hub: Vec<Vec<Option<Bears>>>,
    /// How far each corner of each coil is moved, in metres.
    pub moved: Vec<Vec<Place>>,
    /// The steel in the cases reckoned, in cubic metres, in the shell, and in the hub.
    pub steel_m3: [f64; 3],
}

impl Cage {
    /// The same told in `by` times fewer pieces, each bearing what the hardest strained within it does.
    pub fn in_fewer(&self, by: usize) -> Self {
        let by = by.max(1);
        let harder = |a: Bears, b: Bears| Bears {
            most_pa: a.most_pa.max(b.most_pa),
            pulled_pa: a.pulled_pa.max(b.pulled_pa),
        };
        let some = |of: &mut dyn Iterator<Item = Option<Bears>>| of.flatten().reduce(harder);
        // What starts at a corner goes on to the next; what stands at one is as much before it as after.
        let on = |row: &Vec<Option<Bears>>| {
            let pieces = row.chunks(by);
            pieces.map(|p| some(&mut p.iter().copied())).collect()
        };
        let about = |row: &Vec<Option<Bears>>| {
            let (n, half) = (row.len(), by / 2);
            let near = |k: usize| some(&mut (0..=2 * half).map(|i| row[(k + n + i - half) % n]));
            (0..n).step_by(by).map(near).collect()
        };
        Self {
            cases: self
                .cases
                .iter()
                .map(|row| {
                    let pieces = row.chunks(by);
                    pieces
                        .map(|p| p.iter().copied().fold(Bears::default(), harder))
                        .collect()
                })
                .collect(),
            shells: self.shells.iter().map(on).collect(),
            hub: self.hub.iter().map(about).collect(),
            moved: self
                .moved
                .iter()
                .map(|row| row.iter().copied().step_by(by).collect())
                .collect(),
            steel_m3: self.steel_m3,
        }
    }
}

/// The least a stretch of shell is long, in metres.
const LEAST_SHELL_M: f64 = 0.1; // ALGORITHM CONSTANT: a shorter one is as good as rigid, and does not change what bears most

type Turned = [Place; 3];

fn less(a: Place, b: Place) -> Place {
    [0, 1, 2].map(|i| a[i] - b[i])
}

fn dot(a: Place, b: Place) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Place, b: Place) -> Place {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Three ways at right angles: the first along `along`, the second as near `beside` as may be.
fn ways(along: Place, beside: Place) -> Turned {
    let unit = |a: Place| {
        let long = dot(a, a).sqrt();
        a.map(|x| x / long)
    };
    let x = unit(along);
    let by = dot(beside, x);
    let y = unit([0, 1, 2].map(|i| beside[i] - by * x[i]));
    [x, y, cross(x, y)]
}

/// The stiffness of a beam `long_m` of `bar`, in its own ways: how hard its ends are held for each way they are moved and turned.
fn stiffness(bar: &Bar, long_m: f64) -> [[f64; 12]; 12] {
    let (e, l) = (STEEL_YOUNGS_PA, long_m);
    let g = 0.5 * e / (1.0 + STEEL_POISSON);
    let mut k = [[0.0; 12]; 12];
    let mut pair = |i: usize, stiff: f64| {
        k[i][i] += stiff;
        k[i + 6][i + 6] += stiff;
        k[i][i + 6] -= stiff;
        k[i + 6][i] -= stiff;
    };
    pair(0, e * bar.area_m2 / l);
    pair(3, g * bar.twists_m4 / l);
    // Moved along `y` and turned about `z`; along `z` and about `y`, which turns the other way.
    for (moved, turned, bends, sign) in
        [(1, 5, bar.bends_m4[0], 1.0), (2, 4, bar.bends_m4[1], -1.0)]
    {
        let soft = 12.0 * e * bends / (g * bar.sheared * bar.area_m2 * l * l);
        let c = e * bends / (l * l * l * (1.0 + soft));
        let at = [moved, turned, moved + 6, turned + 6];
        let own = [
            [12.0, 6.0 * l * sign, -12.0, 6.0 * l * sign],
            [
                6.0 * l * sign,
                (4.0 + soft) * l * l,
                -6.0 * l * sign,
                (2.0 - soft) * l * l,
            ],
            [-12.0, -6.0 * l * sign, 12.0, -6.0 * l * sign],
            [
                6.0 * l * sign,
                (2.0 - soft) * l * l,
                -6.0 * l * sign,
                (4.0 + soft) * l * l,
            ],
        ];
        for (i, row) in own.iter().enumerate() {
            for (j, v) in row.iter().enumerate() {
                k[at[i]][at[j]] += c * v;
            }
        }
    }
    k
}

/// A beam in the frame: which joints it is from and to, and how its ends' ways of moving, in its own ways, follow from theirs.
struct Member {
    joints: [usize; 2],
    follows: [[f64; 12]; 12],
    stiff: [[f64; 12]; 12],
    bar: Bar,
}

/// How an end of a beam moves, in the beam's ways, as a joint `arm` short of it does; the joint's own movement first changed by `signs`.
fn end_follows(turned: &Turned, arm: Place, signs: [f64; 3]) -> [[f64; 6]; 6] {
    let mut to = [[0.0; 6]; 6];
    for (i, way) in turned.iter().enumerate() {
        // `way · (u + θ × arm) = way · u + (arm × way) · θ`.
        let lever = cross(arm, *way);
        for j in 0..3 {
            to[i][j] = way[j] * signs[j];
            to[i][j + 3] = lever[j] * signs[j];
            to[i + 3][j + 3] = way[j] * signs[j];
        }
    }
    to
}

impl Member {
    fn new(joints: [usize; 2], ends: [[[f64; 6]; 6]; 2], bar: Bar, long_m: f64) -> Self {
        let mut follows = [[0.0; 12]; 12];
        for (e, end) in ends.iter().enumerate() {
            for i in 0..6 {
                for j in 0..6 {
                    follows[6 * e + i][6 * e + j] = end[i][j];
                }
            }
        }
        Self {
            joints,
            follows,
            stiff: stiffness(&bar, long_m),
            bar,
        }
    }

    /// `Tᵀ K T`.
    fn felt(&self) -> [[f64; 12]; 12] {
        let t = &self.follows;
        let mut half = [[0.0; 12]; 12];
        let mut all = [[0.0; 12]; 12];
        for i in 0..12 {
            for j in 0..12 {
                half[i][j] = (0..12).map(|k| self.stiff[i][k] * t[k][j]).sum();
            }
        }
        for i in 0..12 {
            for j in 0..12 {
                all[i][j] = (0..12).map(|k| t[k][i] * half[k][j]).sum();
            }
        }
        all
    }

    /// What it bears with its joints moved so, `held` being what its ends were held with against what presses along it.
    fn bears(&self, moved: &[f64], held: [f64; 12]) -> Bears {
        let ends: [f64; 12] = std::array::from_fn(|i| {
            (0..12)
                .map(|j| self.follows[i][j] * moved[6 * self.joints[j / 6] + j % 6])
                .sum()
        });
        let f: [f64; 12] = std::array::from_fn(|i| {
            (0..12).map(|j| self.stiff[i][j] * ends[j]).sum::<f64>() + held[i]
        });
        let mut worst = Bears::default();
        for e in [0, 6] {
            let forces = [f[e], f[e + 1], f[e + 2]];
            let turns = [f[e + 3], f[e + 4], f[e + 5]];
            worst.most_pa = worst.most_pa.max(self.bar.strained_pa(forces, turns));
            worst.pulled_pa = worst.pulled_pa.max(self.bar.pulled_pa(forces[0]));
        }
        worst
    }
}

/// How `coils`, one of each kind and in their order round the ring, bear `pushes` (in newtons on each metre of each piece), held so. `None` if they are not held at all.
///
/// Every coil is to have as many corners, the first of each where it is alike: the shell goes from corner to corner.
pub fn cage(
    coils: &[BentCoil],
    pushes: &[Vec<Place>],
    ends: [Likeness; 2],
    holding: Holding,
) -> Option<Cage> {
    let corners = coils.first()?.middle.len();
    let count = coils.len() * corners;
    // The corners of a ring folded flat, so that those next to each other are never far apart in the list.
    let folded = |k: usize| {
        if 2 * k < corners {
            2 * k
        } else {
            2 * (corners - k) - 1
        }
    };
    let joint = |coil: usize, k: usize| folded(k % corners) * coils.len() + coil;
    let mut members = Vec::new();
    let mut presses = vec![0.0; 6 * count];
    let mut helds = Vec::new();
    let straight = [1.0; 3];
    let mut steel_m3 = [0.0; 3];

    let mut cases = Vec::new();
    for (c, coil) in coils.iter().enumerate() {
        let bar = Bar::case(coil.pack_m.0.max(coil.pack_m.1), holding.walls_m);
        let frames = coil.frames();
        for k in 0..corners {
            let (a, b) = (coil.middle[k], coil.middle[(k + 1) % corners]);
            let along = less(b, a);
            let long_m = dot(along, along).sqrt();
            // Towards the plasma as its two ends have it, so that it is alike from either.
            let (one, two) = (frames[k][1], frames[(k + 1) % corners][1]);
            let turned = ways(along, [0, 1, 2].map(|i| one[i] + two[i]));
            let end = end_follows(&turned, [0.0; 3], straight);
            let joints = [joint(c, k), joint(c, k + 1)];
            // Pressed evenly along: half to each end, and the turns that hold it from bending.
            let q = turned.map(|way| dot(way, pushes[c][k]));
            let (half, turn) = (0.5 * long_m, long_m * long_m / 12.0);
            let held = [
                -q[0] * half,
                -q[1] * half,
                -q[2] * half,
                0.0,
                q[2] * turn,
                -q[1] * turn,
                -q[0] * half,
                -q[1] * half,
                -q[2] * half,
                0.0,
                -q[2] * turn,
                q[1] * turn,
            ];
            for (i, h) in held.iter().enumerate() {
                for j in 0..6 {
                    presses[6 * joints[i / 6] + j] -= end[i % 6][j] * h;
                }
            }
            cases.push(members.len());
            members.push(Member::new(joints, [end, end], bar, long_m));
            helds.push(held);
            steel_m3[0] += bar.area_m2 * long_m;
        }
    }

    // The shell: from the first's likeness, between each two, and to the last's.
    let mut shells = Vec::new();
    let outs = |line: &[Place]| -> Vec<f64> {
        let out: Vec<f64> = line.iter().map(|p| p[0].hypot(p[1])).collect();
        let (least, most) = out
            .iter()
            .fold((f64::INFINITY, 0.0_f64), |(l, m), r| (l.min(*r), m.max(*r)));
        out.iter().map(|r| (r - least) / (most - least)).collect()
    };
    for gap in 0..=coils.len() {
        let mut row = Vec::new();
        let (from, to) = (gap.saturating_sub(1), gap.min(coils.len() - 1));
        let likeness = match gap {
            0 => Some(ends[0]),
            g if g == coils.len() => Some(ends[1]),
            _ => None,
        };
        let one = &coils[from];
        // Where the corners of the next are, and which of its own each is: a half turn runs its likeness's backwards.
        let signs = likeness.map_or(straight, Likeness::signs);
        let theirs = |k: usize| {
            if likeness.is_some() {
                (corners - k) % corners
            } else {
                k
            }
        };
        let other: Vec<Place> = (0..corners)
            .map(|k| {
                let p = coils[to].middle[theirs(k)];
                [0, 1, 2].map(|i| signs[i] * p[i])
            })
            .collect();
        let outs = [outs(&one.middle), outs(&other)];
        for k in 0..corners {
            let across = less(other[k], one.middle[k]);
            let half = |coil: &BentCoil| 0.5 * coil.pack_m.0.max(coil.pack_m.1) + holding.walls_m.1;
            let clear_m = dot(across, across).sqrt() - half(one) - half(&coils[to]);
            let out = 0.5 * (outs[0][k] + outs[1][k]);
            let up_m = 0.5 * (one.middle[k][2] + other[k][2]);
            if !holding.has_shell(gap, out, up_m) {
                row.push(None);
                continue;
            }
            // Cases that all but touch are joined face to face.
            let long_m = clear_m.max(LEAST_SHELL_M);
            // As wide as from half way to the corner before to half way to the one after, of both.
            let (on, back) = ((k + 1) % corners, (k + corners - 1) % corners);
            let (mine, its) = (
                less(one.middle[on], one.middle[back]),
                less(other[on], other[back]),
            );
            let next = [0, 1, 2].map(|i| 0.5 * (mine[i] + its[i]));
            let wide_m = 0.5 * dot(next, next).sqrt();
            let turned = ways(across, next);
            let bar = Bar::plate(wide_m, holding.shell_m);
            let unit = turned[0];
            let arm = |length: f64| unit.map(|u| u * length);
            let near = end_follows(&turned, arm(half(one)), straight);
            let far = end_follows(&turned, arm(-half(&coils[to])), signs);
            row.push(Some(members.len()));
            // To its own likeness there are two halves of one: each stands for half.
            members.push(Member::new(
                [joint(from, k), joint(to, theirs(k))],
                [near, far],
                bar,
                long_m,
            ));
            helds.push([0.0; 12]);
            steel_m3[1] += bar.area_m2 * long_m * if likeness.is_some() { 0.5 } else { 1.0 };
        }
        shells.push(row);
    }

    // The hub: spokes to the axis, where one meets that of the coil half round the ring, pushed as hard the other way. So its end there stays on the axis.
    let mut hub = Vec::new();
    let (leans, full) = holding.hub;
    for (c, coil) in coils.iter().enumerate() {
        let out = outs(&coil.middle);
        let mut row = Vec::new();
        for (k, at) in coil.middle.iter().enumerate() {
            if out[k] >= leans || full <= 0.0 {
                row.push(None);
                continue;
            }
            let (on, back) = ((k + 1) % corners, (k + corners - 1) % corners);
            let next = less(coil.middle[on], coil.middle[back]);
            let wide_m = 0.5 * dot(next, next).sqrt();
            let half_m = 0.5 * coil.pack_m.0.max(coil.pack_m.1) + holding.walls_m.0;
            let bar = Bar::rod(full * wide_m * 2.0 * half_m);
            let long_m = at[0].hypot(at[1]) - half_m;
            let turned = ways([-at[0], -at[1], 0.0], [0.0, 0.0, 1.0]);
            let near = end_follows(&turned, turned[0].map(|u| u * half_m), straight);
            row.push(Some(members.len()));
            let joints = [joint(c, k); 2];
            members.push(Member::new(joints, [near, [[0.0; 6]; 6]], bar, long_m));
            helds.push([0.0; 12]);
            steel_m3[2] += bar.area_m2 * long_m;
        }
        hub.push(row);
    }

    // Each shell to a likeness is met twice, from both its ends, as every corner has one: half of each.
    let mut weights = vec![1.0; members.len()];
    for row in [&shells[0], &shells[coils.len()]] {
        for k in row.iter().flatten() {
            weights[*k] = 0.5;
        }
    }
    let moved = settle(&members, &weights, presses)?;
    let bears = |k: usize| members[k].bears(&moved, helds[k]);
    Some(Cage {
        cases: cases
            .chunks(corners)
            .map(|c| c.iter().map(|&k| bears(k)).collect())
            .collect(),
        shells: shells
            .iter()
            .map(|row| row.iter().map(|k| k.map(bears)).collect())
            .collect(),
        hub: hub
            .iter()
            .map(|row| row.iter().map(|k| k.map(bears)).collect())
            .collect(),
        moved: (0..coils.len())
            .map(|c| {
                (0..corners)
                    .map(|k| [0, 1, 2].map(|i| moved[6 * joint(c, k) + i]))
                    .collect()
            })
            .collect(),
        steel_m3,
    })
}

/// How the joints move under `presses`: Cholesky's method, keeping only what is between the first of each row and its middle.
fn settle(members: &[Member], weights: &[f64], mut presses: Vec<f64>) -> Option<Vec<f64>> {
    let size = presses.len();
    let mut first: Vec<usize> = (0..size).collect();
    for m in members {
        let low = 6 * m.joints[0].min(m.joints[1]);
        for joint in m.joints {
            for i in 0..6 {
                let row = 6 * joint + i;
                first[row] = first[row].min(low);
            }
        }
    }
    let mut rows: Vec<Vec<f64>> = (0..size).map(|i| vec![0.0; i - first[i] + 1]).collect();
    for (m, weight) in members.iter().zip(weights) {
        let felt = m.felt();
        for i in 0..12 {
            for j in 0..12 {
                let (row, column) = (6 * m.joints[i / 6] + i % 6, 6 * m.joints[j / 6] + j % 6);
                if column <= row {
                    rows[row][column - first[row]] += weight * felt[i][j];
                }
            }
        }
    }
    for i in 0..size {
        let (done, rest) = rows.split_at_mut(i);
        let row = &mut rest[0];
        let whole = row[i - first[i]];
        for j in first[i]..i {
            let from = first[i].max(first[j]);
            let other = &done[j];
            let sum: f64 = row[from - first[i]..j - first[i]]
                .iter()
                .zip(&other[from - first[j]..j - first[j]])
                .map(|(a, b)| a * b)
                .sum();
            row[j - first[i]] = (row[j - first[i]] - sum) / other[j - first[j]];
        }
        let left = whole - row[..i - first[i]].iter().map(|v| v * v).sum::<f64>();
        // As good as nothing is left to hold it that way.
        if left.is_nan() || left <= 1.0e-12 * whole {
            return None;
        }
        row[i - first[i]] = left.sqrt();
        let sum: f64 = (first[i]..i).map(|j| row[j - first[i]] * presses[j]).sum();
        presses[i] = (presses[i] - sum) / row[i - first[i]];
    }
    for i in (0..size).rev() {
        presses[i] /= rows[i][i - first[i]];
        let by = presses[i];
        for j in first[i]..i {
            presses[j] -= rows[i][j - first[i]] * by;
        }
    }
    Some(presses)
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/cage_tests.rs"]
mod tests;
