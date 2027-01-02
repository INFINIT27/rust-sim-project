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
| `body:place` where it is drawn | `core::scene`, counted from the camera | `a_planet_the_camera_keeps_to_does_not_shake` | `2` parts in `100,000` of its radius, as seen from near it |
| `motion:year` the Earth's year | `core::integrator` | `earth_completes_one_orbit_in_one_year_and_comes_back` | as that test says |
| `motion:planets` the others' years | published periods | `the_orbital_periods_are_the_real_years` | as that test says |
| `light:eclipse` shadows of one body on another | `render::eclipse` | `io_casts_a_total_shadow_on_jupiter` | as that test says |
| `light:exposure` how bright what the star lights is | `render::exposure` | `white_paper_is_as_bright_at_every_planet` | `0.1%`; the camera adapts, so two planets seen one after the other do not show which gets more light |
| `phases:start` where on its orbit each begins | published | not held: the planets' orbits are circles in one plane, so only where they begin is real |  |
| `body:shape` each body's flattening, and the Moon's and Mars's relief | the IAU's radii | `every_model_has_the_iau_s_radii_and_wears_its_map_the_right_way` | `2` parts in a million; under `22 km` of relief on Mars, `11` on the Moon |
| `body:map` what is where on it | survey maps | `the_maps_have_their_landmarks_where_they_are` | landmarks on the Earth and the Moon; the Earth's clouds begin as real ones, of three days put together |
| `clouds:drawn` the Earth's clouds | `fluid::clouds` | `the_shader_draws_the_clouds_that_were_worked_out` | `0.03` of cover at the worst place |
| `clouds:way` where the wind carries them | the same | `clouds_are_carried_round_with_the_air_and_over_the_poles` | a place of the grid (`78 km`) in a quarter of a turn |
| `clouds:cover` how much cloud, and how soon | a rule | not held: that rising air makes cloud is true, but how much is chosen; the air here has no moisture |  |
| `clouds:time` how fast the weather goes | `render::surfaces` | `the_earth_puts_on_its_clouds_and_the_weather_goes_by_its_turning` | `0.1%` of the turning that is seen, at a fast clock |
| `clouds:pace` how fast it goes at a slow clock | `render::weather` | not held: chosen, at least three hours of it a second, so that the clouds are seen to flow; it is then ahead of the clock |  |
| `weather:waves` how its waves travel | `fluid::atmosphere` | `a_lone_wave_drifts_west_at_the_exact_rate` | `0.01%` of an exact solution |
| `weather:belts` westerlies, and easterlies nearer the equator | the same | `the_winds_blow_where_the_earth_s_do` | which way they blow, and roughly how fast; no reference found for their strength |
| `weather:grid` its mean winds | the same | `a_grid_twice_as_fine_has_the_same_climate` | `5 m/s` on a grid twice as fine |
| `weather:day` which storms there are | the same | not held: a weather that could be, new each time, not any day's; and near the equator its equations do not hold |  |
| `body:slopes` which way slopes face | measured heights | `slopes_are_drawn_along_east_and_north` | as that test says |
| `body:lean` which way its poles point | the IAU's 2015 report | `every_planet_leans_as_published` | its orbit's inclination, which the scene leaves out |
| `body:turn` which side is lit | the same | `it_is_noon_at_greenwich_at_the_start_of_j2000` | `0.1°` |
| `body:spin` how fast it turns | the same | not held: at this clock the planets that spin fastest would flicker, so none is drawn past a quarter of a turn a second |  |
| `body:colour` its overall colour | measured albedos | not held: brightened `1.2` times, and only the script that makes the maps sees to it |  |
| `rings:place` Saturn's rings | NASA's fact sheet | `saturn_s_rings_are_where_they_are_published_to_be` | `1 km` inside, `0.02%` outside |
| `rings:shade` where their shadow falls, and Saturn's | `render::eclipse` | `saturn_and_its_rings_shade_each_other` | `2%` of its radius |
| `rings:dark` how dark it is | how much each ring hides | `a_shadow_stops_only_the_star_s_light` | no darker than the night side; how much each hides is a published range, shared out by brightness |
| `light:night` how bright a night side is | nothing | not held: truly black, and drawn at a hundredth of day to be seen at all |  |
| `saturn:hexagon` the six-sided jet stream round its north pole | Hubble's map and Cassini's outline | not held: only the script that makes the map sees to it. It does not drift, and how dark its two edge lines are is chosen |  |
| `sun:spots` the Sun's spots | nothing | not held: invented, within their real bands |  |

