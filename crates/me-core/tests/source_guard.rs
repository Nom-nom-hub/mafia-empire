//! Source guard for the pure rules crates.
//!
//! `me-core` and `me-sim` must stay deterministic and pure: no floating point,
//! no hash maps in state, no clock, no filesystem, no network, no threads and
//! no unseeded randomness. This test scans their `src` folders for those APIs.

use std::fs;
use std::path::{Path, PathBuf};

const BANNED: &[(&str, &str)] = &[
    ("f32", "floating point"),
    ("f64", "floating point"),
    ("HashMap", "unordered map"),
    ("HashSet", "unordered set"),
    ("SystemTime", "wall clock"),
    ("Instant", "monotonic clock"),
    ("thread_rng", "unseeded randomness"),
    ("std::fs", "filesystem"),
    ("std::net", "network"),
    ("std::env", "process environment"),
    ("std::process", "process control"),
    ("std::thread", "threads"),
    ("unsafe", "unsafe code"),
];

fn collect_rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries =
        fs::read_dir(dir).unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()));
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            collect_rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn pure_crates_have_no_banned_apis() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let crates_dir = manifest_dir.parent().expect("crates directory");
    let mut violations = Vec::new();

    for crate_dir in ["me-core", "me-sim"] {
        let mut files = Vec::new();
        collect_rust_files(&crates_dir.join(crate_dir).join("src"), &mut files);
        assert!(!files.is_empty(), "no source files found for {crate_dir}");

        for file in files {
            let text = fs::read_to_string(&file).expect("read source file");
            for (number, line) in text.lines().enumerate() {
                let code = line.trim();
                if code.starts_with("//") {
                    continue;
                }
                for (needle, reason) in BANNED {
                    if code.contains(needle) {
                        violations.push(format!(
                            "{}:{} contains '{needle}' ({reason}): {code}",
                            file.display(),
                            number + 1
                        ));
                    }
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "pure crate source guard failed:\n{}",
        violations.join("\n")
    );
}
