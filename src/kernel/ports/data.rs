//! Data port: list, get, create, update, delete, filter, sort and paginate.
//!
//! Reading already goes through `Repo` / `SeaRepo` (`src/repo/`); writing does
//! not, since `write/` calls SeaORM directly. This port is where both will
//! meet. It is the largest piece of the layering work, so it comes last and is
//! only worth doing once a second data backend is wanted.