## experiment_4

Gone through on 2026-12-28.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `body:size` every body's size | published radii | `every_prop_is_stored_drawn_and_collided_at_one_true_radius` | rounding |
| `motion:month` Io's orbit | `core::integrator` | `io_completes_one_orbit_in_one_period_and_comes_back` | as that test says |
| `motion:resonance` the periods' 1:2:4 | published distances | `the_laplace_resonance_falls_out_of_the_real_distances` | as that test says |
| `phases:start` where on its orbit each moon begins | nothing | not held: chosen, and not a date's |  |
| `body:facing` the side each moon shows Jupiter | `attitude` | `a_facing_moon_shows_longitude_zero_and_keeps_its_pole` | rounding |
| `body:map` what is where on Jupiter | Cassini's map | not held: which system its longitudes are in is not said |  |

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
| `clouds:drawn` the Earth's clouds | `fluid::clouds` | `the_shader_draws_the_clouds_that_were_worked_out` | `0.03` of cover at the worst place |
| `clouds:way` where the wind carries them | the same | `clouds_are_carried_round_with_the_air_and_over_the_poles` | a place of the grid (`78 km`) in a quarter of a turn |
| `clouds:cover` how much cloud, and how soon | a rule | not held: that rising air makes cloud is true, but how much is chosen; the air here has no moisture |  |
| `clouds:time` how fast the weather goes | `render::surfaces` | `the_earth_puts_on_its_clouds_and_the_weather_goes_by_its_turning` | `0.1%` of the turning that is seen, at a fast clock |
| `clouds:pace` how fast it goes at a slow clock | `render::weather` | not held: chosen, at least three hours of it a second, so that the clouds are seen to flow; it is then ahead of the clock |  |
| `weather:waves` how its waves travel | `fluid::atmosphere` | `a_lone_wave_drifts_west_at_the_exact_rate` | `0.01%` of an exact solution |
| `weather:belts` westerlies, and easterlies nearer the equator | the same | `the_winds_blow_where_the_earth_s_do` | which way they blow, and roughly how fast; no reference found for their strength |
| `weather:grid` its mean winds | the same | `a_grid_twice_as_fine_has_the_same_climate` | `5 m/s` on a grid twice as fine |
| `weather:day` which storms there are | the same | not held: a weather that could be, new each time, not any day's; and near the equator its equations do not hold |  |
| `body:facing` the side the Moon shows | `attitude` | `the_moon_puts_on_its_model_and_faces_the_earth` | rounding; the real one nods by up to `7°` |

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
| `picture:sky` where the stars' light comes from | `relativity::superposed` | `the_sky_is_where_the_reference_says` | as that test says |
| `picture:two-holes` two holes' spacetime, added | an exact solution | not held: there is none to hold it to; one alone, and both from afar, are right (`superposed_tests`) |  |
| `body:orbit` how they fall together | `relativity::binary` | `a_wide_orbit_decays_as_peters_says` | as that test says |
| `body:remnant` what they become | published fits | `the_remnant_is_what_its_fits_were_built_to_give` | as that test says |
| `disc:gas` the gas round them | `render::binary_disc` | `the_flux_peaks_where_the_thin_disc_says` | as that test says |

## experiment_11

