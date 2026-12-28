//! The sky's constants: the published values its frames and catalogues are defined by, the
//! sources it downloads, the shape of its files, and the dials of the preprocessing.

use crate::sky::fetch::Detail;

// ---------------------------------------------------------------------------------------------
// The galactic frame and the epochs
// ---------------------------------------------------------------------------------------------

/// The north galactic pole's right ascension, degrees (ICRS).
///
/// **Why this value.** Gaia DR3 documentation §4.1.7 ("Galactic coordinates", Butkevich &
/// Lindegren), adopting ESA 1997 (*The Hipparcos and Tycho Catalogues*, ESA SP-1200) Vol. 1
/// §1.5.3: `(α_G, δ_G) = (192.85948°, +27.12825°)`, angles the page says "should be treated as
/// exact".
///
/// **Used by.** [`crate::sky::frame::galactic_from_icrs`].
///
/// **If you change it.** The Milky Way and the stars no longer line up with the galactic axes
/// the sky is turned by; `frame_tests` fails against the printed matrix.
pub const NORTH_GALACTIC_POLE_RA_DEG: f64 = 192.85948;

/// The north galactic pole's declination, degrees (ICRS).
///
/// **Why this value.** As [`NORTH_GALACTIC_POLE_RA_DEG`].
///
/// **Used by.** [`crate::sky::frame::galactic_from_icrs`].
///
/// **If you change it.** As [`NORTH_GALACTIC_POLE_RA_DEG`].
pub const NORTH_GALACTIC_POLE_DEC_DEG: f64 = 27.12825;

/// The galactic longitude where the galactic plane first crosses the equator, `l_Ω`, degrees.
///
/// **Why this value.** As [`NORTH_GALACTIC_POLE_RA_DEG`]: `l_Ω = 32.93192°`.
///
/// **Used by.** [`crate::sky::frame::galactic_from_icrs`].
///
/// **If you change it.** As [`NORTH_GALACTIC_POLE_RA_DEG`].
pub const GALACTIC_NODE_LONGITUDE_DEG: f64 = 32.93192;

/// The epoch of the Hipparcos positions, Julian years.
///
/// **Why this value.** HEASARC's `hipparcos` table: "RA in degrees (ICRS, Epoch-J1991.25)", the
/// Hipparcos Catalogue's epoch (ESA SP-1200).
///
/// **Used by.** [`crate::sky::catalogue::read_hipparcos`], carrying each star to
/// [`SKY_EPOCH_YR`].
///
/// **If you change it.** Fast stars land up to a minute of arc from their place, under a pixel
/// at any detail level; wrong, but invisible.
pub const HIPPARCOS_EPOCH_YR: f64 = 1991.25;

/// The epoch the sky is drawn at, Julian years.
///
/// **Why this value.** Tycho-2's mean positions are at J2000.0 (HEASARC: "Epoch of the Tycho-2
/// catalog J2000.0"), and NASA's maps are ICRF/J2000; the Hipparcos stars are carried to it.
///
/// **Used by.** [`crate::sky::catalogue::read_hipparcos`].
///
/// **If you change it.** The Hipparcos stars drift from the Tycho-2 stars and the map, by their
/// proper motion times the difference.
pub const SKY_EPOCH_YR: f64 = 2000.0;

// ---------------------------------------------------------------------------------------------
// The catalogue stars
// ---------------------------------------------------------------------------------------------

/// The faintest star drawn as a point, Johnson V.
///
/// **Why this value.** NASA's Milky Way map leaves out the Tycho-2 stars it drew "with visual
/// magnitudes between 8.0 and 11.5" (SVS 4851), so the points must reach 11.5 for every star to
/// be drawn once; Tycho-2 is "complete to 90 per cent" at V ≈ 11.5 (HEASARC).
///
/// **Used by.** [`crate::sky::catalogue::read_tycho2`], [`crate::sky::catalogue::merge`],
/// [`crate::sky::catalogue::shuffle_reach_rad`].
///
/// **If you change it.** Lower, and the stars between it and 11.5 are in neither the points nor
/// the map: the sky thins. Higher adds nothing (Tycho-2 ends near 12) and doubles stars the map
/// already holds.
pub const FAINTEST_V: f64 = 11.5;

/// Where the Hipparcos stars end and the Tycho-2 ones begin, Johnson V.
///
/// **Why this value.** NASA's split (SVS 4851): "Hipparcos-2 provided the data for stars brighter
/// than magnitude 8.0", Tycho-2 the rest. Hipparcos's photometry is ground-based Johnson for most
/// bright stars; Tycho's has to be converted.
///
/// **Used by.** [`crate::sky::catalogue::merge`].
///
/// **If you change it.** Fainter, and more stars come from Hipparcos (only 118,218 in all, so
/// fainter than about 9 it is incomplete); brighter, and more come through the Tycho conversion.
pub const HIPPARCOS_LIMIT_V: f64 = 8.0;

