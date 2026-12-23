//! A shape from a model file: an STL (binary or ASCII) or a Wavefront OBJ, read into triangles
//! ([`read_model`]) and turned into a grid of signed distances ([`MeshField`]) that the solver and
//! the renderer query as they do any other shape's.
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
//!   corners is split into a fan. Other lines are skipped.
//!
//! # The distance
//!
//! On a grid of spacing `h` round the triangles: the unsigned distance to the nearest triangle
//! (Ericson's closest point on a triangle, *Real-Time Collision Detection*, 2005, § 5.1.5), found
//! for each triangle only within [`BAND_SPACINGS`] of it and held at that band beyond; the sign by
//! casting rays along the grid's rows in all three directions and counting the triangles each
//! crosses before a node (odd: inside), the node inside if two of the three say so, which forgives
//! a small hole in a mesh that is not closed. Between nodes the distance is interpolated
//! trilinearly. It is exact in sign at the nodes, and near the surface within about `h` of the
//! distance; what the solver's bisection and the renderer's surface need.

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

/// The triangles of the STL or OBJ file at `path`, by its extension (`.stl` or `.obj`, either
/// case). Read once and kept while the file is unchanged, so checking settings is cheap.
pub fn read_model(path: &str) -> Result<Arc<Vec<Triangle>>, String> {
    type Cache = Mutex<HashMap<PathBuf, (Option<SystemTime>, u64, Arc<Vec<Triangle>>)>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let path = Path::new(path.trim());
    let meta = std::fs::metadata(path)
        .map_err(|e| format!("cannot read the model `{}`: {e}", path.display()))?;
    let stamp = (meta.modified().ok(), meta.len());
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some((modified, len, triangles)) = cache.lock().ok().and_then(|c| c.get(path).cloned()) {
        if (modified, len) == stamp {
            return Ok(triangles);
        }
    }
    let bytes = std::fs::read(path)
        .map_err(|e| format!("cannot read the model `{}`: {e}", path.display()))?;
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    let triangles = match extension.as_deref() {
        Some("stl") => parse_stl(&bytes),
        Some("obj") => parse_obj(&String::from_utf8_lossy(&bytes)),
        _ => Err("a model must be an .stl or an .obj file".to_string()),
    }
    .map_err(|e| format!("the model `{}`: {e}", path.display()))?;
    if triangles.is_empty() {
        return Err(format!("the model `{}` has no triangles", path.display()));
    }
    let triangles = Arc::new(triangles);
    if let Ok(mut c) = cache.lock() {
        c.insert(path.to_path_buf(), (stamp.0, stamp.1, triangles.clone()));
    }
    Ok(triangles)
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

/// An OBJ file's triangles, its faces split into fans.
pub fn parse_obj(text: &str) -> Result<Vec<Triangle>, String> {
    let mut corners: Vec<[f64; 3]> = Vec::new();
    let mut triangles = Vec::new();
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
                            .and_then(|at| corners.get(at).copied())
                            .ok_or_else(|| format!("line {}: no corner {index}", number + 1))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                if face.len() < 3 {
                    return Err(format!("line {}: a face needs three corners", number + 1));
                }
                triangles.extend((1..face.len() - 1).map(|k| [face[0], face[k], face[k + 1]]));
            }
            _ => {}
        }
    }
    Ok(triangles)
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
    /// The triangles' bounds, `(lowest, highest)`.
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
    /// coarser if that would pass [`MESH_FIELD_NODES`].
    pub fn new(triangles: &[Triangle], spacing: f64) -> Self {
        let mut low = [f64::INFINITY; 3];
        let mut high = [f64::NEG_INFINITY; 3];
        for corner in triangles.iter().flatten() {
            for a in 0..3 {
                low[a] = low[a].min(corner[a]);
                high[a] = high[a].max(corner[a]);
            }
        }
        let fits = |h: f64| -> [usize; 3] {
            let margin = (BAND_SPACINGS + 1.0) * h;
            std::array::from_fn(|a| ((high[a] - low[a] + 2.0 * margin) / h).ceil() as usize + 1)
        };
        let mut h = spacing;
        while fits(h).iter().product::<usize>() > MESH_FIELD_NODES {
            h *= 1.25;
        }
        let dims = fits(h);
        let band = BAND_SPACINGS * h;
        let margin = (BAND_SPACINGS + 1.0) * h;
        let origin = low.map(|l| l - margin);
        let node = |i: usize, j: usize, k: usize| -> [f64; 3] {
            [
                origin[0] + i as f64 * h,
                origin[1] + j as f64 * h,
                origin[2] + k as f64 * h,
            ]
        };
        let index = |i: usize, j: usize, k: usize| (k * dims[1] + j) * dims[0] + i;
        // Unsigned, near each triangle.
        let mut values = vec![band as f32; dims.iter().product()];
        for &t in triangles {
            let range = |a: usize| {
                let lo = t.iter().map(|c| c[a]).fold(f64::INFINITY, f64::min) - band;
                let hi = t.iter().map(|c| c[a]).fold(f64::NEG_INFINITY, f64::max) + band;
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
                        let v = &mut values[index(i, j, k)];
                        *v = v.min(d);
                    }
                }
            }
        }
        // Signed, by rays along each axis.
        let mut votes = vec![0u8; values.len()];
        for axis in 0..3 {
            cast_rays(triangles, axis, origin, h, dims, &mut votes);
        }
        for (v, &vote) in values.iter_mut().zip(&votes) {
            if vote >= 2 {
                *v = -*v;
            }
        }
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
        let outside = super::gas_bodies::box_distance(p, self.origin, far);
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

    /// The triangles' bounds, `(lowest, highest)`, in nodes.
    pub fn bounds(&self) -> ([f64; 3], [f64; 3]) {
        self.bounds
    }

    /// Its frontal area, seen along `x`, in nodes²: the grid's columns along `x` holding a node
    /// inside, each `spacing²`.
    pub fn frontal_area(&self) -> f64 {
        let [nx, ny, nz] = self.dims;
        let columns = (0..nz)
            .flat_map(|k| (0..ny).map(move |j| (j, k)))
            .filter(|&(j, k)| (0..nx).any(|i| self.values[(k * ny + j) * nx + i] < 0.0))
            .count();
        columns as f64 * self.spacing * self.spacing
    }
}

/// A slightly irrational offset of each ray from the grid's rows, so a ray never meets a
/// triangle's edge or corner exactly.
const RAY_NUDGE: [f64; 2] = [1.234_567e-6, 2.345_678e-6]; // ALGORITHM CONSTANT: no exact hits

/// Adds a vote to each node that rays along `axis` find inside: an odd number of triangles crossed
/// before it.
fn cast_rays(
    triangles: &[Triangle],
    axis: usize,
    origin: [f64; 3],
    h: f64,
    dims: [usize; 3],
    votes: &mut [u8],
) {
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let mut hits: Vec<Vec<f64>> = vec![Vec::new(); dims[u] * dims[v]];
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
                    hits[b * dims[u] + a].push(l0 * p0[axis] + l1 * p1[axis] + l2 * p2[axis]);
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
            row.sort_by(f64::total_cmp);
            let mut crossed = 0;
            for n in 0..dims[axis] {
                let x = origin[axis] + n as f64 * h;
                while crossed < row.len() && row[crossed] < x {
                    crossed += 1;
                }
                if crossed % 2 == 1 {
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
