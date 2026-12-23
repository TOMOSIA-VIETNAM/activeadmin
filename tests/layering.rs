//! Keeps the layering honest.
//!
//! Everything in `src/` is the core, except the adapters: `src/adapters` (the
//! HTTP handlers, built on axum, and the Loco integration with its test
//! harness). The core may not name axum, Loco or an adapter, which is what lets
//! it build without Loco, and later become a crate of its own. See
//! `src/kernel/mod.rs`.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// Where the web framework and the host app are allowed.
const ADAPTERS: &[&str] = &["src/adapters"];

/// What the core may not name.
const FORBIDDEN: &[&str] = &["axum", "loco_rs", "adapters::"];

/// The one place the core's root may name an adapter: re-exporting the
/// public `activeadmin::testing` from where it now lives.
const PUBLIC_REEXPORTS: &[&str] = &["pub use adapters::loco::testing;"];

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
    for adapter in ADAPTERS {
        assert!(root.join(adapter).exists(), "{adapter} is not there");
    }

    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files);
    let core: Vec<_> = files
        .iter()
        .filter_map(|file| file.strip_prefix(root).ok())
        .filter(|file| !ADAPTERS.iter().any(|adapter| file.starts_with(adapter)))
        .collect();
    assert!(core.len() > 100, "found only {} core files", core.len());

    let mut found = Vec::new();
    for file in core {
        let source = fs::read_to_string(root.join(file)).unwrap();
        for (line, text) in violations(&source) {
            if file == Path::new("src/lib.rs") && PUBLIC_REEXPORTS.contains(&text.as_str()) {
                continue;
            }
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
    rust_files(&root.join("src"), &mut files);
    let mut found = Vec::new();
    for file in files {
        let file = file.strip_prefix(root).unwrap();
        if file == Path::new("src/repo/dialect.rs") {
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
        "what differs between databases belongs in src/repo/dialect.rs:\n{}",
        found.join("\n")
    );
}

/// Where the panel's first name is still right: stored with the app's data or
/// in its tokens, seen in its logs, or taken from apps written before.
const FIRST_NAME: &[&str] = &[
    "\"station/{}/{field}/\"",
    "\"station-thumbnails/\"",
    "\"station-pictures/\"",
    "\"station-pending/{token}\"",
    "\"station-mfa:{key}\"",
    "\"station-impersonate:{key}\"",
    "\"station-cursor:{key}\"",
    LOG_TARGET,
    "\"x-station-request\"",
    "window.station = window.activeadmin;",
    "pub type Station = ActiveAdmin;",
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
    rust_files(&root.join("src"), &mut files);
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
