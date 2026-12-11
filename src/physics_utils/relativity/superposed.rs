//! The spacetime of two black holes, approximated by adding their Kerr–Schild pieces, and the paths
//! of light through it.
//!
//! # The metric
//!
//! ```text
//! g_μν = η_μν + 2H₁ l¹_μ l¹_ν + 2H₂ l²_μ l²_ν
//! ```
//!
//! Lopez Armengol, Combi, Campanelli, Noble, Krolik, Bowen, Avara, Mewes & Nakano (2021),
//! "Circumbinary Disk Accretion into Spinning Black Hole Binaries", ApJ 913(1), 16,
//! doi:10.3847/1538-4357/abf0af, arXiv:2102.00243, eq. (11), read in arXiv's HTML rendering (volume
//! and article checked at Crossref). Each hole's `H` and `l` are those of a single Kerr–Schild hole
//! (their eqs. 1–6): here neither spins, so `H = m/r` and `l = (1, n)`, with `r` and `n` from that
//! hole's centre. They checked the metric by how far its Ricci scalar is from zero, at `20` total
//! masses apart; it is an approximation, rougher as the holes close, and no longer a solution of
//! Einstein's equations anywhere exactly. Matzner, Huq & Shoemaker (1999), Phys. Rev. D 59, 024015,
//! superposed only the spatial metric, for initial data.
//!
//! Here the holes are **frozen** where they are and **not boosted**: the metric is the one of that
//! instant, made static. The holes' speed (`0.1c` to `0.3c` in an inspiral) is left out of it.
//!
//! # Its inverse
//!
//! `g` is `η` plus two terms each made of a null vector (`η^μν l_μ l_ν = 0`), so the Woodbury
//! identity gives `g^μν` in closed form. With `fᵢ = 2Hᵢ`, `Lᵢ = η^μν lⁱ_μ p_ν`, and
//! `s = η^μν l¹_μ l²_ν`:
//!
//! ```text
//! g^μν p_μ p_ν = η^μν p_μ p_ν − (f₁L₁² − 2s f₁f₂ L₁L₂ + f₂L₂²) / (1 − s² f₁f₂)
//! ```
//!
//! With `f₂ = 0` it is a single hole's, `η(p, p) − f₁L₁²`. Derived here, and held to a numerical
//! inverse of the 4×4 metric by the tests.
//!
//! # Light
//!
//! The metric is static, so `p_t` is kept: `p_t = −1`. With `H(x, p) = ½ g^μν p_μ p_ν`, zero for
//! light, a ray follows `dx/dλ = ∂H/∂p`, `dp/dλ = −∂H/∂x` ([`ray_rates`]). The first is analytic;
//! the second is a central difference, as this is the reference the shader's analytic version is
//! held to.
//!
//! Units: those of the holes' masses (`G = c = 1`).

use bevy::math::DVec3;

/// A black hole of the superposition, not spinning: its mass and where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hole {
    /// Its mass, `m` (a length, `Gm/c²`).
    pub mass: f64,
    /// Its centre.
    pub centre: DVec3,
}

impl Hole {
    /// `f = 2H = 2m/r` and the spatial part of `l`, `n`, at `x`.
    pub fn pieces(&self, x: DVec3) -> (f64, DVec3) {
        let offset = x - self.centre;
        let r = offset.length();
        (2.0 * self.mass / r, offset / r)
    }
}

/// A 4×4 matrix, indices `t, x, y, z`.
pub type Matrix = [[f64; 4]; 4];

