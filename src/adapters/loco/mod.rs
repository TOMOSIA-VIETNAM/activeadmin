//! Loco integration.
//!
//! A thin layer on top of the HTTP adapter: build the kernel context from a
//! Loco `AppContext`, implement the auth, storage and cache ports with Loco's
//! own, and keep the Loco-specific parts of the CLI generators in step. Nothing
//! outside this module and `adapters::http` should name `loco_rs`.
