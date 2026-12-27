//! Constants of the plasma layer: particles, two real tokamaks, and the solver's resolution.
//!
//! The particle constants are CODATA 2018's, as [`crate::physics_utils::physics_constants`]'s are, read
//! 2026-12-26 at <https://physics.nist.gov/cuu/Constants/ArchiveASCII/allascii_2018.txt>.

use super::machine::Tokamak;
use super::orbit::Species;

/// The charge of a proton, in coulombs.
///
/// **Why this value.** Exact: it defines the ampere (CODATA 2018).
///
/// **Used by.** The [`Species`] here, and [`JOULES_PER_KEV`].
///
/// **If you change it.** Do not: it is a definition.
pub const ELEMENTARY_CHARGE_C: f64 = 1.602_176_634e-19;

/// Joules in a kiloelectronvolt, the energy a proton gains across a thousand volts.
///
/// **Why this value.** [`ELEMENTARY_CHARGE_C`] times a thousand volts: exact.
///
/// **Used by.** Every temperature and energy in [`super::fusion`] and [`super::power`].
///
/// **If you change it.** Do not: it is a definition.
pub const JOULES_PER_KEV: f64 = ELEMENTARY_CHARGE_C * 1.0e3;

/// The permeability of empty space `μ₀`, in N/A².
///
/// **Why this value.** CODATA 2018.
///
/// **Used by.** [`super::equilibrium::Equilibrium`]: the field a current makes.
///
/// **If you change it.** Do not: every field and pressure would be wrong.
pub const VACUUM_PERMEABILITY: f64 = 1.256_637_062_12e-6;

/// The energy of an electron at rest, in keV.
///
/// **Why this value.** `mₑc²` with CODATA 2018's `9.109 383 7015e-31 kg`; pinned to it by a test.
///
/// **Used by.** The relativistic part of the bremsstrahlung in [`super::power::Discharge::radiated_w`].
///
/// **If you change it.** Do not.
pub const ELECTRON_REST_KEV: f64 = 510.998_95;

/// A deuterium nucleus: half the fuel.
///
/// **Why this value.** CODATA 2018's deuteron mass.
///
/// **Used by.** Ion orbits ([`super::orbit::Particle`]).
///
/// **If you change it.** Its orbits' radii go as its momentum over its charge.
pub const DEUTERON: Species = Species {
    mass_kg: 3.343_583_772_4e-27,
    charge_c: ELEMENTARY_CHARGE_C,
};

/// A tritium nucleus: the other half.
///
/// **Why this value.** CODATA 2018's triton mass.
///
/// **Used by.** Ion orbits ([`super::orbit::Particle`]).
///
/// **If you change it.** As [`DEUTERON`].
pub const TRITON: Species = Species {
    mass_kg: 5.007_356_744_6e-27,
    charge_c: ELEMENTARY_CHARGE_C,
};

/// A helium nucleus, the alpha particle that deuterium and tritium make and that keeps the plasma
/// hot.
///
/// **Why this value.** CODATA 2018's alpha particle mass.
///
/// **Used by.** Ion orbits ([`super::orbit::Particle`]).
///
/// **If you change it.** As [`DEUTERON`].
pub const ALPHA: Species = Species {
    mass_kg: 6.644_657_335_7e-27,
    charge_c: 2.0 * ELEMENTARY_CHARGE_C,
};

/// A neutron, which carries four fifths of the energy of deuterium and tritium's fusion away.
///
/// **Why this value.** CODATA 2018's neutron mass. No charge: no field turns it.
///
/// **Used by.** Its speed, in the reactor (`projects::fluids::reactor`), and the mass a reaction loses
/// ([`super::particles::mass_lost_kg`]).
///
/// **If you change it.** As [`DEUTERON`].
pub const NEUTRON: Species = Species {
    mass_kg: 1.674_927_498_04e-27,
    charge_c: 0.0,
};

/// The coldest plasma whose reactivity is worked out, in keV.
///
/// **Why this value.** The lower end of Bosch & Hale's fit for deuterium-tritium, as a summary of
/// PROCESS's source gives it; the paper was not read.
///
/// **Used by.** [`super::fusion::Reaction::reactivity_m3_s`]: below it, `0`.
///
/// **If you change it.** Little: at `0.2 keV` deuterium-tritium's is `1e-32 m³/s`, ten powers of ten
/// under its value at `10 keV`.
pub const MIN_REACTIVITY_KEV: f64 = 0.2;

