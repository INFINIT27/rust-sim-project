//! A traversable wormhole: two regions of flat space joined by a throat, and the paths of light
//! through it.
//!
//! # The geometry
//!
//! ```text
//! ds² = −c²dt² + dℓ² + r(ℓ)² (dθ² + sin²θ dφ²)
//! ```
//!
//! `ℓ` is the proper distance along the wormhole: positive on one side, negative on the other, zero
//! in the middle. `r(ℓ)` is the radius of the sphere at `ℓ` (its circumference over `2π`). It never
//! falls below the throat's radius `ρ`, so there is no centre, no horizon and no singularity. Two
//! shapes are here ([`WormholeShape`]):
//!
//! - **Dneg**, three parameters: a cylinder of radius `ρ` from `−a` to `a`, and mouths that flare
//!   out over a length set by `ℳ`:
//!   `r = ρ + ℳ [x atan x − ½ ln(1 + x²)]`, `x = 2(|ℓ| − a)/(πℳ)`, and `r = ρ` for `|ℓ| < a`.
//!   James, von Tunzelmann, Franklin & Thorne (2015), "Visualizing Interstellar's Wormhole",
//!   American Journal of Physics 83(6), 486–499, doi:10.1119/1.4916949, arXiv:1502.03809, eqs. (5a–c)
//!   (volume and pages checked at Crossref). How sharply
//!   it flares is given as the lensing width `𝒲 = 1.42953… ℳ` (their eq. 7).
//! - **Ellis**, `r² = ρ² + ℓ²` (the same paper's eqs. 1–2, credited there to Ellis 1973). Light's
//!   whole bend through it has a closed form, which the tests hold the integrator to; it can be
//!   chosen in `experiment_9` (`form = "ellis"` in `config/wormhole.toml`).
//!
//! # Light, and anything coasting
//!
//! Space is curved but clocks all run alike (`g_tt = −1`), so there is no gravity: a body at rest
//! stays at rest. A path stays in the plane through the centre it starts in, and in that plane, with
//! the time (or, for a body, the distance) `s` along it (their eqs. A.7, in the plane):
//!
//! ```text
//! dℓ/ds = p      dα/ds = B/r²      dp/ds = B² r′/r³      p² + B²/r² = 1
//! ```
//!
//! `B`, the impact parameter, is conserved. Since `p² = 1 − B²/r²` and `r ≥ ρ`, a path crosses
//! exactly when `B < ρ`; otherwise it turns back where `r = B`. As `g_tt = −1`, light's path and the
//! straightest path of a moving body are the same curve.
//!
//! # What is not here
//!
//! What holds it open. The geometry needs matter of negative energy density, which the paper says
//! likely cannot be had in this amount; this module is kinematics in a given space.

/// The shape of a wormhole: how `r` depends on `ℓ`. Any unit of length, the same for all.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WormholeShape {
    /// `r² = ρ² + ℓ²`.
    Ellis {
        /// The throat's radius `ρ`.
        throat: f64,
    },
    /// A cylinder with flaring mouths.
    Dneg {
        /// The throat's radius `ρ`.
        throat: f64,
        /// Half the cylinder's length, `a`.
        half_length: f64,
        /// The length `ℳ` the mouths flare over.
        flare: f64,
    },
}

/// `𝒲/ℳ`: the lensing width of a Dneg wormhole, for a flare of `1`.
///
/// The radius gained between the throat, where the embedded surface is vertical, and where it has
/// turned to `45°` (`dr/dℓ = 1/√2`, so `atan x = π/(2√2)`): `x atan x − ½ ln(1 + x²)` there.
/// The paper's footnote 19 gives the same expression.
pub fn lensing_width_per_flare() -> f64 {
    let angle = std::f64::consts::PI / (2.0 * std::f64::consts::SQRT_2);
    angle * angle.tan() + angle.cos().ln()
}

impl WormholeShape {
    /// A Dneg wormhole by its lensing width `𝒲` instead of its flare.
    ///
    /// # Returns
    ///
    /// `None` unless the throat and the width are finite and positive and the half-length is finite
    /// and not negative.
    pub fn dneg(throat: f64, half_length: f64, lensing_width: f64) -> Option<Self> {
        let usable = |x: f64| x.is_finite() && x > 0.0;
        (usable(throat) && usable(lensing_width) && half_length.is_finite() && half_length >= 0.0)
            .then(|| Self::Dneg {
                throat,
                half_length,
                flare: lensing_width / lensing_width_per_flare(),
            })
    }

    /// The throat's radius `ρ`.
    pub fn throat(&self) -> f64 {
        match *self {
            Self::Ellis { throat } | Self::Dneg { throat, .. } => throat,
        }
    }

