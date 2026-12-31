//! The air of a turning planet in two layers: winds, jet streams and storms that form by themselves.
//!
//! # The equations
//!
//! Two layers of equal mass on a sphere, each stirred only by its own winds, which blow along the
//! lines of a stream function `ψ` (the quasi-geostrophic equations; C. Herbert,
//! arXiv:1310.2280, Eqs. 2–3). What each parcel of air keeps is its potential vorticity:
//!
//! ```text
//! q₁ = ∇²ψ₁ − (ψ₁ − ψ₂)/R² + f        above
//! q₂ = ∇²ψ₂ + (ψ₁ − ψ₂)/R² + f        below
//! ∂qᵢ/∂t + J(ψᵢ, qᵢ) = sources
//! ```
//!
//! with `f` twice the planet's turn times the sine of the latitude. `ψ₁ − ψ₂` is the temperature of
//! the air between them: warm where it is large in the north, where it is small in the south. The
//! sources are those of Marshall & Molteni's model as Lucarini & Gritsun give them
//! (arXiv:1902.08464, Eqs. 1–3 and Table 1): sunlight draws the temperature back to a tropics
//! warmer than the poles, the ground drags on the lower layer, and eddies too small for the grid
//! wear away. Theirs has three layers and is held to measured winds by a fitted force; this has two,
//! no mountains and no seas, and its only force is the temperature it is drawn to.
//!
//! # What comes of it
//!
//! A slope of temperature is a store of energy, and where it is steep enough the smallest
//! disturbance grows on it into travelling highs and lows (baroclinic instability). They carry heat
//! poleward and drive the westerlies at the ground, with easterlies either side. None of that is put
//! in; [`Atmosphere::new`] puts in only a faint random disturbance.
//!
//! # What it cannot show
//!
//! The equations hold where the planet's turn rules the wind, which it does not near the equator:
//! no monsoon, no trade-wind convergence, no hurricane. No moisture either; clouds are made of its
//! rising air by a rule of their own ([`clouds`](crate::fluid::clouds)).

use crate::fluid::constants::{
    AIR_DEFORMATION_RADIUS_M, AIR_DRAG_S, AIR_EQUATOR_LATITUDE_DEG, AIR_FILTER_POWER, AIR_FILTER_S,
    AIR_HEATING_S, AIR_HEATING_SHEAR_M_S, AIR_LAYER_PA, AIR_START_SHARE, AIR_STIR_M_S,
};
use crate::fluid::sphere::{Complex, Harmonics, Part, Sphere};

/// The planet and the air's coefficients, in SI.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirSetup {
    /// The planet's radius.
    pub radius_m: f64,
    /// Its turn against the stars.
    pub turn_rad_s: f64,
    /// `R`: across how far the two layers feel each other.
    pub deformation_radius_m: f64,
    /// How long sunlight takes to bring the temperature back; infinite for none.
    pub heating_s: f64,
    /// How much faster the upper wind would be than the lower where it is fastest, were sunlight
    /// alone at work.
    pub heating_shear_m_s: f64,
    /// How long the ground takes to stop the lower layer; infinite for none.
    pub drag_s: f64,
    /// How long the smallest eddies kept last; infinite for no wear.
    pub filter_s: f64,
}

impl AirSetup {
    /// A planet of this radius and turn with the Earth's air.
    pub fn earthlike(radius_m: f64, turn_rad_s: f64) -> Self {
        Self {
            radius_m,
            turn_rad_s,
            deformation_radius_m: AIR_DEFORMATION_RADIUS_M,
            heating_s: AIR_HEATING_S,
            heating_shear_m_s: AIR_HEATING_SHEAR_M_S,
            drag_s: AIR_DRAG_S,
            filter_s: AIR_FILTER_S,
        }
    }

    /// The same with nothing that drives or slows it.
    pub fn free(self) -> Self {
        Self {
            heating_s: f64::INFINITY,
            drag_s: f64::INFINITY,
            filter_s: f64::INFINITY,
            ..self
        }
    }
}

