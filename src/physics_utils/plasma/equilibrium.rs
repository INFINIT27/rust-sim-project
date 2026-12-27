//! The magnetic field that holds a tokamak's plasma, solved exactly.
//!
//! # What is solved
//!
//! In a plasma at rest the pressure pushing out is balanced by the field: `∇p = J × B`. In a ring that
//! is the same all the way round, this makes nested surfaces, each at one pressure, with the field
//! lines lying in them. They are the levels of the flux `Ψ(R, Z)`:
//!
//! ```text
//! B = (F/R) e_φ + (1/R) ∇Ψ × e_φ
//! Δ*Ψ = R ∂_R(∂_RΨ / R) + ∂_Z²Ψ = −μ₀R² dp/dΨ − ½ dF²/dΨ
//! ```
//!
//! the Grad–Shafranov equation: Pataki, Cerfon, Freidberg, Greengard & O'Neil, "A fast, high-order
//! solver for the Grad-Shafranov equation", arXiv:1210.2113, eqs. (1)–(2), read in ar5iv's HTML (their
//! `g` is `F`).
//!
//! # The exact solution
//!
//! Solov'ev's choice, `dp/dΨ` and `dF²/dΨ` constant, makes it linear. With `x = R/R₀`, `y = Z/R₀` and
//! `Ψ = −Ψ₀ψ`:
//!
//! ```text
//! ψ_xx − ψ_x/x + ψ_yy = (1 − A)x² + A
//! ψ = x⁴/8 + A(½x² ln x − x⁴/8) + Σ cᵢψᵢ
//! p = Ψ₀(1 − A)/(μ₀R₀⁴) Ψ          F² = R₀²B₀² + 2(Ψ₀A/R₀²) Ψ
//! ```
//!
//! `ψ₁…ψ₁₂` are polynomials (with logarithms) that solve the equation with nothing on the right. The
//! twelve `cᵢ` put the plasma's edge, `ψ = 0`, on the upper half of the D-shape
//! `x = 1 + ε cos(τ + α sin τ)`, `y = εκ sin τ`, `δ = sin α`: through its outermost, innermost and top
//! points, upright at the first two and level at the top, with its curvature at all three. At the bottom
//! the edge comes to a point instead, the **X-point**, where the field round the cross-section is nothing
//! (`ψ = ψ_x = ψ_y = 0`). This is the construction of Cerfon &
//! Freidberg (2010), "'One size fits all' analytic solutions to the Grad–Shafranov equation", Phys.
//! Plasmas 17, 032502, doi:10.1063/1.3328818. **That paper could not be opened.** The basis and the twelve
//! conditions were found in an open implementation of it
//! (<https://github.com/johnomotani/CerfonFreidbergGeometry>, `CerfonFreidberg.py`, read 2026-12-26), and the
//! tests check that each term solves the equation; the curvatures follow from the D-shape above by
//! differentiation. The X-point is put at the D-shape's own lowest point, `x = 1 − δε`, `y = −κε`, so the
//! plasma is as tall as its elongation says.
//!
//! # The divertor
//!
//! Past the X-point the edge goes on as two legs. A field line just outside the plasma winds round it
//! many times, and then follows a leg down to the wall ([`Equilibrium::open_line_m`]): what leaks out of the
//! plasma is led away from it before it touches anything.
//!
//! `Ψ₀` follows from the plasma's current, and `A`, which shares the current between holding the
//! pressure and holding the field, from its mean pressure ([`Equilibrium::with_mean_pressure`]).
//!
//! # Limits
//!
//! The pressure is linear in `Ψ`, and the current does not fall to nothing at the edge as a real plasma's
//! does. Outside the plasma there is no current in reality, but the formula for `Ψ` goes on as if there
//! were (the field along the ring does not: that is the coils' alone). So the field is exact inside
//! ([`Equilibrium::contains`]), and near the edge and down the legs it has the right form but not to be
//! relied on in figures.

use std::f64::consts::{PI, TAU};

use bevy::math::DVec3;