Gone through on 2026-12-30. Its ground was modelled in Blender; it is no real place.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `surface:place` the bed and the water | the solver's cells | `the_bed_and_the_water_are_drawn_where_the_solver_has_them` | 0.1 mm; a tenth of a percent of the water, under 1 cm deep, is not drawn |
| `bed:heights` the ground the water runs over | `assets/stream/ground.bin` | `the_grid_is_the_ground_in_whole_cells` | exact: the mean over each cell |
| `bed:pictures` its colours and fine grain | the same scene in Blender | `the_streams_pictures_are_of_its_own_ground` | grass on the banks and none under water, to half a metre |
| `bed:grain` pebbles, cracks and blades finer than `5 cm` | the slopes' picture | not held: for the eye only; to the water they are Manning's roughness | |
| `surface:shader` how the shader places it | its twin in `render::water_surface` | `the_shader_mirrors_its_twin` | the same lines |
| `surface:colour` blue to white | the Froude number | `the_colour_is_by_the_froude_number_and_dry_cells_are_still` | exact |
| `surface:clear` how much of the bed shows through | the water's depth | `clear_water_hides_its_bed_the_more_the_deeper_it_is_unless_it_is_white` | exact; how clear it is is chosen |
| `solver:law` how it flows | exact solutions (SWASHES) | `transcritical_flow_over_a_bump_jumps_where_rankine_hugoniot_says` | as that test says |
| `solver:cells` depth, volume and what flows out | `compute::shallow_water` | `cells_half_as_wide_show_the_same_stream` | 1% (means over 20 s: it swirls behind the boulders); 2 cm of depth but for a fiftieth of the cells |
| `panel:peaks` the fastest cell and the highest Froude number | the same | `cells_half_as_wide_show_the_same_stream` | 5% and 12%: on finer cells they are 3% and 10% higher |
| `panel:figures` the figures from the GPU | their twin | `the_gpus_tracers_and_figures_are_the_twins` | as that test says |
| `line:tracers` the streaks | the water's velocity | `a_tracer_rides_uniform_flow_exactly_and_ages` | as that test says |

## experiment_12

