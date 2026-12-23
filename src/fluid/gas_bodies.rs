//! The composite bodies the gas can flow past ([`Body`]): a rocket, an airliner, a saloon car, an
//! open-wheel racing car and a wind turbine, each the union of simple solids whose signed distances
//! are exact (or exact in sign), so the solver and the renderer treat them as they do the simple
//! shapes of [`super::gas_shapes`].
//!
//! Each body is drawn in its own units and its own frame (`x` downwind from its nose, `y` across, `z`
//! up), and [`super::gas_shapes::Shape3d::Body`] scales, turns and places it. Its "size", what the
//! settings' `size_m` and `cells_across` measure, is [`Body::per_size`] of its own units.
//!
//! # The solids
//!
//! - A **solid of revolution** about an axis: the distance in its meridian plane `(h, q)` (`h` along
//!   the axis, `q` from it) to its profile, a polygon closed along the axis; exact for the polygon.
//! - An **extrusion** of a polygon (a side view) across a width, by Inigo Quilez's `opExtrusion`
//!   ("distance functions", <https://iquilezles.org/articles/distfunctions/>, read 2026-12-22):
//!   `w = (d₂, |y| − h)`, `d = min(max(w_x, w_y), 0) + |max(w, 0)|`; exact.
//! - A **rounded box**, Quilez's `sdRoundBox`, as in [`super::gas_shapes::Shape3d::Block`]; exact.
//! - A **capsule** (Quilez's `sdCapsule`): the distance to a segment, less its radius; exact.
//! - A **wing panel**: NACA four-digit symmetric sections (NACA Report 460, p. 4, as the wing of
//!   [`super::gas_shapes`]) at stations along its span, chord, leading edge, height, thickness and
//!   twist each interpolated linearly between them; exact in sign. A section thinner than
//!   [`THINNEST_HALF_NODES`] either side of its mean line is thickened to it, so the lattice still
//!   sees it.
//!
//! A union is the least of its parts' distances: exact outside, a bound inside. Each body first
//! measures the distance to its bounding box, and answers with that when the point is well outside
//! it (a lower bound, right in sign), so filling a box of millions of nodes stays cheap.
//!
//! # The bodies and their sources
//!
//! - **Rocket**: generic. A tangent ogive nose three diameters long, a body twelve diameters long
//!   in all, four trapezoidal fins at the tail. Its size is its length.
//! - **Airliner**: the wing is the NASA Common Research Model's, station by station (J. C. Vassberg,
//!   M. A. DeHaan, S. M. Rivers and R. A. Wahls, "Development of a Common Research Model for
//!   Applied CFD Validation Studies", AIAA 2008-6919, Table 2, p. 5: `eta`, `xle`, `yle`, `zle`,
//!   twist, chord and `t/c` of 21 stations, in inches; span `2 313.50 in` and reference area
//!   `594 720 in²`, Table 1, p. 4), in inches as there. Its sections are symmetric NACA ones of the
//!   table's thickness, not the CRM's supercritical sections (the table gives their camber only as
//!   a figure, which is left out). The fuselage, the tails, the nacelles and the pylons are generic:
//!   the paper does not give them. The fuselage's nose is put at the table's `x = 0`, an
//!   assumption. Its size is its span.
//! - **Saloon car** (sedan): generic, a notchback whose wheelbase is `0.60` of its length.
//!   Checked against the DrivAer notchback's proportions (AutoCFD5 Case 2's introduction, Ford's
//!   slides: wheelbase `2.7862 m`, frontal area `2.17 m²`), whose frontal area is `0.2795` of its
//!   wheelbase squared. Its size is its length.
//! - **Open-wheel racing car**: generic, of no team's design: a nose, a tub, side pods, an engine
//!   cover, a floor, four exposed wheels, a front and a rear wing turned nose down for downforce.
//!   Its size is its length.
//! - **Wind turbine**: the NREL offshore 5-MW baseline's (J. Jonkman, S. Butterfield, W. Musial and
//!   G. Scott, "Definition of a 5-MW Reference Wind Turbine for Offshore System Development",
//!   NREL/TP-500-38060, 2009, read in OSTI's copy): rotor `126 m` across, hub `3 m` across, upwind,
//!   three blades, shaft tilt `5°`, precone `2.5°` (Table 1-1, p. 2); yaw bearing `87.6 m` up,
//!   `1.96256 m` from it up to the shaft, `5.01910 m` along the shaft from the hub's centre to the
//!   yaw axis (Table 4-1, p. 13), which put the hub at the table's `90 m`; the blades' chord,
//!   twist and section at 17 stations (Table 3-1, p. 7), in metres. A section's thickness is the
//!   one its airfoil's name gives (`DU40` is `40 %`; the cylinders `100 %`); the `NACA64` tip's is
//!   taken as `18 %`, an assumption. The tower, the nacelle and the blades' pitch axis (at a
//!   quarter chord) are generic: the copy read does not hold the tower's section (§ 6). The rotor
//!   stands still, one blade straight up. Its size is the rotor's diameter.

