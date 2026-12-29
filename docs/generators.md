# CLI generators

Write the starting code for resources, actions, filters, cards and pages. Run these in
a Loco app with ActiveAdmin installed:

```sh
cargo activeadmin resource --all     # every table, with its relations
cargo activeadmin action publish --resource products
cargo activeadmin filter keyword --resource products
cargo activeadmin scope featured --resource products
cargo activeadmin card order_count
cargo activeadmin dashboard sales
cargo activeadmin page annual_report
```

- `--resource` takes the module name in `src/admin/`, such as `products`.
- Each command creates one module in `src/admin/` and prints how to register it.
  Existing files are never overwritten.
- Names start with a lowercase ASCII letter, then lowercase letters, digits and
  underscores.

## Register what was generated

Add the modules to `src/admin/mod.rs`:

```rust
mod products_action_publish;
mod products_filter_keyword;
mod products_scope_featured;
mod card_order_count;
mod dashboard_sales;
mod page_annual_report;
```

In `src/admin/products.rs`, add the action and filter to the resource builder, then
pass the resource through the scope:

```rust
let resource = Resource::new::<Entity, ActiveModel>("products", "Products")
    .field(Field::text("name"))
    .action(super::products_action_publish::action())
    .filter(super::products_filter_keyword::filter());
super::products_scope_featured::register(resource)
```

In `active_admin()` in `src/admin/mod.rs`, add the card, then pass the panel through the
two registration functions:

```rust
let active_admin = ActiveAdmin::new("Shop")
    .resource(products::resource())
    .card(card_order_count::card())
    .authorize(is_admin);
let active_admin = dashboard_sales::register(active_admin);
page_annual_report::register(active_admin)
```

The dashboard scaffold adds starter cards to the existing dashboard. The page scaffold
registers its JavaScript and `Page` together. Replace the example conditions, numbers,
action body and page renderer with your own. `mount` checks the result.

## Resources as types

Add `--struct` to `resource`, with a name or `--all`, to declare each as a type that
implements `AdminResource`:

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

Fields are listed in `fields()` and everything else goes in `configure`. It is left out
when empty, so add it yourself to use what the other generators print.

Set `ACTIVEADMIN_LOCALE=vi` for messages in Vietnamese. Without it, the generators use
`LANG`.
