use super::*;
use crate::sky::frame::ra_dec;

/// A cut-down `.tdat` in HEASARC's layout: a header naming the fields on `line[1]`, then rows.
fn tdat(fields: &str, rows: &[&str]) -> String {
    let mut text = String::from("<HEADER>\n# a comment\ntable_name = test\n");
    text.push_str(&format!("line[1] = {fields}\n#\n<DATA>\n"));
    for row in rows {
        text.push_str(row);
        text.push('\n');
    }
    text.push_str("<END>\n");
    text
}

#[test]
fn ballesteros_eq_14_by_hand() {
    // B − V = 0.65: 0.92 × 0.65 = 0.598; 1/2.298 + 1/1.218 = 0.435161 + 0.821018 = 1.256179;
    // × 4600 = 5778.4 K.
    let t = temperature_from_b_minus_v(0.65);
    assert!((t - 5778.4).abs() < 0.1, "{t}");
    // Bluer is hotter.
    assert!(temperature_from_b_minus_v(-0.3) > temperature_from_b_minus_v(0.0));
    assert!(temperature_from_b_minus_v(0.0) > temperature_from_b_minus_v(1.5));
}

#[test]
fn a_colour_outside_the_range_is_clamped() {
    assert_eq!(
        temperature_from_b_minus_v(-5.0),
        temperature_from_b_minus_v(B_MINUS_V_RANGE.0)
    );
    assert_eq!(
        temperature_from_b_minus_v(9.0),
        temperature_from_b_minus_v(B_MINUS_V_RANGE.1)
    );
}

#[test]
fn tycho_magnitudes_become_johnson_ones() {
    let (v, bv) = johnson_from_tycho(Some(10.488), Some(8.670)).unwrap();
    assert!((v - (8.670 - 0.090 * (10.488 - 8.670))).abs() < 1.0e-12);
    assert!((bv.unwrap() - 0.850 * (10.488 - 8.670)).abs() < 1.0e-12);
    assert_eq!(johnson_from_tycho(None, Some(9.0)), Some((9.0, None)));
    assert_eq!(johnson_from_tycho(Some(9.5), None), Some((9.5, None)));
    assert_eq!(johnson_from_tycho(None, None), None);
}

#[test]
fn the_hipparcos_table_is_read_by_field_name() {
    // The first row is HIP 48752 from HEASARC's table, cut to these fields; the others are made
    // up. The fields are reordered: the reader finds each by its name, not its place.
    let text = tdat(
        "name vmag ra dec hip_number pm_dec pm_ra bv_color",
        &[
            "HIP 48752|7.84|149.16726051|-89.78245385|48752|10.54|-14.75|0.097|",
            "HIP 1|9.10|0.00091185|1.08901332|1|-5.77|-4.58|0.482|",
            "HIP 2|||1.0|2|0|0|0.5|",
        ],
    );
    let stars = read_hipparcos(text.as_bytes()).unwrap();
    assert_eq!(stars.len(), 2, "the row with no position or V is left out");
    assert_eq!(stars[0].hip, Some(48752));
    assert_eq!(stars[0].v, 7.84);
    assert_eq!(stars[0].b_minus_v, Some(0.097));
    let (ra, dec) = ra_dec(stars[1].direction);
    // Carried 8.75 years by μ_α* = −4.58 and μ_δ = −5.77 mas/yr: about 0.04" and 0.05".
    assert!((ra - 0.00091185).abs() < 1.0e-4 && (dec - 1.08901332).abs() < 1.0e-4);
}

#[test]
fn the_tycho_table_keeps_stars_to_the_faint_limit() {
    let text = tdat(
        "name mean_ra mean_dec bt_mag vt_mag hip_number observed_ra observed_dec",
        &[
            "TYC 1-13-1|1.12558209|2.26739400|10.488|8.670||1.12551889|2.26739556|",
            "TYC 1-8-1|2.31750494|2.23184345|12.146|12.146||2.3175|2.2318|",
            "TYC 9-9-9|||9.0|9.0|42|5.0|6.0|",
        ],
    );
    let stars = read_tycho2(text.as_bytes()).unwrap();
    assert_eq!(stars.len(), 2, "the 12th-magnitude star is past the limit");
    let (ra, dec) = ra_dec(stars[1].direction);
    assert!(
        (ra - 5.0).abs() < 1.0e-9 && (dec - 6.0).abs() < 1.0e-9,
        "no mean: observed"
    );
    assert_eq!(stars[1].hip, Some(42));
}

fn star(v: f64, hip: Option<u32>) -> CatalogueStar {
    CatalogueStar {
        direction: DVec3::X,
        v,
        b_minus_v: None,
        hip,
    }
}

#[test]
fn the_merge_splits_at_eighth_magnitude_and_drops_doubles() {
    let hipparcos = [star(1.0, Some(1)), star(7.9, Some(2)), star(9.0, Some(3))];
    let tycho2 = [
        star(7.95, Some(2)), // Hipparcos 2 again, already drawn.
        star(8.05, Some(3)), // Hipparcos 3 is fainter than 8: Tycho-2's entry is the one drawn.
        star(7.0, None),     // Brighter than 8: Hipparcos's range, not Tycho-2's.
        star(10.0, None),
        star(11.6, None), // Past the limit.
    ];
    let merged = merge(&hipparcos, &tycho2);
    let magnitudes: Vec<f64> = merged.iter().map(|s| s.v).collect();
    assert_eq!(magnitudes, vec![1.0, 7.9, 8.05, 10.0]);
}

#[test]
fn the_shuffle_moves_bright_stars_far_and_faint_ones_little() {
    let stars: Vec<CatalogueStar> = (0..2000)
        .map(|i| CatalogueStar {
            direction: crate::sky::frame::equatorial(i as f64 * 0.18, 0.0),
            v: if i % 2 == 0 { 2.0 } else { FAINTEST_V },
            b_minus_v: Some(0.5),
            hip: None,
        })
        .collect();
    let moved = shuffled(&stars, 7);
    let mut bright_far = 0;
    for (before, after) in stars.iter().zip(&moved) {
        let angle = before.direction.angle_between(after.direction);
        assert!(angle <= shuffle_reach_rad(before.v) + 1.0e-9);
        assert!((after.direction.length() - 1.0).abs() < 1.0e-12);
        assert_eq!((before.v, before.b_minus_v), (after.v, after.b_minus_v));
        if before.v < SHUFFLE_ANYWHERE_V && angle > 0.5 {
            bright_far += 1;
        }
    }
    assert!(
        bright_far > 800,
        "most bright stars move far: {bright_far} of 1000"
    );
    assert!(shuffle_reach_rad(FAINTEST_V).to_degrees() < 2.0);
    assert_eq!(shuffled(&stars, 7), moved, "the same seed, the same sky");
}
