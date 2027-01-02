<p align="center"><img src="assets/logo.svg" alt="physics-sandbox logo: a body with a moon on its orbit, above a wave" width="128"></p>

# physics-sandbox

A desktop 3D physics sandbox in Rust and [Bevy](https://bevyengine.org/). It runs a set of
experiments, each a piece of real physics you can fly around in and watch unfold: gravity at the
scale of planets and black holes, water at the scale of a stream, wind past a shape, and a fusion
reactor's plasma. The values come from
published measurements and the methods from published papers, and the tests hold each one to a
known result.

https://github.com/user-attachments/assets/4f702e6f-45bc-4a35-bb25-ce4a7f92ba3e

## Setup

1. Install a stable Rust toolchain via [rustup](https://rustup.rs/). The crate needs Rust 1.87 or
   later; `rust-toolchain.toml` pins the version CI builds with, and rustup installs it for you.

   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

2. Make sure your platform's graphics stack works: Metal on macOS, Vulkan plus X11/Wayland on
   Linux, DX12 or Vulkan on Windows. A GPU is used where there is one, for the heavier physics and
   for drawing black holes and wormholes; without one the physics runs on the CPU.

3. Optional: the real sky behind the black holes and the wormhole (NASA's Milky Way and the
   Hipparcos and Tycho-2 stars). It is downloaded and prepared once, into the git-ignored
   `assets/sky/`; without it they show generated stars.

   ```bash
   cargo run --release --bin fetch-sky             # the 8k Milky Way: about 390 MB to download
   cargo run --release --bin fetch-sky -- all      # 4k, 8k and 16k (Settings > Video chooses)
   ```

## Run

```bash
cargo run --release                     # a picker of every experiment
cargo run --release -- <experiment>     # one by number or name, e.g. `solar-system` or `12`
cargo run --release -- --list           # every experiment
cargo run --release -- --help           # the arguments and every in-window key
```

The first build compiles Bevy and takes a few minutes. Later builds are incremental.

| Experiment | Name | What it shows |
| --- | --- | --- |
| `1` | `giant-impact` | Two planets built from particles collide and merge |
| `2` | `three-body` | Three equal masses on a ring: chaotic, different every seed |
| `3` | `solar-system` | The Sun, the planets and their main moons, at true scale |
| `4` | `jovian` | Jupiter and the Galilean moons |
| `5` | `scale` | The planets side by side at true size |
| `6` | `black-hole` | Sgr A*, a spinning black hole with its accretion disc, ray-traced |
| `7` | `earth-moon` | The Earth and the Moon at true size and distance |
| `8` | `moon-forming` | The oblique impact thought to have made the Moon |
| `9` | `wormhole` | A traversable wormhole to look through and fly through |
| `10` | `binary` | Two black holes spiralling together until they merge |
| `11` | `stream` | Water in a stream, round boulders and over a ledge of rock |
| `12` | `creek` | A shallow creek over gravel, stones, riffles and pools |
| `13` | `gas` | Wind past a shape: a cylinder, a wing, the Saturn V, a car |
| `14` | `reactor` | A fusion reactor cut open: heat its plasma till it burns |
| `15` | `dimensions` | A black hole with 4 to 10 dimensions, and our space moving past it along a direction we do not have (`PageUp` / `PageDown` or the panel's slider: move it, `I`: let it go by itself, `U`: one more dimension) |

Inside the window, `Esc` opens the menu: switch experiment, restart, change settings and key
bindings, or quit. The main keys:

| Key | Action |
| --- | --- |
| Left-click, then mouse | Capture the cursor and look around |
| Right-click | Give the cursor back, for the reactor's panel |
| `W` `A` `S` `D`, `Space` / `Left Ctrl` | Fly forward/left/back/right, up/down |
| `C` | Cycle camera speed |
| `P` / `]` / `[` | Pause, or double/halve the time scale |
| `Esc` | The menu |

Others (trails, lock-on, the rocket, the black hole's views) are listed by `--help`, and
most can be rebound in the menu.

## Settings

The files in [`config/`](config/README.md) are read when the app starts. Edit one and relaunch, or
change it in the menu and save; no rebuild is needed. Every file and key is optional, and a
misspelt key or out-of-range value stops the app with a message naming it.

## Tests

```bash
cargo test
```

The tests need no window. Those that open a GPU (`*_gpu_tests.rs`) fail on a machine without one;
`cargo test --no-default-features` leaves them out. GitHub runs only the physics tests and the proofs; the full
checks, to pass before every push, are `tools/check.ps1` ([`CONTRIBUTING.md`](CONTRIBUTING.md#before-every-push-the-full-checks)).

## Where the details are

Every source directory has a `README.md` that covers its design, invariants and known gaps. The
table below is the **index**: one row per directory. To decide where a change goes, start here,
then read only the first paragraph of the candidate `README.md`. That paragraph always says what
the directory is for (**Purpose**), what to change there (**Edit here to**), and where nearby
concerns live instead (**Not here**).

| Directory | Go here to change |
| --- | --- |
| [`src/`](src/README.md) | Crate root, app wiring and the window, key bindings, constants shared by layers |
| [`src/core/`](src/core/README.md) | The world model: `Scene`, `Prop`, `Body`, units (1 world unit = 10⁹ m), the step loop, gravity |
| [`src/core/transfer/`](src/core/transfer/README.md) | Planning a craft's coasting path between bodies, gravity assists included |
| [`src/collision/`](src/collision/README.md) | Contact between bodies and between particles, merging, black-hole absorption |
| [`src/compute/`](src/compute/README.md) | GPU physics: particle scenes and the shallow-water solver on the GPU |
| [`src/time/`](src/time/README.md) | The simulation and observer clocks, `TimeStep`, time scaling |
| [`src/physics_utils/`](src/physics_utils/README.md) | Physical constants and Newtonian formulas |
| [`src/physics_utils/relativity/`](src/physics_utils/relativity/README.md) | Special and general relativity: Lorentz, Kerr, wormholes, binary black holes |
| [`src/physics_utils/plasma/`](src/physics_utils/plasma/README.md) | Plasma and fusion: reactivities, a tokamak's field, ion orbits, fuelling and exhaust, the power balance |
| [`src/physics_utils/dimensions/`](src/physics_utils/dimensions/README.md) | How many dimensions there could be: orbits and black holes in any number of them, hidden ones, string theory's `26` and `10` |
| [`src/fluid/`](src/fluid/README.md) | The shallow-water solver (water on a grid, in metres) and the exact solutions it is tested against |
| [`src/projects/`](src/projects/README.md) | The simulations, one directory per kind of physics; picking an experiment; adding a new kind |
| [`src/projects/interstellar/`](src/projects/interstellar/README.md) | The gravity experiments (`1`–`10`): their catalog, data, starting cameras and settings |
| [`src/projects/fluids/`](src/projects/fluids/README.md) | The water experiments (`11`, `12`): the stream and the creek |
| [`src/spacecraft/`](src/spacecraft/README.md) | The craft, flight planning, steering and landing, the flight report |
| [`src/render/`](src/render/README.md) | The Scene→ECS mirror, the frame pipeline, lighting, the GPU views, the lensed sky, trails, the water's drawing |
| [`src/sky/`](src/sky/README.md) | The real sky's data: NASA's Milky Way maps, the Hipparcos and Tycho-2 stars, and `fetch-sky` |
| [`src/input/`](src/input/README.md) | The camera, what each key does, input modes |
| [`src/ui/`](src/ui/README.md) | On-screen panels: the overlay, crosshair, compass, menu, picker, pop-ups |
| [`demos/`](demos/README.md) | Scripts for films of the main experiments, and how to make them |
| [`src/performance/`](src/performance/README.md) | The `RGA_*` frame-time switches and the benchmark |
| [`src/config/`](src/config/README.md) | Loading the settings files: what each may contain, its validation, where the directory is found |
| [`config/`](config/README.md) | The settings files themselves. Edit and relaunch, or save from the menu |
| [`assets/`](assets/README.md) | The WGSL shaders the renderer loads, the gas shapes', the reactor's and the planets' Blender models, and the real sky's files `fetch-sky` makes |
| [`tools/`](tools/README.md) | The Blender script that makes those models |
| [`proofs/`](proofs/README.md) | Lean proofs of what the reactor's design rests on, and of what each number of dimensions would do |
| [`tst/`](tst/README.md) | How tests are laid out and wired in. `tst/<layer>/` holds the tests for `src/<layer>/` and has its own `README.md` |

To print every directory's summary at once (the whole index, without opening any file in full):

```bash
for f in $(git ls-files '*README.md' | grep -v '^README.md$'); do
  awk 'NR==1 {print; next} /^>/ {print; seen=1; next} seen {exit}' "$f"; echo
done
```

The history of changes is in [`CHANGELOG.md`](CHANGELOG.md). Contribution rules are in
[`CONTRIBUTING.md`](CONTRIBUTING.md) and [`.claude/steering/`](.claude/steering/).

## Troubleshooting

- **The window fails to open, or you get a wgpu backend error:** Bevy prints the cause on stderr.
  On Linux, check Vulkan with `vulkaninfo` and make sure X11 or Wayland is running. On Windows,
  update your GPU drivers.
- **Mouse-look stops responding:** the window has probably lost focus. Switch back to it and
  left-click.
- **The physics runs on the CPU when you have a GPU:** the menu's first page and the experiment's
  panel say which is in use; `RGA_GPU_PHYSICS=off` forces the CPU.

## License

Released under the [MIT License](LICENSE).
