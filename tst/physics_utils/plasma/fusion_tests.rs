//! Tests for [`crate::physics_utils::plasma::fusion`].
//!
//! Compiled into `src/physics_utils/plasma/fusion.rs` via `#[path]`.
//!
//! The fit's coefficients come from a transcription, so what matters is that they are held to numbers
//! that were not made from them: reactivities worked out from the ENDF/B-VIII.1 cross-sections.

use super::*;

/// `⟨σv⟩` in `m³/s` at 10, 20, 50 and 100 keV, from ENDF/B-VIII.1:
/// <https://scipython.com/blog/nuclear-fusion-cross-sections/>, read 2026-12-26.
const KEV: [f64; 4] = [10.0, 20.0, 50.0, 100.0];

fn worst(ours: impl Fn(f64) -> f64, theirs: [f64; 4]) -> f64 {
    KEV.iter()
        .zip(theirs)
        .map(|(&kev, value)| (ours(kev) / value - 1.0).abs())
        .fold(0.0, f64::max)
}

#[test]
fn deuterium_tritium_agrees_with_the_nuclear_data() {
    let dt = |kev| Reaction::DeuteriumTritium.reactivity_m3_s(kev).unwrap();
    // The page puts the two within 0.5% between 1 and 100 keV.
    let off = worst(dt, [1.137e-22, 4.341e-22, 8.656e-22, 8.434e-22]);
    assert!(off < 0.006, "{off}");
}

#[test]
fn deuterium_with_itself_agrees_with_the_nuclear_data() {
    let dd = |kev| {
        Reaction::DeuteriumToHelium3.reactivity_m3_s(kev).unwrap()
            + Reaction::DeuteriumToTritium.reactivity_m3_s(kev).unwrap()
    };
    // The page puts each branch within 3%.
    let off = worst(dd, [1.187e-24, 5.058e-24, 2.132e-23, 4.893e-23]);
    assert!(off < 0.03, "{off}");
}

#[test]
fn deuterium_helium_3_is_as_far_from_the_nuclear_data_as_they_say() {
    let dhe = |kev| Reaction::DeuteriumHelium3.reactivity_m3_s(kev).unwrap();
    // The page: ENDF's is "from 4% to 11% larger" than Bosch & Hale's.
    for (kev, theirs) in KEV
        .into_iter()
        .zip([2.244e-25, 3.803e-24, 5.942e-23, 1.806e-22])
    {
        let larger = theirs / dhe(kev) - 1.0;
        assert!((0.035..0.115).contains(&larger), "{kev} keV: {larger}");
    }
}

#[test]
fn deuterium_tritium_is_the_easiest_and_peaks_near_65_kev() {
    for kev in [5.0, 10.0, 30.0, 60.0] {
        let dt = Reaction::DeuteriumTritium.reactivity_m3_s(kev).unwrap();
        for other in &Reaction::ALL[1..] {
            assert!(dt > 5.0 * other.reactivity_m3_s(kev).unwrap());
        }
    }
    let at = |kev| Reaction::DeuteriumTritium.reactivity_m3_s(kev).unwrap();
    let peak = (20..=100)
        .map(f64::from)
        .max_by(|&a, &b| at(a).total_cmp(&at(b)))
        .unwrap();
    assert!((60.0..70.0).contains(&peak), "{peak}");
}

#[test]
fn a_fifth_of_deuterium_tritiums_energy_stays() {
    let dt = Reaction::DeuteriumTritium;
    assert!((dt.energy_j() / 2.82e-12 - 1.0).abs() < 1.0e-3);
    assert!((dt.charged_fraction() - 0.2).abs() < 2.0e-3);
    assert_eq!(Reaction::DeuteriumHelium3.charged_fraction(), 1.0);
}

#[test]
fn the_products_share_the_energy_so_their_momenta_cancel() {
    // E₁/E₂ = m₂/m₁, with masses in whole nucleons: good to a per cent or two.
    for (reaction, ratio) in [
        (Reaction::DeuteriumTritium, 4.0),
        (Reaction::DeuteriumToHelium3, 3.0),
        (Reaction::DeuteriumToTritium, 3.0),
        (Reaction::DeuteriumHelium3, 4.0),
    ] {
        let (first, second) = reaction.product_energies_kev();
        assert!((second / first / ratio - 1.0).abs() < 0.025, "{reaction:?}");
    }
}

#[test]
fn outside_the_fit_there_is_no_answer() {
    for reaction in Reaction::ALL {
        assert_eq!(reaction.reactivity_m3_s(0.0), Some(0.0));
        assert_eq!(
            reaction.reactivity_m3_s(MIN_REACTIVITY_KEV * 0.9),
            Some(0.0)
        );
        assert!(reaction.reactivity_m3_s(MAX_REACTIVITY_KEV).is_some());
        for bad in [-1.0, MAX_REACTIVITY_KEV * 1.01, f64::NAN, f64::INFINITY] {
            assert_eq!(reaction.reactivity_m3_s(bad), None);
        }
    }
}
