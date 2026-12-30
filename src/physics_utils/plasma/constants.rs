//! Constants of the plasma layer: particles, two real tokamaks, and the solver's resolution.
//!
//! The particle constants are CODATA 2018's, as [`crate::physics_utils::physics_constants`]'s are, read
//! 2026-12-26 at <https://physics.nist.gov/cuu/Constants/ArchiveASCII/allascii_2018.txt>.

use super::conversion::{Cycle, Route};
use super::edge::OuterLeg;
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
/// doi:10.1017/S0022377820001257, Table 1 (its elongation and triangularity at the plasma's edge). The room before its coils is that of the model it is drawn with; `1.10 m` in T. Auclair et al. (2026), arXiv:2606.07201,
/// Table 2 (read 2026-12-27).
///
/// **Used by.** Nothing yet but the tests: the reactor to be drawn.
///
/// **If you change it.** It is no longer ITER.
pub const ITER: Tokamak = Tokamak {
    major_radius_m: 6.2,
    minor_radius_m: 2.0,
    elongation: 1.85,
    triangularity: 0.48,
    gap_m: 1.08,
    leg: SHORT_LEG,
    field_t: 5.3,
    coils: 18,
    current_a: 15.0e6,
    coils_twist: 0.0,
    needs_current: true,
    loses_helium: 0.0,
};

