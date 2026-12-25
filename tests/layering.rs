//! Keeps the layering honest.
//!
//! The core is the crate `activeadmin-core`, in `activeadmin-core/`. The adapters stay in
//! `activeadmin-http` (the handlers, built on axum), `activeadmin-loco` (the
//! Loco integration with its test harness) and `activeadmin-ui` (the built
//! interface), with `activeadmin` joining them. The core may not name axum, Loco or an adapter. Its
//! manifest keeps them out, and this test keeps them out of its source too. See
//! `activeadmin-core/src/kernel/mod.rs`.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// The crates built on the core: the facade and the adapters.
const ADAPTERS: &[&str] = &[
    "src",
    "activeadmin-http/src",
    "activeadmin-loco/src",
    "activeadmin-ui/src",
];

/// What the core may not name.
const FORBIDDEN: &[&str] = &["axum", "loco_rs", "adapters::"];

/// The name the panel logs under, which has to say `loco_rs` because Loco's
/// default log filter hides every other target. It is a string, not a use.
const LOG_TARGET: &str = "\"loco_rs::station\"";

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

fn violations(source: &str) -> Vec<(usize, String)> {
    code_lines(source)
        .filter(|(_, line)| {
            let line = line.replace(LOG_TARGET, "");
            FORBIDDEN.iter().any(|word| line.contains(word))
        })
        .map(|(n, line)| (n, line.trim().to_string()))
        .collect()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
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
fn the_core_names_no_web_framework_host_app_or_adapter() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = fs::read_to_string(root.join("activeadmin-core/Cargo.toml")).unwrap();
    for name in ["axum", "loco-rs", "tower-http", "include_dir"] {
        assert!(
            !manifest
                .lines()
                .any(|line| line.trim_start().starts_with(&format!("{name} "))),
            "activeadmin-core/Cargo.toml depends on {name}"
        );
    }

    let mut files = Vec::new();
    rust_files(&root.join("activeadmin-core/src"), &mut files);
    assert!(files.len() > 100, "found only {} core files", files.len());

    let mut found = Vec::new();
    for file in &files {
        let source = fs::read_to_string(file).unwrap();
        let file = file.strip_prefix(root).unwrap();
        for (line, text) in violations(&source) {
            found.push(format!("{}:{line}: `{text}`", file.display()));
        }
    }
    assert!(
        found.is_empty(),
        "the core may not name a web framework, Loco or an adapter:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_check_sees_code_but_not_comments() {
    let source = "//! mentions axum and loco_rs\n\nuse axum::Router;\n    // loco_rs\nuse crate::adapters::http;\n";
    let found = violations(source);
    assert_eq!(
        found.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
        vec![3, 5]
    );
}

#[test]
fn the_log_target_is_not_a_use_of_loco() {
    let source = "tracing::warn!(target: \"loco_rs::station\", \"saved\");\nuse loco_rs::Error;\n";
    let found = violations(source);
    assert_eq!(found.iter().map(|(n, _)| *n).collect::<Vec<_>>(), vec![2]);
}

#[test]
fn only_the_dialect_tells_databases_apart() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&root.join("activeadmin-core/src"), &mut files);
    for adapter in ADAPTERS {
        rust_files(&root.join(adapter), &mut files);
    }
    let mut found = Vec::new();
    for file in files {
        let file = file.strip_prefix(root).unwrap();
        if file == Path::new("activeadmin-core/src/repo/dialect.rs") {
            continue;
        }
        let source = fs::read_to_string(root.join(file)).unwrap();
        let code = source.split("#[cfg(test)]").next().unwrap_or_default();
        for (line, text) in code_lines(code) {
            if ["DatabaseBackend::", "DbBackend::"]
                .iter()
                .any(|name| text.contains(name))
            {
                found.push(format!("{}:{line}: `{}`", file.display(), text.trim()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "what differs between databases belongs in activeadmin-core/src/repo/dialect.rs:\n{}",
        found.join("\n")
    );
}

/// Where the panel's first name is still right: stored with the app's data or
/// in its tokens, seen in its logs, or used within a query.
const FIRST_NAME: &[&str] = &[
    "\"station/{}/{field}/\"",
    "\"station-thumbnails/\"",
    "\"station-pictures/\"",
    "\"station-pending/{token}\"",
    "\"station-mfa:{key}\"",
    "\"station-impersonate:{key}\"",
    "\"station-cursor:{key}\"",
    LOG_TARGET,
    // Aliases within a query.
    "\"station_related_order\"",
    "\"station_linked_order\"",
    "\"station_key_{at}\"",
    "\"station:relevance\"",
];

#[test]
fn the_first_name_is_kept_only_where_it_must_be() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&root.join("activeadmin-core/src"), &mut files);
    for adapter in ADAPTERS {
        rust_files(&root.join(adapter), &mut files);
    }
    let sources: Vec<_> = files
        .iter()
        .map(|file| (file, fs::read_to_string(file).unwrap()))
        .collect();
    let mut found = Vec::new();
    for (file, source) in &sources {
        let code = source.split("#[cfg(test)]").next().unwrap_or_default();
        for (line, text) in code_lines(code) {
            let rest = FIRST_NAME
                .iter()
                .fold(text.to_string(), |rest, kept| rest.replace(kept, ""));
            if rest.to_lowercase().contains("station") {
                found.push(format!("{}:{line}: `{}`", file.display(), text.trim()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "the panel is called ActiveAdmin:\n{}",
        found.join("\n")
    );
    // Renaming one of these would lose files, sign people out or break apps.
    for kept in FIRST_NAME {
        assert!(
            sources.iter().any(|(_, source)| source.contains(kept)),
            "{kept} is gone"
        );
    }
}

#[test]
fn the_cores_icons_are_the_frontends() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let frontend =
        fs::read(root.join("activeadmin-ui/frontend/public/static/icons/heroicons.svg")).unwrap();
    let core = fs::read(root.join("activeadmin-core/assets/heroicons.svg")).unwrap();
    assert!(
        frontend == core,
        "copy activeadmin-ui/frontend/public/static/icons/heroicons.svg to activeadmin-core/assets/heroicons.svg"
    );
}