/// The wind on the grid, eastward and northward, in m/s.
#[derive(Clone, Debug, PartialEq)]
pub struct Wind {
    /// Eastward.
    pub east: Vec<f64>,
    /// Northward.
    pub north: Vec<f64>,
}

/// Two layers of air.
#[derive(Clone, Debug)]
pub struct Atmosphere {
    /// What it was built from.
    pub setup: AirSetup,
    /// Its transform and grid.
    pub sphere: Sphere,
    /// The stream functions, above and below, in m²/s.
    pub streams: [Harmonics; 2],
    /// The time since it was built.
    pub elapsed_s: f64,
    /// `ψ₁ − ψ₂` as sunlight would have it.
    sunlit: Harmonics,
    /// `−n(n+1)/a²` of each harmonic.
    laplacians: Vec<f64>,
    /// How fast each harmonic wears away, per second.
    wear: Vec<f64>,
}

impl Atmosphere {
    /// Air with part of sunlight's slope of temperature and a faint random stir, from `random` (each
    /// value in `0..1`).
    pub fn new(setup: AirSetup, sphere: Sphere, mut random: impl FnMut() -> f64) -> Self {
        let a = setup.radius_m;
        let laplacians: Vec<f64> = sphere
            .orders()
            .map(|(_, n)| -((n * (n + 1)) as f64) / (a * a))
            .collect();
        let steepest = laplacians.iter().fold(0.0, |most: f64, l| most.max(-l));
        let wear = laplacians
            .iter()
            .map(|l| (-l / steepest).powi(AIR_FILTER_POWER) / setup.filter_s)
            .collect();
        // The wind that goes with sunlight's temperatures is `U μ² (1 − μ²)^(5/2)` over its most,
        // with μ the sine of the latitude: none at the equator and the poles, and most at 32°. As
        // u = −(√(1 − μ²)/a) dψ/dμ, ψ is a polynomial, so its harmonics hold it exactly.
        let most = 2.0 / 7.0 * (5.0f64 / 7.0).powf(2.5);
        let sunlit: Vec<f64> = sphere
            .sines
            .iter()
            .flat_map(|&mu| {
                let integral = mu.powi(3) / 3.0 - 0.4 * mu.powi(5) + mu.powi(7) / 7.0;
                let stream = -a * setup.heating_shear_m_s * integral / most;
                std::iter::repeat_n(stream, sphere.longitudes)
            })
            .collect();
        let sunlit = sphere.harmonics(&sunlit);
        // The same speed at every size of eddy up to the eighth, and nothing smaller.
        // ALGORITHM CONSTANT: only where the storms start from; they forget it.
        const STIRRED: usize = 8;
        let mut stir = || -> Harmonics {
            sphere
                .orders()
                .map(|(m, n)| match (1..=STIRRED).contains(&n) && m > 0 {
                    true => Complex::new(random() - 0.5, random() - 0.5)
                        .times(AIR_STIR_M_S * a / n as f64),
                    false => Complex::default(),
                })
                .collect()
        };
        // It begins with much of sunlight's slope of temperature, which soon breaks up into storms.
        let mut streams = [stir(), stir()];
        for (k, warmth) in sunlit.iter().enumerate() {
            streams[0][k] = streams[0][k].plus(warmth.times(0.5 * AIR_START_SHARE));
            streams[1][k] = streams[1][k].plus(warmth.times(-0.5 * AIR_START_SHARE));
        }
        Self {
            setup,
            streams,
            elapsed_s: 0.0,
            sunlit,
            laplacians,
            wear,
            sphere,
        }
    }

    /// `1/R²`.
    fn coupling(&self) -> f64 {
        self.setup.deformation_radius_m.powi(-2)
    }