use std::sync::OnceLock;

use super::gas_shapes::naca_thickness;

/// How thin a wing, fin or blade section may be either side of its mean line, in nodes; thinner
/// parts are thickened to it.
///
/// **Why this value.** A slab `1.2` nodes thick always holds a plane of nodes across it when it
/// lies along the grid, so the lattice sees it as solid; one under a node thick can fall between
/// nodes and vanish (the turbine's outer blades, about `0.3` nodes thick at its fit, and the airliner's
/// wing tip would).
///
/// **Used by.** [`Body::distance`] through [`super::gas_shapes::Shape3d::Body`], which turns it into
/// each body's own units.
///
/// **If you change it.** Smaller lets thin parts break up into holes; larger fattens them past their
/// true thickness wherever they are thin, changing their drag.
pub const THINNEST_HALF_NODES: f64 = 0.6; // ALGORITHM CONSTANT: a part the lattice can see
/// How far outside its bounding box, in its own units over its size, a body answers with the box's
/// distance instead of its parts'.
const BOX_SHORTCUT: f64 = 0.05; // ALGORITHM CONSTANT: cheap distance far away

/// A composite body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Body {
    /// A generic rocket, nose to the wind.
    Rocket,
    /// An airliner with the NASA Common Research Model's wing.
    Airliner,
    /// A generic saloon car (sedan) of a DrivAer's proportions, on the ground.
    Sedan,
    /// A generic open-wheel racing car, on the ground.
    OpenWheeler,
    /// The NREL 5-MW wind turbine, on the ground, its rotor facing the wind.
    Turbine,
}

impl Body {
    /// How many of its own units its size is: its length, span or rotor diameter.
    pub fn per_size(self) -> f64 {
        match self {
            Self::Airliner => CRM_SPAN_IN,
            Self::Turbine => NREL_ROTOR_M,
            Self::Rocket | Self::Sedan | Self::OpenWheeler => 1.0,
        }
    }

    /// The box it lies inside, in its own units: `(lowest, highest)` corners.
    pub fn bounds(self) -> ([f64; 3], [f64; 3]) {
        match self {
            Self::Rocket => {
                let r = ROCKET_RADIUS + ROCKET_FIN_SPAN;
                ([0.0, -r, -r], [1.0, r, r])
            }
            Self::Airliner => ([0.0, -1160.0, 20.0], [2400.0, 1160.0, 765.0]),
            Self::Sedan => ([0.0, -0.195, 0.0], [1.0, 0.195, 0.31]),
            Self::OpenWheeler => ([0.0, -0.19, 0.0], [1.0, 0.19, 0.20]),
            Self::Turbine => ([-11.5, -56.0, 0.0], [9.2, 56.0, 154.0]),
        }
    }

    /// Whether it stands on the ground.
    pub fn on_ground(self) -> bool {
        matches!(self, Self::Sedan | Self::OpenWheeler | Self::Turbine)
    }

    /// Its reference area over its size squared: the area its drag and lift coefficients are
    /// measured against. The rocket's body's cross-section; the airliner's wing's reference area
    /// (the CRM's `594 720 in²`); the cars' frontal area (found from their shape); the turbine's
    /// rotor disc.
    pub fn reference_area(self) -> f64 {
        match self {
            Self::Rocket => std::f64::consts::PI * ROCKET_RADIUS * ROCKET_RADIUS,
            Self::Airliner => CRM_REFERENCE_AREA_IN2 / (CRM_SPAN_IN * CRM_SPAN_IN),
            Self::Sedan => *SEDAN_FRONTAL.get_or_init(|| frontal_area(Self::Sedan)),
            Self::OpenWheeler => {
                *OPEN_WHEELER_FRONTAL.get_or_init(|| frontal_area(Self::OpenWheeler))
            }
            Self::Turbine => std::f64::consts::PI / 4.0,
        }
    }

