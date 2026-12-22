//! A waterfall's falling sheet, drawn from the GPU's parcels ([`crate::fluid::jet`]) where they lie.
//!
//! As the water's surface is ([`crate::render::water_surface`]): a mesh uploaded once ([`jet_mesh`])
//! whose vertex shader (`assets/shaders/water_jet.wgsl`) places each vertex from the solver's own
//! buffer, so nothing comes back to the CPU.
//!
//! The parcels are a grid already, the solver's rows one way and the order they were launched in the
//! other, and at the creek's flow the sheet is still about `2 cm` thick where it lands. So it is
//! drawn as the one surface through them rather than as drops: a quad between each two rows and each
//! two launches, joined to the brink at the top and to the water at the foot. It starts the colour
//! of quick water and whitens as it falls, in streaks that fall with it: the look of water taking in
//! air, not a model of it.
//!
//! The CPU has no falling sheet, so without a GPU there is none to draw.

use bevy::asset::Asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, StandardMaterial};
use bevy::prelude::{default, AlphaMode, Component, Mesh};
use bevy::reflect::TypePath;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{AsBindGroup, Buffer, ShaderRef};

use crate::render::constants::WATER_JET_SHADER_PATH;

pub use view::JetView;

/// Wrapper module for [`JetView`], for the same `dead_code` reason as
/// [`SurfaceGrid`](crate::render::water_surface::SurfaceGrid)'s.
mod view {
    #![allow(dead_code)]

    use bevy::render::render_resource::ShaderType;

    /// What the sheet's shader needs beside the parcels: the uniform.
    #[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
    pub struct JetView {
        /// The grid's length, `m`, to centre the world on it.
        pub length: f32,
        /// The grid's width, `m`.
        pub width: f32,
        /// Gravity, `m/s²`.
        pub gravity: f32,
        /// The time between one launch and the next, `s`.
        pub interval: f32,
        /// How far the water falls, `m`: it whitens over this.
        pub drop: f32,
        /// The grid's rows.
        pub rows: u32,
        /// The parcels in each.
        pub slots: u32,
    }
}

/// The entity that draws the falling sheet.
#[derive(Component, Clone, Copy, Debug)]
pub struct FallingSheet;

/// The sheet's material: Bevy's [`StandardMaterial`] for the light, with the sheet's shaders.
pub type WaterJetMaterial = ExtendedMaterial<StandardMaterial, WaterJet>;

/// What the sheet's shader reads: where the grid lies, and the parcels.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct WaterJet {
    /// The grid and the parcels' arrangement.
    #[uniform(100)]
    pub view: JetView,
    /// The parcels, as [`Parcel::to_floats`](crate::fluid::jet::Parcel::to_floats) lays them out:
    /// the solver's buffer.
    #[storage(101, read_only, buffer, visibility(vertex))]
    pub parcels: Buffer,
}

impl MaterialExtension for WaterJet {
    fn vertex_shader() -> ShaderRef {
        WATER_JET_SHADER_PATH.into()
    }

    fn fragment_shader() -> ShaderRef {
        WATER_JET_SHADER_PATH.into()
    }
}

/// The material for the sheet through `parcels`.
pub fn jet_material(view: JetView, parcels: Buffer) -> WaterJetMaterial {
    WaterJetMaterial {
        base: StandardMaterial {
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.3,
            reflectance: 0.6,
            // Both faces: the sheet is seen from behind too.
            cull_mode: None,
            // Over the water's surface, which lies behind it and blends as well: without this, which
            // of the two is drawn first is left to chance, as both meshes are centred on the world.
            depth_bias: 1.0,
            ..default()
        },
        extension: WaterJet { view, parcels },
    }
}

/// The mesh for a sheet of `rows` rows of `slots` parcels: a quad between each two rows and each two
/// launches, the last joined round to the first, of four vertices of its own. The shader places them
/// from their index alone; here they only have to exist, with the `uv` and colour it passes on in.
pub fn jet_mesh(rows: u32, slots: u32) -> Mesh {
    let quads = rows.saturating_sub(1) * slots;
    let vertices = 4 * quads as usize;
    let indices: Vec<u32> = (0..quads)
        .flat_map(|k| [0, 1, 3, 0, 3, 2].map(|corner| 4 * k + corner))
        .collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; vertices])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32; 2]; vertices])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32; 4]; vertices])
    .with_inserted_indices(Indices::U32(indices))
}

#[cfg(test)]
#[path = "../../tst/render/water_jet_tests.rs"]
mod tests;
