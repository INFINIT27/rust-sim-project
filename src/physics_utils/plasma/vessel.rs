//! What a burning plasma does to the machine round it: how hot the surfaces that face it get, and how hard a
//! magnetic field pushes on the coil that makes it.
//!
//! A surface that takes `q` watts a square metre is hotter than the water behind it by what it takes to drive
//! that heat through its armour and into the water, `q (d/k + 1/h)`. One with no water behind it only soaks the
//! heat up, and warms as a block with no far side would, by `2 q √(t / π k ρ c)` after `t` seconds.
//!
//! # What is left out
//!
//! Heat spreading sideways, what the neutrons leave in the armour itself, the seconds a cooled tile takes to
//! follow, and how tungsten conducts worse as it warms and as neutrons damage it.

use super::constants::{
    ARMOUR_M, TUNGSTEN_HEAT_J_M3_K, TUNGSTEN_W_M_K, VACUUM_PERMEABILITY, WATER_FILM_W_M2_K,
};

/// The surface over water at `water_c` that takes `heat_w_m2`, in `°C`.
pub fn cooled_surface_c(heat_w_m2: f64, water_c: f64) -> f64 {
    water_c + heat_w_m2 * (ARMOUR_M / TUNGSTEN_W_M_K + 1.0 / WATER_FILM_W_M2_K)
}

/// The surface of a thick tile that began at `start_c` and has taken `heat_w_m2` for `time_s`, in `°C`.
pub fn soaking_surface_c(heat_w_m2: f64, start_c: f64, time_s: f64) -> f64 {
    let stored = std::f64::consts::PI * TUNGSTEN_W_M_K * TUNGSTEN_HEAT_J_M3_K;
    start_c + 2.0 * heat_w_m2 * (time_s / stored).sqrt()
}

/// How much hotter a thick tile's surface is `since_s` after it began to take `heat_w_m2`, which lasted `lasts_s`: as
/// [`soaking_surface_c`] till then, and after it the same less a second one begun as the first ended.
pub fn flashed_rise_c(heat_w_m2: f64, lasts_s: f64, since_s: f64) -> f64 {
    let rise = |time_s: f64| soaking_surface_c(heat_w_m2, 0.0, time_s.max(0.0));
    rise(since_s) - rise(since_s - lasts_s)
}

/// `B²/2μ₀`: how hard a field of `field_t` pushes, in pascals.
pub fn magnetic_pressure_pa(field_t: f64) -> f64 {
    field_t * field_t / (2.0 * VACUUM_PERMEABILITY)
}

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/vessel_tests.rs"]
mod tests;