Gone through on 2026-12-31. Its ground was modelled in Blender; it is no real place. Drawn as `experiment_11` is.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `surface:place` the bed and the water | the solver's cells | `the_bed_and_the_water_are_drawn_where_the_solver_has_them` | 0.1 mm |
| `bed:heights` the ground the water runs over | `assets/creek/ground.bin` | `the_shipped_grounds_are_the_same_on_any_grid` | exact: the mean over each cell |
| `bed:pictures` its colours and fine grain | the same scene in Blender | `the_creeks_pictures_are_of_its_own_ground` | grass on the banks and none under water, to half a metre |
| `bed:grain` pebbles, cracks and blades finer than `5 cm` | the slopes' picture | not held: for the eye only; to the water they are Manning's roughness | |
| `fall:brink` where the water leaves the ground | the ground's cliff | `the_ground_breaks_off_where_the_water_is_to_fall` | a cell, right across the valley |
| `fall:path` where the falling sheet goes | `fluid::jet` | `the_sheet_leaves_at_three_halves_of_critical_speed_and_falls_a_parabola` | 3% in speed, 2 mm in place |
| `fall:water` how much is in it | the same | `the_falling_sheet_neither_makes_nor_loses_water` | 1e-5 |
| `fall:shader` the sheet through the parcels | nothing | not held: that its shader reads the parcels as laid out is tested, how it joins them is not |  |
| `fall:white` the white in it | nothing | not held: chosen for looks |  |
| `solver:cells` depth, volume and what flows out | `compute::shallow_water` | not held: measured on 2026-12-31 and too long for a test; on cells of `2.5 cm` for `5` the volume is `0.4%` more after four minutes and what flows out the same |  |
| `panel:volume` the water there is | the cells | not held: what is in the air over the fall is left out, some `0.3%` |  |
| `panel:peaks` the fastest cell and the highest Froude number | the same | not held: `15%` and `28%` higher on cells half as wide, and the second not settled; the panel says they are one cell's |  |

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
| `panel:ripple` the helium a tokamak's coils let out | `fluids::uneven`, `compute::plasma_ions` | `eighteen_coils_hold_iters_helium_and_not_our_slim_ones` | ITER's under `0.75%`, published `0.5` or less; with eighteen coils `65` to `90%` of 13-T's `28%` in `30 ms`, and with its own under a tenth of that. Its `5%`: `3.3%` was seen once in `0.3 s`, the rest is taken to follow. The `12 m` one's (`12%`): not held, seen once |
| `panel:ripple` the field it flies in | `fluids::uneven` | `its_ions_fly_in_the_field_of_its_own_coils` | 3 mT |
| `panel:ripple` how uneven that is | `fluids::uneven` | `iters_field_ripples_as_it_is_said_to_and_ours_as_we_say` | ITER's `1.0` to `1.3%`, published "well over 1" |
| `panel:ripple` what it does to the wall | `reactor_design::helium_on_wall_w_m2` | `what_lost_helium_does_to_the_wall_is_told_where_any_is_lost` | as written; that it lands as unevenly as ITER's is taken, not held |
| `panel:held` how long other fits say it holds its heat | `plasma::confinement` | `how_sure_each_is_of_feeding_the_grid_is_as_the_readme_has_it` | as written, over the one used |
| `readme:third` the third's and the fourth's figures | `reactor_compare` | `the_third_and_the_fourth_come_to_what_the_readme_has` | as written |
| `part:Machine` what goes in and out passes between its coils | `reactor_flow::Divertor` | `nothing_that_goes_in_or_out_goes_through_a_coil` | clear of their cases as reckoned, but for **the pellets' tube of the 18-coil models**, drawn `0.18` and `0.07 m` into the coil at the opening's edge: seen only with the machine closed |
| `part:Water` the way of each pipe | `reactor_water::water_pipes` | `no_pipe_goes_back_into_the_vessel` | never in again once it is out |
| `panel:coils` how wide a case is | `reactor_frame::coil_wide_m` | `cases_as_narrow_all_round_as_at_the_leg_would_have_too_little_to_spare` | `81%` of what they may bear, and `93%` were they as narrow all round |
| `readme:sure` each run as suits it | `reactor_compare` | `how_sure_each_is_of_feeding_the_grid_is_as_the_readme_has_it` | as written; that no other run is better is from a survey, not held |
| `readme:over_time` what each gives the grid as the same is done to it | `reactor_record` | `the_readmes_table_is_what_was_recorded` | `1 MW` of what is written, in the full suite |
| `readme:over_time` what ends the stellarator | `reactor_record` | `the_stellarator_rides_out_half_its_heating_lost_but_not_all_of_it` | as that test says; how long it may be past its limit is chosen |
| `readme:over_time` the step they are run by | `reactor_record` | `a_finer_step_gives_the_same` | fusion to `2%` |
| `part:Neutrons` how many | the fusion power | `as_many_reactions_show_as_the_power_says` | exact, up to the most there is room for |
| `panel:drive` how long the solenoid lasts if the waves fall short | `plasma::current`, `fluids::pulse` | `what_the_waves_do_not_drive_uses_the_solenoid_up_over_hours` | as that test says; the waves reckoned drive `0.51`, and the best measured `0.35`, which is enough for the third: `only_the_third_burns_without_end_on_waves_no_better_than_measured` |
| `panel:solenoid` the field its winding is in, and what it bears | `reactor_frame::solenoid_bears` | `the_solenoid_of_the_third_is_strained_far_less_than_iters` | against ITER's by the same sum; what it may bear was not found |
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
| `member:Shell` between the hybrid's coils | `plasma::cage` | `how_hard_its_steel_is_strained_goes_to_the_panel` | that it is told and under its limit; a first check by beams, no reference found |

