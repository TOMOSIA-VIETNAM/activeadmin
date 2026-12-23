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
    sea_query::{Expr, ExprTrait},
    ColumnTrait, ColumnType, Condition, DatabaseBackend, DbErr, Order,
};

use super::dialect::{self, unreadable};

/// A place in a list: the sort values and id of the row to start next to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Keyset {
    /// The rows before that one, rather than after it.
    pub backward: bool,
    /// As [`dialect::read`] gives them, one for each column of the order.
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
    pub(super) fn order(&self, backward: bool) -> Order {
        if self.descending == backward {
            Order::Asc
        } else {
            Order::Desc
        }
    }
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
    let nulls_low = dialect::nulls_low(backend);
    let mut any = Condition::any();
    let mut equal: Vec<Expr> = Vec::new();
    let mut hint = None;
    for (at, (key, text)) in keys.iter().zip(&from.values).enumerate() {
        let descending = key.descending != from.backward;
        let nulls_last = nulls_low == descending;
        let value = dialect::bound(backend, key.column, text.as_deref())?;
        let column = || dialect::ordered(backend, key.column);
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