    /// Where the mouths are: `|ℓ| = a`, `0` for an Ellis wormhole.
    pub fn half_length(&self) -> f64 {
        match *self {
            Self::Ellis { .. } => 0.0,
            Self::Dneg { half_length, .. } => half_length,
        }
    }

    /// The radius `r(ℓ)`.
    pub fn radius(&self, l: f64) -> f64 {
        match *self {
            Self::Ellis { throat } => throat.hypot(l),
            Self::Dneg {
                throat,
                half_length,
                flare,
            } => {
                let outside = l.abs() - half_length;
                if outside <= 0.0 {
                    return throat;
                }
                let x = 2.0 * outside / (std::f64::consts::PI * flare);
                throat + flare * (x * x.atan() - 0.5 * (x * x).ln_1p())
            }
        }
    }

    /// `dr/dℓ`, from `−1` (far away on the negative side) to `1`.
    pub fn slope(&self, l: f64) -> f64 {
        match *self {
            Self::Ellis { throat } => l / throat.hypot(l),
            Self::Dneg {
                half_length, flare, ..
            } => {
                let outside = l.abs() - half_length;
                if outside <= 0.0 {
                    return 0.0;
                }
                let x = 2.0 * outside / (std::f64::consts::PI * flare);
                l.signum() * std::f64::consts::FRAC_2_PI * x.atan()
            }
        }
    }

    /// The `|ℓ|` at which the radius is `radius`: the inverse of [`radius`](Self::radius) outside
    /// the mouths. A radius at or below the throat's gives the mouth itself.
    pub fn distance_at_radius(&self, radius: f64) -> f64 {
        let mouth = self.half_length();
        if radius <= self.throat() {
            return mouth;
        }
        // Double until it is bracketed, then bisect.
        let mut low = mouth;
        let mut high = mouth + radius;
        while self.radius(high) < radius {
            low = high;
            high *= 2.0;
        }
        for _ in 0..200 {
            let middle = 0.5 * (low + high);
            if middle <= low || middle >= high {
                break;
            }
            if self.radius(middle) < radius {
                low = middle;
            } else {
                high = middle;
            }
        }
        0.5 * (low + high)
    }

    /// The height `z(ℓ)` of the equatorial plane drawn as a surface in flat space, from the middle
    /// (the paper's eq. 6): `∫₀^ℓ √(1 − r′²) dℓ′`, by Simpson's rule over `intervals` (made even).
    pub fn embedding_height(&self, l: f64, intervals: usize) -> f64 {
        let n = (intervals.max(2) + 1) & !1;
        let h = l / n as f64;
        let f = |x: f64| (1.0 - self.slope(x).powi(2)).max(0.0).sqrt();
        let inner: f64 = (1..n)
            .map(|i| f(i as f64 * h) * if i % 2 == 1 { 4.0 } else { 2.0 })
            .sum();
        (f(0.0) + inner + f(l)) * h / 3.0
    }

    /// The length over which the geometry changes near `ℓ`, which sets how long a step may be.
    pub fn scale(&self, l: f64) -> f64 {
        match *self {
            Self::Ellis { throat } => throat.hypot(l),
            Self::Dneg {
                half_length, flare, ..
            } => flare.hypot((l.abs() - half_length).max(0.0)),
        }
    }
}

/// A point on a path through a wormhole, in the path's own plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WormholePath {
    /// Position `ℓ` along the wormhole.
    pub l: f64,
    /// Angle `α` round the centre since the path's start.
    pub angle: f64,
    /// `dℓ/ds`, from `−1` to `1`.
    pub p: f64,
}

impl WormholePath {
    /// A path starting at `l`, heading at `heading` radians from `+ℓ` (so `0` goes straight up `ℓ`
    /// and `π/2` goes round), and its impact parameter `B`.
    pub fn start(shape: &WormholeShape, l: f64, heading: f64) -> (Self, f64) {
        (
            Self {
                l,
                angle: 0.0,
                p: heading.cos(),
            },
            shape.radius(l) * heading.sin(),
        )
    }

    /// How far `p² + B²/r²` is from `1`.
    pub fn error(&self, shape: &WormholeShape, impact: f64) -> f64 {
        let across = impact / shape.radius(self.l);
        (self.p * self.p + across * across - 1.0).abs()
    }

    /// The heading from `+ℓ`, in `(−π, π]`.
    pub fn heading(&self, shape: &WormholeShape, impact: f64) -> f64 {
        (impact / shape.radius(self.l)).atan2(self.p)
    }