    /// The signed distance from `p` (its own units) to its surface, negative inside. `thinnest` is
    /// [`THINNEST_HALF_NODES`] in its own units.
    pub fn distance(self, p: [f64; 3], thinnest: f64) -> f64 {
        let (low, high) = self.bounds();
        let outside = box_distance(p, low, high);
        if outside > BOX_SHORTCUT * self.per_size() {
            return outside;
        }
        let d = match self {
            Self::Rocket => rocket(p, thinnest),
            Self::Airliner => airliner(p, thinnest),
            Self::Sedan => sedan(p),
            Self::OpenWheeler => open_wheeler(p, thinnest),
            Self::Turbine => turbine(p, thinnest),
        };
        d.max(outside)
    }
}

// ---------------------------------------------------------------------------------------------
// Solids
// ---------------------------------------------------------------------------------------------

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn scaled(a: [f64; 3], s: f64) -> [f64; 3] {
    a.map(|v| v * s)
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    scaled(a, 1.0 / norm(a))
}

/// The distance from `p` to the box from `low` to `high`, negative inside (exact).
pub fn box_distance(p: [f64; 3], low: [f64; 3], high: [f64; 3]) -> f64 {
    let q: [f64; 3] =
        std::array::from_fn(|a| (p[a] - 0.5 * (low[a] + high[a])).abs() - 0.5 * (high[a] - low[a]));
    norm(q.map(|v| v.max(0.0))) + q[0].max(q[1]).max(q[2]).min(0.0)
}

/// A box with rounded edges (Quilez's `sdRoundBox`).
fn round_box(p: [f64; 3], centre: [f64; 3], half: [f64; 3], rounding: f64) -> f64 {
    let low = std::array::from_fn(|a| centre[a] - half[a] + rounding);
    let high = std::array::from_fn(|a| centre[a] + half[a] - rounding);
    box_distance(p, low, high) - rounding
}

/// The distance from `p` to the segment from `a` to `b`, less `radius` (Quilez's `sdCapsule`).
fn capsule(p: [f64; 3], a: [f64; 3], b: [f64; 3], radius: f64) -> f64 {
    let (pa, ba) = (sub(p, a), sub(b, a));
    let t = (dot(pa, ba) / dot(ba, ba)).clamp(0.0, 1.0);
    norm(sub(pa, scaled(ba, t))) - radius
}

