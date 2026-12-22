//! Tests for [`crate::icon`], `#[path]`-included into it: the window icon drawn as the logo.

use super::*;

/// The pixel at `(column, row)` of an RGBA image `size` wide.
fn pixel(image: &[u8], size: u32, column: u32, row: u32) -> [u8; 4] {
    let at = ((row * size + column) * 4) as usize;
    [image[at], image[at + 1], image[at + 2], image[at + 3]]
}

#[test]
fn the_drawing_has_the_svgs_shapes() {
    let svg = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/logo.svg"))
        .expect("assets/logo.svg");
    assert!(svg.contains(r#"viewBox="0 0 128 128""#));
    assert!(svg.contains(r##"<circle cx="64" cy="64" r="62" fill="#000"/>"##));
    assert!(svg.contains(
        r#"<ellipse cx="64" cy="56" rx="44" ry="15" transform="rotate(-20 64 56)" stroke-width="4"/>"#
    ));
    assert!(svg.contains(
        r##"<circle cx="64" cy="56" r="13" fill="#fff" stroke="#000" stroke-width="5"/>"##
    ));
    assert!(svg.contains(
        r##"<circle cx="104.7" cy="47.1" r="6" fill="#fff" stroke="#000" stroke-width="3"/>"##
    ));
    assert!(svg.contains(
        r#"<path d="M 6 98 Q 22 88 38 98 T 70 98 T 102 98 T 134 98" stroke-width="4"/>"#
    ));
    assert_eq!(VIEW, 128.0);
    assert_eq!(DISC, (64.0, 64.0, 62.0));
    assert_eq!(ORBIT, (64.0, 56.0, 44.0, 15.0, -20.0, 4.0));
    assert_eq!(BODY, (64.0, 56.0, 13.0, 5.0));
    assert_eq!(MOON, (104.7, 47.1, 6.0, 3.0));
    // `M 6 98`, arcs `32` wide, the first control point `10` above the line (`Q 22 88`).
    assert_eq!(WAVE, (6.0, 98.0, 32.0, 10.0, 4.0));
}

#[test]
fn each_shape_is_where_the_svg_puts_it() {
    // Off the disc, nothing; on it, black between the shapes.
    assert_eq!(logo_white_at(2.0, 2.0), None);
    assert_eq!(logo_white_at(64.0, 2.5), Some(false));
    assert_eq!(logo_white_at(30.0, 80.0), Some(false));
    // The body's middle is white, its black ring black even where the orbit crosses it.
    assert_eq!(logo_white_at(64.0, 56.0), Some(true));
    assert_eq!(logo_white_at(64.0 + 13.0, 56.0), Some(false));
    // The orbit's ends along its tilted major axis: `44` from the centre, at `−20°` on screen.
    let (sin, cos) = 20f32.to_radians().sin_cos();
    assert_eq!(
        logo_white_at(64.0 - 44.0 * cos, 56.0 + 44.0 * sin),
        Some(true)
    );
    // A point further round it, at parameter `60°`: `(44 cos 60°, 15 sin 60°)` tilted. (Its minor
    // axis, `15` from the centre, lies under the body's black ring, painted over it.)
    let (along, across) = (44.0 * 0.5, 15.0 * 3f32.sqrt() / 2.0);
    assert_eq!(
        logo_white_at(
            64.0 + along * cos + across * sin,
            56.0 - along * sin + across * cos
        ),
        Some(true)
    );
    // Inside the orbit, between it and the body, black.
    assert_eq!(
        logo_white_at(64.0 - 25.0 * cos, 56.0 + 25.0 * sin),
        Some(false)
    );
    // The moon, white; its ring black.
    assert_eq!(logo_white_at(104.7, 47.1), Some(true));
    assert_eq!(logo_white_at(104.7, 47.1 + 6.0), Some(false));
    // The wave: on the line at each arc's ends, `5` off it at the arcs' middles.
    assert_eq!(logo_white_at(38.0, 98.0), Some(true));
    assert_eq!(logo_white_at(22.0, 93.0), Some(true), "the first arc rises");
    assert_eq!(logo_white_at(54.0, 103.0), Some(true), "the second falls");
    assert_eq!(
        logo_white_at(22.0, 98.0),
        Some(false),
        "under the first arc"
    );
}

#[test]
fn the_icon_is_the_logo_in_pixels_smooth_at_its_edges() {
    let size = 64;
    let image = logo_rgba(size);
    assert_eq!(image.len(), (size * size * 4) as usize);
    // Transparent corners; an opaque white body and black sky at the disc's middle.
    assert_eq!(pixel(&image, size, 0, 0)[3], 0);
    assert_eq!(pixel(&image, size, 32, 28), [255, 255, 255, 255]);
    assert_eq!(pixel(&image, size, 32, 4), [0, 0, 0, 255]);
    // The disc's rim is part covered: smoothed, not stepped (on a row where it cuts a pixel).
    let rim = (0..size)
        .map(|column| pixel(&image, size, column, 12)[3])
        .find(|&alpha| alpha > 0)
        .unwrap();
    assert!(rim < 255, "rim alpha {rim}");
    // Grey only where white and black meet: every pixel is a grey (`r = g = b`).
    assert!(image.chunks(4).all(|p| p[0] == p[1] && p[1] == p[2]));
}

#[test]
fn a_headless_app_is_left_without_an_icon() {
    let mut app = App::new();
    app.add_plugins(bevy::MinimalPlugins)
        .add_plugins(WindowIconPlugin);
    app.update();
    app.update();
}
