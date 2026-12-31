//! Tests for [`crate::projects::fluids::channel`], `#[path]`-included into it.

use super::*;

const G: f64 = 9.80665;

/// The creek's ground on coarse cells, everything asked for given.
fn asked() -> Asked<'static> {
    Asked {
        ground: Ground::creek(),
        cell_m: 0.25,
        discharge_m3_s: 0.8,
        manning: 0.033,
        time_scale: 1.0,
        tracers: 10,
        camera_speed_m_s: 4.0,
    }
}

#[test]
fn critical_flow_and_friction_set_the_level_of_a_plain_channel() {
    // A flat bed 2 m wide in 0.1 m cells between high walls, 1 m³/s: at the outlet the flow is critical,
    // with 3/2 of the critical depth for its energy (SWASHES eq. 6).
    let (nx, ny) = (200, 22);
    let bed: Vec<f64> = (0..nx * ny)
        .map(|k| {
            if k / nx == 0 || k / nx == ny - 1 {
                5.0
            } else {
                0.0
            }
        })
        .collect();
    let levels = levels(&bed, (nx, ny), (0.1, 0.1), 1.0, 0.03);
    let critical = (0.5f64 * 0.5 / G).cbrt();
    assert!((levels[nx - 1] - 1.5 * critical).abs() < 1e-6);
    // Up from there it rises by what friction takes: n² q² / h^{10/3} a metre.
    for i in 0..nx - 1 {
        let rise = levels[i] - levels[i + 1];
        let friction = (0.03f64 * 0.5).powi(2) / levels[i + 1].powf(10.0 / 3.0) * 0.1;
        assert!((rise - friction).abs() < 1e-9, "{rise} for {friction}");
    }
}

#[test]
fn what_cannot_be_run_is_refused_by_name() {
    assert_eq!(asked().check(), Ok(()));
    let refused = |bad: Asked, key: &str| {
        let said = bad.check().unwrap_err();
        assert!(said.contains(&format!("`{key}`")), "{said}");
    };
    for cell_m in [0.0, -1.0, f64::NAN, 0.6, 0.01] {
        refused(Asked { cell_m, ..asked() }, "cell_m");
    }
    for discharge_m3_s in [0.0, f64::INFINITY, 21.0] {
        refused(
            Asked {
                discharge_m3_s,
                ..asked()
            },
            "discharge_m3_s",
        );
    }
    refused(
        Asked {
            manning: 0.3,
            ..asked()
        },
        "manning",
    );
    refused(
        Asked {
            time_scale: 20.0,
            ..asked()
        },
        "time_scale",
    );
    refused(
        Asked {
            tracers: 10_001,
            ..asked()
        },
        "tracers",
    );
    refused(
        Asked {
            camera_speed_m_s: 0.0,
            ..asked()
        },
        "camera_speed_m_s",
    );
}

#[test]
fn a_dry_start_has_the_same_bed_and_inlet_and_no_water() {
    let (wet, dry) = (build(&asked(), false), build(&asked(), true));
    assert!(wet.volume() > 1.0);
    assert_eq!(dry.volume(), 0.0);
    assert_eq!(inlet_of(&dry), inlet_of(&wet));
    let (nx, ny) = dry.size();
    for j in 0..ny {
        for i in 0..nx {
            assert_eq!(dry.bed(i, j), wet.bed(i, j));
        }
    }
}
