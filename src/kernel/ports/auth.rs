//! Auth port: the signed-in identity and its permissions.
//!
//! Today this is a boxed closure taking a loco `AppContext`
//! (`Authorize` in `active_admin.rs`) plus a loco JWT extractor in `web/auth.rs`.
//! The port replaces both with one trait the host implements: resolve the
//! current `Identity`, and answer "may this identity do this?".
