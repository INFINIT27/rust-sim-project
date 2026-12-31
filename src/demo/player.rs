//! Plays a [`Script`] in the app: sends its keys and its pointer's moves as events, places the
//! camera, and writes the frames.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bevy::app::{App, AppExit, First, Plugin, PostUpdate, Update};
use bevy::core_pipeline::core_3d::Camera3d;
use bevy::ecs::event::Events;
use bevy::ecs::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input::mouse::{MouseButton, MouseButtonInput, MouseMotion, MouseScrollUnit, MouseWheel};
use bevy::input::ButtonState;
use bevy::math::{DVec3, EulerRot, Quat, Vec2, Vec3};
use bevy::render::view::screenshot::ScreenshotManager;
use bevy::time::TimeUpdateStrategy;
use bevy::transform::components::Transform;
use bevy::transform::TransformSystem;
use bevy::window::{CursorMoved, PrimaryWindow};

use crate::constants::BINDABLE_KEYS;
use crate::demo::constants::{
    DEMO_EVERY_VAR, DEMO_FRAMES_VAR, DEMO_FRAMES_WAITING, DEMO_FRAME_S, DEMO_VAR,
};
use crate::demo::script::{parse, Action, Script};
use crate::input::camera::{orbit_camera_system, CameraLock, FreeFlyController, Place};
use crate::projects::interstellar::catalog::BodyNames;
use crate::render::plugin::MirroredBody;

/// From where something is looked at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// What is looked at, in double precision: see [`Place`].
    pub at: DVec3,
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub distance: f32,
}

impl Pose {
    /// Between this and `to`, `share` of the way: turning the shorter way round, and closing in by
    /// equal factors in equal times.
    pub fn towards(self, to: Pose, share: f32) -> Pose {
        let turn = (to.yaw_deg - self.yaw_deg + 180.0).rem_euclid(360.0) - 180.0;
        let mix = |a: f32, b: f32| a + (b - a) * share;
        Pose {
            at: self.at.lerp(to.at, f64::from(share)),
            yaw_deg: self.yaw_deg + turn * share,
            pitch_deg: mix(self.pitch_deg, to.pitch_deg),
            distance: mix(self.distance.ln(), to.distance.ln()).exp(),
        }
    }

    /// Where the camera is and how it is turned.
    pub fn placed(self) -> (DVec3, Quat) {
        let rotation = Quat::from_euler(
            EulerRot::YXZ,
            self.yaw_deg.to_radians(),
            self.pitch_deg.to_radians(),
            0.0,
        );
        let away = rotation * Vec3::Z * self.distance;
        (self.at + away.as_dvec3(), rotation)
    }
}