/// The hottest, in keV.
///
/// **Why this value.** The upper end of the same fit, from the same summary.
///
/// **Used by.** [`super::fusion::Reaction::reactivity_m3_s`]: above it, `None`.
///
/// **If you change it.** Higher answers with a fit outside the data it was made from.
pub const MAX_REACTIVITY_KEV: f64 = 100.0;

/// How long a disruption takes to lose the plasma's heat, in seconds for each metre of the minor radius.
///
/// **Why this value.** ITER's is expected to take `1` to `2 ms` (Hollmann et al. (2015), Phys. Plasmas 22, 021802,
/// §II): the middle of that, over its `2 m`. That it goes as the minor radius is Sweeney et al. (2020), §3.1. SPARC's
/// comes to `0.43 ms`, within their `50 µs` to `1 ms`.
///
/// **Used by.** [`super::disruption::Disruption`].
///
/// **If you change it.** Shorter, and the same heat strikes the walls harder.
pub const THERMAL_QUENCH_S_M: f64 = 0.75e-3;

/// How long the current then takes to die, in seconds for each square metre of the plasma's cross-section.
///
/// **Why this value.** The quickest seen in most tokamaks: Sweeney et al. (2020), eq. (3.1), after Eidietis et al.
/// (2017).
///
/// **Used by.** As [`THERMAL_QUENCH_S_M`].
///
/// **If you change it.** Real ones are often slower: up to `150 ms` is wanted for ITER (Hollmann et al., §II), and this gives
/// a quarter of that.
pub const CURRENT_QUENCH_S_M2: f64 = 1.67e-3;

/// How hot a disruption leaves the plasma, in keV.
///
/// **Why this value.** "A few to tens of eV" (Sweeney et al. (2020), §3.2); they take `10` to `20 eV` for
/// SPARC (§3.5).
///
/// **Used by.** As [`THERMAL_QUENCH_S_M`].
///
/// **If you change it.** Nothing much: nothing fuses at either.
pub const DISRUPTED_KEV: f64 = 0.015;

/// The share of its ions a disruption leaves.
///
/// **Why this value.** Next to none, but not nothing, which has no temperature.
///
/// **Used by.** As [`THERMAL_QUENCH_S_M`].
///
/// **If you change it.** At `0` figures in the panel are no numbers.
pub const DISRUPTED_LEFT: f64 = 1.0e-6;

/// The atomic mass unit, in kilograms.
///
/// **Why this value.** CODATA 2018.
///
/// **Used by.** [`super::collisions::critical_energy_kev`], whose fit counts in it.
///
/// **If you change it.** Nothing else here does: the [`Species`] have their own masses.
pub const ATOMIC_MASS_KG: f64 = 1.660_539_066_60e-27;

/// The bremsstrahlung coefficient `C_B`, in `W m³ keV^−½`.
///
/// **Why this value.** Wurzel & Hsu (2022), arXiv:2105.10954, the text after eq. (7).
///
/// **Used by.** [`super::power::Discharge::radiated_w`].
///
/// **If you change it.** The plasma's X-ray losses go with it.
pub const BREMSSTRAHLUNG_W_M3_KEV: f64 = 5.34e-37;

/// `τ_α/τ_E`: how long helium stays in the plasma, over how long heat does, pumped as hard as its divertor
/// was designed for.
///
/// **Why this value.** The mean J. E. Vitela (2004), arXiv:physics/0410118, §3, takes for a tokamak of ITER's
/// design. It is not well known: his paper is about running one without knowing it.
///
/// **Used by.** [`super::particles::Exhaust`]. Pumped harder or less, it stays shorter or longer.
///
/// **If you change it.** Longer, and more helium gathers and crowds out the fuel.
pub const HELIUM_HOLD: f64 = 4.5;

/// `τ_p/τ_α`: how long fuel stays, over how long helium does.
///
/// **Why this value.** The same paper, §2: a constant share.
///
/// **Used by.** As [`HELIUM_HOLD`].
///
/// **If you change it.** Longer, and less fuel has to be put in for as much burned.
pub const FUEL_HOLD: f64 = 0.6;

/// Atoms in a cubic metre of deuterium and tritium ice.
///
/// **Why this value.** `204 kg/m³` for deuterium (Senichenkov et al. (2007), as given by Guth et al. (2025),
/// arXiv:2412.15824, appendix C, read 2026-12-26), over its atom's `2.014 u`. A mix is taken to pack as many.
///
/// **Used by.** [`super::pellet`].
///
/// **If you change it.** A pellet of one size brings more or less fuel.
pub const SOLID_FUEL_ATOMS_M3: f64 = 6.1e28;

