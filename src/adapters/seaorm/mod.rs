//! SeaORM data adapter.
//!
//! Will receive `repo/sea.rs`, `repo/source*`, and the SeaORM-specific parts of
//! `write/`, `history`, `edit_locks` and the relation and filter helpers in
//! `resource/`, behind the data port. About fifty files use `sea_orm` today, so
//! this moves a piece at a time.