/// `share` of the way, starting and stopping gently.
pub fn eased(share: f32) -> f32 {
    let s = share.clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

/// A move of the pointer or the camera, under way.
#[derive(Clone, Debug)]
struct Going<T> {
    from: T,
    start_s: f32,
    seconds: f32,
}

impl<T> Going<T> {
    fn share(&self, now_s: f32) -> f32 {
        if self.seconds <= 0.0 {
            return 1.0;
        }
        eased((now_s - self.start_s) / self.seconds)
    }
}

/// The view asked for last.
#[derive(Clone, Debug)]
struct Aim {
    body: Option<String>,
    point: Vec3,
    yaw_deg: f32,
    pitch_deg: f32,
    distance: f32,
    /// What it is going from, its place counted from what is looked at once that is known.
    going: Going<Option<Pose>>,
    counted: bool,
    drift_deg_s: f32,
    drift_from_s: f32,
}

/// Where the frames go.
#[derive(Clone, Debug)]
struct Recorder {
    to: PathBuf,
    every: u64,
    waiting: Arc<AtomicUsize>,
    written: u64,
}

/// The demo being played.
#[derive(Resource, Clone, Debug)]
pub struct Demo {
    script: Script,
    next: usize,
    frame: u64,
    aim: Option<Aim>,
    pose: Option<Pose>,
    pointer: Vec2,
    pointer_to: Option<(Vec2, Going<Vec2>, bool)>,
    held: Vec<(KeyCode, f32)>,
    release_at_s: Option<f32>,
    recorder: Option<Recorder>,
    /// The caption shown.
    pub caption: String,
    /// The last key pressed, and when.
    pub key: Option<(KeyCode, f32)>,
    /// When the button was last pressed.
    pub clicked_s: Option<f32>,
    /// Whether the pointer has been moved yet.
    pub pointer_seen: bool,
}

impl Demo {
    fn new(script: Script, recorder: Option<Recorder>) -> Self {
        Self {
            script,
            next: 0,
            frame: 0,
            aim: None,
            pose: None,
            pointer: Vec2::new(960.0, 700.0),
            pointer_to: None,
            held: Vec::new(),
            release_at_s: None,
            recorder,
            caption: String::new(),
            key: None,
            clicked_s: None,
            pointer_seen: false,
        }
    }

    /// Seconds since its first step; less than nothing while it warms up.
    pub fn now_s(&self) -> f32 {
        (self.frame as f64 * DEMO_FRAME_S) as f32 - self.script.warm_s
    }

    /// Where the pointer is, in pixels.
    pub fn pointer(&self) -> Vec2 {
        self.pointer
    }
}

/// The key of this name in Bevy, among those the app can be told to use, and `Escape`.
pub fn key_named(name: &str) -> Option<KeyCode> {
    BINDABLE_KEYS
        .iter()
        .copied()
        .chain([KeyCode::Escape, KeyCode::ShiftLeft])
        .find(|key| format!("{key:?}") == name)
}

/// The events a person's hands would make.
#[derive(SystemParam)]
struct Hands<'w> {
    keys: ResMut<'w, Events<KeyboardInput>>,
    buttons: ResMut<'w, Events<MouseButtonInput>>,
    cursor: ResMut<'w, Events<CursorMoved>>,
    motion: ResMut<'w, Events<MouseMotion>>,
    wheel: ResMut<'w, Events<MouseWheel>>,
}

fn key_event(window: Entity, key: KeyCode, state: ButtonState) -> KeyboardInput {
    KeyboardInput {
        key_code: key,
        logical_key: match key {
            KeyCode::Escape => Key::Escape,
            KeyCode::Enter => Key::Enter,
            KeyCode::ArrowUp => Key::ArrowUp,
            KeyCode::ArrowDown => Key::ArrowDown,
            // The app reads which key it is, not what it writes.
            _ => Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
        },
        state,
        window,
    }
}

/// Bevy system: put the script's input for this frame in place of any person's.
fn play_system(
    mut demo: ResMut<Demo>,
    mut hands: Hands,
    window: Query<Entity, With<PrimaryWindow>>,
) {
    let Ok(window) = window.get_single() else {
        return;
    };
    hands.keys.clear();
    hands.buttons.clear();
    hands.cursor.clear();
    hands.motion.clear();
    hands.wheel.clear();

    let demo = &mut *demo;
    demo.frame += 1;
    let now = demo.now_s();
    let button = |state| MouseButtonInput {
        button: MouseButton::Left,
        state,
        window,
    };

    // What was begun earlier ends.
    let (ended, held) = demo.held.drain(..).partition(|(_, until)| *until <= now);
    demo.held = held;
    for (key, _) in ended {
        hands
            .keys
            .send(key_event(window, key, ButtonState::Released));
    }
    if demo.release_at_s.is_some_and(|at| at <= now) {
        demo.release_at_s = None;
        hands.buttons.send(button(ButtonState::Released));
    }

    while let Some(step) = demo.script.steps.get(demo.next).filter(|s| s.at_s <= now) {
        let action = step.action.clone();
        demo.next += 1;
        match action {
            Action::Say(caption) => demo.caption = caption,
            Action::View {
                body,
                point,
                yaw_deg,
                pitch_deg,
                distance,
                seconds,
            } => {
                demo.aim = Some(Aim {
                    body,
                    point: Vec3::from(point),
                    yaw_deg,
                    pitch_deg,
                    distance,
                    going: Going {
                        from: demo.pose,
                        start_s: now,
                        seconds,
                    },
                    counted: false,
                    drift_deg_s: 0.0,
                    drift_from_s: now,
                });
            }
            Action::Drift(rate) => {
                if let Some(aim) = &mut demo.aim {
                    aim.yaw_deg += aim.drift_deg_s * (now - aim.drift_from_s);
                    aim.drift_deg_s = rate;
                    aim.drift_from_s = now;
                }
            }
            Action::FreeCamera => demo.aim = None,
            Action::Hold { key, seconds } => {
                let Some(key) = key_named(&key) else {
                    bevy::log::error!("demo: there is no key `{key}`");
                    continue;
                };
                hands
                    .keys
                    .send(key_event(window, key, ButtonState::Pressed));
                demo.held.push((key, now + seconds));
                demo.key = Some((key, now));
            }
            Action::Move { to, seconds } | Action::Drag { to, seconds } => {
                let going = Going {
                    from: demo.pointer,
                    start_s: now,
                    seconds,
                };
                let drags = matches!(step_kind(&demo.script, demo.next), Kind::Drag);
                if drags {
                    hands.buttons.send(button(ButtonState::Pressed));
                    demo.clicked_s = Some(now);
                }
                demo.pointer_to = Some((Vec2::from(to), going, drags));
                demo.pointer_seen = true;
            }
            Action::Click => {
                hands.buttons.send(button(ButtonState::Pressed));
                demo.clicked_s = Some(now);
                demo.release_at_s = Some(now + 0.1);
            }
            Action::Wheel(lines) => {
                hands.wheel.send(MouseWheel {
                    unit: MouseScrollUnit::Line,
                    x: 0.0,
                    y: lines,
                    window,
                });
            }
        }
    }

    // The pointer is where it is whether it moves or not, so that nothing else can place it.
    let before = demo.pointer;
    if let Some((to, going, drags)) = demo.pointer_to.clone() {
        let share = going.share(now);
        demo.pointer = going.from.lerp(to, share);
        if share >= 1.0 {
            demo.pointer_to = None;
            if drags {
                demo.release_at_s = Some(now + DEMO_FRAME_S as f32);
            }
        }
    }
    if demo.pointer_seen {
        hands.cursor.send(CursorMoved {
            window,
            position: demo.pointer,
            delta: Some(demo.pointer - before),
        });
    }
}

