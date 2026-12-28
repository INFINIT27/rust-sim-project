# `src/bin/`: programs beside the app

> **Purpose:** Small programs built with the crate, each run by hand.
> **Edit here to:** add a tool that has to use the crate's own code.
> **Not here:** the app itself (`src/main.rs`), or what a tool does (its module in the crate).

| File | What it does |
| --- | --- |
| `fetch_sky.rs` | `fetch-sky`: downloads NASA's Milky Way map and the star catalogues and makes the real sky's files in `assets/sky/`, through [`src/sky/`](../sky/README.md). |
