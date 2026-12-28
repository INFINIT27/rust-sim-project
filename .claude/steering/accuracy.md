---
inclusion: always
---

# SOP: what is shown is what is simulated, and a test says so

## Rule

**Nothing is drawn, printed in a panel or quoted in a document unless a test holds
it to what the simulation reckons, or the ledger says plainly that none does.**

The ledger is [`tst/ACCURACY.md`](../../tst/ACCURACY.md): a row for each thing
shown, what reckons it, the test that holds the two together, and how far apart they
may be. A gap in it is allowed. A gap nobody wrote down is not.

## Why

On 2026-12-28 the fusion reactor was gone through by hand, after every test had
passed. Each kind of fault found there has a guard here:

| What was wrong | Why no test saw it | Guard |
| --- | --- | --- |
| Coil cases were reckoned up to a seventh thicker than drawn, which hid that one reactor's coils are over their limit | The model and the sum each had tests; nothing compared them | 1. Agreement |
| The coils' peak field was taken at the case's face, not where the winding begins | It was tested against our own formula, not a published figure | 2. Reference |
| The plasma's current was cut too coarsely for its field at the edge | Finer cells had been tried for the pushes only, before the field was drawn | 3. Resolution |
| Two figures in a README's table were from before a change | Nobody recomputes a document | 4. Quoted figures |
| A limit was close, then passed | The test asked only for "under 95%", and could simply have been loosened | 5. Limits |

## The five guards

### 1. Agreement: compare the two ends, not each with itself

Where a shape, a place or a value is both shown and reckoned, one test reads **what
is really shown** (the shipped `.obj`, the mesh's vertices, the row's text) and
compares it with **what the simulation really uses**.

- Do not compare a constant with the constant it was copied from.
- Do it for every size and variant that ships, not only the one being worked on.
- Measure along the right direction: a thickness straight through, not aslant.

### 2. Reference: at least one figure from outside

Every new law or quantity is held to a published figure, or to an exact solution,
that was not used to set it. Cite the source as the constants' SOP asks. If a value
was tuned to the figure, say so: it is then a fit, and not evidence. If no figure
was found, the ledger's row says `no reference found`.

### 3. Resolution: twice as fine changes nothing that is shown

Every grid, step or count has a test that doubles it and bounds the change **in each
quantity that is shown from it**. When something new is drawn from an old
computation, the old test does not cover it: add the new quantity.

### 4. Quoted figures: a document's numbers are read back

A result quoted in a `README.md` (not an input, and not history in the changelog) is
read out of the file by a test and compared with what comes out now. If it is not
worth a test, do not quote it: name the test that prints it.

### 5. Limits: what is over its limit is listed by name

A test of a limit compares the **whole list** of what is over it with the list
written in the test, so it fails when something new goes over and also when something
listed no longer does. Never widen the bound to make it pass. What is on the list is
also told to the user and shown in the panel.

## Tolerances

Write down the tolerance, and why it is acceptable, **before** looking at the
result where you can. If the result misses it, find out why first. A tolerance may be
raised only with a comment that says what causes the rest ("straight pieces cut the
bends short").

## The ledger

One section for each experiment, with rows of this form:

```markdown
| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `part:Magnets` the coils' field | `plasma::rings` | `what_is_drawn_lies_where_it_is_reckoned_to` | 3 cm |
| `part:Glow` the light it gives | nothing | not held: chosen for looks | |
```

`Held by` is the name of a test, or `not held:` and the reason. An experiment that
has not been gone through says `Not yet gone through.` and nothing more.

`tst/accuracy_tests.rs` fails if an experiment has no section, if a drawn part, a
model's material or a strained member of the reactor has no row, if a named test
does not exist, or if a gap has no reason. It cannot tell whether a test is a good
one: that is what the checklist is for.

## Checklist before finishing a change

- [ ] Everything new that is shown has a row in the ledger.
- [ ] Its test reads what is really shown, on every shipped variant.
- [ ] It was held to a figure from outside, or the row says there is none.
- [ ] Doubling the resolution was tried on what is now shown.
- [ ] Figures quoted in documents are read back by a test, or were removed.
- [ ] Nothing went over a limit without being listed and told to the user.
- [ ] No tolerance was widened without its cause written beside it.
- [ ] Each new test was seen to fail: break the thing it guards once, and put it back.
- [ ] The report to the user says what is **not** held, not only what is.

## Related SOPs

- [`constants.md`](constants.md): every value's source and reason.
- [`changelog.md`](changelog.md): a corrected result is a `Fixed` entry, with the old figure and the new.