/// The signed distance in a plane from `p` to the polygon `v` (its corners in order), negative
/// inside; the edge from the last corner back to the first is left out of the distance when
/// `open` (it lies on an axis of revolution), though not out of which side is inside.
fn polygon(p: [f64; 2], v: &[[f64; 2]], open: bool) -> f64 {
    let mut d = f64::INFINITY;
    let mut inside = false;
    let n = v.len();
    for i in 0..n {
        let (a, b) = (v[i], v[(i + 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
        {
            inside = !inside;
        }
        if open && i == n - 1 {
            continue;
        }
        let e = [b[0] - a[0], b[1] - a[1]];
        let w = [p[0] - a[0], p[1] - a[1]];
        let t = ((w[0] * e[0] + w[1] * e[1]) / (e[0] * e[0] + e[1] * e[1])).clamp(0.0, 1.0);
        d = d.min((w[0] - e[0] * t).hypot(w[1] - e[1] * t));
    }
    if inside {
        -d
    } else {
        d
    }
}

/// A solid of revolution about the axis through `base` along the unit vector `axis`, its profile
/// `(h, r)` pairs from a point on the axis round to another on it.
fn revolved(p: [f64; 3], base: [f64; 3], axis: [f64; 3], profile: &[[f64; 2]]) -> f64 {
    let v = sub(p, base);
    let h = dot(v, axis);
    let q = norm(sub(v, scaled(axis, h)));
    polygon([h, q], profile, true)
}

/// A polygon `side` in the `(x, z)` plane, extruded `half` either side of `y = 0` (Quilez's
/// `opExtrusion`).
fn extruded(p: [f64; 3], side: &[[f64; 2]], half: f64) -> f64 {
    let w = [polygon([p[0], p[2]], side, false), p[1].abs() - half];
    w[0].max(w[1]).min(0.0) + w[0].max(0.0).hypot(w[1].max(0.0))
}

/// A wheel: a disc of `radius` about an axle along `y` through `centre`, `half` wide each side.
fn wheel(p: [f64; 3], centre: [f64; 3], radius: f64, half: f64) -> f64 {
    let w = [
        (p[0] - centre[0]).hypot(p[2] - centre[2]) - radius,
        (p[1] - centre[1]).abs() - half,
    ];
    w[0].max(w[1]).min(0.0) + w[0].max(0.0).hypot(w[1].max(0.0))
}

/// A section of a wing panel: where along its span it is, where its leading edge is (along the
/// chord's axis and the rise's), its chord, its thickness over its chord, and its twist in degrees,
/// nose up.
#[derive(Clone, Copy, Debug)]
struct Station {
    span: f64,
    lead: f64,
    rise: f64,
    chord: f64,
    thickness: f64,
    twist_deg: f64,
}

const fn station(
    span: f64,
    lead: f64,
    rise: f64,
    chord: f64,
    thickness: f64,
    twist_deg: f64,
) -> Station {
    Station {
        span,
        lead,
        rise,
        chord,
        thickness,
        twist_deg,
    }
}

/// A wing panel through `stations` (in order along its span), at a point `along` its chord's axis,
/// `span` along its span and `rise` up from it; no thinner than `thinnest` either side.
fn panel(along: f64, span: f64, rise: f64, stations: &[Station], thinnest: f64) -> f64 {
    let (first, last) = (stations[0], stations[stations.len() - 1]);
    let past = (first.span - span).max(span - last.span);
    let s = span.clamp(first.span, last.span);
    let i = stations
        .windows(2)
        .position(|w| s <= w[1].span)
        .unwrap_or(stations.len() - 2);
    let (a, b) = (stations[i], stations[i + 1]);
    let f = if b.span > a.span {
        (s - a.span) / (b.span - a.span)
    } else {
        0.0
    };
    let mix = |x: f64, y: f64| x + f * (y - x);
    let chord = mix(a.chord, b.chord);
    let (sin, cos) = mix(a.twist_deg, b.twist_deg).to_radians().sin_cos();
    let (dx, dz) = (along - mix(a.lead, b.lead), rise - mix(a.rise, b.rise));
    let x = dx * cos - dz * sin;
    let up = dx * sin + dz * cos;
    let half = (naca_thickness(mix(a.thickness, b.thickness), x / chord) * chord).max(thinnest);
    (up.abs() - half).max(-x).max(x - chord).max(past)
}

// ---------------------------------------------------------------------------------------------
// The rocket (its own unit: its length)
// ---------------------------------------------------------------------------------------------

/// The rocket's body's radius over its length: twelve diameters long.
const ROCKET_RADIUS: f64 = 1.0 / 24.0; // ALGORITHM CONSTANT: generic rocket
/// Its nose's length: three diameters.
const ROCKET_NOSE: f64 = 6.0 * ROCKET_RADIUS; // ALGORITHM CONSTANT: generic rocket
/// How far its fins reach out from its body.
const ROCKET_FIN_SPAN: f64 = 0.06; // ALGORITHM CONSTANT: generic rocket
/// How many points the ogive's profile is drawn through.
const OGIVE_POINTS: usize = 12; // ALGORITHM CONSTANT: profile resolution

fn rocket_profile() -> &'static [[f64; 2]] {
    static PROFILE: OnceLock<Vec<[f64; 2]>> = OnceLock::new();
    PROFILE.get_or_init(|| {
        // A tangent ogive: an arc of radius ρ = (R² + L²) / 2R meeting the body tangentially.
        let (r, l) = (ROCKET_RADIUS, ROCKET_NOSE);
        let rho = (r * r + l * l) / (2.0 * r);
        let mut profile: Vec<[f64; 2]> = (0..=OGIVE_POINTS)
            .map(|k| {
                let x = l * k as f64 / OGIVE_POINTS as f64;
                [
                    x,
                    ((rho * rho - (l - x) * (l - x)).max(0.0).sqrt() + r - rho).max(0.0),
                ]
            })
            .collect();
        profile.push([1.0, r]);
        profile.push([1.0, 0.0]);
        profile
    })
}

fn rocket(p: [f64; 3], thinnest: f64) -> f64 {
    let body = revolved(p, [0.0; 3], [1.0, 0.0, 0.0], rocket_profile());
    let r = ROCKET_RADIUS;
    let fin = [
        station(0.9 * r, 0.90, 0.0, 0.10, 0.06, 0.0),
        station(r + ROCKET_FIN_SPAN, 0.95, 0.0, 0.05, 0.06, 0.0),
    ];
    // Four fins, along ±y and ±z.
    let fins = panel(p[0], p[1].abs(), p[2], &fin, thinnest).min(panel(
        p[0],
        p[2].abs(),
        p[1],
        &fin,
        thinnest,
    ));
    body.min(fins)
}

// ---------------------------------------------------------------------------------------------
// The airliner (its own unit: the inch)
// ---------------------------------------------------------------------------------------------

/// The CRM's span, `in` (Vassberg et al., Table 1).
pub const CRM_SPAN_IN: f64 = 2313.50;
/// Its wing's reference area, `in²` (Table 1).
pub const CRM_REFERENCE_AREA_IN2: f64 = 594_720.0;

/// The CRM's wing, Vassberg et al.'s Table 2 (p. 5): `yle`, `xle`, `zle`, chord, `t/c`, twist.
const CRM_WING: [Station; 21] = [
    station(0.000, 904.294, 174.126, 536.181, 0.1542, 6.7166),
    station(115.675, 989.505, 175.722, 468.511, 0.1380, 4.4402),
    station(173.513, 1032.133, 176.834, 434.674, 0.1280, 3.6063),
    station(231.351, 1076.030, 177.361, 400.835, 0.1198, 3.0131),
    station(289.188, 1120.128, 177.912, 366.996, 0.1137, 2.2419),
    station(347.026, 1164.153, 178.886, 333.157, 0.1092, 1.5252),
    station(404.864, 1208.203, 180.359, 299.317, 0.1060, 0.9379),
    station(427.999, 1225.820, 181.071, 285.782, 0.1052, 0.7635),
    station(462.701, 1252.246, 182.289, 277.288, 0.1038, 0.4285),
    station(520.539, 1296.289, 184.904, 263.130, 0.1019, -0.2621),
    station(578.377, 1340.329, 188.389, 248.973, 0.1000, -0.6782),
    station(636.214, 1384.375, 192.736, 234.816, 0.0988, -0.9436),
    station(694.052, 1428.416, 197.689, 220.658, 0.0978, -1.2067),
    station(751.890, 1472.458, 203.294, 206.501, 0.0970, -1.4526),
    station(809.727, 1516.504, 209.794, 192.344, 0.0962, -1.6350),
    station(867.565, 1560.544, 217.084, 178.186, 0.0958, -1.8158),
    station(925.402, 1604.576, 225.188, 164.029, 0.0955, -2.0301),
    station(983.240, 1648.616, 234.082, 149.872, 0.0953, -2.2772),
    station(1041.078, 1692.659, 243.635, 135.714, 0.0952, -2.5773),
    station(1098.915, 1736.701, 253.691, 121.557, 0.0951, -3.1248),
    station(1156.753, 1780.737, 263.827, 107.400, 0.0950, -3.7500),
];
/// The generic horizontal tail (its span along `y`, rising along `z`).
const AIRLINER_TAIL: [Station; 2] = [
    station(0.0, 2000.0, 280.0, 330.0, 0.10, 0.0),
    station(430.0, 2250.0, 320.0, 120.0, 0.10, 0.0),
];
/// The generic fin (its span along `z`; its "rise" is `y`).
const AIRLINER_FIN: [Station; 2] = [
    station(300.0, 1950.0, 0.0, 400.0, 0.10, 0.0),
    station(760.0, 2270.0, 0.0, 150.0, 0.10, 0.0),
];
/// Where the generic fuselage's axis is, `in` up.
const FUSELAGE_AXIS_IN: f64 = 250.0;
/// Where the generic nacelles' axes are, `in` across and up.
const NACELLE_AXIS_IN: [f64; 2] = [382.0, 90.0];

fn fuselage_profile() -> &'static [[f64; 2]] {
    static PROFILE: OnceLock<Vec<[f64; 2]>> = OnceLock::new();
    PROFILE.get_or_init(|| {
        // An elliptical nose 300 in long, a barrel 120 in in radius, a tail cone to 25 in.
        let (nose, radius) = (300.0_f64, 120.0_f64);
        let mut profile: Vec<[f64; 2]> = (0..=8)
            .map(|k| {
                let x = nose * k as f64 / 8.0;
                let s = (nose - x) / nose;
                [x, radius * (1.0 - s * s).max(0.0).sqrt()]
            })
            .collect();
        profile.extend([[1750.0, radius], [2400.0, 25.0], [2400.0, 0.0]]);
        profile
    })
}

const NACELLE_PROFILE: [[f64; 2]; 6] = [
    [820.0, 0.0],
    [820.0, 55.0],
    [900.0, 62.0],
    [1100.0, 58.0],
    [1160.0, 40.0],
    [1160.0, 0.0],
];

fn airliner(p: [f64; 3], thinnest: f64) -> f64 {
    let y = p[1].abs();
    let fuselage = revolved(
        p,
        [0.0, 0.0, FUSELAGE_AXIS_IN],
        [1.0, 0.0, 0.0],
        fuselage_profile(),
    );
    let wing = panel(p[0], y, p[2], &CRM_WING, thinnest);
    let tail = panel(p[0], y, p[2], &AIRLINER_TAIL, thinnest);
    let fin = panel(p[0], p[2], p[1], &AIRLINER_FIN, thinnest);
    let [ny, nz] = NACELLE_AXIS_IN;
    let side = [p[0], y, p[2]];
    let nacelle = revolved(side, [0.0, ny, nz], [1.0, 0.0, 0.0], &NACELLE_PROFILE);
    let pylon = round_box(side, [1000.0, ny, 165.0], [110.0, 8.0, 18.0], 4.0);
    fuselage
        .min(wing)
        .min(tail)
        .min(fin)
        .min(nacelle)
        .min(pylon)
}

// ---------------------------------------------------------------------------------------------
// The saloon car (its own unit: its length)
// ---------------------------------------------------------------------------------------------

/// The saloon's wheelbase over its length.
pub const SEDAN_WHEELBASE: f64 = 0.60; // ALGORITHM CONSTANT: generic saloon
/// The DrivAer notchback's frontal area over its wheelbase squared: `2.17 m²` over
/// `(2.7862 m)²` (AutoCFD5 Case 2's introduction).
pub const DRIVAER_AREA_OVER_WHEELBASE_SQ: f64 = 2.17 / (2.7862 * 2.7862);

/// Its body, side on: bumper, bonnet, the cowl, the boot, the tail.
const SEDAN_BODY: [[f64; 2]; 8] = [
    [0.02, 0.03],
    [0.0, 0.09],
    [0.03, 0.15],
    [0.30, 0.18],
    [0.97, 0.18],
    [1.0, 0.13],
    [0.97, 0.04],
    [0.90, 0.03],
];
/// Its cabin, side on: the windscreen, the roof, the rear window.
const SEDAN_CABIN: [[f64; 2]; 4] = [[0.28, 0.17], [0.46, 0.31], [0.68, 0.31], [0.84, 0.17]];

fn sedan(p: [f64; 3]) -> f64 {
    let plan = {
        // Rounded corners seen from above.
        let r = 0.06;
        let a = (p[0] - 0.5).abs() - (0.5 - r);
        let b = p[1].abs() - (0.195 - r);
        a.max(0.0).hypot(b.max(0.0)) + a.max(b).min(0.0) - r
    };
    let body = extruded(p, &SEDAN_BODY, 0.195).max(plan);
    let cabin = extruded(p, &SEDAN_CABIN, 0.17);
    let front = 0.20;
    let side = [p[0], p[1].abs(), p[2]];
    let wheels = wheel(side, [front, 0.16, 0.068], 0.068, 0.033).min(wheel(
        side,
        [front + SEDAN_WHEELBASE, 0.16, 0.068],
        0.068,
        0.033,
    ));
    body.min(cabin).min(wheels)
}

// ---------------------------------------------------------------------------------------------
// The open-wheel racing car (its own unit: its length)
// ---------------------------------------------------------------------------------------------

const RACER_NOSE: [[f64; 2]; 4] = [[0.0, 0.0], [0.0, 0.015], [0.30, 0.055], [0.30, 0.0]];
const RACER_COVER: [[f64; 2]; 4] = [[0.0, 0.0], [0.0, 0.06], [0.37, 0.025], [0.37, 0.0]];
const RACER_FRONT_WING: [Station; 2] = [
    station(0.0, 0.005, 0.035, 0.075, 0.10, -6.0),
    station(0.18, 0.0, 0.03, 0.07, 0.10, -6.0),
];
const RACER_REAR_WING: [Station; 2] = [
    station(0.0, 0.91, 0.18, 0.07, 0.12, -14.0),
    station(0.11, 0.91, 0.18, 0.07, 0.12, -14.0),
];

fn open_wheeler(p: [f64; 3], thinnest: f64) -> f64 {
    let x = [1.0, 0.0, 0.0];
    let side = [p[0], p[1].abs(), p[2]];
    let nose = revolved(p, [0.0, 0.0, 0.08], x, &RACER_NOSE);
    let tub = round_box(p, [0.46, 0.0, 0.09], [0.16, 0.07, 0.06], 0.03);
    let pods = round_box(p, [0.56, 0.0, 0.07], [0.14, 0.13, 0.04], 0.03);
    let cover = revolved(p, [0.55, 0.0, 0.10], x, &RACER_COVER);
    let airbox = capsule(p, [0.53, 0.0, 0.15], [0.56, 0.0, 0.18], 0.025);
    let floor = round_box(p, [0.575, 0.0, 0.02], [0.275, 0.13, 0.006], 0.002);
    let wheels = wheel(side, [0.18, 0.145, 0.064], 0.064, 0.03).min(wheel(
        side,
        [0.82, 0.14, 0.066],
        0.066,
        0.04,
    ));
    let front_wing = panel(p[0], side[1], p[2], &RACER_FRONT_WING, thinnest).min(round_box(
        side,
        [0.04, 0.18, 0.045],
        [0.04, 0.004, 0.025],
        0.002,
    ));
    let rear_wing = panel(p[0], side[1], p[2], &RACER_REAR_WING, thinnest)
        .min(round_box(
            side,
            [0.94, 0.11, 0.15],
            [0.045, 0.004, 0.045],
            0.002,
        ))
        .min(round_box(p, [0.93, 0.0, 0.13], [0.02, 0.005, 0.04], 0.002));
    nose.min(tub)
        .min(pods)
        .min(cover)
        .min(airbox)
        .min(floor)
        .min(wheels)
        .min(front_wing)
        .min(rear_wing)
}

// ---------------------------------------------------------------------------------------------
// The wind turbine (its own unit: the metre)
// ---------------------------------------------------------------------------------------------

/// The NREL 5-MW rotor's diameter, `m` (Table 1-1).
pub const NREL_ROTOR_M: f64 = 126.0;
/// Its hub's diameter, `m` (Table 1-1).
const NREL_HUB_M: f64 = 3.0;
/// The yaw bearing's height, `m` (Table 4-1).
const NREL_YAW_BEARING_M: f64 = 87.6;
/// From the yaw bearing up to the shaft, `m` (Table 4-1).
const NREL_BEARING_TO_SHAFT_M: f64 = 1.96256;
/// Along the shaft from the hub's centre to the yaw axis, `m` (Table 4-1).
const NREL_OVERHANG_M: f64 = 5.01910;
/// The shaft's tilt and the blades' precone, degrees (Table 1-1).
const NREL_TILT_DEG: f64 = 5.0;
const NREL_PRECONE_DEG: f64 = 2.5;
/// The generic tower's radius at its foot and at its top, `m`.
const TOWER_RADII_M: [f64; 2] = [3.0, 1.935]; // ALGORITHM CONSTANT: generic tower
/// Where along the chord the blades' pitch axis is.
const PITCH_AXIS: f64 = 0.25; // ALGORITHM CONSTANT: generic blade

/// The blade, Table 3-1 (p. 7): its radius from the hub's centre, chord, twist, and its section's
/// thickness from its airfoil's name; with the root (`1.5 m`, the hub's surface) and the tip
/// (`63 m`) added at their nearest station's chord and twist.
const NREL_BLADE: [[f64; 4]; 19] = [
    [1.5, 3.542, 13.308, 1.00],
    [2.8667, 3.542, 13.308, 1.00],
    [5.6000, 3.854, 13.308, 1.00],
    [8.3333, 4.167, 13.308, 1.00],
    [11.7500, 4.557, 13.308, 0.40],
    [15.8500, 4.652, 11.480, 0.35],
    [19.9500, 4.458, 10.162, 0.35],
    [24.0500, 4.249, 9.011, 0.30],
    [28.1500, 4.007, 7.795, 0.25],
    [32.2500, 3.748, 6.544, 0.25],
    [36.3500, 3.502, 5.361, 0.21],
    [40.4500, 3.256, 4.188, 0.21],
    [44.5500, 3.010, 3.125, 0.18],
    [48.6500, 2.764, 2.319, 0.18],
    [52.7500, 2.518, 1.526, 0.18],
    [56.1667, 2.313, 0.863, 0.18],
    [58.9000, 2.086, 0.370, 0.18],
    [61.6333, 1.419, 0.106, 0.18],
    [63.0, 1.419, 0.106, 0.18],
];

/// The blade's stations as a wing panel's: the leading edge a quarter chord ahead of the pitch
/// axis, turned with the twist about it.
fn blade_stations() -> &'static [Station] {
    static STATIONS: OnceLock<Vec<Station>> = OnceLock::new();
    STATIONS.get_or_init(|| {
        NREL_BLADE
            .iter()
            .map(|&[r, chord, twist, thickness]| {
                let (sin, cos) = twist.to_radians().sin_cos();
                station(
                    r,
                    -PITCH_AXIS * chord * cos,
                    PITCH_AXIS * chord * sin,
                    chord,
                    thickness,
                    twist,
                )
            })
            .collect()
    })
}