/// SPARC, the version 2 design.
///
/// **Why this value.** As [`ITER`], the same table; the room before its coils from Auclair et al. as there.
///
/// **Used by.** The tests, which hold [`super::power`] to its published performance.
///
/// **If you change it.** It is no longer SPARC.
pub const SPARC: Tokamak = Tokamak {
    major_radius_m: 1.85,
    minor_radius_m: 0.57,
    elongation: 1.97,
    triangularity: 0.54,
    gap_m: 0.18,
    leg: SHORT_LEG,
    field_t: 12.2,
    coils: 18,
    current_a: 8.7e6,
    coils_twist: 0.0,
    needs_current: true,
    loses_helium: 0.0,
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

/// Places at which each smooth stretch of the plasma is looked at for its power: Gauss and Legendre's.
///
/// **Why this value.** Every average is then within `0.02%` of twenty thousand even shells (a test holds it to `0.1%`), at a twenty-fifth of the work of the two hundred there
/// were. Twelve come within `0.001%`.
///
/// **Used by.** [`super::power::Discharge`]'s averages. There are two stretches while a crash has flattened the core, one otherwise.
///
/// **If you change it.** The time a power balance takes goes with it.
pub const PROFILE_NODES: usize = 8;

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

/// How much of the way from flat to twice as peaked as usual the core's temperature goes between two crashes.
///
/// **Why this value.** So that SPARC's fusion power varies by `9%` over a sawtooth, at the `7.3 keV` published for it: P. Rodriguez-Fernandez et al. (2020), J. Plasma
/// Phys. 86, 865860503, §3, Fig. 7, have about `10%` (a test holds it to that). It varies less in a hotter plasma, and at `11 keV` hardly. Half of it either side of the usual profile, which so stays
/// the average. ITER's is taken to be as deep.
///
/// **Used by.** [`super::instabilities::Sawteeth::core`].
///
/// **If you change it.** At `2` a crash leaves the core quite flat.
pub const CRASH_DEPTH: f64 = 1.0;

/// The most of the volume a crash is taken to mix.
///
/// **Why this value.** Chosen: the edge is not the core's to mix. Neither machine as it is run comes to it.
///
/// **Used by.** [`super::instabilities::Sawteeth::core`].
///
/// **If you change it.** Only a plasma with too much current for its field crashes otherwise.
pub const MOST_MIXED: f64 = 0.8;

/// The share of the heat leaking across an H-mode plasma's edge that goes in bursts.
///
/// **Why this value.** Chosen, in the middle of the `20` to `40%` A. W. Leonard et al. (1997), "The impact of ELMs on the ITER divertor",
/// GA-A22860, abstract, found in five tokamaks (<https://digital.library.unt.edu/ark:/67531/metadc690022/>). A. Kirk (2015),
/// arXiv:1503.08981, §4, has `0.3` to `0.4` of the heating. Both read 2026-12-27.
///
/// **Used by.** [`super::instabilities`], [`super::particles::Lifecycle`].
///
/// **If you change it.** More, and they come as much oftener. How well the plasma holds its heat on the whole stays.
pub const BURST_POWER: f64 = 0.3;

/// How hot the plasma is taken to be at the top of its edge's step in H-mode, in keV.
///
/// **Why this value.** Chosen, between the `3.9` of SPARC's and the `5` of ITER's that Perillo et al. (2026), arXiv:2608.21179, §3.2,
/// put into their fit.
///
/// **Used by.** [`super::instabilities::natural_share`].
///
/// **If you change it.** Nothing to speak of: it goes in as its `0.03`rd power.
pub const EDGE_STEP_KEV: f64 = 4.5;

/// The heat a blanket adds for each neutron it catches, in keV.
///
/// **Why this value.** `⁶Li + n → ⁴He + T` gives `4.78 MeV`: V. Goel, S. Aslam and S. Dua (2023), "Optimization of Tritium Breeding
/// Ratio in a DT and DD Submersion Tokamak Fusion Reactor", arXiv:2310.00220, eq. (5), read 2026-12-27.
///
/// **Used by.** [`super::plant::Plant::yields`].
///
/// **If you change it.** A plant's heat goes with it: this is a quarter as much again as fusion's own.
pub const BREEDING_KEV: f64 = 4_780.0;

/// How long until half of some tritium has decayed, in seconds.
///
/// **Why this value.** `12.3` years: M. E. Sawan and M. A. Abdou (2005), "Physics and Technology Conditions for Attaining Tritium
/// Self-Sufficiency for the D-T Fuel Cycle", UWFDM-1273, §3.1 (<https://fti.neep.wisc.edu/fti.neep.wisc.edu/pdf/fdm1273.pdf>), read
/// 2026-12-27.
///
/// **Used by.** [`super::plant::Yield::most_stock_kg`].
///
/// **If you change it.** The largest stock a plant could build up goes as it.
pub const TRITIUM_HALF_LIFE_S: f64 = 12.3 * 365.25 * 86_400.0;

/// The share of what untrapped electrons would let lower hybrid waves drive that is left, with some of them trapped.
///
/// **Why this value.** B. N. Sorbom et al. (2015), arXiv:1409.3540, §3.4 (read 2026-12-27): `0.4` in ARC by a calculation that follows the waves, where the
/// plain estimate gives some `0.5`, "because of trapped particle effects" at `0.6` of the way out.
///
/// **Used by.** [`Discharge::waves_drive_a_w_m2`](super::power::Discharge::waves_drive_a_w_m2).
///
/// **If you change it.** The current waves drive goes with it. Waves that stop further out meet more trapped electrons, and drive less.
pub const WAVES_UNTRAPPED: f64 = 0.4 / 0.5;

/// Atoms knocked out of place in a steel first wall (dpa) for each megawatt-year of neutrons through a square metre of it.
///
/// **Why this value.** D. Stork et al. (2014), "Developing Structural, High-heat flux and Plasma Facing Materials for a near-term DEMO Fusion Power Plant:
/// the EU Assessment", arXiv:1408.3546, §2 (read 2026-12-27): `2 MW yr/m²` is "equivalent to" some `20 dpa`.
///
/// **Used by.** [`super::endurance`].
///
/// **If you change it.** The wall's years go as one over it.
pub const STEEL_DPA_MW_YEAR: f64 = 10.0;

/// How much more neutrons there are where they are most than on average.
///
/// **Why this value.** Stork et al., as [`STEEL_DPA_MW_YEAR`], §4.1: `±20%` round the plasma's cross-section.
///
/// **Used by.** [`super::endurance`].
///
/// **If you change it.** As [`STEEL_DPA_MW_YEAR`].
pub const NEUTRONS_PEAK: f64 = 1.2;

/// How much damage (dpa) a first wall of today's steel is to stand, and one of the steel hoped for.
///
/// **Why this value.** Stork et al., as [`STEEL_DPA_MW_YEAR`], §2: DEMO's first blanket and its second.
///
/// **Used by.** [`super::endurance`].
///
/// **If you change it.** The wall's years go as it.
pub const STEEL_BEARS_DPA: [f64; 2] = [20.0, 50.0];

/// The tungsten a second's strike wears off a divertor's plates in a year of burning, in metres, kept cool and clean, and not.
///
/// **Why this value.** `1 mm`: the limit Stork et al., as [`STEEL_DPA_MW_YEAR`], figure 7, design to, which takes a plasma of `5 eV` or less before the plates.
/// `10 mm`: T. N. Todd (2013), "Pulsed DEMO design assessment studies", arXiv:1308.6727, §III, if it is hot and carries much else than fuel. Both read 2026-12-27.
///
/// **Used by.** [`super::endurance`].
///
/// **If you change it.** The plates' years go as one over it. How hot the plasma is before the plates is not reckoned here, so which of the two holds is not known.
pub const PLATES_LOSE_M_YEAR: [f64; 2] = [1.0e-3, 10.0e-3];

/// How thick the tungsten on the plates can be, in metres.
///
/// **Why this value.** The least of Stork et al.'s `3.5` to `4.8 mm`, §6.2.2, as [`STEEL_DPA_MW_YEAR`]: thicker, its face gets too hot.
///
/// **Used by.** [`super::endurance`].
///
/// **If you change it.** The plates' years go as it.
pub const PLATES_THICK_M: f64 = 3.5e-3;

/// The tritium a plant needs before it can begin, in kilograms for each watt of fusion.
///
/// **Why this value.** `1 kg` for `100 MW`: M. Abdou et al. (2021), Nucl. Fusion 61, 013001, abstract (<https://www.osti.gov/biblio/1787501>, read 2026-12-27; the
/// paper itself could not be). It goes as the power, and is some `3` times less if the fuel is cleaned within hours and a fiftieth of it burns: `11 kg` for `3 GW`.
///
/// **Used by.** [`super::endurance`].
///
/// **If you change it.** As much more tritium must be found, and it takes as much longer to make it again.
pub const TRITIUM_TO_BEGIN_KG_W: f64 = 1.0e-8;

/// The density at the plasma's very edge, over its average along a line.
///
/// **Why this value.** M. Muraca et al. (2026), "Core-edge integrated modeling of ARC", arXiv:2606.09359, §4 (read 2026-12-27), take `0.4` of that just inside. That it is `0.4` of the
/// average along a line too is **chosen**.
///
/// **Used by.** [`Discharge::neon_asked`](super::power::Discharge::neon_asked).
///
/// **If you change it.** Nothing in how two machines compare.
pub const EDGE_DENSITY: f64 = 0.4;

/// Heat taken out by water, as in the EU's DEMO.
///
/// **Why this value.** L. Barucca et al. (2022), "Maturation of Critical Technologies for the DEMO Balance of Plant Systems" (<https://iris.uniroma1.it/>, read 2026-12-27): water at `295` to
/// `328 °C` makes steam of `299 °C` (Table 3); its pumps take `33.2 MW` for `2260.4 MW` of heat (Tables 1 and 2). The room is EU-DEMO's: T. Auclair et al. (2026), arXiv:2606.07201, Table 2.
///
/// **Used by.** [`super::conversion`], `fluids::reactor_design`.
///
/// **If you change it.** Hotter water needs more pressure: it is `15.5 MPa` as it is.
pub const ROUTE_WATER: Route = Route {
    cycle: Cycle::WaterSteam,
    turbine_c: 299.0,
    pumps: 33.2 / 2260.4,
    blanket_m: 1.82,
};

/// Heat taken out by helium, as in the EU's other DEMO.
///
/// **Why this value.** Helium leaves the blanket at `500 °C`, and steam gets within `20` of that: Kovari et al. (2016), arXiv:1601.06147, §7.1 and Table 4. Its pumps take `110.7 MW` for `2366.2 MW`
/// of heat: Barucca et al., as [`ROUTE_WATER`], Tables 1 and 6. The room as there.
///
/// **Used by.** As [`ROUTE_WATER`].
///
/// **If you change it.** Hotter helium needs a better steel than today's.
pub const ROUTE_HELIUM: Route = Route {
    cycle: Cycle::HeliumSteam,
    turbine_c: 480.0,
    pumps: 110.7 / 2366.2,
    blanket_m: 1.82,
};

/// Heat taken out by molten salt, which is the blanket too, as in ARC.
///
/// **Why this value.** ARC's salt leaves at `900 K`: B. N. Sorbom et al. (2015), arXiv:1409.3540, abstract, and carbon dioxide gets within `20 K` of that (Kovari et al., as [`ROUTE_HELIUM`]). That gives
/// `0.44`; ARC, with a simple helium turbine, reckons `0.40`. What its pumps take was not found: water's is **taken**. ARC's room, `0.89 m`, is in Auclair et al., as [`ROUTE_WATER`]; behind so little
/// its coils last `9` years of full power, at ten times our neutrons.
///
/// **Used by.** As [`ROUTE_WATER`].
///
/// **If you change it.** ARC's bolder versions have salt at `1100` and `1200 K`.
pub const ROUTE_SALT: Route = Route {
    cycle: Cycle::CarbonDioxide,
    turbine_c: 607.0,
    pumps: 33.2 / 2260.4,
    blanket_m: 0.89,
};

/// A short outer leg to the divertor, as ITER's.
///
/// **Why this value.** ITER's in this sandbox's own field of it: a test holds it.
///
/// **Used by.** [`OuterLeg::relief`], and every machine but our later ones.
///
/// **If you change it.** Longer or further out, and a long leg gains less over it.
pub const SHORT_LEG: OuterLeg = OuterLeg {
    length: 0.6,
    outwards: 0.3,
};

/// A long outer leg to the divertor, as ARC's.
///
/// **Why this value.** A. Q. Kuang et al. (2018), "Conceptual design study for heat exhaust management in the ARC fusion pilot plant", arXiv:1809.10555, §2 and §5 (read 2026-12-27): it is some `1.5 m` long and goes
/// from `2.9 m` out to `3.7`, for a plasma `1.13 m` in half width (Sorbom et al. (2015), arXiv:1409.3540). It was carved out of the salt round the vessel, with no larger coils. Here over that half width.
///
/// **Used by.** `fluids::reactor`.
///
/// **If you change it.** Further out does more than longer.
pub const LONG_LEG: OuterLeg = OuterLeg {
    length: 1.5 / 1.13,
    outwards: (3.7 - 2.9) / 1.13,
};

/// The halo current where it is strongest round the ring, over the plasma's: what goes through the vessel and the divertor when a lost plasma drifts into them.
///
/// **Why this value.** What ITER's divertor and vessel were designed for: `0.29` of the plasma's current, twice as strong at its worst as on the average. ITER, *Plant Description Document*, G A0 FDR 1 01-07-13 R1.0 (2001),
/// ch. 2.4, §2.4.6, and ch. 2.2, Table 2.2-7 (`0.435` is three quarters of it); read 2026-12-27.
///
/// **Used by.** [`halo_a`](super::structure::halo_a).
///
/// **If you change it.** Every load but the coils' goes with it. ARC's designers take `0.4` twice as strong: Sorbom et al. (2015), arXiv:1409.3540, §5.5.1.
pub const HALO_SHARE: f64 = 0.29 * 2.0;

/// How much harder that is to bear for coming all at once.
///
/// **Why this value.** The "dynamic loading factor" of ITER's cassettes: as [`HALO_SHARE`], ch. 2.4, Table 2.4-1.
///
/// **Used by.** `fluids::reactor_frame`.
///
/// **If you change it.** ITER's vessel has `1.4` for the push sideways on its feet: ch. 2.2, §2.2.7.3.3.
pub const HALO_SHAKES: f64 = 1.2;

/// The most strain there may be in what carries the divertor, pulled and bent together, in pascals.
///
/// **Why this value.** That of ITER's cassettes, forged 316L(N) steel at `200 °C`, in an event that is not likely: as [`HALO_SHARE`], ch. 2.4, Table 2.4-1. Ours are **taken** to be of the same steel, and cooled by water as ITER's are.
///
/// **Used by.** `fluids::reactor_frame`.
///
/// **If you change it.** Hotter steel bears less.
pub const CARRIER_MAY_PA: f64 = 240.0e6;

/// The most there may be of what bears no load but only keeps a part from growing or being moved, with all the rest, in pascals.
///
/// **Why this value.** As [`CARRIER_MAY_PA`]: "primary + secondary", at `350 °C`.
///
/// **Used by.** `fluids::reactor_frame`'s tests: how far a carrier's rails may be moved apart.
///
/// **If you change it.** They may be moved further, or less far.
pub const CARRIER_MOVED_MAY_PA: f64 = 340.0e6;

/// The most strain there may be right through the vessel's wall, in pascals.
///
/// **Why this value.** That of ITER's, 316L(N) steel at `150 °C`, in an event that is not likely: as [`HALO_SHARE`], ch. 2.2, Table 2.2-10.
///
/// **Used by.** `fluids::reactor_frame`.
///
/// **If you change it.** `147 MPa` is what it may be every day.
pub const VESSEL_WALL_MAY_PA: f64 = 176.0e6;

/// The most strain there may be right through a toroidal coil's inner leg, in pascals.
///
/// **Why this value.** That of ITER's case where it is not bent ("Pm"): as [`COIL_CASE_MAY_PA`]. ITER's own bears `520 MPa` of it.
///
/// **Used by.** `fluids::reactor_frame`.
///
/// **If you change it.** As [`COIL_CASE_MAY_PA`].
pub const COIL_LEG_MAY_PA: f64 = 667.0e6;

/// How hard the case of ITER's inner legs is strained right through, at the field it was made for, in pascals.
///
/// **Why this value.** As published: as [`COIL_LEG_MAY_PA`].
///
/// **Used by.** `fluids::reactor_frame`.
///
/// **If you change it.** The formula our own are reckoned by ([`inner_leg_strained_pa`](super::coils::inner_leg_strained_pa)) gives `265 MPa` for it, half of this: it takes ITER's winding for thinner than it is.
pub const ITER_COIL_LEG_PA: f64 = 520.0e6;

/// The most strain there may be in a toroidal coil's case, pulled and bent together, in pascals.
///
/// **Why this value.** That of ITER's, of strengthened stainless steel at `4 K`: as [`HALO_SHARE`], ch. 2.1, Table 2.1.2-2. Pulled alone, `667 MPa`.
///
/// **Used by.** `fluids::reactor_frame`.
///
/// **If you change it.** Our coils may be warmer, and their steel then a little weaker: that is not reckoned.
pub const COIL_CASE_MAY_PA: f64 = 867.0e6;

/// How stiff stainless steel is: its Young's modulus, in pascals.
///
/// **Why this value.** As T. Auclair et al. (2026), arXiv:2606.07201, take it for 316L (read 2026-12-27).
///
/// **Used by.** `fluids::reactor_frame`'s tests, with [`moved_apart_pa_m`](super::structure::moved_apart_pa_m).
///
/// **If you change it.** Stiffer, a carrier bears less being moved.
pub const STEEL_YOUNGS_PA: f64 = 200.0e9;

/// How much it narrows for being drawn out: its Poisson's ratio.
///
/// **Why this value.** As [`STEEL_YOUNGS_PA`]: the usual for steel, **taken**, not looked up.
///
/// **Used by.** `fluids::reactor_frame`: how stiff steel is against shear.
///
/// **If you change it.** Between `0.25` and `0.35` nothing changes by a twentieth.
pub const STEEL_POISSON: f64 = 0.3;

/// The ten numbers of the line along which water and its steam are together.
///
/// **Why this value.** Table 34 of IAPWS R7-97(2012), "Industrial Formulation 1997 for the Thermodynamic Properties of Water and Steam", §8 (read 2026-12-28).
///
/// **Used by.** [`boils_c`](crate::physics_utils::plasma::water::boils_c).
///
/// **If you change it.** Water boils elsewhere than it does.
pub const BOILS_N: [f64; 10] = [
    0.116_705_214_527_67e4,
    -0.724_213_167_032_06e6,
    -0.170_738_469_400_92e2,
    0.120_208_247_024_70e5,
    -0.323_255_503_223_33e7,
    0.149_151_086_135_30e2,
    -0.482_326_573_615_91e4,
    0.405_113_405_420_57e6,
    -0.238_555_575_678_49,
    0.650_175_348_447_98e3,
];

/// From what pressure to what there is such a line, in pascals.
///
/// **Why this value.** The range of validity of eq. (31) of the same release, §8.2: from `273.15 K` to the critical point.
///
/// **Used by.** [`boils_c`](crate::physics_utils::plasma::water::boils_c).
///
/// **If you change it.** It answers where the release does not vouch for it.
pub const BOILS_FROM_TO_PA: (f64, f64) = (611.213, 22.064e6);

/// The edge of the stellarator's plasma: waves `(n, m, r, z)` of `R = Σ r cos (mθ − 2nφ)`, `Z = Σ z sin (mθ − 2nφ)`, over its major radius.
///
/// **Why this value.** The precisely quasi-axisymmetric shape of M. Landreman and E. Paul (2021), "Magnetic fields with precise quasisymmetry for plasma confinement", arXiv:2108.03711, as in simsopt's
/// `tests/test_files/input.LandremanPaul2021_QA` (<https://github.com/hiddenSymmetries/simsopt>, read 2026-12-28), but for its waves of `m = 5` and more, all under a ten-thousandth, and to five decimals. Its ring is six times as far round as its
/// plasma is wide across its half, and its twist is published as `0.423` in the middle and `0.416` at the edge.
///
/// **Used by.** [`edge_m`](super::stellarator::edge_m).
///
/// **If you change it.** Coils have to be found for it anew: [`STELLARATOR_COILS`].
pub const STELLARATOR_EDGE: [(f64, f64, f64, f64); 45] = [
    (0.0, 0.0, 1.00000, 0.0),
    (1.0, 0.0, 0.16357, -0.12537),
    (2.0, 0.0, 0.01153, -0.01143),
    (3.0, 0.0, 0.00017, -0.00018),
    (4.0, 0.0, -0.00004, 0.00006),
    (5.0, 0.0, -0.00001, 0.00001),
    (-4.0, 1.0, 0.00006, 0.00008),
    (-3.0, 1.0, 0.00118, 0.00088),
    (-2.0, 1.0, 0.00612, 0.00692),
    (-1.0, 1.0, 0.03696, 0.03358),
    (0.0, 1.0, 0.16588, 0.21539),
    (1.0, 1.0, -0.10888, 0.08004),
    (2.0, 1.0, -0.02129, 0.01942),
    (3.0, 1.0, -0.00230, 0.00204),
    (4.0, 1.0, -0.00003, 0.00010),
    (-4.0, 2.0, 0.00005, 0.00003),
    (-3.0, 2.0, -0.00002, 0.00009),
    (-2.0, 2.0, 0.00065, 0.00040),
    (-1.0, 2.0, 0.00003, -0.00133),
    (0.0, 2.0, 0.01583, 0.01561),
    (1.0, 2.0, 0.02547, 0.00008),
    (2.0, 2.0, 0.00359, -0.00716),
    (3.0, 2.0, 0.00202, -0.00162),
    (4.0, 2.0, 0.00013, -0.00021),
    (5.0, 2.0, 0.00001, 0.0),
    (-4.0, 3.0, -0.00003, -0.00001),
    (-3.0, 3.0, -0.00007, -0.00011),
    (-2.0, 3.0, 0.00019, 0.00020),
    (-1.0, 3.0, -0.00095, -0.00119),
    (0.0, 3.0, 0.00068, 0.00207),
    (1.0, 3.0, 0.00013, 0.00145),
    (2.0, 3.0, 0.00012, 0.00175),
    (3.0, 3.0, -0.00088, 0.00043),
    (4.0, 3.0, -0.00008, 0.00014),
    (5.0, 3.0, -0.00001, 0.00001),
    (-4.0, 4.0, 0.0, -0.00001),
    (-3.0, 4.0, 0.00001, 0.0),
    (-2.0, 4.0, -0.00009, -0.00002),
    (-1.0, 4.0, 0.00023, -0.00003),
    (0.0, 4.0, -0.00032, 0.00009),
    (1.0, 4.0, 0.00033, -0.00002),
    (2.0, 4.0, 0.00037, 0.00004),
    (3.0, 4.0, 0.00014, -0.00001),
    (4.0, 4.0, 0.00001, -0.00007),
    (5.0, 4.0, 0.00001, 0.0),
];

/// The six kinds of coil that make that shape's field: for each, `x`, `y` and `z` as `c₀ + Σ c₂ₘ₋₁ cos mt + c₂ₘ sin mt`, over the major radius. Three more of each stand where the shape's symmetry has them.
///
/// **Why this value.** Found here, 2026-12-28, by a Levenberg–Marquardt search after the example of simsopt (`examples/2_Intermediate/stage_two_optimization.py`): the least field across the plasma's edge (`0.14%` of the field there, `0.45%` at its worst place), for coils up to `3.4` major radii round, their middle `0.196` or more from the
/// plasma, `0.137` or more from the next, and bent no tighter than about a ninth. A first set, of sixteen coils `4.6` round, held nearly twice the energy (`542 GJ` for `292` at `13 m` and `8.6 T`); a second, truer to `0.20%` only, let a sixth of the helium's energy out for this one's tenth.
///
/// **Used by.** [`coils`](super::stellarator::coils).
///
/// **If you change it.** Longer, and the field is truer but holds more energy, for which there has to be more steel.
#[rustfmt::skip]
pub const STELLARATOR_COILS: [[[f64; 15]; 3]; 6] = [
    [
        [1.22648, 0.38077, 0.03361, 0.05136, 0.00831, -0.05738, -0.02838, 0.00419, 0.00201, 0.02552, 0.01433, 0.00762, 0.00042, 0.00122, 0.00074],
        [0.13769, 0.08769, -0.14383, -0.02453, 0.05550, -0.00877, -0.01101, 0.01817, -0.01135, -0.00150, -0.00009, -0.01340, 0.00289, 0.00795, -0.00104],
        [0.03545, -0.05463, 0.52700, -0.02254, 0.06776, 0.03445, -0.04031, 0.00633, 0.00527, -0.03012, 0.03601, 0.00176, 0.00846, -0.00192, 0.00440],
    ],
    [
        [1.12302, 0.34932, 0.01327, 0.08660, 0.00897, -0.02957, -0.03985, -0.02265, -0.00033, -0.00702, 0.01950, 0.00351, 0.00413, 0.00336, -0.00255],
        [0.38615, 0.21549, -0.10623, -0.03163, 0.02748, -0.01081, -0.02291, 0.00960, 0.02371, -0.00582, -0.00103, 0.00232, -0.00557, -0.00079, 0.00740],
        [0.11119, -0.05980, 0.48938, -0.04520, 0.02114, 0.04482, -0.03967, -0.00719, -0.02455, -0.02170, -0.01595, -0.00719, 0.00832, -0.00495, 0.00248],
    ],
    [
        [0.94727, 0.30524, -0.00610, 0.08698, 0.03810, -0.01190, -0.04826, -0.00762, -0.01155, -0.02143, 0.01492, -0.00476, 0.00280, 0.00740, 0.00237],
        [0.59004, 0.33835, -0.05219, -0.03623, -0.00827, 0.00783, -0.03863, -0.01859, 0.02278, 0.00159, 0.00025, 0.00652, -0.00844, 0.00354, -0.01034],
        [0.16020, -0.07547, 0.47591, -0.01164, 0.01968, 0.04770, 0.00099, 0.00642, -0.01834, -0.00364, -0.01747, 0.00651, 0.00046, 0.00856, 0.00570],
    ],
    [
        [0.69513, 0.24458, -0.04143, 0.06958, 0.07330, 0.01598, -0.03890, 0.01085, -0.01198, -0.02479, -0.01103, -0.00546, 0.00016, -0.01353, 0.00293],
        [0.73235, 0.43830, 0.02850, 0.00354, -0.04627, 0.02405, -0.02194, -0.01525, -0.00186, -0.01156, 0.00967, -0.00049, 0.01915, -0.00752, 0.00803],
        [0.18406, -0.10299, 0.43544, 0.00422, 0.04534, 0.02956, 0.00691, -0.00096, -0.01708, -0.00285, -0.02341, -0.00977, -0.00328, -0.00793, -0.00507],
    ],
    [
        [0.41396, 0.17366, -0.07420, 0.03220, 0.08071, 0.01828, -0.00600, 0.00897, 0.00070, -0.01971, -0.00583, 0.00323, -0.00130, 0.00006, 0.00685],
        [0.82223, 0.51875, 0.04761, 0.02840, -0.07647, -0.00014, -0.01466, -0.00695, 0.03271, -0.00830, -0.01015, 0.00290, 0.00755, 0.00201, 0.00902],
        [0.14826, -0.09554, 0.38360, -0.00318, 0.08828, 0.02993, -0.01153, -0.02485, -0.00872, -0.00857, -0.00706, -0.00247, 0.00791, -0.00454, 0.00417],
    ],
    [
        [0.13291, 0.07281, -0.11117, -0.00472, 0.10768, 0.00960, 0.00567, 0.00958, 0.00423, -0.00065, -0.01425, -0.00157, 0.00080, -0.00314, -0.00249],
        [0.84153, 0.53849, 0.05988, 0.06345, -0.03850, 0.00639, -0.01440, -0.01184, 0.00537, 0.01051, 0.00361, -0.00504, 0.00070, -0.00191, -0.00496],
        [0.06720, -0.04596, 0.36902, -0.00665, 0.09254, 0.01986, 0.02011, 0.00011, -0.01442, -0.00390, 0.00723, -0.00107, -0.00268, 0.00052, 0.00810],
    ],
];

/// What each of those carries, over the first.
///
/// **Why this value.** From the same search.
///
/// **Used by.** As [`STELLARATOR_COILS`].
///
/// **If you change it.** The plasma's edge moves.
pub const STELLARATOR_COIL_SHARES: [f64; 6] =
    [1.00000, 0.89586, 0.99495, 1.06032, 1.04935, 1.04263];
