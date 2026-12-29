//! The field of the reactor's coils, drawn ([`crate::projects::fluids::reactor_magnets`]), and followed as it runs: [`reactor_magnets_system`].
//!
//! It is drawn as the plasma's glow is: surfaces that shine and can be seen through, here those the field runs along, each place coloured by how strong it is there. They are cut open where the machine is.
//!
//! What the coils carry is what [`reactor_strain`](crate::render::reactor_strain) last worked out. When that or the toroidal field has changed the surfaces are made anew, off the frame's own thread; and only while they are shown. So is the map of the field for the panel ([`Mapped`]), while that page of it is open.

use std::sync::Arc;

use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::tasks::{block_on, AsyncComputeTaskPool, Task};

use crate::physics_utils::plasma::machine::Tokamak;
use crate::physics_utils::plasma::rings::Rings;
use crate::projects::fluids::constants::REACTOR_HALF_CUT_DEG;
use crate::projects::fluids::reactor::{CutPage, HeldPlasma};
use crate::projects::fluids::reactor_magnets::{
    field_squares, loops, shade, tubes, Along, FieldSquares,
};
use crate::render::constants::{REACTOR_FIELD_PIECE_DEG, REACTOR_FIELD_SRGB};
use crate::render::reactor::{placed, ReactorView};
use crate::render::reactor_strain::Strained;

/// A field's colour at `share` of its scale ([`shade`]), sRGB.
pub fn field_colour(share: f64) -> [u8; 3] {
    between_stops(&REACTOR_FIELD_SRGB, share)
}

/// The colour at `share` of a scale that goes evenly through `stops`, sRGB.
pub fn between_stops(stops: &[[u8; 3]], share: f64) -> [u8; 3] {
    let place = share.clamp(0.0, 1.0) * (stops.len() - 1) as f64;
    let k = (place as usize).min(stops.len() - 2);
    let t = place - k as f64;
    std::array::from_fn(|i| {
        (f64::from(stops[k][i]) * (1.0 - t) + f64::from(stops[k + 1][i]) * t).round() as u8
    })
}

