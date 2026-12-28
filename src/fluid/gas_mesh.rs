//! A shape from a model file: an STL (binary or ASCII) or a Wavefront OBJ, read into a [`Model`]
//! ([`read_model`]) and turned into a grid of signed distances ([`MeshField`]) that the solver
//! queries as it does any other shape's. The renderer draws the model itself.
//!
//! The experiment's own shapes come this way too: they are modelled in Blender
//! (`tools/blender/gas_shapes.py`) and shipped as OBJ files in `assets/models/`.
//!
//! # The formats
//!
//! - **STL** (3D Systems' StereoLithography Interface Specification, 1989): binary, an 80-byte
//!   header, a little-endian `u32` count, then per triangle twelve little-endian `f32` (a normal,
//!   then three corners) and a 2-byte attribute, 50 bytes in all; or ASCII, `solid … facet normal …
//!   outer loop vertex x y z … endloop endfacet … endsolid`. A file whose length is `84 + 50 n` for
//!   its count `n` is read as binary, any other as ASCII (a binary header may begin with `solid`).
//!   The normals are not used.
//! - **OBJ**: `v x y z` lines are corners, `f a b c …` lines faces, each index counted from `1`
//!   (or back from the last corner when negative), optionally `a/t/n`; a face of more than three
//!   corners is split into a fan. `usemtl` names the material of the faces after it, and `mtllib`
//!   the file beside it that describes them. Other lines are skipped.
//! - **MTL**: of each `newmtl`, its colour `Kd` (read as linear RGB, as Blender's exporter writes
//!   it), and its roughness `Pr` and metalness `Pm` (the widespread PBR extension). A file that
//!   cannot be read leaves the materials plain.
//!
//! # The distance
//!
//! On a grid of spacing `h` round the triangles: the unsigned distance to the nearest triangle
//! (Ericson's closest point on a triangle, *Real-Time Collision Detection*, 2005, § 5.1.5), found
//! for each triangle only within [`BAND_SPACINGS`] of it and held at that band beyond; the sign by
//! casting rays along the grid's rows in all three directions, the node inside if two of the three
//! say so. Between nodes the distance is interpolated trilinearly. It is exact in sign at the
//! nodes, and near the surface within about `h` of the distance; what the solver's bisection needs.
//!
//! What a ray says depends on the model. If it is **closed**, every edge walked once each way
//! ([`is_closed`]), it counts its shells' windings: one more on the way into a shell, one fewer on
//! the way out, and a node is inside while any are left. So a model may be built of closed parts
//! that overlap (a wheel in its arch, a wing in its fuselage) with no need to join them. If it is
//! not closed, its windings cannot be trusted, and the ray counts the triangles it crossed instead
//! (odd: inside); with the vote of three, that forgives a small hole.
//!
//! # Thin parts
//!
//! A part thinner than a node can fall between nodes and vanish. So where a triangle's own part is
//! thinner than `2 ×` [`THINNEST_HALF_NODES`] (measured along its inward normal to the first face
//! that way out), the solid is grown about it by what is missing. The model as drawn is not.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

/// A triangle's three corners.
pub type Triangle = [[f64; 3]; 3];

/// How far from the surface a model's distance is found, in grid spacings; it is held at that
/// beyond.
///
/// **Why this value.** The solver bisects along links no longer than `√2` nodes, and the renderer's
/// surface reads the distance a spacing either side of the surface; three spacings (`1.5` nodes at
/// [`MeshField::new`]'s usual half-node spacing) cover both, with a spacing to spare for
/// trilinear interpolation.
///
/// **Used by.** [`MeshField::new`] (the band and the grid's margin) and [`MeshField::distance`].
///
/// **If you change it.** Smaller can leave a link's far end on the band's flat value, where
/// bisection still finds the sign change but the distance is wrong; larger costs time in
/// proportion to its cube for each triangle.
pub const BAND_SPACINGS: f64 = 3.0; // ALGORITHM CONSTANT: enough for bisection and meshing
/// The most nodes a model's distance grid may have.
///
/// **Why this value.** `8` million `f32` are `32 MB`, and at half a node they cover a model `100` nodes a side
/// with its margin: more than a model's fit (`64` nodes along it) needs.
///
/// **Used by.** [`MeshField::new`], which coarsens its spacing by quarters until the grid fits.
///
/// **If you change it.** Larger keeps a large model finely sampled at the cost of memory and the
/// time to build it; smaller coarsens a large model's surface.
pub const MESH_FIELD_NODES: usize = 8_000_000; // ALGORITHM CONSTANT: 32 MB of f32

