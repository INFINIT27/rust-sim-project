# physics-sandbox

A desktop 3D physics sandbox in Rust and [Bevy](https://bevyengine.org/). Its main experiment is
**the solar system under Newtonian gravity**: the Sun, the eight planets, Earth's Moon, and
Jupiter's four Galilean moons, built from published measurements and drawn at true scale. Nothing
is on rails, and every path comes from the forces between the bodies.

## Setup

1. Install a stable Rust toolchain (rustc 1.87+) via [rustup](https://rustup.rs/):

   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

2. Make sure your platform's graphics stack works: Metal on macOS, Vulkan plus X11/Wayland on
   Linux, DX12 or Vulkan on Windows.

## Run the solar system

```bash
cargo run --release -- solar-system
```

The first build compiles Bevy and takes a few minutes. Later builds are incremental.

The window opens full-screen. At true scale the planets are smaller than a pixel from the opening
view, so you will see the Sun and the orbit trails. Fly toward a planet to see it.

| Key | Action |
| --- | --- |
| Left-click, then mouse | Capture the cursor and look around |
| `W` `A` `S` `D`, `Space` / `Left Ctrl` | Fly forward/left/back/right, up/down |
| `C` | Cycle camera speed (normal, fast, slow) |
| `F`, then mouse / scroll | Lock onto the body at the crosshair, orbit it, zoom in/out |
| `R`, then `R` | Rocket: aim at the departure body and press `R`, then at the destination and press `R`. It flies under real gravity and its path is drawn |
| `P` / `]` / `[` | Pause, or double/halve the time scale |
| `Esc` | Close a pop-up, or open the menu: restart the experiment, switch to another, settings (rebind any key, video), configuration (including which spacecraft `R` launches and the kind of trip; see below), exit |
| `Cmd`-`Q` / `Alt`-`F4` | Quit |

### The spacecraft

By default `R` flies a **crewed transfer**: a `15 t` ship with an Aerojet 260 engine (`26.2 MN`, the
largest solid motor ever fired) throttled so the crew never feels more than `3 g`. It flies the way
real missions do, on the **least-energy** route: a `3 g` burn onto the cheapest coasting arc to the
target (found among every time of flight from where the planets are now), an unpowered cruise with
small correction burns, then a `3 g` braking burn and a soft landing at about `2 m/s`, under the `3 m/s` its landing gear takes. Earth to the
Moon takes about 4.6 days, Earth to Mars about 17 months, Earth to Neptune 17 years. When it lands,
a pop-up shows the time of travel, top speed, speed change, engine time, energy and propellant
used, peak g, and touchdown speed.

Two things about the next launch are chosen in the menu, under `Esc` > Configuration >
Spacecraft, and saved to `config/spacecraft.toml` from there:

- **Which spacecraft** `R` launches. (This used to be the `G` key.)
- **The kind of trip.** *Land on the destination*, as above, or *loop round the destination and
  return*: the craft flies out the same way, but instead of landing it turns onto a pass one
  radius above the surface, swings round the far side, burns onto the cheapest way back, and
  lands where it started. Earth, round the Moon, and back to Earth takes `7.4` days and
  `27.4 km/s`: more than landing on the Moon, because there is no atmosphere here to brake in and
  all of Earth's gravity has to be braked against under power. Only a craft that flies the
  least-energy transfer can fly it.

The built-in fleet also has the same ship at
**full thrust** (`178 g`, uncrewed), which burns straight at the target, flips, and brakes
(Mercury to Jupiter in 13 hours at 12% of light speed), and a **coasting probe** that leaves at
up to Voyager 2's `15.4 km/s` and can use gravity assists.

Those three are idealised: their mass is fixed and their engine never runs out. The fourth, the
**Saturn V lander**, carries every kilogram it burns. It is a four-stage rocket (the Saturn V's
three stages and a lunar-module descent stage) under a `2.15 t` payload, `2,922 t` at launch, of
which `93.5%` is propellant. Its mass falls as it burns by the rocket equation
(`Δv = v_e · ln(m₀/m₁)`), its acceleration rises as it lightens, and each stage is dropped when
its tank is empty. It carries `19.4 km/s` of speed change in all. Earth to the Moon
(`cargo run --release -- earth-moon`) takes `18.5 km/s` of it and lands with about `1.4 t` of
propellant left. If the tanks empty first, the engine is out and the craft glides: it coasts on
under gravity and hits whatever is in its way. The status line shows the stage burning, the mass,
and the propellant and speed change left. It can start the return trip but not finish it. It loops round the Moon and comes home, then
runs dry braking and hits Earth at `8.8 km/s`: the trip takes `30.4 km/s` and it carries `19.4`.
Its last stage is a lunar lander, whose `3.6 m/s²` could not hold it up against Earth's
`9.8 m/s²` in any case. A real crew comes home through the atmosphere, which is not modelled.

The craft are plain data (`src/spacecraft/config.rs`), and the fleet is read from
`config/spacecraft.toml` at launch: edit it to change a craft or add your own.

### Settings

The files in [`config/`](config/README.md) are read when the app starts: the spacecraft fleet,
camera speed and look sensitivity, crosshair, compass and pop-up sizes, trails, and the performance
switches. Edit one and relaunch; no rebuild is needed. Every file and key is optional, and a
misspelt key or out-of-range value stops the app with a message naming it.

The engine is idealised: it never runs out of propellant, and the mass never changes, so the
propellant reported is what it would have burned. The simulation is Newtonian throughout.

## Other experiments

```bash
cargo run --release -- --list   # every experiment
cargo run --release -- --help   # arguments and all in-window keys
cargo run --release -- moons    # Jupiter and the Galilean moons
cargo run --release -- scale    # the planets side by side at true size
cargo run --release -- black-hole  # Sgr A*, the Milky Way's central black hole
cargo run --release -- earth-moon  # the Earth and the Moon at true size and distance
cargo run --release -- wormhole    # a traversable wormhole to fly through
cargo run --release -- binary      # two black holes spiralling together until they merge
```

Inside the window, `Esc` > Experiments lists them all, and clicking one switches to it.
`Esc` > Restart starts the current one again with the same seed; for the three-body ring, which
is random, Restart with a new seed gives a different run. Both restart the app. Settings changed
in the menu carry over whether or not you saved them; the run's progress does not.

Running with no argument starts `experiment_1`, the giant impact: the Earth and a Mars-mass body at true
size, each built from particles, falling together from rest and colliding at `9 km/s`. The contact is
simulated particle by particle, so the two deform, flow into each other and settle into one body.
How many particles they are made of is set under `Esc` > Configuration > Collisions (from the next
launch, or at once with `Esc` > Restart). The impact's heat puffs the merged body up; at twice the escape speed it throws debris
off. `experiment_8` (`moon-forming`) is the same pair meeting at `45°`, the impact thought to have
made the Moon: one spinning body, and material on orbits that clear it.

On a machine with a GPU, a scene made only of particles steps there (`src/compute/`): experiment_1
runs at full speed to about 5,000 particles per planet, against about 200 on the CPU. The same page
chooses the GPU's algorithms, exact pairs or a Barnes–Hut tree for gravity and for neighbours; the
trees reach `200,000` particles. `RGA_GPU_PHYSICS=off` keeps it on the CPU; the menu's first page
says which is in use.

## Tests

```bash
cargo test
```

These run headlessly, so you need no window or GPU. The checks CI runs, to pass before every push,
are in [`CONTRIBUTING.md`](CONTRIBUTING.md#before-every-push-the-ci-checks).

## Where the details are

Every source directory has a `README.md` that covers its design, invariants, and known gaps. The
table below is the **index**: one row per directory. To decide where a change goes, start here,
then read only the first paragraph of the candidate `README.md`. That paragraph always says what
the directory is for (**Purpose**), what to change there (**Edit here to**), and where nearby
concerns live instead (**Not here**).

| Directory | Go here to change |
| --- | --- |
| [`src/`](src/README.md) | Crate root, app wiring and the window, key bindings, constants shared by layers |
| [`src/core/`](src/core/README.md) | The world model: `Scene`, `Prop`, `Body`, units (1 world unit = 10⁹ m), the step loop, gravity |
| [`src/core/transfer/`](src/core/transfer/README.md) | The coasting-path search between two bodies, gravity assists, the prediction the spacecraft use |
| [`src/collision/`](src/collision/README.md) | Hulls, contact detection, bounces with restitution and friction, simulated contact between particles, merging, black-hole absorption |
| [`src/compute/`](src/compute/README.md) | GPU physics: scenes made of particles stepped on the GPU |
| [`src/time/`](src/time/README.md) | The simulation and observer clocks, `TimeStep`, time scaling |
| [`src/projects/`](src/projects/README.md) | The simulations, one directory per kind of physics; adding a new kind |
| [`src/projects/interstellar/`](src/projects/interstellar/README.md) | Every experiment so far: the catalog, planet and moon data, starting cameras, command-line arguments, the `B`-key objects |
| [`src/projects/fluids/`](src/projects/fluids/README.md) | The fluid experiments: `experiment_11`, the stream, its shape, flow and rocks |
| [`src/fluid/`](src/fluid/README.md) | The shallow-water solver (water on a grid, in metres) and the exact solutions it is tested against |
| [`src/spacecraft/`](src/spacecraft/README.md) | The craft, flight planning, steering and landing, the flight report |
| [`src/render/`](src/render/README.md) | The Scene→ECS mirror, the frame pipeline, lighting, eclipse shadows, the grid, trails, missions |
| [`src/input/`](src/input/README.md) | The camera, what each key does, input modes |
| [`src/ui/`](src/ui/README.md) | On-screen panels: the overlay, crosshair, compass, menu, picker, arrival pop-up |
| [`src/physics_utils/`](src/physics_utils/README.md) | Physical constants and Newtonian formulas |
| [`src/physics_utils/relativity/`](src/physics_utils/relativity/README.md) | Special-relativity formulas and `c` |
| [`src/performance/`](src/performance/README.md) | The `RGA_*` frame-time switches and the benchmark |
| [`src/config/`](src/config/README.md) | Loading the settings files: what each may contain, its validation, where the directory is found |
| [`config/`](config/README.md) | The settings files themselves: key bindings, fleet, camera, UI sizes, trails, performance. Edit and relaunch, or save from the menu |
| [`assets/`](assets/README.md) | The eclipse-shadow shader |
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

## License

Released under the [MIT License](LICENSE).