    /// Each layer's potential vorticity without the planet's own.
    fn vorticities(&self, streams: &[Harmonics; 2]) -> [Harmonics; 2] {
        let link = self.coupling();
        let of = |mine: &Harmonics, other: &Harmonics| {
            mine.iter()
                .zip(other)
                .zip(&self.laplacians)
                .map(|((a, b), l)| a.times(l - link).plus(b.times(link)))
                .collect()
        };
        [of(&streams[0], &streams[1]), of(&streams[1], &streams[0])]
    }

    /// The stream functions of the given potential vorticities: that of their sum and that of their
    /// difference are each a division.
    fn streams_of(&self, vorticities: &[Harmonics; 2]) -> [Harmonics; 2] {
        let link = self.coupling();
        let mut out = [Vec::new(), Vec::new()];
        for ((q1, q2), l) in vorticities[0]
            .iter()
            .zip(&vorticities[1])
            .zip(&self.laplacians)
        {
            let sum = match *l == 0.0 {
                true => Complex::default(),
                false => q1.plus(*q2).times(0.5 / l),
            };
            let difference = q1.plus(q2.times(-1.0)).times(0.5 / (l - 2.0 * link));
            out[0].push(sum.plus(difference));
            out[1].push(sum.plus(difference.times(-1.0)));
        }
        out
    }

    /// `J(ψ, q)` on the grid: how fast the wind of `stream` brings in `carried`, with `spin` added
    /// to its slope northward, `d/dμ`.
    fn carried(&self, stream: &[Complex], carried: &[Complex], spin: f64) -> Vec<f64> {
        let grid = &self.sphere;
        let stream_east = grid.field(stream, Part::East);
        let stream_north = grid.field(stream, Part::North);
        let east = grid.field(carried, Part::East);
        let mut out = grid.field(carried, Part::North);
        let a2 = self.setup.radius_m.powi(2);
        for (j, row) in out.chunks_mut(grid.longitudes).enumerate() {
            let cosine2 = 1.0 - grid.sines[j] * grid.sines[j];
            for (i, value) in row.iter_mut().enumerate() {
                let k = j * grid.longitudes + i;
                *value = (stream_east[k] * (*value + spin * cosine2) - stream_north[k] * east[k])
                    / (a2 * cosine2);
            }
        }
        out
    }

    /// How fast each layer's potential vorticity changes.
    fn tendencies(&self, streams: &[Harmonics; 2]) -> [Harmonics; 2] {
        let vorticities = self.vorticities(streams);
        let spin = 2.0 * self.setup.turn_rad_s;
        let warming = self.coupling() / self.setup.heating_s;
        let change = |layer: usize| -> Harmonics {
            let brought =
                self.sphere
                    .harmonics(&self.carried(&streams[layer], &vorticities[layer], spin));
            let sign = [1.0, -1.0][layer];
            let drag = [0.0, 1.0 / self.setup.drag_s][layer];
            (0..self.sphere.count())
                .map(|k| {
                    let excess = streams[0][k]
                        .plus(streams[1][k].times(-1.0))
                        .plus(self.sunlit[k].times(-1.0));
                    brought[k]
                        .times(-1.0)
                        .plus(excess.times(sign * warming))
                        .plus(streams[layer][k].times(-drag * self.laplacians[k]))
                        .plus(vorticities[layer][k].times(-self.wear[k]))
                })
                .collect()
        };
        [change(0), change(1)]
    }

    /// Step on by `step_s`, by the classical fourth-order Runge–Kutta rule.
    pub fn step(&mut self, step_s: f64) {
        let start = self.vorticities(&self.streams);
        let mut sum = start.clone();
        let mut streams = self.streams.clone();
        for (share, next) in [(1.0, 0.5), (2.0, 0.5), (2.0, 1.0), (1.0, 0.0)] {
            let change = self.tendencies(&streams);
            let mut there = start.clone();
            for layer in 0..2 {
                for (k, c) in change[layer].iter().enumerate() {
                    sum[layer][k] = sum[layer][k].plus(c.times(step_s * share / 6.0));
                    there[layer][k] = there[layer][k].plus(c.times(step_s * next));
                }
            }
            if next > 0.0 {
                streams = self.streams_of(&there);
            }
        }
        self.streams = self.streams_of(&sum);
        self.elapsed_s += step_s;
    }

