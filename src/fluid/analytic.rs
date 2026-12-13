//! Exact solutions of the shallow-water equations, to hold the solver to.
//!
//! All from Delestre, Lucas, Ksinant, Darboux, Laguerre, Vo, James & Cordier (2013), "SWASHES: a
//! compilation of Shallow Water Analytic Solutions for Hydraulic and Environmental Studies", Int.
//! J. Numer. Meth. Fluids 72(3), 269–300, doi:10.1002/fld.3741, read in arXiv:1110.0288 v7 (21 Jan
//! 2016, the authors' corrected version). The equation and section numbers below are theirs.
//!
//! Units SI; `g` is passed in (SWASHES uses `9.81 m/s²`).

/// The critical depth of a discharge `q` per unit width: `h_c = (q/√g)^{2/3}` (SWASHES eq. 6). A
/// flow deeper than it is subcritical, shallower supercritical.
pub fn critical_depth(q: f64, g: f64) -> f64 {
    (q.abs() / g.sqrt()).powf(2.0 / 3.0)
}

/// Which of the two depths that carry a discharge with a given head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Branch {
    /// The deeper, slower one (`Fr < 1`).
    Subcritical,
    /// The shallower, faster one (`Fr > 1`).
    Supercritical,
}

/// The depth over bed `z` of a steady frictionless flow of discharge `q` and total head `head`
/// (`h + z + q²/2gh²`, Bernoulli's constant): the root on `branch` of
/// `h³ + (z − head) h² + q²/2g = 0`, the cubic of SWASHES §3.1.3–3.1.5.
///
/// Where the two roots meet (the bed is too high for the head), returns the critical depth there,
/// `2(head − z)/3`.
pub fn bernoulli_depth(z: f64, q: f64, head: f64, g: f64, branch: Branch) -> f64 {
    let a = z - head;
    let c = q * q / (2.0 * g);
    let f = |h: f64| h * h * h + a * h * h + c;
    // f(0) = c > 0; f falls to its least at h = −2a/3, then rises past h = −a.
    let low = 2.0 * (head - z) / 3.0;
    if low <= 0.0 || f(low) >= 0.0 {
        return low.max(0.0);
    }
    let (mut lo, mut hi) = match branch {
        Branch::Supercritical => (0.0, low),
        Branch::Subcritical => (low, head - z),
    };
    // f changes sign across each bracket; bisect.
    let rising = f(hi) > f(lo);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if (f(mid) > 0.0) == rising {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Ritter's dam break on a dry bed (SWASHES §4.1.2): depth `hl` at rest for `x ≤ x0`, dry beyond,
/// on a flat frictionless bed, the dam gone at `t = 0`. The depth and velocity at `x`, time `t > 0`.
pub fn ritter(hl: f64, x0: f64, g: f64, t: f64, x: f64) -> (f64, f64) {
    let c = (g * hl).sqrt();
    let (xa, xb) = (x0 - t * c, x0 + 2.0 * t * c);
    if x <= xa {
        (hl, 0.0)
    } else if x <= xb {
        let s = c - (x - x0) / (2.0 * t);
        (4.0 / (9.0 * g) * s * s, 2.0 / 3.0 * ((x - x0) / t + c))
    } else {
        (0.0, 0.0)
    }
}

/// Stoker's dam break on a wet bed (SWASHES §4.1.1): depth `hl` for `x ≤ x0` and `hr < hl` beyond,
/// at rest, on a flat frictionless bed. The depth and velocity at `x`, time `t > 0`.
///
/// A rarefaction runs left from `x_A` to `x_B`, a shock right at `x_C`; between them the depth is
/// `h_m = c_m²/g`, with `c_m` the root in `(√(g hr), √(g hl))` of
/// `−8 g hr c_m² (√(g hl) − c_m)² + (c_m² − g hr)² (c_m² + g hr) = 0`.
pub fn stoker(hl: f64, hr: f64, x0: f64, g: f64, t: f64, x: f64) -> (f64, f64) {
    let cm = stoker_middle_celerity(hl, hr, g);
    let c = (g * hl).sqrt();
    let xa = x0 - t * c;
    let xb = x0 + t * (2.0 * c - 3.0 * cm);
    let xc = x0 + t * (2.0 * cm * cm * (c - cm) / (cm * cm - g * hr));
    if x <= xa {
        (hl, 0.0)
    } else if x <= xb {
        let s = c - (x - x0) / (2.0 * t);
        (4.0 / (9.0 * g) * s * s, 2.0 / 3.0 * ((x - x0) / t + c))
    } else if x <= xc {
        (cm * cm / g, 2.0 * (c - cm))
    } else {
        (hr, 0.0)
    }
}

/// `c_m` of [`stoker`]: the wave speed of the water between the rarefaction and the shock.
pub fn stoker_middle_celerity(hl: f64, hr: f64, g: f64) -> f64 {
    let c = (g * hl).sqrt();
    let f = |cm: f64| {
        -8.0 * g * hr * cm * cm * (c - cm).powi(2) + (cm * cm - g * hr).powi(2) * (cm * cm + g * hr)
    };
    let (mut lo, mut hi) = ((g * hr).sqrt(), c);
    // f(√(g hr)) < 0 and f(√(g hl)) > 0.
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if f(mid) > 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    0.5 * (lo + hi)
}

/// The shock of a steady flow over a bump (SWASHES §3.1.5, eq. 10's third line): whether depth
/// `h1` upstream of it and `h2` downstream satisfy Rankine–Hugoniot's
/// `q²(1/h1 − 1/h2) + (g/2)(h1² − h2²) = 0`. Returns the left side.
pub fn hydraulic_jump_residual(q: f64, h1: f64, h2: f64, g: f64) -> f64 {
    q * q * (1.0 / h1 - 1.0 / h2) + 0.5 * g * (h1 * h1 - h2 * h2)
}

#[cfg(test)]
#[path = "../../tst/fluid/analytic_tests.rs"]
mod tests;
