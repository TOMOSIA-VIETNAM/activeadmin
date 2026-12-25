//! The panel's interface, built from `frontend/` (`npm run build` there) and
//! committed as `frontend/dist`, so an app that uses the crate needs no Node.
//!
//! An adapter serves these files. `activeadmin-http` does it for axum.

use include_dir::{include_dir, Dir};

/// The built interface: `index.html` and the files under `static/`.
pub static UI: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/frontend/dist");
