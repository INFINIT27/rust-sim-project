//! Clouds carried by the [`Atmosphere`]'s winds, gathering where its air rises and clearing where it
//! sinks.
//!
//! # What is followed
//!
//! - **How cloudy it is** at each place, `0` to `1`, coarsely: the wind carries it, and it is drawn to
//!   the place's usual cloudiness, more where the air rises and less where it sinks.
//! - **The grain of the clouds**, from a picture of real ones. For each place it is followed where in
//!   the picture its air came from, so that the picture flows without wearing away. In time that would
//!   draw it out into threads, so it is laid afresh, turned to another longitude, as the last one
//!   fades: two layings are carried at any time.
//!
//! The cloud seen at a place is the picture's there, times how cloudy it is over how cloudy the
//! picture was round there: [`cover`]. At the start that is the picture itself.
//!
//! # What is simulated, and what is not
//!
//! The winds and the rising air are the solver's; the clouds go with its lower layer, where most of the
//! Earth's are. That rising air makes cloud is true, but how much
//! and how soon is a rule chosen here ([`gathered`]): the solver has no moisture. Each place's usual
//! cloudiness is the picture's own, smoothed. Nothing here acts back on the winds.

use std::f64::consts::{PI, TAU};

use crate::fluid::atmosphere::Atmosphere;
use crate::fluid::constants::{
    CLOUD_GATHER_S, CLOUD_LAYING_S, CLOUD_LONGITUDES, CLOUD_RISING_PA_S, CLOUD_USUAL_DEG,
};
use crate::fluid::sphere::Sphere;

/// A place on a map with north up and `180°` west at its left edge, as `(across, down)` in `0..1`.
pub fn on_map(direction: [f32; 3]) -> (f32, f32) {
    let [x, y, z] = direction;
    let length = (x * x + y * y + z * z).sqrt();
    (
        0.5 + y.atan2(x) / std::f32::consts::TAU,
        0.5 - (z / length).clamp(-1.0, 1.0).asin() / std::f32::consts::PI,
    )
}

/// How cloudy a place comes to be where the air rises at `rising_pa_s` and it is usually `usual`:
/// nearer to overcast as it rises, nearer to clear as it sinks.
pub fn gathered(usual: f64, rising_pa_s: f64) -> f64 {
    let share = rising_pa_s.abs() / (rising_pa_s.abs() + CLOUD_RISING_PA_S);
    match rising_pa_s > 0.0 {
        true => usual + (1.0 - usual) * share,
        false => usual * (1.0 - share),
    }
}

/// The cloud seen at a place: how cloudy it is, times the picture's cloud at each of the two layings'
/// sources over the picture's cloudiness round there, by the layings' shares.
/// `assets/shaders/eclipse.wgsl` runs the same.
pub fn cover(cloudiness: f32, layings: [(f32, f32); 2], first_share: f32) -> f32 {
    // ALGORITHM CONSTANT: keeps the quotient from running away where the picture is clear all round.
    const FLOOR: f32 = 0.05;
    let grain = |(cloud, round): (f32, f32)| (cloud + FLOOR) / (round + FLOOR);
    let grains = first_share * grain(layings[0]) + (1.0 - first_share) * grain(layings[1]);
    ((cloudiness + FLOOR) * grains - FLOOR).clamp(0.0, 1.0)
}

/// A picture of real clouds: how much of the ground each place's cloud hides, `0` to `1`, a row at a
/// time from the north, each from `180°` west; twice as many columns as rows.
#[derive(Clone, Debug)]
pub struct Picture {
    width: usize,
    cloud: Vec<f32>,
    /// The mean over each of [`ROUND_COLUMNS`] by half as many blocks.
    round: Vec<f32>,
}

/// How many blocks across the picture's cloudiness round a place is taken over.
///
/// ALGORITHM CONSTANT: `64`, `626 km` at the equator: about a storm's cloud, larger than its grain.
pub const ROUND_COLUMNS: usize = 64;

impl Picture {
    /// From its values.
    ///
    /// # Panics
    ///
    /// If `width` is not a multiple of [`ROUND_COLUMNS`], or there are not `width²/2` values.
    pub fn new(width: usize, cloud: Vec<f32>) -> Self {
        assert_eq!(width % ROUND_COLUMNS, 0);
        assert_eq!(cloud.len(), width * width / 2);
        let block = width / ROUND_COLUMNS;
        let mut round = vec![0.0; ROUND_COLUMNS * ROUND_COLUMNS / 2];
        for (k, value) in cloud.iter().enumerate() {
            round[k / width / block * ROUND_COLUMNS + k % width / block] += value;
        }
        for value in &mut round {
            *value /= (block * block) as f32;
        }
        Self {
            width,
            cloud,
            round,
        }
    }

