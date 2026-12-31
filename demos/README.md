# `demos/` — films of the app being used

> **Purpose:** A short film of each main experiment, and the script it was made from.
> **Edit here to:** change a demo or add one.
> **Not here:** the player, in [`src/demo/`](../src/demo/README.md).

The films are kept outside the repository, being large. `record.sh` makes them again from the scripts, and
writes them here: move them out before a commit.

| Film | Experiment | What it shows | Frames a second, by itself |
| --- | --- | --- | --- |
| `solar-system.mp4` | `3` | Saturn's rings, Jupiter, Io, the Earth, the Moon, Mars and the Sun up close; the clock sped up; trails off and on; spring at Saturn's north pole and its hexagon | `585` |
| `black-hole.mp4` | `6` | Round the hole and over it; its horizon outlined; a test pattern for the gas; another sky from the menu | `76` |
| `moon-forming-impact.mp4` | `8` | A body the size of Mars strikes the Earth; `4,000` particles each | `242` |
| `wormhole.mp4` | `9` | Its shape changed in the menu; through it and back | `233` |
| `gas-past-a-shape.mp4` | `13` | Eddies behind a cylinder; the layer raised and lowered; flow lines, speed and an airliner from the menu | over `200` |
| `fusion-reactor.mp4` | `14` | Our three `13 m` reactors, each whole and then cut open: 13-T with the cut through it by pressure, stress and field and the field round it from the menu; 13-H; 13-S | `126`, over `80`, over `100` |

`highlights.mp4` is 50 seconds cut from all six, `1280 × 720` and under `10 MB`, the most GitHub takes for
a video in a README on a free plan. `record.sh` does not make that one: it was cut separately.

The last column is the mean over the demo played without being filmed, at `1920 × 1080` on an RTX 4070
SUPER (2026-12-30). A film always plays at sixty, so it cannot show that an experiment is too slow.
For that reason there is none of the two black holes (`10`), which runs at `37`. The stream and the creek
(`11`, `12`) have none while the water is worked on.

## Making one

```sh
cargo build --release
demos/record.sh solar-system 60    # a picture for each second, in target/demo-frames: look at these first
demos/record.sh solar-system       # the film
```

The film is made by Blender, which has the encoder in it (`encode.py`); give its program as `BLENDER`
if `blender` is not found. The frames take a few gigabytes until it is done.

A demo of more than one run, as the reactors', has a directory in it for each run after the first, and the
film joins them.

Each demo is a directory with a `script.txt`, whose lines are explained in
[`src/demo/script.rs`](../src/demo/script.rs), and any settings it needs (`collision.toml`,
`reactor.toml`, as in [`config/`](../config/README.md)). Your own saved settings are not used and not
changed. Clicks are at pixels of a screen `1920 × 1080`: after a change to the menu, look again.

| File | Job |
| --- | --- |
| `record.sh` | Plays a demo, writes its frames, and has the film made. |
| `encode.py` | The frames to an `.mp4`, in Blender. |

A caption stands by itself: whoever sees one scene alone, or a clip cut from a film, has not read the last one.