/// How thin a model's part may be either side of its middle, in nodes; thinner parts are grown to it
/// for the gas.
///
/// **Why this value.** A slab `1.2` nodes thick always holds a plane of nodes across it when it
/// lies along the grid, so the lattice sees it as solid; one under a node thick can fall between
/// nodes and vanish (the turbine's outer blades, about `0.3` nodes thick at its fit, and the airliner's
/// wing tip would).
///
/// **Used by.** [`crate::projects::fluids::gas::try_build_gas`], which gives it to
/// [`MeshField::new`].
///
/// **If you change it.** Smaller lets thin parts break up into holes; larger fattens them past their
/// true thickness wherever they are thin, changing their drag.
pub const THINNEST_HALF_NODES: f64 = 0.6; // ALGORITHM CONSTANT: a part the lattice can see
/// How many lines along the wind a grid spacing the solid's frontal area is measured with.
const FRONT_LINES: usize = 4; // ALGORITHM CONSTANT: an edge to a quarter of a spacing
/// How many samples a model's frontal area is measured with, along its longer side.
const FRONTAL_SAMPLES: f64 = 800.0; // ALGORITHM CONSTANT: area to well under 1 %

/// What a model's faces are made of, for drawing them.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelMaterial {
    /// Its name in the file.
    pub name: String,
    /// Its colour, linear RGB.
    pub colour: [f32; 3],
    /// How rough it is, `0` a mirror to `1` matt.
    pub roughness: f32,
    /// How metallic, `0` to `1`.
    pub metallic: f32,
}

impl ModelMaterial {
    /// A plain grey material of this name: what a file that says no more gets.
    pub fn plain(name: &str) -> Self {
        Self {
            name: name.to_string(),
            colour: [0.48, 0.48, 0.52],
            roughness: 0.55,
            metallic: 0.1,
        }
    }
}

/// A model: its corners, its triangles, wound anticlockwise seen from outside, and what each is
/// made of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    /// Its corners.
    pub corners: Vec<[f64; 3]>,
    /// Its triangles, three corners each.
    pub triangles: Vec<[u32; 3]>,
    /// Each triangle's material, an index into `materials`.
    pub material_of: Vec<u16>,
    /// Its materials.
    pub materials: Vec<ModelMaterial>,
}

impl Model {
    /// The model of loose triangles (an STL's), corners in the same place made one.
    pub fn from_triangles(triangles: &[Triangle]) -> Self {
        let mut index = HashMap::new();
        let mut corners = Vec::new();
        let triangles: Vec<[u32; 3]> = triangles
            .iter()
            .map(|t| {
                t.map(|c| {
                    *index.entry(corner_key(c)).or_insert_with(|| {
                        corners.push(c);
                        corners.len() as u32 - 1
                    })
                })
            })
            .collect();
        Self {
            corners,
            material_of: vec![0; triangles.len()],
            triangles,
            materials: vec![ModelMaterial::plain("plain")],
        }
    }

    /// Its triangles by their corners' places.
    pub fn placed_triangles(&self) -> Vec<Triangle> {
        self.triangles
            .iter()
            .map(|t| t.map(|c| self.corners[c as usize]))
            .collect()
    }

    /// The model with every corner moved by `place`, which must not mirror it.
    pub fn moved(&self, place: impl Fn([f64; 3]) -> [f64; 3]) -> Self {
        Self {
            corners: self.corners.iter().map(|&c| place(c)).collect(),
            ..self.clone()
        }
    }

    /// The box it fills, `(lowest, highest)`, once each corner is moved by `place`.
    pub fn bounds_moved(&self, place: impl Fn([f64; 3]) -> [f64; 3]) -> ([f64; 3], [f64; 3]) {
        let mut low = [f64::INFINITY; 3];
        let mut high = [f64::NEG_INFINITY; 3];
        for &c in &self.corners {
            let p = place(c);
            for a in 0..3 {
                low[a] = low[a].min(p[a]);
                high[a] = high[a].max(p[a]);
            }
        }
        (low, high)
    }