/// Whether the step before `next` drags.
enum Kind {
    Drag,
    Other,
}

fn step_kind(script: &Script, next: usize) -> Kind {
    match next.checked_sub(1).and_then(|i| script.steps.get(i)) {
        Some(step) if matches!(step.action, Action::Drag { .. }) => Kind::Drag,
        _ => Kind::Other,
    }
}

/// Bevy system: place the camera where the script has it, after everything has moved.
#[allow(clippy::type_complexity)]
fn place_camera_system(
    mut demo: ResMut<Demo>,
    names: Option<Res<BodyNames>>,
    bodies: Query<(&MirroredBody, &Transform, Option<&Place>), Without<Camera3d>>,
    mut camera: Query<
        (
            &mut Transform,
            Option<&mut FreeFlyController>,
            Option<&mut CameraLock>,
            Option<&mut Place>,
        ),
        With<Camera3d>,
    >,
) {
    let now = demo.now_s();
    let Some(aim) = demo.aim.clone() else {
        return;
    };
    let (centre, size) = match &aim.body {
        None => (DVec3::ZERO, 1.0),
        Some(name) => {
            let found = names.as_ref().and_then(|names| {
                let id = names.0.iter().find(|(_, n)| n == name)?.0;
                let (_, shown, place) = bodies.iter().find(|(body, ..)| body.0 == id)?;
                Some((Place::of(place, shown), shown.scale.max_element()))
            });
            match found {
                Some(found) => found,
                None => return,
            }
        }
    };
    let to = Pose {
        at: centre + aim.point.as_dvec3(),
        yaw_deg: aim.yaw_deg + aim.drift_deg_s * (now - aim.drift_from_s),
        pitch_deg: aim.pitch_deg,
        distance: aim.distance * size,
    };
    // A body moves while the camera goes to it, so where it comes from moves along.
    let mut from = aim.going.from;
    if !aim.counted {
        if let Some(from) = &mut from {
            from.at -= centre;
        }
        if let Some(aim) = &mut demo.aim {
            aim.going.from = from;
            aim.counted = true;
        }
    }
    let share = aim.going.share(now);
    let pose = match from {
        Some(from) if share < 1.0 => Pose {
            at: from.at + centre,
            ..from
        }
        .towards(to, share),
        _ => to,
    };
    demo.pose = Some(pose);
    let (at, rotation) = pose.placed();
    for (mut transform, controller, lock, mut place) in &mut camera {
        transform.rotation = rotation;
        Place::put(place.as_deref_mut(), &mut transform, at);
        if let Some(mut controller) = controller {
            controller.yaw = pose.yaw_deg.to_radians();
            controller.pitch = pose.pitch_deg.to_radians();
        }
        if let Some(mut lock) = lock {
            lock.0 = None;
        }
    }
}

