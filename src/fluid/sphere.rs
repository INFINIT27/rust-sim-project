//! Fields on a sphere as sums of spherical harmonics, and back: what the
//! [`Atmosphere`](crate::fluid::atmosphere::Atmosphere) is solved in.
//!
//! # Why harmonics
//!
//! On a grid of latitudes and longitudes the meridians crowd together at the poles, and a step has
//! to be short enough for the narrowest cell there. Spherical harmonics have no poles: every place
//! is resolved alike, and the Laplacian of one is itself times `−n(n+1)/a²`, so that finding the
//! stream function of a given vorticity is a division.
//!
//! # The transform
//!
//! A field is `Σ c(m, n) P(m, n; μ) e^(imλ)` with `μ` the sine of the latitude, `λ` the longitude,
//! `m ≤ n ≤ N` (a triangular truncation, `T42` for `N = 42`), and `P` the associated Legendre
//! functions scaled so that `∫P² dμ = 1`. Along each latitude it is a Fourier sum; between latitudes
//! an integral over `μ`, done exactly by Gauss's quadrature on the Gaussian latitudes. The product
//! of two fields is exact too where the grid has more than `3N` longitudes and `3N/2` latitudes
//! (Orszag's rule), which [`Sphere::new`] asks for.
//!
//! All of it is derived here from the functions' own recurrences and checked against the harmonics
//! written out by hand (`tst/fluid/sphere_tests.rs`).

use std::f64::consts::{PI, TAU};

/// A complex number, as much of one as is needed here.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Complex {
    /// The real part.
    pub re: f64,
    /// The imaginary part.
    pub im: f64,
}

impl Complex {
    /// `re + i im`.
    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    /// This, times a real number.
    pub fn times(self, by: f64) -> Self {
        Self::new(self.re * by, self.im * by)
    }

    /// The sum of two.
    pub fn plus(self, other: Self) -> Self {
        Self::new(self.re + other.re, self.im + other.im)
    }

    /// The product of two.
    pub fn by(self, other: Self) -> Self {
        Self::new(
            self.re * other.re - self.im * other.im,
            self.re * other.im + self.im * other.re,
        )
    }

    /// The square of its size.
    pub fn squared(self) -> f64 {
        self.re * self.re + self.im * self.im
    }
}

/// A field's harmonics: `c(m, n)` for `m ≤ n ≤ N`, `m` by `m`. Those of `−m` are the conjugates, as
/// the field is real.
pub type Harmonics = Vec<Complex>;

/// The transform for one truncation and grid. Fields are stored a latitude at a time, from the
/// south, each from longitude `0` eastward.
#[derive(Clone, Debug)]
pub struct Sphere {
    /// The largest `n` kept.
    pub truncation: usize,
    /// How many longitudes, a power of two.
    pub longitudes: usize,
    /// How many Gaussian latitudes.
    pub latitudes: usize,
    /// The sine of each latitude, from the south.
    pub sines: Vec<f64>,
    /// Gauss's weight of each latitude: they add up to `2`.
    pub weights: Vec<f64>,
    /// Where each `m`'s harmonics begin.
    starts: Vec<usize>,
    /// `P(m, n)` at each latitude.
    legendre: Vec<f64>,
    /// `(1 − μ²) dP/dμ` at each latitude.
    slopes: Vec<f64>,
    /// `e^(2πik/longitudes)` for the first half of them.
    turns: Vec<Complex>,
}

/// Which of a field's derivatives a synthesis gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The field itself.
    Value,
    /// Its derivative with longitude.
    East,
    /// Its derivative with the sine of the latitude, times the cosine squared.
    North,
}

impl Sphere {
    /// The transform for harmonics up to `truncation` on `longitudes` by half as many latitudes.
    ///
    /// # Panics
    ///
    /// If `longitudes` is not a power of two, or is too few for products of two fields to be exact.
    pub fn new(truncation: usize, longitudes: usize) -> Self {
        assert!(longitudes.is_power_of_two(), "{longitudes} longitudes");
        assert!(
            longitudes > 3 * truncation,
            "{longitudes} longitudes for T{truncation}"
        );
        let latitudes = longitudes / 2;
        let (sines, weights) = gauss(latitudes);
        let mut starts = Vec::with_capacity(truncation + 2);
        let mut count = 0;
        for m in 0..=truncation {
            starts.push(count);
            count += truncation + 1 - m;
        }
        starts.push(count);
        let mut legendre = vec![0.0; count * latitudes];
        let mut slopes = vec![0.0; count * latitudes];
        for (j, &mu) in sines.iter().enumerate() {
            let row = j * count..(j + 1) * count;
            associated_legendre(truncation, mu, &mut legendre[row.clone()], &mut slopes[row]);
        }
        let turns = (0..longitudes / 2)
            .map(|k| {
                let (sin, cos) = (TAU * k as f64 / longitudes as f64).sin_cos();
                Complex::new(cos, sin)
            })
            .collect();
        Self {
            truncation,
            longitudes,
            latitudes,
            sines,
            weights,
            starts,
            legendre,
            slopes,
            turns,
        }
    }