    /// The box it fills, `(lowest, highest)`.
    pub fn bounds(&self) -> ([f64; 3], [f64; 3]) {
        self.bounds_moved(|c| c)
    }

    /// The area of its shadow along `x`: its frontal area, in its own units squared.
    pub fn frontal_area(&self) -> f64 {
        let (low, high) = self.bounds();
        let h = (high[1] - low[1]).max(high[2] - low[2]) / FRONTAL_SAMPLES;
        if h.is_nan() || h <= 0.0 {
            return 0.0;
        }
        let across = ((high[1] - low[1]) / h).ceil() as usize + 1;
        let up = ((high[2] - low[2]) / h).ceil() as usize + 1;
        let mut shaded = vec![false; across * up];
        for t in &self.triangles {
            let p = t.map(|c| {
                let c = self.corners[c as usize];
                [(c[1] - low[1]) / h, (c[2] - low[2]) / h]
            });
            let twice = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1])
                - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
            if twice == 0.0 {
                continue;
            }
            let span = |a: usize, most: usize| {
                let lo = p.iter().map(|c| c[a]).fold(f64::INFINITY, f64::min);
                let hi = p.iter().map(|c| c[a]).fold(f64::NEG_INFINITY, f64::max);
                (lo - 0.5).ceil().max(0.0) as usize..((hi + 0.5).floor() as usize).min(most)
            };
            for k in span(1, up) {
                for j in span(0, across) {
                    let q = [j as f64 + 0.5, k as f64 + 0.5];
                    if (0..3).all(|e| {
                        let (a, b) = (p[e], p[(e + 1) % 3]);
                        ((b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])) * twice
                            >= 0.0
                    }) {
                        shaded[k * across + j] = true;
                    }
                }
            }
        }
        shaded.iter().filter(|&&s| s).count() as f64 * h * h
    }
}

/// A corner's place as a key: the same for the same place, `-0` counted as `0`.
fn corner_key(c: [f64; 3]) -> [u64; 3] {
    c.map(|v| (v + 0.0).to_bits())
}

/// Whether the triangles close up: every edge walked as often one way as the other, so they bound
/// solids and their windings say which side is in.
pub fn is_closed(triangles: &[Triangle]) -> bool {
    let mut walked: HashMap<([u64; 3], [u64; 3]), i32> = HashMap::new();
    for t in triangles {
        let k = t.map(corner_key);
        for (a, b) in [(k[0], k[1]), (k[1], k[2]), (k[2], k[0])] {
            if a < b {
                *walked.entry((a, b)).or_insert(0) += 1;
            } else {
                *walked.entry((b, a)).or_insert(0) -= 1;
            }
        }
    }
    !triangles.is_empty() && walked.values().all(|&n| n == 0)
}

/// The model in the STL or OBJ file at `path`, by its extension (`.stl` or `.obj`, either case).
/// Read once and kept while the file is unchanged, so checking settings is cheap.
pub fn read_model(path: &str) -> Result<Arc<Model>, String> {
    type Cache = Mutex<HashMap<PathBuf, (Option<SystemTime>, u64, Arc<Model>)>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let path = Path::new(path.trim());
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("cannot read the model `{}`: {e}", path.display()))?;
    let stamp = (meta.modified().ok(), meta.len());
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some((modified, len, model)) = cache.lock().ok().and_then(|c| c.get(path).cloned()) {
        if (modified, len) == stamp {
            return Ok(model);
        }
    }
    let bytes = std::fs::read(path)
        .map_err(|e| format!("cannot read the model `{}`: {e}", path.display()))?;
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    let model = match extension.as_deref() {
        Some("stl") => parse_stl(&bytes).map(|t| Model::from_triangles(&t)),
        Some("obj") => {
            let text = String::from_utf8_lossy(&bytes);
            parse_obj(&text).map(|mut model| {
                let library = text
                    .lines()
                    .find_map(|l| l.strip_prefix("mtllib "))
                    .and_then(|name| {
                        std::fs::read_to_string(path.with_file_name(name.trim())).ok()
                    });
                if let Some(library) = library {
                    let known = parse_mtl(&library);
                    for m in &mut model.materials {
                        if let Some(k) = known.iter().find(|k| k.name == m.name) {
                            *m = k.clone();
                        }
                    }
                }
                model
            })
        }
        _ => Err("a model must be an .stl or an .obj file".to_string()),
    }
    .map_err(|e| format!("the model `{}`: {e}", path.display()))?;
    if model.triangles.is_empty() {
        return Err(format!("the model `{}` has no triangles", path.display()));
    }
    let model = Arc::new(model);
    if let Ok(mut c) = cache.lock() {
        c.insert(path.to_path_buf(), (stamp.0, stamp.1, model.clone()));
    }
    Ok(model)
}