/// The turbine's hub centre and its rotor's axis, pointing downwind.
pub fn turbine_hub() -> ([f64; 3], [f64; 3]) {
    let (sin, cos) = NREL_TILT_DEG.to_radians().sin_cos();
    let shaft = NREL_YAW_BEARING_M + NREL_BEARING_TO_SHAFT_M;
    let hub = [-NREL_OVERHANG_M * cos, 0.0, shaft + NREL_OVERHANG_M * sin];
    (hub, [cos, 0.0, -sin])
}

/// The unit vector along blade `k` of three, from the hub, coned upwind.
pub fn turbine_blade(k: usize) -> [f64; 3] {
    let (_, downwind) = turbine_hub();
    let (sin, cos) = NREL_TILT_DEG.to_radians().sin_cos();
    let up = [sin, 0.0, cos];
    let psi = (120.0 * k as f64).to_radians();
    let radial: [f64; 3] =
        std::array::from_fn(|a| up[a] * psi.cos() + [0.0, 1.0, 0.0][a] * psi.sin());
    let (cs, cc) = NREL_PRECONE_DEG.to_radians().sin_cos();
    unit(std::array::from_fn(|a| radial[a] * cc - downwind[a] * cs))
}

fn turbine(p: [f64; 3], thinnest: f64) -> f64 {
    let tower = revolved(
        p,
        [0.0; 3],
        [0.0, 0.0, 1.0],
        &[
            [0.0, 0.0],
            [0.0, TOWER_RADII_M[0]],
            [NREL_YAW_BEARING_M, TOWER_RADII_M[1]],
            [NREL_YAW_BEARING_M, 0.0],
        ],
    );
    let nacelle = round_box(
        p,
        [3.0, 0.0, NREL_YAW_BEARING_M + NREL_BEARING_TO_SHAFT_M],
        [6.0, 1.9, 1.9],
        0.8,
    );
    let (hub, downwind) = turbine_hub();
    let v = sub(p, hub);
    let hub_ball = norm(v) - 0.5 * NREL_HUB_M;
    let blades = (0..3)
        .map(|k| {
            let r_hat = turbine_blade(k);
            let t_hat = unit(cross(downwind, r_hat));
            let n_hat = cross(r_hat, t_hat);
            panel(
                -dot(v, t_hat),
                dot(v, r_hat),
                -dot(v, n_hat),
                blade_stations(),
                thinnest,
            )
        })
        .fold(f64::INFINITY, f64::min);
    tower.min(nacelle).min(hub_ball).min(blades)
}

