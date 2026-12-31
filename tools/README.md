# `tools/` — scripts run by hand

> **Purpose:** the full checks to run before a push, and the scripts whose output is kept in the repository.
> The app and its build never run them.
> **Edit here to:** change what is checked before a push (`check.ps1`), or how a shape of the gas experiment looks or is built
> ([`blender/`](blender/README.md)).
> **Not here:** `fetch-sky`, which is a Rust program ([`src/sky/`](../src/sky/README.md)).

| File or directory | Job |
| --- | --- |
| `check.ps1` | Builds the package and runs every check, stopping at the first that fails; GitHub runs only a few of them ([`CONTRIBUTING.md`](../CONTRIBUTING.md#before-every-push-the-full-checks)). |
| [`blender/`](blender/README.md) | The gas experiment's shapes, modelled in Blender. |