/// The temperature given a star with no B − V, kelvin.
///
/// **Why this value.** NASA's maps set stars without colours "to white"; 6500 K is the white of
/// the sRGB primaries the renderer works in (CIE D65, IEC 61966-2-1).
///
/// **Used by.** [`crate::sky::catalogue::CatalogueStar::temperature_k`].
///
/// **If you change it.** The colourless stars (a few percent, mostly faint Tycho-2 ones with one
/// magnitude) turn that colour.
pub const COLOURLESS_TEMPERATURE_K: f64 = 6500.0;

/// The B − V range a colour is clamped to before Ballesteros's formula, magnitudes.
///
/// **Why this value.** The bluest stars are near −0.4 and the reddest giants near +2; Ballesteros
/// 2012 (EPL 97, 34008) states no range for its Eq. (14), and catalogue errors can put a colour
/// past either end, where the formula's poles (B − V = −0.67 and −1.85) lie beyond.
///
/// **Used by.** [`crate::sky::catalogue::temperature_from_b_minus_v`].
///
/// **If you change it.** Wider lets a bad colour give an absurd temperature; narrower greys the
/// bluest and reddest stars.
pub const B_MINUS_V_RANGE: (f64, f64) = (-0.4, 2.0);

/// The brightest magnitude at which the far side's shuffle moves a star anywhere on the sky.
///
/// **Why this value.** About the naked eye's limit: every star a viewer could join into a
/// constellation is scattered, as NASA's "Elsewhere Starfield" (SVS 4856) intends ("no
/// recognizable constellation figures remain"). An artistic choice, not a measurement.
///
/// **Used by.** [`crate::sky::catalogue::shuffle_reach_rad`].
///
/// **If you change it.** Fainter scatters the telescopic stars too, so they no longer follow the
/// Milky Way's crowding; brighter leaves some constellations recognisable.
pub const SHUFFLE_ANYWHERE_V: f64 = 6.0;

/// The seed of the far side's shuffle.
///
/// **Why this value.** Any fixed number makes every run's far sky the same; this one is NASA's
/// visualization number for the "Elsewhere Starfield".
///
/// **Used by.** [`crate::sky::fetch::fetch`].
///
/// **If you change it.** Another far sky, equally random.
pub const ELSEWHERE_SEED: u64 = 4856;

/// Rec. 709 luminance of linear RGB: the weights of red, green and blue, dimensionless.
///
/// **Why this value.** ITU-R BT.709-6 item 3.2, `Y = 0.2126 R + 0.7152 G + 0.0722 B`, for the
/// sRGB primaries the renderer works in. A star's V light is put into its colour as luminance.
///
/// **Used by.** [`crate::sky::catalogue::star_colour`], [`crate::sky::fetch::calibrate`].
///
/// **If you change it.** Star colours keep their hue but change brightness against the map.
pub const LUMINANCE: [f32; 3] = [0.2126, 0.7152, 0.0722];

// ---------------------------------------------------------------------------------------------
// The files
// ---------------------------------------------------------------------------------------------

/// The directory under `assets/` the sky's files are in.
///
/// **Why this value.** Next to `assets/shaders/`; git-ignored (`.gitignore`), since its files are
/// hundreds of MB, made by `fetch-sky`.
///
/// **Used by.** [`crate::sky::fetch::sky_dir`], the renderer's loader.
///
/// **If you change it.** Change `.gitignore` with it, or hundreds of MB get committed.
pub const SKY_DIR_NAME: &str = "sky";

/// The near side's stars.
///
/// **Why this value.** A plain name; the format is [`crate::sky::files::StarFile`].
///
/// **Used by.** [`crate::sky::fetch::fetch`], the renderer's loader.
///
/// **If you change it.** Old files are no longer found until `fetch-sky` runs again.
pub const STARS_FILE: &str = "stars.bin";

/// The shuffled stars of the wormhole's far side.
///
/// **Why this value.** As [`STARS_FILE`].
///
/// **Used by.** As [`STARS_FILE`].
///
/// **If you change it.** As [`STARS_FILE`].
pub const STARS_ELSEWHERE_FILE: &str = "stars_elsewhere.bin";

/// The stars' glow: two cube maps, near side then far side.
///
/// **Why this value.** As [`STARS_FILE`]; the format is [`crate::sky::files::CubeFile`].
///
/// **Used by.** As [`STARS_FILE`].
///
/// **If you change it.** As [`STARS_FILE`].
pub const STARGLOW_FILE: &str = "starglow.cube";

