//! Tests for [`crate::compute::plasma_ions`], `#[path]`-included into it: without a GPU.

use super::*;

/// The text of the `const name: ... = value;` line.
fn constant_line(name: &str) -> String {
    PLASMA_SHADER
        .replace('\r', "")
        .lines()
        .find(|line| line.starts_with(&format!("const {name}:")))
        .unwrap_or_else(|| panic!("no const {name}"))
        .to_string()
}

#[test]
fn the_shaders_constants_are_the_crates() {
    for (name, value) in [
        ("WORKGROUP", GPU_WORKGROUP_SIZE),
        ("THERMAL", THERMAL),
        ("OPPOSITE", OPPOSITE),
        ("CONFINED", CONFINED),
    ] {
        assert!(
            constant_line(name).contains(&format!("= {value}u;")),
            "{name}"
        );
    }
}

fn group() -> IonGroup {
    IonGroup {
        count: 10,
        charge_per_mass: 4.8e7,
        births: vec![[6.2, 0.0, 1.0e6]],
        around: Vec::new(),
        thermal: true,
        life_steps: 100,
        confined: true,
        opposite: false,
        seed: 1,
        sample_steps: 4,
        trail_points: 8,
        unit_speed_m_s: 1.0e6,
    }
}

#[test]
fn a_group_that_cannot_run_says_why() {
    assert_eq!(group().problem(), None);
    let bad = [
        IonGroup {
            count: 0,
            ..group()
        },
        IonGroup {
            count: MAX_PLASMA_IONS + 1,
            ..group()
        },
        IonGroup {
            births: Vec::new(),
            ..group()
        },
        IonGroup {
            births: vec![[f32::NAN, 0.0, 1.0]],
            ..group()
        },
        IonGroup {
            sample_steps: 0,
            ..group()
        },
        IonGroup {
            trail_points: 1,
            ..group()
        },
        IonGroup {
            charge_per_mass: f64::NAN,
            ..group()
        },
    ];
    for g in bad {
        assert!(g.problem().is_some(), "{g:?}");
    }
    // The most there may be still fit in one dispatch.
    assert!(MAX_PLASMA_IONS.div_ceil(GPU_WORKGROUP_SIZE) <= 65_535);
}

#[test]
fn ions_with_a_life_start_spread_through_it_and_none_in_flight() {
    let bytes = starting_ions(&group());
    assert_eq!(bytes.len() as u64, 10 * ION_BYTES);
    let words: Vec<u32> = bytes
        .chunks_exact(4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    for (i, ion) in words.chunks_exact(12).enumerate() {
        assert_eq!(ion[3], 10 * i as u32);
        assert_eq!(ion[4..], [0; 8]);
    }
}