### Our hybrid

Built on 2026-12-29: the slim tokamak with its main coils bent. Its scene and panels are the tokamaks', above; what is its own is here. That twist from coils adds to a current's, and that the plasma keeps its shape and holds its heat as the slim one's does, is **taken**, and not held.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `mix:coils` its cases | `plasma::twisters` | `its_cases_are_drawn_round_the_coils_whose_field_is_reckoned` | 1 mm |
| `mix:shell` the shell between them | `plasma::cage` | `as_much_shell_is_drawn_as_was_reckoned` | exact |
| `mix:rings` its rings and solenoid | `hybrid::windings` | `what_goes_round_its_axis_is_drawn_where_its_field_is_reckoned_from` | 1 mm |
| `mix:rings` where they are cut | the opening | `its_rings_are_cut_out_of_the_opening_and_its_solenoid_is_not` | `0.001` of a turn's angle |
| `mix:lid` which coils are cut out | the opening | `what_is_cut_out_is_the_coils_in_the_opening` | 15% of their corners |
| `mix:steel_colour` its steel's colours | `plasma::cage` | `it_is_coloured_by_its_own_strain_and_red_past_what_it_may_bear` | exact |
| `mix:room` its cases beside each other | `hybrid::case_half_m` | `no_case_touches_the_next` | `4 cm` are left |
| `mix:fittings` vessel, ducts, ports, valves, tube | `hybrid::refit` | `nothing_of_its_model_goes_through_a_case` | none does |
| `mix:pipes` its water's and salt's | `fluids::reactor_water` | `none_of_its_pipes_goes_through_a_case` | `0.1 m` are left |
| `mix:thickness` how finely its steel is cut | `plasma::cage` | `its_steel_holds_with_room_to_spare_however_finely_it_is_cut` | cases `0.76` to `0.84`, shell `0.60` |
| `mix:twist` the twist it is said to have | `plasma::traced` | `its_coils_add_the_twist_it_is_given_and_leave_most_of_its_plasma_closed` | `0.001` |
| `mix:closed` how much of it is closed | `plasma::traced` | `as_much_of_it_is_closed_as_the_panel_says` | 2% |
| `mix:ions` the field its ions fly in | `hybrid::table` | `its_ions_fly_in_the_field_of_its_own_coils` | `0.2%` of the field |
| `mix:helium` the share of the helium's energy lost | `compute::plasma_ions` | `the_hybrids_bent_coils_let_some_of_the_helium_out` | `55` to `85%` of it is seen in `30 ms`; the rest was seen once, in `0.4 s`, or is taken to follow |
| `mix:field` the most field in its winding | `plasma::bent` | `the_most_field_in_its_winding_is_told_and_goes_with_its_field` | exact |
| `mix:rows` its figures in the panel | the run | `what_the_hybrids_coils_do_is_told_and_of_no_other` | as written |
| `mix:power` what it comes to | `reactor_compare` | `the_hybrids_table_is_what_comes_out` | as written |
| `mix:lines` its field lines, glow and plates | the slim tokamak's field | not held: drawn as if its coils were flat; the real lines waver round these | |
| `mix:tubes` its coils' field drawn, and its map | `B₀R₀/R` | not held: drawn as if it were even all round, which it is not by up to `17%` at the plasma's edge | |


### Our stellarator

