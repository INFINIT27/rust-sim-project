# What is shown, and what holds it to the simulation

> **Purpose:** The ledger of accuracy: a row for each thing an experiment draws or says, what
> reckons it, the test that holds the two together, and how far apart they may be.
> **Edit here to:** add a row for anything new that is shown, or to say plainly that nothing holds it.
> **Not here:** why, and what a good test of this kind is:
> [`.claude/steering/accuracy.md`](../.claude/steering/accuracy.md).

`accuracy_tests.rs` reads this file. `Held by` is the name of a test, or `not held:` and the reason.

## experiment_1

Gone through on 2026-12-28. Its bodies are piles of particles.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `body:size` the two planets' mass and size | `collision::aggregate` | `the_built_body_has_the_planet_s_mass_centre_and_motion` | as that test says |
| `body:particles` where they are drawn | the GPU's own buffer | `the_record_offsets_match_the_physics_layout` | exact |
| `quoted:impact` when they meet and how fast | the laws of motion | `the_quoted_impact_time_and_speed_are_what_the_laws_give` | as that test says |
| `motion:gravity` the forces between them | `compute::particles` | `the_gpu_and_the_cpu_agree_over_an_hour` | as that test says |
| `outcome:debris` what is thrown off | `collision` | `at_twice_the_escape_speed_the_hot_rubble_impact_throws_off_about_what_the_scaling_law_says` | as that test says |
| `detail:particles` what more particles change | `particle_detail` | not held: the picture is not settled at the particles shipped, and `notes.md` says what is known of it |  |

## experiment_2

Gone through on 2026-12-28.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `body:size` the three bodies' size | nothing: some `157` times an Earth's, to be seen, and they meet at it | `only_the_rings_bodies_are_not_their_true_size` | listed there by name, and told in its description |
| `body:start` where they begin and how fast | `ring_circular_speed_units_s` | `the_circular_speed_matches_the_documented_derivation` | as that test says |
| `motion:orbits` where they go later | `core::integrator` | not held: chaotic, so no two step sizes agree for long |  |

## experiment_3

Gone through on 2026-12-28.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `body:size` every body's size | published radii | `every_body_is_stored_at_its_true_size` | rounding |
| `body:place` where it is drawn | `core::scene` | `every_body_is_drawn_where_it_is_to_a_twenty_fifth_of_its_radius` | 4% of its radius, at Jupiter's moons |
| `motion:year` the Earth's year | `core::integrator` | `earth_completes_one_orbit_in_one_year_and_comes_back` | as that test says |
| `motion:planets` the others' years | published periods | `the_orbital_periods_are_the_real_years` | as that test says |
| `light:eclipse` shadows of one body on another | `render::eclipse` | `io_casts_a_total_shadow_on_jupiter` | as that test says |
| `phases:start` where on its orbit each begins | published | not held: the planets' orbits are circles in one plane, so only where they begin is real |  |

## experiment_4

Gone through on 2026-12-28.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `body:size` every body's size | published radii | `every_prop_is_stored_drawn_and_collided_at_one_true_radius` | rounding |
| `motion:month` Io's orbit | `core::integrator` | `io_completes_one_orbit_in_one_period_and_comes_back` | as that test says |
| `motion:resonance` the periods' 1:2:4 | published distances | `the_laplace_resonance_falls_out_of_the_real_distances` | as that test says |
| `phases:start` where on its orbit each moon begins | nothing | not held: chosen, and not a date's |  |

## experiment_5

Gone through on 2026-12-28.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `body:size` the row's sizes | published radii | `the_ratios_on_screen_are_the_published_ones` | as that test says |

## experiment_6