/// The faces of a cube map.
///
/// **Why this value.** A cube has six; the GPU's cube textures are six layers, `+x, −x, +y, −y,
/// +z, −z` (see [`crate::sky::cube`]).
///
/// **Used by.** [`crate::sky::cube`], [`crate::sky::files`], [`crate::sky::fetch`].
///
/// **If you change it.** Not a dial: anything else is not a cube map.
pub const FACES: usize = 6;

/// The current sky file version.
///
/// **Why this value.** The first.
///
/// **Used by.** [`crate::sky::files`]'s readers and writers.
///
/// **If you change it.** Raise it whenever a file's layout or meaning changes: an older file is
/// then refused with a message to run `fetch-sky` again, rather than misread.
pub const SKY_FILE_VERSION: u32 = 1;

/// The offset added to V before it is packed into a star's 16 bits, magnitudes.
///
/// **Why this value.** Sirius, the brightest star, is V = −1.46 (Hipparcos); from −2 up, 16 bits
/// of [`STAR_V_STEPS`] reach V = 14.
///
/// **Used by.** [`crate::sky::files::GpuStar`], and the shader that unpacks it (mirrored).
///
/// **If you change it.** Change the shader's copy with it, and [`SKY_FILE_VERSION`].
pub const STAR_V_OFFSET: f32 = 2.0;

/// The steps a magnitude is cut into in a packed star, per magnitude.
///
/// **Why this value.** 1/4096 of a magnitude is a 0.02 % change of light, far below what shows,
/// and 16 bits then span 16 magnitudes.
///
/// **Used by.** As [`STAR_V_OFFSET`].
///
/// **If you change it.** As [`STAR_V_OFFSET`]; coarser steps band the stars' brightness.
pub const STAR_V_STEPS: f32 = 4096.0;

/// The kelvin one step of a packed star's temperature stands for.
///
/// **Why this value.** 10 K is far finer than a catalogue colour's error, and 16 bits reach
/// 655,000 K.
///
/// **Used by.** As [`STAR_V_OFFSET`].
///
/// **If you change it.** As [`STAR_V_OFFSET`].
pub const STAR_TEMPERATURE_STEP_K: f32 = 10.0;

// ---------------------------------------------------------------------------------------------
// Preprocessing
// ---------------------------------------------------------------------------------------------

/// Cells along a cube face's edge that the stars are sorted into.
///
/// **Why this value.** A cell is then 90°/256 = 0.35° across, holding about 7 stars on average
/// (2.5 million over `6 · 256²` cells) and about 18 in the Milky Way's plane (Tycho-2's 150 a
/// square degree, HEASARC). A pixel's stars are looked for in the cells round it, so the cell must
/// be wider than the pixel's reach; at 1080p and a 70° field a pixel is 0.036°, and the points
/// hand over to the glow only where the lens shrinks the sky about twice.
///
/// **Used by.** [`crate::sky::fetch::fetch`], and the shader's lookup (read from the file).
///
/// **If you change it.** More cells: fewer stars tried a pixel, but the hand-over to the glow
/// comes at a smaller shrinking. Fewer: the opposite, and every pixel loops over more stars.
pub const STAR_CELLS_PER_FACE_EDGE: u32 = 256;

/// The stars' glow cube maps' face, texels.
///
/// **Why this value.** 90°/512 = 0.18° a texel at the face's centre: about the reach at which the
/// points hand over to it ([`STAR_CELLS_PER_FACE_EDGE`]), so the glow is sampled no finer than it
/// is drawn. Two cube maps with mips are 17 MB.
///
/// **Used by.** [`crate::sky::fetch::fetch`].
///
/// **If you change it.** Coarser and the hand-over blurs; finer costs memory for detail the
/// points already draw.
pub const STARGLOW_FACE_TEXELS: u32 = 512;

/// Samples along each side of a cube texel when the Milky Way map is resampled.
///
/// **Why this value.** A cube texel at a face's centre is as wide as the map's pixel, and smaller
/// towards its corners and the map's poles: four samples a texel follow the map without aliasing.
///
/// **Used by.** [`crate::sky::fetch::fetch`].
///
/// **If you change it.** More is slower to make (the 16k map is 100 million texels) and no
/// sharper; 1 aliases the map's faint stars.
pub const MILKYWAY_SUPERSAMPLE: usize = 2;

/// Patches along a cube face's edge that the calibration cuts the sky into.
///
/// **Why this value.** 90°/32 = 2.8° a patch: 32 pixels of the 4k map, so a star's light spilling
/// over a patch's edge (a few pixels) is a few percent of the patches it touches; about 280 stars
/// to V 11.5 a patch (36 a square degree on average), 6,144 patches.
///
/// **Used by.** [`crate::sky::fetch::calibrate`].
///
/// **If you change it.** Smaller patches are noisier (edge spill, fewer stars); larger ones are
/// fewer, and more of them fall near a bright star and are left out.
pub const CALIBRATION_PATCHES_PER_FACE_EDGE: usize = 32;