/// `λ`: grams a second that boil off a deuterium pellet of `2 mm` radius at `2 keV` and `10²⁰` electrons
/// per cubic metre.
///
/// **Why this value.** Hu et al. (2021), arXiv:2009.02856, eq. (17), after P. Parks.
///
/// **Used by.** [`super::pellet::ablation_per_s`].
///
/// **If you change it.** Less, and pellets go further in.
pub const PELLET_ABLATION_G_S: f64 = 39.0;

/// The share of a pellet that comes out of its guide tube.
///
/// **Why this value.** About a tenth was lost in a mock-up of ITER's curved tube at `300 m/s`: S. K. Combs et al.
/// (2005), "Experimental Study of Pellet Delivery to the ITER Inner Wall through a Curved Guide Tube at
/// Steady-State Pressure", abstract (<https://www.osti.gov/biblio/930822>, read 2026-12-26).
///
/// **Used by.** [`super::particles::Lifecycle::fire`].
///
/// **If you change it.** The rest never reaches the plasma: more has to be shot for as much.
pub const PELLET_ARRIVES: f64 = 0.9;

/// The share of the gas let in at the wall that gets into the plasma.
///
/// **Why this value.** Chosen. What was found says only that it is very little in a machine of ITER's size,
/// whose edge stops nearly all of it: M. Abdou et al. (2021), Nucl. Fusion 61, 013001,
/// doi:10.1088/1741-4326/abbf35, abstract: "extremely poor".
///
/// **Used by.** [`super::particles::Lifecycle`].
///
/// **If you change it.** More, and gas, all deuterium, thins the tritium.
pub const GAS_REACHES: f64 = 0.01;

/// The temperature of the gas under the divertor, in kelvin.
///
/// **Why this value.** `0 °C`, at which a gas flow in `Pa m³/s` counts molecules. The pumps' flow is then the
/// pressure times their speed.
///
/// **Used by.** [`super::particles`].
///
/// **If you change it.** Hotter, the same gas presses more.
pub const GAS_K: f64 = 273.15;

/// Boltzmann's constant, in joules per kelvin.
///
/// **Why this value.** Exact, by the kelvin's definition (CODATA 2018).
///
/// **Used by.** [`super::particles`], and the reactor's panel.
///
/// **If you change it.** Do not.
pub const BOLTZMANN_J_K: f64 = 1.380_649e-23;

/// The longest time heat is taken to stay when working out how long ions do, in seconds.
///
/// **Why this value.** Chosen. The fit for `τ_E` is to hot, heated plasmas, and grows without end as one cools
/// (as the power leaking to `−0.69`), so a dead plasma would keep its ions for ever. This is about three times ITER's
/// as it burns, so it matters only as one dies.
///
/// **Used by.** [`super::particles::Lifecycle`].
///
/// **If you change it.** Shorter empties a cold plasma sooner. Under ITER's own `τ_E` it would change its burn.
pub const LONGEST_HEAT_HOLD_S: f64 = 10.0;

/// The density at which a plasma counts as gone, in electrons per cubic metre: no more leaks out.
///
/// **Why this value.** Chosen: under a hundredth of ITER's.
///
/// **Used by.** [`super::particles::Lifecycle`].
///
/// **If you change it.** Far lower, and the heat comes and goes faster than the steps can follow.
pub const THINNEST_M3: f64 = 5.0e17;

/// How well tungsten conducts heat, hot, in watts a metre and a kelvin.
///
/// **Why this value.** `120` over some `900 K` and before neutrons damage it; it is `170` cold, and falls to about `50` once
/// damaged: S. Möller and A. Terra (2025), "Review of the tungsten thermal conductivity in a fusion power
/// reactor", abstract (<https://indico.frm2.tum.de/event/540/contributions/5397>, read 2026-12-26).
///
/// **Used by.** [`super::vessel`].
///
/// **If you change it.** Less, and the surfaces that face the plasma are hotter.
pub const TUNGSTEN_W_M_K: f64 = 120.0;

