//! Whether everything that is shown is in the ledger of accuracy, `tst/ACCURACY.md`: an integration test of its own, as it is of no one file of `src/`.
//! The rule is `.claude/steering/accuracy.md`.
//!
//! It finds what there is to show by reading the source and the models, so that a part that is added later and not entered fails here.

use physics_sandbox::CatalogEntry;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The names a section has to have, as `kind:name`, of an experiment gone through: an enum's variants, by its file and its name.
const REACTOR_ENUMS: [(&str, &str, &str); 4] = [
    ("part", "src/render/reactor.rs", "ReactorPart"),
    ("member", "src/projects/fluids/reactor_frame.rs", "Member"),
    ("page", "src/projects/fluids/reactor.rs", "CutPage"),
    ("cut", "src/projects/fluids/stellarator_shape.rs", "CutPart"),
];
/// And the materials of its models.
const REACTOR_MODELS: [&str; 6] = [
    "reactor",
    "reactor_lid",
    "reactor_long",
    "reactor_long_lid",
    "reactor_long_24",
    "reactor_long_24_lid",
];
/// What a section says that has not been gone through.
const NOT_YET: &str = "Not yet gone through.";

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &str) -> String {
    let path = root().join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The variants of `pub enum name` in `source`, none of which holds anything.
fn variants(source: &str, name: &str) -> Vec<String> {
    let head = format!("pub enum {name} {{");
    let (_, body) = source.split_once(&head).expect("the enum is there");
    let (body, _) = body.split_once('}').expect("it ends");
    let names = body.lines().filter_map(|l| l.trim().strip_suffix(','));
    names.map(str::to_owned).collect()
}

/// Every test there is under `at`: the functions with `#[test]` before them.
fn tests_under(at: PathBuf, found: &mut BTreeSet<String>) {
    for entry in std::fs::read_dir(at).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            tests_under(path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(path).unwrap();
            let mut marked = false;
            for line in text.lines().map(str::trim) {
                if line == "#[test]" {
                    marked = true;
                } else if let Some(rest) = line.strip_prefix("fn ").filter(|_| marked) {
                    found.insert(rest.split('(').next().unwrap().to_owned());
                    marked = false;
                }
            }
        }
    }
}

/// What is wrong with `ledger`: `experiments` it has to have a section for, `shown` what the last of them has to have a row for, and `tests` those there are.
fn faults(
    ledger: &str,
    experiments: &[&str],
    shown: &[(&str, Vec<String>)],
    tests: &BTreeSet<String>,
) -> Vec<String> {
    let mut faults = Vec::new();
    let ledger = ledger.replace("\r\n", "\n");
    for experiment in experiments {
        let Some((_, section)) = ledger.split_once(&format!("\n## {experiment}\n")) else {
            faults.push(format!("{experiment} has no section"));
            continue;
        };
        let section = section.split("\n## ").next().unwrap();
        let must = shown.iter().find(|s| s.0 == *experiment);
        let rows: Vec<Vec<&str>> = section
            .lines()
            .filter(|l| l.starts_with("| `"))
            .map(|l| l.trim_matches('|').split('|').map(str::trim).collect())
            .collect();
        if rows.is_empty() && (must.is_some() || section.trim() != NOT_YET) {
            faults.push(format!("{experiment} has no rows, and does not say why"));
        }
        for row in &rows {
            let [what, _, held, within] = row[..] else {
                faults.push(format!("not four columns: {row:?}"));
                continue;
            };
            if let Some(reason) = held.strip_prefix("not held:") {
                if reason.trim().is_empty() {
                    faults.push(format!("{what}: no reason why it is not held"));
                }
            } else if !tests.contains(held.trim_matches('`')) {
                faults.push(format!("{what}: there is no test {held}"));
            } else if within.is_empty() {
                faults.push(format!("{what}: it does not say within what"));
            }
        }
        for name in must.iter().flat_map(|s| &s.1) {
            let key = format!("`{name}`");
            if !rows.iter().any(|row| row[0].starts_with(&key)) {
                faults.push(format!("{experiment} shows {name}, which has no row"));
            }
        }
    }
    faults
}

#[test]
fn everything_shown_is_in_the_ledger() {
    let mut reactor: Vec<String> = Vec::new();
    for (kind, file, name) in REACTOR_ENUMS {
        let found = variants(&read(file), name);
        assert!(found.len() > 2, "{name}: {found:?}");
        reactor.extend(found.iter().map(|v| format!("{kind}:{v}")));
    }
    let mut materials = BTreeSet::new();
    for model in REACTOR_MODELS {
        let text = read(&format!("assets/models/{model}.mtl"));
        let names = text.lines().filter_map(|l| l.strip_prefix("newmtl "));
        materials.extend(names.map(|n| format!("material:{}", n.trim())));
    }
    assert!(materials.len() > 5, "{materials:?}");
    reactor.extend(materials);

    let mut tests = BTreeSet::new();
    tests_under(root().join("tst"), &mut tests);
    let all = CatalogEntry::all();
    let experiments: Vec<&str> = all.iter().map(|e| e.slug()).collect();
    let faults = faults(
        &read("tst/ACCURACY.md"),
        &experiments,
        &[("experiment_14", reactor)],
        &tests,
    );
    assert!(
        faults.is_empty(),
        "tst/ACCURACY.md (the rule: .claude/steering/accuracy.md):\n{}",
        faults.join("\n")
    );
}

#[test]
fn each_kind_of_fault_is_found() {
    let tests = BTreeSet::from(["it_is_so".to_owned()]);
    let found = |section: &str| {
        let ledger = format!("# Ledger\n\n## one\n\n{NOT_YET}\n\n## two\n\n{section}\n");
        let shown = [("two", vec!["part:A".to_owned()])];
        faults(&ledger, &["one", "two"], &shown, &tests)
    };
    let good = "| `part:A` a | b | `it_is_so` | 2 cm |";
    assert_eq!(found(good), Vec::<String>::new());
    assert_eq!(found("| `part:A` | b | not held: chosen | |").len(), 0);
    for (section, says) in [
        (NOT_YET, "has no rows"),
        ("| `part:B` | b | `it_is_so` | 2 cm |", "no row"),
        ("| `part:A` | b | `it_was_so` | 2 cm |", "no test"),
        ("| `part:A` | b | `it_is_so` | |", "within what"),
        ("| `part:A` | b | not held: | |", "no reason"),
        ("| `part:A` | b | `it_is_so` |", "four columns"),
    ] {
        let faults = found(section);
        assert!(
            faults.iter().any(|f| f.contains(says)),
            "{says}: {faults:?}"
        );
    }
    let shown = [("two", Vec::new())];
    let missing = faults("# Ledger\n", &["two"], &shown, &tests);
    assert_eq!(missing, ["two has no section"]);
}
