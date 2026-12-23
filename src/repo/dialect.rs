//! What one kind of database writes differently from another. No other file
//! tells them apart, so this is the one to change for a new kind.

use sea_orm::{
    sea_query::{Alias, Expr, ExprTrait, Func, LikeExpr},
    ColumnTrait, ColumnType, Condition, DatabaseBackend, DbErr,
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

/// `column` as it's compared and sorted. MySQL orders an enum by the place of
/// the value, and compares single floats to what's given only as doubles.
pub(super) fn ordered<C: ColumnTrait>(backend: DatabaseBackend, column: C) -> Expr {
    let value = Expr::col(column.as_column_ref());
    match (backend, column.def().get_column_type()) {
        (DatabaseBackend::MySql, ColumnType::Enum { .. }) => value.add(0),
        (DatabaseBackend::MySql, ColumnType::Float) => value.add(Expr::cust("0e0")),
        _ => value,
    }
}

/// Whether `NULL` is sorted below every value, rather than above.
pub(super) fn nulls_low(backend: DatabaseBackend) -> bool {
    backend != DatabaseBackend::Postgres
}

/// A date with a time, as it's compared. SQLite keeps them as text, in more
/// than one format.
pub(super) fn moment(backend: DatabaseBackend, value: Expr) -> Expr {
    match backend {
        DatabaseBackend::Sqlite => Func::cust("datetime").arg(value).into(),
        _ => value,
    }
}

/// `column` is `value` to the letter, whatever its collation. The plain
/// comparison is kept beside the exact one, for the index.
pub(crate) fn exactly(backend: DatabaseBackend, column: &str, value: &str) -> Condition {
    let column = Expr::col(Alias::new(column));
    let rule = match backend {
        DatabaseBackend::MySql => "CAST(? AS BINARY)",
        DatabaseBackend::Postgres => "CAST($1 AS text) COLLATE \"C\"",
        DatabaseBackend::Sqlite => "? COLLATE BINARY",
        _ => return Condition::all().add(Expr::val(1).eq(0)),
    };
    Condition::all()
        .add(column.clone().eq(value))
        .add(Expr::cust_with_expr(rule, column).eq(value))
}

/// `column` read as text, exactly as the database holds it. [`bound`] takes it back.
pub(super) fn read<C: ColumnTrait>(backend: DatabaseBackend, column: C) -> Expr {
    let value = ordered(backend, column);
    match backend {
        DatabaseBackend::Postgres => value.cast_as(Alias::new("text")),
        DatabaseBackend::MySql if *column.def().get_column_type() == ColumnType::Uuid => {
            Func::cust("HEX").arg(value).into()
        }
        DatabaseBackend::MySql => value.cast_as(Alias::new("char")),
        // SQLite's own literal for whatever the row holds.
        _ => Func::cust("quote").arg(value).into(),
    }
}

pub(super) fn unreadable() -> DbErr {
    DbErr::Custom(UNREADABLE.into())
}

/// The error for a value that doesn't fit its column.
pub(crate) const UNREADABLE: &str = "a cursor's value doesn't fit its column";

fn bytes(hex: &str) -> Result<sea_orm::Value, DbErr> {
    if !hex.len().is_multiple_of(2) || !hex.is_ascii() {
        return Err(unreadable());
    }
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16))
        .collect::<Result<Vec<u8>, _>>()
        .map_err(|_| unreadable())?;
    Ok(bytes.into())
}

fn number(text: &str) -> Result<sea_orm::Value, DbErr> {
    if let Ok(integer) = text.parse::<i64>() {
        return Ok(integer.into());
    }
    if let Ok(integer) = text.parse::<u64>() {
        return Ok(integer.into());
    }
    text.parse::<f64>()
        .map(Into::into)
        .map_err(|_| unreadable())
}

/// What a value [`read`] gave is compared with. `None` is `NULL`.
pub(super) fn bound<C: ColumnTrait>(
    backend: DatabaseBackend,
    column: C,
    text: Option<&str>,
) -> Result<Option<Expr>, DbErr> {
    let Some(text) = text else {
        return Ok(None);
    };
    use ColumnType as T;
    let def = column.def();
    let kind = def.get_column_type();
    Ok(match backend {
        DatabaseBackend::Postgres => {
            let value = Expr::val(text.to_owned());
            let cast = match kind {
                T::Enum { .. } => return Ok(Some(column.save_as(value))),
                T::Char(_) => "bpchar",
                T::TinyInteger
                | T::SmallInteger
                | T::Integer
                | T::BigInteger
                | T::TinyUnsigned
                | T::SmallUnsigned
                | T::Unsigned
                | T::BigUnsigned => "bigint",
                T::Float => "real",
                T::Double => "double precision",
                T::Decimal(_) => "numeric",
                T::Money(_) => "money",
                T::Boolean => "boolean",
                T::Uuid => "uuid",
                T::Date => "date",
                T::Time => "time",
                T::DateTime | T::Timestamp => "timestamp",
                T::TimestampWithTimeZone => "timestamptz",
                _ => "text",
            };
            Some(value.cast_as(Alias::new(cast)))
        }
        DatabaseBackend::MySql => Some(match kind {
            T::TinyInteger
            | T::SmallInteger
            | T::Integer
            | T::BigInteger
            | T::TinyUnsigned
            | T::SmallUnsigned
            | T::Unsigned
            | T::BigUnsigned
            | T::Float
            | T::Double
            | T::Boolean
            | T::Enum { .. } => Expr::val(number(text)?),
            T::Uuid => Expr::val(bytes(text)?),
            // Compared with text, a decimal would be rounded to a double.
            T::Decimal(_) | T::Money(_) => {
                Expr::val(text.to_owned()).cast_as(Alias::new("decimal(65,30)"))
            }
            _ => Expr::val(text.to_owned()),
        }),
        _ => {
            if text == "NULL" {
                None
            } else if let Some(quoted) = text.strip_prefix('\'') {
                let inner = quoted.strip_suffix('\'').ok_or_else(unreadable)?;
                Some(Expr::val(inner.replace("''", "'")))
            } else if let Some(hex) = text.strip_prefix("X'") {
                let hex = hex.strip_suffix('\'').ok_or_else(unreadable)?;
                Some(Expr::val(bytes(hex)?))
            } else {
                Some(Expr::val(number(text)?))
            }
        }
    })
}