    /// The direction of travel in the plane as if the space were flat and `ℓ` pointed away from the
    /// centre: the angle `α` plus the [`heading`](Self::heading).
    pub fn direction(&self, shape: &WormholeShape, impact: f64) -> f64 {
        self.angle + self.heading(shape, impact)
    }

    /// The path a distance `h` further on: one fourth-order Runge–Kutta step.
    pub fn step(&self, shape: &WormholeShape, impact: f64, h: f64) -> Self {
        let rates = |l: f64, p: f64| {
            let r = shape.radius(l);
            let across = impact / (r * r);
            (p, across, impact * across * shape.slope(l) / r)
        };
        let k1 = rates(self.l, self.p);
        let k2 = rates(self.l + 0.5 * h * k1.0, self.p + 0.5 * h * k1.2);
        let k3 = rates(self.l + 0.5 * h * k2.0, self.p + 0.5 * h * k2.2);
        let k4 = rates(self.l + h * k3.0, self.p + h * k3.2);
        let sum = |a: f64, b: f64, c: f64, d: f64| h / 6.0 * (a + 2.0 * b + 2.0 * c + d);
        Self {
            l: self.l + sum(k1.0, k2.0, k3.0, k4.0),
            angle: self.angle + sum(k1.1, k2.1, k3.1, k4.1),
            p: self.p + sum(k1.2, k2.2, k3.2, k4.2),
        }
    }

    /// The path a distance `distance` further on, in steps of at most `fraction` of the local
    /// [`scale`](WormholeShape::scale) of the geometry.
    pub fn advance(
        mut self,
        shape: &WormholeShape,
        impact: f64,
        distance: f64,
        fraction: f64,
    ) -> Self {
        let mut left = distance;
        while left > 0.0 {
            let h = left.min(fraction * shape.scale(self.l));
            self = self.step(shape, impact, h);
            left -= h;
        }
        self
    }

    /// The path followed until it is heading away at `|ℓ| ≥ reach`, or `None` if that takes more
    /// than `max_steps` steps (`B` is as good as `ρ`, and it circles the throat).
    pub fn escape(
        mut self,
        shape: &WormholeShape,
        impact: f64,
        reach: f64,
        fraction: f64,
        max_steps: usize,
    ) -> Option<Self> {
        for _ in 0..max_steps {
            if self.l.abs() >= reach && self.l * self.p > 0.0 {
                return Some(self);
            }
            self = self.step(shape, impact, fraction * shape.scale(self.l));
        }
        None
    }

    /// The path followed until it has gone `angle` round the centre (`B > 0`, so `α` only grows),
    /// and how far that took; `None` if it would take more than `max_length`, or if it leaves for
    /// good first.
    ///
    /// It has left for good when heading out where `r′ = k ≥ ½`: from there `α` can grow by no more
    /// than `asin(B/r)/k`, which is what a cone of that slope allows, and `r′` only grows outwards.
    pub fn sweep(
        mut self,
        shape: &WormholeShape,
        impact: f64,
        angle: f64,
        fraction: f64,
        max_length: f64,
    ) -> Option<(Self, f64)> {
        let mut length = 0.0;
        while length < max_length {
            let slope = shape.slope(self.l) * self.l.signum();
            if self.l * self.p > 0.0 && slope >= 0.5 {
                let left = (impact / shape.radius(self.l)).min(1.0).asin() / slope;
                if self.angle + left < angle {
                    return None;
                }
            }
            let h = (fraction * shape.scale(self.l)).min(max_length - length);
            let next = self.step(shape, impact, h);
            if next.angle < angle {
                self = next;
                length += h;
                continue;
            }
            // Within this step: the part of it that ends at `angle`, by bisection, as `α` grows
            // along it.
            let (mut low, mut high) = (0.0, h);
            for _ in 0..100 {
                let middle = 0.5 * (low + high);
                if middle <= low || middle >= high {
                    break;
                }
                if self.step(shape, impact, middle).angle < angle {
                    low = middle;
                } else {
                    high = middle;
                }
            }
            return Some((self.step(shape, impact, high), length + high));
        }
        None
    }
}

/// A path between two places, as [`geodesic_between`] and [`shortest_between`] give it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geodesic {
    /// The heading at the start, from `+ℓ`: positive towards the place it goes round to, negative
    /// for the long way round.
    pub heading: f64,
    /// Its length.
    pub length: f64,
}

