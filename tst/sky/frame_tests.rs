use super::*;

/// Gaia DR3 documentation Eq. (4.62): `A'_G` to 16 decimals, rows, as printed (more digits than
/// an `f64` holds in some entries).
#[allow(clippy::excessive_precision)]
const PRINTED: [[f64; 3]; 3] = [
    [
        -0.0548755604162154,
        -0.8734370902348850,
        -0.4838350155487132,
    ],
    [0.4941094278755837, -0.4448296299600112, 0.7469822444972189],
    [-0.8676661490190047, -0.1980763734312015, 0.4559837761750669],
];

#[test]
fn the_galactic_rotation_matches_the_printed_matrix() {
    let a = galactic_from_icrs();
    for (row, printed) in PRINTED.iter().enumerate() {
        let got = a.row(row);
        for (column, value) in printed.iter().enumerate() {
            assert!(
                (got[column] - value).abs() < 1.0e-9,
                "row {row} column {column}: {} against {value}",
                got[column]
            );
        }
    }
}

#[test]
fn the_north_galactic_pole_goes_to_galactic_north() {
    let pole = equatorial(NORTH_GALACTIC_POLE_RA_DEG, NORTH_GALACTIC_POLE_DEC_DEG);
    let galactic = galactic_from_icrs() * pole;
    assert!((galactic - DVec3::Z).length() < 1.0e-12, "{galactic}");
}

#[test]
fn sagittarius_a_star_is_near_the_galactic_centre() {
    // Sgr A*: α = 17h45m40.0409s, δ = −29°00′28.118″, J2000 (Reid & Brunthaler 2004, ApJ 616,
    // 872, the note under Table 1). The galactic frame's zero is not Sgr A*, but within a few
    // arcminutes of it.
    let ra = (17.0 + 45.0 / 60.0 + 40.0409 / 3600.0) * 15.0;
    let dec = -(29.0 + 28.118 / 3600.0);
    let galactic = galactic_from_icrs() * equatorial(ra, dec);
    let off = galactic.angle_between(DVec3::X).to_degrees();
    assert!(off < 0.1, "{off}° from l = b = 0");
}

#[test]
fn ra_dec_inverts_equatorial() {
    for &(ra, dec) in &[(0.0, 0.0), (10.5, 45.0), (359.0, -80.0), (180.0, 12.25)] {
        let (r, d) = ra_dec(equatorial(ra, dec));
        assert!(
            (r - ra).abs() < 1.0e-9 && (d - dec).abs() < 1.0e-9,
            "{ra} {dec}: {r} {d}"
        );
    }
}

#[test]
fn a_proper_motion_moves_a_star_by_its_rate_times_the_years() {
    // 1000 mas/yr east at the equator, for 10 years: 10".
    let d = equatorial(30.0, 0.0);
    let moved = carried(d, 1000.0, 0.0, 1990.0, 2000.0);
    let (ra, dec) = ra_dec(moved);
    assert!((ra - 30.0 - 10.0 / 3600.0).abs() < 1.0e-9, "{ra}");
    assert!(dec.abs() < 1.0e-12, "{dec}");
    // North at δ = 60°: the declination grows by the same 10".
    let moved = carried(equatorial(30.0, 60.0), 0.0, 1000.0, 1990.0, 2000.0);
    let (_, dec) = ra_dec(moved);
    assert!((dec - 60.0 - 10.0 / 3600.0).abs() < 1.0e-8, "{dec}");
}
