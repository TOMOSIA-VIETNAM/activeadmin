//! Source links available in a local development panel.

use std::{
    collections::HashMap,
    path::{Component, Path, PathBuf},
};

use crate::kernel::error::{Error, Result};
use crate::Environment;
use url::Url;

use crate::{ActiveAdmin, Resource};

/// The application that opens the source file from a development panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Editor {
    VsCode,
    Cursor,
}

impl Editor {
    fn link(self, file: &Path) -> Option<String> {
        let file = Url::from_file_path(file).ok()?;
        let scheme = match self {
            Self::VsCode => "vscode",
            Self::Cursor => "cursor",
        };
        let host = file
            .host_str()
            .map_or_else(String::new, |name| format!("//{name}"));
        Some(format!("{scheme}://file{host}{}", file.path()))
    }
}

impl Resource {
    /// Use this Rust source file relative to the app's working directory.
    /// By default the editor link looks for `src/admin/<resource>.rs`.
    #[must_use]
    pub fn editor_source(mut self, path: impl Into<PathBuf>) -> Self {
        self.editor_source = Some(path.into());
        self
    }
}

impl ActiveAdmin {
    /// Enable source links in a debug build running in Loco development mode.
    #[must_use]
    pub fn editor(mut self, editor: Editor) -> Self {
        self.editor = Some(editor);
        self
    }

    pub(crate) fn editor_links(
        &self,
        environment: &Environment,
    ) -> Result<HashMap<String, String>> {
        for resource in &self.resources {
            if let Some(path) = &resource.editor_source {
                if self.editor.is_none() {
                    return Err(wrong_source(
                        resource,
                        "set `ActiveAdmin::editor` to use `editor_source`",
                    ));
                }
                let relative = path
                    .components()
                    .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
                if !relative || path.extension().is_none_or(|ext| ext != "rs") {
                    return Err(wrong_source(
                        resource,
                        "`editor_source` needs a relative Rust file path inside the app",
                    ));
                }
            }
        }

        let Some(editor) = self
            .editor
            .filter(|_| cfg!(debug_assertions) && *environment == Environment::Development)
        else {
            return Ok(HashMap::new());
        };
        let root = std::env::current_dir()?.canonicalize()?;
        let mut links = HashMap::new();
        for resource in &self.resources {
            let inferred;
            let source = if let Some(source) = &resource.editor_source {
                source
            } else {
                if resource.name.is_empty()
                    || !resource
                        .name
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
                {
                    continue;
                }
                inferred = Path::new("src/admin").join(format!("{}.rs", resource.name));
                &inferred
            };
            let link = root
                .join(source)
                .canonicalize()
                .ok()
                .filter(|file| {
                    file.starts_with(&root)
                        && file.is_file()
                        && file.extension().is_some_and(|ext| ext == "rs")
                })
                .and_then(|file| editor.link(&file));
            if let Some(link) = link {
                links.insert(resource.name.clone(), link);
            } else if resource.editor_source.is_some() {
                return Err(wrong_source(
                    resource,
                    "`editor_source` must resolve to an existing Rust file inside the app",
                ));
            }
        }
        Ok(links)
    }
}

fn wrong_source(resource: &Resource, message: &str) -> Error {
    Error::Message(format!("admin resource `{}`: {message}", resource.name))
}