/// Stars brighter than this are kept clear of the calibration's patches, Johnson V.
///
/// **Why this value.** A renderer drawing a whole sky often compresses its brightest stars'
/// range and gives them halos reaching far past their pixels; the 1,600 or so stars brighter than
/// V = 5 are where that would show.
///
/// **Used by.** [`crate::sky::fetch::calibrate`].
///
/// **If you change it.** Brighter keeps more patches but lets halos in; fainter leaves out much of
/// the sky.
pub const CALIBRATION_BRIGHT_V: f64 = 5.0;

/// How far a calibration patch's centre must be from a star brighter than
/// [`CALIBRATION_BRIGHT_V`], degrees.
///
/// **Why this value.** A patch is 2.8° across, so 2° from its centre clears the patch itself and
/// a margin for a halo.
///
/// **Used by.** [`crate::sky::fetch::calibrate`].
///
/// **If you change it.** As [`CALIBRATION_BRIGHT_V`].
pub const CALIBRATION_BRIGHT_STAR_CLEARANCE_DEG: f64 = 2.0;

/// The fewest patches a median is taken over.
///
/// **Why this value.** Fewer than a hundred and one patch's spill or noise moves the median.
///
/// **Used by.** [`crate::sky::fetch::calibrate`].
///
/// **If you change it.** Lower accepts a noisier scale.
pub const CALIBRATION_MIN_PATCHES: usize = 100;

/// The Milky Way detail levels: NASA's file, its size as the page gives it (MB), and the cube's
/// face.
///
/// **Why this value.** The three the user chose (4k, 8k, 16k). The face is a quarter of the map's
/// width, so a texel at a face's centre is as wide as a pixel of the map: 1024, 2048 and 4096.
///
/// **Used by.** [`crate::sky::fetch::detail`], `fetch-sky`'s arguments, the renderer's loader.
///
/// **If you change it.** A larger face only spreads the same pixels; a smaller one throws detail
/// away.
pub const DETAILS: [Detail; 3] = [
    Detail {
        name: "4k",
        source: "milkyway_2020_4k.exr",
        source_mb: 34.75,
        face: 1024,
    },
    Detail {
        name: "8k",
        source: "milkyway_2020_8k.exr",
        source_mb: 130.95,
        face: 2048,
    },
    Detail {
        name: "16k",
        source: "milkyway_2020_16k.exr",
        source_mb: 413.93,
        face: 4096,
    },
];

// ---------------------------------------------------------------------------------------------
// The sources
// ---------------------------------------------------------------------------------------------

/// Where NASA SVS visualization 4851, "Deep Star Maps 2020", keeps its files.
///
/// **Why this value.** The download links on <https://science.nasa.gov/svs/deep-star-maps-2020>.
///
/// **Used by.** [`crate::sky::fetch::fetch`].
///
/// **If you change it.** Point it at a mirror if NASA moves the files.
pub const NASA_STAR_MAPS_URL: &str =
    "https://assets.science.nasa.gov/content/dam/science/cds/svs/a000000/a004800/a004851";

/// Where HEASARC keeps its tables as `.tdat` text.
///
/// **Why this value.** HEASARC's archive of its database tables; CDS, the catalogues' usual home,
/// was down when this was written (2026-12-21).
///
/// **Used by.** [`crate::sky::fetch::fetch`].
///
/// **If you change it.** Another source must give the same `.tdat` layout.
pub const HEASARC_TABLES_URL: &str = "https://heasarc.gsfc.nasa.gov/FTP/heasarc/dbase/tdat_files";

/// The Hipparcos table's file (14.8 MB).
///
/// **Why this value.** HEASARC's name for its `hipparcos` table.
///
/// **Used by.** [`crate::sky::fetch::fetch`].
///
/// **If you change it.** Only if HEASARC renames it.
pub const HIPPARCOS_FILE: &str = "heasarc_hipparcos.tdat.gz";

/// The Tycho-2 table's file (200.7 MB).
///
/// **Why this value.** HEASARC's name for its `tycho2` table.
///
/// **Used by.** [`crate::sky::fetch::fetch`].
///
/// **If you change it.** Only if HEASARC renames it.
pub const TYCHO2_FILE: &str = "heasarc_tycho2.tdat.gz";

/// NASA's bright-star layer at 4k (20.27 MB), for the calibration.
///
/// **Why this value.** It holds the Hipparcos and Tycho-2 stars alone, drawn in the Milky Way
/// map's units, so their light can be measured without the Gaia field under it.
///
/// **Used by.** [`crate::sky::fetch::fetch`].
///
/// **If you change it.** A larger level measures the same scale, more slowly.
pub const BRIGHT_STARS_FILE: &str = "hiptyc_2020_4k.exr";
