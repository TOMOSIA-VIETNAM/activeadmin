//! Keyset paging: the rows that follow a given one in the list's order, found
//! by its sort values instead of an offset.
//!
//! Each value is read as the database holds it and handed back to the same
//! database, so nothing is lost on the way: a float, a timestamp's last digit
//! or SQLite's text of a time compare exactly as `ORDER BY` compares them.
//! `NULL` stays where each database sorts it, so the order is the one the
//! offset pages and the indexes have: lowest on SQLite and MySQL, highest on
//! Postgres.

use sea_orm::{
    sea_query::{Alias, Expr, ExprTrait, Func, SimpleExpr},
    ColumnTrait, ColumnType, Condition, DatabaseBackend, DbErr, Order,
};

/// A place in a list: the sort values and id of the row to start next to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Keyset {
    /// The rows before that one, rather than after it.
    pub backward: bool,
    /// As [`read`] gives them, one for each column of the order.
    pub values: Vec<Option<String>>,
}

/// Whether a list can be paged by a column of this type.
pub(crate) fn keyable(kind: &ColumnType) -> bool {
    use ColumnType as T;
    matches!(
        kind,
        T::Char(_)
            | T::String(_)
            | T::Text
            | T::TinyInteger
            | T::SmallInteger
            | T::Integer
            | T::BigInteger
            | T::TinyUnsigned
            | T::SmallUnsigned
            | T::Unsigned
            | T::BigUnsigned
            | T::Float
            | T::Double
            | T::Decimal(_)
            | T::Money(_)
            | T::Boolean
            | T::Uuid
            | T::Date
            | T::Time
            | T::DateTime
            | T::Timestamp
            | T::TimestampWithTimeZone
            | T::Enum { .. }
    )
}

/// One column of a list's order.
pub(super) struct Key<C> {
    pub column: C,
    pub descending: bool,
    pub nullable: bool,
}

impl<C: ColumnTrait> Key<C> {
    fn kind(&self) -> ColumnType {
        self.column.def().get_column_type().clone()
    }

    /// The column as it's compared. MySQL orders an enum by the place of the
    /// value, and compares single floats to what's given only as doubles.
    fn compared(&self, backend: DatabaseBackend) -> Expr {
        let column = Expr::col(self.column.as_column_ref());
        match (backend, self.kind()) {
            (DatabaseBackend::MySql, ColumnType::Enum { .. }) => column.add(0),
            (DatabaseBackend::MySql, ColumnType::Float) => column.add(Expr::cust("0e0")),
            _ => column,
        }
    }

    pub(super) fn order(&self, backward: bool) -> Order {
        if self.descending == backward {
            Order::Asc
        } else {
            Order::Desc
        }
    }
}

/// The expression that reads a key's value as text.
pub(super) fn read<C: ColumnTrait>(backend: DatabaseBackend, key: &Key<C>) -> SimpleExpr {
    let value = key.compared(backend);
    match backend {
        DatabaseBackend::Postgres => value.cast_as(Alias::new("text")),
        DatabaseBackend::MySql if key.kind() == ColumnType::Uuid => {
            Func::cust("HEX").arg(value).into()
        }
        DatabaseBackend::MySql => value.cast_as(Alias::new("char")),
        // SQLite's own literal for whatever the row holds.
        _ => Func::cust("quote").arg(value).into(),
    }
}

