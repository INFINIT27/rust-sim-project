# `src/demo/` — the app driven by a script, and filmed

> **Purpose:** Play a script of keys, clicks and camera moves in the running app, and write its
> frames for a film.
> **Edit here to:** add something a script can do, or change how it is timed.
> **Not here:** the scripts and their films, in [`demos/`](../../demos/README.md), and the caption and
> pointer drawn over the picture, in [`ui/demo.rs`](../ui/README.md).

`RGA_DEMO=<name>` plays `demos/<name>/script.txt`. Keys, pointer and wheel are sent as the events a
keyboard and a mouse make, so a demo is the app being used; only the camera is placed directly.

## What lives here

| File | Job |
| --- | --- |
| `mod.rs` | What a demo is, and how its time goes. |
| `script.rs` | `parse`: a script's text into `Script`, `Step` and `Action`. Its docs show every kind of line. |
| `player.rs` | `DemoPlugin` and `Demo`: does each step when its time comes, moves the camera (`Pose`), and writes the frames. |
| `constants.rs` | The variables' names, and how long a frame is. |

## Conventions specific to this directory

- While a demo plays, every frame is a sixtieth of a second long, whatever it took. That hides an
  experiment too slow for the screen, so measure it first: see
  [`demos/README.md`](../../demos/README.md).
- It knows nothing of any one experiment: a script names bodies, keys and pixels only.
