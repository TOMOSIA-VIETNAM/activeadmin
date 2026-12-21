//! Station's own `Error` and `Result`.
//!
//! Replaces `loco_rs::{Error, Result}` inside the kernel. The variants the
//! panel actually uses today are `NotFound`, `Message`, `Invalid`,
//! `NotAllowed`, `Forbidden`, `Unauthorized`, `Locked`, `BadSelection`,
//! `ActionStep` and `ActionFailed`. Conversions to and from a database error
//! live in the data adapter; conversion to an HTTP response lives in the HTTP
//! adapter. The kernel itself knows neither.