Gone through on 2026-12-28.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `picture:shader` the picture | its twin in `render::kerr_ray` | `the_shader_mirrors_its_twin` | the same lines |
| `picture:paths` the way light bends | `relativity::kerr` | `the_twin_finds_the_same_crossings_as_the_f64_tracer` | as that test says |
| `picture:shadow` the shadow's outline | Bardeen (1973) | `the_shadow_seen_edge_on_matches_bardeen` | as that test says |
| `picture:disc` the disc's light | its flux and temperature | `the_disc_shines_with_g_to_the_fourth_times_its_flux_at_g_times_its_temperature` | as that test says |
| `picture:exposure` how bright it all is | nothing | not held: chosen for looks, as film |  |
| `body:stars` where the S-stars orbit | `core::integrator` | `the_s_stars_hold_their_close_orbits_under_the_scene_s_gravity` | as that test says |
| `body:stars-place` how near they are | nothing: far closer than the real ones | `each_star_orbits_just_outside_the_disc_and_its_tidal_radius` | as that test says |
| `picture:rest` the rest of the scene behind the hole | nothing | not held: only the disc and the sky are bent round it (`notes.md`) |  |

## experiment_7

Gone through on 2026-12-28.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `body:size` both bodies' size | published radii | `both_bodies_are_stored_at_their_true_radius` | rounding |
| `motion:month` the Moon's orbit | `core::integrator` | `the_moon_completes_one_orbit_in_one_period_and_comes_back` | as that test says |

## experiment_8

Gone through on 2026-12-28. The same particles as `experiment_1`.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `body:start` the angular momentum it begins with | `moon_forming` | `the_start_carries_the_orbit_s_angular_momentum_about_the_z_axis` | as that test says |
| `body:particles` how large each is drawn | its density | `after_a_fluid_impact_no_particle_is_drawn_larger_than_in_uncompressed_rock` | as that test says |
| `outcome:disc` how much is left in orbit | `collision` | not held: some `0.8%` of the mass, less than published, and why is open (`notes.md`) |  |

## experiment_9

Gone through on 2026-12-28.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `picture:shader` the picture | its twin in `render::wormhole_ray` | `the_shader_mirrors_its_twin` | the same lines |
| `picture:paths` which sky each ray reaches | `relativity::wormhole` | `every_ray_reaches_the_sky_the_f64_path_does` | as that test says |
| `picture:width` how wide the mouth looks | its impact parameter | `the_mouth_from_outside_is_as_wide_as_its_impact_parameter` | as that test says |
| `camera:place` where the camera flies | `relativity::wormhole` | `the_camera_goes_where_its_light_comes_from` | as that test says |
| `body:motion` what coasts through | `core::wormhole` | `a_body_that_crosses_keeps_its_energy_and_its_angular_momentum` | as that test says |

## experiment_10

Gone through on 2026-12-28.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `picture:shader` the picture | its twin in `render::binary_ray` | `the_shader_mirrors_its_twin` | the same lines |
| `picture:sky` where the sky is seen | `relativity::superposed` | `the_sky_is_where_the_reference_says` | as that test says |
| `picture:two-holes` two holes' spacetime, added | an exact solution | not held: there is none to hold it to; one alone, and both from afar, are right (`superposed_tests`) |  |
| `body:orbit` how they fall together | `relativity::binary` | `a_wide_orbit_decays_as_peters_says` | as that test says |
| `body:remnant` what they become | published fits | `the_remnant_is_what_its_fits_were_built_to_give` | as that test says |
| `disc:gas` the gas round them | `render::binary_disc` | `the_flux_peaks_where_the_thin_disc_says` | as that test says |

## experiment_11

