//! A small shop panel to try activeadmin: three resources, a kanban board and a
//! dashboard, on an in-memory SQLite database filled with sample rows.
//!
//! ```sh
//! cargo run -p activeadmin-demo   # then open http://127.0.0.1:5150/admin
//! ```
//!
//! Everyone is signed in as an admin, and the data is gone when the process stops.

use activeadmin::Mount;
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Arc, Mutex},
};

use activeadmin::{
    Action, ActiveAdmin, Appearance, Card, ChartSeries, Context, Environment, Field, GridCard,
    Resource, Saving, StaffRole, Storage, StorageDriver, StorageError, StorageKind, StoredFile,
};
use async_trait::async_trait;
use axum::Router;
use bytes::Bytes;
use chrono::{Duration, Utc};
use http::HeaderMap;
use sea_orm::{
    ActiveModelTrait, ConnectionTrait, Database, DbBackend, EntityTrait, PaginatorTrait, Schema,
    Set,
};

macro_rules! entity {
    ($m:ident, $table:literal, { $($f:tt)* }) => {
        mod $m {
            use sea_orm::entity::prelude::*;
            use serde::{Deserialize, Serialize};
            #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
            #[sea_orm(table_name = $table)]
            pub struct Model { #[sea_orm(primary_key)] pub id: i32, $($f)* }
            #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
            pub enum Relation {}
            impl ActiveModelBehavior for ActiveModel {}
        }
    };
}
entity!(customers, "customers", { pub name: String, pub email: String, pub country: String });
entity!(products, "products", { pub name: String, pub price: i64, pub stock: i32, pub status: String, pub featured: bool, pub created_at: DateTimeUtc });
entity!(orders, "orders", { pub reference: String, pub customer_id: i32, pub total: i64, pub stage: String, pub created_at: DateTimeUtc });

#[derive(Clone)]
struct Files(Arc<Mutex<BTreeMap<String, Vec<u8>>>>);
#[async_trait]
impl StorageDriver for Files {
    fn kind(&self) -> StorageKind {
        StorageKind::Local
    }
    async fn upload(&self, p: &Path, c: &Bytes) -> Result<(), StorageError> {
        self.0
            .lock()
            .unwrap()
            .insert(p.to_string_lossy().into(), c.to_vec());
        Ok(())
    }
    async fn download(&self, p: &Path) -> Result<Vec<u8>, StorageError> {
        self.0
            .lock()
            .unwrap()
            .get(p.to_string_lossy().as_ref())
            .cloned()
            .ok_or_else(|| StorageError::new("missing"))
    }
    async fn delete(&self, p: &Path) -> Result<(), StorageError> {
        self.0.lock().unwrap().remove(p.to_string_lossy().as_ref());
        Ok(())
    }
    async fn list(&self, _: &Path, _: bool) -> Result<Vec<StoredFile>, StorageError> {
        Ok(vec![])
    }
}

async fn me(_: Context, _: HeaderMap) -> Option<String> {
    Some("admin".into())
}

fn allow() -> impl Fn(Context, String, Action) -> std::future::Ready<bool> + Clone {
    |_, _, _| std::future::ready(true)
}

/// These tables have no default for `created_at`.
async fn stamp(mut saving: Saving) -> Result<Saving, String> {
    if saving.is_new() {
        saving.set("created_at", Utc::now().to_rfc3339());
    }
    Ok(saving)
}

fn panel() -> ActiveAdmin {
    ActiveAdmin::new("Atelier")
        .appearance(Appearance::dark().accent("#ff5a24"))
        .resource(
            Resource::new::<customers::Entity, customers::ActiveModel>("customers", "Customers")
                .field(Field::text("name").searchable().sortable())
                .field(Field::email("email").searchable())
                .field(Field::country("country").filterable())
                .authorize(allow()),
        )
        .resource(
            Resource::new::<products::Entity, products::ActiveModel>("products", "Products")
                .field(Field::text("name").searchable().sortable())
                .field(Field::number("price").sortable())
                .field(Field::number("stock").sortable())
                .field(
                    Field::select("status", &[("draft", "Draft"), ("published", "Published")])
                        .filterable(),
                )
                .field(Field::boolean("featured"))
                .field(Field::datetime("created_at").label("Created").sortable())
                .before_save(stamp)
                .authorize(allow()),
        )
        .resource(
            Resource::new::<orders::Entity, orders::ActiveModel>("orders", "Orders")
                .field(Field::text("reference").searchable().sortable())
                .field(Field::belongs_to("customer_id", "customers", "name").label("Customer"))
                .field(Field::number("total").sortable())
                .field(
                    Field::select(
                        "stage",
                        &[
                            ("new", "New"),
                            ("packing", "Packing"),
                            ("shipped", "Shipped"),
                            ("done", "Done"),
                        ],
                    )
                    .filterable(),
                )
                .field(Field::datetime("created_at").label("Placed").sortable())
                .before_save(stamp)
                .kanban("stage", |row| GridCard {
                    title: row["reference"].as_str().unwrap_or_default().into(),
                    body: row["total"].as_i64().map(|t| format!("${t}")),
                    ..GridCard::default()
                })
                .authorize(allow()),
        )
        .card(Card::value("orders", "Orders", |ctx| async move {
            orders::Entity::find()
                .count(&ctx.db)
                .await
                .map_err(|e| e.to_string())
        }))
        .card(Card::value("products", "Products", |ctx| async move {
            products::Entity::find()
                .count(&ctx.db)
                .await
                .map_err(|e| e.to_string())
        }))
        .card(Card::donut("by_stage", "Orders by stage", |_| async {
            Ok(vec![
                ("New".into(), 5.0),
                ("Packing".into(), 4.0),
                ("Shipped".into(), 6.0),
                ("Done".into(), 9.0),
            ])
        }))
        .card(Card::area("revenue", "Revenue", |_| async {
            Ok(vec![ChartSeries::new(
                "Revenue",
                ["Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
                    .iter()
                    .zip([18.0, 22.0, 21.0, 29.0, 34.0, 48.0])
                    .map(|(m, v)| ((*m).into(), v))
                    .collect(),
            )])
        }))
        .authenticate(me)
        .auth_paths("/sign-in", "/sign-out")
        .authorize(|_, _| async { true })
        .staff_role(|_, _| async { Some(StaffRole::Developer) })
}

#[tokio::main]
async fn main() {
    let db = Database::connect("sqlite::memory:").await.unwrap();
    let schema = Schema::new(DbBackend::Sqlite);
    db.execute(&schema.create_table_from_entity(customers::Entity))
        .await
        .unwrap();
    db.execute(&schema.create_table_from_entity(products::Entity))
        .await
        .unwrap();
    db.execute(&schema.create_table_from_entity(orders::Entity))
        .await
        .unwrap();
    let now = Utc::now();
    for (i, (n, e, c)) in [
        ("Maya Chen", "maya@northwind.io", "US"),
        ("Jon Alvarez", "jon@alvarez.dev", "ES"),
        ("Linh Tran", "linh@tomosia.vn", "VN"),
        ("Aiko Sato", "aiko@sato.jp", "JP"),
        ("Oliver Grant", "oliver@grant.co.uk", "GB"),
        ("Sofia Rossi", "sofia@rossi.it", "IT"),
    ]
    .iter()
    .enumerate()
    {
        customers::ActiveModel {
            name: Set((*n).into()),
            email: Set((*e).into()),
            country: Set((*c).into()),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
        let _ = i;
    }
    for (i, (n, p, s, st, f)) in [
        ("Canvas tote", 24, 120, "published", true),
        ("Enamel mug", 13, 340, "published", false),
        ("Desk lamp", 58, 42, "draft", false),
        ("Wool beanie", 19, 88, "published", true),
        ("Linen apron", 32, 0, "draft", false),
        ("Ceramic planter", 28, 64, "published", false),
        ("Leather notebook", 22, 210, "published", true),
        ("Brass bottle opener", 9, 500, "published", false),
        ("Cotton throw", 64, 31, "published", false),
        ("Oak cutting board", 45, 77, "draft", false),
    ]
    .iter()
    .enumerate()
    {
        products::ActiveModel {
            name: Set((*n).into()),
            price: Set(*p),
            stock: Set(*s),
            status: Set((*st).into()),
            featured: Set(*f),
            created_at: Set(now - Duration::days(3 + i as i64 * 4)),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
    }
    let stages = ["new", "packing", "shipped", "done"];
    for i in 0..18i32 {
        orders::ActiveModel {
            reference: Set(format!("#{}", 4801 + i)),
            customer_id: Set(1 + i % 6),
            total: Set(40 + (i as i64 * 37) % 190),
            stage: Set(stages[(i as usize * 7 / 3) % 4].into()),
            created_at: Set(now - Duration::hours(5 + i as i64 * 19)),
            ..Default::default()
        }
        .insert(&db)
        .await
        .unwrap();
    }
    let ctx = Context::new(
        db,
        Storage::new(Files(Default::default())),
        Environment::Development,
        (),
    );
    let router = panel().mount_with(Router::new(), ctx).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:5150")
        .await
        .unwrap();
    println!("listening on http://127.0.0.1:5150/admin");
    axum::serve(listener, router).await.unwrap();
}