fn unreadable() -> DbErr {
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
fn bound<C: ColumnTrait>(
    backend: DatabaseBackend,
    key: &Key<C>,
    text: Option<&str>,
) -> Result<Option<Expr>, DbErr> {
    let Some(text) = text else {
        return Ok(None);
    };
    use ColumnType as T;
    Ok(match backend {
        DatabaseBackend::Postgres => {
            let value = Expr::val(text.to_owned());
            let cast = match key.kind() {
                T::Enum { .. } => return Ok(Some(key.column.save_as(value))),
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
        DatabaseBackend::MySql => Some(match key.kind() {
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

/// The rows that come after the one with these `values`, or before it when
/// `backward`, in the order of `keys`. The last key must tell all rows apart.
pub(super) fn beyond<C: ColumnTrait>(
    backend: DatabaseBackend,
    keys: &[Key<C>],
    from: &Keyset,
) -> Result<Condition, DbErr> {
    if keys.len() != from.values.len() {
        return Err(unreadable());
    }
    let nulls_low = backend != DatabaseBackend::Postgres;
    let mut any = Condition::any();
    let mut equal: Vec<Expr> = Vec::new();
    let mut hint = None;
    for (at, (key, text)) in keys.iter().zip(&from.values).enumerate() {
        let descending = key.descending != from.backward;
        let nulls_last = nulls_low == descending;
        let value = bound(backend, key, text.as_deref())?;
        let column = || key.compared(backend);
        let past = match &value {
            None if nulls_last => None,
            None => Some(Condition::all().add(column().is_not_null())),
            Some(value) => {
                let further = if descending {
                    column().lt(value.clone())
                } else {
                    column().gt(value.clone())
                };
                let mut past = Condition::any().add(further);
                if nulls_last && key.nullable {
                    past = past.add(column().is_null());
                } else if at == 0 {
                    // Lets the database start in the middle of an index.
                    hint = Some(if descending {
                        column().lte(value.clone())
                    } else {
                        column().gte(value.clone())
                    });
                }
                Some(past)
            }
        };
        if let Some(past) = past {
            let mut all = Condition::all();
            for same in &equal {
                all = all.add(same.clone());
            }
            any = any.add(all.add(past));
        }
        equal.push(match value {
            None => column().is_null(),
            Some(value) => column().eq(value),
        });
    }
    // With nothing further on any column, nothing follows.
    if any.is_empty() {
        any = any.add(Expr::val(1).eq(0));
    }
    Ok(Condition::all().add_option(hint).add(any))
}

#[cfg(test)]
mod tests {
    use sea_orm::{
        sea_query::{MysqlQueryBuilder, PostgresQueryBuilder, Query, SqliteQueryBuilder},
        Condition, ConnectionTrait, Database, DatabaseBackend, Statement,
    };

    use super::{beyond, Key, Keyset};

    mod items {
        use sea_orm::entity::prelude::*;

        #[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
        #[sea_orm(table_name = "items")]
        pub struct Model {
            #[sea_orm(primary_key)]
            pub id: i64,
            pub rank: Option<i64>,
        }

        #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
        pub enum Relation {}

        impl ActiveModelBehavior for ActiveModel {}
    }

    fn sql(backend: DatabaseBackend, rank: Option<&str>) -> String {
        let keys = [
            Key {
                column: items::Column::Rank,
                descending: false,
                nullable: true,
            },
            Key {
                column: items::Column::Id,
                descending: false,
                nullable: false,
            },
        ];
        let from = Keyset {
            backward: false,
            values: vec![rank.map(Into::into), Some("7".into())],
        };
        let mut query = Query::select();
        query
            .column(items::Column::Id)
            .from(items::Entity)
            .cond_where(beyond(backend, &keys, &from).unwrap());
        match backend {
            DatabaseBackend::Postgres => query.to_string(PostgresQueryBuilder),
            _ => query.to_string(MysqlQueryBuilder),
        }
    }

    #[test]
    fn nulls_are_where_each_database_sorts_them() {
        // Ascending, Postgres has the NULLs still to come; MySQL has them behind.
        let postgres = sql(DatabaseBackend::Postgres, Some("3"));
        assert!(postgres.contains(r#""rank" IS NULL"#), "{postgres}");
        assert!(postgres.contains("CAST('3' AS bigint)"), "{postgres}");
        let mysql = sql(DatabaseBackend::MySql, Some("3"));
        assert!(!mysql.contains("IS NULL"), "{mysql}");
        assert!(mysql.contains("`rank` >= 3"), "{mysql}");
        // And from a NULL, it's the other way round.
        let postgres = sql(DatabaseBackend::Postgres, None);
        assert!(!postgres.contains("IS NOT NULL"), "{postgres}");
        let mysql = sql(DatabaseBackend::MySql, None);
        assert!(mysql.contains("`rank` IS NOT NULL"), "{mysql}");
    }

    /// There's no Postgres here, so its `NULL` order is asked of SQLite.
    #[tokio::test]
    async fn every_row_follows_the_one_before_it_in_either_null_order() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        db.execute_unprepared(
            "CREATE TABLE items (id INTEGER PRIMARY KEY, rank INTEGER);
             INSERT INTO items (rank) VALUES (2), (NULL), (1), (2), (NULL), (3), (1)",
        )
        .await
        .unwrap();
        for backend in [DatabaseBackend::Sqlite, DatabaseBackend::Postgres] {
            for (descending, backward) in
                [(false, false), (false, true), (true, false), (true, true)]
            {
                let keys = [
                    Key {
                        column: items::Column::Rank,
                        descending,
                        nullable: true,
                    },
                    Key {
                        column: items::Column::Id,
                        descending,
                        nullable: false,
                    },
                ];
                // The direction walked, and where this database puts `NULL`.
                let down = descending != backward;
                let nulls_last = (backend == DatabaseBackend::Sqlite) == down;
                let order = format!(
                    "rank {way} NULLS {nulls}, id {way}",
                    way = if down { "DESC" } else { "ASC" },
                    nulls = if nulls_last { "LAST" } else { "FIRST" },
                );
                let select = |condition| {
                    let mut query = Query::select();
                    query
                        .columns([items::Column::Id, items::Column::Rank])
                        .from(items::Entity)
                        .cond_where(condition);
                    let sql = query.to_string(SqliteQueryBuilder);
                    format!("{sql} ORDER BY {order}")
                };
                let read = |sql: String| {
                    let db = &db;
                    async move {
                        let statement = Statement::from_string(DatabaseBackend::Sqlite, sql);
                        db.query_all_raw(statement)
                            .await
                            .unwrap()
                            .iter()
                            .map(|row| {
                                let id: i64 = row.try_get("", "id").unwrap();
                                let rank: Option<i64> = row.try_get("", "rank").unwrap();
                                (id, rank)
                            })
                            .collect::<Vec<_>>()
                    }
                };
                let all = read(select(Condition::all())).await;
                assert_eq!(all.len(), 7);
                for (at, (id, rank)) in all.iter().enumerate() {
                    let text = match (backend, rank) {
                        (DatabaseBackend::Sqlite, None) => Some("NULL".to_string()),
                        (_, rank) => rank.map(|rank| rank.to_string()),
                    };
                    let from = Keyset {
                        backward,
                        values: vec![text, Some(id.to_string())],
                    };
                    let after = read(select(beyond(backend, &keys, &from).unwrap())).await;
                    assert_eq!(after, all[at + 1..], "{backend:?} {order} after {id}");
                }
            }
        }
    }
}