use super::constants::{
    EQUILIBRIUM_ANGLES, EQUILIBRIUM_BISECTIONS, EQUILIBRIUM_RADII, PRESSURE_TOLERANCE,
    VACUUM_PERMEABILITY,
};
use super::machine::Tokamak;

/// `c xᵃ yᵇ`, times `ln x` if `log`.
#[derive(Clone, Copy)]
struct Term {
    c: f64,
    a: i32,
    b: i32,
    log: bool,
}

const fn t(c: f64, a: i32, b: i32) -> Term {
    Term {
        c,
        a,
        b,
        log: false,
    }
}

const fn l(c: f64, a: i32, b: i32) -> Term {
    Term { c, a, b, log: true }
}

/// How many there are, and conditions to fix them.
const COUNT: usize = 12; // ALGORITHM CONSTANT: Cerfon & Freidberg's

/// The solutions with nothing on the right. The last five are odd in `y`: they make the bottom unlike the
/// top. Not tunable: other coefficients would not solve the
/// equation.
const HOMOGENEOUS: [&[Term]; COUNT] = [
    &[t(1.0, 0, 0)],
    &[t(1.0, 2, 0)],
    &[t(1.0, 0, 2), l(-1.0, 2, 0)],
    &[t(1.0, 4, 0), t(-4.0, 2, 2)],
    &[t(2.0, 0, 4), t(-9.0, 2, 2), l(3.0, 4, 0), l(-12.0, 2, 2)],
    &[t(1.0, 6, 0), t(-12.0, 4, 2), t(8.0, 2, 4)],
    &[
        t(8.0, 0, 6),
        t(-140.0, 2, 4),
        t(75.0, 4, 2),
        l(-15.0, 6, 0),
        l(180.0, 4, 2),
        l(-120.0, 2, 4),
    ],
    &[t(1.0, 0, 1)],
    &[t(1.0, 2, 1)],
    &[t(1.0, 0, 3), l(-3.0, 2, 1)],
    &[t(3.0, 4, 1), t(-4.0, 2, 3)],
    &[t(8.0, 0, 5), t(-45.0, 4, 1), l(-80.0, 2, 3), l(60.0, 4, 1)],
]; // ALGORITHM CONSTANT: Cerfon & Freidberg's basis

/// `ψ` and its derivatives at a point.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Jet {
    v: f64,
    x: f64,
    y: f64,
    xx: f64,
    yy: f64,
    xy: f64,
}

impl Jet {
    fn add(&mut self, scale: f64, other: Self) {
        self.v += scale * other.v;
        self.x += scale * other.x;
        self.y += scale * other.y;
        self.xx += scale * other.xx;
        self.yy += scale * other.yy;
        self.xy += scale * other.xy;
    }
}

fn jet(terms: &[Term], x: f64, y: f64) -> Jet {
    let ln = x.ln();
    let mut sum = Jet::default();
    for &Term { c, a, b, log } in terms {
        let (af, bf) = (f64::from(a), f64::from(b));
        // xᵃ (or xᵃ ln x) and its first two derivatives.
        let (g, gx, gxx) = if log {
            (
                x.powi(a) * ln,
                x.powi(a - 1) * (af * ln + 1.0),
                x.powi(a - 2) * (af * (af - 1.0) * ln + 2.0 * af - 1.0),
            )
        } else {
            (
                x.powi(a),
                af * x.powi(a - 1),
                af * (af - 1.0) * x.powi(a - 2),
            )
        };
        let h = y.powi(b);
        let hy = if b > 0 { bf * y.powi(b - 1) } else { 0.0 };
        let hyy = if b > 1 {
            bf * (bf - 1.0) * y.powi(b - 2)
        } else {
            0.0
        };
        sum.add(
            c,
            Jet {
                v: g * h,
                x: gx * h,
                y: g * hy,
                xx: gxx * h,
                yy: g * hyy,
                xy: gx * hy,
            },
        );
    }
    sum
}