    fn read(values: &[f32], width: usize, (across, down): (f32, f32)) -> f32 {
        let height = width / 2;
        let (x, y) = (across * width as f32 - 0.5, down * height as f32 - 0.5);
        let (left, top) = (x.floor(), y.floor());
        let at = |dx: i64, dy: i64| {
            let column = (left as i64 + dx).rem_euclid(width as i64) as usize;
            let row = (top as i64 + dy).clamp(0, height as i64 - 1) as usize;
            values[row * width + column]
        };
        let (over, below) = (x - left, y - top);
        (at(0, 0) * (1.0 - over) + at(1, 0) * over) * (1.0 - below)
            + (at(0, 1) * (1.0 - over) + at(1, 1) * over) * below
    }

    /// The cloud in this direction, and the mean of the cloud round there.
    pub fn at(&self, direction: [f32; 3]) -> (f32, f32) {
        let place = on_map(direction);
        (
            Self::read(&self.cloud, self.width, place),
            Self::read(&self.round, ROUND_COLUMNS, place),
        )
    }

    /// How cloudy each place of the clouds' grid is in it.
    fn cloudiness(&self) -> Vec<f32> {
        laid(0.0).into_iter().map(|d| self.at(d).1).collect()
    }

    /// How cloudy each place of the clouds' grid usually is, as far as one picture says: its
    /// cloudiness smoothed over [`CLOUD_USUAL_DEG`] of longitude and latitude.
    fn usual(&self) -> Vec<f32> {
        let (columns, rows) = (ROUND_COLUMNS as i64, ROUND_COLUMNS as i64 / 2);
        let cell = 360.0 / columns as f64;
        let [wide, high] = CLOUD_USUAL_DEG.map(|degrees| degrees / cell);
        let smooth: Vec<f32> = (0..rows * columns)
            .map(|k| {
                let (row, column) = (k / columns, k % columns);
                let (mut sum, mut shares) = (0.0, 0.0);
                for r in 0..rows {
                    for step in -columns / 2..columns / 2 {
                        let (dx, dy) = (step as f64 / wide, (r - row) as f64 / high);
                        let share = (-0.5 * (dx * dx + dy * dy)).exp();
                        let from = r * columns + (column + step).rem_euclid(columns);
                        sum += share * f64::from(self.round[from as usize]);
                        shares += share;
                    }
                }
                (sum / shares) as f32
            })
            .collect();
        laid(0.0)
            .into_iter()
            .map(|d| Self::read(&smooth, ROUND_COLUMNS, on_map(d)))
            .collect()
    }
}

/// What is needed to draw the clouds at one moment, a latitude at a time from the north, each from
/// `180°` west.
#[derive(Clone, Debug, PartialEq)]
pub struct CloudFrame {
    /// For each laying and place, the direction in the picture its air came from, and how cloudy the
    /// place is.
    pub layings: [Vec<[f32; 4]>; 2],
    /// How much of the grain is the first laying's.
    pub first_share: f32,
}

/// The clouds.
#[derive(Clone, Debug)]
pub struct Clouds {
    /// How cloudy each place is.
    pub cloudiness: Vec<f32>,
    /// How cloudy each place usually is.
    usual: Vec<f32>,
    /// Each laying's sources.
    sources: [Vec<[f32; 3]>; 2],
    /// How long each laying has been carried.
    ages_s: [f64; 2],
}

/// The clouds' grid: longitudes and latitudes.
pub const fn cloud_grid() -> (usize, usize) {
    (CLOUD_LONGITUDES, CLOUD_LONGITUDES / 2)
}

/// The latitude of a row and the longitude of a column.
fn place(row: usize, column: usize) -> (f64, f64) {
    let (width, height) = cloud_grid();
    (
        PI * (0.5 - (row as f64 + 0.5) / height as f64),
        TAU * ((column as f64 + 0.5) / width as f64 - 0.5),
    )
}

fn direction(latitude: f64, longitude: f64) -> [f32; 3] {
    let (sin, cos) = latitude.sin_cos();
    [
        (cos * longitude.cos()) as f32,
        (cos * longitude.sin()) as f32,
        sin as f32,
    ]
}

/// The four grid places round a direction, and their shares. Over a pole the next row is the same one,
/// half way round.
fn round_about(direction: [f32; 3]) -> [(usize, f32); 4] {
    let (width, height) = cloud_grid();
    let (across, down) = on_map(direction);
    let across = f64::from(across) * width as f64 - 0.5;
    let down = f64::from(down) * height as f64 - 0.5;
    let (left, top) = (across.floor(), down.floor());
    let (over, below) = ((across - left) as f32, (down - top) as f32);
    let at = |dx: i64, dy: i64| {
        let (mut x, mut y) = (left as i64 + dx, top as i64 + dy);
        if y < 0 || y >= height as i64 {
            y = y.clamp(0, height as i64 - 1);
            x += width as i64 / 2;
        }
        y as usize * width + x.rem_euclid(width as i64) as usize
    };
    [
        (at(0, 0), (1.0 - over) * (1.0 - below)),
        (at(1, 0), over * (1.0 - below)),
        (at(0, 1), (1.0 - over) * below),
        (at(1, 1), over * below),
    ]
}

