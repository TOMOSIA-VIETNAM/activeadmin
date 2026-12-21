//! Keeps the layering honest: the kernel and the extension points must not
//! reach into a web framework, a host app or an adapter. See `src/kernel/mod.rs`.

use std::{fs, path::Path};

/// Code under `dir` may not mention any of `forbidden`.
struct Rule {
    dir: &'static str,
    forbidden: &'static [&'static str],
    why: &'static str,
}

const RULES: &[Rule] = &[
    Rule {
        dir: "src/kernel",
        forbidden: &["axum", "loco_rs", "adapters::"],
        why: "the kernel knows no web framework, host app or adapter",
    },
    Rule {
        dir: "src/extension",
        forbidden: &["adapters::"],
        why: "extension points depend on the kernel, never on an adapter",
    },
];

/// Lines that are neither blank nor a `//` comment, so documentation may name
/// the things the code must not use.
fn code_lines(source: &str) -> impl Iterator<Item = (usize, &str)> {
    source
        .lines()
        .enumerate()
        .map(|(i, line)| (i + 1, line))
        .filter(|(_, line)| {
            let line = line.trim_start();
            !line.is_empty() && !line.starts_with("//")
        })
}

fn violations(source: &str, forbidden: &[&str]) -> Vec<(usize, String)> {
    code_lines(source)
        .filter(|(_, line)| forbidden.iter().any(|word| line.contains(word)))
        .map(|(n, line)| (n, line.trim().to_string()))
        .collect()
}

fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn layers_only_depend_downwards() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = Vec::new();
    for rule in RULES {
        let mut files = Vec::new();
        rust_files(&root.join(rule.dir), &mut files);
        assert!(!files.is_empty(), "{} has no source files", rule.dir);
        for file in files {
            let source = fs::read_to_string(&file).unwrap();
            for (line, text) in violations(&source, rule.forbidden) {
                let name = file.strip_prefix(root).unwrap().display();
                found.push(format!("{name}:{line}: `{text}` ({})", rule.why));
            }
        }
    }
    assert!(found.is_empty(), "layering broken:\n{}", found.join("\n"));
}

#[test]
fn the_check_sees_code_but_not_comments() {
    let source = "//! mentions axum and loco_rs\n\nuse axum::Router;\n    // loco_rs\nuse crate::adapters::http;\n";
    let found = violations(source, &["axum", "loco_rs", "adapters::"]);
    assert_eq!(
        found.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
        vec![3, 5]
    );
}
