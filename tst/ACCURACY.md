# What is shown, and what holds it to the simulation

> **Purpose:** The ledger of accuracy: a row for each thing an experiment draws or says, what
> reckons it, the test that holds the two together, and how far apart they may be.
> **Edit here to:** add a row for anything new that is shown, or to say plainly that nothing holds it.
> **Not here:** why, and what a good test of this kind is:
> [`.claude/steering/accuracy.md`](../.claude/steering/accuracy.md).

`accuracy_tests.rs` reads this file. `Held by` is the name of a test, or `not held:` and the reason.

## experiment_1

Not yet gone through.

## experiment_2

Not yet gone through.

## experiment_3

Not yet gone through.

## experiment_4

Not yet gone through.

## experiment_5

Not yet gone through.

## experiment_6

Not yet gone through.

## experiment_7

Not yet gone through.

## experiment_8

Not yet gone through.

## experiment_9

Not yet gone through.

## experiment_10

Not yet gone through.

## experiment_11

Not yet gone through.

## experiment_12

Not yet gone through.

## experiment_13

Not yet gone through.

## experiment_14

The fusion reactor, gone through on 2026-12-28.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `part:Machine` the vessel and what is in it | `reactor_flow::Vessel` | `the_machine_as_modelled_goes_round_the_plasma_and_not_into_it` | clear of the plasma |
| `part:Lid` the piece cut out | the same | `the_lid_fills_the_opening_and_nothing_else` | the opening's edges |
| `part:Fuel` how many ions fly | `plasma::particles` | `as_many_ions_fly_as_the_plasma_holds` | six deviations of a draw by lot |
| `part:Fuel` where an ion goes | `plasma::equilibrium` | `an_ion_goes_where_the_exact_field_takes_it` | as that test says |
| `part:Alphas` where they are born | `plasma::fusion` | `ions_are_born_hot_in_every_direction_and_where_they_should_be` | as that test says |
| `part:Neutrons` how many | the fusion power | `as_many_reactions_show_as_the_power_says` | exact, up to the most there is room for |
| `part:Exhaust` where it goes | `reactor_flow` | `the_exhaust_goes_from_the_plates_to_the_pumps_through_no_wall` | meets no wall |
| `part:Exhaust` how fast it goes | nothing | not held: gas is drawn slower than plasma by a chosen share | |
| `part:FieldLines` | `plasma::equilibrium` | `what_is_drawn_lies_where_it_is_reckoned_to` | `1e-5` of the flux |
| `part:Magnets` the coils' field | `plasma::rings` | `what_is_drawn_lies_where_it_is_reckoned_to` | 3 cm at its corners |
| `part:Magnets` outside the plasma, against the plasma's own field | `plasma::rings` | `outside_the_plasma_the_coils_make_about_the_field_it_is_reckoned_with` | 10% in ITER; its X-point is up to 1 m off in ours |
| `part:Magnets` between its corners | `plasma::rings` | not held: straight pieces were 1 to 3 cm off, and 11 cm at one place of the 10 m one, measured by hand | |
| `part:MagnetsLid` | the same | `the_field_is_open_where_the_machine_is` | the opening's edges |
| `part:Glow` its surfaces | `plasma::equilibrium` | `what_is_drawn_lies_where_it_is_reckoned_to` | `1e-5` of the flux |
| `part:Glow` how bright | nothing | not held: chosen for looks | |
| `part:Section` which part is where | the model | `every_part_is_where_it_is_modelled` | a square of the map |
| `part:Water` where its pipes run | `reactor_water` | `no_pipe_goes_through_what_is_modelled_but_the_vessels_wall` | meets nothing |
| `part:Water` how much flows | published flows | `as_much_flows_as_is_published_but_for_what_the_opening_leaves_out` | half a streak |
| `material:coil_case` its thickness and middle | `reactor_frame::coil` | `the_coils_are_drawn_where_and_as_thick_as_they_are_reckoned` | 5%, 4 cm |
| `material:winding` in the large coils, and the rings | `reactor_frame::coil`, `windings` | `the_coils_are_drawn_where_and_as_thick_as_they_are_reckoned` | 5%, 4 cm; rings 2 cm |
| `material:solenoid` its outside and its modules | `reactor_frame::windings` | `the_coils_are_drawn_where_and_as_thick_as_they_are_reckoned` | 2 cm |
| `material:solenoid` its inside | `reactor_frame::windings` | not held: the model is solid to the axis, and does not show it | |
| `material:brace` how thick and where | `reactor_frame::braced` | `what_braces_and_carries_is_drawn_as_thick_as_it_is_reckoned` | 3%, 4 cm |
| `material:vessel_steel` the inner wall's shells | `reactor_frame::inner_wall_pa` | `what_braces_and_carries_is_drawn_as_thick_as_it_is_reckoned` | 1 mm in the model |
| `material:carrier` its section | `reactor_frame::carrier` | `what_braces_and_carries_is_drawn_as_thick_as_it_is_reckoned` | 3%, 1 cm |
| `material:strut` under a long leg's divertor | `reactor_frame::struts_pa` | `what_braces_and_carries_is_drawn_as_thick_as_it_is_reckoned` | 2 mm at each corner |
| `material:strut` under ITER's divertor, and behind the blanket | nothing | not held: their strain is not reckoned | |
| `material:tungsten` the divertor's plates | `reactor_flow` | `what_goes_in_and_out_is_drawn_through_the_modelled_ports` | as that test says |
| `material:tungsten_dark` the wall round the plasma | `reactor_flow::Vessel` | `round_a_slimmer_plasma_it_closes_in_without_touching_it` | clear of the plasma |
| `material:port_steel` | nothing | not held: nothing is reckoned of it | |
| `material:guide_tube` the pellets' way | `reactor_flow` | `what_goes_in_and_out_is_drawn_through_the_modelled_ports` | as that test says |
| `material:pump_case` | `reactor_flow` | `the_exhaust_goes_from_the_plates_to_the_pumps_through_no_wall` | meets no wall |
| `page:Temperature` | `reactor_parts::loads` | `iters_parts_are_as_loaded_and_as_hot_as_they_were_designed_for` | ITER's published ranges |
| `page:Pressure` | `reactor_parts::loads` | `iters_field_is_most_about_where_and_as_strong_as_published` | 5% of ITER's 11.8 T |
| `page:Stress` against the sums | `reactor_strain` | `the_picture_is_strained_as_the_sums_have_it` | 10% under the most |
| `page:Field` | `reactor_magnets::field_squares` | `the_map_has_the_large_coils_field_in_them_and_the_others_everywhere` | 5% |
| `member:Coils` the pull on them | `plasma::structure` | `iters_coil_pulls_as_hard_as_is_published` | as that test says |
| `member:Coils` their stress | `reactor_frame::sway` | not held: no reference found for ours; it is a first check, not a design | |
| `member:Braces` | `reactor_frame::sway` | `iters_braces_bear_about_what_its_makers_reckon` | keys 20%; plates bear 40% or more of what is published |
| `member:InnerLegs` | `reactor_frame::inner_leg_pa` | not held: the formula gives half of ITER's published stress, so ITER's own is shown as published | |
| `member:InnerWall` | `plasma::structure` | `its_inner_wall_is_strained_about_as_published` | as that test says |
| `member:Carrier` the push on it | `plasma::structure` | `iters_halo_current_pushes_as_hard_as_is_published` | as that test says |
| `member:Struts` | `reactor_frame::struts_pa` | not held: no reference found | |