/// The heat that warms a cubic metre of tungsten by a kelvin, in joules.
///
/// **Why this value.** `24.27 J/(mol K)` over `183.84 g/mol`, times `19254 kg/m³` (<https://en.wikipedia.org/wiki/Tungsten>, infobox,
/// read 2026-12-26). It is somewhat more when hot.
///
/// **Used by.** [`super::vessel::soaking_surface_c`].
///
/// **If you change it.** More, and uncooled tiles warm more slowly.
pub const TUNGSTEN_HEAT_J_M3_K: f64 = 2.54e6;

/// How much tungsten there is between the plasma and the water, in metres.
///
/// **Why this value.** Chosen: about a centimetre. No figure was found in what could be read.
///
/// **Used by.** [`super::vessel::cooled_surface_c`].
///
/// **If you change it.** Thicker is hotter.
pub const ARMOUR_M: f64 = 0.010;

/// The heat a cooled surface passes to its water, in watts a square metre and a kelvin, the pipe's wall with it.
///
/// **Why this value.** Chosen: with [`ARMOUR_M`] it puts a plate under the `10 MW/m²` ITER's divertor is designed for at some
/// `1100 °C`. No figure was found in what could be read.
///
/// **Used by.** [`super::vessel::cooled_surface_c`].
///
/// **If you change it.** Less is hotter.
pub const WATER_FILM_W_M2_K: f64 = 5.0e4;

/// ITER, at its full `15 MA`.
///
/// **Why this value.** Creely et al. (2020), J. Plasma Phys. 86, 865860502,
/// doi:10.1017/S0022377820001257, Table 1 (its elongation and triangularity at the plasma's edge).
///
/// **Used by.** Nothing yet but the tests: the reactor to be drawn.
///
/// **If you change it.** It is no longer ITER.
pub const ITER: Tokamak = Tokamak {
    major_radius_m: 6.2,
    minor_radius_m: 2.0,
    elongation: 1.85,
    triangularity: 0.48,
    field_t: 5.3,
    current_a: 15.0e6,
};

/// SPARC, the version 2 design.
///
/// **Why this value.** As [`ITER`], the same table.
///
/// **Used by.** The tests, which hold [`super::power`] to its published performance.
///
/// **If you change it.** It is no longer SPARC.
pub const SPARC: Tokamak = Tokamak {
    major_radius_m: 1.85,
    minor_radius_m: 0.57,
    elongation: 1.97,
    triangularity: 0.54,
    field_t: 12.2,
    current_a: 8.7e6,
};

/// Angles about the magnetic axis at which an equilibrium's surfaces are found.
///
/// **Why this value.** ITER's volume is within `5e-4` of a sum round four thousand points of its edge (a test
/// holds it): what is left is at the X-point's corner.
///
/// **Used by.** [`super::equilibrium::Equilibrium`]'s volume, current, pressure and safety factor.
///
/// **If you change it.** The time to build one goes with it.
pub const EQUILIBRIUM_ANGLES: usize = 128;

/// Steps from the axis to the edge in those integrals. Even, for Simpson's rule.
///
/// **Why this value.** As [`EQUILIBRIUM_ANGLES`].
///
/// **Used by.** [`super::equilibrium::Equilibrium::new`].
///
/// **If you change it.** Keep it even, or Simpson's rule is wrong.
pub const EQUILIBRIUM_RADII: usize = 32;

/// Halvings in each search of an equilibrium.
///
/// **Why this value.** `2^−50` of a first bracket about `1` wide: near `f64`'s rounding.
///
/// **Used by.** [`super::equilibrium::Equilibrium`]'s axis and surfaces, and the most tries at its
/// mean pressure.
///
/// **If you change it.** Fewer is faster and coarser; more does nothing.
pub const EQUILIBRIUM_BISECTIONS: usize = 50;

/// How near an equilibrium's mean pressure must come to the one asked for, as a share of it.
///
/// **Why this value.** Far finer than anything known about a real plasma's pressure, and reached in
/// about ten tries.
///
/// **Used by.** [`super::equilibrium::Equilibrium::with_mean_pressure`].
///
/// **If you change it.** Coarser saves a try or two.
pub const PRESSURE_TOLERANCE: f64 = 1.0e-9;

/// Shells the plasma is cut into for its power.
///
/// **Why this value.** Fusion and radiation within `0.1%` of ten times as many (a test holds it).
///
/// **Used by.** [`super::power::Discharge`]'s averages.
///
/// **If you change it.** The time a power balance takes goes with it.
pub const PROFILE_STEPS: usize = 200;

