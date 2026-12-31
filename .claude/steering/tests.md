---
inclusion: always
---

# SOP: a slow test is tagged heavy the day it is written

## Rule

**A test that takes more than 30 seconds in the full check
(`tools/check.ps1`) carries the heavy tag, in the same change that adds it.**
The everyday check then stays a few minutes long however many tests there are.

```rust
#[test]
#[cfg_attr(
    not(feature = "heavy-tests"),
    ignore = "heavy: run with --features heavy-tests, see tst/README.md"
)]
fn the_wing_lifts_as_published() {
```

## Why

By 2026-12-31 the full check took half an hour. The heavy tests were nearly half of
it, and of the `2611` others, `19` took two fifths of the processor's time. They
had grown one at a time, and nobody had been told.

## How to tell

1. Run the new test alone:
   `cargo test --no-default-features --lib <its name>`. **Over 15 seconds: tag it.**
   Beside the others, on a processor they fill, it takes about twice as long.
2. Run `tools/check.ps1`. It ends with the names of the untagged tests that took over
   30 seconds. Tag them, or make them quicker, before finishing the change. It names
   them and does not fail, as a slower or busier machine takes longer.

## Before tagging, make it quicker if that loses nothing

A coarser grid, a shorter run or one case of several often shows the same thing.
Never loosen a tolerance to do it ([`accuracy.md`](accuracy.md)).

## What a heavy test must leave behind

- **A quick sibling**: an untagged test of the same law or code on a small scene, so
  that the everyday check still notices when it breaks. If there is none and one
  cannot be written, say so in the comment above the test.
- **Its row in the ledger**, if it has one, stays as it is: a heavy test may hold a row
  of [`tst/ACCURACY.md`](../../tst/ACCURACY.md).

## When the heavy tests are run

`tools/check.ps1 -Heavy`, when a change touches what one of them covers, and when the
user asks. They run nowhere else: GitHub runs only the tests of `physics_utils`, and
those without the heavy ones. A report on a change says whether they were run.

## Where a test goes

- **It opens a GPU**: `tst/<layer>/<module>_gpu_tests.rs`, in a module named `gpu_tests`
  ([`tst/README.md`](../../tst/README.md#gpu-tests)). It may be heavy as well.
- **It is a search or a survey, not a check**: plain `#[ignore = "why"]`, never the
  heavy tag. Nothing runs it but a person.

## Checklist before finishing a change

- [ ] Each new test was run alone, and tagged if it took over 15 seconds.
- [ ] `tools/check.ps1` names no untagged slow test.
- [ ] Each test newly tagged has a quick sibling, or says why not.
- [ ] If the change touches what a heavy test covers, `tools/check.ps1 -Heavy` was run.

## Related SOPs

- [`accuracy.md`](accuracy.md): which tests a change needs.
- [`changelog.md`](changelog.md): a test moved to or from the heavy ones is an entry.
