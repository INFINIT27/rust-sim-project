//! The stars and the haze of `experiment_15`, and the twin of the part of `assets/shaders/higher_hole.wgsl` that draws them.
//!
//! **Every star is a glowing ball in all four directions of space, and stays where it is.** Our space is one whole slice of that larger space. As it moves it cuts other stars, all over the sky: each comes out of nothing, grows, shrinks and is gone, as the hole does. Nothing is carried along with our space, so no two slices have the same sky.
//!
//! **The haze** fills the whole sky, with no edge to it ([`haze`]). Its clouds are others in every slice, and all of it has one colour, which says which slice our space is ([`slice_colour`]): blue to one side of the hole's middle, white at it, orange to the other. So all of the sky changes at once as our space moves. It is a mark painted on the sky, and not a thing: light is bent before it by which way it goes in our three directions, and that the hole bends it out of our space as well is left out. With that in, there were rings of other slices round the hole, which looked as if a part of space were marked off. The stars have it.
//!
//! Both are **made up**: nothing is known of what would be there. Each star is in a cell of its own, and where in it, how large and in which colour comes from the cell's number, so the same place always has the same star.
//!
//! - They are [`HIGHER_HOLE_STAR_SHELLS`] far from the hole in our three directions, and anywhere along the hidden one.
//! - Light is followed to where it leaves the hole behind, by [`crate::render::higher_hole_ray::march`], and goes straight on from there. So what is seen beside the hole may be a star that is not in our space: its light was bent into it.

use bevy::math::{Vec2, Vec3, Vec4};

use crate::render::constants::{
    HIGHER_HOLE_HAZE_ACROSS, HIGHER_HOLE_HAZE_ALONG, HIGHER_HOLE_HAZE_CLOUD, HIGHER_HOLE_HAZE_GLOW,
    HIGHER_HOLE_SLICE_FAR, HIGHER_HOLE_SLICE_MIDDLE, HIGHER_HOLE_SLICE_OVER,
    HIGHER_HOLE_SLICE_UNDER, HIGHER_HOLE_STAR_CELL, HIGHER_HOLE_STAR_SHELLS,
};
use crate::render::kerr_ray::{blackbody, hash, unit};

/// A star: a glowing ball in four directions of space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Star {
    /// Where its middle is, in horizons from the hole's: `w` along the hidden direction.
    pub place: Vec4,
    /// How large.
    pub radius: f32,
    /// How bright its middle is.
    pub brightness: f32,
    /// How hot, in kelvin: its colour.
    pub temperature: f32,
}

/// Where light from `place` going `way` is `distance` from the hole's middle in our three directions of space; nought if it never is.
pub fn star_spot(place: Vec4, way: Vec4, distance: f32) -> Vec4 {
    let (p, v) = (place.truncate(), way.truncate());
    let a = v.dot(v);
    let b = p.dot(v);
    let discriminant = b * b - a * (p.dot(p) - distance * distance);
    if a < 1.0e-6 || discriminant < 0.0 {
        return Vec4::ZERO;
    }
    let along = (discriminant.sqrt() - b) / a;
    if along < 0.0 {
        return Vec4::ZERO;
    }
    place + along * way
}

/// Which side of a cube round the middle `n` goes through, and where: from minus one to one each way.
pub fn star_side(n: Vec3) -> (u32, Vec2) {
    let a = n.abs();
    if a.x >= a.y && a.x >= a.z {
        (u32::from(n.x < 0.0), Vec2::new(n.y, n.z) / a.x)
    } else if a.y >= a.z {
        (2 + u32::from(n.y < 0.0), Vec2::new(n.x, n.z) / a.y)
    } else {
        (4 + u32::from(n.z < 0.0), Vec2::new(n.x, n.y) / a.z)
    }
}

/// The direction through `at` of the cube's `side`: [`star_side`] backwards.
pub fn star_way(side: u32, at: Vec2) -> Vec3 {
    let out = 1.0 - 2.0 * (side & 1) as f32;
    let way = match side / 2 {
        0 => Vec3::new(out, at.x, at.y),
        1 => Vec3::new(at.x, out, at.y),
        _ => Vec3::new(at.x, at.y, out),
    };
    way.normalize()
}

/// The star of the cell that `spot` is in, which is at the distance of `shell`.
///
/// Cells side by side start at other places along the hidden direction, so that there is no place where all have a gap.
pub fn star_near(spot: Vec4, shell: usize) -> Star {
    let Vec3 {
        x: distance,
        y: cells,
        z: largest,
    } = HIGHER_HOLE_STAR_SHELLS[shell];
    let (side, at) = star_side(spot.truncate());
    let cell = ((at + 1.0) * 0.5 * cells)
        .floor()
        .clamp(Vec2::ZERO, Vec2::splat(cells - 1.0));
    let column = hash(cell.x as u32 ^ hash(cell.y as u32 ^ hash(6 * shell as u32 + side + 1)));
    let start = unit(column) * HIGHER_HOLE_STAR_CELL;
    let level = ((spot.w + start) / HIGHER_HOLE_STAR_CELL).floor();
    let mut h = column ^ hash(level as i32 as u32 ^ 0x9e37_79b9);
    let mut next = || {
        h = hash(h);
        unit(h)
    };
    let inside = Vec2::new(next(), next()) * 0.8 + 0.1;
    let radius = largest * (0.5 + 0.5 * next());
    let edge = 1.5 * radius;
    let aside = edge + next() * (HIGHER_HOLE_STAR_CELL - 2.0 * edge);
    let brightness = 0.25 + 1.75 * next().powi(4);
    let temperature = 2500.0 + 9500.0 * next();
    let way = star_way(side, (cell + inside) * 2.0 / cells - 1.0);
    Star {
        place: (way * distance).extend(level * HIGHER_HOLE_STAR_CELL - start + aside),
        radius,
        brightness,
        temperature,
    }
}

