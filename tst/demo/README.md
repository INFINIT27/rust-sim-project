# `tst/demo/` — tests for the demo player

> **Purpose:** Tests for [`src/demo/`](../../src/demo/README.md): reading a script, and playing it.
> **Edit here to:** add or fix a test of a script's lines or of what they do.
> **Not here:** the scripts themselves, in [`demos/`](../../demos/README.md).

## What lives here

| File | Subject | Shape of the tests |
| --- | --- | --- |
| `script_tests.rs` | `script.rs` | Every kind of line, and what is refused, with its line's number. |
| `player_tests.rs` | `player.rs` | Every script in `demos/` can be read and names keys there are; keys, clicks and drags reach the app and a person's own do not; where the camera goes. |
