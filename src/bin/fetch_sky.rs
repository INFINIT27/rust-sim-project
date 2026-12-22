//! `fetch-sky`: download NASA's Milky Way map and the Hipparcos and Tycho-2 catalogues, and make
//! the real sky's files in `assets/sky/`. See `src/sky/`.
//!
//! ```text
//! cargo run --release --bin fetch-sky                 # the 8k Milky Way
//! cargo run --release --bin fetch-sky -- 4k 16k       # these detail levels
//! cargo run --release --bin fetch-sky -- all          # 4k, 8k and 16k
//! ```
//!
//! Downloads go to `assets/sky/download/` and are kept, so a second run only makes the files
//! again. About 260 MB for the catalogues and calibration, plus 35, 131 or 414 MB a detail level.

use std::path::PathBuf;

use physics_sandbox::sky::constants::DETAILS;
use physics_sandbox::sky::fetch::{detail, fetch, FetchOptions};

fn main() {
    let mut details = Vec::new();
    for argument in std::env::args().skip(1) {
        match argument.as_str() {
            "all" => details.extend(DETAILS),
            "-h" | "--help" => {
                println!(
                    "usage: fetch-sky [4k] [8k] [16k] [all]\n\nDownloads the real sky's sources \
                     and makes assets/sky/. With no level, 8k."
                );
                return;
            }
            name => match detail(name) {
                Some(level) => details.push(level),
                None => {
                    eprintln!("error: `{name}` is not a detail level (4k, 8k, 16k or all)");
                    std::process::exit(2);
                }
            },
        }
    }
    if details.is_empty() {
        details.push(detail("8k").expect("8k is a detail level"));
    }
    details.dedup_by_key(|d| d.name);
    let options = FetchOptions {
        root: PathBuf::from(env!("CARGO_MANIFEST_DIR")),
        details,
    };
    if let Err(error) = fetch(&options) {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}
