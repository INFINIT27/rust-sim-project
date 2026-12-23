//! Tests for [`crate::compute::lattice_boltzmann`], `#[path]`-included into it: without a GPU. The
//! shader's tables and constants against its twin, [`crate::fluid::gas_twin`], and the dispatch.

use super::*;
use crate::fluid::gas_twin::{FORCE_CHUNK, NO_NODE, SIDE_PERIODIC};
use crate::fluid::lattice_boltzmann_3d::{CX, CY, CZ, OPPOSITE, WEIGHT};

fn source() -> String {
    GAS_SHADER.replace('\r', "")
}

/// The numbers of the shader's `var<private> NAME: array<T, 19> = array<T, 19>(...)`.
fn table(source: &str, name: &str) -> Vec<f64> {
    let start = source
        .find(&format!("var<private> {name}:"))
        .unwrap_or_else(|| panic!("no table {name}"));
    let body = &source[start..];
    let open = body.find(">(").expect("a constructor") + 2;
    let close = body[open..].find(");").expect("it ends") + open;
    body[open..close]
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.trim_end_matches('u')
                .parse()
                .unwrap_or_else(|_| panic!("{name}: {s}"))
        })
        .collect()
}

#[test]
fn the_shader_s_lattice_is_the_twin_s() {
    let source = source();
    let as_f64 = |v: &[i32]| v.iter().map(|&c| f64::from(c)).collect::<Vec<_>>();
    assert_eq!(table(&source, "CX"), as_f64(&CX));
    assert_eq!(table(&source, "CY"), as_f64(&CY));
    assert_eq!(table(&source, "CZ"), as_f64(&CZ));
    let opposite: Vec<f64> = OPPOSITE.iter().map(|&o| o as f64).collect();
    assert_eq!(table(&source, "OPP"), opposite);
    for (shader, twin) in table(&source, "W").iter().zip(WEIGHT) {
        assert_eq!(*shader as f32, twin as f32);
    }
}

#[test]
fn the_shader_s_constants_and_functions_are_the_twin_s() {
    let source = source();
    let line = |name: &str| {
        source
            .lines()
            .find(|l| l.starts_with(&format!("const {name}:")))
            .unwrap_or_else(|| panic!("no const {name}"))
            .to_string()
    };
    assert!(line("WORKGROUP").contains(&format!("= {GAS_WORKGROUP}u;")));
    assert_eq!(GAS_WORKGROUP as usize, FORCE_CHUNK);
    assert!(line("SIDE_PERIODIC").contains(&format!("= {SIDE_PERIODIC}u;")));
    assert!(line("SIDE_OPEN").contains(&format!("= {SIDE_OPEN}u;")));
    assert!(line("NO_NODE").contains(&format!("0x{NO_NODE:x}u")));
    assert!(line("SOLID_BIT").contains(&format!("0x{SOLID_BIT:x}u")));
    for name in [
        "bounce_off_shape",
        "open_end",
        "collide",
        "update_node",
        "shifted_moments",
    ] {
        assert!(source.contains(&format!("\nfn {name}(")), "no fn {name}");
    }
}

#[test]
fn a_dispatch_covers_every_node_within_the_width_a_gpu_allows() {
    assert_eq!(dispatch_of(1), (1, [1, 1]));
    assert_eq!(dispatch_of(256), (1, [1, 1]));
    assert_eq!(dispatch_of(257), (2, [2, 1]));
    let count = 300 * 256 * 256;
    let (groups, [x, y]) = dispatch_of(count);
    assert_eq!(groups as usize, count.div_ceil(256));
    assert!(x <= 65_535 && x * y >= groups);
}

#[test]
fn a_device_holds_as_many_nodes_as_its_largest_binding_takes() {
    let limits = wgpu::Limits {
        max_storage_buffer_binding_size: 128 << 20,
        max_buffer_size: 256 << 20,
        ..wgpu::Limits::default()
    };
    assert_eq!(max_nodes(&limits), (128 << 20) / 76);
}