/// Solve `matrix · c = right` by elimination with row exchanges.
fn solve(mut matrix: [[f64; COUNT]; COUNT], mut right: [f64; COUNT]) -> Option<[f64; COUNT]> {
    for i in 0..COUNT {
        let pivot =
            (i..COUNT).max_by(|&p, &q| matrix[p][i].abs().total_cmp(&matrix[q][i].abs()))?;
        if matrix[pivot][i].abs() < f64::MIN_POSITIVE {
            return None;
        }
        matrix.swap(i, pivot);
        right.swap(i, pivot);
        let row = matrix[i];
        for j in i + 1..COUNT {
            let factor = matrix[j][i] / row[i];
            for (value, above) in matrix[j].iter_mut().zip(row) {
                *value -= factor * above;
            }
            right[j] -= factor * right[i];
        }
    }
    let mut c = [0.0; COUNT];
    for i in (0..COUNT).rev() {
        let known: f64 = (i + 1..COUNT).map(|j| matrix[i][j] * c[j]).sum();
        c[i] = (right[i] - known) / matrix[i][i];
    }
    c.iter().all(|v| v.is_finite()).then_some(c)
}

/// A tokamak's magnetic field and pressure in balance. See the module docs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Equilibrium {
    machine: Tokamak,
    /// `A`.
    split: f64,
    c: [f64; COUNT],
    /// `Ψ₀`, in Wb per radian.
    scale: f64,
    /// The magnetic axis, `(R, Z)/R₀`.
    axis: (f64, f64),
    /// `ψ` there.
    depth: f64,
    volume_m3: f64,
    mean_pressure_pa: f64,
}

impl Equilibrium {
    /// The balance for `machine` with `A = split`: `1` for no pressure at all, less for more.
    ///
    /// # Returns
    ///
    /// `None` if the machine is not valid, or no nested surfaces fill its shape.
    pub fn new(machine: Tokamak, split: f64) -> Option<Self> {
        if !machine.is_valid() || !split.is_finite() || split > 1.0 {
            return None;
        }
        let mut this = Self {
            machine,
            split,
            c: [0.0; COUNT],
            scale: 1.0,
            axis: (1.0, 0.0),
            depth: 0.0,
            volume_m3: 0.0,
            mean_pressure_pa: 0.0,
        };
        this.c = this.fit_shape()?;
        (this.axis, this.depth) = this.find_axis()?;

        // ∫dA, ∫x dA, ∫((1−A)x + A/x) dA and ∫ψ x dA over the cross-section, in R₀.
        let mut volume = 0.0;
        let mut current = 0.0;
        let mut flux = 0.0;
        for i in 0..EQUILIBRIUM_ANGLES {
            let angle = TAU * i as f64 / EQUILIBRIUM_ANGLES as f64;
            let edge = this.surface_radius(0.0, angle)?;
            let step = edge / EQUILIBRIUM_RADII as f64;
            for j in 0..=EQUILIBRIUM_RADII {
                let r = step * j as f64;
                let simpson = match j {
                    0 | EQUILIBRIUM_RADII => 1.0,
                    j if j % 2 == 1 => 4.0,
                    _ => 2.0,
                };
                let area = simpson * step / 3.0 * r * TAU / EQUILIBRIUM_ANGLES as f64;
                let x = this.axis.0 + r * angle.cos();
                volume += area * x;
                current += area * ((1.0 - split) * x + split / x);
                flux += area * x * this.psi(x, this.axis.1 + r * angle.sin()).v;
            }
        }
        let r0 = machine.major_radius_m;
        // μ₀I_p = (Ψ₀/R₀) ∫((1−A)x + A/x) dA, as −Δ*Ψ = μ₀RJ_φ.
        this.scale = VACUUM_PERMEABILITY * machine.current_a * r0 / current;
        this.volume_m3 = TAU * r0.powi(3) * volume;
        this.mean_pressure_pa = this.pressure_slope() * -this.scale * flux / volume;
        let sound = this.scale > 0.0 && this.poloidal_current_squared(this.axis_flux()) > 0.0;
        (sound && this.scale.is_finite()).then_some(this)
    }