Built on 2026-12-28. It has a scene and panels of its own; what it shares with the tokamaks is above. Its energy, its plasma's life and its power plant are the same sums as theirs.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `bent:shape` its plasma's edge | `plasma::stellarator`, a published shape | `the_glowing_edge_is_the_plasmas_edge` | `0.5%` of what is within |
| `bent:coils` that they make that shape | `plasma::bent` | `hardly_any_of_the_field_goes_through_the_plasmas_edge` | as that test says |
| `bent:twist` its twist, and that its lines close | `plasma::traced` | `lines_keep_to_surfaces_past_its_edge_and_wind_as_published` | as that test says |
| `bent:lines` the field lines drawn | `plasma::traced` | `its_field_lines_stay_on_their_surfaces` | `2%` of the way out |
| `bent:field` the field in the table | `plasma::bent` | `its_table_of_the_field_is_the_field` | as that test says |
| `bent:ions` where an ion goes | `plasma::bent` | `an_ion_goes_where_bent_coils_take_it` | shader `1 mm`; the table `0.2%` of the way flown, less if finer |
| `bent:helium` how much of the helium's energy gets out | the ions themselves | `bent_coils_let_some_of_the_helium_out` | its first `0.15 s`; the rest was followed once, to `0.3 s` |
| `bent:helium_lands` where on the wall that lands | nothing | not held: it is spread evenly over the wall in the sums, and would not be | |
| `bent:confinement` how long it holds its heat, and the most it can hold | the ISS04 fit and Sudo's limit, as Lion et al. 2025 give them | `it_holds_its_heat_and_its_density_by_the_published_fits` | the formulas; no machine of its size has been run |
| `bent:pressure` the most pressure it can hold | nothing | not held: `3.5%` is chosen, and it is run at `1%` | |
| `bent:pressure_field` what the plasma's pressure does to its field | nothing | not held: the field is the coils' alone, about a hundredth off | |
| `bent:plates` where its plates are | `plasma::strikes` | `what_leaks_out_lands_on_stripes_that_do_not_mind_where_the_wall_is` | the same stripes wherever the wall is, as is published |
| `bent:plates_steps` that they are not the sum's own doing | `plasma::strikes` | `steps_half_as_long_find_the_same_stripes` | steps half as long give their area to a twelfth |
| `bent:plates_drawn` them on the wall | `stellarator_parts` | `its_plates_are_drawn_where_the_heat_was_reckoned_to_land` | exact |
| `bent:divertor` the heat on them | a published simulation of another stellarator, with islands | `its_plates_bear_the_heat_once_half_of_it_is_radiated` | the sum by hand; that it is so in ours is not held, and the lines followed here have it ten times as wide |
| `bent:divertor_most` the heat for each metre of its ring | nothing | not held: the third reactor's is taken | |
| `bent:fittings` what goes through between its coils | the coils' own cases, and the shell | `what_goes_in_and_out_clears_the_steel_and_each_other` | clear by `0.1 m`; what neutrons do through them is not reckoned |
| `bent:mouths` their mouths in the wall | `stellarator_parts` | `a_mouth_is_as_wide_as_its_duct_and_on_the_wall` | on the wall |
| `bent:pellet` a pellet's way and how deep it gets | `plasma::pellet`, as the tokamaks' | `a_pellet_boils_away_in_its_plasma_and_a_larger_one_goes_deeper` | as the tokamaks' is; that it drifts back out from this side is not reckoned |
| `bent:exhaust` what leaves, to the pumps | `stellarator_parts` | `what_leaks_out_is_led_from_the_edge_over_a_plate_to_a_pump` | that it goes so; which pump takes how much is chosen |
| `bent:salt` its salt | `reactor_water::salt_kg_s` | `its_salt_carries_all_the_heat_in_below_and_out_above` | as much as is needed; that it goes evenly and warms evenly is taken |
| `bent:hub_strain` the hub's hardest place | `plasma::cage` | not held: it rises by a tenth each time it is cut twice as fine, from `0.27` to `0.31` | |
| `bent:steel` the strain of its cases, shell and hub | `plasma::cage` | `its_steel_holds_its_coils_with_a_tenth_to_spare` | under `0.9`; the beams are checked against textbook ones by `a_bent_beam_pressed_out_of_its_plane_twists_and_bends` |
| `bent:steel_reference` the same against another's sum | nothing | not held: no published cage was found to work out again; it is a first check, not a design | |
| `bent:steel_colour` the steel's colours in the scene | `stellarator_shape` | `steel_is_coloured_by_its_own_strain_and_red_past_what_it_may_bear` | exact |
| `bent:lid` the piece cut out | the coils' own places | `what_is_cut_out_is_the_same_piece_that_is_put_back` | the opening's edges |
| `cut:Plasma` where it is in the two cuts | `stellarator_shape` | `a_cut_has_the_plasma_the_blanket_and_the_steel_each_in_its_place` | `2%` of its area; the field `0.1%` |
| `cut:Plate` a plate of its divertor | `stellarator_shape` | `a_cut_has_the_plasma_the_blanket_and_the_steel_each_in_its_place` | each square is before a plate; drawn deeper than it is |
| `cut:Shell` | `stellarator_shape` | `a_cut_has_the_plasma_the_blanket_and_the_steel_each_in_its_place` | that it is there, and strained |
| `cut:Coil` | `stellarator_shape` | `a_cut_has_the_plasma_the_blanket_and_the_steel_each_in_its_place` | that each square of it is strained |
| `cut:Blanket` | `stellarator_shape` | `a_cut_has_the_plasma_the_blanket_and_the_steel_each_in_its_place` | that it is there, and larger than the plasma |
| `cut:Nothing` what is left | `stellarator_shape` | `a_cut_has_the_plasma_the_blanket_and_the_steel_each_in_its_place` | what is no part |
| `bent:cut_colours` how they are coloured | the run | `a_cut_shows_each_part_in_its_own_colour_on_every_page` | exact |
| `bent:rows` the panel's figures | `stellarator_run` | `the_rows_are_of_the_run_and_go_with_its_plasma` | as written; the helium's heat is counted to `0.2%` |
| `bent:run` that it burns on as it was designed to | `fluids::stellarator` | `it_lights_itself_and_then_burns_on_as_designed` | `2%` of the power, another way of running it |
| `bent:warnings` that no limit is passed as it burns | the run | `no_limit_is_passed_however_short_a_frame_is` | none, by steps from `1/144` to `0.1 s` |
| `bent:beside` it against the slim tokamak | `reactor_compare` | `it_is_held_against_the_tokamak_of_its_size_as_that_was_kept` | the other's figures to `3%` |
| `bent:hub` how thick the hub's fins are drawn | `plasma::cage` | not held: the share of a case's width it leans on is used for the whole way to the axis | |

