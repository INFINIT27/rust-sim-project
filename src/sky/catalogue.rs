//! The stars drawn as points: Hipparcos for the bright ones, Tycho-2 for the rest, read from
//! HEASARC's tables, merged the way NASA's star maps merged them, coloured by their B − V.
//!
//! - **Hipparcos** (ESA 1997, *The Hipparcos and Tycho Catalogues*, ESA SP-1200), HEASARC table
//!   `hipparcos`: 118,218 stars with Johnson `vmag` and `bv_color`, and `ra`/`dec` in the ICRS at
//!   epoch J1991.25 with proper motions `pm_ra` (μ_α*) and `pm_dec`, milliarcseconds a year.
//! - **Tycho-2** (Høg et al. 2000, A&A 355, L27), HEASARC table `tycho2`: 2,539,913 stars with ICRS
//!   J2000 `mean_ra`/`mean_dec` (blank for a few, which have only `observed_ra`/`observed_dec`),
//!   Tycho `bt_mag` and `vt_mag`, and `hip_number` where the star is also a Hipparcos one. HEASARC's
//!   notes, citing ESA SP-1200 Vol. 1 §1.3: "Approximate Johnson photometric magnitudes may be
//!   obtained as follows: V = VT - 0.090*(BT-VT), B-V = 0.850*(BT-VT)".
//! - **The merge** is NASA's (SVS "Deep Star Maps 2020", visualization 4851): "Hipparcos-2 provided
//!   the data for stars brighter than magnitude 8.0", and Tycho-2 "for stars with visual magnitudes
//!   between 8.0 and 11.5". NASA's Milky Way map leaves these same stars out, so the points and the
//!   map do not count a star twice. A Tycho-2 entry of a Hipparcos star already drawn is dropped.
//! - **Colour**: B − V to temperature by Ballesteros 2012, "New insights into black bodies", EPL
//!   97, 34008 (arXiv:1201.1809), Eq. (14), the function NASA's maps were coloured with too.
//!
//! Both tables come as HEASARC `.tdat` text: a header whose `line[1] = …` names the fields in
//! order, then `<DATA>`, then one star a line, fields separated by `|`.

use std::collections::HashSet;
use std::io::BufRead;

use bevy::math::DVec3;

use crate::projects::interstellar::random::Rng;
use crate::render::kerr_ray::blackbody;
use crate::sky::constants::{
    B_MINUS_V_RANGE, COLOURLESS_TEMPERATURE_K, FAINTEST_V, HIPPARCOS_EPOCH_YR, HIPPARCOS_LIMIT_V,
    LUMINANCE, SHUFFLE_ANYWHERE_V, SKY_EPOCH_YR,
};
use crate::sky::frame::{carried, equatorial};

/// A star to draw: where it is, how bright, and what colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CatalogueStar {
    /// Unit vector, ICRS axes, at J2000.
    pub direction: DVec3,
    /// Johnson V magnitude.
    pub v: f64,
    /// Johnson B − V, if the catalogue has it.
    pub b_minus_v: Option<f64>,
    /// The Hipparcos number, if it is a Hipparcos star.
    pub hip: Option<u32>,
}

impl CatalogueStar {
    /// The star's colour temperature, kelvin: [`temperature_from_b_minus_v`], or
    /// [`COLOURLESS_TEMPERATURE_K`] without a colour.
    pub fn temperature_k(&self) -> f64 {
        self.b_minus_v
            .map_or(COLOURLESS_TEMPERATURE_K, temperature_from_b_minus_v)
    }
}

/// The effective temperature of a star of colour `b_minus_v`, kelvin: Ballesteros 2012, Eq. (14),
/// `T = 4600 (1/(0.92 (B−V) + 1.7) + 1/(0.92 (B−V) + 0.62))`, with B − V clamped to
/// [`B_MINUS_V_RANGE`].
pub fn temperature_from_b_minus_v(b_minus_v: f64) -> f64 {
    let bv = b_minus_v.clamp(B_MINUS_V_RANGE.0, B_MINUS_V_RANGE.1);
    4600.0 * (1.0 / (0.92 * bv + 1.7) + 1.0 / (0.92 * bv + 0.62))
}

/// The colour of a star at `temperature_k`, linear RGB with a luminance ([`LUMINANCE`]) of `1`:
/// the renderer's [`blackbody`] colour, rescaled so that a star's V light, put into this colour,
/// keeps its brightness whatever its hue.
pub fn star_colour(temperature_k: f32) -> [f32; 3] {
    let c = blackbody(temperature_k);
    let y = LUMINANCE[0] * c.x + LUMINANCE[1] * c.y + LUMINANCE[2] * c.z;
    (c / y.max(1.0e-6)).to_array()
}