    /// The balance for `machine` with a plasma of mean pressure `pressure_pa`: `A` found by false position.
    ///
    /// # Returns
    ///
    /// `None` if there is none: the pressure is negative, or more than the current can hold.
    pub fn with_mean_pressure(machine: Tokamak, pressure_pa: f64) -> Option<Self> {
        if !pressure_pa.is_finite() || pressure_pa < 0.0 {
            return None;
        }
        // Step A down until the pressure is reached, then close in by false position (Illinois).
        let short = |split| Some(Self::new(machine, split)?.mean_pressure_pa - pressure_pa);
        let (mut high, mut low) = (1.0, 1.0);
        let mut above = short(high)?;
        let mut below = above;
        let mut reach = 0.5;
        while below < 0.0 {
            (high, above) = (low, below);
            low -= reach;
            below = short(low)?;
            reach *= 2.0;
        }
        let mut last_low = None;
        for _ in 0..EQUILIBRIUM_BISECTIONS {
            if below <= PRESSURE_TOLERANCE * pressure_pa {
                break;
            }
            let middle = (low * above - high * below) / (above - below);
            let off = short(middle)?;
            let is_low = off >= 0.0;
            let again = last_low == Some(is_low);
            if is_low {
                (low, below) = (middle, off);
                if again {
                    above *= 0.5;
                }
            } else {
                (high, above) = (middle, off);
                if again {
                    below *= 0.5;
                }
            }
            last_low = Some(is_low);
            if off.abs() <= PRESSURE_TOLERANCE * pressure_pa {
                return Self::new(machine, middle);
            }
        }
        Self::new(machine, low)
    }

    /// `ψ` with the coefficients found so far.
    fn psi(&self, x: f64, y: f64) -> Jet {
        let mut sum = self.particular(x, y);
        for (c, terms) in self.c.iter().zip(HOMOGENEOUS) {
            sum.add(*c, jet(terms, x, y));
        }
        sum
    }

    /// The part of `ψ` that makes the right-hand side.
    fn particular(&self, x: f64, y: f64) -> Jet {
        jet(
            &[t((1.0 - self.split) / 8.0, 4, 0), l(0.5 * self.split, 2, 0)],
            x,
            y,
        )
    }

    /// The X-point, `(R, Z)/R₀`.
    fn null(&self) -> (f64, f64) {
        let e = self.machine.inverse_aspect_ratio();
        let (k, d) = (self.machine.elongation, self.machine.triangularity);
        (1.0 - d * e, -k * e)
    }

    /// The twelve conditions at the edge: see the module docs.
    fn fit_shape(&self) -> Option<[f64; COUNT]> {
        let e = self.machine.inverse_aspect_ratio();
        let (k, d) = (self.machine.elongation, self.machine.triangularity);
        let alpha = d.asin();
        // The D-shape's curvature where it meets each axis: x″(y) outside and inside, y″(x) on top.
        let outer = -(1.0 + alpha).powi(2) / (e * k * k);
        let inner = (1.0 - alpha).powi(2) / (e * k * k);
        let top = -k / (e * (1.0 - d * d));
        let conditions = |f: &dyn Fn(f64, f64) -> Jet| {
            let (o, i, u) = (f(1.0 + e, 0.0), f(1.0 - e, 0.0), f(1.0 - d * e, k * e));
            let null = self.null();
            let n = f(null.0, null.1);
            [
                o.v,
                i.v,
                u.v,
                u.x,
                o.yy + outer * o.x,
                i.yy + inner * i.x,
                u.xx + top * u.y,
                o.y,
                i.y,
                n.v,
                n.x,
                n.y,
            ]
        };
        let mut matrix = [[0.0; COUNT]; COUNT];
        for (j, terms) in HOMOGENEOUS.iter().enumerate() {
            for (row, value) in matrix.iter_mut().zip(conditions(&|x, y| jet(terms, x, y))) {
                row[j] = value;
            }
        }
        solve(
            matrix,
            conditions(&|x, y| self.particular(x, y)).map(|v| -v),
        )
    }

