//! Tests for [`crate::render::water_surface`], `#[path]`-included into it: the twin's surface, and
//! `assets/shaders/water_surface.wgsl` held to it.

use super::*;

/// `nx × ny` cells of `1 m` with gravity `9.81`.
fn grid(nx: u32, ny: u32) -> SurfaceGrid {
    SurfaceGrid {
        nx,
        ny,
        dx: 1.0,
        dy: 1.0,
        gravity: 9.81,
        clear: 0.0,
    }
}

fn source() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/shaders/water_surface.wgsl"
    ))
    .expect("the surface shader is in assets/shaders")
    .replace('\r', "")
}

/// The text of `fn name(...) {...}` in `source`.
fn function<'a>(source: &'a str, name: &str) -> &'a str {
    let start = source
        .find(&format!("\nfn {name}("))
        .unwrap_or_else(|| panic!("no fn {name}"));
    let end = source[start..].find("\n}\n").expect("it ends") + start;
    &source[start..end]
}

/// The number a `const name: f32 = value;` line gives.
fn constant(source: &str, name: &str) -> f32 {
    let line = source
        .lines()
        .find(|line| line.starts_with(&format!("const {name}:")))
        .unwrap_or_else(|| panic!("no const {name}"));
    line.split('=')
        .nth(1)
        .unwrap()
        .trim()
        .trim_end_matches(';')
        .parse()
        .unwrap_or_else(|_| panic!("const {name} is not a number"))
}

#[test]
fn the_shader_mirrors_its_twin() {
    let source = source();
    for name in [
        "water_colour",
        "world",
        "surface_point",
        "surface_normal",
        "surface_colour",
        "wet_level",
    ] {
        function(&source, name);
    }
    assert_eq!(constant(&source, "DRY"), TWIN_DRY_DEPTH_M, "the dry depth");
    assert_eq!(constant(&source, "SINK"), WATER_SURFACE_SINK_M);
    assert_eq!(constant(&source, "FILM"), WATER_SURFACE_FILM_M);
    assert_eq!(constant(&source, "NO_LEVEL"), 1e30);
    assert_eq!(constant(&source, "ALPHA"), water_colour(0.0, 1.0)[3]);
    assert_eq!(constant(&source, "AERATE_FROM"), WATER_SURFACE_AERATED.0);
    assert_eq!(constant(&source, "AERATE_TO"), WATER_SURFACE_AERATED.1);
    assert_eq!(
        constant(&source, "AERATED_ALPHA"),
        WATER_SURFACE_AERATED_ALPHA
    );
    // The colours, by the ends of their ramp.
    assert!(source.contains("const DEEP: vec3<f32> = vec3<f32>(0.02, 0.12, 0.30);"));
    assert!(source.contains("const QUICK: vec3<f32> = vec3<f32>(0.10, 0.38, 0.62);"));
    assert!(source.contains("const FOAM: vec3<f32> = vec3<f32>(0.90, 0.95, 1.0);"));
    assert_eq!(water_colour(0.0, 1.0)[..3], [0.02, 0.12, 0.30]);
    assert_eq!(water_colour(1.0, 1.0)[..3], [0.10, 0.38, 0.62]);
    assert_eq!(water_colour(2.0, 1.0)[..3], [0.90, 0.95, 1.0]);
    // The uniform, field for field, and the bindings the material gives it.
    let start = source.find("struct SurfaceGrid {").unwrap();
    let fields: Vec<&str> = source[start..]
        .lines()
        .skip(1)
        .take_while(|line| !line.starts_with('}'))
        .map(|line| line.trim().split(':').next().unwrap())
        .collect();
    assert_eq!(fields, ["nx", "ny", "dx", "dy", "gravity", "clear"]);
    assert!(source.contains("@group(2) @binding(100) var<uniform> grid: SurfaceGrid;"));
    assert!(source.contains("@group(2) @binding(101) var<storage, read> cells: array<vec4<f32>>;"));
    // The pieces most easily got wrong.
    let point = function(&source, "surface_point");
    assert!(point.contains("z = c.x + c.w;"));
    assert!(point.contains("if (c.x > FILM) {"));
    assert!(point.contains("z = min(z, level);"));
    assert!(function(&source, "wet_level").contains("level = max(level, c.x + c.w);"));
    assert!(function(&source, "wet_level").contains("for (var k = 0; k < 8; k++) {"));
    assert!(point.contains("var z = c.w - SINK;"));
    assert!(function(&source, "world").contains("vec3<f32>(x - 0.5 * length, z, 0.5 * width - y)"));
    let normal = function(&source, "surface_normal");
    assert!(normal.contains("var n = cross(along, across);"));
    assert!(function(&source, "water_colour")
        .contains("let aerated = smoothstep(AERATE_FROM, AERATE_TO, 1.0 - upright);"));
    let colour = function(&source, "surface_colour");
    assert!(colour.contains("var colour = water_colour(froude, normal.y);"));
    assert!(colour.contains("(colour.r - QUICK.r) / (FOAM.r - QUICK.r)"));
    assert!(colour.contains("colour.a *= 1.0 - exp(-max(c.x, 0.0) / grid.clear) * (1.0 - white);"));
    assert!(function(&source, "vertex").contains("out.color = surface_colour(i, j, normal);"));
}

