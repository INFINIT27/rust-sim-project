//! Tests for [`crate::render::higher_hole_sky`], `#[path]`-included into it: that the stars are balls in four directions of space, and that our space meets others all over the sky as it moves.

use super::*;
use std::collections::HashSet;

/// Ways to look, spread evenly over the whole sky.
fn ways(count: usize) -> impl Iterator<Item = Vec3> {
    (0..count).map(move |i| {
        let up = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
        let (sine, cosine) = (i as f32 * 2.399_963_3).sin_cos();
        let out = (1.0 - up * up).sqrt();
        Vec3::new(out * cosine, up, out * sine)
    })
}

/// The stars near `way`, one of each shell, for an eye in the slice `slide` from the hole's middle where nothing bends light.
fn near(way: Vec3, slide: f32) -> [Star; 3] {
    let place = Vec3::ZERO.extend(slide);
    std::array::from_fn(|shell| {
        let distance = HIGHER_HOLE_STAR_SHELLS[shell].x;
        star_near(star_spot(place, way.extend(0.0), distance), shell)
    })
}

/// Whether the slice at `slide` cuts `star`.
fn cut(star: &Star, slide: f32) -> bool {
    (star.place.w - slide).abs() < star.radius
}

#[test]
fn light_going_straight_is_at_each_shell_where_it_gets_to() {
    let place = Vec4::new(30.0, -200.0, 90.0, 1.5);
    let way = Vec4::new(0.6, 0.0, 0.64, 0.48);
    let spot = star_spot(place, way, 900.0);
    assert!((spot.truncate().length() - 900.0).abs() < 1.0e-3);
    let to = spot - place;
    assert!((to.normalize() - way).length() < 1.0e-5);
    // Never there: it is past it already, or goes along the hidden direction alone.
    assert_eq!(star_spot(Vec4::X * 1000.0, Vec4::X, 900.0), Vec4::ZERO);
    assert_eq!(star_spot(Vec4::X * 1000.0, Vec4::Y, 900.0), Vec4::ZERO);
    assert_eq!(star_spot(place, Vec4::W, 900.0), Vec4::ZERO);
}

#[test]
fn every_way_goes_through_one_side_and_back() {
    let mut sides = HashSet::new();
    for way in ways(500) {
        let (side, at) = star_side(way);
        assert!(at.abs().max_element() <= 1.0);
        assert!(star_way(side, at).distance(way) < 1.0e-6);
        sides.insert(side);
    }
    assert_eq!(sides.len(), 6);
}

/// A star is found from wherever light meets it: it is in its cell whole.
#[test]
fn every_star_fits_its_cell() {
    for way in ways(3_000) {
        for (shell, star) in near(way, 0.7).into_iter().enumerate() {
            let out = star.place.truncate().normalize();
            let (a, b) = out.any_orthonormal_pair();
            for off in [a, -a, b, -b] {
                let spot = star.place + (off * star.radius).extend(0.0);
                assert_eq!(star_near(spot, shell), star);
            }
            for off in [1.0, -1.0] {
                let spot = star.place + Vec4::W * (off * star.radius);
                assert_eq!(star_near(spot, shell), star);
            }
        }
    }
}

/// What our space has of a star is what a slice has of a ball: as wide as Pythagoras says, and nothing past its edge.
#[test]
fn a_star_grows_and_shrinks_as_a_slice_of_a_ball() {
    for (shell, star) in near(Vec3::new(0.3, -0.5, 0.81).normalize(), 0.0)
        .into_iter()
        .enumerate()
    {
        let out = star.place.truncate();
        let side = out.normalize().any_orthonormal_vector();
        for share in [0.0_f32, 0.5, 0.9, 1.01, -0.5, -1.01] {
            let slide = star.place.w + share * star.radius;
            let lit = |off: f32| {
                let place = Vec3::ZERO.extend(slide);
                let way = (out + side * off).normalize().extend(0.0);
                let mut spots = [Vec4::ZERO; 3];
                spots[shell] = star_spot(place, way, HIGHER_HOLE_STAR_SHELLS[shell].x);
                star_light(place, way, &spots, &[0.0; 3], 1.0) != Vec3::ZERO
            };
            let wanted = (1.0 - share * share).max(0.0).sqrt() * star.radius;
            let wide = (0..1_200)
                .map(|i| i as f32 * 0.001)
                .take_while(|off| lit(*off))
                .last();
            match wide {
                Some(wide) => assert!((wide - wanted).abs() < 0.01, "{share}: {wide}, {wanted}"),
                None => assert_eq!(wanted, 0.0, "{share}"),
            }
        }
    }
}

/// All of our space moves: in every part of the sky there are stars wherever it is, and they are others when it has moved.
#[test]
fn the_whole_sky_changes_as_our_space_moves() {
    let places = [-3.0_f32, -1.5, 0.0, 1.5, 3.0];
    // The stars that each slice cuts, for each of 24 parts of the sky.
    let mut seen = vec![vec![HashSet::new(); 24]; places.len()];
    for way in ways(60_000) {
        let (side, at) = star_side(way);
        let part = 4 * side as usize + 2 * usize::from(at.x > 0.0) + usize::from(at.y > 0.0);
        for (i, slide) in places.into_iter().enumerate() {
            for star in near(way, slide) {
                if cut(&star, slide) {
                    seen[i][part].insert(star.place.to_array().map(f32::to_bits));
                }
            }
        }
    }
    let all: Vec<usize> = seen
        .iter()
        .map(|parts| parts.iter().map(HashSet::len).sum())
        .collect();
    println!("stars in the sky at each place: {all:?}");
    for (i, parts) in seen.iter().enumerate() {
        // As many wherever our space is: no slice is a gap, and none is crowded.
        assert!((all[i] as f32 / all[0] as f32 - 1.0).abs() < 0.1, "{all:?}");
        for (part, stars) in parts.iter().enumerate() {
            assert!(stars.len() > 200, "{i}, {part}: {}", stars.len());
            if i > 0 {
                let kept = stars.intersection(&seen[i - 1][part]).count();
                let share = kept as f32 / stars.len() as f32;
                assert!(share < 0.2, "{i}, {part}: {share} are still there");
            }
            if i > 1 {
                assert!(stars.is_disjoint(&seen[i - 2][part]));
            }
        }
    }
}