    /// Where `ψ` is least: the magnetic axis, and `ψ` there.
    fn find_axis(&self) -> Option<((f64, f64), f64)> {
        let e = self.machine.inverse_aspect_ratio();
        // The least on the midplane first, by halving; then Newton's steps to where both slopes are nothing.
        let (mut low, mut high) = (1.0 - e, 1.0 + e);
        if self.psi(low, 0.0).x >= 0.0 || self.psi(high, 0.0).x <= 0.0 {
            return None;
        }
        for _ in 0..EQUILIBRIUM_BISECTIONS {
            let middle = 0.5 * (low + high);
            if self.psi(middle, 0.0).x < 0.0 {
                low = middle;
            } else {
                high = middle;
            }
        }
        let (mut x, mut y) = (0.5 * (low + high), 0.0);
        for _ in 0..EQUILIBRIUM_BISECTIONS {
            let j = self.psi(x, y);
            let curved = j.xx * j.yy - j.xy * j.xy;
            let step = (
                (j.xy * j.y - j.yy * j.x) / curved,
                (j.xy * j.x - j.xx * j.y) / curved,
            );
            (x, y) = (x + step.0, y + step.1);
            if (x - 1.0).abs() >= e || y.abs() >= e * self.machine.elongation {
                return None;
            }
            if step.0.hypot(step.1) < 1.0e-14 {
                break;
            }
        }
        let j = self.psi(x, y);
        let least = j.v < 0.0 && j.xx > 0.0 && j.xx * j.yy > j.xy * j.xy;
        least.then_some(((x, y), j.v))
    }

    /// How far from the axis, in `R₀`, the surface `ψ = level` is along `angle`.
    fn surface_radius(&self, level: f64, angle: f64) -> Option<f64> {
        let (sin, cos) = angle.sin_cos();
        let at = |r: f64| {
            let (x, y) = (self.axis.0 + r * cos, self.axis.1 + r * sin);
            self.psi(x, y).v - level
        };
        // Walk out to the first crossing: past the edge ψ may turn back.
        let e = self.machine.inverse_aspect_ratio();
        let reach = 2.2 * e * self.machine.elongation.max(1.0);
        let stride = reach / EQUILIBRIUM_ANGLES as f64;
        // Through the X-point ψ passes from the plasma to between the legs without leaving zero: a way out
        // that has crossed nothing at the X-point's height ends there.
        let floor = if sin < 0.0 {
            (self.null().1 - self.axis.1) / sin
        } else {
            f64::INFINITY
        };
        let mut high = stride;
        while at(high) < 0.0 {
            if high >= floor {
                return Some(floor);
            }
            high = (high + stride).min(floor);
            if high > reach || self.axis.0 + high * cos <= 0.0 {
                return None;
            }
        }
        let mut low = (high - stride).max(0.0);
        for _ in 0..EQUILIBRIUM_BISECTIONS {
            let middle = 0.5 * (low + high);
            if at(middle) < 0.0 {
                low = middle;
            } else {
                high = middle;
            }
        }
        Some(0.5 * (low + high))
    }

    /// `dp/dΨ`.
    fn pressure_slope(&self) -> f64 {
        self.scale * (1.0 - self.split)
            / (VACUUM_PERMEABILITY * self.machine.major_radius_m.powi(4))
    }

    /// `F²` where the flux is `flux`. Outside the plasma no current runs to change it from the coils'.
    fn poloidal_current_squared(&self, flux: f64) -> f64 {
        let r0 = self.machine.major_radius_m;
        let flux = flux.max(0.0);
        (r0 * self.machine.field_t).powi(2) + 2.0 * self.scale * self.split / (r0 * r0) * flux
    }

    /// `(R, Z)` of a place, in metres.
    pub fn cylindrical(place_m: DVec3) -> (f64, f64) {
        (place_m.x.hypot(place_m.z), place_m.y)
    }

    /// The machine this is for.
    pub fn machine(&self) -> &Tokamak {
        &self.machine
    }

    /// `A`: how the current is shared. See the module docs.
    pub fn split(&self) -> f64 {
        self.split
    }

    /// The magnetic axis's `R`: outside `R₀`, pushed there by the pressure.
    pub fn axis_radius_m(&self) -> f64 {
        self.axis.0 * self.machine.major_radius_m
    }

