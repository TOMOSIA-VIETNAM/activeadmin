//! HTTP adapter (axum).
//!
//! Will receive today's `web/` module: the JSON API handlers, the error to
//! response mapping, the embedded frontend (`assets`) and `testing`. It exposes
//! the panel as a `Router` (or tower service) that any axum-based app can nest
//! under a path, which is what makes plain axum, and not only Loco, work.