/// The materials an MTL file describes; what it leaves out of one is plain.
pub fn parse_mtl(text: &str) -> Vec<ModelMaterial> {
    let mut materials: Vec<ModelMaterial> = Vec::new();
    for line in text.lines() {
        let mut words = line.split_ascii_whitespace();
        let key = words.next();
        if key == Some("newmtl") {
            materials.push(ModelMaterial::plain(words.next().unwrap_or("")));
            continue;
        }
        let Some(material) = materials.last_mut() else {
            continue;
        };
        let values: Vec<f32> = words.map_while(|w| w.parse().ok()).collect();
        match (key, values.as_slice()) {
            (Some("Kd"), &[r, g, b, ..]) => material.colour = [r, g, b],
            (Some("Pr"), &[v, ..]) => material.roughness = v.clamp(0.0, 1.0),
            (Some("Pm"), &[v, ..]) => material.metallic = v.clamp(0.0, 1.0),
            _ => {}
        }
    }
    materials
}

/// An STL file's triangles, binary or ASCII.
pub fn parse_stl(bytes: &[u8]) -> Result<Vec<Triangle>, String> {
    if bytes.len() >= 84 {
        let count = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
        if count.checked_mul(50).and_then(|b| b.checked_add(84)) == Some(bytes.len()) {
            let float = |at: usize| {
                f64::from(f32::from_le_bytes([
                    bytes[at],
                    bytes[at + 1],
                    bytes[at + 2],
                    bytes[at + 3],
                ]))
            };
            return Ok((0..count)
                .map(|t| {
                    let at = 84 + 50 * t + 12;
                    std::array::from_fn(|c| std::array::from_fn(|a| float(at + 12 * c + 4 * a)))
                })
                .collect());
        }
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| "neither a binary STL of the length its count gives, nor text".to_string())?;
    let mut corners = Vec::new();
    let mut words = text.split_ascii_whitespace();
    while let Some(word) = words.next() {
        if word.eq_ignore_ascii_case("vertex") {
            let mut corner = [0.0; 3];
            for value in &mut corner {
                *value = words
                    .next()
                    .and_then(|w| w.parse().ok())
                    .ok_or("a `vertex` needs three numbers")?;
            }
            corners.push(corner);
        }
    }
    if corners.len() % 3 != 0 {
        return Err(format!(
            "{} corners, not a whole number of triangles",
            corners.len()
        ));
    }
    Ok(corners
        .chunks_exact(3)
        .map(|c| [c[0], c[1], c[2]])
        .collect())
}