#[test]
fn the_surface_is_at_the_waters_level_and_a_dry_cell_sinks_under_its_bed() {
    let grid = grid(3, 2);
    let mut cells = vec![[0.4, 0.0, 0.0, 0.0]; 6];
    cells[1] = [0.0, 0.0, 0.0, 1.0];
    // A film the solver left on a bank, too thin to draw: sunk as a dry cell is.
    cells[2] = [0.001, 0.0, 0.0, 2.0];
    cells[4] = [0.5, 0.0, 0.0, 0.25];
    assert_eq!(surface_point(&cells, &grid, 0, 0)[1], 0.4);
    assert_eq!(
        surface_point(&cells, &grid, 1, 0)[1],
        0.75,
        "dry, on a bed above the water beside it: at that water's level"
    );
    assert_eq!(surface_point(&cells, &grid, 1, 1)[1], 0.75);
    // The film is drawn as dry: at the highest water round it (`0.75`, diagonally), under its bed.
    assert_eq!(surface_point(&cells, &grid, 2, 0)[1], 0.75);
    // On the north row, so moved out to the grid's north edge; across, at its cell's centre.
    let north = surface_point(&cells, &grid, 1, 1);
    assert_eq!(north, world(1.5, 2.0, 0.75, 3.0, 2.0));
    assert_eq!((north[0], north[2]), (0.0, -1.0));
}

#[test]
fn the_waters_edge_reaches_the_grids_edge() {
    let grid = grid(4, 3);
    let cells = vec![[0.5, 0.0, 0.0, 0.0]; 12];
    assert_eq!(
        surface_point(&cells, &grid, 0, 0),
        world(0.0, 0.0, 0.5, 4.0, 3.0)
    );
    assert_eq!(
        surface_point(&cells, &grid, 3, 2),
        world(4.0, 3.0, 0.5, 4.0, 3.0)
    );
    // Indices past the edge are the edge's.
    assert_eq!(
        surface_point(&cells, &grid, -1, 5),
        surface_point(&cells, &grid, 0, 2)
    );
}

#[test]
fn the_normal_is_up_on_still_water_and_leans_away_from_a_rise() {
    let grid = grid(6, 3);
    let flat = vec![[0.5, 0.0, 0.0, 0.0]; 18];
    for (i, j) in [(0, 0), (2, 1), (5, 2)] {
        assert_eq!(surface_normal(&flat, &grid, i, j), [0.0, 1.0, 0.0]);
    }
    // The surface rising `0.1` a cell along `x`: the normal leans back along `−X`.
    let mut sloped = flat.clone();
    for j in 0..3 {
        for i in 0..6 {
            sloped[j * 6 + i][0] = 0.5 + 0.1 * i as f32;
        }
    }
    let n = surface_normal(&sloped, &grid, 2, 1);
    assert!(n[0] < 0.0 && n[1] > 0.99, "{n:?}");
    assert!((n[0] / n[1] + 0.1).abs() < 1e-5, "the slope's: {n:?}");
    assert!(n[2].abs() < 1e-6);
}

#[test]
fn clear_water_hides_its_bed_the_more_the_deeper_it_is_unless_it_is_white() {
    let clear = SurfaceGrid {
        clear: 0.5,
        ..grid(4, 1)
    };
    let level = [0.0, 1.0, 0.0];
    // Dry; half a metre; ten; and half a metre at five times the critical speed, all foam.
    let foam = 0.5 * 5.0 * (9.81f32 * 0.5).sqrt();
    let cells = [
        [0.0, 0.0, 0.0, 0.0],
        [0.5, 0.0, 0.0, 0.0],
        [10.0, 0.0, 0.0, 0.0],
        [0.5, foam, 0.0, 0.0],
    ];
    let hides = |i| surface_colour(&cells, &clear, i, 0, level)[3];
    assert_eq!(hides(0), 0.0);
    assert!((hides(1) - 0.88 * (1.0 - (-1.0f32).exp())).abs() < 1e-6);
    assert!((hides(2) - 0.88).abs() < 1e-6);
    assert!((hides(3) - 0.88).abs() < 1e-6);
    // The colour itself is the same as ever.
    assert_eq!(
        surface_colour(&cells, &clear, 1, 0, level)[..3],
        water_colour(0.0, 1.0)[..3]
    );
}