/// `η_μν` (signature `−+++`).
pub const MINKOWSKI: Matrix = [
    [-1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// `l_μ = (1, n)` from its spatial part.
fn covector(n: DVec3) -> [f64; 4] {
    [1.0, n.x, n.y, n.z]
}

/// `g_μν` at `x`.
pub fn metric(holes: &[Hole; 2], x: DVec3) -> Matrix {
    let mut g = MINKOWSKI;
    for hole in holes {
        let (f, n) = hole.pieces(x);
        let l = covector(n);
        for (mu, row) in g.iter_mut().enumerate() {
            for (nu, entry) in row.iter_mut().enumerate() {
                *entry += f * l[mu] * l[nu];
            }
        }
    }
    g
}

/// The inverse of a 4×4 matrix by Gauss–Jordan elimination with partial pivoting, or `None` if it
/// is singular.
pub fn invert(matrix: Matrix) -> Option<Matrix> {
    let mut a = matrix;
    let mut inverse = MINKOWSKI.map(|row| row.map(|_| 0.0));
    for (i, row) in inverse.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for column in 0..4 {
        let pivot =
            (column..4).max_by(|&i, &j| a[i][column].abs().total_cmp(&a[j][column].abs()))?;
        if a[pivot][column].abs() < 1e-300 {
            return None;
        }
        a.swap(column, pivot);
        inverse.swap(column, pivot);
        let scale = a[column][column];
        for k in 0..4 {
            a[column][k] /= scale;
            inverse[column][k] /= scale;
        }
        for row in 0..4 {
            if row != column {
                let factor = a[row][column];
                for k in 0..4 {
                    a[row][k] -= factor * a[column][k];
                    inverse[row][k] -= factor * inverse[column][k];
                }
            }
        }
    }
    Some(inverse)
}

/// `g^μν p_μ p_ν` at `x` for `p = (p_t, p⃗)`, by the Woodbury form of the module docs.
pub fn inverse_quadratic(holes: &[Hole; 2], x: DVec3, p_t: f64, p: DVec3) -> f64 {
    let (f1, n1) = holes[0].pieces(x);
    let (f2, n2) = holes[1].pieces(x);
    // η^μν l_μ p_ν with l_t = 1, η^tt = −1.
    let l1 = -p_t + n1.dot(p);
    let l2 = -p_t + n2.dot(p);
    let s = -1.0 + n1.dot(n2);
    let flat = -p_t * p_t + p.dot(p);
    flat - (f1 * l1 * l1 - 2.0 * s * f1 * f2 * l1 * l2 + f2 * l2 * l2) / (1.0 - s * s * f1 * f2)
}

/// `H = ½ g^μν p_μ p_ν` for light with `p_t = −1`: zero along a ray, so its size is the error.
pub fn hamiltonian(holes: &[Hole; 2], x: DVec3, p: DVec3) -> f64 {
    0.5 * inverse_quadratic(holes, x, -1.0, p)
}

/// `(dx/dλ, dp/dλ)` for light at `x` with spatial momentum `p` (`p_t = −1`): `∂H/∂p` analytic,
/// `−∂H/∂x` by central differences of step `1e-6` of the distance to the nearer hole.
pub fn ray_rates(holes: &[Hole; 2], x: DVec3, p: DVec3) -> (DVec3, DVec3) {
    let (f1, n1) = holes[0].pieces(x);
    let (f2, n2) = holes[1].pieces(x);
    let l1 = 1.0 + n1.dot(p);
    let l2 = 1.0 + n2.dot(p);
    let s = -1.0 + n1.dot(n2);
    let d = 1.0 - s * s * f1 * f2;
    // ∂/∂p of ½(p·p − Q), with ∂Lᵢ/∂p = nᵢ.
    let dq_dl1 = (2.0 * f1 * l1 - 2.0 * s * f1 * f2 * l2) / d;
    let dq_dl2 = (2.0 * f2 * l2 - 2.0 * s * f1 * f2 * l1) / d;
    let dx = p - 0.5 * (dq_dl1 * n1 + dq_dl2 * n2);
    let nearest = holes
        .iter()
        .map(|hole| (x - hole.centre).length())
        .fold(f64::INFINITY, f64::min);
    let h = 1.0e-6 * nearest;
    let along = |axis: DVec3| {
        (hamiltonian(holes, x + h * axis, p) - hamiltonian(holes, x - h * axis, p)) / (2.0 * h)
    };
    let dp = -DVec3::new(along(DVec3::X), along(DVec3::Y), along(DVec3::Z));
    (dx, dp)
}

/// One fourth-order Runge–Kutta step of `h` in `λ` (negative to go back in time).
pub fn ray_step(holes: &[Hole; 2], x: DVec3, p: DVec3, h: f64) -> (DVec3, DVec3) {
    let (dx1, dp1) = ray_rates(holes, x, p);
    let (dx2, dp2) = ray_rates(holes, x + 0.5 * h * dx1, p + 0.5 * h * dp1);
    let (dx3, dp3) = ray_rates(holes, x + 0.5 * h * dx2, p + 0.5 * h * dp2);
    let (dx4, dp4) = ray_rates(holes, x + h * dx3, p + h * dp3);
    (
        x + h / 6.0 * (dx1 + 2.0 * dx2 + 2.0 * dx3 + dx4),
        p + h / 6.0 * (dp1 + 2.0 * dp2 + 2.0 * dp3 + dp4),
    )
}

/// The spatial momentum of light at `x` heading along `direction` (unit), with `p_t = −1`: `p⃗` along
/// `direction` with the length that makes [`hamiltonian`] zero, the larger root (light going
/// forward in time).
pub fn null_momentum(holes: &[Hole; 2], x: DVec3, direction: DVec3) -> Option<DVec3> {
    // H(k·d) is quadratic in k: H = a k² + b k + c. Three samples give it.
    let at = |k: f64| hamiltonian(holes, x, k * direction);
    let (h0, h1, hm) = (at(0.0), at(1.0), at(-1.0));
    let a = 0.5 * (h1 + hm) - h0;
    let b = 0.5 * (h1 - hm);
    let c = h0;
    let discriminant = b * b - 4.0 * a * c;
    if a == 0.0 || discriminant < 0.0 {
        return None;
    }
    let root = discriminant.sqrt();
    let k = ((-b + root) / (2.0 * a)).max((-b - root) / (2.0 * a));
    Some(k * direction)
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/relativity/superposed_tests.rs"]
mod tests;
