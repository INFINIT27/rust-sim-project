use super::*;

/// A closed sphere of `radius` about `centre`, a UV mesh of `rings` and `segments`.
fn sphere(centre: [f64; 3], radius: f64, rings: usize, segments: usize) -> Vec<Triangle> {
    let point = |ring: usize, segment: usize| {
        let theta = std::f64::consts::PI * ring as f64 / rings as f64;
        let phi = std::f64::consts::TAU * segment as f64 / segments as f64;
        [
            centre[0] + radius * theta.sin() * phi.cos(),
            centre[1] + radius * theta.sin() * phi.sin(),
            centre[2] + radius * theta.cos(),
        ]
    };
    let mut triangles = Vec::new();
    for ring in 0..rings {
        for segment in 0..segments {
            let (a, b) = (point(ring, segment), point(ring, segment + 1));
            let (c, d) = (point(ring + 1, segment), point(ring + 1, segment + 1));
            if ring > 0 {
                triangles.push([a, c, b]);
            }
            if ring + 1 < rings {
                triangles.push([b, c, d]);
            }
        }
    }
    triangles
}

/// The triangles as an ASCII STL.
fn ascii_stl(triangles: &[Triangle]) -> String {
    let mut text = String::from("solid test\n");
    for t in triangles {
        text.push_str("facet normal 0 0 0\nouter loop\n");
        for c in t {
            text.push_str(&format!("vertex {} {} {}\n", c[0], c[1], c[2]));
        }
        text.push_str("endloop\nendfacet\n");
    }
    text.push_str("endsolid test\n");
    text
}

/// The triangles as a binary STL.
fn binary_stl(triangles: &[Triangle]) -> Vec<u8> {
    let mut bytes = b"solid but binary".to_vec();
    bytes.resize(80, 0);
    bytes.extend((triangles.len() as u32).to_le_bytes());
    for t in triangles {
        bytes.extend([0u8; 12]);
        for c in t {
            for v in c {
                bytes.extend((*v as f32).to_le_bytes());
            }
        }
        bytes.extend([0u8; 2]);
    }
    bytes
}

#[test]
fn stl_reads_as_binary_or_ascii_and_obj_as_fans() {
    let triangles = sphere([1.0, 2.0, 3.0], 2.0, 6, 8);
    let ascii = parse_stl(ascii_stl(&triangles).as_bytes()).unwrap();
    let binary = parse_stl(&binary_stl(&triangles)).unwrap();
    assert_eq!(ascii.len(), triangles.len());
    assert_eq!(binary.len(), triangles.len());
    for ((a, b), t) in ascii.iter().zip(&binary).zip(&triangles) {
        for c in 0..3 {
            for k in 0..3 {
                assert!((a[c][k] - t[c][k]).abs() < 1e-9);
                assert!((b[c][k] - t[c][k]).abs() < 1e-5);
            }
        }
    }
    // A square, a face of four corners, split into two; with texture and normal indices, and a
    // face counted back from the last corner.
    let obj = "# a square\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvn 0 0 1\nf 1/1/1 2/2/1 3/3/1 4/4/1\nf -4 -3 -2\n";
    let square = parse_obj(obj).unwrap();
    assert_eq!(square.len(), 3);
    assert_eq!(
        square[1],
        [[0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]]
    );
    assert_eq!(square[2], square[0]);
    assert!(parse_obj("v 0 0 0\nf 1 2 3\n").is_err());
    assert!(parse_stl(b"solid x\nvertex 0 0 0\nvertex 1 0 0\nendsolid").is_err());
}

#[test]
fn the_nearest_point_on_a_triangle_is_found_in_each_region() {
    let t = [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 2.0, 0.0]];
    // Over its face, past a corner, past each edge.
    assert_eq!(closest_on_triangle([0.5, 0.5, 3.0], t), [0.5, 0.5, 0.0]);
    assert_eq!(closest_on_triangle([-1.0, -1.0, 0.0], t), [0.0, 0.0, 0.0]);
    assert_eq!(closest_on_triangle([3.0, -1.0, 0.0], t), [2.0, 0.0, 0.0]);
    assert_eq!(closest_on_triangle([1.0, -1.0, 1.0], t), [1.0, 0.0, 0.0]);
    assert_eq!(closest_on_triangle([-1.0, 1.0, 0.0], t), [0.0, 1.0, 0.0]);
    let p = closest_on_triangle([2.0, 2.0, 0.0], t);
    assert!((p[0] - 1.0).abs() < 1e-12 && (p[1] - 1.0).abs() < 1e-12);
}

#[test]
fn a_meshed_sphere_s_field_is_a_sphere_s_distance() {
    // Finely enough faceted that the facets lie within 0.1 of a node of the sphere.
    let (centre, radius) = ([10.3, 9.7, 10.1], 6.0);
    let field = MeshField::new(&sphere(centre, radius, 48, 96), 0.5);
    let exact = |p: [f64; 3]| {
        ((p[0] - centre[0]).powi(2) + (p[1] - centre[1]).powi(2) + (p[2] - centre[2]).powi(2))
            .sqrt()
            - radius
    };
    let mut worst: f64 = 0.0;
    for i in 0..21 {
        for j in 0..21 {
            for k in 0..21 {
                let p = [i as f64, j as f64, k as f64];
                let (d, e) = (field.distance(p), exact(p));
                if e.abs() > 0.3 {
                    assert_eq!(d < 0.0, e < 0.0, "the sign at {p:?}: {d} against {e}");
                }
                if e.abs() < 1.0 {
                    worst = worst.max((d - e).abs());
                }
            }
        }
    }
    assert!(worst < 0.25, "near the surface, off by up to {worst} nodes");
    // Seen from ahead, its frontal area is its disc's.
    let area = field.frontal_area();
    let disc = std::f64::consts::PI * radius * radius;
    assert!(
        (area / disc - 1.0).abs() < 0.06,
        "frontal area {area} against {disc}"
    );
    // Far outside its grid, outside.
    assert!(field.distance([100.0, 0.0, 0.0]) > 50.0);
}

#[test]
fn a_mesh_with_a_hole_is_still_solid_by_the_rays_vote() {
    // A sphere missing a few triangles near its pole: the rays through the hole see an odd
    // number of crossings along one axis only, and the other two outvote them.
    let mut triangles = sphere([8.0, 8.0, 8.0], 5.0, 24, 48);
    triangles.drain(0..4);
    let field = MeshField::new(&triangles, 0.5);
    assert!(field.distance([8.0, 8.0, 8.0]) < 0.0);
    assert!(field.distance([8.0, 8.0, 11.0]) < 0.0);
    assert!(field.distance([1.0, 1.0, 1.0]) > 0.0);
}