#[test]
fn the_colour_is_by_the_froude_number_and_dry_cells_are_still() {
    let grid = grid(2, 1);
    // `0.4 m` deep at `u = 0.5 / 0.4` m/s; and a dry cell with stray momentum.
    let cells = [[0.4, 0.5, 0.0, 0.0], [0.0, 3.0, 0.0, 0.0]];
    let froude = 1.25 / (9.81f32 * 0.4).sqrt();
    assert_eq!(
        surface_colour(&cells, &grid, 0, 0, [0.0, 1.0, 0.0]),
        water_colour(froude, 1.0)
    );
    assert_eq!(
        surface_colour(&cells, &grid, 1, 0, [0.0, 1.0, 0.0]),
        water_colour(0.0, 1.0)
    );
}

#[test]
fn the_waters_colour_turns_to_foam_past_critical() {
    let slow = water_colour(0.2, 1.0);
    let critical = water_colour(1.0, 1.0);
    let fast = water_colour(2.5, 1.0);
    assert!(slow[2] > slow[0], "slow water is blue");
    assert!(
        critical[0] > slow[0] && fast[0] > critical[0],
        "lighter as it quickens"
    );
    assert!(fast[0] > 0.85 && fast[1] > 0.9, "white foam");
    assert_eq!(
        water_colour(2.0, 1.0),
        water_colour(5.0, 1.0),
        "it saturates"
    );
    assert!(
        [slow, critical, fast].iter().all(|c| c[3] < 1.0),
        "see-through"
    );
}

#[test]
fn a_dry_bank_beside_deep_water_takes_the_waters_level() {
    // A row of five cells: deep water at the foot of a bank `3 m` high, and dry ground lower down
    // past a dry crest.
    let row = grid(5, 1);
    let cells = [
        [0.8, 0.0, 0.0, 0.0],
        [0.6, 0.0, 0.0, 0.2],
        [0.0, 0.0, 0.0, 3.0],
        [0.0, 0.0, 0.0, 0.1],
        [0.0, 0.0, 0.0, 0.0],
    ];
    // The bank's vertex is at the water's level beside it, so the surface runs flat into the bank
    // and meets it where it reaches `0.8 m`, not as a slope up to its top.
    assert_eq!(wet_level(&cells, &row, 2, 0), 0.8);
    assert_eq!(surface_point(&cells, &row, 2, 0)[1], 0.8);
    // With no water beside it, just under its bed.
    assert_eq!(surface_point(&cells, &row, 4, 0)[1], -WATER_SURFACE_SINK_M);
    assert_eq!(
        surface_point(&cells, &row, 3, 0)[1],
        0.1 - WATER_SURFACE_SINK_M
    );
    // Dry ground lower than the water beside it stays just under its bed: the water's level would
    // stand over it.
    let low = [[0.5, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 0.2]];
    let narrow = grid(2, 1);
    assert_eq!(
        surface_point(&low, &narrow, 1, 0)[1],
        0.2 - WATER_SURFACE_SINK_M
    );
}

#[test]
fn steep_water_is_drawn_white_and_nearly_opaque_as_falling_water_is() {
    let tilt = |degrees: f32| degrees.to_radians().cos();
    for froude in [0.0, 0.5, 1.5] {
        // Level or gently tilted water keeps its Froude colour.
        assert_eq!(water_colour(froude, tilt(0.0)), water_colour(froude, 1.0));
        assert_eq!(water_colour(froude, tilt(30.0)), water_colour(froude, 1.0));
        // Past `53°`, `1 − cos θ = 0.4`, it is all white foam and nearly opaque.
        let falling = water_colour(froude, tilt(60.0));
        assert_eq!(falling[..3], [0.90, 0.95, 1.0], "at Froude {froude}");
        assert_eq!(falling[3], WATER_SURFACE_AERATED_ALPHA);
    }
    // Between, it whitens smoothly with the tilt.
    let blue = water_colour(0.0, 1.0);
    let half = water_colour(
        0.0,
        1.0 - 0.5 * (WATER_SURFACE_AERATED.0 + WATER_SURFACE_AERATED.1),
    );
    assert!(half[0] > blue[0] && half[0] < 0.9, "{half:?}");
    assert!(half[3] > blue[3] && half[3] < WATER_SURFACE_AERATED_ALPHA);
}
