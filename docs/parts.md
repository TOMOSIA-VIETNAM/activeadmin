# Building from parts

Split a large panel into reusable pieces. Everything in a panel is a part, and
`with` puts parts together:

```rust
use activeadmin::{ActiveAdmin, Card, Field};

ActiveAdmin::new("Shop")
    .with(products::resource().with(titled).with(Field::number("price")))
    .with(Card::value("orders", "Orders", count_orders))
```

`with` does what the method for that part does: `.with(Field::text("name"))` is
`.field(Field::text("name"))`. Use whichever reads better.

| Attach | To |
|---|---|
| `Resource`, `Card`, `Dashboard`, `Page`, `Webhook` | `ActiveAdmin` |
| `Field`, `Card`, `CustomAction`, `CustomFilter` | `Resource` |
| `Card` | `Dashboard` |
| `Field` | `CustomAction`, `PageForm` |

A tuple of up to eight parts, a `Vec` and an `Option` are parts too.

## Settings used more than once

A function that takes a resource and returns it is a part. Write one for what
several resources share, as you would write a concern in Rails:

```rust
fn soft_deleted(resource: Resource) -> Resource {
    resource.soft_delete("deleted_at").undoable_delete()
}

fn titled(resource: Resource) -> Resource {
    resource.title("name").field(Field::text("name").searchable().sortable())
}

products::resource().with(soft_deleted).with(titled)
categories::resource().with(titled)
```

The same works for a `Field` or an `ActiveAdmin`. A closure needs its type
written out: `.with(|field: Field| field.sortable())`.

A part with settings of its own is a type that implements `Part`:

```rust
use activeadmin::Part;

struct Money { currency: &'static str }

impl Part<Resource> for Money {
    fn attach(self, to: Resource) -> Resource {
        to.field(Field::money("price").currency(self.currency))
    }
}
```

When two parts add the same field to the same page, or the same action, card or
page, `mount` stops with its name.

## Permissions as a type

A `Policy` holds everything about who may do what with a resource, as a Pundit
policy does. Its methods can be `async`:

```rust
use activeadmin::{Action, Context, Policy, Rows};

struct ProductPolicy;

impl Policy for ProductPolicy {
    const FIELDS: &'static [&'static str] = &["cost"];

    async fn allows(&self, ctx: &Context, pid: &str, action: Action) -> bool {
        action == Action::Read || is_manager(ctx, pid).await
    }

    async fn allows_record(&self, _: &Context, _: &str, action: Action, record: &Value) -> bool {
        action != Action::Delete || record["status"] != "published"
    }

    async fn sees_field(&self, ctx: &Context, pid: &str, _field: &str) -> bool {
        is_manager(ctx, pid).await
    }
}

products::resource().policy(ProductPolicy)
```

| Method | Same as | If you leave it out |
|---|---|---|
| `allows` | `Resource::authorize` | It has to be there. |
| `allows_record` | `Resource::authorize_record` | Every record. |
| `rows` | `Resource::rows` | Every row. |
| `sees_field` | `Field::visible_if` | Every field. |
| `edits_field` | `Field::editable_if` | Every field. |

`sees_field` and `edits_field` are asked only about the fields in `FIELDS`. A
name the resource doesn't have stops `mount`.

Policies and the closures in [Permissions](permissions.md) work together: all of
them must allow something. On a [resource without a table](resources.md#resources-without-a-table)
a policy's `rows` can answer all or none. A condition can't be applied there, so
it shows nothing.

## A resource as a type

If you like one type for each resource, as in Avo, implement `AdminResource`:

```rust
use activeadmin::AdminResource;

pub struct Products;

impl AdminResource for Products {
    type Entity = products::Entity;
    type ActiveModel = products::ActiveModel;
    const NAME: &'static str = "products";
    const LABEL: &'static str = "Products";

    fn fields() -> Vec<Field> {
        vec![Field::text("name").searchable(), Field::number("price")]
    }

    fn configure(resource: Resource) -> Resource {
        resource.policy(ProductPolicy)
    }
}

ActiveAdmin::new("Shop").with(Products::resource())
```

It builds the same `Resource`. `cargo activeadmin resource products --struct`
writes it for you.

## Changing a resource declared elsewhere

`map_resource` changes a resource by name, whether it was added before or after:

```rust
ActiveAdmin::new("Shop")
    .plugin(CatalogPlugin)
    .map_resource("catalog-items", |items| items.per_page(50))
```

A permission added this way narrows what was allowed. It can't widen it.