/// Johnson V and B − V from Tycho `bt` and `vt` (HEASARC's notes on Tycho-2, from ESA SP-1200
/// Vol. 1 §1.3): `V = VT − 0.090 (BT − VT)`, `B − V = 0.850 (BT − VT)`. With only one of the two,
/// that magnitude stands for V and the colour is unknown; with neither, `None`.
pub fn johnson_from_tycho(bt: Option<f64>, vt: Option<f64>) -> Option<(f64, Option<f64>)> {
    match (bt, vt) {
        (Some(bt), Some(vt)) => Some((vt - 0.090 * (bt - vt), Some(0.850 * (bt - vt)))),
        (None, Some(vt)) => Some((vt, None)),
        (Some(bt), None) => Some((bt, None)),
        (None, None) => None,
    }
}

/// A `.tdat` file's field names, in order, from its `line[1] = …` header line.
#[derive(Clone, Debug)]
pub struct TdatFields(Vec<String>);

impl TdatFields {
    /// The position of field `name`, or an error naming it.
    pub fn index(&self, name: &str) -> Result<usize, String> {
        self.0
            .iter()
            .position(|field| field == name)
            .ok_or_else(|| format!("the table has no field `{name}`"))
    }
}

/// Read a HEASARC `.tdat` table: the field names from the header, then `row` for every data line
/// with its fields split on `|`. Stops at `<END>` or the end of the file.
pub fn read_tdat(
    reader: impl BufRead,
    mut row: impl FnMut(&TdatFields, &[&str]) -> Result<(), String>,
) -> Result<TdatFields, String> {
    let mut fields: Option<TdatFields> = None;
    let mut in_data = false;
    for line in reader.lines() {
        let line = line.map_err(|error| format!("reading the table: {error}"))?;
        if !in_data {
            if let Some(names) = line.strip_prefix("line[1] = ") {
                fields = Some(TdatFields(
                    names.split_whitespace().map(str::to_owned).collect(),
                ));
            } else if line.trim() == "<DATA>" {
                in_data = true;
            }
            continue;
        }
        if line.trim() == "<END>" {
            break;
        }
        if line.trim().is_empty() {
            continue;
        }
        let fields = fields
            .as_ref()
            .ok_or("the table's data starts before its `line[1]` field list")?;
        let values: Vec<&str> = line.split('|').collect();
        row(fields, &values)?;
    }
    fields.ok_or_else(|| "the table has no `line[1]` field list".to_owned())
}

/// Field `index` of `values` as a number, `None` if it is blank.
fn number(values: &[&str], index: usize) -> Result<Option<f64>, String> {
    let text = values.get(index).map_or("", |value| value.trim());
    if text.is_empty() {
        return Ok(None);
    }
    text.parse()
        .map(Some)
        .map_err(|_| format!("`{text}` is not a number"))
}

/// The stars of HEASARC's `hipparcos` table with a V magnitude, carried from J1991.25 to J2000 by
/// their proper motions ([`carried`]).
pub fn read_hipparcos(reader: impl BufRead) -> Result<Vec<CatalogueStar>, String> {
    let mut stars = Vec::new();
    let mut columns: Option<[usize; 7]> = None;
    read_tdat(reader, |fields, values| {
        let [hip, ra, dec, v, bv, pm_ra, pm_dec] = match columns {
            Some(columns) => columns,
            None => {
                let found = [
                    fields.index("hip_number")?,
                    fields.index("ra")?,
                    fields.index("dec")?,
                    fields.index("vmag")?,
                    fields.index("bv_color")?,
                    fields.index("pm_ra")?,
                    fields.index("pm_dec")?,
                ];
                columns = Some(found);
                found
            }
        };
        let (Some(ra), Some(dec), Some(v)) = (
            number(values, ra)?,
            number(values, dec)?,
            number(values, v)?,
        ) else {
            return Ok(());
        };
        let direction = carried(
            equatorial(ra, dec),
            number(values, pm_ra)?.unwrap_or(0.0),
            number(values, pm_dec)?.unwrap_or(0.0),
            HIPPARCOS_EPOCH_YR,
            SKY_EPOCH_YR,
        );
        stars.push(CatalogueStar {
            direction,
            v,
            b_minus_v: number(values, bv)?,
            hip: number(values, hip)?.map(|hip| hip as u32),
        });
        Ok(())
    })?;
    Ok(stars)
}