    /// The magnetic axis's height: a little above the midplane, away from the X-point.
    pub fn axis_height_m(&self) -> f64 {
        self.axis.1 * self.machine.major_radius_m
    }

    /// The X-point, `(R, Z)`: where the plasma's edge crosses itself, and the legs begin.
    pub fn x_point_m(&self) -> (f64, f64) {
        let (x, y) = self.null();
        let r0 = self.machine.major_radius_m;
        (r0 * x, r0 * y)
    }

    /// `Ψ` at the axis, in Wb per radian; it is `0` at the edge.
    pub fn axis_flux(&self) -> f64 {
        -self.scale * self.depth
    }

    /// The plasma's volume.
    pub fn volume_m3(&self) -> f64 {
        self.volume_m3
    }

    /// The plasma's pressure, averaged over its volume.
    pub fn mean_pressure_pa(&self) -> f64 {
        self.mean_pressure_pa
    }

    /// `Ψ(R, Z)`, in Wb per radian: positive in the plasma.
    pub fn flux(&self, r_m: f64, z_m: f64) -> f64 {
        let r0 = self.machine.major_radius_m;
        -self.scale * self.psi(r_m / r0, z_m / r0).v
    }

    /// How far out a place is, as the share of the flux passed: `0` on the axis, `1` at the edge.
    pub fn normalised_flux(&self, r_m: f64, z_m: f64) -> f64 {
        1.0 - self.flux(r_m, z_m) / self.axis_flux()
    }

    /// Whether `(R, Z)` is in the plasma.
    pub fn contains(&self, r_m: f64, z_m: f64) -> bool {
        // Far outside, ψ can fall below zero again.
        let (a, r0) = (self.machine.minor_radius_m, self.machine.major_radius_m);
        (r_m - r0).abs() <= a
            && z_m.abs() <= a * self.machine.elongation
            && self.flux(r_m, z_m) > 0.0
    }

    /// The plasma's pressure at `(R, Z)`; `0` outside it.
    pub fn pressure_pa(&self, r_m: f64, z_m: f64) -> f64 {
        if self.contains(r_m, z_m) {
            self.pressure_slope() * self.flux(r_m, z_m)
        } else {
            0.0
        }
    }

    /// The field at `(R, Z)` as `(B_R, B_φ, B_Z)`.
    pub fn field_components_t(&self, r_m: f64, z_m: f64) -> (f64, f64, f64) {
        let r0 = self.machine.major_radius_m;
        let psi = self.psi(r_m / r0, z_m / r0);
        let per_m = -self.scale / (r0 * r_m);
        let f = self.poloidal_current_squared(-self.scale * psi.v);
        (-per_m * psi.y, f.max(0.0).sqrt() / r_m, per_m * psi.x)
    }

    /// The field at a place in the app's axes.
    pub fn field_t(&self, place_m: DVec3) -> DVec3 {
        let (r, z) = Self::cylindrical(place_m);
        let (b_r, b_phi, b_z) = self.field_components_t(r, z);
        let out = DVec3::new(place_m.x / r, 0.0, place_m.z / r);
        b_r * out + b_phi * DVec3::Y.cross(out) + b_z * DVec3::Y
    }

