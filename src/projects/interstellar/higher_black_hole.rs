//! `experiment_15` — a black hole that may have more dimensions than ours, and our space moving past it.
//!
//! The formulas are in [`crate::physics_utils::dimensions::holes`], where the bodies go is in [`crate::core::higher_hole`], and the drawing is in [`crate::render::higher_hole_view`].
//!
//! # What moves
//!
//! **The larger space is filled, and stays as it is. Our space is one whole slice of it, and moves through it.** So everything seen changes as it moves, from one end of the sky to the other: the hole, the stars ([`crate::render::higher_hole_sky`]) and whatever is placed are each at their own place along the hidden direction. Nothing is carried along with our space but the eye. That is the only picture of it used here: were all that is in our space carried along, every slice would be the same, the hole would be a long tube, and nothing would be seen to change.
//!
//! It moves as a sheet of paper moves past a ball, and who lives on the sheet sees a dot come out of nothing, grow to a disc, shrink and be gone. Whoever looks moves it, to any point of its way past the hole and back again, or lets it go by itself. With four dimensions there is no hidden direction, and our space stays where it is.
//!
//! # What is chosen
//!
//! - **The hole is as large in every number of dimensions**, as large as Sgr A* would be if it did not turn. How strong gravity is with more dimensions depends on what is not known, so the same mass would not say how large it is.
//! - The further dimensions are as large as ours. Any rolled up smaller than the hole would leave it as it is with four ([`crate::physics_utils::dimensions::hidden`]).
//! - It does not turn.
//! - Nothing falls into it unless it is placed there. Balls let go in our space were tried and taken out: that they fell out of it along the hidden direction takes for granted that things can leave our space, which many theories with more dimensions deny, and took the eye from our space as it moves.
//! - The stars are made up: nothing is known of what would be along a hidden direction.

use crate::constants::METRES_PER_UNIT;
use crate::core::higher_hole::HigherHole;
use crate::core::scene::{Aabb, Scene, Vec3};
use crate::physics_utils::relativity::gravity::schwarzschild_radius;
use crate::projects::interstellar::catalog::{BodyNames, Experiment, ExperimentId, ExperimentSpec};
use crate::projects::interstellar::constants::{
    DEFAULT_HIGHER_HOLE_DIMENSIONS, DEFAULT_RANDOM_SEED, HIGHER_HOLE_CAMERA_HORIZONS,
    HIGHER_HOLE_DIMENSIONS_RANGE, HIGHER_HOLE_FRAMED_HORIZONS, HIGHER_HOLE_SLIDE_RANGE,
    HIGHER_HOLE_TIME_SCALE, SGR_A_STAR_MASS_KG,
};

/// How many dimensions there are and where our space is, as set in `config/higher_hole.toml` and the menu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HigherHoleSettings {
    /// The dimensions of space and time together.
    pub dimensions: u32,
    /// Whether our space moves past the hole along a hidden direction by itself, to and fro. Does nothing with four dimensions.
    pub sweep: bool,
    /// How far beside the hole's middle our space is while it does not move, in horizons. Nought with four dimensions.
    pub slide: f64,
}

impl Default for HigherHoleSettings {
    fn default() -> Self {
        Self {
            dimensions: DEFAULT_HIGHER_HOLE_DIMENSIONS,
            sweep: false,
            slide: 0.0,
        }
    }
}

impl HigherHoleSettings {
    /// Whether each is within its range, or which is not.
    pub fn check(&self) -> Result<(), String> {
        let (low, high) = HIGHER_HOLE_DIMENSIONS_RANGE;
        if !(low..=high).contains(&self.dimensions) {
            return Err(format!(
                "`dimensions` must be from {low} to {high}, got {}",
                self.dimensions
            ));
        }
        let (low, high) = HIGHER_HOLE_SLIDE_RANGE;
        if !(low..=high).contains(&self.slide) {
            return Err(format!(
                "`slide` must be from {low} to {high}, got {}",
                self.slide
            ));
        }
        Ok(())
    }

    /// Whether there is a hidden direction to move our space along.
    pub fn can_slide(&self) -> bool {
        self.dimensions > 4
    }

    /// The same with our space put at `slide`, as far as it may go, and staying there. With four dimensions it stays where it is.
    pub fn moved_to(self, slide: f64) -> Self {
        if !self.can_slide() {
            return self;
        }
        let (low, high) = HIGHER_HOLE_SLIDE_RANGE;
        Self {
            sweep: false,
            slide: slide.clamp(low, high),
            ..self
        }
    }

    /// The same with our space, now at `slide`, stopped there if it moves, and moving if not. With four dimensions it goes on to five, to have a direction to move along.
    pub fn stopped_or_moving(self, slide: f64) -> Self {
        Self {
            sweep: !(self.sweep && self.can_slide()),
            slide,
            dimensions: self.dimensions.max(5),
        }
    }

    /// The same with one dimension more, and four after the most.
    pub fn next(self) -> Self {
        let (low, high) = HIGHER_HOLE_DIMENSIONS_RANGE;
        let dimensions = if self.dimensions >= high {
            low
        } else {
            self.dimensions + 1
        };
        Self { dimensions, ..self }
    }
}

/// How large the horizon is, in world units: that of Sgr A* if it did not turn.
pub fn horizon_units() -> f64 {
    schwarzschild_radius(SGR_A_STAR_MASS_KG).map_or(1.0, |metres| metres / METRES_PER_UNIT)
}

/// Whether `spec` is this experiment.
pub fn is_higher_hole(spec: &ExperimentSpec) -> bool {
    spec.id == ExperimentId::HigherBlackHole
}

/// Give `scene` the hole of `settings`, with our space where they say. What else is in it stays.
///
/// Settings out of range change nothing.
pub fn set_hole(scene: &mut Scene, settings: &HigherHoleSettings) {
    if settings.check().is_err() {
        return;
    }
    scene.higher_hole = Some(HigherHole::new(horizon_units(), settings.dimensions));
    if settings.can_slide() {
        scene.slide_to(settings.slide);
    }
}

/// `experiment_15`: see the module docs.
pub fn higher_black_hole() -> Experiment {
    let horizon = horizon_units() as f32;
    let framed = HIGHER_HOLE_FRAMED_HORIZONS * horizon;
    let mut scene = Scene::empty(Aabb {
        min: Vec3::splat(-framed),
        max: Vec3::splat(framed),
    });
    set_hole(&mut scene, &HigherHoleSettings::default());
    Experiment {
        scene,
        spec: ExperimentSpec {
            id: ExperimentId::HigherBlackHole,
            seed: DEFAULT_RANDOM_SEED,
            time_scale: HIGHER_HOLE_TIME_SCALE,
            camera_position_units: HIGHER_HOLE_CAMERA_HORIZONS * horizon,
            camera_target_units: Vec3::ZERO,
            framed_radius_units: framed,
            trail_length_units: None,
            // A flight is planned under Newton's gravity, in three dimensions of space.
            launches: false,
            general_lighting: true,
        },
        names: BodyNames::default(),
    }
}

#[cfg(test)]
#[path = "../../../tst/projects/interstellar/higher_black_hole_tests.rs"]
pub(crate) mod tests;