Gone through on 2026-12-28.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `surface:place` the bed and the water | the solver's cells | `the_bed_and_the_water_are_drawn_where_the_solver_has_them` | 0.1 mm; a tenth of a percent of the water, under 1 cm deep, is not drawn |
| `surface:shader` how the shader places it | its twin in `render::water_surface` | `the_shader_mirrors_its_twin` | the same lines |
| `surface:colour` blue to white | the Froude number | `the_colour_is_by_the_froude_number_and_dry_cells_are_still` | exact |
| `solver:law` how it flows | exact solutions (SWASHES) | `transcritical_flow_over_a_bump_jumps_where_rankine_hugoniot_says` | as that test says |
| `solver:cells` depth, volume and what flows out | `compute::shallow_water` | `cells_half_as_wide_show_the_same_stream` | 1%; 2 cm of depth but for a fiftieth of the cells |
| `panel:peaks` the fastest cell and the highest Froude number | the same | `cells_half_as_wide_show_the_same_stream` | 5% and 8% |
| `panel:figures` the figures from the GPU | their twin | `the_gpus_tracers_and_figures_are_the_twins` | as that test says |
| `line:tracers` the streaks | the water's velocity | `a_tracer_rides_uniform_flow_exactly_and_ages` | as that test says |

## experiment_12

Gone through on 2026-12-28. Drawn as `experiment_11` is.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `surface:place` the bed and the water | the solver's cells | `the_bed_and_the_water_are_drawn_where_the_solver_has_them` | 0.1 mm |
| `fall:path` where the falling sheet goes | `fluid::jet` | `the_sheet_leaves_at_three_halves_of_critical_speed_and_falls_a_parabola` | 3% in speed, 2 mm in place |
| `fall:water` how much is in it | the same | `the_falling_sheet_neither_makes_nor_loses_water` | 1e-5 |
| `fall:shader` the sheet through the parcels | nothing | not held: that its shader reads the parcels as laid out is tested, how it joins them is not |  |
| `fall:white` the white in it | nothing | not held: chosen for looks |  |
| `solver:cells` depth, volume and what flows out | `compute::shallow_water` | not held: measured on 2026-12-28 and too long for a test; on cells of `2.5 cm` for `5` the volume is `0.2%` less after a minute |  |
| `panel:volume` the water there is | the cells | not held: what is in the air over the fall is left out, some `0.3%` |  |
| `panel:peaks` the fastest cell and the highest Froude number | the same | not held: a fifth higher on cells half as wide, and not settled; the panel says they are one cell's |  |

## experiment_13

Gone through on 2026-12-28.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `shape:formula` the cylinder, sphere, block, wing, building and deck | `fluid::gas_shapes` | `a_model_drawn_for_a_formula_lies_on_its_surface` | 0.001 nodes; the wing 0.02 |
| `shape:model` the car, rocket, airliner, saloon, racing car and turbine | `fluid::gas_mesh` | `the_solid_the_gas_meets_reaches_all_that_is_drawn` | a quarter of a node inwards |
| `shape:thickened` how much fatter their thin parts are for the gas | the same | `the_shapes_the_grid_fattens_are_those_the_readme_names` | listed there by name; the panel says how much |
| `shape:file` a model of one's own | the same | not held: it may be anything; the panel says how much fatter it is |  |
| `slice:place` where the slice, smoke and lines are, and the slice's pressure | the lattice | `the_shaders_place_and_measure_the_gas_as_the_crate_does` | the same lines |
| `line:smoke` where the smoke and lines go | `compute::gas_tracers` | `smoke_and_lines_follow_a_uniform_wind` | as that test says |
| `panel:drag` the drag's law | the published DFG benchmark | `the_dfg_cylinder_at_reynolds_20_on_a_coarse_grid_is_near_the_published_values` | as that test says |
| `panel:shedding` how often it sheds | Roshko (1954) | `the_cylinder_sheds_at_roshko_s_strouhal_number` | 5%, at Re 100 |
| `solver:nodes` the shipped run's drag and shedding | the lattice | `nodes_half_as_far_apart_show_the_same_drag_and_shedding` | 3% (measured `1.7` and `1.0`) |
| `panel:others` the other shapes' drag and lift | published figures | not held: few were found in the open; the deck sheds half again too fast, the racing car's lift is not resolved (`notes.md`) |  |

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