    /// `step_m` along the field line from `place`, by one fourth-order Runge–Kutta step.
    fn along_m(&self, place: DVec3, step_m: f64) -> DVec3 {
        let along = |p: DVec3| self.field_t(p).normalize_or_zero();
        let k1 = along(place);
        let k2 = along(place + 0.5 * step_m * k1);
        let k3 = along(place + 0.5 * step_m * k2);
        let k4 = along(place + step_m * k3);
        place + step_m / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4)
    }

    /// `points` places along the field line through `(R, Z)` at the angle `around` (from `x`
    /// towards `z`), `step_m` apart, followed by the classical fourth-order Runge–Kutta step.
    pub fn field_line_m(
        &self,
        (r_m, z_m): (f64, f64),
        around: f64,
        step_m: f64,
        points: usize,
    ) -> Vec<DVec3> {
        let mut place = DVec3::new(r_m * around.cos(), z_m, r_m * around.sin());
        let mut line = Vec::with_capacity(points);
        for _ in 0..points {
            line.push(place);
            place = self.along_m(place, step_m);
        }
        line
    }

    /// The place just outside the plasma's edge at the height of its axis, on its outer side, where the
    /// normalised flux is `level`, over `1`. `None` if there is none.
    pub fn outside_m(&self, level: f64) -> Option<(f64, f64)> {
        if level.is_nan() || level <= 1.0 {
            return None;
        }
        let r0 = self.machine.major_radius_m;
        let r = self.axis.0 + self.surface_radius(self.depth * (1.0 - level), 0.0)?;
        Some((r0 * r, r0 * self.axis.1))
    }

    /// The field line through `(R, Z)`, a place outside the plasma, at the angle `around`, followed along the
    /// field (`forward`) or against it until `ends` says of its `(R, Z)` that it has met something: `step_m`
    /// a point, the last the first that has.
    ///
    /// # Returns
    ///
    /// `None` if it starts in the plasma, or has met nothing in `most` points.
    pub fn open_line_m(
        &self,
        (r, z): (f64, f64),
        around: f64,
        forward: bool,
        step_m: f64,
        most: usize,
        ends: impl Fn(f64, f64) -> bool,
    ) -> Option<Vec<DVec3>> {
        if self.contains(r, z) {
            return None;
        }
        let step_m = if forward { step_m } else { -step_m };
        let mut line = vec![DVec3::new(r * around.cos(), z, r * around.sin())];
        while line.len() < most {
            let place = self.along_m(line[line.len() - 1], step_m);
            line.push(place);
            let (r, z) = Self::cylindrical(place);
            if ends(r, z) {
                return Some(line);
            }
        }
        None
    }

    /// Points `(R, Z)` round the surface where [`normalised_flux`](Self::normalised_flux) is
    /// `level`, `(0, 1]`, evenly spaced in angle about the axis.
    pub fn surface_m(&self, level: f64, points: usize) -> Option<Vec<(f64, f64)>> {
        if !(level > 0.0 && level <= 1.0) {
            return None;
        }
        let r0 = self.machine.major_radius_m;
        (0..points)
            .map(|i| {
                let angle = TAU * i as f64 / points as f64;
                let r = self.surface_radius(self.depth * (1.0 - level), angle)?;
                Some((
                    r0 * (self.axis.0 + r * angle.cos()),
                    r0 * (self.axis.1 + r * angle.sin()),
                ))
            })
            .collect()
    }

    /// The safety factor `q` of the surface at `level` (as [`surface_m`](Self::surface_m)): how many
    /// times a field line goes round the ring while it goes once round the cross-section,
    /// `q = (F/2π) ∮ dl/(R²B_p)`. Below `1` in the middle a plasma's core keeps collapsing (sawteeth);
    /// below about `2` at the edge it breaks up.
    pub fn safety_factor(&self, level: f64) -> Option<f64> {
        if !(level > 0.0 && level <= 1.0) {
            return None;
        }
        let r0 = self.machine.major_radius_m;
        let target = self.depth * (1.0 - level);
        let mut sum = 0.0;
        for i in 0..EQUILIBRIUM_ANGLES {
            let angle = TAU * i as f64 / EQUILIBRIUM_ANGLES as f64;
            let (sin, cos) = angle.sin_cos();
            let r = self.surface_radius(target, angle)?;
            let x = self.axis.0 + r * cos;
            let psi = self.psi(x, self.axis.1 + r * sin);
            let along = psi.x * cos + psi.y * sin;
            // dl/dθ = r|∇ψ|/ψ_r and B_p = Ψ₀|∇ψ|/(R₀²x), so |∇ψ| cancels.
            sum += r / (x * along);
        }
        let f = self.poloidal_current_squared(-self.scale * target).sqrt();
        Some(f * r0 / (2.0 * PI * self.scale) * sum * TAU / EQUILIBRIUM_ANGLES as f64)
    }
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/equilibrium_tests.rs"]
mod tests;
