//! Plasma and fusion: what a tokamak's fuel does, from the reaction up to the whole reactor.
//!
//! A plasma is not the fluids project's gas. That gas is neutral air, pushed about by its own
//! collisions, which [`crate::fluid`]'s lattice Boltzmann solves. At `10 keV` (over a hundred million
//! kelvin) atoms have come apart into ions and electrons that hardly collide at all, and what holds
//! and steers them is a magnetic field. So this layer starts again from the forces on a charge.
//!
//! # What is where
//!
//! - [`fusion`]: how often two nuclei fuse at a temperature, and the energy each reaction gives.
//! - [`machine`]: a tokamak's size, shape, field and current, and the limits it runs under.
//! - [`confinement`]: how long it would hold its heat by fits other than the one used.
//! - [`edge`]: what streams to the divertor's plates, and what it would take to cool it.
//! - [`endurance`]: what wears out over years: the wall, the divertor's plates, and how long until the tritium it began with is made again.
//! - [`equilibrium`]: the magnetic field that holds the plasma: nested surfaces on which the
//!   plasma's pressure and the field's force balance (the Grad–Shafranov equation, solved exactly).
//! - [`orbit`]: one ion's path in that field.
//! - [`bent`]: coils bent every way: their field, what they push on each other, and the energy they hold.
//! - [`twisters`]: coils that twist a tokamak's field beside its current.
//! - [`traced`]: following field lines where there is no flux to know them by.
//! - [`stellarator`]: a ring held by such coils alone, with no current through it.
//! - [`coils`]: how thick the coils that hold it must be, and what room and flux that leaves the solenoid.
//! - [`collisions`]: how electrons, ions and fast helium pass their heat to each other.
//! - [`power`]: the whole plasma's energy: heated by its own fusion and from outside, cooled by
//!   radiation and by leaking through the field. Gives the gain `Q`.
//! - [`conversion`]: what carries the heat out, and what a turbine makes of it.
//! - [`current`]: the current through the plasma: the flux it takes, and the heat it makes.
//! - [`pellet`]: the fuel, shot in as ice, and how deep it gets.
//! - [`vessel`]: how hot the surfaces round it get, and how hard the field pushes on its coils.
//! - [`water`]: at what temperature water boils under pressure.
//! - [`structure`]: how a coil, or what holds the divertor, bears the push of the field on the current in it.
//! - [`plant`]: what a plant round it would give and use up: electricity and tritium.
//! - [`superconductor`]: when the coils stop superconducting.
//! - [`particles`]: what the plasma is made of as it changes: fuel put in and burned, helium made, both
//!   leaking to the divertor and pumped away, and the heat with them.
//! - [`instabilities`]: the core's crashes and the edge's bursts, which it lives through.
//! - [`disruption`]: how it all ends when it is pushed past a limit.
//! - [`tables`]: the field on a grid and places drawn from the plasma, for the GPU's ions.
//!
//! # Units and axes
//!
//! SI, except temperature, which is in **keV** as everywhere in fusion (`1 keV` is `1.16e7 K`), and
//! says so in its name. A tokamak's axis is `+Y`, the app's up. `R = √(x² + z²)` is the distance from
//! it, `Z = y` the height, and `φ` runs so that `(R, φ, Z)` is right-handed.
//!
//! # What is left out
//!
//! Turbulence, and why a plasma is unstable: crashes, bursts and disruptions are what follows, and when they come is given. The scrape-off layer and the divertor are a
//! field line's way down and a volume of gas, not plasmas of their own.
//!
//! Whether the plasma is in the better of its two states, H-mode, is by the heating it takes in experiments, not worked out
//! either ([`power::Mode`]).
//!
//! How fast heat leaks out is a fit to experiments ([`power`]), and how fast ions do is a multiple of that
//! ([`particles`]): neither is worked out from the plasma.

pub mod bent;
pub mod cage;
pub mod coils;
pub mod collisions;
pub mod confinement;
pub mod constants;
pub mod conversion;
pub mod current;
pub mod disruption;
pub mod edge;
pub mod endurance;
pub mod equilibrium;
pub mod fusion;
pub mod instabilities;
pub mod machine;
pub mod orbit;
pub mod particles;
pub mod pellet;
pub mod plant;
pub mod power;
pub mod rings;
pub mod sideways;
pub mod stellarator;
pub mod strikes;
pub mod structure;
pub mod superconductor;
pub mod tables;
pub mod traced;
pub mod twisters;
pub mod vessel;
pub mod water;

#[cfg(test)]
#[path = "../../../tst/physics_utils/plasma/proved.rs"]
pub(crate) mod proved;
