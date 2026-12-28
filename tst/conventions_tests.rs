//! What the rules in `.claude/steering/` ask of every file, where a test can tell: an integration test of its own, as it is of no one file of `src/`.
//!
//! - A `README.md` lists its directory's files, and never says how many tests there are, as that is wrong as soon as someone adds one.
//! - A constant is in a `constants.rs`, or says beside itself why it is no knob (`constants.md`).

use std::path::{Path, PathBuf};

/// Every directory under `at`, itself included, that holds Rust files.
fn rust_directories(at: &Path, found: &mut Vec<(PathBuf, Vec<String>)>) {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(at).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_directories(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            files.push(path.file_name().unwrap().to_str().unwrap().to_owned());
        }
    }
    if !files.is_empty() {
        found.push((at.to_owned(), files));
    }
}

/// Whether `line` says how many tests or properties there are: a number, at most two words, and either.
fn counts_tests(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    words.iter().enumerate().any(|(at, word)| {
        let number = !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit());
        if !number {
            return false;
        }
        for word in words[at + 1..].iter().take(3) {
            let bare = word.trim_end_matches(|c: char| !c.is_alphanumeric());
            if matches!(bare, "test" | "tests" | "property" | "properties") {
                return true;
            }
            // A phrase ends at its punctuation.
            if bare != *word {
                return false;
            }
        }
        false
    })
}

#[test]
fn a_count_of_tests_is_seen() {
    for line in [
        "| `a_tests.rs` | 7 tests: the first",
        "— 13 properties and 19 unit",
        "plus 5 proptest properties, all",
        "has 16 unit tests. |",
    ] {
        assert!(counts_tests(line), "{line}");
    }
    for line in [
        "run with 3 threads",
        "a day of 24 h; the tests",
        "tests at 4 K",
    ] {
        assert!(!counts_tests(line), "{line}");
    }
}

#[test]
fn every_directory_lists_its_files_and_counts_no_tests() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut directories = Vec::new();
    for top in ["src", "tst"] {
        rust_directories(&root.join(top), &mut directories);
    }
    assert!(directories.len() > 20);
    let mut faults = Vec::new();
    for (directory, files) in directories {
        let readme = directory.join("README.md");
        let Ok(text) = std::fs::read_to_string(&readme) else {
            faults.push(format!("{} is missing", readme.display()));
            continue;
        };
        for file in files.iter().filter(|f| !text.contains(&format!("`{f}`"))) {
            faults.push(format!("{} does not list {file}", readme.display()));
        }
        for (at, line) in text.lines().enumerate().filter(|(_, l)| counts_tests(l)) {
            faults.push(format!(
                "{}:{} counts tests: {line}",
                readme.display(),
                at + 1
            ));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// What says beside a constant why it is no knob: on its line, in the comment over it, or on the next line, where `rustfmt` puts it in a list.
const MARK: &str = " ALGORITHM CONSTANT: ";

/// Whether `line` declares a constant that ought to be in a `constants.rs`: of a plain type (a number, or some of them),
/// or of texts beside them. One of a type of our own (`Self`, a list of an enum's variants) belongs to that type, and a text is no knob.
fn stray_constant(line: &str) -> bool {
    let line = line.trim_start();
    let line = match line.strip_prefix("pub") {
        Some(rest) if rest.starts_with('(') => rest.split_once(") ").map_or(rest, |s| s.1),
        Some(rest) => rest.trim_start(),
        None => line,
    };
    let Some((name, rest)) = line.strip_prefix("const ").and_then(|l| l.split_once(": ")) else {
        return false;
    };
    let shouted = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_';
    let plain = !rest.starts_with("&str")
        && rest
            .trim_start_matches(['[', '('])
            .starts_with(|c: char| c.is_ascii_lowercase());
    name.chars().all(shouted) && plain
}

#[test]
fn a_stray_constant_is_seen() {
    for line in [
        "const STEPS: usize = 4;",
        "    pub(crate) const LAYERS: [(f32, f32); 2] = [",
    ] {
        assert!(stray_constant(line), "{line}");
    }
    for line in [
        "    pub const ALL: [Self; 4] = [",
        "pub const NAME: &str = \"Hole A\";",
        "const fn four() -> usize {",
    ] {
        assert!(!stray_constant(line), "{line}");
    }
}

#[test]
fn a_constant_is_with_the_others_or_says_why_not() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut directories = Vec::new();
    rust_directories(&root.join("src"), &mut directories);
    let mut faults = Vec::new();
    for (directory, files) in directories {
        for file in files.iter().filter(|f| !f.ends_with("constants.rs")) {
            let path = directory.join(file);
            let text = std::fs::read_to_string(&path).unwrap();
            let lines: Vec<&str> = text.lines().collect();
            for (at, line) in lines.iter().enumerate().filter(|(_, l)| stray_constant(l)) {
                let above = lines[..at]
                    .iter()
                    .rev()
                    .take_while(|l| l.trim_start().starts_with("//"));
                let next = lines
                    .get(at + 1)
                    .filter(|l| l.trim_start().starts_with("//"));
                if line.contains(MARK) || above.chain(next).any(|l| l.contains(MARK)) {
                    continue;
                }
                faults.push(format!("{}:{}: {line}", path.display(), at + 1));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
