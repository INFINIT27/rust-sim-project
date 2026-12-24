# `config/` — settings read at startup

> **Purpose:** The TOML files the app reads when it starts: the key bindings, the spacecraft fleet,
> camera tuning, on-screen UI sizes, motion trails, collision detail, the performance switches,
> and the fluid experiments (the stream, the creek, the gas).
> **Edit here to:** change a setting without rebuilding. Edit a file and relaunch, or change it
> in the menu (`Esc` > Settings) and press Save there.
> **Not here:** the code that reads these files is [`src/config/`](../src/config/README.md). The
> built-in values they mirror are in each layer's `constants.rs`. Per-experiment settings (scene,
> starting camera, time scale) are in [`src/projects/interstellar/`](../src/projects/interstellar/README.md).

Every file, and every key in it, is optional: delete one and the built-in value is used. The
shipped files hold exactly the built-in values, so they are a list of what can be changed.

The menu's Save writes to `user/` in here, which git ignores; a file there is read instead of the
shipped one, so delete it to go back. It is written from what is running, so comments you added are
not kept. Reset on a menu page puts that page back to the built-in values (save afterwards to
make it stick).

| File | Settings |
| --- | --- |
| `spacecraft.toml` | Which craft `R` launches (`selected`), whether a flight lands or loops round its destination and returns (`trip`), and the fleet to choose from: each craft's name, mass, size, colour, launch altitude, and propulsion (least-energy transfer, direct, coasting, or a staged rocket that carries its propellant) with its engine and g limit, or its stages. |
| `camera.toml` | Movement speed, the boost and precision multipliers, look sensitivity. |
| `ui.toml` | `[crosshair]` size and colour, `[compass]` size and placement, `[arrival]` pop-up width. |
| `trails.toml` | Whether trails show at launch, their length, sample spacing and count, and fade. |
| `collision.toml` | How much detail collisions are simulated in: how many particles a planet built from particles is made of (`particles_per_body`, `1` to `200000`, applied at launch; above about `200` it wants the GPU), and how many bodies the debris of an instant merge is split into (`debris_fragments`, `0` to `512`). And how the GPU steps particles, applied at once: `gravity` (`"direct"` or `"barnes-hut"`), `neighbours` (`"all-pairs"`, `"tree"` or `"grid"`), and Barnes–Hut's `opening_angle` (`0.1` to `1.0`) and `gravity_interval` (`1`, `2`, `4`, `8` or `16`: ticks between gravity evaluations, predicted between; `1`, every tick, by default, `8` for big runs); the default is the exact pair, fastest up to tens of thousands of particles. And what planets built from particles are made of, applied at launch: `planet_model`, `"fluid"` (the default: an iron core under a basalt mantle, by smoothed-particle hydrodynamics) or `"rubble"` (basalt particles held by springs and friction). Also under `Esc` > Settings > Collisions. |
| `wormhole.toml` | The shape of `experiment_9`, applied at once: `form` (`"dneg"`, the film's, or `"ellis"`, which ignores the two lengths), `throat_units` (`0.1` to `100`), `half_length` and `lensing_width` in throat radii (`0.005` to `5`, `0.014` to `0.43`). Also under `Esc` > Settings > Wormhole. |
| `stream.toml` | `experiment_11`, applied when it next starts (Restart, or switching to it): the channel's `length_m`, `width_m` and `cell_m`, its `slope`, the inflow `discharge_m3_s`, Manning's `manning`, the sill (`sill_x_m`, `sill_height_m`, `sill_length_m`), `[[rocks]]` (`x_m`, `y_m`, `radius_m`, `height_m`), the `time_scale`, `tracers` and `camera_speed_m_s`. The menu has no page for it. Also under `Esc` > Settings > Stream, but for the rocks. |
| `creek.toml` | `experiment_12`, applied when it next starts (Restart, or switching to it): the valley's `length_m`, `width_m` and `cell_m`, its `slope`, the inflow `discharge_m3_s`, Manning's `manning`, the channel (`channel_width_m`, `bank_height_m`), its bends (`meander_amplitude_m`, `meander_wavelength_m`), the bed (`riffle_height_m`, `bar_height_m`, `pebble_relief_m`, `pebble_size_m`), the narrows (`narrows_from_m`, `narrows_to_m`, `narrows_width_m`, `narrows_bank_height_m`), the waterfall (`waterfall_x_m`, `waterfall_drop_m`, up to `10 m`; `0` for none), the boulders (`boulders`, `boulder_seed`), `start_dry`, `[[steps]]` (`x_m`, `drop_m`), the `time_scale`, `tracers` and `camera_speed_m_s`. The bends and the widest channel must leave the creek room in the valley; the riffles, bars and pebbles must stay under the banks. Without a GPU the grid is coarsened to what the CPU can step. The menu has no page for it. Also under `Esc` > Settings > Creek, but for the steps. |
| `gas.toml` | `experiment_13`, gas past a shape, applied when it next starts (Restart, or switching to it), but for the views: the air (`temperature_c`, `pressure_pa`), the wind (`wind_m_s`), the `shape` (`cylinder`, `sphere`, `block`, `wing`, `car`, `rocket` (the Saturn V), `airliner`, `sedan`, `racecar`, `building`, `turbine`, `bridge`, `model`) and its `size_m`, the wing (`wing_naca`, any four digits; `wing_angle_deg`; `wing_span_sizes`), the car's `car_slant_deg`, the rocket's or the airliner's `pitch_deg`, `exhaust_winds` (how fast the rocket's engines blow, in winds; `0` for off), a model of your own (`model_file`, an `.stl` or `.obj`; `model_nose` and `model_up`, its axes, as `-x` or `z`; `model_on_ground`), the box in shape sizes (`box_sizes`, `upstream_sizes`, `tunnel_walls`), the resolution (`cells_across`; it and `box_sizes` and `upstream_sizes`, left out, take the shape's fit), the solver (`lattice_speed`, `smagorinsky`, `sponge_sizes`, `steps_per_frame`), the smoke and lines (`smoke`, `flow_lines`), the views (`show_smoke`, `show_flow_lines`, `average_flow_lines`: through the flow averaged over time or the gas now, `show_slice`, `slice`: `speed`, `pressure` or `vorticity`, `slice_height`; applied at once), and `camera_speed_m_s`. The box must hold the shape and stay under `16` million nodes, the lattice speed from `0.005` to `0.15`. It needs a GPU. Also under `Esc` > Settings > Gas. |
| `performance.toml` | Anti-aliasing, the floor's eclipse shadows, vsync, and the black hole's ray-marcher (on or off, its quality), and the sky behind the black holes and the wormhole (`sky`: off, generated or real; `sky_detail`: 4k, 8k or 16k). An older file's `black_hole_stars = false` still reads as `sky = "off"`. The `RGA_AA`, `RGA_FLOOR_ECLIPSE`, `RGA_VSYNC`, `RGA_BLACK_HOLE`, `RGA_BLACK_HOLE_QUALITY`, `RGA_SKY` and `RGA_SKY_DETAIL` environment variables override them for one run. |
| `controls.toml` | Which key each action is on (`pause = "KeyP"`). `Esc` and the mouse cannot be rebound. |

- **A mistake stops the app** with the file, the key, and what is wrong, rather than running with
  a setting that silently did nothing. A misspelt key counts as a mistake.
- **The GPU physics has no file:** it is on whenever there is a GPU, and `RGA_GPU_PHYSICS=off`
  turns it off for one run. The menu's first page says where the physics runs.
- **Where the app looks:** the directory named by `RGA_CONFIG` if set; otherwise this directory
  (found from the crate root, so `cargo run` and `target/release/physics-sandbox` both use it);
  otherwise `config/` in the working directory.
- **An experiment can override a setting** it cares about: the solar-system scenes set their own
  trail length.