## experiment_15

Gone through on 2026-12-31; our space moving past the hole on 2027-01-01, and the haze in place of lines and beads on 2027-01-02.

| Shown | Reckoned by | Held by | Within |
| --- | --- | --- | --- |
| `picture:shader` the picture | its twin in `render::higher_hole_ray` | `the_shader_draws_what_its_twin_follows` | 4 of 256 levels, but for one pixel in a thousand, at bodies' edges |
| `picture:sky` where the sky is seen | the exact integral for light, itself held to N. Tsukamoto et al. (2014) | `light_ends_where_the_exact_integral_says` | 0.0015 rad; 0.01 within a twentieth of the shadow's edge |
| `picture:shadow` the shadow's size | `dimensions::holes::shadow_radius` | `the_shadow_is_as_wide_as_light_says` | a thousandth |
| `picture:steps` what a ray's steps do to it | steps half as long | `steps_half_as_long_end_in_the_same_place` | 0.001 rad |
| `motion:bodies` how what is placed falls | the kept energy and spin, and the textbook integral for a fall from rest | `a_dropped_body_takes_as_long_as_the_integral_says` | a ten-thousandth of a horizon |
| `motion:steps` what a body's steps do to it | steps far shorter | `shorter_steps_lead_to_the_same_place` | a hundred-thousandth of a horizon in a turn |
| `motion:circles` that circles hold with our four dimensions and with no more | `dimensions::holes`, proved in Lean | `circles_hold_with_our_four_and_with_no_more` | 4 to 8 horizons, a hundredth too fast or too slow |
| `panel:rows` the panel's figures | `dimensions::holes`; what is left beside the middle, proved in Lean | `the_figures_are_those_of_the_hole` | the digits shown |
| `panel:says` what is said of our space and the hole | the same | `the_words_go_with_the_figures` | exact |
| `panel:side` bodies from the side | the scene | `from_the_side_bodies_are_as_far_off_as_they_are` | rounding |
| `space:sky` where the stars' light comes from beside the hole, along the hidden direction too | the exact integral for light, in the plane it goes in | `light_from_out_of_our_space_ends_where_the_exact_integral_says` | 0.0015 rad, past a tenth over the shadow's edge |
| `space:eye` that what the eye sees is not squeezed | the hole's own measure of our space | `an_eye_beside_the_hole_measures_as_space_does` | rounding |
| `space:shadow` the shadow as our space moves away | `dimensions::holes::slice_radius`; that it goes, proved in Lean | `the_shadow_shrinks_and_is_gone_as_our_space_moves_away` | a hundredth, from a hundred horizons off |
| `space:colour` the haze's colour, by which slice our space is | `slice_colour`, over as far as our space goes | `the_colour_says_which_slice_it_is` | a thousandth, all over the sky |
| `space:edge` that nothing marks off a part of our space | the haze a thousandth of a radian aside | `the_haze_is_all_over_and_has_no_edge` | some everywhere, and a thirtieth of its brightness apart |
| `space:clouds` that the haze changes all over the sky | its clouds `1.5` horizons on, in each of 24 parts of it | `the_haze_changes_in_every_part_of_the_sky` | by a fifth of their spread in each, and by more than half on the whole |
| `space:fine` haze finer than a pixel | its mean | `haze_finer_than_a_pixel_is_even` | rounding |
| `space:haze` the haze round the hole | light bent out of our space would come from other slices' haze | not held: it is a mark and not a thing, and bends only as light's way in our three directions does; the stars bend in all four |  |
| `space:bodies` how a body falls out of our space | a path stepped in all four directions of space, written out apart | `a_body_out_of_our_space_falls_as_through_four_directions` | a hundred-thousandth of a horizon |
| `space:put` where our space is once it is moved by hand | how long the key is held, at the rate set | `our_space_goes_where_it_is_moved_and_stays_there` | rounding |
| `space:leaving` how large a body is as it leaves | what is left of it | `a_body_leaving_our_space_shrinks_and_is_gone` | a hundredth of a horizon |
| `space:drawn` where bodies are drawn | `HigherHole::shown` | `bodies_are_drawn_where_they_are_along_the_hidden_direction` | exact |
| `space:star` how large a star is in our space | what a slice has of a ball | `a_star_grows_and_shrinks_as_a_slice_of_a_ball` | a hundredth of a horizon |
| `space:whole` that all of our space moves, and not a part of it | the stars each slice cuts, in each of 24 parts of the sky | `the_whole_sky_changes_as_our_space_moves` | under a fifth still there `1.5` horizons on, and none `3` on |
| `space:spread` the light of a star smaller than a pixel | that of the star | `a_star_spread_over_a_pixel_keeps_its_light` | a thousandth |
| `space:beyond` what stars there would be along the hidden direction | nothing | not held: they and the haze are made up, as nothing says what would be there; the panel says so |  |
| `space:move` what moving does to what is seen | light's shift and slant for a moving eye | not held: the eye is taken to stand still wherever our space is |  |
| `body:light` the light of what is placed | how it would shift, dim and come late | not held: they are drawn in their own colour where they are now, and not where light left them |  |
| `hole:size` how large the hole is | Sgr A*'s mass, if it did not spin and had four dimensions | not held: chosen the same for every number of dimensions, as nothing says what it would be |  |
| `hole:dimensions` that there are more, as large as ours | nothing | not held: there is no sign of any; the experiment shows what they would do |  |
