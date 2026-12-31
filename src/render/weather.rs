//! The Earth's weather: its clouds carried by the winds of [`Atmosphere`], drawn over its ground.
//!
//! # Whose time it keeps
//!
//! The one the Earth is seen to turn by. At `experiment_3`'s million times life both would be a
//! flicker, so the turning is held back ([`held_back`](crate::render::surfaces::held_back)), and the
//! weather with it: a day of weather goes by with each turn seen.
//!
//! At a slow clock that would leave the clouds all but still, as the real ones are to someone who
//! watches for a minute. So that they are seen to flow, they never go slower than
//! [`WEATHER_LEAST_PACE`] while the clock runs ([`paced`]): below that the weather is ahead of the
//! clock, and only its own time is true.
//!
//! # How it is run
//!
//! Away from the main thread, an hour of weather at a time. The two hours either side of now are on
//! the GPU, and the shader draws between them: what it is given for each place is where in the
//! picture of clouds its air came from, so between two hours the clouds move and do not fade.
//!
//! While the Earth's first storms are still brewing (some seconds of work) its clouds are the picture's
//! and stand still. The picture is in `assets/planets/`; without it the Earth has none.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use bevy::asset::{Assets, Handle};
use bevy::math::Vec4;
use bevy::prelude::{
    App, Component, Image, IntoSystemConfigs, Plugin, Query, Res, ResMut, Resource, Update,
};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::texture::{
    ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor,
};
use bevy::tasks::{block_on, futures_lite::future, AsyncComputeTaskPool, Task};

use crate::fluid::atmosphere::{AirSetup, Atmosphere};
use crate::fluid::clouds::{cloud_grid, CloudFrame, Clouds, Picture};
use crate::fluid::sphere::Sphere;
use crate::projects::interstellar::constants::EARTH_RADIUS_M;
use crate::projects::interstellar::random::Rng;
use crate::render::constants::{
    WEATHER_AIR_STEPS, WEATHER_BREWED_DAYS, WEATHER_FRAME_S, WEATHER_LEAST_PACE,
    WEATHER_LONGITUDES, WEATHER_TRUNCATION,
};
use crate::render::eclipse::{BodyMaterial, EclipseExtension};
use crate::render::plugin::update_eclipse_occluders_system;
use crate::render::surfaces::{turn_bodies_system, Surfaced};
use crate::time::observer::ObserverClock;
use crate::time::simulation::SimulationClock;

/// What the winds are stirred from at first: the same number gives the same weather. `None` for a
/// new one each time.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeatherSeed(pub Option<u64>);

/// The air and its clouds, with what they draw their chances from.
#[derive(Debug)]
pub struct Sky {
    air: Atmosphere,
    clouds: Clouds,
    rng: Rng,
}

impl Sky {
    /// The Earth's air, turning at `turn_rad_s`, with its storms formed, under the picture's clouds.
    pub fn brewed(picture: &Picture, turn_rad_s: f64, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut air = Atmosphere::new(
            AirSetup::earthlike(EARTH_RADIUS_M, turn_rad_s),
            Sphere::new(WEATHER_TRUNCATION, WEATHER_LONGITUDES),
            || f64::from(rng.next_f32_in(0.0, 1.0)),
        );
        let step_s = WEATHER_FRAME_S / f64::from(WEATHER_AIR_STEPS);
        while air.elapsed_s < WEATHER_BREWED_DAYS * 86_400.0 {
            air.step(step_s);
        }
        Self {
            air,
            clouds: Clouds::new(picture),
            rng,
        }
    }

    /// The next hour of weather.
    pub fn next_hour(&mut self) -> CloudFrame {
        for _ in 0..WEATHER_AIR_STEPS {
            self.air
                .step(WEATHER_FRAME_S / f64::from(WEATHER_AIR_STEPS));
        }
        let rng = &mut self.rng;
        self.clouds.step(&self.air, WEATHER_FRAME_S, || {
            f64::from(rng.next_f32_in(0.0, 1.0))
        });
        self.clouds.frame()
    }
}

/// On a body whose clouds move.
#[derive(Component)]
pub struct Weather {
    /// The picture of its clouds, as the GPU has it.
    picture: Handle<Image>,
    /// The hour before now and the one after, as the GPU has them: each its two layings.
    hours: [[Handle<Image>; 2]; 2],
    /// The first laying's share at each.
    shares: [f32; 2],
    /// How far from the one to the other it is, `0` to `1`.
    pub between: f32,
    /// How much of the time the body was seen to turn by has been used.
    used_s: f64,
    /// Hours worked out and not yet drawn.
    ahead: VecDeque<CloudFrame>,
    /// The next one, being worked out; the sky comes back with it.
    working: Option<Task<(Sky, CloudFrame)>>,
    /// Until the storms have formed, both hours are the first one.
    started: bool,
}

