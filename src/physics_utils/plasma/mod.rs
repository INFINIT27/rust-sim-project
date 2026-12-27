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
//! - [`equilibrium`]: the magnetic field that holds the plasma: nested surfaces on which the
//!   plasma's pressure and the field's force balance (the Grad–Shafranov equation, solved exactly).
//! - [`orbit`]: one ion's path in that field.
//! - [`collisions`]: how electrons, ions and fast helium pass their heat to each other.
//! - [`power`]: the whole plasma's energy: heated by its own fusion and from outside, cooled by
//!   radiation and by leaking through the field. Gives the gain `Q`.
//! - [`current`]: the current through the plasma: the flux it takes, and the heat it makes.
//! - [`pellet`]: the fuel, shot in as ice, and how deep it gets.
//! - [`vessel`]: how hot the surfaces round it get, and how hard the field pushes on its coils.
//! - [`particles`]: what the plasma is made of as it changes: fuel put in and burned, helium made, both
//!   leaking to the divertor and pumped away, and the heat with them.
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
//! Turbulence and instabilities: a disruption is what follows from one, not the thing itself. The scrape-off layer and the divertor are a
//! field line's way down and a volume of gas, not plasmas of their own.
//!
//! Whether the plasma is in the better of its two states, H-mode, is by the heating it takes in experiments, not worked out
//! either ([`power::Mode`]).
//!
//! How fast heat leaks out is a fit to experiments ([`power`]), and how fast ions do is a multiple of that
//! ([`particles`]): neither is worked out from the plasma.

pub mod collisions;
pub mod constants;
pub mod current;
pub mod disruption;
pub mod equilibrium;
pub mod fusion;
pub mod machine;
pub mod orbit;
pub mod particles;
pub mod pellet;
pub mod power;
pub mod tables;
pub mod vessel;
