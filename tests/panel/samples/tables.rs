//! The tables of the panel the samples come from, and the rows in them.

use activeadmin::Mount;
use axum::Router;
use sea_orm::{ConnectionTrait, DbBackend, Schema};

use super::panel;
use crate::edit_locks::admin_locks;
use crate::pivots::memberships;
use crate::support::{admin_changes, context, product_tags, App};

/// An entity with an `id` and the fields given.
macro_rules! entity {
    ($module:ident, $table:literal, { $($fields:tt)* }) => {
        pub(super) mod $module {
            use sea_orm::entity::prelude::*;
            use serde::{Deserialize, Serialize};

            #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
            #[sea_orm(table_name = $table)]
            pub struct Model {
                #[sea_orm(primary_key)]
                pub id: i64,
                $($fields)*
            }

            #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
            pub enum Relation {}

            impl ActiveModelBehavior for ActiveModel {}
        }
    };
}

entity!(gadgets, "gadgets", {
    pub name: String,
    pub enabled: bool,
    pub slug: Option<String>,
    pub parent_id: Option<i64>,
    pub price: Option<i64>,
    pub day: Option<Date>,
    pub opens_at: Option<Time>,
    pub seen_at: Option<DateTimeWithTimeZone>,
    pub starts_at: Option<DateTimeWithTimeZone>,
    pub tint: Option<String>,
    pub labels: Option<Json>,
    pub contact: Option<String>,
    pub email: Option<String>,
    pub settings: Option<Json>,
    pub script: Option<String>,
    pub notes: Option<String>,
    pub properties: Option<Json>,
    pub parts: Option<Json>,
    pub content: Option<Json>,
    pub entries: Option<Json>,
    pub state: Option<String>,
    pub discount: Option<i64>,
    pub weight: Option<Json>,
    pub rating: Option<i64>,
    pub done: Option<i64>,
    pub origin: Option<String>,
    pub permissions: Option<Json>,
    pub picks: Option<Json>,
    pub sizes: Option<Json>,
    pub priority: Option<String>,
    pub secret: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub picture: Option<String>,
    pub owner: Option<String>,
    pub attachment: Option<String>,
    pub photos: Option<Json>,
    pub story: Option<String>,
    pub outline: Option<Json>,
    pub headline: Option<Json>,
    pub subject_type: Option<String>,
    pub subject_id: Option<i64>,
    pub internal: Option<String>,
    pub deleted_at: Option<DateTimeWithTimeZone>,
});

entity!(comments, "admin_comments", {
    pub tenant_key: String,
    pub resource: String,
    pub record_id: String,
    pub user_pid: String,
    pub body: String,
    pub created_at: DateTimeWithTimeZone,
});

entity!(versions, "admin_versions", {
    pub resource: String,
    pub record_id: String,
    pub user_pid: String,
    pub snapshot: Json,
    pub created_at: DateTimeUtc,
});

entity!(views, "admin_views", {
    pub resource: String,
    pub name: String,
    pub owner_pid: String,
    pub shared: bool,
    pub query: String,
    pub columns: Option<Json>,
});

/// Rows with fixed ids and times, so that every run answers alike.
const ROWS: &[&str] = &[
    "INSERT INTO categories (id, name) VALUES (1, 'Peripherals'), (2, 'Office')",
    "INSERT INTO products (id, name, price, status, description, category_id, created_at) VALUES
        (1, 'Mouse', 120, 'draft', 'A mouse', 1, '2026-01-02T03:04:05+00:00'),
        (2, 'Desk', 900, 'published', NULL, 2, '2026-02-03T04:05:06+00:00'),
        (3, 'Lamp', 50, 'draft', NULL, NULL, '2026-03-04T05:06:07+00:00')",
    "INSERT INTO product_tags (product_id, category_id) VALUES (1, 2)",
    "INSERT INTO memberships (product_id, category_id, role, position) VALUES (1, 1, 'lead', 1)",
    r##"INSERT INTO gadgets (id, name, enabled, slug, price, day, opens_at, seen_at, starts_at,
        tint, labels, contact, email, settings, script, notes, properties, parts, content,
        entries, state, discount, weight, rating, done, origin, permissions, picks, sizes,
        priority, latitude, longitude, picture, owner, story, headline, subject_type,
        subject_id, internal) VALUES (1, 'Widget', 1, 'widget', 1250, '2026-01-15', '09:30:00',
        '2026-01-15T09:30:00+00:00', '2026-01-15T09:30:00+00:00', '#336699', '["new"]',
        'a@example.com', 'a@example.com', '{"a":1}', '{}', '**Hi**', '{"size":"10"}',
        '[{"name":"Bolt","quantity":2}]', '[{"type":"heading","data":{"text":"Hi"}}]',
        '[{"name":"One"}]', 'draft', 10, '[100,500]', 4, 60, 'VN', '{"read":true}', '["a"]',
        '["s"]',
        'high', 10.5, 106.7, 'https://example.com/a.png', 'owner@example.com', '<p>Story</p>',
        '{"en":"Hello","vi":"Xin chao"}', 'products', 1, 'x')"##,
    "INSERT INTO gadgets (id, name, enabled, parent_id) VALUES (2, 'Part', 0, 1)",
    r#"INSERT INTO admin_changes (id, subject_table, subject_id, action, user_pid, changes,
        created_at) VALUES
        (1, 'products', 1, 'create', 'admin', NULL, '2026-01-02T03:04:05+00:00'),
        (2, 'products', 1, 'update', 'admin', '{"price":[100,120]}', '2026-01-03T03:04:05+00:00'),
        (3, 'products', 1, 'action:publish', 'admin', NULL, '2026-01-04T03:04:05+00:00')"#,
    "INSERT INTO admin_comments (id, tenant_key, resource, record_id, user_pid, body, created_at)
        VALUES (1, '', 'products', '1', 'admin', 'Looks good', '2026-01-05T03:04:05+00:00')",
    r#"INSERT INTO admin_versions (id, resource, record_id, user_pid, snapshot, created_at)
        VALUES (1, 'products', '1', 'admin', '{"name":"Mouse","price":100,"status":"draft"}',
        '2026-01-03T03:04:05+00:00')"#,
    "INSERT INTO admin_views (id, resource, name, owner_pid, shared, query) VALUES
        (1, 'products', 'Cheap', 'admin', 1, 'sort=price')",
    "INSERT INTO admin_notifications (id, recipient_pid, title, body, level, resource, record_id,
        created_at, expires_at) VALUES (1, 'admin', 'Import done', '3 rows', 'success', 'products',
        '1', '2026-01-06T03:04:05+00:00', '2999-01-01T00:00:00+00:00')",
];

/// The panel mounted over its seeded database.
pub async fn app() -> App {
    let ctx = context().await;
    let schema = Schema::new(DbBackend::Sqlite);
    for table in [
        schema.create_table_from_entity(product_tags::Entity),
        schema.create_table_from_entity(memberships::Entity),
        schema.create_table_from_entity(gadgets::Entity),
        schema.create_table_from_entity(admin_changes::Entity),
        schema.create_table_from_entity(comments::Entity),
        schema.create_table_from_entity(versions::Entity),
        schema.create_table_from_entity(views::Entity),
        schema.create_table_from_entity(admin_locks::Entity),
    ] {
        ctx.db.execute(&table).await.unwrap();
    }
    crate::notifications::create_table(&activeadmin::context_of(&ctx)).await;
    for insert in ROWS {
        ctx.db.execute_unprepared(insert).await.unwrap();
    }
    App {
        router: panel::active_admin().mount(Router::new(), &ctx).unwrap(),
    }
}
