//! Station's own request/host context.
//!
//! Replaces `loco_rs::app::AppContext` inside the kernel. Today the panel only
//! reads three things from it: the database connection (`ctx.db`, by far the
//! most common), file storage (`ctx.storage`) and a little configuration
//! (`ctx.config`). The context will carry exactly those, as values or as the
//! traits in [`super::ports`], and each host adapter builds one from its own
//! application state (for loco: from an `AppContext`).