    /// How many harmonics are kept.
    pub fn count(&self) -> usize {
        self.starts[self.truncation + 1]
    }

    /// How many places the grid has.
    pub fn places(&self) -> usize {
        self.longitudes * self.latitudes
    }

    /// Where `c(m, n)` is stored.
    pub fn index(&self, m: usize, n: usize) -> usize {
        self.starts[m] + n - m
    }

    /// Each harmonic's `(m, n)`, in the order they are stored.
    pub fn orders(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        (0..=self.truncation).flat_map(|m| (m..=self.truncation).map(move |n| (m, n)))
    }

    /// The field, or one of its derivatives, on the grid.
    pub fn field(&self, harmonics: &[Complex], part: Part) -> Vec<f64> {
        let (width, count) = (self.longitudes, self.count());
        let mut out = vec![0.0; self.places()];
        let mut line = vec![Complex::default(); width];
        for j in 0..self.latitudes {
            let from = match part {
                Part::North => &self.slopes,
                _ => &self.legendre,
            };
            let functions = &from[j * count..(j + 1) * count];
            line.fill(Complex::default());
            for m in 0..=self.truncation {
                let range = self.starts[m]..self.starts[m + 1];
                let (mut re, mut im) = (0.0, 0.0);
                for (c, p) in harmonics[range.clone()].iter().zip(&functions[range]) {
                    re += c.re * p;
                    im += c.im * p;
                }
                if part == Part::East {
                    (re, im) = (-(m as f64) * im, m as f64 * re);
                }
                if m == 0 {
                    line[0] = Complex::new(re, 0.0);
                } else {
                    line[m] = Complex::new(re, im);
                    line[width - m] = Complex::new(re, -im);
                }
            }
            self.fourier(&mut line, 1.0);
            for (value, c) in out[j * width..(j + 1) * width].iter_mut().zip(&line) {
                *value = c.re;
            }
        }
        out
    }

    /// The harmonics of a field on the grid.
    pub fn harmonics(&self, field: &[f64]) -> Harmonics {
        let (width, count) = (self.longitudes, self.count());
        let mut out = vec![Complex::default(); count];
        let mut line = vec![Complex::default(); width];
        for j in 0..self.latitudes {
            for (c, value) in line.iter_mut().zip(&field[j * width..(j + 1) * width]) {
                *c = Complex::new(*value, 0.0);
            }
            self.fourier(&mut line, -1.0);
            let functions = &self.legendre[j * count..(j + 1) * count];
            let share = self.weights[j] / width as f64;
            for m in 0..=self.truncation {
                let along = line[m].times(share);
                let range = self.starts[m]..self.starts[m + 1];
                for (c, p) in out[range.clone()].iter_mut().zip(&functions[range]) {
                    c.re += along.re * p;
                    c.im += along.im * p;
                }
            }
        }
        out
    }

    /// The mean of a field over the sphere.
    pub fn mean(&self, field: &[f64]) -> f64 {
        field
            .chunks(self.longitudes)
            .zip(&self.weights)
            .map(|(row, weight)| weight * row.iter().sum::<f64>())
            .sum::<f64>()
            / (2.0 * self.longitudes as f64)
    }