/// A field of directions, between four of its places by their shares.
fn blended(field: &[[f32; 3]], four: [(usize, f32); 4]) -> [f32; 3] {
    let mut sum = [0.0; 3];
    for (i, share) in four {
        for (s, v) in sum.iter_mut().zip(field[i]) {
            *s += v * share;
        }
    }
    sum
}

impl Clouds {
    /// The clouds of a picture.
    pub fn new(picture: &Picture) -> Self {
        let laid = laid(0.0);
        Self {
            cloudiness: picture.cloudiness(),
            usual: picture.usual(),
            sources: [laid.clone(), laid],
            // The second is laid when the first has had its time.
            ages_s: [CLOUD_LAYING_S, 0.0],
        }
    }

    /// How much of the grain is the first laying's: each comes in as the other goes.
    pub fn first_share(&self) -> f32 {
        let age = self.ages_s[0] / CLOUD_LAYING_S;
        (1.0 - (age - 1.0).abs()).clamp(0.0, 1.0) as f32
    }

    /// Carry the clouds for `step_s` by the air's winds as they are. `random` gives a value in `0..1`.
    ///
    /// Where each place's air came from is found by going back by the wind half way there. Winds are
    /// held as directions in space, not as east and north, which turn about at the poles.
    pub fn step(&mut self, air: &Atmosphere, step_s: f64, mut random: impl FnMut() -> f64) {
        let (width, height) = cloud_grid();
        let grid: &Sphere = &air.sphere;
        let wind = air.wind(1);
        let turn = step_s / air.setup.radius_m;
        // Each place's way in the step, as a share of the radius.
        let mut ways = [0; 3].map(|_| vec![0.0; grid.places()]);
        for (k, (east, north)) in wind.east.iter().zip(&wind.north).enumerate() {
            let sin = grid.sines[k / grid.longitudes];
            let cos = (1.0 - sin * sin).sqrt();
            let longitude = TAU * (k % grid.longitudes) as f64 / grid.longitudes as f64;
            let (across, along) = longitude.sin_cos();
            let out = -north * sin;
            ways[0][k] = turn * (out * along - east * across);
            ways[1][k] = turn * (out * across + east * along);
            ways[2][k] = turn * north * cos;
        }
        let ways: Vec<[f32; 3]> = (0..width * height)
            .map(|k| {
                let (latitude, longitude) = place(k / width, k % width);
                [0, 1, 2].map(|axis| grid.at(&ways[axis], latitude, longitude) as f32)
            })
            .collect();
        let rising = air.rising_pa_s();
        let kept = (-step_s / CLOUD_GATHER_S).exp() as f32;
        let old = self.clone();
        for k in 0..width * height {
            let (latitude, longitude) = place(k / width, k % width);
            let here = direction(latitude, longitude);
            let back =
                |way: [f32; 3], share: f32| [0, 1, 2].map(|axis| here[axis] - share * way[axis]);
            let half_way = blended(&ways, round_about(back(ways[k], 0.5)));
            let four = round_about(back(half_way, 1.0));
            let cloudiness: f32 = four.iter().map(|(i, s)| old.cloudiness[*i] * s).sum();
            let comes_to = gathered(
                f64::from(self.usual[k]),
                grid.at(&rising, latitude, longitude),
            );
            self.cloudiness[k] = cloudiness * kept + comes_to as f32 * (1.0 - kept);
            for (mine, was) in self.sources.iter_mut().zip(&old.sources) {
                let sum = blended(was, four);
                let length = sum.iter().map(|s| s * s).sum::<f32>().sqrt();
                mine[k] = sum.map(|s| s / length);
            }
        }
        for (age, sources) in self.ages_s.iter_mut().zip(&mut self.sources) {
            *age += step_s;
            if *age >= 2.0 * CLOUD_LAYING_S {
                *age -= 2.0 * CLOUD_LAYING_S;
                *sources = laid(TAU * random());
            }
        }
    }

    /// The clouds as they are now, to be drawn.
    pub fn frame(&self) -> CloudFrame {
        let with = |sources: &Vec<[f32; 3]>| {
            sources
                .iter()
                .zip(&self.cloudiness)
                .map(|([x, y, z], c)| [*x, *y, *z, *c])
                .collect()
        };
        CloudFrame {
            layings: [with(&self.sources[0]), with(&self.sources[1])],
            first_share: self.first_share(),
        }
    }
}

/// The picture laid over the globe, turned by `turn_rad` of longitude: each place's source in it.
fn laid(turn_rad: f64) -> Vec<[f32; 3]> {
    let (width, height) = cloud_grid();
    (0..width * height)
        .map(|k| {
            let (latitude, longitude) = place(k / width, k % width);
            direction(latitude, longitude + turn_rad)
        })
        .collect()
}

#[cfg(test)]
#[path = "../../tst/fluid/clouds_tests.rs"]
mod tests;
