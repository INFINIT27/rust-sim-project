//! Tests for [`crate::physics_utils::plasma::coils`], `#[path]`-included into it: against published coils, and the theorems of
//! `proofs/Reactor/Coils.lean` at numbers.

use super::*;
use crate::physics_utils::plasma::constants::ITER;

fn tokamak(major_radius_m: f64, minor_radius_m: f64, field_t: f64) -> Tokamak {
    Tokamak {
        major_radius_m,
        minor_radius_m,
        field_t,
        ..ITER
    }
}

#[test]
fn published_coils_are_up_to_two_fifths_thicker() {
    // Auclair et al. (2026), arXiv:2606.07201, Table 2: R, a, gap, J, steel, field at the coil, thickness as published.
    // They call this model right in trend and not in amount, for want of steel in the winding.
    for (name, r, a, gap, j, pa, coil_t, published) in [
        ("ITER", 6.2, 2.0, 1.10, 35.0e6, 660.0e6, 11.8, 0.90),
        ("EU-DEMO", 8.94, 2.88, 1.82, 30.0e6, 600.0e6, 10.6, 0.96),
        ("ARC", 3.3, 1.1, 0.89, 120.0e6, 1.0e9, 23.0, 0.64),
    ] {
        let design = CoilDesign {
            gap_m: gap,
            winding_a_m2: j,
            allowed_pa: pa,
        };
        let leg = design
            .inner_leg(&tokamak(r, a, coil_t * (r - a - gap) / r))
            .unwrap();
        assert!((leg.field_t - coil_t).abs() < 1.0e-9);
        let short = published / leg.thickness_m();
        assert!((1.0..1.42).contains(&short), "{name}: {short}");
        assert!(leg.bore_m() > 0.0);
    }
}

#[test]
fn iters_solenoid_gives_what_is_published() {
    // The same, Table 3: 233 Wb from 13 T and 0.75 m of winding. It lies just inside the toroidal coils: 3.1 m less their 0.90 m, and a gap.
    let flux_wb = solenoid_wb(13.0, 3.1 - 0.90 - 0.1, 0.75);
    assert!((flux_wb / 233.0 - 1.0).abs() < 0.06, "{flux_wb}");
}

#[test]
fn a_solenoid_is_pulled_round_by_as_much_as_its_field_pushes_out() {
    // Summed through the winding, and for a thin one the pressure of its field times its radius over its thickness.
    let (field_t, outer_m, winding_m) = (2.0, 7.0, 0.7);
    let steps = 10_000;
    let step_m = winding_m / f64::from(steps);
    let carried = field_t / (VACUUM_PERMEABILITY * winding_m);
    let summed: f64 = (0..steps)
        .map(|k| {
            let in_m = (f64::from(k) + 0.5) * step_m;
            carried * field_t * (1.0 - in_m / winding_m) * (outer_m - winding_m + in_m) * step_m
        })
        .sum();
    let found = solenoid_hoop_pa(field_t, outer_m, winding_m);
    assert!((found * winding_m / summed - 1.0).abs() < 1.0e-6);
    let thin = solenoid_hoop_pa(field_t, 7.0, 0.001);
    let pressure = field_t * field_t / (2.0 * VACUUM_PERMEABILITY);
    assert!((thin / (pressure * 7.0 / 0.001) - 1.0).abs() < 1.0e-3);
}

#[test]
fn the_steel_is_stretched_and_squeezed_to_just_what_it_may_be() {
    // Worked forwards from the thickness: eqs. (5) to (7), but for the thin shell's `R² − r² ≈ 2 R Δ`.
    let design = CoilDesign {
        gap_m: 1.0,
        winding_a_m2: 5.0e7,
        allowed_pa: 7.0e8,
    };
    let machine = tokamak(7.0, 2.2, 6.0);
    let leg = design.inner_leg(&machine).unwrap();
    let r = leg.face_m - leg.winding_m;
    let squeezed = leg.field_t.powi(2) / (2.0 * VACUUM_PERMEABILITY) * r / leg.steel_m;
    let pull_n = PI / VACUUM_PERMEABILITY * (6.0f64 * 7.0).powi(2) * (10.2f64 / 3.8).ln();
    let stretched = pull_n / 2.0 / (2.0 * PI * r * leg.steel_m);
    // The field's own pull is by the coil's face, and its steel begins behind the winding: hence a few parts in a hundred.
    let sum = squeezed + stretched;
    assert!((sum / 7.0e8 - 1.0).abs() < 0.12, "{sum:e}");
}

#[test]
fn a_gap_as_wide_as_the_room_leaves_none() {
    let design = CoilDesign {
        gap_m: 4.0,
        winding_a_m2: 5.0e7,
        allowed_pa: 7.0e8,
    };
    assert_eq!(design.inner_leg(&tokamak(6.0, 2.0, 5.0)), None);
}

#[test]
fn the_formulas_are_the_ones_proved_of() {
    use crate::physics_utils::plasma::proved::holds;
    let machine = tokamak(7.0, 7.0 * 2.0 / 6.2, 6.0);
    let design = CoilDesign {
        gap_m: 1.1,
        winding_a_m2: 3.5e7,
        allowed_pa: 6.6e8,
    };
    let field_t = design.inner_leg(&machine).unwrap().field_t;
    holds("face_field", field_t);
    // Lean has no `π`: its `μ₀` is `1/800000`, and its solenoid is over `π`.
    let mu = VACUUM_PERMEABILITY * 8.0e5;
    holds("pressure", magnetic_pressure_pa(field_t) * mu);
    holds("winding", winding_m(field_t, 3.5e7) * mu);
    holds("steel", steel_m(5.0e7, 3.4, 6.6e8, 1.5));
    holds("solenoid_over_pi", solenoid_wb(13.0, 2.6, 0.75) / PI);
}