/// The model an OBJ file describes, its faces split into fans, its materials named but plain (their
/// looks are in its `mtllib`, [`parse_mtl`]).
pub fn parse_obj(text: &str) -> Result<Model, String> {
    let Model {
        mut corners,
        mut triangles,
        mut material_of,
        mut materials,
    } = Model::default();
    let mut material = None;
    for (number, line) in text.lines().enumerate() {
        let mut words = line.split_ascii_whitespace();
        match words.next() {
            Some("v") => {
                let mut corner = [0.0; 3];
                for value in &mut corner {
                    *value = words
                        .next()
                        .and_then(|w| w.parse().ok())
                        .ok_or_else(|| format!("line {}: `v` needs three numbers", number + 1))?;
                }
                corners.push(corner);
            }
            Some("usemtl") => {
                let name = words.next().unwrap_or("");
                material = Some(
                    materials
                        .iter()
                        .position(|m: &ModelMaterial| m.name == name)
                        .unwrap_or_else(|| {
                            materials.push(ModelMaterial::plain(name));
                            materials.len() - 1
                        }),
                );
            }
            Some("f") => {
                let face = words
                    .map(|w| {
                        let index: i64 = w
                            .split('/')
                            .next()
                            .and_then(|i| i.parse().ok())
                            .ok_or_else(|| format!("line {}: a bad corner `{w}`", number + 1))?;
                        let at = if index < 0 {
                            corners.len() as i64 + index
                        } else {
                            index - 1
                        };
                        usize::try_from(at)
                            .ok()
                            .filter(|&at| at < corners.len())
                            .map(|at| at as u32)
                            .ok_or_else(|| format!("line {}: no corner {index}", number + 1))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                if face.len() < 3 {
                    return Err(format!("line {}: a face needs three corners", number + 1));
                }
                let made_of = *material.get_or_insert_with(|| {
                    materials.push(ModelMaterial::plain("plain"));
                    materials.len() - 1
                });
                triangles.extend((1..face.len() - 1).map(|k| [face[0], face[k], face[k + 1]]));
                material_of.resize(triangles.len(), made_of as u16);
            }
            _ => {}
        }
    }
    Ok(Model {
        corners,
        triangles,
        material_of,
        materials,
    })
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The point of triangle `abc` nearest `p` (Ericson, § 5.1.5).
pub fn closest_on_triangle(p: [f64; 3], [a, b, c]: Triangle) -> [f64; 3] {
    let at = |s: f64, u: [f64; 3], t: f64, w: [f64; 3]| -> [f64; 3] {
        std::array::from_fn(|k| a[k] + s * u[k] + t * w[k])
    };
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return at(d1 / (d1 - d3), ab, 0.0, ac);
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return at(0.0, ab, d2 / (d2 - d6), ac);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return std::array::from_fn(|k| b[k] + w * (c[k] - b[k]));
    }
    let denom = 1.0 / (va + vb + vc);
    at(vb * denom, ab, vc * denom, ac)
}

/// A model's signed distance, sampled on a grid in the lattice's coordinates.
#[derive(Clone, PartialEq)]
pub struct MeshField {
    /// The grid's first node, in nodes of the lattice.
    origin: [f64; 3],
    /// Its spacing, in nodes of the lattice.
    spacing: f64,
    /// Its nodes along each axis.
    dims: [usize; 3],
    /// The distance at each node, `x` fastest, held at `± band` far from the surface.
    values: Vec<f32>,
    /// How far from the surface the distance is found.
    band: f64,
    /// The solid's bounds, `(lowest, highest)`: the triangles', with what its thin parts grew.
    bounds: ([f64; 3], [f64; 3]),
}

impl std::fmt::Debug for MeshField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MeshField")
            .field("origin", &self.origin)
            .field("spacing", &self.spacing)
            .field("dims", &self.dims)
            .field("bounds", &self.bounds)
            .finish_non_exhaustive()
    }
}

