//! What one kind of database writes differently from another.

use sea_orm::{
    sea_query::{Alias, Expr, ExprTrait, Func, LikeExpr},
    ColumnTrait, ColumnType, DatabaseBackend,
};

/// The type to cast to for a whole number.
pub(super) fn integer(backend: DatabaseBackend) -> &'static str {
    match backend {
        DatabaseBackend::Postgres => "bigint",
        DatabaseBackend::MySql => "signed",
        _ => "integer",
    }
}

/// The type to cast to for a number with a fraction.
pub(super) fn float(backend: DatabaseBackend) -> &'static str {
    match backend {
        DatabaseBackend::Postgres => "double precision",
        DatabaseBackend::MySql => "double",
        _ => "real",
    }
}

/// The type to cast to for text.
pub(super) fn text(backend: DatabaseBackend) -> &'static str {
    match backend {
        DatabaseBackend::MySql => "char",
        _ => "text",
    }
}

/// `column` has `text` somewhere in it, whatever the case. SQLite only
/// ignores case for unaccented letters.
pub(super) fn holds<C: ColumnTrait>(backend: DatabaseBackend, column: C, sought: &str) -> Expr {
    let def = column.def();
    let kind = def.get_column_type();
    let mut value = Expr::col(column.as_column_ref());
    let mut sought = sought.to_string();
    if *kind == ColumnType::Uuid && backend != DatabaseBackend::Postgres {
        // Kept as its bytes, so it's looked for without the dashes.
        value = Func::cust(Alias::new("hex")).arg(value).into();
        let digits = sought.replace('-', "");
        if !digits.is_empty() {
            sought = digits;
        }
    } else if !matches!(
        kind,
        ColumnType::Char(_) | ColumnType::String(_) | ColumnType::Text
    ) {
        // A number or the like is searched as it's written.
        value = value.cast_as(Alias::new(text(backend)));
    }
    // `%` and `_` mean themselves, not "anything".
    let escaped = sought
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    let mut pattern = format!("%{escaped}%");
    // Postgres's `LIKE` minds the case. SQLite's doesn't, and its `lower` would
    // leave accented letters behind, so only Postgres is lowered.
    if backend == DatabaseBackend::Postgres {
        value = Func::lower(value).into();
        pattern = pattern.to_lowercase();
    }
    value.like(LikeExpr::new(pattern).escape('\\'))
}