impl Weather {
    /// Clouds as in the picture, with storms to form under them.
    pub fn new(
        picture: Arc<Picture>,
        drawn: Handle<Image>,
        images: &mut Assets<Image>,
        turn_rad_s: f64,
        seed: WeatherSeed,
    ) -> Self {
        let seed = seed.0.unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |since| since.as_nanos() as u64)
        });
        let mut still = Self::still(&picture, drawn, images);
        still.working = Some(AsyncComputeTaskPool::get().spawn(async move {
            let mut sky = Sky::brewed(&picture, turn_rad_s, seed);
            let frame = sky.next_hour();
            (sky, frame)
        }));
        still
    }

    /// Clouds as in the picture, which stand still.
    fn still(picture: &Picture, drawn: Handle<Image>, images: &mut Assets<Image>) -> Self {
        let first = Clouds::new(picture).frame();
        let share = first.first_share;
        let hour = |images: &mut Assets<Image>| {
            [0, 1].map(|laying| images.add(laying_image(&first.layings[laying])))
        };
        Self {
            picture: drawn,
            hours: [hour(images), hour(images)],
            shares: [share; 2],
            between: 0.0,
            used_s: 0.0,
            ahead: VecDeque::new(),
            working: None,
            started: false,
        }
    }

    /// Whether its storms have formed, so that the clouds move.
    pub fn started(&self) -> bool {
        self.started
    }

    /// Take in what has been worked out, and go on by `passed_s` of weather.
    fn advance(&mut self, passed_s: f64, images: &mut Assets<Image>) {
        if let Some((mut sky, frame)) = self
            .working
            .as_mut()
            .and_then(|task| block_on(future::poll_once(task)))
        {
            self.ahead.push_back(frame);
            self.working = Some(AsyncComputeTaskPool::get().spawn(async move {
                let frame = sky.next_hour();
                (sky, frame)
            }));
        }
        if !self.started {
            let Some(next) = self.ahead.pop_front() else {
                return;
            };
            self.show_next(&next, images);
            self.started = true;
            self.between = 0.0;
            return;
        }
        self.between += (passed_s / WEATHER_FRAME_S) as f32;
        while self.between >= 1.0 {
            let Some(next) = self.ahead.pop_front() else {
                // The next hour is not in yet: the weather waits for it.
                self.between = 1.0;
                return;
            };
            self.show_next(&next, images);
            self.between -= 1.0;
        }
    }

    /// Tell the shader where the weather is.
    fn tell(&self, extension: &mut EclipseExtension) {
        let share = self.shares[0] + (self.shares[1] - self.shares[0]) * self.between;
        extension.uniform.weather = Vec4::new(1.0, self.between, share, 0.0);
        extension.clouds = Some(self.picture.clone());
        let [[a, b], [c, d]] = self.hours.clone();
        extension.before_first = Some(a);
        extension.before_second = Some(b);
        extension.after_first = Some(c);
        extension.after_second = Some(d);
    }

    /// The hour after now becomes the one before, and `next` the one after.
    fn show_next(&mut self, next: &CloudFrame, images: &mut Assets<Image>) {
        self.hours.swap(0, 1);
        self.shares = [self.shares[1], next.first_share];
        for (handle, laying) in self.hours[1].iter().zip(&next.layings) {
            if let Some(image) = images.get_mut(handle) {
                image.data = laying_bytes(laying);
            }
        }
    }
}

/// `value` as a 16-bit float's bits, to the nearest; what is too small for one is `0`. For values under
/// `65,504`.
pub fn half_bits(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let size = bits & 0x7FFF_FFFF;
    // Under 2⁻¹⁴ a half has no exponent left.
    if size < 0x3880_0000 {
        return sign;
    }
    // The exponent's bias goes from 127 to 15; thirteen bits fewer, rounded.
    sign | (((size - 0x3800_0000) + 0x0FFF + ((size >> 13) & 1)) >> 13) as u16
}

fn laying_bytes(laying: &[[f32; 4]]) -> Vec<u8> {
    laying
        .iter()
        .flatten()
        .flat_map(|value| half_bits(*value).to_le_bytes())
        .collect()
}

fn laying_image(laying: &[[f32; 4]]) -> Image {
    let (width, height) = cloud_grid();
    let mut image = Image::new(
        Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        laying_bytes(laying),
        TextureFormat::Rgba16Float,
        // Written again every hour of weather.
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..Default::default()
    });
    image
}

/// How much weather goes by in a frame of `watched_s` seconds in which the body was seen to turn for
/// `seen_s` of its own: that much, but at least [`WEATHER_LEAST_PACE`] while the clock is `running`.
pub fn paced(seen_s: f64, watched_s: f64, running: bool) -> f64 {
    match running {
        true => seen_s.abs().max(WEATHER_LEAST_PACE * watched_s),
        false => 0.0,
    }
}

/// Bevy system: let the weather go on by as long as its body was seen to turn, and tell the shader.
/// Runs after the eclipse's own system, which writes the rest of what the shader is told.
pub fn weather_system(
    clock: Res<SimulationClock>,
    watched: Res<ObserverClock>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<BodyMaterial>>,
    mut bodies: Query<(&Surfaced, &mut Weather, &Handle<BodyMaterial>)>,
) {
    for (surfaced, mut weather, handle) in &mut bodies {
        let seen_s = surfaced.shown_s - weather.used_s;
        weather.used_s = surfaced.shown_s;
        let watched_s = f64::from(watched.motion_step_seconds());
        let running = !clock.last_step().is_zero();
        weather.advance(paced(seen_s, watched_s, running), &mut images);
        let Some(material) = materials.get_mut(handle) else {
            continue;
        };
        weather.tell(&mut material.extension);
    }
}

/// Moves the Earth's clouds.
pub struct WeatherPlugin;

impl Plugin for WeatherPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WeatherSeed>().add_systems(
            Update,
            weather_system
                .after(turn_bodies_system)
                .after(update_eclipse_occluders_system),
        );
    }
}

#[cfg(test)]
#[path = "../../tst/render/weather_tests.rs"]
mod tests;

/// The tests that open a GPU: see the `gpu-tests` feature in `Cargo.toml`.
#[cfg(all(test, feature = "gpu-tests"))]
#[path = "../../tst/render/weather_gpu_tests.rs"]
mod gpu_tests;