/// Nodes of a field table along `R`.
///
/// **Why this value.** With [`FIELD_TABLE_ROWS`], ITER's nodes are under `2 cm` apart and the field between
/// them is within `1e-4` of the exact one (a test holds it), for `2 MB` on the GPU.
///
/// **Used by.** [`super::tables::FieldTable::new`].
///
/// **If you change it.** The error goes as its inverse square, the memory with it.
pub const FIELD_TABLE_COLUMNS: usize = 256;

/// Nodes of a field table along `Z`.
///
/// **Why this value.** Twice [`FIELD_TABLE_COLUMNS`], as a tokamak's plasma is about twice as tall as wide.
///
/// **Used by.** [`super::tables::FieldTable::new`].
///
/// **If you change it.** As [`FIELD_TABLE_COLUMNS`].
pub const FIELD_TABLE_ROWS: usize = 512;

/// Cells across, and up, the box round the plasma from which places are drawn.
///
/// **Why this value.** Fine enough that the share of the volume inside a place is right to a part in a
/// thousand, and `40 000` cells sort in milliseconds.
///
/// **Used by.** [`super::tables::births`].
///
/// **If you change it.** The time to draw goes as its square.
pub const BIRTH_GRID: usize = 200;

/// Boris steps an ion takes to go once round a field line, where the field is strongest.
///
/// **Why this value.** Boris's step turns an ion by `2 atan(π/n)` for `2π/n`, so at `20` it lags by `0.8%`, and
/// its circle is `1.2%` too wide. That changes neither where it drifts nor its speed.
///
/// **Used by.** [`super::orbit::step_s`].
///
/// **If you change it.** More is truer and slower in proportion; under about `6` the circle is no circle.
pub const STEPS_PER_TURN: f64 = 20.0;

/// How the plasma's current is spread inside it, as its internal inductance `l_i`: more is more in the middle.
///
/// **Why this value.** Within the `0.80` to `1.0` that current rises scaled to ITER's gave (A. C. C. Sips et al. (2014), "Progress in
/// preparing scenarios for ITER operation", revised version of 10 February 2014, §III.B and Fig. 2,
/// <https://pure.mpg.de/rest/items/item_2157577/component/file_2406550/content>, read 2026-12-27). Kept as it is through a pulse,
/// though a real one falls and rises again.
///
/// **Used by.** [`Tokamak::inductance_h`].
///
/// **If you change it.** `0.1` more takes `6 Wb` more to bring ITER's current up.
pub const INTERNAL_INDUCTANCE: f64 = 0.85;

/// The flux a rising current burns in the plasma, over `μ₀ R I`.
///
/// **Why this value.** PROCESS's default (its page "Inductive Plasma Current", read 2026-12-27), after Ejima et al. (1982).
///
/// **Used by.** [`Tokamak::rise_wb`].
///
/// **If you change it.** More, and less is left to burn with.
pub const EJIMA: f64 = 0.4;

/// How far the plasma leans where `95%` of the flux is inside, over how far at its edge.
///
/// **Why this value.** SPARC's `0.45` over `0.54`: Creely et al. (2020), §4 and Table 1.
///
/// **Used by.** [`super::power::Discharge::edge_safety_factor`].
///
/// **If you change it.** Little: the edge's safety factor by a few percent.
pub const EDGE_TRIANGULARITY: f64 = 0.45 / 0.54;

/// The most volts round the ring the coils are taken to give.
///
/// **Why this value.** Chosen. A plasma gone cold resists so much that its current would take more than any coil gives, and would
/// die; here it is held, so what it heats with has to be.
///
/// **Used by.** [`super::power::Discharge::driving`].
///
/// **If you change it.** Only a plasma under a kiloelectronvolt or so is heated otherwise.
pub const MOST_LOOP_V: f64 = 5.0;

/// The share of the power it took to get into H-mode that keeps a plasma there.
///
/// **Why this value.** Chosen, in the middle of the `35` to `70%` measured in DIII-D: D. M. Thomas et al. (1997), "The back transition and
/// hysteresis effects in DIII-D", GA-A22697, abstract (<https://digital.library.unt.edu/ark:/67531/metadc696419/>, read
/// 2026-12-27). TORAX takes `0.8` (its documentation, "pedestal"). Hughes et al. (2020), §2.3: there is no validated projection.
///
/// **Used by.** [`super::power::Discharge::next_mode`].
///
/// **If you change it.** At `1` a plasma at the threshold goes in and out.
pub const H_MODE_KEPT: f64 = 0.5;