/// Where the path from `l_from` at `heading` (`0 < heading < π`) has got to when it has gone
/// `angle` round the centre, and how far that took.
fn swept(
    shape: &WormholeShape,
    l_from: f64,
    heading: f64,
    angle: f64,
    fraction: f64,
    max_length: f64,
) -> Option<(f64, f64)> {
    let (start, impact) = WormholePath::start(shape, l_from, heading);
    start
        .sweep(shape, impact, angle, fraction, max_length)
        .map(|(end, length)| (end.l, length))
}

/// The straightest path from `ℓ = l_from` to `ℓ = l_to` that goes `angle` round the centre
/// (`0 ≤ angle ≤ π`), found from `guess`, a heading in `(0, π)`; `None` if none is found no longer
/// than `max_length`.
///
/// The heading is solved for by bracketing from `guess` and then regula falsi (the Illinois
/// variant): the path from `guess` and those near it are followed until they have gone `angle`
/// round. For two places close together compared with the length the geometry changes over, the
/// guess of flat space is close and the path found is the shortest. [`shortest_between`] looks at
/// every heading.
pub fn geodesic_between(
    shape: &WormholeShape,
    l_from: f64,
    l_to: f64,
    angle: f64,
    guess: f64,
    fraction: f64,
    max_length: f64,
) -> Option<Geodesic> {
    if angle <= 0.0 {
        return radial(l_from, l_to, max_length);
    }
    from_guess(shape, l_from, l_to, angle, guess, fraction, max_length)
        .or_else(|| shortest_between(shape, l_from, l_to, angle, fraction, max_length))
}

/// [`geodesic_between`] without falling back on [`shortest_between`].
fn from_guess(
    shape: &WormholeShape,
    l_from: f64,
    l_to: f64,
    angle: f64,
    guess: f64,
    fraction: f64,
    max_length: f64,
) -> Option<Geodesic> {
    let edge = 1.0e-9;
    let miss = |heading: f64| {
        swept(shape, l_from, heading, angle, fraction, max_length).map(|(l, _)| l - l_to)
    };
    let guess = guess.clamp(edge, std::f64::consts::PI - edge);
    let first = miss(guess);
    // Out from the guess, both ways, in widening steps, until the miss changes sign.
    let mut bracket = None;
    // Near straight up or down `ℓ` a small turn of the heading moves the landing far, so the first
    // step is a small part of the way to either.
    let mut width = 0.05 * guess.min(std::f64::consts::PI - guess).min(0.2);
    'widen: while width < 4.0 {
        for heading in [guess + width, guess - width] {
            let heading = heading.clamp(edge, std::f64::consts::PI - edge);
            if let (Some(a), Some(b)) = (first, miss(heading)) {
                if a == 0.0 {
                    bracket = Some(((guess, a), (guess, a)));
                    break 'widen;
                }
                if a.signum() != b.signum() {
                    bracket = Some(((guess, a), (heading, b)));
                    break 'widen;
                }
            }
        }
        width *= 2.0;
    }
    let (low, high) = bracket?;
    refine(shape, l_from, l_to, angle, fraction, max_length, low, high)
}

/// The heading between `a` and `b`, whose misses differ in sign, at which the path lands at `l_to`.
#[allow(clippy::too_many_arguments)]
fn refine(
    shape: &WormholeShape,
    l_from: f64,
    l_to: f64,
    angle: f64,
    fraction: f64,
    max_length: f64,
    (mut a, mut fa): (f64, f64),
    (mut b, mut fb): (f64, f64),
) -> Option<Geodesic> {
    let tolerance = 1.0e-12 * shape.throat();
    let mut side = 0;
    for _ in 0..200 {
        let c = if fa == fb {
            0.5 * (a + b)
        } else {
            (a * fb - b * fa) / (fb - fa)
        };
        let (l, length) = swept(shape, l_from, c, angle, fraction, max_length)?;
        let fc = l - l_to;
        if fc.abs() <= tolerance || (b - a).abs() <= 1.0e-15 {
            return Some(Geodesic { heading: c, length });
        }
        if fc.signum() == fb.signum() {
            (b, fb) = (c, fc);
            if side == -1 {
                fa *= 0.5;
            }
            side = -1;
        } else {
            (a, fa) = (c, fc);
            if side == 1 {
                fb *= 0.5;
            }
            side = 1;
        }
    }
    None
}

/// Straight along `ℓ`, the one path between two places of one label.
fn radial(l_from: f64, l_to: f64, max_length: f64) -> Option<Geodesic> {
    let length = (l_to - l_from).abs();
    (length <= max_length).then_some(Geodesic {
        heading: if l_to >= l_from {
            0.0
        } else {
            std::f64::consts::PI
        },
        length,
    })
}

