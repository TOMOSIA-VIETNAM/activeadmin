//! Station's own `Error` and `Result`.
//!
//! Replaces `loco_rs::{Error, Result}` inside the kernel. The variants the
//! panel actually uses today are `NotFound`, `Message`, `Invalid`,
//! `NotAllowed`, `Forbidden`, `Unauthorized`, `Locked`, `BadSelection`,
//! `ActionStep` and `ActionFailed`. Conversion from a database error is part of
//! the kernel (it uses SeaORM); conversion to an HTTP response lives in the HTTP
//! adapter, which the kernel knows nothing about.