    /// The field at any place, by straight lines between the grid's: its
    /// latitude and longitude in radians. Beyond the last latitude, between its value and the one
    /// across the pole.
    pub fn at(&self, field: &[f64], latitude: f64, longitude: f64) -> f64 {
        // Gaussian latitudes are very nearly even: guess, then look beside the guess.
        let sine = latitude.sin();
        let last = self.latitudes - 1;
        let guess = (latitude / PI + 0.5) * self.latitudes as f64 - 0.5;
        let mut low = (guess.max(0.0) as usize).min(last - 1);
        while low > 0 && self.sines[low] > sine {
            low -= 1;
        }
        while low < last - 1 && self.sines[low + 1] < sine {
            low += 1;
        }
        let up =
            ((sine - self.sines[low]) / (self.sines[low + 1] - self.sines[low])).clamp(0.0, 1.0);
        let along = (longitude / TAU).rem_euclid(1.0) * self.longitudes as f64;
        let west = along as usize % self.longitudes;
        let east = (west + 1) % self.longitudes;
        let over = along.fract();
        let half = self.longitudes / 2;
        let row = |j: usize, turned: usize| {
            let row = &field[j * self.longitudes..];
            row[(west + turned) % self.longitudes] * (1.0 - over)
                + row[(east + turned) % self.longitudes] * over
        };
        let edge = self.sines[last].asin();
        if latitude.abs() > edge {
            let end = if latitude > 0.0 { last } else { 0 };
            let past = (latitude.abs() - edge) / (PI - 2.0 * edge);
            return row(end, 0) * (1.0 - past) + row(end, half) * past;
        }
        row(low, 0) * (1.0 - up) + row(low + 1, 0) * up
    }

    /// `line`'s Fourier sum in place, `Σ line[k] e^(±2πijk/n)`: Cooley and Tukey's.
    fn fourier(&self, line: &mut [Complex], sign: f64) {
        let n = line.len();
        let bits = n.trailing_zeros();
        for i in 0..n {
            let j = i.reverse_bits() >> (usize::BITS - bits);
            if j > i {
                line.swap(i, j);
            }
        }
        let mut half = 1;
        while half < n {
            let stride = n / (2 * half);
            for block in line.chunks_exact_mut(2 * half) {
                let (first, second) = block.split_at_mut(half);
                for (k, (a, b)) in first.iter_mut().zip(second).enumerate() {
                    let turn = self.turns[k * stride];
                    let turned = b.by(Complex::new(turn.re, sign * turn.im));
                    *b = a.plus(turned.times(-1.0));
                    *a = a.plus(turned);
                }
            }
            half *= 2;
        }
    }
}

/// The `n` Gaussian latitudes' sines, from the south, and their weights: the roots of the Legendre
/// polynomial `Pn`, by Newton's method, and `2 / ((1 − μ²) Pn'²)`.
fn gauss(n: usize) -> (Vec<f64>, Vec<f64>) {
    // ALGORITHM CONSTANT: Newton's method from this guess has settled to the last digit by here.
    const ROUNDS: usize = 12;
    (0..n)
        .map(|j| {
            let mut mu = -((j as f64 + 0.75) / (n as f64 + 0.5) * PI).cos();
            let mut slope = 1.0;
            for _ in 0..ROUNDS {
                let (mut before, mut now) = (1.0, mu);
                for k in 2..=n {
                    let k = k as f64;
                    (before, now) = (now, ((2.0 * k - 1.0) * mu * now - (k - 1.0) * before) / k);
                }
                slope = n as f64 * (mu * now - before) / (mu * mu - 1.0);
                mu -= now / slope;
            }
            (mu, 2.0 / ((1.0 - mu * mu) * slope * slope))
        })
        .unzip()
}

/// `√((n² − m²) / (4n² − 1))`, the step between neighbouring functions of one `m`.
fn step(m: usize, n: usize) -> f64 {
    let (m, n) = (m as f64, n as f64);
    ((n * n - m * m) / (4.0 * n * n - 1.0)).sqrt()
}

/// Every `P(m, n)` at the sine `mu`, and `(1 − μ²) dP/dμ`, by `μ P(n) = e(n+1) P(n+1) + e(n) P(n−1)`
/// and `(1 − μ²) P'(n) = (n+1) e(n) P(n−1) − n e(n+1) P(n+1)`, with `e` from [`step`].
fn associated_legendre(truncation: usize, mu: f64, values: &mut [f64], slopes: &mut [f64]) {
    let cosine = (1.0 - mu * mu).sqrt();
    let mut first = std::f64::consts::FRAC_1_SQRT_2;
    let mut at = 0;
    for m in 0..=truncation {
        if m > 0 {
            let m = m as f64;
            first *= cosine * ((2.0 * m + 1.0) / (2.0 * m)).sqrt();
        }
        let (mut before, mut now) = (0.0, first);
        for n in m..=truncation {
            let after = (mu * now - step(m, n) * before) / step(m, n + 1);
            values[at] = now;
            slopes[at] = (n as f64 + 1.0) * step(m, n) * before - n as f64 * step(m, n + 1) * after;
            (before, now) = (now, after);
            at += 1;
        }
    }
}

#[cfg(test)]
#[path = "../../tst/fluid/sphere_tests.rs"]
mod tests;