// ---------------------------------------------------------------------------------------------
// Frontal areas
// ---------------------------------------------------------------------------------------------

static SEDAN_FRONTAL: OnceLock<f64> = OnceLock::new();
static OPEN_WHEELER_FRONTAL: OnceLock<f64> = OnceLock::new();

/// How many samples across a body's frontal area is measured with, along its longer side.
const FRONTAL_SAMPLES: usize = 240; // ALGORITHM CONSTANT: area to about 1 %

/// A body's frontal area over its size squared: the share of a grid over its bounds, seen from
/// ahead, whose line along the wind passes through it.
pub fn frontal_area(body: Body) -> f64 {
    let (low, high) = body.bounds();
    let h = (high[1] - low[1]).max(high[2] - low[2]) / FRONTAL_SAMPLES as f64;
    let thinnest = 0.0;
    let along = ((high[0] - low[0]) / (0.5 * h)).ceil() as usize;
    let mut hits = 0usize;
    let ny = ((high[1] - low[1]) / h).ceil() as usize;
    let nz = ((high[2] - low[2]) / h).ceil() as usize;
    for j in 0..ny {
        for k in 0..nz {
            let (y, z) = (low[1] + (j as f64 + 0.5) * h, low[2] + (k as f64 + 0.5) * h);
            if (0..=along).any(|i| {
                let x = low[0] + (high[0] - low[0]) * i as f64 / along as f64;
                body.distance([x, y, z], thinnest) <= 0.0
            }) {
                hits += 1;
            }
        }
    }
    hits as f64 * h * h / (body.per_size() * body.per_size())
}

#[cfg(test)]
#[path = "../../tst/fluid/gas_bodies_tests.rs"]
mod tests;