/// The stars of HEASARC's `tycho2` table with a magnitude no fainter than [`FAINTEST_V`]
/// ([`johnson_from_tycho`]), at their J2000 mean positions (the observed ones where there is no
/// mean).
pub fn read_tycho2(reader: impl BufRead) -> Result<Vec<CatalogueStar>, String> {
    let mut stars = Vec::new();
    let mut columns: Option<[usize; 7]> = None;
    read_tdat(reader, |fields, values| {
        let [ra, dec, observed_ra, observed_dec, bt, vt, hip] = match columns {
            Some(columns) => columns,
            None => {
                let found = [
                    fields.index("mean_ra")?,
                    fields.index("mean_dec")?,
                    fields.index("observed_ra")?,
                    fields.index("observed_dec")?,
                    fields.index("bt_mag")?,
                    fields.index("vt_mag")?,
                    fields.index("hip_number")?,
                ];
                columns = Some(found);
                found
            }
        };
        let Some((v, b_minus_v)) = johnson_from_tycho(number(values, bt)?, number(values, vt)?)
        else {
            return Ok(());
        };
        if v > FAINTEST_V {
            return Ok(());
        }
        let position = match (number(values, ra)?, number(values, dec)?) {
            (Some(ra), Some(dec)) => Some((ra, dec)),
            _ => match (number(values, observed_ra)?, number(values, observed_dec)?) {
                (Some(ra), Some(dec)) => Some((ra, dec)),
                _ => None,
            },
        };
        let Some((ra, dec)) = position else {
            return Ok(());
        };
        stars.push(CatalogueStar {
            direction: equatorial(ra, dec),
            v,
            b_minus_v,
            hip: number(values, hip)?.map(|hip| hip as u32),
        });
        Ok(())
    })?;
    Ok(stars)
}

/// NASA's merge: the Hipparcos stars brighter than [`HIPPARCOS_LIMIT_V`], then the Tycho-2 stars
/// from that limit to [`FAINTEST_V`] that are not one of those Hipparcos stars.
pub fn merge(hipparcos: &[CatalogueStar], tycho2: &[CatalogueStar]) -> Vec<CatalogueStar> {
    let bright: Vec<CatalogueStar> = hipparcos
        .iter()
        .filter(|star| star.v < HIPPARCOS_LIMIT_V)
        .copied()
        .collect();
    let drawn: HashSet<u32> = bright.iter().filter_map(|star| star.hip).collect();
    let faint = tycho2.iter().filter(|star| {
        star.v >= HIPPARCOS_LIMIT_V
            && star.v <= FAINTEST_V
            && star.hip.is_none_or(|hip| !drawn.contains(&hip))
    });
    bright.iter().copied().chain(faint.copied()).collect()
}

/// How far [`shuffled`] moves a star of magnitude `v`, at most, radians: anywhere for stars
/// brighter than [`SHUFFLE_ANYWHERE_V`] (`π`), then a tenth as far for every 2.5 magnitudes
/// fainter, so a star at [`FAINTEST_V`] moves a degree or so and the faint stars keep the Milky
/// Way's crowding.
pub fn shuffle_reach_rad(v: f64) -> f64 {
    std::f64::consts::PI * 10f64.powf(-0.4 * (v - SHUFFLE_ANYWHERE_V).max(0.0))
}

/// Another sky from the same stars, for the far side of the wormhole: every star moved by a random
/// angle up to [`shuffle_reach_rad`] in a random direction, as NASA made its "Elsewhere Starfield"
/// (SVS visualization 4856: "the stars of the Tycho 2 catalog have been randomly moved around so
/// that no recognizable constellation figures remain", "with brighter stars moving farther than
/// dim ones"). The brightness and colour of each star are kept. The same `seed` gives the same
/// sky.
pub fn shuffled(stars: &[CatalogueStar], seed: u64) -> Vec<CatalogueStar> {
    let mut rng = Rng::new(seed);
    let mut unit = move || rng.next_u64() as f64 / (u64::MAX as f64 + 1.0);
    stars
        .iter()
        .map(|star| {
            let reach = shuffle_reach_rad(star.v);
            // A uniform point in the cap of radius `reach` round the star: the cosine of the angle
            // is uniform between cos(reach) and 1, the turn round the star uniform.
            let cos_angle = 1.0 - unit() * (1.0 - reach.cos());
            let turn = std::f64::consts::TAU * unit();
            let d = star.direction;
            let helper = if d.x.abs() < 0.9 { DVec3::X } else { DVec3::Y };
            let east = d.cross(helper).normalize();
            let north = d.cross(east);
            let sin_angle = (1.0 - cos_angle * cos_angle).max(0.0).sqrt();
            let direction =
                (d * cos_angle + (east * turn.cos() + north * turn.sin()) * sin_angle).normalize();
            CatalogueStar { direction, ..*star }
        })
        .collect()
}

#[cfg(test)]
#[path = "../../tst/sky/catalogue_tests.rs"]
mod tests;