/// How wide a pixel is taken to be where its light and that of the pixels beside it and under it are `right` and `down` apart.
pub fn star_blur(right: Vec4, down: Vec4) -> f32 {
    0.5 * (right.dot(right) + down.dot(down)).sqrt()
}

/// How brightly `star` shines on light that passes `off` from its middle, where a pixel is `blur` wide: most in the middle and nothing at the edge. What is smaller than a pixel is spread over it, along the hidden direction too, with as much light in all.
pub fn star_shine(star: &Star, off: f32, blur: f32) -> f32 {
    let size = star.radius * star.radius + blur * blur;
    let left = (1.0 - off * off / size).max(0.0);
    star.brightness * star.radius.powi(3) / (size * size.sqrt()) * left * left
}

/// The light of the stars met by light from `place` going `way`, which is at `spots` at each shell's distance ([`star_spot`]), pixels being `blurs` wide there; `lapse` is that where the eye is, which makes them bluer.
pub fn star_light(place: Vec4, way: Vec4, spots: &[Vec4; 3], blurs: &[f32; 3], lapse: f32) -> Vec3 {
    let mut total = Vec3::ZERO;
    for shell in 0..3 {
        if spots[shell] == Vec4::ZERO {
            continue;
        }
        let star = star_near(spots[shell], shell);
        let to = star.place - place;
        let off = (to - way * (to.dot(way) / way.dot(way))).length();
        total +=
            blackbody(star.temperature / lapse.max(0.01)) * star_shine(&star, off, blurs[shell]);
    }
    total
}

/// The colour of the slice `aside` from the hole's middle along the hidden direction.
pub fn slice_colour(aside: f32) -> Vec3 {
    let share = (aside / HIGHER_HOLE_SLICE_FAR).clamp(-1.0, 1.0);
    let side = if share > 0.0 {
        HIGHER_HOLE_SLICE_OVER
    } else {
        HIGHER_HOLE_SLICE_UNDER
    };
    HIGHER_HOLE_SLICE_MIDDLE.lerp(side, share.abs())
}

/// A number from nought to one that goes smoothly from place to place in four directions, by chance one way or the other about every whole number.
pub fn haze_noise(at: Vec4) -> f32 {
    let base = at.floor();
    let part = at - base;
    let part = part * part * (3.0 - 2.0 * part);
    let mut total = 0.0;
    for corner in 0..16_u32 {
        let up = Vec4::new(
            (corner & 1) as f32,
            (corner >> 1 & 1) as f32,
            (corner >> 2 & 1) as f32,
            (corner >> 3) as f32,
        );
        let cell = (base + up).as_ivec4().as_uvec4();
        let h = hash(cell.x ^ hash(cell.y ^ hash(cell.z ^ hash(cell.w ^ 0x51_7cc1))));
        let near = (1.0 - up) + (2.0 * up - 1.0) * part;
        total += unit(h) * near.x * near.y * near.z * near.w;
    }
    total
}

/// The haze's light from the direction `from` in the slice `slide`, when that of the pixels beside it and under it is from `right` and `down` of there. What is finer than a pixel is left out of its clouds.
pub fn haze(from: Vec3, right: Vec3, down: Vec3, slide: f32) -> Vec3 {
    let blur = star_blur(right.extend(0.0), down.extend(0.0));
    let (mut across, mut along) = (HIGHER_HOLE_HAZE_ACROSS, 1.0 / HIGHER_HOLE_HAZE_ALONG);
    let (mut thick, mut weight) = (0.0, 4.0 / 7.0);
    for octave in 0..3 {
        let kept = (1.5 - 2.0 * blur * across).clamp(0.0, 1.0);
        let at = (from * across).extend(slide * along);
        let noise = haze_noise(at + 17.3 * octave as f32);
        thick += weight * (0.5 + (noise - 0.5) * kept);
        across *= 2.0;
        along *= 1.5;
        weight *= 0.5;
    }
    let cloud = ((thick - 0.3) / 0.4).clamp(0.0, 1.0);
    let glow = 1.0 - HIGHER_HOLE_HAZE_CLOUD + HIGHER_HOLE_HAZE_CLOUD * cloud * cloud;
    slice_colour(slide) * (HIGHER_HOLE_HAZE_GLOW * glow)
}

#[cfg(test)]
#[path = "../../tst/render/higher_hole_sky_tests.rs"]
mod tests;
