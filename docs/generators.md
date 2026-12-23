# CLI generators

Run these in a Loco app with ActiveAdmin installed. For commands that take
`--resource`, give the module name in `src/admin/`, such as `products`.

```sh
cargo activeadmin resource --all     # every table, with its relations
cargo activeadmin action publish --resource products
cargo activeadmin filter keyword --resource products
cargo activeadmin scope featured --resource products
cargo activeadmin card order_count
cargo activeadmin dashboard sales
cargo activeadmin page annual_report
```

Each command creates one Rust module in `src/admin/` and prints its
registration instructions. Existing files are preserved, so you can edit
the generated module and run other generators without changing the source
you already have. Names start with a lowercase ASCII letter and can contain
lowercase ASCII letters, digits and underscores.

Add `--struct` to `resource`, with a name or with `--all`, to declare each
resource as a type that implements `AdminResource`. The fields are listed in
`fields()`, and everything else goes in `configure`, which is left out when
there is nothing to put in it: add it yourself to use what the other
generators print, such as an action or a filter. For example,
`cargo activeadmin resource --all --struct` writes something like this:

```rust
pub struct Products;

impl AdminResource for Products {
    type Entity = Entity;
    type ActiveModel = ActiveModel;
    const NAME: &'static str = "products";
    const LABEL: &'static str = "Products";

    fn fields() -> Vec<Field> {
        vec![Field::text("name").searchable().sortable()]
    }

    fn configure(resource: Resource) -> Resource {
        resource.has_many("comments", "product_id")
    }
}

pub fn resource() -> Resource {
    Products::resource()
}
```

For these examples, add the modules to `src/admin/mod.rs`:

```rust
mod products_action_publish;
mod products_filter_keyword;
mod products_scope_featured;
mod card_order_count;
mod dashboard_sales;
mod page_annual_report;
```

In `src/admin/products.rs`, add the action and filter to the existing
resource builder, then pass the resource through the generated scope:

```rust
let resource = Resource::new::<Entity, ActiveModel>("products", "Products")
    .field(Field::text("name"))
    .action(super::products_action_publish::action())
    .filter(super::products_filter_keyword::filter());
super::products_scope_featured::register(resource)
```

In `active_admin()` in `src/admin/mod.rs`, add the card, then pass the
configured panel through the two registration functions:

```rust
let active_admin = ActiveAdmin::new("Shop")
    .resource(products::resource())
    .card(card_order_count::card())
    .authorize(is_admin);
let active_admin = dashboard_sales::register(active_admin);
page_annual_report::register(active_admin)
```

The dashboard scaffold adds starter cards to the panel's existing dashboard.
The page scaffold registers its JavaScript and `Page` together. Replace the
example conditions, metric values, action body and page renderer with your
app's logic. ActiveAdmin checks the resulting configuration at `mount`.

Set `ACTIVEADMIN_LOCALE=vi` to get scaffold messages in Vietnamese. The
generators use `LANG` when that setting is absent.
