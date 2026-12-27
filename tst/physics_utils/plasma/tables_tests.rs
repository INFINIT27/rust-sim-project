//! Tests for [`crate::physics_utils::plasma::tables`].
//!
//! Compiled into `src/physics_utils/plasma/tables.rs` via `#[path]`.

use super::*;
use crate::physics_utils::plasma::constants::{ITER, SPARC};

fn iter() -> Equilibrium {
    Equilibrium::with_mean_pressure(ITER, 2.6e5).unwrap()
}

/// The table read as the shader reads it.
fn between(table: &FieldTable, r: f64, z: f64) -> [f64; 4] {
    let at = [
        (r - table.corner_m[0]) / table.spacing_m[0],
        (z - table.corner_m[1]) / table.spacing_m[1],
    ];
    let (i, j) = (at[0] as usize, at[1] as usize);
    let (s, t) = (at[0] - i as f64, at[1] - j as f64);
    std::array::from_fn(|k| {
        let n = |i: usize, j: usize| f64::from(table.nodes[j * table.size[0] + i][k]);
        (1.0 - t) * ((1.0 - s) * n(i, j) + s * n(i + 1, j))
            + t * ((1.0 - s) * n(i, j + 1) + s * n(i + 1, j + 1))
    })
}

#[test]
fn between_its_nodes_the_table_is_the_field() {
    for machine in [ITER, SPARC] {
        let e = Equilibrium::with_mean_pressure(machine, 2.6e5).unwrap();
        let table = FieldTable::new(&e, 0.2);
        for b in births(&e, 5000, |_| 1.0) {
            let (b_r, b_phi, b_z) = e.field_components_t(b.r_m, b.z_m);
            let read = between(&table, b.r_m, b.z_m);
            for (exact, read) in [b_r, b_phi, b_z].iter().zip(read) {
                // At the very edge the field's slope breaks: no current flows past it.
                let close = if b.inside < 0.97 { 1.0e-4 } else { 1.0e-3 };
                let off = (exact - read).abs() / machine.field_t;
                assert!(off < close, "{b:?}: {off}");
            }
            assert!((e.normalised_flux(b.r_m, b.z_m) - read[3]).abs() < 2.0e-3);
        }
    }
}

#[test]
fn the_table_is_outside_the_plasma_all_round_its_rim() {
    let table = FieldTable::new(&iter(), 0.2);
    let [columns, rows] = table.size;
    assert_eq!(table.nodes.len(), columns * rows);
    for (k, node) in table.nodes.iter().enumerate() {
        let (i, j) = (k % columns, k / columns);
        if i == 0 || j == 0 || i == columns - 1 || j == rows - 1 {
            assert!(node[3] >= 1.0);
        }
    }
    // The strongest field is the coils', at the innermost edge of the table: B₀R₀/R.
    let coils = 5.3 * 6.2 / table.corner_m[0];
    let strongest = table.strongest_t() / coils;
    assert!((1.0..1.06).contains(&strongest), "{strongest}");
}

#[test]
fn births_fill_the_plasma_as_the_density_says() {
    let e = iter();
    let even = births(&e, 40_000, |_| 1.0);
    assert_eq!(even.len(), 40_000);
    // Even: as many in each tenth of the volume, and their mean R is the volume's.
    let mut tenths = [0; 10];
    for b in &even {
        assert!(e.contains(b.r_m, b.z_m));
        tenths[(b.inside * 10.0) as usize] += 1;
    }
    assert!(
        tenths.iter().all(|n| (3900..4100).contains(n)),
        "{tenths:?}"
    );
    // As much of it above the midplane as there is plasma there: more than half.
    let above = even.iter().filter(|b| b.z_m > 0.0).count() as f64 / 40_000.0;
    let (mut top, mut all) = (0.0, 0.0);
    for i in 0..400 {
        for j in 0..800 {
            let (r, z) = (4.2 + 0.01 * f64::from(i), 0.01 * (f64::from(j) - 399.5));
            if e.contains(r, z) {
                all += r;
                top += if z > 0.0 { r } else { 0.0 };
            }
        }
    }
    assert!((above - top / all).abs() < 0.005, "{above}");
    // Falling to nothing at the edge: 1 − x puts 3/4 in the inner half.
    let peaked = births(&e, 40_000, |x| 1.0 - x);
    let inner = peaked.iter().filter(|b| b.inside < 0.5).count();
    assert!((29_800..30_200).contains(&inner), "{inner}");
    // `inside` is the volume within: half of it is within the surface where it says a half.
    let half = even
        .iter()
        .min_by(|p, q| (p.inside - 0.5).abs().total_cmp(&(q.inside - 0.5).abs()));
    let level = e.normalised_flux(half.unwrap().r_m, half.unwrap().z_m);
    let within = even
        .iter()
        .filter(|b| e.normalised_flux(b.r_m, b.z_m) < level)
        .count();
    assert!((within as f64 / 40_000.0 - 0.5).abs() < 0.01, "{within}");
}

#[test]
fn no_density_is_no_births() {
    let e = iter();
    assert!(births(&e, 10, |_| 0.0).is_empty());
    assert!(births(&e, 10, |_| -1.0).is_empty());
    assert!(births(&e, 10, |_| f64::NAN).is_empty());
}

#[test]
fn the_volume_inside_a_surface_is_the_surfaces_own() {
    let e = iter();
    let levels = [0.0, 0.25, 0.6, 1.0];
    let shares = volume_inside(&e, &levels);
    assert_eq!((shares[0], shares[3]), (0.0, 1.0));
    for (level, share) in levels.into_iter().zip(shares).skip(1) {
        // By Pappus's theorem, from the surface alone.
        let edge = e.surface_m(level, 2000).unwrap();
        let volume: f64 = (0..2000)
            .map(|i| {
                let (p, q) = (edge[i], edge[(i + 1) % 2000]);
                let square = p.0 * p.0 + p.0 * q.0 + q.0 * q.0;
                std::f64::consts::PI / 3.0 * square * (q.1 - p.1)
            })
            .sum();
        assert!((volume / e.volume_m3() - share).abs() < 2.0e-3, "{level}");
    }
}
