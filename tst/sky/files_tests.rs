use super::*;
use crate::sky::cube::cell_of;
use crate::sky::frame::equatorial;

fn stars() -> Vec<CatalogueStar> {
    (0..300)
        .map(|i| CatalogueStar {
            direction: equatorial(i as f64 * 1.2, (i as f64 * 0.6) - 89.0),
            v: -1.46 + i as f64 * 0.04,
            b_minus_v: if i % 3 == 0 {
                None
            } else {
                Some(i as f64 * 0.005)
            },
            hip: None,
        })
        .collect()
}

#[test]
fn a_star_packs_its_magnitude_and_temperature() {
    for star in stars() {
        let gpu = GpuStar::of(&star);
        assert!((gpu.v() as f64 - star.v).abs() <= 0.5 / STAR_V_STEPS as f64 + 1.0e-6);
        assert!((gpu.temperature_k() as f64 - star.temperature_k()).abs() <= 5.0 + 1.0e-3);
        let d = StarFile::direction(&gpu);
        assert!((d - star.direction).length() < 1.0e-6);
    }
}

#[test]
fn every_star_is_in_the_cell_its_direction_falls_in() {
    let cells = 4;
    let file = StarFile::build(&stars(), cells, 1.0);
    assert_eq!(file.stars.len(), 300);
    assert_eq!(file.offsets.len(), 6 * 16 + 1);
    for cell in 0..6 * 16 {
        for star in file.cell(cell) {
            assert_eq!(cell_of(StarFile::direction(star), cells as usize), cell);
        }
    }
}

#[test]
fn a_star_file_reads_back_what_was_written() {
    let file = StarFile::build(&stars(), 4, 3.5e-7);
    let back = StarFile::from_bytes(&file.to_bytes()).unwrap();
    assert_eq!(back, file);
}

#[test]
fn a_cube_file_reads_back_what_was_written() {
    let face_size = 4;
    let mips = 3;
    let texels: Vec<u32> = (0..6 * CubeFile::layer_texels(face_size, mips) as u32).collect();
    assert_eq!(texels.len(), 6 * (16 + 4 + 1));
    let file = CubeFile {
        face_size,
        mips,
        layers: 6,
        texels,
    };
    let back = CubeFile::from_bytes(&file.to_bytes()).unwrap();
    assert_eq!(back, file);
}

#[test]
fn a_damaged_or_old_file_is_refused_with_a_reason() {
    let file = StarFile::build(&stars(), 4, 1.0);
    let mut bytes = file.to_bytes();
    bytes.pop();
    assert!(StarFile::from_bytes(&bytes).unwrap_err().contains("bytes"));
    let mut old = file.to_bytes();
    old[8] = 99;
    assert!(StarFile::from_bytes(&old)
        .unwrap_err()
        .contains("fetch-sky"));
    assert!(CubeFile::from_bytes(b"nonsense").is_err());
}
