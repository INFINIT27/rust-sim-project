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
    assert_eq!(square.triangles.len(), 3);
    assert_eq!(square.corners.len(), 4);
    let square = square.placed_triangles();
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
    let field = MeshField::new(&sphere(centre, radius, 48, 96), 0.5, 0.0);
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
    let area = Model::from_triangles(&sphere(centre, radius, 48, 96)).frontal_area();
    let disc = std::f64::consts::PI * radius * radius;
    assert!(
        (area / disc - 1.0).abs() < 0.01,
        "frontal area {area} against {disc}"
    );
    // And so is the solid's that the gas meets.
    let met = field.frontal_area();
    assert!((met / disc - 1.0).abs() < 0.02, "{met} against {disc}");
    // Far outside its grid, outside.
    assert!(field.distance([100.0, 0.0, 0.0]) > 50.0);
}

#[test]
fn a_mesh_with_a_hole_is_still_solid_by_the_rays_vote() {
    // A sphere missing a few triangles near its pole: the rays through the hole see an odd
    // number of crossings along one axis only, and the other two outvote them.
    let mut triangles = sphere([8.0, 8.0, 8.0], 5.0, 24, 48);
    triangles.drain(0..4);
    let field = MeshField::new(&triangles, 0.5, 0.0);
    assert!(field.distance([8.0, 8.0, 8.0]) < 0.0);
    assert!(field.distance([8.0, 8.0, 11.0]) < 0.0);
    assert!(field.distance([1.0, 1.0, 1.0]) > 0.0);
}

/// A closed box from `low` to `high`, wound outwards.
fn brick(low: [f64; 3], high: [f64; 3]) -> Vec<Triangle> {
    let corner = |i: usize| std::array::from_fn(|a| if i >> a & 1 == 0 { low[a] } else { high[a] });
    [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ]
    .iter()
    .flat_map(|f| [[f[0], f[1], f[2]], [f[0], f[2], f[3]]])
    .map(|t| t.map(corner))
    .collect()
}

#[test]
fn closed_parts_that_overlap_are_solid_where_they_do() {
    // Two boxes sharing a corner's worth of space, and one wholly inside the first.
    let mut parts = brick([2.0; 3], [8.0; 3]);
    parts.extend(brick([6.0; 3], [12.0; 3]));
    parts.extend(brick([3.0; 3], [5.0; 3]));
    assert!(is_closed(&parts));
    let field = MeshField::new(&parts, 0.5, 0.0);
    for inside in [[2.6; 3], [4.0; 3], [7.0; 3], [11.0; 3]] {
        assert!(field.distance(inside) < 0.0, "{inside:?} is not solid");
    }
    assert!(field.distance([10.0, 4.0, 4.0]) > 0.0);
    // Wound inside out it is as solid.
    let inverted: Vec<Triangle> = parts.iter().map(|t| [t[0], t[2], t[1]]).collect();
    assert!(MeshField::new(&inverted, 0.5, 0.0).distance([7.0; 3]) < 0.0);
    // A face missing, it is not closed.
    parts.pop();
    assert!(!is_closed(&parts));
}

#[test]
fn a_thin_part_is_grown_to_be_seen_and_a_thick_one_left() {
    // A plate 0.2 nodes thick, between two planes of nodes.
    let plate = brick([4.0, 4.0, 8.4], [14.0, 14.0, 8.6]);
    let thickness = |triangles: &[Triangle], thinnest: f64| {
        let field = MeshField::new(triangles, 0.5, thinnest);
        let inside = (0..2000)
            .filter(|&k| field.distance([9.0, 9.0, 4.0 + k as f64 * 0.005]) <= 0.0)
            .count();
        inside as f64 * 0.005
    };
    assert!((thickness(&plate, 0.6) - 1.2).abs() < 0.1);
    let inverted: Vec<Triangle> = plate.iter().map(|t| [t[0], t[2], t[1]]).collect();
    assert!((thickness(&inverted, 0.6) - 1.2).abs() < 0.1);
    let slab = brick([4.0, 4.0, 7.0], [14.0, 14.0, 10.0]);
    assert!((thickness(&slab, 0.6) - 3.0).abs() < 0.1);
}

#[test]
fn an_obj_s_faces_keep_their_materials_and_its_library_their_looks() {
    let obj = "v 0 0 0\nv 1 0 0\nv 0 1 0\nusemtl red\nf 1 2 3\nusemtl glass\nf 1 3 2\nusemtl red\nf 2 3 1\n";
    let model = parse_obj(obj).unwrap();
    assert_eq!(model.material_of, [0, 1, 0]);
    let names: Vec<&str> = model.materials.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["red", "glass"]);
    let looks = parse_mtl("newmtl red\nKd 0.5 0.1 0\nPr 0.3\nPm 0.2\nnewmtl glass\nPr 0.05\n");
    assert_eq!(looks[0].colour, [0.5, 0.1, 0.0]);
    assert_eq!((looks[0].roughness, looks[0].metallic), (0.3, 0.2));
    assert_eq!(looks[1].roughness, 0.05);
    assert_eq!(looks[1].colour, ModelMaterial::plain("glass").colour);
}