    /// The wind of a stream function.
    fn wind_of(&self, stream: &[Complex]) -> Wind {
        let grid = &self.sphere;
        let mut east = grid.field(stream, Part::North);
        let mut north = grid.field(stream, Part::East);
        for (j, sine) in grid.sines.iter().enumerate() {
            let over = 1.0 / (self.setup.radius_m * (1.0 - sine * sine).sqrt());
            for k in j * grid.longitudes..(j + 1) * grid.longitudes {
                east[k] *= -over;
                north[k] *= over;
            }
        }
        Wind { east, north }
    }

    /// One layer's wind: `0` above, `1` below.
    pub fn wind(&self, layer: usize) -> Wind {
        self.wind_of(&self.streams[layer])
    }

    /// How fast the air half way up rises, in pascals a second of the pressure it leaves behind.
    ///
    /// Air that rises cools. What cools the middle beyond what the wind brings and sunlight gives
    /// back is therefore rising: with `T = ψ₁ − ψ₂`, the upper layer keeps `q₁` only if it spreads
    /// at the rate `−(∂T/∂t + J(ψ, T) + (T − T₀)/τ) / (R² f)`, and what spreads has come from below.
    /// Near the equator `f` goes to nothing and the equations with it, so there it is held to the
    /// size it has at [`AIR_EQUATOR_LATITUDE_DEG`].
    pub fn rising_pa_s(&self) -> Vec<f64> {
        let grid = &self.sphere;
        let change = self.streams_of(&self.tendencies(&self.streams));
        let [above, below] = &self.streams;
        // J((ψ₁ + ψ₂)/2, ψ₁ − ψ₂) = J(ψ₂, ψ₁).
        let mut out = self.carried(below, above, 0.0);
        let rest: Harmonics = (0..grid.count())
            .map(|k| {
                let warmth = above[k].plus(below[k].times(-1.0));
                let excess = warmth.plus(self.sunlit[k].times(-1.0));
                change[0][k]
                    .plus(change[1][k].times(-1.0))
                    .plus(excess.times(1.0 / self.setup.heating_s))
            })
            .collect();
        let rest = grid.field(&rest, Part::Value);
        let least = AIR_EQUATOR_LATITUDE_DEG.to_radians().sin();
        for (j, &sine) in grid.sines.iter().enumerate() {
            let over = sine / (sine * sine).max(least * least) / (2.0 * self.setup.turn_rad_s);
            for k in j * grid.longitudes..(j + 1) * grid.longitudes {
                out[k] = -(out[k] + rest[k]) * self.coupling() * over * AIR_LAYER_PA;
            }
        }
        out
    }

    /// The energy of the winds and of the temperature's slope, over the sphere's mean, in m²/s².
    pub fn energy(&self) -> f64 {
        self.halved_sum(|k| {
            let [a, b] = [self.streams[0][k], self.streams[1][k]];
            -self.laplacians[k] * (a.squared() + b.squared())
                + self.coupling() * a.plus(b.times(-1.0)).squared()
        })
    }

    /// The mean square of each layer's potential vorticity without the planet's own, halved, in s⁻².
    pub fn enstrophy(&self) -> f64 {
        let [a, b] = self.vorticities(&self.streams);
        self.halved_sum(|k| a[k].squared() + b[k].squared())
    }

    /// Half the sphere's mean of a sum of squares, from its harmonics.
    fn halved_sum(&self, of: impl Fn(usize) -> f64) -> f64 {
        self.sphere
            .orders()
            .enumerate()
            .map(|(k, (m, _))| if m == 0 { 0.25 } else { 0.5 } * of(k))
            .sum()
    }
}

#[cfg(test)]
#[path = "../../tst/fluid/atmosphere_tests.rs"]
mod tests;