impl MeshField {
    /// The field of `triangles` (in the lattice's coordinates) on a grid of `spacing` nodes, or
    /// coarser if that would pass [`MESH_FIELD_NODES`]; its parts no thinner than `thinnest` nodes
    /// either side (`0` leaves them as they are; see the module docs).
    pub fn new(triangles: &[Triangle], spacing: f64, thinnest: f64) -> Self {
        let mut low = [f64::INFINITY; 3];
        let mut high = [f64::NEG_INFINITY; 3];
        for corner in triangles.iter().flatten() {
            for a in 0..3 {
                low[a] = low[a].min(corner[a]);
                high[a] = high[a].max(corner[a]);
            }
        }
        let fits = |h: f64| -> [usize; 3] {
            let margin = (BAND_SPACINGS + 1.0) * h + thinnest;
            std::array::from_fn(|a| ((high[a] - low[a] + 2.0 * margin) / h).ceil() as usize + 1)
        };
        let mut h = spacing;
        while fits(h).iter().product::<usize>() > MESH_FIELD_NODES {
            h *= 1.25;
        }
        let dims = fits(h);
        let band = BAND_SPACINGS * h;
        let margin = (BAND_SPACINGS + 1.0) * h + thinnest;
        let origin = low.map(|l| l - margin);
        let node = |i: usize, j: usize, k: usize| -> [f64; 3] {
            [
                origin[0] + i as f64 * h,
                origin[1] + j as f64 * h,
                origin[2] + k as f64 * h,
            ]
        };
        let index = |i: usize, j: usize, k: usize| (k * dims[1] + j) * dims[0] + i;
        // Unsigned, near each triangle; and, about each thin part, the distance to it once grown.
        let closed = is_closed(triangles);
        // Which way is in is known only of a closed model.
        let thinnest = if closed { thinnest } else { 0.0 };
        let grown = missing_thickness(triangles, thinnest);
        let mut values = vec![band as f32; dims.iter().product()];
        let mut thick = vec![band as f32; if thinnest > 0.0 { values.len() } else { 0 }];
        for (&t, &grow) in triangles.iter().zip(&grown) {
            let range = |a: usize| {
                let lo = t.iter().map(|c| c[a]).fold(f64::INFINITY, f64::min) - band - grow;
                let hi = t.iter().map(|c| c[a]).fold(f64::NEG_INFINITY, f64::max) + band + grow;
                let first = ((lo - origin[a]) / h).floor().max(0.0) as usize;
                let last = (((hi - origin[a]) / h).ceil() as usize).min(dims[a] - 1);
                first..=last
            };
            for k in range(2) {
                for j in range(1) {
                    for i in range(0) {
                        let p = node(i, j, k);
                        let d = sub(p, closest_on_triangle(p, t));
                        let d = dot(d, d).sqrt() as f32;
                        let at = index(i, j, k);
                        values[at] = values[at].min(d);
                        if grow > 0.0 {
                            thick[at] = thick[at].min(d - grow as f32);
                        }
                    }
                }
            }
        }
        // Signed, by rays along each axis.
        let mut votes = vec![0u8; values.len()];
        for axis in 0..3 {
            cast_rays(triangles, closed, axis, origin, h, dims, &mut votes);
        }
        for (v, &vote) in values.iter_mut().zip(&votes) {
            if vote >= 2 {
                *v = -*v;
            }
        }
        for (v, &t) in values.iter_mut().zip(&thick) {
            *v = v.min(t);
        }
        // What was grown reaches past the triangles' own box.
        let most = grown.iter().copied().fold(0.0, f64::max);
        let (low, high) = (low.map(|l| l - most), high.map(|h| h + most));
        Self {
            origin,
            spacing: h,
            dims,
            values,
            band,
            bounds: (low, high),
        }
    }

    /// The signed distance at `p`, in nodes: negative inside.
    pub fn distance(&self, p: [f64; 3]) -> f64 {
        let h = self.spacing;
        let far: [f64; 3] = std::array::from_fn(|a| self.origin[a] + (self.dims[a] - 1) as f64 * h);
        let outside = box_distance(p, self.origin, far);
        if outside > -h {
            return outside.max(0.0) + self.band;
        }
        let mut cell = [0usize; 3];
        let mut f = [0.0; 3];
        for a in 0..3 {
            let t = (p[a] - self.origin[a]) / h;
            let i = (t.floor().max(0.0) as usize).min(self.dims[a] - 2);
            cell[a] = i;
            f[a] = t - i as f64;
        }
        let value = |di: usize, dj: usize, dk: usize| {
            let at = ((cell[2] + dk) * self.dims[1] + cell[1] + dj) * self.dims[0] + cell[0] + di;
            f64::from(self.values[at])
        };
        let lerp = |a: f64, b: f64, t: f64| a + t * (b - a);
        let x00 = lerp(value(0, 0, 0), value(1, 0, 0), f[0]);
        let x10 = lerp(value(0, 1, 0), value(1, 1, 0), f[0]);
        let x01 = lerp(value(0, 0, 1), value(1, 0, 1), f[0]);
        let x11 = lerp(value(0, 1, 1), value(1, 1, 1), f[0]);
        lerp(lerp(x00, x10, f[1]), lerp(x01, x11, f[1]), f[2])
    }