/// `curves` turned about the axis between two angles, in degrees, coloured by strength.
fn swept(curves: &[Vec<Along>], (from, to): (f64, f64)) -> Mesh {
    let turns = ((to - from) / REACTOR_FIELD_PIECE_DEG).round() as usize;
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut colours = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for curve in curves.iter().filter(|curve| curve.len() > 1) {
        let last = curve.len() - 1;
        let round = curve[0].0 == curve[last].0;
        // How each place is coloured, and which way is off the surface there: the same all round.
        let places: Vec<_> = (0..=last)
            .map(|i| {
                let before = if i == 0 && round {
                    last - 1
                } else {
                    i.saturating_sub(1)
                };
                let after = if i == last && round {
                    1
                } else {
                    (i + 1).min(last)
                };
                let (a, b) = (curve[before].0, curve[after].0);
                let (dr, dz) = (b.0 - a.0, b.1 - a.1);
                let long = dr.hypot(dz).max(f64::MIN_POSITIVE);
                let [r, g, b] = field_colour(shade(curve[i].1));
                let colour = Color::srgb_u8(r, g, b).to_linear().to_f32_array();
                (curve[i].0, (dz / long, -dr / long), colour)
            })
            .collect();
        let first = positions.len() as u32;
        let row = places.len() as u32;
        for k in 0..=turns {
            let around = (from + (to - from) * k as f64 / turns as f64).to_radians();
            for &((r, z), (out, up), colour) in &places {
                positions.push(placed(r, z, around));
                normals.push(placed(out, up, around));
                colours.push(colour);
            }
        }
        for k in 0..turns as u32 {
            for i in 0..last as u32 {
                let a = first + k * row + i;
                let (b, c, d) = (a + 1, a + row + 1, a + row);
                indices.extend([a, b, c, a, c, d]);
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
    .with_inserted_indices(Indices::U32(indices))
}

/// `machine`'s field, that of `rings` too if they are known: what is beside the opening, and what is in it.
pub fn field_meshes(machine: &Tokamak, rings: Option<&Rings>) -> [Mesh; 2] {
    let mut curves = tubes(machine);
    curves.extend(rings.map_or_else(Vec::new, |rings| loops(machine, rings)));
    let half = REACTOR_HALF_CUT_DEG;
    [(half, 360.0 - half), (-half, half)].map(|arc| swept(&curves, arc))
}

/// The map of the field, at a moment.
pub struct Mapped {
    /// How strong it is, square by square.
    pub squares: FieldSquares,
}

/// What a map is of: the toroidal field in teslas, what the coils carried, and the plasma, as far as they were known.
type MapOf = (f64, Option<Arc<Strained>>, Option<Arc<HeldPlasma>>);

/// The surfaces and the map, and what they were made for.
pub struct DrawnMagnets {
    /// [`field_meshes`].
    pub meshes: [Handle<Mesh>; 2],
    /// The toroidal field in teslas, and what the coils carried, if it was known.
    of: Option<(f64, Option<Arc<Strained>>)>,
    working: Option<Task<[Mesh; 2]>>,
    /// The last map, once there is one.
    pub map: Option<Arc<Mapped>>,
    map_of: Option<MapOf>,
    mapping: Option<Task<FieldSquares>>,
}

impl DrawnMagnets {
    /// With `machine`'s large coils' field in it, and no more yet.
    pub fn new(machine: &Tokamak, meshes: &mut Assets<Mesh>) -> Self {
        Self {
            meshes: field_meshes(machine, None).map(|mesh| meshes.add(mesh)),
            of: None,
            working: None,
            map: None,
            map_of: None,
            mapping: None,
        }
    }

    /// Whether the surfaces of what goes round the axis are drawn, or about to be.
    pub fn has_loops(&self) -> bool {
        self.of.as_ref().is_some_and(|(_, rings)| rings.is_some())
    }

    /// Whether they are being made.
    pub fn is_working(&self) -> bool {
        self.working.is_some()
    }
}

/// What the coils round the axis carry with the plasma there is. Once it is no more that is not known.
pub fn carried(view: &ReactorView) -> Option<Arc<Strained>> {
    let gone = view.burn.disruption.is_some_and(|d| d.is_over());
    view.strain.found.clone().filter(|_| !gone)
}

/// Whether two are the same one, or both none.
pub fn same<T>(one: Option<&Arc<T>>, other: Option<&Arc<T>>) -> bool {
    match (one, other) {
        (Some(one), Some(other)) => Arc::ptr_eq(one, other),
        (None, None) => true,
        _ => false,
    }
}

/// Follow the coils.
pub fn reactor_magnets_system(view: Option<ResMut<ReactorView>>, mut meshes: ResMut<Assets<Mesh>>) {
    let Some(mut view) = view else {
        return;
    };
    let view = &mut *view;
    let machine = view.settings.tokamak();
    let found = carried(view);
    let gone = view.burn.disruption.is_some_and(|d| d.is_over());
    let held = (!gone).then(|| view.held.clone());
    let magnets = &mut view.magnets;

    if magnets.working.as_ref().is_some_and(Task::is_finished) {
        if let Some(made) = magnets.working.take().map(block_on) {
            for (handle, mesh) in magnets.meshes.iter().zip(made) {
                meshes.insert(handle, mesh);
            }
        }
    }
    let is_new = magnets.of.as_ref().is_none_or(|(field_t, rings)| {
        *field_t != machine.field_t || !same(rings.as_ref(), found.as_ref())
    });
    if view.asked.show_magnetic_field && magnets.working.is_none() && is_new {
        let rings = found.clone();
        magnets.of = Some((machine.field_t, rings.clone()));
        magnets.working =
            Some(AsyncComputeTaskPool::get().spawn(async move {
                field_meshes(&machine, rings.as_ref().map(|f| &f.sway.rings))
            }));
    }

    if magnets.mapping.as_ref().is_some_and(Task::is_finished) {
        let squares = magnets.mapping.take().map(block_on);
        magnets.map = squares.map(|squares| Arc::new(Mapped { squares }));
    }
    let is_open = view.asked.show_cutaway && view.asked.cut_page == CutPage::Field;
    let is_new = magnets
        .map_of
        .as_ref()
        .is_none_or(|(field_t, rings, plasma)| {
            *field_t != machine.field_t
                || !same(rings.as_ref(), found.as_ref())
                || !same(plasma.as_ref(), held.as_ref())
        });
    if let (true, true, None, Some(cut)) = (is_open, is_new, &magnets.mapping, &view.cut) {
        let cut = cut.clone();
        magnets.map_of = Some((machine.field_t, found.clone(), held.clone()));
        magnets.mapping = Some(AsyncComputeTaskPool::get().spawn(async move {
            let plasma = held.as_ref().map(|held| &held.equilibrium);
            field_squares(
                &cut,
                &machine,
                plasma,
                found.as_ref().map(|f| &f.sway.rings),
            )
        }));
    }
}

#[cfg(test)]
#[path = "../../tst/render/reactor_magnets_tests.rs"]
mod tests;