/// Bevy system: write this frame if it is to be, and stop after the last.
fn record_system(
    mut demo: ResMut<Demo>,
    window: Query<Entity, With<PrimaryWindow>>,
    screenshots: Option<ResMut<ScreenshotManager>>,
    mut exit: EventWriter<AppExit>,
) {
    let now = demo.now_s();
    let over = now > demo.script.end_s;
    // What loads takes real time, so the seconds given to it are real ones.
    if now < 0.0 {
        std::thread::sleep(Duration::from_secs_f64(DEMO_FRAME_S));
    }
    if let (Some(recorder), Some(mut screenshots), Ok(window)) =
        (demo.recorder.as_mut(), screenshots, window.get_single())
    {
        while recorder.waiting.load(Ordering::Acquire) >= DEMO_FRAMES_WAITING {
            std::thread::sleep(Duration::from_millis(1));
        }
        if now >= 0.0 && !over {
            let index = recorder.written;
            recorder.written += 1;
            if index % recorder.every == 0 {
                let path = recorder
                    .to
                    .join(format!("{:06}.png", index / recorder.every));
                let waiting = Arc::clone(&recorder.waiting);
                waiting.fetch_add(1, Ordering::AcqRel);
                let asked = screenshots.take_screenshot(window, move |image| {
                    let saved = image
                        .try_into_dynamic()
                        .map_err(|e| e.to_string())
                        .and_then(|image| image.to_rgb8().save(&path).map_err(|e| e.to_string()));
                    if let Err(why) = saved {
                        bevy::log::error!("demo: {}: {why}", path.display());
                    }
                    waiting.fetch_sub(1, Ordering::AcqRel);
                });
                if asked.is_err() {
                    recorder.waiting.fetch_sub(1, Ordering::AcqRel);
                    bevy::log::error!("demo: frame {index} was missed");
                }
            }
        }
        // The last frames are still being read back.
        if over && recorder.waiting.load(Ordering::Acquire) > 0 {
            return;
        }
    }
    if over {
        exit.send(AppExit::Success);
    }
}

/// Plays a demo, when one is asked for.
pub struct DemoPlugin {
    demo: Option<Demo>,
}

impl DemoPlugin {
    /// The demo the environment asks for, if any.
    ///
    /// # Errors
    ///
    /// Why it cannot be played.
    pub fn from_env() -> Result<Self, String> {
        let Some(name) = std::env::var_os(DEMO_VAR) else {
            return Ok(Self { demo: None });
        };
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("demos")
            .join(name)
            .join("script.txt");
        let fail = |why: String| format!("{}: {why}", path.display());
        let text = std::fs::read_to_string(&path).map_err(|e| fail(e.to_string()))?;
        let script = parse(&text).map_err(|e| fail(e.to_string()))?;
        let every = std::env::var(DEMO_EVERY_VAR)
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(1)
            .max(1);
        let recorder = std::env::var_os(DEMO_FRAMES_VAR).map(|to| Recorder {
            to: PathBuf::from(to),
            every,
            waiting: Arc::default(),
            written: 0,
        });
        Ok(Self {
            demo: Some(Demo::new(script, recorder)),
        })
    }

    /// Whether a demo will be played.
    pub fn plays(&self) -> bool {
        self.demo.is_some()
    }
}

impl Plugin for DemoPlugin {
    fn build(&self, app: &mut App) {
        let Some(demo) = &self.demo else {
            return;
        };
        app.insert_resource(demo.clone())
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                DEMO_FRAME_S,
            )))
            .add_systems(First, play_system.after(bevy::ecs::event::EventUpdates))
            .add_systems(
                PostUpdate,
                place_camera_system
                    .after(orbit_camera_system)
                    .before(TransformSystem::TransformPropagate),
            )
            .add_systems(Update, record_system);
    }
}

#[cfg(test)]
#[path = "../../tst/demo/player_tests.rs"]
mod tests;
