//! The constants of [`crate::physics_utils::dimensions`].

use crate::physics_utils::plasma::constants::ELEMENTARY_CHARGE_C;
use crate::physics_utils::relativity::constants::SPEED_OF_LIGHT_M_S;

/// Planck's constant `h`, in joule seconds.
///
/// **Why this value.** Exact: it defines the kilogram (BIPM, *The International System of Units*, 9th edition, 2019, table 1).
///
/// **Used by.** [`HBAR_C_GEV_M`] and [`super::hidden::reduced_planck_mass_gev`].
///
/// **If you change it.** It is a definition, not a choice: every size turned into an energy here would be wrong.
pub const PLANCK_CONSTANT_J_S: f64 = 6.626_070_15e-34;

/// `ħ c`, in gigaelectronvolt metres: what turns a size into an energy.
///
/// **Why this value.** From three exact constants; `1.973 269 804e-16`.
///
/// **Used by.** [`super::hidden::step_gev`] and [`super::hidden::own_scale_gev`].
///
/// **If you change it.** Do not: change what it is made of.
pub const HBAR_C_GEV_M: f64 = PLANCK_CONSTANT_J_S / (2.0 * std::f64::consts::PI)
    * SPEED_OF_LIGHT_M_S
    / (ELEMENTARY_CHARGE_C * 1.0e9);

/// What the ghosts of a string's own surface bring to its central charge. No unit.
///
/// **Why this value.** `-26` (D. Tong, *Lectures on String Theory*, 2009, arXiv:0908.0333, section 5.2.2). Taken from there, not worked out here.
///
/// **Used by.** [`super::strings::critical_dimensions`].
///
/// **If you change it.** Strings would be for another number of dimensions: it is the `26`.
pub const STRING_GHOSTS: f64 = -26.0;

/// What the further ghosts of a superstring bring. No unit.
///
/// **Why this value.** `+11` (Tong, section 5.3.1). Taken from there, not worked out here.
///
/// **Used by.** [`super::strings::critical_dimensions`].
///
/// **If you change it.** The superstring's `10` would be another number.
pub const SUPERSTRING_GHOSTS: f64 = 11.0;
