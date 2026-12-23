//! Air's density, viscosity and speed of sound from its temperature and pressure, by the equations
//! of the U.S. Standard Atmosphere, 1976 (NOAA, NASA and USAF; NASA TM-X-74335):
//!
//! - **density**, the ideal gas: `ρ = P M₀ / (R* T)` (its Eq. 42, p. 15);
//! - **dynamic viscosity**, Sutherland's law: `μ = β T^{3/2} / (T + S)` (Eq. 51, p. 19);
//! - **kinematic viscosity** `ν = μ / ρ` (Eq. 52, p. 19);
//! - **speed of sound** `C_s = (γ R* T / M₀)^{1/2}` (Eq. 50, p. 18).
//!
//! The constants are [`crate::physics_utils::physics_constants`]'. The tests reproduce the
//! Standard's sea-level values (its Table 10, p. 20) from them.

use crate::physics_utils::physics_constants::{
    AIR_HEAT_CAPACITY_RATIO, AIR_MOLECULAR_WEIGHT_KG_KMOL, SUTHERLAND_BETA,
    SUTHERLAND_TEMPERATURE_K, UNIVERSAL_GAS_CONSTANT_J_KMOL_K,
};

/// Air's density at `pressure_pa` and `temperature_k`, `kg/m³` (Eq. 42).
pub fn density_kg_m3(pressure_pa: f64, temperature_k: f64) -> f64 {
    pressure_pa * AIR_MOLECULAR_WEIGHT_KG_KMOL / (UNIVERSAL_GAS_CONSTANT_J_KMOL_K * temperature_k)
}

/// Air's dynamic viscosity at `temperature_k`, `Pa·s` (Eq. 51). It does not depend on pressure.
pub fn viscosity_pa_s(temperature_k: f64) -> f64 {
    SUTHERLAND_BETA * temperature_k.powf(1.5) / (temperature_k + SUTHERLAND_TEMPERATURE_K)
}

/// Air's kinematic viscosity, `m²/s` (Eq. 52).
pub fn kinematic_viscosity_m2_s(pressure_pa: f64, temperature_k: f64) -> f64 {
    viscosity_pa_s(temperature_k) / density_kg_m3(pressure_pa, temperature_k)
}

/// The speed of sound in air at `temperature_k`, `m/s` (Eq. 50).
pub fn sound_speed_m_s(temperature_k: f64) -> f64 {
    (AIR_HEAT_CAPACITY_RATIO * UNIVERSAL_GAS_CONSTANT_J_KMOL_K * temperature_k
        / AIR_MOLECULAR_WEIGHT_KG_KMOL)
        .sqrt()
}

#[cfg(test)]
#[path = "../../tst/fluid/air_tests.rs"]
mod tests;
