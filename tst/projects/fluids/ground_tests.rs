//! Tests for [`crate::projects::fluids::ground`], `#[path]`-included into it.

use super::*;

/// A file of `nx` by `ny` heights in steps, with squares of `side` metres and steps of `1 cm`.
fn file(nx: u32, ny: u32, side: f32, steps: &[u16]) -> Vec<u8> {
    let mut bytes = b"GRND".to_vec();
    bytes.extend(nx.to_le_bytes());
    bytes.extend(ny.to_le_bytes());
    bytes.extend(side.to_le_bytes());
    bytes.extend(0.01f32.to_le_bytes());
    bytes.extend(steps.iter().flat_map(|step| step.to_le_bytes()));
    bytes
}

#[test]
fn a_file_is_read_as_it_was_written() {
    let ground = Ground::read(&file(3, 2, 0.02, &[0, 100, 200, 300, 400, 65_535])).unwrap();
    assert_eq!(ground.extent(), (0.06, 0.04));
    let heights = ground.over_cells(3, 2);
    for (height, told) in heights.iter().zip([0.0, 1.0, 2.0, 3.0, 4.0, 655.35]) {
        assert!((height - told).abs() < 1e-4, "{height} for {told}");
    }
}

#[test]
fn a_file_that_is_not_one_is_refused() {
    let good = file(2, 2, 0.5, &[1, 2, 3, 4]);
    assert!(Ground::read(&good).is_ok());
    assert!(Ground::read(&good[..10]).is_err());
    assert!(Ground::read(&good[..good.len() - 2]).is_err());
    assert!(Ground::read(&[b"OTHR", &good[4..]].concat()).is_err());
    assert!(Ground::read(&file(0, 2, 0.5, &[])).is_err());
    assert!(Ground::read(&file(u32::MAX, u32::MAX, 0.5, &[1])).is_err());
    assert!(Ground::read(&file(2, 2, f32::NAN, &[1, 2, 3, 4])).is_err());
}

#[test]
fn a_cell_has_the_mean_height_of_what_it_covers() {
    // Five squares in a row, shared by two cells: the middle one counts half in each.
    let ground = Ground::read(&file(5, 1, 1.0, &[100, 200, 300, 400, 500])).unwrap();
    let cells = ground.over_cells(2, 1);
    assert!((cells[0] - (1.0 + 2.0 + 0.5 * 3.0) / 2.5).abs() < 1e-6);
    assert!((cells[1] - (0.5 * 3.0 + 4.0 + 5.0) / 2.5).abs() < 1e-6);
    // The rows run across the stream.
    let ground = Ground::read(&file(1, 2, 1.0, &[100, 300])).unwrap();
    let cells = ground.over_cells(1, 2);
    assert!((cells[0] - 1.0).abs() < 1e-6 && (cells[1] - 3.0).abs() < 1e-6);
}

/// The shipped ground on any grid is the same ground: as much of it in all, and the same place for place
/// where two grids can be compared.
#[test]
fn the_shipped_grounds_are_the_same_on_any_grid() {
    let (stream, creek) = (Ground::stream(), Ground::creek());
    assert_eq!(stream.extent(), (60.0, 14.0));
    assert_eq!(creek.extent(), (100.0, 18.0));
    for (ground, squares) in [(stream, (3000, 700)), (creek, (4000, 720))] {
        let mean = |cells: &[f64]| cells.iter().sum::<f64>() / cells.len() as f64;
        let (length, width) = ground.extent();
        let (nx, ny) = ((length * 10.0) as usize, (width * 10.0) as usize);
        let (fine, coarse) = (ground.over_cells(2 * nx, 2 * ny), ground.over_cells(nx, ny));
        let all = ground.over_cells(squares.0, squares.1);
        for cells in [&fine, &coarse, &ground.over_cells(745, 174)] {
            assert!((mean(cells) - mean(&all)).abs() < 1e-9);
        }
        for j in 0..ny {
            for i in 0..nx {
                let at = |a: usize, b: usize| fine[(2 * j + b) * 2 * nx + 2 * i + a];
                let four = 0.25 * (at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1));
                assert!((coarse[j * nx + i] - four).abs() < 1e-9);
            }
        }
        assert_eq!(all.iter().copied().fold(9.0, f64::min), 0.0);
    }
}