/// A star smaller than a pixel gives as much light in all as one that is not.
#[test]
fn a_star_spread_over_a_pixel_keeps_its_light() {
    let star = near(Vec3::X, 0.0)[0];
    let sum = |blur: f32| -> f32 {
        (0..40_000)
            .map(|i| (i as f32 + 0.5) * 0.0005)
            .map(|off| star_shine(&star, off, blur) * off * off * 0.0005)
            .sum()
    };
    let sharp = sum(0.0);
    assert!(sharp > 0.0);
    for blur in [0.3, 1.0, 5.0] {
        assert!((sum(blur) / sharp - 1.0).abs() < 1.0e-3, "{blur}");
    }
    assert_eq!(star_blur(Vec4::X * 2.0, Vec4::ZERO), 1.0);
}

/// The haze for an eye in the slice `slide`.
fn misty(way: Vec3, slide: f32) -> Vec3 {
    haze(way, Vec3::ZERO, Vec3::ZERO, slide)
}

/// The haze has no edge, so that no part of space looks marked off: there is some wherever one looks, and it is the same a hair's breadth aside.
#[test]
fn the_haze_is_all_over_and_has_no_edge() {
    for slide in [-3.0, -0.4, 2.0] {
        for way in ways(4_000) {
            let here = misty(way, slide);
            assert!(here.max_element() > 0.1 * HIGHER_HOLE_HAZE_GLOW);
            let beside = (way + way.any_orthonormal_vector() * 1.0e-3).normalize();
            let off = (misty(beside, slide) - here).abs().max_element();
            assert!(off < 0.03 * HIGHER_HOLE_HAZE_GLOW, "{off}");
            let later = (misty(way, slide + 1.0e-3) - here).abs().max_element();
            assert!(later < 0.01 * HIGHER_HOLE_HAZE_GLOW, "{later}");
        }
    }
}

/// Its clouds become others in every part of the sky as our space moves, and not in one.
#[test]
fn the_haze_changes_in_every_part_of_the_sky() {
    // How thick it is, whatever its colour.
    let thick = |way: Vec3, slide: f32| misty(way, slide).y / slice_colour(slide).y;
    for from in [-3.0_f32, -1.5, 0.0, 1.5] {
        // For each of 24 parts of the sky: how many ways, and how far what is seen there has changed.
        let mut parts = [(0.0_f32, 0.0_f32); 24];
        let (mut sum, mut squares, mut count) = (0.0, 0.0, 0.0);
        for way in ways(24_000) {
            let (side, at) = star_side(way);
            let part = 4 * side as usize + 2 * usize::from(at.x > 0.0) + usize::from(at.y > 0.0);
            let (a, b) = (thick(way, from), thick(way, from + 1.5));
            parts[part].0 += 1.0;
            parts[part].1 += (a - b).abs();
            sum += a;
            squares += a * a;
            count += 1.0;
        }
        let spread = (squares / count - (sum / count).powi(2)).sqrt();
        let changed = parts.map(|(count, apart)| apart / count / spread);
        let mean = changed.iter().sum::<f32>() / 24.0;
        println!("{from}: {mean:.2} of the clouds' spread, {changed:.2?}");
        assert!(mean > 0.6, "{from}: {mean}");
        assert!(
            changed.iter().all(|part| *part > 0.2),
            "{from}: {changed:?}"
        );
    }
}

/// The colour says which slice it is, as far as our space goes to each side.
#[test]
fn the_colour_says_which_slice_it_is() {
    use crate::projects::interstellar::constants::HIGHER_HOLE_SLIDE_RANGE;
    let far = HIGHER_HOLE_SLICE_FAR;
    assert_eq!(HIGHER_HOLE_SLIDE_RANGE, (f64::from(-far), f64::from(far)));
    for (aside, wanted) in [
        (0.0, HIGHER_HOLE_SLICE_MIDDLE),
        (far, HIGHER_HOLE_SLICE_OVER),
        (-2.0 * far, HIGHER_HOLE_SLICE_UNDER),
    ] {
        assert!(slice_colour(aside).distance(wanted) < 1.0e-6);
    }
    let warm = |colour: Vec3| (colour.x - colour.z) / (colour.x + colour.z);
    for i in -10..10 {
        let at = |i: i32| i as f32 * 0.1 * far;
        assert!(warm(slice_colour(at(i + 1))) > warm(slice_colour(at(i))));
        // And the haze has it, all over the sky.
        for way in ways(50) {
            let off = warm(misty(way, at(i))) - warm(slice_colour(at(i)));
            assert!(off.abs() < 1.0e-3, "{off}");
        }
    }
}

/// Where a pixel takes in many clouds it has their mean, and not one of them.
#[test]
fn haze_finer_than_a_pixel_is_even() {
    let wide = |way: Vec3| haze(way, Vec3::X * 2.0, Vec3::ZERO, 1.0);
    let all: Vec<Vec3> = ways(100).map(wide).collect();
    assert!(all.iter().all(|light| light.distance(all[0]) < 1.0e-7));
}