/// From `landed`, a heading and its miss, towards `gone`, a heading whose path leaves first: two
/// headings whose misses differ in sign, or `None` if there are none before the edge between them.
fn towards_edge(
    miss: &impl Fn(f64) -> Option<f64>,
    landed: (f64, f64),
    gone: f64,
) -> Option<((f64, f64), (f64, f64))> {
    let (mut inside, mut outside) = (landed, gone);
    for _ in 0..60 {
        let middle = 0.5 * (inside.0 + outside);
        match miss(middle) {
            Some(f) if f.signum() != inside.1.signum() => return Some((inside, (middle, f))),
            Some(f) => inside = (middle, f),
            None => outside = middle,
        }
    }
    None
}

/// How many headings [`shortest_between`] tries each way round.
const SCAN_HEADINGS: usize = 96; // ALGORITHM CONSTANT: a search's first pass

/// The shortest straightest path from `ℓ = l_from` to `ℓ = l_to` that goes `angle` round the
/// centre (`0 ≤ angle ≤ π`) or `2π − angle` the other way, no longer than `max_length`.
///
/// Every heading is tried, `SCAN_HEADINGS` (96) each way, closer together towards straight up and down
/// `ℓ` (as the nodes of Chebyshev polynomials are), and each change of sign of the miss refined;
/// and the path from the heading flat space would give, as [`geodesic_between`] finds it. A path
/// that winds round the throat more than once is not looked for: it is longer than the throat's
/// circumference. Nor is one that all but circles the throat (`B` within a hair of `ρ`, where the
/// landing changes faster than any scan resolves): with no tunnel and a sharp mouth, a path that
/// crosses from radius `r₁` to `r₂` without circling goes round by less than
/// `acos(B/r₁) + acos(B/r₂) − 2 acos(B/ρ)`, as in two flat spaces joined at the throat, so two places
/// on either side further round than that may find no path.
pub fn shortest_between(
    shape: &WormholeShape,
    l_from: f64,
    l_to: f64,
    angle: f64,
    fraction: f64,
    max_length: f64,
) -> Option<Geodesic> {
    if angle <= 0.0 {
        return radial(l_from, l_to, max_length);
    }
    let round = shape.radius(0.5 * (l_from + l_to)) * angle;
    let mut best = from_guess(
        shape,
        l_from,
        l_to,
        angle,
        round.atan2(l_to - l_from),
        fraction,
        max_length,
    );
    let tau = std::f64::consts::TAU;
    for (way, sweep) in [(1.0, angle), (-1.0, tau - angle)] {
        if sweep >= tau {
            continue;
        }
        let headings = (1..SCAN_HEADINGS)
            .map(|i| {
                let node = std::f64::consts::PI * i as f64 / SCAN_HEADINGS as f64;
                std::f64::consts::FRAC_PI_2 * (1.0 - node.cos())
            })
            .collect::<Vec<_>>();
        let misses = headings
            .iter()
            .map(|&heading| {
                swept(shape, l_from, heading, sweep, fraction, max_length).map(|(l, _)| l - l_to)
            })
            .collect::<Vec<_>>();
        let miss = |heading: f64| {
            swept(shape, l_from, heading, sweep, fraction, max_length).map(|(l, _)| l - l_to)
        };
        for i in 1..headings.len() {
            let (a, b) = (headings[i - 1], headings[i]);
            let ends = match (misses[i - 1], misses[i]) {
                (Some(fa), Some(fb)) if fa.signum() != fb.signum() || fa == 0.0 => {
                    ((a, fa), (b, fb))
                }
                // Next to headings whose paths leave first, the landing runs off to either end, so
                // a landing can hide between: towards the edge until the miss changes sign.
                (Some(fa), None) => match towards_edge(&miss, (a, fa), b) {
                    Some(found) => found,
                    None => continue,
                },
                (None, Some(fb)) => match towards_edge(&miss, (b, fb), a) {
                    Some(found) => found,
                    None => continue,
                },
                _ => continue,
            };
            let Some(found) = refine(
                shape, l_from, l_to, sweep, fraction, max_length, ends.0, ends.1,
            ) else {
                continue;
            };
            // A change of sign across a jump (a path that all but circles the throat lands on
            // either side) is not a landing.
            let landed = swept(shape, l_from, found.heading, sweep, fraction, max_length)
                .is_some_and(|(l, _)| (l - l_to).abs() <= 1.0e-9 * shape.scale(l_to));
            if landed && best.is_none_or(|b| found.length < b.length) {
                best = Some(Geodesic {
                    heading: way * found.heading,
                    length: found.length,
                });
            }
        }
    }
    best
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/relativity/wormhole_tests.rs"]
mod tests;