    /// The area of the solid's shadow along `x`, in nodes²: the front the gas meets, with what its
    /// thin parts grew. The model's own is [`Model::frontal_area`].
    ///
    /// Along `x` the distance is a straight line between nodes, so it is least at one: a line along
    /// the wind meets the solid if it does at any.
    pub fn frontal_area(&self) -> f64 {
        let [nx, ny, nz] = self.dims;
        let at = |i: usize, j: usize, k: usize| self.values[(k * ny + j) * nx + i];
        let mut met = 0usize;
        for k in 0..nz - 1 {
            for j in 0..ny - 1 {
                let corners = |i| {
                    [
                        at(i, j, k),
                        at(i, j + 1, k),
                        at(i, j, k + 1),
                        at(i, j + 1, k + 1),
                    ]
                };
                let near: Vec<[f32; 4]> = (0..nx)
                    .map(corners)
                    .filter(|c| c.iter().any(|&v| v <= 0.0))
                    .collect();
                for line in 0..FRONT_LINES * FRONT_LINES {
                    let part = |n: usize| (n as f32 + 0.5) / FRONT_LINES as f32;
                    let (s, t) = (part(line % FRONT_LINES), part(line / FRONT_LINES));
                    let inside = |c: &[f32; 4]| {
                        (1.0 - t) * ((1.0 - s) * c[0] + s * c[1])
                            + t * ((1.0 - s) * c[2] + s * c[3])
                            <= 0.0
                    };
                    met += usize::from(near.iter().any(inside));
                }
            }
        }
        met as f64 * (self.spacing / FRONT_LINES as f64).powi(2)
    }

    /// A box the solid lies inside, `(lowest, highest)`, in nodes.
    pub fn bounds(&self) -> ([f64; 3], [f64; 3]) {
        self.bounds
    }
}

/// The distance from `p` to the box from `low` to `high`, negative inside (exact: Quilez's `sdBox`).
fn box_distance(p: [f64; 3], low: [f64; 3], high: [f64; 3]) -> f64 {
    let q: [f64; 3] =
        std::array::from_fn(|a| (p[a] - 0.5 * (low[a] + high[a])).abs() - 0.5 * (high[a] - low[a]));
    let out = q.map(|v| v.max(0.0));
    dot(out, out).sqrt() + q[0].max(q[1]).max(q[2]).min(0.0)
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// How much each triangle's part lacks, either side, of being `2 thinnest` thick: `0` where it is
/// thick enough. The thickness is from the triangle's middle, straight in, to the first triangle
/// that faces the other way.
fn missing_thickness(triangles: &[Triangle], thinnest: f64) -> Vec<f64> {
    if thinnest <= 0.0 {
        return vec![0.0; triangles.len()];
    }
    let reach = 2.0 * thinnest;
    // Six times the volume they hold: negative if they are wound inside out.
    let volume: f64 = triangles.iter().map(|t| dot(t[0], cross(t[1], t[2]))).sum();
    let side = if volume < 0.0 { -1.0 } else { 1.0 };
    let normal = |t: &Triangle| cross(sub(t[1], t[0]), sub(t[2], t[0])).map(|v| side * v);
    // The triangles by the cells, `reach` a side, that their boxes touch.
    let cell = |v: f64| (v / reach).floor() as i32;
    let mut cells: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
    for (n, t) in triangles.iter().enumerate() {
        let span = |a: usize| {
            let lo = t.iter().map(|c| c[a]).fold(f64::INFINITY, f64::min);
            let hi = t.iter().map(|c| c[a]).fold(f64::NEG_INFINITY, f64::max);
            cell(lo)..=cell(hi)
        };
        for i in span(0) {
            for j in span(1) {
                for k in span(2) {
                    cells.entry([i, j, k]).or_default().push(n as u32);
                }
            }
        }
    }
    triangles
        .iter()
        .map(|t| {
            let n = normal(t);
            let size = dot(n, n).sqrt();
            if size == 0.0 {
                return 0.0;
            }
            let inward = n.map(|v| -v / size);
            let from: [f64; 3] = std::array::from_fn(|a| (t[0][a] + t[1][a] + t[2][a]) / 3.0);
            let to: [f64; 3] = std::array::from_fn(|a| from[a] + reach * inward[a]);
            let span = |a: usize| cell(from[a].min(to[a]))..=cell(from[a].max(to[a]));
            let mut thickness = reach;
            for i in span(0) {
                for j in span(1) {
                    for k in span(2) {
                        for &other in cells.get(&[i, j, k]).into_iter().flatten() {
                            let o = &triangles[other as usize];
                            if dot(normal(o), inward) > 0.0 {
                                if let Some(at) = ray_hit(from, inward, o) {
                                    thickness = thickness.min(at);
                                }
                            }
                        }
                    }
                }
            }
            (thinnest - 0.5 * thickness).max(0.0)
        })
        .collect()
}

/// How far along the ray from `from` it meets the triangle (T. Möller and B. Trumbore, "Fast,
/// Minimum Storage Ray/Triangle Intersection", 1997).
fn ray_hit(from: [f64; 3], along: [f64; 3], t: &Triangle) -> Option<f64> {
    let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
    let p = cross(along, e2);
    let det = dot(e1, p);
    if det == 0.0 {
        return None;
    }
    let s = sub(from, t[0]);
    let u = dot(s, p) / det;
    let q = cross(s, e1);
    let v = dot(along, q) / det;
    let at = dot(e2, q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && at > 0.0).then_some(at)
}

/// A slightly irrational offset of each ray from the grid's rows, so a ray never meets a
/// triangle's edge or corner exactly.
const RAY_NUDGE: [f64; 2] = [1.234_567e-6, 2.345_678e-6]; // ALGORITHM CONSTANT: no exact hits

/// Adds a vote to each node that rays along `axis` find inside: of a `closed` model, one some shell
/// is still wound round; of any other, one past an odd number of triangles.
fn cast_rays(
    triangles: &[Triangle],
    closed: bool,
    axis: usize,
    origin: [f64; 3],
    h: f64,
    dims: [usize; 3],
    votes: &mut [u8],
) {
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let mut hits: Vec<Vec<(f64, i32)>> = vec![Vec::new(); dims[u] * dims[v]];
    for t in triangles {
        let lo = |a: usize| t.iter().map(|c| c[a]).fold(f64::INFINITY, f64::min);
        let hi = |a: usize| t.iter().map(|c| c[a]).fold(f64::NEG_INFINITY, f64::max);
        let rows = |a: usize, nudge: f64| {
            let first = ((lo(a) - origin[a] - nudge) / h).ceil().max(0.0) as usize;
            let last = ((hi(a) - origin[a] - nudge) / h).floor();
            if last < 0.0 {
                return first..first;
            }
            first..(last as usize + 1).min(dims[a])
        };
        for b in rows(v, RAY_NUDGE[1] * h) {
            for a in rows(u, RAY_NUDGE[0] * h) {
                let pu = origin[u] + a as f64 * h + RAY_NUDGE[0] * h;
                let pv = origin[v] + b as f64 * h + RAY_NUDGE[1] * h;
                // Barycentric coordinates in the (u, v) plane.
                let [p0, p1, p2] = *t;
                let d = (p1[v] - p2[v]) * (p0[u] - p2[u]) + (p2[u] - p1[u]) * (p0[v] - p2[v]);
                if d == 0.0 {
                    continue;
                }
                let l0 = ((p1[v] - p2[v]) * (pu - p2[u]) + (p2[u] - p1[u]) * (pv - p2[v])) / d;
                let l1 = ((p2[v] - p0[v]) * (pu - p2[u]) + (p0[u] - p2[u]) * (pv - p2[v])) / d;
                let l2 = 1.0 - l0 - l1;
                if l0 >= 0.0 && l1 >= 0.0 && l2 >= 0.0 {
                    let at = l0 * p0[axis] + l1 * p1[axis] + l2 * p2[axis];
                    // `d` is twice the area seen along the ray: positive where the triangle faces
                    // the way the ray goes, on its way out.
                    hits[b * dims[u] + a].push((at, if d > 0.0 { -1 } else { 1 }));
                }
            }
        }
    }
    for b in 0..dims[v] {
        for a in 0..dims[u] {
            let row = &mut hits[b * dims[u] + a];
            if row.is_empty() {
                continue;
            }
            row.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (mut crossed, mut wound) = (0, 0);
            for n in 0..dims[axis] {
                let x = origin[axis] + n as f64 * h;
                while crossed < row.len() && row[crossed].0 < x {
                    wound += row[crossed].1;
                    crossed += 1;
                }
                if (closed && wound != 0) || (!closed && crossed % 2 == 1) {
                    let mut at = [0; 3];
                    at[axis] = n;
                    at[u] = a;
                    at[v] = b;
                    votes[(at[2] * dims[1] + at[1]) * dims[0] + at[0]] += 1;
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tst/fluid/gas_mesh_tests.rs"]
mod tests;
